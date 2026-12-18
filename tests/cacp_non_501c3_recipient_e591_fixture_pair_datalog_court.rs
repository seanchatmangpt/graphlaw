//! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE591
//! NON_501C3_RECIPIENT (P28-SIL v3.0; rules/graphlaw/refusal_registry.toml
//! row 0xE591, owner sjira, status active — a RATIFIED row, unlike the
//! PROPOSED 0xE13x cacp_binding band used by the sibling courts).
//! Lane D4I-RAIL1-4, DoD -4, aspect fixture-pair; all files in this lane are
//! NEW disjoint files (fixtures dir + this court); no co-tenant file was
//! edited.
//!
//! Sibling surface (same cacp admission idiom): the fixture-pair aspect in
//! ~/sjira rules/cacp/*_red_witness.ttl / *_valid.ttl pairs feeding datalog
//! fixture courts; here the pair lives graphlaw-side under
//! tests/fixtures/cacp_e591_non_501c3/ because rules/cacp/ is co-tenant
//! property this lane must not touch.
//!
//! Family (0xE591 NON_501C3_RECIPIENT): a disbursement Activity whose
//! recipient does not carry an admitted 501(c)(3) acknowledgment receipt in
//! the reserved band urn:oid:1.3.6.1.4.1.99999.7.* is refused.
//!
//!   Family D1 (0xE591): refuse_cacp_0xE591_non_501c3_recipient(A) :-
//!     disbursement(A), disburses_to(A, R), not recipient_501c3_admitted(R).
//!   Family D2 (0xE591): refuse_cacp_0xE591_ack_out_of_band(A) :-
//!     disbursement(A), disburses_to(A, R), ack_derivation(R, K),
//!     not ack_in_band(K).
//!
//! D1 is negation-as-failure over the EDB-only recipient_501c3_admitted; D2
//! separates the poison shape where an ack derivation exists but lands out of
//! band — the red witness's exact shape — so the pair distinguishes "no ack
//! at all" from "ack out of band".
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs,
//! tests/genesis_datalog_court.rs,
//! tests/cacp_subcontract_before_dispatch_e138_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata`, the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the 0xE591 family (checked 2026-12-14); the rule text above is the
//! transcription source, and the fixture pair under
//! tests/fixtures/cacp_e591_non_501c3/ is the authored-surface referent this
//! court loads via include_str! with a drift guard. The fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (semantics-preserving, forced by the strictly 3-ary
//! `[s,p,o]` atom form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - band membership is folded into the fact vocabulary: `ack_in_band(K)`
//!   facts are injected ONLY for band-7 ack IRIs (guarded by the red-witness
//!   control, which never injects it for the band-9 ack).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e591_non_501c3/cacp_non_501c3_recipient_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_e591_non_501c3/cacp_non_501c3_recipient_red_witness.ttl");

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_0xE591_NO_ACK: &str = "refuse_cacp_0xE591_non_501c3_recipient";
const REFUSE_0xE591_OUT_OF_BAND: &str = "refuse_cacp_0xE591_ack_out_of_band";

// Fixture constants (mirror the fixture pair's IRIs).
const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-1\"";
const VALID_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.1-recipient-1\"";
const VALID_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.1-ack-1\"";
const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-2\"";
const RED_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.2-recipient-2\"";
const RED_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.9.9-ack-9\"";

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its activity, recipient, and in-band ack.
    for token in [
        "99999.2.15-activity-1",
        "99999.5.1-recipient-1",
        "99999.7.1-ack-1",
        "irc_170f8_501c3_ack",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the out-of-band (band 9) ack poison and is
    // labeled as the red witness of the pair.
    for token in [
        "99999.2.15-activity-2",
        "99999.5.2-recipient-2",
        "99999.9.9-ack-9",
        "Red witness",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // Pair invariant: the two witnesses name DIFFERENT activities and
    // DIFFERENT acks — a pair collapsed to one witness is not a pair.
    assert_ne!(VALID_ACT, RED_ACT);
    assert_ne!(VALID_ACK, RED_ACK);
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

/// The 0xE591 program (dispatch naming, family order). Negated atoms target
/// EDB-only predicates, so stratification is lawful.
fn non_501c3_e591_rules() -> Vec<Value> {
    let a = "?a";
    let r = "?r";
    let k = "?k";
    vec![
        // Family D1 (0xE591): refuse_cacp_0xE591_non_501c3_recipient(A) :-
        //   disbursement(A), disburses_to(A, R), not recipient_501c3_admitted(R).
        rule(
            pos(a, REFUSE_0xE591_NO_ACK, "\"fired\""),
            vec![
                pos(a, "disbursement", "\"yes\""),
                pos(a, "disburses_to", r),
                neg(r, "recipient_501c3_admitted", "\"yes\""),
            ],
        ),
        // Family D2 (0xE591): refuse_cacp_0xE591_ack_out_of_band(A) :-
        //   disbursement(A), disburses_to(A, R), ack_derivation(R, K),
        //   not ack_in_band(K).
        rule(
            pos(a, REFUSE_0xE591_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(a, "disbursement", "\"yes\""),
                pos(a, "disburses_to", r),
                pos(r, "ack_derivation", k),
                neg(k, "ack_in_band", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&non_501c3_e591_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("recipient_501c3_admitted", "is", "edb-only"),
        pos("ack_in_band", "is", "edb-only"),
    ]
}

// ---- Stratification -------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_e591_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": non_501c3_e591_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE591_NO_ACK, REFUSE_0xE591_OUT_OF_BAND] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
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

fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
    derive_with_rules(non_501c3_e591_rules(), facts)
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
    !fired(&resp, REFUSE_0xE591_NO_ACK) && !fired(&resp, REFUSE_0xE591_OUT_OF_BAND)
}

// ---- Family D1: no admitted 501c3 ack at all -----------------------------------------

#[test]
fn d1_fires_iff_recipient_has_no_admitted_501c3_ack() {
    // Fired: a disbursement whose recipient carries no admitted-ack fact ->
    // NAF over recipient_501c3_admitted fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos(VALID_ACT, "disbursement", "\"yes\""),
            pos(VALID_ACT, "disburses_to", VALID_RCP),
            // no recipient_501c3_admitted(VALID_RCP) fact -> D1 fires
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE591_NO_ACK),
        "recipient without an admitted 501c3 ack must fire D1; derived: {}",
        fired_case
    );

    // Clean: the admitted-ack fact exists -> D1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos(VALID_ACT, "disbursement", "\"yes\""),
            pos(VALID_ACT, "disburses_to", VALID_RCP),
            pos(VALID_RCP, "recipient_501c3_admitted", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE591_NO_ACK),
        "admitted recipient must NOT fire D1"
    );

    // Mutant control: neutered body predicate must silence D1.
    assert!(
        neutered_silent(
            "disbursement",
            vec![vec![
                pos(VALID_ACT, "disbursement", "\"yes\""),
                pos(VALID_ACT, "disburses_to", VALID_RCP),
            ]],
        ),
        "neutered disbursement must silence D1"
    );
}

// ---- Family D2: ack derivation exists but out of band ---------------------------------

#[test]
fn d2_fires_iff_ack_is_outside_band_7() {
    // Fired: the red witness shape — ack derivation exists, ack is band 9,
    // the band EDB enumerates only band-7 acks, so `not ack_in_band` fires.
    // NOTE: `ack_in_band` facts are injected ONLY for band-7 ack IRIs (the
    // band fold); the band-9 ack never carries one.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "disbursement", "\"yes\""),
            pos(RED_ACT, "disburses_to", RED_RCP),
            pos(RED_RCP, "ack_derivation", RED_ACK),
            // no ack_in_band(RED_ACK) — band-9 ack, band fold withholds it
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE591_OUT_OF_BAND),
        "out-of-band ack must fire D2; derived: {}",
        fired_case
    );

    // Clean: an in-band (band 7) ack derivation -> D2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos(VALID_ACT, "disbursement", "\"yes\""),
            pos(VALID_ACT, "disburses_to", VALID_RCP),
            pos(VALID_RCP, "ack_derivation", VALID_ACK),
            pos(VALID_ACK, "ack_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE591_OUT_OF_BAND),
        "in-band ack must NOT fire D2"
    );

    // Mutant controls: neutering `ack_derivation` silences D2 (targeted head
    // only; D1 may fire because recipient_501c3_admitted is absent). Neutering
    // the negated predicate `ack_in_band` on the clean case flips D2 ON.
    let neutered_ack_deriv = derive_with_rules(
        neutered_rules("ack_derivation"),
        vec![vec![
            pos(RED_ACT, "disbursement", "\"yes\""),
            pos(RED_ACT, "disburses_to", RED_RCP),
            pos(RED_RCP, "ack_derivation", RED_ACK),
        ]],
    );
    assert!(
        !fired(&neutered_ack_deriv, REFUSE_0xE591_OUT_OF_BAND),
        "neutered ack_derivation must silence D2: {neutered_ack_deriv}"
    );
    let flipped_d2 = derive_with_rules(
        neutered_rules("ack_in_band"),
        [
            edb_marker_facts(),
            vec![
                pos(VALID_ACT, "disbursement", "\"yes\""),
                pos(VALID_ACT, "disburses_to", VALID_RCP),
                pos(VALID_RCP, "ack_derivation", VALID_ACK),
                pos(VALID_ACK, "ack_in_band", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&flipped_d2, REFUSE_0xE591_OUT_OF_BAND),
        "neutered ack_in_band on clean case must flip D2 ON: {flipped_d2}"
    );
}

// ---- Cross-family: fixture-pair poisons -------------------------------------------------

#[test]
fn fixture_pair_poisons_map_to_the_e591_families() {
    // Valid fixture (band-7 ack admitted): neither family fires.
    let lawful = derive([
        edb_marker_facts(),
        vec![
            pos(VALID_ACT, "disbursement", "\"yes\""),
            pos(VALID_ACT, "disburses_to", VALID_RCP),
            pos(VALID_RCP, "recipient_501c3_admitted", "\"yes\""),
            pos(VALID_RCP, "ack_derivation", VALID_ACK),
            pos(VALID_ACK, "ack_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&lawful, REFUSE_0xE591_NO_ACK) && !fired(&lawful, REFUSE_0xE591_OUT_OF_BAND),
        "valid fixture must fire neither family"
    );

    // Red witness (band-9 ack): both families fire — D2 (derivation out of
    // band) and D1 (no recipient_501c3_admitted fact exists for the band-9
    // recipient; the band fold never injects one).
    let red = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "disbursement", "\"yes\""),
            pos(RED_ACT, "disburses_to", RED_RCP),
            pos(RED_RCP, "ack_derivation", RED_ACK),
        ],
    ]);
    assert!(
        fired(&red, REFUSE_0xE591_OUT_OF_BAND),
        "red witness must fire D2"
    );
    assert!(
        fired(&red, REFUSE_0xE591_NO_ACK),
        "red witness must also fire D1 (no admitted fact for the band-9 recipient)"
    );
}
