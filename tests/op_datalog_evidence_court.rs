#![cfg(feature = "abi")]
//! Court: ABI ops `datalog_evidence`, `datalog_check`, `datalog_strata`.
//! Real ABI dispatch, real purrdf evaluator, assertions on response state.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const P: &str = "http://e/p";
const T: &str = "http://e/t";
const Q: &str = "http://e/q";

fn closure_rules() -> Value {
    json!([
        {"head": ["?x", T, "?y"], "body": [["?x", P, "?y"]]},
        {"head": ["?x", T, "?z"], "body": [["?x", T, "?y"], ["?y", P, "?z"]]},
    ])
}

fn chain(n: usize) -> Vec<Value> {
    (0..n)
        .map(|i| json!([format!("http://e/n{i}"), P, format!("http://e/n{}", i + 1)]))
        .collect()
}

#[test]
fn evidence_positive_reports_every_row_complete() {
    let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
        "facts": chain(3)}));
    assert_eq!(r["ok"], true, "{r}");
    let res = &r;
    assert_eq!(res["outcome"], "complete");
    // 3 seeds + t over a 3-chain (6 pairs)
    assert_eq!(res["count"], 9, "{res}");
    assert_eq!(res["evidence"]["rows"], 9);
    assert_eq!(res["evidence"]["complete"], 9);
}

#[test]
fn evidence_undetermined_scope_is_reflected_in_rows() {
    let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
        "facts": chain(2), "completeness": "undetermined", "closure_declared": false}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["evidence"]["scope"], "undetermined");
}

#[test]
fn evidence_unknown_completeness_refuses_typed() {
    let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
        "facts": [], "completeness": "bogus"}));
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["kind"], "Unsupported");
}

#[test]
fn evidence_exploding_closure_refuses_resource_limit() {
    let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
        "facts": chain(99_000)}));
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
}

#[test]
fn check_returns_proof_checked_answers_with_bindings() {
    let r = call_json(&json!({"op": "datalog_check", "rules": closure_rules(),
        "facts": chain(3), "goal": ["http://e/n0", T, "?z"]}));
    assert_eq!(r["ok"], true, "{r}");
    let res = &r;
    assert_eq!(res["status"], "complete");
    assert_eq!(res["count"], 3, "{res}");
    for a in res["answers"].as_array().expect("answers array") {
        assert_eq!(a["checked"], true);
        assert!(a["bindings"]["z"].is_string());
        assert!(!a["derivation_id"].as_str().unwrap_or("").is_empty());
    }
}

#[test]
fn check_underivable_goal_has_zero_answers() {
    let r = call_json(&json!({"op": "datalog_check", "rules": closure_rules(),
        "facts": chain(2), "goal": ["http://e/n2", T, "?z"]}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["count"], 0);
}

#[test]
fn check_missing_goal_refuses_typed() {
    let r = call_json(&json!({"op": "datalog_check", "rules": closure_rules(), "facts": []}));
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["kind"], "Unsupported");
}

#[test]
fn check_overwide_body_refuses_resource_limit() {
    let body: Vec<Value> = (0..65).map(|_| json!(["?x", P, "?y"])).collect();
    let r = call_json(&json!({"op": "datalog_check", "facts": [],
        "rules": [{"head": ["?x", T, "?y"], "body": body}],
        "goal": ["?a", T, "?b"]}));
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
    assert_eq!(r["error"]["details"]["limit"], "datalog_body_atoms");
}

#[test]
fn strata_places_negated_read_above_its_source() {
    let rules = json!([
        {"head": ["?x", Q, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", T, "?y"]}]},
        {"head": ["?x", T, "?y"], "body": [["?x", P, "?y"]]},
    ]);
    let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(r["ok"], true, "{r}");
    let s = &r["strata"];
    // strata keys are N-Triples style IRIs: "<http://e/q>"
    let lvl = |iri: &str| s[format!("<{iri}>").as_str()].as_u64();
    let (p, q, t) = (lvl(P), lvl(Q), lvl(T));
    assert!(p.is_some() && q.is_some() && t.is_some(), "{s}");
    // t is positive over p only: same base stratum as p; q negates t: strictly above it.
    assert_eq!(
        t, p,
        "positive-only derived predicate stays at its source's stratum: {s}"
    );
    assert!(q > t, "negated read must sit in a higher stratum: {s}");
    assert_eq!(q, Some(t.unwrap() + 1), "q sits exactly one above t: {s}");
}

fn body_rule(n: usize) -> Value {
    let body: Vec<Value> = (0..n).map(|_| json!(["?x", P, "?y"])).collect();
    json!([{"head": ["?x", T, "?y"], "body": body}])
}

#[test]
fn evidence_body_atoms_max_accepted_and_max_plus_one_refused() {
    let at_max = call_json(&json!({"op": "datalog_evidence", "facts": [],
        "rules": body_rule(64)}));
    assert_eq!(at_max["ok"], true, "{at_max}");
    assert_eq!(at_max["count"], 0);
    let over = call_json(&json!({"op": "datalog_evidence", "facts": [],
        "rules": body_rule(65)}));
    assert_eq!(over["ok"], false);
    assert_eq!(over["error"]["kind"], "ResourceLimit", "{over}");
    assert_eq!(over["error"]["details"]["limit"], "datalog_body_atoms");
}

#[test]
fn evidence_derives_exact_closure_and_no_reverse_edges() {
    let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
        "facts": chain(3)}));
    assert_eq!(r["ok"], true, "{r}");
    let facts = r["facts"].as_array().expect("facts array");
    let has = |s: &str, p: &str, o: &str| facts.iter().any(|f| f == &json!([s, p, o]));
    assert!(has("http://e/n0", T, "http://e/n3"), "{r}");
    assert!(has("http://e/n1", T, "http://e/n3"), "{r}");
    // negative controls: closure must not invent reverse or reflexive edges
    assert!(!has("http://e/n3", T, "http://e/n0"), "{r}");
    assert!(!has("http://e/n0", T, "http://e/n0"), "{r}");
    assert_eq!(facts.len(), 9);
}

#[test]
fn evidence_empty_facts_derives_nothing() {
    let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
        "facts": []}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["count"], 0);
    assert_eq!(r["evidence"]["rows"], 0);
    assert_eq!(r["evidence"]["complete"], 0);
}

#[test]
fn evidence_missing_rules_and_facts_refuse_typed() {
    let no_rules = call_json(&json!({"op": "datalog_evidence", "facts": []}));
    assert_eq!(no_rules["ok"], false);
    assert_eq!(no_rules["error"]["kind"], "Unsupported", "{no_rules}");
    let no_facts = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules()}));
    assert_eq!(no_facts["ok"], false);
    assert_eq!(no_facts["error"]["kind"], "Unsupported", "{no_facts}");
}

#[test]
fn evidence_malformed_fact_refuses_typed() {
    let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
        "facts": [["http://e/a", P]]}));
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
}

#[test]
fn check_body_atoms_max_accepted() {
    let r = call_json(&json!({"op": "datalog_check", "facts": [],
        "rules": body_rule(64), "goal": ["?a", T, "?b"]}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["count"], 0);
}

#[test]
fn check_bindings_are_exactly_the_reachable_set() {
    let r = call_json(&json!({"op": "datalog_check", "rules": closure_rules(),
        "facts": chain(3), "goal": ["http://e/n0", T, "?z"]}));
    assert_eq!(r["ok"], true, "{r}");
    let mut zs: Vec<String> = r["answers"]
        .as_array()
        .expect("answers array")
        .iter()
        .map(|a| a["bindings"]["z"].as_str().unwrap_or("").to_string())
        .collect();
    zs.sort();
    assert_eq!(zs.len(), 3, "{r}");
    for (z, n) in zs.iter().zip(1..=3) {
        assert!(z.contains(&format!("http://e/n{n}")), "{z} vs n{n}");
    }
}

#[test]
fn check_planted_edge_flips_underivable_goal() {
    let goal = json!(["http://e/n2", T, "?z"]);
    let before = call_json(&json!({"op": "datalog_check", "rules": closure_rules(),
        "facts": chain(2), "goal": goal}));
    assert_eq!(before["count"], 0, "{before}");
    let after = call_json(&json!({"op": "datalog_check", "rules": closure_rules(),
        "facts": chain(3), "goal": goal}));
    assert_eq!(after["ok"], true, "{after}");
    assert_eq!(after["count"], 1, "{after}");
}

#[test]
fn check_missing_rules_refuses_typed() {
    let r = call_json(&json!({"op": "datalog_check", "facts": [],
        "goal": ["?a", T, "?b"]}));
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
}

#[test]
fn strata_positive_program_is_single_level_and_negation_raises_max() {
    let positive = call_json(&json!({"op": "datalog_strata", "rules": closure_rules()}));
    assert_eq!(positive["ok"], true, "{positive}");
    assert_eq!(positive["max_stratum"], 0, "{positive}");
    let negated = call_json(&json!({"op": "datalog_strata", "rules": [
        {"head": ["?x", Q, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", T, "?y"]}]},
        {"head": ["?x", T, "?y"], "body": [["?x", P, "?y"]]},
    ]}));
    assert_eq!(negated["ok"], true, "{negated}");
    assert!(negated["max_stratum"].as_u64() >= Some(1), "{negated}");
}

#[test]
fn strata_overwide_body_refuses_resource_limit() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": body_rule(65)}));
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
    assert_eq!(r["error"]["details"]["limit"], "datalog_body_atoms");
}

#[test]
fn strata_negation_cycle_refuses_typed() {
    let rules = json!([
        {"head": ["?x", Q, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", T, "?y"]}]},
        {"head": ["?x", T, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", Q, "?y"]}]},
    ]);
    let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["kind"], "Unsupported");
}
