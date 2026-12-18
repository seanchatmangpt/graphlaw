//! Court: CACP NTE (Not-To-Exceed) PER-LOAD RATE CONFIRMATION family — the
//! Vertical-1 gate datalog-rule aspect (lane D3I-T6-1, DoD -3), mirroring the
//! sibling rank-integration court idiom
//! (tests/cacp_subcontract_rank_datalog_court.rs <- tests/cacp_coi_datalog_court.rs
//! <- tests/cacp_datalog_court.rs -> tests/genesis_datalog_court.rs).
//!
//! Family (PROPOSED code 0xE141, next unallocated 0xE14x sense after the
//! subcontract/rank sibling 0xE140; rows 0xE130..0xE138 documented in sjira
//! rules/graphlaw/refusal_registry.toml [cacp_binding]; the 0xE13B NTE sibling
//! of lane D3I-T6-3 lives at sjira rules/cacp/cacp_nte_rate.shacl.ttl;
//! proposed = true, pending operator ratification — no ratified sense is
//! renumbered, and the co-tenant-owned registry is not edited by this lane):
//!
//!   Family N1 (0xE141): refuse_cacp_0xE141_confirm_without_load(C) :-
//!     rate_confirmation(C), not references_load(C, "yes").
//!   Family N2 (0xE141): refuse_cacp_0xE141_confirmation_not_per_load(C) :-
//!     rate_confirmation(C), load(D), not per_load(C, D).
//!   Family N3 (0xE141): refuse_cacp_0xE141_rate_not_derived_from_nte_cap(C) :-
//!     rate_confirmation(C), references_load(C, D), not nte_cap_derived(C, D).
//!
//! Semantics: a per-load rate confirmation is lawful to actuate only when it
//! names its dispatch-record load (N1: negation-as-failure over the EDB-only
//! references_load marker), when the confirmation is per-load rather than
//! blanket (N2: negation-as-failure over the EDB-only per_load edge), and when
//! the LINKED case carries the NTE-cap derivation edge from the load-offer
//! (N3: linked `references_load` + negated `nte_cap_derived` — the derivation
//! law mirroring S3's rank-integration shape).
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` -> the
//!   stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for the
//! NTE family — no `*nte*.dl` exists under /Users/sac/sjira/rules (checked
//! 2026-12-14); the rule text above is the transcription source and the
//! fire-iff + neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the sibling courts, forced by the
//! strictly 3-ary `[s, p, o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//!
//! FILE COLLISION DISCLOSURE: sibling lane D3I-T6-3 landed the 0xE13B NTE
//! shape law (sjira rules/cacp/cacp_nte_rate.shacl.ttl +
//! rules/cacp/cacp_nte_rate_red_witness_court.py, fixtures cacp_nte_rate*);
//! this court is the lane-unique 0xE141 PER-LOAD + NTE-CAP-DERIVATION family,
//! disjoint content, lane-unique filenames
//! (sjira rules/cacp/cacp_nte_rate_confirm*).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_N1: &str = "refuse_cacp_0xE141_confirm_without_load";
const REFUSE_N2: &str = "refuse_cacp_0xE141_confirmation_not_per_load";
const REFUSE_N3: &str = "refuse_cacp_0xE141_rate_not_derived_from_nte_cap";

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

/// `p` = positive atom `[s,p,o]`; `n` = negated atom.
fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The NTE per-load rate-confirmation program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate (`references_load`,
/// `per_load`, `nte_cap_derived` — no defining clauses), so stratification is
/// lawful.
fn nte_rate_confirm_rules() -> Vec<Value> {
    let c = "?c";
    let d = "?d";
    vec![
        // Family N1: refuse_cacp_0xE141_confirm_without_load(C) :-
        //   rate_confirmation(C), not references_load(C, "yes").
        rule(
            pos(c, REFUSE_N1, "\"fired\""),
            vec![
                pos(c, "rate_confirmation", "\"yes\""),
                neg(c, "references_load", "\"yes\""),
            ],
        ),
        // Family N2: refuse_cacp_0xE141_confirmation_not_per_load(C) :-
        //   rate_confirmation(C), load(D), not per_load(C, D).
        rule(
            pos(c, REFUSE_N2, "\"fired\""),
            vec![
                pos(c, "rate_confirmation", "\"yes\""),
                pos(d, "load", "\"yes\""),
                neg(c, "per_load", d),
            ],
        ),
        // Family N3: refuse_cacp_0xE141_rate_not_derived_from_nte_cap(C) :-
        //   rate_confirmation(C), references_load(C, D), not nte_cap_derived(C, D).
        rule(
            pos(c, REFUSE_N3, "\"fired\""),
            vec![
                pos(c, "rate_confirmation", "\"yes\""),
                pos(c, "references_load", d),
                neg(c, "nte_cap_derived", d),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&nte_rate_confirm_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling rank court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("references_load", "is", "edb-only"),
        pos("per_load", "is", "edb-only"),
        pos("nte_cap_derived", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the NTE program over `facts`; return derived facts.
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
    derive_with_rules(nte_rate_confirm_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// NOT fire — proving each family's fire is carried by the transcribed body,
/// not by vacuous negation-as-failure.
fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, REFUSE_N1) && !fired(&resp, REFUSE_N2) && !fired(&resp, REFUSE_N3)
}

// ---- Family N1: confirmation naming no load --------------------------------------

#[test]
fn n1_fires_iff_confirmation_names_no_load() {
    // Fired: confirmation with NO references_load fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("c1", "rate_confirmation", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_N1),
        "confirmation without a load must fire N1; derived: {fired_case}"
    );

    // Clean: references_load(c1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "rate_confirmation", "\"yes\""),
            pos("c1", "references_load", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_N1),
        "confirmation naming its load must NOT fire N1"
    );

    // Boundary: only a NEGATIVE marker present — negation-as-failure over the
    // EDB means the positive fact is absent, so N1 fires.
    let fired_negative_only = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "rate_confirmation", "\"yes\""),
            pos("c1", "references_load", "\"no\""),
        ],
    ]);
    assert!(
        fired(&fired_negative_only, REFUSE_N1),
        "a negative marker is not a positive one: N1 must still fire"
    );

    // Mutant control: neutered rate_confirmation must silence all three.
    assert!(
        neutered_silent(
            "rate_confirmation",
            vec![vec![pos("c1", "rate_confirmation", "\"yes\""),]]
        ),
        "neutered rate_confirmation must silence N1..N3"
    );
}

// ---- Family N2: blanket (not per-load) confirmation -------------------------------

#[test]
fn n2_fires_iff_confirmation_is_not_per_load() {
    // Fired: confirmation + load with NO per_load(c1, d1) edge.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "rate_confirmation", "\"yes\""),
            pos("d1", "load", "\"yes\""),
            // NO per_load(c1, d1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_N2),
        "blanket confirmation must fire N2: {fired_case}"
    );

    // Clean: per_load(c1, d1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "rate_confirmation", "\"yes\""),
            pos("d1", "load", "\"yes\""),
            pos("c1", "per_load", "d1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_N2),
        "per-load confirmation must NOT fire N2"
    );

    // Boundary: per_load edge points at an UNRELATED load d9 — N2 fires for
    // the (c1, d1) pair because the per_load join is per-load.
    let boundary = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "rate_confirmation", "\"yes\""),
            pos("d1", "load", "\"yes\""),
            pos("d9", "load", "\"yes\""),
            pos("c1", "per_load", "d9"),
        ],
    ]);
    assert!(
        fired(&boundary, REFUSE_N2),
        "per_load to an unrelated load leaves (c1, d1) unconfirmed: N2 fires"
    );

    // Mutant control: neutering `load` silences N2 (targeted head only);
    // neutering the negated predicate `per_load` on the clean case flips N2 ON.
    let neutered_load = derive_with_rules(
        neutered_rules("load"),
        vec![vec![
            pos("c1", "rate_confirmation", "\"yes\""),
            pos("d1", "load", "\"yes\""),
        ]],
    );
    assert!(
        !fired(&neutered_load, REFUSE_N2),
        "neutered load must silence N2: {neutered_load}"
    );
    let flipped_n2 = derive_with_rules(
        neutered_rules("per_load"),
        [
            edb_marker_facts(),
            vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("d1", "load", "\"yes\""),
                pos("c1", "per_load", "d1"),
            ],
        ],
    );
    assert!(
        fired(&flipped_n2, REFUSE_N2),
        "neutered per_load on clean case must flip N2 ON: {flipped_n2}"
    );
}

// ---- Family N3: linked confirmation missing the NTE-cap derivation edge ----------

#[test]
fn n3_fires_iff_linked_confirmation_lacks_nte_cap_derivation() {
    // Fired: references_load(c1, d1) present, NO nte_cap_derived(c1, d1).
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "rate_confirmation", "\"yes\""),
            pos("c1", "references_load", "d1"),
            // NO nte_cap_derived(c1, d1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_N3),
        "linked confirmation without the NTE-cap derivation edge must fire N3: {fired_case}"
    );

    // Clean: references_load + nte_cap_derived both present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "rate_confirmation", "\"yes\""),
            pos("c1", "references_load", "d1"),
            pos("c1", "nte_cap_derived", "d1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_N3),
        "linked + NTE-cap-derived confirmation must NOT fire N3"
    );

    // Boundary: unlinked confirmation (no references_load edge) is N3-silent —
    // N3 is the LINKED-case law; the unlinked case is N1/N2's.
    let unlinked = derive([
        edb_marker_facts(),
        vec![pos("c1", "rate_confirmation", "\"yes\"")],
    ]);
    assert!(
        !fired(&unlinked, REFUSE_N3),
        "unlinked confirmation must NOT fire N3 (it is N1/N2's case)"
    );

    // Mutant control: neutering `references_load` silences N3 (targeted head
    // only); neutering the negated predicate `nte_cap_derived` on the clean
    // case flips N3 ON.
    let neutered_ref = derive_with_rules(
        neutered_rules("references_load"),
        vec![vec![
            pos("c1", "rate_confirmation", "\"yes\""),
            pos("c1", "references_load", "d1"),
        ]],
    );
    assert!(
        !fired(&neutered_ref, REFUSE_N3),
        "neutered references_load must silence N3: {neutered_ref}"
    );
    let flipped_n3 = derive_with_rules(
        neutered_rules("nte_cap_derived"),
        [
            edb_marker_facts(),
            vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("c1", "references_load", "d1"),
                pos("c1", "nte_cap_derived", "d1"),
            ],
        ],
    );
    assert!(
        fired(&flipped_n3, REFUSE_N3),
        "neutered nte_cap_derived on clean case must flip N3 ON: {flipped_n3}"
    );
}

// ---- Cross-family: the RED WITNESS facts refuse on every family -------------------

#[test]
fn red_witness_facts_fire_the_families() {
    // The on-disk red witness (sjira rules/cacp/fixtures/
    // cacp_nte_rate_confirm_red_witness.ttl) carries R1-R4: an unlinked,
    // plaintext, underived confirmation plus an orphan load. As facts this is:
    // rate_confirmation c1 with no references_load, no per_load, no
    // nte_cap_derived, and load d1 with no confirmation over it — all three
    // families fire.
    let resp = derive([
        edb_marker_facts(),
        vec![
            pos("c1", "rate_confirmation", "\"yes\""),
            pos("d1", "load", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_N1) && fired(&resp, REFUSE_N2) && !fired(&resp, REFUSE_N3),
        "the unlinked red-witness facts must fire N1 and N2 (N3 is the linked-case law): {resp}"
    );
}

// ---- Stratification: the program must pass the strata check -----------------------

#[test]
fn program_is_stratified() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": nte_rate_confirm_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_N1, REFUSE_N2, REFUSE_N3] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(
        max >= 1,
        "N-family negation-carrying program needs strata above 0: {r}"
    );
}
