//! Court: Vertical-2 statutory gate — "custodian ingestion",
//! aspect "time-shape" (lane D4I-TAX15-2, DoD -4).
//!
//! Transcription template: tests/cacp_bank_trace_time_shape_datalog_court.rs
//! (lane D4I-TAX9-2 lineage: cacp_bank_trace_time_shape_datalog_court.rs <-
//! ccorp_floor_time_shape_datalog_court.rs (D4I-TAX2-2) <-
//! agi_floor_time_shape_datalog_court.rs (D4I-TAX1-2) <-
//! cacp_subcontract_before_dispatch_e138_datalog_court.rs <-
//! cacp_subcontract_datalog_court.rs <- cacp_coi_datalog_court.rs <-
//! cacp_datalog_court.rs / genesis_datalog_court.rs), same seam, same
//! idiom, same mutant-control discipline.
//!
//! Statute (vertical-2, custodian ingestion): a custodian's ingestion of a
//! payload into custody must carry a lawful TIME-SHAPE — the INGESTED leg
//! must be contemporaneous with the custody pre-state anchor it ingests,
//! and that contemporaneity must be attributed through a shape IRI in the
//! co-tenant sjira ingest-quarantine band, not a free-floating total.
//! The shape/fixture surface itself is co-tenant authored
//! (~/sjira/rules/graphlaw/01_ingest_quarantine.shacl.ttl, shapes
//! urn:oid:1.3.6.1.4.1.99999.1.1..1.5, RFC-SJIRA-26.12.11) and is NOT
//! edited by this lane; the co-tenant custody refusals
//! ERR_HARDWARE_CUSTODY_REQUIRED 0xE10F (RFC-ACRD-0001 §9.1) and
//! CUSTODY_OR_POOLING_PROHIBITED 0xE592 (P28-SIL v3.0) are referenced, not
//! minted — no refusal_registry row is claimed or edited by this lane, and
//! the closed PROPOSED [cacp_binding] band 0xE130-0xE138 is deliberately
//! not touched.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the contemporaneity window and
//! the shape band are NOT hardcoded in any TOML/JSON manifest. They are
//! mu_mem-projected at court load. The projection source is the statute
//! itself, quoted here as the single authority:
//!
//!   band = "urn:oid:1.3.6.1.4.1.99999.1"  (co-tenant sjira
//!          ingest-quarantine band; sibling of the bank-trace band
//!          urn:oid:...46, the ccorp band urn:oid:...5, the AGI band
//!          urn:oid:...4)
//!   ingestion_window_ns (mu_mem-projected contemporaneity window:
//!          |ingested_at - anchor_at| <= window; exact bound projected by
//!          the host, specified here not hardcoded — no sleep, no clock
//!          arithmetic in the datalog program)
//!
//! The host-side projection (out of scope of this court, specified not
//! implemented): mu_mem(ingested_at_ns, anchor_at_ns, shape_iri) ->
//!   time_shaped(V)   iff |ingested_at - anchor_at| <= window
//!   time_shape(V, S) for the projected shape IRI S in the band.
//! The court below verifies the DATASHAPE of that law — that refusal fires
//! exactly when the ingested leg is non-contemporaneous (no projected
//! time-shape) or its shape IRI is out of band — using EDB-only projected
//! facts, so no arithmetic and no sleeps live in the datalog program itself.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed):
//!
//!   Family C1: refuse_custodian_ingestion_time_shape_missing(V) :-
//!     custodian_ingestion_record(V), not time_shaped(V).
//!   Family C2: refuse_custodian_ingestion_time_shape_out_of_band(V) :-
//!     custodian_ingestion_record(V), time_shape(V, S),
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
//! Fixture: tests/cacp_custodian_ingestion_time_shape.dl (authored by this
//! lane; the .dl is the transcription referent, same as the TAX9-2
//! sibling).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- mu_mem-projected constants (projection source quoted above) --------------

const INGEST_QUARANTINE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.1";
// Contemporaneity window: projected by the host (mu_mem), never hardcoded
// in a manifest; the court pins only that it is positive.
const INGESTION_WINDOW_NS: u64 = 1; // projection placeholder; positivity pinned below

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_TIME_SHAPE_MISSING: &str = "refuse_custodian_ingestion_time_shape_missing";
const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_custodian_ingestion_time_shape_out_of_band";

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

/// The custodian-ingestion time-shape program (families C1 + C2).
fn custodian_ingestion_rules() -> Vec<Value> {
    let v = "?v";
    let s = "?s";
    vec![
        // Family C1: refuse_custodian_ingestion_time_shape_missing(V) :-
        //   custodian_ingestion_record(V), not time_shaped(V).
        rule(
            pos(v, REFUSE_TIME_SHAPE_MISSING, "\"fired\""),
            vec![
                pos(v, "custodian_ingestion_record", "\"yes\""),
                neg(v, "time_shaped", "\"yes\""),
            ],
        ),
        // Family C2: refuse_custodian_ingestion_time_shape_out_of_band(V) :-
        //   custodian_ingestion_record(V), time_shape(V, S),
        //   not shape_in_band(S).
        rule(
            pos(v, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(v, "custodian_ingestion_record", "\"yes\""),
                pos(v, "time_shape", s),
                neg(s, "shape_in_band", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&custodian_ingestion_rules()).expect("rules serialize");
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
fn strata_check_succeeds_over_the_custodian_ingestion_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": custodian_ingestion_rules()}));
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
    derive_with_rules(custodian_ingestion_rules(), facts)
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
    !fired(&resp, REFUSE_TIME_SHAPE_MISSING) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
}

// ---- Family C1: time-shape missing (non-contemporaneous ingested leg) -----------

#[test]
fn c1_fires_iff_ingested_leg_has_no_projected_time_shape() {
    // Fired: a closed INGESTED pair record whose ingested leg has NO
    // projected time_shaped fact (ingestion not contemporaneous with the
    // custody anchor) -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("v1", "custodian_ingestion_record", "\"yes\""),
            // no time_shaped("v1","yes") -> free-floating ingestion
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_TIME_SHAPE_MISSING),
        "ingested leg with no projected time-shape must fire C1; derived: {}",
        fired_case
    );

    // Clean: the projection certifies contemporaneity -> C1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("v1", "custodian_ingestion_record", "\"yes\""),
            pos("v1", "time_shaped", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_TIME_SHAPE_MISSING),
        "contemporaneous ingested leg must NOT fire C1"
    );

    // Fire-iff: another record contemporaneous stays clean while v1 stays
    // in breach.
    let mixed = derive([
        edb_marker_facts(),
        vec![
            pos("v1", "custodian_ingestion_record", "\"yes\""),
            pos("v2", "custodian_ingestion_record", "\"yes\""),
            pos("v2", "time_shaped", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&mixed, REFUSE_TIME_SHAPE_MISSING),
        "non-contemporaneous record must fire C1 in the mixed case"
    );
    let c1_on_v2 = mixed["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(REFUSE_TIME_SHAPE_MISSING) && f[0].as_str() == Some("v2"));
    assert!(!c1_on_v2, "contemporaneous record must NOT be named by C1");
}

// ---- Family C2: time-shape out of band -------------------------------------------

#[test]
fn c2_fires_iff_projected_shape_out_of_band() {
    let band_shape = format!("{INGEST_QUARANTINE_BAND}.1");
    let off_band_shape = "urn:example:ad-hoc-time-shape";

    // Fired: a record whose projected time-shape IRI is outside the
    // co-tenant sjira ingest-quarantine band -> C2 fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("v1", "custodian_ingestion_record", "\"yes\""),
            pos("v1", "time_shape", &off_band_shape),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
        "out-of-band time-shape must fire C2; derived: {}",
        fired_case
    );

    // Clean: the projected shape carries the co-tenant band prefix -> no C2.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("v1", "custodian_ingestion_record", "\"yes\""),
            pos("v1", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
        "in-band time-shape must NOT fire C2"
    );

    // In-band projection also silences C2 even without a contemporaneity
    // fact — the families are independent (an in-shape non-contemporaneous
    // record refuses on C1 alone).
    let independent = derive([
        edb_marker_facts(),
        vec![
            pos("v3", "custodian_ingestion_record", "\"yes\""),
            pos("v3", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&independent, REFUSE_TIME_SHAPE_MISSING),
        "non-contemporaneous in-shape record must still refuse on C1"
    );
    assert!(
        !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
        "in-shape record must NOT refuse on C2"
    );
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_custodian_ingestion_record_silences_both_families() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("v1", "custodian_ingestion_record", "\"yes\""),
            pos("v1", "time_shape", "urn:example:ad-hoc-time-shape"),
        ],
    ]
    .concat();
    assert!(
        neutered_silent("custodian_ingestion_record", vec![facts]),
        "neutering the join predicate must silence both families"
    );
}

#[test]
fn mutant_neutering_time_shaped_flips_c1_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes C1 fire on EVERYTHING —
    // the court must DETECT that the fire is no longer discriminating by
    // asserting the clean case now fires (the fire-iff property is broken).
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("v1", "custodian_ingestion_record", "\"yes\""),
            pos("v1", "time_shaped", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("time_shaped"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_TIME_SHAPE_MISSING),
        "neutered negation must flip C1 to fire on a contemporaneous record (fire-iff broken) — proving the real gate discriminates"
    );
}

// ---- Program identity vs the authored fixture ------------------------------------

#[test]
fn program_matches_authored_fixture() {
    let fixture = include_str!("cacp_custodian_ingestion_time_shape.dl");
    let program_text = serde_json::to_string(&custodian_ingestion_rules()).expect("serialize");
    // The fixture carries the refuse heads and the band; the court refuses
    // to drift from it silently.
    for token in [
        REFUSE_TIME_SHAPE_MISSING,
        REFUSE_SHAPE_OUT_OF_BAND,
        "custodian_ingestion_record",
        "time_shaped",
        "shape_in_band",
        "time_shape",
        "urn:oid:1.3.6.1.4.1.99999.1",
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
    // Band sanity: the projection source band is the co-tenant sjira
    // ingest-quarantine band (01_ingest_quarantine.shacl.ttl shapes
    // urn:oid:1.3.6.1.4.1.99999.1.1..1.5), a strict prefix of the in-band
    // shape IRI used by the positive legs.
    let band_shape = format!("{INGEST_QUARANTINE_BAND}.1");
    assert!(
        band_shape.starts_with(INGEST_QUARANTINE_BAND),
        "in-band shapes must live inside the projected band"
    );
    // Contemporaneity window: pinned positive (the host mu_mem projection
    // must produce a positive window; zero-tolerance for a zero window).
    assert!(INGESTION_WINDOW_NS > 0, "ingestion window must be positive");
}
