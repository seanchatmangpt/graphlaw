//! `sparql_update` court (Chicago: real `graphlaw::abi::call_json`, assert on the
//! returned dataset). Each case flips if the named guard in
//! `src/abi/ops/sparql_update.rs` is removed.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const DATA: &str = "<https://e/s> <https://e/p> \"1\" .\n<https://e/s> <https://e/p> \"2\" .\n";

fn run(update: &str) -> Value {
    call_json(&json!({
        "op": "sparql_update",
        "data": {"text": DATA, "dialect": "ntriples"},
        "update": update,
    }))
}

fn refusal_code(r: &Value) -> Option<&str> {
    r["error"]["details"]["code"].as_str()
}

#[test]
fn insert_data_adds_a_quad() {
    let r = run("INSERT DATA { <https://e/s> <https://e/p> \"3\" }");
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(
        (r["quads_before"].as_u64(), r["quads"].as_u64()),
        (Some(2), Some(3))
    );
    assert!(r["nquads"].as_str().unwrap().contains("\"3\""));
}

#[test]
fn delete_where_removes_matching_quads() {
    let r = run("DELETE WHERE { <https://e/s> <https://e/p> ?o }");
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["quads"].as_u64(), Some(0));
}

#[test]
fn multiple_operations_apply_in_order() {
    let r = run(
        "INSERT DATA { <https://e/a> <https://e/p> \"x\" } ; DELETE DATA { <https://e/s> <https://e/p> \"1\" }",
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["operations"].as_u64(), Some(2));
    assert_eq!(r["quads"].as_u64(), Some(2));
}

#[test]
fn load_is_refused_even_when_silent() {
    for q in [
        "LOAD <http://example.invalid/g>",
        "LOAD SILENT <http://example.invalid/g>",
    ] {
        let r = run(q);
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(refusal_code(&r), Some("SparqlUpdateLoadRefused"), "{r}");
    }
}

#[test]
fn service_is_refused_even_when_silent() {
    for q in [
        "INSERT { ?s <https://e/q> ?o } WHERE { SERVICE <http://example.invalid/sparql> { ?s ?p ?o } }",
        "INSERT { ?s <https://e/q> ?o } WHERE { SERVICE SILENT <http://example.invalid/sparql> { ?s ?p ?o } }",
    ] {
        let r = run(q);
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(refusal_code(&r), Some("SparqlUpdateServiceRefused"), "{r}");
    }
}

#[test]
fn service_word_in_string_or_iri_is_not_a_federation_call() {
    let r = run("INSERT DATA { <https://e/service> <https://e/p> \"SERVICE\" }");
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["quads"].as_u64(), Some(3));
}

#[test]
fn syntax_error_is_a_typed_engine_refusal() {
    let r = run("INSERT DATA { <https://e/s> <https://e/p> ");
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "EngineRejected");
}

#[test]
fn oversize_update_text_hits_byte_cap() {
    let big = format!(
        "INSERT DATA {{ <https://e/s> <https://e/p> \"{}\" }}",
        "a".repeat(1024 * 1024 + 1)
    );
    let r = run(&big);
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["kind"], "ResourceLimit");
    assert_eq!(r["error"]["details"]["limit"], "sparql_update_bytes");
}

#[test]
fn too_many_operations_hits_operation_cap() {
    let ops = vec!["INSERT DATA { <https://e/a> <https://e/p> \"x\" }"; 1_001].join(" ; ");
    let r = run(&ops);
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["details"]["limit"], "sparql_update_operations");
}

/// One subject/predicate with `n` distinct integer objects (object list), ~7 bytes
/// per quad so 100_001 quads stay well under the 1 MiB update-text cap.
fn compact_insert(n: usize) -> String {
    let objs: Vec<String> = (0..n).map(|i| i.to_string()).collect();
    let update = format!(
        "INSERT DATA {{ <https://e/s> <https://e/p> {} }}",
        objs.join(",")
    );
    assert!(
        update.len() < 1024 * 1024,
        "payload must stay under byte cap"
    );
    update
}

#[test]
fn too_many_data_quads_hits_data_cap() {
    let r = run(&compact_insert(100_001));
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["details"]["limit"], "sparql_update_data_quads");
}

#[test]
fn update_text_at_exact_byte_cap_is_admitted() {
    let base = "INSERT DATA { <https://e/s> <https://e/p> \"3\" }";
    let padded = format!("{base}{}", " ".repeat(1024 * 1024 - base.len()));
    assert_eq!(padded.len(), 1024 * 1024);
    let r = run(&padded);
    assert_eq!(
        r["ok"], true,
        "max must pass, max+1 must refuse: {}",
        r["error"]
    );
    assert_eq!(r["quads"].as_u64(), Some(3));
}

#[test]
fn operations_at_exact_cap_are_admitted() {
    let ops = vec!["INSERT DATA { <https://e/a> <https://e/p> \"x\" }"; 1_000].join(" ; ");
    let r = run(&ops);
    assert_eq!(r["ok"], true, "{}", r["error"]);
    assert_eq!(r["operations"].as_u64(), Some(1_000));
    assert_eq!(
        r["quads"].as_u64(),
        Some(3),
        "idempotent inserts add one quad"
    );
}

#[test]
fn data_quads_at_exact_cap_are_admitted() {
    let r = run(&compact_insert(100_000));
    assert_eq!(r["ok"], true, "{}", r["error"]);
    assert_eq!(r["quads"].as_u64(), Some(100_002));
}

#[test]
fn refusals_carry_no_dataset_payload() {
    // Negative control: a refused update must not leak a mutated dataset.
    for q in [
        "LOAD <http://example.invalid/g>",
        "INSERT { ?s <https://e/q> ?o } WHERE { SERVICE <http://example.invalid/s> { ?s ?p ?o } }",
        "INSERT DATA { <https://e/s> <https://e/p> ",
    ] {
        let r = run(q);
        assert_eq!(r["ok"], false, "{r}");
        assert!(r.get("nquads").is_none() && r.get("quads").is_none(), "{r}");
    }
}

#[test]
fn load_refusal_precedes_later_valid_operations() {
    let r =
        run("INSERT DATA { <https://e/a> <https://e/p> \"x\" } ; LOAD <http://example.invalid/g>");
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(refusal_code(&r), Some("SparqlUpdateLoadRefused"), "{r}");
}

#[test]
fn service_detection_flips_on_planted_keyword_vs_lookalikes() {
    // Lookalikes: variable, prefixed name, comment, string, IRI -> admitted.
    let ok = run(
        "# SERVICE in a comment\nINSERT { ?s <https://e/q> ?service } WHERE { ?s <https://e/p> ?service }",
    );
    assert_eq!(ok["ok"], true, "{ok}");
    // Planted real SERVICE (lowercase) -> refused with the exact code.
    let bad = run(
        "INSERT { ?s <https://e/q> ?o } WHERE { service <http://example.invalid/s> { ?s ?p ?o } }",
    );
    assert_eq!(
        refusal_code(&bad),
        Some("SparqlUpdateServiceRefused"),
        "{bad}"
    );
}

#[test]
fn limit_refusals_are_resource_limit_kind() {
    let ops = vec!["INSERT DATA { <https://e/a> <https://e/p> \"x\" }"; 1_001].join(" ; ");
    let r = run(&ops);
    assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
}

#[test]
fn missing_update_field_is_refused() {
    let r =
        call_json(&json!({"op": "sparql_update", "data": {"text": DATA, "dialect": "ntriples"}}));
    assert_eq!(r["ok"], false);
}
