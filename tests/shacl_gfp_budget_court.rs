//! SHACL cyclic-recursion (Gfp) retry bounds. Real ABI op `shacl` and the real parse entry;
//! no mocks. The pair/iteration counters trip during validation, so the production caps are
//! pinned by value and cyclic admission is exercised end to end.

use graphlaw::law::{SHACL_GFP_MAX_ITERATIONS, SHACL_GFP_MAX_PAIRS};
use serde_json::{Value, json};

const PFX: &str =
    "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n";

const CYCLIC: &str = "ex:A a sh:NodeShape ; sh:targetClass ex:T ;\n\
  sh:property [ sh:path ex:next ; sh:node ex:B ] .\n\
ex:B a sh:NodeShape ;\n\
  sh:property [ sh:path ex:next ; sh:node ex:A ] .\n";

fn shacl(shapes: &str, data: &str) -> Value {
    graphlaw::abi::call_json(&json!({
        "op": "shacl",
        "data": {"text": format!("{PFX}{data}"), "dialect": "turtle"},
        "shapes": format!("{PFX}{shapes}"),
    }))
}

#[test]
fn caps_are_pinned() {
    assert_eq!(SHACL_GFP_MAX_PAIRS, 100_000);
    assert_eq!(SHACL_GFP_MAX_ITERATIONS, 1_000);
}

#[test]
fn cyclic_shapes_are_admitted_and_validate() {
    let ok = shacl(CYCLIC, "ex:x a ex:T ; ex:next ex:y . ex:y ex:next ex:x .\n");
    assert_eq!(
        ok["ok"],
        json!(true),
        "cyclic shapes must admit under the Gfp retry: {ok}"
    );
    assert_eq!(ok["conforms"], json!(true), "{ok}");
}

#[test]
fn explicit_limit_entry_parses_cyclic_shapes() {
    let shapes = format!("{PFX}{CYCLIC}");
    graphlaw::law::parse_shapes_selecting_recursion_with_limits(&shapes, None, 10, 10)
        .expect("parse-time admission does not consume the validation budget");
}
