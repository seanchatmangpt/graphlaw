//! Court: the sjira GENESIS.ttl canonical graph, validated on disk against the
//! sjira genesis constitution SHACL (RFC-L1BB-0000 v1.3.0 G1-G8), through the
//! crate's real SHACL validation path.
//!
//! Pinned APIs (X8 inventory, this session):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs:423); the
//!   `"shacl"` op routes to `op_shacl` (src/abi/ops/query_engines.rs:214),
//!   which is `pub(in crate::abi)` — ABI-reachable only. The op is therefore
//!   the crate-public seam this court pins (same seam as
//!   tests/kh_hooks_rules_test.rs and tests/datalog_bounds_court.rs).
//! - Inside op_shacl: `crate::shacl_guard::check_shape_limits_with_base`
//!   (guard pre-check) -> `crate::law::parse_shapes_selecting_recursion`
//!   (src/law.rs:119, pub(crate) — second seam) ->
//!   `crate::shacl::engine::validate_dataset` (re-export of
//!   `purrdf::shapes::engine`, src/lib.rs:138).
//!
//! Chicago-style: real files from disk, real validator, zero mocks.
//!
//! Refusal-code mapping (0xE302): graphlaw carries NO 0xE302 constant (grep of
//! src/ is empty). The closed-world SHACL hygiene code lives at the sjira
//! layer. This court asserts the detection (violation found, conforms=false)
//! and prints the mapped code as a note; the 0xE302 constant pin is deferred
//! to the sjira-side registry.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const GENESIS_TTL: &str = "/Users/sac/sjira/ontologies/genesis.ttl";
const CONSTITUTION: &str = "/Users/sac/sjira/rules/genesis/genesis_constitution.shacl.ttl";

fn read(p: &str) -> String {
    std::fs::read_to_string(p)
        .unwrap_or_else(|e| panic!("court fixture must exist on disk: {p}: {e}"))
}

fn shacl_call(data_text: &str, shapes_text: &str) -> Value {
    call_json(&json!({
        "op": "shacl",
        "data": {"text": data_text, "dialect": "turtle"},
        "shapes": shapes_text,
    }))
}

fn assert_violation_detected(resp: &Value, label: &str) {
    assert_eq!(
        resp["ok"], true,
        "{label}: shacl op must run, not refuse: {resp}"
    );
    assert_eq!(
        resp["conforms"], false,
        "{label}: mutation must fail closed (conforms=false)"
    );
    let results = resp["results"].as_array().expect("results array");
    assert!(
        !results.is_empty(),
        "{label}: at least one violation result must be reported"
    );
}

#[test]
fn constitution_parses_under_the_real_guard_and_engine() {
    let shapes = read(CONSTITUTION);
    // op_shacl runs shacl_guard's limits check before the engine; a successful
    // validate over real data proves the whole path admitted the constitution.
    let resp = shacl_call(&read(GENESIS_TTL), &shapes);
    assert_eq!(
        resp["ok"], true,
        "constitution must pass the guard and parse: {resp}"
    );
}

#[test]
fn genesis_positive_conforms_with_zero_violations() {
    let resp = shacl_call(&read(GENESIS_TTL), &read(CONSTITUTION));
    assert_eq!(resp["ok"], true, "{resp}");
    assert_eq!(
        resp["conforms"],
        true,
        "genesis.ttl must conform to its constitution; violations: {}",
        serde_json::to_string(&resp["results"]).unwrap_or_default()
    );
    let results = resp["results"].as_array().expect("results array");
    assert!(
        results.is_empty(),
        "positive case must report 0 violations, got: {results:?}"
    );
    // Anti-placeholder law: all six pins pairwise DISTINCT, each canonical.
    let genesis = read(GENESIS_TTL);
    let pins: Vec<String> = genesis
        .lines()
        .filter_map(|l| {
            let i = l.find("<ni:///sha-512;")?;
            let t = &l[i + 1..];
            let end = t.find('>')?;
            let pin = &t[..end];
            Some(pin.to_string())
        })
        .collect();
    assert!(pins.len() >= 6, "expected >=6 ni pins, got {}", pins.len());
    let mut sorted = pins.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        pins.len(),
        "pins must be pairwise distinct: {pins:?}"
    );
    for p in &pins {
        let payload = p.trim_start_matches("ni:///sha-512;");
        assert_eq!(payload.len(), 86, "pin not 86-char: {p}");
        assert!(!payload.contains('='), "padded pin: {p}");
    }
}

#[test]
fn negative_witness_dropping_one_prov_hadmember_fails_closed() {
    let genesis = read(GENESIS_TTL);
    // Drop exactly one of the root's 11 prov:hadMember lines (a mid-list line
    // ending in `,`, so the remaining Turtle stays syntactically valid).
    let dropped = "<urn:oid:2.999.0.axiom.2>";
    let line = format!("        {dropped} ,\n");
    assert!(
        genesis.contains(&line),
        "witness A precondition: the second axiom hadMember line must exist verbatim"
    );
    let mutated = genesis.replacen(&line, "", 1);
    assert_ne!(mutated, genesis, "witness A must actually mutate the graph");
    let resp = shacl_call(&mutated, &read(CONSTITUTION));
    assert_violation_detected(&resp, "witness A (4 of 5 axioms)");
    println!(
        "note: refusal maps to sjira code 0xE302 (closed-world SHACL hygiene); \
         graphlaw exposes no 0xE302 constant, detection asserted here"
    );
}

#[test]
fn negative_witness_undeclared_predicate_on_root_fails_closed() {
    let genesis = read(GENESIS_TTL);
    // G1 is sh:closed with only rdf:type ignored; any predicate outside the
    // declared property list on the root is an undeclared-property violation.
    let anchor = "    rdfs:label \"GENESIS v2 Five-Axiom Constitution (epoch 2)\" ;\n";
    assert!(
        genesis.contains(anchor),
        "witness B precondition: root label line must exist verbatim"
    );
    let injected = format!("{anchor}    <http://example.org/undeclared> \"x\" ;\n");
    let mutated = genesis.replacen(anchor, &injected, 1);
    assert_ne!(mutated, genesis, "witness B must actually mutate the graph");
    let resp = shacl_call(&mutated, &read(CONSTITUTION));
    assert_violation_detected(&resp, "witness B (undeclared predicate on root)");
    println!(
        "note: refusal maps to sjira code 0xE302 (closed-world SHACL hygiene); \
         graphlaw exposes no 0xE302 constant, detection asserted here"
    );
}
