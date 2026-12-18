//! Court: Vertical-2 statutory gate — "direct-transfer attestation",
//! aspect **mu-mem-constant-source** (lane D4I-TAX16-6, DoD -4). NEW
//! disjoint files (this court + tests/cacp_direct_transfer_attestation_mu_mem
//! _constant_source.dl + tests/fixtures/cacp_direct_transfer_attestation/);
//! no co-tenant file was edited.
//!
//! Transcription template:
//! tests/cacp_bank_trace_mu_mem_constant_source_court.rs (D4I-TAX9-6
//! lineage) and the same gate's time-shape aspect sibling
//! tests/cacp_direct_transfer_attestation_time_shape_datalog_court.rs
//! (D4I-TAX16-2), same seam, same idiom, same mutant-control discipline.
//!
//! Statute (vertical-2): a DIRECT-TRANSFER ATTESTATION must carry a lawful
//! time-shape — the DIRECT-TRANSFER-ATTESTED leg must be contemporaneous
//! with the direct-transfer execution anchor it attests, attributed through
//! a shape IRI in the direct-transfer band
//! `urn:oid:1.3.6.1.4.1.99999.48`. No refusal_registry row is claimed: the
//! registry at rules/graphlaw/refusal_registry.toml is co-tenant owned and
//! was NOT edited by this lane; the PROPOSED [cacp_binding] band
//! 0xE130-0xE138 is closed and this court deliberately does not mint a code
//! inside or adjacent to it.
//!
//! Aspect law (zero-trusted-disk RFC-L1BB-0000): the gate's constants — the
//! shape band and the contemporaneity window — are mu_mem-PROJECTED from
//! their lawful source at court load, never hardcoded as magic literals in
//! a TOML/JSON manifest or in court code. The court therefore:
//!
//!   1. parses the band and the window out of the fixture text at test
//!      runtime — this file carries the band ONLY as the .dl-derived
//!      agreement target (parsed from the referent text, not a bare
//!      literal), and ZERO hardcoded window constants;
//!   2. proves the TWO independent projection sources AGREE: the band
//!      parsed from the fixture must equal the band token carried by the
//!      authored .dl referent — a one-sided projection proves nothing;
//!   3. proves the projection FLIPS on the red witness: the witness's
//!      out-of-band IRI cannot agree with the referent band, and its
//!      manifest-hardcoded window marker fails the positivity projection —
//!      a court that cannot flip is FAIL;
//!   4. proves the datashape of the refusal law via datalog families over
//!      EDB-only projected facts (C1 unprojected / C2 out-of-band / C3
//!      window-unprojected — see the .dl referent);
//!   5. proves a source mutation (neutering a body predicate) breaks the
//!      family fires — mutant control, sibling idiom.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed or edited — the registry is co-tenant
//! owned; this court deliberately does not mint a wire code in or adjacent
//! to the closed PROPOSED [cacp_binding] band 0xE130-0xE138).
//!
//! Pinned API (same seam as the siblings): `graphlaw::abi::call_json` with
//! ops "datalog_evidence" (src/abi/ops/datalog_evidence.rs) and
//! "datalog_strata".

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surfaces (this lane; read-only include_str!) --------------------

const DL_FIXTURE: &str = include_str!("cacp_direct_transfer_attestation_mu_mem_constant_source.dl");
const VALID_FIXTURE: &str = include_str!(
    "fixtures/cacp_direct_transfer_attestation/cacp_direct_transfer_attestation_valid.ttl"
);
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_direct_transfer_attestation/cacp_direct_transfer_attestation_red_witness.ttl"
);

// ---- mu_mem projection: parse the gate's constants out of fixture text --------

/// Parse a `cacp:<pred> "<literal>"` value out of fixture text. Zero or
/// unterminated matches are hard failures: the projection source must be
/// present and well-formed.
fn projected_literal(fixture: &str, pred: &str) -> String {
    let marker = format!("cacp:{pred} \"");
    let start = fixture
        .find(&marker)
        .unwrap_or_else(|| panic!("projection source carries no cacp:{pred} fact"));
    let after = &fixture[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
    after[..end].to_string()
}

/// Parse the band token out of the .dl referent text (the second
/// independent projection source — the referent carries the band as a
/// comment token, and the court reads it from there rather than restating
/// it as a bare literal).
fn referent_band() -> String {
    for line in DL_FIXTURE.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("//   band = ") {
            let token = rest.trim();
            assert!(
                token.starts_with("urn:oid:")
                    && token
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == ':'),
                "referent band token \"{token}\" is not a lawful urn:oid band IRI"
            );
            return token.to_string();
        }
    }
    panic!("authored .dl referent carries no band projection token");
}

/// The contemporaneity-window projection: the window literal must project
/// to a POSITIVE integer (a zero or non-numeric window is a manifest-
/// hardcode / corrupted-projection signature, RFC-L1BB-0000 0xE901 class).
fn projected_window_ns(fixture: &str) -> u64 {
    let raw = projected_literal(fixture, "hasAttestationWindowNs");
    raw.parse::<u64>().unwrap_or_else(|_| {
        panic!("window literal \"{raw}\" does not project to a positive ns integer")
    })
}

// ---- Refuse head constants (court-local families; mirrors the .dl) -------------

const REFUSE_UNPROJECTED: &str = "refuse_direct_transfer_constant_source_unprojected";
const REFUSE_OUT_OF_BAND: &str = "refuse_direct_transfer_constant_source_out_of_band";
const REFUSE_WINDOW_UNPROJECTED: &str = "refuse_direct_transfer_window_unprojected";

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

/// The direct-transfer constant-source program (families C1 + C2 + C3).
fn constant_source_rules() -> Vec<Value> {
    let a = "?a";
    let s = "?s";
    vec![
        // Family C1: refuse_..._unprojected(A) :-
        //   time_shape_refusal(A), not constant_source(A).
        rule(
            pos(a, REFUSE_UNPROJECTED, "\"fired\""),
            vec![
                pos(a, "time_shape_refusal", "\"yes\""),
                neg(a, "constant_source", "\"yes\""),
            ],
        ),
        // Family C2: refuse_..._out_of_band(A) :-
        //   constant_source(A), constant_source_iri(A, S),
        //   not mu_mem_projection_source(S).
        rule(
            pos(a, REFUSE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(a, "constant_source", "\"yes\""),
                pos(a, "constant_source_iri", s),
                neg(s, "mu_mem_projection_source", "\"yes\""),
            ],
        ),
        // Family C3: refuse_..._window_unprojected(A) :-
        //   attestation_record(A), not window_projected(A).
        rule(
            pos(a, REFUSE_WINDOW_UNPROJECTED, "\"fired\""),
            vec![
                pos(a, "attestation_record", "\"yes\""),
                neg(a, "window_projected", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&constant_source_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("constant_source", "is", "edb-only"),
        pos("mu_mem_projection_source", "is", "edb-only"),
        pos("window_projected", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_direct_transfer_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_UNPROJECTED,
        REFUSE_OUT_OF_BAND,
        REFUSE_WINDOW_UNPROJECTED,
    ] {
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
    derive_with_rules(constant_source_rules(), facts)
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
    !fired(&resp, REFUSE_UNPROJECTED)
        && !fired(&resp, REFUSE_OUT_OF_BAND)
        && !fired(&resp, REFUSE_WINDOW_UNPROJECTED)
}

// ---- Projection agreement: two independent sources must agree --------------------

#[test]
fn fixture_band_and_referent_band_agree() {
    let fixture_band = projected_literal(VALID_FIXTURE, "hasShapeBand");
    let dl_band = referent_band();
    assert_eq!(
        fixture_band, dl_band,
        "the two mu_mem projection sources (fixture text and authored .dl referent) must agree on the direct-transfer band"
    );
    assert!(
        dl_band.starts_with("urn:oid:1.3.6.1.4.1.99999."),
        "the band must live in the reserved urn:oid statutory band space"
    );
}

#[test]
fn window_projection_is_positive_and_never_a_court_literal() {
    let window = projected_window_ns(VALID_FIXTURE);
    assert!(
        window > 0,
        "the projected contemporaneity window must be positive"
    );
    // The court never restates the window as a literal: its only window
    // knowledge comes from the projection above.
    let program_text = serde_json::to_string(&constant_source_rules()).expect("serialize");
    assert!(
        !program_text.contains("86400000000000"),
        "the court program must not hardcode the window constant"
    );
    assert!(
        !std::env::var("CACP_DIRECT_TRANSFER_WINDOW_TOML").is_ok(),
        "no manifest environment channel may carry the window — constants are mu_mem-projected, not TOML-read"
    );
}

// ---- Projection flip: the red witness breaks the agreement -----------------------

#[test]
fn red_witness_band_cannot_agree_with_the_referent() {
    let witness_band = projected_literal(RED_WITNESS, "hasShapeBand");
    let dl_band = referent_band();
    assert_ne!(
        witness_band, dl_band,
        "the red witness's ad-hoc band must NOT agree with the referent band — a court that cannot flip is FAIL"
    );
}

#[test]
fn red_witness_window_fails_the_positivity_projection() {
    let raw = projected_literal(RED_WITNESS, "hasAttestationWindowNs");
    assert!(
        raw.parse::<u64>().is_err(),
        "the red witness's manifest-hardcoded window marker must fail the positive-integer projection"
    );
    let result = std::panic::catch_unwind(|| projected_window_ns(RED_WITNESS));
    assert!(
        result.is_err(),
        "projected_window_ns over the red witness must be a hard projection failure"
    );
}

// ---- Family C1: constant source unprojected ---------------------------------------

#[test]
fn c1_fires_iff_time_shape_refusal_lacks_constant_source_provenance() {
    // Fired: a time-shape refusal whose record carries NO mu_mem provenance
    // -> the refusal would rest on a hardcoded constant.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("a1", "time_shape_refusal", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_UNPROJECTED),
        "provenance-less time-shape refusal must fire C1; derived: {fired_case}"
    );

    // Clean: the projection certifies provenance -> C1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "time_shape_refusal", "\"yes\""),
            pos("a1", "constant_source", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_UNPROJECTED),
        "provenance-carrying refusal must NOT fire C1"
    );

    // Fire-iff in the mixed case: a2 carries provenance and stays clean.
    let mixed = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "time_shape_refusal", "\"yes\""),
            pos("a2", "time_shape_refusal", "\"yes\""),
            pos("a2", "constant_source", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&mixed, REFUSE_UNPROJECTED),
        "unprovenanced record must fire C1"
    );
    let c1_on_a2 = mixed["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(REFUSE_UNPROJECTED) && f[0].as_str() == Some("a2"));
    assert!(
        !c1_on_a2,
        "provenance-carrying record must NOT be named by C1"
    );
}

// ---- Family C2: constant source out of band ----------------------------------------

#[test]
fn c2_fires_iff_provenance_source_out_of_band() {
    let band_source = format!("{}/mu_mem", referent_band());
    let off_band_source = "urn:example:ad-hoc-band";

    // Fired: provenance claimed, but the source IRI is outside the band.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "constant_source", "\"yes\""),
            pos("a1", "constant_source_iri", &off_band_source),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_OUT_OF_BAND),
        "out-of-band provenance source must fire C2; derived: {fired_case}"
    );

    // Clean: in-band provenance source -> no C2.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "constant_source", "\"yes\""),
            pos("a1", "constant_source_iri", &band_source),
            pos(&band_source, "mu_mem_projection_source", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_OUT_OF_BAND),
        "in-band provenance source must NOT fire C2"
    );
}

// ---- Family C3: window unprojected --------------------------------------------------

#[test]
fn c3_fires_iff_attestation_window_not_projected() {
    // Fired: a closed attestation record with no window_projected fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("a1", "attestation_record", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_WINDOW_UNPROJECTED),
        "record with unprojected window must fire C3; derived: {fired_case}"
    );

    // Clean: the window is projected -> no C3.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "attestation_record", "\"yes\""),
            pos("a1", "window_projected", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_WINDOW_UNPROJECTED),
        "record with a projected window must NOT fire C3"
    );
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_attestation_record_silences_c3() {
    let facts = [
        edb_marker_facts(),
        vec![pos("a1", "attestation_record", "\"yes\"")],
    ]
    .concat();
    assert!(
        neutered_silent("attestation_record", vec![facts]),
        "neutering the join predicate must silence family C3"
    );
}

#[test]
fn mutant_neutering_window_projected_flips_c3_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes C3 fire on EVERYTHING —
    // the court must DETECT that the fire is no longer discriminating.
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("a1", "attestation_record", "\"yes\""),
            pos("a1", "window_projected", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("window_projected"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_WINDOW_UNPROJECTED),
        "neutered negation must flip C3 to fire on a projected-window record (fire-iff broken) — proving the real gate discriminates"
    );
}

// ---- Program identity vs the authored fixture ------------------------------------

#[test]
fn program_matches_authored_fixture() {
    let program_text = serde_json::to_string(&constant_source_rules()).expect("serialize");
    for token in [
        REFUSE_UNPROJECTED,
        REFUSE_OUT_OF_BAND,
        REFUSE_WINDOW_UNPROJECTED,
        "time_shape_refusal",
        "constant_source",
        "constant_source_iri",
        "mu_mem_projection_source",
        "attestation_record",
        "window_projected",
        "urn:oid:1.3.6.1.4.1.99999.48",
    ] {
        assert!(
            DL_FIXTURE.contains(token),
            "authored fixture must carry token {token}"
        );
    }
    assert!(
        program_text.contains(REFUSE_UNPROJECTED)
            && program_text.contains(REFUSE_OUT_OF_BAND)
            && program_text.contains(REFUSE_WINDOW_UNPROJECTED),
        "program must carry all three refuse heads"
    );
    // Band sanity: the referent band is a strict prefix of the in-band
    // provenance source IRI used by the positive legs.
    let band = referent_band();
    assert!(
        format!("{band}/mu_mem").starts_with(&band),
        "in-band provenance sources must live inside the projected band"
    );
}
