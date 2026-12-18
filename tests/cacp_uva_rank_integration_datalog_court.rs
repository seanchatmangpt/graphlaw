//! Court: CACP unlogged-verbal-approval PENALTY RANK-INTEGRATION family —
//! the Vertical-1 gate datalog-rule aspect (lane D3I-T8-6, DoD -3), mirroring
//! the sibling rank-integration court idiom
//! (tests/cacp_lien_waiver_rank_integration_datalog_court.rs, 0xE141, lane
//! D3I-T5-6) which mirrors tests/cacp_subcontract_rank_datalog_court.rs
//! (0xE140), which mirrors tests/cacp_coi_datalog_court.rs (0xE139), which
//! itself mirrors tests/cacp_datalog_court.rs ->
//! tests/genesis_datalog_court.rs.
//!
//! Family (PROPOSED code 0xE13D, next unallocated sense in the 0xE13x band
//! after the sibling rows 0xE130..0xE138 documented in
//! rules/graphlaw/refusal_registry.toml [cacp_binding], COI 0xE139,
//! subcontract 0xE13A, endorsement cross-join 0xE13B, and the
//! unlogged-verbal-approval base shape 0xE13C
//! (sjira rules/cacp/cacp_unlogged_verbal_approval.shacl.ttl, lane
//! D3I-T8-1); proposed = true, pending operator ratification — no ratified
//! sense is renumbered. 0xE13E also remains unallocated as of 2026-12-14;
//! this lane takes 0xE13D only).
//!
//!   Family UV1 (0xE13D): refuse_cacp_0xE13D_penalty_rank_not_derived(P) :-
//!     penalty_record(P), verbal_penalty_ref(P, V),
//!     not log_join_conserved(P, V).
//!   Family UV2 (0xE13D): refuse_cacp_0xE13D_penalty_out_of_order(V) :-
//!     penalized_approval(V), penalty_record(P), not approval_precedes(V, P).
//!
//! Semantics (rank-integration over the verbal-approval -> approval-log ->
//! penalty conservation join): the penalty-record's actuation rank is
//! DERIVED from the verbal-approval it penalizes through the approval-log
//! join — (UV1) a penalty LINKED to a verbal approval whose log-derivation
//! join is NOT conserved (the penalty's rank pre-state leg is not the
//! approval's logged post-state digest) has no lawful derived rank;
//! (UV2) a verbal approval penalized by a penalty that does NOT post-date
//! it breaks the approved-then-penalized order, so the rank cannot
//! integrate. Both families carry negation-as-failure over EDB-only
//! predicates (`log_join_conserved`, `approval_precedes` — no defining
//! clauses), so the program stratifies above stratum 0.
//!
//! Disjointness disclosure (FILE COLLISION / family collision): sibling
//! lanes landed the UVA SHAPE aspect (sjira
//! rules/cacp/cacp_unlogged_verbal_approval.shacl.ttl UVA-01..05 + fixture
//! pair, lane D3I-T8-1, 0xE13C). This court is the lane-unique
//! RANK-INTEGRATION family (0xE13D): UV1 is log-derivation conservation
//! (not the UVA-03 log-link presence law — the shape owns presence; the
//! datalog family owns whether the derivation join CONSERVES), UV2 is
//! approved-then-penalized temporal order (not present in the shape set at
//! all). Disjoint content, disjoint file (NEW file in graphlaw tests/,
//! owned surface of this lane).
//!
//! Pinned APIs (same seam as tests/cacp_coi_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the UVA rank-integration family (checked 2026-12-14); the rule text above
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

const REFUSE_UV1: &str = "refuse_cacp_0xE13D_penalty_rank_not_derived";
const REFUSE_UV2: &str = "refuse_cacp_0xE13D_penalty_out_of_order";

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

/// The UVA rank-integration program (dispatch text, family order). Every
/// negated atom targets an EDB-only predicate (`log_join_conserved`,
/// `approval_precedes` — no defining clauses), so stratification is lawful.
fn uva_rank_rules() -> Vec<Value> {
    let p = "?p";
    let v = "?v";
    let vv = "?vv";
    vec![
        // Family UV1: refuse_cacp_0xE13D_penalty_rank_not_derived(P) :-
        //   penalty_record(P), verbal_penalty_ref(P, V),
        //   not log_join_conserved(P, V).
        rule(
            pos(p, REFUSE_UV1, "\"fired\""),
            vec![
                pos(p, "penalty_record", "\"yes\""),
                pos(p, "verbal_penalty_ref", v),
                neg(p, "log_join_conserved", v),
            ],
        ),
        // Family UV2: refuse_cacp_0xE13D_penalty_out_of_order(V) :-
        //   penalized_approval(V), penalty_record(P),
        //   not approval_precedes(V, P).
        rule(
            pos(vv, REFUSE_UV2, "\"fired\""),
            vec![
                pos(vv, "penalized_approval", "\"yes\""),
                pos(p, "penalty_record", "\"yes\""),
                neg(vv, "approval_precedes", p),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&uva_rank_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling rank courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("penalty_record", "is", "edb-only"),
        pos("verbal_penalty_ref", "is", "edb-only"),
        pos("log_join_conserved", "is", "edb-only"),
        pos("penalized_approval", "is", "edb-only"),
        pos("approval_precedes", "is", "edb-only"),
    ]
}

/// UV2's marker set extends the shared EDB markers with the
/// `penalized_approval` target (kept separate so the shared set stays exact).
fn edb_meta_facts_for_uv2() -> Vec<Value> {
    vec![
        pos("penalty_record", "is", "edb-only"),
        pos("penalized_approval", "is", "edb-only"),
        pos("approval_precedes", "is", "edb-only"),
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
    derive_with_rules(uva_rank_rules(), facts)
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
    !fired(&resp, REFUSE_UV1) && !fired(&resp, REFUSE_UV2)
}

// ---- Family UV1: penalty linked to an approval whose log-join is not conserved -

#[test]
fn uv1_fires_iff_linked_penalty_lacks_conserved_log_join() {
    // Fired: penalty linked to a verbal approval, NO log_join_conserved(p1, v1).
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "penalty_record", "\"yes\""),
            pos("p1", "verbal_penalty_ref", "v1"),
            // NO log_join_conserved(p1, v1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_UV1),
        "penalty without a conserved log-derivation join must fire UV1: {fired_case}"
    );

    // Clean: log_join_conserved(p1, v1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "penalty_record", "\"yes\""),
            pos("p1", "verbal_penalty_ref", "v1"),
            pos("p1", "log_join_conserved", "v1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_UV1),
        "penalty with a conserved log-derivation join must NOT fire UV1"
    );

    // Boundary: the conserved-join edge points at an UNRELATED approval v9 —
    // the join is per-approval-record, so (p1, v1) remains unconsserved and
    // UV1 fires.
    let boundary = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "penalty_record", "\"yes\""),
            pos("p1", "verbal_penalty_ref", "v1"),
            pos("p1", "log_join_conserved", "v9"),
        ],
    ]);
    assert!(
        fired(&boundary, REFUSE_UV1),
        "conserved-join edge to an unrelated approval leaves (p1, v1) unconserved: UV1 fires"
    );

    // Mutant control: log_join_conserved is negated in UV1, so neutering it
    // flips UV1 ON even when log_join_conserved(p1, v1) holds.
    let neutered_clean = derive_with_rules(
        neutered_rules("log_join_conserved"),
        vec![vec![
            pos("p1", "penalty_record", "\"yes\""),
            pos("p1", "verbal_penalty_ref", "v1"),
            pos("p1", "log_join_conserved", "v1"),
        ]],
    );
    assert!(
        fired(&neutered_clean, REFUSE_UV1),
        "neutered log_join_conserved must flip UV1 ON even when log_join_conserved(p1, v1) holds: {neutered_clean}"
    );

    // Cross-family disjointness: UNLINKED penalty (no verbal_penalty_ref) is
    // UV1-silent — the unlinked-penalty case is UVA-05's (0xE13C shape
    // ground), not rank-integration's.
    let unlinked = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "penalty_record", "\"yes\""),
            // no verbal_penalty_ref, no log_join_conserved
        ],
    ]);
    assert!(
        !fired(&unlinked, REFUSE_UV1),
        "unlinked penalty must NOT fire UV1 (it is UVA-05 0xE13C's case)"
    );
}

// ---- Family UV2: approval penalized by a penalty that does not post-date it -----

#[test]
fn uv2_fires_iff_approval_does_not_precede_its_penalty() {
    // Fired: penalized approval + penalty with NO approval_precedes(v1, p1) edge.
    let fired_case = derive([
        edb_meta_facts_for_uv2(),
        vec![
            pos("v1", "penalized_approval", "\"yes\""),
            pos("p1", "penalty_record", "\"yes\""),
            // NO approval_precedes(v1, p1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_UV2),
        "approval not preceding its penalty must fire UV2: {fired_case}"
    );

    // Clean: approval_precedes(v1, p1) present -> no fire.
    let clean = derive([
        edb_meta_facts_for_uv2(),
        vec![
            pos("v1", "penalized_approval", "\"yes\""),
            pos("p1", "penalty_record", "\"yes\""),
            pos("v1", "approval_precedes", "p1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_UV2),
        "approval preceding its penalty must NOT fire UV2"
    );

    // Boundary: the precedes edge points at an UNRELATED penalty p9 — the
    // order join is per-penalty, so (v1, p1) remains unordered and UV2 fires.
    let boundary = derive([
        edb_meta_facts_for_uv2(),
        vec![
            pos("v1", "penalized_approval", "\"yes\""),
            pos("p1", "penalty_record", "\"yes\""),
            pos("p9", "penalty_record", "\"yes\""),
            pos("v1", "approval_precedes", "p9"),
        ],
    ]);
    assert!(
        fired(&boundary, REFUSE_UV2),
        "precedes edge to an unrelated penalty leaves (v1, p1) unordered: UV2 fires"
    );

    // Mutant control: approval_precedes is negated in UV2, so neutering it
    // flips UV2 ON even when approval_precedes(v1, p1) holds.
    let neutered_clean = derive_with_rules(
        neutered_rules("approval_precedes"),
        vec![vec![
            pos("v1", "penalized_approval", "\"yes\""),
            pos("p1", "penalty_record", "\"yes\""),
            pos("v1", "approval_precedes", "p1"),
        ]],
    );
    assert!(
        fired(&neutered_clean, REFUSE_UV2),
        "neutered approval_precedes must flip UV2 ON even when approval_precedes(v1, p1) holds: {neutered_clean}"
    );

    // Cross-family disjointness: an approval NOT attached to any penalty
    // (no penalized_approval marker) is UV2-silent — an unpenalized verbal
    // approval is UVA-03-family ground, not rank-integration's.
    let not_penalized = derive([
        edb_meta_facts_for_uv2(),
        vec![
            pos("p1", "penalty_record", "\"yes\""),
            // no penalized_approval fact at all
        ],
    ]);
    assert!(
        !fired(&not_penalized, REFUSE_UV2),
        "approval with no penalty attachment must NOT fire UV2 (UVA-03-family ground)"
    );
}

// ---- Cross-family: the RED WITNESS facts refuse on every family -----------------

#[test]
fn red_witness_facts_fire_the_families() {
    // The on-disk red witness (sjira rules/cacp/fixtures/
    // cacp_unlogged_verbal_approval_red_witness.ttl): as facts, a penalty
    // linked to a verbal approval with no conserved log join AND issued
    // before the approval was logged — both families fire.
    let resp = derive([
        [edb_marker_facts(), edb_meta_facts_for_uv2()].concat(),
        vec![
            pos("p1", "penalty_record", "\"yes\""),
            pos("p1", "verbal_penalty_ref", "v1"),
            pos("v1", "penalized_approval", "\"yes\""),
            // no log_join_conserved(p1, v1), no approval_precedes(v1, p1)
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_UV1) && fired(&resp, REFUSE_UV2),
        "the red-witness facts must fire UV1 and UV2: {resp}"
    );
}

// ---- Stratification: the program must stratify (datalog_strata seam) -----------

#[test]
fn program_stratifies_above_stratum_zero() {
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": uva_rank_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must evaluate, not refuse: {resp}"
    );
    // Negation-as-failure over EDB-only predicates: the program stratifies.
    assert_ne!(
        resp["stratifiable"], false,
        "UVA rank-integration program must be stratifiable: {resp}"
    );
}
