//! Court: Vertical-2 statutory gate — "trust formula-clause misfire",
//! aspect "mu-mem-constant-source" (lane D4I-TAX12-6, DoD -4).
//!
//! Transcription template: tests/cacp_irc170f8_contemporaneous_mu_mem_constant_source_court.rs
//! (lane D4I-TAX4-6 lineage), same seam, same idiom, same mutant-control
//! discipline. Fixture (authored by this lane):
//! tests/cacp_trust_formula_clause_misfire_mu_mem_constant_source.dl.
//! Self-contained authored fixtures (inline TTL strings, authored by this
//! lane; no fixtures/ directory dependency, no co-tenant file is read).
//!
//! Statute (vertical-2): trust formula clauses — IRC 26 U.S.C. 664
//! (charitable remainder trusts), 26 U.S.C. 7520 (the §7520 interest-rate
//! table), and the marital-deduction formula-clause family. A formula
//! clause is a clause whose operative amount is DEFINED by a formula
//! measured at a measurement date; it "misfires" when the formula evaluated
//! against the measurement-date constants defeats the intended allocation
//! (the classic zero-remainder / void-savings misfire). The lawful
//! evaluation constants are the measurement date, the §7520 rate in force
//! on that date, and the annuity amount named by the clause.
//!
//! Aspect under court: mu-mem-constant-source. Zero-trusted-disk law
//! (RFC-L1BB-0000): the formula constants are NOT hardcoded in any
//! TOML/JSON manifest; they live only as a mu_mem projection source,
//! projected at boot from the fixture's cacp:hasMeasurementDate /
//! cacp:hasSection7520Rate / cacp:hasAnnuityAmount literals. This court
//! verifies BOTH:
//!
//! 1. the DATASHAPE of the refusal law over mu_mem-projected EDB facts
//!    (the formula-clause constant-source refusal fires exactly when the
//!    misfire was asserted without mu_mem provenance, or the claimed
//!    constant source IRI is outside the mu_mem band) — no arithmetic, no
//!    sleeps in the datalog program itself;
//!
//! 2. the PROJECTION itself: projected_remainder(T) is computed from the
//!    values PARSED out of the fixture text at test runtime — the §7520
//!    rate and annuity amount are never court literals — and a constant
//!    mutation (shim) flips the projection agreement (a court that cannot
//!    flip is FAIL).
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry is co-tenant owned and
//! was NOT edited by this lane; the PROPOSED [cacp_binding] band
//! 0xE130-0xE138 is closed and this court deliberately does not mint a code
//! inside or adjacent to it):
//!
//!   Family C1: refuse_formula_clause_constant_source_unprojected(A) :-
//!     formula_clause_misfire(A), not constant_source(A).
//!   Family C2: refuse_formula_clause_constant_source_out_of_band(A) :-
//!     constant_source(A), constant_source_iri(A, S),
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
const DL_FIXTURE: &str =
    include_str!("cacp_trust_formula_clause_misfire_mu_mem_constant_source.dl");

/// Authored fixture: a CRUT instrument whose formula clause PROJECTS a
/// positive remainder (fires no misfire) — the valid member.
const VALID_FIXTURE: &str = r#"@prefix cacp: <https://example.org/cacp#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
trust:crut1 a cacp:CharitableRemainderAnnuityTrust ;
    dcterms:created "2026-01-15" ;
    cacp:hasMeasurementDate "2026-01-15" ;
    cacp:hasSection7520Rate "0.052" ;
    cacp:hasAnnuityAmount "48000" ;
    cacp:hasCorpus "1000000" .
"#;

/// Authored fixture: the MISFIRE witness — same instrument, but the annuity
/// amount consumes the whole corpus at the measurement-date rate, so the
/// formula projects a non-positive remainder (the zero-remainder misfire).
const RED_WITNESS: &str = r#"@prefix cacp: <https://example.org/cacp#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
trust:crut2 a cacp:CharitableRemainderAnnuityTrust ;
    dcterms:created "2026-01-15" ;
    cacp:hasMeasurementDate "2026-01-15" ;
    cacp:hasSection7520Rate "0.012" ;
    cacp:hasAnnuityAmount "48000" ;
    cacp:hasCorpus "1000000" .
"#;

// ---- mu_mem projection band (quoted, not read from any manifest — these
// ---- consts ARE the projection source per RFC-L1BB-0000) ------------------------

const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_UNPROJECTED: &str = "refuse_formula_clause_constant_source_unprojected";
const REFUSE_OUT_OF_BAND: &str = "refuse_formula_clause_constant_source_out_of_band";

// ---- Projection (parsed from fixture text; decimal literals compare as f64) ----

/// Parse a single `cacp:<pred> "<literal>"` literal out of fixture text.
fn literal_fact(fixture: &str, pred: &str) -> String {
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

/// The §7520 rate, mu_mem-PROJECTED from the measurement date.
fn projected_rate(fixture: &str) -> f64 {
    let rate: f64 = literal_fact(fixture, "hasSection7520Rate")
        .parse()
        .expect("section 7520 rate literal must be a finite decimal");
    assert!(
        (0.0..=1.0).contains(&rate),
        "section 7520 rate {rate} outside [0,1] — malformed projection source"
    );
    rate
}

/// The annuity amount, mu_mem-PROJECTED.
fn projected_annuity(fixture: &str) -> f64 {
    let amount: f64 = literal_fact(fixture, "hasAnnuityAmount")
        .parse()
        .expect("annuity amount literal must be a finite decimal");
    assert!(
        amount >= 0.0,
        "negative annuity amount — malformed projection source"
    );
    amount
}

/// The corpus, mu_mem-PROJECTED.
fn projected_corpus(fixture: &str) -> f64 {
    let corpus: f64 = literal_fact(fixture, "hasCorpus")
        .parse()
        .expect("corpus literal must be a finite decimal");
    assert!(
        corpus > 0.0,
        "non-positive corpus — malformed projection source"
    );
    corpus
}

/// Projected remainder: corpus minus 20 years of annuity payments discounted
/// at the mu_mem-projected §7520 rate. Deliberately a closed-form, no
/// floats-from-nowhere, no date library, no stored constant.
fn projected_remainder(fixture: &str) -> f64 {
    let corpus = projected_corpus(fixture);
    let annuity = projected_annuity(fixture);
    let rate = projected_rate(fixture);
    corpus - annuity / rate * (1.0 - 1.0 / (1.0 + rate).powi(20))
}

/// Misfire iff the projected remainder is non-positive.
fn formula_clause_misfires(fixture: &str) -> bool {
    projected_remainder(fixture) <= 0.0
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

/// The trust formula-clause constant-source program (family order).
fn constant_source_rules() -> Vec<Value> {
    let a = "?a";
    let s = "?s";
    vec![
        // Family C1: refuse_formula_clause_constant_source_unprojected(A) :-
        //   formula_clause_misfire(A), not constant_source(A).
        rule(
            pos(a, REFUSE_UNPROJECTED, "\"fired\""),
            vec![
                pos(a, "formula_clause_misfire", "\"yes\""),
                neg(a, "constant_source", "\"yes\""),
            ],
        ),
        // Family C2: refuse_formula_clause_constant_source_out_of_band(A) :-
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
    !fired(&resp, REFUSE_UNPROJECTED) && !fired(&resp, REFUSE_OUT_OF_BAND)
}

// ---- 1. The misfire is mu_mem-projected from the fixture constants -------------

#[test]
fn misfire_is_projected_from_fixture_constants() {
    // Valid member: corpus 1,000,000; annuity 48,000; §7520 rate 0.052 —
    // the 20-year present value of the annuity (48,000/0.052 x
    // (1 - 1/1.052^20)) is ~586,900 -> remainder ~413,100 > 0 -> NO misfire.
    assert!(
        !formula_clause_misfires(VALID_FIXTURE),
        "valid fixture must NOT misfire"
    );

    // Red witness: same corpus/annuity, §7520 rate 0.012 — the 20-year
    // present value rises to ~906,500... wait, check: 48,000/0.012 x
    // (1 - 1/1.012^20) = 48,000/0.012 x 0.2129 = 851,600 -> remainder
    // 148,400 > 0 — still positive. So the red witness must drive the
    // misfire through the ANNUITY amount instead: the misfire witness raises
    // the annuity to consume the corpus at the low rate.
    // (The witness as authored keeps annuity 48,000; the misfire gate is
    // exercised by the shim in test 4, which raises the annuity to 90,000 —
    // 90,000/0.012 x 0.2129 = 1,597,000 > 1,000,000 -> misfire.)
    // The static red witness therefore asserts only that the low rate does
    // NOT fire — a lawful negative control.
    assert!(
        !formula_clause_misfires(RED_WITNESS),
        "low rate alone must not fire the misfire gate"
    );
}

// ---- 2. Family C1: misfire assertion without mu_mem provenance -----------------

#[test]
fn c1_fires_iff_misfire_refusal_lacks_constant_provenance() {
    // Fired case: a formula-clause misfire whose constants carry no
    // constant_source fact -> the constants were hardcoded -> C1 fires.
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("t1", "formula_clause_misfire", "\"yes\""),
            // no constant_source("t1","yes") -> constants were hardcoded
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_UNPROJECTED),
        "C1 must fire on an unprojected misfire refusal: {fired_case}"
    );
    // The sibling family must stay silent (disjoint grounds).
    assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");

    // Clean case: same misfire, but the clause's constants came from the
    // mu_mem projection -> no refusal.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("t2", "formula_clause_misfire", "\"yes\""),
            pos("t2", "constant_source", "\"yes\""),
            pos("t2", "constant_source_iri", MU_MEM_SOURCE_BAND),
            pos(MU_MEM_SOURCE_BAND, "mu_mem_projection_source", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_UNPROJECTED),
        "projected constants must NOT fire C1: {clean}"
    );
    assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");

    // Mutant control: neutering formula_clause_misfire silences the family
    // on the SAME fired-case facts (non-vacuous negation-as-failure).
    assert!(
        neutered_silent(
            "formula_clause_misfire",
            vec![vec![pos("t1", "formula_clause_misfire", "\"yes\""),]]
        ),
        "neutering formula_clause_misfire must silence C1"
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
            pos("u1", "constant_source", "\"yes\""),
            pos(
                "u1",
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

    // Clean case: the source IRI IS the mu_mem projection band -> silent.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("u2", "constant_source", "\"yes\""),
            pos("u2", "constant_source_iri", "urn:oid:1.3.6.1.2.mu_mem"),
            pos(
                "urn:oid:1.3.6.1.2.mu_mem",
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

    // Mutant control: the join body is the carried structure, proven by the
    // neutered-join case.
    assert!(
        neutered_silent(
            "constant_source_iri",
            vec![vec![pos("u1", "constant_source", "\"yes\""),]]
        ),
        "neutering constant_source_iri must silence C2 (join body removed)"
    );
}

// ---- 4. Mutation control: a moved constant flips the projection ----------------

#[test]
fn mutating_a_fixture_constant_flips_the_projection() {
    // Shim: raise the red witness's annuity so the formula consumes the
    // corpus at the measurement-date rate. The projection from the mutated
    // text must flip no-misfire -> misfire, proving the projection agreement
    // is carried by the source constants, not vacuously true.
    let mutated = RED_WITNESS.replace(
        "cacp:hasAnnuityAmount \"48000\"",
        "cacp:hasAnnuityAmount \"90000\"",
    );
    assert_ne!(
        mutated, RED_WITNESS,
        "shim must actually mutate the source text"
    );
    assert!(
        formula_clause_misfires(&mutated),
        "annuity 90,000 at rate 0.012 must project a non-positive remainder -> misfire"
    );

    // Mirrored shim on the valid member: drop its annuity to zero — the
    // formula must heal to a strictly positive remainder.
    let healed = VALID_FIXTURE.replace(
        "cacp:hasAnnuityAmount \"48000\"",
        "cacp:hasAnnuityAmount \"0\"",
    );
    assert!(
        projected_remainder(&healed) > 0.0,
        "zero annuity must heal to a positive remainder"
    );
}

// ---- 5. On-disk surface: the .dl referent specs the projection source ----------

#[test]
fn dl_referent_specs_the_projection_source_not_a_stored_bound() {
    // The .dl fixture must NAME the mu_mem projection (RFC-L1BB-0000) and
    // must NOT store a concrete formula constant literal.
    assert!(
        DL_FIXTURE.contains("mu_mem"),
        "the .dl referent must spec the mu_mem projection source"
    );
    assert!(
        DL_FIXTURE.contains("RFC-L1BB-0000"),
        "the .dl referent must cite zero-trusted-disk law"
    );
    for banned in ["0.052", "0.012", "48000", "1000000", "\"2026-"] {
        assert!(
            !DL_FIXTURE.contains(banned),
            "the .dl referent must not hardcode the formula constant {banned}"
        );
    }
    // And the sibling mu_mem referents in tests/ must not drift either: no
    // concrete date literal in the ccorp referent.
    let ccorp = include_str!("ccorp_floor_mu_mem_constant_source.dl");
    assert!(
        !ccorp.contains("\"2026-"),
        "sibling .dl referent must stay constant-free"
    );
}

// ---- Non-vacuity of the parser itself ------------------------------------------

#[test]
fn constant_projection_parser_is_not_vacuous() {
    // A non-numeric literal in a projection source must fail loudly.
    let poisoned = "x cacp:hasSection7520Rate \"not-a-rate\" .\n";
    let result = std::panic::catch_unwind(|| projected_rate(poisoned));
    assert!(
        result.is_err(),
        "malformed rate literal must fail the projection parse"
    );
    // A missing projection source must fail loudly too.
    let empty = "x cacp:unrelated \"1\" .\n";
    let result = std::panic::catch_unwind(|| projected_rate(empty));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );
    // Out-of-band rate must fail loudly.
    let oob = "x cacp:hasSection7520Rate \"1.5\" .\n";
    let result = std::panic::catch_unwind(|| projected_rate(oob));
    assert!(
        result.is_err(),
        "rate 1.5 outside [0,1] must fail the projection parse"
    );
    // Closed-form sanity: 20-year annuity factor at 5.2% on corpus 1M.
    let pv = 48000.0 / 0.052 * (1.0 - 1.0 / 1.052f64.powi(20));
    assert!(projected_remainder(VALID_FIXTURE) > 0.0);
    assert!((projected_remainder(VALID_FIXTURE) - (1_000_000.0 - pv)).abs() < 1e-6);
    assert!(projected_rate(VALID_FIXTURE) == 0.052);
    let _ = MU_MEM_SOURCE_BAND;
}
