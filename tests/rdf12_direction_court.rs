//! RDF 1.2 directional language tag court: `"x"@en--ltr` through the real ABI
//! (`graphlaw::abi::call_json`, ops `parse` / `convert`).
//!
//! Law (closed set): parse ok => exactly 1 quad and the N-Quads conversion
//! re-parses to 1 quad; otherwise a typed refusal from the closed kind set.
//! A plain `"x"@en` control must always parse (proves the harness is not
//! refusing everything).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const TYPED: &[&str] = &["EngineRejected", "Unsupported", "NotSemanticContent"];

#[test]
fn plain_language_tag_control_parses() {
    let r = call_json(&json!({
        "op": "parse", "dialect": "turtle",
        "text": "<http://example.org/a> <http://example.org/p> \"x\"@en .\n"
    }));
    assert_eq!(r["ok"], Value::Bool(true), "control refused: {r}");
    assert_eq!(r["quads"].as_u64(), Some(1));
}

fn direction(dialect: &str, text: &str) {
    let r = call_json(&json!({"op": "parse", "dialect": dialect, "text": text}));
    if r["ok"] == Value::Bool(true) {
        assert_eq!(r["quads"].as_u64(), Some(1), "{dialect}: {r}");
        let c =
            call_json(&json!({"op": "convert", "dialect": dialect, "to": "nquads", "text": text}));
        assert_eq!(c["ok"], Value::Bool(true), "{dialect}: convert failed: {c}");
        let nq = c["text"].as_str().expect("convert text");
        let again = call_json(&json!({"op": "parse", "dialect": "nquads", "text": nq}));
        assert_eq!(
            again["ok"],
            Value::Bool(true),
            "{dialect}: re-parse refused: {again}\n{nq}"
        );
        assert_eq!(again["quads"].as_u64(), Some(1));
    } else {
        let kind = r["error"]["kind"]
            .as_str()
            .unwrap_or_else(|| panic!("{dialect}: refusal carries no error.kind: {r}"));
        assert!(
            TYPED.contains(&kind),
            "{dialect}: untyped refusal kind `{kind}`: {r}"
        );
    }
}

#[test]
fn turtle_ltr_direction() {
    direction(
        "turtle",
        "<http://example.org/a> <http://example.org/p> \"x\"@en--ltr .\n",
    );
}

#[test]
fn ntriples_rtl_direction() {
    direction(
        "ntriples",
        "<http://example.org/a> <http://example.org/p> \"x\"@ar--rtl .\n",
    );
}
