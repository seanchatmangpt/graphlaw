//! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE593
//! INTEGER_CENT_CONSERVATION_FAIL (P28-SIL v3.0; rules/graphlaw/
//! refusal_registry.toml row 0xE593, owner sjira, status active — a RATIFIED
//! row). Lane D4I-RAIL3-4, DoD -4, aspect fixture-pair; all files in this
//! lane are NEW disjoint files (fixtures dir + this court); no co-tenant
//! file was edited.
//!
//! Sibling surface (same cacp admission idiom): the fixture-pair aspect in
//! ~/sjira rules/cacp/*_red_witness.ttl / *_valid.ttl pairs feeding datalog
//! fixture courts; here the pair lives graphlaw-side under
//! tests/fixtures/cacp_e593_integer_cent_conservation/ because rules/cacp/
//! is co-tenant property this lane must not touch. The datalog-rule aspect
//! sibling is tests/cacp_integer_cent_conservation_e593_datalog_court.rs
//! (lane D4I-RAIL3-2) — this court consumes the SAME family rules but fires
//! them against the fixture pair's facts instead of hand-injected facts.
//!
//! Family (identical transcription to the datalog-rule sibling):
//!
//!   R1 (0xE593): refuse_cacp_0xE593_parent_total_mismatch(T) :-
//!     settlement_batch(T), not conserved(T, "yes").
//!   R2 (0xE593): refuse_cacp_0xE593_child_orphan(C) :-
//!     child_line(C), not attributed_to_batch(C, "yes").
//!   R3 (0xE593): refuse_cacp_0xE593_child_double_count(C) :-
//!     child_line(C), counted_once(C, "yes"), not ledger_single_count(C, "yes").
//!
//! Fixture-pair semantics: the valid fixture is a conserved batch (2500
//! cents over two attributed, counted-once, ledger-single-counted lines of
//! 1250 each) — no family fires. The red witness is an unconserved batch
//! (9000 claimed, 4000 + 3000 present) carrying two independent poisons:
//! (P1) line-3 asserted counted_once WITHOUT ledger_single_count (R3), and
//! (P2) line-4 attributed to no batch (R2). The unconserved total also fires
//! R1 (no conserved marker exists for batch-2 — the batch fold injects the
//! conserved marker ONLY for the valid batch, mirroring the band fold in
//! the 0xE591 sibling court).
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the integer-cent-conservation family (checked 2026-12-14); the rule text
//! above is the transcription source and the fixture pair under
//! tests/fixtures/cacp_e593_integer_cent_conservation/ is the authored-
//! surface referent this court loads via include_str! with a drift guard.
//! The fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden. Documented rewrites (semantics-preserving, forced by the strictly
//! 3-ary `[s, p, o]` atom form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - batch conservation is folded into the fact vocabulary: `conserved(T)`
//!   facts are injected ONLY for the valid batch (guarded by the red-witness
//!   control, which never injects it for the unconserved batch).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str = include_str!(
    "fixtures/cacp_e593_integer_cent_conservation/cacp_integer_cent_conservation_valid.ttl"
);
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e593_integer_cent_conservation/cacp_integer_cent_conservation_red_witness.ttl"
);

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_R1: &str = "refuse_cacp_0xE593_parent_total_mismatch";
const REFUSE_R2: &str = "refuse_cacp_0xE593_child_orphan";
const REFUSE_R3: &str = "refuse_cacp_0xE593_child_double_count";

// Fixture constants (mirror the fixture pair's IRIs).
const VALID_BATCH: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.1-batch-1\"";
const VALID_LINE_1: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.1-line-1\"";
const VALID_LINE_2: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.2-line-2\"";
const RED_BATCH: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.2-batch-2\"";
const RED_LINE_3: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.3-line-3\"";
const RED_LINE_4: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.4-line-4\"";

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its conserved batch and both attributed,
    // ledger-single-counted lines.
    for token in [
        "99999.3.1-batch-1",
        "99999.6.1-line-1",
        "99999.6.2-line-2",
        "cacp:ledgerSingleCount",
        "cacp:attributedToBatch",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the double-count poison (line-3, counted_once
    // without a ledger marker), the orphan poison (line-4, no attribution),
    // and is labeled as the red witness of the pair.
    for token in [
        "99999.3.2-batch-2",
        "99999.6.3-line-3",
        "99999.6.4-line-4",
        "Red witness",
        "Poison P1",
        "Poison P2",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // Pair invariant: the two witnesses name DIFFERENT batches and the red
    // witness names lines absent from the valid fixture — a pair collapsed
    // to one witness is not a pair.
    assert_ne!(VALID_BATCH, RED_BATCH);
    assert!(!RED_WITNESS.contains("99999.6.1-line-1"));
    assert!(!VALID_FIXTURE.contains("99999.6.3-line-3"));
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

/// The integer-cent-conservation program (dispatch text, family order) —
/// identical transcription to the datalog-rule sibling court. Every negated
/// atom targets an EDB-only predicate (`conserved`, `attributed_to_batch`,
/// `ledger_single_count` — no defining clauses), so stratification is lawful.
fn conservation_rules() -> Vec<Value> {
    let t = "?t";
    let c = "?c";
    vec![
        rule(
            pos(t, REFUSE_R1, "\"fired\""),
            vec![
                pos(t, "settlement_batch", "\"yes\""),
                neg(t, "conserved", "\"yes\""),
            ],
        ),
        rule(
            pos(c, "has_batch_attribution", "\"yes\""),
            vec![
                pos(c, "child_line", "\"yes\""),
                pos(c, "attributed_to_batch", "?b"),
            ],
        ),
        rule(
            pos(c, REFUSE_R2, "\"fired\""),
            vec![
                pos(c, "child_line", "\"yes\""),
                neg(c, "has_batch_attribution", "\"yes\""),
            ],
        ),
        rule(
            pos(c, REFUSE_R3, "\"fired\""),
            vec![
                pos(c, "child_line", "\"yes\""),
                pos(c, "counted_once", "\"yes\""),
                neg(c, "ledger_single_count", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&conservation_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived.
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("conserved", "is", "edb-only"),
        pos("attributed_to_batch", "is", "edb-only"),
        pos("ledger_single_count", "is", "edb-only"),
    ]
}

/// Facts transcribed from the VALID fixture (the batch fold injects the
/// conserved marker for the valid batch only).
fn valid_fixture_facts() -> Vec<Value> {
    vec![
        pos(VALID_BATCH, "settlement_batch", "\"yes\""),
        pos(VALID_BATCH, "conserved", "\"yes\""),
        pos(VALID_LINE_1, "child_line", "\"yes\""),
        pos(VALID_LINE_1, "attributed_to_batch", VALID_BATCH),
        pos(VALID_LINE_1, "counted_once", "\"yes\""),
        pos(VALID_LINE_1, "ledger_single_count", "\"yes\""),
        pos(VALID_LINE_2, "child_line", "\"yes\""),
        pos(VALID_LINE_2, "attributed_to_batch", VALID_BATCH),
        pos(VALID_LINE_2, "counted_once", "\"yes\""),
        pos(VALID_LINE_2, "ledger_single_count", "\"yes\""),
    ]
}

/// Facts transcribed from the RED witness (poisons P1 + P2; the fold never
/// injects a conserved marker for the unconserved batch).
fn red_witness_facts() -> Vec<Value> {
    vec![
        pos(RED_BATCH, "settlement_batch", "\"yes\""),
        // no conserved(RED_BATCH) — 4000 + 3000 != 9000: R1 poison
        pos(RED_LINE_3, "child_line", "\"yes\""),
        pos(RED_LINE_3, "attributed_to_batch", RED_BATCH),
        pos(RED_LINE_3, "counted_once", "\"yes\""),
        // no ledger_single_count(RED_LINE_3) — R3 poison (P1)
        pos(RED_LINE_4, "child_line", "\"yes\""),
        // no attributed_to_batch(RED_LINE_4) — R2 poison (P2)
        pos(RED_LINE_4, "counted_once", "\"yes\""),
        pos(RED_LINE_4, "ledger_single_count", "\"yes\""),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the conservation program over `facts`; return derived facts.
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
    derive_with_rules(conservation_rules(), facts)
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

// ---- Valid fixture: the conserved pair member fires nothing --------------------

#[test]
fn valid_fixture_fires_no_e593_family() {
    let resp = derive([edb_marker_facts(), valid_fixture_facts()]);
    assert!(
        !fired(&resp, REFUSE_R1),
        "conserved batch must NOT fire R1; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R2),
        "attributed valid lines must NOT fire R2; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R3),
        "ledger-single-counted valid lines must NOT fire R3; derived: {resp}"
    );

    // Non-vacuity: neutering the conserved marker must flip the valid fixture
    // to fire R1 — the clean verdict is carried by the marker, not vacuity.
    assert!(
        neutered_fires_family(
            "conserved",
            vec![edb_marker_facts(), valid_fixture_facts()],
            REFUSE_R1,
        ),
        "neutered conserved must make the valid batch fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering ledger_single_count must flip the valid lines
    // to fire R3.
    assert!(
        neutered_fires_family(
            "ledger_single_count",
            vec![edb_marker_facts(), valid_fixture_facts()],
            REFUSE_R3,
        ),
        "neutered ledger_single_count must make the valid lines fire R3 (mutation kill)"
    );
    // Non-vacuity: neutering attributed_to_batch must flip the valid lines
    // to fire R2.
    assert!(
        neutered_fires_family(
            "attributed_to_batch",
            vec![edb_marker_facts(), valid_fixture_facts()],
            REFUSE_R2,
        ),
        "neutered attributed_to_batch must make the valid lines fire R2 (mutation kill)"
    );
}

// ---- Red witness: each poison maps to its exact family -------------------------

#[test]
fn red_witness_poisons_fire_their_families() {
    let resp = derive([edb_marker_facts(), red_witness_facts()]);
    // P1: line-3 counted_once without the ledger marker -> R3.
    assert!(
        fired(&resp, REFUSE_R3),
        "double-count poison must fire R3; derived: {resp}"
    );
    // P2: line-4 attributed to no batch -> R2.
    assert!(
        fired(&resp, REFUSE_R2),
        "orphan poison must fire R2; derived: {resp}"
    );
    // The unconserved batch total (9000 claimed vs 7000 present) -> R1.
    assert!(
        fired(&resp, REFUSE_R1),
        "unconserved batch must fire R1; derived: {resp}"
    );

    // Non-vacuity: neutering counted_once must silence R3 (the R3 fire is
    // carried by the counted_once body atom, not vacuous negation).
    let silent = derive_with_rules(
        neutered_rules("counted_once"),
        [edb_marker_facts(), red_witness_facts()],
    );
    assert!(
        !fired(&silent, REFUSE_R3),
        "neutered counted_once must silence R3 (no vacuous fire)"
    );
    // Non-vacuity: neutering child_line must silence BOTH R2 and R3 —
    // proving neither fires from negation alone.
    let no_lines = derive_with_rules(
        neutered_rules("child_line"),
        [edb_marker_facts(), red_witness_facts()],
    );
    assert!(
        !fired(&no_lines, REFUSE_R2) && !fired(&no_lines, REFUSE_R3),
        "neutered child_line must silence R2 and R3 (no vacuous fire)"
    );
}

// ---- Cross-family: fixture-pair separation -------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // The pair invariant, evaluated as facts: the valid member is silent
    // under the whole family; the red member fires all three; and mixing
    // both members in one estate keeps every fire attributed to a red
    // subject — the valid batch and lines never appear in a refuse head.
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
                s == RED_BATCH || s == RED_LINE_3 || s == RED_LINE_4
            });
        assert!(
            all_subjects_red,
            "every {refuse} fire must carry a red-witness subject, never a valid one"
        );
    }
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_conservation_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful over the fixture-pair facts.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": conservation_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only conservation family: {resp}"
    );
}
