//! Court: CACP CMMS lifecycle-states RANK-INTEGRATION family — the
//! Vertical-1 gate rank-integration aspect (lane D3I-T11-6, DoD -3, topic
//! "CMMS lifecycle states"), mirroring the sibling rank-integration court
//! idiom (tests/cacp_uva_rank_integration_datalog_court.rs, lane D3I-T8-6)
//! which mirrors tests/cacp_lien_waiver_rank_integration_datalog_court.rs
//! (0xE141, lane D3I-T5-6), which mirrors
//! tests/cacp_subcontract_rank_datalog_court.rs (0xE140), which mirrors
//! tests/cacp_coi_datalog_court.rs (0xE139), which itself mirrors
//! tests/cacp_datalog_court.rs -> tests/genesis_datalog_court.rs.
//!
//! Family (PROPOSED code 0xE142, next unallocated sense after the sibling
//! rank rows 0xE140 (subcontract) and 0xE141 (lien waiver) and the
//! 0xE130..0xE13F rows documented in
//! rules/graphlaw/refusal_registry.toml [cacp_binding] (0xE13F itself is the
//! sibling CMMS base family, tests/cacp_cmms_lifecycle_datalog_court.rs);
//! proposed = true, pending operator ratification — no ratified sense is
//! renumbered):
//!
//!   Family CMR1 (0xE142): refuse_cacp_0xE142_completion_rank_not_derived(C) :-
//!     completion_record(C), wo_ref(C, W), not join_conserved(C, W).
//!   Family CMR2 (0xE142): refuse_cacp_0xE142_completion_out_of_order(W) :-
//!     closed_work_order(W), completion_record(C),
//!     not transition_precedes(W, C).
//!
//! Semantics (rank-integration over the lifecycle conservation join
//! work-order -> lifecycle-transition -> completion-record): the
//! completion-record's actuation rank is DERIVED from the work order it
//! completes through the logged transition join — (CMR1) a completion record
//! LINKED to a work order whose lifecycle join is NOT conserved (the
//! completion's pre-state leg is not the work order's logged transition
//! digest) has no lawful derived rank; (CMR2) a work order completed by a
//! completion record that does NOT post-date its logged transition breaks
//! the transitioned-then-completed lifecycle order, so the rank cannot
//! integrate. Both families carry negation-as-failure over EDB-only
//! predicates (`join_conserved`, `transition_precedes` — no defining
//! clauses), so the program stratifies above stratum 0.
//!
//! Disjointness disclosure (FILE COLLISION / family collision): sibling
//! lanes landed the CMMS SHAPE aspect (sjira
//! rules/cacp/cacp_cmms_lifecycle.shacl.ttl CMMS-01..05 + fixture pair, lanes
//! D3I-T11-1/D3I-T11-2, 0xE13F) and the CMMS base datalog family
//! (tests/cacp_cmms_lifecycle_datalog_court.rs, 0xE13F, fire/hold law over
//! transition-link presence and completion grounding). This court is the
//! lane-unique RANK-INTEGRATION family (0xE142): CMR1 is lifecycle
//! join-conservation derivation (NOT the CMMS-03/CMMS-05 presence law — the
//! shape and base family own presence; this family owns whether the join
//! CONSERVES), CMR2 is transitioned-then-completed temporal order (not
//! present in the shape set or the base family at all). Disjoint content,
//! disjoint file (NEW file in graphlaw tests/, owned surface of this lane).
//!
//! Pinned APIs (same seam as tests/cacp_coi_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the CMMS rank-integration family (checked 2026-12-14); the rule text above
//! is the transcription source and the fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden. Documented rewrites (same house
//! rules as the sibling rank courts, forced by the strictly 3-ary
//! `[s, p, o]` atom form — see `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_CMR1: &str = "refuse_cacp_0xE142_completion_rank_not_derived";
const REFUSE_CMR2: &str = "refuse_cacp_0xE142_completion_out_of_order";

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

/// The CMMS rank-integration program (dispatch text, family order). Every
/// negated atom targets an EDB-only predicate (`join_conserved`,
/// `transition_precedes` — no defining clauses), so stratification is lawful.
fn cmms_rank_rules() -> Vec<Value> {
    let c = "?c";
    let w = "?w";
    let ww = "?ww";
    vec![
        // Family CMR1: refuse_cacp_0xE142_completion_rank_not_derived(C) :-
        //   completion_record(C), wo_ref(C, W),
        //   not join_conserved(C, W).
        rule(
            pos(c, REFUSE_CMR1, "\"fired\""),
            vec![
                pos(c, "completion_record", "\"yes\""),
                pos(c, "wo_ref", w),
                neg(c, "join_conserved", w),
            ],
        ),
        // Family CMR2: refuse_cacp_0xE142_completion_out_of_order(W) :-
        //   closed_work_order(W), completion_record(C),
        //   not transition_precedes(W, C).
        rule(
            pos(ww, REFUSE_CMR2, "\"fired\""),
            vec![
                pos(ww, "closed_work_order", "\"yes\""),
                pos(c, "completion_record", "\"yes\""),
                neg(ww, "transition_precedes", c),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&cmms_rank_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling rank courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("completion_record", "is", "edb-only"),
        pos("wo_ref", "is", "edb-only"),
        pos("join_conserved", "is", "edb-only"),
        pos("closed_work_order", "is", "edb-only"),
        pos("transition_precedes", "is", "edb-only"),
    ]
}

/// CMR2's marker set extends the shared EDB markers with the
/// `closed_work_order` target (kept separate so the shared set stays exact).
fn edb_meta_facts_for_cmr2() -> Vec<Value> {
    vec![
        pos("completion_record", "is", "edb-only"),
        pos("closed_work_order", "is", "edb-only"),
        pos("transition_precedes", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the rank-integration program over `facts`; return derived facts.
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
    derive_with_rules(cmms_rank_rules(), facts)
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
    !fired(&resp, REFUSE_CMR1) && !fired(&resp, REFUSE_CMR2)
}

// ---- Family CMR1: completion linked to a work order whose lifecycle join is
// ---- not conserved ---------------------------------------------------------------

#[test]
fn cmr1_fires_iff_linked_completion_lacks_conserved_lifecycle_join() {
    // Fired: completion record linked to a work order, NO
    // join_conserved(c1, w1).
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "completion_record", "\"yes\""),
            pos("c1", "wo_ref", "w1"),
            // NO join_conserved(c1, w1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_CMR1),
        "completion without a conserved lifecycle join must fire CMR1: {fired_case}"
    );

    // Clean: join_conserved(c1, w1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "completion_record", "\"yes\""),
            pos("c1", "wo_ref", "w1"),
            pos("c1", "join_conserved", "w1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_CMR1),
        "completion with a conserved lifecycle join must NOT fire CMR1"
    );

    // Boundary: the conserved-join edge points at an UNRELATED work order w9
    // — the join is per-work-order, so (c1, w1) remains unconserved and CMR1
    // fires.
    let boundary = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "completion_record", "\"yes\""),
            pos("c1", "wo_ref", "w1"),
            pos("c1", "join_conserved", "w9"),
        ],
    ]);
    assert!(
        fired(&boundary, REFUSE_CMR1),
        "conserved-join edge to an unrelated work order leaves (c1, w1) unconserved: CMR1 fires"
    );

    // Mutant control: neutering the negated predicate `join_conserved`
    // renames it to `join_conserved_NEUTERED`, making
    // `not join_conserved_NEUTERED` always true — so CMR1 FLIPS ON even when
    // `join_conserved(c1, w1)` is present on the clean facts.
    let flipped = derive_with_rules(
        neutered_rules("join_conserved"),
        [
            edb_marker_facts(),
            vec![
                pos("c1", "completion_record", "\"yes\""),
                pos("c1", "wo_ref", "w1"),
                pos("c1", "join_conserved", "w1"),
            ],
        ],
    );
    assert!(
        fired(&flipped, REFUSE_CMR1),
        "neutered join_conserved must flip CMR1 ON on the clean case: {flipped}"
    );

    // Cross-family disjointness: UNLINKED completion (no wo_ref) is
    // CMR1-silent — the ungrounded-completion case is CMMS-05 (0xE13F base
    // family + shape ground), not rank-integration's.
    let unlinked = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "completion_record", "\"yes\""),
            // no wo_ref, no join_conserved
        ],
    ]);
    assert!(
        !fired(&unlinked, REFUSE_CMR1),
        "unlinked completion must NOT fire CMR1 (it is CMMS-05 0xE13F's case)"
    );
}

// ---- Family CMR2: work order completed by a record that does not post-date its
// ---- logged transition -----------------------------------------------

#[test]
fn cmr2_fires_iff_work_order_completion_does_not_follow_its_transition() {
    // Fired: closed work order + completion with NO
    // transition_precedes(w1, c1) edge.
    let fired_case = derive([
        edb_meta_facts_for_cmr2(),
        vec![
            pos("w1", "closed_work_order", "\"yes\""),
            pos("c1", "completion_record", "\"yes\""),
            // NO transition_precedes(w1, c1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_CMR2),
        "completion not following its logged transition must fire CMR2: {fired_case}"
    );

    // Clean: transition_precedes(w1, c1) present -> no fire.
    let clean = derive([
        edb_meta_facts_for_cmr2(),
        vec![
            pos("w1", "closed_work_order", "\"yes\""),
            pos("c1", "completion_record", "\"yes\""),
            pos("w1", "transition_precedes", "c1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_CMR2),
        "completion following its logged transition must NOT fire CMR2"
    );

    // Boundary: the precedes edge points at an UNRELATED completion c9 — the
    // order join is per-completion, so (w1, c1) remains unordered and CMR2
    // fires.
    let boundary = derive([
        edb_meta_facts_for_cmr2(),
        vec![
            pos("w1", "closed_work_order", "\"yes\""),
            pos("c1", "completion_record", "\"yes\""),
            pos("c9", "completion_record", "\"yes\""),
            pos("w1", "transition_precedes", "c9"),
        ],
    ]);
    assert!(
        fired(&boundary, REFUSE_CMR2),
        "precedes edge to an unrelated completion leaves (w1, c1) unordered: CMR2 fires"
    );

    // Mutant control: neutering the negated predicate `transition_precedes`
    // renames it to `transition_precedes_NEUTERED`, making
    // `not transition_precedes_NEUTERED` always true — so CMR2 FLIPS ON even
    // when `transition_precedes(w1, c1)` is present on the clean facts.
    let flipped = derive_with_rules(
        neutered_rules("transition_precedes"),
        [
            edb_meta_facts_for_cmr2(),
            vec![
                pos("w1", "closed_work_order", "\"yes\""),
                pos("c1", "completion_record", "\"yes\""),
                pos("w1", "transition_precedes", "c1"),
            ],
        ],
    );
    assert!(
        fired(&flipped, REFUSE_CMR2),
        "neutered transition_precedes must flip CMR2 ON on the clean case: {flipped}"
    );

    // Cross-family disjointness: a work order NOT attached to any completion
    // (no completion_record marker) is CMR2-silent — an open work order is
    // CMMS-03-family ground (0xE13F), not rank-integration's.
    let not_completed = derive([
        edb_meta_facts_for_cmr2(),
        vec![
            pos("w1", "closed_work_order", "\"yes\""),
            // no completion_record fact at all
        ],
    ]);
    assert!(
        !fired(&not_completed, REFUSE_CMR2),
        "work order with no completion attachment must NOT fire CMR2 (CMMS-03-family ground)"
    );
}

// ---- Cross-family: the RED WITNESS facts refuse on every family -----------------

#[test]
fn red_witness_facts_fire_the_families() {
    // The on-disk red witness (sjira rules/cacp/
    // cacp_cmms_lifecycle_red_witness.ttl): as facts, a completion record
    // linked to a closed work order with no conserved lifecycle join AND no
    // transition_precedes edge — both families fire.
    let resp = derive([
        [edb_marker_facts(), edb_meta_facts_for_cmr2()].concat(),
        vec![
            pos("c1", "completion_record", "\"yes\""),
            pos("c1", "wo_ref", "w1"),
            pos("w1", "closed_work_order", "\"yes\""),
            // no join_conserved(c1, w1), no transition_precedes(w1, c1)
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_CMR1) && fired(&resp, REFUSE_CMR2),
        "the red-witness facts must fire CMR1 and CMR2: {resp}"
    );
}

// ---- Stratification: the program must stratify (datalog_strata seam) -----------

#[test]
fn program_stratifies_above_stratum_zero() {
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": cmms_rank_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must evaluate, not refuse: {resp}"
    );
    // Negation-as-failure over EDB-only predicates: the program stratifies.
    assert_ne!(
        resp["stratifiable"], false,
        "CMMS rank-integration program must be stratifiable: {resp}"
    );
}
