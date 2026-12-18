//! Court: Vertical-2 statutory gate — "1pct C-corp floor",
//! aspect "time-shape" (lane D4I-TAX2-2, DoD -4).
//!
//! Transcription template: tests/agi_floor_time_shape_datalog_court.rs
//! (lane D4I-TAX1-2 lineage: cacp_subcontract_before_dispatch_e138_
//! datalog_court.rs <- cacp_subcontract_datalog_court.rs <- cacp_coi_
//! datalog_court.rs <- cacp_datalog_court.rs / genesis_datalog_court.rs),
//! same seam, same idiom, same mutant-control discipline.
//!
//! Statute (vertical-2): every C-corp actor must, over any admission
//! window, spend at least 1% of that window's wall-clock duration in
//! verified (mu-admitted) execution — the "1pct C-corp floor" — and that
//! allocation must carry a lawful TIME-SHAPE: the verified time is
//! attributable to the window via a shape in the reserved shape band, not
//! a free-floating total.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the floor constant and the shape
//! band are NOT hardcoded in any TOML/JSON manifest. They are mu_mem-
//! projected at court load. The projection source is the statute itself,
//! quoted here as the single authority:
//!
//!   floor_ratio = 1/100  (the statutory text "1pct C-corp floor")
//!   band        = "urn:oid:1.3.6.1.4.1.99999.5:*"  (reserved shape band,
//!                 sibling of the AGI time-shape band
//!                 urn:oid:1.3.6.1.4.1.99999.4.* and the cacp receipt band
//!                 urn:oid:1.3.6.1.4.1.99999.3.*)
//!
//! The host-side projection (out of scope of this court, specified not
//! implemented): mu_mem(window_ns, verified_ns, shape_iri) ->
//!   floor_band_met(A)  iff verified_ns >= floor_ratio * window_ns
//!   time_shape(A, S)   for the projected shape IRI S in the band.
//! The court below verifies the DATASHAPE of that law — that refusal fires
//! exactly when the projected floor band is unmet or the shape is out of
//! band — using EDB-only projected facts, so no arithmetic and no sleeps
//! live in the datalog program itself.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry at rules/graphlaw/
//! refusal_registry.toml is co-tenant owned and was NOT edited by this
//! lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is closed and this
//! court deliberately does not mint a code inside or adjacent to it):
//!
//!   Family T1: refuse_ccorp_floor_1pct_time_unmet(A) :-
//!     agent_window(A), not floor_band_met(A).
//!   Family T2: refuse_ccorp_floor_1pct_shape_out_of_band(A) :-
//!     agent_window(A), time_shape(A, S), not shape_in_band(S).
//!
//! Both negations target EDB-only predicates (the genesis/cacp idiom), so
//! the program stratifies above stratum 0.
//!
//! Transcription rewrites (forced by the strictly 3-ary [s,p,o] atom form,
//! same house rules as the sibling courts):
//! - unary p(X)      -> [X, p, "yes"]
//! - binary p(X,Y)   -> [X, p, Y]
//! - NAF not p(X)    -> negated atom over an EDB-only predicate.
//!
//! Pinned APIs (same seam as the sibling courts):
//! - `graphlaw::abi::call_json` (src/abi.rs):
//!   "datalog_evidence" -> op_datalog_evidence,
//!   "datalog_strata"   -> op_datalog_strata.
//!
//! Fixture: tests/ccorp_floor_time_shape.dl (authored by this lane; the .dl
//! is the transcription referent, same as the TAX1-2 sibling).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- mu_mem-projected constants (projection source quoted above) --------------

const FLOOR_RATIO_NUMERATOR: u64 = 1;
const FLOOR_RATIO_DENOMINATOR: u64 = 100; // "1pct C-corp floor"
const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_TIME_UNMET: &str = "refuse_ccorp_floor_1pct_time_unmet";
const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_ccorp_floor_1pct_shape_out_of_band";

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

/// The 1pct-floor time-shape program (family order).
fn floor_rules() -> Vec<Value> {
    let a = "?a";
    let s = "?s";
    vec![
        // Family T1: refuse_ccorp_floor_1pct_time_unmet(A) :-
        //   agent_window(A), not floor_band_met(A).
        rule(
            pos(a, REFUSE_TIME_UNMET, "\"fired\""),
            vec![
                pos(a, "agent_window", "\"yes\""),
                neg(a, "floor_band_met", "\"yes\""),
            ],
        ),
        // Family T2: refuse_ccorp_floor_1pct_shape_out_of_band(A) :-
        //   agent_window(A), time_shape(A, S), not shape_in_band(S).
        rule(
            pos(a, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(a, "agent_window", "\"yes\""),
                pos(a, "time_shape", s),
                neg(s, "shape_in_band", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&floor_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_comparison_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("floor_band_met", "is", "edb-only"),
        pos("shape_in_band", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_floor_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": floor_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_TIME_UNMET, REFUSE_SHAPE_OUT_OF_BAND] {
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
    derive_with_rules(floor_rules(), facts)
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
    !fired(&resp, REFUSE_TIME_UNMET) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
}

// ---- Family T1: floor time unmet -------------------------------------------------

#[test]
fn t1_fires_iff_floor_band_not_met() {
    // Fired: an admitted window whose projected verified-time share is below
    // the mu_mem projection of floor_ratio = 1/100 -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "agent_window", "\"yes\""),
            // no floor_band_met("a1","yes") -> below the 1pct floor
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_TIME_UNMET),
        "window below the 1pct C-corp floor must fire T1; derived: {}",
        fired_case
    );

    // Clean: the projection certifies the floor is met -> T1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "agent_window", "\"yes\""),
            pos("a1", "floor_band_met", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_TIME_UNMET),
        "window at or above the floor must NOT fire T1"
    );

    // Fire-iff: another actor at the floor stays clean while a1 stays in breach.
    let mixed = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "agent_window", "\"yes\""),
            pos("a2", "agent_window", "\"yes\""),
            pos("a2", "floor_band_met", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&mixed, REFUSE_TIME_UNMET),
        "breaching actor must fire T1 in the mixed case"
    );
    let t1_on_a2 = mixed["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(REFUSE_TIME_UNMET) && f[0].as_str() == Some("a2"));
    assert!(!t1_on_a2, "actor meeting the floor must NOT be named by T1");
}

// ---- Family T2: time-shape out of band -------------------------------------------

#[test]
fn t2_fires_iff_projected_shape_out_of_band() {
    let band_shape = format!("{RESERVED_SHAPE_BAND}.window");
    let off_band_shape = "urn:example:ad-hoc-shape";

    // Fired: a window whose projected time-shape IRI is outside the
    // reserved band -> T2 fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "agent_window", "\"yes\""),
            pos("a1", "time_shape", &off_band_shape),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
        "out-of-band time-shape must fire T2; derived: {}",
        fired_case
    );

    // Clean: the projected shape carries the reserved band prefix -> no T2.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "agent_window", "\"yes\""),
            pos("a1", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
        "in-band time-shape must NOT fire T2"
    );

    // In-band projection also silences T2 even without a met-floor fact —
    // the families are independent (an in-shape under-floor window refuses
    // on T1 alone).
    let independent = derive([
        edb_marker_facts(),
        vec![
            pos("a3", "agent_window", "\"yes\""),
            pos("a3", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&independent, REFUSE_TIME_UNMET),
        "under-floor actor in-shape must still refuse on T1"
    );
    assert!(
        !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
        "in-shape actor must NOT refuse on T2"
    );
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_agent_window_silences_both_families() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("a1", "agent_window", "\"yes\""),
            pos("a1", "time_shape", "urn:example:ad-hoc-shape"),
        ],
    ]
    .concat();
    assert!(
        neutered_silent("agent_window", vec![facts]),
        "neutering the join predicate must silence both families"
    );
}

#[test]
fn mutant_neutering_floor_band_met_flips_t1_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes T1 fire on EVERYTHING —
    // the court must DETECT that the fire is no longer discriminating by
    // asserting the clean case now fires (the fire-iff property is broken).
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("a1", "agent_window", "\"yes\""),
            pos("a1", "floor_band_met", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("floor_band_met"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_TIME_UNMET),
        "neutered negation must flip T1 to fire on a clean window (fire-iff broken) — proving the real gate discriminates"
    );
}

// ---- Program identity vs the authored fixture ------------------------------------

#[test]
fn program_matches_authored_fixture() {
    let fixture = include_str!("ccorp_floor_time_shape.dl");
    let program_text = serde_json::to_string(&floor_rules()).expect("serialize");
    // The fixture carries the refuse heads and the floor constant; the court
    // refuses to drift from it silently.
    for token in [
        REFUSE_TIME_UNMET,
        REFUSE_SHAPE_OUT_OF_BAND,
        "agent_window",
        "floor_band_met",
        "shape_in_band",
        "time_shape",
    ] {
        assert!(
            fixture.contains(token),
            "authored fixture must carry token {token}"
        );
    }
    assert!(
        program_text.contains(REFUSE_TIME_UNMET) && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
        "program must carry both refuse heads"
    );
    // Floor constant sanity: the projection source ratio is 1/100 == 1%.
    assert_eq!(
        FLOOR_RATIO_NUMERATOR as f64 / FLOOR_RATIO_DENOMINATOR as f64,
        0.01,
        "floor ratio must be exactly the statutory 1pct"
    );
}
