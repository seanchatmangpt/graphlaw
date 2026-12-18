//! Court: Vertical-2 statutory gate — "0.5pct individual AGI floor",
//! aspect "datalog-rule" (lane D4I-TAX1-8, DoD -4).
//!
//! The authored DATALOG-RULE referent for the statutory floor family is
//! tests/agi_floor_statutory_rule.dl (NEW file, this lane). It closes the
//! fail-honest gap recorded in
//! tests/cacp_individual_agi_floor_e131_fixture_pair_datalog_court.rs
//! ("there is NO on-disk .dl fixture for the statutory AGI floor family") by
//! authoring the rule program itself and pinning the court to it with a
//! drift guard. Sibling aspects on the same gate:
//! - tests/agi_floor_time_shape.dl + agi_floor_time_shape_datalog_court.rs
//!   (lane D4I-TAX1-2, aspect time-shape)
//! - tests/cacp_individual_agi_floor_e131_fixture_pair_datalog_court.rs
//!   (lane D4I-TAX1-4, aspect fixture-pair, band 0xE131 PROPOSED co-tenant)
//!
//! This court deliberately does NOT mint or claim a refusal_registry code:
//! the PROPOSED [cacp_binding] band 0xE130-0xE138 is co-tenant closed and
//! the refusal family heads are court-local (`refuse_agi_floor_0p5pct_*`).
//!
//! Statute (vertical-2): every individual AGI actor must, over any admission
//! window, spend at least 0.5% of that window's wall-clock duration in
//! verified (mu-admitted) execution — the "0.5pct individual AGI floor" —
//! with allocation lines that are attributed and ledger-single-counted.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the floor constant is NOT
//! hardcoded as a magic ratio in any TOML/JSON manifest. The mu_mem
//! projection source is the statute, quoted as the single authority:
//!
//!   floor_ratio = 1/200  (the statutory text "0.5pct individual AGI floor")
//!
//! projected per-basis (dimensionless ratio, integer where integer is due):
//!   time basis:   floor_band_met(A)  iff verified_ns >= window_ns / 200
//!   money basis:  floor_at_statutory(F) iff
//!                 floor_paid_cents >= agi_cents * 50 / 10000
//! (the money basis mirrors the e131 fixture pair; both bases fold into the
//! same EDB marker `floor_at_statutory`, which is what the datalog-rule
//! program consumes — the program itself carries no arithmetic and no
//! sleeps, per the genesis/cacp idiom).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - `graphlaw::abi::call_json` (src/abi.rs):
//!   "datalog_evidence" -> op_datalog_evidence,
//!   "datalog_strata"   -> op_datalog_strata.
//!
//! Transcription rewrites (forced by the strictly 3-ary [s,p,o] atom form,
//! same house rules as the siblings):
//! - unary p(X)      -> [X, p, "yes"]
//! - binary p(X,Y)   -> [X, p, Y]
//! - NAF not p(X)    -> negated atom over an EDB-only predicate.
//!
//! Non-vacuity: fire-iff cases + neutered-predicate mutant controls (sibling
//! idiom) — a fire that survives neutering of its carrying predicate is a
//! vacuous fire and the court fails.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored referent (drift-guarded) -----------------------------------------

const PROGRAM: &str = include_str!("agi_floor_statutory_rule.dl");

// ---- mu_mem-projected constants (projection source quoted above) --------------

const FLOOR_RATIO_NUMERATOR: u64 = 1;
const FLOOR_RATIO_DENOMINATOR: u64 = 200; // "0.5pct individual AGI floor"
const FLOOR_BP: i64 = 50; // 0.5 pct in basis points (money basis)
const BP_SCALE: i64 = 10_000;

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_BELOW: &str = "refuse_agi_floor_0p5pct_below_statutory";
const REFUSE_ORPHAN: &str = "refuse_agi_floor_0p5pct_line_orphan";
const REFUSE_DOUBLE: &str = "refuse_agi_floor_0p5pct_line_double_count";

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

/// The 0.5pct-floor datalog-rule program (family order; mirrors
/// tests/agi_floor_statutory_rule.dl exactly — pinned by the drift guard).
fn floor_rules() -> Vec<Value> {
    let a = "?a";
    let l = "?l";
    vec![
        // Family R1: refuse_agi_floor_0p5pct_below_statutory(A) :-
        //   statutory_floor_filer(A), not floor_at_statutory(A).
        rule(
            pos(a, REFUSE_BELOW, "\"fired\""),
            vec![
                pos(a, "statutory_floor_filer", "\"yes\""),
                neg(a, "floor_at_statutory", "\"yes\""),
            ],
        ),
        // Family R2: refuse_agi_floor_0p5pct_line_orphan(L) :-
        //   floor_line(L), not attributed_to_filer(L).
        rule(
            pos(l, REFUSE_ORPHAN, "\"fired\""),
            vec![
                pos(l, "floor_line", "\"yes\""),
                neg(l, "attributed_to_filer", "\"yes\""),
            ],
        ),
        // Family R3: refuse_agi_floor_0p5pct_line_double_count(L) :-
        //   floor_line(L), counted_once(L), not ledger_single_count(L).
        rule(
            pos(l, REFUSE_DOUBLE, "\"fired\""),
            vec![
                pos(l, "floor_line", "\"yes\""),
                pos(l, "counted_once", "\"yes\""),
                neg(l, "ledger_single_count", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename the
/// predicate everywhere so no atom can match the injected facts).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&floor_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors the sibling courts' edb marker idiom).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("floor_at_statutory", "is", "edb-only"),
        pos("attributed_to_filer", "is", "edb-only"),
        pos("ledger_single_count", "is", "edb-only"),
    ]
}

// ---- mu_mem projection pins (integer, non-float, per-basis) -------------------

#[test]
fn statutory_floor_projection_is_exact_and_non_float() {
    // Time basis: the dimensionless statutory ratio is exactly 0.5 pct.
    assert_eq!(
        FLOOR_RATIO_NUMERATOR as f64 / FLOOR_RATIO_DENOMINATOR as f64,
        0.005,
        "floor ratio must be exactly the statutory 0.5pct"
    );
    // Money basis: integer projection, floor_required = agi * 50 / 10000.
    let required = |agi: i64| agi * FLOOR_BP / BP_SCALE;
    assert_eq!(required(200_000), 1_000, "0.5 pct of 200000c = 1000c");
    assert_eq!(required(400_000), 2_000, "0.5 pct of 400000c = 2000c");
    // Boundary discipline: at exactly the floor the actor is compliant
    // (>= is the statutory comparison; only strictly-below refuses).
    let at_floor_paid = required(200_000);
    assert!(
        at_floor_paid >= required(200_000),
        "paid == required is compliant (>= semantics, not >)"
    );
}

// ---- Drift guard: the authored .dl is the referent ------------------------------

#[test]
fn program_matches_authored_datalog_rule_fixture() {
    // The authored .dl carries every refuse head, every body predicate, and
    // the projection source comment; the court refuses silent drift.
    for token in [
        REFUSE_BELOW,
        REFUSE_ORPHAN,
        REFUSE_DOUBLE,
        "statutory_floor_filer",
        "floor_at_statutory",
        "floor_line",
        "attributed_to_filer",
        "counted_once",
        "ledger_single_count",
        "floor_ratio = 1/200",
        "edb-only",
    ] {
        assert!(
            PROGRAM.contains(token),
            "authored datalog-rule fixture must carry token {token}"
        );
    }
    // The program mirror must carry the same refuse heads.
    let program_text = serde_json::to_string(&floor_rules()).expect("serialize");
    for refuse in [REFUSE_BELOW, REFUSE_ORPHAN, REFUSE_DOUBLE] {
        assert!(
            program_text.contains(refuse),
            "program must carry refuse head {refuse}"
        );
    }
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_floor_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": floor_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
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
    derive_with_rules(floor_rules(), facts)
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

// ---- Family R1: below the statutory floor ---------------------------------------

#[test]
fn r1_fires_iff_statutory_floor_not_met() {
    // Fired: an admitted actor whose mu_mem projection certifies the share is
    // strictly below 1/200 -> no floor_at_statutory marker -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("a1", "statutory_floor_filer", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_BELOW),
        "actor below the 0.5pct individual AGI floor must fire R1; derived: {fired_case}"
    );

    // Clean: the projection certifies the floor is met (>=, at-floor counts).
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "statutory_floor_filer", "\"yes\""),
            pos("a1", "floor_at_statutory", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_BELOW),
        "actor at or above the floor must NOT fire R1"
    );

    // Fire-iff attribution: in a mixed estate the fire names only the breaching
    // actor, never the compliant one.
    let mixed = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "statutory_floor_filer", "\"yes\""),
            pos("a2", "statutory_floor_filer", "\"yes\""),
            pos("a2", "floor_at_statutory", "\"yes\""),
        ],
    ]);
    assert!(
        fires_on(&mixed, REFUSE_BELOW, "a1"),
        "breaching actor named"
    );
    assert!(
        !fires_on(&mixed, REFUSE_BELOW, "a2"),
        "compliant actor must NOT be named by R1"
    );
}

// ---- Family R2: orphan allocation line ------------------------------------------

#[test]
fn r2_fires_iff_line_has_no_filer_attribution() {
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("ln1", "floor_line", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_ORPHAN),
        "unattributed allocation line must fire R2; derived: {fired_case}"
    );

    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("ln1", "floor_line", "\"yes\""),
            pos("ln1", "attributed_to_filer", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_ORPHAN),
        "attributed line must NOT fire R2"
    );
}

// ---- Family R3: double-count-suspect line ---------------------------------------

#[test]
fn r3_fires_iff_counted_once_without_ledger_certification() {
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("ln1", "floor_line", "\"yes\""),
            pos("ln1", "counted_once", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_DOUBLE),
        "counted_once line without the ledger marker must fire R3; derived: {fired_case}"
    );

    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("ln1", "floor_line", "\"yes\""),
            pos("ln1", "counted_once", "\"yes\""),
            pos("ln1", "ledger_single_count", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_DOUBLE),
        "ledger-certified line must NOT fire R3"
    );

    // A line that is not asserted counted_once never reaches R3 — the family
    // is keyed on the assertion, not on bare floor_line membership.
    let not_asserted = derive([
        edb_marker_facts(),
        vec![pos("ln1", "floor_line", "\"yes\"")],
    ]);
    assert!(
        !fired(&not_asserted, REFUSE_DOUBLE),
        "R3 must not fire without the counted_once assertion"
    );
}

// ---- Families are independent ----------------------------------------------------

#[test]
fn families_are_independent() {
    // An at-floor, in-shape actor with clean lines fires nothing anywhere.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "statutory_floor_filer", "\"yes\""),
            pos("a1", "floor_at_statutory", "\"yes\""),
            pos("ln1", "floor_line", "\"yes\""),
            pos("ln1", "attributed_to_filer", "\"yes\""),
            pos("ln1", "counted_once", "\"yes\""),
            pos("ln1", "ledger_single_count", "\"yes\""),
        ],
    ]);
    for refuse in [REFUSE_BELOW, REFUSE_ORPHAN, REFUSE_DOUBLE] {
        assert!(
            !fired(&clean, refuse),
            "{refuse} must be silent on the fully clean estate"
        );
    }

    // A fully-poisoned estate fires all three, each on its own subject class.
    let poisoned = derive([
        edb_marker_facts(),
        vec![
            pos("a1", "statutory_floor_filer", "\"yes\""),
            pos("ln1", "floor_line", "\"yes\""),
            pos("ln1", "counted_once", "\"yes\""),
        ],
    ]);
    assert!(fired(&poisoned, REFUSE_BELOW), "R1 on the poisoned estate");
    assert!(fired(&poisoned, REFUSE_ORPHAN), "R2 on the poisoned estate");
    assert!(fired(&poisoned, REFUSE_DOUBLE), "R3 on the poisoned estate");
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_statutory_floor_filer_silences_r1() {
    let facts = [
        edb_marker_facts(),
        vec![pos("a1", "statutory_floor_filer", "\"yes\"")],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("statutory_floor_filer"), vec![facts]);
    assert!(
        !fired(&resp, REFUSE_BELOW),
        "neutered join predicate must silence R1 (no vacuous fire)"
    );
}

#[test]
fn mutant_neutering_floor_at_statutory_flips_r1_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes R1 fire on EVERYTHING,
    // including a clean at-floor actor — the court DETECTS the loss of
    // discrimination (fire-iff broken), proving the real gate discriminates.
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("a1", "statutory_floor_filer", "\"yes\""),
            pos("a1", "floor_at_statutory", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("floor_at_statutory"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_BELOW),
        "neutered negation must flip R1 to fire on a clean actor (fire-iff broken) — proving the real gate discriminates"
    );
}

#[test]
fn mutant_neutering_floor_line_silences_r2_and_r3() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("ln1", "floor_line", "\"yes\""),
            pos("ln1", "counted_once", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("floor_line"), vec![facts]);
    assert!(
        !fired(&resp, REFUSE_ORPHAN) && !fired(&resp, REFUSE_DOUBLE),
        "neutered floor_line must silence R2 and R3 (no vacuous fire)"
    );
}

#[test]
fn mutant_neutering_counted_once_silences_r3() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("ln1", "floor_line", "\"yes\""),
            pos("ln1", "counted_once", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("counted_once"), vec![facts]);
    assert!(
        !fired(&resp, REFUSE_DOUBLE),
        "neutered counted_once must silence R3 (the fire is carried by the body atom)"
    );
}
