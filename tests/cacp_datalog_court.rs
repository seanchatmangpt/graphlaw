//! Court: the CACP IFR refusal rule families (0xE102 / 0xE501 / 0xE502-expiry /
//! 0xE401), driven through the crate's real Datalog surfaces, mirroring the
//! genesis court idiom (tests/genesis_datalog_court.rs).
//!
//! Pinned APIs (same seam as the genesis court):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` routes to `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs, `pub(in crate::abi)`), the
//!   negation-capable evaluator. `"datalog_strata"` routes to
//!   `op_datalog_strata` (same module) for the stratification check.
//!
//! Transcription source (typed note, fail-honest): unlike the genesis court
//! there is NO on-disk `.dl` fixture for the CACP families — no
//! `*cacp*.dl` exists under /Users/sac/sjira/rules (checked 2026-12-13), so
//! the rule text in the dispatch is the transcription source and the
//! genesis court's `dl_text_contains` drift guard has no referent. The
//! transcription below is 1:1 from that text with per-family citations, and
//! the fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden instead.
//! Documented rewrites (semantics-preserving, forced by the JSON atom form —
//! atoms are strictly 3-ary `[s,p,o]`, see `triple()` in datalog_evidence.rs):
//! - `X != Y` -> `not eq(X,Y)` (house rule, mirrors genesis 0xE805/0xE806).
//! - `not geq_datetime(End, Cut)` / `not gt(E2, E1)`: geq_datetime and gt are
//!   EDB-only comparison helpers (no defining clauses), mirroring the
//!   genesis leq idiom (0xE808R/0xE809/0xE807 regressive-epoch clause).
//! - unary predicates `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` ->
//!   `[X, p, Y]` (genesis idiom).
//! - ternary `alignment_rule(V, D, "EXCLUDE")` -> the constant is folded into
//!   the predicate name: `[V, alignment_rule_EXCLUDE, D]` — the only
//!   semantics-preserving encoding available in the 3-ary atom form.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE102: &str = "refuse_cacp_0xE102_tenant_violation";
const REFUSE_0xE501_ALIGNMENT: &str = "refuse_cacp_0xE501_alignment_violation";
const REFUSE_0xE501_BLACKLIST: &str = "refuse_cacp_0xE501_alignment_violation";
const REFUSE_0xE502_EXPIRY: &str = "refuse_cacp_0xE502_compliance_lapsed";
const REFUSE_0xE401: &str = "refuse_cacp_0xE401_invalid_transition";

const HOME_TENANT: &str = "\"urn:uuid:aaaa0000-0000-4000-8000-000000000001\"";
const COMPLIANCE_CUTOFF: &str = "\"2026-12-14T00:00:00Z\"";

// ---- ABI JSON rule/fact vocabulary (genesis court idiom) ----------------------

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

/// The full CACP program (dispatch text, family order). All negated atoms
/// target `eq`, `geq_datetime`, `gt` — EDB-only, so stratification is lawful.
fn cacp_rules() -> Vec<Value> {
    let act = "?act";
    let t = "?t";
    let v = "?v";
    let d = "?d";
    let c = "?c";
    let end = "?end";
    let a = "?a";
    let e1 = "?e1";
    let e2 = "?e2";

    vec![
        // Family 1 (0xE102): refuse_cacp_0xE102_tenant_violation(Activity) :-
        //   tenant_claim(Activity, T), not eq(T, home-tenant).  [!= -> not eq]
        rule(
            pos(act, REFUSE_0xE102, "\"fired\""),
            vec![pos(act, "tenant_claim", t), neg(t, "eq", HOME_TENANT)],
        ),
        // Family 2a (0xE501): refuse_cacp_0xE501_alignment_violation(V) :-
        //   provider(V), alignment_rule(V, D, "EXCLUDE"),
        //   aligned_dimension(V, D).  [ternary constant folded into predicate]
        rule(
            pos(v, REFUSE_0xE501_ALIGNMENT, "\"fired\""),
            vec![
                pos(v, "provider", "\"yes\""),
                pos(v, "alignment_rule_EXCLUDE", d),
                pos(v, "aligned_dimension", d),
            ],
        ),
        // Family 2b (0xE501 blacklist): refuse_cacp_0xE501_alignment_violation(V)
        //   :- provider(V), is_blacklisted(V, "yes").
        rule(
            pos(v, REFUSE_0xE501_BLACKLIST, "\"fired\""),
            vec![
                pos(v, "provider", "\"yes\""),
                pos(v, "is_blacklisted", "\"yes\""),
            ],
        ),
        // Family 3 (0xE502 expiry): refuse_cacp_0xE502_compliance_lapsed(V) :-
        //   credential(V, C), time_hasEnd(C, End),
        //   not geq_datetime(End, cutoff).
        rule(
            pos(v, REFUSE_0xE502_EXPIRY, "\"fired\""),
            vec![
                pos(v, "credential", c),
                pos(c, "time_hasEnd", end),
                neg(end, "geq_datetime", COMPLIANCE_CUTOFF),
            ],
        ),
        // Family 4 (0xE401): refuse_cacp_0xE401_invalid_transition(A) :-
        //   lease_epoch_stored(E1), lease_epoch_msg(A, E2), not gt(E2, E1).
        rule(
            pos(a, REFUSE_0xE401, "\"fired\""),
            vec![
                pos("?stored", "lease_epoch_stored", e1),
                pos(a, "lease_epoch_msg", e2),
                neg(e2, "gt", e1),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&cacp_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// The EDB-only comparison predicates introduced by the documented rewrites.
fn edb_comparison_facts() -> Vec<Value> {
    vec![
        pos("eq", "is", "edb-only"),
        pos("geq_datetime", "is", "edb-only"),
        pos("gt", "is", "edb-only"),
    ]
}

// ---- Stratification ------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_full_cacp_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": cacp_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_0xE102,
        REFUSE_0xE501_ALIGNMENT,
        REFUSE_0xE502_EXPIRY,
        REFUSE_0xE401,
    ] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam ------------------------------------------------------------

/// Evaluate the CACP program over `facts`; return the derived facts response.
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
    derive_with_rules(cacp_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// The dispatch's non-vacuity pattern: with a body predicate neutered, the
/// SAME injected facts must NOT fire — proving each family's fire above is
/// carried by the transcribed body, not by vacuous negation-as-failure.
fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, REFUSE_0xE102)
        && !fired(&resp, REFUSE_0xE501_ALIGNMENT)
        && !fired(&resp, REFUSE_0xE502_EXPIRY)
        && !fired(&resp, REFUSE_0xE401)
}

// ---- Family 1: 0xE102 tenant isolation -------------------------------------------

#[test]
fn e102_fires_iff_tenant_claim_is_not_home_tenant() {
    let fired_case = derive([
        edb_comparison_facts(),
        vec![
            pos(
                "act1",
                "tenant_claim",
                "\"urn:uuid:bbbb0000-0000-4000-8000-000000000002\"",
            ),
            // eq EDB enumerates identity only (rewrite of T != home-tenant):
            pos(
                "\"urn:uuid:bbbb0000-0000-4000-8000-000000000002\"",
                "eq",
                "\"urn:uuid:bbbb0000-0000-4000-8000-000000000002\"",
            ),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE102),
        "foreign tenant claim must fire 0xE102; derived: {}",
        fired_case
    );

    let clean = derive([
        edb_comparison_facts(),
        vec![
            pos("act1", "tenant_claim", HOME_TENANT),
            pos(HOME_TENANT, "eq", HOME_TENANT),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE102),
        "home-tenant claim must NOT fire 0xE102"
    );

    // Mutant control: neutered tenant_claim must not fire under the same facts.
    assert!(
        neutered_silent(
            "tenant_claim",
            vec![vec![pos(
                "act1",
                "tenant_claim",
                "\"urn:uuid:bbbb0000-0000-4000-8000-000000000002\""
            ),]],
        ),
        "neutered tenant_claim must silence 0xE102"
    );
}

// ---- Family 2: 0xE501 alignment ---------------------------------------------------

#[test]
fn e501_fires_iff_excluded_dimension_or_blacklisted() {
    // 2a: EXCLUDE alignment rule over an aligned dimension.
    let fired_case = derive([
        edb_comparison_facts(),
        vec![
            pos("v1", "provider", "\"yes\""),
            pos("v1", "alignment_rule_EXCLUDE", "\"dimension/safety\""),
            pos("v1", "aligned_dimension", "\"dimension/safety\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE501_ALIGNMENT),
        "EXCLUDE over an aligned dimension must fire 0xE501; derived: {}",
        fired_case
    );

    // EXCLUDE over a NON-aligned dimension must not fire (join on D is the law).
    let clean_unaligned = derive([
        edb_comparison_facts(),
        vec![
            pos("v1", "provider", "\"yes\""),
            pos("v1", "alignment_rule_EXCLUDE", "\"dimension/safety\""),
            pos("v1", "aligned_dimension", "\"dimension/cost\""),
        ],
    ]);
    assert!(
        !fired(&clean_unaligned, REFUSE_0xE501_ALIGNMENT),
        "EXCLUDE over a non-aligned dimension must NOT fire"
    );

    // 2b: blacklist.
    let fired_blacklist = derive([
        edb_comparison_facts(),
        vec![
            pos("v2", "provider", "\"yes\""),
            pos("v2", "is_blacklisted", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_blacklist, REFUSE_0xE501_ALIGNMENT),
        "blacklisted provider must fire 0xE501"
    );

    let clean = derive([
        edb_comparison_facts(),
        vec![
            pos("v3", "provider", "\"yes\""),
            pos("v3", "alignment_rule_EXCLUDE", "\"dimension/safety\""),
            pos("v3", "aligned_dimension", "\"dimension/cost\""),
        ],
    ]);
    assert!(!fired(&clean, REFUSE_0xE501_ALIGNMENT));

    // Mutant controls for both clauses.
    assert!(
        neutered_silent(
            "alignment_rule_EXCLUDE",
            vec![vec![
                pos("v1", "provider", "\"yes\""),
                pos("v1", "alignment_rule_EXCLUDE", "\"dimension/safety\""),
                pos("v1", "aligned_dimension", "\"dimension/safety\""),
            ]]
        ),
        "neutered alignment_rule_EXCLUDE must silence the join clause"
    );
    assert!(
        neutered_silent(
            "is_blacklisted",
            vec![vec![
                pos("v2", "provider", "\"yes\""),
                pos("v2", "is_blacklisted", "\"yes\""),
            ]]
        ),
        "neutered is_blacklisted must silence the blacklist clause"
    );
}

// ---- Family 3: 0xE502 compliance expiry -------------------------------------------

#[test]
fn e502_expiry_fires_iff_credential_end_precedes_cutoff() {
    let fired_case = derive([
        edb_comparison_facts(),
        vec![
            pos("v1", "credential", "\"cred1\""),
            pos("\"cred1\"", "time_hasEnd", "\"2026-12-01T00:00:00Z\""),
            // geq_datetime EDB enumerates only End >= cutoff (rewrite of
            // not geq_datetime(End, cutoff)): lapsed End has no geq fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE502_EXPIRY),
        "lapsed credential must fire 0xE502 expiry; derived: {}",
        fired_case
    );

    // End at the cutoff boundary itself: geq holds, must NOT fire.
    let clean_boundary = derive([
        edb_comparison_facts(),
        vec![
            pos("v1", "credential", "\"cred1\""),
            pos("\"cred1\"", "time_hasEnd", COMPLIANCE_CUTOFF),
            pos(COMPLIANCE_CUTOFF, "geq_datetime", COMPLIANCE_CUTOFF),
        ],
    ]);
    assert!(
        !fired(&clean_boundary, REFUSE_0xE502_EXPIRY),
        "credential ending exactly at the cutoff must NOT fire (geq is inclusive)"
    );

    // Mutant control.
    assert!(
        neutered_silent(
            "time_hasEnd",
            vec![vec![
                pos("v1", "credential", "\"cred1\""),
                pos("\"cred1\"", "time_hasEnd", "\"2026-12-01T00:00:00Z\""),
            ]]
        ),
        "neutered time_hasEnd must silence 0xE502 expiry"
    );
}

// ---- Family 4: 0xE401 stale lease replay -------------------------------------------

#[test]
fn e401_fires_iff_msg_epoch_fails_to_exceed_stored_epoch() {
    // Replay at the SAME epoch: not gt(E2, E1) holds -> fire.
    let fired_case = derive([
        edb_comparison_facts(),
        vec![
            pos("stored", "lease_epoch_stored", "7"),
            pos("a1", "lease_epoch_msg", "7"),
            // gt EDB enumerates strict order (rewrite of not gt(E2, E1)):
            // only 8 > 7 is enumerated; 7 > 7 is not.
            pos("8", "gt", "7"),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE401),
        "same-epoch replay must fire 0xE401; derived: {}",
        fired_case
    );

    // Fresh epoch (8 > 7 enumerated): must NOT fire.
    let clean = derive([
        edb_comparison_facts(),
        vec![
            pos("stored", "lease_epoch_stored", "7"),
            pos("a1", "lease_epoch_msg", "8"),
            pos("8", "gt", "7"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE401),
        "epoch-advancing message must NOT fire 0xE401"
    );

    // Mutant control.
    assert!(
        neutered_silent(
            "lease_epoch_stored",
            vec![vec![
                pos("stored", "lease_epoch_stored", "7"),
                pos("a1", "lease_epoch_msg", "7"),
            ]]
        ),
        "neutered lease_epoch_stored must silence 0xE401"
    );
}
