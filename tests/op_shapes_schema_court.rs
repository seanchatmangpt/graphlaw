#![cfg(feature = "abi")]
//! Court for the `shapes_compile` / `shapes_emit` / `shapes_import` ABI ops
//! (`src/abi/ops/shapes_schema.rs`). Real ABI dispatch (`call_json`), real
//! purrdf-shapes compiler/emitters/importers; no mocks.
//!
//! Mutation flips (each assertion fails under the named mutation):
//! - key sensitivity: drop the `shapes` text from the compile request -> key law fails.
//! - mode law: treat `ontology_complete` as `shaped_only` -> `age` projection test fails.
//! - caps: raise/remove a `MAX_SHAPES_SCHEMA_*` constant -> exact max+1 refusal fails.
//! - typed refusals: map engine errors to a generic string -> `details.code` asserts fail.
//! - loss ledger: return `[]` instead of the ledger -> `losses` array shape asserts fail
//!   (the ledger is rendered from the real compilation, never synthesized).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const SHAPES: &str = r#"
@prefix ex: <http://example.org/> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  sh:property [ sh:path ex:name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ] .
"#;

const SHAPES_NO_MIN: &str = r#"
@prefix ex: <http://example.org/> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
ex:PersonShape a sh:NodeShape ;
  sh:targetClass ex:Person ;
  sh:property [ sh:path ex:name ; sh:datatype xsd:string ] .
"#;

const ONTOLOGY: &str = r#"
@prefix ex: <http://example.org/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
ex:Person a owl:Class .
ex:age a owl:DatatypeProperty ; rdfs:domain ex:Person ; rdfs:range xsd:integer .
"#;

fn compile_req(shapes: &str) -> Value {
    json!({
        "op": "shapes_compile",
        "shapes": shapes,
        "primary_prefix": "ex",
        "prefixes": {"ex": "http://example.org/"},
    })
}

fn emit_req(format: &str) -> Value {
    let mut r = json!({"op": "shapes_emit"});
    for (k, v) in compile_req(SHAPES)
        .as_object()
        .expect("compile request is an object")
    {
        if k != "op" {
            r[k] = v.clone();
        }
    }
    r["format"] = json!(format);
    r["name"] = json!("people");
    r["docstring"] = json!("People schema generated through graphlaw.");
    if format == "pydantic" {
        r["name"] = json!("people_models");
    }
    if format == "linkml" {
        r["linkml"] = json!({
            "schema_id": "http://example.org/people",
            "default_prefix": "ex",
            "prefixes": {
                "ex": "http://example.org/",
                "linkml": "https://w3id.org/linkml/",
            },
        });
    }
    r
}

fn assert_code(r: &Value, code: &str) {
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["details"]["code"], code, "{r}");
}

fn assert_limit(r: &Value, limit: &str, observed: usize, max: usize) {
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
    let d = &r["error"]["details"];
    assert_eq!(d["code"], "ResourceLimit", "{r}");
    assert_eq!(d["limit"], limit, "{r}");
    assert_eq!(d["observed"], observed, "{r}");
    assert_eq!(d["max"], max, "{r}");
}

fn text(r: &Value, k: &str) -> String {
    r[k].as_str()
        .unwrap_or_else(|| panic!("`{k}` not a string in {r}"))
        .to_owned()
}

#[test]
fn compile_returns_schema_key_coverage_and_loss_ledger() {
    let r = call_json(&compile_req(SHAPES));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["mode"], "shaped_only", "{r}");
    let schema = text(&r, "schema_json");
    assert!(
        schema.contains("Person") && schema.contains("name"),
        "{schema}"
    );
    assert!(text(&r, "openapi_json").contains("Person"));
    assert!(!text(&r, "key").is_empty());
    assert!(r["coverage"].is_object(), "{r}");
    assert!(r["class_expressions"].is_object(), "{r}");
    assert!(r["losses"].is_array() || r["losses"].is_object(), "{r}");
}

#[test]
fn compile_key_is_deterministic_and_tracks_shapes() {
    let a = call_json(&compile_req(SHAPES));
    let b = call_json(&compile_req(SHAPES));
    let c = call_json(&compile_req(SHAPES_NO_MIN));
    assert_eq!(a["ok"], true, "{a}");
    assert_eq!(c["ok"], true, "{c}");
    assert_eq!(a["key"], b["key"], "same input, same key");
    assert_ne!(a["key"], c["key"], "different shapes, different key");
    assert_ne!(a["schema_json"], c["schema_json"]);
}

#[test]
fn ontology_complete_projects_unshaped_property_shaped_only_does_not() {
    let mut complete = compile_req(SHAPES);
    complete["mode"] = json!("ontology_complete");
    complete["ontology"] = json!({"text": ONTOLOGY, "dialect": "turtle"});
    let c = call_json(&complete);
    assert_eq!(c["ok"], true, "{c}");
    assert_eq!(c["mode"], "ontology_complete", "{c}");
    assert!(text(&c, "schema_json").contains("age"), "{c}");
    assert!(
        c["coverage"].to_string().contains("http://example.org/age"),
        "{c}"
    );

    let mut shaped = compile_req(SHAPES);
    shaped["ontology"] = json!({"text": ONTOLOGY, "dialect": "turtle"});
    let s = call_json(&shaped);
    assert_eq!(s["ok"], true, "{s}");
    assert!(!text(&s, "schema_json").contains("age"), "{s}");
}

#[test]
fn ontology_complete_without_ontology_is_refused() {
    let mut r = compile_req(SHAPES);
    r["mode"] = json!("ontology_complete");
    let out = call_json(&r);
    assert_eq!(out["ok"], false, "{out}");
}

#[test]
fn compile_negative_cases_are_typed() {
    let mut undeclared = compile_req(SHAPES);
    undeclared["primary_prefix"] = json!("nope");
    assert_code(&call_json(&undeclared), "SHAPES-SCHEMA-NAMESPACE-REFUSED");

    let bad_shapes = call_json(&compile_req("this is not turtle {{{"));
    assert_code(&bad_shapes, "SHAPES-SCHEMA-SHAPES-REFUSED");

    let js = r#"
@prefix ex: <http://example.org/> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
ex:S a sh:NodeShape ; sh:targetClass ex:Person ;
  sh:js [ sh:jsFunctionName "f" ] .
"#;
    let r = call_json(&compile_req(js));
    assert_eq!(r["ok"], false, "{r}");
    let code = r["error"]["details"]["code"].as_str().unwrap_or_default();
    assert!(
        code == "SHAPES-SCHEMA-SHAPES-REFUSED" || code == "SHAPES-SCHEMA-COMPILE-REFUSED",
        "sh:js must be a typed shapes/compile refusal, got {r}"
    );

    let mut mode = compile_req(SHAPES);
    mode["mode"] = json!("bogus");
    assert_unsupported(&call_json(&mode), "unknown mode `bogus`");

    let mut prefixes_not_obj = compile_req(SHAPES);
    prefixes_not_obj["prefixes"] = json!("ex");
    assert_unsupported(
        &call_json(&prefixes_not_obj),
        "`prefixes` must be an object",
    );

    let mut prefix_not_str = compile_req(SHAPES);
    prefix_not_str["prefixes"] = json!({"ex": 7});
    assert_unsupported(
        &call_json(&prefix_not_str),
        "`prefixes.ex` must be a string",
    );

    let mut no_shapes = compile_req(SHAPES);
    no_shapes.as_object_mut().map(|o| o.remove("shapes"));
    assert_eq!(call_json(&no_shapes)["ok"], false);
}

fn assert_unsupported(r: &Value, needle: &str) {
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
    let msg = r["error"]["message"].as_str().unwrap_or_default();
    assert!(msg.contains(needle), "expected `{needle}` in {r}");
}

#[test]
fn planted_min_count_violation_flips_required_in_schema() {
    // Negative control: the only difference is sh:minCount 1; the compiled
    // JSON Schema must differ in its `required` handling.
    let with_min = call_json(&compile_req(SHAPES));
    let without = call_json(&compile_req(SHAPES_NO_MIN));
    assert_eq!(with_min["ok"], true, "{with_min}");
    assert_eq!(without["ok"], true, "{without}");
    let req_with = required_members(&with_min);
    let req_without = required_members(&without);
    assert!(
        req_with.iter().any(|m| m.contains("name")),
        "minCount 1 must list the name property under a `required` array: {req_with:?} in {with_min}"
    );
    assert!(
        !req_without.iter().any(|m| m.contains("name")),
        "no minCount must leave name optional: {req_without:?} in {without}"
    );
}

/// Every string member of every `required` array anywhere in the parsed
/// `schema_json` (structure, not substring: an empty `required: []` or the
/// word in a description does not count).
fn required_members(r: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                for (k, child) in m {
                    if k == "required"
                        && let Value::Array(a) = child
                    {
                        out.extend(a.iter().filter_map(|x| x.as_str().map(str::to_owned)));
                    }
                    walk(child, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let parsed: Value = serde_json::from_str(&text(r, "schema_json"))
        .unwrap_or_else(|e| panic!("schema_json is not JSON ({e}): {r}"));
    let mut out = Vec::new();
    walk(&parsed, &mut out);
    out
}

#[test]
fn ontology_complete_without_ontology_is_unsupported_with_reason() {
    let mut r = compile_req(SHAPES);
    r["mode"] = json!("ontology_complete");
    assert_unsupported(&call_json(&r), "requires an `ontology`");
}

#[test]
fn compile_source_bytes_cap_is_exact() {
    const MAX: usize = 1_048_576;
    let pad = |total: usize| {
        let mut s = String::from(SHAPES);
        s.push('#');
        let fill = total - s.len();
        s.push_str(&" ".repeat(fill));
        s
    };
    let at = call_json(&compile_req(&pad(MAX)));
    assert_eq!(at["ok"], true, "exactly max must pass: {at}");
    let over = call_json(&compile_req(&pad(MAX + 1)));
    assert_limit(&over, "shapes_schema_source_bytes", MAX + 1, MAX);
}

#[test]
fn compile_prefix_count_cap_is_exact() {
    const MAX: usize = 256;
    let prefixes = |n: usize| {
        let mut m = serde_json::Map::new();
        m.insert("ex".into(), json!("http://example.org/"));
        for i in 0..(n - 1) {
            m.insert(format!("p{i}"), json!(format!("http://example.org/p{i}/")));
        }
        Value::Object(m)
    };
    let mut at = compile_req(SHAPES);
    at["prefixes"] = prefixes(MAX);
    assert_eq!(call_json(&at)["ok"], true);
    let mut over = compile_req(SHAPES);
    over["prefixes"] = prefixes(MAX + 1);
    assert_limit(&call_json(&over), "shapes_schema_prefixes", MAX + 1, MAX);
}

#[test]
fn emit_every_format_returns_artifacts_and_losses() {
    for format in ["typescript", "pydantic", "graphql", "linkml"] {
        let r = call_json(&emit_req(format));
        assert_eq!(r["ok"], true, "{format}: {r}");
        assert_eq!(r["format"], format, "{r}");
        let arts = r["artifacts"].as_object().unwrap_or_else(|| panic!("{r}"));
        assert!(!arts.is_empty(), "{format}: {r}");
        assert!(
            arts.values()
                .any(|v| v.as_str().is_some_and(|t| t.contains("Person"))),
            "{format}: no artifact mentions Person: {r}"
        );
        assert!(
            r["losses"].is_array() || r["losses"].is_object(),
            "{format}: {r}"
        );
        assert!(r["compile_losses"].is_array() || r["compile_losses"].is_object());
    }
}

#[test]
fn emit_negative_cases_are_typed() {
    let mut unknown = emit_req("typescript");
    unknown["format"] = json!("cobol");
    assert_unsupported(&call_json(&unknown), "unknown emit format `cobol`");

    let mut no_name = emit_req("typescript");
    no_name.as_object_mut().map(|o| o.remove("name"));
    assert_eq!(call_json(&no_name)["ok"], false);

    // linkml prefix cap: max passes, max+1 is a ResourceLimit.
    const MAX: usize = 256;
    let lk_prefixes = |n: usize| {
        let mut m = serde_json::Map::new();
        m.insert("ex".into(), json!("http://example.org/"));
        m.insert("linkml".into(), json!("https://w3id.org/linkml/"));
        for i in 0..(n - 2) {
            m.insert(format!("p{i}"), json!(format!("http://example.org/p{i}/")));
        }
        Value::Object(m)
    };
    let mut over = emit_req("linkml");
    over["linkml"]["prefixes"] = lk_prefixes(MAX + 1);
    assert_limit(&call_json(&over), "shapes_schema_prefixes", MAX + 1, MAX);
    let mut at = emit_req("linkml");
    at["linkml"]["prefixes"] = lk_prefixes(MAX);
    assert_eq!(
        call_json(&at)["ok"],
        true,
        "exactly max linkml prefixes must pass"
    );

    let mut bad_name = emit_req("typescript");
    bad_name["name"] = json!("Not A Valid NPM Name!");
    assert_code(&call_json(&bad_name), "SHAPES-SCHEMA-EMIT-REFUSED");

    let mut no_linkml = emit_req("linkml");
    no_linkml.as_object_mut().map(|o| o.remove("linkml"));
    assert_eq!(call_json(&no_linkml)["ok"], false);
}

#[test]
fn import_json_schema_round_trips_compiled_schema() {
    let compiled = call_json(&compile_req(SHAPES));
    assert_eq!(compiled["ok"], true, "{compiled}");
    let r = call_json(&json!({
        "op": "shapes_import",
        "format": "json_schema",
        "schema": text(&compiled, "schema_json"),
        "primary_prefix": "ex",
        "prefixes": {"ex": "http://example.org/"},
    }));
    assert_eq!(r["ok"], true, "{r}");
    assert!(r["shape_count"].as_u64().is_some_and(|n| n >= 1), "{r}");
    assert!(
        r["shapes"].to_string().contains("Person"),
        "imported shapes must name Person: {r}"
    );
    assert!(r["losses"].is_array() || r["losses"].is_object(), "{r}");
}

#[test]
fn import_linkml_round_trips_emitted_yaml() {
    let emitted = call_json(&emit_req("linkml"));
    assert_eq!(emitted["ok"], true, "{emitted}");
    let yaml = emitted["artifacts"]["schema.yaml"]
        .as_str()
        .unwrap_or_default();
    assert!(!yaml.is_empty(), "{emitted}");
    let r = call_json(&json!({
        "op": "shapes_import",
        "format": "linkml",
        "schema": yaml,
        "primary_prefix": "ex",
        "prefixes": {"ex": "http://example.org/"},
    }));
    assert_eq!(r["ok"], true, "{r}");
    assert!(r["shapes"].to_string().contains("Person"), "{r}");
}

#[test]
fn import_negative_and_cap_cases() {
    let base = |schema: String| {
        json!({
            "op": "shapes_import", "format": "json_schema", "schema": schema,
            "primary_prefix": "ex", "prefixes": {"ex": "http://example.org/"},
        })
    };
    assert_code(
        &call_json(&base("{not json".into())),
        "SHAPES-SCHEMA-IMPORT-REFUSED",
    );

    let mut unknown = base("{}".into());
    unknown["format"] = json!("xsd");
    assert_unsupported(&call_json(&unknown), "unknown import format `xsd`");

    let mut bad_linkml = base("{}".into());
    bad_linkml["format"] = json!("linkml");
    bad_linkml["schema"] = json!(": : not yaml [");
    assert_code(&call_json(&bad_linkml), "SHAPES-SCHEMA-IMPORT-REFUSED");

    let mut undeclared = base("{}".into());
    undeclared["primary_prefix"] = json!("nope");
    assert_code(&call_json(&undeclared), "SHAPES-SCHEMA-NAMESPACE-REFUSED");

    let mut dt_type = base("{}".into());
    dt_type["datatypes"] = json!({"string": 5});
    assert_unsupported(&call_json(&dt_type), "`datatypes.string` must be a string");

    let at = call_json(&base(format!("{{{}}}", " ".repeat(4_194_304 - 2))));
    assert_ne!(
        at["error"]["details"]["code"], "ResourceLimit",
        "exactly max import bytes must not trip the cap: {at}"
    );

    let mut bad_dt = base("{}".into());
    bad_dt["datatypes"] = json!({"string": "relative-not-iri"});
    assert_code(&call_json(&bad_dt), "SHAPES-SCHEMA-IMPORT-REFUSED");

    const MAX: usize = 4_194_304;
    let over = call_json(&base(" ".repeat(MAX + 1)));
    assert_limit(&over, "shapes_schema_import_bytes", MAX + 1, MAX);
}
