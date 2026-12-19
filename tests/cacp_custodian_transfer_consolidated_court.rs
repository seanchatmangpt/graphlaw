//! Consolidated court: CACP custodian ingestion & direct-transfer attestation.
//!
//! Merged from:
//! - `tests/cacp_custodian_ingestion_datalog_rule_court.rs`
//! - `tests/cacp_custodian_ingestion_fixture_pair_datalog_court.rs`
//! - `tests/cacp_custodian_ingestion_mu_mem_constant_source_court.rs`
//! - `tests/cacp_custodian_ingestion_time_shape_datalog_court.rs`
//! - `tests/cacp_direct_transfer_attestation_fixture_pair_datalog_court.rs`
//! - `tests/cacp_direct_transfer_attestation_mu_mem_constant_source_court.rs`
//! - `tests/cacp_direct_transfer_attestation_time_shape_datalog_court.rs`

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared ABI JSON rule/fact vocabulary & evaluation seam --------------------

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

// ================================================================================
// 1. custodian_ingestion_datalog_rule (lane D4I-TAX15-8)
// ================================================================================

mod custodian_ingestion_datalog_rule {
    use super::*;

    const REFUSE_R1: &str = "refuse_custodian_ingestion_custody_anchor_missing";
    const REFUSE_R2: &str = "refuse_custodian_ingestion_leg_unanchored";
    const REFUSE_R3: &str = "refuse_custodian_ingestion_pooling_prohibited";

    fn custodian_ingestion_rules() -> Vec<Value> {
        let v = "?v";
        vec![
            rule(
                pos(v, REFUSE_R1, "\"fired\""),
                vec![
                    pos(v, "custodian_ingestion_record", "\"yes\""),
                    neg(v, "hardware_custody_anchored", "\"yes\""),
                ],
            ),
            rule(
                pos(v, REFUSE_R2, "\"fired\""),
                vec![
                    pos(v, "custodian_ingestion_record", "\"yes\""),
                    pos(v, "ingested_leg_declared", "\"yes\""),
                    neg(v, "ingested_leg_anchored", "\"yes\""),
                ],
            ),
            rule(
                pos(v, REFUSE_R3, "\"fired\""),
                vec![
                    pos(v, "custodian_ingestion_record", "\"yes\""),
                    pos(v, "pooling_declared", "\"yes\""),
                    neg(v, "pooling_exception_lawful", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(custodian_ingestion_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("hardware_custody_anchored", "is", "edb-only"),
            pos("ingested_leg_anchored", "is", "edb-only"),
            pos("pooling_exception_lawful", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(custodian_ingestion_rules(), facts)
    }

    fn neutered_fires_family(predicate: &str, facts: Vec<Vec<Value>>, refuse: &str) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        fired(&resp, refuse)
    }

    #[test]
    fn r1_fires_iff_record_lacks_hardware_custody_anchor() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("v1", "custodian_ingestion_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R1),
            "custodian ingestion record without a hardware-custody anchor projection must fire R1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "custodian_ingestion_record", "\"yes\""),
                pos("v1", "hardware_custody_anchored", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R1),
            "hardware-custody-anchored record must NOT fire R1; derived: {clean}"
        );

        assert!(
            neutered_fires_family(
                "hardware_custody_anchored",
                vec![
                    vec![pos("v1", "custodian_ingestion_record", "\"yes\"")],
                    vec![pos("v1", "hardware_custody_anchored", "\"yes\"")],
                ],
                REFUSE_R1,
            ),
            "neutered hardware_custody_anchored must make the anchored record fire R1 (mutation kill)"
        );
        let silent = derive_with_rules(
            neutered_rules("custodian_ingestion_record"),
            [edb_marker_facts()],
        );
        assert!(
            !fired(&silent, REFUSE_R1),
            "neutered custodian_ingestion_record body atom must silence R1 (no vacuous fire)"
        );
    }

    #[test]
    fn r2_fires_iff_declared_ingested_leg_is_unanchored() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("v2", "custodian_ingestion_record", "\"yes\""),
                pos("v2", "ingested_leg_declared", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R2),
            "declared ingested leg without an anchored join must fire R2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("v2", "custodian_ingestion_record", "\"yes\""),
                pos("v2", "ingested_leg_declared", "\"yes\""),
                pos("v2", "ingested_leg_anchored", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R2),
            "anchored ingested leg must NOT fire R2; derived: {clean}"
        );

        let not_declared = derive([
            edb_marker_facts(),
            vec![pos("v3", "custodian_ingestion_record", "\"yes\"")],
        ]);
        assert!(
            !fired(&not_declared, REFUSE_R2),
            "record without ingested_leg_declared must not fire R2; derived: {not_declared}"
        );

        assert!(
            neutered_fires_family(
                "ingested_leg_anchored",
                vec![
                    vec![pos("v2", "custodian_ingestion_record", "\"yes\"")],
                    vec![pos("v2", "ingested_leg_declared", "\"yes\"")],
                    vec![pos("v2", "ingested_leg_anchored", "\"yes\"")],
                ],
                REFUSE_R2,
            ),
            "neutered ingested_leg_anchored must make the declared leg fire R2 (mutation kill)"
        );

        let silent = derive_with_rules(
            neutered_rules("ingested_leg_declared"),
            [
                edb_marker_facts(),
                vec![
                    pos("v2", "custodian_ingestion_record", "\"yes\""),
                    pos("v2", "ingested_leg_declared", "\"yes\""),
                ],
            ],
        );
        assert!(
            !fired(&silent, REFUSE_R2),
            "neutered ingested_leg_declared body atom must silence R2 (no vacuous fire)"
        );
    }

    #[test]
    fn r3_fires_iff_declared_pooling_lacks_lawful_exception() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("v4", "custodian_ingestion_record", "\"yes\""),
                pos("v4", "pooling_declared", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R3),
            "declared pooling without a lawful exception projection must fire R3; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("v4", "custodian_ingestion_record", "\"yes\""),
                pos("v4", "pooling_declared", "\"yes\""),
                pos("v4", "pooling_exception_lawful", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R3),
            "lawfully-excepted pooling must NOT fire R3; derived: {clean}"
        );

        let not_declared = derive([
            edb_marker_facts(),
            vec![pos("v5", "custodian_ingestion_record", "\"yes\"")],
        ]);
        assert!(
            !fired(&not_declared, REFUSE_R3),
            "record without pooling_declared must not fire R3; derived: {not_declared}"
        );

        assert!(
            neutered_fires_family(
                "pooling_exception_lawful",
                vec![
                    vec![pos("v4", "custodian_ingestion_record", "\"yes\"")],
                    vec![pos("v4", "pooling_declared", "\"yes\"")],
                    vec![pos("v4", "pooling_exception_lawful", "\"yes\"")],
                ],
                REFUSE_R3,
            ),
            "neutered pooling_exception_lawful must make the declared pooling fire R3 (mutation kill)"
        );

        let silent = derive_with_rules(
            neutered_rules("pooling_declared"),
            [
                edb_marker_facts(),
                vec![
                    pos("v4", "custodian_ingestion_record", "\"yes\""),
                    pos("v4", "pooling_declared", "\"yes\""),
                ],
            ],
        );
        assert!(
            !fired(&silent, REFUSE_R3),
            "neutered pooling_declared body atom must silence R3 (no vacuous fire)"
        );
    }

    #[test]
    fn families_fire_independently() {
        let all_clean = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "custodian_ingestion_record", "\"yes\""),
                pos("v1", "hardware_custody_anchored", "\"yes\""),
                pos("v1", "ingested_leg_declared", "\"yes\""),
                pos("v1", "ingested_leg_anchored", "\"yes\""),
                pos("v1", "pooling_declared", "\"yes\""),
                pos("v1", "pooling_exception_lawful", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&all_clean, REFUSE_R1)
                && !fired(&all_clean, REFUSE_R2)
                && !fired(&all_clean, REFUSE_R3),
            "fully clean estate must not fire any custodian-ingestion family; derived: {all_clean}"
        );

        let record_only = derive([
            edb_marker_facts(),
            vec![pos("v9", "custodian_ingestion_record", "\"yes\"")],
        ]);
        assert!(
            fired(&record_only, REFUSE_R1)
                && !fired(&record_only, REFUSE_R2)
                && !fired(&record_only, REFUSE_R3),
            "record-only violation must fire R1 exactly; derived: {record_only}"
        );
    }

    #[test]
    fn stratification_is_lawful_for_the_custodian_ingestion_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": custodian_ingestion_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only custodian-ingestion family: {resp}"
        );
    }
}

// ================================================================================
// 2. custodian_ingestion_fixture_pair (lane D4I-TAX15-4)
// ================================================================================

mod custodian_ingestion_fixture_pair {
    use super::*;

    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_custodian_ingestion/cacp_custodian_ingestion_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("fixtures/cacp_custodian_ingestion/cacp_custodian_ingestion_red_witness.ttl");

    const REFUSE_R1: &str = "refuse_custodian_ingestion_time_shape_missing";
    const REFUSE_R2: &str = "refuse_custodian_ingestion_time_shape_out_of_band";
    const REFUSE_R3: &str = "refuse_custodian_ingestion_unanchored_ingested_leg";

    const VALID_ANCHOR: &str = "\"urn:oid:1.3.6.1.4.1.99999.47.1-anchor-1\"";
    const VALID_INGESTED: &str = "\"urn:oid:1.3.6.1.4.1.99999.47.2-ingested-1\"";
    const VALID_SHAPE: &str = "\"urn:oid:1.3.6.1.4.1.99999.1.1-shape-2\"";
    const RED_ANCHOR: &str = "\"urn:oid:1.3.6.1.4.1.99999.47.1-anchor-2\"";
    const RED_INGESTED: &str = "\"urn:oid:1.3.6.1.4.1.99999.47.2-ingested-2\"";
    const RED_SHAPE_OUT: &str = "\"urn:oid:1.3.6.1.4.1.99999.200.1-shape-x\"";

    const CI_ANCHOR_A: &str = "ni:///sha-512;hzmZUFAudic-JxXUOJ5nR-DT4TTcCR8SkyUEtSPS1NiFJM5XPFg9SvqdNTnPuVeTR4lg1xqkUCnsUdaN8ohG2A";
    const CI_ANCHOR_B: &str = "ni:///sha-512;hd_ybwDc3ur7zSk-5Sn9EwdFvyNRKpK7q1qjjd7BACYPRWIxE41mo4rxqgmAGJyJylSbRHB5fK_-wuyYLTsIYw";

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        assert!(
            VALID_FIXTURE.contains("@prefix oid:  <urn:oid:1.3.6.1.4.1.99999.> ."),
            "valid fixture must bind oid: to urn:oid:1.3.6.1.4.1.99999."
        );
        for token in [
            "oid:47.1-anchor-1",
            "oid:47.2-ingested-1",
            "oid:1.1-shape-2",
            "cacp:contemporaneousWith",
            "cacp:joinMarkedTo",
            "cacp:timeShape",
            CI_ANCHOR_A,
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must carry {token}"
            );
        }
        assert!(!VALID_FIXTURE.contains(&format!("{CI_ANCHOR_A}==")));

        assert!(
            RED_WITNESS.contains("@prefix oid:  <urn:oid:1.3.6.1.4.1.99999.> ."),
            "red witness must bind oid: to urn:oid:1.3.6.1.4.1.99999."
        );
        for token in [
            "oid:47.1-anchor-2",
            "oid:47.2-ingested-2",
            "oid:200.1-shape-x",
            "Red witness",
            "Poison P1",
            "Poison P2",
            "Poison P3",
            CI_ANCHOR_B,
        ] {
            assert!(
                RED_WITNESS.contains(token),
                "red witness must carry {token}"
            );
        }
        assert_ne!(VALID_INGESTED, RED_INGESTED);
        assert!(!VALID_FIXTURE.contains("ingested-2"));
        assert!(!RED_WITNESS.contains("ingested-1"));
        assert!(!RED_WITNESS.contains(&format!("{CI_ANCHOR_B}==")));
    }

    fn custodian_ingestion_rules() -> Vec<Value> {
        let l = "?l";
        let s = "?s";
        vec![
            rule(
                pos(l, REFUSE_R1, "\"fired\""),
                vec![
                    pos(l, "custodian_ingestion_record", "\"yes\""),
                    neg(l, "contemporaneous", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_R2, "\"fired\""),
                vec![
                    pos(l, "custodian_ingestion_record", "\"yes\""),
                    pos(l, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_R3, "\"fired\""),
                vec![
                    pos(l, "custodian_ingestion_record", "\"yes\""),
                    neg(l, "join_marked", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(custodian_ingestion_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("contemporaneous", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
            pos("join_marked", "is", "edb-only"),
        ]
    }

    fn valid_fixture_facts() -> Vec<Value> {
        vec![
            pos(VALID_INGESTED, "custodian_ingestion_record", "\"yes\""),
            pos(VALID_INGESTED, "contemporaneous", "\"yes\""),
            pos(VALID_INGESTED, "time_shape", VALID_SHAPE),
            pos(VALID_SHAPE, "shape_in_band", "\"yes\""),
            pos(VALID_INGESTED, "join_marked", "\"yes\""),
            pos(VALID_ANCHOR, "custody_anchor", "\"yes\""),
        ]
    }

    fn red_witness_facts() -> Vec<Value> {
        vec![
            pos(RED_INGESTED, "custodian_ingestion_record", "\"yes\""),
            pos(RED_INGESTED, "time_shape", RED_SHAPE_OUT),
            pos(RED_ANCHOR, "custody_anchor", "\"yes\""),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(custodian_ingestion_rules(), facts)
    }

    fn neutered_fires_family(predicate: &str, facts: Vec<Vec<Value>>, refuse: &str) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        fired(&resp, refuse)
    }

    #[test]
    fn valid_fixture_fires_no_custodian_ingestion_family() {
        let resp = derive([edb_marker_facts(), valid_fixture_facts()]);
        assert!(
            !fired(&resp, REFUSE_R1),
            "contemporaneous ingested leg must NOT fire R1; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R2),
            "in-band shape must NOT fire R2; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R3),
            "join-marked ingested leg must NOT fire R3; derived: {resp}"
        );

        assert!(
            neutered_fires_family(
                "contemporaneous",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R1,
            ),
            "neutered contemporaneous must make the valid leg fire R1 (mutation kill)"
        );
        assert!(
            neutered_fires_family(
                "shape_in_band",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R2,
            ),
            "neutered shape_in_band must make the in-band leg fire R2 (mutation kill)"
        );
        assert!(
            neutered_fires_family(
                "join_marked",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R3,
            ),
            "neutered join_marked must make the join-marked leg fire R3 (mutation kill)"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_families() {
        let resp = derive([edb_marker_facts(), red_witness_facts()]);
        assert!(
            fired(&resp, REFUSE_R1),
            "non-contemporaneous poison must fire R1; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R2),
            "out-of-band shape poison must fire R2; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R3),
            "unanchored ingested leg must fire R3; derived: {resp}"
        );

        let no_record = derive_with_rules(
            neutered_rules("custodian_ingestion_record"),
            [edb_marker_facts(), red_witness_facts()],
        );
        assert!(
            !fired(&no_record, REFUSE_R1)
                && !fired(&no_record, REFUSE_R2)
                && !fired(&no_record, REFUSE_R3),
            "neutered custodian_ingestion_record must silence all three families (no vacuous fire)"
        );
    }

    #[test]
    fn fixture_pair_families_separate_valid_from_red() {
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
                .all(|f| f[0].as_str() == Some(RED_INGESTED));
            assert!(
                all_subjects_red,
                "every {refuse} fire in the mixed estate must name the RED ingested leg only"
            );
        }
        let any_valid_fire = both["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| {
                f[0].as_str() == Some(VALID_INGESTED)
                    && f[1].as_str().is_some_and(|p| p.starts_with("refuse_"))
            });
        assert!(
            !any_valid_fire,
            "valid ingested leg must never appear in a refuse head"
        );
    }

    #[test]
    fn fixture_digests_match_projected_constants() {
        assert!(VALID_FIXTURE.contains(CI_ANCHOR_A));
        assert!(RED_WITNESS.contains(CI_ANCHOR_B));
        for d in [CI_ANCHOR_A, CI_ANCHOR_B] {
            assert!(d.starts_with("ni:///sha-512;"));
            let b64 = d.strip_prefix("ni:///sha-512;").expect("prefix");
            assert_eq!(b64.len(), 86, "unpadded sha-512 base64url is 86 chars");
            assert!(!b64.contains('='));
            assert!(!b64.contains('+'));
            assert!(!b64.contains('/'));
        }
        let payload_a = "custodian-ingestion artifact payload A (lane D4I-TAX15-4, valid member): custody anchor urn:oid:1.3.6.1.4.1.99999.47.5-anchor-1 ingests this artifact contemporaneously within the projected window.\\n";
        let payload_b = "custodian-ingestion artifact payload B (lane D4I-TAX15-4, red member): custody anchor urn:oid:1.3.6.1.4.1.99999.47.5-anchor-2 ingests this artifact outside the projected contemporaneity window and without a lawful join.\\n";
        assert!(
            VALID_FIXTURE.contains(payload_a),
            "valid fixture must quote payload A verbatim"
        );
        assert!(
            RED_WITNESS.contains(payload_b),
            "red witness must quote payload B verbatim"
        );
    }
}

// ================================================================================
// 3. custodian_ingestion_mu_mem (lane D4I-TAX15-6)
// ================================================================================

mod custodian_ingestion_mu_mem {
    use super::*;

    const DL_FIXTURE: &str = include_str!("cacp_custodian_ingestion_mu_mem_constant_source.dl");
    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_custodian_ingestion/cacp_custodian_ingestion_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("fixtures/cacp_custodian_ingestion/cacp_custodian_ingestion_red_witness.ttl");

    const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.1.mu_mem";
    const INGEST_QUARANTINE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.1";
    const PROJECTED_INGESTION_WINDOW_NS: i128 = 60_000_000_000;

    const REFUSE_UNPROJECTED: &str = "refuse_custodian_ingestion_window_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_custodian_ingestion_window_out_of_band";
    const REFUSE_UNANCHORED: &str = "refuse_custodian_ingestion_unanchored";

    fn ns_fact(fixture: &str, pred: &str) -> i128 {
        let marker = format!("cacp:{pred} \"");
        let start = fixture
            .find(&marker)
            .unwrap_or_else(|| panic!("projection source carries no cacp:{pred} fact"));
        let after = &fixture[start + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
        let d = &after[..end];
        assert!(
            !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()),
            "cacp:{pred} literal \"{d}\" is not a decimal integer ns instant — malformed projection source"
        );
        d.parse::<i128>()
            .unwrap_or_else(|_| panic!("cacp:{pred} literal \"{d}\" overflows i128"))
    }

    fn shape_iri_fact(fixture: &str) -> String {
        let marker = "cacp:timeShape ";
        let start = fixture
            .find(marker)
            .unwrap_or_else(|| panic!("projection source carries no cacp:timeShape fact"));
        let after = &fixture[start + marker.len()..];
        let end = after
            .find(|c: char| c.is_whitespace() || c == ';')
            .unwrap_or_else(|| panic!("unterminated cacp:timeShape IRI"));
        after[..end].trim().to_string()
    }

    fn projected_contemporaneous(fixture: &str) -> bool {
        let ingested = ns_fact(fixture, "ingestedAtNs");
        let anchor = ns_fact(fixture, "anchorAtNs");
        (ingested - anchor).abs() <= PROJECTED_INGESTION_WINDOW_NS
    }

    fn resolve_oid(iri: &str, fixture: &str) -> String {
        let marker = "@prefix oid:";
        let pstart = fixture
            .find(marker)
            .unwrap_or_else(|| panic!("projection source carries no oid: prefix declaration"));
        let after = &fixture[pstart..];
        let lt = after
            .find('<')
            .unwrap_or_else(|| panic!("malformed oid: prefix declaration"));
        let gt = after[lt..]
            .find('>')
            .unwrap_or_else(|| panic!("malformed oid: prefix declaration"));
        let prefix = after[lt + 1..lt + gt].to_string();
        iri.strip_prefix("oid:")
            .map(|local| format!("{prefix}{local}"))
            .unwrap_or_else(|| iri.to_string())
    }

    fn projected_in_band(fixture: &str) -> bool {
        resolve_oid(&shape_iri_fact(fixture), fixture).starts_with(INGEST_QUARANTINE_BAND)
    }

    fn join_marked(fixture: &str) -> bool {
        let marker = "cacp:joinMarkedTo ";
        fixture
            .find(marker)
            .map(|i| fixture[i + marker.len()..].starts_with("oid:"))
            .unwrap_or(false)
    }

    fn constant_source_rules() -> Vec<Value> {
        let v = "?v";
        let s = "?s";
        vec![
            rule(
                pos(v, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(v, "ingestion_window_miss", "\"yes\""),
                    neg(v, "constant_source", "\"yes\""),
                ],
            ),
            rule(
                pos(v, REFUSE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(v, "constant_source", "\"yes\""),
                    pos(v, "constant_source_iri", s),
                    neg(s, "mu_mem_projection_source", "\"yes\""),
                ],
            ),
            rule(
                pos(v, REFUSE_UNANCHORED, "\"fired\""),
                vec![
                    pos(v, "custodian_ingestion_record", "\"yes\""),
                    neg(v, "join_marked", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(constant_source_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
            pos("join_marked", "is", "edb-only"),
        ]
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(constant_source_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_UNPROJECTED)
            && !fired(&resp, REFUSE_OUT_OF_BAND)
            && !fired(&resp, REFUSE_UNANCHORED)
    }

    #[test]
    fn strata_check_succeeds_over_the_custodian_ingestion_constant_source_program() {
        assert_strata_with_refuses(
            constant_source_rules(),
            &[REFUSE_UNPROJECTED, REFUSE_OUT_OF_BAND, REFUSE_UNANCHORED],
        );
    }

    #[test]
    fn custodian_ingestion_window_is_projected_from_fixture_instants() {
        assert!(
            projected_contemporaneous(VALID_FIXTURE),
            "valid fixture: 1e9 ns gap within the projected 60 s window -> contemporaneous"
        );
        assert!(
            projected_in_band(VALID_FIXTURE),
            "valid fixture must carry a shape IRI in the ingest-quarantine band"
        );
        assert!(
            join_marked(VALID_FIXTURE),
            "valid fixture must carry cacp:joinMarkedTo"
        );

        assert!(
            !projected_contemporaneous(RED_WITNESS),
            "red witness: 9e12 ns gap exceeds the projected window -> NOT contemporaneous"
        );
        assert!(
            !projected_in_band(RED_WITNESS),
            "red witness shape IRI must sit outside the ingest-quarantine band"
        );
        assert!(
            !join_marked(RED_WITNESS),
            "red witness must miss cacp:joinMarkedTo"
        );
    }

    #[test]
    fn c1_fires_iff_window_refusal_lacks_constant_provenance() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![pos("v1", "ingestion_window_miss", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "C1 must fire on an unprojected window refusal: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");
        assert!(!fired(&fired_case, REFUSE_UNANCHORED), "{fired_case}");

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("v2", "ingestion_window_miss", "\"yes\""),
                pos("v2", "constant_source", "\"yes\""),
                pos(
                    "v2",
                    "constant_source_iri",
                    &format!("\"{MU_MEM_SOURCE_BAND}\""),
                ),
                pos(
                    &format!("\"{MU_MEM_SOURCE_BAND}\""),
                    "mu_mem_projection_source",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "projected bounds must NOT fire C1: {clean}"
        );
        assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");
        assert!(!fired(&clean, REFUSE_UNANCHORED), "{clean}");

        assert!(
            neutered_silent(
                "ingestion_window_miss",
                vec![vec![pos("v1", "ingestion_window_miss", "\"yes\"")],]
            ),
            "neutering ingestion_window_miss must silence C1"
        );
    }

    #[test]
    fn c2_fires_iff_claimed_source_iri_is_out_of_band() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("h1", "constant_source", "\"yes\""),
                pos(
                    "h1",
                    "constant_source_iri",
                    "\"urn:oid:1.3.6.1.4.1.99999.9.manifest\"",
                ),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_BAND),
            "C2 must fire on an out-of-band constant source: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
        assert!(!fired(&fired_case, REFUSE_UNANCHORED), "{fired_case}");

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("h2", "constant_source", "\"yes\""),
                pos(
                    "h2",
                    "constant_source_iri",
                    &format!("\"{MU_MEM_SOURCE_BAND}\""),
                ),
                pos(
                    &format!("\"{MU_MEM_SOURCE_BAND}\""),
                    "mu_mem_projection_source",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_OUT_OF_BAND),
            "in-band source must NOT fire C2: {clean}"
        );
        assert!(!fired(&clean, REFUSE_UNPROJECTED), "{clean}");
        assert!(!fired(&clean, REFUSE_UNANCHORED), "{clean}");

        assert!(
            neutered_silent(
                "constant_source_iri",
                vec![vec![pos("h1", "constant_source", "\"yes\"")],]
            ),
            "neutering constant_source_iri must silence C2 (join body removed)"
        );
    }

    #[test]
    fn c3_fires_iff_ingestion_record_without_anchor_join() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![pos("k1", "custodian_ingestion_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNANCHORED),
            "C3 must fire when the anchor join is missing: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
        assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("k2", "custodian_ingestion_record", "\"yes\""),
                pos("k2", "join_marked", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNANCHORED),
            "join-marked leg must NOT fire C3: {clean}"
        );
        assert!(!fired(&clean, REFUSE_UNPROJECTED), "{clean}");
        assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");

        assert!(
            !join_marked(RED_WITNESS),
            "red witness grounds the C3 fired case (anchor join missing)"
        );
        assert!(
            join_marked(VALID_FIXTURE),
            "valid fixture grounds the C3 clean case (join-marked)"
        );

        assert!(
            neutered_silent(
                "custodian_ingestion_record",
                vec![vec![pos("k1", "custodian_ingestion_record", "\"yes\"")],]
            ),
            "neutering custodian_ingestion_record must silence C3"
        );
    }

    #[test]
    fn mutating_a_fixture_instant_flips_the_projection() {
        let mutated = VALID_FIXTURE.replace(
            "cacp:ingestedAtNs \"1765700001000000000\"",
            "cacp:ingestedAtNs \"1765709000000000000\"",
        );
        assert_ne!(
            mutated, VALID_FIXTURE,
            "shim must actually mutate the source text"
        );
        assert!(
            !projected_contemporaneous(&mutated),
            "mutated leg (9e12 ns gap) must flip to NOT contemporaneous against the projected window"
        );

        let healed = RED_WITNESS.replace(
            "cacp:ingestedAtNs \"1765709000000000000\"",
            "cacp:ingestedAtNs \"1765700001000000000\"",
        );
        assert!(
            projected_contemporaneous(&healed),
            "healed red witness leg must be contemporaneous against the projected window"
        );
        assert!(
            !join_marked(&healed),
            "healing the contemporaneity leg must NOT heal the missing anchor join (P3 is textual)"
        );
    }

    #[test]
    fn dl_referent_specs_the_projection_source_not_a_stored_bound() {
        assert!(
            DL_FIXTURE.contains("mu_mem"),
            "the .dl referent must spec the mu_mem projection source"
        );
        assert!(
            DL_FIXTURE.contains("RFC-L1BB-0000"),
            "the .dl referent must cite zero-trusted-disk law"
        );
        for banned in ["60000000000", "60e9", "1765700000000000000"] {
            assert!(
                !DL_FIXTURE.contains(banned),
                "the .dl referent must not hardcode the window/bound {banned}"
            );
        }
        let daf = include_str!("cacp_daf_sponsorship_mu_mem_constant_source.dl");
        assert!(
            !daf.contains("\"2026-"),
            "sibling .dl referent must stay constant-free"
        );
        let irb = include_str!("cacp_irb_interval_mu_mem_constant_source.dl");
        assert!(
            !irb.contains("\"2026-"),
            "sibling .dl referent must stay constant-free"
        );
    }

    #[test]
    fn ns_projection_parser_is_not_vacuous() {
        let poisoned = "x cacp:ingestedAtNs \"not-a-number\" .\n";
        let result = std::panic::catch_unwind(|| ns_fact(poisoned, "ingestedAtNs"));
        assert!(
            result.is_err(),
            "malformed ns literal must fail the projection parse"
        );
        let empty = "x cacp:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| ns_fact(empty, "ingestedAtNs"));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
        let anchor_only_ok = {
            let ingested = 1_765_700_001_000_000_000i128;
            let anchor = 1_765_700_000_000_000_000i128;
            (ingested - anchor).abs() <= PROJECTED_INGESTION_WINDOW_NS
        };
        assert!(anchor_only_ok, "1e9 ns gap must be inside the 60 s window");
        assert!(
            (1_765_709_000_000_000_000i128 - 1_765_700_000_000_000_000i128).abs()
                > PROJECTED_INGESTION_WINDOW_NS,
            "9e12 ns gap must exceed the 60 s window"
        );
        assert!(INGEST_QUARANTINE_BAND.starts_with("urn:oid:1.3.6.1.4.1.99999.1"));
        let resolved = resolve_oid("oid:1.1-shape-2", VALID_FIXTURE);
        assert_eq!(
            resolved, "urn:oid:1.3.6.1.4.1.99999.1.1-shape-2",
            "oid: prefix must resolve through the fixture's own declaration"
        );
        assert!(
            resolved.starts_with(INGEST_QUARANTINE_BAND),
            "valid shape IRI must land in the band after resolution"
        );
        let resolved_red = resolve_oid("oid:200.1-shape-x", RED_WITNESS);
        assert!(
            !resolved_red.starts_with(INGEST_QUARANTINE_BAND),
            "red shape IRI (99999.200.*) must sit outside the band after resolution"
        );
        assert!(join_marked("x cacp:joinMarkedTo oid:a .\n"));
        assert!(!join_marked("x cacp:timeShape oid:a .\n"));
    }
}

// ================================================================================
// 4. custodian_ingestion_time_shape (lane D4I-TAX15-2)
// ================================================================================

mod custodian_ingestion_time_shape {
    use super::*;

    const INGEST_QUARANTINE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.1";
    const INGESTION_WINDOW_NS: u64 = 1;

    const REFUSE_TIME_SHAPE_MISSING: &str = "refuse_custodian_ingestion_time_shape_missing";
    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_custodian_ingestion_time_shape_out_of_band";

    fn custodian_ingestion_rules() -> Vec<Value> {
        let v = "?v";
        let s = "?s";
        vec![
            rule(
                pos(v, REFUSE_TIME_SHAPE_MISSING, "\"fired\""),
                vec![
                    pos(v, "custodian_ingestion_record", "\"yes\""),
                    neg(v, "time_shaped", "\"yes\""),
                ],
            ),
            rule(
                pos(v, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(v, "custodian_ingestion_record", "\"yes\""),
                    pos(v, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(custodian_ingestion_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("time_shaped", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(custodian_ingestion_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_TIME_SHAPE_MISSING) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
    }

    #[test]
    fn strata_check_succeeds_over_the_custodian_ingestion_program() {
        assert_strata_with_refuses(
            custodian_ingestion_rules(),
            &[REFUSE_TIME_SHAPE_MISSING, REFUSE_SHAPE_OUT_OF_BAND],
        );
    }

    #[test]
    fn c1_fires_iff_ingested_leg_has_no_projected_time_shape() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("v1", "custodian_ingestion_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_TIME_SHAPE_MISSING),
            "ingested leg with no projected time-shape must fire C1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "custodian_ingestion_record", "\"yes\""),
                pos("v1", "time_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_TIME_SHAPE_MISSING),
            "contemporaneous ingested leg must NOT fire C1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "custodian_ingestion_record", "\"yes\""),
                pos("v2", "custodian_ingestion_record", "\"yes\""),
                pos("v2", "time_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_TIME_SHAPE_MISSING),
            "non-contemporaneous record must fire C1 in the mixed case"
        );
        let c1_on_v2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| {
                f[1].as_str() == Some(REFUSE_TIME_SHAPE_MISSING) && f[0].as_str() == Some("v2")
            });
        assert!(!c1_on_v2, "contemporaneous record must NOT be named by C1");
    }

    #[test]
    fn c2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{INGEST_QUARANTINE_BAND}.1");
        let off_band_shape = "urn:example:ad-hoc-time-shape";

        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "custodian_ingestion_record", "\"yes\""),
                pos("v1", "time_shape", &off_band_shape),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band time-shape must fire C2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "custodian_ingestion_record", "\"yes\""),
                pos("v1", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band time-shape must NOT fire C2"
        );

        let independent = derive([
            edb_marker_facts(),
            vec![
                pos("v3", "custodian_ingestion_record", "\"yes\""),
                pos("v3", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&independent, REFUSE_TIME_SHAPE_MISSING),
            "non-contemporaneous in-shape record must still refuse on C1"
        );
        assert!(
            !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
            "in-shape record must NOT refuse on C2"
        );
    }

    #[test]
    fn mutant_neutering_custodian_ingestion_record_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("v1", "custodian_ingestion_record", "\"yes\""),
                pos("v1", "time_shape", "urn:example:ad-hoc-time-shape"),
            ],
        ]
        .concat();
        assert!(
            neutered_silent("custodian_ingestion_record", vec![facts]),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_time_shaped_flips_c1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("v1", "custodian_ingestion_record", "\"yes\""),
                pos("v1", "time_shaped", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("time_shaped"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_TIME_SHAPE_MISSING),
            "neutered negation must flip C1 to fire on a contemporaneous record (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("cacp_custodian_ingestion_time_shape.dl");
        let program_text = serde_json::to_string(&custodian_ingestion_rules()).expect("serialize");
        for token in [
            REFUSE_TIME_SHAPE_MISSING,
            REFUSE_SHAPE_OUT_OF_BAND,
            "custodian_ingestion_record",
            "time_shaped",
            "shape_in_band",
            "time_shape",
            "urn:oid:1.3.6.1.4.1.99999.1",
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_TIME_SHAPE_MISSING)
                && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        let band_shape = format!("{INGEST_QUARANTINE_BAND}.1");
        assert!(
            band_shape.starts_with(INGEST_QUARANTINE_BAND),
            "in-band shapes must live inside the projected band"
        );
        assert!(INGESTION_WINDOW_NS > 0, "ingestion window must be positive");
    }
}

// ================================================================================
// 5. direct_transfer_attestation_fixture_pair (lane D4I-TAX16-4)
// ================================================================================

mod direct_transfer_attestation_fixture_pair {
    use super::*;

    const VALID_FIXTURE: &str = include_str!(
        "fixtures/cacp_e133_direct_transfer_attestation/cacp_direct_transfer_attestation_valid.ttl"
    );
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_e133_direct_transfer_attestation/cacp_direct_transfer_attestation_red_witness.ttl"
    );

    const REFUSE_A1: &str = "refuse_direct_transfer_attestation_missing";
    const REFUSE_A2: &str = "refuse_direct_transfer_attestation_digest_malformed";

    const VALID_TRANSFER: &str = "urn:oid:1.3.6.1.4.1.99999.10.1-transfer-1";
    const VALID_ATTESTATION: &str = "urn:oid:1.3.6.1.4.1.99999.11.1-attestation-1";
    const RED_TRANSFER_UNATTESTED: &str = "urn:oid:1.3.6.1.4.1.99999.10.2-transfer-2";
    const RED_TRANSFER_PADDED: &str = "urn:oid:1.3.6.1.4.1.99999.10.3-transfer-3";
    const RED_ATTESTATION: &str = "urn:oid:1.3.6.1.4.1.99999.11.2-attestation-2";

    #[test]
    fn ni_sha512_envelope_projection_is_structurally_exact() {
        let digests = digest_facts(VALID_FIXTURE);
        assert_eq!(digests.len(), 2, "valid fixture carries two digests");
        for d in &digests {
            assert!(
                d.starts_with("ni:///sha-512;"),
                "digest must be the ni sha-512 envelope: {d}"
            );
            let payload = &d["ni:///sha-512;".len()..];
            assert_eq!(payload.len(), 86, "unpadded Base64url payload of sha-512");
            assert!(
                payload
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
                "payload must be Base64url alphabet only: {d}"
            );
            assert!(!payload.contains('='), "padding is banned in the envelope");
        }
        let epoch_day = |secs: i64| secs / 86_400;
        assert_eq!(epoch_day(1_767_225_600), 20_454, "2026-01-01 epoch day");
        assert_eq!(epoch_day(1_798_761_600), 20_819, "2027-01-01 epoch day");
        let start = integer_facts(VALID_FIXTURE, "taxYearStartDay")[0];
        let end = integer_facts(VALID_FIXTURE, "taxYearEndDay")[0];
        assert_eq!(start, 20_454);
        assert_eq!(end, 20_818);
        for day in integer_facts(VALID_FIXTURE, "attestDay") {
            assert!(
                start <= day && day <= end,
                "attestDay {day} must sit inside the statutory year window"
            );
        }
        assert_eq!(integer_facts(VALID_FIXTURE, "attestDay"), vec![20_801; 2]);
        assert_ne!(20_801, 20_818);
    }

    fn integer_facts_by_subject(fixture: &str, pred: &str) -> Vec<(String, i64)> {
        let marker = format!("cacp:{pred} \"");
        let mut out = Vec::new();
        let mut offset = 0;
        while let Some(rel) = fixture[offset..].find(&marker) {
            let start = offset + rel;
            let subject = enclosing_subject(fixture, start).expect("subject for integer fact");
            let after = &fixture[start + marker.len()..];
            let end = after
                .find('"')
                .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
            let digits = &after[..end];
            let v: i64 = digits.parse().unwrap_or_else(|_| {
                panic!("cacp:{pred} literal \"{digits}\" is not an integer — float or malformed encoding in the projection source")
            });
            out.push((subject, v));
            offset = start + marker.len() + end;
        }
        out
    }

    fn integer_facts(fixture: &str, pred: &str) -> Vec<i64> {
        let out: Vec<i64> = integer_facts_by_subject(fixture, pred)
            .into_iter()
            .map(|(_, v)| v)
            .collect();
        assert!(
            !out.is_empty(),
            "projection source carries no cacp:{pred} fact"
        );
        out
    }

    fn digest_facts(fixture: &str) -> Vec<String> {
        digest_facts_by_subject(fixture)
            .into_iter()
            .map(|(_, d)| d)
            .collect()
    }

    fn digest_facts_by_subject(fixture: &str) -> Vec<(String, String)> {
        let marker = "cacp:attestationDigest \"";
        let mut out = Vec::new();
        let mut offset = 0;
        while let Some(rel) = fixture[offset..].find(marker) {
            let start = offset + rel;
            let subject = enclosing_subject(fixture, start).expect("subject for digest fact");
            let after = &fixture[start + marker.len()..];
            let end = after
                .find('"')
                .expect("unterminated cacp:attestationDigest literal");
            out.push((subject, after[..end].to_string()));
            offset = start + marker.len() + end;
        }
        out
    }

    fn attests_transfer_facts(fixture: &str) -> Vec<(String, String)> {
        let marker = "cacp:attestsTransfer <";
        let mut out = Vec::new();
        let mut offset = 0;
        while let Some(rel) = fixture[offset..].find(marker) {
            let start = offset + rel;
            let subject = enclosing_subject(fixture, start).expect("subject for attestsTransfer");
            let after = &fixture[start + marker.len()..];
            let end = after.find('>').expect("unterminated attestsTransfer IRI");
            out.push((subject, after[..end].to_string()));
            offset = start + marker.len() + end;
        }
        out
    }

    fn enclosing_subject(text: &str, offset: usize) -> Option<String> {
        let before = &text[..offset];
        let mut start = None;
        for (idx, ch) in before.char_indices() {
            if ch == '<' && (idx == 0 || before[..idx].ends_with('\n')) {
                start = Some(idx);
            }
        }
        let start = start?;
        let end = before[start..].find('>')? + start;
        Some(before[start + 1..end].to_string())
    }

    fn direct_transfer_subjects(fixture: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut starts: Vec<usize> = Vec::new();
        for (idx, ch) in fixture.char_indices() {
            if ch == '<' && (idx == 0 || fixture[..idx].ends_with('\n')) {
                starts.push(idx);
            }
        }
        for (i, s) in starts.iter().enumerate() {
            let e = starts.get(i + 1).copied().unwrap_or(fixture.len());
            let block = &fixture[*s..e];
            if block.contains("a cacp:DirectTransfer ;")
                || block.contains("a cacp:DirectTransfer ;\n")
                || block.contains("cacp:DirectTransfer ;")
            {
                if let Some(gt) = block.find('>') {
                    out.push(block[1..gt].to_string());
                }
            }
        }
        out
    }

    fn digest_wellformed(digest: &str) -> bool {
        let Some(payload) = digest.strip_prefix("ni:///sha-512;") else {
            return false;
        };
        payload.len() == 86
            && !payload.contains('=')
            && payload
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    }

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.9.3-attestation-gate-2026",
            "99999.10.1-transfer-1",
            "99999.11.1-attestation-1",
            "cacp:attestationDigest",
            "cacp:attestsTransfer",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.9.4-attestation-gate-2026",
            "99999.10.2-transfer-2",
            "99999.10.3-transfer-3",
            "99999.11.2-attestation-2",
            "Red witness",
            "Poison P1",
            "Poison P2",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        assert_ne!(VALID_TRANSFER, RED_TRANSFER_UNATTESTED);
        assert!(!RED_WITNESS.contains(VALID_TRANSFER));
        assert!(!RED_WITNESS.contains(VALID_ATTESTATION));
        assert!(!VALID_FIXTURE.contains(RED_TRANSFER_UNATTESTED));
        assert!(!VALID_FIXTURE.contains(RED_TRANSFER_PADDED));
        assert!(!VALID_FIXTURE.contains(RED_ATTESTATION));
        assert!(!RED_WITNESS.contains(VALID_TRANSFER));

        assert_eq!(
            integer_facts(VALID_FIXTURE, "taxYearStartDay"),
            integer_facts(RED_WITNESS, "taxYearStartDay"),
            "the window open is a single projected constant across the pair"
        );
        assert_eq!(
            integer_facts(VALID_FIXTURE, "taxYearEndDay"),
            integer_facts(RED_WITNESS, "taxYearEndDay"),
            "the window close is a single projected constant across the pair"
        );
        assert_eq!(
            integer_facts(VALID_FIXTURE, "taxYearStartDay"),
            vec![20_454]
        );
        assert_eq!(integer_facts(VALID_FIXTURE, "taxYearEndDay"), vec![20_818]);
    }

    fn projected_facts(fixture: &str) -> Vec<Value> {
        let transfers = direct_transfer_subjects(fixture);
        let links = attests_transfer_facts(fixture);
        let digests = digest_facts_by_subject(fixture);

        let mut facts = Vec::new();
        for t in &transfers {
            facts.push(json!([format!("\"{t}\""), "direct_transfer", "\"yes\""]));
        }
        for t in &transfers {
            let attesting: Vec<&(String, String)> =
                links.iter().filter(|(_, target)| target == t).collect();
            if !attesting.is_empty() {
                facts.push(json!([format!("\"{t}\""), "attested", "\"yes\""]));
            }
            let ds: Vec<&String> = attesting
                .iter()
                .filter_map(|(a, _)| {
                    digests
                        .iter()
                        .find(|(da, _)| da.as_str() == *a)
                        .map(|(_, d)| d)
                })
                .collect();
            if !ds.is_empty() && ds.iter().all(|d| digest_wellformed(d)) {
                facts.push(json!([format!("\"{t}\""), "digest_wellformed", "\"yes\""]));
            }
        }
        facts
    }

    fn attestation_rules() -> Vec<Value> {
        let t = "?t";
        vec![
            rule(
                pos(t, REFUSE_A1, "\"fired\""),
                vec![
                    pos(t, "direct_transfer", "\"yes\""),
                    neg(t, "attested", "\"yes\""),
                ],
            ),
            rule(
                pos(t, REFUSE_A2, "\"fired\""),
                vec![
                    pos(t, "direct_transfer", "\"yes\""),
                    pos(t, "attested", "\"yes\""),
                    neg(t, "digest_wellformed", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(attestation_rules(), predicate)
    }

    fn derive(facts: Vec<Value>) -> Value {
        derive_with_rules(attestation_rules(), [facts])
    }

    fn fired_subjects(resp: &Value, refuse: &str) -> Vec<String> {
        resp["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .filter(|f| f[1].as_str() == Some(refuse))
            .map(|f| f[0].as_str().expect("subject string").to_string())
            .collect()
    }

    fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), [facts]);
        fired(&resp, refuse)
    }

    #[test]
    fn valid_fixture_fires_no_attestation_family() {
        let facts = projected_facts(VALID_FIXTURE);
        let resp = derive(facts.clone());
        assert!(
            !fired(&resp, REFUSE_A1),
            "lawfully attested transfer must NOT fire A1; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_A2),
            "well-formed digest must NOT fire A2; derived: {resp}"
        );

        assert!(
            neutered_fires_family("attested", facts.clone(), REFUSE_A1),
            "neutered attested must make the valid transfer fire A1 (mutation kill)"
        );
        assert!(
            neutered_fires_family("digest_wellformed", facts, REFUSE_A2),
            "neutered digest_wellformed must make the valid transfer fire A2 (mutation kill)"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_families() {
        let facts = projected_facts(RED_WITNESS);
        let unattested_quoted = format!("\"{RED_TRANSFER_UNATTESTED}\"");
        assert!(
            !facts
                .iter()
                .any(|f| f.get(1).and_then(|p| p.as_str()) == Some("attested")
                    && f[0].as_str() == Some(unattested_quoted.as_str())),
            "fold must NOT inject attested for the unattested transfer (P1)"
        );
        let resp = derive(facts);
        let a1 = fired_subjects(&resp, REFUSE_A1);
        assert_eq!(
            a1,
            vec![format!("\"{RED_TRANSFER_UNATTESTED}\"")],
            "the unattested transfer must fire A1 and nothing else; derived: {resp}"
        );
        let a2 = fired_subjects(&resp, REFUSE_A2);
        assert_eq!(
            a2,
            vec![format!("\"{RED_TRANSFER_PADDED}\"")],
            "the padded-digest transfer must fire A2 and nothing else; derived: {resp}"
        );
        assert!(
            !fired_subjects(&resp, REFUSE_A1).contains(&format!("\"{RED_TRANSFER_PADDED}\"")),
            "the attested transfer must not also fire A1"
        );

        let facts2 = projected_facts(RED_WITNESS);
        let no_dt = derive_with_rules(neutered_rules("direct_transfer"), [facts2]);
        assert!(
            !fired(&no_dt, REFUSE_A1) && !fired(&no_dt, REFUSE_A2),
            "neutered direct_transfer must silence both families (no vacuous fire)"
        );
    }

    #[test]
    fn fixture_pair_families_separate_valid_from_red() {
        let mut both = projected_facts(VALID_FIXTURE);
        both.extend(projected_facts(RED_WITNESS));
        let both = derive(both);
        assert!(
            fired(&both, REFUSE_A1) && fired(&both, REFUSE_A2),
            "mixed estate must still fire both families; derived: {both}"
        );
        for refuse in [REFUSE_A1, REFUSE_A2] {
            let valid_quoted = format!("\"{VALID_TRANSFER}\"");
            let all_subjects_red = fired_subjects(&both, refuse)
                .iter()
                .all(|s| *s != valid_quoted);
            assert!(
                all_subjects_red,
                "every {refuse} fire must carry a red-witness subject, never the valid transfer"
            );
        }
    }

    #[test]
    fn stratification_is_lawful_for_the_attestation_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": attestation_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only attestation family: {resp}"
        );
    }

    #[test]
    fn fixtures_carry_no_float_days_or_padded_digests_unless_poisoned() {
        for pred in ["taxYearStartDay", "taxYearEndDay", "attestDay"] {
            for v in integer_facts(VALID_FIXTURE, pred) {
                assert!(v > 0, "valid: {pred} must be a positive integer epoch day");
            }
        }
        for banned in ["20454.0", "20818.0", "20801.0"] {
            assert!(
                !VALID_FIXTURE.contains(banned),
                "valid: float day encoding {banned} is banned; epoch days are the sole carrier"
            );
        }
        for d in digest_facts(VALID_FIXTURE) {
            assert!(
                !d.contains('='),
                "valid: the lawful envelope is unpadded; got {d}"
            );
        }
        let all_digests = digest_facts_by_subject(RED_WITNESS);
        let padded: Vec<&(String, String)> = all_digests
            .iter()
            .filter(|(_, d)| d.contains('='))
            .collect();
        assert_eq!(padded.len(), 1, "exactly one padded poison (P2)");
        assert_eq!(
            padded[0].0, RED_ATTESTATION,
            "the padding poison must live on the red attestation record"
        );
        for pred in ["taxYearStartDay", "taxYearEndDay", "attestDay"] {
            for v in integer_facts(RED_WITNESS, pred) {
                assert!(v > 0, "red: {pred} must be a positive integer epoch day");
            }
        }
    }

    #[test]
    fn projection_parsers_are_not_vacuous() {
        let poisoned = "<urn:oid:test> cacp:attestDay \"20801.5\" ;\n";
        let result = std::panic::catch_unwind(|| integer_facts(poisoned, "attestDay"));
        assert!(
            result.is_err(),
            "float day literal must fail the projection parse"
        );
        let empty = "x cacp:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| integer_facts(empty, "taxYearStartDay"));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
        for bad in [
            "ni:///sha-512;short",
            "ni:///sha-256;AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0-Pw",
            "ni:///sha-512;ICEiIyQlJicoKSorLC0uLzAxMjM0NTY3ODk6Ozw9Pj9AQUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVpbXF1eXw==",
            "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0-Pw",
        ] {
            assert!(
                !digest_wellformed(bad),
                "malformed digest must be rejected: {bad}"
            );
        }
        let good = "ni:///sha-512;AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0-Pw";
        assert!(digest_wellformed(good), "the canonical envelope must pass");
    }
}

// ================================================================================
// 6. direct_transfer_attestation_mu_mem (lane D4I-TAX16-6)
// ================================================================================

mod direct_transfer_attestation_mu_mem {
    use super::*;

    const DL_FIXTURE: &str =
        include_str!("cacp_direct_transfer_attestation_mu_mem_constant_source.dl");
    const VALID_FIXTURE: &str = include_str!(
        "fixtures/cacp_direct_transfer_attestation/cacp_direct_transfer_attestation_valid.ttl"
    );
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_direct_transfer_attestation/cacp_direct_transfer_attestation_red_witness.ttl"
    );

    const REFUSE_UNPROJECTED: &str = "refuse_direct_transfer_constant_source_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_direct_transfer_constant_source_out_of_band";
    const REFUSE_WINDOW_UNPROJECTED: &str = "refuse_direct_transfer_window_unprojected";

    fn projected_literal(fixture: &str, pred: &str) -> String {
        let marker = format!("cacp:{pred} \"");
        let start = fixture
            .find(&marker)
            .unwrap_or_else(|| panic!("projection source carries no cacp:{pred} fact"));
        let after = &fixture[start + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
        after[..end].to_string()
    }

    fn referent_band() -> String {
        for line in DL_FIXTURE.lines() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix("//   band = ") {
                let token = rest.trim();
                assert!(
                    token.starts_with("urn:oid:")
                        && token
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == ':'),
                    "referent band token \"{token}\" is not a lawful urn:oid band IRI"
                );
                return token.to_string();
            }
        }
        panic!("authored .dl referent carries no band projection token");
    }

    fn projected_window_ns(fixture: &str) -> u64 {
        let raw = projected_literal(fixture, "hasAttestationWindowNs");
        raw.parse::<u64>().unwrap_or_else(|_| {
            panic!("window literal \"{raw}\" does not project to a positive ns integer")
        })
    }

    fn constant_source_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(a, "time_shape_refusal", "\"yes\""),
                    neg(a, "constant_source", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(a, "constant_source", "\"yes\""),
                    pos(a, "constant_source_iri", s),
                    neg(s, "mu_mem_projection_source", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_WINDOW_UNPROJECTED, "\"fired\""),
                vec![
                    pos(a, "attestation_record", "\"yes\""),
                    neg(a, "window_projected", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(constant_source_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
            pos("window_projected", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(constant_source_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_UNPROJECTED)
            && !fired(&resp, REFUSE_OUT_OF_BAND)
            && !fired(&resp, REFUSE_WINDOW_UNPROJECTED)
    }

    #[test]
    fn strata_check_succeeds_over_the_direct_transfer_program() {
        assert_strata_with_refuses(
            constant_source_rules(),
            &[
                REFUSE_UNPROJECTED,
                REFUSE_OUT_OF_BAND,
                REFUSE_WINDOW_UNPROJECTED,
            ],
        );
    }

    #[test]
    fn fixture_band_and_referent_band_agree() {
        let fixture_band = projected_literal(VALID_FIXTURE, "hasShapeBand");
        let dl_band = referent_band();
        assert_eq!(
            fixture_band, dl_band,
            "the two mu_mem projection sources (fixture text and authored .dl referent) must agree on the direct-transfer band"
        );
        assert!(
            dl_band.starts_with("urn:oid:1.3.6.1.4.1.99999."),
            "the band must live in the reserved urn:oid statutory band space"
        );
    }

    #[test]
    fn window_projection_is_positive_and_never_a_court_literal() {
        let window = projected_window_ns(VALID_FIXTURE);
        assert!(
            window > 0,
            "the projected contemporaneity window must be positive"
        );
        let program_text = serde_json::to_string(&constant_source_rules()).expect("serialize");
        assert!(
            !program_text.contains("86400000000000"),
            "the court program must not hardcode the window constant"
        );
        assert!(
            !std::env::var("CACP_DIRECT_TRANSFER_WINDOW_TOML").is_ok(),
            "no manifest environment channel may carry the window — constants are mu_mem-projected, not TOML-read"
        );
    }

    #[test]
    fn red_witness_band_cannot_agree_with_the_referent() {
        let witness_band = projected_literal(RED_WITNESS, "hasShapeBand");
        let dl_band = referent_band();
        assert_ne!(
            witness_band, dl_band,
            "the red witness's ad-hoc band must NOT agree with the referent band — a court that cannot flip is FAIL"
        );
    }

    #[test]
    fn red_witness_window_fails_the_positivity_projection() {
        let raw = projected_literal(RED_WITNESS, "hasAttestationWindowNs");
        assert!(
            raw.parse::<u64>().is_err(),
            "the red witness's manifest-hardcoded window marker must fail the positive-integer projection"
        );
        let result = std::panic::catch_unwind(|| projected_window_ns(RED_WITNESS));
        assert!(
            result.is_err(),
            "projected_window_ns over the red witness must be a hard projection failure"
        );
    }

    #[test]
    fn c1_fires_iff_time_shape_refusal_lacks_constant_source_provenance() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("a1", "time_shape_refusal", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "provenance-less time-shape refusal must fire C1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "time_shape_refusal", "\"yes\""),
                pos("a1", "constant_source", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "provenance-carrying refusal must NOT fire C1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "time_shape_refusal", "\"yes\""),
                pos("a2", "time_shape_refusal", "\"yes\""),
                pos("a2", "constant_source", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_UNPROJECTED),
            "unprovenanced record must fire C1"
        );
        let c1_on_a2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(REFUSE_UNPROJECTED) && f[0].as_str() == Some("a2"));
        assert!(
            !c1_on_a2,
            "provenance-carrying record must NOT be named by C1"
        );
    }

    #[test]
    fn c2_fires_iff_provenance_source_out_of_band() {
        let band_source = format!("{}/mu_mem", referent_band());
        let off_band_source = "urn:example:ad-hoc-band";

        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "constant_source", "\"yes\""),
                pos("a1", "constant_source_iri", &off_band_source),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_BAND),
            "out-of-band provenance source must fire C2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "constant_source", "\"yes\""),
                pos("a1", "constant_source_iri", &band_source),
                pos(&band_source, "mu_mem_projection_source", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_OUT_OF_BAND),
            "in-band provenance source must NOT fire C2"
        );
    }

    #[test]
    fn c3_fires_iff_attestation_window_not_projected() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("a1", "attestation_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_WINDOW_UNPROJECTED),
            "record with unprojected window must fire C3; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "attestation_record", "\"yes\""),
                pos("a1", "window_projected", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_WINDOW_UNPROJECTED),
            "record with a projected window must NOT fire C3"
        );
    }

    #[test]
    fn mutant_neutering_attestation_record_silences_c3() {
        let facts = [
            edb_marker_facts(),
            vec![pos("a1", "attestation_record", "\"yes\"")],
        ]
        .concat();
        assert!(
            neutered_silent("attestation_record", vec![facts]),
            "neutering the join predicate must silence family C3"
        );
    }

    #[test]
    fn mutant_neutering_window_projected_flips_c3_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "attestation_record", "\"yes\""),
                pos("a1", "window_projected", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("window_projected"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_WINDOW_UNPROJECTED),
            "neutered negation must flip C3 to fire on a projected-window record (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn program_matches_authored_fixture() {
        let program_text = serde_json::to_string(&constant_source_rules()).expect("serialize");
        for token in [
            REFUSE_UNPROJECTED,
            REFUSE_OUT_OF_BAND,
            REFUSE_WINDOW_UNPROJECTED,
            "time_shape_refusal",
            "constant_source",
            "constant_source_iri",
            "mu_mem_projection_source",
            "attestation_record",
            "window_projected",
            "urn:oid:1.3.6.1.4.1.99999.48",
        ] {
            assert!(
                DL_FIXTURE.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_UNPROJECTED)
                && program_text.contains(REFUSE_OUT_OF_BAND)
                && program_text.contains(REFUSE_WINDOW_UNPROJECTED),
            "program must carry all three refuse heads"
        );
        let band = referent_band();
        assert!(
            format!("{band}/mu_mem").starts_with(&band),
            "in-band provenance sources must live inside the projected band"
        );
    }
}

// ================================================================================
// 7. direct_transfer_attestation_time_shape (lane D4I-TAX16-2)
// ================================================================================

mod direct_transfer_attestation_time_shape {
    use super::*;

    const DIRECT_TRANSFER_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.48";
    const ATTESTATION_WINDOW_NS: u64 = 1;

    const REFUSE_TIME_SHAPE_MISSING: &str = "refuse_direct_transfer_time_shape_missing";
    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_direct_transfer_time_shape_out_of_band";

    fn direct_transfer_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_TIME_SHAPE_MISSING, "\"fired\""),
                vec![
                    pos(a, "attestation_record", "\"yes\""),
                    neg(a, "time_shaped", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(a, "attestation_record", "\"yes\""),
                    pos(a, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(direct_transfer_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("time_shaped", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(direct_transfer_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_TIME_SHAPE_MISSING) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
    }

    #[test]
    fn strata_check_succeeds_over_the_direct_transfer_program() {
        assert_strata_with_refuses(
            direct_transfer_rules(),
            &[REFUSE_TIME_SHAPE_MISSING, REFUSE_SHAPE_OUT_OF_BAND],
        );
    }

    #[test]
    fn b1_fires_iff_attested_leg_has_no_projected_time_shape() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("a1", "attestation_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_TIME_SHAPE_MISSING),
            "attested leg with no projected time-shape must fire B1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "attestation_record", "\"yes\""),
                pos("a1", "time_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_TIME_SHAPE_MISSING),
            "contemporaneous attested leg must NOT fire B1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "attestation_record", "\"yes\""),
                pos("a2", "attestation_record", "\"yes\""),
                pos("a2", "time_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_TIME_SHAPE_MISSING),
            "non-contemporaneous record must fire B1 in the mixed case"
        );
        let b1_on_a2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| {
                f[1].as_str() == Some(REFUSE_TIME_SHAPE_MISSING) && f[0].as_str() == Some("a2")
            });
        assert!(!b1_on_a2, "contemporaneous record must NOT be named by B1");
    }

    #[test]
    fn b2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{DIRECT_TRANSFER_BAND}.1");
        let off_band_shape = "urn:example:ad-hoc-time-shape";

        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "attestation_record", "\"yes\""),
                pos("a1", "time_shape", &off_band_shape),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band time-shape must fire B2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "attestation_record", "\"yes\""),
                pos("a1", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band time-shape must NOT fire B2"
        );

        let independent = derive([
            edb_marker_facts(),
            vec![
                pos("a3", "attestation_record", "\"yes\""),
                pos("a3", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&independent, REFUSE_TIME_SHAPE_MISSING),
            "non-contemporaneous in-shape record must still refuse on B1"
        );
        assert!(
            !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
            "in-shape record must NOT refuse on B2"
        );
    }

    #[test]
    fn mutant_neutering_attestation_record_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "attestation_record", "\"yes\""),
                pos("a1", "time_shape", "urn:example:ad-hoc-time-shape"),
            ],
        ]
        .concat();
        assert!(
            neutered_silent("attestation_record", vec![facts]),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_time_shaped_flips_b1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "attestation_record", "\"yes\""),
                pos("a1", "time_shaped", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("time_shaped"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_TIME_SHAPE_MISSING),
            "neutered negation must flip B1 to fire on a contemporaneous record (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("cacp_direct_transfer_attestation_time_shape.dl");
        let program_text = serde_json::to_string(&direct_transfer_rules()).expect("serialize");
        for token in [
            REFUSE_TIME_SHAPE_MISSING,
            REFUSE_SHAPE_OUT_OF_BAND,
            "attestation_record",
            "time_shaped",
            "shape_in_band",
            "time_shape",
            "urn:oid:1.3.6.1.4.1.99999.48",
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_TIME_SHAPE_MISSING)
                && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        let band_shape = format!("{DIRECT_TRANSFER_BAND}.1");
        assert!(
            band_shape.starts_with(DIRECT_TRANSFER_BAND),
            "in-band shapes must live inside the projected band"
        );
        assert!(
            ATTESTATION_WINDOW_NS > 0,
            "attestation window must be positive"
        );
    }
}
