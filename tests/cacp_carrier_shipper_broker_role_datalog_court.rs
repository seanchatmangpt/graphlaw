//! Court: CACP CARRIER-SHIPPER-BROKER ROLE family — the Vertical-1 gate
//! datalog-rule aspect (lane D3I-T12-1, DoD -3), mirroring the sibling
//! per-load rate-confirmation court idiom
//! (tests/cacp_nte_rate_confirm_datalog_court.rs <- tests/cacp_coi_datalog_court.rs
//! <- tests/cacp_datalog_court.rs -> tests/genesis_datalog_court.rs).
//!
//! Family (PROPOSED code 0xE143, next unallocated 0xE14x sense after the NTE
//! rate-confirm sibling 0xE141 and its neighbor 0xE142; rows 0xE130..0xE138
//! documented in sjira rules/graphlaw/refusal_registry.toml [cacp_binding];
//! the 0xE13B/0xE141 NTE siblings live at sjira rules/cacp/cacp_nte_rate*.ttl;
//! proposed = true, pending operator ratification — no ratified sense is
//! renumbered, and the co-tenant-owned registry is not edited by this lane):
//!
//!   Family R1 (0xE143): refuse_cacp_0xE143_broker_without_carrier_link(B) :-
//!     broker(B), not links_carrier(B, "yes").
//!   Family R2 (0xE143): refuse_cacp_0xE143_broker_without_shipper_link(B) :-
//!     broker(B), not links_shipper(B, "yes").
//!   Family R3 (0xE143): refuse_cacp_0xE143_role_without_digest_material(E) :-
//!     role_entity(E), not carries_digest(E, "yes").
//!
//! Semantics: a broker role declaration is lawful to actuate only when it
//! names BOTH counterparties (R1: negation-as-failure over the EDB-only
//! links_carrier marker; R2: the same over links_shipper — the two must be
//! independently present so a broker linked to two carriers, or two
//! shippers, fails one family each), and every role payload must name its
//! assignment material as a digest rather than plaintext (R3: negated
//! carries_digest marker over role_entity).
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the carrier-shipper-broker role family — no `*role*.dl` exists under
//! /Users/sac/sjira/rules (checked 2026-12-14); the rule text above is the
//! transcription source and the fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden. Documented rewrites (same house
//! rules as the sibling courts, forced by the strictly 3-ary `[s, p, o]`
//! atom form — see `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: this court is the lane-unique 0xE143
//! carrier-shipper-broker ROLE family (sjira rules/cacp/
//! cacp_carrier_shipper_broker_role.shacl.ttl + fixtures
//! cacp_carrier_shipper_broker_role_{valid,red_witness}.ttl + courts/
//! 188_cacp_carrier_shipper_broker_role_red_witness_court.py); the NTE
//! siblings (0xE13B / 0xE141, cacp_nte_rate*) are disjoint lanes.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE143_broker_without_carrier_link";
const REFUSE_R2: &str = "refuse_cacp_0xE143_broker_without_shipper_link";
const REFUSE_R3: &str = "refuse_cacp_0xE143_role_without_digest_material";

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

/// The carrier-shipper-broker role program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate (`links_carrier`,
/// `links_shipper`, `carries_digest` — no defining clauses), so
/// stratification is lawful.
fn role_rules() -> Vec<Value> {
    let b = "?b";
    let e = "?e";
    vec![
        // Family R1: refuse_cacp_0xE143_broker_without_carrier_link(B) :-
        //   broker(B), not links_carrier(B, "yes").
        rule(
            pos(b, REFUSE_R1, "\"fired\""),
            vec![
                pos(b, "broker", "\"yes\""),
                neg(b, "links_carrier", "\"yes\""),
            ],
        ),
        // Family R2: refuse_cacp_0xE143_broker_without_shipper_link(B) :-
        //   broker(B), not links_shipper(B, "yes").
        rule(
            pos(b, REFUSE_R2, "\"fired\""),
            vec![
                pos(b, "broker", "\"yes\""),
                neg(b, "links_shipper", "\"yes\""),
            ],
        ),
        // Family R3: refuse_cacp_0xE143_role_without_digest_material(E) :-
        //   role_entity(E), not carries_digest(E, "yes").
        rule(
            pos(e, REFUSE_R3, "\"fired\""),
            vec![
                pos(e, "role_entity", "\"yes\""),
                neg(e, "carries_digest", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&role_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling rate-confirmation court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("links_carrier", "is", "edb-only"),
        pos("links_shipper", "is", "edb-only"),
        pos("carries_digest", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the role program over `facts`; return derived facts.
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
    derive_with_rules(role_rules(), facts)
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

// ---- Family R1: broker missing its carrier party --------------------------------

#[test]
fn r1_fires_iff_broker_lacks_carrier_link() {
    // Fired: broker with NO links_carrier fact.
    let fired_case = derive([edb_marker_facts(), vec![pos("b1", "broker", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_R1),
        "broker without a carrier party must fire R1; derived: {fired_case}"
    );

    // Clean: links_carrier(b1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "broker", "\"yes\""),
            pos("b1", "links_carrier", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R1),
        "broker naming its carrier party must NOT fire R1"
    );

    // Boundary: broker linked to a SHIPPER only — links_carrier is absent, so
    // R1 fires even though a references edge exists.
    let wrong_party = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "broker", "\"yes\""),
            pos("b1", "links_shipper", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&wrong_party, REFUSE_R1),
        "a shipper party is not a carrier party: R1 must still fire"
    );

    // Mutant control: neutered broker must silence all three.
    assert!(
        neutered_silent("broker", vec![vec![pos("b1", "broker", "\"yes\"")]]),
        "neutered broker must silence R1..R3"
    );
}

// ---- Family R2: broker missing its shipper party ---------------------------------

#[test]
fn r2_fires_iff_broker_lacks_shipper_link() {
    // Fired: broker with NO links_shipper fact.
    let fired_case = derive([edb_marker_facts(), vec![pos("b1", "broker", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_R2),
        "broker without a shipper party must fire R2: {fired_case}"
    );

    // Clean: both parties present -> no fire on R1 or R2.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "broker", "\"yes\""),
            pos("b1", "links_carrier", "\"yes\""),
            pos("b1", "links_shipper", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R2) && !fired(&clean, REFUSE_R1),
        "fully-linked broker must NOT fire R1 or R2"
    );

    // Boundary: TWO carrier links, no shipper — R2 fires (the shipper join is
    // independent of link count on the carrier side).
    let two_carriers = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "broker", "\"yes\""),
            pos("b1", "links_carrier", "\"yes\""),
            pos("b2", "broker", "\"yes\""),
            pos("b2", "links_carrier", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&two_carriers, REFUSE_R2),
        "carrier links alone never satisfy the shipper join: R2 fires"
    );

    // Mutant control: neutering the negated predicate `links_shipper`
    // renames it to `links_shipper_NEUTERED`, making
    // `not links_shipper_NEUTERED` always true — so R2 FLIPS ON even when
    // `links_shipper` is present on the clean facts.
    let flipped = derive_with_rules(
        neutered_rules("links_shipper"),
        [
            edb_marker_facts(),
            vec![
                pos("b1", "broker", "\"yes\""),
                pos("b1", "links_carrier", "\"yes\""),
                pos("b1", "links_shipper", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&flipped, REFUSE_R2),
        "neutered links_shipper must flip R2 ON on the clean case: {flipped}"
    );
}

// ---- Family R3: role payload carrying plaintext material -------------------------

#[test]
fn r3_fires_iff_role_entity_lacks_digest_material() {
    // Fired: role entity with NO carries_digest fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("e1", "role_entity", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R3),
        "role entity without digest material must fire R3: {fired_case}"
    );

    // Clean: carries_digest(e1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("e1", "role_entity", "\"yes\""),
            pos("e1", "carries_digest", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R3),
        "digest-backed role entity must NOT fire R3"
    );

    // Boundary: a NEGATIVE marker only — negation-as-failure over the EDB
    // means the positive fact is absent, so R3 fires.
    let negative_only = derive([
        edb_marker_facts(),
        vec![
            pos("e1", "role_entity", "\"yes\""),
            pos("e1", "carries_digest", "\"no\""),
        ],
    ]);
    assert!(
        fired(&negative_only, REFUSE_R3),
        "a negative marker is not a positive one: R3 must still fire"
    );

    // Mutant control: neutered role_entity must silence all three.
    assert!(
        neutered_silent(
            "role_entity",
            vec![vec![pos("e1", "role_entity", "\"yes\"")]]
        ),
        "neutered role_entity must silence R1..R3"
    );
}

// ---- Stratification law ----------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_role_family() {
    // All negation targets are EDB-only (no defining clauses), the genesis/
    // cacp idiom: the stratification check must accept the program.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": role_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only role family: {resp}"
    );
}
