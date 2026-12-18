//! Court: the CACP aggregator-tenant datalog family (PROPOSED 0xE141),
//! driven through the crate's real Datalog surfaces, mirroring
//! tests/cacp_datalog_court.rs and tests/cacp_mc_number_registration_datalog_court.rs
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
//! transcribed 1:1 from the aggregator-tenant datalog law in
//! /Users/sac/sjira/rules/cacp/cacp_aggregator_tenant_datalog.shacl.ttl
//! (AT-02 / AT-03 / AT-04, lane D3I-T9-2) — there is no on-disk `.dl`
//! fixture for the CACP families (see the transcription note in
//! tests/cacp_datalog_court.rs), so the fire-iff + neutered-predicate
//! mutant controls carry the non-vacuity burden instead.
//! Documented rewrites (semantics-preserving, forced by the JSON atom form —
//! atoms are strictly 3-ary `[s,p,o]`, see `triple()` in datalog_evidence.rs):
//! - unary predicates `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` ->
//!   `[X, p, Y]` (genesis idiom).
//! - `not exists grounded(X)` -> `not grounded(X, "yes")` under the unary
//!   encoding: negation-as-failure over the EDB facts only.
//! - the exactly-one cardinality sense (AT-03) collapses to presence under
//!   the 3-ary encoding (the SHACL shape carries the cardinality law; this
//!   family carries the fire/hold law).
//! - the tenant-conflict sense (red-witness R4) is carried as the joint
//!   presence of a home-tenant binding and a foreign binding:
//!   refuse :- aggregator_record(R), tenant_bound(R), foreign_bound(R)
//!   (datalog cannot express inequality across two variables here without
//!   negation; the joint-presence form is the faithful fire/hold law).
//!
//! PROPOSED allocation note: 0xE141 sits past the 0xE13x band documented as
//! unallocated space in rules/graphlaw/refusal_registry.toml [cacp_binding]
//! (0xE13D aggregator-tenant shape aspect, lanes T9-1/T9-3; 0xE140
//! subcontract-rank; 0xE141 next unallocated sense) — proposed = true,
//! pending operator ratification. The registry row itself is co-tenant
//! owned and NOT edited by this lane.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE141_PLAINTEXT: &str = "refuse_cacp_0xE141_aggregator_plaintext_evidence";
const REFUSE_0xE141_UNBOUND: &str = "refuse_cacp_0xE141_aggregator_unbound";
const REFUSE_0xE141_UNDERIVED: &str = "refuse_cacp_0xE141_aggregator_underived";
const REFUSE_0xE141_TENANT_CONFLICT: &str = "refuse_cacp_0xE141_aggregator_tenant_conflict";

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

/// The aggregator-tenant datalog program (transcribed from AT-02/03/04 + red
/// witness R4 of cacp_aggregator_tenant_datalog.shacl.ttl).
///
/// Family 1 (AT-02, 0xE141): refuse_cacp_0xE141_aggregator_plaintext_evidence(R)
///   :- aggregator_record(R), not grounded(R).
///   An aggregated record whose evidence is not a grounded ni:///sha-512;
///   digest is the plaintext channel itself.
///
/// Family 2 (AT-03, 0xE141): refuse_cacp_0xE141_aggregator_unbound(R)
///   :- aggregator_record(R), not tenant_bound(R).
///   An aggregator record with no tenant binding is the unbound-aggregator
///   channel: aggregation outside any tenant scope.
///
/// Family 3 (AT-04, 0xE141): refuse_cacp_0xE141_aggregator_underived(A)
///   :- aggregator_admission(A), not derived(A).
///   A self-standing aggregator admission with no member derivation edge is
///   the underived-aggregation channel.
///
/// Family 4 (red-witness R4, 0xE141):
///   refuse_cacp_0xE141_aggregator_tenant_conflict(R)
///   :- aggregator_record(R), tenant_bound(R), foreign_bound(R).
///   A record carrying both a home-tenant binding and a foreign binding is
///   the tenant-conflict channel.
fn aggregator_rules() -> Vec<Value> {
    vec![
        rule(
            pos("?r", REFUSE_0xE141_PLAINTEXT, "\"fired\""),
            vec![
                pos("?r", "aggregator_record", "\"yes\""),
                neg("?r", "grounded", "\"yes\""),
            ],
        ),
        rule(
            pos("?r", REFUSE_0xE141_UNBOUND, "\"fired\""),
            vec![
                pos("?r", "aggregator_record", "\"yes\""),
                neg("?r", "tenant_bound", "\"yes\""),
            ],
        ),
        rule(
            pos("?a", REFUSE_0xE141_UNDERIVED, "\"fired\""),
            vec![
                pos("?a", "aggregator_admission", "\"yes\""),
                neg("?a", "derived", "\"yes\""),
            ],
        ),
        rule(
            pos("?r", REFUSE_0xE141_TENANT_CONFLICT, "\"fired\""),
            vec![
                pos("?r", "aggregator_record", "\"yes\""),
                pos("?r", "tenant_bound", "\"yes\""),
                pos("?r", "foreign_bound", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one body predicate (mutant control: rename so no body atom can
/// match the injected facts). Inverting the rename must flip every fire-iff
/// test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&aggregator_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

// ---- Stratification ------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_aggregator_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": aggregator_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_0xE141_PLAINTEXT,
        REFUSE_0xE141_UNBOUND,
        REFUSE_0xE141_UNDERIVED,
        REFUSE_0xE141_TENANT_CONFLICT,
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

/// Evaluate the aggregator program over `facts`; return the derived facts response.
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
    derive_with_rules(aggregator_rules(), facts)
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
    !fired(&resp, REFUSE_0xE141_PLAINTEXT)
        && !fired(&resp, REFUSE_0xE141_UNBOUND)
        && !fired(&resp, REFUSE_0xE141_UNDERIVED)
        && !fired(&resp, REFUSE_0xE141_TENANT_CONFLICT)
}

// ---- Family 1: AT-02 plaintext aggregated evidence -------------------------------

#[test]
fn e141_plaintext_evidence_fires_iff_not_grounded() {
    // Fired case: an aggregator record with no grounded digest.
    let fired_case = derive(vec![vec![pos("r1", "aggregator_record", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE141_PLAINTEXT),
        "plaintext (ungrounded) aggregator record must fire 0xE141; derived: {fired_case}"
    );

    // Clean case: grounded evidence present -> no fire.
    let clean = derive(vec![vec![
        pos("r1", "aggregator_record", "\"yes\""),
        pos("r1", "grounded", "\"yes\""),
    ]]);
    assert!(
        !fired(&clean, REFUSE_0xE141_PLAINTEXT),
        "grounded aggregator record must NOT fire 0xE141"
    );

    // Mutant control: neutered aggregator_record must not fire under the same
    // fired-case facts.
    assert!(
        neutered_silent(
            "aggregator_record",
            vec![vec![pos("r1", "aggregator_record", "\"yes\"")]]
        ),
        "neutered aggregator_record must silence 0xE141 (family 1)"
    );
    // Second mutant: neutered grounded must re-fire on the CLEAN case
    // (negation-as-failure is carried by the predicate, not vacuously true).
    assert!(
        fired(
            &derive_with_rules(
                neutered_rules("grounded"),
                vec![vec![
                    pos("r1", "aggregator_record", "\"yes\""),
                    pos("r1", "grounded", "\"yes\""),
                ]]
            ),
            REFUSE_0xE141_PLAINTEXT
        ),
        "neutered grounded on the clean case must RE-FIRE 0xE141 (flip control)"
    );
}

// ---- Family 2: AT-03 unbound aggregator -------------------------------------------

#[test]
fn e141_unbound_aggregator_fires_iff_not_tenant_bound() {
    // Fired case: an aggregator record with no tenant binding.
    let fired_case = derive(vec![vec![pos("r1", "aggregator_record", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE141_UNBOUND),
        "unbound aggregator record must fire 0xE141; derived: {fired_case}"
    );

    // Clean case: tenant binding present -> no fire.
    let clean = derive(vec![vec![
        pos("r1", "aggregator_record", "\"yes\""),
        pos("r1", "tenant_bound", "\"yes\""),
    ]]);
    assert!(
        !fired(&clean, REFUSE_0xE141_UNBOUND),
        "tenant-bound aggregator record must NOT fire 0xE141"
    );

    // Mutant control.
    assert!(
        neutered_silent(
            "aggregator_record",
            vec![vec![pos("r1", "aggregator_record", "\"yes\"")]]
        ),
        "neutered aggregator_record must silence 0xE141 (family 2)"
    );
}

// ---- Family 3: AT-04 underived aggregator admission --------------------------------

#[test]
fn e141_underived_admission_fires_iff_not_derived() {
    // Fired case: an aggregator admission with no member derivation.
    let fired_case = derive(vec![vec![pos("a1", "aggregator_admission", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE141_UNDERIVED),
        "underived aggregator admission must fire 0xE141; derived: {fired_case}"
    );

    // Clean case: a member derivation edge present -> no fire.
    let clean = derive(vec![vec![
        pos("a1", "aggregator_admission", "\"yes\""),
        pos("a1", "derived", "\"yes\""),
    ]]);
    assert!(
        !fired(&clean, REFUSE_0xE141_UNDERIVED),
        "derived aggregator admission must NOT fire 0xE141"
    );

    // Mutant control.
    assert!(
        neutered_silent(
            "aggregator_admission",
            vec![vec![pos("a1", "aggregator_admission", "\"yes\"")]]
        ),
        "neutered aggregator_admission must silence 0xE141 (family 3)"
    );
}

// ---- Family 4: red-witness R4 tenant conflict --------------------------------------

#[test]
fn e141_tenant_conflict_fires_iff_both_bindings_present() {
    // Fired case: home binding AND foreign binding on the same record.
    let fired_case = derive(vec![vec![
        pos("r1", "aggregator_record", "\"yes\""),
        pos("r1", "tenant_bound", "\"yes\""),
        pos("r1", "foreign_bound", "\"yes\""),
    ]]);
    assert!(
        fired(&fired_case, REFUSE_0xE141_TENANT_CONFLICT),
        "dual-bound aggregator record must fire 0xE141 tenant conflict; derived: {fired_case}"
    );

    // Clean case 1: only the home binding -> no conflict fire.
    let home_only = derive(vec![vec![
        pos("r1", "aggregator_record", "\"yes\""),
        pos("r1", "tenant_bound", "\"yes\""),
    ]]);
    assert!(
        !fired(&home_only, REFUSE_0xE141_TENANT_CONFLICT),
        "home-bound-only aggregator record must NOT fire the tenant conflict"
    );

    // Clean case 2: no bindings at all -> unbound (family 2) may fire, but
    // the tenant-conflict family must stay silent.
    let unbound = derive(vec![vec![pos("r1", "aggregator_record", "\"yes\"")]]);
    assert!(
        !fired(&unbound, REFUSE_0xE141_TENANT_CONFLICT),
        "unbound record must NOT fire the tenant-conflict family"
    );

    // Mutant control.
    assert!(
        !fired(
            &derive_with_rules(
                neutered_rules("foreign_bound"),
                vec![vec![
                    pos("r1", "aggregator_record", "\"yes\""),
                    pos("r1", "tenant_bound", "\"yes\""),
                    pos("r1", "foreign_bound", "\"yes\""),
                ]],
            ),
            REFUSE_0xE141_TENANT_CONFLICT,
        ),
        "neutered foreign_bound must silence the tenant-conflict family"
    );
}

// ---- Cross-family independence ----------------------------------------------------

#[test]
fn families_fire_independently() {
    // A fully lawful aggregator record: grounded + home-bound, no foreign
    // binding; a derived admission alongside: everything silent.
    let clean = derive(vec![vec![
        pos("r1", "aggregator_record", "\"yes\""),
        pos("r1", "grounded", "\"yes\""),
        pos("r1", "tenant_bound", "\"yes\""),
        pos("a1", "aggregator_admission", "\"yes\""),
        pos("a1", "derived", "\"yes\""),
    ]]);
    for refuse in [
        REFUSE_0xE141_PLAINTEXT,
        REFUSE_0xE141_UNBOUND,
        REFUSE_0xE141_UNDERIVED,
        REFUSE_0xE141_TENANT_CONFLICT,
    ] {
        assert!(
            !fired(&clean, refuse),
            "fully lawful aggregator surface must not fire {refuse}"
        );
    }

    // A dual-bound record alongside a clean admission: only families 2's
    // negation channel stays silent (tenant_bound present) and only the
    // conflict family fires.
    let conflict = derive(vec![vec![
        pos("r1", "aggregator_record", "\"yes\""),
        pos("r1", "grounded", "\"yes\""),
        pos("r1", "tenant_bound", "\"yes\""),
        pos("r1", "foreign_bound", "\"yes\""),
        pos("a1", "aggregator_admission", "\"yes\""),
        pos("a1", "derived", "\"yes\""),
    ]]);
    assert!(
        fired(&conflict, REFUSE_0xE141_TENANT_CONFLICT),
        "dual-bound record must fire the tenant-conflict family"
    );
    assert!(
        !fired(&conflict, REFUSE_0xE141_PLAINTEXT),
        "grounded record must not fire the plaintext family alongside"
    );
    assert!(
        !fired(&conflict, REFUSE_0xE141_UNDERIVED),
        "derived admission must not fire the underived family alongside"
    );
}
