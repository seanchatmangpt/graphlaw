//! HDDL emitter courts (PRD-2). Validation is by the real ferroplan-hddl parser/validator/grounder
//! (`examples/validate_files`, run as a subprocess from ~/ferroplan); absent checkout panics unless
//! GRAPHLAW_ALLOW_BLOCKED=1.
use graphlaw::ddl::hddl::{emit_domain, emit_problem};
use graphlaw::ddl::model::*;
use graphlaw::ddl::refusal::DdlRefusal;
use std::path::PathBuf;
use std::process::Command;

fn p(n: &str, t: &str) -> (String, String) {
    (n.to_string(), t.to_string())
}
fn lit(pred: &str, args: &[&str], neg: bool) -> Lit {
    Lit {
        pred: pred.into(),
        args: args.iter().map(|s| s.to_string()).collect(),
        neg,
    }
}
fn call(n: &str, args: &[&str]) -> (String, Vec<String>) {
    (n.to_string(), args.iter().map(|s| s.to_string()).collect())
}

fn model() -> Model {
    Model {
        name: "transport".into(),
        types: vec![TypeDecl {
            name: "loc".into(),
            parent: None,
        }],
        objects: vec![
            Obj {
                name: "l1".into(),
                ty: "loc".into(),
            },
            Obj {
                name: "l2".into(),
                ty: "loc".into(),
            },
        ],
        predicates: vec![
            Pred {
                name: "at".into(),
                args: vec![p("l", "loc")],
            },
            Pred {
                name: "connected".into(),
                args: vec![p("a", "loc"), p("b", "loc")],
            },
            Pred {
                name: "has-package".into(),
                args: vec![],
            },
        ],
        actions: vec![
            Action {
                name: "pickup".into(),
                params: vec![p("l", "loc")],
                pre: vec![lit("at", &["l"], false)],
                eff: vec![lit("has-package", &[], false)],
                duration: None,
            },
            Action {
                name: "drive".into(),
                params: vec![p("a", "loc"), p("b", "loc")],
                pre: vec![
                    lit("at", &["a"], false),
                    lit("connected", &["a", "b"], false),
                ],
                eff: vec![lit("at", &["a"], true), lit("at", &["b"], false)],
                duration: Some(3),
            },
            Action {
                name: "dropoff".into(),
                params: vec![p("l", "loc")],
                pre: vec![lit("at", &["l"], false), lit("has-package", &[], false)],
                eff: vec![lit("has-package", &[], true)],
                duration: None,
            },
        ],
        tasks: vec![Task {
            name: "deliver".into(),
            params: vec![p("from", "loc"), p("to", "loc")],
        }],
        methods: vec![Method {
            name: "m-deliver".into(),
            task: "deliver".into(),
            params: vec![p("from", "loc"), p("to", "loc")],
            pre: vec![],
            subtasks: vec![
                call("pickup", &["from"]),
                call("drive", &["from", "to"]),
                call("dropoff", &["to"]),
            ],
            order: vec![(0, 1), (1, 2)],
        }],
        init: vec![
            lit("at", &["l1"], false),
            lit("connected", &["l1", "l2"], false),
        ],
        goal: vec![lit("at", &["l2"], false)],
        shocks: vec![],
        tables: vec![],
    }
}

#[test]
fn domain_has_hddl_surface_and_is_deterministic() {
    let d = emit_domain(&model()).expect("emit");
    assert_eq!(d, emit_domain(&model()).expect("emit again"));
    for needle in [
        "(:task deliver",
        "(:method m-deliver",
        ":task (deliver ?from ?to)",
        ":ordered-subtasks",
        "(:action drive",
        "(t2 (drive ?from ?to))",
    ] {
        assert!(d.contains(needle), "missing {needle} in\n{d}");
    }
    let pr = emit_problem(&model()).expect("problem");
    assert!(pr.contains("(m1 (deliver l1 l1))"), "{pr}");
    assert!(pr.contains("(:goal (at l2))"), "{pr}");
}

#[test]
fn mutation_dropping_an_ordering_changes_text() {
    let base = emit_domain(&model()).expect("emit");
    let mut m = model();
    m.methods[0].order.pop();
    let mutated = emit_domain(&m).expect("emit mutated");
    assert_ne!(base, mutated);
    assert!(mutated.contains(":ordering (and (< t1 t2))"), "{mutated}");
    assert!(!mutated.contains(":ordered-subtasks"), "{mutated}");
}

#[test]
fn partial_order_uses_subtasks_and_ordering() {
    let mut m = model();
    m.methods[0].order = vec![(0, 2), (1, 2)];
    let d = emit_domain(&m).expect("emit");
    assert!(d.contains(":subtasks (and (t1 (pickup ?from))"), "{d}");
    assert!(d.contains(":ordering (and (< t1 t3) (< t2 t3))"), "{d}");
}

#[test]
fn typed_refusals_not_panics() {
    let mut m = model();
    m.methods[0].order = vec![(0, 9)];
    assert!(matches!(emit_domain(&m), Err(DdlRefusal::Malformed { .. })));
    let mut m = model();
    m.methods[0].order = vec![(1, 1)];
    assert!(matches!(emit_domain(&m), Err(DdlRefusal::Malformed { .. })));
    let mut m = model();
    m.tasks.clear();
    assert!(matches!(
        emit_problem(&m),
        Err(DdlRefusal::Malformed { .. })
    ));
    let mut m = model();
    m.objects.clear();
    assert!(matches!(
        emit_problem(&m),
        Err(DdlRefusal::Malformed { .. })
    ));
    let mut m = model();
    m.init[0].neg = true;
    assert!(matches!(
        emit_problem(&m),
        Err(DdlRefusal::Unsupported { .. })
    ));
}

fn ferroplan_manifest() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let p = PathBuf::from(home).join("ferroplan/Cargo.toml");
    p.exists().then_some(p)
}

fn run_validator(manifest: &PathBuf, tag: &str, d: &str, pr: &str) -> std::process::Output {
    let dir = std::env::temp_dir().join(format!("ddl_hddl_court_{}_{}", std::process::id(), tag));
    std::fs::create_dir_all(&dir).expect("tmp dir");
    let (df, pf) = (dir.join("domain.hddl"), dir.join("problem.hddl"));
    std::fs::write(&df, d).expect("write domain");
    std::fs::write(&pf, pr).expect("write problem");
    let out = Command::new("cargo")
        .args(["run", "-q", "--manifest-path"])
        .arg(manifest)
        .args(["-p", "ferroplan-hddl", "--example", "validate_files", "--"])
        .arg(&df)
        .arg(&pf)
        .output()
        .expect("spawn cargo for ferroplan-hddl validator");
    let _ = std::fs::remove_dir_all(&dir);
    out
}

#[test]
fn real_ferroplan_hddl_validator_admits_emitted_pair_and_refuses_mutant() {
    let Some(manifest) = ferroplan_manifest() else {
        if std::env::var("GRAPHLAW_ALLOW_BLOCKED").as_deref() == Ok("1") {
            eprintln!("BLOCKED(validator): ~/ferroplan checkout absent; GRAPHLAW_ALLOW_BLOCKED=1");
            return;
        }
        panic!(
            "BLOCKED(validator): ~/ferroplan/Cargo.toml absent; set GRAPHLAW_ALLOW_BLOCKED=1 to permit"
        );
    };
    let m = model();
    let ok = run_validator(
        &manifest,
        "ok",
        &emit_domain(&m).expect("d"),
        &emit_problem(&m).expect("p"),
    );
    assert!(
        ok.status.success(),
        "validator refused emitted pair: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let line = String::from_utf8_lossy(&ok.stdout).to_string();
    assert!(
        line.contains("actions=3") && line.contains("tasks=1") && line.contains("methods=1"),
        "{line}"
    );

    // Anti-vacuity: a method naming an undeclared subtask must be refused by the same validator.
    let mut bad = model();
    bad.methods[0].subtasks[1].0 = "teleport".into();
    let refused = run_validator(
        &manifest,
        "bad",
        &emit_domain(&bad).expect("d"),
        &emit_problem(&bad).expect("p"),
    );
    assert!(!refused.status.success(), "validator admitted a mutant");
}

fn assert_balanced(text: &str) {
    let mut depth: i64 = 0;
    for (i, c) in text.chars().enumerate() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                assert!(depth >= 0, "depth negative at char {i} in\n{text}");
            }
            _ => {}
        }
    }
    assert_eq!(depth, 0, "unbalanced parens in\n{text}");
    // `define` must close only at the final paren.
    let last = text.trim_end().len() - 1;
    let mut d: i64 = 0;
    for (i, c) in text.char_indices() {
        if c == '(' {
            d += 1
        } else if c == ')' {
            d -= 1;
            if d == 0 {
                assert_eq!(i, last, "define closed early at {i}");
            }
        }
    }
}

#[test]
fn emitted_forms_are_balanced_for_ordered_partial_and_empty_methods() {
    let mut partial = model();
    partial.methods[0].order = vec![(0, 2), (1, 2)];
    let mut unordered = model();
    unordered.methods[0].order.clear();
    let mut empty = model();
    empty.methods[0].subtasks.clear();
    empty.methods[0].order.clear();
    for m in [model(), partial, unordered, empty] {
        assert_balanced(&emit_domain(&m).expect("d"));
        assert_balanced(&emit_problem(&m).expect("p"));
    }
}

#[test]
fn balance_checker_is_not_vacuous() {
    let d = emit_domain(&model()).expect("d");
    let extra = format!("{}\n)", d.trim_end());
    assert!(std::panic::catch_unwind(|| assert_balanced(&extra)).is_err());
}
