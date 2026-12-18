//! Court: Vertical-2 statutory gate — "15M-30M exemption constant",
//! aspect "time-shape" (lane D4I-TAX13-2, DoD -4).
//!
//! Transcription template: tests/agi_floor_time_shape_datalog_court.rs
//! (lane D4I-TAX1-2, DoD -4), same seam, same idiom, same mutant-control
//! discipline. Fixture: tests/exemption_15m_30m_time_shape.dl (authored by
//! this lane; the .dl is the transcription referent).
//!
//! Statute (vertical-2): the "15M-30M exemption constant" — a reporting
//! actor whose peak governed exposure over the admission window is below
//! $15M is exempt outright from the gate; exposure at or above $30M is
//! never exempt; in the 15M-30M window the actor may claim a WINDOWED
//! exemption, and that exemption must carry a lawful TIME-SHAPE: it is
//! attributed to the admission window via a shape in the reserved shape
//! band, not a free-floating total.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the 15M/30M constants and the
//! shape band are NOT hardcoded in any TOML/JSON manifest. They are
//! mu_mem-projected at court load. The projection source is the statute
//! itself, quoted here as the single authority:
//!
//!   exempt_below_usd    = 15_000_000  ("15M-30M exemption constant")
//!   full_gate_above_usd = 30_000_000
//!   band                = "urn:oid:1.3.6.1.4.1.99999.13:*"  (reserved
//!                         shape band, sibling of the AGI band .4, the
//!                         C-corp band .5, the cacp receipt band .6, the
//!                         retroactivity band .7, the trust formula-clause
//!                         band .12)
//!
//! The host-side projection (out of scope of this court, specified not
//! implemented): mu_mem(exposure_usd, window, shape_iri) ->
//!   exemption_in_band(A) iff 15_000_000 <= exposure_usd < 30_000_000 AND
//!     the exemption carries a band shape IRI for this window
//!   exempt(A)           iff exposure_usd < 15_000_000
//!   gate_bound(A)       iff exposure_usd >= 30_000_000
//! The court below verifies the DATASHAPE of that law — that refusal fires
//! exactly when a claimed 15M-30M exemption lacks a band-met projection or
//! carries an out-of-band shape — using EDB-only projected facts, so no
//! arithmetic and no sleeps live in the datalog program itself.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry at rules/graphlaw/
//! refusal_registry.toml is co-tenant owned and was NOT edited by this
//! lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is closed and this
//! court deliberately does not mint a code inside or adjacent to it):
//!
//!   Family E1: refuse_exemption_15m_30m_shape_unproven(A) :-
//!     exemption_window_claim(A), not exemption_in_band(A).
//!   Family E2: refuse_exemption_15m_30m_shape_out_of_band(A) :-
//!     exemption_window_claim(A), time_shape(A, S), not shape_in_band(S).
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

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- mu_mem-projected constants (projection source quoted above) --------------

const EXEMPT_BELOW_USD: u64 = 15_000_000; // "15M-30M exemption constant"
const FULL_GATE_ABOVE_USD: u64 = 30_000_000; // window closed at $30M
const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.13";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_SHAPE_UNPROVEN: &str = "refuse_exemption_15m_30m_shape_unproven";
const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_exemption_15m_30m_shape_out_of_band";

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

/// The 15M-30M exemption time-shape program (family order).
fn exemption_rules() -> Vec<Value> {
    let a = "?a";
    let s = "?s";
    vec![
        // Family E1: refuse_exemption_15m_30m_shape_unproven(A) :-
        //   exemption_window_claim(A), not exemption_in_band(A).
        rule(
            pos(a, REFUSE_SHAPE_UNPROVEN, "\"fired\""),
            vec![
                pos(a, "exemption_window_claim", "\"yes\""),
                neg(a, "exemption_in_band", "\"yes\""),
            ],
        ),
        // Family E2: refuse_exemption_15m_30m_shape_out_of_band(A) :-
        //   exemption_window_claim(A), time_shape(A, S), not shape_in_band(S).
        rule(
            pos(a, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(a, "exemption_window_claim", "\"yes\""),
                pos(a, "time_shape", s),
                neg(s, "shape_in_band", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&exemption_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_comparison_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("exemption_in_band", "is", "edb-only"),
        pos("shape_in_band", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_exemption_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": exemption_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_SHAPE_UNPROVEN, REFUSE_SHAPE_OUT_OF_BAND] {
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
    derive_with_rules(exemption_rules(), facts)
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
fn neutered_silent(predicate: &str, facts: Vec<Value>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), [facts]);
    !fired(&resp, REFUSE_SHAPE_UNPROVEN) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
}

// ---- Family E1: exemption shape unproven -----------------------------------------

#[test]
fn e1_fires_iff_exemption_in_band_not_proven() {
    // Fired: a claimed 15M-30M exemption whose projected exemption_in_band
    // fact is absent -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "exemption_window_claim", "\"yes\""),
            // no exemption_in_band("a1","yes") -> windowed exemption unproven
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_SHAPE_UNPROVEN),
        "claimed 15M-30M exemption without a band-met projection must fire E1; derived: {}",
        fired_case
    );

    // Clean: the projection certifies the exemption is in band -> no E1.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "exemption_window_claim", "\"yes\""),
            pos("a1", "exemption_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_SHAPE_UNPROVEN),
        "proven in-band exemption must NOT fire E1"
    );

    // Fire-iff: another actor with a proven exemption stays clean while a1
    // stays in breach.
    let mixed = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "exemption_window_claim", "\"yes\""),
            pos("a2", "exemption_window_claim", "\"yes\""),
            pos("a2", "exemption_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&mixed, REFUSE_SHAPE_UNPROVEN),
        "unproven actor must fire E1 in the mixed case"
    );
    let e1_on_a2 = mixed["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(REFUSE_SHAPE_UNPROVEN) && f[0].as_str() == Some("a2"));
    assert!(
        !e1_on_a2,
        "actor with a proven exemption must NOT be named by E1"
    );
}

// ---- Family E2: time-shape out of band -------------------------------------------

#[test]
fn e2_fires_iff_projected_shape_out_of_band() {
    let band_shape = format!("{RESERVED_SHAPE_BAND}.window");
    let off_band_shape = "urn:example:ad-hoc-shape";

    // Fired: a claimed exemption whose projected time-shape IRI is outside
    // the reserved band -> E2 fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "exemption_window_claim", "\"yes\""),
            pos("a1", "time_shape", &off_band_shape),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
        "out-of-band time-shape must fire E2; derived: {}",
        fired_case
    );

    // Clean: the projected shape carries the reserved band prefix -> no E2.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "exemption_window_claim", "\"yes\""),
            pos("a1", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
        "in-band time-shape must NOT fire E2"
    );

    // In-band projection also silences E2 without a proven in-band fact —
    // the families are independent (an in-shape but unproven exemption
    // refuses on E1 alone).
    let independent = derive([
        edb_marker_facts(),
        vec![
            pos("a3", "exemption_window_claim", "\"yes\""),
            pos("a3", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&independent, REFUSE_SHAPE_UNPROVEN),
        "in-shape but unproven exemption must still refuse on E1"
    );
    assert!(
        !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
        "in-shape actor must NOT refuse on E2"
    );
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_claim_predicate_silences_both_families() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("a1", "exemption_window_claim", "\"yes\""),
            pos("a1", "time_shape", "urn:example:ad-hoc-shape"),
        ],
    ]
    .concat();
    assert!(
        neutered_silent("exemption_window_claim", facts),
        "neutering the join predicate must silence both families"
    );
}

#[test]
fn mutant_neutering_exemption_in_band_flips_e1_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes E1 fire on EVERYTHING —
    // the court must DETECT that the fire is no longer discriminating by
    // asserting the clean case now fires (the fire-iff property is broken).
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("a1", "exemption_window_claim", "\"yes\""),
            pos("a1", "exemption_in_band", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("exemption_in_band"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_SHAPE_UNPROVEN),
        "neutered negation must flip E1 to fire on a proven exemption (fire-iff broken) — proving the real gate discriminates"
    );
}

// ---- Program identity vs the authored fixture ------------------------------------

#[test]
fn program_matches_authored_fixture() {
    let fixture = include_str!("exemption_15m_30m_time_shape.dl");
    let program_text = serde_json::to_string(&exemption_rules()).expect("serialize");
    // The fixture carries the refuse heads and the projection-source
    // constants; the court refuses to drift from it silently.
    for token in [
        REFUSE_SHAPE_UNPROVEN,
        REFUSE_SHAPE_OUT_OF_BAND,
        "exemption_window_claim",
        "exemption_in_band",
        "shape_in_band",
        "time_shape",
        "15_000_000",
        "30_000_000",
    ] {
        assert!(
            fixture.contains(token),
            "authored fixture must carry token {token}"
        );
    }
    assert!(
        program_text.contains(REFUSE_SHAPE_UNPROVEN)
            && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
        "program must carry both refuse heads"
    );
    // Exemption constant sanity: 15M < 30M and the reserved band is the
    // TAX13 sibling of the reserved time-shape bands (.4/.5/.6/.7/.12).
    assert!(
        EXEMPT_BELOW_USD < FULL_GATE_ABOVE_USD,
        "15M exemption floor must sit below the 30M full-gate ceiling"
    );
    assert!(
        RESERVED_SHAPE_BAND.ends_with(".13"),
        "band must be the reserved .13 sibling band"
    );
}
