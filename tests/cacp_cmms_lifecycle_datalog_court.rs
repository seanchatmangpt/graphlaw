//! Court: the CACP CMMS lifecycle-states datalog family (PROPOSED 0xE13D,
//! CLF), driven through the crate's real Datalog surfaces, mirroring
//! tests/cacp_datalog_court.rs and tests/cacp_unlogged_verbal_approval_datalog_court.rs
//! (sibling Vertical-1 gate families).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` routes to `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs, `pub(in crate::abi)`), the
//!   negation-capable evaluator. `"datalog_strata"` routes to
//!   `op_datalog_strata` (same module) for the stratification check.
//!
//! Transcription source (typed note, fail-honest): the rule text is
//! transcribed 1:1 from the penalty law in the LANDED shape
//! /Users/sac/sjira/rules/cacp/cacp_cmms_lifecycle.shacl.ttl
//! (CLF-03 / CLF-06, co-tenant lane D3I-T11-3 — the shape+fixture family
//! landed on disk mid-flight over this lane's in-flight 0xE13F draft; this
//! court targets the landed 0xE13D law, not the superseded draft).
//! There is no on-disk `.dl` fixture for the CACP families (see the
//! transcription note in tests/cacp_datalog_court.rs), so the fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden instead.
//! Documented rewrites (semantics-preserving, forced by the JSON atom form —
//! atoms are strictly 3-ary `[s,p,o]`, see `triple()` in datalog_evidence.rs):
//! - unary predicates `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` ->
//!   `[X, p, Y]` (genesis idiom).
//! - `not exists rec_link(T, R)` -> `not rec_link(T, "yes")` under the
//!   unary encoding: negation-as-failure over the EDB facts only.
//! - the count constraint "exactly one" collapses to existence under the
//!   3-ary encoding (the SHACL shape carries the cardinality law; this
//!   family carries the fire/hold law).
//!
//! PROPOSED allocation note: 0xE13D sits in the 0xE130-0xE13F band documented
//! as unallocated space in rules/graphlaw/refusal_registry.toml
//! [cacp_binding]; proposed = true, pending operator ratification. The
//! registry row itself is co-tenant owned and NOT edited by this lane.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE13D_UNRECORDED: &str = "refuse_cacp_0xE13D_unrecorded_transition";
const REFUSE_0xE13D_CONSERVATION: &str = "refuse_cacp_0xE13D_conservation_break";

// ---- ABI JSON rule/fact vocabulary (sibling court idiom) ----------------------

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

/// The CMMS-CLF program (transcribed from the landed CLF-03 / CLF-06 law).
///
/// Family 1 (CLF-03, 0xE13D): refuse_cacp_0xE13D_unrecorded_transition(T)
///   :- state_transition(T), not rec_link(T).
///   A state-transition with no dcterms:references link to a
///   transition-record is the unrecorded lifecycle mutation itself.
///
/// Family 2 (CLF-06, 0xE13D): refuse_cacp_0xE13D_conservation_break(M)
///   :- chain_member(M), not pre_state_leg(M).
///   A conserved chain member missing its pre-state leg
///   (prov:hadPrimarySource) breaks conservation of the lifecycle state
///   across the gate boundary.
fn cmms_rules() -> Vec<Value> {
    vec![
        rule(
            pos("?t", REFUSE_0xE13D_UNRECORDED, "\"fired\""),
            vec![
                pos("?t", "state_transition", "\"yes\""),
                neg("?t", "rec_link", "\"yes\""),
            ],
        ),
        rule(
            pos("?m", REFUSE_0xE13D_CONSERVATION, "\"fired\""),
            vec![
                pos("?m", "chain_member", "\"yes\""),
                neg("?m", "pre_state_leg", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one body predicate (mutant control: rename so no body atom can
/// match the injected facts). Inverting the rename must flip every fire-iff
/// test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&cmms_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

// ---- Stratification ------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_cmms_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": cmms_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE13D_UNRECORDED, REFUSE_0xE13D_CONSERVATION] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam ------------------------------------------------------------

/// Evaluate the CMMS program over `facts`; return the derived facts response.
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
    derive_with_rules(cmms_rules(), facts)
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
    !fired(&resp, REFUSE_0xE13D_UNRECORDED) && !fired(&resp, REFUSE_0xE13D_CONSERVATION)
}

// ---- Family 1: CLF-03 unrecorded lifecycle transition -----------------------------

#[test]
fn e13d_unrecorded_transition_fires_iff_no_record_link() {
    // Fired case: a state-transition with no rec_link fact.
    let fired_case = derive(vec![vec![pos("tr1", "state_transition", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE13D_UNRECORDED),
        "unrecorded state-transition must fire 0xE13D; derived: {fired_case}"
    );

    // Clean case: the recording link present -> no fire.
    let clean = derive(vec![vec![
        pos("tr1", "state_transition", "\"yes\""),
        pos("tr1", "rec_link", "\"yes\""),
    ]]);
    assert!(
        !fired(&clean, REFUSE_0xE13D_UNRECORDED),
        "recorded state-transition must NOT fire 0xE13D"
    );

    // Mutant control: neutered state_transition must not fire under the same
    // fired-case facts.
    assert!(
        neutered_silent(
            "state_transition",
            vec![vec![pos("tr1", "state_transition", "\"yes\"")]]
        ),
        "neutered state_transition must silence 0xE13D (family 1)"
    );
    // Second mutant: neutered rec_link must re-fire on the CLEAN case
    // (negation-as-failure is carried by the predicate, not vacuously true).
    assert!(
        fired(
            &derive_with_rules(
                neutered_rules("rec_link"),
                vec![vec![
                    pos("tr1", "state_transition", "\"yes\""),
                    pos("tr1", "rec_link", "\"yes\""),
                ]]
            ),
            REFUSE_0xE13D_UNRECORDED
        ),
        "neutered rec_link on the clean case must RE-FIRE 0xE13D (flip control)"
    );
}

// ---- Family 2: CLF-06 conservation break -------------------------------------------

#[test]
fn e13d_conservation_break_fires_iff_pre_state_leg_missing() {
    // Fired case: a chain member with no pre-state leg.
    let fired_case = derive(vec![vec![pos("m1", "chain_member", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE13D_CONSERVATION),
        "chain member missing the pre-state leg must fire 0xE13D; derived: {fired_case}"
    );

    // Clean case: both legs present -> no fire.
    let clean = derive(vec![vec![
        pos("m1", "chain_member", "\"yes\""),
        pos("m1", "pre_state_leg", "\"yes\""),
    ]]);
    assert!(
        !fired(&clean, REFUSE_0xE13D_CONSERVATION),
        "conserved chain member must NOT fire 0xE13D"
    );

    // Mutant control.
    assert!(
        neutered_silent(
            "chain_member",
            vec![vec![pos("m1", "chain_member", "\"yes\"")]]
        ),
        "neutered chain_member must silence 0xE13D (family 2)"
    );
}

// ---- Cross-family independence ----------------------------------------------------

#[test]
fn families_fire_independently() {
    // A recorded transition + a broken chain member: only family 2 fires.
    let resp = derive(vec![vec![
        pos("tr1", "state_transition", "\"yes\""),
        pos("tr1", "rec_link", "\"yes\""),
        pos("m1", "chain_member", "\"yes\""),
    ]]);
    assert!(
        !fired(&resp, REFUSE_0xE13D_UNRECORDED),
        "family 1 must stay silent on the recorded case"
    );
    assert!(
        fired(&resp, REFUSE_0xE13D_CONSERVATION),
        "family 2 must fire on the broken chain member"
    );
}
