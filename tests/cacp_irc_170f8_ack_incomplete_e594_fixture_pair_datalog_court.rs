//! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE594
//! IRC_170F8_ACK_INCOMPLETE (P28-SIL v3.0; rules/graphlaw/refusal_registry.toml
//! row 0xE594, owner sjira, status active — a RATIFIED row).
//! Lane D4I-RAIL4-4, DoD -4, aspect fixture-pair; all files in this lane are
//! NEW disjoint files (fixtures dir + this court); no co-tenant file was
//! edited.
//!
//! Sibling surface (same cacp admission idiom): the fixture-pair aspect in
//! ~/sjira rules/cacp/*_red_witness.ttl / *_valid.ttl pairs feeding datalog
//! fixture courts; here the pair lives graphlaw-side under
//! tests/fixtures/cacp_e594_ack_incomplete/ because rules/cacp/ is co-tenant
//! property this lane must not touch.
//!
//! Family (0xE594 IRC_170F8_ACK_INCOMPLETE): a disbursement Activity whose
//! recipient derives from an in-band ack that is INCOMPLETE — a required IRC
//! 170(f)(8) component (signature, good-or-services statement) is missing —
//! is refused. Distinguishing aspect vs the 0xE591 sibling pair: there the
//! poison is band membership (no ack / out-of-band ack); here the ack is
//! in-band and completeness is the gate.
//!
//!   Family D1 (0xE594): refuse_cacp_0xE594_ack_component_signature_missing(A) :-
//!     disbursement(A), disburses_to(A, R), ack_derivation(R, K),
//!     not ack_has_signature(K).
//!   Family D2 (0xE594): refuse_cacp_0xE594_ack_gos_statement_missing(A) :-
//!     disbursement(A), disburses_to(A, R), ack_derivation(R, K),
//!     not ack_has_gos_statement(K).
//!
//! D1 and D2 are negation-as-failure over EDB-only component predicates; the
//! pair distinguishes the two distinct missing-component poisons so a repair
//! landing one component cannot mask the other.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs,
//! tests/cacp_non_501c3_recipient_e591_fixture_pair_datalog_court.rs,
//! tests/genesis_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata`, the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the 0xE594 family (checked 2026-12-14); the rule text above is the
//! transcription source, and the fixture pair under
//! tests/fixtures/cacp_e594_ack_incomplete/ is the authored-surface referent
//! this court loads via include_str! with a drift guard. The fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (semantics-preserving, forced by the strictly 3-ary
//! `[s,p,o]` atom form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - completeness is folded into the fact vocabulary: `ack_has_signature(K)`
//!   / `ack_has_gos_statement(K)` facts are injected ONLY when the ack
//!   carries the component (guarded by the red-witness control, which never
//!   injects them for the incomplete ack).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e594_ack_incomplete/cacp_irc_170f8_ack_incomplete_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_e594_ack_incomplete/cacp_irc_170f8_ack_incomplete_red_witness.ttl");

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_0xE594_NO_SIG: &str = "refuse_cacp_0xE594_ack_component_signature_missing";
const REFUSE_0xE594_NO_GOS: &str = "refuse_cacp_0xE594_ack_component_gos_statement_missing";

// Fixture constants (mirror the fixture pair's IRIs).
const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-1\"";
const VALID_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.1-recipient-1\"";
const VALID_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.1-ack-1\"";
const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-2\"";
const RED_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.2-recipient-2\"";
const RED_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.2-ack-2\"";

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its activity, recipient, and complete ack
    // carrying ALL four IRC 170(f)(8) components.
    for token in [
        "99999.2.15-activity-1",
        "99999.5.1-recipient-1",
        "99999.7.1-ack-1",
        "irc_170f8_501c3_ack",
        "hasSignature",
        "hasDeterminationDate",
        "hasDonorIdentification",
        "hasGoodOrServicesStatement",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the in-band but incomplete ack (signature and
    // good-or-services statement absent) and is labeled as the red witness
    // of the pair.
    for token in [
        "99999.2.15-activity-2",
        "99999.5.2-recipient-2",
        "99999.7.2-ack-2",
        "Red witness",
        "hasDeterminationDate",
        "hasDonorIdentification",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // The red witness must NOT carry the missing components (outside comments).
    let red_body: String = RED_WITNESS
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !red_body.contains("hasSignature") && !red_body.contains("hasGoodOrServicesStatement"),
        "red witness ack must be incomplete: no signature, no GOS statement"
    );
    // Pair invariant: the two witnesses name DIFFERENT activities and
    // DIFFERENT acks — a pair collapsed to one witness is not a pair.
    assert_ne!(VALID_ACT, RED_ACT);
    assert_ne!(VALID_ACK, RED_ACK);
}

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ---------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The 0xE594 program (dispatch naming, family order). Negated atoms target
/// EDB-only predicates, so stratification is lawful.
fn ack_incomplete_e594_rules() -> Vec<Value> {
    let a = "?a";
    let r = "?r";
    let k = "?k";
    vec![
        // Family D1 (0xE594): refuse_cacp_0xE594_ack_component_signature_missing(A) :-
        //   disbursement(A), disburses_to(A, R), ack_derivation(R, K),
        //   not ack_has_signature(K).
        rule(
            pos(a, REFUSE_0xE594_NO_SIG, "\"fired\""),
            vec![
                pos(a, "disbursement", "\"yes\""),
                pos(a, "disburses_to", r),
                pos(r, "ack_derivation", k),
                neg(k, "ack_has_signature", "\"yes\""),
            ],
        ),
        // Family D2 (0xE594): refuse_cacp_0xE594_ack_component_gos_statement_missing(A) :-
        //   disbursement(A), disburses_to(A, R), ack_derivation(R, K),
        //   not ack_has_gos_statement(K).
        rule(
            pos(a, REFUSE_0xE594_NO_GOS, "\"fired\""),
            vec![
                pos(a, "disbursement", "\"yes\""),
                pos(a, "disburses_to", r),
                pos(r, "ack_derivation", k),
                neg(k, "ack_has_gos_statement", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&ack_incomplete_e594_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("ack_has_signature", "is", "edb-only"),
        pos("ack_has_gos_statement", "is", "edb-only"),
    ]
}

// ---- Stratification -------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_e594_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": ack_incomplete_e594_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE594_NO_SIG, REFUSE_0xE594_NO_GOS] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam ---------------------------------------------------------------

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
    derive_with_rules(ack_incomplete_e594_rules(), facts)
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
    !fired(&resp, REFUSE_0xE594_NO_SIG) && !fired(&resp, REFUSE_0xE594_NO_GOS)
}

// ---- Family D1: in-band ack missing the signature component ---------------------------

#[test]
fn d1_fires_iff_ack_is_missing_the_signature_component() {
    // Fired: the red witness shape — in-band ack derivation exists, no
    // signature component fact -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "disbursement", "\"yes\""),
            pos(RED_ACT, "disburses_to", RED_RCP),
            pos(RED_RCP, "ack_derivation", RED_ACK),
            // no ack_has_signature(RED_ACK) — incomplete ack
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE594_NO_SIG),
        "in-band ack without a signature must fire D1; derived: {}",
        fired_case
    );

    // Clean: the signature component exists -> D1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "disbursement", "\"yes\""),
            pos(RED_ACT, "disburses_to", RED_RCP),
            pos(RED_RCP, "ack_derivation", RED_ACK),
            pos(RED_ACK, "ack_has_signature", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE594_NO_SIG),
        "complete ack must NOT fire D1"
    );

    // Mutant control: neutered body predicate must silence D1.
    assert!(
        neutered_silent(
            "ack_derivation",
            vec![vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
            ]],
        ),
        "neutered ack_derivation must silence D1"
    );
}

// ---- Family D2: in-band ack missing the good-or-services statement ---------------------

#[test]
fn d2_fires_iff_ack_is_missing_the_gos_statement() {
    // Fired: the red witness shape — in-band ack derivation exists, no
    // good-or-services statement fact -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "disbursement", "\"yes\""),
            pos(RED_ACT, "disburses_to", RED_RCP),
            pos(RED_RCP, "ack_derivation", RED_ACK),
            // no ack_has_gos_statement(RED_ACK) — incomplete ack
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE594_NO_GOS),
        "in-band ack without a GOS statement must fire D2; derived: {}",
        fired_case
    );

    // Clean: the GOS statement exists -> D2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "disbursement", "\"yes\""),
            pos(RED_ACT, "disburses_to", RED_RCP),
            pos(RED_RCP, "ack_derivation", RED_ACK),
            pos(RED_ACK, "ack_has_gos_statement", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE594_NO_GOS),
        "complete ack must NOT fire D2"
    );

    // Mutant controls: neutering the negated predicate `ack_has_gos_statement`
    // on the clean case must flip D2 ON; neutering `disbursement` silences D2.
    let flipped_d2 = derive_with_rules(
        neutered_rules("ack_has_gos_statement"),
        [
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
                pos(RED_ACK, "ack_has_gos_statement", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&flipped_d2, REFUSE_0xE594_NO_GOS),
        "neutered ack_has_gos_statement on clean case must flip D2 ON: {flipped_d2}"
    );
    assert!(
        neutered_silent(
            "disbursement",
            vec![vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
            ]]
        ),
        "neutered disbursement must silence D2"
    );
}

// ---- Cross-family: fixture-pair poisons -------------------------------------------------

#[test]
fn fixture_pair_poisons_map_to_the_e594_families() {
    // Valid fixture (complete in-band ack): neither family fires.
    let lawful = derive([
        edb_marker_facts(),
        vec![
            pos(VALID_ACT, "disbursement", "\"yes\""),
            pos(VALID_ACT, "disburses_to", VALID_RCP),
            pos(VALID_RCP, "ack_derivation", VALID_ACK),
            pos(VALID_ACK, "ack_has_signature", "\"yes\""),
            pos(VALID_ACK, "ack_has_gos_statement", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&lawful, REFUSE_0xE594_NO_SIG) && !fired(&lawful, REFUSE_0xE594_NO_GOS),
        "valid fixture must fire neither family"
    );

    // Red witness (in-band but incomplete ack): both families fire — the
    // poison is completeness, NOT band membership (band-7 ack, so the 0xE591
    // band poison is silent by construction on this witness).
    let red = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "disbursement", "\"yes\""),
            pos(RED_ACT, "disburses_to", RED_RCP),
            pos(RED_RCP, "ack_derivation", RED_ACK),
        ],
    ]);
    assert!(
        fired(&red, REFUSE_0xE594_NO_SIG),
        "red witness must fire D1 (no signature component)"
    );
    assert!(
        fired(&red, REFUSE_0xE594_NO_GOS),
        "red witness must fire D2 (no GOS statement)"
    );
}
