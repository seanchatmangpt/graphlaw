#![cfg(feature = "abi")]
//! Joe Armstrong-style JTBD cross-product benchmark court for SHACL / ShEx /
//! schema-import validation via `graphlaw::abi::call_json`.
//!
//! Job: Validate RDF graphs against SHACL/ShEx shapes with bounded depth and
//! refuse malformed schema-import datatype maps across 5 cells:
//! - `shacl_conformant`
//! - `shacl_violation`
//! - `shex_conformant`
//! - `shex_unbalanced_comment_brackets`
//! - `shapes_compile_bad_datatypes_non_object` (exercises `op: "shapes_import"`,
//!   where `datatype_map` lives in `src/abi/ops/shapes_schema.rs`)

use std::time::Instant;

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const SHACL_SHAPES: &str = r#"
@prefix ex: <http://example.org/> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  sh:property [ sh:path ex:name ; sh:datatype xsd:string ; sh:minCount 1 ] .
"#;

const SHACL_GOOD_DATA: &str = r#"
<http://example.org/alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Person> .
<http://example.org/alice> <http://example.org/name> "Alice"^^<http://www.w3.org/2001/XMLSchema#string> .
"#;

const SHACL_BAD_DATA: &str = r#"
<http://example.org/bob> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Person> .
"#;

const SHEX_GOOD_SCHEMA: &str = "PREFIX u: <urn:>\nPREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\nu:P { u:name xsd:string }\n";
const SHEX_GOOD_DATA: &str = "<urn:alice> <urn:name> \"Alice\" .\n";

const MAX_SHEX_SCHEMA_DEPTH: usize = 512;

fn shacl_req(data: &str) -> Value {
    json!({
        "op": "shacl",
        "data": {"text": data, "dialect": "ntriples"},
        "shapes": SHACL_SHAPES,
    })
}

fn shex_req(schema: &str, data: &str, map: &str) -> Value {
    json!({
        "op": "shex",
        "data": {"text": data, "dialect": "ntriples"},
        "schema": schema,
        "schema_dialect": "shexc",
        "map": map,
    })
}

/// Construct a ShExC schema whose real bracket depth is 600 (> 512), with 300
/// unbalanced `}` inside a `#` comment between the two `{` runs. If comment
/// skipping is broken, depth drops back to 0 and max reports 300 (bypass).
fn shex_deep_with_comment_closers() -> String {
    let mut s = String::from("PREFIX u: <urn:>\nu:P ");
    s.push_str(&"{".repeat(300));
    s.push_str("\n# ");
    s.push_str(&"}".repeat(300));
    s.push('\n');
    s.push_str(&"{".repeat(300));
    s.push_str(" u:name . ");
    s.push_str(&"}".repeat(600));
    s
}

fn bad_datatypes_import_req() -> Value {
    json!({
        "op": "shapes_import",
        "format": "json_schema",
        "schema": "{}",
        "primary_prefix": "ex",
        "prefixes": {"ex": "http://example.org/"},
        "datatypes": "not-an-object",
    })
}

fn timed_call(cell: &str, req: &Value) -> (Value, u128) {
    let t0 = Instant::now();
    let resp = call_json(req);
    let us = t0.elapsed().as_micros();
    println!("jtbd_cell={cell} ok={} elapsed_us={us}", resp["ok"]);
    (resp, us)
}

#[test]
fn jtbd_shacl_shex_matrix_court() {
    let cells: [(&str, Value); 5] = [
        ("shacl_conformant", shacl_req(SHACL_GOOD_DATA)),
        ("shacl_violation", shacl_req(SHACL_BAD_DATA)),
        (
            "shex_conformant",
            shex_req(SHEX_GOOD_SCHEMA, SHEX_GOOD_DATA, "<urn:alice>@<urn:P>"),
        ),
        (
            "shex_unbalanced_comment_brackets",
            shex_req(
                &shex_deep_with_comment_closers(),
                SHEX_GOOD_DATA,
                "<urn:alice>@<urn:P>",
            ),
        ),
        (
            "shapes_compile_bad_datatypes_non_object",
            bad_datatypes_import_req(),
        ),
    ];

    let mut timings = Vec::with_capacity(cells.len());

    // 1. shacl_conformant
    let (shacl_ok, us) = timed_call(cells[0].0, &cells[0].1);
    timings.push((cells[0].0, us));
    assert_eq!(shacl_ok["ok"], true, "shacl_conformant: {shacl_ok}");
    assert_eq!(shacl_ok["conforms"], true, "shacl_conformant: {shacl_ok}");
    assert!(
        shacl_ok["results"].as_array().is_some_and(Vec::is_empty),
        "shacl_conformant must have empty results: {shacl_ok}"
    );

    // 2. shacl_violation (must flip cleanly on identical shapes)
    let (shacl_bad, us) = timed_call(cells[1].0, &cells[1].1);
    timings.push((cells[1].0, us));
    assert_eq!(shacl_bad["ok"], true, "shacl_violation: {shacl_bad}");
    assert_eq!(shacl_bad["conforms"], false, "shacl_violation: {shacl_bad}");
    assert!(
        shacl_bad["results"]
            .as_array()
            .is_some_and(|r| !r.is_empty()),
        "shacl_violation must report at least one violation: {shacl_bad}"
    );
    assert!(
        shacl_bad["results"][0]["focus"]
            .as_str()
            .is_some_and(|s| s.contains("http://example.org/bob")),
        "shacl_violation focus must identify bob: {shacl_bad}"
    );
    assert!(
        shacl_bad["results"][0]["path"]
            .as_str()
            .is_some_and(|s| s.contains("http://example.org/name")),
        "shacl_violation path must identify ex:name: {shacl_bad}"
    );
    assert!(
        shacl_bad["results"][0]["component"]
            .as_str()
            .is_some_and(|s| s.contains("MinCount")),
        "shacl_violation component must be MinCount: {shacl_bad}"
    );
    assert_ne!(
        shacl_ok["conforms"], shacl_bad["conforms"],
        "SHACL conformant/violation must flip on identical shapes"
    );

    // 3. shex_conformant
    let (shex_ok, us) = timed_call(cells[2].0, &cells[2].1);
    timings.push((cells[2].0, us));
    assert_eq!(shex_ok["ok"], true, "shex_conformant: {shex_ok}");
    assert_eq!(shex_ok["conforms"], true, "shex_conformant: {shex_ok}");
    assert_eq!(
        shex_ok["entries"].as_array().map(Vec::len),
        Some(1),
        "shex_conformant must evaluate exactly one shape-map entry (non-vacuous): {shex_ok}"
    );
    assert_eq!(
        shex_ok["entries"][0]["status"], "Conformant",
        "shex_conformant entry must be Conformant: {shex_ok}"
    );

    // 4. shex_unbalanced_comment_brackets
    let (shex_deep, us) = timed_call(cells[3].0, &cells[3].1);
    timings.push((cells[3].0, us));
    assert_eq!(
        shex_deep["ok"], false,
        "unbalanced `}}}}` inside `#` comment must not bypass depth check: {shex_deep}"
    );
    assert_eq!(
        shex_deep["error"]["kind"], "ResourceLimit",
        "shex_unbalanced_comment_brackets: {shex_deep}"
    );
    assert_eq!(
        shex_deep["error"]["details"]["limit"], "shex_schema_depth",
        "shex_unbalanced_comment_brackets: {shex_deep}"
    );
    assert_eq!(
        shex_deep["error"]["details"]["observed"], 600,
        "shex_unbalanced_comment_brackets: {shex_deep}"
    );
    assert_eq!(
        shex_deep["error"]["details"]["max"], MAX_SHEX_SCHEMA_DEPTH,
        "shex_unbalanced_comment_brackets: {shex_deep}"
    );

    // 5. shapes_compile_bad_datatypes_non_object (op: "shapes_import")
    let (bad_dt, us) = timed_call(cells[4].0, &cells[4].1);
    timings.push((cells[4].0, us));
    assert_eq!(
        bad_dt["ok"], false,
        "datatypes: \"not-an-object\" must refuse, never default to XSD: {bad_dt}"
    );
    assert_eq!(
        bad_dt["error"]["kind"], "Unsupported",
        "shapes_compile_bad_datatypes_non_object: {bad_dt}"
    );
    assert!(
        bad_dt["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("`datatypes` must be an object")),
        "expected datatypes refusal message in {bad_dt}"
    );

    assert_eq!(timings.len(), 5);
}
