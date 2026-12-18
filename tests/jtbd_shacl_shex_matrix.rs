#![cfg(feature = "abi")]
//! Joe Armstrong-style JTBD cross-product benchmark court for SHACL / ShEx /
//! schema-import validation via `graphlaw::abi::call_json`.
//!
//! Job: Validate RDF graphs against SHACL/ShEx shapes with bounded depth and
//! refuse malformed schema-import datatype maps across 10 cells:
//! - `shacl_conformant`
//! - `shacl_violation`
//! - `shacl_datatype_violation`
//! - `shacl_depth_guard_refusal`
//! - `shex_conformant`
//! - `shex_violation`
//! - `shex_unbalanced_comment_brackets`
//! - `shex_comment_openers_do_not_inflate_depth`
//! - `shapes_compile_bad_datatypes_non_object` (exercises `op: "shapes_import"`,
//!   where `datatype_map` lives in `src/abi/ops/shapes_schema.rs`)
//! - `shapes_import_bad_datatype_value_non_string`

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

const SHACL_WRONG_DATATYPE_DATA: &str = r#"
<http://example.org/carol> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Person> .
<http://example.org/carol> <http://example.org/name> "42"^^<http://www.w3.org/2001/XMLSchema#integer> .
"#;

const SHEX_GOOD_SCHEMA: &str = "PREFIX u: <urn:>\nPREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\nu:P { u:name xsd:string }\n";
const SHEX_GOOD_DATA: &str = "<urn:alice> <urn:name> \"Alice\" .\n";
const SHEX_BAD_DATA: &str =
    "<urn:bob> <urn:name> \"42\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n";

const MAX_SHEX_SCHEMA_DEPTH: usize = 512;
const MAX_SHACL_VALIDATION_DEPTH: usize = 16;

fn shacl_req_with_shapes(data: &str, shapes: &str) -> Value {
    json!({
        "op": "shacl",
        "data": {"text": data, "dialect": "ntriples"},
        "shapes": shapes,
    })
}

fn shacl_req(data: &str) -> Value {
    shacl_req_with_shapes(data, SHACL_SHAPES)
}

/// Acyclic `sh:node` chain of `edges` links (`s0 -> s1 -> ... -> s(edges)`).
fn shacl_node_chain(edges: usize) -> String {
    let mut s = String::from(
        "@prefix ex: <http://example.org/> .\n@prefix sh: <http://www.w3.org/ns/shacl#> .\n",
    );
    for i in 0..edges {
        s.push_str(&format!(
            "ex:s{i} a sh:NodeShape ; sh:targetNode ex:x ; sh:node ex:s{} .\n",
            i + 1
        ));
    }
    s.push_str(&format!("ex:s{edges} a sh:NodeShape .\n"));
    s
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

fn shex_comment_openers_schema() -> String {
    let mut s =
        String::from("PREFIX u: <urn:>\nPREFIX xsd: <http://www.w3.org/2001/XMLSchema#>\n# ");
    s.push_str(&"{".repeat(600));
    s.push_str("\nu:P { u:name xsd:string }\n");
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

fn bad_datatype_value_import_req() -> Value {
    json!({
        "op": "shapes_import",
        "format": "json_schema",
        "schema": "{}",
        "primary_prefix": "ex",
        "prefixes": {"ex": "http://example.org/"},
        "datatypes": {"string": 123},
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
    let cells: [(&str, Value); 10] = [
        ("shacl_conformant", shacl_req(SHACL_GOOD_DATA)),
        ("shacl_violation", shacl_req(SHACL_BAD_DATA)),
        (
            "shacl_datatype_violation",
            shacl_req(SHACL_WRONG_DATATYPE_DATA),
        ),
        (
            "shacl_depth_guard_refusal",
            shacl_req_with_shapes(
                "<http://example.org/x> <http://example.org/p> \"v\" .\n",
                &shacl_node_chain(MAX_SHACL_VALIDATION_DEPTH + 1),
            ),
        ),
        (
            "shex_conformant",
            shex_req(SHEX_GOOD_SCHEMA, SHEX_GOOD_DATA, "<urn:alice>@<urn:P>"),
        ),
        (
            "shex_violation",
            shex_req(SHEX_GOOD_SCHEMA, SHEX_BAD_DATA, "<urn:bob>@<urn:P>"),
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
            "shex_comment_openers_do_not_inflate_depth",
            shex_req(
                &shex_comment_openers_schema(),
                SHEX_GOOD_DATA,
                "<urn:alice>@<urn:P>",
            ),
        ),
        (
            "shapes_compile_bad_datatypes_non_object",
            bad_datatypes_import_req(),
        ),
        (
            "shapes_import_bad_datatype_value_non_string",
            bad_datatype_value_import_req(),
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
    assert!(
        shacl_ok["inferred"].as_array().is_some_and(Vec::is_empty),
        "shacl_conformant without entailment regime must infer nothing: {shacl_ok}"
    );

    // 2. shacl_violation (must flip cleanly on identical shapes)
    let (shacl_bad, us) = timed_call(cells[1].0, &cells[1].1);
    timings.push((cells[1].0, us));
    assert_eq!(shacl_bad["ok"], true, "shacl_violation: {shacl_bad}");
    assert_eq!(shacl_bad["conforms"], false, "shacl_violation: {shacl_bad}");
    assert_eq!(
        shacl_bad["results"].as_array().map(Vec::len),
        Some(1),
        "shacl_violation must report exactly one violation: {shacl_bad}"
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
            .is_some_and(|s| s.contains("http://www.w3.org/ns/shacl#MinCountConstraintComponent")),
        "shacl_violation component must be sh:MinCountConstraintComponent: {shacl_bad}"
    );
    assert_eq!(
        shacl_bad["results"][0]["severity"], "Violation",
        "shacl_violation severity must be Violation: {shacl_bad}"
    );
    assert!(
        shacl_bad["results"][0]["shape"]
            .as_str()
            .is_some_and(|s| s.starts_with("_:")),
        "shacl_violation sourceShape must be the property-shape blank node: {shacl_bad}"
    );
    assert_ne!(
        shacl_ok["conforms"], shacl_bad["conforms"],
        "SHACL conformant/violation must flip on identical shapes"
    );

    // 3. shacl_datatype_violation (catches validators that ignore sh:datatype)
    let (shacl_dt, us) = timed_call(cells[2].0, &cells[2].1);
    timings.push((cells[2].0, us));
    assert_eq!(shacl_dt["ok"], true, "shacl_datatype_violation: {shacl_dt}");
    assert_eq!(
        shacl_dt["conforms"], false,
        "shacl_datatype_violation: {shacl_dt}"
    );
    assert_eq!(
        shacl_dt["results"].as_array().map(Vec::len),
        Some(1),
        "shacl_datatype_violation must report exactly one violation: {shacl_dt}"
    );
    assert!(
        shacl_dt["results"][0]["focus"]
            .as_str()
            .is_some_and(|s| s.contains("http://example.org/carol")),
        "shacl_datatype_violation focus must identify carol: {shacl_dt}"
    );
    assert!(
        shacl_dt["results"][0]["path"]
            .as_str()
            .is_some_and(|s| s.contains("http://example.org/name")),
        "shacl_datatype_violation path must identify ex:name: {shacl_dt}"
    );
    assert!(
        shacl_dt["results"][0]["component"]
            .as_str()
            .is_some_and(|s| s.contains("http://www.w3.org/ns/shacl#DatatypeConstraintComponent")),
        "shacl_datatype_violation component must be sh:DatatypeConstraintComponent: {shacl_dt}"
    );
    assert_eq!(
        shacl_dt["results"][0]["severity"], "Violation",
        "shacl_datatype_violation severity must be Violation: {shacl_dt}"
    );
    assert!(
        shacl_dt["results"][0]["value"]
            .as_str()
            .is_some_and(|s| s.contains("42")),
        "shacl_datatype_violation value must identify offending literal 42: {shacl_dt}"
    );

    // 4. shacl_depth_guard_refusal (17-edge sh:node chain must refuse typed)
    let (shacl_deep, us) = timed_call(cells[3].0, &cells[3].1);
    timings.push((cells[3].0, us));
    assert_eq!(
        shacl_deep["ok"], false,
        "shacl_depth_guard_refusal must fail closed: {shacl_deep}"
    );
    assert_eq!(
        shacl_deep["error"]["kind"], "ResourceLimit",
        "shacl_depth_guard_refusal: {shacl_deep}"
    );
    assert_eq!(
        shacl_deep["error"]["details"]["limit"], "shacl_validation_depth",
        "shacl_depth_guard_refusal: {shacl_deep}"
    );
    assert_eq!(
        shacl_deep["error"]["details"]["observed"],
        MAX_SHACL_VALIDATION_DEPTH + 1,
        "shacl_depth_guard_refusal: {shacl_deep}"
    );
    assert_eq!(
        shacl_deep["error"]["details"]["max"], MAX_SHACL_VALIDATION_DEPTH,
        "shacl_depth_guard_refusal: {shacl_deep}"
    );

    // 5. shex_conformant
    let (shex_ok, us) = timed_call(cells[4].0, &cells[4].1);
    timings.push((cells[4].0, us));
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
    assert!(
        shex_ok["entries"][0]["node"]
            .to_string()
            .contains("urn:alice"),
        "shex_conformant node must identify urn:alice: {shex_ok}"
    );
    assert!(
        shex_ok["entries"][0]["shape"]
            .as_str()
            .is_some_and(|s| s.contains("urn:P")),
        "shex_conformant shape must identify urn:P: {shex_ok}"
    );

    // 6. shex_violation (catches a ShEx validator that always reports Conformant)
    let (shex_bad, us) = timed_call(cells[5].0, &cells[5].1);
    timings.push((cells[5].0, us));
    assert_eq!(shex_bad["ok"], true, "shex_violation: {shex_bad}");
    assert_eq!(shex_bad["conforms"], false, "shex_violation: {shex_bad}");
    assert_eq!(
        shex_bad["entries"].as_array().map(Vec::len),
        Some(1),
        "shex_violation must evaluate exactly one shape-map entry: {shex_bad}"
    );
    assert_eq!(
        shex_bad["entries"][0]["status"], "Nonconformant",
        "shex_violation entry must be Nonconformant: {shex_bad}"
    );
    assert!(
        shex_bad["entries"][0]["node"]
            .to_string()
            .contains("urn:bob"),
        "shex_violation node must identify urn:bob: {shex_bad}"
    );
    assert_ne!(
        shex_ok["conforms"], shex_bad["conforms"],
        "ShEx conformant/violation must flip on identical schema"
    );

    // 7. shex_unbalanced_comment_brackets
    let (shex_deep, us) = timed_call(cells[6].0, &cells[6].1);
    timings.push((cells[6].0, us));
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

    // 8. shex_comment_openers_do_not_inflate_depth
    let (shex_cmt_open, us) = timed_call(cells[7].0, &cells[7].1);
    timings.push((cells[7].0, us));
    assert_eq!(
        shex_cmt_open["ok"], true,
        "`{{` inside `#` comment must not trip shex_schema_depth: {shex_cmt_open}"
    );
    assert_eq!(
        shex_cmt_open["conforms"], true,
        "shex_comment_openers_do_not_inflate_depth: {shex_cmt_open}"
    );

    // 9. shapes_compile_bad_datatypes_non_object (op: "shapes_import")
    let (bad_dt, us) = timed_call(cells[8].0, &cells[8].1);
    timings.push((cells[8].0, us));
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

    // 10. shapes_import_bad_datatype_value_non_string
    let (bad_dt_val, us) = timed_call(cells[9].0, &cells[9].1);
    timings.push((cells[9].0, us));
    assert_eq!(
        bad_dt_val["ok"], false,
        "datatypes.string: 123 must refuse, never coerce: {bad_dt_val}"
    );
    assert_eq!(
        bad_dt_val["error"]["kind"], "Unsupported",
        "shapes_import_bad_datatype_value_non_string: {bad_dt_val}"
    );
    assert!(
        bad_dt_val["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("`datatypes.string` must be a string")),
        "expected datatypes.string refusal message in {bad_dt_val}"
    );

    assert_eq!(timings.len(), 10);
}
