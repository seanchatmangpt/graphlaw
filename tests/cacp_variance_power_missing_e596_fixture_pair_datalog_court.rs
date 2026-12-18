//! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE596
//! VARIANCE_POWER_MISSING (P28-SIL v3.0;
//! rules/graphlaw/refusal_registry.toml row 0xE596, owner sjira,
//! status active — a RATIFIED row).
//! Lane D4I-RAIL6-4, DoD -4, aspect fixture-pair; all files in this lane are
//! NEW disjoint files (fixture pair + this court); no co-tenant file was
//! edited.
//!
//! Sibling surface (same cacp admission idiom): the fixture-pair aspect in
//! ~/sjira rules/cacp/*_red_witness.ttl / *_valid.ttl pairs feeding datalog
//! fixture courts; here the pair lives graphlaw-side under
//! tests/fixtures/cacp_e596_variance_power_missing/ because rules/cacp/ is
//! co-tenant property this lane must not touch.
//!
//! Family (0xE596 VARIANCE_POWER_MISSING): a contribution whose gift
//! instrument carries the variance-power clause and board attestation is
//! lawful; a contribution whose instrument lacks the clause, or lacks the
//! governing-board attestation of the clause, is refused.
//!
//!   Family D1 (0xE596): refuse_cacp_0xE596_variance_power_clause_missing(A) :-
//!     contribution(A), contributes_under(A, I),
//!     not instrument_has_variance_power_clause(I).
//!   Family D2 (0xE596): refuse_cacp_0xE596_variance_power_attestation_missing(A) :-
//!     contribution(A), contributes_under(A, I),
//!     not instrument_has_board_variance_attestation(I).
//!
//! D1 and D2 are negation-as-failure over EDB-only component predicates; the
//! pair distinguishes the two distinct missing-variance-power poisons so a
//! repair landing one component cannot mask the other.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs,
//! tests/cacp_irc_170f8_ack_incomplete_e594_fixture_pair_datalog_court.rs,
//! tests/genesis_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata`, the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the 0xE596 family (checked 2026-12-14); the rule text above is the
//! transcription source, and the fixture pair under
//! tests/fixtures/cacp_e596_variance_power_missing/ is the authored-surface
//! referent this court loads via include_str! with a drift guard. The
//! fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden. Documented rewrites (semantics-preserving, forced by the strictly
//! 3-ary `[s,p,o]` atom form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - variance-power presence is folded into the fact vocabulary:
//!   `instrument_has_variance_power_clause(I)` /
//!   `instrument_has_board_variance_attestation(I)` facts are injected ONLY
//!   when the instrument carries the component (guarded by the red-witness
//!   control, which never injects them for the poisoned instrument).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e596_variance_power_missing/cacp_variance_power_missing_valid.ttl");
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e596_variance_power_missing/cacp_variance_power_missing_red_witness.ttl"
);

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_0xE596_NO_CLAUSE: &str = "refuse_cacp_0xE596_variance_power_clause_missing";
const REFUSE_0xE596_NO_ATTEST: &str = "refuse_cacp_0xE596_variance_power_attestation_missing";

// Fixture constants (mirror the fixture pair's IRIs).
const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.21-activity-1\"";
const VALID_INS: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.1-instrument-1\"";
const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.21-activity-2\"";
const RED_INS: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.2-instrument-2\"";

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its contribution activity and instrument
    // carrying BOTH variance-power components.
    for token in [
        "99999.2.21-activity-1",
        "99999.6.1-instrument-1",
        "restricted_gift_instrument",
        "hasVariancePowerClause",
        "hasBoardVarianceAttestation",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the lawful-kind but variance-power-less
    // instrument and is labeled as the red witness of the pair.
    for token in [
        "99999.2.21-activity-2",
        "99999.6.2-instrument-2",
        "Red witness",
        "restricted_gift_instrument",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // The red witness must NOT carry the variance-power components (outside comments).
    let red_body: String = RED_WITNESS
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !red_body.contains("hasVariancePowerClause")
            && !red_body.contains("hasBoardVarianceAttestation"),
        "red witness instrument must lack variance power: no clause, no attestation"
    );
    // Pair invariant: the two witnesses name DIFFERENT activities and
    // DIFFERENT instruments — a pair collapsed to one witness is not a pair.
    assert_ne!(VALID_ACT, RED_ACT);
    assert_ne!(VALID_INS, RED_INS);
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

/// The 0xE596 program (dispatch naming, family order). Negated atoms target
/// EDB-only predicates, so stratification is lawful.
fn variance_power_missing_e596_rules() -> Vec<Value> {
    let a = "?a";
    let i = "?i";
    vec![
        // Family D1 (0xE596): refuse_cacp_0xE596_variance_power_clause_missing(A) :-
        //   contribution(A), contributes_under(A, I),
        //   not instrument_has_variance_power_clause(I).
        rule(
            pos(a, REFUSE_0xE596_NO_CLAUSE, "\"fired\""),
            vec![
                pos(a, "contribution", "\"yes\""),
                pos(a, "contributes_under", i),
                neg(i, "instrument_has_variance_power_clause", "\"yes\""),
            ],
        ),
        // Family D2 (0xE596): refuse_cacp_0xE596_variance_power_attestation_missing(A) :-
        //   contribution(A), contributes_under(A, I),
        //   not instrument_has_board_variance_attestation(I).
        rule(
            pos(a, REFUSE_0xE596_NO_ATTEST, "\"fired\""),
            vec![
                pos(a, "contribution", "\"yes\""),
                pos(a, "contributes_under", i),
                neg(i, "instrument_has_board_variance_attestation", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text =
        serde_json::to_string(&variance_power_missing_e596_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("instrument_has_variance_power_clause", "is", "edb-only"),
        pos(
            "instrument_has_board_variance_attestation",
            "is",
            "edb-only",
        ),
    ]
}

// ---- Stratification -------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_e596_program() {
    let r =
        call_json(&json!({"op": "datalog_strata", "rules": variance_power_missing_e596_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE596_NO_CLAUSE, REFUSE_0xE596_NO_ATTEST] {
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
    derive_with_rules(variance_power_missing_e596_rules(), facts)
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
    !fired(&resp, REFUSE_0xE596_NO_CLAUSE) && !fired(&resp, REFUSE_0xE596_NO_ATTEST)
}

// ---- Family D1: instrument missing the variance-power clause -------------------------

#[test]
fn d1_fires_iff_instrument_is_missing_the_variance_power_clause() {
    // Fired: the red witness shape — contribution over an instrument with no
    // variance-power clause fact -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "contribution", "\"yes\""),
            pos(RED_ACT, "contributes_under", RED_INS),
            // no instrument_has_variance_power_clause(RED_INS) — poison
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE596_NO_CLAUSE),
        "instrument without a variance-power clause must fire D1; derived: {}",
        fired_case
    );

    // Clean: the clause exists -> D1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "contribution", "\"yes\""),
            pos(RED_ACT, "contributes_under", RED_INS),
            pos(RED_INS, "instrument_has_variance_power_clause", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE596_NO_CLAUSE),
        "instrument carrying the clause must NOT fire D1"
    );

    // Mutant control: neutered body predicate must silence D1.
    assert!(
        neutered_silent(
            "contributes_under",
            vec![vec![
                pos(RED_ACT, "contribution", "\"yes\""),
                pos(RED_ACT, "contributes_under", RED_INS),
            ]],
        ),
        "neutered contributes_under must silence D1"
    );
}

// ---- Family D2: instrument missing the board variance attestation ---------------------

#[test]
fn d2_fires_iff_instrument_is_missing_the_board_variance_attestation() {
    // Fired: the red witness shape — contribution over an instrument with no
    // board attestation fact -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "contribution", "\"yes\""),
            pos(RED_ACT, "contributes_under", RED_INS),
            // no instrument_has_board_variance_attestation(RED_INS) — poison
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE596_NO_ATTEST),
        "instrument without a board variance attestation must fire D2; derived: {}",
        fired_case
    );

    // Clean: the attestation exists -> D2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "contribution", "\"yes\""),
            pos(RED_ACT, "contributes_under", RED_INS),
            pos(
                RED_INS,
                "instrument_has_board_variance_attestation",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE596_NO_ATTEST),
        "instrument carrying the attestation must NOT fire D2"
    );

    // Mutant controls: instrument_has_board_variance_attestation is negated
    // in D2, so neutering it flips D2 ON even when the attestation holds.
    let neutered_clean = derive_with_rules(
        neutered_rules("instrument_has_board_variance_attestation"),
        [
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "contribution", "\"yes\""),
                pos(RED_ACT, "contributes_under", RED_INS),
                pos(
                    RED_INS,
                    "instrument_has_board_variance_attestation",
                    "\"yes\"",
                ),
            ],
        ],
    );
    assert!(
        fired(&neutered_clean, REFUSE_0xE596_NO_ATTEST),
        "neutered instrument_has_board_variance_attestation must flip D2 ON even when attestation holds: {neutered_clean}"
    );
    assert!(
        neutered_silent(
            "contribution",
            vec![vec![
                pos(RED_ACT, "contribution", "\"yes\""),
                pos(RED_ACT, "contributes_under", RED_INS),
            ]]
        ),
        "neutered contribution must silence D2"
    );
}

// ---- Cross-family: fixture-pair poisons -------------------------------------------------

#[test]
fn fixture_pair_poisons_map_to_the_e596_families() {
    // Valid fixture (complete instrument): neither family fires.
    let lawful = derive([
        edb_marker_facts(),
        vec![
            pos(VALID_ACT, "contribution", "\"yes\""),
            pos(VALID_ACT, "contributes_under", VALID_INS),
            pos(VALID_INS, "instrument_has_variance_power_clause", "\"yes\""),
            pos(
                VALID_INS,
                "instrument_has_board_variance_attestation",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        !fired(&lawful, REFUSE_0xE596_NO_CLAUSE) && !fired(&lawful, REFUSE_0xE596_NO_ATTEST),
        "valid fixture must fire neither family"
    );

    // Red witness (lawful-kind instrument but no variance power): both
    // families fire — the poison is variance-power presence, NOT
    // instrument-kind or band membership (lawful restricted_gift_instrument
    // kind, so the sibling-pair poisons are silent by construction here).
    let red = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "contribution", "\"yes\""),
            pos(RED_ACT, "contributes_under", RED_INS),
        ],
    ]);
    assert!(
        fired(&red, REFUSE_0xE596_NO_CLAUSE),
        "red witness must fire D1 (no variance-power clause)"
    );
    assert!(
        fired(&red, REFUSE_0xE596_NO_ATTEST),
        "red witness must fire D2 (no board variance attestation)"
    );
}
