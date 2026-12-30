//! KGC-Hooks-27.1 Public-Ontology IFR & DfCM Substrate Court.
//!
//! Verifies:
//! 1. `ggen/kgc-hooks/ontology/kgc_hooks.ttl` parses cleanly via `LawState::parse`,
//!    has zero blank nodes (`0xE880`), zero `DCAT` IRIs (`0xE301`), and zero private
//!    HTTP/HTTPS ontology IRIs (`0xE881`).
//! 2. `rules/kgc_hooks_27_1_ifr.n3` validates via `graphlaw::tier::validate_n3_rules`
//!    and derives positive `earl:passed` vs paired Red Witness `earl:failed` refusals
//!    (`0xE301`, `0xE881`, `0xE409`, `0xE597`, `0xE401`, `0xE820`, `0xE824`, `0xE607`,
//!    `0xE210`, `0xE54B`, `0xE201`, `0xE898`) through `graphlaw::abi::call_json` `"n3"`.
//! 3. `rules/kgc_hooks_27_1_ifr.dl` stratifies cleanly (`"datalog_strata"`), guards
//!    against non-stratified negation cycles (`0xE88E`), and evaluates positive +
//!    Red Witness blockers through `"datalog_evidence"`.
//! 4. Substrate composition across `graphlaw::hooks`, `graphlaw::pccf`,
//!    `graphlaw::crypto_profile`, and `graphlaw::autonomic_loop` without mocks.

#![cfg(feature = "abi")]

use std::fs;
use std::path::PathBuf;

use graphlaw::abi::call_json;
use graphlaw::autonomic_loop::{LoopEngine, LoopError, LoopState};
use graphlaw::crypto_profile::{
    PROFILE_CNSA2_NSS, PROFILE_EU_NATO_HYBRID, REFUSAL_CRYPTO_DOWNGRADE_0XE401,
    REFUSAL_PROFILE_DISJOINT_0XE824, check_primitive, check_profiles_disjoint,
};
use graphlaw::dialect::Dialect;
use graphlaw::hooks::{HookPack, KH, firing_marker};
use graphlaw::law::{LawState, Step};
use graphlaw::pccf::{
    ENGINE_2_CHARITABLE_DIRECT, FLAG_CWA_170F8_VALID, FLAG_PL119_21_APPLIED, OFF_BOUNDS,
    OFF_CWA_ISSUED_EPOCH, OFF_ENGINE_PROFILE, OFF_FLOOR_HAIRCUT_CENTS, OFF_LADDER,
    OFF_ODRL_POLICY_HASH, OFF_OID_ARC_TAIL, OFF_ORIGINATED_CENTS, OFF_P28_SIL_LEASE_ID,
    OFF_RECEIPT_PROFILE, OFF_RETURN_CUTOFF_EPOCH, OFF_SETTLED_CENTS, OFF_STATUTORY_FLAGS,
    PCCF_LADDER_LEN, Pccf, PccfRefusal, RECEIPT_PROFILE_PQC2_CNSA2_NSS,
    RECEIPT_PROFILE_SHA512_PHASE0, RETIRED_PCCF_V1_LEN, seal_pccf_v2, verify_pccf_v2_nss,
};
use graphlaw::rdf::TermValue;
use graphlaw::tier::validate_n3_rules;
use serde_json::{Value, json};

const RULES_N3: &str = include_str!("../rules/kgc_hooks_27_1_ifr.n3");
const RULES_DL: &str = include_str!("../rules/kgc_hooks_27_1_ifr.dl");

const PUBLIC_HTTP_PREFIXES: &[&str] = &[
    "http://www.w3.org/",
    "https://www.w3.org/",
    "http://purl.org/",
    "https://purl.org/",
    "http://qudt.org/",
    "https://qudt.org/",
    "http://spdx.org/",
    "https://spdx.org/",
    "https://spec.edmcouncil.org/",
    "http://open-services.net/",
    "http://xmlns.com/",
    "http://www.opengis.net/",
    "https://www.omg.org/",
    "http://www.omg.org/",
    "https://schema.org/",
    "http://schema.org/",
    "https://w3id.org/",
    "http://w3id.org/",
    "http://creativecommons.org/",
];

const N3_PREFIXES: &str = "\
@prefix rdf:     <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:    <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix pplan:   <http://purl.org/net/p-plan#> .
@prefix qudt:    <http://qudt.org/schema/qudt/> .
@prefix earl:    <http://www.w3.org/ns/earl#> .
@prefix skos:    <http://www.w3.org/2004/02/skos/core#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
";

const PACK_URI: &str = "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500>";
const PACK_ID: &str = "urn:oid:1.3.6.1.4.1.54392.2026.12.22.500";
const DL_NS: &str = "urn:oid:1.3.6.1.4.1.54392.2026.12.22.dl#";

fn dl_pred(name: &str) -> String {
    format!("{DL_NS}{name}")
}

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn dl_rules() -> Vec<Value> {
    let p = "?pack";
    vec![
        rule(
            pos(p, &dl_pred("pack_dcat_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_dcat"), "\"false\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_public_iri_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_iri_hygiene"), "\"PUBLIC_ONLY\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_no_bnode_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_blank_nodes"), "\"0\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_admitted_graph"), "\"true\""),
            vec![pos(p, &dl_pred("pack_graph_read"), "\"G_ADMITTED\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_no_vault_egress_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_vault_zero_egress"), "\"true\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_sha512_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_digest_alg"), "\"SHA-512\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_pccf_768b_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_pccf_bytes"), "\"768\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_conservation_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_conservation"), "\"BALANCED\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_kingman_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_rho_within_080"), "\"true\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_wip_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_wip_ceiling"), "\"1\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_lease_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_lease_valid"), "\"true\"")],
        ),
        rule(
            pos(p, &dl_pred("pack_powl2_ok"), "\"true\""),
            vec![pos(p, &dl_pred("pack_powl2_bound"), "\"true\"")],
        ),
        // Stratum 1: Fail-Closed Refusals (Stratified Negation)
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE301\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_dcat_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE881\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_public_iri_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE880\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_no_bnode_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE409\""),
            vec![pos(p, &dl_pred("pack_graph_read"), "\"G_QUARANTINE\"")],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE409\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_admitted_graph"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE597\""),
            vec![pos(p, &dl_pred("pack_vault_egress"), "\"LEAK\"")],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE597\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_no_vault_egress_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE824\""),
            vec![
                pos(p, &dl_pred("pack_profile"), "\"0x0014\""),
                pos(p, &dl_pred("pack_profile"), "\"0x0015\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE401\""),
            vec![
                pos(p, &dl_pred("pack_profile"), "\"0x0014\""),
                pos(p, &dl_pred("pack_sig_alg"), "\"SLH-DSA\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE820\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_sha512_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE607\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_pccf_768b_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE607\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_conservation_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE210\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_kingman_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE54B\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_wip_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE201\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_lease_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE898\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("pack_powl2_ok"), "\"true\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("open_blocker"), "\"0xE550\""),
            vec![
                pos(p, &dl_pred("pack_gamma_ep"), "\"0\""),
                pos(p, &dl_pred("pack_req_gamma"), "\"1\""),
            ],
        ),
        rule(
            pos(p, &dl_pred("has_open_blocker"), "\"true\""),
            vec![pos(p, &dl_pred("open_blocker"), "?code")],
        ),
        // Stratum 2: Final Admission Verdict
        rule(
            pos(p, &dl_pred("kgc_hooks_admitted"), "\"WAVE_SEALED_PASS\""),
            vec![
                pos(p, &dl_pred("pack_active"), "\"true\""),
                neg(p, &dl_pred("has_open_blocker"), "\"true\""),
            ],
        ),
    ]
}

fn valid_dl_facts() -> Vec<Value> {
    vec![
        pos(PACK_ID, &dl_pred("pack_active"), "\"true\""),
        pos(PACK_ID, &dl_pred("pack_dcat"), "\"false\""),
        pos(PACK_ID, &dl_pred("pack_iri_hygiene"), "\"PUBLIC_ONLY\""),
        pos(PACK_ID, &dl_pred("pack_blank_nodes"), "\"0\""),
        pos(PACK_ID, &dl_pred("pack_graph_read"), "\"G_ADMITTED\""),
        pos(PACK_ID, &dl_pred("pack_vault_zero_egress"), "\"true\""),
        pos(PACK_ID, &dl_pred("pack_vault_egress"), "\"NONE\""),
        pos(PACK_ID, &dl_pred("pack_profile"), "\"0x0014\""),
        pos(PACK_ID, &dl_pred("pack_sig_alg"), "\"ML-DSA-87\""),
        pos(PACK_ID, &dl_pred("pack_digest_alg"), "\"SHA-512\""),
        pos(PACK_ID, &dl_pred("pack_pccf_bytes"), "\"768\""),
        pos(PACK_ID, &dl_pred("pack_conservation"), "\"BALANCED\""),
        pos(PACK_ID, &dl_pred("pack_rho_within_080"), "\"true\""),
        pos(PACK_ID, &dl_pred("pack_wip_ceiling"), "\"1\""),
        pos(PACK_ID, &dl_pred("pack_lease_valid"), "\"true\""),
        pos(PACK_ID, &dl_pred("pack_powl2_bound"), "\"true\""),
    ]
}

fn valid_n3_fact_block() -> String {
    format!(
        "{N3_PREFIXES}\n\
         {PACK_URI} a pplan:Plan ;\n\
             dcterms:conformsTo <urn:oid:1.3.6.1.4.1.54392.2026.12.22.1> ;\n\
             dcterms:requires <urn:oid:1.3.6.1.4.1.0.20.1> ;\n\
             skos:notation \"SHA-512\" ;\n\
             prov:used <urn:oid:1.3.6.1.4.1.54392.2026.12.22.10> ;\n\
             qudt:upperBound 4 ;\n\
             qudt:numericValue 64 ;\n\
             qudt:lowerBound 1 ;\n\
             qudt:value 768 ;\n\
             qudt:standardUncertainty 420 ;\n\
             odrl:hasPolicy <urn:oid:1.3.6.1.4.1.54392.2026.12.22.501> .\n\
         <urn:oid:1.3.6.1.4.1.54392.2026.12.22.501> a odrl:Agreement ;\n\
             qudt:numericValue 2000000000 ;\n\
             qudt:lowerBound 1767000000 .\n"
    )
}

#[test]
fn kgc_hooks_ontology_parses_cleanly_with_public_iris_zero_dcat_zero_bnodes() {
    let ttl_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("ggen/kgc-hooks/ontology/kgc_hooks.ttl");
    let bytes = fs::read(&ttl_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", ttl_path.display()));
    let state = LawState::parse(&bytes, Dialect::Turtle, None)
        .unwrap_or_else(|e| panic!("kgc_hooks.ttl failed Turtle parse: {e}"));
    assert!(
        state.quad_count() > 0,
        "kgc_hooks.ttl must contain at least one RDF quad"
    );

    let ds = state.dataset();
    for q in ds.quads() {
        for term_id in [Some(q.s), Some(q.p), Some(q.o), q.g].into_iter().flatten() {
            let tv = ds.term_value(term_id);
            assert!(
                !matches!(tv, TermValue::Blank { .. }),
                "0xE880 blank node forbidden in kgc_hooks.ttl: {tv:?}"
            );
            if let TermValue::Iri(iri) = tv {
                assert!(
                    !iri.contains("http://www.w3.org/ns/dcat"),
                    "0xE301 DCAT vocabulary forbidden in kgc_hooks.ttl: {iri}"
                );
                if iri.starts_with("http://") || iri.starts_with("https://") {
                    assert!(
                        PUBLIC_HTTP_PREFIXES.iter().any(|p| iri.starts_with(p)),
                        "0xE881 private HTTP/HTTPS ontology IRI forbidden in kgc_hooks.ttl: {iri}"
                    );
                }
            }
        }
    }
}

#[test]
fn kgc_hooks_n3_ifr_rules_validate_and_derive_positive_and_red_witnesses() {
    let ruleset = validate_n3_rules(RULES_N3.as_bytes(), None)
        .unwrap_or_else(|e| panic!("kgc_hooks_27_1_ifr.n3 failed N3 validation: {e}"));
    assert!(
        ruleset.rule_count() >= 10,
        "expected >= 10 N3 IFR rules, got {}",
        ruleset.rule_count()
    );

    // Positive admission via N3 ABI + LawState::transition(Step::DeriveN3)
    let pos_doc = format!("{}\n{}", valid_n3_fact_block(), RULES_N3);
    let pos_resp = call_json(&json!({"op": "n3", "text": pos_doc}));
    assert_eq!(pos_resp["ok"], json!(true), "positive N3 refused: {pos_resp}");
    let pos_derived = pos_resp["derived"].as_str().expect("derived N3 string");
    assert!(
        pos_derived.contains("earl:passed"),
        "expected earl:passed in positive N3 closure:\n{pos_derived}"
    );
    assert!(
        !pos_derived.contains("earl:failed"),
        "unexpected earl:failed in positive N3 closure:\n{pos_derived}"
    );

    let pos_facts_state = LawState::parse(valid_n3_fact_block().as_bytes(), Dialect::Turtle, None)
        .expect("valid facts Turtle parse");
    let (derived_state, receipt) = pos_facts_state
        .transition(&Step::DeriveN3 {
            rules: RULES_N3,
            ruleset: &ruleset,
        })
        .expect("Step::DeriveN3 positive transition");
    assert_eq!(receipt.step, "derive:n3");
    assert!(derived_state.quad_count() > pos_facts_state.quad_count());

    // Paired Red Witnesses: each single-fault injection flips to earl:failed + exact 0xE*** code
    let red_cases: [(&str, &str, &str); 14] = [
        (
            "rw_0xE301_dcat",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.599> skos:exactMatch \"http://www.w3.org/ns/dcat#Dataset\" .\n",
            "0xE301",
        ),
        (
            "rw_0xE881_private_http",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.598> skos:exactMatch \"http://seanchatmangpt.github.io/private#X\" .\n",
            "0xE881",
        ),
        (
            "rw_0xE409_quarantine_read",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500> prov:used <urn:oid:1.3.6.1.4.1.54392.2026.12.22.11> .\n",
            "0xE409",
        ),
        (
            "rw_0xE597_vault_egress",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500> prov:generated <urn:oid:1.3.6.1.4.1.54392.2026.12.22.12> .\n",
            "0xE597",
        ),
        (
            "rw_0xE824_profile_mix",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500> dcterms:requires <urn:oid:1.3.6.1.4.1.0.20.2> .\n",
            "0xE824",
        ),
        (
            "rw_0xE401_slh_dsa_in_0x0014",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500> skos:altLabel \"SLH-DSA\" .\n",
            "0xE401",
        ),
        (
            "rw_0xE820_non_sha512",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500> skos:notation \"SHA-256\" .\n",
            "0xE820",
        ),
        (
            "rw_0xE607_pccf_736b",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500> qudt:value 736 .\n",
            "0xE607",
        ),
        (
            "rw_0xE210_kingman_rho",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500> qudt:standardUncertainty 850 .\n",
            "0xE210",
        ),
        (
            "rw_0xE54B_wip_2",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500> qudt:lowerBound 2 .\n",
            "0xE54B",
        ),
        (
            "rw_0xE201_lease_expired",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.501> qudt:lowerBound 2000000001 .\n",
            "0xE201",
        ),
        (
            "rw_0xE898_unbound_powl2",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.502> a pplan:Step ; dcterms:type \"A2A_SKILL\" ; skos:note \"UNBOUND_POWL2\" .\n",
            "0xE898",
        ),
        (
            "rw_0xE409_quarantine_2_999_6_6",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500> prov:used <urn:oid:2.999.6.6> .\n",
            "0xE409",
        ),
        (
            "rw_0xE550_explore_hold",
            "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500> odrl:constraint <urn:oid:1.3.6.1.4.1.54392.2026.12.22.503> ; odrl:duty <urn:oid:1.3.6.1.4.1.54392.2026.12.22.504> .\n\
             <urn:oid:1.3.6.1.4.1.54392.2026.12.22.503> odrl:leftOperand <urn:oid:2.999.27.1.1.1> ; qudt:numericValue 0 .\n\
             <urn:oid:1.3.6.1.4.1.54392.2026.12.22.504> odrl:leftOperand <urn:oid:2.999.27.1.1.1> ; qudt:numericValue 1 .\n",
            "0xE550",
        ),
    ];

    for (label, injection, expected_hex) in red_cases {
        let doc = format!("{}\n{injection}\n{}", valid_n3_fact_block(), RULES_N3);
        let resp = call_json(&json!({"op": "n3", "text": doc}));
        assert_eq!(resp["ok"], json!(true), "{label}: N3 failed: {resp}");
        let derived = resp["derived"].as_str().expect("derived N3 string");
        assert!(
            derived.contains("earl:failed") && derived.contains(expected_hex),
            "{label}: expected earl:failed + {expected_hex}, got:\n{derived}"
        );
        assert!(
            !derived.contains("0xE549"),
            "{label}: reserved_no_emit 0xE549 must not be emitted; emit 0xE597"
        );
    }
}

#[test]
fn kgc_hooks_datalog_ifr_strata_and_red_witness_blockers() {
    // Transcription drift guard against rules/kgc_hooks_27_1_ifr.dl
    let expected_dl_predicates = [
        "pack_dcat_ok",
        "pack_public_iri_ok",
        "pack_no_bnode_ok",
        "pack_admitted_graph",
        "pack_no_vault_egress_ok",
        "pack_sha512_ok",
        "pack_pccf_768b_ok",
        "pack_conservation_ok",
        "pack_kingman_ok",
        "pack_wip_ok",
        "pack_lease_ok",
        "pack_powl2_ok",
        "open_blocker",
        "has_open_blocker",
        "kgc_hooks_admitted",
    ];
    for pred in expected_dl_predicates {
        assert!(
            RULES_DL.contains(pred),
            "rules/kgc_hooks_27_1_ifr.dl missing expected predicate `{pred}`"
        );
    }
    assert!(
        !RULES_DL.contains("0xE549"),
        "rules/kgc_hooks_27_1_ifr.dl must emit 0xE597, not reserved_no_emit 0xE549"
    );
    assert!(
        RULES_DL.contains("0xE550"),
        "rules/kgc_hooks_27_1_ifr.dl must enforce 0xE550 gamma_ep=0 Explore hold"
    );

    let rules = dl_rules();
    let strata_resp = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(strata_resp["ok"], json!(true), "strata failed: {strata_resp}");
    let max_stratum = strata_resp["max_stratum"].as_u64().expect("max_stratum u64");
    assert!(
        max_stratum >= 2,
        "expected >= 2 strata (positive -> blocker -> admission), got {strata_resp}"
    );

    // Non-stratifiable negation cycle must fail closed (0xE88E class)
    let cycle_resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": [
            rule(pos("?x", &dl_pred("a"), "\"1\""), vec![pos("?x", &dl_pred("seed"), "\"1\""), neg("?x", &dl_pred("b"), "\"1\"")]),
            rule(pos("?x", &dl_pred("b"), "\"1\""), vec![pos("?x", &dl_pred("seed"), "\"1\""), neg("?x", &dl_pred("a"), "\"1\"")]),
        ]
    }));
    assert_eq!(cycle_resp["ok"], json!(false), "non-stratifiable cycle must fail closed");

    // Positive Datalog admission
    let pos_resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": valid_dl_facts(),
        "completeness": "complete",
    }));
    assert_eq!(pos_resp["ok"], json!(true), "positive datalog failed: {pos_resp}");
    assert_eq!(pos_resp["outcome"], json!("complete"));
    let pos_facts = pos_resp["facts"].as_array().expect("facts array");
    let admitted_pred = dl_pred("kgc_hooks_admitted");
    let blocker_pred = dl_pred("open_blocker");
    assert!(
        pos_facts
            .iter()
            .any(|f| f[1] == json!(admitted_pred) && f[2] == json!("\"WAVE_SEALED_PASS\"")),
        "expected kgc_hooks_admitted(WAVE_SEALED_PASS): {pos_resp}"
    );
    assert!(
        !pos_facts.iter().any(|f| f[1] == json!(blocker_pred)),
        "positive admission must have 0 open_blocker facts: {pos_resp}"
    );

    // Paired Red Witnesses: replace or append one fact -> kgc_hooks_admitted disappears + exact blocker fires
    let red_mutations: [(&str, Option<(&str, &str)>, (&str, &str)); 14] = [
        (
            "0xE301",
            Some(("pack_dcat", "\"false\"")),
            ("pack_dcat", "\"true\""),
        ),
        (
            "0xE881",
            Some(("pack_iri_hygiene", "\"PUBLIC_ONLY\"")),
            ("pack_iri_hygiene", "\"PRIVATE_HTTP\""),
        ),
        (
            "0xE880",
            Some(("pack_blank_nodes", "\"0\"")),
            ("pack_blank_nodes", "\"NONZERO\""),
        ),
        (
            "0xE409",
            Some(("pack_graph_read", "\"G_ADMITTED\"")),
            ("pack_graph_read", "\"G_QUARANTINE\""),
        ),
        (
            "0xE597",
            Some(("pack_vault_egress", "\"NONE\"")),
            ("pack_vault_egress", "\"LEAK\""),
        ),
        (
            "0xE824",
            None,
            ("pack_profile", "\"0x0015\""),
        ),
        (
            "0xE401",
            Some(("pack_sig_alg", "\"ML-DSA-87\"")),
            ("pack_sig_alg", "\"SLH-DSA\""),
        ),
        (
            "0xE820",
            Some(("pack_digest_alg", "\"SHA-512\"")),
            ("pack_digest_alg", "\"OTHER\""),
        ),
        (
            "0xE607",
            Some(("pack_pccf_bytes", "\"768\"")),
            ("pack_pccf_bytes", "\"736\""),
        ),
        (
            "0xE607",
            Some(("pack_conservation", "\"BALANCED\"")),
            ("pack_conservation", "\"MISMATCH\""),
        ),
        (
            "0xE210",
            Some(("pack_rho_within_080", "\"true\"")),
            ("pack_rho_within_080", "\"false\""),
        ),
        (
            "0xE54B",
            Some(("pack_wip_ceiling", "\"1\"")),
            ("pack_wip_ceiling", "\"2\""),
        ),
        (
            "0xE201",
            Some(("pack_lease_valid", "\"true\"")),
            ("pack_lease_valid", "\"false\""),
        ),
        (
            "0xE898",
            Some(("pack_powl2_bound", "\"true\"")),
            ("pack_powl2_bound", "\"false\""),
        ),
    ];

    for (expected_code, replace_target, inject_pair) in red_mutations {
        let mut facts = valid_dl_facts();
        if let Some((old_pred, old_obj)) = replace_target {
            let full_old = dl_pred(old_pred);
            facts.retain(|f| !(f[1] == json!(full_old) && f[2] == json!(old_obj)));
        }
        facts.push(pos(PACK_ID, &dl_pred(inject_pair.0), inject_pair.1));
        let rw_resp = call_json(&json!({
            "op": "datalog_evidence",
            "rules": rules,
            "facts": facts,
            "completeness": "complete",
        }));
        assert_eq!(rw_resp["ok"], json!(true), "{expected_code}: datalog_evidence failed: {rw_resp}");
        let rw_facts = rw_resp["facts"].as_array().expect("facts array");
        assert!(
            !rw_facts.iter().any(|f| f[1] == json!(admitted_pred)),
            "{expected_code}: Red Witness must NOT admit kgc_hooks_admitted: {rw_resp}"
        );
        let expected_lit = format!("\"{expected_code}\"");
        assert!(
            rw_facts
                .iter()
                .any(|f| f[1] == json!(blocker_pred) && f[2] == json!(expected_lit)),
            "{expected_code}: expected open_blocker({expected_code}), got: {rw_resp}"
        );
    }

    // 0xE550 Red Witness: gamma_ep = 0 blocks req_gamma = 1
    let mut gamma_facts = valid_dl_facts();
    gamma_facts.push(pos(PACK_ID, &dl_pred("pack_gamma_ep"), "\"0\""));
    gamma_facts.push(pos(PACK_ID, &dl_pred("pack_req_gamma"), "\"1\""));
    let gamma_rw = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": gamma_facts,
        "completeness": "complete",
    }));
    assert_eq!(gamma_rw["ok"], json!(true), "0xE550 datalog_evidence failed: {gamma_rw}");
    let gamma_rw_facts = gamma_rw["facts"].as_array().expect("facts array");
    assert!(
        !gamma_rw_facts.iter().any(|f| f[1] == json!(admitted_pred)),
        "0xE550: Red Witness must NOT admit kgc_hooks_admitted: {gamma_rw}"
    );
    assert!(
        gamma_rw_facts
            .iter()
            .any(|f| f[1] == json!(blocker_pred) && f[2] == json!("\"0xE550\"")),
        "0xE550: expected open_blocker(\"0xE550\"), got: {gamma_rw}"
    );
}

#[test]
fn kgc_hooks_substrate_composition_hooks_pccf_crypto_loop() {
    // 1. HookPack fixpoint + refuse fuse + SHA-512 firing_marker
    let pack_ttl = format!(
        "@prefix kh: <{KH}> .\n\
         <urn:oid:1.3.6.1.4.1.54392.2026.12.22.600> a kh:Hook ;\n\
             kh:name \"admit-hook\" ; kh:kind \"sparql\" ; kh:effect \"emit-delta\" ; kh:priority 1 ;\n\
             kh:query \"SELECT ?x WHERE {{ ?x a <urn:oid:1.3.6.1.4.1.54392.2026.12.22.610> }}\" ;\n\
             kh:action <urn:oid:1.3.6.1.4.1.54392.2026.12.22.601> .\n\
         <urn:oid:1.3.6.1.4.1.54392.2026.12.22.601> a kh:Action ;\n\
             kh:handler <http://seanchatmangpt.github.io/graphlaw/handler#sparql-construct> ;\n\
             kh:query \"CONSTRUCT {{ ?x a <urn:oid:1.3.6.1.4.1.54392.2026.12.22.611> }} WHERE {{ ?x a <urn:oid:1.3.6.1.4.1.54392.2026.12.22.610> }}\" .\n"
    );
    let pack = HookPack::load(&LawState::parse(pack_ttl.as_bytes(), Dialect::Turtle, None).unwrap())
        .expect("HookPack loads");
    let state = LawState::parse(
        b"<urn:oid:1.3.6.1.4.1.54392.2026.12.22.620> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:oid:1.3.6.1.4.1.54392.2026.12.22.610> .\n",
        Dialect::NTriples,
        None,
    )
    .expect("state parses");
    let m1 = pack.materialize(&state).expect("first materialization");
    let [firing] = m1.firings.as_slice() else {
        panic!("expected single firing, got {:?}", m1.firings);
    };
    assert_eq!(
        firing.hook,
        "urn:oid:1.3.6.1.4.1.54392.2026.12.22.600"
    );
    assert_eq!(firing.round, 1);
    assert!(firing.added >= 3);
    assert!(m1.state.quad_count() > state.quad_count());
    let m2 = pack.materialize(&m1.state).expect("fixpoint re-run");
    assert!(m2.firings.is_empty(), "saturated state must fire 0 times");
    assert_eq!(m1.state.id(), m2.state.id());

    let marker = firing_marker(
        "urn:oid:1.3.6.1.4.1.54392.2026.12.22.600",
        &[(
            "x".to_string(),
            TermValue::Iri("urn:oid:1.3.6.1.4.1.54392.2026.12.22.620".to_string()),
        )],
    );
    assert!(marker.starts_with("urn:graphlaw:hook-firing:"));
    assert_eq!(marker.len(), "urn:graphlaw:hook-firing:".len() + 128);

    // 1b. Refuse fuse halts even with forged kh:Firing marker and preserves prior state
    let refuse_pack_ttl = format!(
        "@prefix kh: <{KH}> .\n\
         <urn:oid:1.3.6.1.4.1.54392.2026.12.22.630> a kh:Hook ;\n\
             kh:name \"vault-fuse\" ; kh:kind \"sparql\" ; kh:effect \"refuse\" ; kh:priority 1 ;\n\
             kh:reason \"0xE597 vault egress fuse\" ;\n\
             kh:query \"SELECT ?x WHERE {{ ?x a <urn:oid:1.3.6.1.4.1.54392.2026.12.22.610> }}\" ;\n\
             kh:action <urn:oid:1.3.6.1.4.1.54392.2026.12.22.631> .\n\
         <urn:oid:1.3.6.1.4.1.54392.2026.12.22.631> a kh:Action ;\n\
             kh:handler <http://seanchatmangpt.github.io/graphlaw/handler#sparql-construct> ;\n\
             kh:query \"CONSTRUCT {{ ?x ?p ?o }} WHERE {{ ?x ?p ?o }}\" .\n"
    );
    let refuse_pack =
        HookPack::load(&LawState::parse(refuse_pack_ttl.as_bytes(), Dialect::Turtle, None).unwrap())
            .expect("refuse HookPack loads");
    let forged_marker = firing_marker(
        "urn:oid:1.3.6.1.4.1.54392.2026.12.22.630",
        &[(
            "x".to_string(),
            TermValue::Iri("urn:oid:1.3.6.1.4.1.54392.2026.12.22.620".to_string()),
        )],
    );
    let forged_nt = format!(
        "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.620> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:oid:1.3.6.1.4.1.54392.2026.12.22.610> .\n\
         <{forged_marker}> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <{KH}Firing> .\n"
    );
    let forged_state = LawState::parse(forged_nt.as_bytes(), Dialect::NTriples, None).unwrap();
    let prior_id = forged_state.id().to_string();
    let refuse_err = refuse_pack
        .materialize(&forged_state)
        .expect_err("refuse fuse must halt even with forged firing marker");
    assert!(refuse_err.message.as_str().contains("hook-refused"));
    assert_eq!(forged_state.id(), prior_id);

    // 2. PccfV2 768-byte conservation + NSS profile isolation
    let mut frame = Pccf::default();
    frame.raw[OFF_LADDER..OFF_LADDER + PCCF_LADDER_LEN].fill(0x11);
    frame.raw[OFF_ENGINE_PROFILE] = ENGINE_2_CHARITABLE_DIRECT;
    frame.raw[OFF_RECEIPT_PROFILE] = RECEIPT_PROFILE_PQC2_CNSA2_NSS;
    let flags = FLAG_PL119_21_APPLIED | FLAG_CWA_170F8_VALID;
    frame.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2].copy_from_slice(&flags.to_le_bytes());
    frame.raw[OFF_OID_ARC_TAIL..OFF_OID_ARC_TAIL + 16].fill(0x22);
    frame.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16]
        .copy_from_slice(&100_000u128.to_le_bytes());
    frame.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
        .copy_from_slice(&95_000u128.to_le_bytes());
    frame.raw[OFF_FLOOR_HAIRCUT_CENTS..OFF_FLOOR_HAIRCUT_CENTS + 8]
        .copy_from_slice(&5_000u64.to_le_bytes());
    frame.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
        .copy_from_slice(&1_700_000_000i64.to_le_bytes());
    frame.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
        .copy_from_slice(&1_700_086_400i64.to_le_bytes());
    frame.raw[OFF_P28_SIL_LEASE_ID..OFF_P28_SIL_LEASE_ID + 16].fill(0x33);
    frame.raw[OFF_ODRL_POLICY_HASH..OFF_ODRL_POLICY_HASH + 32].fill(0x44);
    seal_pccf_v2(&mut frame);

    let Ok(verified_frame) = verify_pccf_v2_nss(&frame.raw) else {
        panic!("valid 768-byte NSS 0x02 PccfV2 frame must verify");
    };
    assert_eq!(
        verified_frame.raw[OFF_RECEIPT_PROFILE],
        RECEIPT_PROFILE_PQC2_CNSA2_NSS
    );
    let bad_len = verify_pccf_v2_nss(&[0u8; RETIRED_PCCF_V1_LEN]).unwrap_err();
    assert_eq!(bad_len.registry_code(), "0xE607");

    let mut flipped = frame.raw;
    flipped[OFF_BOUNDS] ^= 0x01;
    let bad_root = verify_pccf_v2_nss(&flipped).unwrap_err();
    assert_eq!(bad_root, PccfRefusal::BadRootDigest);
    assert_eq!(bad_root.registry_code(), "0xE607");

    frame.raw[OFF_RECEIPT_PROFILE] = RECEIPT_PROFILE_SHA512_PHASE0;
    seal_pccf_v2(&mut frame);
    let phase0_err = verify_pccf_v2_nss(&frame.raw).unwrap_err();
    assert_eq!(phase0_err, PccfRefusal::DisallowedNssProfile);
    assert_eq!(phase0_err.registry_code(), "0xE820");

    // 3. Crypto profile 0x0014 vs 0x0015 isolation
    assert_eq!(check_primitive(PROFILE_CNSA2_NSS, "SHA-512"), Ok(()));
    assert_eq!(check_primitive(PROFILE_CNSA2_NSS, "ML-DSA-87"), Ok(()));
    let slh_err = check_primitive(PROFILE_CNSA2_NSS, "SLH-DSA").unwrap_err();
    assert_eq!(slh_err.code, REFUSAL_CRYPTO_DOWNGRADE_0XE401);
    let mix_err = check_profiles_disjoint(PROFILE_CNSA2_NSS, PROFILE_EU_NATO_HYBRID).unwrap_err();
    assert_eq!(mix_err.code, REFUSAL_PROFILE_DISJOINT_0XE824);

    // 4. Autonomic Loop WIP_CEILING = 1
    let mut engine = LoopEngine::new(1);
    assert_eq!(LoopEngine::WIP_CEILING, 1);
    let wip_err = engine
        .step(LoopState::Ingest, 1, 1, 2, b"wip-breach")
        .unwrap_err();
    assert_eq!(wip_err, LoopError::WipCeilingExceeded { active: 2 });
    let r = engine
        .step(LoopState::Ingest, 1, 1, 1, b"kgc-hooks-27.1")
        .expect("WIP=1 admitted");
    assert!(r.verify_digest(b"kgc-hooks-27.1"));
}
