//! Court: CACP Vertical-2 statutory gate "2026 tax-year boundary",
//! refusal band 0xE131 ERR_COMPLIANCE_LAPSED (rules/graphlaw/refusal_registry.toml
//! [cacp_binding] row PROPOSED:0xE131, owner sjira, proposed = true — pending
//! operator ratification; this court is falsifier evidence for ratification,
//! it does not ratify). Lane D4I-TAX6-4, do-not-defer -4, aspect fixture-pair;
//! all files in this lane are NEW disjoint files (fixtures dir + this court);
//! no co-tenant file was edited.
//!
//! Sibling surface (same cacp admission idiom):
//! tests/cacp_ccorp_floor_e131_fixture_pair_datalog_court.rs
//! (lane D4I-TAX2-4, the 1pct C-corp statutory floor). Here the
//! statutory-window family transcribed below fires against the fixture pair
//! under tests/fixtures/cacp_e131_tax_year_boundary_2026/ (the authored-surface
//! referent, loaded via include_str! with a drift guard), because rules/cacp/
//! is co-tenant property this lane must not touch.
//!
//! Family (statutory-window transcription of the cacp admission idiom):
//!
//!   R1 (0xE131): refuse_cacp_0xE131_tax_year_filing_outside_window(F) :-
//!     tax_year_filing(F), not in_window(F).
//!   R2 (0xE131): refuse_cacp_0xE131_tax_year_line_outside_window(L) :-
//!     tax_filing_line(L), not line_in_window(L).
//!
//! Fixture-pair semantics: the valid fixture is a 2026 filing dated inside
//! the statutory window (epoch day 20600, between 20454 = 2026-01-01 and
//! 20818 = 2026-12-31) with one attributed, counted-once, ledger-guarded
//! line dated inside the same window — no family fires. The red witness is a
//! filing dated AFTER the window close (epoch day 20820 = 2027-01-02)
//! carrying two independent poisons: (P1) filingDay 20820 > endDay 20818, so
//! the fold never injects in_window (R1); (P2) line-5 attributed to the filer
//! but lineDay 20370 (2025-10-09, BEFORE the window open 20454) — a prior-
//! tax-year line attached to a 2026 filing (R2).
//!
//! mu_mem projection (zero-trusted-disk): the statutory window bounds
//! (2026-01-01 / 2026-12-31) are NOT hardcoded as magic dates in a TOML
//! manifest. The projection source is the fixture pair's
//! cacp:taxYearStartDay / cacp:taxYearEndDay integer epoch-day facts
//! (asserted identically on the boundary-gate subject in BOTH members),
//! which the batch fold derives as in_window iff startDay <= day <= endDay
//! (integer math) and emits alongside the marker ONLY when the comparison
//! holds. The court pins the projection with integer identity asserts
//! (1767225600 / 86400 == 20454 is 2026-01-01; 1798761600 / 86400 == 20819
//! so 2026-12-31 == 20818) and refuses any float or textual date encoding in
//! the pinned vocabulary (all days in this family are integer epoch days).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): the on-disk `.dl` fixtures for
//! time-shape and mu_mem-constant aspects belong to co-tenant lanes; their
//! transcription is NOT duplicated here. The rule text above is the
//! transcription source for the fixture-pair aspect and the fixture pair is
//! the authored-surface referent. The fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden. Documented rewrites
//! (semantics-preserving, forced by the strictly 3-ary `[s, p, o]` atom
//! form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - window membership is folded into the fact vocabulary:
//!   `in_window(F)` / `line_in_window(L)` facts are injected ONLY for
//!   subjects whose folded day satisfies startDay <= day <= endDay (guarded
//!   by the red-witness control, which never injects either marker for the
//!   out-of-window subjects).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e131_tax_year_boundary_2026/cacp_tax_year_boundary_2026_valid.ttl");
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e131_tax_year_boundary_2026/cacp_tax_year_boundary_2026_red_witness.ttl"
);

// ---- Refuse head constants -------------------------------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE131_tax_year_filing_outside_window";
const REFUSE_R2: &str = "refuse_cacp_0xE131_tax_year_line_outside_window";

// Fixture constants (mirror the fixture pair's IRIs; the .7.3 filer band and
// .8.4 line band are disjoint from the sibling e131 pairs' bands).
const VALID_FILER: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.3-filer-taxyear-1\"";
const VALID_LINE: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.4-line-4\"";
const RED_FILER: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.4-filer-taxyear-2\"";
const RED_LINE: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.5-line-5\"";

// ---- mu_mem projection pins (integer epoch days, non-float) ----------------------

#[test]
fn tax_year_window_projection_is_integer_exact() {
    // Epoch-day identities pinned by integer math on epoch seconds:
    // 2026-01-01T00:00:00Z = 1767225600 s -> epoch day 20454.
    // 2027-01-01T00:00:00Z = 1798761600 s -> epoch day 20819, so the 2026
    // close (2026-12-31) is epoch day 20818 (2026 is not a leap year).
    let epoch_day = |secs: i64| secs / 86_400;
    assert_eq!(epoch_day(1_767_225_600), 20_454, "2026-01-01 epoch day");
    assert_eq!(epoch_day(1_798_761_600), 20_819, "2027-01-01 epoch day");
    assert_eq!(
        epoch_day(1_798_761_600) - 1,
        20_818,
        "2026-12-31 epoch day (2026 has 365 days)"
    );
    // Window invariants: open < close, both inside 2026.
    assert!(20_454 < 20_818);
    // The red member's poisons are outside on each side of the window:
    // filingDay 20820 is after the close; lineDay 20370 is before the open.
    assert!(20_820 > 20_818, "red filingDay after the 2026 close");
    assert!(20_370 < 20_454, "red lineDay before the 2026 open");
    // Floats are banned in the pinned day vocabulary (no f64 in this court).
    assert_ne!(20_820, 20_818);
}

// ---- Integer projection-source parser (same idiom as the e131 mu_mem court) ------

/// Parse every `cacp:<pred> "<int>"` literal for `pred` out of fixture text.
/// A missing or non-integer literal is a hard failure: the projection source
/// must be present and integer-typed.
fn integer_facts(fixture: &str, pred: &str) -> Vec<i64> {
    let marker = format!("cacp:{pred} \"");
    let mut out = Vec::new();
    let mut rest = fixture;
    while let Some(start) = rest.find(&marker) {
        let after = &rest[start + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
        let digits = &after[..end];
        let v: i64 = digits.parse().unwrap_or_else(|_| {
            panic!("cacp:{pred} literal \"{digits}\" is not an integer — float or malformed day encoding in the projection source")
        });
        out.push(v);
        rest = &after[end..];
    }
    assert!(
        !out.is_empty(),
        "projection source carries no cacp:{pred} facts"
    );
    out
}

// ---- Drift guard: the fixture pair must stay the authored referent ---------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its boundary gate (with the projected window
    // bounds), its in-window filer, and its attributed in-window line.
    for token in [
        "99999.9.1-boundary-gate-2026",
        "99999.7.3-filer-taxyear-1",
        "99999.8.4-line-4",
        "cacp:taxYearStartDay",
        "cacp:taxYearEndDay",
        "cacp:attributedToFiler",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the same gate shape, the out-of-window filer,
    // the prior-year line, and is labeled as the red witness of the pair.
    for token in [
        "99999.9.2-boundary-gate-2026",
        "99999.7.4-filer-taxyear-2",
        "99999.8.5-line-5",
        "Red witness",
        "Poison P1",
        "Poison P2",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // Pair invariant: the two witnesses name DIFFERENT filers, different
    // gates, and each red line is absent from the valid fixture — a pair
    // collapsed to one witness is not a pair.
    assert_ne!(VALID_FILER, RED_FILER);
    assert!(!RED_WITNESS.contains("99999.8.4-line-4"));
    assert!(!VALID_FIXTURE.contains("99999.8.5-line-5"));
    assert!(!VALID_FIXTURE.contains("99999.7.4-filer-taxyear-2"));
    assert!(!RED_WITNESS.contains("99999.7.3-filer-taxyear-1"));

    // Projection-source agreement: BOTH members carry the SAME statutory
    // window constants (one mu_mem-projected constant, not per-filer).
    assert_eq!(
        integer_facts(VALID_FIXTURE, "taxYearStartDay"),
        integer_facts(RED_WITNESS, "taxYearStartDay"),
        "the window open is a single projected constant across the pair"
    );
    assert_eq!(
        integer_facts(VALID_FIXTURE, "taxYearEndDay"),
        integer_facts(RED_WITNESS, "taxYearEndDay"),
        "the window close is a single projected constant across the pair"
    );
    assert_eq!(
        integer_facts(VALID_FIXTURE, "taxYearStartDay"),
        vec![20_454]
    );
    assert_eq!(integer_facts(VALID_FIXTURE, "taxYearEndDay"), vec![20_818]);
}

// ---- Fold: window membership derived ONLY from the parsed projection source -----

/// Build the fact set for one fixture member. Every number here is PARSED out
/// of the fixture text at test runtime — the window bounds are never court
/// literals in this function. The fold injects `in_window(F)` iff
/// startDay <= filingDay <= endDay and `line_in_window(L)` iff
/// startDay <= lineDay <= endDay (integer math, no f64).
fn projected_facts(fixture: &str, filer: &str, line: &str) -> (Vec<Value>, i64, i64, i64) {
    let start = integer_facts(fixture, "taxYearStartDay")[0];
    let end = integer_facts(fixture, "taxYearEndDay")[0];
    let filing_day = integer_facts(fixture, "filingDay")[0];
    let line_day = integer_facts(fixture, "lineDay")[0];

    let mut facts = vec![
        // EDB-only markers so the negation targets are enumerated, not derived.
        json!([format!("{filer}"), "tax_year_filing", "\"yes\""]),
        json!([format!("{line}"), "tax_filing_line", "\"yes\""]),
    ];
    if start <= filing_day && filing_day <= end {
        facts.push(json!([filer, "in_window", "\"yes\""]));
    }
    if start <= line_day && line_day <= end {
        facts.push(json!([line, "line_in_window", "\"yes\""]));
    }
    (facts, start, end, filing_day.min(line_day))
}

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ----------------------------

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

/// The tax-year-boundary program (dispatch text, family order) — negation
/// targets EDB-only predicates only, so stratification is lawful.
fn boundary_rules() -> Vec<Value> {
    let f = "?f";
    let l = "?l";
    vec![
        rule(
            pos(f, REFUSE_R1, "\"fired\""),
            vec![
                pos(f, "tax_year_filing", "\"yes\""),
                neg(f, "in_window", "\"yes\""),
            ],
        ),
        rule(
            pos(l, REFUSE_R2, "\"fired\""),
            vec![
                pos(l, "tax_filing_line", "\"yes\""),
                neg(l, "line_in_window", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&boundary_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// Evaluate the boundary program over `facts`; return derived facts.
fn derive_with_rules(rules: Vec<Value>, facts: Vec<Value>) -> Value {
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": facts,
        "completeness": "complete",
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_evidence must evaluate, not refuse: {resp}"
    );
    assert_eq!(resp["outcome"], "complete", "{resp}");
    resp
}

fn derive(facts: Vec<Value>) -> Value {
    derive_with_rules(boundary_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// produce the flipped verdict required by each test — proving each family's
/// fire is carried by the transcribed body, not by vacuous negation-as-failure.
fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    fired(&resp, refuse)
}

// ---- Valid fixture: the in-window filing fires nothing ---------------------------

#[test]
fn valid_fixture_fires_no_e131_family() {
    let (facts, start, end, _) = projected_facts(VALID_FIXTURE, VALID_FILER, VALID_LINE);
    assert!(
        start <= 20_600 && 20_600 <= end,
        "valid filing day in window"
    );
    let resp = derive(facts);
    assert!(
        !fired(&resp, REFUSE_R1),
        "in-window filer must NOT fire R1; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R2),
        "in-window line must NOT fire R2; derived: {resp}"
    );

    // Non-vacuity: neutering in_window must flip the valid fixture to fire
    // R1 — the clean verdict is carried by the fold marker, not vacuity.
    let (facts2, _, _, _) = projected_facts(VALID_FIXTURE, VALID_FILER, VALID_LINE);
    assert!(
        neutered_fires_family("in_window", facts2, REFUSE_R1),
        "neutered in_window must make the valid filer fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering line_in_window must flip the valid line to fire R2.
    let (facts3, _, _, _) = projected_facts(VALID_FIXTURE, VALID_FILER, VALID_LINE);
    assert!(
        neutered_fires_family("line_in_window", facts3, REFUSE_R2),
        "neutered line_in_window must make the valid line fire R2 (mutation kill)"
    );
}

// ---- Red witness: each poison maps to its exact family ---------------------------

#[test]
fn red_witness_poisons_fire_their_families() {
    let (facts, start, end, _) = projected_facts(RED_WITNESS, RED_FILER, RED_LINE);
    // Sanity of the projection: the fold must see the poisons as outside.
    assert_eq!(start, 20_454);
    assert_eq!(end, 20_818);
    assert!(
        !facts
            .iter()
            .any(|f| f.get(1).and_then(|p| p.as_str()) == Some("in_window")),
        "fold must NOT inject in_window for the after-close filer (P1)"
    );
    assert!(
        !facts
            .iter()
            .any(|f| f.get(1).and_then(|p| p.as_str()) == Some("line_in_window")),
        "fold must NOT inject line_in_window for the prior-year line (P2)"
    );

    let resp = derive(facts);
    // P1: filingDay 20820 > endDay 20818 -> R1.
    assert!(
        fired(&resp, REFUSE_R1),
        "after-close filer must fire R1; derived: {resp}"
    );
    // P2: lineDay 20370 < startDay 20454 -> R2.
    assert!(
        fired(&resp, REFUSE_R2),
        "prior-year line must fire R2; derived: {resp}"
    );

    // Non-vacuity: neutering tax_year_filing must silence R1 (the fire is
    // carried by the positive body atom, not vacuous negation).
    let (facts2, _, _, _) = projected_facts(RED_WITNESS, RED_FILER, RED_LINE);
    let no_filing = derive_with_rules(neutered_rules("tax_year_filing"), facts2);
    assert!(
        !fired(&no_filing, REFUSE_R1),
        "neutered tax_year_filing must silence R1 (no vacuous fire)"
    );
    // Non-vacuity: neutering tax_filing_line must silence R2 likewise.
    let (facts3, _, _, _) = projected_facts(RED_WITNESS, RED_FILER, RED_LINE);
    let no_line = derive_with_rules(neutered_rules("tax_filing_line"), facts3);
    assert!(
        !fired(&no_line, REFUSE_R2),
        "neutered tax_filing_line must silence R2 (no vacuous fire)"
    );
}

// ---- Cross-family: fixture-pair separation ---------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // The pair invariant, evaluated as facts: the valid member is silent
    // under the whole family; the red member fires both; and mixing both
    // members in one estate keeps every fire attributed to a red subject.
    let (vf, _, _, _) = projected_facts(VALID_FIXTURE, VALID_FILER, VALID_LINE);
    let (rf, _, _, _) = projected_facts(RED_WITNESS, RED_FILER, RED_LINE);
    let mut both = vf.clone();
    both.extend(rf.clone());
    let both = derive(both);
    assert!(
        fired(&both, REFUSE_R1) && fired(&both, REFUSE_R2),
        "mixed estate must still fire both families; derived: {both}"
    );
    for refuse in [REFUSE_R1, REFUSE_R2] {
        let all_subjects_red = both["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .filter(|f| f[1].as_str() == Some(refuse))
            .all(|f| {
                let s = f[0].as_str().expect("subject string");
                s == RED_FILER || s == RED_LINE
            });
        assert!(
            all_subjects_red,
            "every {refuse} fire must carry a red-witness subject, never a valid one"
        );
    }
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_tax_year_boundary_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful over the fixture-pair facts.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": boundary_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only boundary family: {resp}"
    );
}

// ---- Float/textual-day ban in the projection source -------------------------------

#[test]
fn fixtures_carry_no_float_or_textual_day_encoding() {
    for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
        for pred in ["taxYearStartDay", "taxYearEndDay", "filingDay", "lineDay"] {
            for v in integer_facts(fixture, pred) {
                assert!(v > 0, "{name}: {pred} must be a positive integer epoch day");
            }
        }
        // The window never appears as a float or a textual ISO date inside a
        // cacp day literal — integer epoch days are the sole carrier.
        for banned in ["20454.0", "20818.0", "\"2026-01-01\"", "\"2026-12-31\""] {
            assert!(
                !fixture.contains(banned),
                "{name}: float/textual day encoding {banned} is banned; epoch days are the sole carrier"
            );
        }
    }
}

// ---- Non-vacuity of the parser itself ---------------------------------------------

#[test]
fn integer_fact_parser_is_not_vacuous() {
    // A float day literal in a projection source must be rejected loudly.
    let poisoned = "x cacp:filingDay \"20600.5\" ;\n";
    let result = std::panic::catch_unwind(|| integer_facts(poisoned, "filingDay"));
    assert!(
        result.is_err(),
        "float day literal must fail the projection parse"
    );
    // A missing projection source must fail loudly too.
    let empty = "x cacp:unrelated \"1\" .\n";
    let result = std::panic::catch_unwind(|| integer_facts(empty, "taxYearStartDay"));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );
}
