//! Court: CACP pre-dispatch SUBCONTRACT admission with RANK-INTEGRATION family
//! — the Vertical-1 gate datalog-rule aspect (lane D3I-T2-6), mirroring the
//! sibling COI court idiom (tests/cacp_coi_datalog_court.rs, which itself
//! mirrors tests/cacp_datalog_court.rs -> tests/genesis_datalog_court.rs).
//!
//! Family (PROPOSED code 0xE140, next unallocated sense after the sibling
//! rows 0xE130..0xE138 documented in rules/graphlaw/refusal_registry.toml
//! [cacp_binding] and the COI sibling 0xE139; proposed = true, pending
//! operator ratification — no ratified sense is renumbered):
//!
//!   Family S1 (0xE140): refuse_cacp_0xE140_dispatch_without_subcontract(D) :-
//!     dispatch(D), not has_subcontract(D, "yes").
//!   Family S2 (0xE140): refuse_cacp_0xE140_subcontract_out_of_order(A) :-
//!     subcontract(A), dispatch(D), not precedes(A, D).
//!   Family S3 (0xE140): refuse_cacp_0xE140_rank_not_derived(A) :-
//!     subcontract(A), references(A, D), not derived_from(A, D).
//!
//! Semantics: a delegated dispatch is lawful to actuate only after a
//! preceding subcontract admission whose rank is DERIVED from the delegating
//! dispatch through exactly one prov:wasDerivedFrom edge. S1 is
//! negation-as-failure over the EDB-only `has_subcontract`; S2 over the
//! EDB-only `precedes`; S3 requires the LINKED case (`references(A, D)`)
//! with a negated derivation edge — the rank-integration law.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the subcontract/rank family — no `*subcontract*.dl` exists under
//! /Users/sac/sjira/rules (checked 2026-12-14); the rule text above is the
//! transcription source and the fire-iff + neutered-predicate mutant controls
//! carry the non-vacuity burden. Documented rewrites (same house rules as the
//! COI/IFR courts, forced by the strictly 3-ary `[s, p, o]` atom form — see
//! `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: sibling lane D3I-T2-x landed the 0xE13A
//! subcontract-before-dispatch ORDERING family (sjira
//! rules/cacp/cacp_subcontract.shacl.ttl + fixtures
//! cacp_subcontract{,_red_witness}.ttl); this court is the lane-unique
//! RANK-INTEGRATION family (0xE140), disjoint content.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_S1: &str = "refuse_cacp_0xE140_dispatch_without_subcontract";
const REFUSE_S2: &str = "refuse_cacp_0xE140_subcontract_out_of_order";
const REFUSE_S3: &str = "refuse_cacp_0xE140_rank_not_derived";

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

/// The rank-integration program (dispatch text, family order). Every negated
/// atom targets an EDB-only predicate (`has_subcontract`, `precedes`,
/// `derived_from` — no defining clauses), so stratification is lawful.
fn subcontract_rank_rules() -> Vec<Value> {
    let d = "?d";
    let a = "?a";
    let dd = "?dd";
    vec![
        // Family S1: refuse_cacp_0xE140_dispatch_without_subcontract(D) :-
        //   dispatch(D), not has_subcontract(D, "yes").
        rule(
            pos(d, REFUSE_S1, "\"fired\""),
            vec![
                pos(d, "dispatch", "\"yes\""),
                neg(d, "has_subcontract", "\"yes\""),
            ],
        ),
        // Family S2: refuse_cacp_0xE140_subcontract_out_of_order(A) :-
        //   subcontract(A), dispatch(DD), not precedes(A, DD).
        rule(
            pos(a, REFUSE_S2, "\"fired\""),
            vec![
                pos(a, "subcontract", "\"yes\""),
                pos(dd, "dispatch", "\"yes\""),
                neg(a, "precedes", dd),
            ],
        ),
        // Family S3: refuse_cacp_0xE140_rank_not_derived(A) :-
        //   subcontract(A), references(A, DD), not derived_from(A, DD).
        rule(
            pos(a, REFUSE_S3, "\"fired\""),
            vec![
                pos(a, "subcontract", "\"yes\""),
                pos(a, "references", dd),
                neg(a, "derived_from", dd),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&subcontract_rank_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the COI court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("has_subcontract", "is", "edb-only"),
        pos("precedes", "is", "edb-only"),
        pos("derived_from", "is", "edb-only"),
        pos("references", "is", "edb-only"),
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
    derive_with_rules(subcontract_rank_rules(), facts)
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
    !fired(&resp, REFUSE_S1) && !fired(&resp, REFUSE_S2) && !fired(&resp, REFUSE_S3)
}

// ---- Family S1: dispatch without a preceding subcontract -----------------------

#[test]
fn s1_fires_iff_no_subcontract_fact_exists() {
    // Fired: dispatch with NO has_subcontract fact.
    let fired_case = derive([edb_marker_facts(), vec![pos("d1", "dispatch", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_S1),
        "dispatch without a subcontract must fire S1; derived: {}",
        fired_case
    );

    // Clean: has_subcontract(d1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "has_subcontract", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_S1),
        "dispatch with a preceding subcontract must NOT fire S1"
    );

    // Boundary: only a NEGATIVE marker present — negation-as-failure over the
    // EDB means the positive fact is absent, so S1 fires.
    let fired_negative_only = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "has_subcontract", "\"no\""),
        ],
    ]);
    assert!(
        fired(&fired_negative_only, REFUSE_S1),
        "a negative marker is not a positive one: S1 must still fire"
    );

    // Mutant control: neutered dispatch must silence all three families.
    assert!(
        neutered_silent("dispatch", vec![vec![pos("d1", "dispatch", "\"yes\""),]]),
        "neutered dispatch must silence S1..S3"
    );
}

// ---- Family S2: subcontract not preceding the dispatch --------------------------

#[test]
fn s2_fires_iff_admission_does_not_precede_the_dispatch() {
    // Fired: admission + dispatch with NO precedes(a1, d1) edge.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "subcontract", "\"yes\""),
            pos("d1", "dispatch", "\"yes\""),
            // NO precedes(a1, d1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_S2),
        "admission that does not precede the dispatch must fire S2: {fired_case}"
    );

    // Clean: precedes(a1, d1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "subcontract", "\"yes\""),
            pos("d1", "dispatch", "\"yes\""),
            pos("a1", "precedes", "d1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_S2),
        "preceding admission must NOT fire S2"
    );

    // Boundary: precedes edge points at an UNRELATED dispatch d9 — S2 fires
    // for the (a1, d1) pair because the precedes join is per-dispatch.
    let boundary = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "subcontract", "\"yes\""),
            pos("d1", "dispatch", "\"yes\""),
            pos("d9", "dispatch", "\"yes\""),
            pos("a1", "precedes", "d9"),
        ],
    ]);
    assert!(
        fired(&boundary, REFUSE_S2),
        "precedes to an unrelated dispatch leaves (a1, d1) unordered: S2 fires"
    );

    // Mutant control: precedes is negated in S2, so neutering it flips S2 ON
    // even when precedes(a1, d1) holds (proving the gate discriminates).
    let neutered_clean = derive_with_rules(
        neutered_rules("precedes"),
        vec![vec![
            pos("a1", "subcontract", "\"yes\""),
            pos("d1", "dispatch", "\"yes\""),
            pos("a1", "precedes", "d1"),
        ]],
    );
    assert!(
        fired(&neutered_clean, REFUSE_S2),
        "neutered precedes must flip S2 ON even when precedes(a1, d1) holds: {neutered_clean}"
    );
}

// ---- Family S3: linked admission missing the wasDerivedFrom rank edge ----------

#[test]
fn s3_fires_iff_linked_admission_lacks_derivation_edge() {
    // Fired: references(a1, d1) present, NO derived_from(a1, d1).
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "subcontract", "\"yes\""),
            pos("a1", "references", "d1"),
            // NO derived_from(a1, d1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_S3),
        "linked admission without derivation edge must fire S3: {fired_case}"
    );

    // Clean: references + derived_from both present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "subcontract", "\"yes\""),
            pos("a1", "references", "d1"),
            pos("a1", "derived_from", "d1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_S3),
        "linked + derived admission must NOT fire S3"
    );

    // Boundary: unlinked admission (no references edge) is S3-silent — S3 is
    // the LINKED-case law; the unlinked case is SR-03/S2's.
    let unlinked = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "subcontract", "\"yes\""),
            // no references, no derived_from
        ],
    ]);
    assert!(
        !fired(&unlinked, REFUSE_S3),
        "unlinked admission must NOT fire S3 (it is SR-03's case)"
    );

    // Mutant control: derived_from is negated in S3, so neutering it flips S3 ON
    // even when derived_from(a1, d1) holds (proving the gate discriminates).
    let neutered_clean = derive_with_rules(
        neutered_rules("derived_from"),
        vec![vec![
            pos("a1", "subcontract", "\"yes\""),
            pos("a1", "references", "d1"),
            pos("a1", "derived_from", "d1"),
        ]],
    );
    assert!(
        fired(&neutered_clean, REFUSE_S3),
        "neutered derived_from must flip S3 ON even when derived_from(a1, d1) holds: {neutered_clean}"
    );
}

// ---- Cross-family: the RED WITNESS facts refuse on every family -----------------

#[test]
fn red_witness_facts_fire_the_families() {
    // The on-disk red witness (sjira rules/cacp/fixtures/
    // cacp_subcontract_rank_red_witness.ttl) carries R1-R4: an unlinked,
    // plaintext, underived admission plus an orphan dispatch. As facts this
    // is: subcontract a1 with no references, no derived_from, no precedes,
    // and dispatch d1 with no has_subcontract — all three families fire.
    // S3 is the linked-case law, so references(a1, d1) is included with
    // derived_from(a1, d1) absent.
    let resp = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "subcontract", "\"yes\""),
            pos("a1", "references", "d1"),
            pos("d1", "dispatch", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_S1) && fired(&resp, REFUSE_S2) && fired(&resp, REFUSE_S3),
        "the red-witness facts must fire S1..S3: {resp}"
    );
}
