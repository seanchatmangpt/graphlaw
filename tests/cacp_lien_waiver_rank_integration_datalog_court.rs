//! Court: CACP AP-paid lien-waiver -> AR-invoiced RANK-INTEGRATION family —
//! the Vertical-1 gate datalog-rule aspect (lane D3I-T5-6, DoD -3), mirroring
//! the sibling rank-integration court idiom
//! (tests/cacp_subcontract_rank_datalog_court.rs, 0xE140) which mirrors the
//! CACP COI court idiom (tests/cacp_coi_datalog_court.rs, 0xE139), which
//! itself mirrors tests/cacp_datalog_court.rs -> tests/genesis_datalog_court.rs.
//!
//! Family (PROPOSED code 0xE141, next unallocated sense after the sibling
//! rank-integration row 0xE140 and the 0xE13x rows documented in
//! rules/graphlaw/refusal_registry.toml [cacp_binding]; proposed = true,
//! pending operator ratification — no ratified sense is renumbered):
//!
//!   Family R1 (0xE141): refuse_cacp_0xE141_rank_not_derived(I) :-
//!     ar_invoice(I), lien_waiver_ref(I, W), not join_conserved(I, W).
//!   Family R2 (0xE141): refuse_cacp_0xE141_rank_out_of_order(W) :-
//!     ar_invoiced_waiver(W), ar_invoice(I), not precedes(W, I).
//!
//! Semantics (rank-integration over the AP->AR conservation join): the AR
//! invoice's actuation rank is DERIVED from the AP-paid lien waiver through
//! exactly one conserved join edge — (R1) an invoice LINKED to a waiver
//! record whose AP->AR join is NOT conserved (the AR member's pre-state leg
//! is not the AP member's post-state waiver digest) has no lawful derived
//! rank; (R2) a waiver record attached to an invoice issued BEFORE the
//! waiver was received breaks the AP-paid-then-AR-invoiced order, so the
//! rank cannot integrate. Both families carry negation-as-failure over
//! EDB-only predicates (`join_conserved`, `precedes` have no defining
//! clauses), so the program stratifies above stratum 0.
//!
//! Disjointness disclosure (FILE COLLISION / family collision): sibling
//! lanes landed the lien-waiver SHAPE aspect (sjira
//! rules/cacp/cacp_lien_waiver_conservation.shacl.ttl + valid fixture, lane
//! D3I-T5-1), the W1/W2 waiver-payment family (tests/
//! cacp_lien_waiver_datalog_court.rs, 0xE13A, lane D3I-T5-2), and the
//! LW1-LW3 conservation-leg family (tests/
//! cacp_lien_waiver_conservation_datalog_court.rs, 0xE13A, lane D3I-T5-4).
//! This court is the lane-unique RANK-INTEGRATION family (0xE141):
//! R1 is join-conservation derivation (not leg presence — that is LW2/LW3),
//! R2 is AP->AR temporal order (not order between separate admission and
//! dispatch records — that is S2 in 0xE140). Disjoint content.
//!
//! Pinned APIs (same seam as tests/cacp_coi_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the lien-waiver rank-integration family (checked 2026-12-14); the rule
//! text above is the transcription source and the fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the COI/rank courts, forced by
//! the strictly 3-ary `[s, p, o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE141_rank_not_derived";
const REFUSE_R2: &str = "refuse_cacp_0xE141_rank_out_of_order";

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
/// atom targets an EDB-only predicate (`join_conserved`, `precedes` — no
/// defining clauses), so stratification is lawful.
fn lien_waiver_rank_rules() -> Vec<Value> {
    let i = "?i";
    let w = "?w";
    let ww = "?ww";
    vec![
        // Family R1: refuse_cacp_0xE141_rank_not_derived(I) :-
        //   ar_invoice(I), lien_waiver_ref(I, W), not join_conserved(I, W).
        rule(
            pos(i, REFUSE_R1, "\"fired\""),
            vec![
                pos(i, "ar_invoice", "\"yes\""),
                pos(i, "lien_waiver_ref", w),
                neg(i, "join_conserved", w),
            ],
        ),
        // Family R2: refuse_cacp_0xE141_rank_out_of_order(W) :-
        //   ar_invoiced_waiver(W), ar_invoice(I), not precedes(W, I).
        rule(
            pos(ww, REFUSE_R2, "\"fired\""),
            vec![
                pos(ww, "ar_invoiced_waiver", "\"yes\""),
                pos(i, "ar_invoice", "\"yes\""),
                neg(ww, "precedes", i),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&lien_waiver_rank_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the COI/rank courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("ar_invoice", "is", "edb-only"),
        pos("lien_waiver_ref", "is", "edb-only"),
        pos("join_conserved", "is", "edb-only"),
        pos("ar_invoiced_waiver", "is", "edb-only"),
        pos("precedes", "is", "edb-only"),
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
    derive_with_rules(lien_waiver_rank_rules(), facts)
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
    !fired(&resp, REFUSE_R1) && !fired(&resp, REFUSE_R2)
}

// ---- Family R1: linked invoice whose AP->AR join is not conserved --------------

#[test]
fn r1_fires_iff_linked_invoice_lacks_conserved_join() {
    // Fired: invoice linked to a waiver record, NO join_conserved(i1, w1).
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("i1", "ar_invoice", "\"yes\""),
            pos("i1", "lien_waiver_ref", "w1"),
            // NO join_conserved(i1, w1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R1),
        "linked invoice without a conserved join must fire R1: {fired_case}"
    );

    // Clean: join_conserved(i1, w1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("i1", "ar_invoice", "\"yes\""),
            pos("i1", "lien_waiver_ref", "w1"),
            pos("i1", "join_conserved", "w1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R1),
        "linked invoice with a conserved AP->AR join must NOT fire R1"
    );

    // Boundary: the join edge points at an UNRELATED waiver w9 — the join is
    // per-waiver-record, so (i1, w1) remains unconsserved and R1 fires.
    let boundary = derive([
        edb_marker_facts(),
        vec![
            pos("i1", "ar_invoice", "\"yes\""),
            pos("i1", "lien_waiver_ref", "w1"),
            pos("i1", "join_conserved", "w9"),
        ],
    ]);
    assert!(
        fired(&boundary, REFUSE_R1),
        "join edge to an unrelated waiver leaves (i1, w1) unconsserved: R1 fires"
    );

    // Mutant control: neutering lien_waiver_ref silences R1; neutering the
    // negated predicate `join_conserved` on the clean case flips R1 ON.
    assert!(
        neutered_silent(
            "lien_waiver_ref",
            vec![vec![
                pos("i1", "ar_invoice", "\"yes\""),
                pos("i1", "lien_waiver_ref", "w1"),
            ]]
        ),
        "neutered lien_waiver_ref must silence R1"
    );
    let flipped_r1 = derive_with_rules(
        neutered_rules("join_conserved"),
        [
            edb_marker_facts(),
            vec![
                pos("i1", "ar_invoice", "\"yes\""),
                pos("i1", "lien_waiver_ref", "w1"),
                pos("i1", "join_conserved", "w1"),
            ],
        ],
    );
    assert!(
        fired(&flipped_r1, REFUSE_R1),
        "neutered join_conserved on clean case must flip R1 ON: {flipped_r1}"
    );

    // Cross-family disjointness: UNLINKED invoice (no lien_waiver_ref) is
    // R1-silent — the unlinked case is LW1's (0xE13A), not rank-integration's.
    let unlinked = derive([
        edb_marker_facts(),
        vec![
            pos("i1", "ar_invoice", "\"yes\""),
            // no lien_waiver_ref, no join_conserved
        ],
    ]);
    assert!(
        !fired(&unlinked, REFUSE_R1),
        "unlinked invoice must NOT fire R1 (it is LW1 0xE13A's case)"
    );
}

// ---- Family R2: waiver attached to an invoice issued before it was received -----

#[test]
fn r2_fires_iff_waiver_does_not_precede_the_invoice() {
    // Fired: ar_invoiced_waiver + invoice with NO precedes(w1, i1) edge.
    let fired_case = derive([
        edb_meta_facts_for_r2(),
        vec![
            pos("w1", "ar_invoiced_waiver", "\"yes\""),
            pos("i1", "ar_invoice", "\"yes\""),
            // NO precedes(w1, i1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R2),
        "waiver not preceding the invoiced state must fire R2: {fired_case}"
    );

    // Clean: precedes(w1, i1) present -> no fire.
    let clean = derive([
        edb_meta_facts_for_r2(),
        vec![
            pos("w1", "ar_invoiced_waiver", "\"yes\""),
            pos("i1", "ar_invoice", "\"yes\""),
            pos("w1", "precedes", "i1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R2),
        "waiver received before the invoice must NOT fire R2"
    );

    // Boundary: precedes edge points at an UNRELATED invoice i9 — the order
    // join is per-invoice, so (w1, i1) remains unordered and R2 fires.
    let boundary = derive([
        edb_meta_facts_for_r2(),
        vec![
            pos("w1", "ar_invoiced_waiver", "\"yes\""),
            pos("i1", "ar_invoice", "\"yes\""),
            pos("i9", "ar_invoice", "\"yes\""),
            pos("w1", "precedes", "i9"),
        ],
    ]);
    assert!(
        fired(&boundary, REFUSE_R2),
        "precedes to an unrelated invoice leaves (w1, i1) unordered: R2 fires"
    );

    // Mutant control: neutering ar_invoiced_waiver silences R2; neutering the
    // negated predicate `precedes` on the clean case flips R2 ON.
    assert!(
        neutered_silent(
            "ar_invoiced_waiver",
            vec![vec![
                pos("w1", "ar_invoiced_waiver", "\"yes\""),
                pos("i1", "ar_invoice", "\"yes\""),
            ]]
        ),
        "neutered ar_invoiced_waiver must silence R2"
    );
    let flipped_r2 = derive_with_rules(
        neutered_rules("precedes"),
        [
            edb_meta_facts_for_r2(),
            vec![
                pos("w1", "ar_invoiced_waiver", "\"yes\""),
                pos("i1", "ar_invoice", "\"yes\""),
                pos("w1", "precedes", "i1"),
            ],
        ],
    );
    assert!(
        fired(&flipped_r2, REFUSE_R2),
        "neutered precedes on clean case must flip R2 ON: {flipped_r2}"
    );

    // Cross-family disjointness: a waiver NOT attached to an invoice
    // (no ar_invoiced_waiver marker) is R2-silent — an AP-paid waiver with no
    // AR consequence is W1/LW-family ground, not rank-integration's.
    let not_invoiced_waiver = derive([
        edb_meta_facts_for_r2(),
        vec![
            pos("i1", "ar_invoice", "\"yes\""),
            // no ar_invoiced_waiver fact at all
        ],
    ]);
    assert!(
        !fired(&not_invoiced_waiver, REFUSE_R2),
        "waiver with no AR-invoiced attachment must NOT fire R2 (W/LW-family ground)"
    );
}

/// R2's marker set extends the shared EDB markers with the
/// `ar_invoiced_waiver` target (kept separate so the shared set stays exact).
fn edb_meta_facts_for_r2() -> Vec<Value> {
    vec![
        pos("ar_invoice", "is", "edb-only"),
        pos("ar_invoiced_waiver", "is", "edb-only"),
        pos("precedes", "is", "edb-only"),
    ]
}

// ---- Cross-family: the RED WITNESS facts refuse on every family -----------------

#[test]
fn red_witness_facts_fire_the_families() {
    // The on-disk red witness shape (sjira rules/cacp/fixtures/
    // cacp_lien_waiver_conservation_valid.ttl's documented inverse, the
    // RED pair T5-1 owes): an invoice linked to a waiver record with no
    // conserved join AND issued before the waiver was received. As facts:
    // ar_invoice i1 + lien_waiver_ref(i1, w1), no join_conserved, no
    // precedes — both families fire.
    let resp = derive([
        [edb_marker_facts(), edb_meta_facts_for_r2()].concat(),
        vec![
            pos("i1", "ar_invoice", "\"yes\""),
            pos("i1", "lien_waiver_ref", "w1"),
            pos("w1", "ar_invoiced_waiver", "\"yes\""),
            // no join_conserved(i1, w1), no precedes(w1, i1)
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_R1) && fired(&resp, REFUSE_R2),
        "the red-witness facts must fire R1 and R2: {resp}"
    );
}

// ---- Stratification: the program must stratify (datalog_strata seam) -----------

#[test]
fn program_stratifies_above_stratum_zero() {
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": lien_waiver_rank_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must evaluate, not refuse: {resp}"
    );
    // Negation-as-failure over EDB-only predicates: the program stratifies.
    assert_ne!(
        resp["stratifiable"], false,
        "rank-integration program must be stratifiable: {resp}"
    );
}
