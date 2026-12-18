//! Court: CACP dispatch-subcontract-ENDORSEMENT CROSS-JOIN datalog family —
//! the Vertical-1 gate datalog-rule aspect (lane D3I-T4-2, DoD -3), sibling
//! to the subcontract family (tests/cacp_subcontract_datalog_court.rs,
//! 0xE13A, lane D3I-T2-2), the rank-integration family
//! (tests/cacp_subcontract_rank_datalog_court.rs, 0xE140), and the COI
//! family (tests/cacp_coi_datalog_court.rs, 0xE139).
//!
//! Family (PROPOSED code 0xE13B, band 0xE13x documented as unallocated space
//! in rules/graphlaw/refusal_registry.toml [cacp_binding]; proposed = true,
//! pending operator ratification — sibling rows 0xE130..0xE138, the COI row
//! 0xE139, and the subcontract row 0xE13A are NOT renumbered and the
//! registry row itself is co-tenant owned and was NOT edited by this lane;
//! the allocation is disclosed here):
//!
//!   Family X1 (0xE13B): refuse_cacp_0xE13B_unendorsed_cross_join(D) :-
//!     dispatch(D), subcontracted(D, P), requires_endorsement(P, "yes"),
//!     not endorsed(P, "yes").
//!   Family X2 (0xE13B): refuse_cacp_0xE13B_endorsement_out_of_order(D) :-
//!     dispatch(D), subcontracted(D, P), endorsement(P, E),
//!     endorsement_ts(E, TE), dispatch_ts(D, TD), not gt(TD, TE).
//!
//! Cross-join semantics: X1 fires ONLY on the three-way join dispatch ×
//! subcontracted × requires_endorsement with endorsement absent
//! (negation-as-failure over the EDB-only `endorsed`). A dispatch that is
//! not subcontracted, or whose provider does not require endorsement, never
//! joins — asserted explicitly as a non-firing leg so the cross-join is
//! load-bearing, not a vacuous universal refusal. X2 carries the ordering
//! law: an endorsement record must be timestamped STRICTLY BEFORE the
//! dispatch it endorses, with negation over the EDB-only `gt` (the
//! subcontract S2 / IFR Family-4 idiom). Both families stratify above
//! stratum 0.
//!
//! Pinned APIs (same seam as the subcontract/COI/IFR courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the endorsement cross-join family — the rule text above is the
//! transcription source. The authored-surface referents are the SHACL shape
//! + fixture pair authored by this lane under /Users/sac/sjira/rules/cacp/
//! (checked 2026-12-14 that no endorsement coverage existed anywhere in
//! either tree before this lane). The fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the sibling courts, forced by
//! the strictly 3-ary `[s,p,o]` atom form):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure `not endorsed(P, "yes")` and `not gt(TD, TE)` stay
//!   as negated atoms over EDB-only predicates (no defining clauses) — the
//!   genesis/cacp idiom.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE13B_CROSS: &str = "refuse_cacp_0xE13B_unendorsed_cross_join";
const REFUSE_0xE13B_ORDER: &str = "refuse_cacp_0xE13B_endorsement_out_of_order";

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The dispatch-subcontract-endorsement cross-join program (dispatch text,
/// family order). Negated atoms target EDB-only predicates, so
/// stratification is lawful.
fn endorsement_rules() -> Vec<Value> {
    let d = "?d";
    let p = "?p";
    let e = "?e";
    let td = "?td";
    let te = "?te";
    vec![
        // Family X1 (0xE13B): refuse_cacp_0xE13B_unendorsed_cross_join(D) :-
        //   dispatch(D), subcontracted(D, P), requires_endorsement(P, "yes"),
        //   not endorsed(P, "yes").
        rule(
            pos(d, REFUSE_0xE13B_CROSS, "\"fired\""),
            vec![
                pos(d, "dispatch", "\"yes\""),
                pos(d, "subcontracted", p),
                pos(p, "requires_endorsement", "\"yes\""),
                neg(p, "endorsed", "\"yes\""),
            ],
        ),
        // Family X2 (0xE13B): refuse_cacp_0xE13B_endorsement_out_of_order(D) :-
        //   dispatch(D), subcontracted(D, P), endorsement(P, E),
        //   endorsement_ts(E, TE), dispatch_ts(D, TD), not gt(TD, TE).
        rule(
            pos(d, REFUSE_0xE13B_ORDER, "\"fired\""),
            vec![
                pos(d, "dispatch", "\"yes\""),
                pos(d, "subcontracted", p),
                pos(p, "endorsement", e),
                pos(e, "endorsement_ts", te),
                pos(d, "dispatch_ts", td),
                neg(td, "gt", te),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&endorsement_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated comparison predicates are enumerated,
/// not derived (mirrors edb_comparison_facts() in the IFR court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("endorsed", "is", "edb-only"),
        pos("gt", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_endorsement_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": endorsement_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE13B_CROSS, REFUSE_0xE13B_ORDER] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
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
    derive_with_rules(endorsement_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// With a body predicate neutered, the SAME injected facts must NOT fire —
/// proving each family's fire is carried by the transcribed body, not by
/// vacuous negation-as-failure.
fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, REFUSE_0xE13B_CROSS) && !fired(&resp, REFUSE_0xE13B_ORDER)
}

// ---- Family X1: 0xE13B unendorsed cross-join ------------------------------------

#[test]
fn x1_fires_iff_cross_join_holds_with_endorsement_absent() {
    // Fired: dispatch × subcontracted × requires_endorsement join with NO
    // endorsed fact -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "\"prov:sub-p1\""),
            pos("\"prov:sub-p1\"", "requires_endorsement", "\"yes\""),
            // no endorsed("prov:sub-p1", "yes") fact -> NAF fires
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE13B_CROSS),
        "unendorsed endorsement-gated subcontract must fire X1; derived: {}",
        fired_case
    );

    // Clean: the endorsement record exists -> X1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "\"prov:sub-p1\""),
            pos("\"prov:sub-p1\"", "requires_endorsement", "\"yes\""),
            pos("\"prov:sub-p1\"", "endorsed", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE13B_CROSS),
        "endorsed subcontract must NOT fire X1"
    );

    // CROSS-JOIN legs: a dispatch that is NOT subcontracted must NOT fire,
    // and a subcontracted dispatch whose provider does NOT require
    // endorsement must NOT fire — the join is the law, not a universal ban.
    let not_subcontracted = derive([edb_marker_facts(), vec![pos("d2", "dispatch", "\"yes\"")]]);
    assert!(
        !fired(&not_subcontracted, REFUSE_0xE13B_CROSS),
        "non-subcontracted dispatch must NOT fire X1"
    );
    let no_endorsement_required = derive([
        edb_marker_facts(),
        vec![
            pos("d3", "dispatch", "\"yes\""),
            pos("d3", "subcontracted", "\"prov:sub-p2\""),
            pos("\"prov:sub-p2\"", "requires_endorsement", "\"no\""),
        ],
    ]);
    assert!(
        !fired(&no_endorsement_required, REFUSE_0xE13B_CROSS),
        "subcontract without endorsement requirement must NOT fire X1"
    );

    // Mutant control: neutered `requires_endorsement` must silence X1 even
    // with the refusing facts present (the negation is NOT vacuous).
    assert!(
        neutered_silent(
            "requires_endorsement",
            vec![vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "\"prov:sub-p1\""),
                pos("\"prov:sub-p1\"", "requires_endorsement", "\"yes\""),
            ]]
        ),
        "neutered requires_endorsement must silence X1"
    );
}

// ---- Family X2: 0xE13B endorsement out of order ---------------------------------

#[test]
fn x2_fires_iff_endorsement_timestamp_does_not_precede_dispatch() {
    // Fired: endorsement timestamped AFTER the dispatch (2026-12-15 >
    // 2026-12-14): the EDB gt enumeration carries only the lawful ordering
    // fact, so the negated gt(TD, TE) atom fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "\"prov:sub-p1\""),
            pos("\"prov:sub-p1\"", "endorsement", "\"endorse-e1\""),
            pos(
                "\"endorse-e1\"",
                "endorsement_ts",
                "\"2026-12-15T00:00:00Z\"",
            ),
            pos("d1", "dispatch_ts", "\"2026-12-14T00:00:00Z\""),
            // gt EDB enumerates ONLY the lawful ordering fact:
            pos("\"2026-12-14T00:00:00Z\"", "gt", "\"2026-12-13T00:00:00Z\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE13B_ORDER),
        "post-hoc endorsement must fire X2; derived: {}",
        fired_case
    );

    // Clean: endorsement (12-13) strictly precedes dispatch (12-14) — the gt
    // EDB fact exists, negation fails, X2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "\"prov:sub-p1\""),
            pos("\"prov:sub-p1\"", "endorsement", "\"endorse-e1\""),
            pos(
                "\"endorse-e1\"",
                "endorsement_ts",
                "\"2026-12-13T00:00:00Z\"",
            ),
            pos("d1", "dispatch_ts", "\"2026-12-14T00:00:00Z\""),
            pos("\"2026-12-14T00:00:00Z\"", "gt", "\"2026-12-13T00:00:00Z\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE13B_ORDER),
        "pre-dispatch endorsement must NOT fire X2"
    );

    // Mutant controls for both join predicates.
    let order_facts = vec![vec![
        pos("d1", "dispatch", "\"yes\""),
        pos("d1", "subcontracted", "\"prov:sub-p1\""),
        pos("\"prov:sub-p1\"", "endorsement", "\"endorse-e1\""),
        pos(
            "\"endorse-e1\"",
            "endorsement_ts",
            "\"2026-12-15T00:00:00Z\"",
        ),
        pos("d1", "dispatch_ts", "\"2026-12-14T00:00:00Z\""),
    ]];
    assert!(
        neutered_silent("endorsement", order_facts.clone()),
        "neutered endorsement must silence X2"
    );
    assert!(
        neutered_silent("endorsement_ts", order_facts),
        "neutered endorsement_ts must silence X2"
    );
}
