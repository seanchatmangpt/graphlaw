//! Court: CACP per-load NTE RATE CONFIRMATION with RANK-INTEGRATION family
//! — the Vertical-1 gate datalog-rule aspect (lane D3I-T6-6), mirroring the
//! sibling rank court idiom (tests/cacp_subcontract_rank_datalog_court.rs,
//! which itself mirrors tests/cacp_datalog_court.rs ->
//! tests/genesis_datalog_court.rs).
//!
//! Family (PROPOSED code 0xE141, next unallocated sense after the sibling
//! rank family 0xE140; proposed = true, pending operator ratification — no
//! ratified sense is renumbered):
//!
//!   Family RC-1 (0xE141): refuse_cacp_0xE141_confirmation_without_load(A) :-
//!     confirmation(A), load(L), not references(A, L).
//!   Family RC-2 (0xE141): refuse_cacp_0xE141_rate_not_derived(A) :-
//!     confirmation(A), references(A, L), not derived_from(A, L).
//!   Family RC-3 (0xE141): refuse_cacp_0xE141_rate_outside_nte(A) :-
//!     confirmation(A), references(A, L), not within_nte(A, L).
//!
//! Semantics: a per-load NTE rate confirmation is lawful to actuate only when
//! (RC-1) it REFERENCES exactly its one confirmed load-record — the per-load
//! scope law; (RC-2) the confirmed rate's rank is DERIVED from the NTE tender
//! through exactly one prov:wasDerivedFrom-projection edge — the
//! rank-integration law; (RC-3) the confirmed rate is WITHIN the load's NTE
//! ceiling. RC-1/RC-3 are negation-as-failure over EDB-only predicates
//! (`references`, `within_nte` — no defining clauses); RC-2 requires the
//! LINKED case (`references(A, L)`) with a negated derivation edge.
//!
//! Pinned APIs (same seam as tests/cacp_subcontract_rank_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the rate-confirmation family — no `*rate*.dl` exists under
//! /Users/sac/sjira/rules (checked 2026-12-14); the rule text above is the
//! transcription source and the fire-iff + neutered-predicate mutant controls
//! carry the non-vacuity burden. Documented rewrites (same house rules as the
//! sibling courts, forced by the strictly 3-ary `[s, p, o]` atom form — see
//! `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: sibling lanes landed the 0xE13A
//! dispatch-export-ingestion family and the 0xE140 subcontract-rank family in
//! this directory; this court is the lane-unique per-load NTE
//! rate-confirmation family (0xE141), disjoint content. The coordinator owns
//! the authoritative `cargo test` run (lane is build-prohibited).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_RC1: &str = "refuse_cacp_0xE141_confirmation_without_load";
const REFUSE_RC2: &str = "refuse_cacp_0xE141_rate_not_derived";
const REFUSE_RC3: &str = "refuse_cacp_0xE141_rate_outside_nte";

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

/// The rate-confirmation program (dispatch text, family order). Every negated
/// atom targets an EDB-only predicate (`references`, `within_nte`,
/// `derived_from` — no defining clauses), so stratification is lawful.
fn rate_confirmation_rules() -> Vec<Value> {
    let a = "?a";
    let l = "?l";
    vec![
        // Family RC-1: refuse_cacp_0xE141_confirmation_without_load(A) :-
        //   confirmation(A), load(L), not references(A, L).
        rule(
            pos(a, REFUSE_RC1, "\"fired\""),
            vec![
                pos(a, "confirmation", "\"yes\""),
                pos(l, "load", "\"yes\""),
                neg(a, "references", l),
            ],
        ),
        // Family RC-2: refuse_cacp_0xE141_rate_not_derived(A) :-
        //   confirmation(A), references(A, L), not derived_from(A, L).
        rule(
            pos(a, REFUSE_RC2, "\"fired\""),
            vec![
                pos(a, "confirmation", "\"yes\""),
                pos(a, "references", l),
                neg(a, "derived_from", l),
            ],
        ),
        // Family RC-3: refuse_cacp_0xE141_rate_outside_nte(A) :-
        //   confirmation(A), references(A, L), not within_nte(A, L).
        rule(
            pos(a, REFUSE_RC3, "\"fired\""),
            vec![
                pos(a, "confirmation", "\"yes\""),
                pos(a, "references", l),
                neg(a, "within_nte", l),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&rate_confirmation_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("references", "is", "edb-only"),
        pos("derived_from", "is", "edb-only"),
        pos("within_nte", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the rate-confirmation program over `facts`; return derived facts.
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
    derive_with_rules(rate_confirmation_rules(), facts)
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
    !fired(&resp, REFUSE_RC1) && !fired(&resp, REFUSE_RC2) && !fired(&resp, REFUSE_RC3)
}

// ---- Family RC-1: confirmation without a referenced load ------------------------

#[test]
fn rc1_fires_iff_no_references_fact_exists() {
    // Fired: confirmation + load with NO references(a1, l1) edge.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "confirmation", "\"yes\""),
            pos("l1", "load", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_RC1),
        "confirmation without a referenced load must fire RC-1; derived: {}",
        fired_case
    );

    // Clean: references(a1, l1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "confirmation", "\"yes\""),
            pos("l1", "load", "\"yes\""),
            pos("a1", "references", "l1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_RC1),
        "per-load scoped confirmation must NOT fire RC-1"
    );

    // Boundary: the references edge points at an UNRELATED load l9 — RC-1
    // still fires (the confirmed load is unreferenced).
    let unrelated = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "confirmation", "\"yes\""),
            pos("l1", "load", "\"yes\""),
            pos("a1", "references", "l9"),
        ],
    ]);
    assert!(
        fired(&unrelated, REFUSE_RC1),
        "an edge to an unrelated load must NOT satisfy the per-load scope law"
    );

    // Mutant control: neutered confirmation must silence all three families.
    assert!(
        neutered_silent(
            "confirmation",
            vec![vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("l1", "load", "\"yes\""),
            ]]
        ),
        "neutered confirmation must silence RC-1..RC-3"
    );
}

// ---- Family RC-2: rate rank not derived from the tender --------------------------

#[test]
fn rc2_fires_iff_confirmation_is_linked_but_underived() {
    // Fired: LINKED case — references(a1, l1) present, no derived_from(a1, l1).
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "confirmation", "\"yes\""),
            pos("a1", "references", "l1"),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_RC2),
        "a linked but underived rate claim must fire RC-2: {fired_case}"
    );

    // Clean: derivation edge present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "confirmation", "\"yes\""),
            pos("a1", "references", "l1"),
            pos("a1", "derived_from", "l1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_RC2),
        "a derived rate claim must NOT fire RC-2"
    );

    // Boundary: derivation edge points at an UNRELATED tender t9 — RC-2 fires
    // (the rank-integration edge must target the confirmed load's tender).
    let wrong_target = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "confirmation", "\"yes\""),
            pos("a1", "references", "l1"),
            pos("a1", "derived_from", "t9"),
        ],
    ]);
    assert!(
        fired(&wrong_target, REFUSE_RC2),
        "a derivation edge to an unrelated tender must fire RC-2"
    );

    // Mutant control: neutered references must silence all three families.
    assert!(
        neutered_silent(
            "references",
            vec![vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("a1", "references", "l1"),
            ]]
        ),
        "neutered references must silence RC-1..RC-3"
    );
}

// ---- Family RC-3: confirmed rate outside the NTE ceiling -------------------------

#[test]
fn rc3_fires_iff_no_within_nte_fact_exists() {
    // Fired: LINKED case with NO within_nte(a1, l1) fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "confirmation", "\"yes\""),
            pos("a1", "references", "l1"),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_RC3),
        "a rate not proven within the NTE ceiling must fire RC-3: {fired_case}"
    );

    // Clean: within_nte(a1, l1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "confirmation", "\"yes\""),
            pos("a1", "references", "l1"),
            pos("a1", "within_nte", "l1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_RC3),
        "a rate within the NTE ceiling must NOT fire RC-3"
    );

    // Boundary: a NEGATIVE marker is not a positive one — RC-3 still fires.
    let negative_only = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "confirmation", "\"yes\""),
            pos("a1", "references", "l1"),
            pos("a1", "within_nte", "\"no\""),
        ],
    ]);
    assert!(
        fired(&negative_only, REFUSE_RC3),
        "a negative within_nte marker is not a positive one: RC-3 must fire"
    );

    // Mutant control: within_nte is negated in RC-3, so neutering it makes
    // RC-3 fire even on the clean case (proving the real gate discriminates on
    // within_nte rather than firing vacuously).
    let neutered_clean = derive_with_rules(
        neutered_rules("within_nte"),
        [
            edb_marker_facts(),
            vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("a1", "references", "l1"),
                pos("a1", "within_nte", "l1"),
            ],
        ],
    );
    assert!(
        fired(&neutered_clean, REFUSE_RC3),
        "neutered within_nte must flip RC-3 ON even when within_nte(a1, l1) holds: {neutered_clean}"
    );
}

// ---- Stratification: the negation targets must be EDB-only ----------------------

#[test]
fn program_is_stratified() {
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": rate_confirmation_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must evaluate, not refuse: {resp}"
    );
}
