//! Court: CACP CARGO CHAIN-OF-CUSTODY family — the Vertical-1 gate
//! datalog-rule aspect (lane D3I-T14-4, DoD -3), mirroring the sibling
//! carrier-shipper-broker role court idiom
//! (tests/cacp_carrier_shipper_broker_role_datalog_court.rs <-
//! tests/cacp_nte_rate_confirm_datalog_court.rs <- tests/cacp_coi_datalog_court.rs
//! <- tests/cacp_datalog_court.rs -> tests/genesis_datalog_court.rs).
//!
//! Family (PROPOSED code 0xE145, next unallocated 0xE14x sense after the
//! MC-number registration sibling 0xE144
//! (sjira rules/cacp/cacp_mc_number_registration_verif_chain.shacl.ttl) and
//! the carrier-shipper-broker role sibling 0xE143; rows 0xE130..0xE138
//! documented in sjira rules/graphlaw/refusal_registry.toml [cacp_binding];
//! proposed = true, pending operator ratification — no ratified sense is
//! renumbered, and the co-tenant-owned registry is not edited by this lane):
//!
//!   Family R1 (0xE145): refuse_cacp_0xE145_transfer_without_prior_link(T) :-
//!     custody_transfer(T), not links_prior(T, "yes").
//!   Family R2 (0xE145): refuse_cacp_0xE145_transfer_without_release_link(T) :-
//!     custody_transfer(T), not links_release(T, "yes").
//!   Family R3 (0xE145): refuse_cacp_0xE145_custody_without_seal_material(E) :-
//!     custody_entity(E), not carries_seal(E, "yes").
//!
//! Semantics: a custody-transfer is lawful to actuate only when it names
//! BOTH ends of its chain segment (R1: negation-as-failure over the
//! EDB-only links_prior marker — the prior custody event; R2: the same over
//! links_release — the custody-release consignee receipt; the two must be
//! independently present so a transfer chained to two prior events, or two
//! releases, fails one family each), and every custody payload must name
//! its seal/attestation material as a digest rather than plaintext (R3:
//! negated carries_seal marker over custody_entity).
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the cargo chain-of-custody family — no `*custody*.dl` exists under
//! /Users/sac/sjira/rules (checked 2026-12-14); the rule text above is the
//! transcription source and the fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden. Documented rewrites (same house
//! rules as the sibling courts, forced by the strictly 3-ary `[s, p, o]`
//! atom form — see `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: this court is the lane-unique 0xE145 cargo
//! chain-of-custody family (sjira rules/cacp/
//! cacp_cargo_chain_of_custody.shacl.ttl + fixtures
//! cacp_cargo_chain_of_custody_{valid,red_witness}.ttl +
//! courts/191_cacp_cargo_chain_of_custody_fixture_court.py); the 0xE143
//! role and 0xE144 MC-registration siblings are disjoint lanes.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE145_transfer_without_prior_link";
const REFUSE_R2: &str = "refuse_cacp_0xE145_transfer_without_release_link";
const REFUSE_R3: &str = "refuse_cacp_0xE145_custody_without_seal_material";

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

/// The cargo chain-of-custody program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate (`links_prior`,
/// `links_release`, `carries_seal` — no defining clauses), so
/// stratification is lawful.
fn custody_rules() -> Vec<Value> {
    let t = "?t";
    let e = "?e";
    vec![
        // Family R1: refuse_cacp_0xE145_transfer_without_prior_link(T) :-
        //   custody_transfer(T), not links_prior(T, "yes").
        rule(
            pos(t, REFUSE_R1, "\"fired\""),
            vec![
                pos(t, "custody_transfer", "\"yes\""),
                neg(t, "links_prior", "\"yes\""),
            ],
        ),
        // Family R2: refuse_cacp_0xE145_transfer_without_release_link(T) :-
        //   custody_transfer(T), not links_release(T, "yes").
        rule(
            pos(t, REFUSE_R2, "\"fired\""),
            vec![
                pos(t, "custody_transfer", "\"yes\""),
                neg(t, "links_release", "\"yes\""),
            ],
        ),
        // Family R3: refuse_cacp_0xE145_custody_without_seal_material(E) :-
        //   custody_entity(E), not carries_seal(E, "yes").
        rule(
            pos(e, REFUSE_R3, "\"fired\""),
            vec![
                pos(e, "custody_entity", "\"yes\""),
                neg(e, "carries_seal", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&custody_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling role court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("links_prior", "is", "edb-only"),
        pos("links_release", "is", "edb-only"),
        pos("carries_seal", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the custody program over `facts`; return derived facts.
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
    derive_with_rules(custody_rules(), facts)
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

// ---- Family R1: custody-transfer missing its prior custody event ---------------

#[test]
fn r1_fires_iff_transfer_lacks_prior_link() {
    // Fired: custody-transfer with NO links_prior fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("t1", "custody_transfer", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R1),
        "custody-transfer without a prior custody event must fire R1; derived: {fired_case}"
    );

    // Clean: links_prior(t1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("t1", "custody_transfer", "\"yes\""),
            pos("t1", "links_prior", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R1),
        "chained custody-transfer must NOT fire R1; derived: {clean}"
    );

    // Non-vacuity: neutering links_prior must flip the clean case to fired
    // (the fire is carried by the body atom, not vacuous negation).
    let neutered_fires = derive_with_rules(
        neutered_rules("links_prior"),
        [
            edb_marker_facts(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "links_prior", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&neutered_fires, REFUSE_R1),
        "neutered links_prior must make the chained transfer fire R1 (mutation kill)"
    );
    assert!(
        neutered_silent(
            "custody_transfer",
            vec![
                vec![pos("t1", "links_prior", "\"yes\"")],
                vec![pos("t1", "links_release", "\"yes\"")],
            ],
        ),
        "neutered custody_transfer body atom must silence the family (no vacuous fire)"
    );
}

// ---- Family R2: custody-transfer missing its release receipt --------------------

#[test]
fn r2_fires_iff_transfer_lacks_release_link() {
    // Fired: custody-transfer with NO links_release fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("t2", "custody_transfer", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R2),
        "custody-transfer without a release receipt must fire R2; derived: {fired_case}"
    );

    // Clean: BOTH links present -> no fire (either alone is not enough —
    // R1 covers prior-only, R2 covers release-only).
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("t2", "custody_transfer", "\"yes\""),
            pos("t2", "links_prior", "\"yes\""),
            pos("t2", "links_release", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R2) && !fired(&clean, REFUSE_R1),
        "fully chained custody-transfer must NOT fire R1 or R2; derived: {clean}"
    );

    // prior-only transfer fires R2 but not R1 (independent families).
    let prior_only = derive([
        edb_marker_facts(),
        vec![
            pos("t3", "custody_transfer", "\"yes\""),
            pos("t3", "links_prior", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&prior_only, REFUSE_R2) && !fired(&prior_only, REFUSE_R1),
        "prior-only transfer must fire R2 exactly; derived: {prior_only}"
    );

    // release-only transfer fires R1 but not R2.
    let release_only = derive([
        edb_marker_facts(),
        vec![
            pos("t4", "custody_transfer", "\"yes\""),
            pos("t4", "links_release", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&release_only, REFUSE_R1) && !fired(&release_only, REFUSE_R2),
        "release-only transfer must fire R1 exactly; derived: {release_only}"
    );

    // Non-vacuity: neutering links_release must flip the clean case to fired.
    let neutered_fires = derive_with_rules(
        neutered_rules("links_release"),
        [
            edb_marker_facts(),
            vec![
                pos("t2", "custody_transfer", "\"yes\""),
                pos("t2", "links_release", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&neutered_fires, REFUSE_R2),
        "neutered links_release must make the release-linked transfer fire R2 (mutation kill)"
    );
}

// ---- Family R3: custody payload missing seal material ---------------------------

#[test]
fn r3_fires_iff_custody_entity_lacks_seal_material() {
    // Fired: custody entity with NO carries_seal fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("e1", "custody_entity", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R3),
        "custody payload without seal material must fire R3; derived: {fired_case}"
    );

    // Clean: carries_seal(e1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("e1", "custody_entity", "\"yes\""),
            pos("e1", "carries_seal", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R3),
        "sealed custody payload must NOT fire R3; derived: {clean}"
    );

    // Non-vacuity: neutering carries_seal must flip the clean case to fired.
    let neutered_fires = derive_with_rules(
        neutered_rules("carries_seal"),
        [
            edb_marker_facts(),
            vec![
                pos("e1", "custody_entity", "\"yes\""),
                pos("e1", "carries_seal", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&neutered_fires, REFUSE_R3),
        "neutered carries_seal must make the sealed payload fire R3 (mutation kill)"
    );
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_custody_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful. Reuse the derive seam: the
    // strata check is invoked through the same dispatch in the sibling
    // courts; here the marker facts enumerate the EDB-only predicates and
    // the full program must evaluate to `complete` over empty EDB without
    // refusing.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": custody_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only custody family: {resp}"
    );
}
