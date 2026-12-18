//! Court: CACP anonymity-zero-egress datalog family — the Vertical-2
//! non-custodial gate, datalog-rule aspect (lane D4I-RAIL7-2, DoD -4),
//! sibling to the non-501(c)(3)-recipient family
//! (tests/cacp_non_501c3_recipient_e591_datalog_court.rs, 0xE591) and the
//! fixture-pair aspect sibling
//! (tests/cacp_anonymity_zero_egress_e597_fixture_pair_datalog_court.rs)
//! under the same cacp admission idiom.
//!
//! Family code 0xE597 ANONYMITY_ZERO_EGRESS_BREACH — a RATIFIED registry row
//! (~/sjira/rules/graphlaw/refusal_registry.toml: owner sjira, status
//! "active", spec "P28-SIL v3.0", band 0xE591-0xE597 Sovereign Stewardship
//! CPA Verifier Refusals; ruling "operator ruling D-i ratified
//! 2026-12-13"). This band is active — no PROPOSED disclosure is required
//! and none is made. This lane authored NEW files only; the registry
//! (co-tenant owned) was NOT edited.
//!
//! Family text (dispatch naming, shared with the fixture-pair sibling):
//!
//!   Family D1 (0xE597): refuse_cacp_0xE597_egress_event_emitted(A) :-
//!     anonymity_flow(A), egress_event(A, E).
//!   Family D2 (0xE597): refuse_cacp_0xE597_zero_egress_commitment_missing(A) :-
//!     anonymity_flow(A), not zero_egress_commitment(A).
//!
//! Vertical-2 non-custodial semantics: under the zero-egress anonymity
//! firewall, ANY egress event from an anonymity flow is a breach (zero-egress,
//! not egress-with-consent) — D1 is a poison-presence join over the
//! egress-event edge. D2 carries the closure law: every anonymity flow must
//! carry its recorded zero-egress commitment as an EDB fact; a flow without
//! one fires. D1 and D2 distinguish the two distinct anonymity poisons so a
//! repair landing one component cannot mask the other. Negation in D2
//! targets an EDB-only predicate; the program stratifies above stratum 0.
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription referents (fail-honest): the rule text above is the
//! transcription source; the authored-surface fixture pair under
//! tests/fixtures/cacp_e597_anonymity_zero_egress/ is owned by the
//! fixture-pair sibling lane (D4I-RAIL7-4) and is NOT include_str!'d here —
//! this court's facts are inline, so this lane owns exactly one NEW file.
//! The fire-iff + clean + neutered-predicate mutant controls carry the
//! non-vacuity burden. Documented rewrites (same house rules as the sibling
//! courts, forced by the strictly 3-ary `[s,p,o]` atom form):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates
//!   (`zero_egress_commitment` has no defining clauses) — the genesis/cacp
//!   stratification idiom.
//! - zero-egress-commitment presence is folded into the fact vocabulary:
//!   `zero_egress_commitment(F)` facts are injected ONLY when the flow
//!   carries the recorded commitment.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE597_EGRESS: &str = "refuse_cacp_0xE597_egress_event_emitted";
const REFUSE_0xE597_NO_COMMIT: &str = "refuse_cacp_0xE597_zero_egress_commitment_missing";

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

/// The anonymity-zero-egress program (dispatch text, family order). The
/// negated atom in D2 targets an EDB-only predicate, so stratification is
/// lawful.
fn anonymity_zero_egress_rules() -> Vec<Value> {
    vec![
        // Family D1 (0xE597): refuse_cacp_0xE597_egress_event_emitted(A) :-
        //   anonymity_flow(A), egress_event(A, E).
        rule(
            pos("?a", REFUSE_0xE597_EGRESS, "\"fired\""),
            vec![
                pos("?a", "anonymity_flow", "\"yes\""),
                pos("?a", "egress_event", "?e"),
            ],
        ),
        // Family D2 (0xE597):
        //   refuse_cacp_0xE597_zero_egress_commitment_missing(A) :-
        //     anonymity_flow(A), not zero_egress_commitment(A).
        rule(
            pos("?a", REFUSE_0xE597_NO_COMMIT, "\"fired\""),
            vec![
                pos("?a", "anonymity_flow", "\"yes\""),
                neg("?a", "zero_egress_commitment", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&anonymity_zero_egress_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicate is enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![pos("zero_egress_commitment", "is", "edb-only")]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_anonymity_zero_egress_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": anonymity_zero_egress_rules()}));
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
    derive_with_rules(anonymity_zero_egress_rules(), facts)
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
/// vacuous negation-as-failure or a vacuous presence join.
fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, REFUSE_0xE597_EGRESS) && !fired(&resp, REFUSE_0xE597_NO_COMMIT)
}

// ---- Family D1: any egress event from an anonymity flow is a breach -----------------

/// Facts for the FIRED case: anonymity flow f1 emitting egress event e1.
fn fired_egress_facts() -> Vec<Value> {
    vec![
        pos("f1", "anonymity_flow", "\"yes\""),
        pos("f1", "egress_event", "\"e1\""),
    ]
}

#[test]
fn d1_fires_iff_an_anonymity_flow_emits_an_egress_event() {
    // Fired case: f1 emits e1 -> the presence join fires.
    let fired_case = derive([edb_marker_facts(), fired_egress_facts()]);
    assert!(
        fired(&fired_case, REFUSE_0xE597_EGRESS),
        "an anonymity flow emitting an egress event must fire D1; derived: {}",
        fired_case
    );

    // Clean: the same flow with NO egress event -> D1 must NOT fire
    // (zero-egress with the commitment recorded is lawful; the commitment
    // side is D2's business, not D1's).
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("f1", "anonymity_flow", "\"yes\""),
            pos("f1", "zero_egress_commitment", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE597_EGRESS),
        "an anonymity flow with zero egress events must NOT fire D1"
    );

    // JOIN leg: the egress edge binds PER FLOW — f2's egress does not
    // launder f1, and f1's commitment does not launder f2's egress.
    let other_flow = derive([
        edb_marker_facts(),
        vec![
            pos("f1", "anonymity_flow", "\"yes\""),
            pos("f2", "anonymity_flow", "\"yes\""),
            pos("f2", "egress_event", "\"e2\""),
            pos("f1", "zero_egress_commitment", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&other_flow, REFUSE_0xE597_EGRESS),
        "f2's egress event must fire D1 against f2 regardless of f1's commitment"
    );

    // Non-anonymity payloads never fire (the flow-kind gate is the join's
    // first leg, not a universal egress ban — non-anonymity flows are not
    // this band's subject).
    let non_anonymity = derive([
        edb_marker_facts(),
        vec![
            pos("f3", "custodial_flow", "\"yes\""),
            pos("f3", "egress_event", "\"e3\""),
        ],
    ]);
    assert!(
        !fired(&non_anonymity, REFUSE_0xE597_EGRESS)
            && !fired(&non_anonymity, REFUSE_0xE597_NO_COMMIT),
        "non-anonymity flows are outside the 0xE597 band and must NOT fire"
    );

    // Mutant control: neutered `egress_event` must silence D1 even with the
    // refusing facts present (the presence join is NOT vacuous).
    assert!(
        !fired(
            &derive_with_rules(
                neutered_rules("egress_event"),
                vec![edb_marker_facts(), fired_egress_facts()],
            ),
            REFUSE_0xE597_EGRESS,
        ),
        "neutered egress_event predicate must silence D1"
    );
    // Mutant control: neutered `anonymity_flow` (the kind gate) must also
    // silence both families on the same facts.
    assert!(
        neutered_silent(
            "anonymity_flow",
            vec![edb_marker_facts(), fired_egress_facts()]
        ),
        "neutered anonymity_flow kind gate must silence D1"
    );
}

// ---- Family D2: 0xE597 commitment closure ------------------------------------

#[test]
fn d2_fires_iff_an_anonymity_flow_lacks_its_zero_egress_commitment() {
    // Fired: an anonymity flow with no zero_egress_commitment fact anywhere
    // -> NAF over the EDB-only enumeration fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("f2", "anonymity_flow", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE597_NO_COMMIT),
        "an anonymity flow with no recorded zero-egress commitment must fire D2; derived: {}",
        fired_case
    );

    // Clean: the flow carries its commitment -> D2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("f2", "anonymity_flow", "\"yes\""),
            pos("f2", "zero_egress_commitment", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE597_NO_COMMIT),
        "an anonymity flow with a recorded zero-egress commitment must NOT fire D2"
    );

    // Per-flow closure: f1's commitment does not cover f2.
    let other_flow = derive([
        edb_marker_facts(),
        vec![
            pos("f2", "anonymity_flow", "\"yes\""),
            pos("f1", "zero_egress_commitment", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&other_flow, REFUSE_0xE597_NO_COMMIT),
        "another flow's zero-egress commitment must NOT satisfy f2's closure"
    );

    // Red-witness shape (the fixture-pair sibling's poison): commitment
    // MISSING and egress PRESENT — both families fire on the same flow.
    let red = derive([edb_marker_facts(), fired_egress_facts()]);
    assert!(
        fired(&red, REFUSE_0xE597_EGRESS) && fired(&red, REFUSE_0xE597_NO_COMMIT),
        "the red-witness shape (egress present, commitment missing) must fire BOTH families"
    );

    // Mutant control: neutered `zero_egress_commitment` renames the
    // predicate in BOTH the negation and the clean-case fact, so the clean
    // case still satisfies its (renamed) negation — proving instead that a
    // neutered `anonymity_flow` kind gate silences D2 on the same facts.
    assert!(
        neutered_silent(
            "anonymity_flow",
            vec![
                edb_marker_facts(),
                vec![pos("f2", "anonymity_flow", "\"yes\"")],
            ]
        ),
        "neutered anonymity_flow must silence D2"
    );
}
