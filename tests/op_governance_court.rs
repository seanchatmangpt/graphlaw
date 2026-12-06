#![cfg(feature = "abi")]
//! Chicago court for the governance ops (`law`, `policy`, `hooks`): exact
//! ResourceLimit names with observed/max, max vs max+1 boundaries, and
//! negative controls. Real `call_json`, no doubles. Caps come from the public
//! `MAX_*` constants, so a changed cap moves the boundary with it.

use graphlaw::abi::{MAX_LAW_STEPS, MAX_POLICY_ENTRIES, call_json};
use serde_json::{Value, json};

fn kind(r: &Value) -> &str {
    assert_eq!(r["ok"], false, "{r}");
    r["error"]["kind"]
        .as_str()
        .unwrap_or_else(|| panic!("error.kind must be a string: {r}"))
}

fn assert_limit(r: &Value, name: &str, observed: usize, max: usize) {
    assert_eq!(kind(r), "ResourceLimit", "{r}");
    let d = &r["error"]["details"];
    assert_eq!(d["code"], "ResourceLimit", "{r}");
    assert_eq!(d["limit"], name, "{r}");
    assert_eq!(d["observed"], observed, "{r}");
    assert_eq!(d["max"], max, "{r}");
}

fn rdfs_steps(n: usize) -> Value {
    Value::Array((0..n).map(|_| json!({"step": "rdfs"})).collect())
}

fn law(n: usize) -> Value {
    call_json(&json!({
        "op": "law",
        "data": {"text": "", "dialect": "ntriples"},
        "steps": rdfs_steps(n),
    }))
}

#[test]
fn law_steps_max_plus_one_is_refused_with_exact_counters() {
    let r = law(MAX_LAW_STEPS + 1);
    assert_limit(&r, "law_steps", MAX_LAW_STEPS + 1, MAX_LAW_STEPS);
}

#[test]
fn law_steps_at_max_is_not_a_law_steps_refusal() {
    // Negative control: the cap flips only above max. At max the request
    // proceeds past the step-count guard (it may still be refused for other
    // reasons, e.g. a missing lease, but never as law_steps).
    let r = law(MAX_LAW_STEPS);
    if r["ok"] == false {
        assert_ne!(r["error"]["details"]["limit"], "law_steps", "{r}");
    }
}

#[test]
fn law_unknown_step_is_refused_before_any_work() {
    let r = call_json(&json!({
        "op": "law",
        "data": {"text": "", "dialect": "ntriples"},
        "steps": [{"step": "teleport"}],
    }));
    assert_eq!(r["ok"], false, "{r}");
    assert!(
        r["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("unknown step `teleport`")),
        "{r}"
    );
}

#[test]
fn law_missing_steps_is_refused() {
    let r = call_json(&json!({"op": "law", "data": {"text": "", "dialect": "ntriples"}}));
    assert_eq!(r["ok"], false, "{r}");
    assert!(
        r["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("missing `steps`")),
        "{r}"
    );
}

#[test]
fn policy_entries_max_plus_one_is_refused_with_exact_counters() {
    let n = MAX_POLICY_ENTRIES + 1;
    let entries: Vec<Value> = (0..n)
        .map(|i| json!({"state": format!("s{i}"), "action": "a", "outcomes": []}))
        .collect();
    let r = call_json(&json!({"op": "policy", "problem": {}, "policy": entries}));
    assert_limit(&r, "policy_entries", n, MAX_POLICY_ENTRIES);
}

#[test]
fn policy_entries_at_max_is_not_a_limit_refusal() {
    let entries: Vec<Value> = (0..MAX_POLICY_ENTRIES)
        .map(|i| json!({"state": format!("s{i}"), "action": "a", "outcomes": []}))
        .collect();
    let r = call_json(&json!({"op": "policy", "problem": {}, "policy": entries}));
    // Planted-control: the empty problem cannot admit this policy, but the
    // refusal must not be the entry-count limit.
    assert_eq!(r["ok"], false, "{r}");
    assert_ne!(r["error"]["kind"], "ResourceLimit", "{r}");
}

#[test]
fn policy_outcomes_max_plus_one_is_refused_with_exact_counters() {
    let n = MAX_POLICY_ENTRIES + 1;
    let outcomes: Vec<Value> = (0..n).map(|i| json!(format!("s{i}"))).collect();
    let policy = json!([{"state": "s", "action": "a", "outcomes": outcomes}]);
    let r = call_json(&json!({"op": "policy", "problem": {}, "policy": policy}));
    assert_limit(&r, "policy_outcomes", n, MAX_POLICY_ENTRIES);
}

#[test]
fn policy_missing_fields_are_refused_not_limits() {
    let no_problem = call_json(&json!({"op": "policy", "policy": []}));
    assert_ne!(kind(&no_problem), "ResourceLimit", "{no_problem}");
    assert!(
        no_problem["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("missing `problem`")),
        "{no_problem}"
    );
    let no_policy = call_json(&json!({"op": "policy", "problem": {}}));
    assert!(
        no_policy["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("missing `policy`")),
        "{no_policy}"
    );
}

#[test]
fn hooks_without_pack_is_refused() {
    let r = call_json(&json!({"op": "hooks", "data": {"text": "", "dialect": "ntriples"}}));
    assert_eq!(r["ok"], false, "{r}");
    assert_ne!(kind(&r), "ResourceLimit", "{r}");
}
