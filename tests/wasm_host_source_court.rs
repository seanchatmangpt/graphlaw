//! Wasm-artifact court: SPARQL `NOW()` / `RAND()` evaluate inside the compiled
//! module because `src/wasm_host_source.rs` installs a WASI clock/entropy source
//! (without it the evaluator refuses). Gated on `GRAPHLAW_WASM`: unset prints a
//! loud `[SKIP]` (panics under `GRAPHLAW_REQUIRE_WASM=1`); a skip is not a pass.
#![cfg(all(feature = "abi", not(target_arch = "wasm32")))]

mod common;

use serde_json::{Value, json};

fn artifact_ready() -> bool {
    if std::env::var_os("GRAPHLAW_WASM").is_none() {
        common::require_or_skip(
            "GRAPHLAW_WASM unset; wasm host-source court needs a prebuilt artifact",
        );
        return false;
    }
    let path = std::env::var_os("GRAPHLAW_WASM").map(std::path::PathBuf::from);
    if let Some(p) = path {
        assert!(
            p.is_file(),
            "GRAPHLAW_WASM points at a missing file: {}",
            p.display()
        );
    }
    true
}

fn select(expr: &str) -> Value {
    json!({"op": "sparql",
        "data": {"text": "<https://e/s> <https://e/p> <https://e/o> .", "dialect": "ntriples"},
        "query": format!("SELECT ({expr} AS ?v) WHERE {{ <https://e/s> <https://e/p> ?o }}")})
}

#[test]
fn now_evaluates_on_wasm_without_trap() {
    if !artifact_ready() {
        return;
    }
    let r = common::wasm(&select("NOW()"));
    assert_eq!(r["ok"], true, "NOW() refused or trapped on wasm: {r}");
    let rows = r["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 1, "{r}");
    let cell = rows[0].to_string();
    assert!(
        cell.contains("dateTime"),
        "NOW() not an xsd:dateTime: {cell}"
    );
}

#[test]
fn rand_evaluates_on_wasm_and_draws_fresh_entropy() {
    if !artifact_ready() {
        return;
    }
    let draws: Vec<String> = (0..4)
        .map(|_| {
            let r = common::wasm(&select("RAND()"));
            assert_eq!(r["ok"], true, "RAND() refused or trapped on wasm: {r}");
            r["rows"].to_string()
        })
        .collect();
    assert!(
        draws.iter().any(|d| d != &draws[0]),
        "4 RAND() queries returned identical rows: the host entropy source is constant: {draws:?}"
    );
}

#[test]
fn module_stays_alive_after_clock_and_entropy_queries() {
    if !artifact_ready() {
        return;
    }
    let r = common::wasm(&json!({"op": "capabilities"}));
    assert_eq!(r["ok"], true, "{r}");
}
