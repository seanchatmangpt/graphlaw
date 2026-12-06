//! RDF-star probe court: quoted triples `<< s p o >>` through the real ABI
//! (`graphlaw::abi::call_json`, ops `parse` / `convert`).
//!
//! Law (closed set, never a silent skip): each dialect either parses
//! (`ok:true`, quads >= 1, and converts to N-Quads that re-parse to the same
//! quad count) or refuses with a typed `error.kind` from the closed set below.
//! Anything else (panic, untyped error, ok:true with 0 quads) fails.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const TYPED: &[&str] = &["EngineRejected", "Unsupported", "NotSemanticContent"];

fn probe(dialect: &str, text: &str) {
    let r = call_json(&json!({"op": "parse", "dialect": dialect, "text": text}));
    if r["ok"] == Value::Bool(true) {
        let q = r["quads"].as_u64().expect("quads is a number");
        assert!(q >= 1, "{dialect}: parsed ok but 0 quads: {r}");
        let c =
            call_json(&json!({"op": "convert", "dialect": dialect, "to": "nquads", "text": text}));
        assert_eq!(
            c["ok"],
            Value::Bool(true),
            "{dialect}: convert failed after parse ok: {c}"
        );
        let nq = c["text"].as_str().expect("convert text");
        let again = call_json(&json!({"op": "parse", "dialect": "nquads", "text": nq}));
        assert_eq!(
            again["ok"],
            Value::Bool(true),
            "{dialect}: N-Quads re-parse refused: {again}\n{nq}"
        );
        assert_eq!(
            again["quads"].as_u64(),
            Some(q),
            "{dialect}: round-trip quad count drift"
        );
    } else {
        let kind = r["error"]["kind"].as_str().unwrap_or("<missing>");
        assert!(
            TYPED.contains(&kind),
            "{dialect}: untyped refusal kind `{kind}`: {r}"
        );
        assert!(
            r["error"]["message"]
                .as_str()
                .is_some_and(|m| !m.is_empty()),
            "{dialect}: refusal without message: {r}"
        );
    }
}

/// Hard single outcome: quoted-triple-only content is refused typed, never
/// accepted with 0 quads (reifier/annotation rows are not quads).
fn assert_refused_not_semantic(dialect: &str, text: &str) {
    let r = call_json(&json!({"op": "parse", "dialect": dialect, "text": text}));
    assert_eq!(r["ok"], Value::Bool(false), "{dialect}: must refuse: {r}");
    assert_eq!(r["error"]["kind"], "NotSemanticContent", "{dialect}: {r}");
    assert!(
        r["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("quoted-triple")),
        "{dialect}: {r}"
    );
}

#[test]
fn turtle_star_quoted_triple() {
    assert_refused_not_semantic(
        "turtle",
        "@prefix ex: <http://example.org/> .\n<< ex:a ex:b ex:c >> ex:source ex:d .\n",
    );
}

#[test]
fn ntriples_star_quoted_triple() {
    probe(
        "ntriples",
        "<< <http://example.org/a> <http://example.org/b> <http://example.org/c> >> <http://example.org/source> <http://example.org/d> .\n",
    );
}

#[test]
fn trig_star_quoted_triple() {
    assert_refused_not_semantic(
        "trig",
        "@prefix ex: <http://example.org/> .\nex:g { << ex:a ex:b ex:c >> ex:source ex:d . }\n",
    );
}

#[test]
fn mixed_quads_and_quoted_triple_refused() {
    assert_refused_not_semantic(
        "turtle",
        "@prefix : <http://example.org/> .\n:a :p :b .\n<< :a :p :b >> :q :r .\n",
    );
    assert_refused_not_semantic(
        "turtle",
        "@prefix : <http://example.org/> .\n:a :p :b .\n<< :c :p :d >> :q :r .\n",
    );
    assert_refused_not_semantic(
        "trig",
        "@prefix : <http://example.org/> .\n:g { :a :p :b . << :a :p :b >> :q :r . }\n",
    );
}

#[test]
fn plain_documents_still_parse() {
    for (d, t) in [
        ("turtle", "@prefix : <http://example.org/> .\n:a :p :b .\n"),
        (
            "trig",
            "@prefix : <http://example.org/> .\n:g { :a :p :b . }\n",
        ),
    ] {
        let r = call_json(&json!({"op": "parse", "dialect": d, "text": t}));
        assert_eq!(r["ok"], Value::Bool(true), "{d}: {r}");
        assert_eq!(r["quads"].as_u64(), Some(1), "{d}: {r}");
    }
}

const REIFIES: &str = "@prefix : <http://example.org/> .\n\
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n";

#[test]
fn explicit_reifier_with_literal_and_comment_lexemes_parses() {
    let t =
        format!("{REIFIES}# << comment\n:a :p \"x << y\" .\n:r rdf:reifies <<( :a :p :b )>> .\n");
    let r = call_json(&json!({"op": "parse", "dialect": "turtle", "text": t}));
    assert_eq!(r["ok"], Value::Bool(true), "{r}");
}

#[test]
fn literal_only_double_angle_without_rows_parses() {
    let t = format!("{REIFIES}:a :p \"<< :a :p :b >>\" .\n");
    let r = call_json(&json!({"op": "parse", "dialect": "turtle", "text": t}));
    assert_eq!(r["ok"], Value::Bool(true), "{r}");
    assert_eq!(r["quads"].as_u64(), Some(1), "{r}");
}

#[test]
fn quoted_triple_after_literal_with_double_angle_refused() {
    assert_refused_not_semantic(
        "turtle",
        "@prefix ex: <http://e/> . ex:s ex:p \"a << b\" ; ex:q << ex:a ex:b ex:c >> .\n",
    );
}

const PFX: &str = "@prefix : <http://example.org/> .\n";

fn parses_with(dialect: &str, text: &str, quads: u64) {
    let r = call_json(&json!({"op": "parse", "dialect": dialect, "text": text}));
    assert_eq!(r["ok"], Value::Bool(true), "{dialect}: {r}");
    assert_eq!(r["quads"].as_u64(), Some(quads), "{dialect}: {r}");
}

#[test]
fn extra_byte_iri_does_not_swallow_following_shorthand() {
    // `<http://e/a>` followed directly by `<<`: an extra byte skip after the IRI
    // used to eat the first `<` of the quoted triple.
    assert_refused_not_semantic(
        "turtle",
        "@prefix : <http://example.org/> .\n<http://e/s><http://e/p> :o ; :q<< :a :p :b >> .\n",
    );
}

#[test]
fn unterminated_iri_is_refused_by_the_parser_before_the_guard() {
    // The document is invalid Turtle: purrdf rejects it (EngineRejected) before the RDF-star
    // guard sees it, so no shorthand can be silently dropped.
    let r = call_json(&json!({"op": "parse", "dialect": "turtle",
        "text": format!("{PFX}:s :q <x\n<< :a :p :b >> :q :r .\n")}));
    assert_eq!(r["ok"], Value::Bool(false), "{r}");
    assert_eq!(r["error"]["kind"], "EngineRejected", "{r}");
}

#[test]
fn hash_inside_iri_is_not_a_comment() {
    assert_refused_not_semantic(
        "turtle",
        &format!("{PFX}<http://e/a#frag> :q << :a :p :b >> .\n"),
    );
}

#[test]
fn trix_apostrophe_and_xml_comment_never_admit_rows_silently() {
    // XML has no `<<` shorthand lexeme: apostrophes in text and `<!-- << -->`
    // comments must not influence the guard; plain TriX parses with its quads.
    let t = "<TriX xmlns=\"http://www.w3.org/2004/03/trix/trix-1/\"><graph>\
<!-- << not shorthand -->\
<triple><uri>http://e/s</uri><uri>http://e/p</uri><plainLiteral>it's # fine</plainLiteral></triple>\
</graph></TriX>";
    let r = call_json(&json!({"op": "parse", "dialect": "trix", "text": t}));
    if r["ok"] == Value::Bool(true) {
        assert_eq!(r["quads"].as_u64(), Some(1), "{r}");
    } else {
        let k = r["error"]["kind"].as_str().unwrap_or("<missing>");
        assert!(TYPED.contains(&k), "{r}");
    }
}

#[test]
fn annotation_and_reifier_shorthand_without_double_angle_never_pass_as_rows_dropped() {
    // `{| |}` annotation and `~ :r` reifier land in purrdf side tables; with
    // no `<<` they must either be refused typed or round-trip losslessly.
    for t in [
        format!("{PFX}:a :p :b {{| :q :r |}} .\n"),
        format!("{PFX}:a :p :b ~ :r .\n"),
    ] {
        let r = call_json(&json!({"op": "parse", "dialect": "turtle", "text": t}));
        // Observed: purrdf's Turtle parser reads `{|` as an N3 formula (TierMismatch), `~ :r`
        // is caught by the RDF-star guard (NotSemanticContent) or the parser; either way the shorthand is refused typed, never admitted.
        assert_eq!(
            r["ok"],
            Value::Bool(false),
            "annotation/reifier shorthand admitted: {r}"
        );
        let k = r["error"]["kind"].as_str().unwrap_or("<missing>");
        assert!(
            ["TierMismatch", "EngineRejected", "NotSemanticContent"].contains(&k),
            "{r}"
        );
    }
}

#[test]
fn tilde_and_annotation_lexemes_in_literals_and_iris_ignored() {
    parses_with("turtle", &format!("{PFX}:a :p \"x ~ {{| y\" .\n"), 1);
    parses_with("turtle", &format!("{PFX}<http://e/a~b> :p :b .\n"), 1);
}
