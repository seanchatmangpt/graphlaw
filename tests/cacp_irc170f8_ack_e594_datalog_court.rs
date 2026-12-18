//! Court: CACP VERTICAL-2 NON-CUSTODIAL GATE — band "0xE594", aspect
//! "datalog-rule" (lane D4I-RAIL4-2, DoD -4), mirroring the sibling
//! 0xE593 integer-cent-conservation court idiom (tests/
//! cacp_integer_cent_conservation_e593_datalog_court.rs <- tests/
//! cacp_pooled_custody_e592_datalog_court.rs <- tests/
//! cacp_cargo_chain_of_custody_datalog_court.rs <- tests/cacp_datalog_court.rs).
//!
//! The 0xE594 sense is ALREADY RATIFIED: 0xE594 IRC_170F8_ACK_INCOMPLETE,
//! owner = sjira, status = "active", spec = P28-SIL v3.0 (sjira rules/
//! graphlaw/refusal_registry.toml, P28-SIL v3.0 Sovereign Stewardship CPA
//! Verifier Refusals 0xE591-0xE597 band). No PROPOSED allocation, no
//! registry edit, no renumbering — the registry row is the sense source and
//! is read, not written, by this lane.
//!
//! Domain semantics (transcribed from the sibling shape-aspect family,
//! rules/cacp/cacp_irc170f8_ack.shacl.ttl, lane D4I-RAIL4-1): IRC 26 U.S.C.
//! 170(f)(8) — a contemporaneous written acknowledgment for a charitable
//! contribution of $250 or more. In the P28-SIL sovereign-stewardship model
//! the ack is NON-CUSTODIAL evidence: it records the acknowledgment, never
//! possession of property. An ack-record is COMPLETE iff it carries, each
//! exactly once: an earl:result_justification ("ack_complete_170f8" |
//! "ack_incomplete_170f8"), a dcterms:created ISO date, and a dcterms:extent
//! integer-cent amount, and it references exactly one donation-record. An
//! ack carrying the justification "ack_incomplete_170f8", or missing any of
//! the three completeness legs or the donation join, is the 0xE594 sense.
//!
//! Family (the Vertical-2 non-custodial gate, datalog-rule aspect):
//!
//!   R1 (0xE594): refuse_cacp_0xE594_ack_justification_missing(A) :-
//!     ack_record(A), not ack_justified(A, "yes").
//!   R2 (0xE594): refuse_cacp_0xE594_ack_attests_incomplete(A) :-
//!     ack_record(A), attests_incomplete(A, "yes").
//!   R3 (0xE594): refuse_cacp_0xE594_ack_undated(A) :-
//!     ack_record(A), not ack_dated(A, "yes").
//!   R4 (0xE594): refuse_cacp_0xE594_ack_amount_missing(A) :-
//!     ack_record(A), not ack_amount_present(A, "yes").
//!   R5 (0xE594): refuse_cacp_0xE594_ack_donation_join_missing(A) :-
//!     ack_record(A), not ack_joined_to_donation(A, "yes").
//!
//! Semantics: an acknowledgment record is lawful only when it carries a
//! completeness attestation (R1: negation-as-failure over the EDB-only
//! ack_justified marker — any un-attested ack is 0xE594); an ack whose
//! attestation is the explicit "ack_incomplete_170f8" literal is 0xE594 by
//! its own word (R2, positive body); an undated acknowledgment is not
//! contemporaneous (R3); an amount-less acknowledgment fails the $250+ /
//! extent leg (R4); and an ack that does not join exactly to a
//! donation-record leaves the acknowledgment unanchored to a contribution
//! (R5). Firing any refuse head is the 0xE594 refusal.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): the datalog-rule aspect for 0xE594 has
//! NO on-disk `.dl` fixture — the transcription source is the shape-aspect
//! sibling family's domain-semantics header (rules/cacp/
//! cacp_irc170f8_ack.shacl.ttl, checked 2026-12-14) plus the registry row.
//! Documented rewrites (same house rules as the sibling courts, forced by
//! the strictly 3-ary `[s, p, o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: this court is the lane-unique 0xE594
//! IRC-170(f)(8) datalog-rule family; the shape-aspect sibling family
//! (rules/cacp/cacp_irc170f8_ack.shacl.ttl + fixtures + red-witness court,
//! lane D4I-RAIL4-1) and the 0xE593 datalog sibling are disjoint lanes'
//! files and are not touched here.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE594_ack_justification_missing";
const REFUSE_R2: &str = "refuse_cacp_0xE594_ack_attests_incomplete";
const REFUSE_R3: &str = "refuse_cacp_0xE594_ack_undated";
const REFUSE_R4: &str = "refuse_cacp_0xE594_ack_amount_missing";
const REFUSE_R5: &str = "refuse_cacp_0xE594_ack_donation_join_missing";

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

/// The IRC 170(f)(8) completeness program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate (`ack_justified`,
/// `ack_dated`, `ack_amount_present`, `ack_joined_to_donation` — no defining
/// clauses), so stratification is lawful.
fn ack_rules() -> Vec<Value> {
    let a = "?a";
    vec![
        // R1: refuse_cacp_0xE594_ack_justification_missing(A) :-
        //   ack_record(A), not ack_justified(A, "yes").
        rule(
            pos(a, REFUSE_R1, "\"fired\""),
            vec![
                pos(a, "ack_record", "\"yes\""),
                neg(a, "ack_justified", "\"yes\""),
            ],
        ),
        // R2: refuse_cacp_0xE594_ack_attests_incomplete(A) :-
        //   ack_record(A), attests_incomplete(A, "yes").
        rule(
            pos(a, REFUSE_R2, "\"fired\""),
            vec![
                pos(a, "ack_record", "\"yes\""),
                pos(a, "attests_incomplete", "\"yes\""),
            ],
        ),
        // R3: refuse_cacp_0xE594_ack_undated(A) :-
        //   ack_record(A), not ack_dated(A, "yes").
        rule(
            pos(a, REFUSE_R3, "\"fired\""),
            vec![
                pos(a, "ack_record", "\"yes\""),
                neg(a, "ack_dated", "\"yes\""),
            ],
        ),
        // R4: refuse_cacp_0xE594_ack_amount_missing(A) :-
        //   ack_record(A), not ack_amount_present(A, "yes").
        rule(
            pos(a, REFUSE_R4, "\"fired\""),
            vec![
                pos(a, "ack_record", "\"yes\""),
                neg(a, "ack_amount_present", "\"yes\""),
            ],
        ),
        // R5: refuse_cacp_0xE594_ack_donation_join_missing(A) :-
        //   ack_record(A), not ack_joined_to_donation(A, "yes").
        rule(
            pos(a, REFUSE_R5, "\"fired\""),
            vec![
                pos(a, "ack_record", "\"yes\""),
                neg(a, "ack_joined_to_donation", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&ack_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("ack_justified", "is", "edb-only"),
        pos("ack_dated", "is", "edb-only"),
        pos("ack_amount_present", "is", "edb-only"),
        pos("ack_joined_to_donation", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the 170(f)(8) program over `facts`; return derived facts.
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
    derive_with_rules(ack_rules(), facts)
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

// ---- Family R1: ack record with no completeness attestation --------------------

#[test]
fn r1_fires_iff_ack_lacks_justification_marker() {
    // Fired: ack record with NO ack_justified fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("ack1", "ack_record", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R1),
        "ack record without a completeness attestation must fire R1; derived: {fired_case}"
    );

    // Clean: ack_justified(ack1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("ack1", "ack_record", "\"yes\""),
            pos("ack1", "ack_justified", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R1),
        "attested ack record must NOT fire R1; derived: {clean}"
    );

    // Non-vacuity: neutering ack_justified must flip the clean case to fired
    // (the fire is carried by the body atom, not vacuous negation).
    assert!(
        neutered_fires_family(
            "ack_justified",
            vec![
                vec![pos("ack1", "ack_record", "\"yes\"")],
                vec![pos("ack1", "ack_justified", "\"yes\"")],
            ],
            REFUSE_R1,
        ),
        "neutered ack_justified must make the attested ack fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering ack_record must silence the family
    // (no vacuous fire from negation alone).
    let silent = derive_with_rules(neutered_rules("ack_record"), [edb_marker_facts()]);
    assert!(
        !fired(&silent, REFUSE_R1),
        "neutered ack_record body atom must silence R1 (no vacuous fire)"
    );
}

// ---- Family R2: ack record whose own attestation is the incomplete literal -----

#[test]
fn r2_fires_iff_ack_attests_incomplete() {
    // Fired: ack carrying the explicit ack_incomplete_170f8 attestation.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("ack2", "ack_record", "\"yes\""),
            pos("ack2", "attests_incomplete", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R2),
        "ack attesting ack_incomplete_170f8 must fire R2; derived: {fired_case}"
    );

    // Clean: complete attestation (ack_justified, no attests_incomplete) -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("ack3", "ack_record", "\"yes\""),
            pos("ack3", "ack_justified", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R2),
        "ack attesting completeness must NOT fire R2; derived: {clean}"
    );

    // Non-vacuity: neutering attests_incomplete must silence the fired case
    // (positive body atom is load-bearing).
    let silent = derive_with_rules(
        neutered_rules("attests_incomplete"),
        [
            edb_marker_facts(),
            vec![
                pos("ack2", "ack_record", "\"yes\""),
                pos("ack2", "attests_incomplete", "\"yes\""),
            ],
        ],
    );
    assert!(
        !fired(&silent, REFUSE_R2),
        "neutered attests_incomplete body atom must silence R2 (mutation kill)"
    );
}

// ---- Family R3: undated (non-contemporaneous) acknowledgment -------------------

#[test]
fn r3_fires_iff_ack_undated() {
    // Fired: ack record with NO ack_dated fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("ack4", "ack_record", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R3),
        "undated ack record must fire R3; derived: {fired_case}"
    );

    // Clean: ack_dated(ack4) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("ack4", "ack_record", "\"yes\""),
            pos("ack4", "ack_dated", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R3),
        "dated ack record must NOT fire R3; derived: {clean}"
    );

    // Non-vacuity: neutering ack_dated must flip the clean case.
    assert!(
        neutered_fires_family(
            "ack_dated",
            vec![
                vec![pos("ack4", "ack_record", "\"yes\"")],
                vec![pos("ack4", "ack_dated", "\"yes\"")],
            ],
            REFUSE_R3,
        ),
        "neutered ack_dated must make the dated ack fire R3 (mutation kill)"
    );
}

// ---- Family R4: amount-less acknowledgment --------------------------------------

#[test]
fn r4_fires_iff_ack_amount_missing() {
    // Fired: ack record with NO ack_amount_present fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("ack5", "ack_record", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R4),
        "amount-less ack record must fire R4; derived: {fired_case}"
    );

    // Clean: ack_amount_present(ack5) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("ack5", "ack_record", "\"yes\""),
            pos("ack5", "ack_amount_present", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R4),
        "ack record with an integer-cent amount must NOT fire R4; derived: {clean}"
    );

    // Non-vacuity: neutering ack_amount_present must flip the clean case.
    assert!(
        neutered_fires_family(
            "ack_amount_present",
            vec![
                vec![pos("ack5", "ack_record", "\"yes\"")],
                vec![pos("ack5", "ack_amount_present", "\"yes\"")],
            ],
            REFUSE_R4,
        ),
        "neutered ack_amount_present must make the amount-bearing ack fire R4 (mutation kill)"
    );
}

// ---- Family R5: acknowledgment not joined to a donation-record ------------------

#[test]
fn r5_fires_iff_ack_donation_join_missing() {
    // Fired: ack record with NO ack_joined_to_donation fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("ack6", "ack_record", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R5),
        "ack record unjoined to a donation-record must fire R5; derived: {fired_case}"
    );

    // Clean: ack_joined_to_donation(ack6) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("ack6", "ack_record", "\"yes\""),
            pos("ack6", "ack_joined_to_donation", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R5),
        "donation-joined ack record must NOT fire R5; derived: {clean}"
    );

    // Non-vacuity: neutering ack_joined_to_donation must flip the clean case.
    assert!(
        neutered_fires_family(
            "ack_joined_to_donation",
            vec![
                vec![pos("ack6", "ack_record", "\"yes\"")],
                vec![pos("ack6", "ack_joined_to_donation", "\"yes\"")],
            ],
            REFUSE_R5,
        ),
        "neutered ack_joined_to_donation must make the joined ack fire R5 (mutation kill)"
    );

    // Non-vacuity: neutering ack_record must silence the fired case.
    let silent = derive_with_rules(
        neutered_rules("ack_record"),
        [
            edb_marker_facts(),
            vec![pos("ack6", "ack_record", "\"yes\"")],
        ],
    );
    assert!(
        !fired(&silent, REFUSE_R5),
        "neutered ack_record body atom must silence R5 (no vacuous fire)"
    );
}

// ---- Cross-family independence ------------------------------------------------------

#[test]
fn families_fire_independently() {
    // A fully complete ack (justified complete, dated, amount, donation join):
    // the ONLY verdict in this whole-estate scenario must be none — every
    // family clean at once.
    let all_clean = derive([
        edb_marker_facts(),
        vec![
            pos("ack_ok", "ack_record", "\"yes\""),
            pos("ack_ok", "ack_justified", "\"yes\""),
            pos("ack_ok", "ack_dated", "\"yes\""),
            pos("ack_ok", "ack_amount_present", "\"yes\""),
            pos("ack_ok", "ack_joined_to_donation", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&all_clean, REFUSE_R1)
            && !fired(&all_clean, REFUSE_R2)
            && !fired(&all_clean, REFUSE_R3)
            && !fired(&all_clean, REFUSE_R4)
            && !fired(&all_clean, REFUSE_R5),
        "fully complete ack must not fire any 0xE594 family; derived: {all_clean}"
    );

    // A bare unattested ack fires all four negation families together
    // (R1/R3/R4/R5 share only the ack_record body atom) and NOT R2
    // (attests_incomplete is a positive body atom a bare ack lacks).
    let bare = derive([
        edb_marker_facts(),
        vec![pos("ack_bare", "ack_record", "\"yes\"")],
    ]);
    assert!(
        fired(&bare, REFUSE_R1)
            && fired(&bare, REFUSE_R3)
            && fired(&bare, REFUSE_R4)
            && fired(&bare, REFUSE_R5)
            && !fired(&bare, REFUSE_R2),
        "bare ack must fire the four missing-marker families and NOT the attests_incomplete family; derived: {bare}"
    );

    // A complete-in-shape ack that ATTESTS incomplete fires R2 exactly
    // (all completeness legs present — R1/R3/R4/R5 silent).
    let self_incomplete = derive([
        edb_marker_facts(),
        vec![
            pos("ack_si", "ack_record", "\"yes\""),
            pos("ack_si", "ack_justified", "\"yes\""),
            pos("ack_si", "ack_dated", "\"yes\""),
            pos("ack_si", "ack_amount_present", "\"yes\""),
            pos("ack_si", "ack_joined_to_donation", "\"yes\""),
            pos("ack_si", "attests_incomplete", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&self_incomplete, REFUSE_R2)
            && !fired(&self_incomplete, REFUSE_R1)
            && !fired(&self_incomplete, REFUSE_R3)
            && !fired(&self_incomplete, REFUSE_R4)
            && !fired(&self_incomplete, REFUSE_R5),
        "self-declared incomplete ack with all legs present must fire R2 exactly; derived: {self_incomplete}"
    );
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_irc170f8_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful. The strata check is invoked
    // through the same dispatch as the sibling courts; the marker facts
    // enumerate the EDB-only predicates.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": ack_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only IRC 170(f)(8) family: {resp}"
    );
}
