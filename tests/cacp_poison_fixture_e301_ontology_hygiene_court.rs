//! Court: CACP Vertical-2 poison-fixtures aspect, refusal band 0xE301
//! ONTOLOGY_HYGIENE (P28-SIL v3.0; rules/graphlaw/refusal_registry.toml
//! row 0xE301, owner sjira, status active — canonical owner of
//! ONTOLOGY_HYGIENE (private/DCAT=false/non-public-scheme IRI) per operator
//! ruling D-i 2026-12-13).
//! Lane D4I-DEEP16, DoD -4, aspect poison-fixtures; all files in this lane
//! are NEW disjoint files (poison-fixture set + this court); no co-tenant
//! file was edited and courts 163-165 were not touched.
//!
//! Sibling surface (same cacp admission idiom): the fixture-pair aspect in
//! tests/cacp_*_fixture_pair_datalog_court.rs; here the hostile members are a
//! POISON-CLASS SET under tests/fixtures/cacp_poison_fixtures/ — each red
//! witness poisons exactly ONE ontology-hygiene class so the court maps each
//! poison to its own refusal family:
//!
//!   P1 private HTTP IRI       -> cacp_poison_fixture_private_iri_red_witness.ttl
//!   P2 DCAT declared true     -> cacp_poison_fixture_dcat_true_red_witness.ttl
//!   P3 invalid ni:/// encoding -> cacp_poison_fixture_ni_encoding_red_witness.ttl
//!
//! Family (0xE301 ONTOLOGY_HYGIENE):
//!   Family D1 (0xE301): refuse_cacp_0xE301_private_http_iri(S) :-
//!     custody_ingest_subject(S), subject_scheme(S, Sc), not admitted_scheme(Sc).
//!   Family D2 (0xE301): refuse_cacp_0xE301_dcat_true(S) :-
//!     custody_ingest_subject(S), declared_dcat(S, "true").
//!   Family D3 (0xE301): refuse_cacp_0xE301_ni_encoding_invalid(S) :-
//!     custody_ingest_subject(S), carries_digest(S, D), not wellformed_ni(D).
//!
//! D1 is negation-as-failure over the EDB-only admitted_scheme (only public
//! schemes enumerated — the band fold); D2 is the direct DCAT=true shape;
//! D3 is negation-as-failure over the EDB-only wellformed_ni (86-char
//! unpadded Base64url digests only — same band fold as the sibling courts).
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs and the sibling
//! cacp fixture courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata`, the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the 0xE301 poison-fixture families (checked 2026-12-14); the rule text
//! above is the transcription source, and the poison-fixture set under
//! tests/fixtures/cacp_poison_fixtures/ is the authored-surface referent
//! this court loads via include_str! with drift guards. The fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (semantics-preserving, forced by the strictly 3-ary
//! `[s,p,o]` atom form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - band membership folded into the fact vocabulary: `admitted_scheme`
//!   facts are injected ONLY for public-scheme subjects and `wellformed_ni`
//!   facts ONLY for 86-char unpadded Base64url digests (guarded by the red
//!   witnesses, which never inject them for the poisoned shapes).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_poison_fixtures/cacp_poison_fixture_valid.ttl");
const P1_FIXTURE: &str =
    include_str!("fixtures/cacp_poison_fixtures/cacp_poison_fixture_private_iri_red_witness.ttl");
const P2_FIXTURE: &str =
    include_str!("fixtures/cacp_poison_fixtures/cacp_poison_fixture_dcat_true_red_witness.ttl");
const P3_FIXTURE: &str =
    include_str!("fixtures/cacp_poison_fixtures/cacp_poison_fixture_ni_encoding_red_witness.ttl");

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_P1: &str = "refuse_cacp_0xE301_private_http_iri";
const REFUSE_P2: &str = "refuse_cacp_0xE301_dcat_true";
const REFUSE_P3: &str = "refuse_cacp_0xE301_ni_encoding_invalid";

// Fixture constants (mirror the fixture set's IRIs and digest literals).
const VALID_SUBJ: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.1-subject-1\"";
const VALID_DIG: &str = "\"ni:///sha-512;AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\"";
const P1_SUBJ: &str = "\"http://internal.example.invalid/custody/subject-2\"";
const P1_DIG: &str = "\"ni:///sha-512;BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB\"";
const P2_SUBJ: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.3-subject-3\"";
const P2_DIG: &str = "\"ni:///sha-512;CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC\"";
const P3_SUBJ: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.4-subject-4\"";
const P3_DIG: &str = "\"ni:///sha-512;DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD==\"";

// ---- Drift guards: the poison-fixture set must stay the authored referent -------

#[test]
fn fixture_set_is_the_authored_referent() {
    // The valid control names its subject and the lawful 86-char unpadded
    // ni:///sha-512 form, and declares DCAT=false.
    for token in [
        "99999.3.1-subject-1",
        "99999.6.1-digest-1",
        "dcatDeclared \"false\"",
        "custody_ingest",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    assert_eq!(
        VALID_FIXTURE.matches("ni:///sha-512;").count(),
        1,
        "valid fixture carries exactly one ni digest"
    );

    // P1 red witness names the private http IRI poison and is labeled as a
    // red witness of the set.
    for token in [
        "http://internal.example.invalid/custody/subject-2",
        "Red witness",
        "Poison class P1",
    ] {
        assert!(P1_FIXTURE.contains(token), "P1 fixture must name {token}");
    }

    // P2 red witness names the DCAT=true poison.
    for token in [
        "99999.3.3-subject-3",
        "dcatDeclared \"true\"",
        "Red witness",
        "Poison class P2",
    ] {
        assert!(P2_FIXTURE.contains(token), "P2 fixture must name {token}");
    }

    // P3 red witness names the padded (non-86-char-unpadded) ni encoding.
    for token in [
        "99999.3.4-subject-4",
        "ni:///sha-512;DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD==",
        "Red witness",
        "Poison class P3",
    ] {
        assert!(P3_FIXTURE.contains(token), "P3 fixture must name {token}");
    }

    // Set invariant: the four witnesses name DIFFERENT subjects — a poison
    // set collapsed to one witness is not a set.
    for (a, b) in [
        (VALID_SUBJ, P1_SUBJ),
        (VALID_SUBJ, P2_SUBJ),
        (VALID_SUBJ, P3_SUBJ),
        (P1_SUBJ, P2_SUBJ),
        (P1_SUBJ, P3_SUBJ),
        (P2_SUBJ, P3_SUBJ),
    ] {
        assert_ne!(a, b, "fixture subjects must be pairwise distinct");
    }
}

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ---------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The 0xE301 poison-fixture program (dispatch naming, family order).
/// Negated atoms target EDB-only predicates, so stratification is lawful.
fn poison_e301_rules() -> Vec<Value> {
    let s = "?s";
    let sc = "?sc";
    let d = "?d";
    vec![
        // Family D1 (0xE301): refuse_cacp_0xE301_private_http_iri(S) :-
        //   custody_ingest_subject(S), subject_scheme(S, Sc),
        //   not admitted_scheme(Sc).
        rule(
            pos(s, REFUSE_P1, "\"fired\""),
            vec![
                pos(s, "custody_ingest_subject", "\"yes\""),
                pos(s, "subject_scheme", sc),
                neg(sc, "admitted_scheme", "\"yes\""),
            ],
        ),
        // Family D2 (0xE301): refuse_cacp_0xE301_dcat_true(S) :-
        //   custody_ingest_subject(S), declared_dcat(S, "true").
        rule(
            pos(s, REFUSE_P2, "\"fired\""),
            vec![
                pos(s, "custody_ingest_subject", "\"yes\""),
                pos(s, "declared_dcat", "\"true\""),
            ],
        ),
        // Family D3 (0xE301): refuse_cacp_0xE301_ni_encoding_invalid(S) :-
        //   custody_ingest_subject(S), carries_digest(S, D),
        //   not wellformed_ni(D).
        rule(
            pos(s, REFUSE_P3, "\"fired\""),
            vec![
                pos(s, "custody_ingest_subject", "\"yes\""),
                pos(s, "carries_digest", d),
                neg(d, "wellformed_ni", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&poison_e301_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("admitted_scheme", "is", "edb-only"),
        pos("wellformed_ni", "is", "edb-only"),
    ]
}

// ---- Stratification -------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_e301_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": poison_e301_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_P1, REFUSE_P2, refuse_p3()] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

fn refuse_p3() -> &'static str {
    REFUSE_P3
}

// ---- Evaluation seam ---------------------------------------------------------------

fn derive_with_rules<I: IntoIterator<Item = Vec<Value>>>(rules: Vec<Value>, facts: I) -> Value {
    let facts: Vec<Vec<Value>> = facts.into_iter().collect();
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": facts.concat(),
        "completeness": "complete",
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_evidence must evaluate, not refuse: {resp}"
    );
    assert_eq!(resp["outcome"], "complete", "{resp}");
    resp
}

fn derive(facts: Vec<Vec<Value>>) -> Value {
    derive_with_rules(poison_e301_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// With a body predicate neutered, the SAME injected facts must NOT fire —
/// proving each family's fire is carried by the transcribed body, not by
/// vacuous negation-as-failure.
fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, REFUSE_P1) && !fired(&resp, REFUSE_P2) && !fired(&resp, REFUSE_P3)
}

// ---- Band fold helpers -----------------------------------------------------------

/// Band fold: admitted_scheme facts are injected ONLY for public schemes
/// (urn, ni); the private http scheme never carries one.
fn admitted_scheme_facts(scheme: &str) -> Vec<Value> {
    match scheme {
        "\"urn\"" | "\"ni\"" => vec![pos(scheme, "admitted_scheme", "\"yes\"")],
        _ => vec![],
    }
}

/// Band fold: wellformed_ni facts are injected ONLY for the lawful 86-char
/// unpadded Base64url ni:///sha-512 digests; padded or wrong-length forms
/// never carry one.
fn wellformed_ni_facts(digest: &str) -> Vec<Value> {
    let inner = digest.trim_matches('"');
    if let Some(payload) = inner.strip_prefix("ni:///sha-512;") {
        let is_valid_char = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if payload.len() == 86 && payload.chars().all(is_valid_char) {
            return vec![pos(digest, "wellformed_ni", "\"yes\"")];
        }
    }
    vec![]
}

// ---- Authored facts per witness ----------------------------------------------------

fn valid_control_facts() -> Vec<Value> {
    let mut facts = vec![
        pos(VALID_SUBJ, "custody_ingest_subject", "\"yes\""),
        pos(VALID_SUBJ, "subject_scheme", "\"urn\""),
        pos(VALID_SUBJ, "carries_digest", VALID_DIG),
        pos(VALID_SUBJ, "declared_dcat", "\"false\""),
    ];
    facts.extend(admitted_scheme_facts("\"urn\""));
    facts.extend(wellformed_ni_facts(VALID_DIG));
    facts
}

fn p1_facts() -> Vec<Value> {
    let mut facts = vec![
        pos(P1_SUBJ, "custody_ingest_subject", "\"yes\""),
        pos(P1_SUBJ, "subject_scheme", "\"http\""),
        pos(P1_SUBJ, "carries_digest", P1_DIG),
    ];
    facts.extend(wellformed_ni_facts(P1_DIG));
    facts
}

fn p2_facts() -> Vec<Value> {
    let mut facts = vec![
        pos(P2_SUBJ, "custody_ingest_subject", "\"yes\""),
        pos(P2_SUBJ, "subject_scheme", "\"urn\""),
        pos(P2_SUBJ, "carries_digest", P2_DIG),
        pos(P2_SUBJ, "declared_dcat", "\"true\""),
    ];
    facts.extend(admitted_scheme_facts("\"urn\""));
    facts.extend(wellformed_ni_facts(P2_DIG));
    facts
}

fn p3_facts() -> Vec<Value> {
    let mut facts = vec![
        pos(P3_SUBJ, "custody_ingest_subject", "\"yes\""),
        pos(P3_SUBJ, "subject_scheme", "\"urn\""),
        pos(P3_SUBJ, "carries_digest", P3_DIG),
    ];
    facts.extend(admitted_scheme_facts("\"urn\""));
    facts
}

// ---- Family D1: private HTTP IRI poison ---------------------------------------------

#[test]
fn d1_fires_iff_subject_scheme_is_not_public() {
    // Fired: the P1 red witness shape — subject scheme http, the band fold
    // enumerates only public schemes, so `not admitted_scheme` fires.
    let fired_case = derive(vec![edb_marker_facts(), p1_facts()]);
    assert!(
        fired(&fired_case, REFUSE_P1),
        "private http subject must fire D1; derived: {fired_case}"
    );

    // Clean: a public urn scheme -> D1 must NOT fire.
    let clean = derive(vec![edb_marker_facts(), valid_control_facts()]);
    assert!(
        !fired(&clean, REFUSE_P1),
        "public urn subject must NOT fire D1"
    );

    // Mutant control: neutered body predicate must silence D1.
    assert!(
        neutered_silent(
            "subject_scheme",
            vec![vec![
                pos(P1_SUBJ, "custody_ingest_subject", "\"yes\""),
                pos(P1_SUBJ, "subject_scheme", "\"http\""),
            ]],
        ),
        "neutered subject_scheme must silence D1"
    );
}

// ---- Family D2: DCAT=true poison --------------------------------------------------

#[test]
fn d2_fires_iff_dcat_is_declared_true() {
    // Fired: the P2 red witness shape — declared_dcat(S, "true").
    let fired_case = derive(vec![edb_marker_facts(), p2_facts()]);
    assert!(
        fired(&fired_case, REFUSE_P2),
        "DCAT=true subject must fire D2; derived: {fired_case}"
    );

    // Clean: the valid control's DCAT=false -> D2 must NOT fire.
    let clean = derive(vec![edb_marker_facts(), valid_control_facts()]);
    assert!(
        !fired(&clean, REFUSE_P2),
        "DCAT=false subject must NOT fire D2"
    );

    // Mutant control: neutered declared_dcat must silence D2.
    assert!(
        neutered_silent(
            "declared_dcat",
            vec![vec![
                pos(P2_SUBJ, "custody_ingest_subject", "\"yes\""),
                pos(P2_SUBJ, "declared_dcat", "\"true\""),
            ]],
        ),
        "neutered declared_dcat must silence D2"
    );
}

// ---- Family D3: invalid ni:/// encoding poison ------------------------------------

#[test]
fn d3_fires_iff_ni_encoding_is_not_86char_unpadded_base64url() {
    // Fired: the P3 red witness shape — padded digest, band fold withholds
    // wellformed_ni, so `not wellformed_ni` fires.
    let fired_case = derive(vec![edb_marker_facts(), p3_facts()]);
    assert!(
        fired(&fired_case, REFUSE_P3),
        "padded ni digest must fire D3; derived: {fired_case}"
    );

    // Clean: the valid control's 86-char unpadded digest -> NOT fire.
    let clean = derive(vec![edb_marker_facts(), valid_control_facts()]);
    assert!(
        !fired(&clean, REFUSE_P3),
        "lawful 86-char unpadded digest must NOT fire D3"
    );

    // Mutant controls for both join predicates.
    assert!(
        neutered_silent(
            "carries_digest",
            vec![vec![
                pos(P3_SUBJ, "custody_ingest_subject", "\"yes\""),
                pos(P3_SUBJ, "carries_digest", P3_DIG),
            ]],
        ),
        "neutered carries_digest must silence D3"
    );
    // wellformed_ni is negated in D3, so neutering it makes D3 fire even when
    // wellformed_ni holds (proving the real gate discriminates on wellformed_ni).
    let neutered_clean = derive_with_rules(
        neutered_rules("wellformed_ni"),
        vec![vec![
            pos(P3_SUBJ, "custody_ingest_subject", "\"yes\""),
            pos(P3_SUBJ, "carries_digest", P3_DIG),
            pos(P3_DIG, "wellformed_ni", "\"yes\""),
        ]],
    );
    assert!(
        fired(&neutered_clean, REFUSE_P3),
        "neutered wellformed_ni must flip D3 ON even when wellformed_ni holds: {neutered_clean}"
    );
}

// ---- Cross-family: poison set maps to families ---------------------------------------

#[test]
fn poison_set_maps_to_the_e301_families() {
    // Valid control fires NOTHING.
    let lawful = derive(vec![edb_marker_facts(), valid_control_facts()]);
    assert!(
        !fired(&lawful, REFUSE_P1) && !fired(&lawful, REFUSE_P2) && !fired(&lawful, REFUSE_P3),
        "valid control must fire nothing"
    );

    // P1 red witness fires D1 only (its digest is lawful 86-char unpadded,
    // so the band fold injects wellformed_ni and D3 stays silent; the http
    // scheme is the only poison).
    let p1 = derive(vec![edb_marker_facts(), p1_facts()]);
    assert!(fired(&p1, REFUSE_P1), "P1 must fire D1");
    assert!(!fired(&p1, REFUSE_P2), "P1 must not fire D2");
    assert!(!fired(&p1, REFUSE_P3), "P1 must not fire D3");

    // P2 red witness fires D2 only.
    let p2 = derive(vec![edb_marker_facts(), p2_facts()]);
    assert!(fired(&p2, REFUSE_P2), "P2 must fire D2");
    assert!(!fired(&p2, REFUSE_P1), "P2 must not fire D1");
    assert!(!fired(&p2, REFUSE_P3), "P2 must not fire D3");

    // P3 red witness fires D3 only.
    let p3 = derive(vec![edb_marker_facts(), p3_facts()]);
    assert!(fired(&p3, REFUSE_P3), "P3 must fire D3");
    assert!(!fired(&p3, REFUSE_P1), "P3 must not fire D1");
    assert!(!fired(&p3, REFUSE_P2), "P3 must not fire D2");
}
