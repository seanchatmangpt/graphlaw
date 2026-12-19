//! Consolidated CACP datalog court for:
//! - 0xE597 ANONYMITY_ZERO_EGRESS_BREACH (datalog + fixture-pair)
//! - 0xE596 VARIANCE_POWER_MISSING (datalog + fixture-pair)
//! - 0xE592 CUSTODY_OR_POOLING_PROHIBITED (pooled custody)
//! - PROPOSED 0xE158 tenant-bulkhead-scale
//!
//! Merged from:
//! - tests/cacp_anonymity_zero_egress_e597_datalog_court.rs
//! - tests/cacp_anonymity_zero_egress_e597_fixture_pair_datalog_court.rs
//! - tests/cacp_variance_power_missing_e596_datalog_court.rs
//! - tests/cacp_variance_power_missing_e596_fixture_pair_datalog_court.rs
//! - tests/cacp_pooled_custody_e592_datalog_court.rs
//! - tests/cacp_tenant_bulkhead_scale_e158_datalog_court.rs

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared ABI JSON rule/fact vocabulary & evaluation helpers ---------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn neuter_rules(rules: Vec<Value>, predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&rules).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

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

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

fn fired_on(resp: &Value, refuse: &str, subject: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[0].as_str() == Some(subject) && f[1].as_str() == Some(refuse))
}

fn assert_strata_with_refuses(rules: Vec<Value>, refuses: &[&str]) {
    let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in refuses {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ==============================================================================
// 0xE597 ANONYMITY_ZERO_EGRESS_BREACH — datalog rule aspect
// ==============================================================================

mod anonymity_e597 {
    use super::*;

    const REFUSE_0xE597_EGRESS: &str = "refuse_cacp_0xE597_egress_event_emitted";
    const REFUSE_0xE597_NO_COMMIT: &str = "refuse_cacp_0xE597_zero_egress_commitment_missing";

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

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(anonymity_zero_egress_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![pos("zero_egress_commitment", "is", "edb-only")]
    }

    #[test]
    fn strata_check_succeeds_over_the_anonymity_zero_egress_program() {
        assert_strata_with_refuses(
            anonymity_zero_egress_rules(),
            &[REFUSE_0xE597_EGRESS, REFUSE_0xE597_NO_COMMIT],
        );
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(anonymity_zero_egress_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_0xE597_EGRESS) && !fired(&resp, REFUSE_0xE597_NO_COMMIT)
    }

    fn fired_egress_facts() -> Vec<Value> {
        vec![
            pos("f1", "anonymity_flow", "\"yes\""),
            pos("f1", "egress_event", "\"e1\""),
        ]
    }

    #[test]
    fn d1_fires_iff_an_anonymity_flow_emits_an_egress_event() {
        let fired_case = derive([edb_marker_facts(), fired_egress_facts()]);
        assert!(
            fired(&fired_case, REFUSE_0xE597_EGRESS),
            "an anonymity flow emitting an egress event must fire D1; derived: {}",
            fired_case
        );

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
        assert!(
            neutered_silent(
                "anonymity_flow",
                vec![edb_marker_facts(), fired_egress_facts()]
            ),
            "neutered anonymity_flow kind gate must silence D1"
        );
    }

    #[test]
    fn d2_fires_iff_an_anonymity_flow_lacks_its_zero_egress_commitment() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("f2", "anonymity_flow", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE597_NO_COMMIT),
            "an anonymity flow with no recorded zero-egress commitment must fire D2; derived: {}",
            fired_case
        );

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

        let red = derive([edb_marker_facts(), fired_egress_facts()]);
        assert!(
            fired(&red, REFUSE_0xE597_EGRESS) && fired(&red, REFUSE_0xE597_NO_COMMIT),
            "the red-witness shape (egress present, commitment missing) must fire BOTH families"
        );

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
}

// ==============================================================================
// 0xE597 ANONYMITY_ZERO_EGRESS_BREACH — fixture-pair aspect
// ==============================================================================

mod anonymity_e597_fixture_pair {
    use super::*;

    const VALID_FIXTURE: &str = include_str!(
        "fixtures/cacp_e597_anonymity_zero_egress/cacp_anonymity_zero_egress_valid.ttl"
    );
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_e597_anonymity_zero_egress/cacp_anonymity_zero_egress_red_witness.ttl"
    );

    const REFUSE_0xE597_EGRESS: &str = "refuse_cacp_0xE597_egress_event_emitted";
    const REFUSE_0xE597_NO_COMMIT: &str = "refuse_cacp_0xE597_zero_egress_commitment_missing";

    const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.23-activity-1\"";
    const VALID_FLOW: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.1-flow-1\"";
    const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.23-activity-2\"";
    const RED_FLOW: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.2-flow-2\"";
    const RED_EGRESS: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.1-egress-1\"";

    #[test]
    fn fixture_pair_is_the_authored_referent() {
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
        let red_code: String = RED_WITNESS
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !red_code.contains("zeroEgressCommitment"),
            "red witness flow must lack its zero-egress commitment"
        );
        assert_ne!(VALID_ACT, RED_ACT);
        assert_ne!(VALID_FLOW, RED_FLOW);
        let _ = RED_EGRESS;
    }

    fn anonymity_zero_egress_e597_rules() -> Vec<Value> {
        let a = "?a";
        let e = "?e";
        vec![
            rule(
                pos(a, REFUSE_0xE597_EGRESS, "\"fired\""),
                vec![
                    pos(a, "anonymity_flow", "\"yes\""),
                    pos(a, "egress_event", e),
                ],
            ),
            rule(
                pos(a, REFUSE_0xE597_NO_COMMIT, "\"fired\""),
                vec![
                    pos(a, "anonymity_flow", "\"yes\""),
                    neg(a, "zero_egress_commitment", "\"recorded\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(anonymity_zero_egress_e597_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![pos("zero_egress_commitment", "is", "edb-only")]
    }

    #[test]
    fn strata_check_succeeds_over_the_e597_program() {
        assert_strata_with_refuses(
            anonymity_zero_egress_e597_rules(),
            &[REFUSE_0xE597_EGRESS, REFUSE_0xE597_NO_COMMIT],
        );
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(anonymity_zero_egress_e597_rules(), facts)
    }

    fn neutered_silent(predicate: &str, refuse: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, refuse)
    }

    #[test]
    fn d1_fires_iff_an_egress_event_is_emitted() {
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

        let clean = derive([
            edb_marker_facts(),
            vec![pos(RED_ACT, "anonymity_flow", "\"yes\"")],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE597_EGRESS),
            "a flow with zero egress events must NOT fire D1"
        );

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

    #[test]
    fn d2_fires_iff_the_zero_egress_commitment_is_missing() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos(RED_ACT, "anonymity_flow", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE597_NO_COMMIT),
            "a flow without a recorded zero-egress commitment must fire D2; derived: {}",
            fired_case
        );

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
        assert!(
            neutered_silent(
                "anonymity_flow",
                REFUSE_0xE597_NO_COMMIT,
                vec![vec![pos(RED_ACT, "anonymity_flow", "\"yes\"")]]
            ),
            "neutered anonymity_flow must silence D2"
        );
    }

    #[test]
    fn fixture_pair_poisons_map_to_the_e597_families() {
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
}

// ==============================================================================
// 0xE596 VARIANCE_POWER_MISSING — datalog rule aspect
// ==============================================================================

mod variance_e596 {
    use super::*;

    const REFUSE_R1: &str = "refuse_cacp_0xE596_stewardship_gift_variance_missing";
    const REFUSE_R2: &str = "refuse_cacp_0xE596_variance_claim_unauthorized";

    fn variance_power_rules() -> Vec<Value> {
        vec![
            rule(
                pos("?g", REFUSE_R1, "\"fired\""),
                vec![
                    pos("?g", "stewardship_gift", "\"yes\""),
                    neg("?g", "variance_power_clause", "\"yes\""),
                ],
            ),
            rule(
                pos("?g", REFUSE_R2, "\"fired\""),
                vec![
                    pos("?g", "variance_claim", "\"yes\""),
                    neg("?g", "delegated_variance_authority", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(variance_power_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("variance_power_clause", "is", "edb-only"),
            pos("delegated_variance_authority", "is", "edb-only"),
        ]
    }

    #[test]
    fn strata_check_succeeds_over_the_variance_power_program() {
        assert_strata_with_refuses(variance_power_rules(), &[REFUSE_R1, REFUSE_R2]);
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(variance_power_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_R1) && !fired(&resp, REFUSE_R2)
    }

    fn fired_gift_facts() -> Vec<Value> {
        vec![pos("g1", "stewardship_gift", "\"yes\"")]
    }

    #[test]
    fn r1_fires_iff_a_stewardship_gift_lacks_the_variance_power_clause() {
        let fired_case = derive([edb_marker_facts(), fired_gift_facts()]);
        assert!(
            fired(&fired_case, REFUSE_R1),
            "a stewardship gift with no variance_power_clause fact must fire R1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("g1", "stewardship_gift", "\"yes\""),
                pos("g1", "variance_power_clause", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R1),
            "a gift carrying a variance power clause must NOT fire R1"
        );

        let other_gift = derive([
            edb_marker_facts(),
            vec![
                pos("g1", "stewardship_gift", "\"yes\""),
                pos("g2", "variance_power_clause", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&other_gift, REFUSE_R1),
            "g1 with only g2's clause present must still fire R1"
        );

        let non_gift = derive([
            edb_marker_facts(),
            vec![
                pos("g9", "variance_power_clause", "\"yes\""),
                pos("g9", "donor_pledge", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&non_gift, REFUSE_R1) && !fired(&non_gift, REFUSE_R2),
            "non-stewardship-gift payloads must NOT fire R1 or R2"
        );

        assert!(
            neutered_silent(
                "stewardship_gift",
                vec![edb_marker_facts(), fired_gift_facts()]
            ),
            "neutered stewardship_gift predicate must silence R1"
        );
    }

    #[test]
    fn r2_fires_iff_a_variance_claim_has_no_delegated_authority() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("g1", "variance_claim", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R2),
            "a variance claim with no delegated authority fact must fire R2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("g1", "variance_claim", "\"yes\""),
                pos("g1", "delegated_variance_authority", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R2),
            "a variance claim backed by delegated authority must NOT fire R2"
        );

        let other_claim = derive([
            edb_marker_facts(),
            vec![
                pos("g1", "variance_claim", "\"yes\""),
                pos("g2", "delegated_variance_authority", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&other_claim, REFUSE_R2),
            "another gift's delegation must NOT satisfy g1's closure"
        );

        assert!(
            neutered_silent(
                "variance_claim",
                vec![
                    edb_marker_facts(),
                    vec![pos("g1", "variance_claim", "\"yes\"")]
                ]
            ),
            "neutered variance_claim must silence R2"
        );
    }
}

// ==============================================================================
// 0xE596 VARIANCE_POWER_MISSING — fixture-pair aspect
// ==============================================================================

mod variance_e596_fixture_pair {
    use super::*;

    const VALID_FIXTURE: &str = include_str!(
        "fixtures/cacp_e596_variance_power_missing/cacp_variance_power_missing_valid.ttl"
    );
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_e596_variance_power_missing/cacp_variance_power_missing_red_witness.ttl"
    );

    const REFUSE_0xE596_NO_CLAUSE: &str = "refuse_cacp_0xE596_variance_power_clause_missing";
    const REFUSE_0xE596_NO_ATTEST: &str = "refuse_cacp_0xE596_variance_power_attestation_missing";

    const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.21-activity-1\"";
    const VALID_INS: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.1-instrument-1\"";
    const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.21-activity-2\"";
    const RED_INS: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.2-instrument-2\"";

    #[test]
    fn fixture_pair_is_the_authored_referent() {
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
        for token in [
            "99999.2.21-activity-2",
            "99999.6.2-instrument-2",
            "Red witness",
            "restricted_gift_instrument",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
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
        assert_ne!(VALID_ACT, RED_ACT);
        assert_ne!(VALID_INS, RED_INS);
    }

    fn variance_power_missing_e596_rules() -> Vec<Value> {
        let a = "?a";
        let i = "?i";
        vec![
            rule(
                pos(a, REFUSE_0xE596_NO_CLAUSE, "\"fired\""),
                vec![
                    pos(a, "contribution", "\"yes\""),
                    pos(a, "contributes_under", i),
                    neg(i, "instrument_has_variance_power_clause", "\"yes\""),
                ],
            ),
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

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(variance_power_missing_e596_rules(), predicate)
    }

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

    #[test]
    fn strata_check_succeeds_over_the_e596_program() {
        assert_strata_with_refuses(
            variance_power_missing_e596_rules(),
            &[REFUSE_0xE596_NO_CLAUSE, REFUSE_0xE596_NO_ATTEST],
        );
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(variance_power_missing_e596_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_0xE596_NO_CLAUSE) && !fired(&resp, REFUSE_0xE596_NO_ATTEST)
    }

    #[test]
    fn d1_fires_iff_instrument_is_missing_the_variance_power_clause() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "contribution", "\"yes\""),
                pos(RED_ACT, "contributes_under", RED_INS),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE596_NO_CLAUSE),
            "instrument without a variance-power clause must fire D1; derived: {}",
            fired_case
        );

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

    #[test]
    fn d2_fires_iff_instrument_is_missing_the_board_variance_attestation() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "contribution", "\"yes\""),
                pos(RED_ACT, "contributes_under", RED_INS),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE596_NO_ATTEST),
            "instrument without a board variance attestation must fire D2; derived: {}",
            fired_case
        );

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

    #[test]
    fn fixture_pair_poisons_map_to_the_e596_families() {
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
}

// ==============================================================================
// 0xE592 CUSTODY_OR_POOLING_PROHIBITED — pooled custody datalog aspect
// ==============================================================================

mod pooled_custody_e592 {
    use super::*;

    const REFUSE_R1: &str = "refuse_cacp_0xE592_pooled_custody";
    const REFUSE_R2: &str = "refuse_cacp_0xE592_commingled_pool";
    const REFUSE_R3: &str = "refuse_cacp_0xE592_unlicensed_pool_operator";

    fn pooled_custody_rules() -> Vec<Value> {
        let e = "?e";
        let p = "?p";
        let o = "?o";
        vec![
            rule(
                pos(e, REFUSE_R1, "\"fired\""),
                vec![
                    pos(e, "sovereign_stewardship_asset", "\"yes\""),
                    neg(e, "sole_custody", "\"yes\""),
                ],
            ),
            rule(
                pos(p, REFUSE_R2, "\"fired\""),
                vec![
                    pos(p, "custody_pool", "\"yes\""),
                    neg(p, "segregated", "\"yes\""),
                ],
            ),
            rule(
                pos(o, REFUSE_R3, "\"fired\""),
                vec![
                    pos(o, "pool_operator", "\"yes\""),
                    neg(o, "holds_cpa_license", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(pooled_custody_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("sole_custody", "is", "edb-only"),
            pos("segregated", "is", "edb-only"),
            pos("holds_cpa_license", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(pooled_custody_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_R1) && !fired(&resp, REFUSE_R2) && !fired(&resp, REFUSE_R3)
    }

    #[test]
    fn r1_fires_iff_asset_lacks_sole_custody() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("a1", "sovereign_stewardship_asset", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R1),
            "sovereign-stewardship asset without a sole-custody marker must fire R1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "sovereign_stewardship_asset", "\"yes\""),
                pos("a1", "sole_custody", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R1),
            "solely-custodied asset must NOT fire R1; derived: {clean}"
        );

        let neutered_fires = derive_with_rules(
            neutered_rules("sole_custody"),
            [
                edb_marker_facts(),
                vec![
                    pos("a1", "sovereign_stewardship_asset", "\"yes\""),
                    pos("a1", "sole_custody", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&neutered_fires, REFUSE_R1),
            "neutered sole_custody must make the sole-custodied asset fire R1 (mutation kill)"
        );
        assert!(
            neutered_silent(
                "sovereign_stewardship_asset",
                vec![vec![pos("a1", "sole_custody", "\"yes\"")]],
            ),
            "neutered sovereign_stewardship_asset body atom must silence the family (no vacuous fire)"
        );
    }

    #[test]
    fn r2_fires_iff_pool_not_segregated() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("p1", "custody_pool", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R2),
            "unsegregated custody pool must fire R2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("p1", "custody_pool", "\"yes\""),
                pos("p1", "segregated", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R2),
            "segregated custody pool must NOT fire R2; derived: {clean}"
        );

        let neutered_fires = derive_with_rules(
            neutered_rules("segregated"),
            [
                edb_marker_facts(),
                vec![
                    pos("p1", "custody_pool", "\"yes\""),
                    pos("p1", "segregated", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&neutered_fires, REFUSE_R2),
            "neutered segregated must make the segregated pool fire R2 (mutation kill)"
        );
    }

    #[test]
    fn r3_fires_iff_operator_unlicensed() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("o1", "pool_operator", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R3),
            "unlicensed pool operator must fire R3; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("o1", "pool_operator", "\"yes\""),
                pos("o1", "holds_cpa_license", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R3),
            "CPA-licensed pool operator must NOT fire R3; derived: {clean}"
        );

        let neutered_fires = derive_with_rules(
            neutered_rules("holds_cpa_license"),
            [
                edb_marker_facts(),
                vec![
                    pos("o1", "pool_operator", "\"yes\""),
                    pos("o1", "holds_cpa_license", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&neutered_fires, REFUSE_R3),
            "neutered holds_cpa_license must make the licensed operator fire R3 (mutation kill)"
        );
    }

    #[test]
    fn families_fire_independently() {
        let all_clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "sovereign_stewardship_asset", "\"yes\""),
                pos("a1", "sole_custody", "\"yes\""),
                pos("p1", "custody_pool", "\"yes\""),
                pos("p1", "segregated", "\"yes\""),
                pos("o1", "pool_operator", "\"yes\""),
                pos("o1", "holds_cpa_license", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&all_clean, REFUSE_R1)
                && !fired(&all_clean, REFUSE_R2)
                && !fired(&all_clean, REFUSE_R3),
            "fully clean estate must not fire any 0xE592 family; derived: {all_clean}"
        );

        let pool_only = derive([
            edb_marker_facts(),
            vec![pos("p9", "custody_pool", "\"yes\"")],
        ]);
        assert!(
            fired(&pool_only, REFUSE_R2)
                && !fired(&pool_only, REFUSE_R1)
                && !fired(&pool_only, REFUSE_R3),
            "pool-only violation must fire R2 exactly; derived: {pool_only}"
        );
    }

    #[test]
    fn stratification_is_lawful_for_the_pooled_custody_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": pooled_custody_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only pooled-custody family: {resp}"
        );
    }
}

// ==============================================================================
// PROPOSED 0xE158 tenant-bulkhead-scale — datalog aspect
// ==============================================================================

mod tenant_bulkhead_e158 {
    use super::*;

    const DL_FIXTURE: &str = include_str!("cacp_tenant_bulkhead_scale_e158.dl");
    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_tenant_bulkhead_scale/cacp_tenant_bulkhead_scale_valid.ttl");
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_tenant_bulkhead_scale/cacp_tenant_bulkhead_scale_red_witness.ttl"
    );

    const REFUSE_B1: &str = "refuse_cacp_0xE158_bulkhead_unscoped";
    const REFUSE_B2: &str = "refuse_cacp_0xE158_bulkhead_cross_tenant";
    const REFUSE_B3: &str = "refuse_cacp_0xE158_bulkhead_evidence_outside";

    fn subject_blocks(fixture: &str) -> Vec<(String, String)> {
        let mut blocks = Vec::new();
        let mut cur_subject: Option<String> = None;
        let mut cur_body = String::new();
        for line in fixture.lines() {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("<urn:oid:") {
                if let Some(close) = rest.find('>') {
                    if let Some(subj) = cur_subject.take() {
                        blocks.push((subj, std::mem::take(&mut cur_body)));
                    }
                    cur_subject = Some(format!("urn:oid:{}", &rest[..close]));
                    cur_body.push_str(&rest[close..]);
                    cur_body.push('\n');
                    if trimmed.ends_with(" .") {
                        if let Some(subj) = cur_subject.take() {
                            blocks.push((subj, std::mem::take(&mut cur_body)));
                        }
                    }
                    continue;
                }
            }
            if cur_subject.is_some() {
                cur_body.push_str(line);
                cur_body.push('\n');
                if line.trim_end().ends_with(" .") || line.trim() == "." {
                    if let Some(subj) = cur_subject.take() {
                        blocks.push((subj, std::mem::take(&mut cur_body)));
                    }
                }
            }
        }
        if let Some(subj) = cur_subject.take() {
            blocks.push((subj, cur_body));
        }
        blocks
    }

    fn literal(block: &str, pred: &str) -> Option<String> {
        let marker = format!("cacp:{pred} \"");
        let start = block.find(&marker)?;
        let after = &block[start + marker.len()..];
        let end = after.find('"')?;
        Some(after[..end].to_string())
    }

    fn prov_used(block: &str) -> Option<String> {
        let marker = "prov:used <";
        let start = block.find(marker)?;
        let after = &block[start + marker.len()..];
        let end = after.find('>')?;
        Some(after[..end].to_string())
    }

    fn projected_facts(fixture: &str) -> Vec<Vec<Value>> {
        let mut out: Vec<Vec<Value>> = Vec::new();
        for (subject, block) in subject_blocks(fixture) {
            match literal(&block, "recordKind").as_deref() {
                Some("tenant_scale_record") => {
                    out.push(vec![
                        pos(&subject, "tenant_scale_record", "\"yes\""),
                        match literal(&block, "hasBulkheadScope") {
                            Some(_) => pos(&subject, "tenant_bulkhead_scoped", "\"yes\""),
                            None => pos(&subject, "bulkhead_scope_missing", "\"yes\""),
                        },
                        match literal(&block, "foreignBulkheadBinding") {
                            Some(_) => pos(&subject, "foreign_bulkhead_bound", "\"yes\""),
                            None => pos(&subject, "no_foreign_binding", "\"yes\""),
                        },
                    ]);
                }
                Some("tenant_scale_admission") => {
                    let fact = match prov_used(&block) {
                        Some(r) => pos(&subject, "admission_evidence", &r),
                        None => pos(&subject, "admission_evidence_missing", "\"yes\""),
                    };
                    out.push(vec![
                        pos(&subject, "tenant_scale_admission", "\"yes\""),
                        fact,
                    ]);
                }
                _ => {}
            }
        }
        out
    }

    fn projected_scopes(fixture: &str) -> Vec<String> {
        let mut scopes = std::collections::BTreeSet::new();
        for (_, block) in subject_blocks(fixture) {
            if let Some(s) = literal(&block, "hasBulkheadScope") {
                scopes.insert(s);
            }
        }
        scopes.into_iter().collect()
    }

    fn bulkhead_rules() -> Vec<Value> {
        let r = "?r";
        let a = "?a";
        let e = "?e";
        vec![
            rule(
                pos(r, REFUSE_B1, "\"fired\""),
                vec![
                    pos(r, "tenant_scale_record", "\"yes\""),
                    neg(r, "tenant_bulkhead_scoped", "\"yes\""),
                ],
            ),
            rule(
                pos(r, REFUSE_B2, "\"fired\""),
                vec![
                    pos(r, "tenant_scale_record", "\"yes\""),
                    pos(r, "tenant_bulkhead_scoped", "\"yes\""),
                    pos(r, "foreign_bulkhead_bound", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_B3, "\"fired\""),
                vec![
                    pos(a, "tenant_scale_admission", "\"yes\""),
                    pos(a, "admission_evidence", e),
                    neg(e, "tenant_bulkhead_scoped", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(bulkhead_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![pos("tenant_bulkhead_scoped", "is", "edb-only")]
    }

    #[test]
    fn strata_check_succeeds_over_the_bulkhead_program() {
        let _ = edb_marker_facts();
        assert_strata_with_refuses(bulkhead_rules(), &[REFUSE_B1, REFUSE_B2, REFUSE_B3]);
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(bulkhead_rules(), facts)
    }

    #[test]
    fn authored_surfaces_carry_the_e158_law() {
        for token in [
            "refuse_cacp_0xE158_bulkhead_unscoped",
            "refuse_cacp_0xE158_bulkhead_cross_tenant",
            "refuse_cacp_0xE158_bulkhead_evidence_outside",
            "D4I-DEEP4",
            "PROPOSED 0xE158",
        ] {
            assert!(
                DL_FIXTURE.contains(token),
                "the .dl referent must carry {token}"
            );
        }
        assert!(!projected_facts(VALID_FIXTURE).is_empty());
        assert!(!projected_facts(RED_WITNESS).is_empty());
        for fixture in [VALID_FIXTURE, RED_WITNESS] {
            let mut count = 0;
            for (_, block) in subject_blocks(fixture) {
                if let Some(d) = literal(&block, "hasEvidenceDigest") {
                    let payload = d
                        .strip_prefix("ni:///sha-512;")
                        .expect("digest must be an ni:///sha-512; form");
                    assert_eq!(
                        payload.len(),
                        86,
                        "ni:///sha-512; payload must be 86-char unpadded Base64url, got {}",
                        payload.len()
                    );
                    count += 1;
                    let _ = count;
                }
            }
            assert!(count >= 3, "fixture must carry >=3 digests, got {count}");
        }
    }

    #[test]
    fn valid_fleet_at_scale_fires_nothing() {
        let facts = projected_facts(VALID_FIXTURE);
        let scopes = projected_scopes(VALID_FIXTURE);
        assert!(
            scopes.len() >= 3,
            "the valid fixture must carry a >=3-tenant bulkhead fleet, got {scopes:?}"
        );
        let resp = derive(facts);
        assert!(!fired(&resp, REFUSE_B1), "scoped fleet must not fire B1");
        assert!(
            !fired(&resp, REFUSE_B2),
            "fleet without foreign bindings must not fire B2"
        );
        assert!(
            !fired(&resp, REFUSE_B3),
            "fleet with in-bulkhead evidence must not fire B3"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_own_families() {
        let facts = projected_facts(RED_WITNESS);
        let resp = derive(facts);

        let p1 = "urn:oid:1.3.6.1.4.1.99999.9.42-rec-P1";
        assert!(fired_on(&resp, REFUSE_B1, p1), "Poison (a) must fire B1");
        assert!(
            !fired_on(&resp, REFUSE_B2, p1),
            "unscoped record without foreign binding must not fire B2"
        );

        let p2 = "urn:oid:1.3.6.1.4.1.99999.9.42-rec-P2";
        assert!(fired_on(&resp, REFUSE_B2, p2), "Poison (b) must fire B2");
        assert!(
            !fired_on(&resp, REFUSE_B1, p2),
            "scoped record must not fire B1"
        );

        let adm = "urn:oid:1.3.6.1.4.1.99999.9.42-adm-P";
        assert!(fired_on(&resp, REFUSE_B3, adm), "Poison (c) must fire B3");
        let p3 = "urn:oid:1.3.6.1.4.1.99999.9.42-rec-P3";
        assert!(
            fired_on(&resp, REFUSE_B1, p3),
            "P3 is itself unscoped, so B1 fires on it too"
        );
    }

    #[test]
    fn neutered_body_predicates_silence_the_families() {
        let red_facts = projected_facts(RED_WITNESS);
        let valid_facts = projected_facts(VALID_FIXTURE);

        for (predicate, heads) in [
            ("tenant_scale_record", vec![REFUSE_B1, REFUSE_B2]),
            ("foreign_bulkhead_bound", vec![REFUSE_B2]),
            ("tenant_scale_admission", vec![REFUSE_B3]),
            ("admission_evidence", vec![REFUSE_B3]),
        ] {
            let resp = derive_with_rules(neutered_rules(predicate), red_facts.clone());
            for head in heads {
                assert!(
                    !fired(&resp, head),
                    "neutered {predicate} must silence {head}; derived: {resp}"
                );
            }
        }

        let scoped_red = derive_with_rules(neutered_rules("tenant_bulkhead_scoped"), red_facts);
        assert!(
            !fired(&scoped_red, REFUSE_B2),
            "neutered tenant_bulkhead_scoped must silence B2: {scoped_red}"
        );
        let scoped_valid = derive_with_rules(neutered_rules("tenant_bulkhead_scoped"), valid_facts);
        assert!(
            fired(&scoped_valid, REFUSE_B1),
            "neutered tenant_bulkhead_scoped must flip B1 ON for the valid fleet: {scoped_valid}"
        );
    }

    #[test]
    fn scope_removal_shim_flips_the_projection() {
        let line = "cacp:hasBulkheadScope \"did:web:tenant-a\" ;";
        let shimmed = VALID_FIXTURE.replacen(line, "", 1);
        assert_ne!(shimmed, VALID_FIXTURE, "shim must actually mutate the text");
        let resp = derive(projected_facts(&shimmed));
        let rec1 = "urn:oid:1.3.6.1.4.1.99999.9.41-rec-1";
        assert!(
            fired_on(&resp, REFUSE_B1, rec1),
            "scope-removal shim must flip B1 on rec-1"
        );
        let clean = derive(projected_facts(VALID_FIXTURE));
        assert!(
            !fired_on(&clean, REFUSE_B1, rec1),
            "unshimmed fleet must keep rec-1 silent"
        );
    }
}
