//! Court: CACP VERTICAL-2 NON-CUSTODIAL GATE — band "0xE595 bank-rail trace
//! digest", aspect "datalog-rule" (lane D4I-TAX9-8, DoD -4), mirroring the
//! sibling 0xE593 integer-cent-conservation court idiom (tests/
//! cacp_integer_cent_conservation_e593_datalog_court.rs <- tests/
//! cacp_pooled_custody_e592_datalog_court.rs <- tests/
//! cacp_cargo_chain_of_custody_datalog_court.rs <- tests/cacp_datalog_court.rs).
//!
//! The 0xE595 sense is ALREADY RATIFIED: 0xE595 BANK_TRACE_SHA512_MISMATCH,
//! owner = sjira, status = "active", spec = "P28-SIL v3.0" (sjira rules/
//! graphlaw/refusal_registry.toml row 0xE595 — read, never written, by this
//! lane; no PROPOSED allocation, no registry edit, no renumbering).
//!
//! Family (the Vertical-2 bank-rail trace digest gate, datalog-rule aspect):
//!
//!   R1 (0xE595): refuse_cacp_0xE595_trace_digest_mismatch(V) :-
//!     verification_record(V), not digest_consistent(V, "yes").
//!   R2 (0xE595): refuse_cacp_0xE595_anchor_digest_non_canonical(A) :-
//!     bank_trace_anchor(A), not anchor_digest_canonical(A, "yes").
//!   R3 (0xE595): refuse_cacp_0xE595_verified_leg_unanchored(V) :-
//!     verification_record(V), verified_leg_declared(V, "yes"),
//!     not verified_leg_anchored(V, "yes").
//!
//! Semantics: a bank-trace digest verification is lawful only when the
//! verified digest equals the co-traced declared digest (R1: negation-as-
//! failure over the EDB-only digest_consistent marker — any verification
//! record without a consistency projection is 0xE595); every ni:///sha-512;
//! anchor digest carried on the record must be canonical (86-char unpadded
//! Base64url, projected by the host at court load — RFC-L1BB-0000, never a
//! hardcoded TOML constant; R2); and a record that DECLARES a verified leg
//! must carry the anchored join over the same artifact (R3 — the shape's
//! BT-04 note assigns the verified-over-the-same-artifact join to the paired
//! gate). Firing any refuse head is the 0xE595 refusal.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): the statutory rule text above is the
//! transcription source; the sibling fixture
//! tests/cacp_bank_trace_sha512_e595.dl (authored by THIS lane, same
//! family/rules) is the transcription referent. The fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the sibling courts, forced by
//! the strictly 3-ary `[s, p, o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: this court is the lane-unique 0xE595
//! datalog-rule family. The co-tenant surfaces (0xE592 pooled custody,
//! the 0xE595 probe tests/cacp_bank_trace_sha512_e595_probe_court.rs lane
//! D4I-RAIL5-6, the time-shape sibling tests/
//! cacp_bank_trace_time_shape_datalog_court.rs lane D4I-TAX9-2, and the
//! mu_mem fixture tests/cacp_bank_trace_mu_mem_constant_source.dl lane
//! D4I-TAX9-6) are disjoint files and are not touched here.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE595_trace_digest_mismatch";
const REFUSE_R2: &str = "refuse_cacp_0xE595_anchor_digest_non_canonical";
const REFUSE_R3: &str = "refuse_cacp_0xE595_verified_leg_unanchored";

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

/// `p` = positive atom `[s,p,o]`; `n` = negated atom.
fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The bank-rail trace digest program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate (`digest_consistent`,
/// `anchor_digest_canonical`, `verified_leg_anchored` — no defining
/// clauses), so stratification is lawful.
fn trace_digest_rules() -> Vec<Value> {
    let v = "?v";
    let a = "?a";
    vec![
        // R1: refuse_cacp_0xE595_trace_digest_mismatch(V) :-
        //   verification_record(V), not digest_consistent(V, "yes").
        rule(
            pos(v, REFUSE_R1, "\"fired\""),
            vec![
                pos(v, "verification_record", "\"yes\""),
                neg(v, "digest_consistent", "\"yes\""),
            ],
        ),
        // R2: refuse_cacp_0xE595_anchor_digest_non_canonical(A) :-
        //   bank_trace_anchor(A), not anchor_digest_canonical(A, "yes").
        rule(
            pos(a, REFUSE_R2, "\"fired\""),
            vec![
                pos(a, "bank_trace_anchor", "\"yes\""),
                neg(a, "anchor_digest_canonical", "\"yes\""),
            ],
        ),
        // R3: refuse_cacp_0xE595_verified_leg_unanchored(V) :-
        //   verification_record(V), verified_leg_declared(V, "yes"),
        //   not verified_leg_anchored(V, "yes").
        rule(
            pos(v, REFUSE_R3, "\"fired\""),
            vec![
                pos(v, "verification_record", "\"yes\""),
                pos(v, "verified_leg_declared", "\"yes\""),
                neg(v, "verified_leg_anchored", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&trace_digest_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("digest_consistent", "is", "edb-only"),
        pos("anchor_digest_canonical", "is", "edb-only"),
        pos("verified_leg_anchored", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the trace-digest program over `facts`; return derived facts.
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

fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
    derive_with_rules(trace_digest_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// produce the flipped verdict required by each test — proving each family's
/// fire is carried by the transcribed body, not by vacuous negation-as-failure.
fn neutered_fires_family(predicate: &str, facts: Vec<Vec<Value>>, refuse: &str) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    fired(&resp, refuse)
}

// ---- Family R1: verification record whose digest is not consistent -----------

#[test]
fn r1_fires_iff_verification_record_lacks_digest_consistency() {
    // Fired: verification record with NO digest_consistent fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("v1", "verification_record", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R1),
        "verification record without a digest_consistent marker must fire R1; derived: {fired_case}"
    );

    // Clean: digest_consistent(v1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("v1", "verification_record", "\"yes\""),
            pos("v1", "digest_consistent", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R1),
        "digest-consistent verification record must NOT fire R1; derived: {clean}"
    );

    // Non-vacuity: neutering digest_consistent must flip the clean case.
    assert!(
        neutered_fires_family(
            "digest_consistent",
            vec![
                vec![pos("v1", "verification_record", "\"yes\"")],
                vec![pos("v1", "digest_consistent", "\"yes\"")],
            ],
            REFUSE_R1,
        ),
        "neutered digest_consistent must make the consistent record fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering verification_record must silence the family
    // (no vacuous fire from negation alone).
    let silent = derive_with_rules(neutered_rules("verification_record"), [edb_marker_facts()]);
    assert!(
        !fired(&silent, REFUSE_R1),
        "neutered verification_record body atom must silence R1 (no vacuous fire)"
    );
}

// ---- Family R2: anchor whose digest is not canonical --------------------------

#[test]
fn r2_fires_iff_anchor_lacks_canonical_digest_projection() {
    // Fired: bank-trace anchor with NO anchor_digest_canonical fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("a1", "bank_trace_anchor", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R2),
        "bank-trace anchor without a canonical-digest projection must fire R2; derived: {fired_case}"
    );

    // Clean: anchor_digest_canonical(a1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "bank_trace_anchor", "\"yes\""),
            pos("a1", "anchor_digest_canonical", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R2),
        "canonical-anchored bank-trace anchor must NOT fire R2; derived: {clean}"
    );

    // Non-vacuity: neutering anchor_digest_canonical must flip the clean case.
    assert!(
        neutered_fires_family(
            "anchor_digest_canonical",
            vec![
                vec![pos("a1", "bank_trace_anchor", "\"yes\"")],
                vec![pos("a1", "anchor_digest_canonical", "\"yes\"")],
            ],
            REFUSE_R2,
        ),
        "neutered anchor_digest_canonical must make the canonical anchor fire R2 (mutation kill)"
    );
}

// ---- Family R3: declared verified leg with no anchored join --------------------

#[test]
fn r3_fires_iff_declared_verified_leg_is_unanchored() {
    // Fired: record declaring a verified leg with NO verified_leg_anchored fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("v2", "verification_record", "\"yes\""),
            pos("v2", "verified_leg_declared", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R3),
        "declared verified leg without an anchored join must fire R3; derived: {fired_case}"
    );

    // Clean: verified_leg_anchored(v2) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("v2", "verification_record", "\"yes\""),
            pos("v2", "verified_leg_declared", "\"yes\""),
            pos("v2", "verified_leg_anchored", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R3),
        "anchored verified leg must NOT fire R3; derived: {clean}"
    );

    // A record NOT declaring a verified leg must not fire R3 even with no
    // anchored join (the verified_leg_declared body atom is load-bearing).
    let not_declared = derive([
        edb_marker_facts(),
        vec![pos("v3", "verification_record", "\"yes\"")],
    ]);
    assert!(
        !fired(&not_declared, REFUSE_R3),
        "record without verified_leg_declared must not fire R3; derived: {not_declared}"
    );

    // Non-vacuity: neutering verified_leg_anchored must flip the clean case.
    assert!(
        neutered_fires_family(
            "verified_leg_anchored",
            vec![
                vec![pos("v2", "verification_record", "\"yes\"")],
                vec![pos("v2", "verified_leg_declared", "\"yes\"")],
                vec![pos("v2", "verified_leg_anchored", "\"yes\"")],
            ],
            REFUSE_R3,
        ),
        "neutered verified_leg_anchored must make the declared leg fire R3 (mutation kill)"
    );

    // Non-vacuity: neutering verified_leg_declared must silence the fired case.
    let silent = derive_with_rules(
        neutered_rules("verified_leg_declared"),
        [
            edb_marker_facts(),
            vec![
                pos("v2", "verification_record", "\"yes\""),
                pos("v2", "verified_leg_declared", "\"yes\""),
            ],
        ],
    );
    assert!(
        !fired(&silent, REFUSE_R3),
        "neutered verified_leg_declared body atom must silence R3 (no vacuous fire)"
    );
}

// ---- Cross-family independence ------------------------------------------------------

#[test]
fn families_fire_independently() {
    // A fully clean estate: consistency projected, anchors canonical, declared
    // legs anchored — no 0xE595 family may fire.
    let all_clean = derive([
        edb_marker_facts(),
        vec![
            pos("v1", "verification_record", "\"yes\""),
            pos("v1", "digest_consistent", "\"yes\""),
            pos("a1", "bank_trace_anchor", "\"yes\""),
            pos("a1", "anchor_digest_canonical", "\"yes\""),
            pos("v1", "verified_leg_declared", "\"yes\""),
            pos("v1", "verified_leg_anchored", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&all_clean, REFUSE_R1)
            && !fired(&all_clean, REFUSE_R2)
            && !fired(&all_clean, REFUSE_R3),
        "fully clean estate must not fire any 0xE595 family; derived: {all_clean}"
    );

    // A single inconsistent verification record must fire R1 EXACTLY
    // (R2/R3 silent — no anchor, no declared leg in this scenario).
    let record_only = derive([
        edb_marker_facts(),
        vec![pos("v9", "verification_record", "\"yes\"")],
    ]);
    assert!(
        fired(&record_only, REFUSE_R1)
            && !fired(&record_only, REFUSE_R2)
            && !fired(&record_only, REFUSE_R3),
        "record-only violation must fire R1 exactly; derived: {record_only}"
    );
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_trace_digest_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful. The strata check is invoked
    // through the same dispatch as the sibling courts; the marker facts
    // enumerate the EDB-only predicates.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": trace_digest_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only trace-digest family: {resp}"
    );
}
