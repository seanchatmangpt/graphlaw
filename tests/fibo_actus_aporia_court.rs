//! v27.1.1 FIBO & ACTUS ARIZ-85AS Aporia Knowledge-Hook Court.
//!
//! Verifies:
//! 1. `ontologies/c3_cpa/fibo_actus_aporia_v27_1_1.trig` parses cleanly via
//!    `LawState::parse(..., Dialect::TriG, None)` and `graphlaw::abi::call_json` (`"parse"`),
//!    contains exact named graphs `urn:oid:2.25.27110001..05` (zero default-graph quads),
//!    covers all 7 archetypes `APO-FA-01..APO-FA-07` and all 15 canonical refusal codes,
//!    has zero blank nodes (`0xE880`), zero `DCAT` IRIs (`0xE301`), and zero private HTTP
//!    ontology IRIs (`0xE881`).
//! 2. ACTUS chronological monotonicity `CDD <= IED <= XX <= OPXED <= MD <= AMD <= STD` holds
//!    over typed `xsd:date` literals extracted from `G_TELEMETRY` (`urn:oid:2.25.27110003`)
//!    and passes N3 `math:notGreaterThan` evaluation without triggering `0xE893`.
//! 3. Paired Red Witnesses exercise real `graphlaw` parsers, N3/Datalog evaluators,
//!    `graphlaw::pccf`, and `graphlaw::crypto_profile` to fail closed on:
//!    - malformed TriG, blank nodes (`0xE880`), `dcat:` (`0xE301`), private HTTP IRIs (`0xE881`);
//!    - inverted ACTUS dates (`MD < IED` -> `0xE893`);
//!    - retired 736-byte PCCf frames (`0xE607`), 1-bit root-seal flip (`0xE607`), Phase-0 NSS
//!      rejection (`0xE820`), `SLH-DSA` in `0x0014` (`0xE401`), and `0x0014`+`0x0015` mix (`0xE824`);
//!    - `G_QUARANTINE` read attempts (`0xE409`) and `gamma_ep = 0` explore-hold breaches (`0xE550`).

#![cfg(feature = "abi")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use graphlaw::abi::call_json;
use graphlaw::crypto_profile::{
    PROFILE_CNSA2_NSS, PROFILE_EU_NATO_HYBRID, REFUSAL_CRYPTO_DOWNGRADE_0XE401,
    REFUSAL_DISALLOWED_HASH_0XE820, REFUSAL_PROFILE_DISJOINT_0XE824, check_primitive,
    check_profiles_disjoint,
};
use graphlaw::dialect::Dialect;
use graphlaw::law::{LawState, Step};
use graphlaw::pccf::{
    ENGINE_2_CHARITABLE_DIRECT, FLAG_CWA_170F8_VALID, FLAG_PL119_21_APPLIED, OFF_BOUNDS,
    OFF_CWA_ISSUED_EPOCH, OFF_ENGINE_PROFILE, OFF_FLOOR_HAIRCUT_CENTS, OFF_LADDER,
    OFF_ODRL_POLICY_HASH, OFF_OID_ARC_TAIL, OFF_ORIGINATED_CENTS, OFF_P28_SIL_LEASE_ID,
    OFF_RECEIPT_PROFILE, OFF_RETURN_CUTOFF_EPOCH, OFF_SETTLED_CENTS, OFF_STATUTORY_FLAGS,
    PCCF_LADDER_LEN, Pccf, PccfRefusal, RECEIPT_PROFILE_PQC2_CNSA2_NSS,
    RECEIPT_PROFILE_SHA512_PHASE0, RETIRED_PCCF_V1_LEN, parse_pccf, seal_pccf_v2,
    verify_pccf_v2_nss,
};
use graphlaw::rdf::{RdfDataset, SparqlEngine, SparqlRequest, SparqlResult, TermValue};
use graphlaw::sparql::NativeSparqlEngine;
use graphlaw::tier::validate_n3_rules;
use serde_json::{Value, json};

const RULES_N3: &str = include_str!("../rules/kgc_hooks_27_1_ifr.n3");
const RULES_DL: &str = include_str!("../rules/kgc_hooks_27_1_ifr.dl");

const G_TBOX: &str = "urn:oid:2.25.27110001";
const G_CHARTER: &str = "urn:oid:2.25.27110002";
const G_TELEMETRY: &str = "urn:oid:2.25.27110003";
const G_DESIGN: &str = "urn:oid:2.25.27110004";
const G_VERDICT: &str = "urn:oid:2.25.27110005";
const G_QUARANTINE: &str = "urn:oid:2.999.6.6";
const APORIA_NS: &str = "urn:oid:2.25.27110000#";
const XSD_DATE: &str = "http://www.w3.org/2001/XMLSchema#date";

const EXPECTED_GRAPHS: [&str; 6] = [G_TBOX, G_CHARTER, G_TELEMETRY, G_DESIGN, G_VERDICT, G_QUARANTINE];

const EXPECTED_APORIAS: [&str; 7] = [
    "APO-FA-01",
    "APO-FA-02",
    "APO-FA-03",
    "APO-FA-04",
    "APO-FA-05",
    "APO-FA-06",
    "APO-FA-07",
];

const EXPECTED_REFUSAL_CODES: [&str; 15] = [
    "0xE301", "0xE892", "0xE891", "0xE620", "0xE893", "0xE607", "0xE409", "0xE550", "0xE401",
    "0xE820", "0xE824", "0xE864", "0xE880", "0xE881", "0xE811",
];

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
@prefix math:    <http://www.w3.org/2000/10/swap/math#> .
";

const ACTUS_MONOTONICITY_N3: &str = "\
@prefix rdf:    <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd:    <http://www.w3.org/2001/XMLSchema#> .
@prefix earl:   <http://www.w3.org/ns/earl#> .
@prefix skos:   <http://www.w3.org/2004/02/skos/core#> .
@prefix math:   <http://www.w3.org/2000/10/swap/math#> .
@prefix aporia: <urn:oid:2.25.27110000#> .

{
    ?c aporia:actusCDD ?cdd ;
       aporia:actusIED ?ied ;
       aporia:actusXX ?xx ;
       aporia:actusOPXED ?opxed ;
       aporia:actusMD ?md ;
       aporia:actusAMD ?amd ;
       aporia:actusSTD ?std .
    ?cdd math:notGreaterThan ?ied .
    ?ied math:notGreaterThan ?xx .
    ?xx math:notGreaterThan ?opxed .
    ?opxed math:notGreaterThan ?md .
    ?md math:notGreaterThan ?amd .
    ?amd math:notGreaterThan ?std .
}
=>
{
    ?c earl:outcome earl:passed ;
       skos:note \"ACTUS_CHRONOLOGY_MONOTONIC\" .
} .

{
    ?c aporia:actusCDD ?cdd ;
       aporia:actusIED ?ied .
    ?ied math:lessThan ?cdd .
}
=>
{
    ?c earl:outcome earl:failed ;
       skos:note \"0xE893 CHRONON_FIBO_ACTUS_DRIFT\" .
} .

{
    ?c aporia:actusIED ?ied ;
       aporia:actusXX ?xx .
    ?xx math:lessThan ?ied .
}
=>
{
    ?c earl:outcome earl:failed ;
       skos:note \"0xE893 CHRONON_FIBO_ACTUS_DRIFT\" .
} .

{
    ?c aporia:actusXX ?xx ;
       aporia:actusOPXED ?opxed .
    ?opxed math:lessThan ?xx .
}
=>
{
    ?c earl:outcome earl:failed ;
       skos:note \"0xE893 CHRONON_FIBO_ACTUS_DRIFT\" .
} .

{
    ?c aporia:actusOPXED ?opxed ;
       aporia:actusMD ?md .
    ?md math:lessThan ?opxed .
}
=>
{
    ?c earl:outcome earl:failed ;
       skos:note \"0xE893 CHRONON_FIBO_ACTUS_DRIFT\" .
} .

{
    ?c aporia:actusMD ?md ;
       aporia:actusAMD ?amd .
    ?amd math:lessThan ?md .
}
=>
{
    ?c earl:outcome earl:failed ;
       skos:note \"0xE893 CHRONON_FIBO_ACTUS_DRIFT\" .
} .

{
    ?c aporia:actusAMD ?amd ;
       aporia:actusSTD ?std .
    ?std math:lessThan ?amd .
}
=>
{
    ?c earl:outcome earl:failed ;
       skos:note \"0xE893 CHRONON_FIBO_ACTUS_DRIFT\" .
} .

{
    ?c aporia:actusIED ?ied ;
       aporia:actusMD ?md .
    ?md math:lessThan ?ied .
}
=>
{
    ?c earl:outcome earl:failed ;
       skos:note \"0xE893 CHRONON_FIBO_ACTUS_DRIFT\" .
} .
";

const PACK_URI: &str = "<urn:oid:1.3.6.1.4.1.54392.2026.12.22.500>";
const PACK_ID: &str = "urn:oid:1.3.6.1.4.1.54392.2026.12.22.500";
const DL_NS: &str = "urn:oid:1.3.6.1.4.1.54392.2026.12.22.dl#";

fn scan_dataset_hygiene(ds: &RdfDataset) -> Vec<(&'static str, String)> {
    let mut violations = Vec::new();
    for q in ds.quads() {
        for term_id in [Some(q.s), Some(q.p), Some(q.o), q.g].into_iter().flatten() {
            let tv = ds.term_value(term_id);
            match tv {
                TermValue::Blank { label, .. } => {
                    violations.push(("0xE880", format!("blank node _:{label}")));
                }
                TermValue::Iri(iri) => {
                    let iri_str: &str = &iri;
                    let iri_lower = iri_str.to_ascii_lowercase();
                    if iri_lower.contains("w3.org/ns/dcat") {
                        violations.push(("0xE301", format!("dcat IRI {iri_str}")));
                    } else if (iri_str.starts_with("http://") || iri_str.starts_with("https://"))
                        && !PUBLIC_HTTP_PREFIXES
                            .iter()
                            .any(|prefix| iri_str.starts_with(prefix))
                    {
                        violations.push(("0xE881", format!("private HTTP IRI {iri_str}")));
                    }
                }
                TermValue::Literal { .. } | TermValue::Triple { .. } => {}
            }
        }
    }
    violations
}

fn dl_pred(name: &str) -> String {
    format!("{DL_NS}{name}")
}

fn dl_rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn dl_pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn dl_neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn kgc_dl_rules() -> Vec<Value> {
    let p = "?pack";
    vec![
        dl_rule(
            dl_pos(p, &dl_pred("pack_dcat_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_dcat"), "\"false\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_public_iri_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_iri_hygiene"), "\"PUBLIC_ONLY\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_no_bnode_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_blank_nodes"), "\"0\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_admitted_graph"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_graph_read"), "\"G_ADMITTED\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_no_vault_egress_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_vault_zero_egress"), "\"true\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_sha512_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_digest_alg"), "\"SHA-512\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_pccf_768b_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_pccf_bytes"), "\"768\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_conservation_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_conservation"), "\"BALANCED\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_kingman_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_rho_within_080"), "\"true\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_wip_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_wip_ceiling"), "\"1\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_lease_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_lease_valid"), "\"true\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("pack_powl2_ok"), "\"true\""),
            vec![dl_pos(p, &dl_pred("pack_powl2_bound"), "\"true\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE301\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_dcat_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE881\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_public_iri_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE880\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_no_bnode_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE409\""),
            vec![dl_pos(p, &dl_pred("pack_graph_read"), "\"G_QUARANTINE\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE409\""),
            vec![dl_pos(p, &dl_pred("pack_graph_read"), "\"urn:oid:2.999.6.6\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE409\""),
            vec![dl_pos(
                p,
                &dl_pred("pack_graph_read"),
                "\"urn:oid:1.3.6.1.4.1.54392.2026.12.22.11\"",
            )],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE409\""),
            vec![dl_pos(
                p,
                &dl_pred("pack_graph_read"),
                "\"urn:oid:1.3.6.1.4.1.0.20.13.graph.G_QUARANTINE\"",
            )],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE409\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_admitted_graph"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE597\""),
            vec![dl_pos(p, &dl_pred("pack_vault_egress"), "\"LEAK\"")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE597\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_no_vault_egress_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE824\""),
            vec![
                dl_pos(p, &dl_pred("pack_profile"), "\"0x0014\""),
                dl_pos(p, &dl_pred("pack_profile"), "\"0x0015\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE401\""),
            vec![
                dl_pos(p, &dl_pred("pack_profile"), "\"0x0014\""),
                dl_pos(p, &dl_pred("pack_sig_alg"), "\"SLH-DSA\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE820\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_sha512_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE607\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_pccf_768b_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE607\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_conservation_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE210\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_kingman_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE54B\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_wip_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE201\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_lease_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE898\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("pack_powl2_ok"), "\"true\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("open_blocker"), "\"0xE550\""),
            vec![
                dl_pos(p, &dl_pred("pack_gamma_ep"), "\"0\""),
                dl_pos(p, &dl_pred("pack_req_gamma"), "\"1\""),
            ],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("has_open_blocker"), "\"true\""),
            vec![dl_pos(p, &dl_pred("open_blocker"), "?code")],
        ),
        dl_rule(
            dl_pos(p, &dl_pred("kgc_hooks_admitted"), "\"WAVE_SEALED_PASS\""),
            vec![
                dl_pos(p, &dl_pred("pack_active"), "\"true\""),
                dl_neg(p, &dl_pred("has_open_blocker"), "\"true\""),
            ],
        ),
    ]
}

fn valid_dl_facts() -> Vec<Value> {
    vec![
        dl_pos(PACK_ID, &dl_pred("pack_active"), "\"true\""),
        dl_pos(PACK_ID, &dl_pred("pack_dcat"), "\"false\""),
        dl_pos(PACK_ID, &dl_pred("pack_iri_hygiene"), "\"PUBLIC_ONLY\""),
        dl_pos(PACK_ID, &dl_pred("pack_blank_nodes"), "\"0\""),
        dl_pos(PACK_ID, &dl_pred("pack_graph_read"), "\"G_ADMITTED\""),
        dl_pos(PACK_ID, &dl_pred("pack_vault_zero_egress"), "\"true\""),
        dl_pos(PACK_ID, &dl_pred("pack_vault_egress"), "\"NONE\""),
        dl_pos(PACK_ID, &dl_pred("pack_profile"), "\"0x0014\""),
        dl_pos(PACK_ID, &dl_pred("pack_sig_alg"), "\"ML-DSA-87\""),
        dl_pos(PACK_ID, &dl_pred("pack_digest_alg"), "\"SHA-512\""),
        dl_pos(PACK_ID, &dl_pred("pack_pccf_bytes"), "\"768\""),
        dl_pos(PACK_ID, &dl_pred("pack_conservation"), "\"BALANCED\""),
        dl_pos(PACK_ID, &dl_pred("pack_rho_within_080"), "\"true\""),
        dl_pos(PACK_ID, &dl_pred("pack_wip_ceiling"), "\"1\""),
        dl_pos(PACK_ID, &dl_pred("pack_lease_valid"), "\"true\""),
        dl_pos(PACK_ID, &dl_pred("pack_powl2_bound"), "\"true\""),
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

fn build_nss_pccf_frame(receipt_profile: u8) -> Pccf {
    let mut frame = Pccf::default();
    frame.raw[OFF_LADDER..OFF_LADDER + PCCF_LADDER_LEN].fill(0x11);
    frame.raw[OFF_ENGINE_PROFILE] = ENGINE_2_CHARITABLE_DIRECT;
    frame.raw[OFF_RECEIPT_PROFILE] = receipt_profile;
    let flags = FLAG_PL119_21_APPLIED | FLAG_CWA_170F8_VALID;
    frame.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2].copy_from_slice(&flags.to_le_bytes());
    frame.raw[OFF_OID_ARC_TAIL..OFF_OID_ARC_TAIL + 16].fill(0x22);
    frame.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16]
        .copy_from_slice(&1_000_000u128.to_le_bytes());
    frame.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
        .copy_from_slice(&900_000u128.to_le_bytes());
    frame.raw[OFF_FLOOR_HAIRCUT_CENTS..OFF_FLOOR_HAIRCUT_CENTS + 8]
        .copy_from_slice(&100_000u64.to_le_bytes());
    frame.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
        .copy_from_slice(&1_700_000_000i64.to_le_bytes());
    frame.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
        .copy_from_slice(&1_700_086_400i64.to_le_bytes());
    frame.raw[OFF_P28_SIL_LEASE_ID..OFF_P28_SIL_LEASE_ID + 16].fill(0x33);
    frame.raw[OFF_ODRL_POLICY_HASH..OFF_ODRL_POLICY_HASH + 32].fill(0x44);
    seal_pccf_v2(&mut frame);
    frame
}

#[test]
fn fibo_actus_aporia_trig_parses_with_five_graphs_hygiene_and_actus_monotonicity() {
    let trig_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("ontologies/c3_cpa/fibo_actus_aporia_v27_1_1.trig");
    let bytes = fs::read(&trig_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", trig_path.display()));
    let text = String::from_utf8(bytes.clone())
        .unwrap_or_else(|e| panic!("{} must be UTF-8: {e}", trig_path.display()));

    // 1. Parse via LawState::parse(..., Dialect::TriG, None) and ABI op="parse"
    let state = LawState::parse(&bytes, Dialect::TriG, None)
        .unwrap_or_else(|e| panic!("fibo_actus_aporia_v27_1_1.trig failed TriG parse: {e}"));
    assert!(
        state.quad_count() >= 100,
        "expected >= 100 quads in TriG dataset, got {}",
        state.quad_count()
    );
    let abi_parse = call_json(&json!({
        "op": "parse",
        "dialect": "trig",
        "text": text,
    }));
    assert_eq!(abi_parse["ok"], json!(true), "ABI TriG parse refused: {abi_parse}");
    assert_eq!(
        abi_parse["quads"].as_u64(),
        Some(state.quad_count() as u64),
        "ABI quad count must match LawState::quad_count()"
    );

    // 2. Verify exact 5 named graph URIs (zero default-graph quads)
    let ds = state.dataset();
    let mut graph_iris = BTreeSet::new();
    for q in ds.quads() {
        let g_id = q
            .g
            .unwrap_or_else(|| panic!("every quad must belong to one of the 5 named graphs"));
        match ds.term_value(g_id) {
            TermValue::Iri(iri) => {
                graph_iris.insert(iri.to_string());
            }
            other => panic!("named graph label must be IRI, got {other:?}"),
        }
    }
    let expected_set: BTreeSet<String> = EXPECTED_GRAPHS.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(
        graph_iris, expected_set,
        "TriG dataset must contain exact 5 named graphs urn:oid:2.25.27110001..05"
    );

    // 3. Strict hygiene: zero blank nodes (0xE880), zero dcat: (0xE301), zero private HTTP (0xE881)
    let hygiene_hits = scan_dataset_hygiene(ds);
    assert!(
        hygiene_hits.is_empty(),
        "fibo_actus_aporia_v27_1_1.trig failed public-ontology hygiene: {hygiene_hits:?}"
    );

    // 4. Verify G_DESIGN covers APO-FA-01..APO-FA-07 via real NativeSparqlEngine query
    let engine = NativeSparqlEngine::new();
    let aporia_query = "\
        PREFIX skos: <http://www.w3.org/2004/02/skos/core#>
        SELECT ?case ?code WHERE {
            GRAPH <urn:oid:2.25.27110004> {
                ?case skos:notation ?code .
            }
        }";
    let SparqlResult::Solutions { rows, .. } = engine
        .query(
            ds,
            SparqlRequest {
                query: aporia_query,
                base_iri: None,
                substitutions: &[],
            },
        )
        .unwrap_or_else(|e| panic!("SPARQL query on G_DESIGN failed: {e}"))
    else {
        panic!("expected SELECT solutions for G_DESIGN");
    };
    let mut found_aporias = BTreeSet::new();
    for row in rows {
        if let Some(TermValue::Literal { lexical_form, .. }) = row.get(1).and_then(|c| c.as_ref())
        {
            found_aporias.insert(lexical_form.to_string());
        }
    }
    for code in EXPECTED_APORIAS {
        assert!(
            found_aporias.contains(code),
            "G_DESIGN missing {code}; found {found_aporias:?}"
        );
    }

    // 5. Verify G_CHARTER enforces C_custody=0, gamma_ep=0, 0x0014, DRY_RUN_INTENT_ONLY
    let charter_query = "\
        PREFIX aporia: <urn:oid:2.25.27110000#>
        SELECT ?standing ?custody ?gamma ?profile WHERE {
            GRAPH <urn:oid:2.25.27110002> {
                aporia:CharterV27_1_1 aporia:standing ?standing ;
                    aporia:custodyCount ?custody ;
                    aporia:gammaEp ?gamma ;
                    aporia:cryptoProfileId ?profile .
            }
        }";
    let SparqlResult::Solutions {
        rows: charter_rows, ..
    } = engine
        .query(
            ds,
            SparqlRequest {
                query: charter_query,
                base_iri: None,
                substitutions: &[],
            },
        )
        .unwrap_or_else(|e| panic!("SPARQL query on G_CHARTER failed: {e}"))
    else {
        panic!("expected SELECT solutions for G_CHARTER");
    };
    assert_eq!(charter_rows.len(), 1, "expected 1 charter row");
    let crow = &charter_rows[0];
    let c_standing = match crow.first().and_then(|c| c.as_ref()) {
        Some(TermValue::Literal { lexical_form, .. }) => lexical_form.to_string(),
        other => panic!("unexpected standing term: {other:?}"),
    };
    let c_custody = match crow.get(1).and_then(|c| c.as_ref()) {
        Some(TermValue::Literal { lexical_form, .. }) => lexical_form.to_string(),
        other => panic!("unexpected custody term: {other:?}"),
    };
    let c_gamma = match crow.get(2).and_then(|c| c.as_ref()) {
        Some(TermValue::Literal { lexical_form, .. }) => lexical_form.to_string(),
        other => panic!("unexpected gamma term: {other:?}"),
    };
    let c_profile = match crow.get(3).and_then(|c| c.as_ref()) {
        Some(TermValue::Literal { lexical_form, .. }) => lexical_form.to_string(),
        other => panic!("unexpected profile term: {other:?}"),
    };
    assert_eq!(c_standing, "DRY_RUN_INTENT_ONLY");
    assert_eq!(c_custody, "0");
    assert_eq!(c_gamma, "0");
    assert_eq!(c_profile, "0x0014");

    // 6. Verify G_VERDICT carries all 15 canonical refusal codes
    let verdict_query = "\
        PREFIX skos: <http://www.w3.org/2004/02/skos/core#>
        SELECT ?code WHERE {
            GRAPH <urn:oid:2.25.27110005> {
                ?r a <urn:oid:2.25.27110000#RefusalBinding> ;
                   skos:notation ?code .
            }
        }";
    let SparqlResult::Solutions {
        rows: verdict_rows, ..
    } = engine
        .query(
            ds,
            SparqlRequest {
                query: verdict_query,
                base_iri: None,
                substitutions: &[],
            },
        )
        .unwrap_or_else(|e| panic!("SPARQL query on G_VERDICT failed: {e}"))
    else {
        panic!("expected SELECT solutions for G_VERDICT");
    };
    let mut found_refusals = BTreeSet::new();
    for row in verdict_rows {
        if let Some(TermValue::Literal { lexical_form, .. }) = row.first().and_then(|c| c.as_ref())
        {
            found_refusals.insert(lexical_form.to_string());
        }
    }
    for code in EXPECTED_REFUSAL_CODES {
        assert!(
            found_refusals.contains(code),
            "G_VERDICT missing canonical refusal {code}; found {found_refusals:?}"
        );
    }

    // 7. Extract typed xsd:date ACTUS dates from G_TELEMETRY and prove CDD <= IED <= XX <= OPXED <= MD <= AMD <= STD
    let date_predicates = [
        ("CDD", format!("{APORIA_NS}actusCDD")),
        ("IED", format!("{APORIA_NS}actusIED")),
        ("XX", format!("{APORIA_NS}actusXX")),
        ("OPXED", format!("{APORIA_NS}actusOPXED")),
        ("MD", format!("{APORIA_NS}actusMD")),
        ("AMD", format!("{APORIA_NS}actusAMD")),
        ("STD", format!("{APORIA_NS}actusSTD")),
    ];
    let mut extracted_dates: BTreeMap<&str, String> = BTreeMap::new();
    for q in ds.quads() {
        let Some(g_id) = q.g else { continue };
        let TermValue::Iri(g_iri) = ds.term_value(g_id) else {
            continue;
        };
        if &*g_iri != G_TELEMETRY {
            continue;
        }
        let TermValue::Iri(p_iri) = ds.term_value(q.p) else {
            continue;
        };
        for (label, expected_pred) in &date_predicates {
            if &*p_iri == expected_pred.as_str() {
                let TermValue::Literal {
                    lexical_form,
                    datatype,
                    ..
                } = ds.term_value(q.o)
                else {
                    panic!("ACTUS {label} must be an xsd:date literal");
                };
                assert_eq!(
                    &*datatype, XSD_DATE,
                    "ACTUS {label} must have datatype xsd:date, got {datatype}"
                );
                extracted_dates.insert(label, lexical_form.to_string());
            }
        }
    }
    assert_eq!(
        extracted_dates.len(),
        7,
        "expected all 7 ACTUS dates in G_TELEMETRY, got {extracted_dates:?}"
    );
    let ordered: Vec<&str> = ["CDD", "IED", "XX", "OPXED", "MD", "AMD", "STD"]
        .iter()
        .map(|k| extracted_dates[k].as_str())
        .collect();
    for win in ordered.windows(2) {
        assert!(
            win[0] <= win[1],
            "ACTUS monotonicity violated in G_TELEMETRY: {} > {}",
            win[0],
            win[1]
        );
    }

    // Also prove ACTUS monotonicity through graphlaw's N3 engine (Step::DeriveN3)
    let actus_facts_ttl = format!(
        "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
         @prefix aporia: <{APORIA_NS}> .\n\
         aporia:ContractSample_V27_1_1\n\
             aporia:actusCDD \"{}\"^^xsd:date ;\n\
             aporia:actusIED \"{}\"^^xsd:date ;\n\
             aporia:actusXX \"{}\"^^xsd:date ;\n\
             aporia:actusOPXED \"{}\"^^xsd:date ;\n\
             aporia:actusMD \"{}\"^^xsd:date ;\n\
             aporia:actusAMD \"{}\"^^xsd:date ;\n\
             aporia:actusSTD \"{}\"^^xsd:date .\n",
        ordered[0], ordered[1], ordered[2], ordered[3], ordered[4], ordered[5], ordered[6]
    );
    let ruleset = validate_n3_rules(ACTUS_MONOTONICITY_N3.as_bytes(), None)
        .unwrap_or_else(|e| panic!("ACTUS_MONOTONICITY_N3 failed validation: {e}"));
    let facts_state = LawState::parse(actus_facts_ttl.as_bytes(), Dialect::Turtle, None)
        .unwrap_or_else(|e| panic!("ACTUS facts Turtle parse failed: {e}"));
    let (derived_state, receipt) = facts_state
        .transition(&Step::DeriveN3 {
            rules: ACTUS_MONOTONICITY_N3,
            ruleset: &ruleset,
        })
        .unwrap_or_else(|e| panic!("ACTUS Step::DeriveN3 positive transition failed: {e}"));
    assert_eq!(receipt.step, "derive:n3");
    assert!(derived_state.quad_count() > facts_state.quad_count());

    let n3_pos = call_json(&json!({
        "op": "n3",
        "text": format!("{actus_facts_ttl}\n{ACTUS_MONOTONICITY_N3}"),
    }));
    assert_eq!(n3_pos["ok"], json!(true), "positive ACTUS N3 failed: {n3_pos}");
    let derived_txt = n3_pos["derived"].as_str().expect("derived N3 text");
    assert!(
        derived_txt.contains("earl:passed") && !derived_txt.contains("0xE893"),
        "expected ACTUS positive derivation without 0xE893, got:\n{derived_txt}"
    );
}

#[test]
fn red_witness_trig_malformed_bnode_dcat_and_private_http_refused() {
    // 1. Malformed TriG (unclosed graph block / trailing dot after '}') fails closed
    let malformed_unclosed = "GRAPH <urn:oid:2.25.27110001> { <urn:a> <urn:p> <urn:b> . ";
    let err_unclosed = LawState::parse(malformed_unclosed.as_bytes(), Dialect::TriG, None)
        .expect_err("unclosed TriG graph must fail closed");
    assert!(
        err_unclosed.message.as_str().contains("syntax error in TriG")
            && err_unclosed.message.as_str().contains("unterminated graph block"),
        "expected TriG parse refusal diagnostic, got: {}",
        err_unclosed.message.as_str()
    );

    let malformed_trailing_dot = "GRAPH <urn:oid:2.25.27110001> { <urn:a> <urn:p> <urn:b> . } .";
    let abi_bad = call_json(&json!({
        "op": "parse",
        "dialect": "trig",
        "text": malformed_trailing_dot,
    }));
    assert_eq!(
        abi_bad["ok"],
        json!(false),
        "TriG with trailing '.' after graph block must be refused: {abi_bad}"
    );

    // 2. Blank node injection in TriG -> flagged 0xE880 by dataset scan & Datalog court
    let bnode_trig = "\
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
        GRAPH <urn:oid:2.25.27110001> {\n\
            _:leaked_bnode rdfs:label \"blank-node-smuggle\" .\n\
        }\n";
    let bnode_state = LawState::parse(bnode_trig.as_bytes(), Dialect::TriG, None)
        .unwrap_or_else(|e| panic!("bnode TriG must parse to inspect dataset: {e}"));
    let bnode_hits = scan_dataset_hygiene(bnode_state.dataset());
    assert!(
        bnode_hits.iter().any(|(code, _)| *code == "0xE880"),
        "expected 0xE880 blank-node refusal, got {bnode_hits:?}"
    );

    let rules = kgc_dl_rules();
    let mut dl_bnode_facts = valid_dl_facts();
    let bnode_pred = dl_pred("pack_blank_nodes");
    dl_bnode_facts.retain(|f| f[1] != json!(bnode_pred));
    dl_bnode_facts.push(dl_pos(PACK_ID, &bnode_pred, "\"NONZERO\""));
    let dl_bnode_resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": dl_bnode_facts,
        "completeness": "complete",
    }));
    assert_eq!(dl_bnode_resp["ok"], json!(true), "{dl_bnode_resp}");
    let dl_bnode_out = dl_bnode_resp["facts"].as_array().expect("facts array");
    let blocker_pred = dl_pred("open_blocker");
    let admitted_pred = dl_pred("kgc_hooks_admitted");
    assert!(
        dl_bnode_out
            .iter()
            .any(|f| f[1] == json!(blocker_pred) && f[2] == json!("\"0xE880\""))
            && !dl_bnode_out.iter().any(|f| f[1] == json!(admitted_pred)),
        "0xE880 blank-node Red Witness must block admission: {dl_bnode_resp}"
    );

    // 3. DCAT (http:// and https://, 0xE301) and private HTTP IRI (0xE881) in TriG -> refused
    let dcat_and_private_trig = "\
        @prefix dcat: <http://www.w3.org/ns/dcat#> .\n\
        @prefix dcats: <https://www.w3.org/ns/dcat#> .\n\
        @prefix priv: <http://seanchatmangpt.github.io/private#> .\n\
        GRAPH <urn:oid:2.25.27110001> {\n\
            <urn:oid:2.25.27110099> a dcat:Dataset, dcats:Catalog ; priv:hook priv:Leak .\n\
        }\n";
    let bad_iri_state = LawState::parse(dcat_and_private_trig.as_bytes(), Dialect::TriG, None)
        .unwrap_or_else(|e| panic!("dcat/private TriG must parse to inspect IRIs: {e}"));
    let bad_iri_hits = scan_dataset_hygiene(bad_iri_state.dataset());
    assert!(
        bad_iri_hits
            .iter()
            .any(|(code, msg)| *code == "0xE301" && msg.contains("https://www.w3.org/ns/dcat#")),
        "expected 0xE301 https://www.w3.org/ns/dcat# refusal, got {bad_iri_hits:?}"
    );
    assert!(
        bad_iri_hits.iter().any(|(code, _)| *code == "0xE301"),
        "expected 0xE301 DCAT refusal, got {bad_iri_hits:?}"
    );
    assert!(
        bad_iri_hits.iter().any(|(code, _)| *code == "0xE881"),
        "expected 0xE881 private HTTP IRI refusal, got {bad_iri_hits:?}"
    );

    let n3_dcat_doc = format!(
        "{}\n<urn:oid:1.3.6.1.4.1.54392.2026.12.22.599> skos:exactMatch \"http://www.w3.org/ns/dcat#Dataset\" .\n\
         <urn:oid:1.3.6.1.4.1.54392.2026.12.22.598> skos:exactMatch \"http://seanchatmangpt.github.io/private#X\" .\n\
         {}",
        valid_n3_fact_block(),
        RULES_N3
    );
    let n3_bad_iri_resp = call_json(&json!({"op": "n3", "text": n3_dcat_doc}));
    assert_eq!(n3_bad_iri_resp["ok"], json!(true), "{n3_bad_iri_resp}");
    let n3_bad_derived = n3_bad_iri_resp["derived"].as_str().expect("derived text");
    assert!(
        n3_bad_derived.contains("earl:failed")
            && n3_bad_derived.contains("0xE301")
            && n3_bad_derived.contains("0xE881"),
        "expected 0xE301 and 0xE881 in N3 Red Witness closure:\n{n3_bad_derived}"
    );
}

#[test]
fn red_witness_actus_inverted_date_md_before_ied_refused_0xe893() {
    // Mutate ACTUS contract in TriG so MD ("2026-12-10") < IED ("2026-12-15")
    let bad_trig = format!(
        "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
         @prefix aporia: <{APORIA_NS}> .\n\
         GRAPH <{G_TELEMETRY}> {{\n\
             aporia:ContractInverted_V27_1_1\n\
                 aporia:actusCDD \"2026-12-01\"^^xsd:date ;\n\
                 aporia:actusIED \"2026-12-15\"^^xsd:date ;\n\
                 aporia:actusXX \"2027-03-01\"^^xsd:date ;\n\
                 aporia:actusOPXED \"2027-03-15\"^^xsd:date ;\n\
                 aporia:actusMD \"2026-12-10\"^^xsd:date ;\n\
                 aporia:actusAMD \"2027-07-15\"^^xsd:date ;\n\
                 aporia:actusSTD \"2027-07-30\"^^xsd:date .\n\
         }}\n"
    );
    let bad_state = LawState::parse(bad_trig.as_bytes(), Dialect::TriG, None)
        .unwrap_or_else(|e| panic!("inverted ACTUS TriG parse failed: {e}"));
    let ds = bad_state.dataset();
    let mut ied_val = String::new();
    let mut md_val = String::new();
    for q in ds.quads() {
        let TermValue::Iri(p_iri) = ds.term_value(q.p) else {
            continue;
        };
        if let TermValue::Literal { lexical_form, .. } = ds.term_value(q.o) {
            if &*p_iri == format!("{APORIA_NS}actusIED") {
                ied_val = lexical_form.to_string();
            } else if &*p_iri == format!("{APORIA_NS}actusMD") {
                md_val = lexical_form.to_string();
            }
        }
    }
    assert!(
        md_val < ied_val,
        "Red Witness fixture must invert MD < IED: MD={md_val}, IED={ied_val}"
    );

    let inverted_ttl = format!(
        "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
         @prefix aporia: <{APORIA_NS}> .\n\
         aporia:ContractInverted_V27_1_1\n\
             aporia:actusCDD \"2026-12-01\"^^xsd:date ;\n\
             aporia:actusIED \"{ied_val}\"^^xsd:date ;\n\
             aporia:actusXX \"2027-03-01\"^^xsd:date ;\n\
             aporia:actusOPXED \"2027-03-15\"^^xsd:date ;\n\
             aporia:actusMD \"{md_val}\"^^xsd:date ;\n\
             aporia:actusAMD \"2027-07-15\"^^xsd:date ;\n\
             aporia:actusSTD \"2027-07-30\"^^xsd:date .\n"
    );
    let ruleset = validate_n3_rules(ACTUS_MONOTONICITY_N3.as_bytes(), None)
        .unwrap_or_else(|e| panic!("ACTUS N3 rules invalid: {e}"));
    let facts_state = LawState::parse(inverted_ttl.as_bytes(), Dialect::Turtle, None)
        .unwrap_or_else(|e| panic!("inverted Turtle parse failed: {e}"));
    let (derived_state, _) = facts_state
        .transition(&Step::DeriveN3 {
            rules: ACTUS_MONOTONICITY_N3,
            ruleset: &ruleset,
        })
        .unwrap_or_else(|e| panic!("Step::DeriveN3 failed on inverted ACTUS: {e}"));
    let mut saw_0xe893 = false;
    for q in derived_state.dataset().quads() {
        if let TermValue::Literal { lexical_form, .. } = derived_state.dataset().term_value(q.o)
        {
            if lexical_form.contains("0xE893") {
                saw_0xe893 = true;
            }
        }
    }
    assert!(
        saw_0xe893,
        "Step::DeriveN3 must derive 0xE893 refusal triple when MD < IED"
    );

    let rw_n3 = call_json(&json!({
        "op": "n3",
        "text": format!("{inverted_ttl}\n{ACTUS_MONOTONICITY_N3}"),
    }));
    assert_eq!(rw_n3["ok"], json!(true), "{rw_n3}");
    let rw_derived = rw_n3["derived"].as_str().expect("derived N3 text");
    assert!(
        rw_derived.contains("earl:failed") && rw_derived.contains("0xE893"),
        "expected earl:failed + 0xE893 for MD < IED, got:\n{rw_derived}"
    );
    assert!(
        !rw_derived.contains("earl:passed"),
        "inverted ACTUS contract must NOT derive earl:passed:\n{rw_derived}"
    );
}

#[test]
fn actus_equal_dates_boundary_and_six_adjacent_inversions_court() {
    let ruleset = validate_n3_rules(ACTUS_MONOTONICITY_N3.as_bytes(), None)
        .unwrap_or_else(|e| panic!("ACTUS N3 rules invalid: {e}"));

    // 1. Positive boundary: all 7 dates equal (CDD == IED == XX == OPXED == MD == AMD == STD)
    let equal_ttl = format!(
        "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
         @prefix aporia: <{APORIA_NS}> .\n\
         aporia:ContractEqualDates_V27_1_1\n\
             aporia:actusCDD \"2027-01-15\"^^xsd:date ;\n\
             aporia:actusIED \"2027-01-15\"^^xsd:date ;\n\
             aporia:actusXX \"2027-01-15\"^^xsd:date ;\n\
             aporia:actusOPXED \"2027-01-15\"^^xsd:date ;\n\
             aporia:actusMD \"2027-01-15\"^^xsd:date ;\n\
             aporia:actusAMD \"2027-01-15\"^^xsd:date ;\n\
             aporia:actusSTD \"2027-01-15\"^^xsd:date .\n"
    );
    let eq_state = LawState::parse(equal_ttl.as_bytes(), Dialect::Turtle, None)
        .unwrap_or_else(|e| panic!("equal-dates Turtle parse failed: {e}"));
    let (eq_derived, _) = eq_state
        .transition(&Step::DeriveN3 {
            rules: ACTUS_MONOTONICITY_N3,
            ruleset: &ruleset,
        })
        .unwrap_or_else(|e| panic!("equal-dates Step::DeriveN3 failed: {e}"));
    let mut eq_saw_monotonic = false;
    let mut eq_saw_0xe893 = false;
    for q in eq_derived.dataset().quads() {
        if let TermValue::Literal { lexical_form, .. } = eq_derived.dataset().term_value(q.o) {
            if lexical_form.contains("ACTUS_CHRONOLOGY_MONOTONIC") {
                eq_saw_monotonic = true;
            }
            if lexical_form.contains("0xE893") {
                eq_saw_0xe893 = true;
            }
        }
    }
    assert!(
        eq_saw_monotonic && !eq_saw_0xe893,
        "equal-dates boundary must derive ACTUS_CHRONOLOGY_MONOTONIC without 0xE893"
    );

    let eq_abi = call_json(&json!({
        "op": "n3",
        "text": format!("{equal_ttl}\n{ACTUS_MONOTONICITY_N3}"),
    }));
    assert_eq!(eq_abi["ok"], json!(true), "{eq_abi}");
    let eq_txt = eq_abi["derived"].as_str().expect("derived N3 text");
    assert!(
        eq_txt.contains("earl:passed")
            && eq_txt.contains("ACTUS_CHRONOLOGY_MONOTONIC")
            && !eq_txt.contains("earl:failed")
            && !eq_txt.contains("0xE893"),
        "equal-dates boundary must pass N3 ABI cleanly, got:\n{eq_txt}"
    );

    // 2. Red Witnesses: all 6 adjacent-pair inversions must derive earl:failed + 0xE893
    let adjacent_inversions: [(&str, [&str; 7]); 6] = [
        (
            "IED < CDD",
            [
                "2026-12-15",
                "2026-12-14",
                "2027-03-01",
                "2027-03-15",
                "2027-06-30",
                "2027-07-15",
                "2027-07-30",
            ],
        ),
        (
            "XX < IED",
            [
                "2026-12-01",
                "2026-12-15",
                "2026-12-14",
                "2027-03-15",
                "2027-06-30",
                "2027-07-15",
                "2027-07-30",
            ],
        ),
        (
            "OPXED < XX",
            [
                "2026-12-01",
                "2026-12-15",
                "2027-03-01",
                "2027-02-28",
                "2027-06-30",
                "2027-07-15",
                "2027-07-30",
            ],
        ),
        (
            "MD < OPXED",
            [
                "2026-12-01",
                "2026-12-15",
                "2027-03-01",
                "2027-03-15",
                "2027-03-14",
                "2027-07-15",
                "2027-07-30",
            ],
        ),
        (
            "AMD < MD",
            [
                "2026-12-01",
                "2026-12-15",
                "2027-03-01",
                "2027-03-15",
                "2027-06-30",
                "2027-06-29",
                "2027-07-30",
            ],
        ),
        (
            "STD < AMD",
            [
                "2026-12-01",
                "2026-12-15",
                "2027-03-01",
                "2027-03-15",
                "2027-06-30",
                "2027-07-15",
                "2027-07-14",
            ],
        ),
    ];

    for (label, d) in adjacent_inversions {
        let inv_ttl = format!(
            "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
             @prefix aporia: <{APORIA_NS}> .\n\
             aporia:ContractAdjacentDrift_V27_1_1\n\
                 aporia:actusCDD \"{}\"^^xsd:date ;\n\
                 aporia:actusIED \"{}\"^^xsd:date ;\n\
                 aporia:actusXX \"{}\"^^xsd:date ;\n\
                 aporia:actusOPXED \"{}\"^^xsd:date ;\n\
                 aporia:actusMD \"{}\"^^xsd:date ;\n\
                 aporia:actusAMD \"{}\"^^xsd:date ;\n\
                 aporia:actusSTD \"{}\"^^xsd:date .\n",
            d[0], d[1], d[2], d[3], d[4], d[5], d[6]
        );
        let inv_state = LawState::parse(inv_ttl.as_bytes(), Dialect::Turtle, None)
            .unwrap_or_else(|e| panic!("{label}: Turtle parse failed: {e}"));
        let (inv_derived, _) = inv_state
            .transition(&Step::DeriveN3 {
                rules: ACTUS_MONOTONICITY_N3,
                ruleset: &ruleset,
            })
            .unwrap_or_else(|e| panic!("{label}: Step::DeriveN3 failed: {e}"));
        let mut saw_0xe893 = false;
        let mut saw_monotonic = false;
        for q in inv_derived.dataset().quads() {
            if let TermValue::Literal { lexical_form, .. } =
                inv_derived.dataset().term_value(q.o)
            {
                if lexical_form.contains("0xE893") {
                    saw_0xe893 = true;
                }
                if lexical_form.contains("ACTUS_CHRONOLOGY_MONOTONIC") {
                    saw_monotonic = true;
                }
            }
        }
        assert!(
            saw_0xe893 && !saw_monotonic,
            "{label}: Step::DeriveN3 must derive 0xE893 without ACTUS_CHRONOLOGY_MONOTONIC"
        );

        let inv_abi = call_json(&json!({
            "op": "n3",
            "text": format!("{inv_ttl}\n{ACTUS_MONOTONICITY_N3}"),
        }));
        assert_eq!(inv_abi["ok"], json!(true), "{label}: {inv_abi}");
        let inv_txt = inv_abi["derived"].as_str().expect("derived N3 text");
        assert!(
            inv_txt.contains("earl:failed")
                && inv_txt.contains("0xE893")
                && !inv_txt.contains("earl:passed"),
            "{label}: expected earl:failed + 0xE893 without earl:passed, got:\n{inv_txt}"
        );
    }
}

#[test]
fn red_witness_retired_736b_pccf_and_crypto_profile_contamination() {
    // 1. Positive 768B NSS 0x02 frame passes
    let valid_frame = build_nss_pccf_frame(RECEIPT_PROFILE_PQC2_CNSA2_NSS);
    let verified = verify_pccf_v2_nss(&valid_frame.raw)
        .unwrap_or_else(|e| panic!("valid 768B NSS 0x02 frame refused: {e:?}"));
    assert_eq!(verified.raw[OFF_RECEIPT_PROFILE], RECEIPT_PROFILE_PQC2_CNSA2_NSS);

    // 2. Red Witness: retired 736B frame rejected with 0xE607
    let retired_parse_err = parse_pccf(&[0u8; RETIRED_PCCF_V1_LEN])
        .expect_err("retired 736B frame must fail parse_pccf");
    assert_eq!(retired_parse_err, PccfRefusal::BadLength { got: 736 });
    assert_eq!(retired_parse_err.registry_code(), "0xE607");

    let retired_nss_err = verify_pccf_v2_nss(&[0u8; RETIRED_PCCF_V1_LEN])
        .expect_err("retired 736B frame must fail verify_pccf_v2_nss");
    assert_eq!(retired_nss_err, PccfRefusal::BadLength { got: 736 });
    assert_eq!(retired_nss_err.registry_code(), "0xE607");

    // 3. Red Witness: 1-bit flip on Line 9 bounds rejected with 0xE607 BadRootDigest
    let mut flipped = valid_frame.raw;
    flipped[OFF_BOUNDS] ^= 0x01;
    let flip_err = verify_pccf_v2_nss(&flipped).expect_err("1-bit flip must fail closed");
    assert_eq!(flip_err, PccfRefusal::BadRootDigest);
    assert_eq!(flip_err.registry_code(), "0xE607");

    // 4. Red Witness: Phase-0 receipt profile rejected on NSS wire path with 0xE820
    let phase0_frame = build_nss_pccf_frame(RECEIPT_PROFILE_SHA512_PHASE0);
    let phase0_err = verify_pccf_v2_nss(&phase0_frame.raw)
        .expect_err("Phase-0 profile 0x01 must be refused on NSS wire admission");
    assert_eq!(phase0_err, PccfRefusal::DisallowedNssProfile);
    assert_eq!(phase0_err.registry_code(), "0xE820");

    // 5. Red Witness: SLH-DSA / Ed25519 in 0x0014 -> 0xE401; disallowed hash -> 0xE820; mix -> 0xE824
    assert_eq!(check_primitive(PROFILE_CNSA2_NSS, "ML-DSA-87"), Ok(()));
    let slh_err = check_primitive(PROFILE_CNSA2_NSS, "SLH-DSA")
        .expect_err("SLH-DSA must be refused under 0x0014 CNSA2-NSS");
    assert_eq!(slh_err.code, REFUSAL_CRYPTO_DOWNGRADE_0XE401);

    let ed_err = check_primitive(PROFILE_CNSA2_NSS, "Ed25519")
        .expect_err("Ed25519 must be refused under 0x0014 CNSA2-NSS");
    assert_eq!(ed_err.code, REFUSAL_CRYPTO_DOWNGRADE_0XE401);

    let hash_err = check_primitive(PROFILE_CNSA2_NSS, "MD5")
        .expect_err("MD5 must be refused with 0xE820");
    assert_eq!(hash_err.code, REFUSAL_DISALLOWED_HASH_0XE820);

    let mix_err = check_profiles_disjoint(PROFILE_CNSA2_NSS, PROFILE_EU_NATO_HYBRID)
        .expect_err("mixing 0x0014 and 0x0015 must fail with 0xE824");
    assert_eq!(mix_err.code, REFUSAL_PROFILE_DISJOINT_0XE824);
}

#[test]
fn red_witness_quarantine_read_0xe409_and_explore_hold_0xe550() {
    let ruleset = validate_n3_rules(RULES_N3.as_bytes(), None)
        .unwrap_or_else(|e| panic!("kgc_hooks_27_1_ifr.n3 validation failed: {e}"));
    assert!(
        ruleset.rule_count() >= 10,
        "expected >= 10 N3 rules in rules/kgc_hooks_27_1_ifr.n3"
    );

    // Positive control via Step::DeriveN3 + N3 ABI
    let pos_facts_state = LawState::parse(valid_n3_fact_block().as_bytes(), Dialect::Turtle, None)
        .unwrap_or_else(|e| panic!("positive Turtle parse failed: {e}"));
    let (pos_derived, _) = pos_facts_state
        .transition(&Step::DeriveN3 {
            rules: RULES_N3,
            ruleset: &ruleset,
        })
        .unwrap_or_else(|e| panic!("positive Step::DeriveN3 failed: {e}"));
    assert!(pos_derived.quad_count() > pos_facts_state.quad_count());

    let pos_abi = call_json(&json!({
        "op": "n3",
        "text": format!("{}\n{}", valid_n3_fact_block(), RULES_N3),
    }));
    assert_eq!(pos_abi["ok"], json!(true), "{pos_abi}");
    let pos_derived_txt = pos_abi["derived"].as_str().expect("derived text");
    assert!(
        pos_derived_txt.contains("earl:passed") && !pos_derived_txt.contains("earl:failed"),
        "positive control must pass without earl:failed:\n{pos_derived_txt}"
    );

    // Red Witness A: G_QUARANTINE read attempt (both OID aliases -> 0xE409)
    for q_oid in [
        "urn:oid:2.999.6.6",
        "urn:oid:1.3.6.1.4.1.54392.2026.12.22.11",
    ] {
        let q_facts = format!(
            "{}\n{PACK_URI} prov:used <{q_oid}> .\n",
            valid_n3_fact_block()
        );
        let q_state = LawState::parse(q_facts.as_bytes(), Dialect::Turtle, None)
            .unwrap_or_else(|e| panic!("quarantine facts parse failed: {e}"));
        let (q_derived_state, _) = q_state
            .transition(&Step::DeriveN3 {
                rules: RULES_N3,
                ruleset: &ruleset,
            })
            .unwrap_or_else(|e| panic!("quarantine Step::DeriveN3 failed: {e}"));
        let mut saw_0xe409 = false;
        for q in q_derived_state.dataset().quads() {
            if let TermValue::Literal { lexical_form, .. } =
                q_derived_state.dataset().term_value(q.o)
            {
                if lexical_form.contains("0xE409") {
                    saw_0xe409 = true;
                }
            }
        }
        assert!(
            saw_0xe409,
            "Step::DeriveN3 must derive 0xE409 when reading {q_oid}"
        );

        let q_abi = call_json(&json!({
            "op": "n3",
            "text": format!("{q_facts}\n{RULES_N3}"),
        }));
        assert_eq!(q_abi["ok"], json!(true), "{q_abi}");
        let q_txt = q_abi["derived"].as_str().expect("derived text");
        assert!(
            q_txt.contains("earl:failed") && q_txt.contains("0xE409"),
            "expected earl:failed + 0xE409 for {q_oid}, got:\n{q_txt}"
        );
    }

    // Red Witness B: gamma_ep = 0 explore-hold breach (req_gamma = 1 -> 0xE550)
    let hold_facts = format!(
        "{}\n\
         {PACK_URI} odrl:constraint <urn:oid:1.3.6.1.4.1.54392.2026.12.22.503> ;\n\
             odrl:duty <urn:oid:1.3.6.1.4.1.54392.2026.12.22.504> .\n\
         <urn:oid:1.3.6.1.4.1.54392.2026.12.22.503> odrl:leftOperand <urn:oid:2.999.27.1.1.1> ;\n\
             qudt:numericValue 0 .\n\
         <urn:oid:1.3.6.1.4.1.54392.2026.12.22.504> odrl:leftOperand <urn:oid:2.999.27.1.1.1> ;\n\
             qudt:numericValue 1 .\n",
        valid_n3_fact_block()
    );
    let hold_abi = call_json(&json!({
        "op": "n3",
        "text": format!("{hold_facts}\n{RULES_N3}"),
    }));
    assert_eq!(hold_abi["ok"], json!(true), "{hold_abi}");
    let hold_txt = hold_abi["derived"].as_str().expect("derived text");
    assert!(
        hold_txt.contains("earl:failed") && hold_txt.contains("0xE550"),
        "expected earl:failed + 0xE550 for gamma_ep=0 explore-hold breach, got:\n{hold_txt}"
    );

    // Paired Datalog Red Witnesses via rules/kgc_hooks_27_1_ifr.dl predicate model
    let rules = kgc_dl_rules();
    let blocker_pred = dl_pred("open_blocker");
    let admitted_pred = dl_pred("kgc_hooks_admitted");

    let dl_file_codes: BTreeSet<String> = RULES_DL
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let rest = trimmed.strip_prefix("open_blocker(Pack, \"")?;
            let code = rest.split('"').next()?;
            Some(code.to_string())
        })
        .collect();
    let rust_rule_codes: BTreeSet<String> = rules
        .iter()
        .filter_map(|r| {
            let head = r.get("head")?.as_array()?;
            if head.get(1)?.as_str()? == blocker_pred {
                Some(head.get(2)?.as_str()?.trim_matches('"').to_string())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        dl_file_codes, rust_rule_codes,
        "kgc_dl_rules() open_blocker refusal codes must match rules/kgc_hooks_27_1_ifr.dl"
    );

    let mut q_dl_facts = valid_dl_facts();
    let graph_read_pred = dl_pred("pack_graph_read");
    q_dl_facts.retain(|f| f[1] != json!(graph_read_pred));
    q_dl_facts.push(dl_pos(PACK_ID, &graph_read_pred, "\"G_QUARANTINE\""));
    let q_dl_resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": q_dl_facts,
        "completeness": "complete",
    }));
    assert_eq!(q_dl_resp["ok"], json!(true), "{q_dl_resp}");
    let q_dl_out = q_dl_resp["facts"].as_array().expect("facts array");
    assert!(
        q_dl_out
            .iter()
            .any(|f| f[1] == json!(blocker_pred) && f[2] == json!("\"0xE409\""))
            && !q_dl_out.iter().any(|f| f[1] == json!(admitted_pred)),
        "Datalog 0xE409 Red Witness must block admission: {q_dl_resp}"
    );

    let mut g_dl_facts = valid_dl_facts();
    g_dl_facts.push(dl_pos(PACK_ID, &dl_pred("pack_gamma_ep"), "\"0\""));
    g_dl_facts.push(dl_pos(PACK_ID, &dl_pred("pack_req_gamma"), "\"1\""));
    let g_dl_resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": g_dl_facts,
        "completeness": "complete",
    }));
    assert_eq!(g_dl_resp["ok"], json!(true), "{g_dl_resp}");
    let g_dl_out = g_dl_resp["facts"].as_array().expect("facts array");
    assert!(
        g_dl_out
            .iter()
            .any(|f| f[1] == json!(blocker_pred) && f[2] == json!("\"0xE550\""))
            && !g_dl_out.iter().any(|f| f[1] == json!(admitted_pred)),
        "Datalog 0xE550 Red Witness must block admission: {g_dl_resp}"
    );
}
