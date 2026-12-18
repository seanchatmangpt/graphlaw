//! Court: CACP VERTICAL-2 STATUTORY GATE — "custodian ingestion",
//! aspect "datalog-rule" (lane D4I-TAX15-8, DoD -4), mirroring the sibling
//! 0xE595 bank-trace digest court idiom (tests/
//! cacp_bank_trace_sha512_e595_datalog_court.rs <- tests/
//! cacp_integer_cent_conservation_e593_datalog_court.rs <- tests/
//! cacp_pooled_custody_e592_datalog_court.rs <- tests/
//! cacp_cargo_chain_of_custody_datalog_court.rs <- tests/
//! cacp_datalog_court.rs).
//!
//! The custody refusal senses are ALREADY RATIFIED and are referenced, never
//! minted: 0xE10F ERR_HARDWARE_CUSTODY_REQUIRED (owner sjira, status active,
//! spec RFC-ACRD-0001 §9.1, red_witness RW-15) and 0xE592
//! CUSTODY_OR_POOLING_PROHIBITED (owner sjira, status active, spec P28-SIL
//! v3.0) — both in sjira rules/graphlaw/refusal_registry.toml (read, never
//! written, by this lane; no PROPOSED allocation, no registry edit, no
//! renumbering, no new refusal code).
//!
//! Family (the Vertical-2 custodian ingestion gate, datalog-rule aspect):
//!
//!   R1 (0xE10F): refuse_custodian_ingestion_custody_anchor_missing(V) :-
//!     custodian_ingestion_record(V), not hardware_custody_anchored(V).
//!   R2 (0xE10F): refuse_custodian_ingestion_leg_unanchored(V) :-
//!     custodian_ingestion_record(V), ingested_leg_declared(V),
//!     not ingested_leg_anchored(V).
//!   R3 (0xE592): refuse_custodian_ingestion_pooling_prohibited(V) :-
//!     custodian_ingestion_record(V), pooling_declared(V),
//!     not pooling_exception_lawful(V).
//!
//! Semantics: a custodian-ingested leg is lawful only when its custody
//! pre-state anchor attests hardware custody per RFC-ACRD-0001 §9.1 (R1:
//! negation-as-failure over the EDB-only hardware_custody_anchored marker —
//! any custodian ingestion record without that projection is 0xE10F); a
//! record that DECLARES an ingested leg must carry the anchored join over
//! the same custody artifact (R2 — the contemporaneity window itself is the
//! time-shape sibling's subject, tests/
//! cacp_custodian_ingestion_time_shape.dl, lane D4I-TAX15-2; this gate pins
//! the join); and a DECLARED custody pooling without a lawful sole-custody
//! exception projection is 0xE592 (R3). Firing any refuse head is the
//! referenced ratified refusal — no new code is minted.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): the statutory rule text above is the
//! transcription source; the sibling fixture tests/
//! cacp_custodian_ingestion_datalog_rule.dl (authored by THIS lane, same
//! family/rules) is the transcription referent. The fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the sibling courts, forced by
//! the strictly 3-ary `[s, p, o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! mu_mem projection sources (zero-trusted-disk RFC-L1BB-0000): the marker
//! facts hardware_custody_anchored / ingested_leg_anchored /
//! pooling_exception_lawful are projected by the host at court load from the
//! record facts (anchor attestation, artifact join, lawful pooling
//! exception). They are NEVER hardcoded TOML/JSON constants and never Rust
//! consts — the court sees only projected EDB facts. The NO-SLEEP law is
//! honored by construction: the court never waits.
//!
//! FILE COLLISION DISCLOSURE: this court is the lane-unique custodian
//! ingestion datalog-rule family. The co-tenant surfaces (the time-shape
//! sibling tests/cacp_custodian_ingestion_time_shape.dl + its court, lane
//! D4I-TAX15-2; the 0xE592 pooled-custody family; 0xE595 bank-trace family;
//! sjira courts, registry, rules/) are disjoint files and are not touched
//! here.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_R1: &str = "refuse_custodian_ingestion_custody_anchor_missing";
const REFUSE_R2: &str = "refuse_custodian_ingestion_leg_unanchored";
const REFUSE_R3: &str = "refuse_custodian_ingestion_pooling_prohibited";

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

/// The custodian-ingestion program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate
/// (`hardware_custody_anchored`, `ingested_leg_anchored`,
/// `pooling_exception_lawful` — no defining clauses), so stratification is
/// lawful.
fn custodian_ingestion_rules() -> Vec<Value> {
    let v = "?v";
    vec![
        // R1: refuse_custodian_ingestion_custody_anchor_missing(V) :-
        //   custodian_ingestion_record(V), not hardware_custody_anchored(V).
        rule(
            pos(v, REFUSE_R1, "\"fired\""),
            vec![
                pos(v, "custodian_ingestion_record", "\"yes\""),
                neg(v, "hardware_custody_anchored", "\"yes\""),
            ],
        ),
        // R2: refuse_custodian_ingestion_leg_unanchored(V) :-
        //   custodian_ingestion_record(V), ingested_leg_declared(V),
        //   not ingested_leg_anchored(V).
        rule(
            pos(v, REFUSE_R2, "\"fired\""),
            vec![
                pos(v, "custodian_ingestion_record", "\"yes\""),
                pos(v, "ingested_leg_declared", "\"yes\""),
                neg(v, "ingested_leg_anchored", "\"yes\""),
            ],
        ),
        // R3: refuse_custodian_ingestion_pooling_prohibited(V) :-
        //   custodian_ingestion_record(V), pooling_declared(V),
        //   not pooling_exception_lawful(V).
        rule(
            pos(v, REFUSE_R3, "\"fired\""),
            vec![
                pos(v, "custodian_ingestion_record", "\"yes\""),
                pos(v, "pooling_declared", "\"yes\""),
                neg(v, "pooling_exception_lawful", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&custodian_ingestion_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("hardware_custody_anchored", "is", "edb-only"),
        pos("ingested_leg_anchored", "is", "edb-only"),
        pos("pooling_exception_lawful", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the custodian-ingestion program over `facts`; return derived
/// facts.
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
    derive_with_rules(custodian_ingestion_rules(), facts)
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

// ---- Family R1 (0xE10F): record whose custody anchor lacks hardware custody ----

#[test]
fn r1_fires_iff_record_lacks_hardware_custody_anchor() {
    // Fired: custodian ingestion record with NO hardware_custody_anchored fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("v1", "custodian_ingestion_record", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R1),
        "custodian ingestion record without a hardware-custody anchor projection must fire R1; derived: {fired_case}"
    );

    // Clean: hardware_custody_anchored(v1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("v1", "custodian_ingestion_record", "\"yes\""),
            pos("v1", "hardware_custody_anchored", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R1),
        "hardware-custody-anchored record must NOT fire R1; derived: {clean}"
    );

    // Non-vacuity: neutering hardware_custody_anchored must flip the clean case.
    assert!(
        neutered_fires_family(
            "hardware_custody_anchored",
            vec![
                vec![pos("v1", "custodian_ingestion_record", "\"yes\"")],
                vec![pos("v1", "hardware_custody_anchored", "\"yes\"")],
            ],
            REFUSE_R1,
        ),
        "neutered hardware_custody_anchored must make the anchored record fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering custodian_ingestion_record must silence the family
    // (no vacuous fire from negation alone).
    let silent = derive_with_rules(
        neutered_rules("custodian_ingestion_record"),
        [edb_marker_facts()],
    );
    assert!(
        !fired(&silent, REFUSE_R1),
        "neutered custodian_ingestion_record body atom must silence R1 (no vacuous fire)"
    );
}

// ---- Family R2 (0xE10F): declared ingested leg with no anchored join ----------

#[test]
fn r2_fires_iff_declared_ingested_leg_is_unanchored() {
    // Fired: record declaring an ingested leg with NO ingested_leg_anchored fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("v2", "custodian_ingestion_record", "\"yes\""),
            pos("v2", "ingested_leg_declared", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R2),
        "declared ingested leg without an anchored join must fire R2; derived: {fired_case}"
    );

    // Clean: ingested_leg_anchored(v2) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("v2", "custodian_ingestion_record", "\"yes\""),
            pos("v2", "ingested_leg_declared", "\"yes\""),
            pos("v2", "ingested_leg_anchored", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R2),
        "anchored ingested leg must NOT fire R2; derived: {clean}"
    );

    // A record NOT declaring an ingested leg must not fire R2 even with no
    // anchored join (the ingested_leg_declared body atom is load-bearing).
    let not_declared = derive([
        edb_marker_facts(),
        vec![pos("v3", "custodian_ingestion_record", "\"yes\"")],
    ]);
    assert!(
        !fired(&not_declared, REFUSE_R2),
        "record without ingested_leg_declared must not fire R2; derived: {not_declared}"
    );

    // Non-vacuity: neutering ingested_leg_anchored must flip the clean case.
    assert!(
        neutered_fires_family(
            "ingested_leg_anchored",
            vec![
                vec![pos("v2", "custodian_ingestion_record", "\"yes\"")],
                vec![pos("v2", "ingested_leg_declared", "\"yes\"")],
                vec![pos("v2", "ingested_leg_anchored", "\"yes\"")],
            ],
            REFUSE_R2,
        ),
        "neutered ingested_leg_anchored must make the declared leg fire R2 (mutation kill)"
    );

    // Non-vacuity: neutering ingested_leg_declared must silence the fired case.
    let silent = derive_with_rules(
        neutered_rules("ingested_leg_declared"),
        [
            edb_marker_facts(),
            vec![
                pos("v2", "custodian_ingestion_record", "\"yes\""),
                pos("v2", "ingested_leg_declared", "\"yes\""),
            ],
        ],
    );
    assert!(
        !fired(&silent, REFUSE_R2),
        "neutered ingested_leg_declared body atom must silence R2 (no vacuous fire)"
    );
}

// ---- Family R3 (0xE592): declared pooling without a lawful exception ----------

#[test]
fn r3_fires_iff_declared_pooling_lacks_lawful_exception() {
    // Fired: record declaring pooling with NO pooling_exception_lawful fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("v4", "custodian_ingestion_record", "\"yes\""),
            pos("v4", "pooling_declared", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R3),
        "declared pooling without a lawful exception projection must fire R3; derived: {fired_case}"
    );

    // Clean: pooling_exception_lawful(v4) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("v4", "custodian_ingestion_record", "\"yes\""),
            pos("v4", "pooling_declared", "\"yes\""),
            pos("v4", "pooling_exception_lawful", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R3),
        "lawfully-excepted pooling must NOT fire R3; derived: {clean}"
    );

    // A record NOT declaring pooling must not fire R3 even with no exception
    // projection (the pooling_declared body atom is load-bearing).
    let not_declared = derive([
        edb_marker_facts(),
        vec![pos("v5", "custodian_ingestion_record", "\"yes\"")],
    ]);
    assert!(
        !fired(&not_declared, REFUSE_R3),
        "record without pooling_declared must not fire R3; derived: {not_declared}"
    );

    // Non-vacuity: neutering pooling_exception_lawful must flip the clean case.
    assert!(
        neutered_fires_family(
            "pooling_exception_lawful",
            vec![
                vec![pos("v4", "custodian_ingestion_record", "\"yes\"")],
                vec![pos("v4", "pooling_declared", "\"yes\"")],
                vec![pos("v4", "pooling_exception_lawful", "\"yes\"")],
            ],
            REFUSE_R3,
        ),
        "neutered pooling_exception_lawful must make the declared pooling fire R3 (mutation kill)"
    );

    // Non-vacuity: neutering pooling_declared must silence the fired case.
    let silent = derive_with_rules(
        neutered_rules("pooling_declared"),
        [
            edb_marker_facts(),
            vec![
                pos("v4", "custodian_ingestion_record", "\"yes\""),
                pos("v4", "pooling_declared", "\"yes\""),
            ],
        ],
    );
    assert!(
        !fired(&silent, REFUSE_R3),
        "neutered pooling_declared body atom must silence R3 (no vacuous fire)"
    );
}

// ---- Cross-family independence ------------------------------------------------------

#[test]
fn families_fire_independently() {
    // A fully clean estate: hardware custody anchored, declared legs anchored,
    // pooling exceptions lawful — no family may fire.
    let all_clean = derive([
        edb_marker_facts(),
        vec![
            pos("v1", "custodian_ingestion_record", "\"yes\""),
            pos("v1", "hardware_custody_anchored", "\"yes\""),
            pos("v1", "ingested_leg_declared", "\"yes\""),
            pos("v1", "ingested_leg_anchored", "\"yes\""),
            pos("v1", "pooling_declared", "\"yes\""),
            pos("v1", "pooling_exception_lawful", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&all_clean, REFUSE_R1)
            && !fired(&all_clean, REFUSE_R2)
            && !fired(&all_clean, REFUSE_R3),
        "fully clean estate must not fire any custodian-ingestion family; derived: {all_clean}"
    );

    // A bare custodian ingestion record must fire R1 EXACTLY (R2/R3 silent —
    // no declared leg, no declared pooling in this scenario).
    let record_only = derive([
        edb_marker_facts(),
        vec![pos("v9", "custodian_ingestion_record", "\"yes\"")],
    ]);
    assert!(
        fired(&record_only, REFUSE_R1)
            && !fired(&record_only, REFUSE_R2)
            && !fired(&record_only, REFUSE_R3),
        "record-only violation must fire R1 exactly; derived: {record_only}"
    );
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_custodian_ingestion_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful. The strata check is invoked
    // through the same dispatch as the sibling courts; the marker facts
    // enumerate the EDB-only predicates.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": custodian_ingestion_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only custodian-ingestion family: {resp}"
    );
}
