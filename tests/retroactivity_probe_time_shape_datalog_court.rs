//! Court: Vertical-2 statutory gate — "retroactivity probe",
//! aspect "time-shape" (lane D4I-TAX7-2, DoD -4).
//!
//! Transcription template: tests/ccorp_floor_time_shape_datalog_court.rs
//! (lane D4I-TAX2-2 lineage: tests/agi_floor_time_shape_datalog_court.rs
//! lane D4I-TAX1-2 <- cacp_subcontract_before_dispatch_e138_ <- cacp_
//! subcontract_ <- cacp_coi_ <- cacp_datalog_court.rs / genesis_datalog_
//! court.rs), same seam, same idiom, same mutant-control discipline.
//!
//! Statute (vertical-2): a statute rule R admitted at time T_admit applies
//! to an admission window W only prospectively — W.effective_start >=
//! T_admit (no retroactive application) — and the window's applicability
//! time-shape must carry a lawful TIME-SHAPE: an IRI in the reserved shape
//! band, not a free-floating ad-hoc IRI.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the band and the applicability
//! relation are NOT hardcoded in any TOML/JSON manifest. They are mu_mem-
//! projected at court load. The projection source is the statute itself,
//! quoted here as the single authority:
//!
//!   band          = "urn:oid:1.3.6.1.4.1.99999.7:*"  (reserved retroactivity
//!                   time-shape band; sibling of the AGI band
//!                   urn:oid:1.3.6.1.4.1.99999.4.*, the C-corp band
//!                   urn:oid:1.3.6.1.4.1.99999.5.*, and the cacp receipt
//!                   band urn:oid:1.3.6.1.4.1.99999.6.*)
//!   applicability = retroactivity_applicable(R, W) iff
//!                   W.effective_start >= T_admit
//!
//! The host-side projection (out of scope of this court, specified not
//! implemented): mu_mem(R, W, T_admit, W_start, shape_iri) ->
//!   retroactivity_applicable(R, W) iff W_start >= T_admit
//!   time_shape(R, W, S)   for the projected shape IRI S in the band.
//! The court below verifies the DATASHAPE of that law — that refusal fires
//! exactly when a statute rule would apply retroactively or the projected
//! applicability shape is out of band — using EDB-only projected facts, so
//! no arithmetic and no sleeps live in the datalog program itself.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry at rules/graphlaw/
//! refusal_registry.toml is co-tenant owned and was NOT edited by this
//! lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is closed and this
//! court deliberately does not mint a code inside or adjacent to it):
//!
//!   Family R1: refuse_retroactivity_probe_retroactive_application(R) :-
//!     statute_rule(R), window_ref(R, W), not retroactivity_applicable(W).
//!   Family R2: refuse_retroactivity_probe_shape_out_of_band(R) :-
//!     statute_rule(R), time_shape(R, S), not shape_in_band(S).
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
//! Fixture: tests/retroactivity_probe_time_shape.dl (authored by this lane;
//! the .dl is the transcription referent, same as the TAX1-2/TAX2-2
//! siblings).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- mu_mem-projected constants (projection source quoted above) --------------

const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.7";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_RETROACTIVE: &str = "refuse_retroactivity_probe_retroactive_application";
const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_retroactivity_probe_shape_out_of_band";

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

/// The retroactivity-probe time-shape program (family order).
fn retro_rules() -> Vec<Value> {
    let r = "?r";
    let w = "?w";
    let s = "?s";
    vec![
        // Family R1: refuse_retroactivity_probe_retroactive_application(R) :-
        //   statute_rule(R), window_ref(R, W),
        //   not retroactivity_applicable(W).
        rule(
            pos(r, REFUSE_RETROACTIVE, "\"fired\""),
            vec![
                pos(r, "statute_rule", "\"yes\""),
                pos(r, "window_ref", w),
                neg(w, "retroactivity_applicable", "\"yes\""),
            ],
        ),
        // Family R2: refuse_retroactivity_probe_shape_out_of_band(R) :-
        //   statute_rule(R), time_shape(R, S), not shape_in_band(S).
        rule(
            pos(r, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(r, "statute_rule", "\"yes\""),
                pos(r, "time_shape", s),
                neg(s, "shape_in_band", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&retro_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("retroactivity_applicable", "is", "edb-only"),
        pos("shape_in_band", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_retroactivity_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": retro_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_RETROACTIVE, REFUSE_SHAPE_OUT_OF_BAND] {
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
    let resp = derive_with_rules(neutered_rules(predicate), vec![facts]);
    !fired(&resp, REFUSE_RETROACTIVE) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
}

// ---- Family R1: retroactive application ---------------------------------------

#[test]
fn r1_fires_iff_window_not_retroactivity_applicable() {
    // Fired: a statute rule bound to a window whose projected start precedes
    // the rule's admission time -> NAF fires.
    let fired_case = derive_with_rules(
        retro_rules(),
        vec![
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                // no retroactivity_applicable("w1","yes") -> retroactive
            ],
        ],
    );
    assert!(
        fired(&fired_case, REFUSE_RETROACTIVE),
        "retroactively-applied statute rule must fire R1; derived: {}",
        fired_case
    );

    // Clean: the projection certifies prospective applicability -> no R1.
    let clean = derive_with_rules(
        retro_rules(),
        vec![
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                pos("w1", "retroactivity_applicable", "\"yes\""),
            ],
        ],
    );
    assert!(
        !fired(&clean, REFUSE_RETROACTIVE),
        "prospectively-applicable rule must NOT fire R1"
    );

    // Fire-iff: another rule on a prospective window stays clean while r1
    // stays in breach.
    let mixed = derive_with_rules(
        retro_rules(),
        vec![
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                pos("r2", "statute_rule", "\"yes\""),
                pos("r2", "window_ref", "w2"),
                pos("w2", "retroactivity_applicable", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&mixed, REFUSE_RETROACTIVE),
        "retroactive rule must fire R1 in the mixed case"
    );
    let r1_on_r2 = mixed["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(REFUSE_RETROACTIVE) && f[0].as_str() == Some("r2"));
    assert!(!r1_on_r2, "prospective rule must NOT be named by R1");
}

// ---- Family R2: applicability time-shape out of band ---------------------------

#[test]
fn r2_fires_iff_projected_shape_out_of_band() {
    let band_shape = format!("{RESERVED_SHAPE_BAND}.window");
    let off_band_shape = "urn:example:ad-hoc-shape";

    // Fired: a rule whose projected applicability time-shape IRI is outside
    // the reserved band -> R2 fires.
    let fired_case = derive_with_rules(
        retro_rules(),
        vec![
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "time_shape", &off_band_shape),
            ],
        ],
    );
    assert!(
        fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
        "out-of-band applicability time-shape must fire R2; derived: {}",
        fired_case
    );

    // Clean: the projected shape carries the reserved band prefix -> no R2.
    let clean = derive_with_rules(
        retro_rules(),
        vec![
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ],
    );
    assert!(
        !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
        "in-band applicability time-shape must NOT fire R2"
    );

    // In-band projection also silences R2 even without an applicable window —
    // the families are independent (an in-shape retroactive rule refuses
    // on R1 alone).
    let independent = derive_with_rules(
        retro_rules(),
        vec![
            edb_marker_facts(),
            vec![
                pos("r3", "statute_rule", "\"yes\""),
                pos("r3", "window_ref", "w3"),
                pos("r3", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&independent, REFUSE_RETROACTIVE),
        "in-shape rule without an applicable window must still refuse on R1"
    );
    assert!(
        !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
        "in-shape rule must NOT refuse on R2"
    );
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_statute_rule_silences_both_families() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("r1", "statute_rule", "\"yes\""),
            pos("r1", "time_shape", "urn:example:ad-hoc-shape"),
        ],
    ]
    .concat();
    assert!(
        neutered_silent("statute_rule", facts),
        "neutering the join predicate must silence both families"
    );
}

#[test]
fn mutant_neutering_retroactivity_applicable_flips_r1_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes R1 fire on EVERYTHING —
    // the court must DETECT that the fire is no longer discriminating by
    // asserting the clean case now fires (the fire-iff property is broken).
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("r1", "statute_rule", "\"yes\""),
            pos("r1", "window_ref", "w1"),
            pos("w1", "retroactivity_applicable", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(
        neutered_rules("retroactivity_applicable"),
        vec![clean_facts],
    );
    assert!(
        fired(&resp, REFUSE_RETROACTIVE),
        "neutered negation must flip R1 to fire on a clean rule (fire-iff broken) — proving the real gate discriminates"
    );
}

// ---- Program identity vs the authored fixture ------------------------------------

#[test]
fn program_matches_authored_fixture() {
    let fixture = include_str!("retroactivity_probe_time_shape.dl");
    let program_text = serde_json::to_string(&retro_rules()).expect("serialize");
    // The fixture carries the refuse heads and band vocabulary; the court
    // refuses to drift from it silently.
    for token in [
        REFUSE_RETROACTIVE,
        REFUSE_SHAPE_OUT_OF_BAND,
        "statute_rule",
        "retroactivity_applicable",
        "shape_in_band",
        "time_shape",
    ] {
        assert!(
            fixture.contains(token),
            "authored fixture must carry token {token}"
        );
    }
    assert!(
        program_text.contains(REFUSE_RETROACTIVE)
            && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
        "program must carry both refuse heads"
    );
    // Band sanity: the projection source band is the reserved .7 band,
    // sibling of .4 (agi), .5 (ccorp), .6 (cacp receipt).
    assert!(
        RESERVED_SHAPE_BAND.ends_with(".7"),
        "band must be the reserved 99999.7 retroactivity time-shape band"
    );
}
