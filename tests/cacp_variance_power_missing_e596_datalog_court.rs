//! Court: CACP VERTICAL-2 NON-CUSTODIAL GATE — band "0xE596 variance power
//! missing", aspect "datalog-rule" (lane D4I-RAIL6-2, DoD -4), mirroring the
//! sibling 0xE591 non-501(c)(3) court idiom (tests/
//! cacp_non_501c3_recipient_e591_datalog_court.rs <- tests/
//! cacp_integer_cent_conservation_e593_datalog_court.rs <- tests/
//! cacp_datalog_court.rs) under the same cacp admission idiom.
//!
//! The 0xE596 sense is ALREADY RATIFIED: 0xE596 VARIANCE_POWER_MISSING,
//! owner = sjira, status = "active", spec = P28-SIL v3.0 (~/sjira/rules/
//! graphlaw/refusal_registry.toml, P28-SIL v3.0 Sovereign Stewardship CPA
//! Verifier Refusals band 0xE591-0xE597). No PROPOSED allocation, no registry
//! edit, no renumbering — the registry row is the sense source and is read,
//! not written, by this lane. Red-witness referent: ~/sjira/courts/
//! 126_stewardship_cpa_verifier_court mutates a base bundle's
//! `variance_power_clause = false` and expects refusal
//! "0xE596_VARIANCE_POWER_MISSING" — the same sense this court carries at
//! the datalog-rule aspect.
//!
//! Family (the Vertical-2 non-custodial gate, datalog-rule aspect):
//!
//!   R1 (0xE596): refuse_cacp_0xE596_stewardship_gift_variance_missing(G) :-
//!     stewardship_gift(G), not variance_power_clause(G, "yes").
//!   R2 (0xE596): refuse_cacp_0xE596_variance_claim_unauthorized(G) :-
//!     variance_claim(G), not delegated_variance_authority(G, "yes").
//!
//! Semantics: under the Vertical-2 non-custodial gate, a stewardship gift
//! may only move when the instrument itself carries a variance-power clause
//! (R1: negation-as-failure over the EDB-only variance_power_clause marker —
//! a gift whose clause fact is absent is 0xE596). At the claim layer, any
//! variance claim must trace to a delegated variance authority fact (R2) —
//! the closure law so the authority set cannot be quietly gapped. Both
//! families stratify above stratum 0 (negation over EDB-only predicates).
//! Firing any refuse head is the 0xE596 refusal.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the variance-power family — no 0xE596 fixture exists under
//! /Users/sac/sjira/rules (checked 2026-12-14); the rule text above and the
//! court-126 red-witness mutation are the transcription sources, and the
//! fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden. Documented rewrites (same house rules as the sibling courts,
//! forced by the strictly 3-ary `[s, p, o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates
//!   (`variance_power_clause`, `delegated_variance_authority` have no
//!   defining clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: this court is the lane-unique 0xE596
//! variance-power family; the 0xE591/0xE592/0xE593/0xE594 siblings are
//! disjoint lanes' files and are not touched here.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE596_stewardship_gift_variance_missing";
const REFUSE_R2: &str = "refuse_cacp_0xE596_variance_claim_unauthorized";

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

/// The variance-power program (dispatch text, family order). Every negated
/// atom targets an EDB-only predicate (`variance_power_clause`,
/// `delegated_variance_authority` — no defining clauses), so stratification
/// is lawful.
fn variance_power_rules() -> Vec<Value> {
    vec![
        // R1 (0xE596): refuse_cacp_0xE596_stewardship_gift_variance_missing(G) :-
        //   stewardship_gift(G), not variance_power_clause(G, "yes").
        rule(
            pos("?g", REFUSE_R1, "\"fired\""),
            vec![
                pos("?g", "stewardship_gift", "\"yes\""),
                neg("?g", "variance_power_clause", "\"yes\""),
            ],
        ),
        // R2 (0xE596): refuse_cacp_0xE596_variance_claim_unauthorized(G) :-
        //   variance_claim(G), not delegated_variance_authority(G, "yes").
        rule(
            pos("?g", REFUSE_R2, "\"fired\""),
            vec![
                pos("?g", "variance_claim", "\"yes\""),
                neg("?g", "delegated_variance_authority", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control) — same
/// string-replace technique as the sibling courts.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&variance_power_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling 0xE591 court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("variance_power_clause", "is", "edb-only"),
        pos("delegated_variance_authority", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_variance_power_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": variance_power_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_R1, REFUSE_R2] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam ------------------------------------------------------------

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
    derive_with_rules(variance_power_rules(), facts)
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
    !fired(&resp, REFUSE_R1) && !fired(&resp, REFUSE_R2)
}

// ---- Family R1: 0xE596 stewardship-gift variance-power gate ----------------------

/// Facts for the FIRED case: stewardship gift g1 which carries NO
/// variance_power_clause EDB fact (the court-126 red-witness mutation
/// `variance_power_clause = false` at the datalog-rule aspect).
fn fired_gift_facts() -> Vec<Value> {
    vec![pos("g1", "stewardship_gift", "\"yes\"")]
}

#[test]
fn r1_fires_iff_a_stewardship_gift_lacks_the_variance_power_clause() {
    // Fired case: g1 with no clause fact -> NAF fires.
    let fired_case = derive([edb_marker_facts(), fired_gift_facts()]);
    assert!(
        fired(&fired_case, REFUSE_R1),
        "a stewardship gift with no variance_power_clause fact must fire R1; derived: {}",
        fired_case
    );

    // Clean: the instrument carries the clause fact -> R1 must NOT fire
    // (the gate is per-gift, not a universal stewardship ban).
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("g1", "stewardship_gift", "\"yes\""),
            pos("g1", "variance_power_clause", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R1),
        "a gift carrying a variance power clause must NOT fire R1"
    );

    // JOIN leg: the clause binds PER GIFT — g2's clause does not launder g1
    // (no shared-variable join across gifts).
    let other_gift = derive([
        edb_marker_facts(),
        vec![
            pos("g1", "stewardship_gift", "\"yes\""),
            pos("g2", "variance_power_clause", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&other_gift, REFUSE_R1),
        "g1 with only g2's clause present must still fire R1"
    );

    // Non-gift payloads never fire (the enum gate is the join's first leg,
    // not a universal ban).
    let non_gift = derive([
        edb_marker_facts(),
        vec![
            pos("g9", "variance_power_clause", "\"yes\""),
            pos("g9", "donor_pledge", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&non_gift, REFUSE_R1) && !fired(&non_gift, REFUSE_R2),
        "non-stewardship-gift payloads must NOT fire R1 or R2"
    );

    // Mutant control: neutered `stewardship_gift` must silence R1 even with
    // the refusing facts present (the negation is NOT vacuous).
    assert!(
        neutered_silent(
            "stewardship_gift",
            vec![edb_marker_facts(), fired_gift_facts()]
        ),
        "neutered stewardship_gift predicate must silence R1"
    );
}

// ---- Family R2: 0xE596 variance-claim closure -------------------------------------

#[test]
fn r2_fires_iff_a_variance_claim_has_no_delegated_authority() {
    // Fired: a variance claim with no delegated_variance_authority fact
    // anywhere -> NAF over the EDB-only enumeration fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("g1", "variance_claim", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R2),
        "a variance claim with no delegated authority fact must fire R2; derived: {}",
        fired_case
    );

    // Clean: the claim carries its delegation -> R2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("g1", "variance_claim", "\"yes\""),
            pos("g1", "delegated_variance_authority", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R2),
        "a variance claim backed by delegated authority must NOT fire R2"
    );

    // Per-claim closure: g2's delegation does not cover g1.
    let other_claim = derive([
        edb_marker_facts(),
        vec![
            pos("g1", "variance_claim", "\"yes\""),
            pos("g2", "delegated_variance_authority", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&other_claim, REFUSE_R2),
        "another gift's delegation must NOT satisfy g1's closure"
    );

    // Mutant control: neutered `variance_claim` must silence R2 on the same
    // facts (R2's fire is carried by the body join, not vacuous negation).
    assert!(
        neutered_silent(
            "variance_claim",
            vec![
                edb_marker_facts(),
                vec![pos("g1", "variance_claim", "\"yes\"")]
            ]
        ),
        "neutered variance_claim must silence R2"
    );
}
