//! PRD-4 court: POWL emitter (`graphlaw::ddl::powl::emit`).
//!
//! Validator: the real pm4py `parse_powl_model_string`, run always-on through
//! `$HOME/.cache/graphlaw-validators/venv/bin/python` (override:
//! `GRAPHLAW_VALIDATOR_PYTHON`). A missing interpreter or pm4py panics unless
//! `GRAPHLAW_ALLOW_BLOCKED=1`, which prints `BLOCKED(validator)`.
//! An independent in-court reader additionally checks structure and edges.

use graphlaw::ddl::model::{Method, Model, Task};
use graphlaw::ddl::powl::emit;
use graphlaw::ddl::refusal::DdlRefusal;
use std::io::Write as _;
use std::process::{Command, Stdio};

fn method(name: &str, task: &str, subs: &[&str], order: &[(usize, usize)]) -> Method {
    Method {
        name: name.into(),
        task: task.into(),
        params: vec![],
        pre: vec![],
        subtasks: subs.iter().map(|s| (s.to_string(), vec![])).collect(),
        order: order.to_vec(),
    }
}

fn model(methods: Vec<Method>) -> Model {
    Model {
        name: "m".into(),
        tasks: vec![Task {
            name: "deliver".into(),
            params: vec![],
        }],
        methods,
        ..Model::default()
    }
}

fn base() -> Model {
    model(vec![method(
        "m1",
        "deliver",
        &["load", "drive", "unload"],
        &[(0, 1), (1, 2)],
    )])
}

// ---- independent reader of the PO / X / tau / label grammar (not shared with the emitter) ----
#[derive(Debug, PartialEq)]
enum Powl {
    Act(String),
    Tau,
    Xor(Vec<Powl>),
    Po(Vec<Powl>, Vec<(usize, usize)>),
}

/// Split on commas at bracket depth 0 (mirrors the reference tokenizer).
fn split_top(s: &str) -> Vec<String> {
    let (mut depth, mut cur, mut out) = (0usize, String::new(), Vec::new());
    for ch in s.chars() {
        match ch {
            '(' | '{' => {
                depth += 1;
                cur.push(ch);
            }
            ')' | '}' => {
                depth = depth.saturating_sub(1);
                cur.push(ch);
            }
            ',' if depth == 0 => {
                if !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Content of `key{ ... }` found at or after `from`, with balanced braces; returns (content, end).
fn braced(s: &str, key: &str, from: usize) -> Result<(String, usize), String> {
    let at = s[from..].find(key).ok_or(format!("missing {key}"))? + from + key.len();
    let mut depth = 1usize;
    for (i, ch) in s[at..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Ok((s[at..at + i].to_string(), at + i + 1));
                }
            }
            _ => {}
        }
    }
    Err(format!("unbalanced {key}"))
}

fn parse(s: &str) -> Result<Powl, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("empty".into());
    }
    if s.starts_with("PO=(") {
        if !s.ends_with(')') {
            return Err("PO not closed".into());
        }
        let (nodes, after) = braced(s, "nodes={", 0)?;
        let (order, _) = braced(s, "order={", after)?;
        let toks = split_top(&nodes);
        let kids = toks
            .iter()
            .map(|t| parse(t))
            .collect::<Result<Vec<_>, _>>()?;
        let mut edges = Vec::new();
        for e in split_top(&order) {
            let (a, b) = e.split_once("-->").ok_or(format!("bad edge {e}"))?;
            let idx = |x: &str| {
                toks.iter()
                    .position(|t| t == x.trim())
                    .ok_or(format!("edge endpoint {x} not in nodes"))
            };
            edges.push((idx(a)?, idx(b)?));
        }
        return Ok(Powl::Po(kids, edges));
    }
    if let Some(rest) = s.strip_prefix("X (") {
        let inner = rest.strip_suffix(')').ok_or("X not closed")?;
        let kids = split_top(inner)
            .iter()
            .map(|t| parse(t))
            .collect::<Result<Vec<_>, _>>()?;
        if kids.len() < 2 {
            return Err("X needs >= 2 children".into());
        }
        return Ok(Powl::Xor(kids));
    }
    if s == "tau" {
        return Ok(Powl::Tau);
    }
    if let Some(l) = s.strip_prefix('\'').and_then(|r| r.strip_suffix('\''))
        && !l.is_empty()
        && l.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Ok(Powl::Act(l.to_string()));
    }
    Err(format!("bad label {s}"))
}

fn has_cycle(n: usize, e: &[(usize, usize)]) -> bool {
    let mut indeg = vec![0; n];
    for &(_, b) in e {
        indeg[b] += 1;
    }
    let mut st: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut seen = 0;
    while let Some(v) = st.pop() {
        seen += 1;
        for &(a, b) in e {
            if a == v {
                indeg[b] -= 1;
                if indeg[b] == 0 {
                    st.push(b);
                }
            }
        }
    }
    seen != n
}

#[test]
fn independent_parser_recovers_structure_and_edges() {
    let m = base();
    let p = parse(&emit(&m).unwrap()).expect("parse");
    match p {
        Powl::Po(k, e) => {
            assert_eq!(k.len(), 3);
            assert_eq!(e, m.methods[0].order);
            let cyclic = has_cycle(k.len(), &e);
            assert!(!cyclic, "emitted order must be acyclic: {e:?}");
            // Positive control: the in-court cycle detector must be able to say yes.
            let planted = [(0usize, 1usize), (1, 2), (2, 0)];
            let planted_cyclic = has_cycle(3, &planted);
            assert!(planted_cyclic, "planted 3-cycle must be detected");
            let planted_self = [(0usize, 0usize)];
            let self_cyclic = has_cycle(1, &planted_self);
            assert!(self_cyclic, "planted self-loop must be detected");
        }
        other => panic!("{other:?}"),
    }
    let two = model(vec![
        method("a", "deliver", &["x", "y"], &[(0, 1)]),
        method("b", "deliver", &["z"], &[]),
    ]);
    match parse(&emit(&two).unwrap()).expect("parse") {
        Powl::Xor(k) => assert_eq!(k.len(), 2),
        other => panic!("{other:?}"),
    }
    assert!(parse("PO=(nodes={'a', 'b'}, order={'a'-->'c'})").is_err());
    // mutation: dropping an edge is visible to the independent parser
    let mut cut = base();
    cut.methods[0].order.pop();
    match parse(&emit(&cut).unwrap()).unwrap() {
        Powl::Po(_, e) => assert_eq!(e.len(), 1),
        other => panic!("{other:?}"),
    }
}

#[test]
fn independent_parser_handles_multi_task_root_and_tau() {
    let mut m = base();
    m.tasks.push(Task {
        name: "idle".into(),
        params: vec![],
    });
    m.methods.push(method("m2", "idle", &[], &[]));
    match parse(&emit(&m).unwrap()).expect("parse") {
        Powl::Po(k, e) => {
            assert_eq!(k.len(), 2);
            assert!(e.is_empty());
            assert_eq!(k[1], Powl::Tau);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn emits_pm4py_partial_order() {
    let s = emit(&base()).expect("emit");
    assert_eq!(
        s,
        "PO=(nodes={'load', 'drive', 'unload'}, order={'load'-->'drive', 'drive'-->'unload'})"
    );
}

#[test]
fn two_methods_become_exclusive_choice() {
    let m = model(vec![
        method("a", "deliver", &["x", "y"], &[(0, 1)]),
        method("b", "deliver", &["z"], &[]),
    ]);
    let s = emit(&m).expect("emit");
    assert_eq!(
        s,
        "X (PO=(nodes={'x', 'y'}, order={'x'-->'y'}), PO=(nodes={'z'}, order={}))"
    );
}

#[test]
fn deterministic_across_runs() {
    assert_eq!(emit(&base()).unwrap(), emit(&base()).unwrap());
}

#[test]
fn mutation_removing_order_edge_changes_output() {
    let full = emit(&base()).unwrap();
    let mut m = base();
    m.methods[0].order.pop();
    let cut = emit(&m).unwrap();
    assert_ne!(full, cut);
    assert_eq!(full.matches("-->").count(), 2);
    assert_eq!(cut.matches("-->").count(), 1);
}

#[test]
fn duplicate_subtask_labels_are_made_addressable() {
    let m = model(vec![method("m", "deliver", &["a", "a"], &[(0, 1)])]);
    let s = emit(&m).unwrap();
    assert_eq!(s, "PO=(nodes={'a', 'a_1'}, order={'a'-->'a_1'})");
}

#[test]
fn cyclic_order_is_typed_refusal() {
    let m = model(vec![method("m", "deliver", &["a", "b"], &[(0, 1), (1, 0)])]);
    assert!(matches!(emit(&m), Err(DdlRefusal::Malformed { .. })));
}

#[test]
fn out_of_range_edge_and_bad_label_are_typed_refusals() {
    let r = emit(&model(vec![method("m", "deliver", &["a"], &[(0, 3)])]));
    assert!(matches!(r, Err(DdlRefusal::Malformed { .. })));
    for bad in ["a,b", "tau"] {
        let r = emit(&model(vec![method("m", "deliver", &[bad], &[])]));
        assert!(matches!(r, Err(DdlRefusal::Unsupported { .. })), "{bad}");
    }
}

#[test]
fn undeclared_task_and_empty_model_are_refused() {
    let r = emit(&model(vec![method("m", "ghost", &["a"], &[])]));
    assert!(matches!(r, Err(DdlRefusal::Malformed { .. })));
    assert!(matches!(
        emit(&Model::default()),
        Err(DdlRefusal::Malformed { .. })
    ));
}

/// Real pm4py `parse_powl_model_string`; prints `str(model)` (its canonical repr) on stdout.
const PY: &str = "import sys\nfrom pm4py.objects.powl.parser import parse_powl_model_string as p\nm = p(sys.stdin.read())\nprint(str(m))\n";

fn python() -> String {
    std::env::var("GRAPHLAW_VALIDATOR_PYTHON").unwrap_or_else(|_| {
        let home = std::env::var("HOME").expect("HOME must be set to locate the validator venv");
        format!("{home}/.cache/graphlaw-validators/venv/bin/python")
    })
}

/// Ok(str(parsed)) when pm4py parses; Err(stderr) when it rejects. Panics when the
/// interpreter/pm4py is missing unless GRAPHLAW_ALLOW_BLOCKED=1 (then Ok(None)).
fn real_parse(text: &str) -> Result<Option<String>, String> {
    let py = python();
    let spawned = Command::new(&py)
        .args(["-c", PY])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            if std::env::var("GRAPHLAW_ALLOW_BLOCKED").as_deref() == Ok("1") {
                eprintln!("BLOCKED(validator): cannot spawn {py}: {e}");
                return Ok(None);
            }
            panic!(
                "validator interpreter missing ({py}): {e}; set GRAPHLAW_ALLOW_BLOCKED=1 to permit BLOCKED"
            );
        }
    };
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(text.as_bytes())
        .expect("write");
    let out = child.wait_with_output().expect("wait");
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    if !out.status.success() {
        if err.contains("ModuleNotFoundError") || err.contains("No module named") {
            if std::env::var("GRAPHLAW_ALLOW_BLOCKED").as_deref() == Ok("1") {
                eprintln!("BLOCKED(validator): pm4py missing");
                return Ok(None);
            }
            panic!("pm4py missing in {py}: {err}");
        }
        return Err(err);
    }
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    // pm4py prints a banner on import; the model repr is the last non-empty line.
    Ok(stdout
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string()))
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '\'')
        .collect()
}

fn corpus() -> Vec<Model> {
    let mut multi = base();
    multi.tasks.push(Task {
        name: "idle".into(),
        params: vec![],
    });
    multi.methods.push(method("m2", "idle", &[], &[]));
    vec![
        base(),
        model(vec![
            method("a", "deliver", &["x", "y"], &[(0, 1)]),
            method("b", "deliver", &["z"], &[]),
        ]),
        model(vec![method("m", "deliver", &["a", "a"], &[(0, 1)])]),
        model(vec![method(
            "m",
            "deliver",
            &["a", "ab", "Xray", "taut", "POx"],
            &[(1, 0), (2, 3), (3, 4)],
        )]),
        model(vec![method("m", "deliver", &["a", "b", "c"], &[])]),
        multi,
        model(vec![]),
    ]
}

#[test]
fn real_pm4py_accepts_and_round_trips_every_emission() {
    for m in corpus() {
        let text = emit(&m).expect("emit");
        match real_parse(&text) {
            Err(e) => panic!("pm4py rejected `{text}`: {e}"),
            Ok(None) => return, // BLOCKED(validator), explicitly allowed
            Ok(Some(repr)) => {
                // pm4py's canonical str() must carry the same node set and edges as the
                // emission (quotes and whitespace are presentation only).
                assert_eq!(
                    norm(&repr),
                    norm(&text),
                    "pm4py repr diverges from emission `{text}`"
                );
            }
        }
    }
}

#[test]
fn real_pm4py_edge_mutation_is_visible() {
    let full = emit(&base()).unwrap();
    let mut m = base();
    m.methods[0].order.pop();
    let cut = emit(&m).unwrap();
    let (a, b) = (real_parse(&full).unwrap(), real_parse(&cut).unwrap());
    if let (Some(a), Some(b)) = (a, b) {
        assert_ne!(a, b);
        assert_eq!(a.matches("-->").count(), 2);
        assert_eq!(b.matches("-->").count(), 1);
    }
}

#[test]
fn real_pm4py_rejects_corrupted_text() {
    // An XOR with a single child violates "choice of at least 2 submodels".
    let corrupted = "X ('only')";
    if let Ok(Some(r)) = real_parse(corrupted) {
        panic!("pm4py accepted corrupted text, repr `{r}`")
    }
    // Control: the same grammar position with two children is accepted.
    if let Ok(Some(r)) = real_parse("X ('a', 'b')") {
        assert!(norm(&r).contains("X("));
    }
}
