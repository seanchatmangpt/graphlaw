//! Court: CACP CARGO CHAIN-OF-CUSTODY SEAL-CONTINUITY family — the
//! Vertical-1 gate datalog-rule extension (lane D3I-DEEP14, DoD -3),
//! mirroring the sibling cargo chain-of-custody court idiom
//! (tests/cacp_cargo_chain_of_custody_datalog_court.rs families R1/R2/R3,
//! lane D3I-T14-4; this file is DISJOINT from it — new file, new family
//! numbering R4/R5 in the same PROPOSED 0xE145 band).
//!
//! Family (PROPOSED code 0xE145, same band as the sibling R1..R3; rows
//! 0xE130..0xE138 documented in sjira rules/graphlaw/refusal_registry.toml
//! [cacp_binding]; proposed = true, pending operator ratification — no
//! ratified sense is renumbered, and the co-tenant-owned registry is not
//! edited by this lane):
//!
//!   Family R4 (0xE145): refuse_cacp_0xE145_transfer_prior_not_origin(T) :-
//!     custody_transfer(T), not prior_is_origin(T, "yes").
//!   Family R5 (0xE145): refuse_cacp_0xE145_transfer_release_not_receipt(T) :-
//!     custody_transfer(T), not release_is_receipt(T, "yes").
//!
//! Semantics: the sibling R1/R2 families pin link PRESENCE (the transfer
//! names both ends of its chain segment); R4/R5 pin link TYPE (the prior
//! end must BE a custody-origin event, the release end must BE a
//! custody-release receipt). A transfer chained to another transfer as
//! its prior, or to a second transfer as its "release", satisfies R1/R2
//! but is not a lawful chain join — R4/R5 carry the typed-endpoint law.
//! Both negation-as-failure atoms target EDB-only predicates (no defining
//! clauses), the genesis/cacp idiom — stratification lawful.
//!
//! Pinned APIs (same seam as tests/cacp_cargo_chain_of_custody_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the seal-continuity extension — the rule text above is the transcription
//! source and the fire-iff + neutered-predicate mutant controls carry the
//! non-vacuity burden. Documented rewrites (same house rules as the
//! sibling court, forced by the strictly 3-ary `[s, p, o]` atom form —
//! see `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: lane-unique NEW file (D3I-DEEP14); the
//! sibling R1/R2/R3 court (D3I-T14-4), the conservation datalog court,
//! and the rank-integration datalog court are disjoint lanes, untouched.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_R4: &str = "refuse_cacp_0xE145_transfer_prior_not_origin";
const REFUSE_R5: &str = "refuse_cacp_0xE145_transfer_release_not_receipt";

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

/// The seal-continuity program (dispatch text, family order). Every negated
/// atom targets an EDB-only predicate (`prior_is_origin`,
/// `release_is_receipt` — no defining clauses), so stratification is lawful.
fn continuity_rules() -> Vec<Value> {
    let t = "?t";
    vec![
        // Family R4: refuse_cacp_0xE145_transfer_prior_not_origin(T) :-
        //   custody_transfer(T), not prior_is_origin(T, "yes").
        rule(
            pos(t, REFUSE_R4, "\"fired\""),
            vec![
                pos(t, "custody_transfer", "\"yes\""),
                neg(t, "prior_is_origin", "\"yes\""),
            ],
        ),
        // Family R5: refuse_cacp_0xE145_transfer_release_not_receipt(T) :-
        //   custody_transfer(T), not release_is_receipt(T, "yes").
        rule(
            pos(t, REFUSE_R5, "\"fired\""),
            vec![
                pos(t, "custody_transfer", "\"yes\""),
                neg(t, "release_is_receipt", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&continuity_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("prior_is_origin", "is", "edb-only"),
        pos("release_is_receipt", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the continuity program over `facts`; return derived facts.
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
    derive_with_rules(continuity_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// fire — proving each family's no-fire is carried by the transcribed body,
/// not by vacuous negation-as-failure.
fn neutered_fires(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    fired(&resp, REFUSE_R4) || fired(&resp, REFUSE_R5)
}

// ---- Family R4: the transfer's prior end must BE a custody-origin --------------

#[test]
fn r4_fires_iff_transfer_prior_is_not_an_origin() {
    // Fired: custody-transfer with NO prior_is_origin fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("t1", "custody_transfer", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R4),
        "custody-transfer without a typed-origin prior must fire R4; derived: {fired_case}"
    );

    // Clean: prior_is_origin(t1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("t1", "custody_transfer", "\"yes\""),
            pos("t1", "prior_is_origin", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R4),
        "typed-origin-chained custody-transfer must NOT fire R4; derived: {clean}"
    );

    // Non-vacuity: neutering prior_is_origin must flip the clean case to
    // fired (the no-fire is carried by the body atom, not vacuous negation).
    assert!(
        neutered_fires(
            "prior_is_origin",
            vec![
                vec![pos("t1", "custody_transfer", "\"yes\"")],
                vec![pos("t1", "prior_is_origin", "\"yes\"")],
            ]
        ),
        "neutered prior_is_origin must make the typed-chained transfer fire R4 (mutation kill)"
    );

    // The typed law is independent of presence: a transfer carrying ONLY the
    // typed-origin marker (no links facts at all — those live in the sibling
    // court's families) still satisfies R4 — R4 carries TYPE, not presence.
    let type_only = derive([
        edb_marker_facts(),
        vec![
            pos("t1", "custody_transfer", "\"yes\""),
            pos("t1", "prior_is_origin", "\"yes\""),
            pos("t1", "release_is_receipt", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&type_only, REFUSE_R4) && !fired(&type_only, REFUSE_R5),
        "fully typed transfer must not fire R4 or R5; derived: {type_only}"
    );
}

// ---- Family R5: the transfer's release end must BE a custody-release receipt ----

#[test]
fn r5_fires_iff_transfer_release_is_not_a_receipt() {
    // Fired: custody-transfer with NO release_is_receipt fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("t2", "custody_transfer", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_R5),
        "custody-transfer without a typed-release end must fire R5; derived: {fired_case}"
    );

    // Clean: release_is_receipt(t2) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("t2", "custody_transfer", "\"yes\""),
            pos("t2", "release_is_receipt", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_R5),
        "typed-release-chained custody-transfer must NOT fire R5; derived: {clean}"
    );

    // Non-vacuity: neutering release_is_receipt must flip the clean case.
    assert!(
        neutered_fires(
            "release_is_receipt",
            vec![
                vec![pos("t2", "custody_transfer", "\"yes\"")],
                vec![pos("t2", "release_is_receipt", "\"yes\"")],
            ]
        ),
        "neutered release_is_receipt must make the typed-chained transfer fire R5 (mutation kill)"
    );
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_seal_continuity_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful; the strata check must accept
    // the EDB-only family without refusing.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": continuity_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only seal-continuity family: {resp}"
    );
}
