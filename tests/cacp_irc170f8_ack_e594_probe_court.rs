//! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE594
//! IRC_170F8_ACK_INCOMPLETE (P28-SIL v3.0; rules/graphlaw/refusal_registry.toml
//! row 0xE594, owner sjira, status "active", spec "P28-SIL v3.0" — a RATIFIED
//! row; no PROPOSED disclosure needed). Lane D4I-RAIL4-6, DoD -4, aspect
//! "probe". NEW disjoint file; no co-tenant file was edited.
//!
//! Sibling surfaces: the co-tenant shape family
//! ~/sjira/rules/cacp/cacp_irc170f8_ack.shacl.ttl + fixtures (aspect "shape",
//! lane D4I-RAIL4-1) and its structural python gate
//! cacp_irc170f8_ack_red_witness_court.py, plus the Rust datalog sibling
//! tests/cacp_pooled_custody_e592_datalog_court.rs idiom. This court is the
//! disjoint ENGINE-EXECUTION aspect: it drives the REAL co-tenant authored
//! surface through the crate's real ABI seams (parse + shacl +
//! datalog_evidence + datalog_strata), the same `"shacl"` op seam pinned by
//! tests/cacp_rw_court.rs / tests/genesis_shacl_court.rs and the same
//! datalog seam pinned by the e591 probe court
//! tests/cacp_non_501c3_recipient_e591_probe_court.rs.
//!
//! Probe law (fail-honest, disclosed here):
//! 1. The co-tenant shape, its VALID twin, and its RED WITNESS are
//!    include_str!'d DIRECTLY from ~/sjira (read-only cross-repo reference;
//!    the path resolves ../.. from tests/). Drift guards pin the band IRIs,
//!    the enum literals, the canonical-digest pattern, and the refusal
//!    codes, so surface edits flip this court.
//! 2. The co-tenant python gate is TEXTUAL (it "does NOT execute SHACL");
//!    this probe is the first court to EXECUTE the e594 shape through a
//!    real engine. Two authored-surface inconsistencies are therefore
//!    DISCLOSED UP FRONT and are exactly what this probe pins:
//!    DEFECT-1 (over-refusal risk): N3-04/N3-05/N3-06 carry sh:minCount 1
//!      under sh:targetClass prov:Entity, so under spec-compliant SHACL the
//!      donation-record in the co-tenant's own valid twin (which carries no
//!      earl:result_justification / dcterms:created / dcterms:extent)
//!      violates those legs — the e591 sibling scopes the same legs via
//!      sh:targetSubjectsOf precisely to avoid this. Probe 2 asserts the
//!      twin conforms; if the engine refuses it, this court is RED by
//!      design and the failure message carries the violations.
//!    DEFECT-2 (under-refusal): the shape header names "an ack carrying the
//!      justification ack_incomplete_170f8" as the 0xE594 sense and the red
//!      witness carries POISON F, yet N3-04's sh:in enumerates
//!      "ack_incomplete_170f8" as ADMISSIBLE. The refusal sense named by
//!      the shape itself must be refused; the SHACL leg for POISON F
//!      asserts that, so an authored enum that admits it is RED by design.
//!      The datalog leg carries the same sense via a positive rule so the
//!      semantic claim is independently executable.
//! 3. Mutant controls: neutering the targeted shape pattern must ADMIT the
//!    corresponding poison — a probe that cannot flip is FAIL.
//!
//! Documented rewrites: poison payloads are single-leg mutations of the
//! valid twin so each poison isolates its targeted shape leg; datalog atoms
//! are the strictly 3-ary [s,p,o] genesis form; negation-as-failure over
//! EDB-only predicates.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surface (co-tenant, read-only include_str!) --------------------

const SHAPES: &str = include_str!("../../sjira/rules/cacp/cacp_irc170f8_ack.shacl.ttl");
const VALID_TWIN: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_irc170f8_ack_valid.ttl");
const RED_WITNESS: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_irc170f8_ack_red_witness.ttl");

const DONATION_DIGEST: &str =
    "v1r3wPbEhX2PnD_5vVGmm6NAwv4L86G6er_ob_9RmNDbOoQ-IkglevlpedKUP4EA7OA83s-VrWtHRaynjg5F-Q";
const ACK_DIGEST: &str =
    "2xmatRyDnWDC4A2EGQo9Sk_GktVnn1Kf9v_3J8fIeJ5Z03SWg-LnQDBC1sn1UbQ-hwh2MTrreOxumwA";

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
        rendered.contains(needle),
        "{label}: violations must mention {needle}; got: {rendered}"
    );
}

/// Neuter one pattern in the shape text (mutant control).
fn neutered_shape(from: &str, to: &str) -> String {
    SHAPES
        .replace(from, to)
        .replace("0xE594", "0xE594_NEUTERED")
}

// ---- Drift guard ---------------------------------------------------------------

#[test]
fn authored_surface_is_the_referent() {
    for token in [
        "urn:oid:1.3.6.1.4.1.99999.45.1",
        "urn:oid:1.3.6.1.4.1.99999.45.2",
        "urn:oid:1.3.6.1.4.1.99999.45.3",
        "urn:oid:1.3.6.1.4.1.99999.45.4",
        "urn:oid:1.3.6.1.4.1.99999.45.5",
        "urn:oid:1.3.6.1.4.1.99999.45.6",
        "urn:oid:1.3.6.1.4.1.99999.45.7",
        "urn:oid:1.3.6.1.4.1.99999.45.8",
        "0xE594",
        "0xE801",
        "IRC_170F8_ACK_INCOMPLETE",
        "donation-record",
        "ack-record",
        "^ni:///sha-512;[A-Za-z0-9_-]{86}$",
        "did:web:tenant\\\\.",
    ] {
        assert!(
            SHAPES.contains(token),
            "co-tenant shape must carry {token} — the surface moved; re-pin this probe"
        );
    }
    for token in [
        "99999.45.d1",
        "99999.45.a1",
        DONATION_DIGEST,
        ACK_DIGEST,
        "ack_complete_170f8",
        "2026-12-14",
        "50000",
    ] {
        assert!(
            VALID_TWIN.contains(token),
            "valid twin must carry {token} — the fixture moved; re-pin this probe"
        );
    }
    for token in [
        "POISON A",
        "POISON B",
        "POISON C",
        "POISON D",
        "POISON E",
        "POISON F",
        "ack_incomplete_170f8",
    ] {
        assert!(
            RED_WITNESS.contains(token),
            "red witness must carry {token} — the fixture moved; re-pin this probe"
        );
    }
}

// ---- Probe 1: the real shape parses through the real ABI ------------------------

#[test]
fn probe_shape_and_twin_parse_as_turtle() {
    for (label, text) in [
        ("shape", SHAPES),
        ("valid twin", VALID_TWIN),
        ("red witness", RED_WITNESS),
    ] {
        let r = call_json(&json!({"op": "parse", "dialect": "turtle", "text": text}));
        assert_eq!(
            r["ok"],
            Value::Bool(true),
            "{label}: authored surface must parse through the real ABI: {r}"
        );
        let quads = r["quads"].as_u64().expect("quads integer");
        assert!(quads >= 1, "{label}: parsed ok but 0 quads: {r}");
    }
}

// ---- Probe 2 (positive leg): the real twin conforms under the real shape --------

#[test]
fn probe_valid_twin_conforms_under_real_shape() {
    let r = shacl_call(VALID_TWIN, SHAPES);
    assert_conforms(
        &r,
        "valid twin / real shape (DEFECT-1 disclosure: if this leg \
        is red, N3-04/05/06 sh:minCount under sh:targetClass prov:Entity over-refuse \
        the donation-record; e591 sibling scopes these legs via sh:targetSubjectsOf)",
    );
}

// ---- Probe 3 (poison legs, single-leg mutations of the valid twin) --------------
// Each payload mutates exactly one leg of the twin so the refusal isolates the
// targeted shape constraint. Poisons follow the red witness taxonomy A-F.

fn twin_with(ack_body: &str) -> String {
    format!(
        "@prefix dcterms: <http://purl.org/dc/terms/> .\n\
@prefix rdfs:    <http://www.w3.org/2000/01/rdf-schema#> .\n\
@prefix prov:    <http://www.w3.org/ns/prov#> .\n\
@prefix earl:    <http://www.w3.org/ns/earl#> .\n\
@prefix dcat:    <http://www.w3.org/ns/dcat#> .\n\n\
<urn:oid:1.3.6.1.4.1.99999.45.d1>\n  \
a prov:Entity ;\n  \
dcterms:type \"donation-record\" ;\n  \
dcterms:identifier \"urn:oid:1.3.6.1.4.1.99999.45.d1\" ;\n  \
prov:value \"ni:///sha-512;{DONATION_DIGEST}\" ;\n  \
prov:wasAttributedTo <did:web:tenant.p28sil.example> ;\n  \
rdfs:label \"CONTRIBUTION-RECORDED\" ;\n.\n\n\
<urn:oid:1.3.6.1.4.1.99999.45.a1>\n  \
a prov:Entity ;\n  \
dcterms:type \"ack-record\" ;\n{ack_body}.\n"
    )
}

const ACK_BASE: &str = "  dcterms:identifier \"urn:oid:1.3.6.1.4.1.99999.45.a1\" ;\n  \
prov:value \"ni:///sha-512;2xmatRyDnWDC4A2EGQo9Sk_GktVnn1Kf9v_3J8fIeJ5Z03SWg-LnQDBC1sn1UbQ-hwh2MTrreOxumwA\" ;\n  \
prov:wasAttributedTo <did:web:tenant.p28sil.example> ;\n  \
dcterms:created \"2026-12-14\" ;\n  \
dcterms:extent \"50000\" ;\n  \
dcterms:references <urn:oid:1.3.6.1.4.1.99999.45.d1> ;\n  \
earl:result_justification \"ack_complete_170f8\" ;\n";

#[test]
fn poison_a_missing_completeness_attestation_is_refused() {
    // Drop earl:result_justification -> N3-04 presence leg.
    let payload = twin_with(
        ACK_BASE
            .replace("earl:result_justification \"ack_complete_170f8\" ;\n", "")
            .as_str(),
    );
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison A", "0xE594");

    // Mutant control: neutering the N3-04 presence leg must ADMIT Poison A —
    // the probe flips, so the refusal is carried by the shape, not vacuous.
    let neutered = neutered_shape(
        "sh:path earl:result_justification ;\n    sh:minCount 1 ;",
        "sh:path earl:result_justification ;",
    );
    let rn = shacl_call(&payload, &neutered);
    // NOTE (DEFECT-1): under the authored scoping the neutered shape may
    // still refuse every prov:Entity missing the other ack legs; the flip
    // control below therefore asserts only that the N3-04 leg itself went
    // quiet (no violation mentioning earl:result_justification).
    assert!(
        !violations(&rn)
            .iter()
            .any(|v| v.contains("earl:result_justification")),
        "Poison A / neutered N3-04: the justification leg must go quiet: {:?}",
        violations(&rn)
    );
}

#[test]
fn poison_b_missing_contemporaneous_date_is_refused() {
    // Drop dcterms:created -> N3-05 presence leg.
    let payload = twin_with(
        ACK_BASE
            .replace("dcterms:created \"2026-12-14\" ;\n", "")
            .as_str(),
    );
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison B", "0xE594");
}

#[test]
fn poison_c_padded_noncanonical_digest_is_refused() {
    // Swap the canonical 86-char unpadded digest for a padded one -> N3-02.
    let payload = twin_with(
        ACK_BASE
            .replace(ACK_DIGEST, "-Piqs0qBLSdy-2g0NpzU5EoILvhOKVKuJ9X5ud2xSBrGOaBqjH-qN3aWvbzRIShQfym9YbxSrK_k7qaoRtRbNA=")
            .as_str(),
    );
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison C", "prov:value");

    // Mutant control: neutering the N3-02 pattern must ADMIT Poison C.
    let neutered = neutered_shape("^ni:///sha-512;[A-Za-z0-9_-]{86}$", "^ni:///sha-512;.*$");
    let rn = shacl_call(&payload, &neutered);
    assert_conforms(
        &rn,
        "Poison C / neutered N3-02 shape (DEFECT-1 may hold this red)",
    );
}

#[test]
fn poison_d_dcat_reification_is_refused_0xE801() {
    // Swap the donation join for a DCAT reified bundle -> N3-07 (0xE801).
    let payload = twin_with(&format!(
        "{ACK_BASE}  prov:hadMember <urn:uuid:reified-ack-bundle> .\n\n\
<urn:uuid:reified-ack-bundle>\n  a <http://www.w3.org/ns/dcat#Dataset> ;\n  rdfs:label \"REIFIED-ACK-DCAT-BUNDLE\" ;\n"
    ));
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison D", "0xE801");
}

#[test]
fn poison_e_off_band_join_is_refused() {
    // Point dcterms:references out of the 99999.45 band -> N3-08.
    let payload = twin_with(
        ACK_BASE
            .replace(
                "<urn:oid:1.3.6.1.4.1.99999.45.d1> ;",
                "<urn:oid:1.3.6.1.4.1.99999.44.other-band> ;",
            )
            .as_str(),
    );
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison E", "0xE594");
}

#[test]
fn poison_f_self_declared_incomplete_is_refused() {
    // Swap the attestation to ack_incomplete_170f8 -> the exact named sense.
    let payload = twin_with(
        ACK_BASE
            .replace("ack_complete_170f8", "ack_incomplete_170f8")
            .as_str(),
    );
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(
        &r,
        "Poison F (DEFECT-2: authored N3-04 sh:in enumerates \
        ack_incomplete_170f8 as admissible; the named refusal sense must be refused)",
        "0xE594",
    );
}

// ---- Probe 4: the named sense via the datalog seam ------------------------------
// Poison F's sense is also carried by an executable positive rule: an ack
// carrying the ack_incomplete_170f8 attestation derives the 0xE594 refusal.
// Same strictly-3-ary genesis form as the e591 sibling.

const REFUSE_0xE594_DECLARED_INCOMPLETE: &str = "refuse_cacp_0xE594_declared_incomplete";

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn declared_incomplete_rules() -> Vec<Value> {
    vec![json!({
        "head": pos("?a", REFUSE_0xE594_DECLARED_INCOMPLETE, "\"fired\""),
        "body": vec![
            pos("?a", "ack_record", "\"yes\""),
            pos("?a", "earl:result_justification", "\"ack_incomplete_170f8\""),
        ],
    })]
}

#[test]
fn datalog_seam_carries_the_declared_incomplete_sense() {
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": declared_incomplete_rules(),
        "facts": vec![
            pos("a1", "ack_record", "\"yes\""),
            pos("a1", "earl:result_justification", "\"ack_incomplete_170f8\""),
        ],
        "completeness": "complete",
    }));
    assert_eq!(
        resp["ok"],
        Value::Bool(true),
        "datalog_evidence must evaluate, not refuse: {resp}"
    );
    assert!(
        resp["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(REFUSE_0xE594_DECLARED_INCOMPLETE)),
        "declared-incomplete ack must fire the 0xE594 refusal: {resp}"
    );

    // Clean leg: an ack_complete attestation must NOT fire.
    let clean = call_json(&json!({
        "op": "datalog_evidence",
        "rules": declared_incomplete_rules(),
        "facts": vec![
            pos("a1", "ack_record", "\"yes\""),
            pos("a1", "earl:result_justification", "\"ack_complete_170f8\""),
        ],
        "completeness": "complete",
    }));
    assert_eq!(
        clean["ok"],
        Value::Bool(true),
        "clean leg must evaluate: {clean}"
    );
    assert!(
        !clean["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(REFUSE_0xE594_DECLARED_INCOMPLETE)),
        "ack_complete attestation must NOT fire the refusal: {clean}"
    );

    // Mutant control: a neutered body predicate must silence the refusal.
    let neutered_text =
        serde_json::to_string(&declared_incomplete_rules()).expect("rules serialize");
    let neutered: Vec<Value> =
        serde_json::from_str(&neutered_text.replace("ack_record", "ack_record_NEUTERED"))
            .expect("neutered rules deserialize");
    let rn = call_json(&json!({
        "op": "datalog_evidence",
        "rules": neutered,
        "facts": vec![
            pos("a1", "ack_record", "\"yes\""),
            pos("a1", "earl:result_justification", "\"ack_incomplete_170f8\""),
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
            .any(|f| f[1].as_str() == Some(REFUSE_0xE594_DECLARED_INCOMPLETE)),
        "neutered program must not fire the refusal: {rn}"
    );
}
