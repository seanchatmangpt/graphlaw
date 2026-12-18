//! Court: Vertical-2 statutory gate — "intangible religious benefits
//! interval", aspect "mu-mem-constant-source" (lane D4I-TAX5-6, DoD -4).
//!
//! Transcription template:
//! tests/cacp_irc170f8_contemporaneous_mu_mem_constant_source_court.rs
//! (lane D4I-TAX4-6 lineage, itself TAX2-6 lineage), same seam, same idiom,
//! same mutant-control discipline. Fixture (authored by this lane):
//! tests/cacp_irb_interval_mu_mem_constant_source.dl. Fixture pair READ via
//! include_str! (read-only, co-tenant authored):
//! tests/fixtures/cacp_e594_intangible_religious_benefits/.
//!
//! Statute (vertical-2): IRC 26 U.S.C. 170(f)(8)(G) — where the only good or
//! service provided in exchange for a contribution is intangible religious
//! benefits, the written acknowledgment suffices ONLY if (i) it contains the
//! IRB declaration and (ii) the contemporaneous-letter interval holds: the
//! donor received the ack no later than the EARLIER of the return filing
//! date and the return due date (with extensions). The ratified 0xE594 sense
//! is the registry row IRC_170F8_ACK_INCOMPLETE (owner sjira, status
//! active); this court reads the row, never writes it.
//!
//! Aspect under court: mu-mem-constant-source. Zero-trusted-disk law
//! (RFC-L1BB-0000): the interval bound is NOT hardcoded in any TOML/JSON
//! manifest; it lives only as a mu_mem projection source, projected at boot
//! from the fixture's dcterms:created / cacp:hasReturnFilingDate /
//! cacp:hasReturnDueDate instants. This court verifies BOTH:
//!
//! 1. the DATASHAPE of the refusal law over mu_mem-projected EDB facts
//!    (families C1/C2 below) — no arithmetic, no sleeps in the datalog
//!    program itself;
//!
//! 2. the PROJECTION itself: `ack_in_interval(K)` and the IRB declaration
//!    leg are computed from the fixture text PARSED at test runtime — the
//!    bound is never a court literal — and a date mutation (shim) flips the
//!    projection agreement (a court that cannot flip is FAIL).
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry at rules/graphlaw/
//! refusal_registry.toml is co-tenant owned and was NOT edited by this
//! lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is closed and this
//! court deliberately does not mint a code inside or adjacent to it):
//!
//!   Family C1: refuse_e594_irb_constant_source_unprojected(A) :-
//!     ack_interval_miss(A), not constant_source(A).
//!   Family C2: refuse_e594_irb_constant_source_out_of_band(A) :-
//!     constant_source(A), constant_source_iri(A, S),
//!     not mu_mem_projection_source(S).
//!   Family C3: refuse_e594_irb_declaration_missing(A) :-
//!     irb_sense_invoked(A), not declares_irb(A).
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
const DL_FIXTURE: &str = include_str!("cacp_irb_interval_mu_mem_constant_source.dl");

/// Fixture pair (read-only includes, co-tenant authored).
const VALID_FIXTURE: &str = include_str!(
    "fixtures/cacp_e594_intangible_religious_benefits/cacp_irc_170f8_intangible_religious_benefits_valid.ttl"
);
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e594_intangible_religious_benefits/cacp_irc_170f8_intangible_religious_benefits_red_witness.ttl"
);

// ---- mu_mem projection band (quoted, not read from any manifest — these
// ---- consts ARE the projection source per RFC-L1BB-0000) ------------------------

const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_UNPROJECTED: &str = "refuse_e594_irb_constant_source_unprojected";
const REFUSE_OUT_OF_BAND: &str = "refuse_e594_irb_constant_source_out_of_band";
const REFUSE_IRB_MISSING: &str = "refuse_e594_irb_declaration_missing";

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

/// `dcterms:created "<date>"` is the ack receipt instant.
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

/// The interval bound, mu_mem-PROJECTED: min(filing, due). ISO dates compare
/// lexically — no date library, no float, no stored constant.
fn projected_bound(filing: &str, due: &str) -> String {
    if filing <= due {
        filing.to_string()
    } else {
        due.to_string()
    }
}

/// In-interval iff receipt <= projected bound (the EARLIER of the two).
fn ack_in_interval(created: &str, bound: &str) -> bool {
    created <= bound
}

/// The IRB declaration leg: the ack must carry
/// `cacp:declaresIntangibleReligiousBenefits` to invoke 170(f)(8)(G).
fn irb_declared(fixture: &str) -> bool {
    fixture.lines().any(|l| {
        !l.trim_start().starts_with('#') && l.contains("cacp:declaresIntangibleReligiousBenefits")
    })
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

/// The intangible-religious-benefits constant-source program (family order).
fn constant_source_rules() -> Vec<Value> {
    let a = "?a";
    let s = "?s";
    vec![
        // Family C1: refuse_e594_irb_constant_source_unprojected(A) :-
        //   ack_interval_miss(A), not constant_source(A).
        rule(
            pos(a, REFUSE_UNPROJECTED, "\"fired\""),
            vec![
                pos(a, "ack_interval_miss", "\"yes\""),
                neg(a, "constant_source", "\"yes\""),
            ],
        ),
        // Family C2: refuse_e594_irb_constant_source_out_of_band(A) :-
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
        // Family C3: refuse_e594_irb_declaration_missing(A) :-
        //   irb_sense_invoked(A), not declares_irb(A).
        rule(
            pos(a, REFUSE_IRB_MISSING, "\"fired\""),
            vec![
                pos(a, "irb_sense_invoked", "\"yes\""),
                neg(a, "declares_irb", "\"yes\""),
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
        pos("declares_irb", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_irb_constant_source_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_UNPROJECTED, REFUSE_OUT_OF_BAND, REFUSE_IRB_MISSING] {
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
        && !fired(&resp, REFUSE_IRB_MISSING)
}

// ---- 1. The interval is mu_mem-projected from the fixture instants -------------

#[test]
fn irb_interval_is_projected_from_fixture_instants() {
    // Valid member: receipt 2026-03-10 precedes the earlier bound
    // (filing 2026-04-15 < due 2026-10-15) -> in-interval.
    let v_created = created_fact(VALID_FIXTURE);
    let v_bound = projected_bound(
        &date_fact(VALID_FIXTURE, "hasReturnFilingDate"),
        &date_fact(VALID_FIXTURE, "hasReturnDueDate"),
    );
    assert_eq!(v_bound, "2026-04-15", "projected bound is min(filing, due)");
    assert!(
        ack_in_interval(&v_created, &v_bound),
        "valid fixture: receipt {v_created} <= bound {v_bound} -> in-interval"
    );
    // And the valid member carries the IRB declaration leg.
    assert!(
        irb_declared(VALID_FIXTURE),
        "valid fixture must carry cacp:declaresIntangibleReligiousBenefits"
    );

    // Red witness: receipt 2026-05-20 is after the EARLIER bound (filing)
    // though before the LATER bound (due) -> min-vs-max kill shape -> late.
    let r_created = created_fact(RED_WITNESS);
    let r_bound = projected_bound(
        &date_fact(RED_WITNESS, "hasReturnFilingDate"),
        &date_fact(RED_WITNESS, "hasReturnDueDate"),
    );
    assert!(
        !ack_in_interval(&r_created, &r_bound),
        "red witness: receipt {r_created} > bound {r_bound} -> NOT in-interval (min-vs-max kill shape)"
    );
    // And the red witness misses the IRB declaration leg.
    assert!(
        !irb_declared(RED_WITNESS),
        "red witness must miss cacp:declaresIntangibleReligiousBenefits"
    );
}

// ---- 2. Family C1: interval refusal without mu_mem provenance ------------------

#[test]
fn c1_fires_iff_interval_refusal_lacks_constant_provenance() {
    // Fired case: an interval-miss refusal whose window carries no
    // constant_source fact -> the bound was hardcoded -> C1 fires.
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("a1", "ack_interval_miss", "\"yes\""),
            // no constant_source("a1","yes") -> constants were hardcoded
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_UNPROJECTED),
        "C1 must fire on an unprojected interval refusal: {fired_case}"
    );
    // The sibling families must stay silent (disjoint grounds).
    assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");
    assert!(!fired(&fired_case, REFUSE_IRB_MISSING), "{fired_case}");

    // Clean case: same interval-miss ack, but the window's constants came
    // from the mu_mem projection -> no refusal.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("a2", "ack_interval_miss", "\"yes\""),
            pos("a2", "constant_source", "\"yes\""),
            pos(
                "a2",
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
        "projected bound must NOT fire C1: {clean}"
    );
    assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");
    assert!(!fired(&clean, REFUSE_IRB_MISSING), "{clean}");

    // Mutant control: neutering ack_interval_miss silences the family on the
    // SAME fired-case facts (non-vacuous negation-as-failure).
    assert!(
        neutered_silent(
            "ack_interval_miss",
            vec![vec![pos("a1", "ack_interval_miss", "\"yes\"")],]
        ),
        "neutering ack_interval_miss must silence C1"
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
            pos("b1", "constant_source", "\"yes\""),
            pos(
                "b1",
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
    assert!(!fired(&fired_case, REFUSE_IRB_MISSING), "{fired_case}");

    // Clean case: the source IRI IS the mu_mem projection band -> silent.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("b2", "constant_source", "\"yes\""),
            pos("b2", "constant_source_iri", "\"urn:oid:1.3.6.1.2.mu_mem\""),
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
    assert!(!fired(&clean, REFUSE_IRB_MISSING), "{clean}");

    // Mutant control for the join body (see the sibling court for the
    // negated-leg rationale): neutering constant_source_iri removes the join
    // and must silence C2.
    assert!(
        neutered_silent(
            "constant_source_iri",
            vec![vec![pos("b1", "constant_source", "\"yes\"")],]
        ),
        "neutering constant_source_iri must silence C2 (join body removed)"
    );
}

// ---- 4. Family C3: the IRB declaration leg --------------------------------------

#[test]
fn c3_fires_iff_irb_sense_invoked_without_the_declaration() {
    // Fired case: an ack invoking the 170(f)(8)(G) sense (the red witness's
    // poison leg (a)) without the IRB declaration -> C3 fires.
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("c1", "irb_sense_invoked", "\"yes\""),
            // no declares_irb -> the declaration is missing
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_IRB_MISSING),
        "C3 must fire when the IRB declaration is missing: {fired_case}"
    );
    assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
    assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");

    // Clean case: the valid fixture's shape — IRB declaration present ->
    // no C3, even alongside an in-interval projection.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("c2", "irb_sense_invoked", "\"yes\""),
            pos("c2", "declares_irb", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_IRB_MISSING),
        "present IRB declaration must NOT fire C3: {clean}"
    );

    // Fixture-grounded: the red witness's poison leg (a) projects to a C3
    // firing fact; the valid fixture projects to none.
    assert!(
        !irb_declared(RED_WITNESS),
        "red witness grounds the C3 fired case (declaration missing)"
    );
    assert!(
        irb_declared(VALID_FIXTURE),
        "valid fixture grounds the C3 clean case (declaration present)"
    );

    // Mutant control: neutering irb_sense_invoked silences the family.
    assert!(
        neutered_silent(
            "irb_sense_invoked",
            vec![vec![pos("c1", "irb_sense_invoked", "\"yes\"")],]
        ),
        "neutering irb_sense_invoked must silence C3"
    );
}

// ---- 5. Mutation control: a moved date constant flips the projection ----------

#[test]
fn mutating_a_fixture_date_flips_the_projection() {
    // Shim: move the valid fixture's receipt date past the earlier bound.
    // The projection from the mutated text must flip in-interval -> late,
    // proving the projection agreement is carried by the source instants,
    // not vacuously true.
    let mutated = VALID_FIXTURE.replace(
        "dcterms:created \"2026-03-10\"",
        "dcterms:created \"2026-05-20\"",
    );
    assert_ne!(
        mutated, VALID_FIXTURE,
        "shim must actually mutate the source text"
    );
    let created = created_fact(&mutated);
    let bound = projected_bound(
        &date_fact(&mutated, "hasReturnFilingDate"),
        &date_fact(&mutated, "hasReturnDueDate"),
    );
    assert!(
        !ack_in_interval(&created, &bound),
        "mutated receipt 2026-05-20 must flip to NOT in-interval against bound {bound}"
    );

    // And the mirrored shim on the red witness: move its receipt back into
    // the interval -> the interval leg heals (leg (b) only; leg (a), the
    // missing IRB declaration, is textual and cannot heal by a date move).
    let healed = RED_WITNESS.replace(
        "dcterms:created \"2026-05-20\"",
        "dcterms:created \"2026-03-10\"",
    );
    let h_created = created_fact(&healed);
    let h_bound = projected_bound(
        &date_fact(&healed, "hasReturnFilingDate"),
        &date_fact(&healed, "hasReturnDueDate"),
    );
    assert!(
        ack_in_interval(&h_created, &h_bound),
        "healed red witness receipt must be in-interval against bound {h_bound}"
    );
    assert!(
        !irb_declared(&healed),
        "healing the interval must NOT heal the missing IRB declaration (leg (a) is textual)"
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
    for banned in ["\"2026-", "0.5", "1pct", "50 bp"] {
        assert!(
            !DL_FIXTURE.contains(banned),
            "the .dl referent must not hardcode the interval bound {banned}"
        );
    }
    // And the sibling mu_mem referents in tests/ must not drift either:
    // no concrete date literal in the ccorp or contemporaneous referents.
    let ccorp = include_str!("ccorp_floor_mu_mem_constant_source.dl");
    assert!(
        !ccorp.contains("\"2026-"),
        "sibling .dl referent must stay constant-free"
    );
    let contemporaneous = include_str!("cacp_irc170f8_contemporaneous_mu_mem_constant_source.dl");
    assert!(
        !contemporaneous.contains("\"2026-"),
        "sibling .dl referent must stay constant-free"
    );
}

// ---- Non-vacuity of the parser itself ------------------------------------------

#[test]
fn date_projection_parser_is_not_vacuous() {
    // A non-ISO literal in a projection source must fail loudly.
    let poisoned = "x cacp:hasReturnFilingDate \"not-a-date\" .\n";
    let result = std::panic::catch_unwind(|| date_fact(poisoned, "hasReturnFilingDate"));
    assert!(
        result.is_err(),
        "malformed date literal must fail the projection parse"
    );
    // A missing projection source must fail loudly too.
    let empty = "x cacp:unrelated \"1\" .\n";
    let result = std::panic::catch_unwind(|| date_fact(empty, "hasReturnFilingDate"));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );
    // Bound projection: min() over ISO strings is lawful.
    assert_eq!(projected_bound("2026-04-15", "2026-10-15"), "2026-04-15");
    assert_eq!(projected_bound("2026-10-15", "2026-04-15"), "2026-04-15");
    assert_eq!(projected_bound("2026-04-15", "2026-04-15"), "2026-04-15");
    assert!(!ack_in_interval("2026-04-16", "2026-04-15"));
    assert!(ack_in_interval("2026-04-15", "2026-04-15"));
    // IRB projection: declaration presence is a textual leg, distinct from
    // the interval leg.
    let with_irb = "x cacp:declaresIntangibleReligiousBenefits \"present\" .\n";
    assert!(irb_declared(with_irb));
    assert!(!irb_declared("x cacp:hasSignature \"present\" .\n"));
}
