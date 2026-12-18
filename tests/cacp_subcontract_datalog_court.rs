//! Court: CACP subcontract-before-dispatch datalog family — the Vertical-1
//! gate datalog-rule aspect (lane D3I-T2-2, DoD -3), mirroring the sibling
//! COI vertical (tests/cacp_coi_datalog_court.rs, lane D3I-T1-2), which
//! itself mirrors tests/cacp_datalog_court.rs / tests/genesis_datalog_court.rs.
//!
//! Family (PROPOSED code 0xE13A, band 0xE13x documented as unallocated space
//! in rules/graphlaw/refusal_registry.toml [cacp_binding]; proposed = true,
//! pending operator ratification — sibling rows 0xE130..0xE139 follow the
//! same convention and are NOT renumbered. The registry row itself is
//! co-tenant owned and was NOT edited by this lane; the allocation is
//! disclosed here):
//!
//!   Family S1 (0xE13A): refuse_cacp_0xE13A_unauthorized_subcontract(D) :-
//!     dispatch(D), subcontracted(D, P), not has_subcontract_auth(P, "yes").
//!   Family S2 (0xE13A): refuse_cacp_0xE13A_subcontract_out_of_order(D) :-
//!     dispatch(D), subcontracted(D, P), subcontract_auth(P, A),
//!     dispatch_ts(D, TD), auth_ts(A, TA), not gt(TD, TA).
//!
//! Semantics: a subcontracted dispatch is lawful to actuate only AFTER a
//! subcontract authorization record exists that (S1) exists at all and (S2)
//! is timestamped strictly before the dispatch. S1 carries
//! negation-as-failure over the EDB-only `has_subcontract_auth`; S2 carries
//! negation over the EDB-only `gt` (the IFR court Family-4 idiom), so the
//! program stratifies above stratum 0.
//!
//! Pinned APIs (same seam as the COI/IFR courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the subcontract family — the rule text above is the transcription source
//! (the SHACL shape + fixture pair authored by this lane under
//! /Users/sac/sjira/rules/cacp/ are the authored-surface referents, checked
//! 2026-12-14 that no `*subcontract*.dl` exists). The fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the COI/IFR courts, forced by
//! the strictly 3-ary `[s,p,o]` atom form):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure `not has_subcontract_auth(P, "yes")` and
//!   `not gt(TD, TA)` stay as negated atoms over EDB-only predicates
//!   (no defining clauses) — the genesis/cacp idiom.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE13A_UNAUTH: &str = "refuse_cacp_0xE13A_unauthorized_subcontract";
const REFUSE_0xE13A_ORDER: &str = "refuse_cacp_0xE13A_subcontract_out_of_order";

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

/// The subcontract-before-dispatch program (dispatch text, family order).
/// Negated atoms target EDB-only predicates, so stratification is lawful.
fn subcontract_rules() -> Vec<Value> {
    let d = "?d";
    let p = "?p";
    let a = "?a";
    let td = "?td";
    let ta = "?ta";
    vec![
        // Family S1 (0xE13A): refuse_cacp_0xE13A_unauthorized_subcontract(D) :-
        //   dispatch(D), subcontracted(D, P), not has_subcontract_auth(P, "yes").
        rule(
            pos(d, REFUSE_0xE13A_UNAUTH, "\"fired\""),
            vec![
                pos(d, "dispatch", "\"yes\""),
                pos(d, "subcontracted", p),
                neg(p, "has_subcontract_auth", "\"yes\""),
            ],
        ),
        // Family S2 (0xE13A): refuse_cacp_0xE13A_subcontract_out_of_order(D) :-
        //   dispatch(D), subcontracted(D, P), subcontract_auth(P, A),
        //   dispatch_ts(D, TD), auth_ts(A, TA), not gt(TD, TA).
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

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&subcontract_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated comparison predicates are enumerated,
/// not derived (mirrors edb_comparison_facts() in the IFR court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("has_subcontract_auth", "is", "edb-only"),
        pos("gt", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_subcontract_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": subcontract_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE13A_UNAUTH, REFUSE_0xE13A_ORDER] {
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
    derive_with_rules(subcontract_rules(), facts)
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
    !fired(&resp, REFUSE_0xE13A_UNAUTH) && !fired(&resp, REFUSE_0xE13A_ORDER)
}

// ---- Family S1: 0xE13A unauthorized subcontract --------------------------------

#[test]
fn s1_fires_iff_subcontracted_provider_has_no_auth() {
    // Fired: a subcontracted dispatch with no authorization record.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "\"prov:sub-a\""),
            // no has_subcontract_auth("prov:sub-a", "yes") fact -> NAF fires
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE13A_UNAUTH),
        "subcontracted dispatch without authorization must fire S1; derived: {}",
        fired_case
    );

    // Clean: the authorization record exists -> S1 must NOT fire.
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

    // Non-subcontracted dispatch must not fire (the subcontracted join is the law).
    let non_sub = derive([edb_marker_facts(), vec![pos("d2", "dispatch", "\"yes\"")]]);
    assert!(
        !fired(&non_sub, REFUSE_0xE13A_UNAUTH),
        "non-subcontracted dispatch must NOT fire S1"
    );

    // Mutant control: neutered `subcontracted` must silence S1.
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

// ---- Family S2: 0xE13A out-of-order authorization ------------------------------

#[test]
fn s2_fires_iff_auth_timestamp_does_not_precede_dispatch() {
    // Fired: auth timestamped AFTER the dispatch (2026-12-15 > 2026-12-14):
    // the EDB gt enumeration carries only the lawful pair, so the negated
    // gt(TD, TA) atom fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "\"prov:sub-a\""),
            pos("\"prov:sub-a\"", "subcontract_auth", "\"auth-a1\""),
            pos("d1", "dispatch_ts", "\"2026-12-14T00:00:00Z\""),
            pos("\"auth-a1\"", "auth_ts", "\"2026-12-15T00:00:00Z\""),
            // gt EDB enumerates ONLY the lawful ordering fact:
            pos("\"2026-12-14T00:00:00Z\"", "gt", "\"2026-12-13T00:00:00Z\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE13A_ORDER),
        "post-hoc authorization must fire S2; derived: {}",
        fired_case
    );

    // Clean: auth (12-13) strictly precedes dispatch (12-14) — the gt EDB
    // fact exists, negation fails, S2 must NOT fire.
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

    // Mutant controls for S2's join predicates (target S2 only; S1 fires
    // independently because has_subcontract_auth is absent in these facts).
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
