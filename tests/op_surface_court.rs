//! Op-surface coverage compiler (KD-register style, feature `abi`).
//!
//! For every op in `graphlaw::registry::OPS` the matrix has five cells:
//! authority mapping, positive example, negative example, test mention,
//! refusal-kinds list. Each cell is PASS, a registered divergence (explicit
//! allowlist below, each with a reason), or loudly MISSING (court fails).
//! A registered divergence whose cell actually passes is STALE and also fails,
//! so the allowlist cannot silently rot. The audit is a pure function over
//! its inputs, so the flip tests feed it mutated inputs (an op that lost its
//! examples, a test corpus without the op) and assert MISSING appears.
#![cfg(feature = "abi")]

use std::collections::BTreeSet;
use std::path::Path;

use graphlaw::abi::call_json;
use graphlaw::registry::{self, HIDDEN_OPS, OPS};
use serde_json::Value;

/// Primary owning authority per op (must name an entry of
/// `graphlaw::BACKEND_AUTHORITIES`). `law` spans several engines; the primary
/// is the RDF store authority, the per-step authority lives in `LAW_STEPS`.
const OP_AUTHORITY: &[(&str, &str)] = &[
    ("capabilities", "purrdf"),
    ("sniff", "purrdf"),
    ("parse", "purrdf"),
    ("convert", "purrdf"),
    ("canonical", "purrdf"),
    ("sparql", "purrdf::sparql"),
    ("shacl", "purrdf::shapes"),
    ("shex", "purrdf::shex"),
    ("n3", "purrdf::n3"),
    ("entail", "purrdf::entail"),
    ("datalog", "purrdf::datalog"),
    ("hooks", "purrdf::sparql"),
    ("law", "purrdf"),
    ("policy", "purrdf"),
    ("carrier_project", "purrdf"),
    ("carrier_decode", "purrdf"),
    ("columnar_project", "purrdf-columnar"),
    ("columnar_read", "purrdf-columnar"),
    ("describe", "purrdf"),
    ("dataset_statistics", "purrdf"),
    ("sssom_parse", "purrdf"),
    ("sssom_serialize", "purrdf"),
    ("imports_closure", "purrdf"),
    ("iri", "purrdf"),
    ("datalog_evidence", "purrdf::datalog"),
    ("datalog_check", "purrdf::datalog"),
    ("datalog_strata", "purrdf::datalog"),
    ("n3_prove", "purrdf::n3"),
    ("n3_check", "purrdf::n3"),
    ("entail_report", "purrdf::entail"),
    ("reason_check", "purrdf::entail"),
    ("entail_explain", "purrdf::entail"),
    ("shapes_lint", "purrdf::shapes"),
    ("shapes_profile", "purrdf::shapes"),
    ("shapes_rules", "purrdf::shapes"),
    ("shapes_compile", "purrdf::shapes"),
    ("shapes_emit", "purrdf::shapes"),
    ("shapes_import", "purrdf::shapes"),
    ("sparql_update", "purrdf::sparql"),
];

/// Registered divergences: (op, cell, reason). Cells: authority, positive,
/// negative, tests, refusal_kinds.
const DIVERGENCES: &[(&str, &str, &str)] = &[(
    "capabilities",
    "negative",
    "takes no request fields and is total; its only refusals are request-size \
     and resource limits, exercised through the shared limit courts",
)];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Missing {
    op: String,
    cell: &'static str,
    detail: String,
}

struct OpFacts {
    name: String,
    refusal_kinds: usize,
}

fn is_negative(ex: &Value) -> bool {
    ex["outcome"].as_str().is_some_and(|o| o != "ok") || ex["refusal_kind"].is_string()
}

fn is_positive(ex: &Value) -> bool {
    ex["outcome"].as_str() == Some("ok")
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Raw cell failures (before the divergence allowlist is applied).
fn audit(
    ops: &[OpFacts],
    authority_map: &[(&str, &str)],
    known_authorities: &BTreeSet<String>,
    examples: &[Value],
    corpus: &[(String, String)],
) -> Vec<Missing> {
    let mut out = Vec::new();
    let mut miss = |op: &str, cell: &'static str, detail: String| {
        out.push(Missing {
            op: op.into(),
            cell,
            detail,
        });
    };
    for op in ops {
        match authority_map.iter().find(|(n, _)| *n == op.name) {
            None => miss(&op.name, "authority", "no authority mapping row".into()),
            Some((_, a)) if !known_authorities.contains(*a) => miss(
                &op.name,
                "authority",
                format!("`{a}` is not in BACKEND_AUTHORITIES"),
            ),
            Some(_) => {}
        }
        let mine: Vec<&Value> = examples
            .iter()
            .filter(|e| e["op"] == op.name.as_str())
            .collect();
        if !mine.iter().any(|e| is_positive(e)) {
            miss(&op.name, "positive", "no positive op-example".into());
        }
        if !mine.iter().any(|e| is_negative(e)) {
            miss(&op.name, "negative", "no negative op-example".into());
        }
        let wire = format!("\"op\":\"{}\"", op.name);
        let file_stem = format!("op_{}_court", op.name);
        let mentioned = corpus
            .iter()
            .any(|(file, text)| file.contains(&file_stem) || squash(text).contains(&wire));
        if !mentioned {
            miss(&op.name, "tests", "no tests/*.rs mentions the op".into());
        }
        if op.refusal_kinds == 0 {
            miss(&op.name, "refusal_kinds", "empty refusal-kinds list".into());
        }
    }
    out
}

/// Apply the allowlist: returns (loud MISSING, STALE divergences).
fn classify(raw: &[Missing], ops: &[OpFacts]) -> (Vec<Missing>, Vec<String>) {
    let missing: Vec<Missing> = raw
        .iter()
        .filter(|m| {
            !DIVERGENCES
                .iter()
                .any(|(o, c, _)| *o == m.op && *c == m.cell)
        })
        .cloned()
        .collect();
    let stale: Vec<String> = DIVERGENCES
        .iter()
        .filter(|(o, c, _)| {
            let known = ops.iter().any(|op| op.name == *o);
            !known || !raw.iter().any(|m| m.op == *o && m.cell == *c)
        })
        .map(|(o, c, _)| format!("{o}.{c}"))
        .collect();
    (missing, stale)
}

fn live_ops() -> Vec<OpFacts> {
    OPS.iter()
        .map(|o| OpFacts {
            name: o.name.into(),
            refusal_kinds: o.refusal_kinds.len(),
        })
        .collect()
}

fn known_authorities() -> BTreeSet<String> {
    graphlaw::BACKEND_AUTHORITIES
        .iter()
        .map(|a| a.authority.to_string())
        .collect()
}

fn load_examples() -> Vec<Value> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("registry/op-examples.json");
    let text =
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("MISSING {}: {e}", p.display()));
    let doc: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("bad JSON: {e}"));
    doc["examples"]
        .as_array()
        .unwrap_or_else(|| panic!("op-examples.json has no `examples` array"))
        .clone()
}

fn load_corpus() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("read tests/: {e}")) {
        let path = entry.unwrap_or_else(|e| panic!("dir entry: {e}")).path();
        if path.extension().is_some_and(|x| x == "rs")
            && path.file_name().is_some_and(|n| n != "op_surface_court.rs")
        {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            out.push((
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                text,
            ));
        }
    }
    out
}

#[test]
fn every_op_cell_is_pass_or_registered_divergence() {
    let ops = live_ops();
    let raw = audit(
        &ops,
        OP_AUTHORITY,
        &known_authorities(),
        &load_examples(),
        &load_corpus(),
    );
    let (missing, stale) = classify(&raw, &ops);
    assert!(missing.is_empty(), "MISSING cells: {missing:#?}");
    assert!(
        stale.is_empty(),
        "STALE divergences (cell now passes or op gone): {stale:?}"
    );
}

#[test]
fn divergences_carry_reasons_and_name_real_cells() {
    const CELLS: &[&str] = &[
        "authority",
        "positive",
        "negative",
        "tests",
        "refusal_kinds",
    ];
    for (op, cell, reason) in DIVERGENCES {
        assert!(CELLS.contains(cell), "unknown cell `{cell}` for {op}");
        assert!(
            reason.len() > 20,
            "divergence {op}.{cell} needs a real reason"
        );
    }
}

#[test]
fn registry_ops_match_capabilities_response_and_hidden_ops_are_outside() {
    let caps = call_json(&serde_json::json!({"op": "capabilities"}));
    let wire: Vec<&str> = caps["ops"]
        .as_array()
        .unwrap_or_else(|| panic!("capabilities.ops missing: {caps}"))
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(wire, registry::op_names());
    for h in HIDDEN_OPS {
        assert!(
            !wire.contains(&h.name),
            "hidden op {} is advertised",
            h.name
        );
    }
}

#[test]
fn every_example_op_is_a_registered_op() {
    let names: BTreeSet<&str> = OPS.iter().map(|o| o.name).collect();
    for ex in load_examples() {
        let op = ex["op"]
            .as_str()
            .unwrap_or_else(|| panic!("example without op: {ex}"));
        assert!(
            names.contains(op),
            "example `{}` targets unregistered op `{op}`",
            ex["id"]
        );
    }
}

#[test]
fn example_ids_are_unique_and_outcomes_are_self_consistent() {
    let mut seen = BTreeSet::new();
    for ex in load_examples() {
        let id = ex["id"]
            .as_str()
            .unwrap_or_else(|| panic!("example without id: {ex}"))
            .to_string();
        assert!(seen.insert(id.clone()), "duplicate example id `{id}`");
        assert_eq!(
            ex["request"]["op"], ex["op"],
            "example `{id}`: request.op disagrees with op"
        );
        match ex["outcome"].as_str() {
            Some("ok") => assert!(
                ex["refusal_kind"].is_null() && ex["refusal_code"].is_null(),
                "example `{id}`: ok outcome carries a refusal"
            ),
            Some(_) => assert!(
                ex["refusal_kind"].is_string() || ex["refusal_code"].is_string(),
                "example `{id}`: refused outcome names no kind or code"
            ),
            None => panic!("example `{id}` has no outcome"),
        }
    }
}

/// Replay every registered example against the live dispatcher: the recorded
/// outcome and refusal kind must be what the op actually returns.
#[test]
fn every_example_replays_to_its_recorded_outcome_and_kind() {
    let mut failures = Vec::new();
    for ex in load_examples() {
        let id = ex["id"].as_str().unwrap_or("?").to_string();
        if ex["refusal_code"].is_string() {
            // Lease/receipt-gated refusals depend on dispatcher state, not request alone.
            continue;
        }
        let got = call_json(&ex["request"]);
        let want_ok = ex["outcome"].as_str() == Some("ok");
        if (got["ok"] == true) != want_ok {
            failures.push(format!("{id}: want ok={want_ok}, got {got}"));
            continue;
        }
        if let Some(kind) = ex["refusal_kind"].as_str()
            && got["error"]["kind"] != kind
        {
            failures.push(format!("{id}: want kind {kind}, got {got}"));
        }
    }
    assert!(failures.is_empty(), "example drift: {failures:#?}");
}

#[test]
fn flip_planted_wrong_kind_is_caught_by_replay_comparison() {
    // Negative control: the sniff html example refuses NotSemanticContent; a
    // planted different kind must not equal the live response.
    let ex = load_examples()
        .into_iter()
        .find(|e| e["id"] == "sniff.html-refused")
        .unwrap_or_else(|| panic!("sniff.html-refused example missing"));
    let got = call_json(&ex["request"]);
    assert_eq!(got["ok"], false, "{got}");
    assert_eq!(got["error"]["kind"], "NotSemanticContent", "{got}");
    assert_ne!(got["error"]["kind"], "Unsupported");
}

// ---- flip courts: each mutation must surface a loud MISSING ----

fn cells_for(raw: &[Missing], op: &str) -> Vec<&'static str> {
    raw.iter().filter(|m| m.op == op).map(|m| m.cell).collect()
}

#[test]
fn flip_op_losing_its_examples_goes_missing() {
    let ops = live_ops();
    let all = load_examples();
    let victim = "sniff";
    let kept: Vec<Value> = all.iter().filter(|e| e["op"] != victim).cloned().collect();
    assert!(kept.len() < all.len(), "victim had no examples to drop");
    let raw = audit(
        &ops,
        OP_AUTHORITY,
        &known_authorities(),
        &kept,
        &load_corpus(),
    );
    let (missing, _) = classify(&raw, &ops);
    let cells = cells_for(&missing, victim);
    assert!(
        cells.contains(&"positive") && cells.contains(&"negative"),
        "got {cells:?}"
    );
}

#[test]
fn flip_op_losing_only_its_negative_goes_missing() {
    let ops = live_ops();
    let kept: Vec<Value> = load_examples()
        .into_iter()
        .filter(|e| !(e["op"] == "parse" && is_negative(e)))
        .collect();
    let raw = audit(
        &ops,
        OP_AUTHORITY,
        &known_authorities(),
        &kept,
        &load_corpus(),
    );
    let (missing, _) = classify(&raw, &ops);
    assert_eq!(cells_for(&missing, "parse"), vec!["negative"]);
}

#[test]
fn flip_op_without_authority_row_or_with_unknown_authority_goes_missing() {
    let ops = live_ops();
    let without: Vec<(&str, &str)> = OP_AUTHORITY
        .iter()
        .copied()
        .filter(|(n, _)| *n != "shex")
        .collect();
    let raw = audit(
        &ops,
        &without,
        &known_authorities(),
        &load_examples(),
        &load_corpus(),
    );
    assert!(cells_for(&raw, "shex").contains(&"authority"));
    let bogus: Vec<(&str, &str)> = OP_AUTHORITY
        .iter()
        .map(|(n, a)| {
            if *n == "shex" {
                (*n, "not-an-authority")
            } else {
                (*n, *a)
            }
        })
        .collect();
    let raw = audit(
        &ops,
        &bogus,
        &known_authorities(),
        &load_examples(),
        &load_corpus(),
    );
    assert!(cells_for(&raw, "shex").contains(&"authority"));
}

#[test]
fn flip_op_absent_from_test_corpus_goes_missing() {
    let ops = live_ops();
    let corpus: Vec<(String, String)> = Vec::new();
    let raw = audit(
        &ops,
        OP_AUTHORITY,
        &known_authorities(),
        &load_examples(),
        &corpus,
    );
    assert!(cells_for(&raw, "policy").contains(&"tests"));
}

#[test]
fn flip_empty_refusal_kinds_goes_missing() {
    let ops = vec![OpFacts {
        name: "parse".into(),
        refusal_kinds: 0,
    }];
    let raw = audit(
        &ops,
        OP_AUTHORITY,
        &known_authorities(),
        &load_examples(),
        &load_corpus(),
    );
    assert!(cells_for(&raw, "parse").contains(&"refusal_kinds"));
}

#[test]
fn flip_new_unmapped_op_is_loudly_missing_everywhere() {
    let mut ops = live_ops();
    ops.push(OpFacts {
        name: "zz_new_op".into(),
        refusal_kinds: 0,
    });
    let raw = audit(
        &ops,
        OP_AUTHORITY,
        &known_authorities(),
        &load_examples(),
        &load_corpus(),
    );
    let (missing, _) = classify(&raw, &ops);
    let mut cells = cells_for(&missing, "zz_new_op");
    cells.sort_unstable();
    assert_eq!(
        cells,
        vec![
            "authority",
            "negative",
            "positive",
            "refusal_kinds",
            "tests"
        ]
    );
}

// ---- wave-4 strengthening: exact typed codes, uniqueness, planted violations ----

#[test]
fn op_names_authority_rows_and_registry_are_unique_and_exact() {
    let names: Vec<&str> = OPS.iter().map(|o| o.name).collect();
    let uniq: BTreeSet<&str> = names.iter().copied().collect();
    assert_eq!(uniq.len(), names.len(), "duplicate op names: {names:?}");
    let rows: Vec<&str> = OP_AUTHORITY.iter().map(|(n, _)| *n).collect();
    let row_set: BTreeSet<&str> = rows.iter().copied().collect();
    assert_eq!(row_set.len(), rows.len(), "duplicate authority rows");
    // No orphan rows and no unmapped ops: the sets are equal.
    assert_eq!(row_set, uniq, "authority map and OPS disagree");
}

#[test]
fn every_op_refusal_kind_is_a_known_typed_kind() {
    let known: BTreeSet<&str> = registry::REFUSAL_KINDS.iter().copied().collect();
    for op in OPS {
        let kinds: BTreeSet<&str> = op.refusal_kinds.iter().copied().collect();
        assert_eq!(
            kinds.len(),
            op.refusal_kinds.len(),
            "op {} lists a duplicate refusal kind",
            op.name
        );
        for k in op.refusal_kinds {
            assert!(
                known.contains(k),
                "op {} declares unknown refusal kind `{k}`",
                op.name
            );
        }
    }
}

#[test]
fn every_negative_example_names_a_kind_its_op_declares() {
    for ex in load_examples().iter().filter(|e| is_negative(e)) {
        let op_name = ex["op"].as_str().unwrap_or_else(|| panic!("no op: {ex}"));
        let kind = ex["refusal_kind"]
            .as_str()
            .unwrap_or_else(|| panic!("negative example without refusal_kind: {ex}"));
        let op = OPS
            .iter()
            .find(|o| o.name == op_name)
            .unwrap_or_else(|| panic!("unregistered op in {ex}"));
        assert!(
            op.refusal_kinds.contains(&kind),
            "example {} refuses `{kind}` but op {op_name} declares {:?}",
            ex["id"],
            op.refusal_kinds
        );
    }
}

#[test]
fn flip_planted_undeclared_refusal_kind_is_caught() {
    // Planted violation: a negative example whose kind the op does not declare
    // must be detected by the same predicate the court above applies.
    let planted = serde_json::json!(
        {"op": "capabilities", "outcome": "refused", "refusal_kind": "NoSuchKind"}
    );
    assert!(is_negative(&planted));
    let op = OPS
        .iter()
        .find(|o| o.name == "capabilities")
        .unwrap_or_else(|| panic!("capabilities not registered"));
    assert!(!op.refusal_kinds.contains(&"NoSuchKind"));
}

#[test]
fn unknown_op_is_refused_with_a_registered_typed_kind() {
    let v = call_json(&serde_json::json!({"op": "zz_not_an_op"}));
    let kind = v["error"]["kind"]
        .as_str()
        .unwrap_or_else(|| panic!("unknown op produced no typed error: {v}"));
    assert!(
        registry::REFUSAL_KINDS.contains(&kind),
        "unknown op refused with untyped kind `{kind}`: {v}"
    );
}

#[test]
fn hidden_ops_never_collide_with_registered_names() {
    let names: BTreeSet<&str> = OPS.iter().map(|o| o.name).collect();
    for h in HIDDEN_OPS {
        assert!(!names.contains(h.name), "hidden op {} also in OPS", h.name);
    }
}

#[test]
fn flip_stale_divergence_is_detected_when_cell_passes() {
    // Give capabilities a negative example: its registered divergence must go STALE.
    let ops = live_ops();
    let mut ex = load_examples();
    ex.push(serde_json::json!({"op": "capabilities", "outcome": "refused", "refusal_kind": "Unsupported"}));
    let raw = audit(
        &ops,
        OP_AUTHORITY,
        &known_authorities(),
        &ex,
        &load_corpus(),
    );
    let (_, stale) = classify(&raw, &ops);
    assert!(
        stale.contains(&"capabilities.negative".to_string()),
        "got {stale:?}"
    );
}
