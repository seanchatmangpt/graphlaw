//! Court: CACP subcontract-before-dispatch datalog family — the Vertical-1
//! deep gate datalog-rule aspect (lane D3I-DEEP2, DoD -3), mirroring the
//! sibling subcontract court (tests/cacp_subcontract_datalog_court.rs, lane
//! D3I-T2-2), which itself mirrors tests/cacp_coi_datalog_court.rs and
//! tests/cacp_datalog_court.rs / tests/genesis_datalog_court.rs.
//!
//! Family (PROPOSED code 0xE138 ERR_INVALID_TRANSITION, [cacp_binding]
//! PROPOSED band 0xE130-0xE138 in rules/graphlaw/refusal_registry.toml;
//! proposed = true, pending operator ratification. The registry row itself
//! is co-tenant owned and was NOT edited by this lane).
//!
//!   Family D1 (0xE138): refuse_cacp_0xE138_dispatch_without_subcontract(D) :-
//!     dispatch(D), not has_subcontract_derivation(D).
//!   Family D2 (0xE138): refuse_cacp_0xE138_dispatch_derivation_out_of_band(D) :-
//!     dispatch(D), dispatch_derivation(D, R), not receipt_band(R).
//!
//! Semantics (faithful to rules/cacp/subcontract_before_dispatch.shacl.ttl,
//! urn:oid:1.3.6.1.4.1.99999.2.13): a dispatch Activity is lawful to
//! actuate only when (D1) it carries an admitted subcontract receipt
//! derivation at all and (D2) that derivation lands in the reserved receipt
//! band urn:oid:1.3.6.1.4.1.99999.3.*. D1 carries negation-as-failure over
//! the EDB-only `has_subcontract_derivation`; D2 carries negation over the
//! EDB-only `receipt_band` — the genesis/cacp idiom, so the program
//! stratifies above stratum 0.
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the 0xE138 family — the rule text above is the transcription source (the
//! SHACL shape + fixture pair under /Users/sac/sjira/rules/cacp/
//! subcontract_before_dispatch_* are the authored-surface referents; the
//! paired structural court is /Users/sac/sjira/courts/201). The fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the sibling courts, forced by
//! the strictly 3-ary `[s,p,o]` atom form):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure `not has_subcontract_derivation(D)` and
//!   `not receipt_band(R)` stay as negated atoms over EDB-only predicates
//!   (no defining clauses) — the genesis/cacp idiom.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE138_NO_SUB: &str = "refuse_cacp_0xE138_dispatch_without_subcontract";
const REFUSE_0xE138_OUT_OF_BAND: &str = "refuse_cacp_0xE138_dispatch_derivation_out_of_band";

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

/// The subcontract-before-dispatch 0xE138 program (dispatch text, family
/// order). Negated atoms target EDB-only predicates, so stratification is
/// lawful.
fn subcontract_e138_rules() -> Vec<Value> {
    let d = "?d";
    let r = "?r";
    vec![
        // Family D1 (0xE138): refuse_cacp_0xE138_dispatch_without_subcontract(D) :-
        //   dispatch(D), not has_subcontract_derivation(D).
        rule(
            pos(d, REFUSE_0xE138_NO_SUB, "\"fired\""),
            vec![
                pos(d, "dispatch", "\"yes\""),
                neg(d, "has_subcontract_derivation", "\"yes\""),
            ],
        ),
        // Family D2 (0xE138): refuse_cacp_0xE138_dispatch_derivation_out_of_band(D) :-
        //   dispatch(D), dispatch_derivation(D, R), not receipt_band(R).
        rule(
            pos(d, REFUSE_0xE138_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(d, "dispatch", "\"yes\""),
                pos(d, "dispatch_derivation", r),
                neg(r, "receipt_band", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&subcontract_e138_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_comparison_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("has_subcontract_derivation", "is", "edb-only"),
        pos("receipt_band", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_e138_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": subcontract_e138_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE138_NO_SUB, REFUSE_0xE138_OUT_OF_BAND] {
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
    derive_with_rules(subcontract_e138_rules(), facts)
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
    !fired(&resp, REFUSE_0xE138_NO_SUB) && !fired(&resp, REFUSE_0xE138_OUT_OF_BAND)
}

// ---- Family D1: 0xE138 dispatch without subcontract ------------------------------

#[test]
fn d1_fires_iff_dispatch_has_no_subcontract_derivation() {
    // Fired: a dispatch with no derivation fact -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            // no has_subcontract_derivation("d1", "yes") fact -> NAF fires
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE138_NO_SUB),
        "dispatch without subcontract derivation must fire D1; derived: {}",
        fired_case
    );

    // Clean: the derivation exists -> D1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "has_subcontract_derivation", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE138_NO_SUB),
        "derived dispatch must NOT fire D1"
    );

    // Mutant control: neutered body predicate must silence D1.
    assert!(
        neutered_silent("dispatch", vec![vec![pos("d1", "dispatch", "\"yes\"")]],),
        "neutered dispatch must silence D1"
    );
}

// ---- Family D2: 0xE138 derivation out of the receipt band -------------------------

#[test]
fn d2_fires_iff_derivation_is_outside_the_receipt_band() {
    // Fired: derivation to a non-receipt-band IRI (99999.9.9), the band EDB
    // enumerates only the lawful receipt (99999.3.1), so the negated
    // receipt_band(R) atom fires — Poison B of the red witness.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos(
                "d1",
                "dispatch_derivation",
                "\"urn:oid:1.3.6.1.4.1.99999.9.9\"",
            ),
            pos(
                "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                "receipt_band",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE138_OUT_OF_BAND),
        "out-of-band derivation must fire D2; derived: {}",
        fired_case
    );

    // Clean: derivation to an in-band receipt -> D2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("d1", "dispatch", "\"yes\""),
            pos(
                "d1",
                "dispatch_derivation",
                "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
            ),
            pos(
                "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                "receipt_band",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE138_OUT_OF_BAND),
        "in-band derivation must NOT fire D2"
    );

    // Mutant controls for D2's join predicate (positive) and negated atom.
    let d2_facts = vec![vec![
        pos("d1", "dispatch", "\"yes\""),
        pos(
            "d1",
            "dispatch_derivation",
            "\"urn:oid:1.3.6.1.4.1.99999.9.9\"",
        ),
        pos(
            "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
            "receipt_band",
            "\"yes\"",
        ),
    ]];
    let neutered_deriv = derive_with_rules(neutered_rules("dispatch_derivation"), d2_facts);
    assert!(
        !fired(&neutered_deriv, REFUSE_0xE138_OUT_OF_BAND),
        "neutered dispatch_derivation must silence D2: {neutered_deriv}"
    );
    // receipt_band is negated in D2, so neutering it flips D2 ON even when
    // receipt_band holds for the derivation target.
    let neutered_band = derive_with_rules(
        neutered_rules("receipt_band"),
        vec![vec![
            pos("d1", "dispatch", "\"yes\""),
            pos(
                "d1",
                "dispatch_derivation",
                "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
            ),
            pos(
                "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                "receipt_band",
                "\"yes\"",
            ),
        ]],
    );
    assert!(
        fired(&neutered_band, REFUSE_0xE138_OUT_OF_BAND),
        "neutered receipt_band must flip D2 ON even for an in-band receipt: {neutered_band}"
    );
}

// ---- Cross-family: the four red-witness poisons -----------------------------------

#[test]
fn red_witness_poisons_map_to_the_e138_families() {
    // Poison A (no derivation): D1 fires.
    let poison_a = derive([edb_marker_facts(), vec![pos("dA", "dispatch", "\"yes\"")]]);
    assert!(
        fired(&poison_a, REFUSE_0xE138_NO_SUB),
        "Poison A must fire D1"
    );
    // Poison B (out-of-band IRI): D2 fires (D1 does not — the derivation exists).
    let poison_b = derive([
        edb_marker_facts(),
        vec![
            pos("dB", "dispatch", "\"yes\""),
            pos("dB", "has_subcontract_derivation", "\"yes\""),
            pos(
                "dB",
                "dispatch_derivation",
                "\"urn:oid:1.3.6.1.4.1.99999.9.9\"",
            ),
            pos(
                "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                "receipt_band",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        fired(&poison_b, REFUSE_0xE138_OUT_OF_BAND),
        "Poison B must fire D2"
    );
    assert!(
        !fired(&poison_b, REFUSE_0xE138_NO_SUB),
        "Poison B (derivation present) must NOT fire D1"
    );
    // Lawful dispatch (in-band receipt 99999.3.1): neither family fires.
    let lawful = derive([
        edb_marker_facts(),
        vec![
            pos("dL", "dispatch", "\"yes\""),
            pos("dL", "has_subcontract_derivation", "\"yes\""),
            pos(
                "dL",
                "dispatch_derivation",
                "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
            ),
            pos(
                "\"urn:oid:1.3.6.1.4.1.99999.3.1\"",
                "receipt_band",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        !fired(&lawful, REFUSE_0xE138_NO_SUB) && !fired(&lawful, REFUSE_0xE138_OUT_OF_BAND),
        "lawful dispatch must fire neither family"
    );
}
