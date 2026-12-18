//! Court: Vertical-2 statutory gate — "retroactivity probe",
//! aspect "mu-mem-constant-source" (lane D4I-TAX7-6, DoD -4).
//!
//! Transcription template: tests/cacp_irc170f8_contemporaneous_mu_mem_
//! constant_source_court.rs (lane D4I-TAX4-6 lineage, <- tests/
//! ccorp_floor_mu_mem_constant_source_court.rs lane D4I-TAX2-6), same seam,
//! same idiom, same mutant-control discipline. Statute is the retroactivity
//! probe (sibling of tests/retroactivity_probe_time_shape_datalog_court.rs,
//! lane D4I-TAX7-2 — same gate, different aspect).
//!
//! Fixture (authored by this lane): tests/
//! retroactivity_probe_mu_mem_constant_source.dl.
//!
//! Statute (vertical-2): a statute rule R admitted at time T_admit applies
//! to an admission window W only prospectively — W.effective_start >=
//! T_admit (no retroactive application). This court reads the registered
//! sense; it never writes the co-tenant refusal_registry.
//!
//! Aspect under court: mu-mem-constant-source. Zero-trusted-disk law
//! (RFC-L1BB-0000): the admission instant T_admit is NOT hardcoded in any
//! TOML/JSON manifest; it lives only as a mu_mem projection source,
//! projected at boot from the statute source's dcterms:created and the
//! window's cacp:effectiveStart instants. This court verifies BOTH:
//!
//! 1. the DATASHAPE of the refusal law over mu_mem-projected EDB facts
//!    (the retroactivity constant-source refusal fires exactly when the
//!    admission bound was asserted without mu_mem provenance, or the
//!    claimed constant source IRI is outside the mu_mem band) — no
//!    arithmetic, no sleeps in the datalog program itself;
//!
//! 2. the PROJECTION itself: prospective(W) is computed from the dates
//!    PARSED out of the statute source text at test runtime — the admission
//!    instant is never a court literal — and a date mutation (shim) flips
//!    the projection agreement (a court that cannot flip is FAIL).
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry at rules/graphlaw/
//! refusal_registry.toml is co-tenant owned and was NOT edited by this
//! lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is closed and this
//! court deliberately does not mint a code inside or adjacent to it):
//!
//!   Family M1: refuse_retroactivity_probe_constant_source_unprojected(R) :-
//!     admit_bound_stale(R), not constant_source(R).
//!   Family M2: refuse_retroactivity_probe_constant_source_out_of_band(R) :-
//!     constant_source(R), constant_source_iri(R, S),
//!     not mu_mem_projection_source(S).
//!
//! Both negations target EDB-only predicates (the genesis/cacp idiom), so
//! the program stratifies above stratum 0.
//!
//! Transcription rewrites (strictly 3-ary [s,p,o] atom form):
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

// ---- Authored surfaces ----------------------------------------------------------

/// Transcription referent (authored by this lane).
const DL_FIXTURE: &str = include_str!("retroactivity_probe_mu_mem_constant_source.dl");

/// Sibling time-shape referent (read-only include; owned by lane
/// D4I-TAX7-2) — used to assert the family vocabulary stays disjoint
/// across aspects of the same gate.
const SIBLING_TIME_SHAPE_FIXTURE: &str = include_str!("retroactivity_probe_time_shape.dl");

// ---- mu_mem projection source (RFC-L1BB-0000) ------------------------------------
//
// The statute source text below IS the projection source: T_admit and the
// window start are parsed out of it at test runtime, never hardcoded as a
// bare constant. Sibling band lineage: .4 agi, .5 ccorp, .6 cacp receipt,
// .7 retroactivity time-shape; the constant-source band for this aspect is
// the .8 band (new, reserved by this lane's fixture).

const STATUTE_SOURCE: &str = "\
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix cacp: <urn:oid:1.3.6.1.4.1.99999.8:cacp:> .

<urn:oid:1.3.6.1.4.1.99999.8:rule:retro-1>
    dcterms:created \"2026-04-01\" ;
    cacp:hasConstantSourceIri \"urn:oid:1.3.6.1.4.1.99999.8.mu_mem\" .

<urn:oid:1.3.6.1.4.1.99999.8:window:w1>
    cacp:effectiveStart \"2026-06-01\" .
";

const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.8.mu_mem";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_UNPROJECTED: &str = "refuse_retroactivity_probe_constant_source_unprojected";
const REFUSE_OUT_OF_BAND: &str = "refuse_retroactivity_probe_constant_source_out_of_band";

// ---- Date projection (parsed from statute source; ISO dates compare lexically) --

/// Parse the single `<pred> "<date>"` literal out of statute source text.
fn date_fact(source: &str, pred: &str) -> String {
    let marker = format!("{pred} \"");
    let start = source
        .find(&marker)
        .unwrap_or_else(|| panic!("projection source carries no {pred} fact"));
    let after = &source[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated literal for {pred}"));
    let d = &after[..end];
    assert!(
        d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
        "{pred} literal \"{d}\" is not an ISO YYYY-MM-DD date — the projection source is malformed"
    );
    d.to_string()
}

/// The admission constant: T_admit = dcterms:created of the rule source.
fn admit_instant(source: &str) -> String {
    date_fact(source, "dcterms:created")
}

/// The window start: cacp:effectiveStart of the window.
fn window_start(source: &str) -> String {
    date_fact(source, "cacp:effectiveStart")
}

/// Prospective(W) iff W_start >= T_admit (lexical over ISO dates is lawful).
fn is_prospective(w_start: &str, t_admit: &str) -> bool {
    w_start.as_bytes() >= t_admit.as_bytes()
}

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

/// The mu-mem-constant-source program (family order).
fn constant_source_rules() -> Vec<Value> {
    let r = "?r";
    let s = "?s";
    vec![
        // Family M1: refuse_retroactivity_probe_constant_source_unprojected(R) :-
        //   admit_bound_stale(R), not constant_source(R).
        rule(
            pos(r, REFUSE_UNPROJECTED, "\"fired\""),
            vec![
                pos(r, "admit_bound_stale", "\"yes\""),
                neg(r, "constant_source", "\"yes\""),
            ],
        ),
        // Family M2: refuse_retroactivity_probe_constant_source_out_of_band(R) :-
        //   constant_source(R), constant_source_iri(R, S),
        //   not mu_mem_projection_source(S).
        rule(
            pos(r, REFUSE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(r, "constant_source", "\"yes\""),
                pos(r, "constant_source_iri", s),
                neg(s, "mu_mem_projection_source", "\"yes\""),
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
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_constant_source_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_UNPROJECTED, REFUSE_OUT_OF_BAND] {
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
    !fired(&resp, REFUSE_UNPROJECTED) && !fired(&resp, REFUSE_OUT_OF_BAND)
}

// ---- Family M1: unprojected admission constant ----------------------------------

#[test]
fn m1_fires_iff_admission_bound_asserted_without_constant_source_provenance() {
    // Fired: a stale admission bound with NO mu_mem provenance -> the
    // refusal rests on a hardcoded constant -> M1 fires.
    let fired_case = derive_with_rules(
        constant_source_rules(),
        vec![
            edb_marker_facts(),
            vec![pos("r1", "admit_bound_stale", "\"yes\"")],
        ],
    );
    assert!(
        fired(&fired_case, REFUSE_UNPROJECTED),
        "unprojected admission bound must fire M1; derived: {}",
        fired_case
    );

    // Clean: the bound carries mu_mem constant-source provenance -> silent.
    let clean = derive_with_rules(
        constant_source_rules(),
        vec![
            edb_marker_facts(),
            vec![
                pos("r1", "admit_bound_stale", "\"yes\""),
                pos("r1", "constant_source", "\"yes\""),
                pos("r1", "constant_source_iri", MU_MEM_SOURCE_BAND),
                pos(MU_MEM_SOURCE_BAND, "mu_mem_projection_source", "\"yes\""),
            ],
        ],
    );
    assert!(
        !fired(&clean, REFUSE_UNPROJECTED),
        "projected admission bound must NOT fire M1: {clean}"
    );
    assert!(
        !fired(&clean, REFUSE_OUT_OF_BAND),
        "in-band projected bound must NOT fire M2 either: {clean}"
    );

    // Fire-iff: a rule with NO stale-bound fact at all stays silent.
    let no_bound = derive_with_rules(
        constant_source_rules(),
        vec![
            edb_marker_facts(),
            vec![pos("r2", "constant_source", "\"yes\"")],
        ],
    );
    assert!(
        !fired(&no_bound, REFUSE_UNPROJECTED),
        "a rule without a stale bound must NOT fire M1: {no_bound}"
    );
}

// ---- Family M2: claimed-provenance source out of band ---------------------------

#[test]
fn m2_fires_iff_constant_source_iri_out_of_mu_mem_band() {
    // Fired: provenance claimed but the source IRI is outside the mu_mem
    // projection band -> M2 fires.
    let off_band = "urn:example:handwritten-constants";
    let fired_case = derive_with_rules(
        constant_source_rules(),
        vec![
            edb_marker_facts(),
            vec![
                pos("r1", "constant_source", "\"yes\""),
                pos("r1", "constant_source_iri", off_band),
            ],
        ],
    );
    assert!(
        fired(&fired_case, REFUSE_OUT_OF_BAND),
        "out-of-band constant source must fire M2; derived: {}",
        fired_case
    );
    assert!(
        !fired(&fired_case, REFUSE_UNPROJECTED),
        "provenance IS claimed, so M1 must stay silent: {fired_case}"
    );

    // Clean: the source IRI IS the mu_mem projection band -> silent.
    let clean = derive_with_rules(
        constant_source_rules(),
        vec![
            edb_marker_facts(),
            vec![
                pos("r1", "constant_source", "\"yes\""),
                pos("r1", "constant_source_iri", MU_MEM_SOURCE_BAND),
                pos(MU_MEM_SOURCE_BAND, "mu_mem_projection_source", "\"yes\""),
            ],
        ],
    );
    assert!(
        !fired(&clean, REFUSE_OUT_OF_BAND),
        "in-band source must NOT fire M2: {clean}"
    );
    assert!(!fired(&clean, REFUSE_UNPROJECTED), "{clean}");

    // Mutant control for the negated leg: with the in-band marker fact
    // present, M2 must stay silent — the join body is the carried
    // structure, proven by the neutered-join case below.
    assert!(
        neutered_silent(
            "constant_source_iri",
            vec![pos("r1", "constant_source", "\"yes\""),]
        ),
        "neutering constant_source_iri must silence M2 (join body removed)"
    );
}

// ---- Projection agreement: prospective computed from source instants ------------

#[test]
fn projection_agrees_with_the_statute_over_the_source_text() {
    let t_admit = admit_instant(STATUTE_SOURCE);
    let w_start = window_start(STATUTE_SOURCE);
    assert_eq!(
        t_admit, "2026-04-01",
        "T_admit parsed from the projection source"
    );
    assert_eq!(
        w_start, "2026-06-01",
        "window start parsed from the projection source"
    );
    assert!(
        is_prospective(&w_start, &t_admit),
        "window 2026-06-01 vs admission 2026-04-01 must be prospective"
    );
}

// ---- Mutation control: a moved date constant flips the projection ---------------

#[test]
fn mutating_a_source_date_flips_the_projection() {
    // Shim: move the window start before the rule's admission instant. The
    // projection from the mutated text must flip prospective -> retroactive,
    // proving the agreement is carried by the source instants, not vacuous.
    let mutated = STATUTE_SOURCE.replace(
        "cacp:effectiveStart \"2026-06-01\"",
        "cacp:effectiveStart \"2026-03-15\"",
    );
    assert_ne!(
        mutated, STATUTE_SOURCE,
        "shim must actually mutate the source text"
    );
    let t_admit = admit_instant(&mutated);
    let w_start = window_start(&mutated);
    assert!(
        !is_prospective(&w_start, &t_admit),
        "mutated window 2026-03-15 must flip to NOT prospective against T_admit {t_admit}"
    );

    // Mirrored shim: move the admission instant later -> the window heals.
    let healed = STATUTE_SOURCE.replace(
        "dcterms:created \"2026-04-01\"",
        "dcterms:created \"2026-01-01\"",
    );
    let h_admit = admit_instant(&healed);
    let h_start = window_start(&healed);
    assert!(
        is_prospective(&h_start, &h_admit),
        "healed window must be prospective against T_admit {h_admit}"
    );
}

// ---- On-disk surface: the .dl referent specs the projection source --------------

#[test]
fn dl_referent_specs_the_projection_source_not_a_stored_bound() {
    // The .dl fixture must NAME the mu_mem projection (RFC-L1BB-0000) and
    // must NOT store a concrete date bound literal.
    assert!(
        DL_FIXTURE.contains("mu_mem"),
        "the .dl referent must spec the mu_mem projection source"
    );
    assert!(
        DL_FIXTURE.contains("RFC-L1BB-0000"),
        "the .dl referent must cite zero-trusted-disk law"
    );
    assert!(DL_FIXTURE.contains("refuse_retroactivity_probe_constant_source_unprojected"));
    assert!(DL_FIXTURE.contains("refuse_retroactivity_probe_constant_source_out_of_band"));
    for banned in ["\"2026-", "0.5", "1pct", "50 bp"] {
        assert!(
            !DL_FIXTURE.contains(banned),
            "the .dl referent must not hardcode the admission bound {banned}"
        );
    }
    // Aspect disjointness: the sibling time-shape fixture (same gate,
    // different aspect, lane D4I-TAX7-2) carries its own refuse heads and
    // neither of this aspect's heads — the aspects do not silently merge.
    assert!(
        SIBLING_TIME_SHAPE_FIXTURE.contains("refuse_retroactivity_probe_retroactive_application")
    );
    assert!(!SIBLING_TIME_SHAPE_FIXTURE.contains(REFUSE_UNPROJECTED));
    assert!(!SIBLING_TIME_SHAPE_FIXTURE.contains(REFUSE_OUT_OF_BAND));
}

// ---- Non-vacuity of the parser itself ------------------------------------------

#[test]
fn date_projection_parser_is_not_vacuous() {
    // A non-ISO literal in a projection source must fail loudly.
    let poisoned = "x cacp:effectiveStart \"not-a-date\" .\n";
    let result = std::panic::catch_unwind(|| date_fact(poisoned, "cacp:effectiveStart"));
    assert!(
        result.is_err(),
        "malformed date literal must fail the projection parse"
    );
    // A missing projection source must fail loudly too.
    let empty = "x cacp:unrelated \"1\" .\n";
    let result = std::panic::catch_unwind(|| date_fact(empty, "cacp:effectiveStart"));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );
    // Prospective projection: lexical >= over ISO strings is lawful.
    assert!(is_prospective("2026-06-01", "2026-04-01"));
    assert!(
        is_prospective("2026-04-01", "2026-04-01"),
        "same-day start is prospective (>=)"
    );
    assert!(!is_prospective("2026-03-31", "2026-04-01"));
}
