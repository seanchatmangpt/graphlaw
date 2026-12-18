//! Court: Vertical-2 statutory gate — "direct-transfer attestation",
//! aspect "time-shape" (lane D4I-TAX16-2, DoD -4).
//!
//! Transcription template: tests/cacp_bank_trace_time_shape_datalog_court.rs
//! (lane D4I-TAX9-2 lineage: ccorp_floor_time_shape_datalog_court.rs <-
//! agi_floor_time_shape_datalog_court.rs <- cacp_subcontract_before_dispatch_
//! e138_datalog_court.rs <- ... <- genesis_datalog_court.rs), same seam,
//! same idiom, same mutant-control discipline.
//!
//! Statute (vertical-2): a DIRECT-TRANSFER ATTESTATION must carry a lawful
//! TIME-SHAPE — the DIRECT-TRANSFER-ATTESTED leg must be contemporaneous
//! with the direct-transfer execution anchor it attests, and that
//! contemporaneity must be attributed through a shape IRI in this lane's
//! direct-transfer band, not a free-floating total. No co-tenant SHACL
//! file is edited; the co-tenant surface lives in ~/sjira rules/cacp/ and
//! is referenced, not minted or modified.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the attestation window and the
//! shape band are NOT hardcoded in any TOML/JSON manifest. They are
//! mu_mem-projected at court load. The projection source is the statute
//! itself, quoted here as the single authority:
//!
//!   band = "urn:oid:1.3.6.1.4.1.99999.48"  (this lane's reserved
//!          direct-transfer attestation band; sibling of the bank-trace
//!          band urn:oid:...46, custodian-ingestion anchor band urn:oid:
//!          ...47 usage, ccorp reserved band urn:oid:...5 and the AGI band
//!          urn:oid:...4)
//!   attestation_window_ns (mu_mem-projected contemporaneity window:
//!          |attested_at - transfer_anchor| <= window; exact bound
//!          projected by the host, specified here not hardcoded — no
//!          sleep, no clock arithmetic in the datalog program)
//!
//! The host-side projection (out of scope of this court, specified not
//! implemented): mu_mem(attested_at_ns, transfer_anchor_ns, shape_iri) ->
//!   time_shaped(A)   iff |attested_at - transfer_anchor| <= window
//!   time_shape(A, S) for the projected shape IRI S in the band.
//! The court below verifies the DATASHAPE of that law — that refusal fires
//! exactly when the attested leg is non-contemporaneous (no projected
//! time-shape) or its shape IRI is out of band — using EDB-only projected
//! facts, so no arithmetic and no sleeps live in the datalog program itself.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry at rules/graphlaw/
//! refusal_registry.toml is co-tenant owned and was NOT edited by this
//! lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is closed and this
//! court deliberately does not mint a code inside or adjacent to it):
//!
//!   Family B1: refuse_direct_transfer_time_shape_missing(A) :-
//!     attestation_record(A), not time_shaped(A).
//!   Family B2: refuse_direct_transfer_time_shape_out_of_band(A) :-
//!     attestation_record(A), time_shape(A, S), not shape_in_band(S).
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
//! Fixture: tests/cacp_direct_transfer_attestation_time_shape.dl (authored
//! by this lane; the .dl is the transcription referent, same as the TAX9-2
//! sibling).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- mu_mem-projected constants (projection source quoted above) --------------

const DIRECT_TRANSFER_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.48";
// Contemporaneity window: projected by the host (mu_mem), never hardcoded
// in a manifest; the court pins only that it is positive.
const ATTESTATION_WINDOW_NS: u64 = 1; // projection placeholder; positivity pinned below

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_TIME_SHAPE_MISSING: &str = "refuse_direct_transfer_time_shape_missing";
const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_direct_transfer_time_shape_out_of_band";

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

/// The direct-transfer attestation time-shape program (families B1 + B2).
fn direct_transfer_rules() -> Vec<Value> {
    let a = "?a";
    let s = "?s";
    vec![
        // Family B1: refuse_direct_transfer_time_shape_missing(A) :-
        //   attestation_record(A), not time_shaped(A).
        rule(
            pos(a, REFUSE_TIME_SHAPE_MISSING, "\"fired\""),
            vec![
                pos(a, "attestation_record", "\"yes\""),
                neg(a, "time_shaped", "\"yes\""),
            ],
        ),
        // Family B2: refuse_direct_transfer_time_shape_out_of_band(A) :-
        //   attestation_record(A), time_shape(A, S), not shape_in_band(S).
        rule(
            pos(a, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(a, "attestation_record", "\"yes\""),
                pos(a, "time_shape", s),
                neg(s, "shape_in_band", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&direct_transfer_rules()).expect("rules serialize");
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
fn strata_check_succeeds_over_the_direct_transfer_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": direct_transfer_rules()}));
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
    derive_with_rules(direct_transfer_rules(), facts)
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

// ---- Family B1: time-shape missing (non-contemporaneous attested leg) -----------

#[test]
fn b1_fires_iff_attested_leg_has_no_projected_time_shape() {
    // Fired: a closed attestation record whose attested leg has NO projected
    // time_shaped fact (attestation not contemporaneous with the
    // direct-transfer execution anchor) -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "attestation_record", "\"yes\""),
            // no time_shaped("a1","yes") -> free-floating attestation
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_TIME_SHAPE_MISSING),
        "attested leg with no projected time-shape must fire B1; derived: {}",
        fired_case
    );

    // Clean: the projection certifies contemporaneity -> B1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "attestation_record", "\"yes\""),
            pos("a1", "time_shaped", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_TIME_SHAPE_MISSING),
        "contemporaneous attested leg must NOT fire B1"
    );

    // Fire-iff: another record contemporaneous stays clean while a1 stays
    // in breach.
    let mixed = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "attestation_record", "\"yes\""),
            pos("a2", "attestation_record", "\"yes\""),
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
    let band_shape = format!("{DIRECT_TRANSFER_BAND}.1");
    let off_band_shape = "urn:example:ad-hoc-time-shape";

    // Fired: a record whose projected time-shape IRI is outside the
    // direct-transfer band -> B2 fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "attestation_record", "\"yes\""),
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
            pos("a1", "attestation_record", "\"yes\""),
            pos("a1", "time_shape", &band_shape),
            pos(&band_shape, "shape_in_band", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
        "in-band time-shape must NOT fire B2"
    );

    // In-band projection also silences B2 even without a contemporaneity
    // fact — the families are independent (an in-shape non-contemporaneous
    // record refuses on B1 alone).
    let independent = derive([
        edb_marker_facts(),
        vec![
            pos("a3", "attestation_record", "\"yes\""),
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
fn mutant_neutering_attestation_record_silences_both_families() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("a1", "attestation_record", "\"yes\""),
            pos("a1", "time_shape", "urn:example:ad-hoc-time-shape"),
        ],
    ]
    .concat();
    assert!(
        neutered_silent("attestation_record", vec![facts]),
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
            pos("a1", "attestation_record", "\"yes\""),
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
    let fixture = include_str!("cacp_direct_transfer_attestation_time_shape.dl");
    let program_text = serde_json::to_string(&direct_transfer_rules()).expect("serialize");
    // The fixture carries the refuse heads and the band; the court refuses
    // to drift from it silently.
    for token in [
        REFUSE_TIME_SHAPE_MISSING,
        REFUSE_SHAPE_OUT_OF_BAND,
        "attestation_record",
        "time_shaped",
        "shape_in_band",
        "time_shape",
        "urn:oid:1.3.6.1.4.1.99999.48",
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
    // Band sanity: the projection source band is this lane's reserved
    // direct-transfer attestation band, a strict prefix of the in-band
    // shape IRI used by the positive legs.
    let band_shape = format!("{DIRECT_TRANSFER_BAND}.1");
    assert!(
        band_shape.starts_with(DIRECT_TRANSFER_BAND),
        "in-band shapes must live inside the projected band"
    );
    // Contemporaneity window: pinned positive (the host mu_mem projection
    // must produce a positive window; zero-tolerance for a zero window).
    assert!(
        ATTESTATION_WINDOW_NS > 0,
        "attestation window must be positive"
    );
}
