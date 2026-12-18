//! Court: CACP Vertical-2 statutory gate, "bank-rail trace digest",
//! refusal band 0xE595 BANK_TRACE_SHA512_MISMATCH (P28-SIL v3.0;
//! ~/sjira/rules/graphlaw/refusal_registry.toml row 0xE595, owner sjira,
//! status "active" — a RATIFIED row). Lane D4I-TAX9-4, DoD -4, aspect
//! fixture-pair; all files in this lane are NEW disjoint files (fixtures
//! dir + this court); no co-tenant file was edited.
//!
//! Sibling surfaces (same cacp admission idiom): the 0xE595 probe court
//! tests/cacp_bank_trace_sha512_e595_probe_court.rs (lane D4I-RAIL5-6,
//! aspect probe) probes the CO-TENANT fixture pair in ~/sjira/rules/cacp/;
//! the datalog-rule aspect is tests/cacp_bank_trace_time_shape.dl. Here the
//! fixture pair lives graphlaw-side under
//! tests/fixtures/cacp_e595_bank_trace_sha512/ because rules/cacp/ is
//! co-tenant property this lane must not touch, and this court consumes the
//! fixture pair as facts through the datalog seam (same idiom as the 0xE593
//! sibling tests/cacp_integer_cent_conservation_e593_fixture_pair_datalog_court.rs).
//!
//! Family (datalog transcription of the 0xE595 gate clauses):
//!
//!   R1 (BT-01): refuse_cacp_0xE595_anchor_grammar(B) :-
//!     bank_trace_bundle(B), not canonical_anchor(B, "yes").
//!   R2 (BT-03): refuse_cacp_0xE595_declared_digest_grammar(D) :-
//!     trace_declared(D), not canonical_declared_digest(D, "yes").
//!   R3 (BT-04): refuse_cacp_0xE595_verified_over_foreign_artifact(V) :-
//!     trace_verified_leg(V), not verified_over_declared_join(V, "yes").
//!
//! Fixture-pair semantics: the valid fixture carries a canonical
//! ni:///sha-512 anchor (86-char unpadded Base64url), a canonical declared
//! digest over artifact-1, and a TRACE-VERIFIED leg join-marked to the
//! declared artifact — no family fires. The red witness carries three
//! independent poisons: (P1) padded anchor IRI (R1), (P2) padded declared
//! digest (R2), (P3) verified leg over a foreign artifact with no join
//! marker (R3).
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Digest constants (mu_mem projection source, per zero-trusted-disk): the
//! 86-char unpadded Base64url sha-512 strings are projected from the
//! include_str!'d fixture bytes (minted once with `openssl dgst -sha512
//! -binary | base64 | tr '+/' '-_' | tr -d '='` over the exact UTF-8
//! payload bytes named in the fixture headers); they are NEVER stored in a
//! TOML/JSON manifest. The court pins them via the drift guard against the
//! fixture text, not against any flat-file store.
//!
//! Transcription note (fail-honest): the rule text above is the
//! transcription source (no on-disk 0xE595 fixture `.dl` exists; checked
//! 2026-12-14); the fixture pair under tests/fixtures/ is the authored
//! referent loaded via include_str! with a drift guard. The fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (semantics-preserving, forced by the strictly 3-ary
//! `[s, p, o]` atom form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - grammar clauses (BT-01/BT-03) are folded into the fact vocabulary as
//!   `canonical_anchor` / `canonical_declared_digest` markers injected only
//!   where the fixture digest text actually matches the 86-char unpadded
//!   grammar (guarded by the red-witness control, which never injects them
//!   for padded digests).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e595_bank_trace_sha512/cacp_bank_trace_sha512_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_e595_bank_trace_sha512/cacp_bank_trace_sha512_red_witness.ttl");

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE595_anchor_grammar";
const REFUSE_R2: &str = "refuse_cacp_0xE595_declared_digest_grammar";
const REFUSE_R3: &str = "refuse_cacp_0xE595_verified_over_foreign_artifact";

// Fixture constants (mirror the fixture pair's IRIs).
const VALID_BUNDLE: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.1-bundle-1\"";
const VALID_DECLARED: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.2-declared-1\"";
const VALID_ARTIFACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.3-artifact-1\"";
const VALID_VERIFIED: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.4-verified-1\"";
const RED_BUNDLE: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.1-bundle-2\"";
const RED_DECLARED: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.2-declared-2\"";
const RED_ARTIFACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.3-artifact-2\"";
const RED_FOREIGN: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.5-foreign-2\"";
const RED_VERIFIED: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.4-verified-2\"";

// Canonical digests (86-char unpadded Base64url sha-512, mu_mem-projected
// from the fixture payloads — see the module header).
const BT_PRE: &str = "ni:///sha-512;bpu3X6xirkriionsnOMQP4IxhOXYLm405xT29mtcLa9T7qOG7e9vG0I3YQet26QTUekxhKwnVkRS4FBY86zNiA";
const BT_DECL: &str = "ni:///sha-512;t5QI0dgp794THOxCkKd888KK0uobMZr94xilnqZBWo9ls0g8V3Gp0bwRBB3ltKiSx0CwQaemwOxKLiicP1OElg";

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its bundle, declared/verified/artifact legs,
    // and carries the canonical digests un-padded.
    for token in [
        "99999.46.1-bundle-1",
        "99999.46.2-declared-1",
        "99999.46.3-artifact-1",
        "99999.46.4-verified-1",
        BT_PRE,
        BT_DECL,
        "cacp:joinMarkedTo",
        "cacp:TraceDeclared",
        "cacp:TraceVerified",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must carry {token}"
        );
    }
    // Pair invariant: neither padded form appears in the valid fixture.
    assert!(!VALID_FIXTURE.contains(&format!("{BT_PRE}==")));
    assert!(!VALID_FIXTURE.contains(&format!("{BT_DECL}==")));

    // The red witness carries all three poisons and is labeled as the red
    // witness of the pair.
    for token in [
        "99999.46.1-bundle-2",
        "99999.46.2-declared-2",
        "99999.46.5-foreign-2",
        "99999.46.4-verified-2",
        "Red witness",
        "Poison P1",
        "Poison P2",
        "Poison P3",
        &format!("{BT_PRE}=="),
        &format!("{BT_DECL}=="),
    ] {
        assert!(
            RED_WITNESS.contains(token),
            "red witness must carry {token}"
        );
    }
    // Pair invariant: the two witnesses name DIFFERENT subjects — a pair
    // collapsed to one witness is not a pair.
    assert_ne!(VALID_BUNDLE, RED_BUNDLE);
    assert!(!VALID_FIXTURE.contains("bundle-2"));
    assert!(!RED_WITNESS.contains("bundle-1"));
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

/// The 0xE595 bank-trace program (dispatch text, family order). Every
/// negated atom targets an EDB-only predicate (`canonical_anchor`,
/// `canonical_declared_digest`, `verified_over_declared_join` — no defining
/// clauses), so stratification is lawful.
fn bank_trace_rules() -> Vec<Value> {
    let b = "?b";
    let d = "?d";
    let v = "?v";
    vec![
        rule(
            pos(b, REFUSE_R1, "\"fired\""),
            vec![
                pos(b, "bank_trace_bundle", "\"yes\""),
                neg(b, "canonical_anchor", "\"yes\""),
            ],
        ),
        rule(
            pos(d, REFUSE_R2, "\"fired\""),
            vec![
                pos(d, "trace_declared", "\"yes\""),
                neg(d, "canonical_declared_digest", "\"yes\""),
            ],
        ),
        rule(
            pos(v, REFUSE_R3, "\"fired\""),
            vec![
                pos(v, "trace_verified_leg", "\"yes\""),
                neg(v, "verified_over_declared_join", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&bank_trace_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived.
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("canonical_anchor", "is", "edb-only"),
        pos("canonical_declared_digest", "is", "edb-only"),
        pos("verified_over_declared_join", "is", "edb-only"),
    ]
}

/// Facts transcribed from the VALID fixture (grammar markers injected only
/// for the canonical digests; the verified leg IS join-marked to the
/// declared artifact).
fn valid_fixture_facts() -> Vec<Value> {
    vec![
        pos(VALID_BUNDLE, "bank_trace_bundle", "\"yes\""),
        pos(VALID_BUNDLE, "canonical_anchor", "\"yes\""),
        pos(VALID_DECLARED, "trace_declared", "\"yes\""),
        pos(VALID_DECLARED, "canonical_declared_digest", "\"yes\""),
        pos(VALID_ARTIFACT, "bank_trace_artifact", "\"yes\""),
        pos(VALID_VERIFIED, "trace_verified_leg", "\"yes\""),
        pos(VALID_VERIFIED, "verified_over_declared_join", "\"yes\""),
    ]
}

/// Facts transcribed from the RED witness (poisons P1 + P2 + P3: no grammar
/// marker is injected for either padded digest, and no join marker exists
/// for the foreign-artifact verified leg).
fn red_witness_facts() -> Vec<Value> {
    vec![
        pos(RED_BUNDLE, "bank_trace_bundle", "\"yes\""),
        // no canonical_anchor(RED_BUNDLE) — padded anchor IRI: R1 poison (P1)
        pos(RED_DECLARED, "trace_declared", "\"yes\""),
        // no canonical_declared_digest(RED_DECLARED) — padded digest: R2
        pos(RED_ARTIFACT, "bank_trace_artifact", "\"yes\""),
        pos(RED_FOREIGN, "bank_trace_artifact", "\"yes\""),
        pos(RED_VERIFIED, "trace_verified_leg", "\"yes\""),
        // no verified_over_declared_join(RED_VERIFIED) — foreign leg: R3 (P3)
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the bank-trace program over `facts`; return derived facts.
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
    derive_with_rules(bank_trace_rules(), facts)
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
fn neutered_fires_family(predicate: &str, facts: Vec<Vec<Value>>, refuse: &str) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    fired(&resp, refuse)
}

// ---- Valid fixture: the lawful pair member fires nothing --------------------

#[test]
fn valid_fixture_fires_no_e595_family() {
    let resp = derive([edb_marker_facts(), valid_fixture_facts()]);
    assert!(
        !fired(&resp, REFUSE_R1),
        "canonical-anchor bundle must NOT fire R1; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R2),
        "canonical declared digest must NOT fire R2; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R3),
        "join-marked verified leg must NOT fire R3; derived: {resp}"
    );

    // Non-vacuity: neutering the canonical_anchor marker must flip the valid
    // bundle to fire R1 — the clean verdict is carried by the marker, not
    // vacuity.
    assert!(
        neutered_fires_family(
            "canonical_anchor",
            vec![edb_marker_facts(), valid_fixture_facts()],
            REFUSE_R1,
        ),
        "neutered canonical_anchor must make the valid bundle fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering canonical_declared_digest must flip R2.
    assert!(
        neutered_fires_family(
            "canonical_declared_digest",
            vec![edb_marker_facts(), valid_fixture_facts()],
            REFUSE_R2,
        ),
        "neutered canonical_declared_digest must make the declared leg fire R2 (mutation kill)"
    );
    // Non-vacuity: neutering verified_over_declared_join must flip R3.
    assert!(
        neutered_fires_family(
            "verified_over_declared_join",
            vec![edb_marker_facts(), valid_fixture_facts()],
            REFUSE_R3,
        ),
        "neutered verified_over_declared_join must make the verified leg fire R3 (mutation kill)"
    );
}

// ---- Red witness: each poison maps to its exact family -------------------------

#[test]
fn red_witness_poisons_fire_their_families() {
    let resp = derive([edb_marker_facts(), red_witness_facts()]);
    // P1: padded anchor IRI -> R1.
    assert!(
        fired(&resp, REFUSE_R1),
        "padded anchor poison must fire R1; derived: {resp}"
    );
    // P2: padded declared digest -> R2.
    assert!(
        fired(&resp, REFUSE_R2),
        "padded declared digest poison must fire R2; derived: {resp}"
    );
    // P3: verified over a foreign artifact, no join marker -> R3.
    assert!(
        fired(&resp, REFUSE_R3),
        "foreign-artifact verified leg must fire R3; derived: {resp}"
    );

    // Non-vacuity: neutering bank_trace_bundle must silence R1 (the R1 fire
    // is carried by the bundle body atom, not vacuous negation).
    let no_bundle = derive_with_rules(
        neutered_rules("bank_trace_bundle"),
        [edb_marker_facts(), red_witness_facts()],
    );
    assert!(
        !fired(&no_bundle, REFUSE_R1),
        "neutered bank_trace_bundle must silence R1 (no vacuous fire)"
    );
    // Non-vacuity: neutering trace_verified_leg must silence R3.
    let no_leg = derive_with_rules(
        neutered_rules("trace_verified_leg"),
        [edb_marker_facts(), red_witness_facts()],
    );
    assert!(
        !fired(&no_leg, REFUSE_R3),
        "neutered trace_verified_leg must silence R3 (no vacuous fire)"
    );
    // Non-vacuity: neutering trace_declared must silence R2.
    let no_declared = derive_with_rules(
        neutered_rules("trace_declared"),
        [edb_marker_facts(), red_witness_facts()],
    );
    assert!(
        !fired(&no_declared, REFUSE_R2),
        "neutered trace_declared must silence R2 (no vacuous fire)"
    );
}

// ---- Cross-family: fixture-pair separation -------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // The pair invariant, evaluated as facts: the valid member is silent
    // under the whole family; the red member fires all three; and mixing
    // both members in one estate keeps every fire attributed to a red
    // subject — the valid bundle/legs never appear in a refuse head.
    let both = derive([
        edb_marker_facts(),
        valid_fixture_facts(),
        red_witness_facts(),
    ]);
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
                s == RED_BUNDLE || s == RED_DECLARED || s == RED_VERIFIED
            });
        assert!(
            all_subjects_red,
            "every {refuse} fire must carry a red-witness subject, never a valid one"
        );
    }
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_bank_trace_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful over the fixture-pair facts.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": bank_trace_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only bank-trace family: {resp}"
    );
}
