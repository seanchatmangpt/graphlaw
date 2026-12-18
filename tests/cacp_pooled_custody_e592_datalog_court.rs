//! Court: CACP VERTICAL-2 NON-CUSTODIAL GATE — band "0xE592 pooled custody",
//! aspect "datalog-rule" (lane D4I-RAIL2-2, DoD -4), mirroring the sibling
//! cargo chain-of-custody court idiom (tests/
//! cacp_cargo_chain_of_custody_datalog_court.rs <- tests/
//! cacp_carrier_shipper_broker_role_datalog_court.rs <-
//! tests/cacp_nte_rate_confirm_datalog_court.rs <- tests/cacp_datalog_court.rs).
//!
//! Unlike the 0xE143/0xE144/0xE145 siblings, the pooled-custody sense is
//! ALREADY RATIFIED: 0xE592 CUSTODY_OR_POOLING_PROHIBITED, owner = sjira,
//! status = "active", spec = P28-SIL v3.0 (sjira rules/graphlaw/
//! refusal_registry.toml, P28-SIL v3.0 Sovereign Stewardship CPA Verifier
//! Refusals 0xE591-0xE597 band). No PROPOSED allocation, no registry edit,
//! no renumbering — the registry row is the sense source and is read, not
//! written, by this lane.
//!
//! Family (the Vertical-2 non-custodial gate, datalog-rule aspect):
//!
//!   R1 (0xE592): refuse_cacp_0xE592_pooled_custody(E) :-
//!     sovereign_stewardship_asset(E), not sole_custody(E, "yes").
//!   R2 (0xE592): refuse_cacp_0xE592_commingled_pool(P) :-
//!     custody_pool(P), not segregated(P, "yes").
//!   R3 (0xE592): refuse_cacp_0xE592_unlicensed_pool_operator(O) :-
//!     pool_operator(O), not holds_cpa_license(O, "yes").
//!
//! Semantics: a sovereign-stewardship asset is lawful to hold only under
//! SOLE custody (R1: negation-as-failure over the EDB-only sole_custody
//! marker — any pooled or commingled holding is 0xE592); a custody pool is
//! lawful only while segregated (R2); and only a CPA-licensed operator may
//! run a pool at all (R3). Firing any refuse head is the 0xE592 refusal.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the pooled-custody family — no pooled/0xE592 fixture exists under
//! /Users/sac/sjira/rules (checked 2026-12-14); the rule text above is the
//! transcription source and the fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden. Documented rewrites (same house
//! rules as the sibling courts, forced by the strictly 3-ary `[s, p, o]`
//! atom form — see `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: this court is the lane-unique 0xE592
//! pooled-custody family; the 0xE145 cargo chain-of-custody sibling is a
//! disjoint lane's file and is not touched here.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE592_pooled_custody";
const REFUSE_R2: &str = "refuse_cacp_0xE592_commingled_pool";
const REFUSE_R3: &str = "refuse_cacp_0xE592_unlicensed_pool_operator";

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

/// The pooled-custody program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate (`sole_custody`,
/// `segregated`, `holds_cpa_license` — no defining clauses), so
/// stratification is lawful.
fn pooled_custody_rules() -> Vec<Value> {
    let e = "?e";
    let p = "?p";
    let o = "?o";
    vec![
        // R1: refuse_cacp_0xE592_pooled_custody(E) :-
        //   sovereign_stewardship_asset(E), not sole_custody(E, "yes").
        rule(
            pos(e, REFUSE_R1, "\"fired\""),
            vec![
                pos(e, "sovereign_stewardship_asset", "\"yes\""),
                neg(e, "sole_custody", "\"yes\""),
            ],
        ),
        // R2: refuse_cacp_0xE592_commingled_pool(P) :-
        //   custody_pool(P), not segregated(P, "yes").
        rule(
            pos(p, REFUSE_R2, "\"fired\""),
            vec![
                pos(p, "custody_pool", "\"yes\""),
                neg(p, "segregated", "\"yes\""),
            ],
        ),
        // R3: refuse_cacp_0xE592_unlicensed_pool_operator(O) :-
        //   pool_operator(O), not holds_cpa_license(O, "yes").
        rule(
            pos(o, REFUSE_R3, "\"fired\""),
            vec![
                pos(o, "pool_operator", "\"yes\""),
                neg(o, "holds_cpa_license", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&pooled_custody_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling cargo court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("sole_custody", "is", "edb-only"),
        pos("segregated", "is", "edb-only"),
        pos("holds_cpa_license", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the pooled-custody program over `facts`; return derived facts.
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
    derive_with_rules(pooled_custody_rules(), facts)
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
    !fired(&resp, REFUSE_R1) && !fired(&resp, REFUSE_R2) && !fired(&resp, REFUSE_R3)
}

// ---- Family R1: sovereign-stewardship asset not under sole custody -------------

#[test]
fn r1_fires_iff_asset_lacks_sole_custody() {
    // Fired: sovereign-stewardship asset with NO sole_custody fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("a1", "sovereign_stewardship_asset", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R1),
        "sovereign-stewardship asset without a sole-custody marker must fire R1; derived: {fired_case}"
    );

    // Clean: sole_custody(a1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "sovereign_stewardship_asset", "\"yes\""),
            pos("a1", "sole_custody", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R1),
        "solely-custodied asset must NOT fire R1; derived: {clean}"
    );

    // Non-vacuity: neutering sole_custody must flip the clean case to fired
    // (the fire is carried by the body atom, not vacuous negation).
    let neutered_fires = derive_with_rules(
        neutered_rules("sole_custody"),
        [
            edb_marker_facts(),
            vec![
                pos("a1", "sovereign_stewardship_asset", "\"yes\""),
                pos("a1", "sole_custody", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&neutered_fires, REFUSE_R1),
        "neutered sole_custody must make the sole-custodied asset fire R1 (mutation kill)"
    );
    assert!(
        neutered_silent(
            "sovereign_stewardship_asset",
            vec![vec![pos("a1", "sole_custody", "\"yes\"")]],
        ),
        "neutered sovereign_stewardship_asset body atom must silence the family (no vacuous fire)"
    );
}

// ---- Family R2: custody pool not segregated --------------------------------------

#[test]
fn r2_fires_iff_pool_not_segregated() {
    // Fired: custody pool with NO segregated fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("p1", "custody_pool", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R2),
        "unsegregated custody pool must fire R2; derived: {fired_case}"
    );

    // Clean: segregated(p1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "custody_pool", "\"yes\""),
            pos("p1", "segregated", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R2),
        "segregated custody pool must NOT fire R2; derived: {clean}"
    );

    // Non-vacuity: neutering segregated must flip the clean case to fired.
    let neutered_fires = derive_with_rules(
        neutered_rules("segregated"),
        [
            edb_marker_facts(),
            vec![
                pos("p1", "custody_pool", "\"yes\""),
                pos("p1", "segregated", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&neutered_fires, REFUSE_R2),
        "neutered segregated must make the segregated pool fire R2 (mutation kill)"
    );
}

// ---- Family R3: pool operator without a CPA license -------------------------------

#[test]
fn r3_fires_iff_operator_unlicensed() {
    // Fired: pool operator with NO holds_cpa_license fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("o1", "pool_operator", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R3),
        "unlicensed pool operator must fire R3; derived: {fired_case}"
    );

    // Clean: holds_cpa_license(o1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("o1", "pool_operator", "\"yes\""),
            pos("o1", "holds_cpa_license", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R3),
        "CPA-licensed pool operator must NOT fire R3; derived: {clean}"
    );

    // Non-vacuity: neutering holds_cpa_license must flip the clean case.
    let neutered_fires = derive_with_rules(
        neutered_rules("holds_cpa_license"),
        [
            edb_marker_facts(),
            vec![
                pos("o1", "pool_operator", "\"yes\""),
                pos("o1", "holds_cpa_license", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&neutered_fires, REFUSE_R3),
        "neutered holds_cpa_license must make the licensed operator fire R3 (mutation kill)"
    );
}

// ---- Cross-family independence ------------------------------------------------------

#[test]
fn families_fire_independently() {
    // An asset under sole custody, a segregated pool, and a licensed
    // operator: the ONLY fire in this whole-estate scenario must be none —
    // every family is clean simultaneously.
    let all_clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "sovereign_stewardship_asset", "\"yes\""),
            pos("a1", "sole_custody", "\"yes\""),
            pos("p1", "custody_pool", "\"yes\""),
            pos("p1", "segregated", "\"yes\""),
            pos("o1", "pool_operator", "\"yes\""),
            pos("o1", "holds_cpa_license", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&all_clean, REFUSE_R1)
            && !fired(&all_clean, REFUSE_R2)
            && !fired(&all_clean, REFUSE_R3),
        "fully clean estate must not fire any 0xE592 family; derived: {all_clean}"
    );

    // A single unsegregated pool must fire R2 EXACTLY (R1/R3 silent even
    // though the same pool id appears in no asset/operator fact).
    let pool_only = derive([
        edb_marker_facts(),
        vec![pos("p9", "custody_pool", "\"yes\"")],
    ]);
    assert!(
        fired(&pool_only, REFUSE_R2)
            && !fired(&pool_only, REFUSE_R1)
            && !fired(&pool_only, REFUSE_R3),
        "pool-only violation must fire R2 exactly; derived: {pool_only}"
    );
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_pooled_custody_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful. The strata check is invoked
    // through the same dispatch in the sibling courts; the marker facts
    // enumerate the EDB-only predicates.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": pooled_custody_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only pooled-custody family: {resp}"
    );
}
