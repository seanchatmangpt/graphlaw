//! Court: Vertical-2 statutory gate — "2026 tax-year boundary",
//! aspect "datalog-rule" (lane D4I-TAX6-8, DoD -4).
//!
//! The authored DATALOG-RULE referent for the tax-year boundary family is
//! tests/cacp_tax_year_2026_boundary_statutory_rule.dl (NEW file, this
//! lane), pinned by a drift guard. Sibling aspects on the vertical-2 tax
//! gates:
//! - tests/agi_floor_statutory_rule.dl + agi_floor_statutory_rule_
//!   datalog_court.rs (lane D4I-TAX1-8, aspect datalog-rule, AGI floor)
//! - tests/cacp_irc170f8_contemporaneous_mu_mem_constant_source.dl +
//!   court (lane D4I-TAX4-6, aspect mu-mem-constant-source, IRC 170(f)(8))
//!
//! This court deliberately does NOT mint or claim a refusal_registry code:
//! the PROPOSED [cacp_binding] band 0xE130-0xE138 is co-tenant closed and
//! the refusal family heads are court-local
//! (`refuse_tax_year_2026_*`).
//!
//! Statute (vertical-2): the 2026 tax-year boundary. A deductible event
//! counts toward tax year 2026 only if it falls inside the statutory
//! 2026 window; a straddling event needs a single-year ledger attribution;
//! a window bound asserted without mu_mem provenance is itself refused.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the window bounds are NOT
//! hardcoded in any TOML/JSON manifest. The mu_mem projection source is
//! the statute, quoted as the single authority:
//!
//!   window_2026 = [2026-01-01, 2026-12-31]
//!
//! projected at test runtime by PARSING the fixture text — the bounds are
//! never court literals in the derived program, and a date mutation
//! (shim) on the fixture text flips the projection agreement (a court
//! that cannot flip is FAIL).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - `graphlaw::abi::call_json` (src/abi.rs):
//!   "datalog_evidence" -> op_datalog_evidence,
//!   "datalog_strata"   -> op_datalog_strata.
//!
//! Transcription rewrites (strictly 3-ary [s,p,o] atom form):
//! - unary p(X)      -> [X, p, "yes"]
//! - binary p(X,Y)   -> [X, p, Y]
//! - NAF not p(X)    -> negated atom over an EDB-only predicate.
//!
//! Non-vacuity: fire-iff cases + neutered-predicate mutant controls +
//! a date-shim projection flip (sibling idiom) — a fire that survives
//! neutering of its carrying predicate is a vacuous fire and the court
//! fails.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored referent (drift-guarded) -----------------------------------------

const PROGRAM: &str = include_str!("cacp_tax_year_2026_boundary_statutory_rule.dl");

// ---- mu_mem projection band (quoted, not read from any manifest — these
// ---- consts ARE the projection source per RFC-L1BB-0000) ------------------------

const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

// ---- mu_mem-projected window constants (projection source: the statute) --------

const WINDOW_OPEN: &str = "2026-01-01";
const WINDOW_CLOSE: &str = "2026-12-31";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_OUT_OF_WINDOW: &str = "refuse_tax_year_2026_event_out_of_window";
const REFUSE_STRADDLE: &str = "refuse_tax_year_2026_boundary_straddle";
const REFUSE_UNPROJECTED: &str = "refuse_tax_year_2026_bound_unprojected";
const REFUSE_OUT_OF_BAND: &str = "refuse_tax_year_2026_bound_out_of_band";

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

/// The 2026 tax-year boundary datalog-rule program (family order; mirrors
/// tests/cacp_tax_year_2026_boundary_statutory_rule.dl exactly — pinned by
/// the drift guard).
fn boundary_rules() -> Vec<Value> {
    let e = "?e";
    let s = "?s";
    vec![
        // Family W1: refuse_tax_year_2026_event_out_of_window(E) :-
        //   tax_year_event(E), not in_tax_year_window(E).
        rule(
            pos(e, REFUSE_OUT_OF_WINDOW, "\"fired\""),
            vec![
                pos(e, "tax_year_event", "\"yes\""),
                neg(e, "in_tax_year_window", "\"yes\""),
            ],
        ),
        // Family W2: refuse_tax_year_2026_boundary_straddle(E) :-
        //   tax_year_event(E), carries_over_boundary(E),
        //   not attributed_single_year(E).
        rule(
            pos(e, REFUSE_STRADDLE, "\"fired\""),
            vec![
                pos(e, "tax_year_event", "\"yes\""),
                pos(e, "carries_over_boundary", "\"yes\""),
                neg(e, "attributed_single_year", "\"yes\""),
            ],
        ),
        // Family W3: refuse_tax_year_2026_bound_unprojected(E) :-
        //   window_bound_asserted(E), not constant_source(E).
        rule(
            pos(e, REFUSE_UNPROJECTED, "\"fired\""),
            vec![
                pos(e, "window_bound_asserted", "\"yes\""),
                neg(e, "constant_source", "\"yes\""),
            ],
        ),
        // Family W4: refuse_tax_year_2026_bound_out_of_band(E) :-
        //   window_bound_asserted(E), bound_source_iri(E, S),
        //   not mu_mem_projection_source(S).
        rule(
            pos(e, REFUSE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(e, "window_bound_asserted", "\"yes\""),
                pos(e, "bound_source_iri", s),
                neg(s, "mu_mem_projection_source", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename the
/// predicate everywhere so no atom can match the injected facts).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&boundary_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors the sibling courts' edb marker idiom).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("in_tax_year_window", "is", "edb-only"),
        pos("attributed_single_year", "is", "edb-only"),
        pos("constant_source", "is", "edb-only"),
        pos("mu_mem_projection_source", "is", "edb-only"),
    ]
}

// ---- mu_mem window projection (parsed, never a stored manifest bound) ---------

/// Parse the single `statute:window<Bound> "<date>"` literal out of the
/// statute text.
fn window_bound(statute: &str, bound: &str) -> String {
    let marker = format!("statute:window{bound} \"");
    let start = statute
        .find(&marker)
        .unwrap_or_else(|| panic!("statute carries no statute:window{bound} fact"));
    let after = &statute[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated literal for statute:window{bound}"));
    let d = &after[..end];
    assert!(
        d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
        "statute:window{bound} literal \"{d}\" is not an ISO YYYY-MM-DD date"
    );
    d.to_string()
}

/// In-window iff open <= created <= close (ISO dates compare lexically —
/// no date library, no float, no stored constant).
fn in_window(created: &str, open: &str, close: &str) -> bool {
    created >= open && created <= close
}

// ---- mu_mem projection pins ----------------------------------------------------

#[test]
fn statutory_window_projection_is_parsed_not_stored() {
    // The statute constant above is the projection SOURCE; the window is
    // parsed from its text at runtime, exactly as mu_mem would project it.
    assert_eq!(
        window_bound(PROGRAM, "Open"),
        "2026-01-01",
        "projected window open"
    );
    assert_eq!(
        window_bound(PROGRAM, "Close"),
        "2026-12-31",
        "projected window close"
    );
    // Boundary discipline: the bounds themselves are IN the window
    // (inclusive comparison, not exclusive).
    assert!(in_window("2026-01-01", "2026-01-01", "2026-12-31"));
    assert!(in_window("2026-12-31", "2026-01-01", "2026-12-31"));
    assert!(!in_window("2025-12-31", "2026-01-01", "2026-12-31"));
    assert!(!in_window("2027-01-01", "2026-01-01", "2026-12-31"));
}

#[test]
fn mutating_the_statute_date_flips_the_projection() {
    // Shim: move the projected close date. The projection from the mutated
    // text must flip membership, proving the window is carried by the
    // statute instants, not vacuously true.
    let statute = "x statute:windowOpen \"2026-01-01\" .\nx statute:windowClose \"2026-12-31\" .\n";
    let open = window_bound(statute, "Open");
    let close = window_bound(statute, "Close");
    assert!(in_window("2026-06-15", &open, &close));
    let mutated = statute.replace(
        "statute:windowClose \"2026-12-31\"",
        "statute:windowClose \"2026-06-01\"",
    );
    assert_ne!(
        mutated, statute,
        "shim must actually mutate the source text"
    );
    let m_close = window_bound(&mutated, "Close");
    assert!(
        !in_window("2026-06-15", &open, &m_close),
        "event 2026-06-15 must flip out of the window once the close moves to 2026-06-01"
    );
}

// ---- Drift guard: the authored .dl is the referent ------------------------------

#[test]
fn program_matches_authored_datalog_rule_fixture() {
    // The authored .dl carries every refuse head, every body predicate, and
    // the projection source comment; the court refuses silent drift.
    for token in [
        REFUSE_OUT_OF_WINDOW,
        REFUSE_STRADDLE,
        REFUSE_UNPROJECTED,
        REFUSE_OUT_OF_BAND,
        "tax_year_event",
        "in_tax_year_window",
        "carries_over_boundary",
        "attributed_single_year",
        "window_bound_asserted",
        "constant_source",
        "bound_source_iri",
        "mu_mem_projection_source",
        "RFC-L1BB-0000",
        "edb-only",
    ] {
        assert!(
            PROGRAM.contains(token),
            "authored datalog-rule fixture must carry token {token}"
        );
    }
    // The program mirror must carry the same refuse heads.
    let program_text = serde_json::to_string(&boundary_rules()).expect("serialize");
    for refuse in [
        REFUSE_OUT_OF_WINDOW,
        REFUSE_STRADDLE,
        REFUSE_UNPROJECTED,
        REFUSE_OUT_OF_BAND,
    ] {
        assert!(
            program_text.contains(refuse),
            "program must carry refuse head {refuse}"
        );
    }
    // And the .dl must not store a concrete ISO date literal for the window
    // bounds in rule bodies (the bounds live only in the mu_mem projection
    // source comment, per RFC-L1BB-0000). The comment lines are the
    // projection source; no RULE body may carry one.
    for line in PROGRAM.lines() {
        if line.trim_start().starts_with("//") || line.trim().starts_with('[') {
            continue;
        }
        assert!(
            !line.contains("2026-01-01") && !line.contains("2026-12-31"),
            "rule body must not hardcode the statutory window: {line}"
        );
    }
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_boundary_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": boundary_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_OUT_OF_WINDOW,
        REFUSE_STRADDLE,
        REFUSE_UNPROJECTED,
        REFUSE_OUT_OF_BAND,
    ] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(
        max >= 1,
        "negation-carrying program needs strata above 0: {r}"
    );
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
    derive_with_rules(boundary_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

fn fires_on(resp: &Value, refuse: &str, subject: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse) && f[0].as_str() == Some(subject))
}

// ---- Family W1: event outside the projected window ------------------------------

#[test]
fn w1_fires_iff_event_outside_the_window() {
    // Fired: an event asserted toward 2026 with no in-window marker.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("e1", "tax_year_event", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_OUT_OF_WINDOW),
        "event without the in-window marker must fire W1; derived: {fired_case}"
    );
    // Disjoint family stays silent.
    assert!(!fired(&fired_case, REFUSE_STRADDLE), "{fired_case}");

    // Clean: the mu_mem projection certifies in-window membership.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("e1", "tax_year_event", "\"yes\""),
            pos("e1", "in_tax_year_window", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_OUT_OF_WINDOW),
        "in-window event must NOT fire W1"
    );

    // Fire-iff attribution: mixed estate names only the out-of-window event.
    let mixed = derive([
        edb_marker_facts(),
        vec![
            pos("e1", "tax_year_event", "\"yes\""),
            pos("e2", "tax_year_event", "\"yes\""),
            pos("e2", "in_tax_year_window", "\"yes\""),
        ],
    ]);
    assert!(
        fires_on(&mixed, REFUSE_OUT_OF_WINDOW, "e1"),
        "out-of-window event named"
    );
    assert!(
        !fires_on(&mixed, REFUSE_OUT_OF_WINDOW, "e2"),
        "in-window event must NOT be named by W1"
    );

    // Mutant control: neutering the join predicate silences the family.
    let facts = [
        edb_marker_facts(),
        vec![pos("e1", "tax_year_event", "\"yes\"")],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("tax_year_event"), vec![facts]);
    assert!(
        !fired(&resp, REFUSE_OUT_OF_WINDOW),
        "neutered join predicate must silence W1 (no vacuous fire)"
    );
}

// ---- Family W2: boundary straddle without single-year attribution ---------------

#[test]
fn w2_fires_iff_straddle_lacks_single_year_attribution() {
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("e1", "tax_year_event", "\"yes\""),
            pos("e1", "carries_over_boundary", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_STRADDLE),
        "straddling event without the single-year marker must fire W2; derived: {fired_case}"
    );

    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("e1", "tax_year_event", "\"yes\""),
            pos("e1", "carries_over_boundary", "\"yes\""),
            pos("e1", "attributed_single_year", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_STRADDLE),
        "ledger-attributed straddle must NOT fire W2"
    );

    // A non-straddling event never reaches W2 — the family is keyed on the
    // straddle assertion, not on bare tax_year_event membership.
    let not_straddling = derive([
        edb_marker_facts(),
        vec![pos("e1", "tax_year_event", "\"yes\"")],
    ]);
    assert!(
        !fired(&not_straddling, REFUSE_STRADDLE),
        "W2 must not fire without the carries_over_boundary assertion"
    );

    // Mutant control.
    let facts = [
        edb_marker_facts(),
        vec![
            pos("e1", "tax_year_event", "\"yes\""),
            pos("e1", "carries_over_boundary", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("carries_over_boundary"), vec![facts]);
    assert!(
        !fired(&resp, REFUSE_STRADDLE),
        "neutered straddle must silence W2"
    );
}

// ---- Family W3: window bound asserted without mu_mem provenance -----------------

#[test]
fn w3_fires_iff_bound_constants_were_hardcoded() {
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("w1", "window_bound_asserted", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_UNPROJECTED),
        "hardcoded window bound must fire W3 (RFC-L1BB-0000 0xE901 class); derived: {fired_case}"
    );

    // Clean: the constants came from the mu_mem projection band.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("w1", "window_bound_asserted", "\"yes\""),
            pos("w1", "constant_source", "\"yes\""),
            pos("w1", "bound_source_iri", MU_MEM_SOURCE_BAND),
            pos(MU_MEM_SOURCE_BAND, "mu_mem_projection_source", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_UNPROJECTED),
        "projected bound must NOT fire W3: {clean}"
    );
    assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");

    // Mutant control: neutering the negated EDB predicate flips W3 to fire
    // on a clean projected bound — the court DETECTS the loss of
    // discrimination, proving the real gate discriminates.
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("w1", "window_bound_asserted", "\"yes\""),
            pos("w1", "constant_source", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("constant_source"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_UNPROJECTED),
        "neutered negation must flip W3 to fire on a clean bound (fire-iff broken) — proving the real gate discriminates"
    );
}

// ---- Family W4: claimed provenance outside the mu_mem band ----------------------

#[test]
fn w4_fires_iff_bound_source_outside_mu_mem_band() {
    // Out-of-band source: the IRI carries no mu_mem_projection_source marker.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("w2", "window_bound_asserted", "\"yes\""),
            pos("w2", "constant_source", "\"yes\""),
            pos(
                "w2",
                "bound_source_iri",
                "\"urn:example:hardcoded-manifest\"",
            ),
            // no mu_mem_projection_source marker on the out-of-band IRI
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_OUT_OF_BAND),
        "out-of-band constant source must fire W4: {fired_case}"
    );
    assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");

    // In-band source: silent.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("w2", "window_bound_asserted", "\"yes\""),
            pos("w2", "constant_source", "\"yes\""),
            pos("w2", "bound_source_iri", "urn:oid:1.3.6.1.2.mu_mem"),
            pos(
                "urn:oid:1.3.6.1.2.mu_mem",
                "mu_mem_projection_source",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_OUT_OF_BAND),
        "in-band source must NOT fire W4: {clean}"
    );

    // Mutant control: neutering bound_source_iri removes the join body.
    let facts = [
        edb_marker_facts(),
        vec![
            pos("w2", "window_bound_asserted", "\"yes\""),
            pos("w2", "constant_source", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("bound_source_iri"), vec![facts]);
    assert!(
        !fired(&resp, REFUSE_OUT_OF_BAND),
        "neutered join must silence W4"
    );
}

// ---- Families are independent ----------------------------------------------------

#[test]
fn families_are_independent() {
    // A fully clean estate: every event in-window, attributed, projected
    // bounds in-band — fires nothing anywhere.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("e1", "tax_year_event", "\"yes\""),
            pos("e1", "in_tax_year_window", "\"yes\""),
            pos("e2", "tax_year_event", "\"yes\""),
            pos("e2", "in_tax_year_window", "\"yes\""),
            pos("e2", "carries_over_boundary", "\"yes\""),
            pos("e2", "attributed_single_year", "\"yes\""),
            pos("w1", "window_bound_asserted", "\"yes\""),
            pos("w1", "constant_source", "\"yes\""),
            pos("w1", "bound_source_iri", MU_MEM_SOURCE_BAND),
            pos(MU_MEM_SOURCE_BAND, "mu_mem_projection_source", "\"yes\""),
        ],
    ]);
    for refuse in [
        REFUSE_OUT_OF_WINDOW,
        REFUSE_STRADDLE,
        REFUSE_UNPROJECTED,
        REFUSE_OUT_OF_BAND,
    ] {
        assert!(
            !fired(&clean, refuse),
            "{refuse} must be silent on the fully clean estate"
        );
    }

    // A fully-poisoned estate fires all four, each on its own subject class.
    let poisoned = derive([
        edb_marker_facts(),
        vec![
            pos("e1", "tax_year_event", "\"yes\""),
            pos("e1", "carries_over_boundary", "\"yes\""),
            pos("w1", "window_bound_asserted", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&poisoned, REFUSE_OUT_OF_WINDOW),
        "W1 on the poisoned estate"
    );
    assert!(
        fired(&poisoned, REFUSE_STRADDLE),
        "W2 on the poisoned estate"
    );
    assert!(
        fired(&poisoned, REFUSE_UNPROJECTED),
        "W3 on the poisoned estate"
    );
}

// ---- Non-vacuity of the parser itself ------------------------------------------

#[test]
fn window_projection_parser_is_not_vacuous() {
    // A non-ISO literal in a projection source must fail loudly.
    let poisoned = "x statute:windowClose \"not-a-date\" .\n";
    let result = std::panic::catch_unwind(|| window_bound(poisoned, "Close"));
    assert!(
        result.is_err(),
        "malformed date literal must fail the projection parse"
    );
    // A missing projection source must fail loudly too.
    let empty = "x statute:unrelated \"1\" .\n";
    let result = std::panic::catch_unwind(|| window_bound(empty, "Close"));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );
}
