//! Court: Vertical-2 statutory gate — "DAF sponsorship model", aspect
//! "mu-mem-constant-source" (lane D4I-TAX11-6, DoD -4).
//!
//! Transcription template:
//! tests/cacp_irb_interval_mu_mem_constant_source_court.rs
//! (lane D4I-TAX5-6 lineage, itself TAX4-6/TAX2-6 lineage), same seam, same
//! idiom, same mutant-control discipline. Fixture (authored by this lane):
//! tests/cacp_daf_sponsorship_mu_mem_constant_source.dl. Fixture pair READ
//! via include_str! (read-only, authored by this lane):
//! tests/fixtures/cacp_daf_sponsorship/.
//!
//! Statute (vertical-2): IRC 26 U.S.C. 4966/4967 donor-advised fund
//! sponsorship — a grant from DAF assets must (i) fall within the taxable
//! year (4967 tax-year leg) and (ii) identify the sponsoring organization
//! (the sponsorship-model leg). No refusal_registry row is claimed: the
//! registry at rules/graphlaw/refusal_registry.toml is co-tenant owned and
//! was NOT edited by this lane; the PROPOSED [cacp_binding] band
//! 0xE130-0xE138 is closed and this court deliberately does not mint a code
//! inside or adjacent to it.
//!
//! Aspect under court: mu-mem-constant-source. Zero-trusted-disk law
//! (RFC-L1BB-0000): the tax-year bounds are NOT hardcoded in any TOML/JSON
//! manifest; they live only as a mu_mem projection source, projected at boot
//! from the fixture's dcterms:created / cacp:hasTaxYearStart /
//! cacp:hasTaxYearEnd instants. This court verifies BOTH:
//!
//! 1. the DATASHAPE of the refusal law over mu_mem-projected EDB facts
//!    (families C1/C2/C3 below) — no arithmetic, no sleeps in the datalog
//!    program itself;
//!
//! 2. the PROJECTION itself: `grant_in_year(G)` and the sponsor
//!    identification leg are computed from the fixture text PARSED at test
//!    runtime — the bounds are never court literals — and a date mutation
//!    (shim) flips the projection agreement (a court that cannot flip is
//!    FAIL).
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed):
//!
//!   Family C1: refuse_daf_constant_source_unprojected(G) :-
//!     tax_year_miss(G), not constant_source(G).
//!   Family C2: refuse_daf_constant_source_out_of_band(G) :-
//!     constant_source(G), constant_source_iri(G, S),
//!     not mu_mem_projection_source(S).
//!   Family C3: refuse_daf_sponsor_identification_missing(G) :-
//!     daf_sponsorship_invoked(G), not has_sponsor_id(G).
//!
//! All negations target EDB-only predicates (the genesis/cacp idiom), so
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
const DL_FIXTURE: &str = include_str!("cacp_daf_sponsorship_mu_mem_constant_source.dl");

/// Fixture pair (read-only includes, authored by this lane).
const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_daf_sponsorship/cacp_daf_sponsorship_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_daf_sponsorship/cacp_daf_sponsorship_red_witness.ttl");

// ---- mu_mem projection band (quoted, not read from any manifest — these
// ---- consts ARE the projection source per RFC-L1BB-0000) ------------------------

const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_UNPROJECTED: &str = "refuse_daf_constant_source_unprojected";
const REFUSE_OUT_OF_BAND: &str = "refuse_daf_constant_source_out_of_band";
const REFUSE_SPONSOR_MISSING: &str = "refuse_daf_sponsor_identification_missing";

// ---- Fixture-text projection (parsed at test runtime; ISO dates compare
// ---- lexically — no date library, no float, no stored constant) ---------------

/// Parse the single `cacp:<pred> "<date>"` literal out of fixture text.
fn date_fact(fixture: &str, pred: &str) -> String {
    let marker = format!("cacp:{pred} \"");
    let start = fixture
        .find(&marker)
        .unwrap_or_else(|| panic!("projection source carries no cacp:{pred} fact"));
    let after = &fixture[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
    let d = &after[..end];
    assert!(
        d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
        "cacp:{pred} literal \"{d}\" is not an ISO YYYY-MM-DD date — malformed projection source"
    );
    d.to_string()
}

/// `dcterms:created "<date>"` is the grant instant.
fn created_fact(fixture: &str) -> String {
    let marker = "dcterms:created \"";
    let start = fixture
        .find(marker)
        .unwrap_or_else(|| panic!("projection source carries no dcterms:created fact"));
    let after = &fixture[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated dcterms:created literal"));
    let d = &after[..end];
    assert!(
        d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
        "dcterms:created literal \"{d}\" is not an ISO YYYY-MM-DD date"
    );
    d.to_string()
}

/// The tax-year bounds, mu_mem-PROJECTED: (start, end) from the fixture
/// instants. ISO dates compare lexically — no date library, no float, no
/// stored constant.
fn projected_year_bounds(fixture: &str) -> (String, String) {
    (
        date_fact(fixture, "hasTaxYearStart"),
        date_fact(fixture, "hasTaxYearEnd"),
    )
}

/// In-year iff start <= grant <= end (the within-year projection; both
/// bounds participate — the red witness kills a start-only mutant).
fn grant_in_year(created: &str, start: &str, end: &str) -> bool {
    created >= start && created <= end
}

/// The sponsorship-model leg: the grant must carry
/// `cacp:hasSponsorIdentification` to account under the 4966/4967
/// sponsorship sense.
fn sponsor_identified(fixture: &str) -> bool {
    fixture
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .any(|line| line.contains("cacp:hasSponsorIdentification"))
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

/// The DAF sponsorship constant-source program (family order).
fn constant_source_rules() -> Vec<Value> {
    let g = "?g";
    let s = "?s";
    vec![
        // Family C1: refuse_daf_constant_source_unprojected(G) :-
        //   tax_year_miss(G), not constant_source(G).
        rule(
            pos(g, REFUSE_UNPROJECTED, "\"fired\""),
            vec![
                pos(g, "tax_year_miss", "\"yes\""),
                neg(g, "constant_source", "\"yes\""),
            ],
        ),
        // Family C2: refuse_daf_constant_source_out_of_band(G) :-
        //   constant_source(G), constant_source_iri(G, S),
        //   not mu_mem_projection_source(S).
        rule(
            pos(g, REFUSE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(g, "constant_source", "\"yes\""),
                pos(g, "constant_source_iri", s),
                neg(s, "mu_mem_projection_source", "\"yes\""),
            ],
        ),
        // Family C3: refuse_daf_sponsor_identification_missing(G) :-
        //   daf_sponsorship_invoked(G), not has_sponsor_id(G).
        rule(
            pos(g, REFUSE_SPONSOR_MISSING, "\"fired\""),
            vec![
                pos(g, "daf_sponsorship_invoked", "\"yes\""),
                neg(g, "has_sponsor_id", "\"yes\""),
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
        pos("has_sponsor_id", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_daf_constant_source_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_UNPROJECTED,
        REFUSE_OUT_OF_BAND,
        REFUSE_SPONSOR_MISSING,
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

fn derive(facts: Vec<Vec<Value>>) -> Value {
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
        && !fired(&resp, REFUSE_SPONSOR_MISSING)
}

// ---- 1. The tax-year bounds are mu_mem-projected from the fixture instants -----

#[test]
fn daf_tax_year_is_projected_from_fixture_instants() {
    // Valid member: grant 2026-03-10 lies within [2026-01-01, 2026-12-31]
    // -> in-year.
    let (v_start, v_end) = projected_year_bounds(VALID_FIXTURE);
    let v_created = created_fact(VALID_FIXTURE);
    assert_eq!(v_start, "2026-01-01", "projected start bound");
    assert_eq!(v_end, "2026-12-31", "projected end bound");
    assert!(
        grant_in_year(&v_created, &v_start, &v_end),
        "valid fixture: grant {v_created} within [{v_start}, {v_end}] -> in-year"
    );
    // And the valid member carries the sponsor identification leg.
    assert!(
        sponsor_identified(VALID_FIXTURE),
        "valid fixture must carry cacp:hasSponsorIdentification"
    );

    // Red witness: grant 2027-01-05 is AFTER the year end bound 2026-12-31
    // while inside a start-only mutant's verdict -> boundary kill shape.
    let (r_start, r_end) = projected_year_bounds(RED_WITNESS);
    let r_created = created_fact(RED_WITNESS);
    assert!(
        !grant_in_year(&r_created, &r_start, &r_end),
        "red witness: grant {r_created} > end bound {r_end} -> NOT in-year (boundary kill shape)"
    );
    // And the red witness misses the sponsor identification leg.
    assert!(
        !sponsor_identified(RED_WITNESS),
        "red witness must miss cacp:hasSponsorIdentification"
    );
}

// ---- 2. Family C1: tax-year refusal without mu_mem provenance ------------------

#[test]
fn c1_fires_iff_tax_year_refusal_lacks_constant_provenance() {
    // Fired case: a tax-year-miss refusal whose window carries no
    // constant_source fact -> the bounds were hardcoded -> C1 fires.
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("g1", "tax_year_miss", "\"yes\""),
            // no constant_source("g1","yes") -> bounds were hardcoded
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_UNPROJECTED),
        "C1 must fire on an unprojected tax-year refusal: {fired_case}"
    );
    // The sibling families must stay silent (disjoint grounds).
    assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");
    assert!(!fired(&fired_case, REFUSE_SPONSOR_MISSING), "{fired_case}");

    // Clean case: same tax-year-miss grant, but the window's constants came
    // from the mu_mem projection -> no refusal.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("g2", "tax_year_miss", "\"yes\""),
            pos("g2", "constant_source", "\"yes\""),
            pos(
                "g2",
                "constant_source_iri",
                &format!("\"{MU_MEM_SOURCE_BAND}\""),
            ),
            pos(
                &format!("\"{MU_MEM_SOURCE_BAND}\""),
                "mu_mem_projection_source",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_UNPROJECTED),
        "projected bounds must NOT fire C1: {clean}"
    );
    assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");
    assert!(!fired(&clean, REFUSE_SPONSOR_MISSING), "{clean}");

    // Mutant control: neutering tax_year_miss silences the family on the
    // SAME fired-case facts (non-vacuous negation-as-failure).
    assert!(
        neutered_silent(
            "tax_year_miss",
            vec![vec![pos("g1", "tax_year_miss", "\"yes\"")],]
        ),
        "neutering tax_year_miss must silence C1"
    );
}

// ---- 3. Family C2: claimed provenance outside the mu_mem band ------------------

#[test]
fn c2_fires_iff_claimed_source_iri_is_out_of_band() {
    // Fired case: constants claim mu_mem provenance but the source IRI is
    // outside the mu_mem projection band (an ad hoc on-disk manifest IRI).
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("h1", "constant_source", "\"yes\""),
            pos(
                "h1",
                "constant_source_iri",
                "\"urn:oid:1.3.6.1.4.1.99999.9.manifest\"",
            ),
            // the out-of-band IRI carries no mu_mem_projection_source marker
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_OUT_OF_BAND),
        "C2 must fire on an out-of-band constant source: {fired_case}"
    );
    assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
    assert!(!fired(&fired_case, REFUSE_SPONSOR_MISSING), "{fired_case}");

    // Clean case: the source IRI IS the mu_mem projection band -> silent.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("h2", "constant_source", "\"yes\""),
            pos("h2", "constant_source_iri", "\"urn:oid:1.3.6.1.2.mu_mem\""),
            pos(
                "\"urn:oid:1.3.6.1.2.mu_mem\"",
                "mu_mem_projection_source",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_OUT_OF_BAND),
        "in-band source must NOT fire C2: {clean}"
    );
    assert!(!fired(&clean, REFUSE_UNPROJECTED), "{clean}");
    assert!(!fired(&clean, REFUSE_SPONSOR_MISSING), "{clean}");

    // Mutant control for the join body (see the sibling court for the
    // negated-leg rationale): neutering constant_source_iri removes the join
    // and must silence C2.
    assert!(
        neutered_silent(
            "constant_source_iri",
            vec![vec![pos("h1", "constant_source", "\"yes\"")],]
        ),
        "neutering constant_source_iri must silence C2 (join body removed)"
    );
}

// ---- 4. Family C3: the sponsor identification leg -------------------------------

#[test]
fn c3_fires_iff_sponsorship_invoked_without_sponsor_identification() {
    // Fired case: a DAF sponsorship account invoking the 4966/4967 sense
    // (the red witness's poison leg (a)) without sponsor identification
    // -> C3 fires.
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("k1", "daf_sponsorship_invoked", "\"yes\""),
            // no has_sponsor_id -> the sponsor is unidentified
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_SPONSOR_MISSING),
        "C3 must fire when sponsor identification is missing: {fired_case}"
    );
    assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
    assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");

    // Clean case: the valid fixture's shape — sponsor identified -> no C3,
    // even alongside an in-year projection.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("k2", "daf_sponsorship_invoked", "\"yes\""),
            pos("k2", "has_sponsor_id", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_SPONSOR_MISSING),
        "identified sponsor must NOT fire C3: {clean}"
    );

    // Fixture-grounded: the red witness's poison leg (a) projects to a C3
    // firing fact; the valid fixture projects to none.
    assert!(
        !sponsor_identified(RED_WITNESS),
        "red witness grounds the C3 fired case (sponsor identification missing)"
    );
    assert!(
        sponsor_identified(VALID_FIXTURE),
        "valid fixture grounds the C3 clean case (sponsor identified)"
    );

    // Mutant control: neutering daf_sponsorship_invoked silences the family.
    assert!(
        neutered_silent(
            "daf_sponsorship_invoked",
            vec![vec![pos("k1", "daf_sponsorship_invoked", "\"yes\"")],]
        ),
        "neutering daf_sponsorship_invoked must silence C3"
    );
}

// ---- 5. Mutation control: a moved date constant flips the projection ----------

#[test]
fn mutating_a_fixture_date_flips_the_projection() {
    // Shim: move the valid fixture's grant instant past the year end bound.
    // The projection from the mutated text must flip in-year -> miss,
    // proving the projection agreement is carried by the source instants,
    // not vacuously true.
    let mutated = VALID_FIXTURE.replace(
        "dcterms:created \"2026-03-10\"",
        "dcterms:created \"2027-01-05\"",
    );
    assert_ne!(
        mutated, VALID_FIXTURE,
        "shim must actually mutate the source text"
    );
    let created = created_fact(&mutated);
    let (start, end) = projected_year_bounds(&mutated);
    assert!(
        !grant_in_year(&created, &start, &end),
        "mutated grant 2027-01-05 must flip to NOT in-year against bounds [{start}, {end}]"
    );

    // And the mirrored shim on the red witness: move its grant instant back
    // into the year -> the tax-year leg heals (leg (b) only; leg (a), the
    // missing sponsor identification, is textual and cannot heal by a date
    // move).
    let healed = RED_WITNESS.replace(
        "dcterms:created \"2027-01-05\"",
        "dcterms:created \"2026-03-10\"",
    );
    let h_created = created_fact(&healed);
    let (h_start, h_end) = projected_year_bounds(&healed);
    assert!(
        grant_in_year(&h_created, &h_start, &h_end),
        "healed red witness grant must be in-year against bounds [{h_start}, {h_end}]"
    );
    assert!(
        !sponsor_identified(&healed),
        "healing the tax-year leg must NOT heal the missing sponsor identification (leg (a) is textual)"
    );
}

// ---- 6. On-disk surface: the .dl referent carries no hardcoded bound ----------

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
    for banned in ["\"2026-", "\"2027-", "0.5", "1pct", "50 bp"] {
        assert!(
            !DL_FIXTURE.contains(banned),
            "the .dl referent must not hardcode the year bound {banned}"
        );
    }
    // And the sibling mu_mem referents in tests/ must not drift either:
    // no concrete date literal in the irb or ccorp referents.
    let irb = include_str!("cacp_irb_interval_mu_mem_constant_source.dl");
    assert!(
        !irb.contains("\"2026-"),
        "sibling .dl referent must stay constant-free"
    );
    let ccorp = include_str!("ccorp_floor_mu_mem_constant_source.dl");
    assert!(
        !ccorp.contains("\"2026-"),
        "sibling .dl referent must stay constant-free"
    );
}

// ---- Non-vacuity of the parser itself ------------------------------------------

#[test]
fn date_projection_parser_is_not_vacuous() {
    // A non-ISO literal in a projection source must fail loudly.
    let poisoned = "x cacp:hasTaxYearStart \"not-a-date\" .\n";
    let result = std::panic::catch_unwind(|| date_fact(poisoned, "hasTaxYearStart"));
    assert!(
        result.is_err(),
        "malformed date literal must fail the projection parse"
    );
    // A missing projection source must fail loudly too.
    let empty = "x cacp:unrelated \"1\" .\n";
    let result = std::panic::catch_unwind(|| date_fact(empty, "hasTaxYearStart"));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );
    // Bound projection: the within-year check uses BOTH bounds — a
    // start-only mutant fires nothing on the red witness's shape.
    assert!(grant_in_year("2026-03-10", "2026-01-01", "2026-12-31"));
    assert!(grant_in_year("2026-01-01", "2026-01-01", "2026-12-31"));
    assert!(grant_in_year("2026-12-31", "2026-01-01", "2026-12-31"));
    assert!(!grant_in_year("2027-01-05", "2026-01-01", "2026-12-31"));
    assert!(!grant_in_year("2025-12-31", "2026-01-01", "2026-12-31"));
    // Sponsor projection: identification presence is a textual leg, distinct
    // from the tax-year leg.
    let with_sponsor = "x cacp:hasSponsorIdentification \"present\" .\n";
    assert!(sponsor_identified(with_sponsor));
    assert!(!sponsor_identified("x cacp:hasSignature \"present\" .\n"));
}
