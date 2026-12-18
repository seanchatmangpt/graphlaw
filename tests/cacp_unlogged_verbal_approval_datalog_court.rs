//! Court: the CACP unlogged-verbal-approval penalty datalog family
//! (PROPOSED 0xE13C), driven through the crate's real Datalog surfaces,
//! mirroring tests/cacp_datalog_court.rs and tests/cacp_coi_datalog_court.rs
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
//! transcribed 1:1 from the penalty law in
//! /Users/sac/sjira/rules/cacp/cacp_unlogged_verbal_approval.shacl.ttl
//! (UVA-03 / UVA-05, lane D3I-T8-1) — there is no on-disk `.dl` fixture for
//! the CACP families (see the transcription note in tests/cacp_datalog_court.rs),
//! so the fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden instead.
//! Documented rewrites (semantics-preserving, forced by the JSON atom form —
//! atoms are strictly 3-ary `[s,p,o]`, see `triple()` in datalog_evidence.rs):
//! - unary predicates `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` ->
//!   `[X, p, Y]` (genesis idiom).
//! - `not exists log_link(X, L)` -> `not log_link(X, "yes")` under the
//!   unary encoding: negation-as-failure over the EDB facts only.
//! - the count constraint "exactly one" collapses to existence under the
//!   3-ary encoding (the SHACL shape carries the cardinality law; this
//!   family carries the fire/hold law).
//!
//! PROPOSED allocation note: 0xE13C sits in the 0xE130-0xE13F band documented
//! as unallocated space in rules/graphlaw/refusal_registry.toml
//! [cacp_binding]; proposed = true, pending operator ratification. The
//! registry row itself is co-tenant owned and NOT edited by this lane.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE13C_UNLOGGED: &str = "refuse_cacp_0xE13C_unlogged_verbal_approval";
const REFUSE_0xE13C_UNGROUNDED: &str = "refuse_cacp_0xE13C_ungrounded_penalty";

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

/// The UVA program (transcribed from UVA-03 / UVA-05).
///
/// Family 1 (UVA-03, 0xE13C): refuse_cacp_0xE13C_unlogged_verbal_approval(VA)
///   :- verbal_approval(VA), not log_link(VA).
///   A verbal-approval with no log link is the unlogged channel itself.
///
/// Family 2 (UVA-05, 0xE13C): refuse_cacp_0xE13C_ungrounded_penalty(P)
///   :- penalty_record(P), not grounded(P).
///   A penalty not derived from the specific verbal-approval it penalizes.
fn uva_rules() -> Vec<Value> {
    vec![
        rule(
            pos("?va", REFUSE_0xE13C_UNLOGGED, "\"fired\""),
            vec![
                pos("?va", "verbal_approval", "\"yes\""),
                neg("?va", "log_link", "\"yes\""),
            ],
        ),
        rule(
            pos("?p", REFUSE_0xE13C_UNGROUNDED, "\"fired\""),
            vec![
                pos("?p", "penalty_record", "\"yes\""),
                neg("?p", "grounded", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one body predicate (mutant control: rename so no body atom can
/// match the injected facts). Inverting the rename must flip every fire-iff
/// test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&uva_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

// ---- Stratification ------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_uva_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": uva_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE13C_UNLOGGED, REFUSE_0xE13C_UNGROUNDED] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam ------------------------------------------------------------

/// Evaluate the UVA program over `facts`; return the derived facts response.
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
    derive_with_rules(uva_rules(), facts)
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
    !fired(&resp, REFUSE_0xE13C_UNLOGGED) && !fired(&resp, REFUSE_0xE13C_UNGROUNDED)
}

// ---- Family 1: UVA-03 unlogged verbal approval ----------------------------------

#[test]
fn e13c_unlogged_fires_iff_no_log_link() {
    // Fired case: a verbal-approval with no log_link fact.
    let fired_case = derive([vec![pos("va1", "verbal_approval", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE13C_UNLOGGED),
        "unlogged verbal-approval must fire 0xE13C; derived: {fired_case}"
    );

    // Clean case: the log link present -> no fire.
    let clean = derive([vec![
        pos("va1", "verbal_approval", "\"yes\""),
        pos("va1", "log_link", "\"yes\""),
    ]]);
    assert!(
        !fired(&clean, REFUSE_0xE13C_UNLOGGED),
        "logged verbal-approval must NOT fire 0xE13C"
    );

    // Mutant control: neutered verbal_approval must not fire under the same
    // fired-case facts.
    assert!(
        neutered_silent(
            "verbal_approval",
            vec![vec![pos("va1", "verbal_approval", "\"yes\"")]]
        ),
        "neutered verbal_approval must silence 0xE13C (family 1)"
    );
    // Second mutant: neutered log_link must re-fire on the CLEAN case
    // (negation-as-failure is carried by the predicate, not vacuously true).
    assert!(
        fired(
            &derive_with_rules(
                neutered_rules("log_link"),
                [vec![
                    pos("va1", "verbal_approval", "\"yes\""),
                    pos("va1", "log_link", "\"yes\""),
                ]]
            ),
            REFUSE_0xE13C_UNLOGGED
        ),
        "neutered log_link on the clean case must RE-FIRE 0xE13C (flip control)"
    );
}

// ---- Family 2: UVA-05 ungrounded penalty -----------------------------------------

#[test]
fn e13c_ungrounded_penalty_fires_iff_not_derived() {
    // Fired case: a penalty-record with no grounding.
    let fired_case = derive([vec![pos("pen1", "penalty_record", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE13C_UNGROUNDED),
        "ungrounded penalty must fire 0xE13C; derived: {fired_case}"
    );

    // Clean case: grounded penalty -> no fire.
    let clean = derive([vec![
        pos("pen1", "penalty_record", "\"yes\""),
        pos("pen1", "grounded", "\"yes\""),
    ]]);
    assert!(
        !fired(&clean, REFUSE_0xE13C_UNGROUNDED),
        "grounded penalty must NOT fire 0xE13C"
    );

    // Mutant control.
    assert!(
        neutered_silent(
            "penalty_record",
            vec![vec![pos("pen1", "penalty_record", "\"yes\"")]]
        ),
        "neutered penalty_record must silence 0xE13C (family 2)"
    );
}

// ---- Cross-family independence ----------------------------------------------------

#[test]
fn families_fire_independently() {
    // A logged verbal-approval + an ungrounded penalty: only family 2 fires.
    let resp = derive([vec![
        pos("va1", "verbal_approval", "\"yes\""),
        pos("va1", "log_link", "\"yes\""),
        pos("pen1", "penalty_record", "\"yes\""),
    ]]);
    assert!(
        !fired(&resp, REFUSE_0xE13C_UNLOGGED),
        "family 1 must stay silent on the logged case"
    );
    assert!(
        fired(&resp, REFUSE_0xE13C_UNGROUNDED),
        "family 2 must fire on the ungrounded penalty"
    );
}
