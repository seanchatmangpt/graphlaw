//! PRD-3 court: RDDL emission. Real emitter, real external parser when present (pyRDDLGym).

use graphlaw::ddl::rddl::{emit, ppm_decimal};
use graphlaw::ddl::*;

fn s(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

fn model(ppm: u32) -> Model {
    Model {
        name: "wh".into(),
        types: vec![TypeDecl {
            name: "loc".into(),
            parent: None,
        }],
        objects: vec![
            Obj {
                name: "a".into(),
                ty: "loc".into(),
            },
            Obj {
                name: "b".into(),
                ty: "loc".into(),
            },
        ],
        predicates: vec![
            Pred {
                name: "at".into(),
                args: vec![s("x", "loc")],
            },
            Pred {
                name: "broken".into(),
                args: vec![s("x", "loc")],
            },
        ],
        actions: vec![Action {
            name: "move".into(),
            params: vec![s("from", "loc"), s("to", "loc")],
            pre: vec![],
            eff: vec![
                Lit {
                    pred: "at".into(),
                    args: vec!["to".into()],
                    neg: false,
                },
                Lit {
                    pred: "at".into(),
                    args: vec!["from".into()],
                    neg: true,
                },
            ],
            duration: None,
        }],
        init: vec![Lit {
            pred: "at".into(),
            args: vec!["a".into()],
            neg: false,
        }],
        goal: vec![Lit {
            pred: "at".into(),
            args: vec!["b".into()],
            neg: false,
        }],
        shocks: vec![Shock {
            pred: "broken".into(),
            ppm,
        }],
        ..Default::default()
    }
}

#[test]
fn ppm_formats_with_integers() {
    assert_eq!(ppm_decimal(0), "0.000000");
    assert_eq!(ppm_decimal(50_000), "0.050000");
    assert_eq!(ppm_decimal(1_000_000), "1.000000");
    assert_eq!(ppm_decimal(1), "0.000001");
}

#[test]
fn emission_is_deterministic() {
    assert_eq!(
        emit(&model(50_000)).expect("emit"),
        emit(&model(50_000)).expect("emit again")
    );
}

#[test]
fn mutation_shock_ppm_changes_text() {
    let a = emit(&model(50_000)).expect("a");
    let b = emit(&model(50_001)).expect("b");
    assert_ne!(a, b);
    assert!(b.contains("Bernoulli(0.050001)"));
}

#[test]
fn unprojectable_is_typed_refusal() {
    let code = |m: &Model| emit(m).err().map(|e| e.code());
    let mut m = model(10);
    m.shocks[0].ppm = 1_000_001;
    assert_eq!(code(&m), Some("DDL-REFUSAL-02"));
    let mut m = model(10);
    m.shocks[0].pred = "ghost".into();
    assert_eq!(code(&m), Some("DDL-REFUSAL-02"));
    let mut m = model(10);
    m.types[0].parent = Some("thing".into());
    assert_eq!(code(&m), Some("DDL-REFUSAL-01"));
    let mut m = model(10);
    m.actions[0].eff[0].args[0] = "nowhere".into();
    assert_eq!(code(&m), Some("DDL-REFUSAL-02"));
}

fn validator_python() -> String {
    std::env::var("GRAPHLAW_VALIDATOR_PYTHON").unwrap_or_else(|_| {
        let home = std::env::var("HOME").expect("HOME must be set to locate the validator venv");
        format!("{home}/.cache/graphlaw-validators/venv/bin/python")
    })
}

const PARSE: &str = "import sys\nfrom pyRDDLGym.core.parser.parser import RDDLParser\np = RDDLParser()\np.build()\np.parse(open(sys.argv[1]).read())";

/// Real pyRDDLGym parse. Returns Err(stderr) on rejection; panics when the validator is
/// missing unless GRAPHLAW_ALLOW_BLOCKED=1 (then returns Ok(false) = loud skip).
fn real_parse(name: &str, text: &str) -> Result<bool, String> {
    let py = validator_python();
    let probe = std::process::Command::new(&py)
        .args(["-c", "import pyRDDLGym"])
        .output();
    if !matches!(probe, Ok(ref o) if o.status.success()) {
        if std::env::var("GRAPHLAW_ALLOW_BLOCKED").as_deref() == Ok("1") {
            eprintln!("BLOCKED(validator): {py} lacks pyRDDLGym; parse not run");
            return Ok(false);
        }
        panic!("BLOCKED(validator): {py} lacks pyRDDLGym (set GRAPHLAW_ALLOW_BLOCKED=1 to skip)");
    }
    let dir = std::env::temp_dir().join(format!("ddl_rddl_court_{}_{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let f = dir.join("m.rddl");
    std::fs::write(&f, text).map_err(|e| e.to_string())?;
    let out = std::process::Command::new(&py)
        .args(["-c", PARSE])
        .arg(&f)
        .output()
        .map_err(|e| e.to_string());
    let _ = std::fs::remove_dir_all(&dir);
    let out = out?;
    if out.status.success() {
        Ok(true)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

/// Ok(true) = parser accepted; Err = rejection (panic); Ok(false) = validator missing under
/// GRAPHLAW_ALLOW_BLOCKED=1: an explicit [SKIP], not a pass of the parse claim (UNVERIFIED).
fn assert_accepted_or_loud_skip(name: &str, t: &str) {
    match real_parse(name, t) {
        Ok(true) => {}
        Ok(false) => eprintln!("[SKIP] {name}: RDDL parse UNVERIFIED (validator missing)"),
        Err(e) => panic!("{e}\n{t}"),
    }
}

#[test]
fn real_parser_accepts_full_model() {
    let t = emit(&model(50_000)).expect("emit");
    assert_accepted_or_loud_skip("full", &t);
}

#[test]
fn real_parser_accepts_zero_arity_no_init_no_goal() {
    let m = Model {
        name: "z".into(),
        types: vec![TypeDecl {
            name: "loc".into(),
            parent: None,
        }],
        objects: vec![Obj {
            name: "a".into(),
            ty: "loc".into(),
        }],
        predicates: vec![Pred {
            name: "on".into(),
            args: vec![],
        }],
        actions: vec![Action {
            name: "go".into(),
            params: vec![],
            pre: vec![],
            eff: vec![Lit {
                pred: "on".into(),
                args: vec![],
                neg: false,
            }],
            duration: None,
        }],
        shocks: vec![Shock {
            pred: "on".into(),
            ppm: 1,
        }],
        ..Default::default()
    };
    let t = emit(&m).expect("emit");
    assert_accepted_or_loud_skip("zero", &t);
}

#[test]
fn real_parser_rejects_corrupted_text() {
    // anti-vacuity: the validator must be able to say no.
    let t = emit(&model(50_000))
        .expect("emit")
        .replace("cpfs {", "cpfz {");
    if let Ok(true) = real_parse("bad", &t) {
        panic!("parser accepted corrupted RDDL");
    }
}
