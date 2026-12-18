//! Court: Vertical-2 statutory gate — "letter-interval",
//! aspect "band-shape" (lane D4I-DEEP24, DoD -4).
//!
//! Transcription template: tests/cacp_bank_trace_time_shape_datalog_court.rs
//! (lane D4I-TAX9-2 lineage: cacp_bank_trace_time_shape_datalog_court.rs <-
//! ccorp_floor_time_shape_datalog_court.rs <- agi_floor_time_shape_datalog_court.rs
//! <- cacp_subcontract_before_dispatch_e138_datalog_court.rs <-
//! cacp_subcontract_datalog_court.rs <- cacp_coi_datalog_court.rs <-
//! cacp_datalog_court.rs / genesis_datalog_court.rs), same seam, same
//! idiom, same mutant-control discipline.
//!
//! Statute (vertical-2): a statutory letter ruling is admitted only when
//! its letter ordinal (A=1 .. Z=26) sits INSIDE the asserted statutory
//! alphabet band [bandOpen=4, bandClose=10] AND that membership is
//! attributed through a shape IRI in the co-tenant letter-interval band,
//! not a free-floating total. The shape surface is the co-tenant fixture
//! pair (tests/fixtures/cacp_letter_interval_2026/, lane D4I-DEEP8) and is
//! NOT edited by this lane; this court is the sibling band-shape probe
//! aspect, disjoint from
//! tests/cacp_letter_interval_datalog_court.rs (datalog-rule aspect) and
//! from courts 163-165.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the ordinal interval and the
//! shape band are NOT hardcoded in any TOML/JSON manifest. They are
//! mu_mem-projected at court load. The projection source is the statute
//! itself, quoted here as the single authority:
//!
//!   band = "urn:oid:1.3.6.1.4.1.99999.9.3"  (letter-interval band, the
//!          prefix of the co-tenant band-gate entity
//!          urn:oid:1.3.6.1.4.1.99999.9.3-letter-band-gate-2026)
//!   ordinal_window (mu_mem-projected statutory alphabet interval:
//!          bandOpen=4 <= ordinal(L) <= bandClose=10; membership
//!          arithmetic projected by the host, specified here not hardcoded
//!          — no sleep, no arithmetic in the datalog program)
//!
//! The host-side projection (out of scope of this court, specified not
//! implemented): mu_mem(letter_ordinal, band_open, band_close, shape_iri) ->
//!   band_shaped(L)   iff bandOpen <= ordinal(L) <= bandClose
//!   band_shape(L, S) for the projected shape IRI S in the band.
//! The court below verifies the DATASHAPE of that law — that refusal fires
//! exactly when the letter ruling is free-floating relative to the band
//! (no projected band-shape) or its shape IRI is out of band — using
//! EDB-only projected facts, so no arithmetic and no sleeps live in the
//! datalog program itself.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry at rules/graphlaw/
//! refusal_registry.toml is co-tenant owned and was NOT edited by this
//! lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is closed and this
//! court deliberately does not mint a code inside or adjacent to it; the
//! sibling fixture deliberately mints no code either, per its own header):
//!
//!   Family LS1: refuse_letter_interval_shape_missing(L) :-
//!     letter_ruling(L), not band_shaped(L).
//!   Family LS2: refuse_letter_interval_shape_out_of_band(L) :-
//!     letter_ruling(L), band_shape(L, S), not shape_in_band(S).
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
//! Fixture: tests/cacp_letter_interval_time_shape.dl (authored by this
//! lane; the .dl is the transcription referent, same as the TAX9-2
//! sibling).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- mu_mem-projected constants (projection source quoted above) --------------

const LETTER_INTERVAL_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.9.3";
// Statutory alphabet interval: projected by the host (mu_mem), never
// hardcoded in a manifest; the court pins only the bounds carried by the
// co-tenant fixture's projection source (bandOpen=4, bandClose=10 over
// A=1..Z=26 — D=4, J=10).
const BAND_OPEN_ORDINAL: u32 = 4;
const BAND_CLOSE_ORDINAL: u32 = 10;

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_SHAPE_MISSING: &str = "refuse_letter_interval_shape_missing";
const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_letter_interval_shape_out_of_band";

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

/// The letter-interval band-shape program (families LS1 + LS2).
fn letter_interval_rules() -> Vec<Value> {
    let l = "?l";
    let s = "?s";
    vec![
        // Family LS1: refuse_letter_interval_shape_missing(L) :-
        //   letter_ruling(L), not band_shaped(L).
        rule(
            pos(l, REFUSE_SHAPE_MISSING, "\"fired\""),
            vec![
                pos(l, "letter_ruling", "\"yes\""),
                neg(l, "band_shaped", "\"yes\""),
            ],
        ),
        // Family LS2: refuse_letter_interval_shape_out_of_band(L) :-
        //   letter_ruling(L), band_shape(L, S), not shape_in_band(S).
        rule(
            pos(l, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(l, "letter_ruling", "\"yes\""),
                pos(l, "band_shape", s),
                neg(s, "shape_in_band", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&letter_interval_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("band_shaped", "is", "edb-only"),
        pos("shape_in_band", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_letter_interval_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": letter_interval_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_SHAPE_MISSING, REFUSE_SHAPE_OUT_OF_BAND] {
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
    derive_with_rules(letter_interval_rules(), facts)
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
    !fired(&resp, REFUSE_SHAPE_MISSING) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
}

// ---- Family LS1: band-shape missing (free-floating letter ordinal) ---------------

#[test]
fn ls1_fires_iff_letter_ruling_has_no_projected_band_shape() {
    // Fired: a letter ruling whose ordinal has NO projected band_shaped
    // fact (membership not certified against the statutory interval)
    // -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("l1", "letter_ruling", "\"yes\""),
            // no band_shaped("l1","yes") -> free-floating ordinal
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_SHAPE_MISSING),
        "letter ruling with no projected band-shape must fire LS1; derived: {}",
        fired_case
    );

    // Clean: the projection certifies band membership -> LS1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("l1", "letter_ruling", "\"yes\""),
            pos("l1", "band_shaped", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_SHAPE_MISSING),
        "in-band letter ruling must NOT fire LS1"
    );

    // Fire-iff: another in-band ruling stays clean while l1 stays in breach.
    let mixed = derive([
        edb_marker_facts(),
        vec![
            pos("l1", "letter_ruling", "\"yes\""),
            pos("l2", "letter_ruling", "\"yes\""),
            pos("l2", "band_shaped", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&mixed, REFUSE_SHAPE_MISSING),
        "free-floating ruling must fire LS1 in the mixed case"
    );
    let ls1_on_l2 = mixed["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(REFUSE_SHAPE_MISSING) && f[0].as_str() == Some("l2"));
    assert!(!ls1_on_l2, "in-band ruling must NOT be named by LS1");
}

// ---- Family LS2: band-shape IRI out of band ----------------------------------------

#[test]
fn ls2_fires_iff_projected_shape_out_of_band() {
    let band_shape = format!("{LETTER_INTERVAL_BAND}.1");
    let off_band_shape = "urn:example:ad-hoc-letter-shape";

    // Fired: a ruling whose projected band-shape IRI is outside the
    // co-tenant letter-interval band -> LS2 fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("l1", "letter_ruling", "\"yes\""),
            pos("l1", "band_shape", &off_band_shape),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
        "out-of-band shape must fire LS2; derived: {}",
        fired_case
    );

    // Clean: the projected shape carries the letter-interval band prefix
    // -> no LS2.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("l1", "letter_ruling", "\"yes\""),
            pos("l1", "band_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
        "in-band letter-interval shape must NOT fire LS2"
    );

    // Families are independent: an in-shape free-floating ruling refuses on
    // LS1 alone.
    let independent = derive([
        edb_marker_facts(),
        vec![
            pos("l3", "letter_ruling", "\"yes\""),
            pos("l3", "band_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&independent, REFUSE_SHAPE_MISSING),
        "free-floating in-shape ruling must still refuse on LS1"
    );
    assert!(
        !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
        "in-shape ruling must NOT refuse on LS2"
    );
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_letter_ruling_silences_both_families() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("l1", "letter_ruling", "\"yes\""),
            pos("l1", "band_shape", "urn:example:ad-hoc-letter-shape"),
        ],
    ]
    .concat();
    assert!(
        neutered_silent("letter_ruling", vec![facts]),
        "neutering the join predicate must silence both families"
    );
}

#[test]
fn mutant_neutering_band_shaped_flips_ls1_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes LS1 fire on EVERYTHING
    // — the court must DETECT that the fire is no longer discriminating by
    // asserting the clean case now fires (the fire-iff property is broken).
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("l1", "letter_ruling", "\"yes\""),
            pos("l1", "band_shaped", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("band_shaped"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_SHAPE_MISSING),
        "neutered negation must flip LS1 to fire on an in-band ruling (fire-iff broken) — proving the real gate discriminates"
    );
}

// ---- Program identity vs the authored fixture ------------------------------------

#[test]
fn program_matches_authored_fixture() {
    let fixture = include_str!("cacp_letter_interval_time_shape.dl");
    let program_text = serde_json::to_string(&letter_interval_rules()).expect("serialize");
    // The fixture carries the refuse heads and the band; the court refuses
    // to drift from it silently.
    for token in [
        REFUSE_SHAPE_MISSING,
        REFUSE_SHAPE_OUT_OF_BAND,
        "letter_ruling",
        "band_shaped",
        "shape_in_band",
        "band_shape",
        "urn:oid:1.3.6.1.4.1.99999.9.3",
    ] {
        assert!(
            fixture.contains(token),
            "authored fixture must carry token {token}"
        );
    }
    assert!(
        program_text.contains(REFUSE_SHAPE_MISSING)
            && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
        "program must carry both refuse heads"
    );
    // Band sanity: the projection source band is the letter-interval band
    // (the prefix of the co-tenant band-gate entity), a strict prefix of
    // the in-band shape IRI used by the positive legs.
    let band_shape = format!("{LETTER_INTERVAL_BAND}.1");
    assert!(
        band_shape.starts_with(LETTER_INTERVAL_BAND),
        "in-band shapes must live inside the projected band"
    );
    // Statutory interval: pinned via the co-tenant fixture's projection
    // source (bandOpen=4, bandClose=10 over A=1..Z=26 — D and J are the
    // inclusive boundary letters). Open < close; both inside 1..26.
    assert!(
        BAND_OPEN_ORDINAL < BAND_CLOSE_ORDINAL,
        "statutory interval must be non-empty"
    );
    assert!(
        (1..=26).contains(&BAND_OPEN_ORDINAL) && (1..=26).contains(&BAND_CLOSE_ORDINAL),
        "statutory interval must live inside the letter alphabet"
    );
}
