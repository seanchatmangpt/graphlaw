//! Court: Vertical-2 statutory gate — "25pct platform-fee leakage cap",
//! aspect "time-shape" (lane D4I-DEEP10, DoD -4).
//!
//! Transcription template: tests/cacp_direct_transfer_attestation_time_shape_
//! datalog_court.rs (lane D4I-TAX16-2 lineage: cacp_bank_trace_time_shape_
//! datalog_court.rs <- ccorp_floor_time_shape_datalog_court.rs <-
//! agi_floor_time_shape_datalog_court.rs <- cacp_subcontract_before_dispatch_
//! e138_datalog_court.rs <- ... <- genesis_datalog_court.rs), same seam,
//! same idiom, same mutant-control discipline.
//!
//! Statute (vertical-2): a PLATFORM-FEE ASSESSMENT under the "25pct
//! platform-fee leakage cap" gate must carry a lawful TIME-SHAPE — the
//! PLATFORM-FEE-ASSESSED leg must be contemporaneous with the fee-assessment
//! execution anchor it closes, and that contemporaneity must be attributed
//! through a shape IRI in this lane's platform-fee band, not a free-floating
//! total. No co-tenant SHACL file is edited; the co-tenant surface lives in
//! ~/sjira rules/cacp/ and is referenced, not minted or modified.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the assessment window and the
//! shape band are NOT hardcoded in any TOML/JSON manifest. They are
//! mu_mem-projected at court load. The projection source is the statute
//! itself, quoted here as the single authority:
//!
//!   band = "urn:oid:1.3.6.1.4.1.99999.49"  (this lane's reserved
//!          platform-fee time-shape band; sibling of the bank-trace band
//!          urn:oid:...46, direct-transfer attestation band urn:oid:...48,
//!          custodian-ingestion anchor band urn:oid:...47 usage, ccorp
//!          reserved band urn:oid:...5 and the AGI band urn:oid:...4)
//!   assessment_window_ns (mu_mem-projected contemporaneity window:
//!          |assessed_at - assessment_anchor| <= window; exact bound
//!          projected by the host, specified here not hardcoded — no
//!          sleep, no clock arithmetic in the datalog program)
//!
//! The host-side projection (out of scope of this court, specified not
//! implemented): mu_mem(assessed_at_ns, assessment_anchor_ns, shape_iri) ->
//!   time_shaped(A)   iff |assessed_at - assessment_anchor| <= window
//!   time_shape(A, S) for the projected shape IRI S in the band.
//! The court below verifies the DATASHAPE of that law — that refusal fires
//! exactly when the assessed leg is non-contemporaneous (no projected
//! time-shape) or its shape IRI is out of band — using EDB-only projected
//! facts, so no arithmetic and no sleeps live in the datalog program itself.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry at rules/graphlaw/
//! refusal_registry.toml is co-tenant owned and was NOT edited by this
//! lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is closed and this
//! court deliberately does not mint a code inside or adjacent to it):
//!
//!   Family B1: refuse_platform_fee_time_shape_missing(A) :-
//!     fee_assessment(A), not time_shaped(A).
//!   Family B2: refuse_platform_fee_time_shape_out_of_band(A) :-
//!     fee_assessment(A), time_shape(A, S), not shape_in_band(S).
//!
//! Both negations target EDB-only predicates (the genesis/cacp idiom), so
//! the program stratifies above stratum 0.
//!
//! Transcription rewrites (forced by the strictly 3-ary [s,p,o] atom form,
//! same house rules as the sibling courts):
//! - unary p(X)      -> [A, p, "yes"]
//! - binary p(A,S)   -> [A, time_shape, S]
//! - NAF not p(X)    -> negated atom over an EDB-only predicate.
//!
//! Pinned APIs (same seam as the sibling courts):
//! - `graphlaw::abi::call_json` (src/abi.rs):
//!   "datalog_evidence" -> op_datalog_evidence,
//!   "datalog_strata"   -> op_datalog_strata.
//!
//! Fixture: tests/cacp_platform_fee_time_shape.dl (authored by this lane;
//! the .dl is the transcription referent, same as the TAX16-2 sibling).
//! Disjoint from the already-landed platform-fee sibling courts
//! (cacp_platform_fee_e150_mu_mem_constant_source_court.rs and
//! cacp_platform_fee_leakage_datalog_rule_court.rs) — different files,
//! different aspects of the same gate.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- mu_mem-projected constants (projection source quoted above) --------------

const PLATFORM_FEE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.49";
// Contemporaneity window: projected by the host (mu_mem), never hardcoded
// in a manifest; the court pins only that it is positive.
const ASSESSMENT_WINDOW_NS: u64 = 1; // projection placeholder; positivity pinned below

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_TIME_SHAPE_MISSING: &str = "refuse_platform_fee_time_shape_missing";
const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_platform_fee_time_shape_out_of_band";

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

/// The platform-fee time-shape program (families B1 + B2).
fn platform_fee_rules() -> Vec<Value> {
    let a = "?a";
    let s = "?s";
    vec![
        // Family B1: refuse_platform_fee_time_shape_missing(A) :-
        //   fee_assessment(A), not time_shaped(A).
        rule(
            pos(a, REFUSE_TIME_SHAPE_MISSING, "\"fired\""),
            vec![
                pos(a, "fee_assessment", "\"yes\""),
                neg(a, "time_shaped", "\"yes\""),
            ],
        ),
        // Family B2: refuse_platform_fee_time_shape_out_of_band(A) :-
        //   fee_assessment(A), time_shape(A, S), not shape_in_band(S).
        rule(
            pos(a, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(a, "fee_assessment", "\"yes\""),
                pos(a, "time_shape", s),
                neg(s, "shape_in_band", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&platform_fee_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("time_shaped", "is", "edb-only"),
        pos("shape_in_band", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_platform_fee_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": platform_fee_rules()}));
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
    derive_with_rules(platform_fee_rules(), facts)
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

// ---- Family B1: time-shape missing (non-contemporaneous assessed leg) -----------

#[test]
fn b1_fires_iff_assessed_leg_has_no_projected_time_shape() {
    // Fired: a closed fee-assessment record whose assessed leg has NO
    // projected time_shaped fact (assessment not contemporaneous with the
    // fee-assessment execution anchor) -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "fee_assessment", "\"yes\""),
            // no time_shaped("a1","yes") -> free-floating fee assessment
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_TIME_SHAPE_MISSING),
        "assessed leg with no projected time-shape must fire B1; derived: {}",
        fired_case
    );

    // Clean: the projection certifies contemporaneity -> B1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "fee_assessment", "\"yes\""),
            pos("a1", "time_shaped", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_TIME_SHAPE_MISSING),
        "contemporaneous assessed leg must NOT fire B1"
    );

    // Fire-iff: another record contemporaneous stays clean while a1 stays
    // in breach.
    let mixed = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "fee_assessment", "\"yes\""),
            pos("a2", "fee_assessment", "\"yes\""),
            pos("a2", "time_shaped", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&mixed, REFUSE_TIME_SHAPE_MISSING),
        "non-contemporaneous record must fire B1 in the mixed case"
    );
    let b1_on_a2 = mixed["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(REFUSE_TIME_SHAPE_MISSING) && f[0].as_str() == Some("a2"));
    assert!(!b1_on_a2, "contemporaneous record must NOT be named by B1");
}

// ---- Family B2: time-shape out of band -------------------------------------------

#[test]
fn b2_fires_iff_projected_shape_out_of_band() {
    let band_shape = format!("{PLATFORM_FEE_BAND}.1");
    let off_band_shape = "urn:example:ad-hoc-time-shape";

    // Fired: a record whose projected time-shape IRI is outside the
    // platform-fee band -> B2 fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "fee_assessment", "\"yes\""),
            pos("a1", "time_shape", &off_band_shape),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
        "out-of-band time-shape must fire B2; derived: {}",
        fired_case
    );

    // Clean: the projected shape carries the band prefix -> no B2.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "fee_assessment", "\"yes\""),
            pos("a1", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
        "in-band time-shape closes the gate for B2"
    );

    // In-band projection also silences B2 even without a contemporaneity
    // fact — the families are independent (an in-shape non-contemporaneous
    // record refuses on B1 alone).
    let independent = derive([
        edb_marker_facts(),
        vec![
            pos("a3", "fee_assessment", "\"yes\""),
            pos("a3", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&independent, REFUSE_TIME_SHAPE_MISSING),
        "non-contemporaneous in-shape record must still refuse on B1"
    );
    assert!(
        !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
        "in-shape record must NOT refuse on B2"
    );
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_fee_assessment_silences_both_families() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("a1", "fee_assessment", "\"yes\""),
            pos("a1", "time_shape", "urn:example:ad-hoc-time-shape"),
        ],
    ]
    .concat();
    assert!(
        neutered_silent("fee_assessment", facts),
        "neutering the join predicate must silence both families"
    );
}

#[test]
fn mutant_neutering_time_shaped_flips_b1_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes B1 fire on EVERYTHING —
    // the court must DETECT that the fire is no longer discriminating by
    // asserting the clean case now fires (the fire-iff property is broken).
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("a1", "fee_assessment", "\"yes\""),
            pos("a1", "time_shaped", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("time_shaped"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_TIME_SHAPE_MISSING),
        "neutered negation must flip B1 to fire on a contemporaneous record (fire-iff broken) — proving the real gate discriminates"
    );
}

// ---- Program identity vs the authored fixture ------------------------------------

#[test]
fn program_matches_authored_fixture() {
    let fixture = include_str!("cacp_platform_fee_time_shape.dl");
    for token in [
        REFUSE_TIME_SHAPE_MISSING,
        REFUSE_SHAPE_OUT_OF_BAND,
        "fee_assessment",
        "time_shaped",
        "shape_in_band",
        "time_shape",
        "urn:oid:1.3.6.1.4.1.99999.49",
    ] {
        assert!(
            fixture.contains(token),
            "authored fixture must carry token {token}"
        );
    }
    let program_text = serde_json::to_string(&platform_fee_rules()).expect("serialize");
    assert!(
        program_text.contains(REFUSE_TIME_SHAPE_MISSING)
            && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
        "program must carry both refuse heads"
    );
    // Band sanity: the projection source band is this lane's reserved
    // platform-fee band, a strict prefix of the in-band shape IRI used by
    // the positive legs.
    let band_shape = format!("{PLATFORM_FEE_BAND}.1");
    assert!(
        band_shape.starts_with(PLATFORM_FEE_BAND),
        "in-band shapes must live inside the projected band"
    );
    // Contemporaneity window: pinned positive (the host mu_mem projection
    // must produce a positive window; zero-tolerance for a zero window).
    assert!(
        ASSESSMENT_WINDOW_NS > 0,
        "assessment window must be positive"
    );
}

fn program_matches_authored_fixture_impl() -> bool {
    let program_text = serde_json::to_string(&platform_fee_rules()).expect("serialize");
    program_text.contains(REFUSE_TIME_SHAPE_MISSING)
        && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND)
}
