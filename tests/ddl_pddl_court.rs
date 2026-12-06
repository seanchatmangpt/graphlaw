//! PDDL 2.1 emitter court. Validator: a real recursive-descent S-expression parser plus
//! structural checks (sections, declared types/predicates, arity, variable scope) run over
//! the emitted text and cross-checked domain-vs-problem. Additionally the real ferroplan
//! PDDL parser (`examples/parse.rs`) is run when a ferroplan checkout is present.

use graphlaw::ddl::pddl::{emit_domain, emit_problem};
use graphlaw::ddl::refusal::DdlRefusal;
use graphlaw::ddl::{Action, Lit, Model, Obj, Pred, TypeDecl};

#[derive(Debug, Clone, PartialEq)]
enum S {
    Atom(String),
    List(Vec<S>),
}

fn parse(src: &str) -> Result<S, String> {
    let toks: Vec<String> = src
        .replace('(', " ( ")
        .replace(')', " ) ")
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let mut pos = 0;
    let s = parse_at(&toks, &mut pos)?;
    if pos != toks.len() {
        return Err(format!("trailing tokens after position {pos}"));
    }
    Ok(s)
}

fn parse_at(t: &[String], pos: &mut usize) -> Result<S, String> {
    match t.get(*pos).map(String::as_str) {
        None => Err("unexpected end of input".into()),
        Some(")") => Err(format!("unbalanced ')' at {pos}")),
        Some("(") => {
            *pos += 1;
            let mut items = Vec::new();
            loop {
                match t.get(*pos).map(String::as_str) {
                    None => return Err("unclosed '('".into()),
                    Some(")") => {
                        *pos += 1;
                        return Ok(S::List(items));
                    }
                    _ => items.push(parse_at(t, pos)?),
                }
            }
        }
        Some(a) => {
            *pos += 1;
            Ok(S::Atom(a.to_string()))
        }
    }
}

fn head(s: &S) -> Option<&str> {
    match s {
        S::List(v) => match v.first() {
            Some(S::Atom(a)) => Some(a),
            _ => None,
        },
        _ => None,
    }
}

fn items(s: &S) -> &[S] {
    match s {
        S::List(v) => v,
        _ => &[],
    }
}

fn atom(s: &S) -> Option<&str> {
    match s {
        S::Atom(a) => Some(a),
        _ => None,
    }
}

/// Parse a typed list `a b - t c - u` into (name,type) pairs; untyped -> "object".
fn typed(v: &[S]) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let a = atom(&v[i]).ok_or("nested list in typed list")?;
        if a == "-" {
            let ty = v.get(i + 1).and_then(atom).ok_or("'-' without type")?;
            for p in pending.drain(..) {
                out.push((p, ty.to_string()));
            }
            i += 2;
        } else {
            pending.push(a.to_string());
            i += 1;
        }
    }
    for p in pending {
        out.push((p, "object".into()));
    }
    Ok(out)
}

struct Dom {
    name: String,
    types: Vec<String>,
    preds: Vec<(String, usize)>,
    durative: usize,
    plain: usize,
}

fn check_atoms(
    s: &S,
    preds: &[(String, usize)],
    scope: &[String],
    objects: &[String],
    ctx: &str,
) -> Result<(), String> {
    match head(s) {
        Some("and") => {
            for c in &items(s)[1..] {
                check_atoms(c, preds, scope, objects, ctx)?;
            }
            Ok(())
        }
        Some("not") => {
            if items(s).len() != 2 {
                return Err(format!("{ctx}: `not` arity"));
            }
            check_atoms(&items(s)[1], preds, scope, objects, ctx)
        }
        // A timed wrapper is `(at start|end <formula-list>)`; predicate terms are atoms, so a
        // user predicate that happens to be named `at` (e.g. `(at ?t ?l)`) is not a wrapper.
        Some("at") if matches!(items(s).get(2), Some(S::List(_))) => {
            let v = items(s);
            let when = v
                .get(1)
                .and_then(atom)
                .ok_or(format!("{ctx}: malformed timed condition"))?;
            if v.len() != 3 || (when != "start" && when != "end") {
                return Err(format!("{ctx}: malformed timed condition"));
            }
            check_atoms(&v[2], preds, scope, objects, ctx)
        }
        Some(p) => {
            let (_, n) = preds
                .iter()
                .find(|(q, _)| q == p)
                .ok_or(format!("{ctx}: undeclared predicate {p}"))?;
            let args = &items(s)[1..];
            if args.len() != *n {
                return Err(format!("{ctx}: {p} arity {} != {n}", args.len()));
            }
            for a in args {
                let a = atom(a).ok_or(format!("{ctx}: nested term"))?;
                if let Some(v) = a.strip_prefix('?') {
                    if !scope.iter().any(|x| x == v) {
                        return Err(format!("{ctx}: variable ?{v} out of scope"));
                    }
                } else if !objects.iter().any(|o| o == a) {
                    return Err(format!("{ctx}: unknown object {a}"));
                }
            }
            Ok(())
        }
        None => Err(format!("{ctx}: formula is not a list headed by an atom")),
    }
}

fn validate_domain(text: &str, objects: &[String]) -> Result<Dom, String> {
    let root = parse(text)?;
    let v = items(&root);
    if head(&root) != Some("define") || v.len() < 2 {
        return Err("not a (define ...) form".into());
    }
    if head(&v[1]) != Some("domain") || items(&v[1]).len() != 2 {
        return Err("missing (domain name)".into());
    }
    let name = atom(&items(&v[1])[1]).ok_or("domain name")?.to_string();
    let mut types = vec!["object".to_string()];
    let mut preds: Vec<(String, usize)> = Vec::new();
    let mut seen_reqs: Vec<String> = Vec::new();
    for sec in &v[2..] {
        if head(sec) == Some(":requirements") {
            seen_reqs = items(sec)[1..]
                .iter()
                .filter_map(atom)
                .map(str::to_string)
                .collect();
        }
        if head(sec) == Some(":types") {
            for (n, p) in typed(&items(sec)[1..])? {
                if !types.contains(&p) {
                    return Err(format!("type {n} has undeclared parent {p}"));
                }
                types.push(n);
            }
        }
        if head(sec) == Some(":predicates") {
            for p in &items(sec)[1..] {
                let pv = items(p);
                let pn = pv.first().and_then(atom).ok_or("predicate head")?;
                let args = typed(&pv[1..])?;
                for (a, t) in &args {
                    if !a.starts_with('?') {
                        return Err(format!("predicate arg {a} lacks '?'"));
                    }
                    if !types.contains(t) {
                        return Err(format!("predicate arg type {t} undeclared"));
                    }
                }
                preds.push((pn.to_string(), args.len()));
            }
        }
    }
    let (mut durative, mut plain) = (0, 0);
    for sec in &v[2..] {
        let Some(h) = head(sec) else {
            continue; // non-list section carries no action
        };
        if h != ":action" && h != ":durative-action" {
            continue;
        }
        let sv = items(sec);
        let an = sv.get(1).and_then(atom).ok_or("action name")?;
        let mut scope = Vec::new();
        let (mut has_pre, mut has_eff, mut has_dur) = (false, false, false);
        let mut k = 2;
        while k < sv.len() {
            let key = atom(&sv[k]).ok_or(format!("{an}: expected keyword"))?;
            let val = sv
                .get(k + 1)
                .ok_or(format!("{an}: keyword {key} lacks value"))?;
            match key {
                ":parameters" => {
                    for (n, t) in typed(items(val))? {
                        let bare = n
                            .strip_prefix('?')
                            .ok_or(format!("{an}: param {n} lacks '?'"))?;
                        if !types.contains(&t) {
                            return Err(format!("{an}: param type {t} undeclared"));
                        }
                        scope.push(bare.to_string());
                    }
                }
                ":duration" => {
                    has_dur = true;
                    let d = items(val);
                    if d.len() != 3 || atom(&d[1]) != Some("?duration") {
                        return Err(format!("{an}: malformed :duration"));
                    }
                    atom(&d[2])
                        .and_then(|x| x.parse::<u32>().ok())
                        .ok_or(format!("{an}: duration"))?;
                }
                ":precondition" | ":condition" => {
                    has_pre = true;
                    check_atoms(val, &preds, &scope, objects, an)?;
                }
                ":effect" => {
                    has_eff = true;
                    check_atoms(val, &preds, &scope, objects, an)?;
                }
                other => return Err(format!("{an}: unknown keyword {other}")),
            }
            k += 2;
        }
        if !has_pre || !has_eff {
            return Err(format!("{an}: missing precondition/effect"));
        }
        if h == ":durative-action" {
            if !has_dur || !seen_reqs.iter().any(|r| r == ":durative-actions") {
                return Err(format!("{an}: durative without :duration/requirement"));
            }
            durative += 1;
        } else {
            if has_dur {
                return Err(format!("{an}: plain action with :duration"));
            }
            plain += 1;
        }
    }
    Ok(Dom {
        name,
        types,
        preds,
        durative,
        plain,
    })
}

fn validate_problem(text: &str, dom: &Dom) -> Result<Vec<String>, String> {
    let root = parse(text)?;
    let v = items(&root);
    if head(&root) != Some("define") || head(&v[1]) != Some("problem") {
        return Err("not a (define (problem ..))".into());
    }
    let mut objects: Vec<String> = Vec::new();
    let mut has_domain = false;
    let (mut has_init, mut has_goal) = (false, false);
    for sec in &v[2..] {
        match head(sec) {
            Some(":domain") => {
                has_domain = atom(&items(sec)[1]) == Some(dom.name.as_str());
            }
            Some(":objects") => {
                for (n, t) in typed(&items(sec)[1..])? {
                    if !dom.types.contains(&t) {
                        return Err(format!("object {n} type {t} undeclared"));
                    }
                    objects.push(n);
                }
            }
            _ => {}
        }
    }
    if !has_domain {
        return Err("problem :domain does not name the domain".into());
    }
    for sec in &v[2..] {
        match head(sec) {
            Some(":init") => {
                has_init = true;
                for a in &items(sec)[1..] {
                    check_atoms(a, &dom.preds, &[], &objects, "init")?;
                }
            }
            Some(":goal") => {
                has_goal = true;
                check_atoms(&items(sec)[1], &dom.preds, &[], &objects, "goal")?;
            }
            _ => {}
        }
    }
    if !has_init || !has_goal {
        return Err("problem lacks :init or :goal".into());
    }
    Ok(objects)
}

fn p(n: &str, ty: &str) -> (String, String) {
    (n.to_string(), ty.to_string())
}

fn lit(pred: &str, args: &[&str], neg: bool) -> Lit {
    Lit {
        pred: pred.into(),
        args: args.iter().map(|s| s.to_string()).collect(),
        neg,
    }
}

/// Logistics-flavoured fixture: typing, negation, two-level type hierarchy, one durative action.
fn fixture() -> Model {
    Model {
        name: "logistics".into(),
        types: vec![
            TypeDecl {
                name: "place".into(),
                parent: None,
            },
            TypeDecl {
                name: "city".into(),
                parent: Some("place".into()),
            },
            TypeDecl {
                name: "truck".into(),
                parent: None,
            },
        ],
        objects: vec![
            Obj {
                name: "t1".into(),
                ty: "truck".into(),
            },
            Obj {
                name: "a".into(),
                ty: "city".into(),
            },
            Obj {
                name: "b".into(),
                ty: "city".into(),
            },
        ],
        predicates: vec![
            Pred {
                name: "at".into(),
                args: vec![p("?t", "truck"), p("?l", "place")],
            },
            Pred {
                name: "blocked".into(),
                args: vec![p("?l", "place")],
            },
            Pred {
                name: "visited".into(),
                args: vec![p("?l", "place")],
            },
        ],
        actions: vec![
            Action {
                name: "drive".into(),
                params: vec![p("t", "truck"), p("from", "place"), p("to", "place")],
                pre: vec![
                    lit("at", &["t", "from"], false),
                    lit("blocked", &["to"], true),
                ],
                eff: vec![
                    lit("at", &["t", "from"], true),
                    lit("at", &["t", "to"], false),
                    lit("visited", &["to"], false),
                ],
                duration: None,
            },
            Action {
                name: "fly".into(),
                params: vec![p("t", "truck"), p("from", "place"), p("to", "place")],
                pre: vec![lit("at", &["t", "from"], false)],
                eff: vec![
                    lit("at", &["t", "to"], false),
                    lit("at", &["t", "from"], true),
                ],
                duration: Some(7),
            },
        ],
        init: vec![lit("at", &["t1", "a"], false)],
        goal: vec![
            lit("visited", &["b"], false),
            lit("at", &["t1", "b"], false),
        ],
        ..Model::default()
    }
}

#[test]
fn domain_and_problem_validate_structurally() {
    let m = fixture();
    let d = emit_domain(&m).expect("domain");
    let pr = emit_problem(&m).expect("problem");
    let objects: Vec<String> = m.objects.iter().map(|o| o.name.clone()).collect();
    let dom = validate_domain(&d, &objects).unwrap_or_else(|e| panic!("domain invalid: {e}\n{d}"));
    assert_eq!(dom.name, "logistics");
    assert_eq!(dom.preds.len(), 3);
    assert_eq!((dom.plain, dom.durative), (1, 1));
    let objs = validate_problem(&pr, &dom).unwrap_or_else(|e| panic!("problem invalid: {e}\n{pr}"));
    assert_eq!(objs, objects);
    assert!(d.contains("(not (blocked ?to))"));
    assert!(d.contains(":duration (= ?duration 7)"));
    assert!(d.contains("(at end (at ?t ?to))"));
    assert!(d.contains(":negative-preconditions"));
}

#[test]
fn emission_is_deterministic() {
    let m = fixture();
    assert_eq!(emit_domain(&m).unwrap(), emit_domain(&m).unwrap());
    assert_eq!(emit_problem(&m).unwrap(), emit_problem(&m).unwrap());
}

#[test]
fn mutation_dropping_a_precondition_changes_domain_text() {
    let m = fixture();
    let base = emit_domain(&m).unwrap();
    let mut mutated = m.clone();
    mutated.actions[0].pre.pop();
    let after = emit_domain(&mutated).unwrap();
    assert_ne!(base, after);
    assert!(base.contains("(not (blocked ?to))"));
    assert!(!after.contains("(not (blocked ?to))"));
    // dropping the only negated precondition also drops the requirement flag
    assert!(!after.contains(":negative-preconditions"));
}

#[test]
fn validator_is_not_vacuous() {
    let m = fixture();
    let objects: Vec<String> = m.objects.iter().map(|o| o.name.clone()).collect();
    let d = emit_domain(&m).unwrap();
    // unbalanced paren
    assert!(validate_domain(&d[..d.len() - 2], &objects).is_err());
    // arity corruption
    let bad = d.replace("(at ?t ?from)", "(at ?t)");
    assert!(validate_domain(&bad, &objects).is_err());
    // out-of-scope variable
    let bad = d.replace("(blocked ?to)", "(blocked ?zzz)");
    assert!(validate_domain(&bad, &objects).is_err());
    // problem naming another domain
    let dom = validate_domain(&d, &objects).unwrap();
    let pr = emit_problem(&m)
        .unwrap()
        .replace("(:domain logistics)", "(:domain other)");
    assert!(validate_problem(&pr, &dom).is_err());
}

#[test]
fn unprojectable_input_is_a_typed_refusal() {
    let mut m = fixture();
    m.actions[0].pre.push(lit("nosuch", &["t"], false));
    assert!(matches!(emit_domain(&m), Err(DdlRefusal::Malformed { .. })));

    let mut m = fixture();
    m.actions[0].pre.push(lit("at", &["t"], false)); // arity
    assert!(matches!(emit_domain(&m), Err(DdlRefusal::Malformed { .. })));

    let mut m = fixture();
    m.actions[1].duration = Some(0);
    assert!(matches!(
        emit_domain(&m),
        Err(DdlRefusal::Unsupported { .. })
    ));

    let mut m = fixture();
    m.name = "bad name!".into();
    assert!(matches!(emit_domain(&m), Err(DdlRefusal::Malformed { .. })));

    let mut m = fixture();
    m.init.push(lit("at", &["t1", "a"], true));
    assert!(matches!(
        emit_problem(&m),
        Err(DdlRefusal::Unsupported { .. })
    ));

    let mut m = fixture();
    m.objects.push(Obj {
        name: "x".into(),
        ty: "ghost".into(),
    });
    assert!(matches!(
        emit_problem(&m),
        Err(DdlRefusal::Malformed { .. })
    ));
}

/// Real ferroplan PDDL parser (`ferroplan` crate, `examples/parse.rs`) run via cargo in the
/// ferroplan checkout. Returns (exit code, stdout, stderr).
fn ferroplan_parse(dir: &std::path::Path, file: &std::path::Path) -> (Option<i32>, String, String) {
    let o = std::process::Command::new("cargo")
        .current_dir(dir)
        .args(["run", "-q", "-p", "ferroplan", "--example", "parse", "--"])
        .arg(file)
        .output()
        .expect("spawn cargo for ferroplan parse");
    (
        o.status.code(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

#[test]
fn ferroplan_parser_accepts_emitted_files_and_rejects_corruption() {
    let dir = std::env::var("GRAPHLAW_FERROPLAN_DIR")
        .map(std::path::PathBuf::from)
        .ok()
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| std::path::PathBuf::from(h).join("ferroplan"))
        });
    let Some(dir) = dir.filter(|d| d.join("crates/ferroplan/examples/parse.rs").exists()) else {
        if std::env::var("GRAPHLAW_ALLOW_BLOCKED").as_deref() == Ok("1") {
            eprintln!(
                "[SKIP] BLOCKED(validator): ferroplan checkout with examples/parse.rs not found"
            );
            return;
        }
        panic!(
            "ferroplan checkout with crates/ferroplan/examples/parse.rs not found; set GRAPHLAW_FERROPLAN_DIR or GRAPHLAW_ALLOW_BLOCKED=1"
        );
    };
    let m = fixture();
    let tmp = std::env::temp_dir().join(format!("ddl_pddl_court_{}", std::process::id()));
    std::fs::create_dir_all(&tmp).expect("tmp dir");
    let d = tmp.join("d.pddl");
    let p = tmp.join("p.pddl");
    let bad = tmp.join("bad.pddl");
    let dom = emit_domain(&m).unwrap();
    std::fs::write(&d, &dom).unwrap();
    std::fs::write(&p, emit_problem(&m).unwrap()).unwrap();
    std::fs::write(&bad, &dom[..dom.len() - 3]).unwrap();
    let rd = ferroplan_parse(&dir, &d);
    let rp = ferroplan_parse(&dir, &p);
    let rb = ferroplan_parse(&dir, &bad);
    let _ = std::fs::remove_dir_all(&tmp);

    assert_eq!(rd.0, Some(0), "ferroplan rejected emitted domain: {}", rd.2);
    assert!(
        rd.1.contains("\u{2713} valid") && rd.1.contains("logistics"),
        "no parser success line for domain: {:?}",
        rd.1
    );
    assert!(
        rd.1.contains("1 durative"),
        "parser did not see the durative action: {:?}",
        rd.1
    );
    assert_eq!(
        rp.0,
        Some(0),
        "ferroplan rejected emitted problem: {}",
        rp.2
    );
    assert!(
        rp.1.contains("\u{2713} valid") && rp.1.contains("logistics-problem"),
        "no parser success line for problem: {:?}",
        rp.1
    );
    assert!(
        rp.1.contains("3 objects"),
        "parser did not see 3 objects: {:?}",
        rp.1
    );
    let code = rb.0.expect("parser terminated by signal");
    assert_ne!(
        code, 0,
        "ferroplan accepted a truncated domain (parser gate vacuous)"
    );
    assert!(
        !rb.1.contains("\u{2713} valid"),
        "truncated domain printed a success line: {:?}",
        rb.1
    );
}
