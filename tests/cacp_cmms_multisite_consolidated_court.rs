//! Consolidated court for CACP CMMS lifecycle, multi-site asset topology,
//! and UVA rank-integration datalog families.
//!
//! Merged from:
//! - `tests/cacp_cmms_lifecycle_datalog_court.rs` (0xE13D CLF-03 / CLF-06)
//! - `tests/cacp_cmms_lifecycle_rank_integration_datalog_court.rs` (0xE142 CMR1 / CMR2)
//! - `tests/cacp_multisite_asset_topology_datalog_court.rs` (0xE13E Families A–E)
//! - `tests/cacp_multisite_asset_topology_rank_integration_datalog_court.rs` (0xE144 MS1 / MS2)
//! - `tests/cacp_uva_rank_integration_datalog_court.rs` (0xE13D UV1 / UV2)
//!
//! Pinned APIs: `graphlaw::abi::call_json` (`"datalog_evidence"`, `"datalog_strata"`).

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

fn neuter_rules(rules: &[Value], predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(rules).expect("rules serialize");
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

fn neutered_silent(
    rules: &[Value],
    predicate: &str,
    facts: Vec<Vec<Value>>,
    refuse_heads: &[&str],
) -> bool {
    let resp = derive_with_rules(neuter_rules(rules, predicate), facts);
    refuse_heads.iter().all(|h| !fired(&resp, h))
}

// ================================================================================
// CMMS lifecycle (PROPOSED 0xE13D, CLF-03 / CLF-06)
// ================================================================================
mod cmms_lifecycle {
    use super::*;

    const REFUSE_0xE13D_UNRECORDED: &str = "refuse_cacp_0xE13D_unrecorded_transition";
    const REFUSE_0xE13D_CONSERVATION: &str = "refuse_cacp_0xE13D_conservation_break";

    fn cmms_rules() -> Vec<Value> {
        vec![
            rule(
                pos("?t", REFUSE_0xE13D_UNRECORDED, "\"fired\""),
                vec![
                    pos("?t", "state_transition", "\"yes\""),
                    neg("?t", "rec_link", "\"yes\""),
                ],
            ),
            rule(
                pos("?m", REFUSE_0xE13D_CONSERVATION, "\"fired\""),
                vec![
                    pos("?m", "chain_member", "\"yes\""),
                    neg("?m", "pre_state_leg", "\"yes\""),
                ],
            ),
        ]
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(cmms_rules(), facts)
    }

    fn silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        neutered_silent(
            &cmms_rules(),
            predicate,
            facts,
            &[REFUSE_0xE13D_UNRECORDED, REFUSE_0xE13D_CONSERVATION],
        )
    }

    #[test]
    fn strata_check_succeeds_over_the_cmms_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": cmms_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_0xE13D_UNRECORDED, REFUSE_0xE13D_CONSERVATION] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn e13d_unrecorded_transition_fires_iff_no_record_link() {
        let fired_case = derive(vec![vec![pos("tr1", "state_transition", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE13D_UNRECORDED),
            "unrecorded state-transition must fire 0xE13D; derived: {fired_case}"
        );

        let clean = derive(vec![vec![
            pos("tr1", "state_transition", "\"yes\""),
            pos("tr1", "rec_link", "\"yes\""),
        ]]);
        assert!(
            !fired(&clean, REFUSE_0xE13D_UNRECORDED),
            "recorded state-transition must NOT fire 0xE13D"
        );

        assert!(
            silent(
                "state_transition",
                vec![vec![pos("tr1", "state_transition", "\"yes\"")]]
            ),
            "neutered state_transition must silence 0xE13D (family 1)"
        );
        assert!(
            fired(
                &derive_with_rules(
                    neuter_rules(&cmms_rules(), "rec_link"),
                    vec![vec![
                        pos("tr1", "state_transition", "\"yes\""),
                        pos("tr1", "rec_link", "\"yes\""),
                    ]]
                ),
                REFUSE_0xE13D_UNRECORDED
            ),
            "neutered rec_link on the clean case must RE-FIRE 0xE13D (flip control)"
        );
    }

    #[test]
    fn e13d_conservation_break_fires_iff_pre_state_leg_missing() {
        let fired_case = derive(vec![vec![pos("m1", "chain_member", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE13D_CONSERVATION),
            "chain member missing the pre-state leg must fire 0xE13D; derived: {fired_case}"
        );

        let clean = derive(vec![vec![
            pos("m1", "chain_member", "\"yes\""),
            pos("m1", "pre_state_leg", "\"yes\""),
        ]]);
        assert!(
            !fired(&clean, REFUSE_0xE13D_CONSERVATION),
            "conserved chain member must NOT fire 0xE13D"
        );

        assert!(
            silent(
                "chain_member",
                vec![vec![pos("m1", "chain_member", "\"yes\"")]]
            ),
            "neutered chain_member must silence 0xE13D (family 2)"
        );
    }

    #[test]
    fn families_fire_independently() {
        let resp = derive(vec![vec![
            pos("tr1", "state_transition", "\"yes\""),
            pos("tr1", "rec_link", "\"yes\""),
            pos("m1", "chain_member", "\"yes\""),
        ]]);
        assert!(
            !fired(&resp, REFUSE_0xE13D_UNRECORDED),
            "family 1 must stay silent on the recorded case"
        );
        assert!(
            fired(&resp, REFUSE_0xE13D_CONSERVATION),
            "family 2 must fire on the broken chain member"
        );
    }
}

// ================================================================================
// CMMS lifecycle rank-integration (PROPOSED 0xE142, CMR1 / CMR2)
// ================================================================================
mod cmms_lifecycle_rank {
    use super::*;

    const REFUSE_CMR1: &str = "refuse_cacp_0xE142_completion_rank_not_derived";
    const REFUSE_CMR2: &str = "refuse_cacp_0xE142_completion_out_of_order";

    fn cmms_rank_rules() -> Vec<Value> {
        let c = "?c";
        let w = "?w";
        let ww = "?ww";
        vec![
            rule(
                pos(c, REFUSE_CMR1, "\"fired\""),
                vec![
                    pos(c, "completion_record", "\"yes\""),
                    pos(c, "wo_ref", w),
                    neg(c, "join_conserved", w),
                ],
            ),
            rule(
                pos(ww, REFUSE_CMR2, "\"fired\""),
                vec![
                    pos(ww, "closed_work_order", "\"yes\""),
                    pos(c, "completion_record", "\"yes\""),
                    neg(ww, "transition_precedes", c),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("completion_record", "is", "edb-only"),
            pos("wo_ref", "is", "edb-only"),
            pos("join_conserved", "is", "edb-only"),
            pos("closed_work_order", "is", "edb-only"),
            pos("transition_precedes", "is", "edb-only"),
        ]
    }

    fn edb_meta_facts_for_cmr2() -> Vec<Value> {
        vec![
            pos("completion_record", "is", "edb-only"),
            pos("closed_work_order", "is", "edb-only"),
            pos("transition_precedes", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(cmms_rank_rules(), facts)
    }

    #[test]
    fn cmr1_fires_iff_linked_completion_lacks_conserved_lifecycle_join() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "completion_record", "\"yes\""),
                pos("c1", "wo_ref", "w1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_CMR1),
            "completion without a conserved lifecycle join must fire CMR1: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "completion_record", "\"yes\""),
                pos("c1", "wo_ref", "w1"),
                pos("c1", "join_conserved", "w1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_CMR1),
            "completion with a conserved lifecycle join must NOT fire CMR1"
        );

        let boundary = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "completion_record", "\"yes\""),
                pos("c1", "wo_ref", "w1"),
                pos("c1", "join_conserved", "w9"),
            ],
        ]);
        assert!(
            fired(&boundary, REFUSE_CMR1),
            "conserved-join edge to an unrelated work order leaves (c1, w1) unconserved: CMR1 fires"
        );

        let flipped = derive_with_rules(
            neuter_rules(&cmms_rank_rules(), "join_conserved"),
            [
                edb_marker_facts(),
                vec![
                    pos("c1", "completion_record", "\"yes\""),
                    pos("c1", "wo_ref", "w1"),
                    pos("c1", "join_conserved", "w1"),
                ],
            ],
        );
        assert!(
            fired(&flipped, REFUSE_CMR1),
            "neutered join_conserved must flip CMR1 ON on the clean case: {flipped}"
        );

        let unlinked = derive([
            edb_marker_facts(),
            vec![pos("c1", "completion_record", "\"yes\"")],
        ]);
        assert!(
            !fired(&unlinked, REFUSE_CMR1),
            "unlinked completion must NOT fire CMR1 (it is CMMS-05 0xE13F's case)"
        );
    }

    #[test]
    fn cmr2_fires_iff_work_order_completion_does_not_follow_its_transition() {
        let fired_case = derive([
            edb_meta_facts_for_cmr2(),
            vec![
                pos("w1", "closed_work_order", "\"yes\""),
                pos("c1", "completion_record", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_CMR2),
            "completion not following its logged transition must fire CMR2: {fired_case}"
        );

        let clean = derive([
            edb_meta_facts_for_cmr2(),
            vec![
                pos("w1", "closed_work_order", "\"yes\""),
                pos("c1", "completion_record", "\"yes\""),
                pos("w1", "transition_precedes", "c1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_CMR2),
            "completion following its logged transition must NOT fire CMR2"
        );

        let boundary = derive([
            edb_meta_facts_for_cmr2(),
            vec![
                pos("w1", "closed_work_order", "\"yes\""),
                pos("c1", "completion_record", "\"yes\""),
                pos("c9", "completion_record", "\"yes\""),
                pos("w1", "transition_precedes", "c9"),
            ],
        ]);
        assert!(
            fired(&boundary, REFUSE_CMR2),
            "precedes edge to an unrelated completion leaves (w1, c1) unordered: CMR2 fires"
        );

        let flipped = derive_with_rules(
            neuter_rules(&cmms_rank_rules(), "transition_precedes"),
            [
                edb_meta_facts_for_cmr2(),
                vec![
                    pos("w1", "closed_work_order", "\"yes\""),
                    pos("c1", "completion_record", "\"yes\""),
                    pos("w1", "transition_precedes", "c1"),
                ],
            ],
        );
        assert!(
            fired(&flipped, REFUSE_CMR2),
            "neutered transition_precedes must flip CMR2 ON on the clean case: {flipped}"
        );

        let not_completed = derive([
            edb_meta_facts_for_cmr2(),
            vec![pos("w1", "closed_work_order", "\"yes\"")],
        ]);
        assert!(
            !fired(&not_completed, REFUSE_CMR2),
            "work order with no completion attachment must NOT fire CMR2 (CMMS-03-family ground)"
        );
    }

    #[test]
    fn red_witness_facts_fire_the_families() {
        let resp = derive([
            [edb_marker_facts(), edb_meta_facts_for_cmr2()].concat(),
            vec![
                pos("c1", "completion_record", "\"yes\""),
                pos("c1", "wo_ref", "w1"),
                pos("w1", "closed_work_order", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&resp, REFUSE_CMR1) && fired(&resp, REFUSE_CMR2),
            "the red-witness facts must fire CMR1 and CMR2: {resp}"
        );
    }

    #[test]
    fn program_stratifies_above_stratum_zero() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": cmms_rank_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must evaluate, not refuse: {resp}"
        );
        assert_ne!(
            resp["stratifiable"], false,
            "CMMS rank-integration program must be stratifiable: {resp}"
        );
    }
}

// ================================================================================
// Multi-site asset topology (PROPOSED 0xE13E, Families A–E)
// ================================================================================
mod multisite_topology {
    use super::*;

    const REFUSE_A_PLACEMENT: &str = "refuse_cacp_0xE13E_site_placement_missing";
    const REFUSE_B_OFFBAND: &str = "refuse_cacp_0xE13E_offband_site_violation";
    const REFUSE_C_TENANT: &str = "refuse_cacp_0xE13E_foreign_tenant_violation";
    const REFUSE_D_GROUNDING: &str = "refuse_cacp_0xE13E_site_grounding_violation";
    const REFUSE_E_ADMISSION: &str = "refuse_cacp_0xE13E_topology_admission_missing";

    fn topology_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_A_PLACEMENT, "\"fired\""),
                vec![
                    pos(a, "asset", "\"yes\""),
                    neg(a, "has_site_placement", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_B_OFFBAND, "\"fired\""),
                vec![
                    pos(a, "asset", "\"yes\""),
                    pos(a, "at_site", s),
                    pos(s, "offband_site", "\"yes\""),
                ],
            ),
            rule(
                pos(s, REFUSE_C_TENANT, "\"fired\""),
                vec![
                    pos(s, "site", "\"yes\""),
                    pos(s, "foreign_tenant", "\"yes\""),
                ],
            ),
            rule(
                pos(s, REFUSE_D_GROUNDING, "\"fired\""),
                vec![
                    pos(s, "site", "\"yes\""),
                    neg(s, "site_grounded", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_E_ADMISSION, "\"fired\""),
                vec![
                    pos(a, "multisite_asset", "\"yes\""),
                    neg(a, "topology_admitted", "\"yes\""),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("has_site_placement", "is", "edb-only"),
            pos("site_grounded", "is", "edb-only"),
            pos("topology_admitted", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(topology_rules(), facts)
    }

    fn silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        neutered_silent(
            &topology_rules(),
            predicate,
            facts,
            &[
                REFUSE_A_PLACEMENT,
                REFUSE_B_OFFBAND,
                REFUSE_C_TENANT,
                REFUSE_D_GROUNDING,
                REFUSE_E_ADMISSION,
            ],
        )
    }

    #[test]
    fn strata_check_succeeds_over_the_topology_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": topology_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [
            REFUSE_A_PLACEMENT,
            REFUSE_B_OFFBAND,
            REFUSE_C_TENANT,
            REFUSE_D_GROUNDING,
            REFUSE_E_ADMISSION,
        ] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn a_fires_iff_asset_has_no_site_placement() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("\"asset/12.1\"", "asset", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_A_PLACEMENT),
            "asset without site placement must fire 0xE13E Family A; derived: {fired_case}"
        );

        let clean_placed = derive([
            edb_marker_facts(),
            vec![
                pos("\"asset/12.1\"", "asset", "\"yes\""),
                pos("\"asset/12.1\"", "has_site_placement", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean_placed, REFUSE_A_PLACEMENT),
            "asset with a placement must NOT fire Family A"
        );

        assert!(
            silent(
                "asset",
                vec![vec![pos("\"asset/12.1\"", "asset", "\"yes\"")]],
            ),
            "neutered asset must silence Family A"
        );
    }

    #[test]
    fn b_fires_iff_at_site_joins_to_an_offband_site() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("\"asset/12.2\"", "asset", "\"yes\""),
                pos("\"asset/12.2\"", "at_site", "\"site/9.9\""),
                pos("\"site/9.9\"", "offband_site", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_B_OFFBAND),
            "off-band placement must fire Family B; derived: {fired_case}"
        );

        let clean_onband = derive([
            edb_marker_facts(),
            vec![
                pos("\"asset/12.2\"", "asset", "\"yes\""),
                pos("\"asset/12.2\"", "at_site", "\"site/11.1\""),
                pos("\"site/11.1\"", "offband_site", "\"no\""),
            ],
        ]);
        assert!(
            !fired(&clean_onband, REFUSE_B_OFFBAND),
            "on-band placement must NOT fire Family B"
        );

        let clean_unlinked = derive([
            edb_marker_facts(),
            vec![
                pos("\"asset/12.2\"", "asset", "\"yes\""),
                pos("\"asset/12.2\"", "at_site", "\"site/11.1\""),
                pos("\"site/9.9\"", "offband_site", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean_unlinked, REFUSE_B_OFFBAND),
            "offband fact on an unreferenced site must NOT fire Family B"
        );

        let neutered_b = derive_with_rules(
            neuter_rules(&topology_rules(), "at_site"),
            vec![vec![
                pos("\"asset/12.2\"", "asset", "\"yes\""),
                pos("\"asset/12.2\"", "at_site", "\"site/9.9\""),
                pos("\"site/9.9\"", "offband_site", "\"yes\""),
            ]],
        );
        assert!(
            !fired(&neutered_b, REFUSE_B_OFFBAND),
            "neutered at_site must silence Family B: {neutered_b}"
        );
    }

    #[test]
    fn c_fires_iff_site_carries_a_foreign_tenant_fact() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("\"site/11.3\"", "site", "\"yes\""),
                pos("\"site/11.3\"", "foreign_tenant", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_C_TENANT),
            "foreign-tenant site must fire Family C; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![pos("\"site/11.1\"", "site", "\"yes\"")],
        ]);
        assert!(
            !fired(&clean, REFUSE_C_TENANT),
            "site without a foreign_tenant fact must NOT fire Family C"
        );

        let neutered_c = derive_with_rules(
            neuter_rules(&topology_rules(), "foreign_tenant"),
            vec![vec![
                pos("\"site/11.3\"", "site", "\"yes\""),
                pos("\"site/11.3\"", "foreign_tenant", "\"yes\""),
            ]],
        );
        assert!(
            !fired(&neutered_c, REFUSE_C_TENANT),
            "neutered foreign_tenant must silence Family C: {neutered_c}"
        );
    }

    #[test]
    fn d_fires_iff_site_has_no_grounded_fact() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("\"site/11.4\"", "site", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_D_GROUNDING),
            "site without ni grounding must fire Family D; derived: {fired_case}"
        );

        let clean_grounded = derive([
            edb_marker_facts(),
            vec![
                pos("\"site/11.1\"", "site", "\"yes\""),
                pos("\"site/11.1\"", "site_grounded", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean_grounded, REFUSE_D_GROUNDING),
            "grounded site must NOT fire Family D"
        );

        assert!(
            silent(
                "site",
                vec![vec![
                    pos("\"site/11.4\"", "site", "\"yes\""),
                    pos("\"site/11.4\"", "foreign_tenant", "\"yes\""),
                ]],
            ),
            "neutered site must silence Families C and D"
        );
    }

    #[test]
    fn e_fires_iff_multisite_asset_has_no_admission() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("\"asset/12.3\"", "multisite_asset", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_E_ADMISSION),
            "multi-site asset without topology admission must fire Family E; derived: {fired_case}"
        );

        let clean_admitted = derive([
            edb_marker_facts(),
            vec![
                pos("\"asset/12.2\"", "multisite_asset", "\"yes\""),
                pos("\"asset/12.2\"", "topology_admitted", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean_admitted, REFUSE_E_ADMISSION),
            "admitted multi-site asset must NOT fire Family E"
        );

        let clean_single_site = derive([
            edb_marker_facts(),
            vec![pos("\"asset/12.1\"", "asset", "\"yes\"")],
        ]);
        assert!(
            !fired(&clean_single_site, REFUSE_E_ADMISSION),
            "single-site asset must NOT fire Family E (T-04 targets multi-site only)"
        );

        assert!(
            silent(
                "multisite_asset",
                vec![vec![pos("\"asset/12.3\"", "multisite_asset", "\"yes\"")]],
            ),
            "neutered multisite_asset must silence Family E"
        );
    }

    #[test]
    fn red_witness_payload_is_refused_by_all_five_families() {
        let resp = derive([
            edb_marker_facts(),
            vec![
                pos("\"asset/12.1\"", "asset", "\"yes\""),
                pos("\"asset/12.2\"", "asset", "\"yes\""),
                pos("\"asset/12.2\"", "at_site", "\"site/9.9\""),
                pos("\"site/9.9\"", "offband_site", "\"yes\""),
                pos("\"site/11.3\"", "site", "\"yes\""),
                pos("\"site/11.3\"", "foreign_tenant", "\"yes\""),
                pos("\"site/11.4\"", "site", "\"yes\""),
                pos("\"asset/12.3\"", "multisite_asset", "\"yes\""),
            ],
        ]);
        for refuse in [
            REFUSE_A_PLACEMENT,
            REFUSE_B_OFFBAND,
            REFUSE_C_TENANT,
            REFUSE_D_GROUNDING,
            REFUSE_E_ADMISSION,
        ] {
            assert!(
                fired(&resp, refuse),
                "{refuse} must fire on the red payload: {resp}"
            );
        }
    }

    #[test]
    fn valid_fixture_payload_is_refused_by_no_family() {
        let resp = derive([
            edb_marker_facts(),
            vec![
                pos("\"asset/12.1\"", "asset", "\"yes\""),
                pos("\"asset/12.1\"", "has_site_placement", "\"yes\""),
                pos("\"asset/12.1\"", "at_site", "\"site/11.1\""),
                pos("\"asset/12.2\"", "asset", "\"yes\""),
                pos("\"asset/12.2\"", "has_site_placement", "\"yes\""),
                pos("\"asset/12.2\"", "at_site", "\"site/11.1\""),
                pos("\"asset/12.2\"", "at_site", "\"site/11.2\""),
                pos("\"asset/12.2\"", "multisite_asset", "\"yes\""),
                pos("\"asset/12.2\"", "topology_admitted", "\"yes\""),
                pos("\"site/11.1\"", "site", "\"yes\""),
                pos("\"site/11.1\"", "site_grounded", "\"yes\""),
                pos("\"site/11.2\"", "site", "\"yes\""),
                pos("\"site/11.2\"", "site_grounded", "\"yes\""),
            ],
        ]);
        for refuse in [
            REFUSE_A_PLACEMENT,
            REFUSE_B_OFFBAND,
            REFUSE_C_TENANT,
            REFUSE_D_GROUNDING,
            REFUSE_E_ADMISSION,
        ] {
            assert!(
                !fired(&resp, refuse),
                "valid payload must NOT fire {refuse}: {resp}"
            );
        }
    }
}

// ================================================================================
// Multi-site asset topology rank-integration (PROPOSED 0xE144, MS1 / MS2)
// ================================================================================
mod multisite_topology_rank {
    use super::*;

    const REFUSE_MS1: &str = "refuse_cacp_0xE144_topo_rank_not_conserved";
    const REFUSE_MS2: &str = "refuse_cacp_0xE144_topo_placement_out_of_order";

    fn multisite_rank_rules() -> Vec<Value> {
        let p = "?p";
        let r = "?r";
        let a = "?a";
        vec![
            rule(
                pos(p, REFUSE_MS1, "\"fired\""),
                vec![
                    pos(p, "multi_site_asset", "\"yes\""),
                    pos(p, "topo_receipt_ref", r),
                    neg(p, "topo_join_conserved", r),
                ],
            ),
            rule(
                pos(a, REFUSE_MS2, "\"fired\""),
                vec![
                    pos(a, "topo_placed_asset", "\"yes\""),
                    pos(r, "topology_receipt", "\"yes\""),
                    neg(a, "receipt_precedes", r),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("multi_site_asset", "is", "edb-only"),
            pos("topo_receipt_ref", "is", "edb-only"),
            pos("topo_join_conserved", "is", "edb-only"),
            pos("topo_placed_asset", "is", "edb-only"),
            pos("topology_receipt", "is", "edb-only"),
            pos("receipt_precedes", "is", "edb-only"),
        ]
    }

    fn edb_meta_facts_for_ms2() -> Vec<Value> {
        vec![
            pos("multi_site_asset", "is", "edb-only"),
            pos("topo_placed_asset", "is", "edb-only"),
            pos("topology_receipt", "is", "edb-only"),
            pos("receipt_precedes", "is", "edb-only"),
        ]
    }

    fn ed2_marker_facts_for_ms2_fallback() -> Vec<Value> {
        vec![
            pos("p1", "topo_placed_asset", "\"yes\""),
            pos("r1", "topology_receipt", "\"yes\""),
            pos("p1", "receipt_precedes", "r1"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(multisite_rank_rules(), facts)
    }

    fn silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        neutered_silent(
            &multisite_rank_rules(),
            predicate,
            facts,
            &[REFUSE_MS1, REFUSE_MS2],
        )
    }

    #[test]
    fn ms1_fires_iff_linked_asset_lacks_conserved_topo_join() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("p1", "multi_site_asset", "\"yes\""),
                pos("p1", "topo_receipt_ref", "r1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_MS1),
            "multi-site asset without a conserved topology-derivation join must fire MS1: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("p1", "multi_site_asset", "\"yes\""),
                pos("p1", "topo_receipt_ref", "r1"),
                pos("p1", "topo_join_conserved", "r1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_MS1),
            "multi-site asset with a conserved topology-derivation join must NOT fire MS1"
        );

        let boundary = derive([
            edb_marker_facts(),
            vec![
                pos("p1", "multi_site_asset", "\"yes\""),
                pos("p1", "topo_receipt_ref", "r1"),
                pos("p1", "topo_join_conserved", "r9"),
            ],
        ]);
        assert!(
            fired(&boundary, REFUSE_MS1),
            "conserved-join edge to an unrelated receipt leaves (p1, r1) unconserved: MS1 fires"
        );

        assert!(
            silent(
                "multi_site_asset",
                vec![vec![
                    pos("p1", "multi_site_asset", "\"yes\""),
                    pos("p1", "topo_receipt_ref", "r1"),
                ]]
            ),
            "neutered multi_site_asset must silence MS1"
        );
        let flipped_ms1 = derive_with_rules(
            neuter_rules(&multisite_rank_rules(), "topo_join_conserved"),
            [
                edb_marker_facts(),
                vec![
                    pos("p1", "multi_site_asset", "\"yes\""),
                    pos("p1", "topo_receipt_ref", "r1"),
                    pos("p1", "topo_join_conserved", "r1"),
                ],
            ],
        );
        assert!(
            fired(&flipped_ms1, REFUSE_MS1),
            "neutered topo_join_conserved on clean case must flip MS1 ON: {flipped_ms1}"
        );

        let unlinked = derive([
            edb_marker_facts(),
            vec![pos("p1", "multi_site_asset", "\"yes\"")],
        ]);
        assert!(
            !fired(&unlinked, REFUSE_MS1),
            "unlinked multi-site asset must NOT fire MS1 (it is T-04 0xE13E's case)"
        );
    }

    #[test]
    fn ms2_fires_iff_receipt_does_not_precede_its_placement() {
        let fired_case = derive([
            edb_meta_facts_for_ms2(),
            vec![
                pos("p1", "topo_placed_asset", "\"yes\""),
                pos("r1", "topology_receipt", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_MS2),
            "placement not preceded by its topology receipt must fire MS2: {fired_case}"
        );

        let clean = derive([ed2_marker_facts_for_ms2_fallback()]);
        assert!(
            !fired(&clean, REFUSE_MS2),
            "placement preceded by its topology receipt must NOT fire MS2"
        );

        let boundary = derive([
            edb_meta_facts_for_ms2(),
            vec![
                pos("p1", "topo_placed_asset", "\"yes\""),
                pos("r1", "topology_receipt", "\"yes\""),
                pos("r9", "topology_receipt", "\"yes\""),
                pos("p1", "receipt_precedes", "r9"),
            ],
        ]);
        assert!(
            fired(&boundary, REFUSE_MS2),
            "precedes edge to an unrelated receipt leaves (p1, r1) unordered: MS2 fires"
        );

        assert!(
            silent(
                "topo_placed_asset",
                vec![vec![
                    pos("p1", "topo_placed_asset", "\"yes\""),
                    pos("r1", "topology_receipt", "\"yes\""),
                ]]
            ),
            "neutered topo_placed_asset must silence MS2"
        );
        let flipped_ms2 = derive_with_rules(
            neuter_rules(&multisite_rank_rules(), "receipt_precedes"),
            [
                edb_meta_facts_for_ms2(),
                vec![
                    pos("p1", "topo_placed_asset", "\"yes\""),
                    pos("r1", "topology_receipt", "\"yes\""),
                    pos("p1", "receipt_precedes", "r1"),
                ],
            ],
        );
        assert!(
            fired(&flipped_ms2, REFUSE_MS2),
            "neutered receipt_precedes on clean case must flip MS2 ON: {flipped_ms2}"
        );

        let not_placed = derive([
            edb_meta_facts_for_ms2(),
            vec![pos("r1", "topology_receipt", "\"yes\"")],
        ]);
        assert!(
            !fired(&not_placed, REFUSE_MS2),
            "receipt with no placement attachment must NOT fire MS2 (base-shape ground)"
        );
    }

    #[test]
    fn red_witness_facts_fire_the_families() {
        let resp = derive([
            [edb_marker_facts(), edb_meta_facts_for_ms2()].concat(),
            vec![
                pos("p1", "multi_site_asset", "\"yes\""),
                pos("p1", "topo_receipt_ref", "r1"),
                pos("p1", "topo_placed_asset", "\"yes\""),
                pos("r1", "topology_receipt", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&resp, REFUSE_MS1) && fired(&resp, REFUSE_MS2),
            "the red-witness facts must fire MS1 and MS2: {resp}"
        );
    }

    #[test]
    fn program_stratifies_above_stratum_zero() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": multisite_rank_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must evaluate, not refuse: {resp}"
        );
        assert_ne!(
            resp["stratifiable"], false,
            "multi-site rank-integration program must be stratifiable: {resp}"
        );
    }
}

// ================================================================================
// Unlogged verbal approval rank-integration (PROPOSED 0xE13D, UV1 / UV2)
// ================================================================================
mod uva_rank {
    use super::*;

    const REFUSE_UV1: &str = "refuse_cacp_0xE13D_penalty_rank_not_derived";
    const REFUSE_UV2: &str = "refuse_cacp_0xE13D_penalty_out_of_order";

    fn uva_rank_rules() -> Vec<Value> {
        let p = "?p";
        let v = "?v";
        let vv = "?vv";
        vec![
            rule(
                pos(p, REFUSE_UV1, "\"fired\""),
                vec![
                    pos(p, "penalty_record", "\"yes\""),
                    pos(p, "verbal_penalty_ref", v),
                    neg(p, "log_join_conserved", v),
                ],
            ),
            rule(
                pos(vv, REFUSE_UV2, "\"fired\""),
                vec![
                    pos(vv, "penalized_approval", "\"yes\""),
                    pos(p, "penalty_record", "\"yes\""),
                    neg(vv, "approval_precedes", p),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("penalty_record", "is", "edb-only"),
            pos("verbal_penalty_ref", "is", "edb-only"),
            pos("log_join_conserved", "is", "edb-only"),
            pos("penalized_approval", "is", "edb-only"),
            pos("approval_precedes", "is", "edb-only"),
        ]
    }

    fn edb_meta_facts_for_uv2() -> Vec<Value> {
        vec![
            pos("penalty_record", "is", "edb-only"),
            pos("penalized_approval", "is", "edb-only"),
            pos("approval_precedes", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(uva_rank_rules(), facts)
    }

    #[test]
    fn uv1_fires_iff_linked_penalty_lacks_conserved_log_join() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("p1", "penalty_record", "\"yes\""),
                pos("p1", "verbal_penalty_ref", "v1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UV1),
            "penalty without a conserved log-derivation join must fire UV1: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("p1", "penalty_record", "\"yes\""),
                pos("p1", "verbal_penalty_ref", "v1"),
                pos("p1", "log_join_conserved", "v1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UV1),
            "penalty with a conserved log-derivation join must NOT fire UV1"
        );

        let boundary = derive([
            edb_marker_facts(),
            vec![
                pos("p1", "penalty_record", "\"yes\""),
                pos("p1", "verbal_penalty_ref", "v1"),
                pos("p1", "log_join_conserved", "v9"),
            ],
        ]);
        assert!(
            fired(&boundary, REFUSE_UV1),
            "conserved-join edge to an unrelated approval leaves (p1, v1) unconserved: UV1 fires"
        );

        let neutered_clean = derive_with_rules(
            neuter_rules(&uva_rank_rules(), "log_join_conserved"),
            vec![vec![
                pos("p1", "penalty_record", "\"yes\""),
                pos("p1", "verbal_penalty_ref", "v1"),
                pos("p1", "log_join_conserved", "v1"),
            ]],
        );
        assert!(
            fired(&neutered_clean, REFUSE_UV1),
            "neutered log_join_conserved must flip UV1 ON even when log_join_conserved(p1, v1) holds: {neutered_clean}"
        );

        let unlinked = derive([
            edb_marker_facts(),
            vec![pos("p1", "penalty_record", "\"yes\"")],
        ]);
        assert!(
            !fired(&unlinked, REFUSE_UV1),
            "unlinked penalty must NOT fire UV1 (it is UVA-05 0xE13C's case)"
        );
    }

    #[test]
    fn uv2_fires_iff_approval_does_not_precede_its_penalty() {
        let fired_case = derive([
            edb_meta_facts_for_uv2(),
            vec![
                pos("v1", "penalized_approval", "\"yes\""),
                pos("p1", "penalty_record", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UV2),
            "approval not preceding its penalty must fire UV2: {fired_case}"
        );

        let clean = derive([
            edb_meta_facts_for_uv2(),
            vec![
                pos("v1", "penalized_approval", "\"yes\""),
                pos("p1", "penalty_record", "\"yes\""),
                pos("v1", "approval_precedes", "p1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UV2),
            "approval preceding its penalty must NOT fire UV2"
        );

        let boundary = derive([
            edb_meta_facts_for_uv2(),
            vec![
                pos("v1", "penalized_approval", "\"yes\""),
                pos("p1", "penalty_record", "\"yes\""),
                pos("p9", "penalty_record", "\"yes\""),
                pos("v1", "approval_precedes", "p9"),
            ],
        ]);
        assert!(
            fired(&boundary, REFUSE_UV2),
            "precedes edge to an unrelated penalty leaves (v1, p1) unordered: UV2 fires"
        );

        let neutered_clean = derive_with_rules(
            neuter_rules(&uva_rank_rules(), "approval_precedes"),
            vec![vec![
                pos("v1", "penalized_approval", "\"yes\""),
                pos("p1", "penalty_record", "\"yes\""),
                pos("v1", "approval_precedes", "p1"),
            ]],
        );
        assert!(
            fired(&neutered_clean, REFUSE_UV2),
            "neutered approval_precedes must flip UV2 ON even when approval_precedes(v1, p1) holds: {neutered_clean}"
        );

        let not_penalized = derive([
            edb_meta_facts_for_uv2(),
            vec![pos("p1", "penalty_record", "\"yes\"")],
        ]);
        assert!(
            !fired(&not_penalized, REFUSE_UV2),
            "approval with no penalty attachment must NOT fire UV2 (UVA-03-family ground)"
        );
    }

    #[test]
    fn red_witness_facts_fire_the_families() {
        let resp = derive([
            [edb_marker_facts(), edb_meta_facts_for_uv2()].concat(),
            vec![
                pos("p1", "penalty_record", "\"yes\""),
                pos("p1", "verbal_penalty_ref", "v1"),
                pos("v1", "penalized_approval", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&resp, REFUSE_UV1) && fired(&resp, REFUSE_UV2),
            "the red-witness facts must fire UV1 and UV2: {resp}"
        );
    }

    #[test]
    fn program_stratifies_above_stratum_zero() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": uva_rank_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must evaluate, not refuse: {resp}"
        );
        assert_ne!(
            resp["stratifiable"], false,
            "UVA rank-integration program must be stratifiable: {resp}"
        );
    }
}
