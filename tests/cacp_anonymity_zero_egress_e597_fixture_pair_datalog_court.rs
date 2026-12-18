//! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE597
//! ANONYMITY_ZERO_EGRESS_BREACH (P28-SIL v3.0;
//! rules/graphlaw/refusal_registry.toml row 0xE597, owner sjira,
//! status active — a RATIFIED row).
//! Lane D4I-RAIL7-4, DoD -4, aspect fixture-pair; all files in this lane are
//! NEW disjoint files (fixture pair + this court); no co-tenant file was
//! edited.
//!
//! Sibling surface (same cacp admission idiom): the fixture-pair aspect in
//! ~/sjira rules/cacp/*_red_witness.ttl / *_valid.ttl pairs feeding datalog
//! fixture courts; here the pair lives graphlaw-side under
//! tests/fixtures/cacp_e597_anonymity_zero_egress/ because rules/cacp/ is
//! co-tenant property this lane must not touch.
//!
//! Family (0xE597 ANONYMITY_ZERO_EGRESS_BREACH): an anonymity flow under the
//! zero-egress anonymity firewall that emits ANY egress event is a breach;
//! an anonymity flow that lacks its recorded zero-egress commitment is also
//! a breach. A flow with the commitment recorded and zero egress events is
//! lawful.
//!
//!   Family D1 (0xE597): refuse_cacp_0xE597_egress_event_emitted(A) :-
//!     anonymity_flow(A), egress_event(A, E).
//!   Family D2 (0xE597): refuse_cacp_0xE597_zero_egress_commitment_missing(A) :-
//!     anonymity_flow(A), not zero_egress_commitment(A).
//!
//! D1 is a poison-presence join over the egress-event edge; D2 is
//! negation-as-failure over an EDB-only component predicate. The pair
//! distinguishes the two distinct anonymity poisons so a repair landing one
//! component cannot mask the other.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs,
//! tests/cacp_variance_power_missing_e596_fixture_pair_datalog_court.rs,
//! tests/genesis_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata`, the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the 0xE597 family (checked 2026-12-14); the rule text above is the
//! transcription source, and the fixture pair under
//! tests/fixtures/cacp_e597_anonymity_zero_egress/ is the authored-surface
//! referent this court loads via include_str! with a drift guard. The
//! fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden. Documented rewrites (semantics-preserving, forced by the strictly
//! 3-ary `[s,p,o]` atom form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - zero-egress-commitment presence is folded into the fact vocabulary:
//!   `zero_egress_commitment(A)` facts are injected ONLY when the flow
//!   carries the recorded commitment (guarded by the red-witness control,
//!   which never injects it for the poisoned flow).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e597_anonymity_zero_egress/cacp_anonymity_zero_egress_valid.ttl");
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e597_anonymity_zero_egress/cacp_anonymity_zero_egress_red_witness.ttl"
);

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_0xE597_EGRESS: &str = "refuse_cacp_0xE597_egress_event_emitted";
const REFUSE_0xE597_NO_COMMIT: &str = "refuse_cacp_0xE597_zero_egress_commitment_missing";

// Fixture constants (mirror the fixture pair's IRIs).
const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.23-activity-1\"";
const VALID_FLOW: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.1-flow-1\"";
const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.23-activity-2\"";
const RED_FLOW: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.2-flow-2\"";
const RED_EGRESS: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.1-egress-1\"";

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its anonymity activity and flow carrying the
    // recorded zero-egress commitment, and emits NO egress entity.
    for token in [
        "99999.2.23-activity-1",
        "99999.7.1-flow-1",
        "anonymityFlow",
        "zeroEgressCommitment",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    assert!(
        !VALID_FIXTURE.contains("egressEventOf"),
        "valid fixture must carry zero egress events (zero-egress, not egress-with-consent)"
    );
    // The red witness names the lawful-kind flow, its egress entity, and is
    // labeled as the red witness of the pair.
    for token in [
        "99999.2.23-activity-2",
        "99999.7.2-flow-2",
        "99999.8.1-egress-1",
        "egressEventOf",
        "Red witness",
        "anonymityFlow",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // The red witness flow must NOT carry the zero-egress commitment (ignore comments).
    let red_code: String = RED_WITNESS
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !red_code.contains("zeroEgressCommitment"),
        "red witness flow must lack its zero-egress commitment"
    );
    // Pair invariant: the two witnesses name DIFFERENT activities and
    // DIFFERENT flows — a pair collapsed to one witness is not a pair.
    assert_ne!(VALID_ACT, RED_ACT);
    assert_ne!(VALID_FLOW, RED_FLOW);
    let _ = RED_EGRESS;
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

/// The 0xE597 program (dispatch naming, family order). D2's negated atom
/// targets an EDB-only predicate, so stratification is lawful.
fn anonymity_zero_egress_e597_rules() -> Vec<Value> {
    let a = "?a";
    let e = "?e";
    vec![
        // Family D1 (0xE597): refuse_cacp_0xE597_egress_event_emitted(A) :-
        //   anonymity_flow(A), egress_event(A, E).
        rule(
            pos(a, REFUSE_0xE597_EGRESS, "\"fired\""),
            vec![
                pos(a, "anonymity_flow", "\"yes\""),
                pos(a, "egress_event", e),
            ],
        ),
        // Family D2 (0xE597): refuse_cacp_0xE597_zero_egress_commitment_missing(A) :-
        //   anonymity_flow(A), not zero_egress_commitment(A).
        rule(
            pos(a, REFUSE_0xE597_NO_COMMIT, "\"fired\""),
            vec![
                pos(a, "anonymity_flow", "\"yes\""),
                neg(a, "zero_egress_commitment", "\"recorded\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&anonymity_zero_egress_e597_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicate is enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![pos("zero_egress_commitment", "is", "edb-only")]
}

// ---- Stratification -------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_e597_program() {
    let r =
        call_json(&json!({"op": "datalog_strata", "rules": anonymity_zero_egress_e597_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE597_EGRESS, REFUSE_0xE597_NO_COMMIT] {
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
    derive_with_rules(anonymity_zero_egress_e597_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// With a body predicate neutered, the SAME injected facts must NOT fire the
/// targeted refuse head — proving the family's fire is carried by the
/// transcribed body, not by vacuous negation-as-failure.
fn neutered_silent(predicate: &str, refuse: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, refuse)
}

// ---- Family D1: egress event emitted from the anonymity flow -------------------------

#[test]
fn d1_fires_iff_an_egress_event_is_emitted() {
    // Fired: the red witness shape — an anonymity flow with an egress-event
    // edge -> the zero-egress firewall fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "anonymity_flow", "\"yes\""),
            pos(RED_ACT, "egress_event", RED_EGRESS),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE597_EGRESS),
        "an egress event from an anonymity flow must fire D1; derived: {}",
        fired_case
    );

    // Clean: no egress event -> D1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![pos(RED_ACT, "anonymity_flow", "\"yes\"")],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE597_EGRESS),
        "a flow with zero egress events must NOT fire D1"
    );

    // Mutant control: neutered body predicates must silence D1.
    assert!(
        neutered_silent(
            "egress_event",
            REFUSE_0xE597_EGRESS,
            vec![vec![
                pos(RED_ACT, "anonymity_flow", "\"yes\""),
                pos(RED_ACT, "egress_event", RED_EGRESS),
            ]],
        ),
        "neutered egress_event must silence D1"
    );
    assert!(
        neutered_silent(
            "anonymity_flow",
            REFUSE_0xE597_EGRESS,
            vec![vec![
                pos(RED_ACT, "anonymity_flow", "\"yes\""),
                pos(RED_ACT, "egress_event", RED_EGRESS),
            ]],
        ),
        "neutered anonymity_flow must silence D1"
    );
}

// ---- Family D2: zero-egress commitment missing ---------------------------------------

#[test]
fn d2_fires_iff_the_zero_egress_commitment_is_missing() {
    // Fired: the red witness shape — an anonymity flow with no recorded
    // commitment -> NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos(RED_ACT, "anonymity_flow", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE597_NO_COMMIT),
        "a flow without a recorded zero-egress commitment must fire D2; derived: {}",
        fired_case
    );

    // Clean: the commitment is recorded -> D2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "anonymity_flow", "\"yes\""),
            pos(RED_ACT, "zero_egress_commitment", "\"recorded\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE597_NO_COMMIT),
        "a flow carrying its recorded commitment must NOT fire D2"
    );

    // Mutant controls:
    // - Neutering the negated predicate `zero_egress_commitment` renames it
    //   to `zero_egress_commitment_NEUTERED`, making `not ..._NEUTERED` always
    //   true, so D2 flips ON even when the commitment IS recorded.
    let flipped = derive_with_rules(
        neutered_rules("zero_egress_commitment"),
        [
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "anonymity_flow", "\"yes\""),
                pos(RED_ACT, "zero_egress_commitment", "\"recorded\""),
            ],
        ],
    );
    assert!(
        fired(&flipped, REFUSE_0xE597_NO_COMMIT),
        "neutered zero_egress_commitment must flip D2 ON even with commitment recorded"
    );
    // - Neutering the positive join predicate `anonymity_flow` silences D2.
    assert!(
        neutered_silent(
            "anonymity_flow",
            REFUSE_0xE597_NO_COMMIT,
            vec![vec![pos(RED_ACT, "anonymity_flow", "\"yes\"")]]
        ),
        "neutered anonymity_flow must silence D2"
    );
}

// ---- Cross-family: fixture-pair poisons -------------------------------------------------

#[test]
fn fixture_pair_poisons_map_to_the_e597_families() {
    // Valid fixture (recorded commitment, zero egress): neither family fires.
    let lawful = derive([
        edb_marker_facts(),
        vec![
            pos(VALID_ACT, "anonymity_flow", "\"yes\""),
            pos(VALID_ACT, "zero_egress_commitment", "\"recorded\""),
            pos(VALID_FLOW, "anonymity_flow", "\"yes\""),
            pos(VALID_FLOW, "zero_egress_commitment", "\"recorded\""),
        ],
    ]);
    assert!(
        !fired(&lawful, REFUSE_0xE597_EGRESS) && !fired(&lawful, REFUSE_0xE597_NO_COMMIT),
        "valid fixture must fire neither family"
    );

    // Red witness (lawful-kind flow, egress event present, no commitment):
    // both families fire — the poison is egress presence and commitment
    // absence, NOT flow-kind or band membership.
    let red = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "anonymity_flow", "\"yes\""),
            pos(RED_ACT, "egress_event", RED_EGRESS),
        ],
    ]);
    assert!(
        fired(&red, REFUSE_0xE597_EGRESS),
        "red witness must fire D1 (egress event emitted)"
    );
    assert!(
        fired(&red, REFUSE_0xE597_NO_COMMIT),
        "red witness must fire D2 (zero-egress commitment missing)"
    );
}
