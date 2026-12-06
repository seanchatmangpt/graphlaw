//! JSON-LD @context court through the real ABI (`graphlaw::abi::call_json`).
//!
//! Hard assertions: a remote @context is refused with kind `Unsupported`
//! (ReasonClass::RemoteContext, src/dialect.rs:356) for both `parse` and
//! `convert`, and an inline @context parses to the expected quad count and
//! round-trips through N-Quads. YAML-LD, TriX and HexTuples: one valid sample
//! each through parse + convert -> N-Quads -> re-parse; a typed refusal from
//! the closed set is tolerated only for those three dialects and is asserted
//! to carry a message.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const TYPED: &[&str] = &["EngineRejected", "Unsupported", "NotSemanticContent"];

#[test]
fn remote_context_is_refused_on_parse_and_convert() {
    let text = r#"{"@context":"https://example.org/ctx.jsonld","@id":"http://example.org/a","http://example.org/p":"v"}"#;
    for op in ["parse", "convert"] {
        let r = call_json(&json!({"op": op, "dialect": "jsonld", "to": "nquads", "text": text}));
        assert_eq!(
            r["ok"],
            Value::Bool(false),
            "{op}: remote context accepted: {r}"
        );
        assert_eq!(r["error"]["kind"], "Unsupported", "{op}: {r}");
        assert_eq!(r["error"]["dialect"], "JsonLd", "{op}: {r}");
        let m = r["error"]["message"]
            .as_str()
            .unwrap_or("")
            .to_ascii_lowercase();
        assert!(
            m.contains("remote"),
            "{op}: message does not name remote context: {r}"
        );
    }
}

#[test]
fn inline_context_parses_to_expected_quads() {
    let text = r#"{"@context":{"ex":"http://example.org/"},"@id":"ex:a","ex:knows":{"@id":"ex:b"},"ex:name":"A"}"#;
    let r = call_json(&json!({"op": "parse", "dialect": "jsonld", "text": text}));
    assert_eq!(r["ok"], Value::Bool(true), "{r}");
    assert_eq!(r["quads"].as_u64(), Some(2), "{r}");
    roundtrip("jsonld", text, 2, false);
}

const GUARD_MSG: &str = "remote fetch is forbidden";

/// Guard (src/dialect/refusal.rs `jsonld_remote_context`): a string context
/// containing "://" is remote; an array is remote if any item is.
#[test]
fn remote_iri_inside_context_array_is_refused() {
    let text = r#"{"@context":[{"ex":"http://example.org/"},"https://example.org/ctx.jsonld"],"@id":"ex:a","ex:p":"v"}"#;
    for op in ["parse", "convert"] {
        let r = call_json(&json!({"op": op, "dialect": "jsonld", "to": "nquads", "text": text}));
        assert_eq!(r["ok"], Value::Bool(false), "{op}: {r}");
        assert_eq!(r["error"]["kind"], "Unsupported", "{op}: {r}");
        assert!(
            r["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains(GUARD_MSG),
            "{op}: {r}"
        );
    }
}

/// A relative-IRI context string has no "://", so the remote guard must NOT
/// fire. Whatever the backend does, it is never the RemoteContext refusal.
#[test]
fn relative_iri_context_is_not_a_remote_refusal() {
    let text =
        r#"{"@context":"ctx.jsonld","@id":"http://example.org/a","http://example.org/p":"v"}"#;
    let r = call_json(&json!({"op": "parse", "dialect": "jsonld", "text": text}));
    let msg = r["error"]["message"].as_str().unwrap_or("");
    assert!(
        !msg.contains(GUARD_MSG),
        "relative context hit the remote guard: {r}"
    );
}

/// `@import` inside an object context is a remote reference and is refused.
#[test]
fn import_inside_inline_context_is_refused() {
    let text = r#"{"@context":{"@version":1.1,"@import":"https://example.org/base.jsonld","ex":"http://example.org/"},"@id":"ex:a","ex:p":"v"}"#;
    for op in ["parse", "convert"] {
        let r = call_json(&json!({"op": op, "dialect": "jsonld", "to": "nquads", "text": text}));
        assert_eq!(r["error"]["kind"], "Unsupported", "{op}: {r}");
        assert!(
            r["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains(GUARD_MSG),
            "{op}: {r}"
        );
    }
}

/// Top-level array of node objects: each element's @context is checked.
#[test]
fn array_of_nodes_with_remote_context_is_refused() {
    let text = r#"[{"@context":{"ex":"http://example.org/"},"@id":"ex:a","ex:p":"v"},{"@context":"https://example.org/ctx.jsonld","@id":"http://example.org/b","http://example.org/p":"w"}]"#;
    for op in ["parse", "convert"] {
        let r = call_json(&json!({"op": op, "dialect": "jsonld", "to": "nquads", "text": text}));
        assert_eq!(r["ok"], Value::Bool(false), "{op}: {r}");
        assert_eq!(r["error"]["kind"], "Unsupported", "{op}: {r}");
        assert!(
            r["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains(GUARD_MSG),
            "{op}: {r}"
        );
    }
}

/// Absolute IRI in a term definition is vocabulary, not a remote reference.
#[test]
fn inline_context_absolute_iri_term_definition_parses() {
    let text = r#"{"@context":{"name":{"@id":"http://example.org/name"}},"@id":"http://example.org/a","name":"A"}"#;
    let r = call_json(&json!({"op": "parse", "dialect": "jsonld", "text": text}));
    assert_eq!(r["ok"], Value::Bool(true), "{r}");
    assert_eq!(r["quads"].as_u64(), Some(1), "{r}");
}

/// Inline-only 1.1 context (protected term, no imports): exact quad count.
#[test]
fn inline_only_v11_context_parses_exactly() {
    let text = r#"{"@context":{"@version":1.1,"ex":"http://example.org/","name":{"@id":"ex:name","@protected":true}},"@id":"ex:a","name":"A"}"#;
    let r = call_json(&json!({"op": "parse", "dialect": "jsonld", "text": text}));
    assert_eq!(r["ok"], Value::Bool(true), "{r}");
    assert_eq!(r["quads"].as_u64(), Some(1), "{r}");
    roundtrip("jsonld", text, 1, false);
}

fn roundtrip(dialect: &str, text: &str, expect: u64, tolerate_refusal: bool) {
    let r = call_json(&json!({"op": "parse", "dialect": dialect, "text": text}));
    if r["ok"] != Value::Bool(true) {
        assert!(tolerate_refusal, "{dialect}: refused: {r}");
        let kind = r["error"]["kind"].as_str().unwrap_or("<missing>");
        assert!(
            TYPED.contains(&kind),
            "{dialect}: untyped kind `{kind}`: {r}"
        );
        assert!(
            r["error"]["message"]
                .as_str()
                .is_some_and(|m| !m.is_empty()),
            "{dialect}: refusal without message: {r}"
        );
        return;
    }
    assert_eq!(
        r["quads"].as_u64(),
        Some(expect),
        "{dialect}: parse count: {r}"
    );
    let c = call_json(&json!({"op": "convert", "dialect": dialect, "to": "nquads", "text": text}));
    assert_eq!(c["ok"], Value::Bool(true), "{dialect}: convert failed: {c}");
    let nq = c["text"].as_str().expect("convert text");
    let again = call_json(&json!({"op": "parse", "dialect": "nquads", "text": nq}));
    assert_eq!(
        again["ok"],
        Value::Bool(true),
        "{dialect}: re-parse refused: {again}\n{nq}"
    );
    assert_eq!(
        again["quads"].as_u64(),
        Some(expect),
        "{dialect}: round-trip drift\n{nq}"
    );
}

#[test]
fn yamlld_sample() {
    let text =
        "\"@context\":\n  ex: http://example.org/\n\"@id\": ex:a\nex:knows:\n  \"@id\": ex:b\n";
    roundtrip("yamlld", text, 1, true);
}

#[test]
fn trix_sample() {
    let text = r#"<?xml version="1.0"?>
<TriX xmlns="http://www.w3.org/2004/03/trix/trix-1/"><graph><triple><uri>http://example.org/a</uri><uri>http://example.org/p</uri><uri>http://example.org/b</uri></triple></graph></TriX>
"#;
    roundtrip("trix", text, 1, true);
}

#[test]
fn hextuples_sample() {
    let text = "[\"http://example.org/a\",\"http://example.org/p\",\"http://example.org/b\",\"globalId\",\"\",\"\"]\n[\"http://example.org/a\",\"http://example.org/n\",\"x\",\"http://www.w3.org/2001/XMLSchema#string\",\"\",\"\"]\n";
    roundtrip("hextuples", text, 2, true);
}
