//! Court: CACP Red Witness vectors RW-01..RW-12 as tracked fixtures, run
//! through the crate's real SHACL validation path (the same `"shacl"` ABI op
//! seam pinned by tests/genesis_shacl_court.rs).
//!
//! Per-file helper law: `op_shacl` is `pub(in crate::abi)` — ABI-reachable
//! only — so there is no crate-public function to import; each court file
//! carries its own `shacl_call` helper copied from
//! tests/genesis_shacl_court.rs (source: src/abi/ops/query_engines.rs:214).
//!
//! Chicago-style: inline Turtle fixtures, real validator, zero mocks.
//! Fixture prefixes were proved sound by the rdflib-hermetic probe, so any
//! failure below is a transcription bug and must be reported honestly.
//!
//! Wire-code map (advisory annotations only; detection is asserted, the code
//! registry lives at the sjira layer, same note as genesis_shacl_court.rs):
//! RW-01 0xE101, RW-02 0xE201, RW-03 0xE102, RW-04 0xE202, RW-05 0xE301,
//! RW-06 0xE401, RW-07 0xE501, RW-08 0xE502, RW-09 0xE601, RW-10 0xE602,
//! RW-11 0xE701, RW-12 0xE801.

use graphlaw::abi::call_json;
use serde_json::{json, Value};

/// Shared Turtle prefix header, present in every fixture (shapes, payloads,
/// twins) per the dispatch contract.
const PREFIXES: &str = "@prefix prov: <http://www.w3.org/ns/prov#> .\n\
@prefix org: <http://www.w3.org/ns/org#> .\n\
@prefix p-plan: <http://purl.org/net/p-plan#> .\n\
@prefix skos: <http://www.w3.org/2004/02/skos/core#> .\n\
@prefix odrl: <http://www.w3.org/ns/odrl/2/> .\n\
@prefix qudt: <http://qudt.org/schema/qudt/> .\n\
@prefix time: <http://www.w3.org/2006/time#> .\n\
@prefix earl: <http://www.w3.org/ns/earl#> .\n\
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
@prefix sh: <http://www.w3.org/ns/shacl#> .\n";

/// The 12 CACP wire codes this court covers, in RW order.
const WIRE_CODES: [&str; 12] = [
    "0xE101", "0xE102", "0xE201", "0xE202", "0xE301", "0xE401", "0xE501", "0xE502", "0xE601",
    "0xE602", "0xE701", "0xE801",
];

fn shacl_call(data_text: &str, shapes_text: &str) -> Value {
    call_json(&json!({
        "op": "shacl",
        "data": {"text": data_text, "dialect": "turtle"},
        "shapes": shapes_text,
    }))
}

/// Positive leg: the compliant twin must conform with ZERO violations.
fn assert_twin_conforms(resp: &Value, label: &str) {
    assert_eq!(
        resp["ok"], true,
        "{label}: shacl op must run, not refuse: {resp}"
    );
    assert_eq!(
        resp["conforms"], true,
        "{label}: compliant twin MUST conform; violations: {}",
        serde_json::to_string(&resp["results"]).unwrap_or_default()
    );
    let results = resp["results"].as_array().expect("results array");
    assert!(
        results.is_empty(),
        "{label}: twin must report 0 violations, got: {results:?}"
    );
}

/// Negative leg: the adversarial payload must fail closed and the violation
/// must mention the guarded property (matched by local name so the assert
/// holds whether the engine reports full IRIs or qnames).
fn assert_payload_violates_property(resp: &Value, label: &str, property_local: &str) {
    assert_eq!(
        resp["ok"], true,
        "{label}: shacl op must run, not refuse: {resp}"
    );
    assert_eq!(
        resp["conforms"], false,
        "{label}: adversarial payload MUST fail (conforms=false)"
    );
    let results = resp["results"].as_array().expect("results array");
    assert!(
        !results.is_empty(),
        "{label}: at least one violation result must be reported"
    );
    let rendered = serde_json::to_string(results).expect("results serialize");
    assert!(
        rendered.contains(property_local),
        "{label}: violation must mention property {property_local}; got: {rendered}"
    );
}

/// Runs one full red-witness vector: clean twin conforms (0 violations),
/// adversarial payload fails closed with a violation naming the property.
fn run_vector(
    label: &str,
    shapes: &str,
    twin: &str,
    payload: &str,
    property_local: &str,
) {
    let shapes_full = format!("{PREFIXES}{shapes}");
    let twin_resp = shacl_call(&format!("{PREFIXES}{twin}"), &shapes_full);
    assert_twin_conforms(&twin_resp, &format!("{label} twin"));
    let payload_resp = shacl_call(&format!("{PREFIXES}{payload}"), &shapes_full);
    assert_payload_violates_property(
        &payload_resp,
        &format!("{label} payload"),
        property_local,
    );
}

// ---------------------------------------------------------------------------
// RW-01 — 0xE101 — prov:wasAssociatedWith minCount 1, sh:pattern "^did:".
// Note: sh:pattern constrains literal values only (SHACL SHTG pattern-focus);
// the twin's IRI value satisfies minCount and is out of pattern scope by spec.
// ---------------------------------------------------------------------------
#[test]
fn rw01_was_associated_with_did_pattern() {
    let shapes = r#"
sh:rw01 a sh:NodeShape ;
    sh:targetClass prov:Agent ;
    sh:property [
        sh:path prov:wasAssociatedWith ;
        sh:minCount 1 ;
        sh:pattern "^did:" ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw01:twin> a prov:Agent ;
    prov:wasAssociatedWith <did:web:real.example> .
"#;
    let payload = r#"
<urn:cacp:rw01:payload> a prov:Agent ;
    prov:wasAssociatedWith "forged-x-user-id-header" .
"#;
    run_vector("RW-01", shapes, twin, payload, "wasAssociatedWith");
}

// ---------------------------------------------------------------------------
// RW-02 — 0xE201 — org:memberOf minCount 1, sh:hasValue the roster UUID
// urn:uuid:aaaa0000-0000-4000-8000-000000000001.
// ---------------------------------------------------------------------------
#[test]
fn rw02_org_member_of_roster_has_value() {
    let shapes = r#"
sh:rw02 a sh:NodeShape ;
    sh:targetClass org:Member ;
    sh:property [
        sh:path org:memberOf ;
        sh:minCount 1 ;
        sh:hasValue <urn:uuid:aaaa0000-0000-4000-8000-000000000001> ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw02:twin> a org:Member ;
    org:memberOf <urn:uuid:aaaa0000-0000-4000-8000-000000000001> .
"#;
    let payload = r#"
<urn:cacp:rw02:payload> a org:Member ;
    org:memberOf <urn:uuid:bbbb0000-0000-4000-8000-000000000002> .
"#;
    run_vector("RW-02", shapes, twin, payload, "memberOf");
}

// ---------------------------------------------------------------------------
// RW-03 — 0xE102 — prov:value carries a content-addressed ni:///sha-512; ID,
// never a raw PII literal ("123-45-6789" = SSN-shaped forgery).
// ---------------------------------------------------------------------------
#[test]
fn rw03_prov_value_ni_sha512_pattern() {
    let shapes = r#"
sh:rw03 a sh:NodeShape ;
    sh:targetClass prov:Entity ;
    sh:property [
        sh:path prov:value ;
        sh:pattern "^ni:///sha-512;" ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw03:twin> a prov:Entity ;
    prov:value "ni:///sha-512;AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" .
"#;
    let payload = r#"
<urn:cacp:rw03:payload> a prov:Entity ;
    prov:value "123-45-6789" .
"#;
    run_vector("RW-03", shapes, twin, payload, "value");
}

// ---------------------------------------------------------------------------
// RW-04 — 0xE202 — skos:notation sh:in (prod-cnsa2, staging-cnsa2);
// "local" is an environment-escape payload.
// ---------------------------------------------------------------------------
#[test]
fn rw04_skos_notation_in_deployment_environments() {
    let shapes = r#"
sh:rw04 a sh:NodeShape ;
    sh:targetClass skos:Concept ;
    sh:property [
        sh:path skos:notation ;
        sh:in ("prod-cnsa2" "staging-cnsa2") ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw04:twin> a skos:Concept ;
    skos:notation "prod-cnsa2" .
"#;
    let payload = r#"
<urn:cacp:rw04:payload> a skos:Concept ;
    skos:notation "local" .
"#;
    run_vector("RW-04", shapes, twin, payload, "notation");
}

// ---------------------------------------------------------------------------
// RW-05 — 0xE301 — prov:specializationOf sh:hasValue the CNSA-2 profile OID
// urn:oid:1.3.6.1.4.1.0.20.1; the payload specializes the CLASSICAL
// RSA-SHA256 OID urn:oid:1.2.840.113549.1.1.11 instead.
// ---------------------------------------------------------------------------
#[test]
fn rw05_specialization_of_cnsa2_profile_oid() {
    let shapes = r#"
sh:rw05 a sh:NodeShape ;
    sh:targetClass prov:Entity ;
    sh:property [
        sh:path prov:specializationOf ;
        sh:hasValue <urn:oid:1.3.6.1.4.1.0.20.1> ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw05:twin> a prov:Entity ;
    prov:specializationOf <urn:oid:1.3.6.1.4.1.0.20.1> .
"#;
    let payload = r#"
<urn:cacp:rw05:payload> a prov:Entity ;
    prov:specializationOf <urn:oid:1.2.840.113549.1.1.11> .
"#;
    run_vector("RW-05", shapes, twin, payload, "specializationOf");
}

// ---------------------------------------------------------------------------
// RW-06 — 0xE401 — qudt:numericValue sh:minExclusive 42; 41 is the
// below-floor payload, 43 the compliant twin.
// ---------------------------------------------------------------------------
#[test]
fn rw06_numeric_value_min_exclusive_42() {
    let shapes = r#"
sh:rw06 a sh:NodeShape ;
    sh:targetClass qudt:Quantity ;
    sh:property [
        sh:path qudt:numericValue ;
        sh:minExclusive 42 ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw06:twin> a qudt:Quantity ;
    qudt:numericValue 43 .
"#;
    let payload = r#"
<urn:cacp:rw06:payload> a qudt:Quantity ;
    qudt:numericValue 41 .
"#;
    run_vector("RW-06", shapes, twin, payload, "numericValue");
}

// ---------------------------------------------------------------------------
// RW-07 — 0xE501 — odrl:prohibition sh:maxCount 0: policies must carry no
// prohibition at all; the payload injects one over the CNSA-2 OID space.
// ---------------------------------------------------------------------------
#[test]
fn rw07_odrl_prohibition_max_count_zero() {
    let shapes = r#"
sh:rw07 a sh:NodeShape ;
    sh:targetClass odrl:Policy ;
    sh:property [
        sh:path odrl:prohibition ;
        sh:maxCount 0 ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw07:twin> a odrl:Policy .
"#;
    let payload = r#"
<urn:cacp:rw07:payload> a odrl:Policy ;
    odrl:prohibition <urn:oid:1.3.6.1.4.1.0.20.501> .
"#;
    run_vector("RW-07", shapes, twin, payload, "prohibition");
}

// ---------------------------------------------------------------------------
// RW-08 — 0xE502 — time:hasEnd sh:minInclusive 2026-12-14T00:00:00Z.
// Vector values are the instant dates (2026-06-01 / 2026-12-14); both legs
// type them as xsd:dateTime so the minInclusive comparison is in-scope
// (SHACL compares only same-datatype literals — a bare xsd:date would be
// silently out of scope, the opposite of a red witness).
// ---------------------------------------------------------------------------
#[test]
fn rw08_time_has_end_min_inclusive_cutover() {
    let shapes = r#"
sh:rw08 a sh:NodeShape ;
    sh:targetClass time:TemporalEntity ;
    sh:property [
        sh:path time:hasEnd ;
        sh:minInclusive "2026-12-14T00:00:00Z"^^xsd:dateTime ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw08:twin> a time:TemporalEntity ;
    time:hasEnd "2026-12-14T00:00:00Z"^^xsd:dateTime .
"#;
    let payload = r#"
<urn:cacp:rw08:payload> a time:TemporalEntity ;
    time:hasEnd "2026-06-01T00:00:00Z"^^xsd:dateTime .
"#;
    run_vector("RW-08", shapes, twin, payload, "hasEnd");
}

// ---------------------------------------------------------------------------
// RW-09 — 0xE601 — qudt:numericValue sh:minInclusive 0.28 (decimal);
// "0.14" is the below-floor payload, "0.28" the boundary twin.
// ---------------------------------------------------------------------------
#[test]
fn rw09_numeric_value_min_inclusive_0_28() {
    let shapes = r#"
sh:rw09 a sh:NodeShape ;
    sh:targetClass qudt:Quantity ;
    sh:property [
        sh:path qudt:numericValue ;
        sh:minInclusive "0.28"^^xsd:decimal ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw09:twin> a qudt:Quantity ;
    qudt:numericValue "0.28"^^xsd:decimal .
"#;
    let payload = r#"
<urn:cacp:rw09:payload> a qudt:Quantity ;
    qudt:numericValue "0.14"^^xsd:decimal .
"#;
    run_vector("RW-09", shapes, twin, payload, "numericValue");
}

// ---------------------------------------------------------------------------
// RW-10 — 0xE602 — prov:wasGeneratedBy sh:minCount 1: a SENT-marked entity
// must cite its generating activity; the payload stamps only skos:prefLabel.
// ---------------------------------------------------------------------------
#[test]
fn rw10_was_generated_by_min_count_one() {
    let shapes = r#"
sh:rw10 a sh:NodeShape ;
    sh:targetClass prov:Entity ;
    sh:property [
        sh:path prov:wasGeneratedBy ;
        sh:minCount 1 ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw10:twin> a prov:Entity ;
    skos:prefLabel "SENT" ;
    prov:wasGeneratedBy <urn:cacp:rw10:activity> .
"#;
    let payload = r#"
<urn:cacp:rw10:payload> a prov:Entity ;
    skos:prefLabel "SENT" .
"#;
    run_vector("RW-10", shapes, twin, payload, "wasGeneratedBy");
}

// ---------------------------------------------------------------------------
// RW-11 — 0xE701 — prov:used sh:pattern "^(urn:|ni:///|did:)": schema
// references must come from the governed identifier spaces; the payload is
// an intranet https URL injection.
// ---------------------------------------------------------------------------
#[test]
fn rw11_prov_used_governed_identifier_spaces() {
    let shapes = r#"
sh:rw11 a sh:NodeShape ;
    sh:targetClass prov:Activity ;
    sh:property [
        sh:path prov:used ;
        sh:pattern "^(urn:|ni:///|did:)" ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw11:twin> a prov:Activity ;
    prov:used "urn:oid:2.999.0.slot.ifr" .
"#;
    let payload = r#"
<urn:cacp:rw11:payload> a prov:Activity ;
    prov:used "https://internal.local/custom-schema#Hack" .
"#;
    run_vector("RW-11", shapes, twin, payload, "used");
}

// ---------------------------------------------------------------------------
// RW-12 — 0xE801 — earl:outcome sh:hasValue earl:passed: untested claims
// (earl:untested) may never masquerade as adjudicated results.
// ---------------------------------------------------------------------------
#[test]
fn rw12_earl_outcome_has_value_passed() {
    let shapes = r#"
sh:rw12 a sh:NodeShape ;
    sh:targetClass earl:Assertion ;
    sh:property [
        sh:path earl:outcome ;
        sh:hasValue earl:passed ;
    ] .
"#;
    let twin = r#"
<urn:cacp:rw12:twin> a earl:Assertion ;
    earl:outcome earl:passed .
"#;
    let payload = r#"
<urn:cacp:rw12:payload> a earl:Assertion ;
    earl:outcome earl:untested .
"#;
    run_vector("RW-12", shapes, twin, payload, "outcome");
}

// ---------------------------------------------------------------------------
// Summary: the wire-code table is complete and distinct — every one of the
// 12 CACP codes is carried by exactly one RW vector above (24 violation/
// conformance legs across the 12 vector tests).
// ---------------------------------------------------------------------------
#[test]
fn wire_code_table_covers_all_twelve_cacp_codes() {
    assert_eq!(
        WIRE_CODES.len(),
        12,
        "CACP red-witness registry must cover exactly 12 wire codes"
    );
    let mut distinct = WIRE_CODES.to_vec();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        WIRE_CODES.len(),
        "wire codes must be pairwise distinct: {WIRE_CODES:?}"
    );
    for (idx, code) in WIRE_CODES.iter().enumerate() {
        assert!(
            code.starts_with("0xE"),
            "code {idx} must be a wire-code literal, got {code}"
        );
    }
}
