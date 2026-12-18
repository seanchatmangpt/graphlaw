//! Court: CACP non-501(c)(3)-recipient datalog family — the Vertical-2
//! non-custodial gate, datalog-rule aspect (lane D4I-RAIL1-2, DoD -4),
//! sibling to the double-broker family
//! (tests/cacp_double_broker_detection_datalog_court.rs, 0xE14A) under the
//! same cacp admission idiom.
//!
//! Family code 0xE591 NON_501C3_RECIPIENT — a RATIFIED registry row
//! (~/sjira/rules/graphlaw/refusal_registry.toml lines 583-588: owner sjira,
//! status "active", spec "P28-SIL v3.0", band 0xE591-0xE597 Sovereign
//! Stewardship CPA Verifier Refusals; ruling "operator ruling D-i ratified
//! 2026-12-13"). Unlike the sibling's PROPOSED 0xE14A, this band is active —
//! no PROPOSED disclosure is required and none is made. This lane authored
//! NEW files only; the registry (co-tenant owned) was NOT edited.
//!
//! Family text (dispatch naming):
//!
//!   Family R1 (0xE591): refuse_cacp_0xE591_non_501c3_recipient(D) :-
//!     disbursement(D), recipient(D, R),
//!     not recognized_501c3(R, "yes").
//!   Family R2 (0xE591): refuse_cacp_0xE591_unrecognized_recipient(R) :-
//!     recipient_claim(R),
//!     not irs_determination(R, "yes").
//!
//! Vertical-2 non-custodial semantics: the stewardship program NEVER holds
//! funds — every disbursement must bind to a recipient whose 501(c)(3)
//! recognition is an EDB fact (asserted, not derived). R1 carries the gate:
//! a disbursement whose recipient lacks the EDB recognition fact fires the
//! refusal. R2 carries the closure law at the recipient-claim layer: a
//! recipient claim with no IRS determination fact behind it fires, so the
//! recognition set cannot be quietly gapped. Both families stratify above
//! stratum 0 (negation over EDB-only predicates).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription referents (fail-honest): the rule text above is the
//! transcription source; this lane authored no fixture .ttl in /Users/sac/
//! sjira (owned surface is graphlaw tests/ only). The fire-iff + clean +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the sibling courts, forced by
//! the strictly 3-ary `[s,p,o]` atom form):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates
//!   (`recognized_501c3`, `irs_determination`, `recipient_of` have no
//!   defining clauses) — the genesis/cacp stratification idiom.
//! - recipient-set membership is tested by NAF over the EDB recognition
//!   enumeration, not by a derived predicate.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE591_DISBURSEMENT: &str = "refuse_cacp_0xE591_non_501c3_recipient";
const REFUSE_0xE591_RECIPIENT: &str = "refuse_cacp_0xE591_unrecognized_recipient";

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The non-501(c)(3)-recipient program (dispatch text, family order).
/// Negated atoms target EDB-only predicates, so stratification is lawful.
fn non_501c3_rules() -> Vec<Value> {
    vec![
        // Family R1 (0xE591): refuse_cacp_0xE591_non_501c3_recipient(D) :-
        //   disbursement(D), recipient(D, R),
        //   not recognized_501c3(R, "yes").
        rule(
            pos("?d", REFUSE_0xE591_DISBURSEMENT, "\"fired\""),
            vec![
                pos("?d", "disbursement", "\"yes\""),
                pos("?d", "recipient", "?r"),
                neg("?r", "recognized_501c3", "\"yes\""),
            ],
        ),
        // Family R2 (0xE591): refuse_cacp_0xE591_unrecognized_recipient(R) :-
        //   recipient_claim(R), not irs_determination(R, "yes").
        rule(
            pos("?r", REFUSE_0xE591_RECIPIENT, "\"fired\""),
            vec![
                pos("?r", "recipient_claim", "\"yes\""),
                neg("?r", "irs_determination", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&non_501c3_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling double-broker court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("recognized_501c3", "is", "edb-only"),
        pos("irs_determination", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_non_501c3_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": non_501c3_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE591_DISBURSEMENT, REFUSE_0xE591_RECIPIENT] {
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
    derive_with_rules(non_501c3_rules(), facts)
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
    !fired(&resp, REFUSE_0xE591_DISBURSEMENT) && !fired(&resp, REFUSE_0xE591_RECIPIENT)
}

// ---- Family R1: 0xE591 disbursement gate -----------------------------------------

/// Facts for the FIRED case: disbursement d1 to recipient org:x which carries
/// NO recognized_501c3 EDB fact.
fn fired_disbursement_facts() -> Vec<Value> {
    vec![
        pos("d1", "disbursement", "\"yes\""),
        pos("d1", "recipient", "\"org:x\""),
    ]
}

#[test]
fn r1_fires_iff_a_disbursement_binds_an_unrecognized_recipient() {
    // Fired case: d1 -> org:x, no recognition fact -> NAF fires.
    let fired_case = derive([edb_marker_facts(), fired_disbursement_facts()]);
    assert!(
        fired(&fired_case, REFUSE_0xE591_DISBURSEMENT),
        "a disbursement to a recipient with no recognized_501c3 fact must fire R1; derived: {}",
        fired_case
    );

    // Clean: the recipient carries the EDB recognition fact -> R1 must NOT
    // fire (the gate is per-recipient, not a universal disbursement ban).
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "disbursement", "\"yes\""),
            pos("d1", "recipient", "\"org:x\""),
            pos("\"org:x\"", "recognized_501c3", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE591_DISBURSEMENT),
        "a disbursement to a recognized 501(c)(3) recipient must NOT fire R1"
    );

    // JOIN leg: recognition is bound PER RECIPIENT — a recognized org:y does
    // not launder an unrecognized org:x (no shared-variable join across
    // recipients).
    let wrong_recipient = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "disbursement", "\"yes\""),
            pos("d1", "recipient", "\"org:x\""),
            pos("\"org:y\"", "recognized_501c3", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&wrong_recipient, REFUSE_0xE591_DISBURSEMENT),
        "d1 -> org:x with only org:y recognized must still fire R1"
    );

    // Non-disbursement payloads never fire (the enum gate is the join's
    // first leg, not a universal ban).
    let non_disbursement = derive([
        edb_marker_facts(),
        vec![
            pos("\"org:x\"", "recognized_501c3", "\"yes\""),
            pos("g1", "grant_intent", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&non_disbursement, REFUSE_0xE591_DISBURSEMENT)
            && !fired(&non_disbursement, REFUSE_0xE591_RECIPIENT),
        "non-disbursement payloads must NOT fire R1 or R2"
    );

    // Mutant control: neutered `recipient` must silence R1 even with the
    // refusing facts present (the negation is NOT vacuous).
    assert!(
        neutered_silent(
            "recipient",
            vec![edb_marker_facts(), fired_disbursement_facts()]
        ),
        "neutered recipient predicate must silence R1"
    );
}

// ---- Family R2: 0xE591 recipient-claim closure ------------------------------------

#[test]
fn r2_fires_iff_a_recipient_claim_has_no_irs_determination() {
    // Fired: a recipient claim with no irs_determination fact anywhere ->
    // NAF over the EDB-only enumeration fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("\"org:z\"", "recipient_claim", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE591_RECIPIENT),
        "a recipient claim with no IRS determination fact must fire R2; derived: {}",
        fired_case
    );

    // Clean: the claim carries its IRS determination -> R2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("\"org:z\"", "recipient_claim", "\"yes\""),
            pos("\"org:z\"", "irs_determination", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE591_RECIPIENT),
        "a recipient claim backed by an IRS determination must NOT fire R2"
    );

    // Per-claim closure: org:w's determination does not cover org:z.
    let other_claim = derive([
        edb_marker_facts(),
        vec![
            pos("\"org:z\"", "recipient_claim", "\"yes\""),
            pos("\"org:w\"", "irs_determination", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&other_claim, REFUSE_0xE591_RECIPIENT),
        "another recipient's IRS determination must NOT satisfy org:z's closure"
    );

    // Mutant control: neutered `irs_determination` makes the negation
    // vacuously true everywhere — so neutering must be expressed at the
    // OTHER body predicate to prove R2's fire is carried by the join. Here:
    // neutered `recipient_claim` must silence R2 on the same facts.
    assert!(
        neutered_silent(
            "recipient_claim",
            vec![
                edb_marker_facts(),
                vec![pos("\"org:z\"", "recipient_claim", "\"yes\"")]
            ]
        ),
        "neutered recipient_claim must silence R2"
    );
}
