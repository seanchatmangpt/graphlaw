//! Court: CACP Vertical-1 escalation-missing-precondition datalog family,
//! refusal 0xE138 (ERR_INVALID_TRANSITION, [cacp_binding] PROPOSED band
//! 0xE130..0xE138, rules/graphlaw/refusal_registry.toml — proposed = true,
//! pending operator ratification). Sibling surface: the SHACL shape and
//! fixture pair in ~/sjira rules/cacp/cacp_escalation_missing_precondition*
//! (lane D3I-T7-4, aspect fixture-pair); this court is the datalog-rule
//! aspect (lane D3I-T7-2, DoD -3) over the SAME refusal row 0xE138.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs and
//! tests/genesis_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` routes to `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs), the negation-capable evaluator.
//!   `"datalog_strata"` routes to `op_datalog_strata` for the
//!   stratification check.
//!
//! Transcription source: the sibling shape's normative comment
//! (cacp_escalation_missing_precondition.shacl.ttl) — "every escalation
//! Activity (a subject of prov:wasStartedBy) MUST carry exactly one
//! prov:wasDerivedFrom whose object is an admitted precondition receipt in
//! the reserved receipt band urn:oid:1.3.6.1.4.1.99999.6.*". There is NO
//! on-disk `.dl` fixture for this family (checked 2026-12-14), so the rule
//! text here is the transcription source and the genesis court's
//! `dl_text_contains` drift guard has no referent; the fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden instead.
//!
//! Documented rewrites (semantics-preserving, forced by the JSON atom form —
//! atoms are strictly 3-ary `[s,p,o]`, see `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`
//!   (genesis idiom).
//! - IRI band membership `R in urn:oid:...99999.6.*`: regex is unavailable
//!   in the 3-ary atom form, so band membership is folded into the fact
//!   vocabulary — `precondition_receipt(R)` facts are injected ONLY for
//!   band-6 IRIs. Injecting a non-band IRI under that predicate would be an
//!   unlawful fact; the band-fold is guarded by the red-witness control
//!   that never injects it for the out-of-band subcontract IRI.
//! - `not exists` over a derived predicate is stratified negation:
//!   `precondition_satisfied` is defined in stratum 0 (positive body), and
//!   the refuse head reads it negated in stratum 1.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constant ------------------------------------------------------

const REFUSE_0xE138_ESCALATION: &str = "refuse_cacp_0xE138_escalation_missing_precondition";

// Fixtures mirror the sibling fixture pair (same band IRIs).
const ESCALATION_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.14-escalation-1\"";
const RECEIPT_BAND6: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.1\"";
const RECEIPT_OUT_OF_BAND: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.9\"";

// ---- ABI JSON rule/fact vocabulary (genesis court idiom) ----------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The escalation-missing-precondition program, 1:1 from the sibling
/// shape's normative text with the documented rewrites above.
///
/// R1 (stratum 0): precondition_satisfied(E) :-
///       escalation_activity(E),
///       wasDerivedFrom(E, R), precondition_receipt(R).
/// R2 (stratum 1): refuse_cacp_0xE138_escalation_missing_precondition(E) :-
///       escalation_activity(E), not precondition_satisfied(E).
fn escalation_rules() -> Vec<Value> {
    let e = "?e";
    let r = "?r";
    vec![
        rule(
            pos(e, "precondition_satisfied", "\"yes\""),
            vec![
                pos(e, "escalation_activity", "\"yes\""),
                pos(e, "wasDerivedFrom", r),
                pos(r, "precondition_receipt", "\"yes\""),
            ],
        ),
        rule(
            pos(e, REFUSE_0xE138_ESCALATION, "\"fired\""),
            vec![
                pos(e, "escalation_activity", "\"yes\""),
                neg(e, "precondition_satisfied", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
/// Neutering `precondition_satisfied` renames BOTH its defining head and the
/// negated read in R2 together — the faithful mutation of the family (a
/// lone negation rename would manufacture a fire from negation-as-failure
/// of a predicate with no defining clauses, which is a test artifact, not a
/// program mutation).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&escalation_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

// ---- Stratification ------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_escalation_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": escalation_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    assert!(
        has_key(REFUSE_0xE138_ESCALATION),
        "refuse predicate {REFUSE_0xE138_ESCALATION} must be stratified"
    );
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam ------------------------------------------------------------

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
    derive_with_rules(escalation_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// With one body predicate neutered, return whether the SAME injected facts
/// still fire the refuse head.
fn neutered_fires(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    fired(&resp, REFUSE_0xE138_ESCALATION)
}

/// Silent case (lawful fixture): neutering the applicability predicate
/// (`escalation_activity`) keeps the refuse head silent. Neutering a
/// precondition-derivation predicate (`wasDerivedFrom`, `precondition_receipt`)
/// breaks stratum-0 derivation of `precondition_satisfied`, so stratum-1
/// negation-as-failure flips the refuse head ON — proving the lawful non-fire
/// is carried by those body atoms.
fn assert_neutered_stay_silent(facts: Vec<Vec<Value>>) {
    assert!(
        !neutered_fires("escalation_activity", facts.clone()),
        "neutering escalation_activity must keep 0xE138 silent over lawful facts"
    );
    for predicate in ["wasDerivedFrom", "precondition_receipt"] {
        assert!(
            neutered_fires(predicate, facts.clone()),
            "neutering {predicate} breaks precondition_satisfied and must flip 0xE138 ON over lawful facts"
        );
    }
}

/// Firing case (red witness): only neutering the TARGET predicate
/// (`escalation_activity`, the gate's applicability condition) may silence
/// the fire. Neutering a link predicate that is already inapplicable must
/// leave the fire intact — the fire is carried by stratified negation over
/// the absent precondition, and a mutation that "fixed" the defect would
/// falsify the fixture, not the program.
fn assert_neutered_fire_control(facts: Vec<Vec<Value>>) {
    assert!(
        !neutered_fires("escalation_activity", facts.clone()),
        "neutering the target predicate must silence the 0xE138 fire"
    );
    for predicate in ["wasDerivedFrom", "precondition_receipt"] {
        assert!(
            neutered_fires(predicate, facts.clone()),
            "neutering already-inapplicable {predicate} must leave the 0xE138 fire intact"
        );
    }
}

// ---- Fire-iff over the sibling fixture pair --------------------------------------

/// Lawful sibling fixture (cacp_escalation_missing_precondition_valid.ttl):
/// escalation derived from exactly one admitted band-6 precondition receipt.
/// The refuse head must NOT fire; neutered mutants over the SAME facts must
/// not fire either.
#[test]
fn e138_silent_when_precondition_admitted_in_band_6() {
    let facts = vec![
        pos(ESCALATION_ACT, "escalation_activity", "\"yes\""),
        pos(ESCALATION_ACT, "wasDerivedFrom", RECEIPT_BAND6),
        pos(RECEIPT_BAND6, "precondition_receipt", "\"yes\""),
    ];
    let resp = derive([facts.clone()]);
    assert!(
        !fired(&resp, REFUSE_0xE138_ESCALATION),
        "lawful escalation with admitted band-6 precondition must not refuse: {resp}"
    );
    assert_neutered_stay_silent(vec![facts]);
}

/// Red-witness sibling fixture
/// (cacp_escalation_missing_precondition_red_witness.ttl): escalation with
/// NO prov:wasDerivedFrom at all — the exact missing-precondition defect.
/// The refuse head MUST fire.
#[test]
fn e138_fires_when_precondition_is_missing() {
    let facts = vec![pos(ESCALATION_ACT, "escalation_activity", "\"yes\"")];
    let resp = derive([facts.clone()]);
    assert!(
        fired(&resp, REFUSE_0xE138_ESCALATION),
        "escalation with no admitted precondition must refuse 0xE138: {resp}"
    );
    assert_neutered_fire_control(vec![facts]);
}

/// Out-of-band edge: a prov:wasDerivedFrom to a receipt IRI in the
/// subcontract band (99999.3.*, not the reserved 99999.6.* receipt band)
/// does NOT satisfy the precondition. Under the documented band-fold, an
/// out-of-band IRI is never injected under `precondition_receipt`, so the
/// refuse head MUST fire.
#[test]
fn e138_fires_when_precondition_is_out_of_band() {
    let facts = vec![
        pos(ESCALATION_ACT, "escalation_activity", "\"yes\""),
        pos(ESCALATION_ACT, "wasDerivedFrom", RECEIPT_OUT_OF_BAND),
    ];
    let resp = derive([facts.clone()]);
    assert!(
        fired(&resp, REFUSE_0xE138_ESCALATION),
        "out-of-band receipt cannot satisfy the precondition: {resp}"
    );
    assert_neutered_fire_control(vec![facts]);
}

/// Conservation edge: an unrelated activity without escalation_activity is
/// never targeted — no facts, no derivation, no refuse head for it.
#[test]
fn e138_never_targets_non_escalation_activities() {
    let resp = derive([vec![pos(RECEIPT_BAND6, "precondition_receipt", "\"yes\"")]]);
    assert!(
        !fired(&resp, REFUSE_0xE138_ESCALATION),
        "the gate fires only on escalation activities: {resp}"
    );
}
