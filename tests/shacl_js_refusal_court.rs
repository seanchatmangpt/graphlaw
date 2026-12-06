//! SHACL-JS (`sh:js`) refusal court. Register row: `SHACL-JS-REFUSED` in
//! `docs/refusals.md`. Goes through the real ABI op `shacl`; no mocks.

use serde_json::{Value, json};

const PFX: &str = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n\
@prefix ex: <http://example.org/> .\n";

fn call(shapes_body: &str, data_body: &str) -> Value {
    graphlaw::abi::call_json(&json!({
        "op": "shacl",
        "data": {"text": format!("{PFX}{data_body}"), "dialect": "turtle"},
        "shapes": format!("{PFX}{shapes_body}"),
    }))
}

#[test]
fn sh_js_shape_refuses_with_named_message() {
    let shapes = "ex:S a sh:NodeShape ; sh:targetClass ex:T ;\n\
      sh:js [ a sh:JSConstraint ; sh:jsFunctionName \"f\" ] .\n";
    let resp = call(shapes, "ex:x a ex:T .\n");
    assert_eq!(resp["ok"], json!(false), "sh:js must refuse: {resp}");
    let detail_msg = resp["error"]["details"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("details.message must be a string: {resp}"));
    assert!(!detail_msg.is_empty(), "{resp}");
    assert_eq!(resp["error"]["message"], json!(detail_msg), "{resp}");
    assert!(
        resp.get("conforms").is_none(),
        "refusal must carry no verdict: {resp}"
    );
    assert_eq!(resp["error"]["kind"], json!("ShaclJs"), "{resp}");
    assert_eq!(
        resp["error"]["details"]["code"],
        json!("SHACL-JS-REFUSED"),
        "{resp}"
    );
}

#[test]
fn shapes_without_sh_js_still_admit() {
    // Flip guard: the refusal is specific to sh:js, not to the shacl op.
    let shapes = "ex:S a sh:NodeShape ; sh:targetClass ex:T ;\n\
      sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n";
    let resp = call(shapes, "ex:x a ex:T ; ex:name \"a\" .\n");
    assert_eq!(resp["ok"], json!(true), "{resp}");
    assert_eq!(resp["conforms"], json!(true), "{resp}");
}
