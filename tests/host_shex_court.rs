#![cfg(feature = "abi")]
//! Host ShEx courts through `graphlaw::abi::call_json` (op "shex") on real datasets.
//! Every call runs on a worker thread bounded by `recv_timeout(5s)`; no sleeps.
//! Request shape: {op:"shex", data, schema, schema_dialect: "shexc"|"shexj", map}.
//! ShExR: `schema_dialect` other than shexc/shexj is `bad(..)` in op_shex
//! (src/abi/ops/query_engines.rs) => typed `Unsupported` refusal.

use graphlaw::abi::call_json;
use serde_json::{Value, json};
use std::sync::mpsc;
use std::time::Duration;

const PFX: &str = "PREFIX u: <urn:>\nPREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";

fn bounded(req: Value) -> Value {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(call_json(&req));
    });
    rx.recv_timeout(Duration::from_secs(5))
        .expect("deadline exceeded (5s) or worker panicked")
}

fn run(schema: &str, dialect: &str, data: &str, node: &str, shape: &str) -> Value {
    bounded(json!({
        "op": "shex",
        "data": {"text": data, "dialect": "ntriples"},
        "schema": schema,
        "schema_dialect": dialect,
        "map": format!("<{node}>@<{shape}>"),
    }))
}

fn payload(r: &Value) -> &Value {
    r.get("result").or_else(|| r.get("value")).unwrap_or(r)
}

fn conforms(r: &Value) -> bool {
    assert_eq!(r["ok"], true, "expected ok: {r}");
    payload(r)["conforms"]
        .as_bool()
        .unwrap_or_else(|| panic!("no conforms: {r}"))
}

/// Assert node conforms / other node does not, under ShExC.
fn pair_c(body: &str, data: &str, good: &str, badn: &str) {
    let schema = format!("{PFX}{body}");
    assert!(
        conforms(&run(&schema, "shexc", data, good, "urn:P")),
        "{body}: {good} should conform"
    );
    assert!(
        !conforms(&run(&schema, "shexc", data, badn, "urn:P")),
        "{body}: {badn} should not conform"
    );
}

#[test]
fn value_set() {
    let d = "<urn:a> <urn:color> <urn:red> .\n<urn:b> <urn:color> <urn:green> .\n";
    pair_c("u:P { u:color [u:red u:blue] }", d, "urn:a", "urn:b");
}

#[test]
fn facet_min_inclusive() {
    let d = format!(
        "<urn:a> <urn:age> \"20\"^^<{XSD}integer> .\n<urn:b> <urn:age> \"10\"^^<{XSD}integer> .\n"
    );
    pair_c(
        "u:P { u:age xsd:integer MININCLUSIVE 18 }",
        &d,
        "urn:a",
        "urn:b",
    );
}

#[test]
fn facet_length() {
    let d = "<urn:a> <urn:code> \"abc\" .\n<urn:b> <urn:code> \"abcd\" .\n";
    pair_c("u:P { u:code xsd:string LENGTH 3 }", d, "urn:a", "urn:b");
}

#[test]
fn facet_pattern() {
    let d = "<urn:a> <urn:code> \"abc\" .\n<urn:b> <urn:code> \"xbc\" .\n";
    pair_c("u:P { u:code xsd:string /^ab/ }", d, "urn:a", "urn:b");
}

const CARD: &str = "<urn:a> <urn:p> \"1\" .\n<urn:a> <urn:p> \"2\" .\n\
<urn:b> <urn:p> \"1\" .\n\
<urn:c> <urn:p> \"1\" .\n<urn:c> <urn:p> \"2\" .\n<urn:c> <urn:p> \"3\" .\n<urn:c> <urn:p> \"4\" .\n\
<urn:z> <urn:q> \"1\" .\n";

#[test]
fn cardinality_range() {
    // a:2 ok; b:1 and c:4 out of {2,3}.
    let s = format!("{PFX}u:P {{ u:p . {{2,3}} }}");
    assert!(conforms(&run(&s, "shexc", CARD, "urn:a", "urn:P")));
    assert!(!conforms(&run(&s, "shexc", CARD, "urn:b", "urn:P")));
    assert!(!conforms(&run(&s, "shexc", CARD, "urn:c", "urn:P")));
}

#[test]
fn cardinality_star_plus_opt() {
    let star = format!("{PFX}u:P {{ u:p .* }}");
    for n in ["urn:a", "urn:b", "urn:c", "urn:z"] {
        assert!(conforms(&run(&star, "shexc", CARD, n, "urn:P")), "star {n}");
    }
    let plus = format!("{PFX}u:P {{ u:p .+ }}");
    assert!(conforms(&run(&plus, "shexc", CARD, "urn:b", "urn:P")));
    assert!(!conforms(&run(&plus, "shexc", CARD, "urn:z", "urn:P")));
    let opt = format!("{PFX}u:P {{ u:p .? }}");
    assert!(conforms(&run(&opt, "shexc", CARD, "urn:b", "urn:P")));
    assert!(conforms(&run(&opt, "shexc", CARD, "urn:z", "urn:P")));
    assert!(!conforms(&run(&opt, "shexc", CARD, "urn:a", "urn:P")));
}

#[test]
fn extra_allows_non_matching_values() {
    let d =
        "<urn:a> <urn:p> <urn:ok> .\n<urn:b> <urn:p> <urn:ok> .\n<urn:b> <urn:p> <urn:other> .\n";
    let strict = format!("{PFX}u:P {{ u:p [u:ok] }}");
    assert!(conforms(&run(&strict, "shexc", d, "urn:a", "urn:P")));
    assert!(!conforms(&run(&strict, "shexc", d, "urn:b", "urn:P")));
    let extra = format!("{PFX}u:P EXTRA u:p {{ u:p [u:ok] }}");
    assert!(conforms(&run(&extra, "shexc", d, "urn:a", "urn:P")));
    assert!(conforms(&run(&extra, "shexc", d, "urn:b", "urn:P")));
}

#[test]
fn closed_rejects_unlisted_predicates() {
    let d = "<urn:a> <urn:name> \"A\" .\n<urn:b> <urn:name> \"B\" .\n<urn:b> <urn:extra> \"x\" .\n";
    let open = format!("{PFX}u:P {{ u:name . }}");
    assert!(conforms(&run(&open, "shexc", d, "urn:b", "urn:P")));
    pair_c("u:P CLOSED { u:name . }", d, "urn:a", "urn:b");
}

#[test]
fn or_and_not_shape_expressions() {
    let d = "<urn:a> <urn:p> \"1\" .\n<urn:b> <urn:q> \"1\" .\n\
<urn:c> <urn:p> \"1\" .\n<urn:c> <urn:q> \"1\" .\n<urn:z> <urn:r> \"1\" .\n";
    let or = format!("{PFX}u:P {{ u:p . }} OR {{ u:q . }}");
    for n in ["urn:a", "urn:b", "urn:c"] {
        assert!(conforms(&run(&or, "shexc", d, n, "urn:P")), "or {n}");
    }
    assert!(!conforms(&run(&or, "shexc", d, "urn:z", "urn:P")));
    let and = format!("{PFX}u:P {{ u:p . }} AND {{ u:q . }}");
    assert!(conforms(&run(&and, "shexc", d, "urn:c", "urn:P")));
    assert!(!conforms(&run(&and, "shexc", d, "urn:a", "urn:P")));
    let not = format!("{PFX}u:P NOT {{ u:p . }}");
    assert!(conforms(&run(&not, "shexc", d, "urn:b", "urn:P")));
    assert!(!conforms(&run(&not, "shexc", d, "urn:a", "urn:P")));
}

#[test]
fn inverse_triple_constraint() {
    let d = "<urn:a> <urn:knows> <urn:b> .\n";
    pair_c("u:P { ^u:knows . }", d, "urn:b", "urn:a");
}

#[test]
fn shape_reference() {
    let d = "<urn:a> <urn:friend> <urn:b> .\n<urn:b> <urn:name> \"B\" .\n\
<urn:c> <urn:friend> <urn:d> .\n<urn:d> <urn:age> \"3\" .\n";
    pair_c(
        "u:P { u:friend @u:Q }\nu:Q { u:name . }",
        d,
        "urn:a",
        "urn:c",
    );
}

#[test]
fn recursion_positive_cycle_is_typed_conformant() {
    // Positive self-reference passes stratification; typing-based validation
    // (validate.rs §5.3) makes the x<->y cycle conformant. z has no value: fails.
    let d = "<urn:x> <urn:knows> <urn:y> .\n<urn:y> <urn:knows> <urn:x> .\n";
    let s = format!("{PFX}u:P {{ u:knows @u:P }}");
    assert!(conforms(&run(&s, "shexc", d, "urn:x", "urn:P")));
    assert!(!conforms(&run(&s, "shexc", d, "urn:z", "urn:P")));
}

#[test]
fn imports_closed_set() {
    let d = "<urn:a> <urn:name> \"A\" .\n";
    let s = format!("{PFX}IMPORT <urn:other>\nu:P {{ u:name . }}");
    let r = run(&s, "shexc", d, "urn:a", "urn:P");
    assert_eq!(r["ok"], true, "{r}");
    assert!(conforms(&r), "{r}");
}

#[test]
fn semantic_actions_are_inert() {
    // semact.rs: an unregistered extension IRI "dispatches to a success no-op".
    let d = "<urn:a> <urn:name> \"A\" .\n<urn:b> <urn:other> \"B\" .\n";
    let s = format!("{PFX}u:P {{ u:name . %u:js{{ return true; %}} }}");
    let plain = format!("{PFX}u:P {{ u:name . }}");
    for node in ["urn:a", "urn:b"] {
        let with = run(&s, "shexc", d, node, "urn:P");
        let without = run(&plain, "shexc", d, node, "urn:P");
        assert_eq!(with["ok"], true, "{with}");
        assert_eq!(without["ok"], true, "{without}");
        assert_eq!(
            conforms(&with),
            conforms(&without),
            "{node}: {with} vs {without}"
        );
    }
}

#[test]
fn shexj_value_set_and_cardinality() {
    let d = "<urn:a> <urn:color> <urn:red> .\n<urn:b> <urn:color> <urn:green> .\n";
    let vs = r#"{"type":"Schema","shapes":[{"type":"Shape","id":"urn:P","expression":
        {"type":"TripleConstraint","predicate":"urn:color",
         "valueExpr":{"type":"NodeConstraint","values":["urn:red","urn:blue"]}}}]}"#;
    assert!(conforms(&run(vs, "shexj", d, "urn:a", "urn:P")));
    assert!(!conforms(&run(vs, "shexj", d, "urn:b", "urn:P")));

    let card = r#"{"type":"Schema","shapes":[{"type":"Shape","id":"urn:P","expression":
        {"type":"TripleConstraint","predicate":"urn:p","min":2,"max":3}}]}"#;
    assert!(conforms(&run(card, "shexj", CARD, "urn:a", "urn:P")));
    assert!(!conforms(&run(card, "shexj", CARD, "urn:b", "urn:P")));
    assert!(!conforms(&run(card, "shexj", CARD, "urn:c", "urn:P")));
}

#[test]
fn malformed_schemas_are_typed_refusals() {
    let d = "<urn:a> <urn:name> \"A\" .\n";
    for (s, dial, msg) in [
        ("u:P {{{", "shexc", "undeclared prefix"),
        (
            "PREFIX u: <urn:>\nu:P { u:name",
            "shexc",
            "expected shape expression",
        ),
        ("{not json", "shexj", "invalid JSON"),
        (
            r#"{"type":"Schema","shapes":[{"type":"Bogus"}]}"#,
            "shexj",
            "missing string \"id\"",
        ),
    ] {
        let r = run(s, dial, d, "urn:a", "urn:P");
        assert_eq!(r["ok"], false, "{dial} {s:?}: {r}");
        assert_eq!(r["error"]["kind"], "EngineRejected", "{dial} {s:?}: {r}");
        assert!(
            r["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains(msg)),
            "{dial} {s:?} expected message containing {msg:?}: {r}"
        );
    }
}

#[test]
fn empty_shexj_is_invalid_json_refusal() {
    let d = "<urn:a> <urn:name> \"A\" .\n";
    let r = run("", "shexj", d, "urn:a", "urn:P");
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "EngineRejected", "{r}");
    assert!(
        r["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("invalid JSON")),
        "{r}"
    );
}

const SHEXR: &str = "@prefix sx: <http://www.w3.org/ns/shex#> .\n\
<urn:S> a sx:Schema ; sx:shapes <urn:P> .\n\
<urn:P> a sx:Shape ; sx:expression [ a sx:TripleConstraint ; sx:predicate <urn:name> ] .\n";

#[test]
fn shexr_parses_as_turtle_but_is_not_a_schema_dialect() {
    let parsed = bounded(json!({"op": "parse", "dialect": "turtle", "text": SHEXR}));
    assert_eq!(parsed["ok"], true, "ShExR is plain Turtle: {parsed}");

    let r = bounded(json!({
        "op": "shex",
        "data": {"text": "<urn:a> <urn:name> \"A\" .\n", "dialect": "ntriples"},
        "schema": SHEXR,
        "schema_dialect": "shexr",
        "map": "<urn:a>@<urn:P>",
    }));
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
    assert!(
        r["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("shexr")),
        "{r}"
    );
}
