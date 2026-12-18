//! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE591
//! NON_501C3_RECIPIENT (P28-SIL v3.0; rules/graphlaw/refusal_registry.toml
//! row 0xE591, owner sjira, status "active", spec "P28-SIL v3.0" — a
//! RATIFIED row; no PROPOSED disclosure needed). Lane D4I-RAIL1-6, DoD -4,
//! aspect "probe". NEW disjoint file; no co-tenant file was edited.
//!
//! Sibling surface: tests/cacp_non_501c3_recipient_e591_datalog_court.rs
//! (datalog-rule aspect, D4I-RAIL1-2) and
//! tests/cacp_non_501c3_recipient_e591_fixture_pair_datalog_court.rs
//! (fixture-pair aspect, D4I-RAIL1-4). This court is the third disjoint
//! aspect: it PROBES the real co-tenant authored surface —
//! ~/sjira/rules/cacp/cacp_non_501c3_recipient.shacl.ttl + its VALID twin —
//! through the crate's real ABI seams (parse + shacl + datalog_evidence),
//! same `"shacl"` op seam pinned by tests/cacp_rw_court.rs /
//! tests/genesis_shacl_court.rs.
//!
//! Probe law (fail-honest, disclosed here):
//! 1. The co-tenant shape and its VALID twin are include_str!'d DIRECTLY
//!    from ~/sjira (read-only cross-repo reference; the path resolves
//!    ../.. from tests/). A drift guard pins the band IRI, the digest
//!    constants, and the refusal code, so shape edits flip this court.
//! 2. The co-tenant RED WITNESS
//!    (~/sjira/rules/cacp/fixtures/cacp_non_501c3_recipient_red_witness.ttl)
//!    is COMMENTS-ONLY on disk as of 2026-12-14 (pre-existing co-tenant
//!    gap, NOT edited by this lane). The poison legs are therefore carried
//!    INLINE below, transcribed from the red witness's own header (Poisons
//!    A/B/D; Poison C is the structural presence sense the shape header
//!    explicitly delegates to the structural evaluator — probed here via
//!    the datalog NAF seam, same idiom as the sibling courts).
//! 3. Mutant controls: neutering the shape's N3-02 / N3-04 patterns must
//!    ADMIT the corresponding poison — a probe that cannot flip is FAIL.
//!
//! Documented rewrites: inline poison payloads use the valid twin's lawful
//! digests as base so each poison isolates its targeted shape; datalog
//! atoms are the strictly 3-ary [s,p,o] genesis form (unary p(X) ->
//! [X, p, "yes"]), negation-as-failure over EDB-only predicates.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surface (co-tenant, read-only include_str!) --------------------

const SHAPES: &str = include_str!("../../sjira/rules/cacp/cacp_non_501c3_recipient.shacl.ttl");
const VALID_TWIN: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_non_501c3_recipient_valid.ttl");

const GIFT_DIGEST: &str =
    "PhH9W2hlfDCwgPn1q1JsNheg4A4XofW1WSYcVpoVQVCGhGwHz7b6nDX0XLBxHGszUNhSTzRu7KUMDboPvhKYiw";
const RECIPIENT_DIGEST: &str =
    "2SQ0ZorY6PdZeUiAoTImMhsh8ZhE3js7lwxcgP2rMnE2t9qupccDa9ZbfvkTwBlhjI7kIJk3aMjg7hIu17dGwA";

const PREFIXES: &str = "@prefix prov: <http://www.w3.org/ns/prov#> .\n\
@prefix dcterms: <http://purl.org/dc/terms/> .\n\
@prefix earl: <http://www.w3.org/ns/earl#> .\n";

// ---- Helpers ------------------------------------------------------------------

fn shacl_call(data_text: &str, shapes_text: &str) -> Value {
    call_json(&json!({
        "op": "shacl",
        "data": {"text": data_text, "dialect": "turtle"},
        "shapes": shapes_text,
    }))
}

fn violations(resp: &Value) -> Vec<String> {
    resp["results"]
        .as_array()
        .expect("results array")
        .iter()
        .map(|r| serde_json::to_string(r).expect("result serializes"))
        .collect()
}

fn assert_conforms(resp: &Value, label: &str) {
    assert_eq!(
        resp["ok"],
        Value::Bool(true),
        "{label}: shacl op must run, not refuse: {resp}"
    );
    assert_eq!(
        resp["conforms"],
        Value::Bool(true),
        "{label}: MUST conform; violations: {:?}",
        violations(resp)
    );
}

fn assert_violates_with(resp: &Value, label: &str, needle: &str) {
    assert_eq!(
        resp["ok"],
        Value::Bool(true),
        "{label}: shacl op must run, not refuse: {resp}"
    );
    assert_eq!(
        resp["conforms"],
        Value::Bool(false),
        "{label}: MUST fail closed; got conforming output: {resp}"
    );
    let vs = violations(resp);
    assert!(
        !vs.is_empty(),
        "{label}: at least one violation must be reported"
    );
    let rendered = vs.join("\n");
    assert!(
        rendered.contains("0xE591"),
        "{label}: violations must carry the refusal code 0xE591; got: {rendered}"
    );
    assert!(
        rendered.contains(needle),
        "{label}: violations must mention {needle}; got: {rendered}"
    );
}

/// Neuter one pattern in the shape text (mutant control).
fn neutered_shape(from: &str, to: &str) -> String {
    SHAPES
        .replace(from, to)
        .replace("0xE591", "0xE591_NEUTERED")
}

// ---- Drift guard ---------------------------------------------------------------

#[test]
fn authored_surface_is_the_referent() {
    for token in [
        "urn:oid:1.3.6.1.4.1.99999.42.1",
        "urn:oid:1.3.6.1.4.1.99999.42.5",
        "0xE591",
        "verified_501c3_active",
        "did:web:tenant",
    ] {
        assert!(
            SHAPES.contains(token),
            "co-tenant shape must carry {token} — the surface moved; re-pin this probe"
        );
    }
    for token in [
        "99999.42.10",
        "99999.42.11",
        GIFT_DIGEST,
        RECIPIENT_DIGEST,
        "verified_501c3_active",
    ] {
        assert!(
            VALID_TWIN.contains(token),
            "valid twin must carry {token} — the fixture moved; re-pin this probe"
        );
    }
}

// ---- Probe 1: the real shape parses through the real ABI ------------------------

#[test]
fn probe_shape_and_twin_parse_as_turtle() {
    for (label, text) in [("shape", SHAPES), ("valid twin", VALID_TWIN)] {
        let r = call_json(&json!({"op": "parse", "dialect": "turtle", "text": text}));
        assert_eq!(
            r["ok"],
            Value::Bool(true),
            "{label}: authored surface must parse through the real ABI: {r}"
        );
        let quads = r["quads"].as_u64().unwrap_or(0);
        assert!(quads >= 1, "{label}: parsed ok but 0 quads: {r}");
    }
}

// ---- Probe 2 (positive leg): the real twin conforms under the real shape --------

#[test]
fn probe_valid_twin_conforms_under_real_shape() {
    let r = shacl_call(VALID_TWIN, SHAPES);
    assert_conforms(&r, "valid twin / real shape");
    assert!(
        violations(&r).is_empty(),
        "conforming twin must report 0 violations: {:?}",
        violations(&r)
    );
}

// ---- Probe 3 (poison legs, inline transcriptions of the red witness) ------------

/// Lawful base record pair; each poison swaps exactly one value.
fn base_pair(gift_value: &str, gift_ref: &str, justification: &str) -> String {
    format!(
        "{PREFIXES}\n\
<urn:oid:1.3.6.1.4.1.99999.42.10> a prov:Entity ;\n\
    dcterms:type \"gift-record\" ;\n\
    prov:wasAttributedTo <did:web:tenant.sjira.cacp> ;\n\
    prov:value \"ni:///sha-512;{gift_value}\" ;\n\
    dcterms:references <{gift_ref}> .\n\n\
<urn:oid:1.3.6.1.4.1.99999.42.11> a prov:Entity ;\n\
    dcterms:type \"recipient-record\" ;\n\
    prov:wasAttributedTo <did:web:tenant.sjira.cacp> ;\n\
    prov:value \"ni:///sha-512;{RECIPIENT_DIGEST}\" ;\n\
    earl:result_justification \"{justification}\" .\n"
    )
}

#[test]
fn poison_a_plaintext_state_material_is_refused() {
    let payload = base_pair(
        GIFT_DIGEST,
        "urn:oid:1.3.6.1.4.1.99999.42.11",
        "verified_501c3_active",
    )
    .replace(
        &format!("ni:///sha-512;{GIFT_DIGEST}"),
        "plaintext-gift-state-material-not-a-digest",
    );
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison A", "prov:value");

    // Mutant control: neutering the N3-02 pattern must ADMIT Poison A —
    // the probe flips, so the refusal is carried by the shape, not vacuous.
    let neutered = neutered_shape("^ni:///sha-512;[A-Za-z0-9_-]{86}$", ".*");
    let rn = shacl_call(&payload, &neutered);
    assert_conforms(&rn, "Poison A / neutered N3-02 shape");
}

#[test]
fn poison_b_revoked_501c3_is_refused() {
    let payload = base_pair(
        GIFT_DIGEST,
        "urn:oid:1.3.6.1.4.1.99999.42.11",
        "irs_501c3_revoked",
    );
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison B", "earl:result_justification");

    // Mutant control: neutering the N3-04 pattern must ADMIT Poison B.
    let neutered = neutered_shape("^verified_501c3_active$", ".*");
    let rn = shacl_call(&payload, &neutered);
    assert_conforms(&rn, "Poison B / neutered N3-04 shape");
}

#[test]
fn poison_d_off_band_recipient_link_is_refused() {
    let payload = base_pair(
        GIFT_DIGEST,
        "urn:oid:1.3.6.1.4.1.99999.9.9",
        "verified_501c3_active",
    );
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison D", "dcterms:references");
}

// ---- Probe 4: Poison C (presence sense) via the datalog NAF seam ----------------
// The shape header explicitly delegates the presence sense (a recipient-record
// MUST carry the attestation) to the structural evaluator — sh:targetSubjectsOf
// cannot express it in pyshacl. Probe it here through datalog_evidence, same
// idiom as the sibling datalog courts.

const REFUSE_0xE591_UNATTESTED: &str = "refuse_cacp_0xE591_unattested_recipient";

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn presence_rules() -> Vec<Value> {
    vec![json!({
        "head": pos("?r", REFUSE_0xE591_UNATTESTED, "\"fired\""),
        "body": vec![
            pos("?r", "recipient_record", "\"yes\""),
            neg("?r", "attested_501c3", "\"yes\""),
        ],
    })]
}

fn derive(facts: Vec<Value>) -> Value {
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": presence_rules(),
        "facts": facts,
        "completeness": "complete",
    }));
    assert_eq!(
        resp["ok"],
        Value::Bool(true),
        "datalog_evidence must evaluate, not refuse: {resp}"
    );
    resp
}

fn fired(resp: &Value) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(REFUSE_0xE591_UNATTESTED))
}

#[test]
fn poison_c_unattested_recipient_fires_the_presence_refusal() {
    // Poison C: a recipient_record with NO attested_501c3 fact -> NAF fires.
    let fired_case = derive(vec![
        pos("attested_501c3", "is", "edb-only"),
        pos("r1", "recipient_record", "\"yes\""),
    ]);
    assert!(
        fired(&fired_case),
        "unattested recipient must fire: {fired_case}"
    );

    // Clean: the attestation is an EDB fact -> must NOT fire.
    let clean = derive(vec![
        pos("attested_501c3", "is", "edb-only"),
        pos("r1", "recipient_record", "\"yes\""),
        pos("r1", "attested_501c3", "\"yes\""),
    ]);
    assert!(!fired(&clean), "attested recipient must NOT fire: {clean}");

    // Stratification leg: the negation-carrying program must stratify.
    let s = call_json(&json!({"op": "datalog_strata", "rules": presence_rules()}));
    assert_eq!(
        s["ok"],
        Value::Bool(true),
        "stratification must succeed: {s}"
    );
    let max = s["max_stratum"].as_i64().unwrap_or(0);
    assert!(
        max >= 1,
        "negation-carrying program needs strata above 0: {s}"
    );

    // Mutant control: neutered body predicate must silence the refusal.
    let neutered_text = serde_json::to_string(&presence_rules()).expect("rules serialize");
    let neutered: Vec<Value> = serde_json::from_str(
        &neutered_text.replace("recipient_record", "recipient_record_NEUTERED"),
    )
    .expect("neutered rules deserialize");
    let rn = call_json(&json!({
        "op": "datalog_evidence",
        "rules": neutered,
        "facts": vec![
            pos("attested_501c3", "is", "edb-only"),
            pos("r1", "recipient_record", "\"yes\""),
        ],
        "completeness": "complete",
    }));
    assert_eq!(
        rn["ok"],
        Value::Bool(true),
        "neutered program must evaluate: {rn}"
    );
    assert!(
        !rn["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(REFUSE_0xE591_UNATTESTED)),
        "neutered program must not fire the refusal: {rn}"
    );
}
