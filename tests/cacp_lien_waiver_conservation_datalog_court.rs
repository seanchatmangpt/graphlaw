//! Court: CACP AP-paid lien-waiver -> AR-invoiced conservation family —
//! the Vertical-1 gate datalog-rule aspect (lane D3I-T5-4), mirroring the
//! CACP COI court idiom (tests/cacp_coi_datalog_court.rs, which itself
//! mirrors tests/genesis_datalog_court.rs).
//!
//! Family (PROPOSED code 0xE13A, band 0xE130-0xE13F documented as
//! unallocated space in rules/graphlaw/refusal_registry.toml
//! [cacp_binding]; proposed = true, pending operator ratification — the
//! sibling rows 0xE130..0xE139 follow the same convention and are NOT
//! renumbered):
//!
//!   Family LW1 (0xE13A): refuse_cacp_0xE13A_lien_waiver_missing(I) :-
//!     ar_invoice(I), not has_lien_waiver(I, "yes").
//!   Family LW2 (0xE13A): refuse_cacp_0xE13A_ap_leg_missing(I) :-
//!     ar_invoice(I), lien_waiver_ref(I, W), not ap_paid(W, "yes").
//!   Family LW3 (0xE13A): refuse_cacp_0xE13A_ar_leg_missing(I) :-
//!     ar_invoice(I), lien_waiver_ref(I, W), not ar_invoiced(W, "yes").
//!
//! Semantics: an AR invoice is lawful to actuate only when the AP-paid
//! lien waiver received for the same work is CONSERVED onto it — (LW1) a
//! lien-waiver linkage exists, (LW2) the linked waiver record carries the
//! AP-paid pre-state leg, (LW3) it carries the AR-invoiced post-state leg.
//! LW2/LW3 carry negation-as-failure over EDB-only predicates
//! (`ap_paid`, `ar_invoiced` have no defining clauses), so the program
//! stratifies above stratum 0.
//!
//! Pinned APIs (same seam as tests/cacp_coi_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the lien-waiver family (checked 2026-12-14); the rule text above is the
//! transcription source and the fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden. Documented rewrites (same house
//! rules as the COI court, forced by the strictly 3-ary `[s,p,o]` atom
//! form — see `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure `not ap_paid(W, "yes")` stays as a negated atom
//!   over an EDB-only predicate (no defining clauses) — the genesis/cacp
//!   idiom.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE13A_LIEN_WAIVER: &str = "refuse_cacp_0xE13A_lien_waiver_missing";
const REFUSE_0xE13A_AP_LEG: &str = "refuse_cacp_0xE13A_ap_leg_missing";
const REFUSE_0xE13A_AR_LEG: &str = "refuse_cacp_0xE13A_ar_leg_missing";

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

/// The lien-waiver conservation program (dispatch text, family order). The
/// negated atoms in LW2/LW3 target EDB-only predicates (`ap_paid`,
/// `ar_invoiced` — no defining clauses), so stratification is lawful.
fn lien_waiver_rules() -> Vec<Value> {
    let i = "?i";
    let w = "?w";
    vec![
        // Family LW1 (0xE13A): refuse_cacp_0xE13A_lien_waiver_missing(I) :-
        //   ar_invoice(I), not has_lien_waiver(I, "yes").
        rule(
            pos(i, REFUSE_0xE13A_LIEN_WAIVER, "\"fired\""),
            vec![
                pos(i, "ar_invoice", "\"yes\""),
                neg(i, "has_lien_waiver", "\"yes\""),
            ],
        ),
        // Family LW2 (0xE13A): refuse_cacp_0xE13A_ap_leg_missing(I) :-
        //   ar_invoice(I), lien_waiver_ref(I, W), not ap_paid(W, "yes").
        rule(
            pos(i, REFUSE_0xE13A_AP_LEG, "\"fired\""),
            vec![
                pos(i, "ar_invoice", "\"yes\""),
                pos(i, "lien_waiver_ref", w),
                neg(w, "ap_paid", "\"yes\""),
            ],
        ),
        // Family LW3 (0xE13A): refuse_cacp_0xE13A_ar_leg_missing(I) :-
        //   ar_invoice(I), lien_waiver_ref(I, W), not ar_invoiced(W, "yes").
        rule(
            pos(i, REFUSE_0xE13A_AR_LEG, "\"fired\""),
            vec![
                pos(i, "ar_invoice", "\"yes\""),
                pos(i, "lien_waiver_ref", w),
                neg(w, "ar_invoiced", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&lien_waiver_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the comparison predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the COI court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("has_lien_waiver", "is", "edb-only"),
        pos("lien_waiver_ref", "is", "edb-only"),
        pos("ap_paid", "is", "edb-only"),
        pos("ar_invoiced", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_lien_waiver_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": lien_waiver_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_0xE13A_LIEN_WAIVER,
        REFUSE_0xE13A_AP_LEG,
        REFUSE_0xE13A_AR_LEG,
    ] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(
        max >= 1,
        "LW2/LW3 negation-carrying program needs strata above 0"
    );
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the lien-waiver program over `facts`; return the derived facts
/// response.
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
    derive_with_rules(lien_waiver_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

// ---- Family LW1: missing lien-waiver linkage ------------------------------------

#[test]
fn lw1_fires_iff_no_lien_waiver_linkage_exists() {
    // Fired case: ar_invoice with NO has_lien_waiver fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("inv1", "ar_invoice", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE13A_LIEN_WAIVER),
        "an invoice with no lien-waiver linkage must fire 0xE13A; derived: {fired_case}"
    );

    // Boundary: with the linkage present, LW1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("inv1", "ar_invoice", "\"yes\""),
            pos("inv1", "has_lien_waiver", "\"yes\""),
            pos("inv1", "lien_waiver_ref", "\"waiver/w1\""),
            pos("\"waiver/w1\"", "ap_paid", "\"yes\""),
            pos("\"waiver/w1\"", "ar_invoiced", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE13A_LIEN_WAIVER),
        "a linked invoice must NOT fire LW1: {clean}"
    );

    // Non-vacuity: neutering has_lien_waiver makes the linked case FIRE
    // (negation-as-failure over the renamed predicate succeeds) — the mutant flips.
    let resp = derive_with_rules(
        neutered_rules("has_lien_waiver"),
        vec![
            edb_marker_facts(),
            vec![
                pos("inv1", "ar_invoice", "\"yes\""),
                pos("inv1", "has_lien_waiver", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&resp, REFUSE_0xE13A_LIEN_WAIVER),
        "neutered has_lien_waiver must fire LW1 on the linked case (flip): {resp}"
    );
}

// ---- Family LW2: waiver without the AP-paid leg ---------------------------------

#[test]
fn lw2_fires_iff_linked_waiver_lacks_the_ap_paid_leg() {
    // Fired case: waiver w1 linked but never marked ap_paid.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("inv1", "ar_invoice", "\"yes\""),
            pos("inv1", "has_lien_waiver", "\"yes\""),
            pos("inv1", "lien_waiver_ref", "\"waiver/w1\""),
            pos("\"waiver/w1\"", "ar_invoiced", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE13A_AP_LEG),
        "a linked waiver without the AP-paid leg must fire 0xE13A; derived: {fired_case}"
    );

    // Boundary: ap_paid present -> LW2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("inv1", "ar_invoice", "\"yes\""),
            pos("inv1", "lien_waiver_ref", "\"waiver/w1\""),
            pos("\"waiver/w1\"", "ap_paid", "\"yes\""),
            pos("\"waiver/w1\"", "ar_invoiced", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE13A_AP_LEG),
        "a fully-legged waiver must NOT fire LW2: {clean}"
    );

    // Non-vacuity: neutering ap_paid must make the clean case FIRE (the leg
    // is unreadable, so conservation is unprovable) — the mutant flips.
    let resp = derive_with_rules(
        neutered_rules("ap_paid"),
        vec![
            edb_marker_facts(),
            vec![
                pos("inv1", "ar_invoice", "\"yes\""),
                pos("inv1", "lien_waiver_ref", "\"waiver/w1\""),
                pos("\"waiver/w1\"", "ap_paid", "\"yes\""),
                pos("\"waiver/w1\"", "ar_invoiced", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&resp, REFUSE_0xE13A_AP_LEG),
        "neutered ap_paid must fire LW2 on the clean case (flip): {resp}"
    );
}

// ---- Family LW3: waiver without the AR-invoiced leg ------------------------------

#[test]
fn lw3_fires_iff_linked_waiver_lacks_the_ar_invoiced_leg() {
    // Fired case: waiver w1 linked but never marked ar_invoiced.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("inv1", "ar_invoice", "\"yes\""),
            pos("inv1", "lien_waiver_ref", "\"waiver/w1\""),
            pos("\"waiver/w1\"", "ap_paid", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE13A_AR_LEG),
        "a linked waiver without the AR-invoiced leg must fire 0xE13A; derived: {fired_case}"
    );

    // Boundary: ar_invoiced present -> LW3 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("inv1", "ar_invoice", "\"yes\""),
            pos("inv1", "lien_waiver_ref", "\"waiver/w1\""),
            pos("\"waiver/w1\"", "ap_paid", "\"yes\""),
            pos("\"waiver/w1\"", "ar_invoiced", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE13A_AR_LEG),
        "a fully-legged waiver must NOT fire LW3: {clean}"
    );

    // Non-vacuity: neutering ar_invoiced must make the clean case FIRE.
    let resp = derive_with_rules(
        neutered_rules("ar_invoiced"),
        vec![
            edb_marker_facts(),
            vec![
                pos("inv1", "ar_invoice", "\"yes\""),
                pos("inv1", "lien_waiver_ref", "\"waiver/w1\""),
                pos("\"waiver/w1\"", "ap_paid", "\"yes\""),
                pos("\"waiver/w1\"", "ar_invoiced", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&resp, REFUSE_0xE13A_AR_LEG),
        "neutered ar_invoiced must fire LW3 on the clean case (flip): {resp}"
    );
}

// ---- Cross-family: one unlegged waiver refuses via BOTH leg families --------------

#[test]
fn unlegged_waiver_is_refused_by_both_leg_families() {
    let resp = derive([
        edb_marker_facts(),
        vec![
            pos("inv1", "ar_invoice", "\"yes\""),
            pos("inv1", "has_lien_waiver", "\"yes\""),
            pos("inv1", "lien_waiver_ref", "\"waiver/w1\""),
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_0xE13A_AP_LEG) && fired(&resp, REFUSE_0xE13A_AR_LEG),
        "a waiver with neither leg must be refused by LW2 AND LW3: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_0xE13A_LIEN_WAIVER),
        "LW1 must stay silent when the linkage itself exists: {resp}"
    );
}
