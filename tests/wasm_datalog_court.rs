//! Wasm-artifact court: the `datalog` op runs inside the compiled wasm32-wasip1
//! module (rayon falls back to a single-threaded global pool there). Gated on
//! `GRAPHLAW_WASM`: unset prints a loud `[SKIP]` (panics under
//! `GRAPHLAW_REQUIRE_WASM=1`); a skip is not a pass.
#![cfg(all(feature = "abi", not(target_arch = "wasm32")))]

mod common;

use serde_json::{Value, json};

fn artifact_ready() -> bool {
    if std::env::var_os("GRAPHLAW_WASM").is_none() {
        common::require_or_skip(
            "GRAPHLAW_WASM unset; wasm datalog court needs a prebuilt artifact",
        );
        return false;
    }
    true
}

fn ancestry(chain: &[&str]) -> Value {
    let facts: Vec<Value> = chain
        .windows(2)
        .map(|w| {
            json!([
                format!("https://e/{}", w[0]),
                "https://e/par",
                format!("https://e/{}", w[1])
            ])
        })
        .collect();
    json!({"op": "datalog",
        "rules": [
            {"head": ["?x", "https://e/anc", "?y"], "body": [["?x", "https://e/par", "?y"]]},
            {"head": ["?x", "https://e/anc", "?z"], "body": [["?x", "https://e/anc", "?y"], ["?y", "https://e/par", "?z"]]}],
        "facts": facts})
}

#[test]
fn datalog_fixpoint_runs_on_wasm_and_equals_native() {
    if !artifact_ready() {
        return;
    }
    let req = ancestry(&["a", "b", "c", "d"]);
    // common::ok asserts ok==true on both targets and byte identity.
    let r = common::ok(&req);
    let facts = r["facts"].as_array().expect("facts array");
    // 3 par + 6 anc (transitive closure of a 4-chain)
    assert_eq!(facts.len(), 9, "{r}");
    assert!(facts.contains(&json!(["https://e/a", "https://e/anc", "https://e/d"])));
}

#[test]
fn datalog_unsafe_rule_is_a_typed_refusal_on_wasm_not_a_trap() {
    if !artifact_ready() {
        return;
    }
    // Head variable ?w is unbound by the body.
    let req = json!({"op": "datalog",
        "rules": [{"head": ["?x", "https://e/q", "?w"], "body": [["?x", "https://e/p", "?y"]]}],
        "facts": [["https://e/a", "https://e/p", "https://e/b"]]});
    let r = common::wasm(&req);
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["error"]["kind"].is_string(), "refusal must be typed: {r}");
    // Module still serves after the refusal (no trap, instance alive).
    common::ok(&ancestry(&["a", "b"]));
}
