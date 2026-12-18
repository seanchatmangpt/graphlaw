//! Court: CACP double-broker-detection datalog family — the Vertical-1 gate
//! datalog-rule aspect (lane D3I-T15-2, DoD -3), sibling to the endorsement
//! cross-join family (tests/cacp_endorsement_cross_join_datalog_court.rs,
//! 0xE13B) and the subcontract family (tests/cacp_subcontract_datalog_court.rs,
//! 0xE13A).
//!
//! Family (PROPOSED code 0xE14A — verified unused repo-wide by grep 2026-12-14;
//! band 0xE14x documented as unallocated space; the per-entity payload
//! grammar shape rules/cacp/cacp_double_broker_detection.shacl.ttl is
//! PROPOSED 0xE148, lane D3I-T15-4; proposed = true, pending operator
//! ratification — the refusal_registry.toml [cacp_binding] rows are co-tenant
//! owned and were NOT edited by this lane; the allocation is disclosed here
//! only). Nearest registry senses: [cacp_binding] PROPOSED 0xE136
//! ERR_UNAUTH_BOUNDARY (ARD-INV-09) — same boundary-violation sense; 0xE14A
//! is the double-broker-specific refinement in the unallocated 0xE14x band,
//! no ratified sense renumbered.
//!
//! Family text (dispatch naming):
//!
//!   Family B1 (0xE14A): refuse_cacp_0xE14A_double_broker_join(C1) :-
//!     broker_role_claim(C1), references_shipper(C1, S),
//!     references_carrier(C1, R), pair_shipper(P, S), pair_carrier(P, R),
//!     pair_claim(P, C2), claim_agent(C2, A2), claim_agent(C1, A1),
//!     not equal(A1, A2).
//!   Family B2 (0xE14A): refuse_cacp_0xE14A_unpaired_role_claim(C) :-
//!     broker_role_claim(C), not paired(C, "yes").
//!
//! Cross-entity semantics: double brokering is ONE transaction on which two
//! DISTINCT broker agents each assert a broker-role-claim over the same
//! counterparty pair (one shipper-record + one carrier-record). B1 fires
//! ONLY on the full join shipper × carrier × pair × two claims × two agents
//! with agent distinctness via negation-as-failure over the EDB-only
//! `equal` predicate (the subcontract S2 / endorsement X2 idiom: the `equal`
//! enumeration is EDB, so stratification is lawful — reflexive equal(A, A)
//! facts are enumerated for every agent so the C2 = C1 self-join and the
//! same-broker two-claims case never fire). B2 carries the closure law: a
//! broker-role-claim that binds to no pair at all is a claim about nothing
//! and fires. Both families stratify above stratum 0.
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription referents (fail-honest): the rule text above is the
//! transcription source; the authored-surface referents are the fixture
//! pair rules/cacp/fixtures/cacp_double_broker_detection_datalog_{valid,
//! red_witness}.ttl authored by this lane under /Users/sac/sjira (checked
//! 2026-12-14 that no double-broker datalog coverage existed anywhere in
//! either tree before this lane; the per-entity SHACL shape + fixture court
//! 200 are sibling lane D3I-T15-4's authored surface and were NOT edited).
//! The fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden.
//! Documented rewrites (same house rules as the sibling courts, forced by
//! the strictly 3-ary `[s,p,o]` atom form):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (`equal`, `paired`
//!   have no defining clauses) — the genesis/cacp stratification idiom.
//! - agent distinctness `A1 != A2` -> `not equal(A1, A2)` over the EDB-only
//!   `equal` enumeration (reflexive facts enumerated per agent).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE14A_JOIN: &str = "refuse_cacp_0xE14A_double_broker_join";
const REFUSE_0xE14A_UNPAIRED: &str = "refuse_cacp_0xE14A_unpaired_role_claim";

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

/// The double-broker-detection program (dispatch text, family order).
/// Negated atoms target EDB-only predicates, so stratification is lawful.
fn double_broker_rules() -> Vec<Value> {
    vec![
        // Family B1 (0xE14A): refuse_cacp_0xE14A_double_broker_join(C1) :-
        //   broker_role_claim(C1), references_shipper(C1, S),
        //   references_carrier(C1, R), pair_shipper(P, S), pair_carrier(P, R),
        //   pair_claim(P, C2), claim_agent(C2, A2), claim_agent(C1, A1),
        //   not equal(A1, EDB2).
        rule(
            pos("?c1", REFUSE_0xE14A_JOIN, "\"fired\""),
            vec![
                pos("?c1", "broker_role_claim", "\"yes\""),
                pos("?c1", "references_shipper", "?s"),
                pos("?c1", "references_carrier", "?r"),
                pos("?p", "pair_shipper", "?s"),
                pos("?p", "pair_carrier", "?r"),
                pos("?p", "pair_claim", "?c2"),
                pos("?c2", "claim_agent", "?a2"),
                pos("?c1", "claim_agent", "?a1"),
                neg("?a1", "equal", "?a2"),
            ],
        ),
        // Family B2 (0xE14A): refuse_cacp_0xE14A_unpaired_role_claim(C) :-
        //   broker_role_claim(C), not paired(C, "yes").
        rule(
            pos("?c1", REFUSE_0xE14A_UNPAIRED, "\"fired\""),
            vec![
                pos("?c1", "broker_role_claim", "\"yes\""),
                neg("?c1", "paired", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&double_broker_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated comparison/closure predicates are
/// enumerated, not derived (mirrors edb_comparison_facts() in the sibling
/// endorsement court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("equal", "is", "edb-only"),
        pos("paired", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_double_broker_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": double_broker_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE14A_JOIN, REFUSE_0xE14A_UNPAIRED] {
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
    derive_with_rules(double_broker_rules(), facts)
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
    !fired(&resp, REFUSE_0xE14A_JOIN) && !fired(&resp, REFUSE_0xE14A_UNPAIRED)
}

// ---- Family B1: 0xE14A double-broker join ---------------------------------------

/// Facts for the FIRED case: claims c1 (broker b1) and c2 (broker b2) over
/// the SAME shipper-record ship:s1 + carrier-record carr:r1. The EDB equal
/// enumeration carries ONLY the reflexive facts, so not equal(A1, A2) fires
/// on the cross join.
fn fired_join_facts() -> Vec<Value> {
    vec![
        pos("c1", "broker_role_claim", "\"yes\""),
        pos("c1", "references_shipper", "\"ship:s1\""),
        pos("c1", "references_carrier", "\"carr:r1\""),
        pos("c2", "broker_role_claim", "\"yes\""),
        pos("c2", "references_shipper", "\"ship:s1\""),
        pos("c2", "references_carrier", "\"carr:r1\""),
        pos("p1", "pair_shipper", "\"ship:s1\""),
        pos("p1", "pair_carrier", "\"carr:r1\""),
        pos("p1", "pair_claim", "c1"),
        pos("p1", "pair_claim", "c2"),
        pos("c1", "claim_agent", "\"broker:b1\""),
        pos("c2", "claim_agent", "\"broker:b2\""),
        // Reflexive-only equality enumeration:
        pos("\"broker:b1\"", "equal", "\"broker:b1\""),
        pos("\"broker:b2\"", "equal", "\"broker:b2\""),
    ]
}

#[test]
fn b1_fires_iff_two_distinct_brokers_claim_the_same_counterparty_pair() {
    // Fired case (see fired_join_facts).
    let fired_case = derive([edb_marker_facts(), fired_join_facts()]);
    assert!(
        fired(&fired_case, REFUSE_0xE14A_JOIN),
        "two distinct brokers over one counterparty pair must fire B1; derived: {}",
        fired_case
    );

    // Clean: ONE broker (b1) asserting two claims over the same pair — the
    // equal enumeration carries only equal(b1, b1), which joins every
    // c1 x c2 combination, so not equal(A1, A2) fails everywhere and B1
    // must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "broker_role_claim", "\"yes\""),
            pos("c1", "references_shipper", "\"ship:s1\""),
            pos("c1", "references_carrier", "\"carr:r1\""),
            pos("c2", "broker_role_claim", "\"yes\""),
            pos("c2", "references_shipper", "\"ship:s1\""),
            pos("c2", "references_carrier", "\"carr:r1\""),
            pos("p1", "pair_shipper", "\"ship:s1\""),
            pos("p1", "pair_carrier", "\"carr:r1\""),
            pos("p1", "pair_claim", "c1"),
            pos("p1", "pair_claim", "c2"),
            pos("c1", "claim_agent", "\"broker:b1\""),
            pos("c2", "claim_agent", "\"broker:b1\""),
            pos("\"broker:b1\"", "equal", "\"broker:b1\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE14A_JOIN),
        "a single broker over one counterparty pair must NOT fire B1"
    );

    // JOIN legs: two distinct brokers over DIFFERENT counterparty pairs
    // (different shipper-record) — no pair joins both claims, so B1 must
    // NOT fire. The counterparty-pair join is the law, not a universal
    // two-broker ban.
    let different_pair = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "broker_role_claim", "\"yes\""),
            pos("c1", "references_shipper", "\"ship:s1\""),
            pos("c1", "references_carrier", "\"carr:r1\""),
            pos("c2", "broker_role_claim", "\"yes\""),
            pos("c2", "references_shipper", "\"ship:s2\""),
            pos("c2", "references_carrier", "\"carr:r1\""),
            pos("p1", "pair_shipper", "\"ship:s1\""),
            pos("p1", "pair_carrier", "\"carr:r1\""),
            pos("p2", "pair_shipper", "\"ship:s2\""),
            pos("p2", "pair_carrier", "\"carr:r1\""),
            pos("p1", "pair_claim", "c1"),
            pos("p2", "pair_claim", "c2"),
            pos("c1", "claim_agent", "\"broker:b1\""),
            pos("c2", "claim_agent", "\"broker:b2\""),
            pos("\"broker:b1\"", "equal", "\"broker:b1\""),
            pos("\"broker:b2\"", "equal", "\"broker:b2\""),
        ],
    ]);
    assert!(
        !fired(&different_pair, REFUSE_0xE14A_JOIN),
        "distinct brokers over DIFFERENT counterparty pairs must NOT fire B1"
    );

    // Mutant control: neutered `claim_agent` must silence B1 even with the
    // refusing facts present (the negation is NOT vacuous). B2 is checked
    // separately in `b2_fires_iff_a_role_claim_binds_to_no_pair` because
    // `fired_join_facts()` does not inject `paired`.
    let neutered_b1 = derive_with_rules(
        neutered_rules("claim_agent"),
        [edb_marker_facts(), fired_join_facts()],
    );
    assert!(
        !fired(&neutered_b1, REFUSE_0xE14A_JOIN),
        "neutered claim_agent must silence B1"
    );
}

// ---- Family B2: 0xE14A unpaired role claim --------------------------------------

#[test]
fn b2_fires_iff_a_role_claim_binds_to_no_pair() {
    // Fired: a broker-role-claim with no pair_claim fact anywhere -> NAF
    // over the EDB-only paired enumeration fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("cx", "broker_role_claim", "\"yes\""),
            pos("cx", "claim_agent", "\"broker:b9\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE14A_UNPAIRED),
        "an unpaired broker-role-claim must fire B2; derived: {}",
        fired_case
    );

    // Clean: the claim binds to a pair -> B2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("cx", "broker_role_claim", "\"yes\""),
            pos("cx", "claim_agent", "\"broker:b9\""),
            pos("p9", "pair_claim", "\"cx\""),
            pos("cx", "paired", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE14A_UNPAIRED),
        "a paired broker-role-claim must NOT fire B2"
    );

    // Non-claim payloads never fire either family (the enum gate is the
    // join's first leg, not a universal ban).
    let non_claim = derive([
        edb_marker_facts(),
        vec![
            pos("s1", "shipper_record", "\"yes\""),
            pos("p1", "pair_shipper", "\"s1\""),
        ],
    ]);
    assert!(
        !fired(&non_claim, REFUSE_0xE14A_UNPAIRED) && !fired(&non_claim, REFUSE_0xE14A_JOIN),
        "non-claim payloads must NOT fire B2 or B1"
    );

    // Mutant control: neutered `broker_role_claim` must silence B2 (and B1)
    // on the same facts.
    assert!(
        neutered_silent(
            "broker_role_claim",
            vec![
                edb_marker_facts(),
                vec![pos("cx", "broker_role_claim", "\"yes\"")]
            ]
        ),
        "neutered broker_role_claim must silence B2"
    );
}
