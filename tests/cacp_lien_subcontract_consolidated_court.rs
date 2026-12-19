//! Consolidated CACP lien-waiver & subcontract datalog courts.
//!
//! Merged from:
//! - `cacp_lien_waiver_conservation_datalog_court.rs` (0xE13A, lane D3I-T5-4)
//! - `cacp_lien_waiver_datalog_court.rs` (0xE13A, lane D3I-T5-2)
//! - `cacp_lien_waiver_rank_integration_datalog_court.rs` (0xE141, lane D3I-T5-6)
//! - `cacp_subcontract_before_dispatch_e138_datalog_court.rs` (0xE138, lane D3I-DEEP2)
//! - `cacp_subcontract_datalog_court.rs` (0xE13A, lane D3I-T2-2)
//! - `cacp_subcontract_rank_datalog_court.rs` (0xE140, lane D3I-T2-6)

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared ABI JSON rule/fact vocabulary & evaluation seam -------------------

/// Positive atom `[s, p, o]`.
fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

/// Negated atom `{"not": [s, p, o]}`.
fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// Datalog rule `{"head": head, "body": body}`.
fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

/// Neuter one predicate across `rules` (mutant control: rename a body predicate
/// so no body atom can match the injected facts).
fn neuter_rules(rules: &[Value], predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(rules).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// Evaluate `rules` over `facts` via `datalog_evidence`; return derived facts.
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

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

fn assert_stratified_above_zero(rules: Vec<Value>, refuses: &[&str]) {
    let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in refuses {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ==============================================================================
// 1. Lien-waiver conservation (0xE13A, lane D3I-T5-4)
// ==============================================================================

mod lien_waiver_conservation {
    //! Court: CACP AP-paid lien-waiver -> AR-invoiced conservation family (0xE13A, lane D3I-T5-4).
    //!   LW1: refuse_cacp_0xE13A_lien_waiver_missing(I) :- ar_invoice(I), not has_lien_waiver(I, "yes").
    //!   LW2: refuse_cacp_0xE13A_ap_leg_missing(I) :- ar_invoice(I), lien_waiver_ref(I, W), not ap_paid(W, "yes").
    //!   LW3: refuse_cacp_0xE13A_ar_leg_missing(I) :- ar_invoice(I), lien_waiver_ref(I, W), not ar_invoiced(W, "yes").

    use super::*;

    const REFUSE_0xE13A_LIEN_WAIVER: &str = "refuse_cacp_0xE13A_lien_waiver_missing";
    const REFUSE_0xE13A_AP_LEG: &str = "refuse_cacp_0xE13A_ap_leg_missing";
    const REFUSE_0xE13A_AR_LEG: &str = "refuse_cacp_0xE13A_ar_leg_missing";

    fn lien_waiver_rules() -> Vec<Value> {
        let i = "?i";
        let w = "?w";
        vec![
            rule(
                pos(i, REFUSE_0xE13A_LIEN_WAIVER, "\"fired\""),
                vec![
                    pos(i, "ar_invoice", "\"yes\""),
                    neg(i, "has_lien_waiver", "\"yes\""),
                ],
            ),
            rule(
                pos(i, REFUSE_0xE13A_AP_LEG, "\"fired\""),
                vec![
                    pos(i, "ar_invoice", "\"yes\""),
                    pos(i, "lien_waiver_ref", w),
                    neg(w, "ap_paid", "\"yes\""),
                ],
            ),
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

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&lien_waiver_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("has_lien_waiver", "is", "edb-only"),
            pos("lien_waiver_ref", "is", "edb-only"),
            pos("ap_paid", "is", "edb-only"),
            pos("ar_invoiced", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(lien_waiver_rules(), facts)
    }

    #[test]
    fn strata_check_succeeds_over_the_lien_waiver_program() {
        assert_stratified_above_zero(
            lien_waiver_rules(),
            &[
                REFUSE_0xE13A_LIEN_WAIVER,
                REFUSE_0xE13A_AP_LEG,
                REFUSE_0xE13A_AR_LEG,
            ],
        );
    }

    #[test]
    fn lw1_fires_iff_no_lien_waiver_linkage_exists() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("inv1", "ar_invoice", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE13A_LIEN_WAIVER),
            "an invoice with no lien-waiver linkage must fire 0xE13A; derived: {fired_case}"
        );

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

    #[test]
    fn lw2_fires_iff_linked_waiver_lacks_the_ap_paid_leg() {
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

    #[test]
    fn lw3_fires_iff_linked_waiver_lacks_the_ar_invoiced_leg() {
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
}

// ==============================================================================
// 2. Lien-waiver payment/receipt (0xE13A, lane D3I-T5-2)
// ==============================================================================

mod lien_waiver {
    //! Court: CACP AP-paid lien-waiver / AR-invoiced conservation family (0xE13A, lane D3I-T5-2).
    //!   W1: refuse_cacp_0xE13A_waiver_payment_unconfirmed(W) :- lien_waiver_received(W), not ap_paid(W).
    //!   W2: refuse_cacp_0xE13A_ar_invoice_waiver_missing(I) :- ar_invoiced(I), not has_received_waiver(I).

    use super::*;

    const REFUSE_0xE13A_UNCONFIRMED: &str = "refuse_cacp_0xE13A_waiver_payment_unconfirmed";
    const REFUSE_0xE13A_MISSING: &str = "refuse_cacp_0xE13A_ar_invoice_waiver_missing";

    fn lien_waiver_rules() -> Vec<Value> {
        let w = "?w";
        let i = "?i";
        vec![
            rule(
                pos(w, REFUSE_0xE13A_UNCONFIRMED, "\"fired\""),
                vec![
                    pos(w, "lien_waiver_received", "\"yes\""),
                    neg(w, "ap_paid", "\"yes\""),
                ],
            ),
            rule(
                pos(i, REFUSE_0xE13A_MISSING, "\"fired\""),
                vec![
                    pos(i, "ar_invoiced", "\"yes\""),
                    neg(i, "has_received_waiver", "\"yes\""),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("ap_paid", "is", "edb-only"),
            pos("has_received_waiver", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(lien_waiver_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neuter_rules(&lien_waiver_rules(), predicate), facts);
        !fired(&resp, REFUSE_0xE13A_UNCONFIRMED) && !fired(&resp, REFUSE_0xE13A_MISSING)
    }

    #[test]
    fn strata_check_succeeds_over_the_lien_waiver_program() {
        assert_stratified_above_zero(
            lien_waiver_rules(),
            &[REFUSE_0xE13A_UNCONFIRMED, REFUSE_0xE13A_MISSING],
        );
    }

    #[test]
    fn w1_fires_iff_received_waiver_lacks_ap_payment() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("w1", "lien_waiver_received", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE13A_UNCONFIRMED),
            "a received lien waiver without AP payment must fire 0xE13A W1; derived: {fired_case}"
        );

        let clean_paid = derive([
            edb_marker_facts(),
            vec![
                pos("w1", "lien_waiver_received", "\"yes\""),
                pos("w1", "ap_paid", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean_paid, REFUSE_0xE13A_UNCONFIRMED),
            "an AP-paid received waiver must NOT fire W1"
        );

        let fired_negative_only = derive([
            edb_marker_facts(),
            vec![
                pos("w1", "lien_waiver_received", "\"yes\""),
                pos("w1", "ap_paid", "\"no\""),
            ],
        ]);
        assert!(
            fired(&fired_negative_only, REFUSE_0xE13A_UNCONFIRMED),
            "a rejected AP payment is not a confirmed one: W1 must still fire"
        );

        let fired_cross_subject = derive([
            edb_marker_facts(),
            vec![
                pos("w1", "lien_waiver_received", "\"yes\""),
                pos("w2", "ap_paid", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_cross_subject, REFUSE_0xE13A_UNCONFIRMED),
            "AP payment on another waiver must not conserve w1: W1 fires"
        );

        let silent_no_waiver = derive([edb_marker_facts(), vec![pos("w1", "ap_paid", "\"yes\"")]]);
        assert!(
            !fired(&silent_no_waiver, REFUSE_0xE13A_UNCONFIRMED),
            "without a received waiver there is no W1 refusal"
        );

        assert!(
            neutered_silent(
                "lien_waiver_received",
                vec![vec![pos("w1", "lien_waiver_received", "\"yes\"")]],
            ),
            "neutered lien_waiver_received must silence W1"
        );
    }

    #[test]
    fn w2_fires_iff_ar_invoice_lacks_received_waiver() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("i1", "ar_invoiced", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE13A_MISSING),
            "an AR invoice without a received waiver must fire 0xE13A W2; derived: {fired_case}"
        );

        let clean_conserved = derive([
            edb_marker_facts(),
            vec![
                pos("i1", "ar_invoiced", "\"yes\""),
                pos("i1", "has_received_waiver", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean_conserved, REFUSE_0xE13A_MISSING),
            "an AR invoice with a received waiver must NOT fire W2"
        );

        let fired_cross_subject = derive([
            edb_marker_facts(),
            vec![
                pos("i1", "ar_invoiced", "\"yes\""),
                pos("i2", "has_received_waiver", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_cross_subject, REFUSE_0xE13A_MISSING),
            "a waiver on another invoice must not conserve i1: W2 fires"
        );

        assert!(
            neutered_silent(
                "ar_invoiced",
                vec![vec![pos("i1", "ar_invoiced", "\"yes\"")]],
            ),
            "neutered ar_invoiced must silence W2"
        );
    }

    #[test]
    fn conserved_ap_paid_pair_is_refused_by_neither_family() {
        let resp = derive([
            edb_marker_facts(),
            vec![
                pos("i1", "ar_invoiced", "\"yes\""),
                pos("i1", "has_received_waiver", "\"yes\""),
                pos("w1", "lien_waiver_received", "\"yes\""),
                pos("w1", "ap_paid", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&resp, REFUSE_0xE13A_UNCONFIRMED) && !fired(&resp, REFUSE_0xE13A_MISSING),
            "a fully conserved AP-paid/received/AR-invoiced pair must be lawful: {resp}"
        );

        let broken_ap = derive([
            edb_marker_facts(),
            vec![
                pos("i1", "ar_invoiced", "\"yes\""),
                pos("i1", "has_received_waiver", "\"yes\""),
                pos("w1", "lien_waiver_received", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&broken_ap, REFUSE_0xE13A_UNCONFIRMED)
                && !fired(&broken_ap, REFUSE_0xE13A_MISSING),
            "breaking the AP leg fires W1 only: {broken_ap}"
        );
    }
}

// ==============================================================================
// 3. Lien-waiver rank-integration (0xE141, lane D3I-T5-6)
// ==============================================================================

mod lien_waiver_rank_integration {
    //! Court: CACP AP-paid lien-waiver -> AR-invoiced RANK-INTEGRATION family (0xE141, lane D3I-T5-6).
    //!   R1: refuse_cacp_0xE141_rank_not_derived(I) :- ar_invoice(I), lien_waiver_ref(I, W), not join_conserved(I, W).
    //!   R2: refuse_cacp_0xE141_rank_out_of_order(W) :- ar_invoiced_waiver(W), ar_invoice(I), not precedes(W, I).

    use super::*;

    const REFUSE_R1: &str = "refuse_cacp_0xE141_rank_not_derived";
    const REFUSE_R2: &str = "refuse_cacp_0xE141_rank_out_of_order";

    fn lien_waiver_rank_rules() -> Vec<Value> {
        let i = "?i";
        let w = "?w";
        let ww = "?ww";
        vec![
            rule(
                pos(i, REFUSE_R1, "\"fired\""),
                vec![
                    pos(i, "ar_invoice", "\"yes\""),
                    pos(i, "lien_waiver_ref", w),
                    neg(i, "join_conserved", w),
                ],
            ),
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

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&lien_waiver_rank_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("ar_invoice", "is", "edb-only"),
            pos("lien_waiver_ref", "is", "edb-only"),
            pos("join_conserved", "is", "edb-only"),
            pos("ar_invoiced_waiver", "is", "edb-only"),
            pos("precedes", "is", "edb-only"),
        ]
    }

    fn edb_meta_facts_for_r2() -> Vec<Value> {
        vec![
            pos("ar_invoice", "is", "edb-only"),
            pos("ar_invoiced_waiver", "is", "edb-only"),
            pos("precedes", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(lien_waiver_rank_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_R1) && !fired(&resp, REFUSE_R2)
    }

    #[test]
    fn r1_fires_iff_linked_invoice_lacks_conserved_join() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("i1", "ar_invoice", "\"yes\""),
                pos("i1", "lien_waiver_ref", "w1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R1),
            "linked invoice without a conserved join must fire R1: {fired_case}"
        );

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

        let unlinked = derive([edb_marker_facts(), vec![pos("i1", "ar_invoice", "\"yes\"")]]);
        assert!(
            !fired(&unlinked, REFUSE_R1),
            "unlinked invoice must NOT fire R1 (it is LW1 0xE13A's case)"
        );
    }

    #[test]
    fn r2_fires_iff_waiver_does_not_precede_the_invoice() {
        let fired_case = derive([
            edb_meta_facts_for_r2(),
            vec![
                pos("w1", "ar_invoiced_waiver", "\"yes\""),
                pos("i1", "ar_invoice", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R2),
            "waiver not preceding the invoiced state must fire R2: {fired_case}"
        );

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

        let not_invoiced_waiver = derive([
            edb_meta_facts_for_r2(),
            vec![pos("i1", "ar_invoice", "\"yes\"")],
        ]);
        assert!(
            !fired(&not_invoiced_waiver, REFUSE_R2),
            "waiver with no AR-invoiced attachment must NOT fire R2 (W/LW-family ground)"
        );
    }

    #[test]
    fn red_witness_facts_fire_the_families() {
        let resp = derive([
            [edb_marker_facts(), edb_meta_facts_for_r2()].concat(),
            vec![
                pos("i1", "ar_invoice", "\"yes\""),
                pos("i1", "lien_waiver_ref", "w1"),
                pos("w1", "ar_invoiced_waiver", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&resp, REFUSE_R1) && fired(&resp, REFUSE_R2),
            "the red-witness facts must fire R1 and R2: {resp}"
        );
    }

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
        assert_ne!(
            resp["stratifiable"], false,
            "rank-integration program must be stratifiable: {resp}"
        );
    }
}

// ==============================================================================
// 4. Subcontract-before-dispatch E138 (0xE138, lane D3I-DEEP2)
// ==============================================================================

mod subcontract_before_dispatch_e138 {
    //! Court: CACP subcontract-before-dispatch datalog family (0xE138, lane D3I-DEEP2).
    //!   D1: refuse_cacp_0xE138_dispatch_without_subcontract(D) :- dispatch(D), not has_subcontract_derivation(D).
    //!   D2: refuse_cacp_0xE138_dispatch_derivation_out_of_band(D) :- dispatch(D), dispatch_derivation(D, R), not receipt_band(R).

    use super::*;

    const REFUSE_0xE138_NO_SUB: &str = "refuse_cacp_0xE138_dispatch_without_subcontract";
    const REFUSE_0xE138_OUT_OF_BAND: &str = "refuse_cacp_0xE138_dispatch_derivation_out_of_band";

    fn subcontract_e138_rules() -> Vec<Value> {
        let d = "?d";
        let r = "?r";
        vec![
            rule(
                pos(d, REFUSE_0xE138_NO_SUB, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    neg(d, "has_subcontract_derivation", "\"yes\""),
                ],
            ),
            rule(
                pos(d, REFUSE_0xE138_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    pos(d, "dispatch_derivation", r),
                    neg(r, "receipt_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&subcontract_e138_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("has_subcontract_derivation", "is", "edb-only"),
            pos("receipt_band", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(subcontract_e138_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_0xE138_NO_SUB) && !fired(&resp, REFUSE_0xE138_OUT_OF_BAND)
    }

    #[test]
    fn strata_check_succeeds_over_the_e138_program() {
        assert_stratified_above_zero(
            subcontract_e138_rules(),
            &[REFUSE_0xE138_NO_SUB, REFUSE_0xE138_OUT_OF_BAND],
        );
    }

    #[test]
    fn d1_fires_iff_dispatch_has_no_subcontract_derivation() {
        let fired_case = derive([edb_marker_facts(), vec![pos("d1", "dispatch", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE138_NO_SUB),
            "dispatch without subcontract derivation must fire D1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "has_subcontract_derivation", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE138_NO_SUB),
            "derived dispatch must NOT fire D1"
        );

        assert!(
            neutered_silent("dispatch", vec![vec![pos("d1", "dispatch", "\"yes\"")]]),
            "neutered dispatch must silence D1"
        );
    }

    #[test]
    fn d2_fires_iff_derivation_is_outside_the_receipt_band() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos(
                    "d1",
                    "dispatch_derivation",
                    "\"urn:oid:1.3.6.1.4.1.99999.9.9\"",
                ),
                pos(
                    "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                    "receipt_band",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE138_OUT_OF_BAND),
            "out-of-band derivation must fire D2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos(
                    "d1",
                    "dispatch_derivation",
                    "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                ),
                pos(
                    "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                    "receipt_band",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE138_OUT_OF_BAND),
            "in-band derivation must NOT fire D2"
        );

        let d2_facts = vec![vec![
            pos("d1", "dispatch", "\"yes\""),
            pos(
                "d1",
                "dispatch_derivation",
                "\"urn:oid:1.3.6.1.4.1.99999.9.9\"",
            ),
            pos(
                "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                "receipt_band",
                "\"yes\"",
            ),
        ]];
        let neutered_deriv = derive_with_rules(neutered_rules("dispatch_derivation"), d2_facts);
        assert!(
            !fired(&neutered_deriv, REFUSE_0xE138_OUT_OF_BAND),
            "neutered dispatch_derivation must silence D2: {neutered_deriv}"
        );

        let neutered_band = derive_with_rules(
            neutered_rules("receipt_band"),
            vec![vec![
                pos("d1", "dispatch", "\"yes\""),
                pos(
                    "d1",
                    "dispatch_derivation",
                    "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                ),
                pos(
                    "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                    "receipt_band",
                    "\"yes\"",
                ),
            ]],
        );
        assert!(
            fired(&neutered_band, REFUSE_0xE138_OUT_OF_BAND),
            "neutered receipt_band must flip D2 ON even for an in-band receipt: {neutered_band}"
        );
    }

    #[test]
    fn red_witness_poisons_map_to_the_e138_families() {
        let poison_a = derive([edb_marker_facts(), vec![pos("dA", "dispatch", "\"yes\"")]]);
        assert!(
            fired(&poison_a, REFUSE_0xE138_NO_SUB),
            "Poison A must fire D1"
        );

        let poison_b = derive([
            edb_marker_facts(),
            vec![
                pos("dB", "dispatch", "\"yes\""),
                pos("dB", "has_subcontract_derivation", "\"yes\""),
                pos(
                    "dB",
                    "dispatch_derivation",
                    "\"urn:oid:1.3.6.1.4.1.99999.9.9\"",
                ),
                pos(
                    "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                    "receipt_band",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            fired(&poison_b, REFUSE_0xE138_OUT_OF_BAND),
            "Poison B must fire D2"
        );
        assert!(
            !fired(&poison_b, REFUSE_0xE138_NO_SUB),
            "Poison B (derivation present) must NOT fire D1"
        );

        let lawful = derive([
            edb_marker_facts(),
            vec![
                pos("dL", "dispatch", "\"yes\""),
                pos("dL", "has_subcontract_derivation", "\"yes\""),
                pos(
                    "dL",
                    "dispatch_derivation",
                    "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                ),
                pos(
                    "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                    "receipt_band",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&lawful, REFUSE_0xE138_NO_SUB) && !fired(&lawful, REFUSE_0xE138_OUT_OF_BAND),
            "lawful dispatch must fire neither family"
        );
    }
}

// ==============================================================================
// 5. Subcontract authorization & ordering (0xE13A, lane D3I-T2-2)
// ==============================================================================

mod subcontract {
    //! Court: CACP subcontract-before-dispatch datalog family (0xE13A, lane D3I-T2-2).
    //!   S1: refuse_cacp_0xE13A_unauthorized_subcontract(D) :- dispatch(D), subcontracted(D, P), not has_subcontract_auth(P, "yes").
    //!   S2: refuse_cacp_0xE13A_subcontract_out_of_order(D) :- dispatch(D), subcontracted(D, P), subcontract_auth(P, A), dispatch_ts(D, TD), auth_ts(A, TA), not gt(TD, TA).

    use super::*;

    const REFUSE_0xE13A_UNAUTH: &str = "refuse_cacp_0xE13A_unauthorized_subcontract";
    const REFUSE_0xE13A_ORDER: &str = "refuse_cacp_0xE13A_subcontract_out_of_order";

    fn subcontract_rules() -> Vec<Value> {
        let d = "?d";
        let p = "?p";
        let a = "?a";
        let td = "?td";
        let ta = "?ta";
        vec![
            rule(
                pos(d, REFUSE_0xE13A_UNAUTH, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    pos(d, "subcontracted", p),
                    neg(p, "has_subcontract_auth", "\"yes\""),
                ],
            ),
            rule(
                pos(d, REFUSE_0xE13A_ORDER, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    pos(d, "subcontracted", p),
                    pos(p, "subcontract_auth", a),
                    pos(d, "dispatch_ts", td),
                    pos(a, "auth_ts", ta),
                    neg(td, "gt", ta),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&subcontract_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("has_subcontract_auth", "is", "edb-only"),
            pos("gt", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(subcontract_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_0xE13A_UNAUTH) && !fired(&resp, REFUSE_0xE13A_ORDER)
    }

    #[test]
    fn strata_check_succeeds_over_the_subcontract_program() {
        assert_stratified_above_zero(
            subcontract_rules(),
            &[REFUSE_0xE13A_UNAUTH, REFUSE_0xE13A_ORDER],
        );
    }

    #[test]
    fn s1_fires_iff_subcontracted_provider_has_no_auth() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "\"prov:sub-a\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE13A_UNAUTH),
            "subcontracted dispatch without authorization must fire S1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "\"prov:sub-a\""),
                pos("\"prov:sub-a\"", "has_subcontract_auth", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE13A_UNAUTH),
            "authorized subcontract must NOT fire S1"
        );

        let non_sub = derive([edb_marker_facts(), vec![pos("d2", "dispatch", "\"yes\"")]]);
        assert!(
            !fired(&non_sub, REFUSE_0xE13A_UNAUTH),
            "non-subcontracted dispatch must NOT fire S1"
        );

        assert!(
            neutered_silent(
                "subcontracted",
                vec![vec![
                    pos("d1", "dispatch", "\"yes\""),
                    pos("d1", "subcontracted", "\"prov:sub-a\""),
                ]]
            ),
            "neutered subcontracted must silence S1"
        );
    }

    #[test]
    fn s2_fires_iff_auth_timestamp_does_not_precede_dispatch() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "\"prov:sub-a\""),
                pos("\"prov:sub-a\"", "subcontract_auth", "\"auth-a1\""),
                pos("d1", "dispatch_ts", "\"2026-12-14T00:00:00Z\""),
                pos("\"auth-a1\"", "auth_ts", "\"2026-12-15T00:00:00Z\""),
                pos("\"2026-12-14T00:00:00Z\"", "gt", "\"2026-12-13T00:00:00Z\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE13A_ORDER),
            "post-hoc authorization must fire S2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "\"prov: d1-sub\""),
                pos("\"prov: d1-sub\"", "subcontract_auth", "\"auth-a1\""),
                pos("d1", "dispatch_ts", "\"2026-12-14T00:00:00Z\""),
                pos("\"auth-a1\"", "auth_ts", "\"2026-12-13T00:00:00Z\""),
                pos("\"2026-12-14T00:00:00Z\"", "gt", "\"2026-12-13T00:00:00Z\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE13A_ORDER),
            "pre-dispatch authorization must NOT fire S2"
        );

        let s2_facts = vec![vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "\"prov:sub-a\""),
            pos("\"prov:sub-a\"", "subcontract_auth", "\"auth-a1\""),
            pos("d1", "dispatch_ts", "\"2026-12-14T00:00:00Z\""),
            pos("\"auth-a1\"", "auth_ts", "\"2026-12-15T00:00:00Z\""),
        ]];
        let neutered_auth = derive_with_rules(neutered_rules("subcontract_auth"), s2_facts.clone());
        assert!(
            !fired(&neutered_auth, REFUSE_0xE13A_ORDER),
            "neutered subcontract_auth must silence S2: {neutered_auth}"
        );
        let neutered_ts = derive_with_rules(neutered_rules("dispatch_ts"), s2_facts);
        assert!(
            !fired(&neutered_ts, REFUSE_0xE13A_ORDER),
            "neutered dispatch_ts must silence S2: {neutered_ts}"
        );
    }
}

// ==============================================================================
// 6. Subcontract rank-integration (0xE140, lane D3I-T2-6)
// ==============================================================================

mod subcontract_rank {
    //! Court: CACP pre-dispatch SUBCONTRACT admission with RANK-INTEGRATION family (0xE140, lane D3I-T2-6).
    //!   S1: refuse_cacp_0xE140_dispatch_without_subcontract(D) :- dispatch(D), not has_subcontract(D, "yes").
    //!   S2: refuse_cacp_0xE140_subcontract_out_of_order(A) :- subcontract(A), dispatch(D), not precedes(A, D).
    //!   S3: refuse_cacp_0xE140_rank_not_derived(A) :- subcontract(A), references(A, D), not derived_from(A, D).

    use super::*;

    const REFUSE_S1: &str = "refuse_cacp_0xE140_dispatch_without_subcontract";
    const REFUSE_S2: &str = "refuse_cacp_0xE140_subcontract_out_of_order";
    const REFUSE_S3: &str = "refuse_cacp_0xE140_rank_not_derived";

    fn subcontract_rank_rules() -> Vec<Value> {
        let d = "?d";
        let a = "?a";
        let dd = "?dd";
        vec![
            rule(
                pos(d, REFUSE_S1, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    neg(d, "has_subcontract", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_S2, "\"fired\""),
                vec![
                    pos(a, "subcontract", "\"yes\""),
                    pos(dd, "dispatch", "\"yes\""),
                    neg(a, "precedes", dd),
                ],
            ),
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

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&subcontract_rank_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("has_subcontract", "is", "edb-only"),
            pos("precedes", "is", "edb-only"),
            pos("derived_from", "is", "edb-only"),
            pos("references", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(subcontract_rank_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_S1) && !fired(&resp, REFUSE_S2) && !fired(&resp, REFUSE_S3)
    }

    #[test]
    fn s1_fires_iff_no_subcontract_fact_exists() {
        let fired_case = derive([edb_marker_facts(), vec![pos("d1", "dispatch", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_S1),
            "dispatch without a subcontract must fire S1; derived: {fired_case}"
        );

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

        assert!(
            neutered_silent("dispatch", vec![vec![pos("d1", "dispatch", "\"yes\"")]]),
            "neutered dispatch must silence S1..S3"
        );
    }

    #[test]
    fn s2_fires_iff_admission_does_not_precede_the_dispatch() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "subcontract", "\"yes\""),
                pos("d1", "dispatch", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_S2),
            "admission that does not precede the dispatch must fire S2: {fired_case}"
        );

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

    #[test]
    fn s3_fires_iff_linked_admission_lacks_derivation_edge() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "subcontract", "\"yes\""),
                pos("a1", "references", "d1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_S3),
            "linked admission without derivation edge must fire S3: {fired_case}"
        );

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

        let unlinked = derive([
            edb_marker_facts(),
            vec![pos("a1", "subcontract", "\"yes\"")],
        ]);
        assert!(
            !fired(&unlinked, REFUSE_S3),
            "unlinked admission must NOT fire S3 (it is SR-03's case)"
        );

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

    #[test]
    fn red_witness_facts_fire_the_families() {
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
}
