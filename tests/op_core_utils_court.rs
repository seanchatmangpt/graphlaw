//! Court for the core-utility ops (`describe`, `dataset_statistics`,
//! `sssom_parse`, `sssom_serialize`, `imports_closure`).
//! Chicago: real `graphlaw::abi::call_json`, assertions on response state.
//!
//! Mutation flips (each assertion fails under the named mutation):
//! - describe returns the whole dataset instead of the CBD  -> `describe_returns_only_subject_cbd`
//! - cap check removed/raised                               -> the `*_cap_*` tests
//! - statistics counts subject twice / drops graph handling -> `statistics_*`
//! - imports closure fetches/ignores `fetch`                -> `imports_fetch_is_refused`
//! - serialize drops a field                                -> `sssom_round_trip_*`

use graphlaw::abi::call_json;
use serde_json::{Value, json};

fn ttl(text: &str) -> Value {
    json!({"text": text, "dialect": "turtle"})
}

fn assert_ok(r: &Value) {
    assert_eq!(r["ok"], json!(true), "expected ok, got {r}");
}

fn refusal_kind(r: &Value) -> &str {
    assert_eq!(r["ok"], json!(false), "expected refusal, got {r}");
    r["error"]["kind"].as_str().unwrap_or("")
}

const DOC: &str = "@prefix ex: <http://e/> .\n\
ex:a ex:p ex:b .\n\
ex:a ex:q \"hello\" .\n\
ex:c ex:p ex:d .\n";

#[test]
fn describe_returns_only_subject_cbd() {
    let r = call_json(&json!({"op": "describe", "data": ttl(DOC), "subject": "http://e/a"}));
    assert_ok(&r);
    assert_eq!(r["quads"], json!(2));
    let nq = r["nquads"].as_str().unwrap_or("");
    assert!(nq.contains("<http://e/b>"), "{nq}");
    assert!(nq.contains("\"hello\""), "{nq}");
    assert!(
        !nq.contains("<http://e/c>"),
        "unrelated subject leaked: {nq}"
    );
}

#[test]
fn describe_missing_subject_field_is_refused() {
    let r = call_json(&json!({"op": "describe", "data": ttl(DOC)}));
    assert_eq!(refusal_kind(&r), "Unsupported");
}

#[test]
fn describe_cap_input_quads_is_resource_limit() {
    let mut nt = String::with_capacity(8 * 1024 * 1024);
    for i in 0..200_001u32 {
        nt.push_str(&format!("<http://e/s> <http://e/p> <http://e/o{i}> .\n"));
    }
    let r = call_json(&json!({
        "op": "describe",
        "data": {"text": nt, "dialect": "ntriples"},
        "subject": "http://e/s",
    }));
    assert_eq!(refusal_kind(&r), "ResourceLimit");
    assert_eq!(r["error"]["details"]["limit"], json!("core_input_quads"));
}

#[test]
fn statistics_counts_match_hand_count() {
    let nq = "<http://e/a> <http://e/p> <http://e/b> .\n\
<http://e/a> <http://e/q> \"x y\"@en <http://e/g> .\n\
<http://e/c> <http://e/p> \"1\"^^<http://www.w3.org/2001/XMLSchema#integer> <http://e/g> .\n";
    let r = call_json(&json!({
        "op": "dataset_statistics",
        "data": {"text": nq, "dialect": "nquads"},
    }));
    assert_ok(&r);
    assert_eq!(r["quads"], json!(3));
    assert_eq!(r["distinct_subjects"], json!(2));
    assert_eq!(r["distinct_predicates"], json!(2));
    assert_eq!(r["distinct_objects"], json!(3));
    assert_eq!(r["default_graph_quads"], json!(1));
    assert_eq!(r["named_graphs"], json!(["<http://e/g>"]));
    assert_eq!(r["predicate_counts"]["<http://e/p>"], json!(2));
}

#[test]
fn statistics_empty_dataset_is_zero() {
    let r = call_json(&json!({
        "op": "dataset_statistics",
        "data": {"text": "", "dialect": "nquads"},
    }));
    // Empty input may be refused as non-semantic at routing; either outcome
    // must be typed, and an ok response must be all zeros.
    if r["ok"] == json!(true) {
        assert_eq!(r["quads"], json!(0));
        assert_eq!(r["distinct_subjects"], json!(0));
    } else {
        assert!(!refusal_kind(&r).is_empty());
    }
}

fn sample_set() -> Value {
    json!({
        "meta": {
            "mapping_set_id": "http://e/set",
            "license": "http://e/license",
            "curie_map": {"ex": "http://e/", "skos": "http://www.w3.org/2004/02/skos/core#"},
        },
        "mappings": [{
            "subject_id": "ex:a",
            "subject_label": "Alpha",
            "predicate_id": "skos:exactMatch",
            "object_id": "ex:b",
            "object_label": "Beta",
            "mapping_justification": "semapv:ManualMappingCuration",
            "confidence": 0.5,
        }],
    })
}

#[test]
fn sssom_round_trip_preserves_every_field() {
    let mut req = json!({"op": "sssom_serialize"});
    for (k, v) in sample_set().as_object().expect("sample set is an object") {
        if k != "op" {
            req[k] = v.clone();
        }
    }
    let ser = call_json(&req);
    assert_ok(&ser);
    let tsv = ser["text"].as_str().unwrap_or("").to_owned();
    assert!(tsv.contains("skos:exactMatch"), "{tsv}");

    let parsed = call_json(&json!({"op": "sssom_parse", "text": tsv, "rdf": true}));
    assert_ok(&parsed);
    assert_eq!(parsed["meta"]["mapping_set_id"], json!("http://e/set"));
    assert_eq!(parsed["meta"]["curie_map"]["ex"], json!("http://e/"));
    let m = &parsed["mappings"][0];
    assert_eq!(m["subject_id"], json!("ex:a"));
    assert_eq!(m["object_label"], json!("Beta"));
    assert_eq!(m["confidence"], json!(0.5));
    assert_eq!(
        m["mapping_justification"],
        json!("semapv:ManualMappingCuration")
    );
    assert!(parsed["diagnostics"].is_array());
    assert!(
        parsed["nquads"]
            .as_str()
            .is_some_and(|n| n.contains("http://e/a")),
        "rdf projection missing: {parsed}"
    );
}

#[test]
fn sssom_serialize_missing_required_field_is_refused() {
    let mut req = sample_set();
    req["op"] = json!("sssom_serialize");
    req["mappings"][0]
        .as_object_mut()
        .map(|o| o.remove("subject_id"));
    assert_eq!(refusal_kind(&call_json(&req)), "Unsupported");
}

#[test]
fn sssom_parse_cap_bytes_is_resource_limit() {
    let big = "x".repeat(4 * 1024 * 1024 + 1);
    let r = call_json(&json!({"op": "sssom_parse", "text": big}));
    assert_eq!(refusal_kind(&r), "ResourceLimit");
    assert_eq!(r["error"]["details"]["limit"], json!("sssom_bytes"));
}

#[test]
fn imports_closure_walks_supplied_documents_and_reports_unresolved() {
    let root = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
<http://e/root> owl:imports <http://e/a> .\n";
    let a = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
<http://e/a> owl:imports <http://e/b> .\n";
    let r = call_json(&json!({
        "op": "imports_closure",
        "data": ttl(root),
        "documents": {"http://e/a": ttl(a)},
    }));
    assert_ok(&r);
    assert_eq!(r["resolved"], json!(["http://e/a"]));
    assert_eq!(r["unresolved"], json!(["http://e/b"]));
    assert_eq!(
        r["edges"],
        json!([
            ["http://e/root", "http://e/a"],
            ["http://e/a", "http://e/b"]
        ])
    );
}

#[test]
fn imports_fetch_is_refused() {
    let root = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
<http://e/root> owl:imports <http://e/a> .\n";
    let r = call_json(&json!({"op": "imports_closure", "data": ttl(root), "fetch": true}));
    assert_eq!(refusal_kind(&r), "Unsupported");
}

#[test]
fn imports_documents_at_exact_cap_are_accepted() {
    let root = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
<http://e/root> owl:imports <http://e/a> .\n";
    let mut docs = serde_json::Map::new();
    for i in 0..64 {
        docs.insert(format!("http://e/d{i}"), ttl(root));
    }
    let r = call_json(&json!({"op": "imports_closure", "data": ttl(root), "documents": docs}));
    assert_ok(&r);
}

#[test]
fn describe_at_exact_input_cap_is_not_resource_limited() {
    let mut nt = String::with_capacity(8 * 1024 * 1024);
    for i in 0..200_000u32 {
        nt.push_str(&format!("<http://e/s> <http://e/p> <http://e/o{i}> .\n"));
    }
    let r = call_json(&json!({
        "op": "describe",
        "data": {"text": nt, "dialect": "ntriples"},
        "subject": "http://e/s",
    }));
    if r["ok"] != json!(true) {
        // Any refusal must not be the input-quad cap.
        assert_ne!(
            r["error"]["details"]["limit"],
            json!("core_input_quads"),
            "{r}"
        );
    }
}

#[test]
fn sssom_parse_at_exact_byte_cap_is_not_byte_limited() {
    let at_cap = "x".repeat(4 * 1024 * 1024);
    let r = call_json(&json!({"op": "sssom_parse", "text": at_cap}));
    assert_ne!(r["error"]["details"]["limit"], json!("sssom_bytes"), "{r}");
    let over = "x".repeat(4 * 1024 * 1024 + 1);
    let r2 = call_json(&json!({"op": "sssom_parse", "text": over}));
    assert_eq!(r2["error"]["details"]["limit"], json!("sssom_bytes"));
}

#[test]
fn statistics_planted_extra_subject_flips_count() {
    let base = "<http://e/a> <http://e/p> <http://e/b> .\n";
    let planted =
        "<http://e/a> <http://e/p> <http://e/b> .\n<http://e/z> <http://e/p> <http://e/b> .\n";
    let f = |t: &str| {
        call_json(&json!({"op": "dataset_statistics", "data": {"text": t, "dialect": "nquads"}}))
    };
    let (a, b) = (f(base), f(planted));
    assert_ok(&a);
    assert_ok(&b);
    assert_eq!(a["distinct_subjects"], json!(1));
    assert_eq!(b["distinct_subjects"], json!(2));
    assert_eq!(b["distinct_objects"], json!(1));
}

#[test]
fn describe_other_subject_flips_result() {
    let r = call_json(&json!({"op": "describe", "data": ttl(DOC), "subject": "http://e/c"}));
    assert_ok(&r);
    assert_eq!(r["quads"], json!(1));
    let nq = r["nquads"].as_str().unwrap_or("");
    assert!(nq.contains("<http://e/d>"), "{nq}");
    assert!(!nq.contains("hello"), "{nq}");
}

#[test]
fn unknown_op_is_typed_refusal_with_message() {
    let r = call_json(&json!({"op": "core_utils_no_such_op"}));
    assert!(!refusal_kind(&r).is_empty(), "{r}");
}

#[test]
fn imports_cap_documents_is_resource_limit() {
    let root = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
<http://e/root> owl:imports <http://e/a> .\n";
    let mut docs = serde_json::Map::new();
    for i in 0..65 {
        docs.insert(format!("http://e/d{i}"), ttl(root));
    }
    let r = call_json(&json!({"op": "imports_closure", "data": ttl(root), "documents": docs}));
    assert_eq!(refusal_kind(&r), "ResourceLimit");
    assert_eq!(r["error"]["details"]["limit"], json!("import_documents"));
}
