//! Court: CACP RANK-INTEGRATED dispatch-subcontract-ENDORSEMENT CROSS-JOIN
//! family — the Vertical-1 gate datalog-rule aspect (lane D3I-T4-6, DoD -3),
//! joining the sibling endorsement cross-join family
//! (tests/cacp_endorsement_cross_join_datalog_court.rs, 0xE13B, lane
//! D3I-T4-2) with the rank-integration family
//! (tests/cacp_subcontract_rank_datalog_court.rs, 0xE140, lane D3I-T2-6).
//!
//! Family (PROPOSED code 0xE141, the next unallocated sense after the
//! sibling rows 0xE130..0xE138 documented in rules/graphlaw/refusal_registry.toml
//! [cacp_binding], COI 0xE139, subcontract 0xE13A, rank-integration 0xE140;
//! proposed = true, pending operator ratification — no ratified sense is
//! renumbered; the registry row itself is co-tenant owned and was NOT edited
//! by this lane; the allocation is disclosed here):
//!
//!   Family RJ1 (0xE141): refuse_cacp_0xE141_rank_unintegrated_cross_join(D) :-
//!     dispatch(D), subcontracted(D, P), endorsement(P, A),
//!     not rank_derived(P, D).
//!   Family RJ2 (0xE141): refuse_cacp_0xE141_endorsement_authority_out_of_order(D) :-
//!     dispatch(D), subcontracted(D, P), endorsement(P, A),
//!     authority(A, D), not precedes(A, D).
//!
//! Semantics: the cross-join is lawful only when RANK-INTEGRATED — the
//! endorsed subcontract derives its rank from the delegating dispatch
//! (rank_derived(P, D), EDB-only) and the endorsement's authority ordering
//! witness exists (precedes(A, D), EDB-only). RJ1 is negation-as-failure
//! over the EDB-only `rank_derived`; RJ2 over the EDB-only `precedes`. A
//! dispatch that is not subcontracted, or whose subcontract carries no
//! endorsement, never joins — asserted explicitly as a non-firing leg so the
//! three-way join is load-bearing. Both families stratify above stratum 0.
//!
//! Pinned APIs (same seam as the sibling cacp courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the rank-cross-join family — the rule text above is the transcription
//! source. The authored-surface referents are the SHACL shape + fixture pair
//! authored by this lane under /Users/sac/sjira/rules/cacp/
//! (cacp_rank_cross_join.shacl.ttl + fixtures
//! cacp_rank_cross_join_{valid,red_witness}.ttl; checked 2026-12-14 that no
//! rank×cross-join integration coverage existed anywhere in either tree
//! before this lane — the 0xE13B and 0xE140 families are disjoint senses).
//! The fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden. Documented rewrites (same house rules as the sibling courts,
//! forced by the strictly 3-ary `[s,p,o]` atom form):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure `not rank_derived(P, D)` and `not precedes(A, D)`
//!   stay as negated atoms over EDB-only predicates (no defining clauses) —
//!   the genesis/cacp idiom.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_RJ1: &str = "refuse_cacp_0xE141_rank_unintegrated_cross_join";
const REFUSE_RJ2: &str = "refuse_cacp_0xE141_endorsement_authority_out_of_order";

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

/// The rank-integrated cross-join program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate (`rank_derived`,
/// `precedes` — no defining clauses), so stratification is lawful.
fn rank_cross_join_rules() -> Vec<Value> {
    let d = "?d";
    let p = "?p";
    let a = "?a";
    vec![
        // Family RJ1: refuse_cacp_0xE141_rank_unintegrated_cross_join(D) :-
        //   dispatch(D), subcontracted(D, P), endorsement(P, A),
        //   not rank_derived(P, D).
        rule(
            pos(d, REFUSE_RJ1, "\"fired\""),
            vec![
                pos(d, "dispatch", "\"yes\""),
                pos(d, "subcontracted", p),
                pos(p, "endorsement", a),
                neg(p, "rank_derived", d),
            ],
        ),
        // Family RJ2: refuse_cacp_0xE141_endorsement_authority_out_of_order(D) :-
        //   dispatch(D), subcontracted(D, P), endorsement(P, A),
        //   authority(A, D), not precedes(A, D).
        rule(
            pos(d, REFUSE_RJ2, "\"fired\""),
            vec![
                pos(d, "dispatch", "\"yes\""),
                pos(d, "subcontracted", p),
                pos(p, "endorsement", a),
                pos(a, "authority", d),
                neg(a, "precedes", d),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&rank_cross_join_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("rank_derived", "is", "edb-only"),
        pos("precedes", "is", "edb-only"),
        pos("authority", "is", "edb-only"),
        pos("subcontracted", "is", "edb-only"),
        pos("endorsement", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_rank_cross_join_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": rank_cross_join_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_RJ1, REFUSE_RJ2] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the rank-integrated cross-join program over `facts`.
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
    derive_with_rules(rank_cross_join_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// NOT fire — proving each family's fire is carried by the transcribed body,
/// not by vacuous negation-as-failure.
fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, REFUSE_RJ1) && !fired(&resp, REFUSE_RJ2)
}

// ---- Family RJ1: rank-unintegrated subcontract inside the cross-join -----------

#[test]
fn rj1_fires_iff_join_closes_without_rank_derivation() {
    // Fired: the full three-way join closes but rank_derived(p1, d1) is
    // absent — the cross-join is rank-UNintegrated.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "p1"),
            pos("p1", "endorsement", "a1"),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_RJ1),
        "rank-unintegrated cross-join must fire RJ1: {fired_case}"
    );

    // Clean: rank_derived(p1, d1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "p1"),
            pos("p1", "endorsement", "a1"),
            pos("p1", "rank_derived", "d1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_RJ1),
        "rank-integrated cross-join must NOT fire RJ1"
    );

    // Boundary: the join must CLOSE — a dispatch that is not subcontracted,
    // or a subcontract with no endorsement, never joins (RJ1 silent). This is
    // the cross-join load-bearing leg: a vacuous universal refusal would fire
    // here too.
    let open_join = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            // no subcontracted(d1, p1) edge
            pos("p1", "endorsement", "a1"),
        ],
    ]);
    assert!(
        !fired(&open_join, REFUSE_RJ1),
        "non-subcontracted dispatch must NOT join — RJ1 silent"
    );
    let no_endorsement = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "p1"),
            // no endorsement(p1, a1) edge
        ],
    ]);
    assert!(
        !fired(&no_endorsement, REFUSE_RJ1),
        "unendorsed subcontract must NOT join — RJ1 silent"
    );

    // Mutant control: rank_derived is negated in RJ1, so neutering it flips
    // RJ1 ON even when rank_derived(p1, d1) holds (proving the gate discriminates).
    let neutered_clean = derive_with_rules(
        neutered_rules("rank_derived"),
        vec![vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "p1"),
            pos("p1", "endorsement", "a1"),
            pos("p1", "rank_derived", "d1"),
        ]],
    );
    assert!(
        fired(&neutered_clean, REFUSE_RJ1),
        "neutered rank_derived must flip RJ1 ON even when rank_derived(p1, d1) holds: {neutered_clean}"
    );
}

// ---- Family RJ2: endorsement authority out of order ------------------------------

#[test]
fn rj2_fires_iff_authority_edge_present_but_not_preceding() {
    // Fired: authority(a1, d1) closes but precedes(a1, d1) is absent — the
    // endorsement claims that authority with no preceding ordering witness.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "p1"),
            pos("p1", "endorsement", "a1"),
            pos("a1", "authority", "d1"),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_RJ2),
        "authority edge without a preceding witness must fire RJ2: {fired_case}"
    );

    // Clean: precedes(a1, d1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "p1"),
            pos("p1", "endorsement", "a1"),
            pos("a1", "authority", "d1"),
            pos("a1", "precedes", "d1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_RJ2),
        "preceding authority endorsement must NOT fire RJ2"
    );

    // Boundary: without the authority edge the ordering law does not attach —
    // the A-without-authority case is RC-03's refusal, not RJ2's.
    let no_authority = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "p1"),
            pos("p1", "endorsement", "a1"),
            // no authority(a1, d1) edge
        ],
    ]);
    assert!(
        !fired(&no_authority, REFUSE_RJ2),
        "endorsement without an authority edge must NOT fire RJ2 (RC-03's case)"
    );

    // Mutant control: precedes is negated in RJ2, so neutering it flips
    // RJ2 ON even when precedes(a1, d1) holds (proving the gate discriminates).
    let neutered_clean = derive_with_rules(
        neutered_rules("precedes"),
        vec![vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "p1"),
            pos("p1", "endorsement", "a1"),
            pos("a1", "authority", "d1"),
            pos("a1", "precedes", "d1"),
        ]],
    );
    assert!(
        fired(&neutered_clean, REFUSE_RJ2),
        "neutered precedes must flip RJ2 ON even when precedes(a1, d1) holds: {neutered_clean}"
    );
}

// ---- Cross-family: the RED WITNESS facts refuse on both families -----------------

#[test]
fn red_witness_facts_fire_the_families() {
    // The on-disk red witness (sjira rules/cacp/fixtures/
    // cacp_rank_cross_join_red_witness.ttl) carries R1-R5: a plaintext,
    // unlinked, underived, timestamp-less endorsement plus a rank-
    // unintegrated subcontract. As facts this is the full join with neither
    // rank_derived(p1, d1) nor precedes(a1, d1) — both families fire.
    let resp = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "p1"),
            pos("p1", "endorsement", "a1"),
            pos("a1", "authority", "d1"),
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_RJ1) && fired(&resp, REFUSE_RJ2),
        "the red-witness facts must fire RJ1 and RJ2: {resp}"
    );
}
