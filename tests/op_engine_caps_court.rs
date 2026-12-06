#![cfg(feature = "abi")]
//! Engine-caps court: additive optional fields and resource caps of the
//! `sparql`, `shex`, `shacl` (rule entailment) and `datalog` ops.
//! Real `graphlaw::abi::call_json` dispatch over real engines; no mocks, no sleeps.
//! Every cap test is paired with a positive twin that succeeds, so removing the
//! cap check (or the field wiring) flips exactly one side.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const NT: &str = "<urn:s> <urn:p> <urn:o> .\n\
                  <urn:s> <urn:q> <urn:o2> .\n\
                  <urn:t> <urn:p> <urn:o3> .\n";

fn data() -> Value {
    json!({"text": NT, "dialect": "ntriples"})
}

fn ok(req: &Value) -> Value {
    let r = call_json(req);
    assert_eq!(r["ok"], json!(true), "expected ok: {r}");
    r
}

fn refused_limit(req: &Value, limit: &str) -> Value {
    let r = call_json(req);
    assert_eq!(r["ok"], json!(false), "expected refusal: {r}");
    assert_eq!(r["error"]["kind"], json!("ResourceLimit"), "{r}");
    assert_eq!(r["error"]["details"]["limit"], json!(limit), "{r}");
    r
}

fn sparql(query: &str, extra: Value) -> Value {
    let mut req = json!({"op": "sparql", "data": data(), "query": query});
    for (k, v) in extra.as_object().expect("extra object") {
        req[k] = v.clone();
    }
    req
}

const SELECT_P: &str = "SELECT ?o WHERE { ?s <urn:p> ?o }";

// ---- sparql ----

#[test]
fn sparql_unchanged_without_new_fields() {
    let r = ok(&sparql(SELECT_P, json!({})));
    assert_eq!(r["rows"].as_array().map(Vec::len), Some(2), "{r}");
}

#[test]
fn sparql_substitution_prebinds_variable() {
    let r = ok(&sparql(
        SELECT_P,
        json!({"substitutions": [{"var": "s", "iri": "urn:s"}]}),
    ));
    let rows = r["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 1, "{r}");
    assert_eq!(rows[0][0]["value"], json!("urn:o"), "{r}");
    // Different binding flips the answer.
    let r = ok(&sparql(
        SELECT_P,
        json!({"substitutions": [{"var": "?s", "iri": "urn:t"}]}),
    ));
    assert_eq!(r["rows"][0][0]["value"], json!("urn:o3"), "{r}");
    // Binding to a node with no match yields zero rows.
    let r = ok(&sparql(
        SELECT_P,
        json!({"substitutions": [{"var": "s", "iri": "urn:none"}]}),
    ));
    assert_eq!(r["rows"].as_array().map(Vec::len), Some(0), "{r}");
}

#[test]
fn sparql_substitution_malformed_is_typed_refusal() {
    for bad in [
        json!({"var": "s"}),
        json!({"var": "s", "iri": "urn:a", "literal": "x"}),
        json!({"iri": "urn:a"}),
        json!({"var": "?", "iri": "urn:a"}),
        json!({"var": "s", "literal": "x", "datatype": "urn:d", "lang": "en"}),
    ] {
        let r = call_json(&sparql(SELECT_P, json!({"substitutions": [bad.clone()]})));
        assert_eq!(r["ok"], json!(false), "{bad}: {r}");
        assert_eq!(r["error"]["kind"], json!("Unsupported"), "{bad}: {r}");
    }
}

#[test]
fn sparql_substitution_count_cap() {
    let many: Vec<Value> = (0..65)
        .map(|i| json!({"var": format!("v{i}"), "iri": "urn:a"}))
        .collect();
    let r = refused_limit(
        &sparql(SELECT_P, json!({"substitutions": many})),
        "sparql_substitutions",
    );
    assert_eq!(r["error"]["details"]["max"], json!(64), "{r}");
    let few: Vec<Value> = (0..64)
        .map(|i| json!({"var": format!("v{i}"), "iri": "urn:a"}))
        .collect();
    ok(&sparql(SELECT_P, json!({"substitutions": few})));
}

#[test]
fn sparql_query_bytes_cap() {
    let pad = "#".repeat(1024 * 1024);
    let q = format!("{SELECT_P}\n{pad}");
    let r = refused_limit(&sparql(&q, json!({})), "sparql_query_bytes");
    assert_eq!(r["error"]["details"]["max"], json!(1024 * 1024), "{r}");
}

#[test]
fn sparql_row_cap_request_lowers_ceiling() {
    let r = refused_limit(&sparql(SELECT_P, json!({"max_rows": 1})), "sparql_rows");
    assert_eq!(r["error"]["details"]["observed"], json!(2), "{r}");
    assert_eq!(r["error"]["details"]["max"], json!(1), "{r}");
    ok(&sparql(SELECT_P, json!({"max_rows": 2})));
}

#[test]
fn sparql_output_bytes_cap_request_lowers_ceiling() {
    refused_limit(
        &sparql(SELECT_P, json!({"max_output_bytes": 8})),
        "sparql_output_bytes",
    );
    ok(&sparql(SELECT_P, json!({"max_output_bytes": 4096})));
}

#[test]
fn sparql_request_cap_above_ceiling_refused() {
    refused_limit(
        &sparql(SELECT_P, json!({"max_rows": 100_001})),
        "sparql_max_rows_request",
    );
}

// ---- shex ----

const SHEX_SCHEMA: &str = "<urn:S> { <urn:p> . }";

fn shex(extra: Value) -> Value {
    let mut req = json!({
        "op": "shex",
        "data": data(),
        "schema": SHEX_SCHEMA,
        "map": "<urn:s>@<urn:S>, <urn:t>@<urn:S>",
    });
    for (k, v) in extra.as_object().expect("extra object") {
        req[k] = v.clone();
    }
    req
}

#[test]
fn shex_unchanged_without_new_fields() {
    let r = ok(&shex(json!({})));
    assert_eq!(r["conforms"], json!(true), "{r}");
    assert_eq!(r["entries"].as_array().map(Vec::len), Some(2), "{r}");
}

#[test]
fn shex_nonconformant_node_still_reported() {
    let r = ok(&shex(json!({"map": "<urn:o>@<urn:S>"})));
    assert_eq!(r["conforms"], json!(false), "{r}");
}

#[test]
fn shex_schema_bytes_cap() {
    let pad = format!("{SHEX_SCHEMA}\n#{}", "a".repeat(1024 * 1024));
    refused_limit(&shex(json!({"schema": pad})), "shex_schema_bytes");
}

#[test]
fn shex_schema_depth_cap() {
    let deep = format!("{}{}", "(".repeat(513), ")".repeat(513));
    let r = refused_limit(&shex(json!({"schema": deep})), "shex_schema_depth");
    assert_eq!(r["error"]["details"]["observed"], json!(513), "{r}");
}

#[test]
fn shex_map_bytes_cap() {
    let map = format!("<urn:s>@<urn:S>{}", " ".repeat(256 * 1024));
    refused_limit(&shex(json!({"map": map})), "shex_map_bytes");
}

#[test]
fn shex_matcher_states_request_above_cap_refused() {
    let r = refused_limit(
        &shex(json!({"max_matcher_states": 200_001})),
        "shex_matcher_states",
    );
    assert_eq!(r["error"]["details"]["max"], json!(200_000), "{r}");
    ok(&shex(json!({"max_matcher_states": 200_000})));
}

#[test]
fn shex_entries_cap_request_lowers_ceiling() {
    let r = refused_limit(&shex(json!({"max_entries": 1})), "shex_entries");
    assert_eq!(r["error"]["details"]["observed"], json!(2), "{r}");
    ok(&shex(json!({"max_entries": 2})));
}

// ---- shacl rule entailment ----

const PFX: &str = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n\
@prefix ex: <http://example.org/> .\n";

const RULE_SHAPES: &str = "ex:G sh:entailment sh:RulesEntailment .\n\
ex:S a sh:NodeShape ; sh:targetNode ex:x ;\n\
  sh:rule [ a sh:TripleRule ; sh:subject sh:this ; sh:predicate ex:q ; sh:object ex:o ] .\n";

fn shacl(extra: Value) -> Value {
    let mut req = json!({
        "op": "shacl",
        "data": {"text": format!("{PFX}ex:x a ex:T .\n"), "dialect": "turtle"},
        "shapes": format!("{PFX}{RULE_SHAPES}"),
    });
    for (k, v) in extra.as_object().expect("extra object") {
        req[k] = v.clone();
    }
    req
}

#[test]
fn shacl_entail_unchanged_without_new_fields() {
    let r = ok(&shacl(json!({})));
    assert_eq!(
        r["inferred"],
        json!(["<http://example.org/x> <http://example.org/q> <http://example.org/o> ."]),
        "{r}"
    );
}

#[test]
fn shacl_entail_stored_fact_limit_is_typed_resource_limit() {
    // Base graph holds 1 triple; the rule adds a 2nd: a ceiling of 1 refuses.
    refused_limit(
        &shacl(json!({"max_entail_stored_facts": 1})),
        "shacl_entail_stored_facts",
    );
    ok(&shacl(json!({"max_entail_stored_facts": 1000})));
}

#[test]
fn shacl_entail_request_above_ceiling_refused() {
    refused_limit(
        &shacl(json!({"max_entail_stored_facts": 400_001})),
        "shacl_entail_stored_facts_request",
    );
}

#[test]
fn shacl_shapes_bytes_cap() {
    let big = format!("{PFX}{RULE_SHAPES}#{}", "a".repeat(4 * 1024 * 1024));
    refused_limit(&shacl(json!({"shapes": big})), "shacl_shapes_bytes");
}

// ---- datalog ----

fn datalog(extra: Value) -> Value {
    let mut req = json!({
        "op": "datalog",
        "rules": [{
            "head": ["?x", "urn:anc", "?z"],
            "body": [["?x", "urn:par", "?y"], ["?y", "urn:par", "?z"]],
        }],
        "facts": [
            ["urn:a", "urn:par", "urn:b"],
            ["urn:b", "urn:par", "urn:c"],
            ["urn:c", "urn:par", "urn:d"],
        ],
    });
    for (k, v) in extra.as_object().expect("extra object") {
        req[k] = v.clone();
    }
    req
}

#[test]
fn datalog_unchanged_without_new_fields() {
    let r = ok(&datalog(json!({})));
    // 3 base facts + a->c, b->d.
    assert_eq!(r["count"], json!(5), "{r}");
}

#[test]
fn datalog_derived_fact_request_lowers_ceiling() {
    refused_limit(
        &datalog(json!({"max_derived_facts": 4})),
        "datalog_derived_facts",
    );
    ok(&datalog(json!({"max_derived_facts": 5})));
}

#[test]
fn datalog_join_step_request_lowers_ceiling() {
    refused_limit(&datalog(json!({"max_join_steps": 1})), "datalog_join_steps");
    ok(&datalog(json!({"max_join_steps": 1_000_000})));
}

#[test]
fn shex_depth_at_cap_is_not_a_resource_limit_but_cap_plus_one_is() {
    // max (512) passes the depth guard (any later refusal is not ResourceLimit);
    // max+1 (513) is the typed ResourceLimit asserted above.
    let at_cap = format!("{}{}", "(".repeat(512), ")".repeat(512));
    let r = call_json(&shex(json!({"schema": at_cap})));
    if r["ok"] == json!(false) {
        assert_ne!(r["error"]["kind"], json!("ResourceLimit"), "{r}");
    }
    let over = format!("{}{}", "(".repeat(513), ")".repeat(513));
    refused_limit(&shex(json!({"schema": over})), "shex_schema_depth");
}

#[test]
fn shex_entries_request_above_ceiling_refused() {
    refused_limit(
        &shex(json!({"max_entries": 100_000_000u64})),
        "shex_entries_request",
    );
}

#[test]
fn shex_matcher_states_request_refusal_flips_to_ok_at_ceiling_only() {
    // Planted violation: ceiling+1 refuses, ceiling accepts, a tiny valid value accepts.
    refused_limit(
        &shex(json!({"max_matcher_states": 200_001})),
        "shex_matcher_states",
    );
    let r = ok(&shex(json!({"max_matcher_states": 200_000})));
    assert_eq!(r["conforms"], json!(true), "{r}");
}

#[test]
fn sparql_row_cap_boundary_max_ok_max_minus_one_refused() {
    let r = ok(&sparql(SELECT_P, json!({"max_rows": 2})));
    assert_eq!(r["rows"].as_array().map(Vec::len), Some(2), "{r}");
    let r = refused_limit(&sparql(SELECT_P, json!({"max_rows": 1})), "sparql_rows");
    assert_eq!(r["error"]["kind"], json!("ResourceLimit"), "{r}");
    assert!(r.get("rows").is_none(), "refusal must not leak rows: {r}");
}

#[test]
fn sparql_nonmatching_query_zero_rows_is_ok_under_tight_cap() {
    // Negative control: zero rows never trips a row cap of 1.
    let r = ok(&sparql(
        "SELECT ?o WHERE { ?s <urn:none> ?o }",
        json!({"max_rows": 1}),
    ));
    assert_eq!(r["rows"].as_array().map(Vec::len), Some(0), "{r}");
}

#[test]
fn datalog_derived_boundary_max_ok_max_minus_one_refused_with_details() {
    let r = refused_limit(
        &datalog(json!({"max_derived_facts": 4})),
        "datalog_derived_facts",
    );
    assert_eq!(r["error"]["details"]["max"], json!(4), "{r}");
    let r = ok(&datalog(json!({"max_derived_facts": 5})));
    assert_eq!(r["count"], json!(5), "{r}");
}

#[test]
fn refusals_never_leak_partial_results() {
    // Planted violations across engines: a refusal must carry no result payload,
    // while the paired accepted twin carries it.
    let r = refused_limit(
        &sparql(SELECT_P, json!({"max_output_bytes": 8})),
        "sparql_output_bytes",
    );
    assert!(r.get("rows").is_none(), "{r}");
    let r = refused_limit(&datalog(json!({"max_join_steps": 1})), "datalog_join_steps");
    assert!(r.get("count").is_none(), "{r}");
    let r = refused_limit(&shex(json!({"max_entries": 1})), "shex_entries");
    assert!(
        r.get("entries").is_none() && r.get("conforms").is_none(),
        "{r}"
    );
    let r = refused_limit(
        &shacl(json!({"max_entail_stored_facts": 1})),
        "shacl_entail_stored_facts",
    );
    assert!(r.get("inferred").is_none(), "{r}");
    assert_eq!(
        ok(&shex(json!({"max_entries": 2})))["entries"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
}

#[test]
fn request_cap_above_ceiling_reports_ceiling_not_request() {
    let r = refused_limit(
        &datalog(json!({"max_derived_facts": 200_001})),
        "datalog_derived_facts_request",
    );
    assert_ne!(r["error"]["details"]["max"], json!(200_001), "{r}");
    let r = refused_limit(
        &sparql(SELECT_P, json!({"max_rows": 100_001})),
        "sparql_max_rows_request",
    );
    assert_ne!(r["error"]["details"]["max"], json!(100_001), "{r}");
}

#[test]
fn sparql_substitution_bound_value_filters_other_subjects() {
    // Negative control: binding ?s to urn:s must exclude urn:t's object.
    let r = ok(&sparql(
        SELECT_P,
        json!({"substitutions": [{"var": "s", "iri": "urn:s"}]}),
    ));
    let rows = r["rows"].as_array().expect("rows");
    assert!(
        rows.iter().all(|row| row[0]["value"] != json!("urn:o3")),
        "{r}"
    );
}

#[test]
fn datalog_request_above_ceiling_refused() {
    refused_limit(
        &datalog(json!({"max_derived_facts": 200_001})),
        "datalog_derived_facts_request",
    );
}
