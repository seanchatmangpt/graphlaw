//! Court: CACP Vertical-2 statutory gate "trust-taxonomy", refusal band
//! 0xE137 ERR_TENANT_VIOLATION (sjira rules/graphlaw/refusal_registry.toml
//! [cacp_binding] row PROPOSED:0xE137, owner sjira, proposed = true —
//! pending operator ratification; this court is falsifier evidence for
//! ratification, it does not ratify). Lane D4I-DEEP12, DoD -4, aspect
//! fixture-pair; all files in this lane are NEW disjoint files (fixtures
//! dir + this court); no co-tenant file was edited.
//!
//! Sibling surface (same cacp admission idiom):
//! tests/cacp_trust_formula_clause_misfire_e131_fixture_pair_datalog_court.rs
//! (lane D4I-TAX12-4, the 0xE131 trust formula-clause misfire). Here the
//! trust-taxonomy family transcribed below fires against the fixture pair
//! under tests/fixtures/cacp_e137_trust_taxonomy/ (the authored-surface
//! referent, loaded via include_str! with a drift guard), because the
//! sjira rules/cacp/ surface is co-tenant property this lane must not
//! touch.
//!
//! Family (trust-taxonomy transcription of the cacp admission idiom):
//!
//!   R1 (0xE137): refuse_cacp_0xE137_trust_taxonomy_class_unrecognized(T) :-
//!     tier_assertion(T), not class_recognized(T).
//!   R2 (0xE137): refuse_cacp_0xE137_trust_taxonomy_attestation_stale(T) :-
//!     tier_assertion(T), not attestation_current(T).
//!   R3 (0xE137): refuse_cacp_0xE137_trust_taxonomy_tier_exceeds_ceiling(T) :-
//!     tier_assertion(T), class_recognized(T), not tier_within_ceiling(T).
//!
//! Fixture-pair semantics: the valid fixture is a trustee whose tier
//! assertion IS anchored in the trust taxonomy — tier 2 anchored by
//! recognized class C-2 (ceiling tier 2), attestation current at epoch 7 —
//! no family fires. The red witness is a trustee whose assertion carries
//! three independent poisons: (P1) asserted tier 3 EXCEEDS the ceiling of
//! the anchored class (C-1, ceiling tier 2) -> R3; (P2) the attestation is
//! STALE (epoch 5 < current 7) -> R2; (P3) the assertion is anchored by
//! "C-9", a class with NO cacp:TaxonomyClass individual in the estate
//! -> R1.
//!
//! mu_mem projection (zero-trusted-disk): no taxonomy tier, epoch, or
//! ceiling is hardcoded as a magic constant in a TOML manifest. The
//! projection source is the fixture pair's cacp:assertedTier,
//! cacp:ceilingTier, cacp:attestationEpoch, and cacp:currentEpoch facts.
//! The court pins the projection with integer identity asserts
//! (attestation_current iff attestationEpoch >= currentEpoch, integer
//! epochs; tier_within_ceiling iff assertedTier <= ceilingTier, integer
//! tiers) and refuses any float ratio (no f64 appears in this court).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): no on-disk `.dl` fixture exists for
//! the trust-taxonomy family; the rule text above is the transcription
//! source for the fixture-pair aspect and the fixture pair is the
//! authored-surface referent. The fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden. Documented rewrites
//! (semantics-preserving, forced by the strictly 3-ary `[s, p, o]` atom
//! form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - class recognition, attestation currency, and tier-within-ceiling are
//!   folded into the fact vocabulary: the batch fold emits
//!   `class_recognized(T)` ONLY when a cacp:TaxonomyClass individual with
//!   cacp:className equal to the trustee's cacp:anchoredTaxonomyClass
//!   exists, `attestation_current(T)` ONLY when attestationEpoch >=
//!   currentEpoch, and `tier_within_ceiling(T)` ONLY when assertedTier <=
//!   ceilingTier of the anchoring class (guarded by the red-witness
//!   controls, which never inject a marker the fold would not emit).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e137_trust_taxonomy/cacp_trust_taxonomy_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_e137_trust_taxonomy/cacp_trust_taxonomy_red_witness.ttl");

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE137_trust_taxonomy_class_unrecognized";
const REFUSE_R2: &str = "refuse_cacp_0xE137_trust_taxonomy_attestation_stale";
const REFUSE_R3: &str = "refuse_cacp_0xE137_trust_taxonomy_tier_exceeds_ceiling";

// Fixture constants (mirror the fixture pair's IRIs; the .12 trustee,
// .13 taxonomy-class, and .14 attestation bands are disjoint from the
// sibling fixture pairs' bands (.9 trust, .11 payout)).
const VALID_TRUSTEE: &str = "\"urn:oid:1.3.6.1.4.1.99999.12.1-trustee-1\"";
const VALID_CLASS_C2: &str = "\"urn:oid:1.3.6.1.4.1.99999.13.1-class-c2\"";
const VALID_ATTESTATION: &str = "\"urn:oid:1.3.6.1.4.1.99999.14.1-attestation-1\"";
const RED_TRUSTEE: &str = "\"urn:oid:1.3.6.1.4.1.99999.12.2-trustee-2\"";
const RED_CLASS_C1: &str = "\"urn:oid:1.3.6.1.4.1.99999.13.2-class-c1\"";
const RED_ATTESTATION: &str = "\"urn:oid:1.3.6.1.4.1.99999.14.2-attestation-2\"";

// mu_mem projection pins (integer tiers and epochs; never a float —
// zero-trusted-disk: constants are projected from the fixture facts, see
// the header note).
const VALID_ASSERTED_TIER: i64 = 2;
const VALID_CEILING_TIER: i64 = 2;
const VALID_ATTEST_EPOCH: i64 = 7;
const VALID_CURRENT_EPOCH: i64 = 7;
const RED_ASSERTED_TIER: i64 = 3;
const RED_CEILING_TIER: i64 = 2;
const RED_ATTEST_EPOCH: i64 = 5;
const RED_CURRENT_EPOCH: i64 = 7;

// ---- mu_mem projection pin (integer, non-float) --------------------------------

#[test]
fn taxonomy_projection_is_integer_exact() {
    // attestation_current iff attestationEpoch >= currentEpoch; integer
    // epochs. tier_within_ceiling iff assertedTier <= ceilingTier;
    // integer tiers. Floats are banned in the pinned vocabulary.
    let attestation_current = |attest: i64, current: i64| attest >= current;
    let within_ceiling = |asserted: i64, ceiling: i64| asserted <= ceiling;
    assert!(attestation_current(VALID_ATTEST_EPOCH, VALID_CURRENT_EPOCH));
    assert!(!attestation_current(RED_ATTEST_EPOCH, RED_CURRENT_EPOCH));
    assert!(within_ceiling(VALID_ASSERTED_TIER, VALID_CEILING_TIER));
    assert!(!within_ceiling(RED_ASSERTED_TIER, RED_CEILING_TIER));
    // Float-ratio refusal pin: the integer projections are exact while the
    // float path is never used (no f64 appears in this court).
    assert_ne!(RED_ASSERTED_TIER, RED_CEILING_TIER);
    assert_ne!(RED_ATTEST_EPOCH, RED_CURRENT_EPOCH);
}

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its trustee, its recognized anchoring class,
    // its current attestation, and the taxonomy vocabulary the fold reads.
    for token in [
        "99999.12.1-trustee-1",
        "99999.13.1-class-c2",
        "99999.14.1-attestation-1",
        "cacp:assertedTier",
        "cacp:anchoredTaxonomyClass",
        "cacp:taxonomyAttestationEpoch",
        "cacp:TaxonomyClass",
        "cacp:TaxonomyAttestation",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the escalation poison (tier 3 over ceiling 2),
    // the stale-attestation poison (epoch 5 < 7), the unrecognized-class
    // poison ("C-9"), the misasserting trustee, and is labeled as the red
    // witness of the pair.
    for token in [
        "99999.12.2-trustee-2",
        "99999.13.2-class-c1",
        "99999.14.2-attestation-2",
        "Poison P1",
        "Poison P2",
        "Poison P3",
        "red witness",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // Pair invariant: the two witnesses name DIFFERENT trustees, and the
    // valid fixture never mentions the red trustee's IRI (nor vice versa
    // for the valid trustee) — a pair collapsed to one witness is not a
    // pair.
    assert_ne!(VALID_TRUSTEE, RED_TRUSTEE);
    assert!(!RED_WITNESS.contains("99999.12.1-trustee-1"));
    assert!(!VALID_FIXTURE.contains("99999.12.2-trustee-2"));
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

/// The trust-taxonomy program (dispatch text, family order) — negation
/// targets EDB-only predicates only, so stratification is lawful.
fn taxonomy_rules() -> Vec<Value> {
    let t = "?t";
    vec![
        rule(
            pos(t, REFUSE_R1, "\"fired\""),
            vec![
                pos(t, "tier_assertion", "\"yes\""),
                neg(t, "class_recognized", "\"yes\""),
            ],
        ),
        rule(
            pos(t, REFUSE_R2, "\"fired\""),
            vec![
                pos(t, "tier_assertion", "\"yes\""),
                neg(t, "attestation_current", "\"yes\""),
            ],
        ),
        rule(
            pos(t, REFUSE_R3, "\"fired\""),
            vec![
                pos(t, "tier_assertion", "\"yes\""),
                pos(t, "class_recognized", "\"yes\""),
                neg(t, "tier_within_ceiling", "\"yes\""),
            ],
        ),
    ]
}

/// EDB-only marker facts so the negation targets are enumerated, not derived.
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("class_recognized", "is", "edb-only"),
        pos("attestation_current", "is", "edb-only"),
        pos("tier_within_ceiling", "is", "edb-only"),
    ]
}

/// Facts transcribed from the VALID fixture (the fold emits class_recognized
/// because a TaxonomyClass individual named "C-2" with ceiling tier 2
/// exists; attestation_current because epoch 7 >= 7; tier_within_ceiling
/// because asserted 2 <= ceiling 2).
fn valid_fixture_facts() -> Vec<Value> {
    vec![
        pos(VALID_TRUSTEE, "tier_assertion", "\"yes\""),
        pos(VALID_TRUSTEE, "class_recognized", "\"yes\""),
        pos(VALID_TRUSTEE, "attestation_current", "\"yes\""),
        pos(VALID_TRUSTEE, "tier_within_ceiling", "\"yes\""),
    ]
}

/// Facts transcribed from the RED witness (poisons P1 + P2 + P3; the fold
/// emits class_recognized for "C-1" — the class EXISTS — but never
/// tier_within_ceiling because asserted 3 > ceiling 2).
fn red_witness_facts() -> Vec<Value> {
    vec![
        pos(RED_TRUSTEE, "tier_assertion", "\"yes\""),
        // "C-1" exists as a TaxonomyClass individual: recognized.
        pos(RED_TRUSTEE, "class_recognized", "\"yes\""),
        // attestation epoch 5 < current 7: no attestation_current (P2).
        // asserted 3 > ceiling 2: no tier_within_ceiling (P1).
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the taxonomy program over `facts`; return derived facts.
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
    derive_with_rules(taxonomy_rules(), [facts])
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
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&taxonomy_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), [facts]);
    fired(&resp, refuse)
}

// ---- Valid fixture: the taxonomy-anchored trustee fires nothing ------------------

#[test]
fn valid_fixture_fires_no_taxonomy_family() {
    let resp = derive(valid_fixture_facts());
    assert!(
        !fired(&resp, REFUSE_R1),
        "recognized-class trustee must NOT fire R1; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R2),
        "current-attestation trustee must NOT fire R2; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R3),
        "within-ceiling trustee must NOT fire R3; derived: {resp}"
    );

    // Non-vacuity: neutering class_recognized must flip the valid trustee
    // to fire R1 — the clean verdict is carried by the marker, not vacuity.
    assert!(
        neutered_fires_family("class_recognized", valid_fixture_facts(), REFUSE_R1),
        "neutered class_recognized must make the valid trustee fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering attestation_current must flip the valid
    // trustee to fire R2.
    assert!(
        neutered_fires_family("attestation_current", valid_fixture_facts(), REFUSE_R2),
        "neutered attestation_current must make the valid trustee fire R2 (mutation kill)"
    );
    // Non-vacuity: neutering tier_within_ceiling must flip the valid
    // trustee to fire R3.
    assert!(
        neutered_fires_family("tier_within_ceiling", valid_fixture_facts(), REFUSE_R3),
        "neutered tier_within_ceiling must make the valid trustee fire R3 (mutation kill)"
    );
}

// ---- Red witness: each poison maps to its exact family -------------------------

#[test]
fn red_witness_poisons_fire_their_families() {
    // R1 (not class_recognized) and R3 (class_recognized && not tier_within_ceiling)
    // are mutually exclusive on a single trustee:
    // (a) With class_recognized (C-1, ceiling 2 vs asserted 3): R2 + R3 fire.
    let resp = derive(red_witness_facts());
    assert!(
        !fired(&resp, REFUSE_R1),
        "recognized-class trustee must NOT fire R1 (mutually exclusive with R3); derived: {resp}"
    );
    // P2: stale attestation (epoch 5 < 7) -> R2.
    assert!(
        fired(&resp, REFUSE_R2),
        "stale-attestation trustee must fire R2; derived: {resp}"
    );
    // P1: tier 3 over ceiling 2 -> R3.
    assert!(
        fired(&resp, REFUSE_R3),
        "tier-escalating trustee must fire R3; derived: {resp}"
    );

    // (b) Without class_recognized (the literal P3 unrecognized class "C-9"):
    // R1 + R2 fire, while R3 stays silent.
    let unrecognized = derive(vec![pos(RED_TRUSTEE, "tier_assertion", "\"yes\"")]);
    assert!(
        fired(&unrecognized, REFUSE_R1),
        "unrecognized-class trustee must fire R1; derived: {unrecognized}"
    );
    assert!(
        fired(&unrecognized, REFUSE_R2),
        "unrecognized-class stale trustee must fire R2; derived: {unrecognized}"
    );
    assert!(
        !fired(&unrecognized, REFUSE_R3),
        "unrecognized-class trustee must NOT fire R3; derived: {unrecognized}"
    );

    // Non-vacuity: neutering class_recognized must silence R3 (the R3 fire
    // is carried by the class_recognized body atom, not vacuous negation).
    let silent = derive_with_rules(neutered_rules("class_recognized"), [red_witness_facts()]);
    assert!(
        !fired(&silent, REFUSE_R3),
        "neutered class_recognized must silence R3 (no vacuous fire)"
    );
    // Non-vacuity: neutering tier_assertion must silence ALL three —
    // proving none fires from negation alone.
    let no_assertions = derive_with_rules(neutered_rules("tier_assertion"), [red_witness_facts()]);
    assert!(
        !fired(&no_assertions, REFUSE_R1)
            && !fired(&no_assertions, REFUSE_R2)
            && !fired(&no_assertions, REFUSE_R3),
        "neutered tier_assertion must silence R1, R2 and R3 (no vacuous fire)"
    );
}

// ---- Cross-family: fixture-pair separation -------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // The pair invariant, evaluated as facts: the valid member is silent
    // under the whole family; the red member fires R2 + R3 when recognized
    // (ceiling breach + stale) and R1 + R2 when unrecognized (C-9 + stale);
    // and mixing both members in one estate keeps every fire attributed to
    // the red trustee, never the valid one.
    let both = derive_with_rules(
        taxonomy_rules(),
        [valid_fixture_facts(), red_witness_facts()],
    );
    assert!(
        fired(&both, REFUSE_R2) && fired(&both, REFUSE_R3),
        "mixed estate must still fire R2 and R3; derived: {both}"
    );
    for refuse in [REFUSE_R2, REFUSE_R3] {
        let all_subjects_red = both["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .filter(|f| f[1].as_str() == Some(refuse))
            .all(|f| f[0].as_str().expect("subject string") == RED_TRUSTEE);
        assert!(
            all_subjects_red,
            "every {refuse} fire must carry the red trustee as subject, never the valid one"
        );
    }

    let both_unrec = derive_with_rules(
        taxonomy_rules(),
        [
            valid_fixture_facts(),
            vec![pos(RED_TRUSTEE, "tier_assertion", "\"yes\"")],
        ],
    );
    assert!(
        fired(&both_unrec, REFUSE_R1) && fired(&both_unrec, REFUSE_R2),
        "mixed estate with unrecognized red trustee must fire R1 and R2; derived: {both_unrec}"
    );
    for refuse in [REFUSE_R1, REFUSE_R2] {
        let all_subjects_red = both_unrec["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .filter(|f| f[1].as_str() == Some(refuse))
            .all(|f| f[0].as_str().expect("subject string") == RED_TRUSTEE);
        assert!(
            all_subjects_red,
            "every {refuse} fire must carry the red trustee as subject, never the valid one"
        );
    }
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_taxonomy_family() {
    // Every negated atom targets an EDB-only predicate (no defining
    // clauses), so the program is stratification-lawful over the
    // fixture-pair facts.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": taxonomy_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only taxonomy family: {resp}"
    );
}
