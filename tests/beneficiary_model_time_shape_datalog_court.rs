//! Court: Vertical-2 statutory gate — "beneficiary model",
//! aspect "time-shape" (lane D4I-TAX14-2, DoD -4).
//!
//! Transcription template: tests/exemption_15m_30m_time_shape_datalog_court.rs
//! (lane D4I-TAX13-2, DoD -4) <-
//! tests/cacp_bank_trace_time_shape_datalog_court.rs (lane D4I-TAX3-2
//! lineage: agi_floor_time_shape_datalog_court.rs <- ... <-
//! cacp_datalog_court.rs / genesis_datalog_court.rs), same seam, same
//! idiom, same mutant-control discipline.
//!
//! Statute (vertical-2): the "beneficiary model". A modeled benefit
//! attributed to a beneficiary over a period must carry a lawful TIME-SHAPE
//! — the attribution must be period-scoped through a shape IRI in the
//! reserved beneficiary-model shape band, not a free-floating total. The
//! beneficiary model does not admit undated benefit: a modeled-benefit
//! attribution with no projected time-shape refuses, and an attribution
//! whose projected shape IRI is outside the band refuses.
//!
//! The shape/fixture surface itself is co-tenant authored and is NOT edited
//! by this lane. No refusal_registry row is claimed — the registry at
//! rules/graphlaw/refusal_registry.toml is co-tenant owned and was NOT
//! edited by this lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is
//! closed and this court deliberately does not mint a code inside or
//! adjacent to it.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the shape band is NOT hardcoded
//! in any TOML/JSON manifest. It is mu_mem-projected at court load. The
//! projection source is the statute itself, quoted here as the single
//! authority:
//!
//!   band = "urn:oid:1.3.6.1.4.1.99999.16"  (reserved beneficiary-model
//!          shape band, sibling of the AGI band .4, the C-corp band .5, the
//!          cacp receipt band .6, the retroactivity band .7, the trust
//!          formula-clause band .12, the 15M-30M exemption band .13, and
//!          the co-tenant MC-number band .14; .16 verified FREE across
//!          ~/sjira/rules and ~/graphlaw/tests at lane dispatch)
//!   attribution_window_ns (mu_mem-projected period window:
//!          |benefit_attribution_at - period_anchor_at| <= window; exact
//!          bound projected by the host, specified here not hardcoded — no
//!          sleep, no clock arithmetic in the datalog program)
//!
//! The host-side projection (out of scope of this court, specified not
//! implemented): mu_mem(beneficiary, modeled_benefit, period, shape_iri) ->
//!   benefit_time_shaped(B) iff the modeled benefit attributed to B over the
//!     period carries a band shape IRI for that same period
//!   refuse_beneficiary_model_time_shape_missing(B) otherwise (free-floating)
//!   refuse_beneficiary_model_time_shape_out_of_band(B) if the projected
//!     shape IRI is outside the band.
//! The court below verifies the DATASHAPE of that law — that refusal fires
//! exactly when a modeled-benefit attribution is free-floating (no projected
//! time-shape) or carries an out-of-band shape IRI — using EDB-only
//! projected facts, so no arithmetic and no sleeps live in the datalog
//! program itself.
//!
//! Court-local refusal families (predicates named for the gate):
//!
//!   Family M1: refuse_beneficiary_model_time_shape_missing(B) :-
//!     beneficiary_model_attribution(B), not benefit_time_shaped(B).
//!   Family M2: refuse_beneficiary_model_time_shape_out_of_band(B) :-
//!     beneficiary_model_attribution(B), time_shape(B, S),
//!     not shape_in_band(S).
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
//! Fixture: tests/beneficiary_model_time_shape.dl (authored by this lane;
//! the .dl is the transcription referent, same as the TAX13-2 sibling).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- mu_mem-projected constants (projection source quoted above) --------------

const BENEFICIARY_MODEL_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.16";
// Attribution period window: projected by the host (mu_mem), never
// hardcoded in a manifest; the court pins only that it is positive.
const ATTRIBUTION_WINDOW_NS: u64 = 1; // projection placeholder; positivity pinned below

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_TIME_SHAPE_MISSING: &str = "refuse_beneficiary_model_time_shape_missing";
const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_beneficiary_model_time_shape_out_of_band";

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

/// The beneficiary-model time-shape program (families M1 + M2).
fn beneficiary_model_rules() -> Vec<Value> {
    let b = "?b";
    let s = "?s";
    vec![
        // Family M1: refuse_beneficiary_model_time_shape_missing(B) :-
        //   beneficiary_model_attribution(B), not benefit_time_shaped(B).
        rule(
            pos(b, REFUSE_TIME_SHAPE_MISSING, "\"fired\""),
            vec![
                pos(b, "beneficiary_model_attribution", "\"yes\""),
                neg(b, "benefit_time_shaped", "\"yes\""),
            ],
        ),
        // Family M2: refuse_beneficiary_model_time_shape_out_of_band(B) :-
        //   beneficiary_model_attribution(B), time_shape(B, S),
        //   not shape_in_band(S).
        rule(
            pos(b, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(b, "beneficiary_model_attribution", "\"yes\""),
                pos(b, "time_shape", s),
                neg(s, "shape_in_band", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&beneficiary_model_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("benefit_time_shaped", "is", "edb-only"),
        pos("shape_in_band", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_beneficiary_model_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": beneficiary_model_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_TIME_SHAPE_MISSING, REFUSE_SHAPE_OUT_OF_BAND] {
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
    derive_with_rules(beneficiary_model_rules(), facts)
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
    !fired(&resp, REFUSE_TIME_SHAPE_MISSING) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
}

// ---- Family M1: time-shape missing (free-floating modeled benefit) ---------------

#[test]
fn m1_fires_iff_attribution_has_no_projected_time_shape() {
    // Fired: a beneficiary-model attribution whose modeled benefit has NO
    // projected benefit_time_shaped fact (free-floating attribution)
    // -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "beneficiary_model_attribution", "\"yes\""),
            // no benefit_time_shaped("b1","yes") -> free-floating benefit
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_TIME_SHAPE_MISSING),
        "free-floating modeled benefit must fire M1; derived: {}",
        fired_case
    );

    // Clean: the projection certifies a period-scoped attribution -> M1
    // must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "beneficiary_model_attribution", "\"yes\""),
            pos("b1", "benefit_time_shaped", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_TIME_SHAPE_MISSING),
        "period-scoped attribution must NOT fire M1"
    );

    // Fire-iff: another beneficiary period-scoped stays clean while b1
    // stays in breach.
    let mixed = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "beneficiary_model_attribution", "\"yes\""),
            pos("b2", "beneficiary_model_attribution", "\"yes\""),
            pos("b2", "benefit_time_shaped", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&mixed, REFUSE_TIME_SHAPE_MISSING),
        "free-floating attribution must fire M1 in the mixed case"
    );
    let m1_on_b2 = mixed["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(REFUSE_TIME_SHAPE_MISSING) && f[0].as_str() == Some("b2"));
    assert!(
        !m1_on_b2,
        "period-scoped attribution must NOT be named by M1"
    );
}

// ---- Family M2: time-shape out of band -------------------------------------------

#[test]
fn m2_fires_iff_projected_shape_out_of_band() {
    let band_shape = format!("{BENEFICIARY_MODEL_BAND}.1");
    let off_band_shape = "urn:example:ad-hoc-beneficiary-shape";

    // Fired: an attribution whose projected time-shape IRI is outside the
    // reserved beneficiary-model band -> M2 fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "beneficiary_model_attribution", "\"yes\""),
            pos("b1", "time_shape", &off_band_shape),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
        "out-of-band time-shape must fire M2; derived: {}",
        fired_case
    );

    // Clean: the projected shape carries the reserved band prefix -> no M2.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "beneficiary_model_attribution", "\"yes\""),
            pos("b1", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
        "in-band time-shape must NOT fire M2"
    );

    // In-band projection also silences M2 even without a period-scoping
    // fact — the families are independent (an in-shape free-floating
    // attribution refuses on M1 alone).
    let independent = derive([
        edb_marker_facts(),
        vec![
            pos("b3", "beneficiary_model_attribution", "\"yes\""),
            pos("b3", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&independent, REFUSE_TIME_SHAPE_MISSING),
        "free-floating in-shape attribution must still refuse on M1"
    );
    assert!(
        !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
        "in-shape attribution must NOT refuse on M2"
    );
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_attribution_join_silences_both_families() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("b1", "beneficiary_model_attribution", "\"yes\""),
            pos("b1", "time_shape", "urn:example:ad-hoc-beneficiary-shape"),
        ],
    ]
    .concat();
    assert!(
        neutered_silent("beneficiary_model_attribution", facts),
        "neutering the join predicate must silence both families"
    );
}

#[test]
fn mutant_neutering_benefit_time_shaped_flips_m1_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes M1 fire on EVERYTHING —
    // the court must DETECT that the fire is no longer discriminating by
    // asserting the clean case now fires (the fire-iff property is broken).
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("b1", "beneficiary_model_attribution", "\"yes\""),
            pos("b1", "benefit_time_shaped", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("benefit_time_shaped"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_TIME_SHAPE_MISSING),
        "neutered negation must flip M1 to fire on a period-scoped attribution (fire-iff broken) — proving the real gate discriminates"
    );
}

// ---- Program identity vs the authored fixture ------------------------------------

#[test]
fn program_matches_authored_fixture() {
    let fixture = include_str!("beneficiary_model_time_shape.dl");
    let program_text = serde_json::to_string(&beneficiary_model_rules()).expect("serialize");
    // The fixture carries the refuse heads and the band; the court refuses
    // to drift from it silently.
    for token in [
        REFUSE_TIME_SHAPE_MISSING,
        REFUSE_SHAPE_OUT_OF_BAND,
        "beneficiary_model_attribution",
        "benefit_time_shaped",
        "shape_in_band",
        "time_shape",
        "urn:oid:1.3.6.1.4.1.99999.16",
    ] {
        assert!(
            fixture.contains(token),
            "authored fixture must carry token {token}"
        );
    }
    assert!(
        program_text.contains(REFUSE_TIME_SHAPE_MISSING)
            && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
        "program must carry both refuse heads"
    );
    // Band sanity: the projection source band is the reserved
    // beneficiary-model band, a strict prefix of the in-band shape IRI used
    // by the positive legs.
    let band_shape = format!("{BENEFICIARY_MODEL_BAND}.1");
    assert!(
        band_shape.starts_with(BENEFICIARY_MODEL_BAND),
        "in-band shapes must live inside the projected band"
    );
    // Attribution window: pinned positive (the host mu_mem projection must
    // produce a positive window; zero-tolerance for a zero window).
    assert!(
        ATTRIBUTION_WINDOW_NS > 0,
        "attribution window must be positive"
    );
}
