//! Court: CACP pre-dispatch Conflict-Of-Interest (COI) verification family —
//! the Vertical-1 gate datalog-rule aspect (lane D3I-T1-2), mirroring the
//! CACP IFR court idiom (tests/cacp_datalog_court.rs, which itself mirrors
//! tests/genesis_datalog_court.rs).
//!
//! Family (PROPOSED code 0xE139, band 0xE13x documented as unallocated space
//! in rules/graphlaw/refusal_registry.toml [cacp_binding]; proposed = true,
//! pending operator ratification — the sibling rows 0xE130..0xE138 follow the
//! same convention and are NOT renumbered):
//!
//!   Family C1 (0xE139): refuse_cacp_0xE139_coi_violation(D) :-
//!     dispatch(D), dispatcher(D, A), dispatch_target(D, B), coi_link(A, B).
//!   Family C2 (0xE139): refuse_cacp_0xE139_coi_disclosure_missing(D) :-
//!     dispatch(D), not has_coi_disclosure(D, "yes").
//!
//! Semantics: a dispatch is lawful to actuate only after pre-dispatch COI
//! verification — (C1) no conflict-of-interest link between dispatcher and
//! dispatch target, and (C2) a positive COI disclosure record exists. C2
//! carries negation-as-failure (EDB-only `has_coi_disclosure`), so the
//! program stratifies above stratum 0.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the COI family — no `*coi*.dl` exists under /Users/sac/sjira/rules
//! (checked 2026-12-14); the rule text above is the transcription source and
//! the fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden. Documented rewrites (same house rules as the IFR court, forced by
//! the strictly 3-ary `[s,p,o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure `not has_coi_disclosure(D, "yes")` stays as a
//!   negated atom over an EDB-only predicate (no defining clauses) — the
//!   genesis/cacp idiom.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE139_COI_LINK: &str = "refuse_cacp_0xE139_coi_violation";
const REFUSE_0xE139_DISCLOSURE: &str = "refuse_cacp_0xE139_coi_disclosure_missing";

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

/// The COI program (dispatch text, family order). The negated atom in C2
/// targets the EDB-only `has_coi_disclosure` (no defining clauses), so
/// stratification is lawful.
fn coi_rules() -> Vec<Value> {
    let d = "?d";
    let a = "?a";
    let b = "?b";
    vec![
        // Family C1 (0xE139): refuse_cacp_0xE139_coi_violation(D) :-
        //   dispatch(D), dispatcher(D, A), dispatch_target(D, B), coi_link(A, B).
        rule(
            pos(d, REFUSE_0xE139_COI_LINK, "\"fired\""),
            vec![
                pos(d, "dispatch", "\"yes\""),
                pos(d, "dispatcher", a),
                pos(d, "dispatch_target", b),
                pos(a, "coi_link", b),
            ],
        ),
        // Family C2 (0xE139): refuse_cacp_0xE139_coi_disclosure_missing(D) :-
        //   dispatch(D), not has_coi_disclosure(D, "yes").
        rule(
            pos(d, REFUSE_0xE139_DISCLOSURE, "\"fired\""),
            vec![
                pos(d, "dispatch", "\"yes\""),
                neg(d, "has_coi_disclosure", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&coi_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker fact so the comparison predicate is enumerated, not
/// derived (mirrors edb_comparison_facts() in the IFR court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("coi_link", "is", "edb-only"),
        pos("has_coi_disclosure", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_coi_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": coi_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE139_COI_LINK, REFUSE_0xE139_DISCLOSURE] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(
        max >= 1,
        "C2 negation-carrying program needs strata above 0"
    );
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the COI program over `facts`; return the derived facts response.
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
    derive_with_rules(coi_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// NOT fire the targeted head — proving the family's fire above is carried
/// by the transcribed body, not by vacuous negation-as-failure.
fn neutered_silent(predicate: &str, refuse: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, refuse)
}

// ---- Family C1: coi_link between dispatcher and target --------------------------

#[test]
fn c1_fires_iff_coi_link_joins_dispatcher_and_target() {
    // Fired case: dispatch d1, dispatcher a1, target b1, coi_link(a1, b1).
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "dispatcher", "\"actor/a1\""),
            pos("d1", "dispatch_target", "\"target/b1\""),
            pos("\"actor/a1\"", "coi_link", "\"target/b1\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE139_COI_LINK),
        "coi_link between dispatcher and target must fire 0xE139; derived: {}",
        fired_case
    );

    // Boundary: coi_link in the WRONG DIRECTION (b1 -> a1) must NOT fire —
    // the rule reads coi_link(A, B) with A the dispatcher, B the target.
    let clean_wrong_direction = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "dispatcher", "\"actor/a1\""),
            pos("d1", "dispatch_target", "\"target/b1\""),
            pos("\"target/b1\"", "coi_link", "\"actor/a1\""),
        ],
    ]);
    assert!(
        !fired(&clean_wrong_direction, REFUSE_0xE139_COI_LINK),
        "reverse-direction coi_link must NOT fire C1 (join order is the law)"
    );

    // Unrelated actors: no fire.
    let clean_unlinked = derive([
        edb_marker_facts(),
        vec![
            pos("d2", "dispatch", "\"yes\""),
            pos("d2", "dispatcher", "\"actor/a2\""),
            pos("d2", "dispatch_target", "\"target/b2\""),
            pos("\"actor/a2\"", "coi_link", "\"target/z9\""),
        ],
    ]);
    assert!(
        !fired(&clean_unlinked, REFUSE_0xE139_COI_LINK),
        "coi_link to an unrelated third party must NOT fire C1"
    );

    // Mutant control: neutered coi_link must not fire under the fired facts.
    assert!(
        neutered_silent(
            "coi_link",
            REFUSE_0xE139_COI_LINK,
            vec![vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "dispatcher", "\"actor/a1\""),
                pos("d1", "dispatch_target", "\"target/b1\""),
                pos("\"actor/a1\"", "coi_link", "\"target/b1\""),
            ]],
        ),
        "neutered coi_link must silence C1"
    );
}

// ---- Family C2: missing pre-dispatch COI disclosure ------------------------------

#[test]
fn c2_fires_iff_no_positive_disclosure_exists() {
    // Fired: dispatch with NO has_coi_disclosure fact.
    let fired_case = derive([edb_marker_facts(), vec![pos("d1", "dispatch", "\"yes\"")]]);
    assert!(
        fired(&fired_case, REFUSE_0xE139_DISCLOSURE),
        "dispatch without a COI disclosure must fire C2; derived: {}",
        fired_case
    );

    // Clean: positive disclosure present -> no fire.
    let clean_disclosed = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "has_coi_disclosure", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean_disclosed, REFUSE_0xE139_DISCLOSURE),
        "dispatch with a positive disclosure must NOT fire C2"
    );

    // Boundary: only a NEGATIVE disclosure present — negation-as-failure over
    // the EDB means the positive fact is absent, so C2 fires.
    let fired_negative_only = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "has_coi_disclosure", "\"no\""),
        ],
    ]);
    assert!(
        fired(&fired_negative_only, REFUSE_0xE139_DISCLOSURE),
        "a negative disclosure is not a positive one: C2 must still fire"
    );

    // Mutant control: neutered dispatch must silence BOTH families (no
    // dispatch fact -> no rule body matches).
    let no_dispatch = derive_with_rules(
        neutered_rules("dispatch"),
        [vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "has_coi_disclosure", "\"no\""),
        ]],
    );
    assert!(
        !fired(&no_dispatch, REFUSE_0xE139_COI_LINK)
            && !fired(&no_dispatch, REFUSE_0xE139_DISCLOSURE),
        "neutered dispatch must silence both C1 and C2"
    );
}

// ---- Cross-family: an unlawful dispatch is refused by BOTH families ---------------

#[test]
fn coi_linked_undisclosed_dispatch_is_refused_by_both_families() {
    let resp = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "dispatcher", "\"actor/a1\""),
            pos("d1", "dispatch_target", "\"target/b1\""),
            pos("\"actor/a1\"", "coi_link", "\"target/b1\""),
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_0xE139_COI_LINK) && fired(&resp, REFUSE_0xE139_DISCLOSURE),
        "an undisclosed coi-linked dispatch must be refused by both families: {resp}"
    );
}
