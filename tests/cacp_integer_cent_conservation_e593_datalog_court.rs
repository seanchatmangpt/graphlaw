//! Court: CACP VERTICAL-2 NON-CUSTODIAL GATE — band "0xE593 integer cent
//! conservation", aspect "datalog-rule" (lane D4I-RAIL3-2, DoD -4), mirroring
//! the sibling 0xE592 pooled-custody court idiom (tests/
//! cacp_pooled_custody_e592_datalog_court.rs <- tests/
//! cacp_cargo_chain_of_custody_datalog_court.rs <- tests/cacp_datalog_court.rs).
//!
//! The 0xE593 sense is ALREADY RATIFIED: 0xE593 INTEGER_CENT_CONSERVATION_FAIL,
//! owner = sjira, status = "active", spec = P28-SIL v3.0 (sjira rules/graphlaw/
//! refusal_registry.toml, P28-SIL v3.0 Sovereign Stewardship CPA Verifier
//! Refusals 0xE591-0xE597 band). No PROPOSED allocation, no registry edit, no
//! renumbering — the registry row is the sense source and is read, not
//! written, by this lane.
//!
//! Family (the Vertical-2 non-custodial gate, datalog-rule aspect):
//!
//!   R1 (0xE593): refuse_cacp_0xE593_parent_total_mismatch(T) :-
//!     settlement_batch(T), not conserved(T, "yes").
//!   R2 (0xE593): refuse_cacp_0xE593_child_orphan(C) :-
//!     child_line(C), not attributed_to_batch(C, "yes").
//!   R3 (0xE593): refuse_cacp_0xE593_child_double_count(C) :-
//!     child_line(C), counted_once(C, "yes"), not ledger_single_count(C, "yes").
//!
//! Semantics: a settlement batch is lawful only when its integer-cent total
//! is conserved across its child lines (R1: negation-as-failure over the
//! EDB-only conserved marker — any unconserved batch is 0xE593); every child
//! line must be attributed to exactly one batch (R2); and a line asserted
//! counted_once must carry the ledger's single-count marker or it is being
//! double-counted (R3). Firing any refuse head is the 0xE593 refusal.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the integer-cent-conservation family — no 0xE593 fixture exists under
//! /Users/sac/sjira/rules (checked 2026-12-14); the rule text above is the
//! transcription source and the fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden. Documented rewrites (same house
//! rules as the sibling courts, forced by the strictly 3-ary `[s, p, o]`
//! atom form — see `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: this court is the lane-unique 0xE593
//! integer-cent-conservation family; the 0xE592 pooled-custody sibling is a
//! disjoint lane's file and is not touched here.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE593_parent_total_mismatch";
const REFUSE_R2: &str = "refuse_cacp_0xE593_child_orphan";
const REFUSE_R3: &str = "refuse_cacp_0xE593_child_double_count";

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

/// The integer-cent-conservation program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate (`conserved`,
/// `attributed_to_batch`, `ledger_single_count` — no defining clauses), so
/// stratification is lawful.
fn conservation_rules() -> Vec<Value> {
    let t = "?t";
    let c = "?c";
    vec![
        // R1: refuse_cacp_0xE593_parent_total_mismatch(T) :-
        //   settlement_batch(T), not conserved(T, "yes").
        rule(
            pos(t, REFUSE_R1, "\"fired\""),
            vec![
                pos(t, "settlement_batch", "\"yes\""),
                neg(t, "conserved", "\"yes\""),
            ],
        ),
        // R2: refuse_cacp_0xE593_child_orphan(C) :-
        //   child_line(C), not attributed_to_batch(C, "yes").
        rule(
            pos(c, REFUSE_R2, "\"fired\""),
            vec![
                pos(c, "child_line", "\"yes\""),
                neg(c, "attributed_to_batch", "\"yes\""),
            ],
        ),
        // R3: refuse_cacp_0xE593_child_double_count(C) :-
        //   child_line(C), counted_once(C, "yes"),
        //   not ledger_single_count(C, "yes").
        rule(
            pos(c, REFUSE_R3, "\"fired\""),
            vec![
                pos(c, "child_line", "\"yes\""),
                pos(c, "counted_once", "\"yes\""),
                neg(c, "ledger_single_count", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&conservation_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("conserved", "is", "edb-only"),
        pos("attributed_to_batch", "is", "edb-only"),
        pos("ledger_single_count", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the conservation program over `facts`; return derived facts.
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
    derive_with_rules(conservation_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// produce the flipped verdict required by each test — proving each family's
/// fire is carried by the transcribed body, not by vacuous negation-as-failure.
fn neutered_fires_family(predicate: &str, facts: Vec<Vec<Value>>, refuse: &str) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    fired(&resp, refuse)
}

// ---- Family R1: settlement batch whose integer-cent total is not conserved -----

#[test]
fn r1_fires_iff_batch_lacks_conservation_marker() {
    // Fired: settlement batch with NO conserved fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("b1", "settlement_batch", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R1),
        "settlement batch without a conserved marker must fire R1; derived: {fired_case}"
    );

    // Clean: conserved(b1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "settlement_batch", "\"yes\""),
            pos("b1", "conserved", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R1),
        "conserved settlement batch must NOT fire R1; derived: {clean}"
    );

    // Non-vacuity: neutering conserved must flip the clean case to fired
    // (the fire is carried by the body atom, not vacuous negation).
    assert!(
        neutered_fires_family(
            "conserved",
            vec![
                vec![pos("b1", "settlement_batch", "\"yes\"")],
                vec![pos("b1", "conserved", "\"yes\"")],
            ],
            REFUSE_R1,
        ),
        "neutered conserved must make the conserved batch fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering settlement_batch must silence the family
    // (no vacuous fire from negation alone).
    let silent = derive_with_rules(neutered_rules("settlement_batch"), [edb_marker_facts()]);
    assert!(
        !fired(&silent, REFUSE_R1),
        "neutered settlement_batch body atom must silence R1 (no vacuous fire)"
    );
}

// ---- Family R2: child line attributed to no batch ------------------------------

#[test]
fn r2_fires_iff_child_line_unattributed() {
    // Fired: child line with NO attributed_to_batch fact.
    let fired_case = derive([edb_marker_facts(), vec![pos("c1", "child_line", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_R2),
        "unattributed child line must fire R2; derived: {fired_case}"
    );

    // Clean: attributed_to_batch(c1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "child_line", "\"yes\""),
            pos("c1", "attributed_to_batch", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R2),
        "attributed child line must NOT fire R2; derived: {clean}"
    );

    // Non-vacuity: neutering attributed_to_batch must flip the clean case.
    assert!(
        neutered_fires_family(
            "attributed_to_batch",
            vec![
                vec![pos("c1", "child_line", "\"yes\"")],
                vec![pos("c1", "attributed_to_batch", "\"yes\"")],
            ],
            REFUSE_R2,
        ),
        "neutered attributed_to_batch must make the attributed line fire R2 (mutation kill)"
    );
}

// ---- Family R3: child line asserted counted_once but not ledger-single-counted -

#[test]
fn r3_fires_iff_counted_once_line_lacks_ledger_marker() {
    // Fired: counted_once child line with NO ledger_single_count fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("c2", "child_line", "\"yes\""),
            pos("c2", "counted_once", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R3),
        "counted_once line without a ledger single-count marker must fire R3; derived: {fired_case}"
    );

    // Clean: ledger_single_count(c2) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("c2", "child_line", "\"yes\""),
            pos("c2", "counted_once", "\"yes\""),
            pos("c2", "ledger_single_count", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R3),
        "ledger-single-counted line must NOT fire R3; derived: {clean}"
    );

    // A child line NOT asserted counted_once must not fire R3 even with no
    // ledger marker (the counted_once body atom is load-bearing).
    let not_counted = derive([edb_marker_facts(), vec![pos("c3", "child_line", "\"yes\"")]]);
    assert!(
        !fired(&not_counted, REFUSE_R3),
        "line without counted_once must not fire R3; derived: {not_counted}"
    );

    // Non-vacuity: neutering ledger_single_count must flip the clean case.
    assert!(
        neutered_fires_family(
            "ledger_single_count",
            vec![
                vec![pos("c2", "child_line", "\"yes\"")],
                vec![pos("c2", "counted_once", "\"yes\"")],
                vec![pos("c2", "ledger_single_count", "\"yes\"")],
            ],
            REFUSE_R3,
        ),
        "neutered ledger_single_count must make the counted line fire R3 (mutation kill)"
    );

    // Non-vacuity: neutering counted_once must silence the fired_case.
    let silent = derive_with_rules(
        neutered_rules("counted_once"),
        [
            edb_marker_facts(),
            vec![
                pos("c2", "child_line", "\"yes\""),
                pos("c2", "counted_once", "\"yes\""),
            ],
        ],
    );
    assert!(
        !fired(&silent, REFUSE_R3),
        "neutered counted_once body atom must silence R3 (no vacuous fire)"
    );
}

// ---- Cross-family independence ------------------------------------------------------

#[test]
fn families_fire_independently() {
    // A conserved batch, attributed single-counted lines: the ONLY fire in
    // this whole-estate scenario must be none — every family clean at once.
    let all_clean = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "settlement_batch", "\"yes\""),
            pos("b1", "conserved", "\"yes\""),
            pos("c1", "child_line", "\"yes\""),
            pos("c1", "attributed_to_batch", "\"yes\""),
            pos("c1", "counted_once", "\"yes\""),
            pos("c1", "ledger_single_count", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&all_clean, REFUSE_R1)
            && !fired(&all_clean, REFUSE_R2)
            && !fired(&all_clean, REFUSE_R3),
        "fully clean estate must not fire any 0xE593 family; derived: {all_clean}"
    );

    // A single unconserved batch must fire R1 EXACTLY (R2/R3 silent — no
    // child lines exist in this scenario).
    let batch_only = derive([
        edb_marker_facts(),
        vec![pos("b9", "settlement_batch", "\"yes\"")],
    ]);
    assert!(
        fired(&batch_only, REFUSE_R1)
            && !fired(&batch_only, REFUSE_R2)
            && !fired(&batch_only, REFUSE_R3),
        "batch-only violation must fire R1 exactly; derived: {batch_only}"
    );
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_conservation_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful. The strata check is invoked
    // through the same dispatch as the sibling courts; the marker facts
    // enumerate the EDB-only predicates.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": conservation_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only conservation family: {resp}"
    );
}
