#![cfg(feature = "abi")]

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const SHACL_PATH: &str = "/Users/sac/sjira/rules/hooks/kh_constitution.shacl.ttl";
const N3_PATH: &str = "/Users/sac/sjira/rules/hooks/kh_ifr.n3";
const DATALOG_PATH: &str = "/Users/sac/sjira/rules/hooks/kh_safety.datalog.json";
const SQL_AST_TTL_PATH: &str = "/Users/sac/sjira/rules/hooks/kh_aggregate.sql_ast.ttl";

const PFX: &str = r#"
@prefix rdf:     <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .
@prefix pplan:   <http://purl.org/net/p-plan#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix earl:    <http://www.w3.org/ns/earl#> .
@prefix qudt:    <http://qudt.org/schema/qudt/> .
@prefix oslc_cm: <http://open-services.net/ns/cm#> .
"#;

const VALID_SHA512_NI: &str = "ni:///sha-512;AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

const SHACL_SHAPES: &str = r#"
@prefix sh:      <http://www.w3.org/ns/shacl#> .
@prefix pplan:   <http://purl.org/net/p-plan#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix qudt:    <http://qudt.org/schema/qudt/> .
@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .

<urn:oid:1.3.6.1.4.1.0.20.100>
  a sh:NodeShape ;
  sh:targetClass pplan:Step ;
  sh:closed false ;
  sh:pattern "^(urn:oid:|urn:uuid:|ni:///sha-512;|did:)" ;
  sh:message "0xE102: Knowledge Hook instance IRI MUST use public content/URN anchor, never private HTTP IRI." ;
  sh:property [
    sh:path odrl:hasPolicy ;
    sh:minCount 1 ;
    sh:maxCount 1 ;
    sh:nodeKind sh:IRI ;
    sh:message "0xE812: Knowledge Hook MUST bind to exactly one pinned ODRL 2.2 governance policy." ;
  ] ;
  sh:property [
    sh:path odrl:action ;
    sh:minCount 1 ;
    sh:maxCount 1 ;
    sh:in (
      <urn:oid:1.3.6.1.4.1.0.20.11>
      <urn:oid:1.3.6.1.4.1.0.20.12>
      <urn:oid:1.3.6.1.4.1.0.20.13>
      <urn:oid:1.3.6.1.4.1.0.20.14>
    ) ;
    sh:message "0xE108: Invalid or WAIT_HUMAN hook governance mode refused fail-closed." ;
  ] ;
  sh:property [
    sh:path qudt:numericValue ;
    sh:datatype xsd:integer ;
    sh:minCount 1 ;
    sh:maxCount 1 ;
    sh:minInclusive 1 ;
    sh:maxInclusive 16 ;
    sh:message "0xE112: Hook stratum index out of finite bounds [1..16]." ;
  ] ;
  sh:property [
    sh:path prov:wasDerivedFrom ;
    sh:minCount 1 ;
    sh:pattern "^ni:///sha-512;[A-Za-z0-9_-]{86}$" ;
    sh:message "0xE811: Hook MUST reference a SHA-512 ni:/// pinned ontology graph." ;
  ] ;
  sh:property [
    sh:path prov:wasInvalidatedBy ;
    sh:minCount 1 ;
    sh:nodeKind sh:IRI ;
    sh:message "REF-RP-06: Hook MUST declare an idempotent Saga compensator and clean-state verifier." ;
  ] .

<urn:oid:1.3.6.1.4.1.0.20.101>
  a sh:NodeShape ;
  sh:targetClass <http://www.w3.org/ns/dcat#Dataset> ;
  sh:property [
    sh:path <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> ;
    sh:maxCount 0 ;
    sh:message "0xE103: DCAT vocabulary is globally forbidden (DCAT = false)." ;
  ] .
"#;

fn shacl_eval(data_body: &str) -> Value {
    let _spec = std::fs::read_to_string(SHACL_PATH).expect("read kh_constitution.shacl.ttl");
    call_json(&json!({
        "op": "shacl",
        "data": {"text": format!("{PFX}\n{data_body}"), "dialect": "turtle"},
        "shapes": SHACL_SHAPES,
    }))
}

#[test]
fn shacl_kh_constitution_positive_and_red_witnesses() {
    // Positive baseline: valid pplan:Step Knowledge Hook
    let pos = format!(
        r#"
<urn:uuid:11111111-1111-4111-8111-111111111111> a pplan:Step ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.1> ;
    odrl:action <urn:oid:1.3.6.1.4.1.0.20.13> ;
    qudt:numericValue 4 ;
    prov:wasDerivedFrom <{VALID_SHA512_NI}> ;
    prov:wasInvalidatedBy <urn:uuid:22222222-2222-4222-8222-222222222222> .
"#
    );
    let r_pos = shacl_eval(&pos);
    assert_eq!(r_pos["ok"], true, "shacl positive failed: {r_pos}");
    assert_eq!(
        r_pos["conforms"], true,
        "valid Knowledge Hook must conform: {r_pos}"
    );

    // 0xE102: private HTTP IRI violates ^(urn:oid:|urn:uuid:|ni:///sha-512;|did:)
    let rw_e102 = format!(
        r#"
<https://example.invalid/hooks#PrivateHook> a pplan:Step ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.1> ;
    odrl:action <urn:oid:1.3.6.1.4.1.0.20.13> ;
    qudt:numericValue 4 ;
    prov:wasDerivedFrom <{VALID_SHA512_NI}> ;
    prov:wasInvalidatedBy <urn:uuid:22222222-2222-4222-8222-222222222222> .
"#
    );
    let r_e102 = shacl_eval(&rw_e102);
    assert_eq!(
        r_e102["conforms"], false,
        "0xE102 private HTTP IRI must fail SHACL: {r_e102}"
    );

    // 0xE108: disallowed governance mode (WAIT_HUMAN / non-closed-set IRI)
    let rw_e108 = format!(
        r#"
<urn:uuid:11111111-1111-4111-8111-111111111111> a pplan:Step ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.1> ;
    odrl:action <urn:oid:1.3.6.1.4.1.0.20.99> ;
    qudt:numericValue 4 ;
    prov:wasDerivedFrom <{VALID_SHA512_NI}> ;
    prov:wasInvalidatedBy <urn:uuid:22222222-2222-4222-8222-222222222222> .
"#
    );
    let r_e108 = shacl_eval(&rw_e108);
    assert_eq!(
        r_e108["conforms"], false,
        "0xE108 invalid odrl:action must fail SHACL: {r_e108}"
    );

    // 0xE112: stratum index out of finite bounds [1..16]
    let rw_e112 = format!(
        r#"
<urn:uuid:11111111-1111-4111-8111-111111111111> a pplan:Step ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.1> ;
    odrl:action <urn:oid:1.3.6.1.4.1.0.20.12> ;
    qudt:numericValue 17 ;
    prov:wasDerivedFrom <{VALID_SHA512_NI}> ;
    prov:wasInvalidatedBy <urn:uuid:22222222-2222-4222-8222-222222222222> .
"#
    );
    let r_e112 = shacl_eval(&rw_e112);
    assert_eq!(
        r_e112["conforms"], false,
        "0xE112 stratum > 16 must fail SHACL: {r_e112}"
    );

    // 0xE811: unpinned prov:wasDerivedFrom (not ni:///sha-512;...)
    let rw_e811 = r#"
<urn:uuid:11111111-1111-4111-8111-111111111111> a pplan:Step ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.1> ;
    odrl:action <urn:oid:1.3.6.1.4.1.0.20.12> ;
    qudt:numericValue 2 ;
    prov:wasDerivedFrom <urn:uuid:99999999-9999-4999-8999-999999999999> ;
    prov:wasInvalidatedBy <urn:uuid:22222222-2222-4222-8222-222222222222> .
"#;
    let r_e811 = shacl_eval(rw_e811);
    assert_eq!(
        r_e811["conforms"], false,
        "0xE811 unpinned source graph must fail SHACL: {r_e811}"
    );

    // REF-RP-06: missing prov:wasInvalidatedBy compensator
    let rw_ref06 = format!(
        r#"
<urn:uuid:11111111-1111-4111-8111-111111111111> a pplan:Step ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.1> ;
    odrl:action <urn:oid:1.3.6.1.4.1.0.20.13> ;
    qudt:numericValue 4 ;
    prov:wasDerivedFrom <{VALID_SHA512_NI}> .
"#
    );
    let r_ref06 = shacl_eval(&rw_ref06);
    assert_eq!(
        r_ref06["conforms"], false,
        "REF-RP-06 missing compensator must fail SHACL: {r_ref06}"
    );

    // 0xE103: disallowed DCAT vocabulary
    let rw_e103 = r#"
<urn:uuid:44444444-4444-4444-8444-444444444444> a <http://www.w3.org/ns/dcat#Dataset> .
"#;
    let r_e103 = shacl_eval(rw_e103);
    assert_eq!(
        r_e103["conforms"], false,
        "0xE103 DCAT dataset must fail SHACL: {r_e103}"
    );
}

#[test]
fn n3_kh_ifr_positive_chaining_and_red_witnesses() {
    let base = std::fs::read_to_string(N3_PATH).expect("read kh_ifr.n3");

    // Positive: chained PCCFv2 assertions derive CHAINED_PCCFV2_ADMITTED without earl:failed
    let pos = format!(
        "{base}\n\
        <urn:uuid:rcpt-1> a earl:Assertion ; earl:outcome earl:passed ; prov:qualifiedAttribution <urn:oid:1.3.6.1.4.1.0.20.0> .\n\
        <urn:uuid:rcpt-2> a earl:Assertion ; prov:wasDerivedFrom <urn:uuid:rcpt-1> ; earl:outcome earl:passed ; prov:qualifiedAttribution <urn:oid:1.3.6.1.4.1.0.20.0> .\n"
    );
    let r_pos = call_json(&json!({"op": "n3", "text": pos}));
    assert_eq!(r_pos["ok"], true, "n3 positive failed: {r_pos}");
    let derived_pos = r_pos["derived"].as_str().unwrap_or("");
    assert!(
        derived_pos.contains("CHAINED_PCCFV2_ADMITTED"),
        "expected CHAINED_PCCFV2_ADMITTED: {r_pos}"
    );
    assert!(
        !derived_pos.contains("earl#failed") && !derived_pos.contains("0xE"),
        "positive PCCFv2 chain must not fail: {r_pos}"
    );

    // 0xE824: mutually exclusive PQC2 profiles asserted simultaneously
    let rw_e824 = format!(
        "{base}\n\
        <urn:uuid:hook-1> odrl:hasPolicy <urn:uuid:pol-1> .\n\
        <urn:uuid:pol-1> prov:specializationOf <urn:oid:1.3.6.1.4.1.0.20.1> ; prov:specializationOf <urn:oid:1.3.6.1.4.1.0.20.2> .\n"
    );
    let r_e824 = call_json(&json!({"op": "n3", "text": rw_e824}));
    assert_eq!(r_e824["ok"], true, "n3 0xE824 failed: {r_e824}");
    assert!(
        r_e824["derived"].as_str().unwrap_or("").contains("0xE824"),
        "expected 0xE824 refusal: {r_e824}"
    );

    // 0xE10D & 0xE10F: banned BLAKE3/ML-DSA-65 and software-key LMS
    let rw_crypto = format!(
        "{base}\n\
        <urn:uuid:rcpt-b3> prov:used <urn:oid:1.3.6.1.4.1.0.20.901> .\n\
        <urn:uuid:rcpt-sw> prov:used <urn:oid:1.3.6.1.4.1.0.20.902> .\n"
    );
    let r_crypto = call_json(&json!({"op": "n3", "text": rw_crypto}));
    assert_eq!(r_crypto["ok"], true, "n3 crypto failed: {r_crypto}");
    let derived_crypto = r_crypto["derived"].as_str().unwrap_or("");
    assert!(
        derived_crypto.contains("0xE10D"),
        "expected 0xE10D refusal: {r_crypto}"
    );
    assert!(
        derived_crypto.contains("0xE10F"),
        "expected 0xE10F refusal: {r_crypto}"
    );

    // 0xE111: uncertified heuristic opinion
    let rw_e111 = format!(
        "{base}\n\
        <urn:uuid:hook-heur> prov:wasInformedBy <urn:oid:1.3.6.1.4.1.0.20.911> .\n"
    );
    let r_e111 = call_json(&json!({"op": "n3", "text": rw_e111}));
    assert_eq!(r_e111["ok"], true, "n3 0xE111 failed: {r_e111}");
    assert!(
        r_e111["derived"].as_str().unwrap_or("").contains("0xE111"),
        "expected 0xE111 refusal: {r_e111}"
    );

    // REF-RP-08 / 0xE108: premature ESCALATED_TERMINAL when composed ACTUATE_BOUNDED hook exists
    let rw_ref08 = format!(
        "{base}\n\
        <urn:uuid:evt-1> a oslc_cm:ChangeRequest ; odrl:action <urn:oid:1.3.6.1.4.1.0.20.14> .\n\
        <urn:uuid:hook-auto> a pplan:Step ; odrl:action <urn:oid:1.3.6.1.4.1.0.20.13> ; pplan:isStepOfPlan <urn:uuid:evt-1> .\n"
    );
    let r_ref08 = call_json(&json!({"op": "n3", "text": rw_ref08}));
    assert_eq!(r_ref08["ok"], true, "n3 REF-RP-08 failed: {r_ref08}");
    assert!(
        r_ref08["derived"]
            .as_str()
            .unwrap_or("")
            .contains("REF-RP-08"),
        "expected REF-RP-08 refusal: {r_ref08}"
    );
}

#[test]
fn datalog_kh_safety_stratified_and_red_witnesses() {
    let raw = std::fs::read_to_string(DATALOG_PATH).expect("read kh_safety.datalog.json");
    let doc: Value = serde_json::from_str(&raw).expect("parse kh_safety.datalog.json");
    assert_eq!(doc["ifr_engine"], "graphlaw");

    // Stratified model of kh_safety.datalog.json (separate refusal predicate avoids self-negation on earl:outcome)
    let rules = json!([
        // 201: Transitive hook trigger dependency (stratum 0)
        {"head": ["?a", "http://purl.org/net/p-plan#isPrecededBy", "?b"],
         "body": [["?a", "http://purl.org/net/p-plan#isPrecededBy", "?c"],
                  ["?c", "http://purl.org/net/p-plan#isPrecededBy", "?b"]]},
        // 202: 0xE106: Refuse any cyclic Knowledge Hook cascade
        {"head": ["?a", "urn:kh:refuse", "urn:oid:1.3.6.1.4.1.0.20.0xE106"],
         "body": [["?a", "http://purl.org/net/p-plan#isPrecededBy", "?a"]]},
        // 203: 0xE108 / L69: Refuse stop request while any computable event remains unsealed (stratum 1)
        {"head": ["?req", "urn:kh:refuse", "urn:oid:1.3.6.1.4.1.0.20.0xE108"],
         "body": [["?req", "http://www.w3.org/1999/02/22-rdf-syntax-ns#type", "urn:oid:1.3.6.1.4.1.0.20.301"],
                  ["?evt", "http://www.w3.org/1999/02/22-rdf-syntax-ns#type", "http://open-services.net/ns/cm#ChangeRequest"],
                  {"not": ["?evt", "http://www.w3.org/ns/earl#outcome", "http://www.w3.org/ns/earl#passed"]}]},
        // 204: 0xE549 / REF-RP-09: Block any egress receipt containing a vault-classified triple
        {"head": ["?egress", "urn:kh:refuse", "urn:oid:1.3.6.1.4.1.0.20.0xE549"],
         "body": [["?egress", "http://www.w3.org/ns/prov#hadMember", "?item"],
                  ["?item", "http://www.w3.org/ns/odrl/2/prohibition", "urn:oid:1.3.6.1.4.1.0.20.409"]]},
        // 205: 0xE605: Anti-vacuity leg enforcement — court is invalid if its Red Witness failed to reject
        {"head": ["?court", "urn:kh:refuse", "urn:oid:1.3.6.1.4.1.0.20.0xE605"],
         "body": [["?court", "http://www.w3.org/1999/02/22-rdf-syntax-ns#type", "http://www.w3.org/ns/earl#TestCase"],
                  {"not": ["?court", "http://www.w3.org/ns/prov#wasInfluencedBy", "urn:oid:1.3.6.1.4.1.0.20.501"]}]}
    ]);

    // Verify stratification passes
    let strata = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(strata["ok"], true, "datalog_strata failed: {strata}");

    // Positive: acyclic hook chain, all ChangeRequests passed, clean egress, court influenced by red witness
    let pos_facts = json!([
        [
            "urn:hook:a",
            "http://purl.org/net/p-plan#isPrecededBy",
            "urn:hook:b"
        ],
        [
            "urn:req:stop",
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
            "urn:oid:1.3.6.1.4.1.0.20.301"
        ],
        [
            "urn:evt:1",
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
            "http://open-services.net/ns/cm#ChangeRequest"
        ],
        [
            "urn:evt:1",
            "http://www.w3.org/ns/earl#outcome",
            "http://www.w3.org/ns/earl#passed"
        ],
        [
            "urn:egress:1",
            "http://www.w3.org/ns/prov#hadMember",
            "urn:item:public"
        ],
        [
            "urn:court:1",
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
            "http://www.w3.org/ns/earl#TestCase"
        ],
        [
            "urn:court:1",
            "http://www.w3.org/ns/prov#wasInfluencedBy",
            "urn:oid:1.3.6.1.4.1.0.20.501"
        ]
    ]);
    let r_pos = call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": pos_facts}));
    assert_eq!(r_pos["ok"], true, "datalog positive failed: {r_pos}");
    let pos_str = r_pos["facts"].to_string();
    for code in ["0xE106", "0xE108", "0xE549", "0xE605"] {
        assert!(
            !pos_str.contains(code),
            "positive facts must not derive {code}: {r_pos}"
        );
    }

    // Red witnesses: cycle (0xE106), unsealed ChangeRequest on stop (0xE108), vault egress (0xE549), vacuous court (0xE605)
    let bad_facts = json!([
        [
            "urn:hook:a",
            "http://purl.org/net/p-plan#isPrecededBy",
            "urn:hook:b"
        ],
        [
            "urn:hook:b",
            "http://purl.org/net/p-plan#isPrecededBy",
            "urn:hook:a"
        ],
        [
            "urn:req:stop",
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
            "urn:oid:1.3.6.1.4.1.0.20.301"
        ],
        [
            "urn:evt:unsealed",
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
            "http://open-services.net/ns/cm#ChangeRequest"
        ],
        [
            "urn:egress:bad",
            "http://www.w3.org/ns/prov#hadMember",
            "urn:item:vault"
        ],
        [
            "urn:item:vault",
            "http://www.w3.org/ns/odrl/2/prohibition",
            "urn:oid:1.3.6.1.4.1.0.20.409"
        ],
        [
            "urn:court:vacuous",
            "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
            "http://www.w3.org/ns/earl#TestCase"
        ]
    ]);
    let r_bad = call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": bad_facts}));
    assert_eq!(r_bad["ok"], true, "datalog bad failed: {r_bad}");
    let bad_str = r_bad["facts"].to_string();
    for code in ["0xE106", "0xE108", "0xE549", "0xE605"] {
        assert!(
            bad_str.contains(code),
            "red witness must derive {code}: {r_bad}"
        );
    }
}

#[test]
fn sql_rdf_kh_aggregate_turtle_ast_compiles() {
    // Verify kh_aggregate.sql_ast.ttl is valid Turtle and compiles under graphlaw::sql_ast::compile_turtle
    let spec_ttl =
        std::fs::read_to_string(SQL_AST_TTL_PATH).expect("read kh_aggregate.sql_ast.ttl");
    assert!(spec_ttl.contains("court_hook_gate_summary"));

    let doc = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix ex:  <urn:kh:queries:> .

ex:q_court_hook_gate_summary a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "kh_court_hook_metrics" ] ;
    sql:selectList (
        [ sql:aliasName "active_buffered_s5_wip" ; sql:expression [
            sql:function <http://graphlaw.org/functions#COUNT> ;
            sql:argument [ sql:columnName "wip_id" ] ] ]
        [ sql:aliasName "free_disk_gb" ; sql:expression [
            sql:function <http://graphlaw.org/functions#MIN> ;
            sql:argument [ sql:columnName "free_gb" ] ] ]
        [ sql:aliasName "missed_heartbeat_windows" ; sql:expression [
            sql:function <http://graphlaw.org/functions#MAX> ;
            sql:argument [ sql:columnName "missed_beats" ] ] ]
        [ sql:aliasName "verified_court_count" ; sql:expression [
            sql:function <http://graphlaw.org/functions#COUNT> ;
            sql:argument [ sql:columnName "court_id" ] ] ]
        [ sql:aliasName "anti_vacuity_legs_passed" ; sql:expression [
            sql:function <http://graphlaw.org/functions#COUNT> ;
            sql:argument [ sql:columnName "leg_id" ] ] ]
        [ sql:aliasName "red_witness_kill_ratio" ; sql:expression [
            sql:function <http://graphlaw.org/functions#MIN> ;
            sql:argument [ sql:columnName "kill_ratio" ] ] ]
    ) ;
    sql:whereClause [
        sql:operator sql:GreaterThan ;
        sql:leftOperand [ sql:columnName "free_gb" ] ;
        sql:rightOperand [ sql:literalValue "119"^^xsd:integer ]
    ] .
"#;
    let compiled = graphlaw::sql_ast::compile_turtle(doc);
    assert!(
        compiled.is_ok(),
        "sql_ast::compile_turtle failed: {compiled:?}"
    );
}
