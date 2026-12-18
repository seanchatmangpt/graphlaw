//! Court: the CACP MC-number registration datalog family (PROPOSED 0xE147),
//! driven through the crate's real Datalog surfaces, mirroring
//! tests/cacp_datalog_court.rs and tests/cacp_cmms_lifecycle_datalog_court.rs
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
//! transcribed 1:1 from the registration law in
//! /Users/sac/sjira/rules/cacp/cacp_mc_number_registration.shacl.ttl
//! (MC-03 / MC-05, lane D3I-T13-2) — there is no on-disk `.dl` fixture for
//! the CACP families (see the transcription note in tests/cacp_datalog_court.rs),
//! so the fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden instead.
//! Documented rewrites (semantics-preserving, forced by the JSON atom form —
//! atoms are strictly 3-ary `[s,p,o]`, see `triple()` in datalog_evidence.rs):
//! - unary predicates `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` ->
//!   `[X, p, Y]` (genesis idiom).
//! - `not exists mc_registered(X)` -> `not mc_registered(X, "yes")` under the
//!   unary encoding: negation-as-failure over the EDB facts only.
//! - the exactly-one cardinality sense (MC-03) collapses to presence under
//!   the 3-ary encoding (the SHACL shape carries the cardinality law; this
//!   family carries the fire/hold law).
//!
//! PROPOSED allocation note: 0xE147 sits adjacent to the 0xE130-0xE13F band
//! documented as unallocated space in rules/graphlaw/refusal_registry.toml
//! [cacp_binding]; every disclosed sibling code 0xE139..0xE146 is taken, so
//! this family proposes 0xE147 — proposed = true, pending operator
//! ratification. The registry row itself is co-tenant owned and NOT edited by
//! this lane.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE147_UNREGISTERED: &str = "refuse_cacp_0xE147_unregistered_carrier";
const REFUSE_0xE147_FOREIGN_TENANT: &str = "refuse_cacp_0xE147_foreign_tenant";
const REFUSE_0xE147_UNGROUNDED: &str = "refuse_cacp_0xE147_ungrounded_registration";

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

/// The MC-number registration program (transcribed from MC-03 / MC-05).
///
/// Family 1 (MC-03, 0xE147): refuse_cacp_0xE147_unregistered_carrier(C)
///   :- carrier_record(C), not mc_registered(C).
///   A carrier record with no registered MC number is the unregistered
///   channel itself: a carrier admitted with no durable FMCSA registration.
///
/// Family 2 (MC-05, 0xE147): refuse_cacp_0xE147_foreign_tenant(R)
///   :- mc_registration(R), not tenant_bound(R).
///   An MC registration not bound to a tenant scope is a cross-tenant
///   registration leak.
///
/// Family 3 (MC-04, 0xE147): refuse_cacp_0xE147_ungrounded_registration(R)
///   :- mc_registration(R), not grounded(R).
///   A registration record with no grounded MC identifier material.
fn mc_rules() -> Vec<Value> {
    vec![
        rule(
            pos("?c", REFUSE_0xE147_UNREGISTERED, "\"fired\""),
            vec![
                pos("?c", "carrier_record", "\"yes\""),
                neg("?c", "mc_registered", "\"yes\""),
            ],
        ),
        rule(
            pos("?r", REFUSE_0xE147_FOREIGN_TENANT, "\"fired\""),
            vec![
                pos("?r", "mc_registration", "\"yes\""),
                neg("?r", "tenant_bound", "\"yes\""),
            ],
        ),
        rule(
            pos("?r", REFUSE_0xE147_UNGROUNDED, "\"fired\""),
            vec![
                pos("?r", "mc_registration", "\"yes\""),
                neg("?r", "grounded", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one body predicate (mutant control: rename so no body atom can
/// match the injected facts). Inverting the rename must flip every fire-iff
/// test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&mc_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

// ---- Stratification ------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_mc_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": mc_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_0xE147_UNREGISTERED,
        REFUSE_0xE147_FOREIGN_TENANT,
        REFUSE_0xE147_UNGROUNDED,
    ] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam ------------------------------------------------------------

/// Evaluate the MC program over `facts`; return the derived facts response.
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
    derive_with_rules(mc_rules(), facts)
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
    !fired(&resp, REFUSE_0xE147_UNREGISTERED)
        && !fired(&resp, REFUSE_0xE147_FOREIGN_TENANT)
        && !fired(&resp, REFUSE_0xE147_UNGROUNDED)
}

// ---- Family 1: MC-03 unregistered carrier --------------------------------------

#[test]
fn e147_unregistered_carrier_fires_iff_no_registration() {
    // Fired case: a carrier record with no mc_registered fact.
    let fired_case = derive(vec![vec![pos("car1", "carrier_record", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE147_UNREGISTERED),
        "unregistered carrier must fire 0xE147; derived: {fired_case}"
    );

    // Clean case: the registration present -> no fire.
    let clean = derive(vec![vec![
        pos("car1", "carrier_record", "\"yes\""),
        pos("car1", "mc_registered", "\"yes\""),
    ]]);
    assert!(
        !fired(&clean, REFUSE_0xE147_UNREGISTERED),
        "registered carrier must NOT fire 0xE147"
    );

    // Mutant control: neutered carrier_record must not fire under the same
    // fired-case facts.
    assert!(
        neutered_silent(
            "carrier_record",
            vec![vec![pos("car1", "carrier_record", "\"yes\"")]]
        ),
        "neutered carrier_record must silence 0xE147 (family 1)"
    );
    // Second mutant: neutered mc_registered must re-fire on the CLEAN case
    // (negation-as-failure is carried by the predicate, not vacuously true).
    assert!(
        fired(
            &derive_with_rules(
                neutered_rules("mc_registered"),
                vec![vec![
                    pos("car1", "carrier_record", "\"yes\""),
                    pos("car1", "mc_registered", "\"yes\""),
                ]]
            ),
            REFUSE_0xE147_UNREGISTERED
        ),
        "neutered mc_registered on the clean case must RE-FIRE 0xE147 (flip control)"
    );
}

// ---- Family 2: MC-05 foreign-tenant registration --------------------------------

#[test]
fn e147_foreign_tenant_fires_iff_not_tenant_bound() {
    // Fired case: a registration with no tenant binding.
    let fired_case = derive(vec![vec![pos("reg1", "mc_registration", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE147_FOREIGN_TENANT),
        "unbound registration must fire 0xE147; derived: {fired_case}"
    );

    // Clean case: tenant binding present -> no fire.
    let clean = derive(vec![vec![
        pos("reg1", "mc_registration", "\"yes\""),
        pos("reg1", "tenant_bound", "\"yes\""),
    ]]);
    assert!(
        !fired(&clean, REFUSE_0xE147_FOREIGN_TENANT),
        "tenant-bound registration must NOT fire 0xE147"
    );

    // Mutant control.
    assert!(
        neutered_silent(
            "mc_registration",
            vec![vec![pos("reg1", "mc_registration", "\"yes\"")]]
        ),
        "neutered mc_registration must silence 0xE147 (family 2)"
    );
}

// ---- Family 3: MC-04 ungrounded registration -------------------------------------

#[test]
fn e147_ungrounded_registration_fires_iff_no_grounding() {
    // Fired case: a registration with no grounded identifier material.
    let fired_case = derive(vec![vec![pos("reg1", "mc_registration", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE147_UNGROUNDED),
        "ungrounded registration must fire 0xE147; derived: {fired_case}"
    );

    // Clean case: grounded identifier material present -> no fire.
    let clean = derive(vec![vec![
        pos("reg1", "mc_registration", "\"yes\""),
        pos("reg1", "grounded", "\"yes\""),
    ]]);
    assert!(
        !fired(&clean, REFUSE_0xE147_UNGROUNDED),
        "grounded registration must NOT fire 0xE147"
    );

    // Mutant control: neutering mc_registration silences family 3; neutering
    // the negated predicate `grounded` on the clean case RE-FIRES family 3
    // (flip control).
    assert!(
        !fired(
            &derive_with_rules(
                neutered_rules("mc_registration"),
                vec![vec![pos("reg1", "mc_registration", "\"yes\"")]]
            ),
            REFUSE_0xE147_UNGROUNDED
        ),
        "neutered mc_registration must silence 0xE147 (family 3)"
    );
    assert!(
        fired(
            &derive_with_rules(
                neutered_rules("grounded"),
                vec![vec![
                    pos("reg1", "mc_registration", "\"yes\""),
                    pos("reg1", "grounded", "\"yes\""),
                ]]
            ),
            REFUSE_0xE147_UNGROUNDED
        ),
        "neutered grounded on the clean case must RE-FIRE 0xE147 (flip control)"
    );
}

// ---- Cross-family independence ----------------------------------------------------

#[test]
fn families_fire_independently() {
    // A tenant-bound + grounded registration: families 2 and 3 stay silent.
    let resp = derive(vec![vec![
        pos("reg1", "mc_registration", "\"yes\""),
        pos("reg1", "tenant_bound", "\"yes\""),
        pos("reg1", "grounded", "\"yes\""),
    ]]);
    assert!(
        !fired(&resp, REFUSE_0xE147_FOREIGN_TENANT),
        "family 2 must stay silent on the tenant-bound case"
    );
    assert!(
        !fired(&resp, REFUSE_0xE147_UNGROUNDED),
        "family 3 must stay silent on the grounded case"
    );
    assert!(
        !fired(&resp, REFUSE_0xE147_UNREGISTERED),
        "family 1 must stay silent when no carrier record is present"
    );

    // An unregistered carrier alongside a clean registration: only family 1
    // fires.
    let resp2 = derive(vec![vec![
        pos("reg1", "mc_registration", "\"yes\""),
        pos("reg1", "tenant_bound", "\"yes\""),
        pos("reg1", "grounded", "\"yes\""),
        pos("car1", "carrier_record", "\"yes\""),
    ]]);
    assert!(
        fired(&resp2, REFUSE_0xE147_UNREGISTERED),
        "family 1 must fire on the unregistered carrier"
    );
    assert!(
        !fired(&resp2, REFUSE_0xE147_FOREIGN_TENANT),
        "family 2 must stay silent alongside family 1's fire"
    );
}
