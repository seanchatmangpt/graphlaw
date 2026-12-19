//! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE595
//! BANK_TRACE_SHA512_MISMATCH (P28-SIL v3.0;
//! ~/sjira/rules/graphlaw/refusal_registry.toml row 0xE595, owner sjira,
//! status "active", spec "P28-SIL v3.0" — a RATIFIED row; no PROPOSED
//! disclosure needed). Lane D4I-RAIL5-6, DoD -4, aspect "probe". NEW
//! disjoint file; no co-tenant file was edited.
//!
//! Sibling surface: the co-tenant authored family
//! ~/sjira/rules/cacp/cacp_bank_trace_sha512.shacl.ttl (lane D4I-RAIL5-1,
//! aspect "shape") and its fixtures
//! ~/sjira/rules/cacp/fixtures/cacp_bank_trace_sha512_valid.ttl +
//! cacp_bank_trace_sha512_red_witness.ttl (lanes D4I-RAIL5-1/-3). This
//! court is the disjoint probe aspect: it PROBES that real co-tenant
//! authored surface through the crate's real ABI seams (parse + shacl +
//! datalog_evidence + datalog_strata), same `"shacl"` op seam pinned by
//! tests/cacp_integer_cent_conservation_e593_probe_court.rs (sibling
//! 0xE593 probe, lane D4I-RAIL3-6) and tests/cacp_rw_court.rs.
//!
//! Probe law (fail-honest, disclosed here):
//! 1. The co-tenant shape, valid twin, and red witness are include_str!'d
//!    DIRECTLY from ~/sjira (read-only cross-repo reference; the path
//!    resolves ../.. from tests/). A drift guard pins the band IRIs, the
//!    refusal code/name, and the poison markers, so shape/fixture edits
//!    flip this court.
//! 2. The REAL on-disk red witness is probed as a whole (it carries three
//!    co-present poisons and must fail closed under the real shape). For
//!    per-clause isolation the court SYNTHESIZES single-clause payloads by
//!    minimal byte edits of the VALID twin (documented rewrites, same
//!    disclosure idiom as the 0xE593 sibling): each poison isolates exactly
//!    one shape clause (BT-01 anchor grammar, BT-03 declared-digest
//!    grammar, BT-04+join verified-leg grammar). The mutant controls carry
//!    the non-vacuity burden: neutering the targeted clause must ADMIT the
//!    isolated poison — a probe that cannot flip is FAIL.
//! 3. The witness header's delegated senses (the
//!    verified-over-the-same-artifact join, which the shape's BT-04 note
//!    explicitly assigns to the paired gate, and the DCAT prohibition's
//!    complement) are probed through the datalog NAF seam and the real
//!    shacl seam respectively, same idiom as the sibling probe court
//!    (EDB-only negation targets, strictly 3-ary [s,p,o] atoms).
//!
//! Documented rewrites: the per-clause isolation payloads are minimal
//! edits of the valid twin (one IRI literal / one quoted literal each),
//! transcribed digest-for-digest from the on-disk fixtures; datalog atoms
//! use the strictly 3-ary [s,p,o] genesis form (unary p(X) ->
//! [X, p, "yes"]).
//!
//! Known co-tenant defect under probe (disclosed, NOT repaired by this
//! lane): the shape file uses the prefixed name `rdf:type` in shape
//! 1.3.6.1.4.1.99999.46.5 (BT-05) without declaring `@prefix rdf:` in its
//! header (line 158; header declares sh/xsd/rdfs/dcterms/prov/earl only).
//! Under a strict Turtle parser that is a parse error on the SHAPES
//! include, so probe 1 / the whole court fails closed on that lane's
//! surface until D4I-RAIL5-1 declares the prefix. This is exactly what a
//! probe is for; the court does not excuse the surface.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surface (co-tenant, read-only include_str!) --------------------

const SHAPES: &str = include_str!("../../sjira/rules/cacp/cacp_bank_trace_sha512.shacl.ttl");
const VALID_TWIN: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_bank_trace_sha512_valid.ttl");
const RED_WITNESS: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_bank_trace_sha512_red_witness.ttl");

// Real sha-512 Base64url digests minted in the co-tenant fixture lanes
// (transcribed verbatim; used only to build single-clause isolation
// payloads from the valid twin).
const BT_PRE: &str = "ni:///sha-512;b3X_G1-xY5kJT05tT93MJzbsEOI1ccfAlpuU-bjIHGYpHnC6XtaU_O1fBg-uWp4bN7UVV-gkeW1NpK8hRf9_mw";
const BT_DECL: &str = "ni:///sha-512;QnyBJMqkHdv2pFZbb05ilfVQA3rgjI4kXyDeCxHSwmCYp8acYlHFcOvja9C-fe46Gamo4BVZ3fR6wxigPxWoAg";
const BT_OTHER: &str = "ni:///sha-512;eLi_ZGhlcwnWdoI4-AbjVSVxgV1FKRwprszYm8cSrddDf9kSpgsLCnoPWZsv4IS_0DNHSGRQkS05zOZiW-BFUw";

const DCAT_PREFIX: &str = "@prefix dcat: <http://www.w3.org/ns/dcat#> .\n";

const REFUSE_0xE595_JOIN: &str = "refuse_cacp_0xE595_verified_over_foreign_artifact";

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

fn rendered_violations(resp: &Value) -> String {
    violations(resp).join("\n")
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
    let rendered = rendered_violations(resp);
    assert!(
        !violations(resp).is_empty(),
        "{label}: at least one violation must be reported"
    );
    assert!(
        rendered.contains("0xE595"),
        "{label}: violations must carry the refusal code 0xE595; got: {rendered}"
    );
    assert!(
        rendered.contains(needle),
        "{label}: violations must mention {needle}; got: {rendered}"
    );
}

/// Neuter every digest-grammar clause in the shape text (mutant control).
/// Also neuters the refusal-code literal so the neutered shape's residual
/// chatter cannot be confused with the real gate's message.
fn neutered_shape() -> String {
    SHAPES
        .replace("sh:pattern \"^ni:///sha-512;[A-Za-z0-9_-]{86}$\" ;", "")
        .replace("0xE595", "0xE595_NEUTERED")
}

// ---- Drift guard ---------------------------------------------------------------

#[test]
fn authored_surface_is_the_referent() {
    for token in [
        "urn:oid:1.3.6.1.4.1.99999.46.1",
        "urn:oid:1.3.6.1.4.1.99999.46.2",
        "urn:oid:1.3.6.1.4.1.99999.46.3",
        "urn:oid:1.3.6.1.4.1.99999.46.4",
        "urn:oid:1.3.6.1.4.1.99999.46.5",
        "0xE595",
        "BANK_TRACE_SHA512_MISMATCH",
        "ni:///sha-512;[A-Za-z0-9_-]{86}",
        "TRACE-DECLARED",
        "TRACE-VERIFIED",
        "prov:wasDerivedFrom",
        "0xE801",
    ] {
        assert!(
            SHAPES.contains(token),
            "co-tenant shape must carry {token} — the surface moved; re-pin this probe"
        );
    }
    for token in [
        BT_PRE,
        BT_DECL,
        "TRACE-DECLARED",
        "TRACE-VERIFIED",
        "earl:passed",
    ] {
        assert!(
            VALID_TWIN.contains(token),
            "valid twin must carry {token} — the fixture moved; re-pin this probe"
        );
    }
    for token in ["POISON A", "POISON B", "POISON C", BT_PRE, BT_OTHER, "=="] {
        assert!(
            RED_WITNESS.contains(token),
            "red witness must carry {token} — the fixture moved; re-pin this probe"
        );
    }
}

// ---- Probe 1: the real surfaces parse through the real ABI ----------------------

#[test]
fn probe_shape_twin_and_witness_parse_as_turtle() {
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

// ---- Probe 3 (poison legs) -------------------------------------------------------

/// The REAL on-disk red witness carries three co-present poisons and must
/// fail closed under the real shape with 0xE595 chatter on the anchor and
/// declared-digest clauses.
#[test]
fn real_red_witness_fails_closed() {
    let r = shacl_call(RED_WITNESS, SHAPES);
    assert_violates_with(&r, "real red witness", "prov:wasDerivedFrom");
    let rendered = rendered_violations(&r);
    assert!(
        rendered.contains("prov:value"),
        "real red witness: the padded declared digest (POISON B) must surface too; got: {rendered}"
    );
}

/// POISON B isolated: the TRACE-DECLARED member's prov:value is PADDED
/// (BT-03 declared-digest grammar). Built by one documented minimal edit of
/// the valid twin (the quoted declared digest gains "==" — the exact
/// altered-grammar sha-512 mismatch). Mutant control: neutering every
/// digest-grammar clause must ADMIT the isolated poison — the probe flips.
#[test]
fn poison_b_padded_declared_digest_is_refused() {
    let padded_decl = format!("\"{BT_DECL}==\"");
    assert_eq!(
        VALID_TWIN.matches(&format!("\"{BT_DECL}\"")).count(),
        1,
        "valid twin must carry the declared digest as a quoted literal exactly once"
    );
    let payload = VALID_TWIN.replace(&format!("\"{BT_DECL}\""), &padded_decl);
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison B", "prov:value");

    let rn = shacl_call(&payload, &neutered_shape());
    assert_conforms(&rn, "Poison B / neutered BT-03 grammar shape");
}

/// POISON C isolated: the bundle's prov:wasDerivedFrom bank-trace pre-state
/// anchor is PADDED (BT-01 anchor grammar). Built by one documented minimal
/// edit of the valid twin (the anchor IRI gains "=="). Mutant control: the
/// same neutered shape must ADMIT the isolated poison.
#[test]
fn poison_c_padded_anchor_is_refused() {
    let padded_anchor = format!("{BT_PRE}==");
    let payload = VALID_TWIN.replace(&format!("<{BT_PRE}>"), &format!("<{padded_anchor}>"));
    assert_ne!(
        payload, VALID_TWIN,
        "valid twin must carry the anchor as an IRI reference"
    );
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison C", "prov:wasDerivedFrom");

    let rn = shacl_call(&payload, &neutered_shape());
    assert_conforms(&rn, "Poison C / neutered BT-01 grammar shape");
}

/// POISON A isolated: the TRACE-VERIFIED member's prov:hadPrimarySource
/// lands on a DIFFERENT artifact (BT_OTHER) than the declared digest
/// (BT_DECL) — the verified-over-the-same-artifact join is broken. Under
/// the shapes ALONE this payload conforms (every literal is canonical —
/// the shape's BT-04 note delegates the join to the paired gate), which is
/// exactly why the join sense is probed through the datalog seam in
/// Probe 4. Pinned here as a documented rewrite so the isolated payload
/// stays reproducible.
#[test]
fn poison_a_join_broken_payload_is_isolated() {
    let payload = VALID_TWIN.replace(&format!("<{BT_DECL}>"), &format!("<{BT_OTHER}>"));
    assert_ne!(
        payload, VALID_TWIN,
        "the verified leg's join IRI must appear in the valid twin"
    );
    let r = shacl_call(&payload, SHAPES);
    assert_conforms(
        &r,
        "Poison A payload / shape-only view: grammar clauses cannot see the broken join (delegated sense, see Probe 4)",
    );
}

// ---- Probe 4: delegated senses ----------------------------------------------------
// BT-04's note delegates the verified-over-the-same-artifact join to the
// paired gate. Probe it through datalog_evidence, same idiom as the sibling
// 0xE593 probe court: EDB-only negation target, strictly 3-ary [s,p,o]
// atoms. The DCAT prohibition complement (BT-05, ratified 0xE801) is probed
// directly through the real shacl seam.

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// A TRACE-VERIFIED leg whose source is not join-marked to the declared
/// digest verified over a foreign artifact.
fn join_rules() -> Vec<Value> {
    vec![json!({
        "head": pos("?v", REFUSE_0xE595_JOIN, "\"fired\""),
        "body": vec![
            pos("?v", "trace_verified_leg", "\"yes\""),
            neg("?v", "verified_over_declared_join", "\"yes\""),
        ],
    })]
}

fn derive(rules: Vec<Value>, facts: Vec<Value>) -> Value {
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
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

fn fired(resp: &Value, head: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(head))
}

fn assert_stratifies(rules: &[Value], label: &str) {
    let s = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(
        s["ok"],
        Value::Bool(true),
        "{label}: stratification must succeed: {s}"
    );
    let max = s["max_stratum"].as_i64().unwrap_or(0);
    assert!(
        max >= 1,
        "{label}: negation-carrying program needs strata above 0: {s}"
    );
}

#[test]
fn delegated_verified_join_fires_iff_verified_leg_is_not_joined() {
    assert_stratifies(&join_rules(), "verified join");
    // Fired: verified leg with NO verified_over_declared_join fact.
    let fired_case = derive(
        join_rules(),
        vec![
            pos("verified_over_declared_join", "is", "edb-only"),
            pos("v1", "trace_verified_leg", "\"yes\""),
        ],
    );
    assert!(
        fired(&fired_case, REFUSE_0xE595_JOIN),
        "verified leg with no join marker must fire: {fired_case}"
    );

    // Clean: the join marker is an EDB fact -> must NOT fire.
    let clean = derive(
        join_rules(),
        vec![
            pos("verified_over_declared_join", "is", "edb-only"),
            pos("v1", "trace_verified_leg", "\"yes\""),
            pos("v1", "verified_over_declared_join", "\"yes\""),
        ],
    );
    assert!(
        !fired(&clean, REFUSE_0xE595_JOIN),
        "joined verified leg must NOT fire: {clean}"
    );

    // Mutant control: neutered body predicate must silence the refusal.
    let neutered_text = serde_json::to_string(&join_rules()).expect("rules serialize");
    let neutered: Vec<Value> = serde_json::from_str(
        &neutered_text.replace("trace_verified_leg", "trace_verified_leg_NEUTERED"),
    )
    .expect("neutered rules deserialize");
    let rn = derive(
        neutered,
        vec![
            pos("verified_over_declared_join", "is", "edb-only"),
            pos("v1", "trace_verified_leg", "\"yes\""),
        ],
    );
    assert!(
        !fired(&rn, REFUSE_0xE595_JOIN),
        "neutered program must not fire the refusal: {rn}"
    );
}

#[test]
fn dcat_reification_is_refused_with_ratified_0xE801() {
    let payload = format!(
        "{DCAT_PREFIX}{VALID_TWIN}\n<urn:uuid:29000000-0000-4000-8000-00000000ed01> rdf:type dcat:Dataset .\n"
    );
    // rdf:type is already bound by the twin's prefixes? The twin binds
    // xsd/rdfs/prov/earl only — bind rdf here too.
    let payload = payload.replace(
        DCAT_PREFIX,
        "@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .\n@prefix dcat: <http://www.w3.org/ns/dcat#> .\n",
    );
    let r = shacl_call(&payload, SHAPES);
    assert_eq!(
        r["ok"],
        Value::Bool(true),
        "shacl op must run on the DCAT poison: {r}"
    );
    assert_eq!(
        r["conforms"],
        Value::Bool(false),
        "DCAT reification of the verification record MUST be refused: {r}"
    );
    let rendered = rendered_violations(&r);
    assert!(
        rendered.contains("0xE801"),
        "DCAT prohibition must carry the ratified code 0xE801; got: {rendered}"
    );
}
