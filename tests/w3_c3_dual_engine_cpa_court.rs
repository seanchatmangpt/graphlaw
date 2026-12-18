#![cfg(feature = "abi")]
//! W3_C3 Dual-Engine UHNW Rail & PL 119-21 / IRC 170(f)(8) Integration Court.
//! Proves:
//! 1. G_HEX disjointness of 0xE591..0xE597 vs 0xE541..0xE550, 0xE620, 0xE605, 0xE840..0xE847 (Stratified Datalog).
//! 2. Ring-0 ODRL 2.2 & SHACL bulkheads on GW-C3-01..04 + all 8 Red Witnesses RW-DE-01..08.
//! 3. N3 integer-cent PL 119-21 + IRC 170(f)(8) / (f)(11) derivation + 768B 12-cache-line PccfV2 seal.

use graphlaw::abi::call_json;
use graphlaw::pccf::{
    ENGINE_2_CHARITABLE_DIRECT, FLAG_CWA_170F8_VALID, FLAG_NON_DAF_VERIFIED, FLAG_PL119_21_APPLIED,
    FLAG_ZERO_CUSTODY, OFF_ADMISSIBLE_DEDUCTION_CENTS, OFF_CWA_ISSUED_EPOCH, OFF_ENGINE_PROFILE,
    OFF_FLOOR_HAIRCUT_CENTS, OFF_ORIGINATED_CENTS, OFF_PLATFORM_FEE_CENTS, OFF_RECEIPT_PROFILE,
    OFF_RETURN_CUTOFF_EPOCH, OFF_SETTLED_CENTS, OFF_STATUTORY_FLAGS, Pccf,
    RECEIPT_PROFILE_SHA512_PHASE0, seal_pccf_v2, verify_pccf_v2,
};
use serde_json::{Value, json};

const BULKHEAD_SHAPES: &str = include_str!("../ontologies/c3_cpa/dual_engine_bulkheads.shacl.ttl");
const N3_RULES: &str = include_str!("../ontologies/c3_cpa/pl119_21_cwa_rules.n3");
const DL_PROGRAM: &str = include_str!("../ontologies/c3_cpa/pl119_21_cwa_court.dl");
const SQL_ROLLUP: &str = include_str!("../ontologies/c3_cpa/pl119_21_ifr_rollup.sql");
const QLEVER_EPOCH: &str = include_str!("../ontologies/c3_cpa/qlever_plane1_epoch_261215.ttl");

const EPOCH_NI: &str = "ni:///sha-512;IQYWntn-DYIGmvl0-aUJoMvIt3oe4srtEP3uAPLdosZgQO6vOvRGO0W498s8_8JBIdsgxKlpolC-2eUIfxIT2A";
const APPRAISAL_NI: &str = "ni:///sha-512;ABHRVHAGsDIRXlLthDIgtj-x5gBhIUgF5Ao78l_fNK8nO5dHAVCaorS41P0D9W_iVG0ZLckyJHuFBujTYmjJMg";

const PFX: &str = r#"
@prefix rdf:     <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix p-plan:  <http://purl.org/net/p-plan#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix earl:    <http://www.w3.org/ns/earl#> .
@prefix qudt:    <http://qudt.org/schema/qudt/> .
@prefix oslc_cm: <http://open-services.net/ns/cm#> .
"#;

fn eval_shacl(body: &str) -> Value {
    call_json(&json!({
        "op": "shacl",
        "data": { "text": format!("{PFX}\n{body}"), "dialect": "turtle" },
        "shapes": BULKHEAD_SHAPES,
    }))
}

#[test]
fn g_hex_0xe591_0xe597_disjointness_datalog_closure() {
    let rules = json!([
        {
            "head": ["?code", "urn:ghex:collision", "0xE812"],
            "body": [
                ["?code", "urn:ghex:band", "?b1"],
                ["?code", "urn:ghex:band", "?b2"],
                {"not": ["?b1", "urn:ghex:eq", "?b2"]}
            ]
        },
        {
            "head": ["urn:ghex:root", "urn:ghex:hasCollision", "yes"],
            "body": [["?code", "urn:ghex:collision", "0xE812"]]
        },
        {
            "head": ["urn:ghex:root", "urn:ghex:disjoint", "clean"],
            "body": [
                ["urn:ghex:root", "urn:ghex:kind", "registry"],
                {"not": ["urn:ghex:root", "urn:ghex:hasCollision", "yes"]}
            ]
        }
    ]);
    let strata = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(
        strata["ok"], true,
        "G_HEX disjointness strata failed: {strata}"
    );

    let bands = [
        ("0xE541", "avec_e54x"),
        ("0xE547", "reserved_e54x"),
        ("0xE549", "vault_e54x"),
        ("0xE54B", "wip_e54x"),
        ("0xE550", "blackout_e550"),
        ("0xE591", "p28_sil_e59x"),
        ("0xE592", "p28_sil_e59x"),
        ("0xE593", "p28_sil_e59x"),
        ("0xE594", "p28_sil_e59x"),
        ("0xE595", "p28_sil_e59x"),
        ("0xE596", "p28_sil_e59x"),
        ("0xE597", "p28_sil_e59x"),
        ("0xE605", "planlaw_foreign"),
        ("0xE620", "sjira_core_hold"),
        ("0xE840", "ash_a2a_mcp"),
        ("0xE843", "ash_a2a_mcp"),
        ("0xE844", "ash_a2a_mcp"),
        ("0xE847", "ash_a2a_a2a"),
    ];
    let mut facts: Vec<Value> = vec![json!(["urn:ghex:root", "urn:ghex:kind", "registry"])];
    for (_, b) in &bands {
        facts.push(json!([b, "urn:ghex:eq", b]));
    }
    for (c, b) in &bands {
        facts.push(json!([c, "urn:ghex:band", b]));
    }

    // Positive: zero collisions -> urn:ghex:disjoint == clean
    let ok = call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": facts}));
    assert_eq!(ok["ok"], true, "{ok}");
    let ok_s = ok["facts"].to_string();
    assert!(
        ok_s.contains("urn:ghex:disjoint"),
        "expected clean disjoint verdict: {ok}"
    );
    assert!(
        !ok_s.contains("urn:ghex:collision"),
        "unexpected collision: {ok}"
    );

    // Red Witness: inject 0xE591 claimed by a second band -> MUST derive 0xE812 collision and suppress clean
    let mut poisoned = facts.clone();
    poisoned.push(json!(["0xE591", "urn:ghex:band", "sjira_core_hold"]));
    let bad = call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": poisoned}));
    assert_eq!(bad["ok"], true, "{bad}");
    let bad_s = bad["facts"].to_string();
    assert!(
        bad_s.contains("0xE812"),
        "collision mutant must derive 0xE812: {bad}"
    );
    assert!(
        !bad_s.contains("urn:ghex:disjoint"),
        "disjoint verdict must be withheld on collision: {bad}"
    );
}

#[test]
fn shacl_dual_engine_bulkheads_green_and_all_8_red_witnesses() {
    // Verify authored artifacts contain expected statutory markers and zero DCAT
    assert!(!BULKHEAD_SHAPES.contains("http://www.w3.org/ns/dcat"));
    assert!(DL_PROGRAM.contains("admitted_c3_dossier"));
    assert!(SQL_ROLLUP.contains("top_bracket_2_37_flag"));
    assert!(QLEVER_EPOCH.contains("OPERATING_PUBLIC_CHARITY_501C3_NON_DAF"));

    // Green: Engine 1 valid commercial + Engine 2 valid $2M ZOE Church cash + Engine 2 valid $50K noncash with Form 8283
    let green = format!(
        r#"
<urn:oid:1.3.6.1.4.1.0.20.6.5001> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.100> ;
    prov:used <{EPOCH_NI}> ;
    dcterms:type "NON_SECURITY_COMMERCIAL_VALUE_SHARE" ;
    dcterms:description "OPERATING_MARGIN_RECOVERY" .

<urn:oid:1.3.6.1.4.1.0.20.6.5002> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .

<urn:oid:1.3.6.1.4.1.0.20.6.5003> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    dcterms:type "NONCASH_APPRECIATED_PROPERTY" ;
    qudt:numericValue 5000000 ;
    qudt:value 5000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "INTANGIBLE_RELIGIOUS_BENEFITS_ONLY" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.804> <{APPRAISAL_NI}> .
"#
    );
    let r_green = eval_shacl(&green);
    assert_eq!(r_green["ok"], true, "{r_green}");
    assert_eq!(
        r_green["conforms"], true,
        "green dual-engine payloads must conform: {r_green}"
    );

    let red_cases: [(&str, &str, String); 8] = [
        (
            "RW-DE-01",
            "0xE541",
            format!(
                r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6001> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.100> ;
    prov:used <{EPOCH_NI}> ;
    dcterms:type "PRIVATE_PLACEMENT" ;
    dcterms:description "CONTINGENT_FEE" .
"#
            ),
        ),
        (
            "RW-DE-02",
            "0xE541",
            format!(
                r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6002> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 1 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
            ),
        ),
        (
            "RW-DE-03",
            "0xE591",
            format!(
                r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6003> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 199999500 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
            ),
        ),
        (
            "RW-DE-04",
            "0xE549",
            format!(
                r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6004> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "POOLED_DAF_ACCOUNT" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
            ),
        ),
        (
            "RW-DE-05",
            "0xE547",
            format!(
                r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6005> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.100>, <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
            ),
        ),
        (
            "RW-DE-06",
            "0xE812",
            format!(
                r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6006> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1807747201 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
            ),
        ),
        (
            "RW-DE-07",
            "0xE812",
            format!(
                r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6007> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    dcterms:type "NONCASH_APPRECIATED_PROPERTY" ;
    qudt:numericValue 5000000 ;
    qudt:value 5000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
            ),
        ),
        (
            "RW-DE-08",
            "0xE549",
            format!(
                r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6008> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    prov:generated <urn:oid:1.3.6.1.4.1.0.20.vault.raw_agi_node> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
            ),
        ),
    ];

    for (id, expected_hex, ttl) in red_cases {
        let r = eval_shacl(&ttl);
        assert_eq!(r["ok"], true, "{id} engine error: {r}");
        assert_eq!(r["conforms"], false, "{id} MUST fail SHACL: {r}");
        let s = r["results"].to_string();
        assert!(
            s.contains(expected_hex),
            "{id} expected {expected_hex} in results, got: {s}"
        );
    }
}

#[test]
fn n3_pl119_21_four_statutory_paths_and_pccfv2_seal() {
    let instances = format!(
        r#"
<urn:oid:1.3.6.1.4.1.0.20.7.4.zoe_church_la>
    dcterms:type "OPERATING_PUBLIC_CHARITY_501C3_NON_DAF" .

# GW-C3-01: Individual Itemizer $20M AGI, $2M cash -> floor 10,000,000c, admissible 190,000,000c
<urn:oid:1.3.6.1.4.1.0.20.6.7001> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    dcterms:audience "INDIVIDUAL_ITEMIZER" ;
    dcterms:type "CASH_DIRECT_501C3" ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    qudt:standardUncertainty 2000000000 ;
    prov:generated <urn:oid:1.3.6.1.4.1.0.20.6.7001.cwa> .
<urn:oid:1.3.6.1.4.1.0.20.6.7001.cwa>
    dcterms:issued 1797379200 ;
    dcterms:valid 1807747200 ;
    dcterms:hasPart <urn:oid:1.3.6.1.4.1.0.20.6.7001.gos> .
<urn:oid:1.3.6.1.4.1.0.20.6.7001.gos>
    dcterms:type "NO_GOODS_OR_SERVICES" .

# GW-C3-02: C-Corp $50M taxable income, $3M cash -> floor 50,000,000c, admissible 250,000,000c
<urn:oid:1.3.6.1.4.1.0.20.6.7002> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    dcterms:audience "C_CORPORATION" ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    qudt:numericValue 300000000 ;
    qudt:value 300000000 ;
    odrl:payAmount 0 ;
    qudt:standardUncertainty 5000000000 .

# GW-C3-03: Age 70.5+ IRA QCD $111K -> floor 0, exclusion 11,100,000c
<urn:oid:1.3.6.1.4.1.0.20.6.7003> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    dcterms:audience "INDIVIDUAL_IRA_70_5_PLUS" ;
    dcterms:type "QCD_DIRECT_IRA_501C3" ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    qudt:numericValue 11100000 ;
    qudt:value 11100000 ;
    odrl:payAmount 0 ;
    prov:wasAssociatedWith <urn:oid:1.3.6.1.4.1.0.20.7.4.zoe_church_la> .

# GW-C3-04: Noncash $50K with Form 8283 qualified appraisal
<urn:oid:1.3.6.1.4.1.0.20.6.7004> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    dcterms:type "NONCASH_APPRECIATED_PROPERTY" ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    qudt:numericValue 5000000 ;
    qudt:value 5000000 ;
    odrl:payAmount 0 ;
    prov:used <urn:oid:1.3.6.1.4.1.0.20.6.7004.app> .
<urn:oid:1.3.6.1.4.1.0.20.6.7004.app>
    dcterms:type "FORM_8283_QUALIFIED_APPRAISAL" ;
    dcterms:identifier "{APPRAISAL_NI}" .

# GW-C3-04b: IRC 170(p) Non-Itemizer $2,000 MFJ cash direct to operating non-DAF 501(c)(3)
<urn:oid:1.3.6.1.4.1.0.20.6.7005> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    dcterms:audience "INDIVIDUAL_NON_ITEMIZER" ;
    dcterms:type "CASH_DIRECT_501C3" ;
    dcterms:coverage "MFJ" ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    qudt:numericValue 200000 ;
    qudt:value 200000 ;
    odrl:payAmount 0 ;
    prov:wasAssociatedWith <urn:oid:1.3.6.1.4.1.0.20.7.4.zoe_church_la> .
"#
    );
    let r = call_json(&json!({"op": "n3", "text": format!("{N3_RULES}\n{instances}")}));
    assert_eq!(r["ok"], true, "n3 failed: {r}");
    let derived = r["derived"].as_str().unwrap_or("");
    assert!(
        derived.contains("10000000"),
        "GW-C3-01 floor 10,000,000c missing: {derived}"
    );
    assert!(
        derived.contains("190000000"),
        "GW-C3-01 admissible 190,000,000c missing: {derived}"
    );
    assert!(
        derived.contains("50000000"),
        "GW-C3-02 floor 50,000,000c missing: {derived}"
    );
    assert!(
        derived.contains("250000000"),
        "GW-C3-02 admissible 250,000,000c missing: {derived}"
    );
    assert!(
        derived.contains("11100000"),
        "GW-C3-03 QCD 11,100,000c missing: {derived}"
    );
    assert!(
        derived.contains("urn:oid:1.3.6.1.4.1.0.20.6.408"),
        "GW-C3-03 408(d)(8) missing: {derived}"
    );
    assert!(
        derived.contains("urn:oid:1.3.6.1.4.1.0.20.6.11"),
        "GW-C3-04 170(f)(11) missing: {derived}"
    );
    assert!(
        derived.contains("200000"),
        "GW-C3-04b 170(p) 200,000c missing: {derived}"
    );
    assert!(
        derived.contains("urn:oid:1.3.6.1.4.1.0.20.6.170"),
        "GW-C3-04b 170(p) OID missing: {derived}"
    );

    // Seal & verify reconciled 768-byte PccfV2 envelope for GW-C3-02
    let mut frame = Pccf::default();
    frame.raw[OFF_ENGINE_PROFILE] = ENGINE_2_CHARITABLE_DIRECT;
    frame.raw[OFF_RECEIPT_PROFILE] = RECEIPT_PROFILE_SHA512_PHASE0;
    let flags =
        FLAG_PL119_21_APPLIED | FLAG_CWA_170F8_VALID | FLAG_NON_DAF_VERIFIED | FLAG_ZERO_CUSTODY;
    frame.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2].copy_from_slice(&flags.to_le_bytes());
    frame.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16]
        .copy_from_slice(&300_000_000u128.to_le_bytes());
    frame.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
        .copy_from_slice(&300_000_000u128.to_le_bytes());
    frame.raw[OFF_PLATFORM_FEE_CENTS..OFF_PLATFORM_FEE_CENTS + 8]
        .copy_from_slice(&0u64.to_le_bytes());
    frame.raw[OFF_FLOOR_HAIRCUT_CENTS..OFF_FLOOR_HAIRCUT_CENTS + 8]
        .copy_from_slice(&50_000_000u64.to_le_bytes());
    frame.raw[OFF_ADMISSIBLE_DEDUCTION_CENTS..OFF_ADMISSIBLE_DEDUCTION_CENTS + 8]
        .copy_from_slice(&250_000_000u64.to_le_bytes());
    frame.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
        .copy_from_slice(&1_797_379_200i64.to_le_bytes());
    frame.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
        .copy_from_slice(&1_807_747_200i64.to_le_bytes());
    seal_pccf_v2(&mut frame);
    let verified = verify_pccf_v2(&frame.raw).expect("valid GW-C3-02 PccfV2 frame must verify");
    assert_eq!(verified, frame);
    assert_eq!(
        u64::from_le_bytes(
            verified.raw[OFF_ADMISSIBLE_DEDUCTION_CENTS..OFF_ADMISSIBLE_DEDUCTION_CENTS + 8]
                .try_into()
                .expect("8-byte slice")
        ),
        250_000_000
    );
}
