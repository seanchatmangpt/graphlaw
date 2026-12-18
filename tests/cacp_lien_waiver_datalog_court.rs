//! Court: CACP AP-paid lien-waiver / AR-invoiced conservation family —
//! the Vertical-1 gate datalog-rule aspect (lane D3I-T5-2, DoD -3), mirroring
//! tests/cacp_coi_datalog_court.rs (which mirrors tests/cacp_datalog_court.rs,
//! which mirrors tests/genesis_datalog_court.rs).
//!
//! Family (PROPOSED code 0xE13A, band 0xE13x documented as unallocated space
//! in rules/graphlaw/refusal_registry.toml [cacp_binding]; proposed = true,
//! pending operator ratification — sibling rows 0xE130..0xE139 follow the same
//! convention and are NOT renumbered; 0xE139 is the COI sibling court
//! tests/cacp_coi_datalog_court.rs):
//!
//!   Family W1 (0xE13A): refuse_cacp_0xE13A_waiver_payment_unconfirmed(W) :-
//!     lien_waiver_received(W), not ap_paid(W).
//!   Family W2 (0xE13A): refuse_cacp_0xE13A_ar_invoice_waiver_missing(I) :-
//!     ar_invoiced(I), not has_received_waiver(I).
//!
//! Semantics (AP-paid lien-waiver received AR-invoiced conservation): money
//! conservation across the AP/AR boundary requires (W1) every lien waiver
//! RECEIVED must be backed by a confirmed AP payment — an unconfirmed waiver
//! waives a lien for value never paid; and (W2) every AR-invoiced amount must
//! be conserved with a received lien waiver — an AR invoice with no received
//! waiver breaks the conservation pair. Both families carry negation-as-failure
//! over EDB-only predicates, so the program stratifies above stratum 0.
//!
//! Pinned APIs (same seam as tests/cacp_coi_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for the
//! lien-waiver family — no `*lien*` file exists under /Users/sac/sjira/rules
//! (checked 2026-12-14); the rule text above is the transcription source and
//! the fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden. Documented rewrites (same house rules as the COI court, forced by
//! the strictly 3-ary `[s,p,o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure `not ap_paid(W)` / `not has_received_waiver(I)` stay
//!   as negated atoms over EDB-only predicates (no defining clauses) — the
//!   genesis/cacp idiom.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE13A_UNCONFIRMED: &str = "refuse_cacp_0xE13A_waiver_payment_unconfirmed";
const REFUSE_0xE13A_MISSING: &str = "refuse_cacp_0xE13A_ar_invoice_waiver_missing";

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
/// negated atoms target EDB-only predicates `ap_paid` / `has_received_waiver`
/// (no defining clauses), so stratification is lawful.
fn lien_waiver_rules() -> Vec<Value> {
    let w = "?w";
    let i = "?i";
    vec![
        // Family W1 (0xE13A): refuse_cacp_0xE13A_waiver_payment_unconfirmed(W) :-
        //   lien_waiver_received(W), not ap_paid(W).
        rule(
            pos(w, REFUSE_0xE13A_UNCONFIRMED, "\"fired\""),
            vec![
                pos(w, "lien_waiver_received", "\"yes\""),
                neg(w, "ap_paid", "\"yes\""),
            ],
        ),
        // Family W2 (0xE13A): refuse_cacp_0xE13A_ar_invoice_waiver_missing(I) :-
        //   ar_invoiced(I), not has_received_waiver(I).
        rule(
            pos(i, REFUSE_0xE13A_MISSING, "\"fired\""),
            vec![
                pos(i, "ar_invoiced", "\"yes\""),
                neg(i, "has_received_waiver", "\"yes\""),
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
/// derived (mirrors edb_comparison_facts() in the COI court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("ap_paid", "is", "edb-only"),
        pos("has_received_waiver", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_lien_waiver_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": lien_waiver_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE13A_UNCONFIRMED, REFUSE_0xE13A_MISSING] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the lien-waiver program over `facts`; return the derived facts.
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

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// NOT fire — proving each family's fire above is carried by the transcribed
/// body, not by vacuous negation-as-failure.
fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, REFUSE_0xE13A_UNCONFIRMED) && !fired(&resp, REFUSE_0xE13A_MISSING)
}

// ---- Family W1: received waiver without confirmed AP payment --------------------

#[test]
fn w1_fires_iff_received_waiver_lacks_ap_payment() {
    // Fired case: lien waiver w1 received, NO ap_paid fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("w1", "lien_waiver_received", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE13A_UNCONFIRMED),
        "a received lien waiver without AP payment must fire 0xE13A W1; derived: {}",
        fired_case
    );

    // Clean: waiver received AND ap_paid -> no fire.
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

    // Boundary: AP payment REJECTED (ap_paid "no") — the positive fact is
    // absent, so W1 fires (a negative payment record is not a payment).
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

    // Boundary: ap_paid on a DIFFERENT waiver must not conserve w1.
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

    // No waiver received at all: nothing to refuse, neither family fires.
    let silent_no_waiver = derive([edb_marker_facts(), vec![pos("w1", "ap_paid", "\"yes\"")]]);
    assert!(
        !fired(&silent_no_waiver, REFUSE_0xE13A_UNCONFIRMED),
        "without a received waiver there is no W1 refusal"
    );

    // Mutant control: neutered lien_waiver_received must not fire under the
    // fired facts.
    assert!(
        neutered_silent(
            "lien_waiver_received",
            vec![vec![pos("w1", "lien_waiver_received", "\"yes\""),]],
        ),
        "neutered lien_waiver_received must silence W1"
    );
}

// ---- Family W2: AR invoice without a received lien waiver -----------------------

#[test]
fn w2_fires_iff_ar_invoice_lacks_received_waiver() {
    // Fired case: AR invoice i1, NO received waiver.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("i1", "ar_invoiced", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE13A_MISSING),
        "an AR invoice without a received waiver must fire 0xE13A W2; derived: {}",
        fired_case
    );

    // Clean: AR invoice conserved with a received waiver -> no fire.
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

    // Boundary: a waiver received on a DIFFERENT invoice must not conserve i1.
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

    // Mutant control: neutered ar_invoiced must silence W2 under the fired
    // facts (and W1 is untouched by that rename, so the silent check for the
    // W1 head also holds on this empty-fact program).
    assert!(
        neutered_silent(
            "ar_invoiced",
            vec![vec![pos("i1", "ar_invoiced", "\"yes\""),]],
        ),
        "neutered ar_invoiced must silence W2"
    );
}

// ---- Cross-family: the fully conserved pair is refused by NEITHER family --------

#[test]
fn conserved_ap_paid_pair_is_refused_by_neither_family() {
    // i1 AR-invoiced and conserved with received waiver w1; w1 AP-paid.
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

    // Break either leg of the conservation and the matching family fires.
    let broken_ap = derive([
        edb_marker_facts(),
        vec![
            pos("i1", "ar_invoiced", "\"yes\""),
            pos("i1", "has_received_waiver", "\"yes\""),
            pos("w1", "lien_waiver_received", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&broken_ap, REFUSE_0xE13A_UNCONFIRMED) && !fired(&broken_ap, REFUSE_0xE13A_MISSING),
        "breaking the AP leg fires W1 only: {broken_ap}"
    );
}
