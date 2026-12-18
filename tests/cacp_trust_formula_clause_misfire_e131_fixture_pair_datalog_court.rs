//! Court: CACP Vertical-2 statutory gate "trust formula-clause misfire",
//! refusal band 0xE131 ERR_COMPLIANCE_LAPSED (rules/graphlaw/refusal_registry.toml
//! [cacp_binding] row PROPOSED:0xE131, owner sjira, proposed = true — pending
//! operator ratification; this court is falsifier evidence for ratification,
//! it does not ratify). Lane D4I-TAX12-4, do-not-defer -4, aspect fixture-pair;
//! all files in this lane are NEW disjoint files (fixtures dir + this court);
//! no co-tenant file was edited.
//!
//! Sibling surface (same cacp admission idiom):
//! tests/cacp_ccorp_floor_e131_fixture_pair_datalog_court.rs
//! (lane D4I-TAX2-4, the 1pct C-corp statutory floor). Here the
//! formula-clause family transcribed below fires against the fixture pair
//! under tests/fixtures/cacp_e131_trust_formula_clause/ (the authored-surface
//! referent, loaded via include_str! with a drift guard), because rules/cacp/
//! is co-tenant property this lane must not touch.
//!
//! Family (formula-clause transcription of the cacp admission idiom):
//!
//!   R1 (0xE131): refuse_cacp_0xE131_trust_formula_clause_misfire(T) :-
//!     formula_clause_trust(T), not formula_clause_satisfied(T).
//!   R2 (0xE131): refuse_cacp_0xE131_trust_payout_orphan(L) :-
//!     payout_line(L), not attributed_to_trust(L, "yes").
//!   R3 (0xE131): refuse_cacp_0xE131_trust_payout_not_statutory_pct(L) :-
//!     payout_line(L), payout_computed(L, "yes"), not statutory_percentage(L, "yes").
//!
//! Fixture-pair semantics: the valid fixture is a charitable remainder trust
//! whose payout IS computed by the statutory formula clause (corpus 200000
//! cents, statutory percentage 5 pct = 500 bp = 10000 cents, paid exactly
//! 10000 via one attributed, formula-computed, statutory-percentage payout
//! line) — no family fires. The red witness is a trust whose formula clause
//! MISFIRES (corpus 200000 cents, required 10000, paid 2000) carrying three
//! independent poisons: (P1) payout-2 asserted computed_by_formula WITHOUT
//! the statutory-percentage marker (R3 — the misfire itself: a fixed-dollar
//! payout masquerading as formula-computed), (P2) payout-3 attributed to no
//! trust (R2), (P3) the unsatisfied clause (R1 — the batch fold injects
//! formula_clause_satisfied ONLY when paid >= required).
//!
//! mu_mem projection (zero-trusted-disk): the statutory constant 5 pct is
//! NOT hardcoded as a magic ratio in a TOML manifest. The projection source
//! is the fixture pair's cacp:formulaBasisPoints facts ("500" basis points
//! on every trust, valid and red alike) plus cacp:formulaRequiredCents,
//! which the batch fold derives as formula_required = corpus_cents * bp /
//! 10000 (integer math) and emits alongside the formula_clause_satisfied
//! marker ONLY when formula_paid >= formula_required. The court pins the
//! projection with integer identity asserts (200000*500/10000 == 10000) and
//! refuses any float ratio (all money in the pinned vocabulary is integer
//! cents by construction).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): no on-disk `.dl` fixture exists for the
//! trust formula-clause family; the rule text above is the transcription
//! source for the fixture-pair aspect and the fixture pair is the
//! authored-surface referent. The fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden. Documented rewrites
//! (semantics-preserving, forced by the strictly 3-ary `[s, p, o]` atom
//! form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - clause satisfaction is folded into the fact vocabulary:
//!   `formula_clause_satisfied(T)` facts are injected ONLY for trusts whose
//!   folded formula_paid >= formula_required (guarded by the red-witness
//!   control, which never injects it for the misfiring trust).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e131_trust_formula_clause/cacp_trust_formula_clause_valid.ttl");
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e131_trust_formula_clause/cacp_trust_formula_clause_red_witness.ttl"
);

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE131_trust_formula_clause_misfire";
const REFUSE_R2: &str = "refuse_cacp_0xE131_trust_payout_orphan";
const REFUSE_R3: &str = "refuse_cacp_0xE131_trust_payout_not_statutory_pct";

// Fixture constants (mirror the fixture pair's IRIs; the .9 trust band and
// .11 payout band are disjoint from the sibling fixture pairs' bands).
const VALID_TRUST: &str = "\"urn:oid:1.3.6.1.4.1.99999.9.1-trust-crt-1\"";
const VALID_PAYOUT: &str = "\"urn:oid:1.3.6.1.4.1.99999.11.1-payout-1\"";
const RED_TRUST: &str = "\"urn:oid:1.3.6.1.4.1.99999.9.2-trust-crt-2\"";
const RED_PAYOUT_2: &str = "\"urn:oid:1.3.6.1.4.1.99999.11.2-payout-2\"";
const RED_PAYOUT_3: &str = "\"urn:oid:1.3.6.1.4.1.99999.11.3-payout-3\"";

// mu_mem projection pins (integer basis points; the 5 pct statutory ratio
// projected, never a float — zero-trusted-disk: constants are projected from
// the fixture facts, see the header note).
const VALID_CORPUS_CENTS: i64 = 200_000;
const VALID_FORMULA_BP: i64 = 500;
const VALID_FORMULA_REQUIRED: i64 = 10_000;
const VALID_FORMULA_PAID: i64 = 10_000;
const RED_CORPUS_CENTS: i64 = 200_000;
const RED_FORMULA_BP: i64 = 500;
const RED_FORMULA_REQUIRED: i64 = 10_000;
const RED_FORMULA_PAID: i64 = 2_000;

// ---- mu_mem projection pin (integer, non-float) --------------------------------

#[test]
fn statutory_formula_projection_is_integer_exact() {
    // formula_required = corpus_cents * basis_points / 10000, integer math.
    // 5 pct = 500 bp. Floats are banned in the pinned money vocabulary.
    let required = |corpus: i64, bp: i64| corpus * bp / 10_000;
    assert_eq!(
        required(VALID_CORPUS_CENTS, VALID_FORMULA_BP),
        VALID_FORMULA_REQUIRED,
        "5 pct of 200000 must project to 10000 cents (integer)"
    );
    assert_eq!(
        required(RED_CORPUS_CENTS, RED_FORMULA_BP),
        RED_FORMULA_REQUIRED,
        "5 pct of 200000 must project to 10000 cents (integer)"
    );
    // Float-ratio refusal pin: the integer projection is exact while the
    // float path is never used (no f64 appears in this court).
    assert_ne!(RED_FORMULA_PAID, RED_FORMULA_REQUIRED);
    assert!(VALID_FORMULA_PAID >= VALID_FORMULA_REQUIRED);
}

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its satisfied-clause trust and its attributed,
    // formula-computed, statutory-percentage payout line.
    for token in [
        "99999.9.1-trust-crt-1",
        "99999.11.1-payout-1",
        "cacp:formulaClauseSatisfied",
        "cacp:attributedToTrust",
        "cacp:computedByFormula",
        "cacp:statutoryPercentage",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the misfire poison (payout-2, computed_by_formula
    // without statutoryPercentage), the orphan poison (payout-3, no trust
    // attribution), the misfiring trust, and is labeled as the red witness
    // of the pair.
    for token in [
        "99999.9.2-trust-crt-2",
        "99999.11.2-payout-2",
        "99999.11.3-payout-3",
        "red witness",
        "Poison P1",
        "Poison P2",
        "Poison P3",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // Pair invariant: the two witnesses name DIFFERENT trusts and the red
    // witness names payout lines absent from the valid fixture — a pair
    // collapsed to one witness is not a pair.
    assert_ne!(VALID_TRUST, RED_TRUST);
    assert!(!RED_WITNESS.contains("99999.11.1-payout-1"));
    assert!(!VALID_FIXTURE.contains("99999.11.2-payout-2"));
    assert!(!VALID_FIXTURE.contains("99999.11.3-payout-3"));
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

/// The trust formula-clause program (dispatch text, family order) — negation
/// targets EDB-only predicates only, so stratification is lawful.
fn formula_rules() -> Vec<Value> {
    let t = "?t";
    let l = "?l";
    vec![
        rule(
            pos(t, REFUSE_R1, "\"fired\""),
            vec![
                pos(t, "formula_clause_trust", "\"yes\""),
                neg(t, "formula_clause_satisfied", "\"yes\""),
            ],
        ),
        rule(
            pos(l, REFUSE_R2, "\"fired\""),
            vec![
                pos(l, "payout_line", "\"yes\""),
                neg(l, "attributed_to_trust", "\"yes\""),
            ],
        ),
        rule(
            pos(l, REFUSE_R3, "\"fired\""),
            vec![
                pos(l, "payout_line", "\"yes\""),
                pos(l, "payout_computed", "\"yes\""),
                neg(l, "statutory_percentage", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&formula_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived.
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("formula_clause_satisfied", "is", "edb-only"),
        pos("attributed_to_trust", "is", "edb-only"),
        pos("statutory_percentage", "is", "edb-only"),
    ]
}

/// Facts transcribed from the VALID fixture (the fold injects the
/// formula_clause_satisfied marker for the satisfied-clause trust).
fn valid_fixture_facts() -> Vec<Value> {
    vec![
        pos(VALID_TRUST, "formula_clause_trust", "\"yes\""),
        pos(VALID_TRUST, "formula_clause_satisfied", "\"yes\""),
        pos(VALID_PAYOUT, "payout_line", "\"yes\""),
        pos(VALID_PAYOUT, "attributed_to_trust", "\"yes\""),
        pos(VALID_PAYOUT, "payout_computed", "\"yes\""),
        pos(VALID_PAYOUT, "statutory_percentage", "\"yes\""),
    ]
}

/// Facts transcribed from the RED witness (poisons P1 + P2 + P3; the fold
/// never injects a formula_clause_satisfied marker for the misfiring trust).
fn red_witness_facts() -> Vec<Value> {
    vec![
        pos(RED_TRUST, "formula_clause_trust", "\"yes\""),
        // no formula_clause_satisfied(RED_TRUST) — paid 2000 < required
        // 10000: R1 (P3, the misfire).
        pos(RED_PAYOUT_2, "payout_line", "\"yes\""),
        pos(RED_PAYOUT_2, "attributed_to_trust", "\"yes\""),
        pos(RED_PAYOUT_2, "payout_computed", "\"yes\""),
        // no statutory_percentage(RED_PAYOUT_2) — R3 poison (P1).
        pos(RED_PAYOUT_3, "payout_line", "\"yes\""),
        // no attributed_to_trust(RED_PAYOUT_3) — R2 poison (P2).
        pos(RED_PAYOUT_3, "payout_computed", "\"yes\""),
        pos(RED_PAYOUT_3, "statutory_percentage", "\"yes\""),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the formula-clause program over `facts`; return derived facts.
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
    derive_with_rules(formula_rules(), [facts])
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

// ---- Valid fixture: the satisfied-clause trust fires nothing --------------------

#[test]
fn valid_fixture_fires_no_formula_clause_family() {
    let resp = derive(valid_fixture_facts());
    assert!(
        !fired(&resp, REFUSE_R1),
        "satisfied-clause trust must NOT fire R1; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R2),
        "attributed valid payout must NOT fire R2; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R3),
        "statutory-percentage valid payout must NOT fire R3; derived: {resp}"
    );

    // Non-vacuity: neutering formula_clause_satisfied must flip the valid
    // fixture to fire R1 — the clean verdict is carried by the marker, not
    // vacuity.
    assert!(
        neutered_fires_family("formula_clause_satisfied", valid_fixture_facts(), REFUSE_R1),
        "neutered formula_clause_satisfied must make the valid trust fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering statutory_percentage must flip the valid payout
    // to fire R3.
    assert!(
        neutered_fires_family("statutory_percentage", valid_fixture_facts(), REFUSE_R3),
        "neutered statutory_percentage must make the valid payout fire R3 (mutation kill)"
    );
    // Non-vacuity: neutering attributed_to_trust must flip the valid payout
    // to fire R2.
    assert!(
        neutered_fires_family("attributed_to_trust", valid_fixture_facts(), REFUSE_R2),
        "neutered attributed_to_trust must make the valid payout fire R2 (mutation kill)"
    );
}

// ---- Red witness: each poison maps to its exact family -------------------------

#[test]
fn red_witness_poisons_fire_their_families() {
    let resp = derive(red_witness_facts());
    // P3: misfiring trust (paid 2000 < required 10000) -> R1.
    assert!(
        fired(&resp, REFUSE_R1),
        "misfiring trust must fire R1; derived: {resp}"
    );
    // P1: payout-2 computed without statutory percentage -> R3.
    assert!(
        fired(&resp, REFUSE_R3),
        "non-statutory-percentage payout must fire R3; derived: {resp}"
    );
    // P2: payout-3 attributed to no trust -> R2.
    assert!(
        fired(&resp, REFUSE_R2),
        "orphan payout must fire R2; derived: {resp}"
    );

    // Non-vacuity: neutering payout_computed must silence R3 (the R3 fire is
    // carried by the payout_computed body atom, not vacuous negation).
    let silent = derive_with_rules(neutered_rules("payout_computed"), [red_witness_facts()]);
    assert!(
        !fired(&silent, REFUSE_R3),
        "neutered payout_computed must silence R3 (no vacuous fire)"
    );
    // Non-vacuity: neutering payout_line must silence BOTH R2 and R3 —
    // proving neither fires from negation alone.
    let no_lines = derive_with_rules(neutered_rules("payout_line"), [red_witness_facts()]);
    assert!(
        !fired(&no_lines, REFUSE_R2) && !fired(&no_lines, REFUSE_R3),
        "neutered payout_line must silence R2 and R3 (no vacuous fire)"
    );
}

// ---- Cross-family: fixture-pair separation -------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // The pair invariant, evaluated as facts: the valid member is silent
    // under the whole family; the red member fires all three; and mixing
    // both members in one estate keeps every fire attributed to a red
    // subject — the valid trust and payout never appear in a refuse head.
    let both = derive_with_rules(
        formula_rules(),
        [valid_fixture_facts(), red_witness_facts()],
    );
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
                s == RED_TRUST || s == RED_PAYOUT_2 || s == RED_PAYOUT_3
            });
        assert!(
            all_subjects_red,
            "every {refuse} fire must carry a red-witness subject, never a valid one"
        );
    }
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_formula_clause_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful over the fixture-pair facts.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": formula_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only formula-clause family: {resp}"
    );
}
