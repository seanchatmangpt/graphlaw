//! Chicago court for ABI ops `parse` and `convert` (src/abi/ops/parse_convert.rs).
//! Real `call_json` entry, no doubles. Includes planted-violation controls that
//! must flip the verdict and typed-refusal assertions on field/dialect errors.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const TTL: &str = "<http://e/a> <http://e/b> <http://e/c> .\n<http://e/a> <http://e/b> \"x\" .\n";

fn parse(dialect: &str, text: &str) -> Value {
    call_json(&json!({"op": "parse", "dialect": dialect, "text": text}))
}

#[test]
fn parse_valid_turtle_reports_quad_count_and_stable_id() {
    let a = parse("turtle", TTL);
    assert_eq!(a["ok"], true, "{a}");
    assert_eq!(a["quads"], 2, "{a}");
    let b = parse("turtle", TTL);
    assert_eq!(a["id"], b["id"], "canonical id must be deterministic");
    assert!(a["id"].as_str().is_some_and(|s| !s.is_empty()));
}

#[test]
fn parse_id_flips_when_a_triple_is_planted() {
    let base = parse("turtle", TTL);
    let planted = parse(
        "turtle",
        &format!("{TTL}<http://e/z> <http://e/b> <http://e/c> .\n"),
    );
    assert_eq!(planted["quads"], 3, "{planted}");
    assert_ne!(base["id"], planted["id"], "id must flip on planted triple");
}

#[test]
fn parse_malformed_turtle_is_typed_engine_refusal_without_id() {
    let v = parse("turtle", "<a> <b> .");
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["error"]["engine"], "PurRdf", "{v}");
    assert!(v.get("id").is_none(), "refused parse must not mint an id");
}

#[test]
fn parse_missing_text_and_unknown_dialect_refuse() {
    let no_text = call_json(&json!({"op": "parse", "dialect": "turtle"}));
    assert_eq!(no_text["ok"], false);
    assert_eq!(no_text["error"]["kind"], "Unsupported");
    assert_eq!(
        no_text["error"]["message"], "missing string field `text`",
        "{no_text}"
    );

    let wrong_type = call_json(&json!({"op": "parse", "dialect": "turtle", "text": 7}));
    assert_eq!(wrong_type["ok"], false);
    assert_eq!(
        wrong_type["error"]["message"], "missing string field `text`",
        "{wrong_type}"
    );

    let unknown = parse("not-a-dialect", TTL);
    assert_eq!(unknown["ok"], false, "{unknown}");
    assert!(unknown.get("quads").is_none());
}

#[test]
fn convert_roundtrip_preserves_canonical_id_across_dialects() {
    let base = parse("turtle", TTL);
    for to in ["ntriples", "nquads", "trig", "rdfxml"] {
        let c = call_json(&json!({"op": "convert", "dialect": "turtle", "text": TTL, "to": to}));
        assert_eq!(c["ok"], true, "{to}: {c}");
        assert_eq!(c["id"], base["id"], "{to}: id must match source");
        let text = c["text"].as_str().expect("convert returns text");
        let back = parse(to, text);
        assert_eq!(back["ok"], true, "{to}: {back}");
        assert_eq!(back["id"], base["id"], "{to}: roundtrip id drift");
        assert_eq!(back["quads"], 2, "{to}");
    }
}

#[test]
fn convert_refuses_missing_to_and_non_rdf_target() {
    let no_to = call_json(&json!({"op": "convert", "dialect": "turtle", "text": TTL}));
    assert_eq!(no_to["ok"], false);
    assert_eq!(
        no_to["error"]["message"], "missing string field `to`",
        "{no_to}"
    );

    let non_rdf =
        call_json(&json!({"op": "convert", "dialect": "turtle", "text": TTL, "to": "shexc"}));
    assert_eq!(non_rdf["ok"], false, "{non_rdf}");
    assert!(
        non_rdf.get("text").is_none(),
        "refused convert must emit no text"
    );
}

#[test]
fn convert_malformed_source_is_refused_not_emitted() {
    let v = call_json(
        &json!({"op": "convert", "dialect": "turtle", "text": "<a> <b> .", "to": "ntriples"}),
    );
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["error"]["engine"], "PurRdf", "{v}");
    assert!(v.get("text").is_none());
}
