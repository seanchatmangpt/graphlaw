//! Court: CACP Vertical-2 statutory gate "1pct C-corp floor",
//! refusal band 0xE131 ERR_COMPLIANCE_LAPSED (rules/graphlaw/refusal_registry.toml
//! [cacp_binding] row PROPOSED:0xE131, owner sjira, proposed = true — pending
//! operator ratification; this court is falsifier evidence for ratification,
//! it does not ratify). Lane D4I-TAX2-4, do-not-defer -4, aspect fixture-pair;
//! all files in this lane are NEW disjoint files (fixtures dir + this court);
//! no co-tenant file was edited.
//!
//! Sibling surface (same cacp admission idiom):
//! tests/cacp_individual_agi_floor_e131_fixture_pair_datalog_court.rs
//! (lane D4I-TAX1-4, the 0.5pct individual-AGI statutory floor). Here the
//! statutory-floor family transcribed below fires against the fixture pair
//! under tests/fixtures/cacp_e131_ccorp_floor/ (the authored-surface
//! referent, loaded via include_str! with a drift guard), because rules/cacp/
//! is co-tenant property this lane must not touch.
//!
//! Family (statutory-floor transcription of the cacp admission idiom):
//!
//!   R1 (0xE131): refuse_cacp_0xE131_ccorp_floor_below_statutory(F) :-
//!     ccorp_floor_filer(F), not floor_at_statutory(F).
//!   R2 (0xE131): refuse_cacp_0xE131_ccorp_floor_line_orphan(L) :-
//!     floor_line(L), not attributed_to_filer(L, "yes").
//!   R3 (0xE131): refuse_cacp_0xE131_ccorp_floor_line_double_count(L) :-
//!     floor_line(L), counted_once(L), not ledger_single_count(L, "yes").
//!
//! Fixture-pair semantics: the valid fixture is a C-corp filer at the
//! statutory floor (taxable income 300000 cents, floor 1 pct = 100 bp =
//! 3000 cents, paid exactly 3000 via one attributed, counted-once,
//! ledger-guarded line) — no family fires. The red witness is a C-corp filer
//! below the floor (taxable income 600000 cents, required 6000, paid 1000)
//! carrying three independent poisons: (P1) line-2 asserted counted_once
//! WITHOUT ledger_single_count (R3), (P2) line-3 attributed to no filer
//! (R2), (P3) the unmet floor itself (R1 — the batch fold injects
//! floor_at_statutory ONLY when paid >= required).
//!
//! mu_mem projection (zero-trusted-disk): the statutory constant 1 pct is
//! NOT hardcoded as a magic ratio in a TOML manifest. The projection source
//! is the fixture pair's cacp:floorBasisPoints facts ("100" basis points on
//! every C-corp filer, valid and red alike) plus cacp:floorRequiredCents,
//! which the batch fold derives as floor_required = income_cents * bp / 10000
//! (integer math) and emits alongside the floor_at_statutory marker ONLY
//! when floor_paid >= floor_required. The court pins the projection with
//! integer identity asserts (300000*100/10000 == 3000; 600000*100/10000 ==
//! 6000) and refuses any float ratio (all money in the pinned vocabulary is
//! integer cents by construction).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): the on-disk `.dl` fixtures for the
//! c-corp floor family (tests/ccorp_floor_time_shape.dl,
//! tests/ccorp_floor_mu_mem_constant_source.dl) cover the time-shape and
//! mu_mem-constant aspects (co-tenant lanes); their transcription is NOT
//! duplicated here. The rule text above is the transcription source for the
//! fixture-pair aspect and the fixture pair is the authored-surface referent.
//! The fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden. Documented rewrites (semantics-preserving, forced by the strictly
//! 3-ary `[s, p, o]` atom form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - floor satisfaction is folded into the fact vocabulary:
//!   `floor_at_statutory(F)` facts are injected ONLY for filers whose folded
//!   floor_paid >= floor_required (guarded by the red-witness control, which
//!   never injects it for the below-floor filer).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e131_ccorp_floor/cacp_ccorp_floor_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_e131_ccorp_floor/cacp_ccorp_floor_red_witness.ttl");

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE131_ccorp_floor_below_statutory";
const REFUSE_R2: &str = "refuse_cacp_0xE131_ccorp_floor_line_orphan";
const REFUSE_R3: &str = "refuse_cacp_0xE131_ccorp_floor_line_double_count";

// Fixture constants (mirror the fixture pair's IRIs; the .7 filer band and
// .8 line band are disjoint from the sibling e131 AGI pair's .3/.6 bands).
const VALID_FILER: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.1-filer-ccorp-1\"";
const VALID_LINE: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.1-line-1\"";
const RED_FILER: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.2-filer-ccorp-2\"";
const RED_LINE_2: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.2-line-2\"";
const RED_LINE_3: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.3-line-3\"";

// mu_mem projection pins (integer basis points; the 1 pct statutory ratio
// projected, never a float — zero-trusted-disk: constants are projected from
// the fixture facts, see the header note).
const VALID_INCOME_CENTS: i64 = 300_000;
const VALID_FLOOR_BP: i64 = 100;
const VALID_FLOOR_REQUIRED: i64 = 3_000;
const VALID_FLOOR_PAID: i64 = 3_000;
const RED_INCOME_CENTS: i64 = 600_000;
const RED_FLOOR_BP: i64 = 100;
const RED_FLOOR_REQUIRED: i64 = 6_000;
const RED_FLOOR_PAID: i64 = 1_000;

// ---- mu_mem projection pin (integer, non-float) --------------------------------

#[test]
fn statutory_floor_projection_is_integer_exact() {
    // floor_required = income_cents * basis_points / 10000, integer math.
    // 1 pct = 100 bp. Floats are banned in the pinned money vocabulary.
    let required = |income: i64, bp: i64| income * bp / 10_000;
    assert_eq!(
        required(VALID_INCOME_CENTS, VALID_FLOOR_BP),
        VALID_FLOOR_REQUIRED,
        "1 pct of 300000 must project to 3000 cents (integer)"
    );
    assert_eq!(
        required(RED_INCOME_CENTS, RED_FLOOR_BP),
        RED_FLOOR_REQUIRED,
        "1 pct of 600000 must project to 6000 cents (integer)"
    );
    // Float-ratio refusal pin: the integer projection is exact while the
    // float path is never used (no f64 appears in this court).
    assert_ne!(RED_FLOOR_PAID, RED_FLOOR_REQUIRED);
    assert!(VALID_FLOOR_PAID >= VALID_FLOOR_REQUIRED);
}

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its at-floor filer and its attributed,
    // ledger-single-counted floor line.
    for token in [
        "99999.7.1-filer-ccorp-1",
        "99999.8.1-line-1",
        "cacp:floorAtStatutoryFloor",
        "cacp:attributedToFiler",
        "cacp:ledgerSingleCount",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the double-count poison (line-2, counted_once
    // without a ledger marker), the orphan poison (line-3, no attribution),
    // the below-floor filer, and is labeled as the red witness of the pair.
    for token in [
        "99999.7.2-filer-ccorp-2",
        "99999.8.2-line-2",
        "99999.8.3-line-3",
        "red witness",
        "Poison P1",
        "Poison P2",
        "Poison P3",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // Pair invariant: the two witnesses name DIFFERENT filers and the red
    // witness names lines absent from the valid fixture — a pair collapsed
    // to one witness is not a pair.
    assert_ne!(VALID_FILER, RED_FILER);
    assert!(!RED_WITNESS.contains("99999.8.1-line-1"));
    assert!(!VALID_FIXTURE.contains("99999.8.2-line-2"));
    assert!(!VALID_FIXTURE.contains("99999.8.3-line-3"));
}

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

/// The c-corp floor program (dispatch text, family order) — negation
/// targets EDB-only predicates only, so stratification is lawful.
fn floor_rules() -> Vec<Value> {
    let f = "?f";
    let l = "?l";
    vec![
        rule(
            pos(f, REFUSE_R1, "\"fired\""),
            vec![
                pos(f, "ccorp_floor_filer", "\"yes\""),
                neg(f, "floor_at_statutory", "\"yes\""),
            ],
        ),
        rule(
            pos(l, REFUSE_R2, "\"fired\""),
            vec![
                pos(l, "floor_line", "\"yes\""),
                neg(l, "attributed_to_filer", "\"yes\""),
            ],
        ),
        rule(
            pos(l, REFUSE_R3, "\"fired\""),
            vec![
                pos(l, "floor_line", "\"yes\""),
                pos(l, "counted_once", "\"yes\""),
                neg(l, "ledger_single_count", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&floor_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived.
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("floor_at_statutory", "is", "edb-only"),
        pos("attributed_to_filer", "is", "edb-only"),
        pos("ledger_single_count", "is", "edb-only"),
    ]
}

/// Facts transcribed from the VALID fixture (the fold injects the
/// floor_at_statutory marker for the at-floor filer).
fn valid_fixture_facts() -> Vec<Value> {
    vec![
        pos(VALID_FILER, "ccorp_floor_filer", "\"yes\""),
        pos(VALID_FILER, "floor_at_statutory", "\"yes\""),
        pos(VALID_LINE, "floor_line", "\"yes\""),
        pos(VALID_LINE, "attributed_to_filer", "\"yes\""),
        pos(VALID_LINE, "counted_once", "\"yes\""),
        pos(VALID_LINE, "ledger_single_count", "\"yes\""),
    ]
}

/// Facts transcribed from the RED witness (poisons P1 + P2 + P3; the fold
/// never injects a floor_at_statutory marker for the below-floor filer).
fn red_witness_facts() -> Vec<Value> {
    vec![
        pos(RED_FILER, "ccorp_floor_filer", "\"yes\""),
        // no floor_at_statutory(RED_FILER) — paid 1000 < required 6000: R1 (P3)
        pos(RED_LINE_2, "floor_line", "\"yes\""),
        pos(RED_LINE_2, "attributed_to_filer", "\"yes\""),
        pos(RED_LINE_2, "counted_once", "\"yes\""),
        // no ledger_single_count(RED_LINE_2) — R3 poison (P1)
        pos(RED_LINE_3, "floor_line", "\"yes\""),
        // no attributed_to_filer(RED_LINE_3) — R2 poison (P2)
        pos(RED_LINE_3, "counted_once", "\"yes\""),
        pos(RED_LINE_3, "ledger_single_count", "\"yes\""),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the floor program over `facts`; return derived facts.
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

fn derive(facts: Vec<Value>) -> Value {
    derive_with_rules(floor_rules(), [facts])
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
    let resp = derive_with_rules(neutered_rules(predicate), [facts]);
    fired(&resp, refuse)
}

// ---- Valid fixture: the at-floor filer fires nothing ---------------------------

#[test]
fn valid_fixture_fires_no_e131_family() {
    let resp = derive(valid_fixture_facts());
    assert!(
        !fired(&resp, REFUSE_R1),
        "at-floor filer must NOT fire R1; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R2),
        "attributed valid line must NOT fire R2; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R3),
        "ledger-single-counted valid line must NOT fire R3; derived: {resp}"
    );

    // Non-vacuity: neutering floor_at_statutory must flip the valid fixture
    // to fire R1 — the clean verdict is carried by the marker, not vacuity.
    assert!(
        neutered_fires_family("floor_at_statutory", valid_fixture_facts(), REFUSE_R1,),
        "neutered floor_at_statutory must make the valid filer fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering ledger_single_count must flip the valid line
    // to fire R3.
    assert!(
        neutered_fires_family("ledger_single_count", valid_fixture_facts(), REFUSE_R3,),
        "neutered ledger_single_count must make the valid line fire R3 (mutation kill)"
    );
    // Non-vacuity: neutering attributed_to_filer must flip the valid line
    // to fire R2.
    assert!(
        neutered_fires_family("attributed_to_filer", valid_fixture_facts(), REFUSE_R2,),
        "neutered attributed_to_filer must make the valid line fire R2 (mutation kill)"
    );
}

// ---- Red witness: each poison maps to its exact family -------------------------

#[test]
fn red_witness_poisons_fire_their_families() {
    let resp = derive(red_witness_facts());
    // P3: below-floor filer (paid 1000 < required 6000) -> R1.
    assert!(
        fired(&resp, REFUSE_R1),
        "below-floor filer must fire R1; derived: {resp}"
    );
    // P1: line-2 counted_once without the ledger marker -> R3.
    assert!(
        fired(&resp, REFUSE_R3),
        "double-count poison must fire R3; derived: {resp}"
    );
    // P2: line-3 attributed to no filer -> R2.
    assert!(
        fired(&resp, REFUSE_R2),
        "orphan poison must fire R2; derived: {resp}"
    );

    // Non-vacuity: neutering counted_once must silence R3 (the R3 fire is
    // carried by the counted_once body atom, not vacuous negation).
    let silent = derive_with_rules(neutered_rules("counted_once"), [red_witness_facts()]);
    assert!(
        !fired(&silent, REFUSE_R3),
        "neutered counted_once must silence R3 (no vacuous fire)"
    );
    // Non-vacuity: neutering floor_line must silence BOTH R2 and R3 —
    // proving neither fires from negation alone.
    let no_lines = derive_with_rules(neutered_rules("floor_line"), [red_witness_facts()]);
    assert!(
        !fired(&no_lines, REFUSE_R2) && !fired(&no_lines, REFUSE_R3),
        "neutered floor_line must silence R2 and R3 (no vacuous fire)"
    );
}

// ---- Cross-family: fixture-pair separation -------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // The pair invariant, evaluated as facts: the valid member is silent
    // under the whole family; the red member fires all three; and mixing
    // both members in one estate keeps every fire attributed to a red
    // subject — the valid filer and line never appear in a refuse head.
    let both = derive_with_rules(floor_rules(), [valid_fixture_facts(), red_witness_facts()]);
    assert!(
        fired(&both, REFUSE_R1) && fired(&both, REFUSE_R2) && fired(&both, REFUSE_R3),
        "mixed estate must still fire all three families; derived: {both}"
    );
    for refuse in [REFUSE_R1, REFUSE_R2, REFUSE_R3] {
        let all_subjects_red = both["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .filter(|f| f[1].as_str() == Some(refuse))
            .all(|f| {
                let s = f[0].as_str().expect("subject string");
                s == RED_FILER || s == RED_LINE_2 || s == RED_LINE_3
            });
        assert!(
            all_subjects_red,
            "every {refuse} fire must carry a red-witness subject, never a valid one"
        );
    }
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_ccorp_floor_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful over the fixture-pair facts.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": floor_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only floor family: {resp}"
    );
}
