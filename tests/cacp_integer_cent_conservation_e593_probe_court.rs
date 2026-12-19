//! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE593
//! INTEGER_CENT_CONSERVATION_FAIL (P28-SIL v3.0;
//! rules/graphlaw/refusal_registry.toml row 0xE593, owner sjira, status
//! "active", spec "P28-SIL v3.0" — a RATIFIED row; no PROPOSED disclosure
//! needed). Lane D4I-RAIL3-6, DoD -4, aspect "probe". NEW disjoint file; no
//! co-tenant file was edited.
//!
//! Sibling surface: tests/cacp_integer_cent_conservation_e593_datalog_court.rs
//! (datalog-rule aspect, D4I-RAIL3-2). This court is the disjoint probe
//! aspect: it PROBES the real co-tenant authored surface —
//! ~/sjira/rules/cacp/cacp_integer_cent_conservation.shacl.ttl, its VALID
//! twin, and its fully-populated RED WITNESS — through the crate's real ABI
//! seams (parse + shacl + datalog_evidence), same `"shacl"` op seam pinned
//! by tests/cacp_rw_court.rs / tests/genesis_shacl_court.rs.
//!
//! Probe law (fail-honest, disclosed here):
//! 1. The co-tenant shape, valid twin, and red witness are include_str!'d
//!    DIRECTLY from ~/sjira (read-only cross-repo reference; the path
//!    resolves ../.. from tests/). A drift guard pins the band IRIs, the
//!    anchor digest constant, and the refusal code, so shape/fixture edits
//!    flip this court.
//! 2. Unlike the 0xE591 sibling, the 0xE593 red witness is FULLY POPULATED
//!    on disk as of 2026-12-14 (two executable poison payloads, records
//!    .20/.21/.22 and .30/.31) — poisons A and B are probed from the real
//!    on-disk witness payloads, sliced per record so each poison is
//!    evaluated in isolation exactly as the co-tenant gate loads them. The
//!    mutant controls carry the non-vacuity burden: neutering the targeted
//!    shape clause must ADMIT the corresponding poison — a probe that
//!    cannot flip is FAIL.
//! 3. The witness header's delegated senses (the digest-equality
//!    join between declared and conserved legs, and the single-count
//!    ledger sense) are probed through the datalog NAF seam, same idiom as
//!    the sibling datalog court (EDB-only negation targets, strictly 3-ary
//!    [s,p,o] atoms).
//!
//! Documented rewrites: none needed on the SHACL legs (payloads are
//! transcribed verbatim from the witness); datalog atoms use the strictly
//! 3-ary [s,p,o] genesis form (unary p(X) -> [X, p, "yes"]).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surface (co-tenant, read-only include_str!) --------------------

const SHAPES: &str =
    include_str!("../../sjira/rules/cacp/cacp_integer_cent_conservation.shacl.ttl");
const VALID_TWIN: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_integer_cent_conservation_valid.ttl");
const RED_WITNESS: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_integer_cent_conservation_red_witness.ttl");

const GIFT_ANCHOR: &str =
    "3TgDb87QNpj-5v25lh7rlHNTqyubAxYAjPQPx5ipjEy3dGuv_Ecag4_hszUGDn2vPb_xcxR9jlYGwM0nXFl6ng";

const PREFIXES: &str = "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .\n\
@prefix prov: <http://www.w3.org/ns/prov#> .\n\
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
        rendered.contains("0xE593"),
        "{label}: violations must carry the refusal code 0xE593; got: {rendered}"
    );
    assert!(
        rendered.contains(needle),
        "{label}: violations must mention {needle}; got: {rendered}"
    );
}

/// Neuter one clause in the shape text (mutant control). Also neuters the
/// refusal-code literal so the neutered shape's residual chatter cannot be
/// confused with the real gate's message.
fn neutered_shape(from: &str, to: &str) -> String {
    SHAPES
        .replace(from, to)
        .replace("0xE593", "0xE593_NEUTERED")
}

/// Slice the red witness down to exactly one poison record family
/// (bundle + its members) so each poison is evaluated in isolation,
/// the same way the co-tenant paired gate loads payloads.
fn witness_slice(from_marker: &str, end_marker: &str) -> String {
    let start = RED_WITNESS
        .find(from_marker)
        .unwrap_or_else(|| panic!("witness marker {from_marker} missing — fixture moved"));
    let body = &RED_WITNESS[start..];
    let end = body.find(end_marker).unwrap_or(body.len());
    format!("{PREFIXES}\n{}", &body[..end])
}

// ---- Drift guard ---------------------------------------------------------------

#[test]
fn authored_surface_is_the_referent() {
    for token in [
        "urn:oid:1.3.6.1.4.1.99999.44.1",
        "urn:oid:1.3.6.1.4.1.99999.44.2",
        "urn:oid:1.3.6.1.4.1.99999.44.3",
        "urn:oid:1.3.6.1.4.1.99999.44.6",
        "urn:oid:1.3.6.1.4.1.99999.44.7",
        "0xE593",
        "INTEGER_CENT_CONSERVATION_FAIL",
        "ni:///sha-512;[A-Za-z0-9_-]{86}",
    ] {
        assert!(
            SHAPES.contains(token),
            "co-tenant shape must carry {token} — the surface moved; re-pin this probe"
        );
    }
    for token in [
        "urn:oid:1.3.6.1.4.1.99999.44.10",
        "urn:oid:1.3.6.1.4.1.99999.44.11",
        "urn:oid:1.3.6.1.4.1.99999.44.12",
        GIFT_ANCHOR,
        "AMOUNT-DECLARED",
        "AMOUNT-CONSERVED",
        "\"100000\"^^xsd:integer",
    ] {
        assert!(
            VALID_TWIN.contains(token),
            "valid twin must carry {token} — the fixture moved; re-pin this probe"
        );
    }
    for token in [
        "POISON A",
        "POISON B",
        "urn:oid:1.3.6.1.4.1.99999.44.20",
        "urn:oid:1.3.6.1.4.1.99999.44.30",
        "\"100000.50\"^^xsd:decimal",
    ] {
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

// ---- Probe 3 (poison legs from the real on-disk red witness) --------------------

#[test]
fn poison_a_fractional_cents_is_refused() {
    // Records .20/.21/.22 only — the fractional conserved leg.
    let payload = witness_slice("<urn:oid:1.3.6.1.4.1.99999.44.20>", "# POISON B");
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison A", "dcterms:extent");

    // Mutant control: removing the ICC-03 integer datatype clause must ADMIT
    // Poison A — the probe flips, so the refusal is carried by the shape,
    // not vacuous.
    let neutered = neutered_shape("sh:datatype xsd:integer ;", "");
    let rn = shacl_call(&payload, &neutered);
    assert_conforms(&rn, "Poison A / neutered ICC-03 shape");
}

#[test]
fn poison_b_missing_conserved_leg_is_refused() {
    // Record .30/.31 only — one member, AMOUNT-DECLARED only.
    let payload = witness_slice("<urn:oid:1.3.6.1.4.1.99999.44.30>", "");
    let r = shacl_call(&payload, SHAPES);
    assert_violates_with(&r, "Poison B", "prov:hadMember");

    // Mutant control: relaxing the closed-pair cardinality (2 -> 1) and
    // both qualified min-counts (1 -> 0) must ADMIT Poison B.
    let neutered = neutered_shape("sh:minCount 2 ;", "sh:minCount 1 ;")
        .replace("sh:qualifiedMinCount 1 ;", "sh:qualifiedMinCount 0 ;");
    let rn = shacl_call(&payload, &neutered);
    assert_conforms(&rn, "Poison B / neutered ICC-02 shape");
}

// ---- Probe 4: delegated senses via the datalog NAF seam -------------------------
// The shape header delegates the digest-equality conservation join (declared
// vs conserved legs) and the single-count ledger sense to the structural
// evaluator. Probe both through datalog_evidence, same idiom as the sibling
// datalog court: EDB-only negation targets, strictly 3-ary [s,p,o] atoms.

const REFUSE_0xE593_ANCHOR_MISMATCH: &str = "refuse_cacp_0xE593_conserved_anchor_mismatch";
const REFUSE_0xE593_DOUBLE_COUNT: &str = "refuse_cacp_0xE593_ledger_double_count";

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The conserved leg's anchor must equal the declared leg's gift anchor.
/// Negation targets the EDB-only `anchor_joined` marker (no defining
/// clauses) — stratification lawful.
fn anchor_rules() -> Vec<Value> {
    vec![json!({
        "head": pos("?m", REFUSE_0xE593_ANCHOR_MISMATCH, "\"fired\""),
        "body": vec![
            pos("?m", "amount_conserved_member", "\"yes\""),
            neg("?m", "anchor_joined", "\"yes\""),
        ],
    })]
}

/// A member asserted counted_once must carry the ledger's single-count
/// marker or it is being double-counted.
fn ledger_rules() -> Vec<Value> {
    vec![json!({
        "head": pos("?c", REFUSE_0xE593_DOUBLE_COUNT, "\"fired\""),
        "body": vec![
            pos("?c", "child_line", "\"yes\""),
            pos("?c", "counted_once", "\"yes\""),
            neg("?c", "ledger_single_count", "\"yes\""),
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
fn delegated_anchor_join_fires_iff_conserved_leg_is_not_joined() {
    assert_stratifies(&anchor_rules(), "anchor join");
    // Fired: conserved member with NO anchor_joined fact.
    let fired_case = derive(
        anchor_rules(),
        vec![
            pos("anchor_joined", "is", "edb-only"),
            pos("m1", "amount_conserved_member", "\"yes\""),
        ],
    );
    assert!(
        fired(&fired_case, REFUSE_0xE593_ANCHOR_MISMATCH),
        "unjoined conserved member must fire: {fired_case}"
    );

    // Clean: the join marker is an EDB fact -> must NOT fire.
    let clean = derive(
        anchor_rules(),
        vec![
            pos("anchor_joined", "is", "edb-only"),
            pos("m1", "amount_conserved_member", "\"yes\""),
            pos("m1", "anchor_joined", "\"yes\""),
        ],
    );
    assert!(
        !fired(&clean, REFUSE_0xE593_ANCHOR_MISMATCH),
        "joined conserved member must NOT fire: {clean}"
    );

    // Mutant control: neutered body predicate must silence the refusal.
    let neutered_text = serde_json::to_string(&anchor_rules()).expect("rules serialize");
    let neutered: Vec<Value> = serde_json::from_str(&neutered_text.replace(
        "amount_conserved_member",
        "amount_conserved_member_NEUTERED",
    ))
    .expect("neutered rules deserialize");
    let rn = derive(
        neutered,
        vec![
            pos("anchor_joined", "is", "edb-only"),
            pos("m1", "amount_conserved_member", "\"yes\""),
        ],
    );
    assert!(
        !fired(&rn, REFUSE_0xE593_ANCHOR_MISMATCH),
        "neutered program must not fire the refusal: {rn}"
    );
}

#[test]
fn delegated_single_count_fires_iff_counted_line_lacks_ledger_marker() {
    assert_stratifies(&ledger_rules(), "ledger single count");
    // Fired: counted_once child line with NO ledger_single_count fact.
    let fired_case = derive(
        ledger_rules(),
        vec![
            pos("ledger_single_count", "is", "edb-only"),
            pos("c1", "child_line", "\"yes\""),
            pos("c1", "counted_once", "\"yes\""),
        ],
    );
    assert!(
        fired(&fired_case, REFUSE_0xE593_DOUBLE_COUNT),
        "counted_once line without a ledger marker must fire: {fired_case}"
    );

    // Clean: ledger_single_count present -> must NOT fire.
    let clean = derive(
        ledger_rules(),
        vec![
            pos("ledger_single_count", "is", "edb-only"),
            pos("c1", "child_line", "\"yes\""),
            pos("c1", "counted_once", "\"yes\""),
            pos("c1", "ledger_single_count", "\"yes\""),
        ],
    );
    assert!(
        !fired(&clean, REFUSE_0xE593_DOUBLE_COUNT),
        "ledger-single-counted line must NOT fire: {clean}"
    );

    // A line NOT asserted counted_once must not fire even with no ledger
    // marker (the counted_once body atom is load-bearing).
    let not_counted = derive(
        ledger_rules(),
        vec![
            pos("ledger_single_count", "is", "edb-only"),
            pos("c2", "child_line", "\"yes\""),
        ],
    );
    assert!(
        !fired(&not_counted, REFUSE_0xE593_DOUBLE_COUNT),
        "line without counted_once must not fire: {not_counted}"
    );

    // Mutant control: neutering counted_once must silence the fired case.
    let neutered_text = serde_json::to_string(&ledger_rules()).expect("rules serialize");
    let neutered: Vec<Value> =
        serde_json::from_str(&neutered_text.replace("counted_once", "counted_once_NEUTERED"))
            .expect("neutered rules deserialize");
    let rn = derive(
        neutered,
        vec![
            pos("ledger_single_count", "is", "edb-only"),
            pos("c1", "child_line", "\"yes\""),
            pos("c1", "counted_once", "\"yes\""),
        ],
    );
    assert!(
        !fired(&rn, REFUSE_0xE593_DOUBLE_COUNT),
        "neutered program must silence the refusal: {rn}"
    );
}
