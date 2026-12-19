//! Consolidated court: CACP governance & core A datalog families.
//!
//! Merged from:
//! - `tests/cacp_aggregator_tenant_datalog_court.rs` (`mod aggregator_tenant`)
//! - `tests/cacp_coi_datalog_court.rs` (`mod coi`)
//! - `tests/cacp_datalog_court.rs` (`mod core_ifr`)
//! - `tests/cacp_endorsement_cross_join_datalog_court.rs` (`mod endorsement_cross_join`)
//! - `tests/cacp_escalation_missing_precondition_datalog_court.rs` (`mod escalation_missing_precondition`)
//!
//! All 5 families drive `graphlaw::abi::call_json` (`"datalog_evidence"` and
//! `"datalog_strata"` in `src/abi/ops/datalog_evidence.rs`).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared ABI JSON rule/fact vocabulary & evaluation seam --------------------

/// Construct a datalog rule `head :- body`.
fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

/// Positive atom `[s, p, o]`.
fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

/// Negated atom `not [s, p, o]`.
fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// Neuter one predicate across `rules` (mutant control: rename so no body atom
/// can match the injected facts).
fn neuter_rules(rules: Vec<Value>, predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&rules).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// Evaluate `rules` over `facts`; return the derived facts response.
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

/// Check whether `refuse` fired in a `datalog_evidence` response.
fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Assert stratification succeeds and every expected refuse head is stratified.
fn assert_strata_ok(rules: Vec<Value>, refuse_heads: &[&str], stratum_msg: &str) {
    let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in refuse_heads {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "{stratum_msg}");
}

// ================================================================================
// Aggregator-tenant datalog family (PROPOSED 0xE141)
// ================================================================================
mod aggregator_tenant {
    use super::*;

    const REFUSE_0xE141_PLAINTEXT: &str = "refuse_cacp_0xE141_aggregator_plaintext_evidence";
    const REFUSE_0xE141_UNBOUND: &str = "refuse_cacp_0xE141_aggregator_unbound";
    const REFUSE_0xE141_UNDERIVED: &str = "refuse_cacp_0xE141_aggregator_underived";
    const REFUSE_0xE141_TENANT_CONFLICT: &str = "refuse_cacp_0xE141_aggregator_tenant_conflict";

    fn aggregator_rules() -> Vec<Value> {
        vec![
            rule(
                pos("?r", REFUSE_0xE141_PLAINTEXT, "\"fired\""),
                vec![
                    pos("?r", "aggregator_record", "\"yes\""),
                    neg("?r", "grounded", "\"yes\""),
                ],
            ),
            rule(
                pos("?r", REFUSE_0xE141_UNBOUND, "\"fired\""),
                vec![
                    pos("?r", "aggregator_record", "\"yes\""),
                    neg("?r", "tenant_bound", "\"yes\""),
                ],
            ),
            rule(
                pos("?a", REFUSE_0xE141_UNDERIVED, "\"fired\""),
                vec![
                    pos("?a", "aggregator_admission", "\"yes\""),
                    neg("?a", "derived", "\"yes\""),
                ],
            ),
            rule(
                pos("?r", REFUSE_0xE141_TENANT_CONFLICT, "\"fired\""),
                vec![
                    pos("?r", "aggregator_record", "\"yes\""),
                    pos("?r", "tenant_bound", "\"yes\""),
                    pos("?r", "foreign_bound", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(aggregator_rules(), predicate)
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(aggregator_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_0xE141_PLAINTEXT)
            && !fired(&resp, REFUSE_0xE141_UNBOUND)
            && !fired(&resp, REFUSE_0xE141_UNDERIVED)
            && !fired(&resp, REFUSE_0xE141_TENANT_CONFLICT)
    }

    #[test]
    fn strata_check_succeeds_over_the_aggregator_program() {
        assert_strata_ok(
            aggregator_rules(),
            &[
                REFUSE_0xE141_PLAINTEXT,
                REFUSE_0xE141_UNBOUND,
                REFUSE_0xE141_UNDERIVED,
                REFUSE_0xE141_TENANT_CONFLICT,
            ],
            "negation-carrying program needs strata above 0",
        );
    }

    #[test]
    fn e141_plaintext_evidence_fires_iff_not_grounded() {
        let fired_case = derive(vec![vec![pos("r1", "aggregator_record", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE141_PLAINTEXT),
            "plaintext (ungrounded) aggregator record must fire 0xE141; derived: {fired_case}"
        );

        let clean = derive(vec![vec![
            pos("r1", "aggregator_record", "\"yes\""),
            pos("r1", "grounded", "\"yes\""),
        ]]);
        assert!(
            !fired(&clean, REFUSE_0xE141_PLAINTEXT),
            "grounded aggregator record must NOT fire 0xE141"
        );

        assert!(
            neutered_silent(
                "aggregator_record",
                vec![vec![pos("r1", "aggregator_record", "\"yes\"")]]
            ),
            "neutered aggregator_record must silence 0xE141 (family 1)"
        );
        assert!(
            fired(
                &derive_with_rules(
                    neutered_rules("grounded"),
                    vec![vec![
                        pos("r1", "aggregator_record", "\"yes\""),
                        pos("r1", "grounded", "\"yes\""),
                    ]]
                ),
                REFUSE_0xE141_PLAINTEXT
            ),
            "neutered grounded on the clean case must RE-FIRE 0xE141 (flip control)"
        );
    }

    #[test]
    fn e141_unbound_aggregator_fires_iff_not_tenant_bound() {
        let fired_case = derive(vec![vec![pos("r1", "aggregator_record", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE141_UNBOUND),
            "unbound aggregator record must fire 0xE141; derived: {fired_case}"
        );

        let clean = derive(vec![vec![
            pos("r1", "aggregator_record", "\"yes\""),
            pos("r1", "tenant_bound", "\"yes\""),
        ]]);
        assert!(
            !fired(&clean, REFUSE_0xE141_UNBOUND),
            "tenant-bound aggregator record must NOT fire 0xE141"
        );

        assert!(
            neutered_silent(
                "aggregator_record",
                vec![vec![pos("r1", "aggregator_record", "\"yes\"")]]
            ),
            "neutered aggregator_record must silence 0xE141 (family 2)"
        );
    }

    #[test]
    fn e141_underived_admission_fires_iff_not_derived() {
        let fired_case = derive(vec![vec![pos("a1", "aggregator_admission", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE141_UNDERIVED),
            "underived aggregator admission must fire 0xE141; derived: {fired_case}"
        );

        let clean = derive(vec![vec![
            pos("a1", "aggregator_admission", "\"yes\""),
            pos("a1", "derived", "\"yes\""),
        ]]);
        assert!(
            !fired(&clean, REFUSE_0xE141_UNDERIVED),
            "derived aggregator admission must NOT fire 0xE141"
        );

        assert!(
            neutered_silent(
                "aggregator_admission",
                vec![vec![pos("a1", "aggregator_admission", "\"yes\"")]]
            ),
            "neutered aggregator_admission must silence 0xE141 (family 3)"
        );
    }

    #[test]
    fn e141_tenant_conflict_fires_iff_both_bindings_present() {
        let fired_case = derive(vec![vec![
            pos("r1", "aggregator_record", "\"yes\""),
            pos("r1", "tenant_bound", "\"yes\""),
            pos("r1", "foreign_bound", "\"yes\""),
        ]]);
        assert!(
            fired(&fired_case, REFUSE_0xE141_TENANT_CONFLICT),
            "dual-bound aggregator record must fire 0xE141 tenant conflict; derived: {fired_case}"
        );

        let home_only = derive(vec![vec![
            pos("r1", "aggregator_record", "\"yes\""),
            pos("r1", "tenant_bound", "\"yes\""),
        ]]);
        assert!(
            !fired(&home_only, REFUSE_0xE141_TENANT_CONFLICT),
            "home-bound-only aggregator record must NOT fire the tenant conflict"
        );

        let unbound = derive(vec![vec![pos("r1", "aggregator_record", "\"yes\"")]]);
        assert!(
            !fired(&unbound, REFUSE_0xE141_TENANT_CONFLICT),
            "unbound record must NOT fire the tenant-conflict family"
        );

        assert!(
            !fired(
                &derive_with_rules(
                    neutered_rules("foreign_bound"),
                    vec![vec![
                        pos("r1", "aggregator_record", "\"yes\""),
                        pos("r1", "tenant_bound", "\"yes\""),
                        pos("r1", "foreign_bound", "\"yes\""),
                    ]],
                ),
                REFUSE_0xE141_TENANT_CONFLICT,
            ),
            "neutered foreign_bound must silence the tenant-conflict family"
        );
    }

    #[test]
    fn families_fire_independently() {
        let clean = derive(vec![vec![
            pos("r1", "aggregator_record", "\"yes\""),
            pos("r1", "grounded", "\"yes\""),
            pos("r1", "tenant_bound", "\"yes\""),
            pos("a1", "aggregator_admission", "\"yes\""),
            pos("a1", "derived", "\"yes\""),
        ]]);
        for refuse in [
            REFUSE_0xE141_PLAINTEXT,
            REFUSE_0xE141_UNBOUND,
            REFUSE_0xE141_UNDERIVED,
            REFUSE_0xE141_TENANT_CONFLICT,
        ] {
            assert!(
                !fired(&clean, refuse),
                "fully lawful aggregator surface must not fire {refuse}"
            );
        }

        let conflict = derive(vec![vec![
            pos("r1", "aggregator_record", "\"yes\""),
            pos("r1", "grounded", "\"yes\""),
            pos("r1", "tenant_bound", "\"yes\""),
            pos("r1", "foreign_bound", "\"yes\""),
            pos("a1", "aggregator_admission", "\"yes\""),
            pos("a1", "derived", "\"yes\""),
        ]]);
        assert!(
            fired(&conflict, REFUSE_0xE141_TENANT_CONFLICT),
            "dual-bound record must fire the tenant-conflict family"
        );
        assert!(
            !fired(&conflict, REFUSE_0xE141_PLAINTEXT),
            "grounded record must not fire the plaintext family alongside"
        );
        assert!(
            !fired(&conflict, REFUSE_0xE141_UNDERIVED),
            "derived admission must not fire the underived family alongside"
        );
    }
}

// ================================================================================
// Pre-dispatch Conflict-Of-Interest (COI) verification family (PROPOSED 0xE139)
// ================================================================================
mod coi {
    use super::*;

    const REFUSE_0xE139_COI_LINK: &str = "refuse_cacp_0xE139_coi_violation";
    const REFUSE_0xE139_DISCLOSURE: &str = "refuse_cacp_0xE139_coi_disclosure_missing";

    fn coi_rules() -> Vec<Value> {
        let d = "?d";
        let a = "?a";
        let b = "?b";
        vec![
            rule(
                pos(d, REFUSE_0xE139_COI_LINK, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    pos(d, "dispatcher", a),
                    pos(d, "dispatch_target", b),
                    pos(a, "coi_link", b),
                ],
            ),
            rule(
                pos(d, REFUSE_0xE139_DISCLOSURE, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    neg(d, "has_coi_disclosure", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(coi_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("coi_link", "is", "edb-only"),
            pos("has_coi_disclosure", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(coi_rules(), facts)
    }

    fn neutered_silent(predicate: &str, refuse: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, refuse)
    }

    #[test]
    fn strata_check_succeeds_over_the_coi_program() {
        assert_strata_ok(
            coi_rules(),
            &[REFUSE_0xE139_COI_LINK, REFUSE_0xE139_DISCLOSURE],
            "C2 negation-carrying program needs strata above 0",
        );
    }

    #[test]
    fn c1_fires_iff_coi_link_joins_dispatcher_and_target() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "dispatcher", "\"actor/a1\""),
                pos("d1", "dispatch_target", "\"target/b1\""),
                pos("\"actor/a1\"", "coi_link", "\"target/b1\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE139_COI_LINK),
            "coi_link between dispatcher and target must fire 0xE139; derived: {fired_case}"
        );

        let clean_wrong_direction = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "dispatcher", "\"actor/a1\""),
                pos("d1", "dispatch_target", "\"target/b1\""),
                pos("\"target/b1\"", "coi_link", "\"actor/a1\""),
            ],
        ]);
        assert!(
            !fired(&clean_wrong_direction, REFUSE_0xE139_COI_LINK),
            "reverse-direction coi_link must NOT fire C1 (join order is the law)"
        );

        let clean_unlinked = derive([
            edb_marker_facts(),
            vec![
                pos("d2", "dispatch", "\"yes\""),
                pos("d2", "dispatcher", "\"actor/a2\""),
                pos("d2", "dispatch_target", "\"target/b2\""),
                pos("\"actor/a2\"", "coi_link", "\"target/z9\""),
            ],
        ]);
        assert!(
            !fired(&clean_unlinked, REFUSE_0xE139_COI_LINK),
            "coi_link to an unrelated third party must NOT fire C1"
        );

        assert!(
            neutered_silent(
                "coi_link",
                REFUSE_0xE139_COI_LINK,
                vec![vec![
                    pos("d1", "dispatch", "\"yes\""),
                    pos("d1", "dispatcher", "\"actor/a1\""),
                    pos("d1", "dispatch_target", "\"target/b1\""),
                    pos("\"actor/a1\"", "coi_link", "\"target/b1\""),
                ]],
            ),
            "neutered coi_link must silence C1"
        );
    }

    #[test]
    fn c2_fires_iff_no_positive_disclosure_exists() {
        let fired_case = derive([edb_marker_facts(), vec![pos("d1", "dispatch", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE139_DISCLOSURE),
            "dispatch without a COI disclosure must fire C2; derived: {fired_case}"
        );

        let clean_disclosed = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "has_coi_disclosure", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean_disclosed, REFUSE_0xE139_DISCLOSURE),
            "dispatch with a positive disclosure must NOT fire C2"
        );

        let fired_negative_only = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "has_coi_disclosure", "\"no\""),
            ],
        ]);
        assert!(
            fired(&fired_negative_only, REFUSE_0xE139_DISCLOSURE),
            "a negative disclosure is not a positive one: C2 must still fire"
        );

        let no_dispatch = derive_with_rules(
            neutered_rules("dispatch"),
            [vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "has_coi_disclosure", "\"no\""),
            ]],
        );
        assert!(
            !fired(&no_dispatch, REFUSE_0xE139_COI_LINK)
                && !fired(&no_dispatch, REFUSE_0xE139_DISCLOSURE),
            "neutered dispatch must silence both C1 and C2"
        );
    }

    #[test]
    fn coi_linked_undisclosed_dispatch_is_refused_by_both_families() {
        let resp = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "dispatcher", "\"actor/a1\""),
                pos("d1", "dispatch_target", "\"target/b1\""),
                pos("\"actor/a1\"", "coi_link", "\"target/b1\""),
            ],
        ]);
        assert!(
            fired(&resp, REFUSE_0xE139_COI_LINK) && fired(&resp, REFUSE_0xE139_DISCLOSURE),
            "an undisclosed coi-linked dispatch must be refused by both families: {resp}"
        );
    }
}

// ================================================================================
// Core CACP IFR refusal rule families (0xE102 / 0xE501 / 0xE502-expiry / 0xE401)
// ================================================================================
mod core_ifr {
    use super::*;

    const REFUSE_0xE102: &str = "refuse_cacp_0xE102_tenant_violation";
    const REFUSE_0xE501_ALIGNMENT: &str = "refuse_cacp_0xE501_alignment_violation";
    const REFUSE_0xE501_BLACKLIST: &str = "refuse_cacp_0xE501_alignment_violation";
    const REFUSE_0xE502_EXPIRY: &str = "refuse_cacp_0xE502_compliance_lapsed";
    const REFUSE_0xE401: &str = "refuse_cacp_0xE401_invalid_transition";

    const HOME_TENANT: &str = "\"urn:uuid:aaaa0000-0000-4000-8000-000000000001\"";
    const COMPLIANCE_CUTOFF: &str = "\"2026-12-14T00:00:00Z\"";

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
            rule(
                pos(act, REFUSE_0xE102, "\"fired\""),
                vec![pos(act, "tenant_claim", t), neg(t, "eq", HOME_TENANT)],
            ),
            rule(
                pos(v, REFUSE_0xE501_ALIGNMENT, "\"fired\""),
                vec![
                    pos(v, "provider", "\"yes\""),
                    pos(v, "alignment_rule_EXCLUDE", d),
                    pos(v, "aligned_dimension", d),
                ],
            ),
            rule(
                pos(v, REFUSE_0xE501_BLACKLIST, "\"fired\""),
                vec![
                    pos(v, "provider", "\"yes\""),
                    pos(v, "is_blacklisted", "\"yes\""),
                ],
            ),
            rule(
                pos(v, REFUSE_0xE502_EXPIRY, "\"fired\""),
                vec![
                    pos(v, "credential", c),
                    pos(c, "time_hasEnd", end),
                    neg(end, "geq_datetime", COMPLIANCE_CUTOFF),
                ],
            ),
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

    fn edb_comparison_facts() -> Vec<Value> {
        vec![
            pos("eq", "is", "edb-only"),
            pos("geq_datetime", "is", "edb-only"),
            pos("gt", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(cacp_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neuter_rules(cacp_rules(), predicate), facts);
        !fired(&resp, REFUSE_0xE102)
            && !fired(&resp, REFUSE_0xE501_ALIGNMENT)
            && !fired(&resp, REFUSE_0xE502_EXPIRY)
            && !fired(&resp, REFUSE_0xE401)
    }

    #[test]
    fn strata_check_succeeds_over_the_full_cacp_program() {
        assert_strata_ok(
            cacp_rules(),
            &[
                REFUSE_0xE102,
                REFUSE_0xE501_ALIGNMENT,
                REFUSE_0xE502_EXPIRY,
                REFUSE_0xE401,
            ],
            "negation-carrying program needs strata above 0",
        );
    }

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
                pos(
                    "\"urn:uuid:bbbb0000-0000-4000-8000-000000000002\"",
                    "eq",
                    "\"urn:uuid:bbbb0000-0000-4000-8000-000000000002\"",
                ),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE102),
            "foreign tenant claim must fire 0xE102; derived: {fired_case}"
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

        assert!(
            neutered_silent(
                "tenant_claim",
                vec![vec![pos(
                    "act1",
                    "tenant_claim",
                    "\"urn:uuid:bbbb0000-0000-4000-8000-000000000002\""
                )]],
            ),
            "neutered tenant_claim must silence 0xE102"
        );
    }

    #[test]
    fn e501_fires_iff_excluded_dimension_or_blacklisted() {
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
            "EXCLUDE over an aligned dimension must fire 0xE501; derived: {fired_case}"
        );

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

    #[test]
    fn e502_expiry_fires_iff_credential_end_precedes_cutoff() {
        let fired_case = derive([
            edb_comparison_facts(),
            vec![
                pos("v1", "credential", "\"cred1\""),
                pos("\"cred1\"", "time_hasEnd", "\"2026-12-01T00:00:00Z\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE502_EXPIRY),
            "lapsed credential must fire 0xE502 expiry; derived: {fired_case}"
        );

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

    #[test]
    fn e401_fires_iff_msg_epoch_fails_to_exceed_stored_epoch() {
        let fired_case = derive([
            edb_comparison_facts(),
            vec![
                pos("stored", "lease_epoch_stored", "7"),
                pos("a1", "lease_epoch_msg", "7"),
                pos("8", "gt", "7"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE401),
            "same-epoch replay must fire 0xE401; derived: {fired_case}"
        );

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
}

// ================================================================================
// Dispatch-subcontract-endorsement cross-join datalog family (PROPOSED 0xE13B)
// ================================================================================
mod endorsement_cross_join {
    use super::*;

    const REFUSE_0xE13B_CROSS: &str = "refuse_cacp_0xE13B_unendorsed_cross_join";
    const REFUSE_0xE13B_ORDER: &str = "refuse_cacp_0xE13B_endorsement_out_of_order";

    fn endorsement_rules() -> Vec<Value> {
        let d = "?d";
        let p = "?p";
        let e = "?e";
        let td = "?td";
        let te = "?te";
        vec![
            rule(
                pos(d, REFUSE_0xE13B_CROSS, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    pos(d, "subcontracted", p),
                    pos(p, "requires_endorsement", "\"yes\""),
                    neg(p, "endorsed", "\"yes\""),
                ],
            ),
            rule(
                pos(d, REFUSE_0xE13B_ORDER, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    pos(d, "subcontracted", p),
                    pos(p, "endorsement", e),
                    pos(e, "endorsement_ts", te),
                    pos(d, "dispatch_ts", td),
                    neg(td, "gt", te),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("endorsed", "is", "edb-only"),
            pos("gt", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(endorsement_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neuter_rules(endorsement_rules(), predicate), facts);
        !fired(&resp, REFUSE_0xE13B_CROSS) && !fired(&resp, REFUSE_0xE13B_ORDER)
    }

    #[test]
    fn strata_check_succeeds_over_the_endorsement_program() {
        assert_strata_ok(
            endorsement_rules(),
            &[REFUSE_0xE13B_CROSS, REFUSE_0xE13B_ORDER],
            "negation-carrying program needs strata above 0",
        );
    }

    #[test]
    fn x1_fires_iff_cross_join_holds_with_endorsement_absent() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "\"prov:sub-p1\""),
                pos("\"prov:sub-p1\"", "requires_endorsement", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE13B_CROSS),
            "unendorsed endorsement-gated subcontract must fire X1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "\"prov:sub-p1\""),
                pos("\"prov:sub-p1\"", "requires_endorsement", "\"yes\""),
                pos("\"prov:sub-p1\"", "endorsed", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE13B_CROSS),
            "endorsed subcontract must NOT fire X1"
        );

        let not_subcontracted =
            derive([edb_marker_facts(), vec![pos("d2", "dispatch", "\"yes\"")]]);
        assert!(
            !fired(&not_subcontracted, REFUSE_0xE13B_CROSS),
            "non-subcontracted dispatch must NOT fire X1"
        );
        let no_endorsement_required = derive([
            edb_marker_facts(),
            vec![
                pos("d3", "dispatch", "\"yes\""),
                pos("d3", "subcontracted", "\"prov:sub-p2\""),
                pos("\"prov:sub-p2\"", "requires_endorsement", "\"no\""),
            ],
        ]);
        assert!(
            !fired(&no_endorsement_required, REFUSE_0xE13B_CROSS),
            "subcontract without endorsement requirement must NOT fire X1"
        );

        assert!(
            neutered_silent(
                "requires_endorsement",
                vec![vec![
                    pos("d1", "dispatch", "\"yes\""),
                    pos("d1", "subcontracted", "\"prov:sub-p1\""),
                    pos("\"prov:sub-p1\"", "requires_endorsement", "\"yes\""),
                ]]
            ),
            "neutered requires_endorsement must silence X1"
        );
    }

    #[test]
    fn x2_fires_iff_endorsement_timestamp_does_not_precede_dispatch() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "\"prov:sub-p1\""),
                pos("\"prov:sub-p1\"", "endorsement", "\"endorse-e1\""),
                pos(
                    "\"endorse-e1\"",
                    "endorsement_ts",
                    "\"2026-12-15T00:00:00Z\"",
                ),
                pos("d1", "dispatch_ts", "\"2026-12-14T00:00:00Z\""),
                pos("\"2026-12-14T00:00:00Z\"", "gt", "\"2026-12-13T00:00:00Z\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE13B_ORDER),
            "post-hoc endorsement must fire X2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "\"prov:sub-p1\""),
                pos("\"prov:sub-p1\"", "endorsement", "\"endorse-e1\""),
                pos(
                    "\"endorse-e1\"",
                    "endorsement_ts",
                    "\"2026-12-13T00:00:00Z\"",
                ),
                pos("d1", "dispatch_ts", "\"2026-12-14T00:00:00Z\""),
                pos("\"2026-12-14T00:00:00Z\"", "gt", "\"2026-12-13T00:00:00Z\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE13B_ORDER),
            "pre-dispatch endorsement must NOT fire X2"
        );

        let order_facts = vec![vec![
            pos("d1", "dispatch", "\"yes\""),
            pos("d1", "subcontracted", "\"prov:sub-p1\""),
            pos("\"prov:sub-p1\"", "endorsement", "\"endorse-e1\""),
            pos(
                "\"endorse-e1\"",
                "endorsement_ts",
                "\"2026-12-15T00:00:00Z\"",
            ),
            pos("d1", "dispatch_ts", "\"2026-12-14T00:00:00Z\""),
        ]];
        assert!(
            neutered_silent("endorsement", order_facts.clone()),
            "neutered endorsement must silence X2"
        );
        assert!(
            neutered_silent("endorsement_ts", order_facts),
            "neutered endorsement_ts must silence X2"
        );
    }
}

// ================================================================================
// Escalation-missing-precondition datalog family (0xE138)
// ================================================================================
mod escalation_missing_precondition {
    use super::*;

    const REFUSE_0xE138_ESCALATION: &str = "refuse_cacp_0xE138_escalation_missing_precondition";

    const ESCALATION_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.14-escalation-1\"";
    const RECEIPT_BAND6: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.1\"";
    const RECEIPT_OUT_OF_BAND: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.9\"";

    fn escalation_rules() -> Vec<Value> {
        let e = "?e";
        let r = "?r";
        vec![
            rule(
                pos(e, "precondition_satisfied", "\"yes\""),
                vec![
                    pos(e, "escalation_activity", "\"yes\""),
                    pos(e, "wasDerivedFrom", r),
                    pos(r, "precondition_receipt", "\"yes\""),
                ],
            ),
            rule(
                pos(e, REFUSE_0xE138_ESCALATION, "\"fired\""),
                vec![
                    pos(e, "escalation_activity", "\"yes\""),
                    neg(e, "precondition_satisfied", "\"yes\""),
                ],
            ),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(escalation_rules(), facts)
    }

    fn neutered_fires(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neuter_rules(escalation_rules(), predicate), facts);
        fired(&resp, REFUSE_0xE138_ESCALATION)
    }

    fn assert_neutered_stay_silent(facts: Vec<Vec<Value>>) {
        assert!(
            !neutered_fires("escalation_activity", facts.clone()),
            "neutering escalation_activity must keep 0xE138 silent over lawful facts"
        );
        for predicate in ["wasDerivedFrom", "precondition_receipt"] {
            assert!(
                neutered_fires(predicate, facts.clone()),
                "neutering {predicate} breaks precondition_satisfied and must flip 0xE138 ON over lawful facts"
            );
        }
    }

    fn assert_neutered_fire_control(facts: Vec<Vec<Value>>) {
        assert!(
            !neutered_fires("escalation_activity", facts.clone()),
            "neutering the target predicate must silence the 0xE138 fire"
        );
        for predicate in ["wasDerivedFrom", "precondition_receipt"] {
            assert!(
                neutered_fires(predicate, facts.clone()),
                "neutering already-inapplicable {predicate} must leave the 0xE138 fire intact"
            );
        }
    }

    #[test]
    fn strata_check_succeeds_over_the_escalation_program() {
        assert_strata_ok(
            escalation_rules(),
            &[REFUSE_0xE138_ESCALATION],
            "negation-carrying program needs strata above 0",
        );
    }

    #[test]
    fn e138_silent_when_precondition_admitted_in_band_6() {
        let facts = vec![
            pos(ESCALATION_ACT, "escalation_activity", "\"yes\""),
            pos(ESCALATION_ACT, "wasDerivedFrom", RECEIPT_BAND6),
            pos(RECEIPT_BAND6, "precondition_receipt", "\"yes\""),
        ];
        let resp = derive([facts.clone()]);
        assert!(
            !fired(&resp, REFUSE_0xE138_ESCALATION),
            "lawful escalation with admitted band-6 precondition must not refuse: {resp}"
        );
        assert_neutered_stay_silent(vec![facts]);
    }

    #[test]
    fn e138_fires_when_precondition_is_missing() {
        let facts = vec![pos(ESCALATION_ACT, "escalation_activity", "\"yes\"")];
        let resp = derive([facts.clone()]);
        assert!(
            fired(&resp, REFUSE_0xE138_ESCALATION),
            "escalation with no admitted precondition must refuse 0xE138: {resp}"
        );
        assert_neutered_fire_control(vec![facts]);
    }

    #[test]
    fn e138_fires_when_precondition_is_out_of_band() {
        let facts = vec![
            pos(ESCALATION_ACT, "escalation_activity", "\"yes\""),
            pos(ESCALATION_ACT, "wasDerivedFrom", RECEIPT_OUT_OF_BAND),
        ];
        let resp = derive([facts.clone()]);
        assert!(
            fired(&resp, REFUSE_0xE138_ESCALATION),
            "out-of-band receipt cannot satisfy the precondition: {resp}"
        );
        assert_neutered_fire_control(vec![facts]);
    }

    #[test]
    fn e138_never_targets_non_escalation_activities() {
        let resp = derive([vec![pos(RECEIPT_BAND6, "precondition_receipt", "\"yes\"")]]);
        assert!(
            !fired(&resp, REFUSE_0xE138_ESCALATION),
            "the gate fires only on escalation activities: {resp}"
        );
    }
}
