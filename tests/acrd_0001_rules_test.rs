#![cfg(feature = "abi")]

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const SHACL_PATH: &str = "/Users/sac/sjira/rules/acrd/acrd_constitution.shacl.ttl";
const N3_PATH: &str = "/Users/sac/sjira/rules/acrd/acrd_ifr.n3";

const PFX: &str = r#"
@prefix rdf:     <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:    <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .
@prefix skos:    <http://www.w3.org/2004/02/skos/core#> .
@prefix p-plan:  <http://purl.org/net/p-plan#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix time:    <http://www.w3.org/2006/time#> .
@prefix qudt:    <http://qudt.org/schema/qudt/> .
@prefix oslc_cm: <http://open-services.net/ns/cm#> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix earl:    <http://www.w3.org/ns/earl#> .
"#;

fn shacl_eval(data_body: &str) -> Value {
    let shapes = std::fs::read_to_string(SHACL_PATH).expect("read acrd_constitution.shacl.ttl");
    call_json(&json!({
        "op": "shacl",
        "data": {"text": format!("{PFX}\n{data_body}"), "dialect": "turtle"},
        "shapes": shapes,
    }))
}

#[test]
fn shacl_acrd_constitution_positive_and_red_witnesses() {
    // Positive baseline: valid ChangeRequest + valid P-PLAN Step
    let pos = r#"
<urn:uuid:11111111-1111-4111-8111-111111111111> a oslc_cm:ChangeRequest ;
    skos:notation "0xE101"^^xsd:string .
<urn:uuid:22222222-2222-4222-8222-222222222222> a p-plan:Step ;
    odrl:hasPolicy <urn:uuid:33333333-3333-4333-8333-333333333333> ;
    time:hasDuration "PT5S" ;
    qudt:quantityValue "1" ;
    skos:prefLabel "READ_ONLY_PARTICIPANT" .
"#;
    let r_pos = shacl_eval(pos);
    assert_eq!(r_pos["ok"], true, "shacl positive failed: {r_pos}");
    assert_eq!(
        r_pos["conforms"], true,
        "valid ACRD data must conform: {r_pos}"
    );

    // RW-01: decimal refusal code violates ^0x[0-9A-F]{4}$
    let rw01 = r#"
<urn:uuid:11111111-1111-4111-8111-111111111111> a oslc_cm:ChangeRequest ;
    skos:notation "57601"^^xsd:string .
"#;
    let r_01 = shacl_eval(rw01);
    assert_eq!(r_01["conforms"], false, "RW-01 must fail SHACL: {r_01}");

    // RW-02: private HTTPS namespace smuggling
    let rw02 = r#"
<https://example.invalid/ns#PrivRule> a p-plan:Step ;
    odrl:hasPolicy <urn:uuid:33333333-3333-4333-8333-333333333333> ;
    time:hasDuration "PT5S" ;
    qudt:quantityValue "1" .
"#;
    let r_02 = shacl_eval(rw02);
    assert_eq!(r_02["conforms"], false, "RW-02 must fail SHACL: {r_02}");

    // RW-03: disallowed DCAT vocabulary
    let rw03 = r#"
<urn:uuid:44444444-4444-4444-8444-444444444444> a <http://www.w3.org/ns/dcat#Dataset> .
"#;
    let r_03 = shacl_eval(rw03);
    assert_eq!(r_03["conforms"], false, "RW-03 must fail SHACL: {r_03}");

    // RW-08: WAIT_HUMAN prohibited on P-PLAN Step
    let rw08 = r#"
<urn:uuid:22222222-2222-4222-8222-222222222222> a p-plan:Step ;
    odrl:hasPolicy <urn:uuid:33333333-3333-4333-8333-333333333333> ;
    time:hasDuration "PT5S" ;
    qudt:quantityValue "1" ;
    skos:prefLabel "WAIT_HUMAN" .
"#;
    let r_08 = shacl_eval(rw08);
    assert_eq!(r_08["conforms"], false, "RW-08 must fail SHACL: {r_08}");
}

#[test]
fn n3_acrd_ifr_positive_and_red_witnesses() {
    let base = std::fs::read_to_string(N3_PATH).expect("read acrd_ifr.n3");

    let pos = format!(
        "{base}\n\
        <urn:uuid:env-pos> rdfs:seeAlso <urn:oid:1.3.6.1.4.1.0.20.1> ; prov:used <urn:uuid:alg-ok> .\n\
        <urn:uuid:alg-ok> skos:notation \"ML-DSA-87\" .\n"
    );
    let r_pos = call_json(&json!({"op": "n3", "text": pos}));
    assert_eq!(r_pos["ok"], true, "n3 positive failed: {r_pos}");
    assert!(
        !r_pos["derived"].as_str().unwrap_or("").contains("failed"),
        "positive CNSA2-NSS must not derive earl:failed: {r_pos}"
    );

    let rw14 = format!(
        "{base}\n\
        <urn:uuid:env-slh> rdfs:seeAlso <urn:oid:1.3.6.1.4.1.0.20.1> ; prov:used <urn:uuid:alg-slh> .\n\
        <urn:uuid:alg-slh> skos:notation \"SLH-DSA\" .\n"
    );
    let r_14 = call_json(&json!({"op": "n3", "text": rw14}));
    assert_eq!(r_14["ok"], true, "n3 rw14 failed: {r_14}");
    assert!(
        r_14["derived"].as_str().unwrap_or("").contains("0xE10E"),
        "RW-14 must derive 0xE10E: {r_14}"
    );
}

#[test]
fn datalog_acrd_safety_stratified_hootl_and_cycle_refusal() {
    const EX: &str = "urn:acrd:";
    let rules = json!([
        // reaches_step(X, Y) :- precedes(X, Y).
        {"head": ["?x", format!("{EX}reaches"), "?y"], "body": [["?x", format!("{EX}precedes"), "?y"]]},
        {"head": ["?x", format!("{EX}reaches"), "?z"], "body": [["?x", format!("{EX}reaches"), "?y"], ["?y", format!("{EX}precedes"), "?z"]]},
        // refuse 0xE106 on cycle
        {"head": ["?x", format!("{EX}refuse"), "0xE106"], "body": [["?x", format!("{EX}reaches"), "?x"]]},
        // reachable_state(Next) :- reachable_state(Curr), transition(Curr, Next).
        {"head": ["urn:acrd:node", format!("{EX}reachable"), "?next"],
         "body": [["urn:acrd:node", format!("{EX}reachable"), "?curr"], ["?curr", format!("{EX}transition"), "?next"]]},
        // refuse 0xE108 if human_wait_state is reachable
        {"head": ["?s", format!("{EX}refuse"), "0xE108"],
         "body": [["urn:acrd:node", format!("{EX}reachable"), "?s"], ["?s", format!("{EX}humanWait"), "true"]]},
        // global ifr_sat iff no refuse
        {"head": ["urn:acrd:ifr", format!("{EX}unsat"), "true"], "body": [["?x", format!("{EX}refuse"), "?c"]]},
        {"head": ["urn:acrd:ifr", format!("{EX}sat"), "true"],
         "body": [["urn:acrd:ifr", format!("{EX}type"), "System"], {"not": ["urn:acrd:ifr", format!("{EX}unsat"), "true"]}]}
    ]);

    // Check stratification passes
    let strata = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(strata["ok"], true, "datalog_strata failed: {strata}");

    // Positive: acyclic + no WAIT_HUMAN reachable -> ifr_sat
    let pos_facts = json!([
        ["urn:acrd:ifr", format!("{EX}type"), "System"],
        ["urn:acrd:stepA", format!("{EX}precedes"), "urn:acrd:stepB"],
        ["urn:acrd:node", format!("{EX}reachable"), "OBSERVED"],
        ["OBSERVED", format!("{EX}transition"), "COMMITTED_SEALED"],
        ["WAIT_HUMAN", format!("{EX}humanWait"), "true"]
    ]);
    let r_pos = call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": pos_facts}));
    assert_eq!(r_pos["ok"], true, "datalog pos failed: {r_pos}");
    let derived_str = r_pos["facts"].to_string();
    assert!(derived_str.contains("sat"), "expected ifr_sat: {r_pos}");
    assert!(!derived_str.contains("0xE106") && !derived_str.contains("0xE108"));

    // RW-06 & RW-08: cycle + reachable WAIT_HUMAN -> 0xE106 & 0xE108, no ifr_sat
    let bad_facts = json!([
        ["urn:acrd:ifr", format!("{EX}type"), "System"],
        ["urn:acrd:stepA", format!("{EX}precedes"), "urn:acrd:stepB"],
        ["urn:acrd:stepB", format!("{EX}precedes"), "urn:acrd:stepA"],
        ["urn:acrd:node", format!("{EX}reachable"), "OBSERVED"],
        ["OBSERVED", format!("{EX}transition"), "WAIT_HUMAN"],
        ["WAIT_HUMAN", format!("{EX}humanWait"), "true"]
    ]);
    let r_bad = call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": bad_facts}));
    assert_eq!(r_bad["ok"], true, "datalog bad failed: {r_bad}");
    let bad_str = r_bad["facts"].to_string();
    assert!(
        bad_str.contains("0xE106"),
        "RW-06 must derive 0xE106: {r_bad}"
    );
    assert!(
        bad_str.contains("0xE108"),
        "RW-08 must derive 0xE108: {r_bad}"
    );
    assert!(!bad_str.contains("\"urn:acrd:sat\"") && !bad_str.contains("urn:acrd:sat"));
}

#[test]
fn sql_rdf_acrd_aggregate_turtle_ast_compiles() {
    // Verify graphlaw sql_ast compiles SQL-in-RDF Turtle AST for ACRD quantitative check
    let doc = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix ex:  <urn:acrd:queries:> .

ex:q_quench a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "rdf_active_lanes" ] ;
    sql:selectList (
        [ sql:columnName "role" ]
        [ sql:aliasName "max_lease_ms" ; sql:expression [
            sql:function <http://graphlaw.org/functions#MAX> ;
            sql:argument [ sql:columnName "lease_ms" ] ] ]
    ) ;
    sql:whereClause [
        sql:operator sql:GreaterThan ;
        sql:leftOperand [ sql:columnName "lease_ms" ] ;
        sql:rightOperand [ sql:literalValue "5000"^^xsd:integer ]
    ] ;
    sql:groupBy ( [ sql:columnName "role" ] ) .
"#;
    let compiled = graphlaw::sql_ast::compile_turtle(doc);
    assert!(
        compiled.is_ok(),
        "sql_ast::compile_turtle failed: {compiled:?}"
    );
}
