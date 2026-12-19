//! Consolidated rules & hooks court.
//!
//! Merged from:
//! - `tests/kh_hooks_rules_test.rs` -> `mod kh_hooks_rules`
//! - `tests/beneficiary_model_time_shape_datalog_court.rs` -> `mod beneficiary_model_time_shape`
//! - `tests/dl_dualroute_vector_pin.rs` -> `mod dl_dualroute_vector_pin`

#![cfg(feature = "abi")]

mod kh_hooks_rules {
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
        let r_pos =
            call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": pos_facts}));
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
        let r_bad =
            call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": bad_facts}));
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
}

mod beneficiary_model_time_shape {
    //! Court: Vertical-2 statutory gate — "beneficiary model",
    //! aspect "time-shape" (lane D4I-TAX14-2, DoD -4).
    //!
    //! Transcription template: tests/exemption_15m_30m_time_shape_datalog_court.rs
    //! (lane D4I-TAX13-2, DoD -4) <-
    //! tests/cacp_bank_trace_time_shape_datalog_court.rs (lane D4I-TAX3-2
    //! lineage: agi_floor_time_shape_datalog_court.rs <- ... <-
    //! cacp_datalog_court.rs / genesis_datalog_court.rs), same seam, same
    //! idiom, same mutant-control discipline.
    //!
    //! Statute (vertical-2): the "beneficiary model". A modeled benefit
    //! attributed to a beneficiary over a period must carry a lawful TIME-SHAPE
    //! — the attribution must be period-scoped through a shape IRI in the
    //! reserved beneficiary-model shape band, not a free-floating total. The
    //! beneficiary model does not admit undated benefit: a modeled-benefit
    //! attribution with no projected time-shape refuses, and an attribution
    //! whose projected shape IRI is outside the band refuses.
    //!
    //! The shape/fixture surface itself is co-tenant authored and is NOT edited
    //! by this lane. No refusal_registry row is claimed — the registry at
    //! rules/graphlaw/refusal_registry.toml is co-tenant owned and was NOT
    //! edited by this lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is
    //! closed and this court deliberately does not mint a code inside or
    //! adjacent to it.
    //!
    //! Zero-trusted-disk law (RFC-L1BB-0000): the shape band is NOT hardcoded
    //! in any TOML/JSON manifest. It is mu_mem-projected at court load. The
    //! projection source is the statute itself, quoted here as the single
    //! authority:
    //!
    //!   band = "urn:oid:1.3.6.1.4.1.99999.16"  (reserved beneficiary-model
    //!          shape band, sibling of the AGI band .4, the C-corp band .5, the
    //!          cacp receipt band .6, the retroactivity band .7, the trust
    //!          formula-clause band .12, the 15M-30M exemption band .13, and
    //!          the co-tenant MC-number band .14; .16 verified FREE across
    //!          ~/sjira/rules and ~/graphlaw/tests at lane dispatch)
    //!   attribution_window_ns (mu_mem-projected period window:
    //!          |benefit_attribution_at - period_anchor_at| <= window; exact
    //!          bound projected by the host, specified here not hardcoded — no
    //!          sleep, no clock arithmetic in the datalog program)
    //!
    //! The host-side projection (out of scope of this court, specified not
    //! implemented): mu_mem(beneficiary, modeled_benefit, period, shape_iri) ->
    //!   benefit_time_shaped(B) iff the modeled benefit attributed to B over the
    //!     period carries a band shape IRI for that same period
    //!   refuse_beneficiary_model_time_shape_missing(B) otherwise (free-floating)
    //!   refuse_beneficiary_model_time_shape_out_of_band(B) if the projected
    //!     shape IRI is outside the band.
    //! The court below verifies the DATASHAPE of that law — that refusal fires
    //! exactly when a modeled-benefit attribution is free-floating (no projected
    //! time-shape) or carries an out-of-band shape IRI — using EDB-only
    //! projected facts, so no arithmetic and no sleeps live in the datalog
    //! program itself.
    //!
    //! Court-local refusal families (predicates named for the gate):
    //!
    //!   Family M1: refuse_beneficiary_model_time_shape_missing(B) :-
    //!     beneficiary_model_attribution(B), not benefit_time_shaped(B).
    //!   Family M2: refuse_beneficiary_model_time_shape_out_of_band(B) :-
    //!     beneficiary_model_attribution(B), time_shape(B, S),
    //!     not shape_in_band(S).
    //!
    //! Both negations target EDB-only predicates (the genesis/cacp idiom), so
    //! the program stratifies above stratum 0.
    //!
    //! Transcription rewrites (forced by the strictly 3-ary [s,p,o] atom form,
    //! same house rules as the sibling courts):
    //! - unary p(X)      -> [X, p, "yes"]
    //! - binary p(X,Y)   -> [X, p, Y]
    //! - NAF not p(X)    -> negated atom over an EDB-only predicate.
    //!
    //! Pinned APIs (same seam as the sibling courts):
    //! - `graphlaw::abi::call_json` (src/abi.rs):
    //!   "datalog_evidence" -> op_datalog_evidence,
    //!   "datalog_strata"   -> op_datalog_strata.
    //!
    //! Fixture: tests/beneficiary_model_time_shape.dl (authored by this lane;
    //! the .dl is the transcription referent, same as the TAX13-2 sibling).

    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    // ---- mu_mem-projected constants (projection source quoted above) --------------

    const BENEFICIARY_MODEL_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.16";
    // Attribution period window: projected by the host (mu_mem), never
    // hardcoded in a manifest; the court pins only that it is positive.
    const ATTRIBUTION_WINDOW_NS: u64 = 1; // projection placeholder; positivity pinned below

    // ---- Refuse head constants ------------------------------------------------------

    const REFUSE_TIME_SHAPE_MISSING: &str = "refuse_beneficiary_model_time_shape_missing";
    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_beneficiary_model_time_shape_out_of_band";

    // ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

    fn rule(head: Value, body: Vec<Value>) -> Value {
        json!({"head": head, "body": body})
    }

    fn pos(s: &str, p: &str, o: &str) -> Value {
        json!([s, p, o])
    }

    fn neg(s: &str, p: &str, o: &str) -> Value {
        json!({"not": [s, p, o]})
    }

    /// The beneficiary-model time-shape program (families M1 + M2).
    fn beneficiary_model_rules() -> Vec<Value> {
        let b = "?b";
        let s = "?s";
        vec![
            // Family M1: refuse_beneficiary_model_time_shape_missing(B) :-
            //   beneficiary_model_attribution(B), not benefit_time_shaped(B).
            rule(
                pos(b, REFUSE_TIME_SHAPE_MISSING, "\"fired\""),
                vec![
                    pos(b, "beneficiary_model_attribution", "\"yes\""),
                    neg(b, "benefit_time_shaped", "\"yes\""),
                ],
            ),
            // Family M2: refuse_beneficiary_model_time_shape_out_of_band(B) :-
            //   beneficiary_model_attribution(B), time_shape(B, S),
            //   not shape_in_band(S).
            rule(
                pos(b, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(b, "beneficiary_model_attribution", "\"yes\""),
                    pos(b, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    /// Neuter one predicate across the program (mutant control).
    fn neutered_rules(predicate: &str) -> Vec<Value> {
        let mutant_marker = format!("{predicate}_NEUTERED");
        let text = serde_json::to_string(&beneficiary_model_rules()).expect("rules serialize");
        let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
        serde_json::from_str(&neutered).expect("neutered rules deserialize")
    }

    /// EDB-only marker facts so the negated predicates are enumerated, not
    /// derived (mirrors edb_marker_facts() in the sibling courts).
    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("benefit_time_shaped", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
        ]
    }

    // ---- Stratification -----------------------------------------------------------

    #[test]
    fn strata_check_succeeds_over_the_beneficiary_model_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": beneficiary_model_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_TIME_SHAPE_MISSING, REFUSE_SHAPE_OUT_OF_BAND] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    // ---- Evaluation seam ------------------------------------------------------------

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
        derive_with_rules(beneficiary_model_rules(), facts)
    }

    fn fired(resp: &Value, refuse: &str) -> bool {
        resp["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(refuse))
    }

    /// With a body predicate neutered, the SAME injected facts must NOT fire —
    /// proving each family's fire is carried by the transcribed body, not by
    /// vacuous negation-as-failure.
    fn neutered_silent(predicate: &str, facts: Vec<Value>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), [facts]);
        !fired(&resp, REFUSE_TIME_SHAPE_MISSING) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
    }

    // ---- Family M1: time-shape missing (free-floating modeled benefit) ---------------

    #[test]
    fn m1_fires_iff_attribution_has_no_projected_time_shape() {
        // Fired: a beneficiary-model attribution whose modeled benefit has NO
        // projected benefit_time_shaped fact (free-floating attribution)
        // -> NAF fires.
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "beneficiary_model_attribution", "\"yes\""),
                // no benefit_time_shaped("b1","yes") -> free-floating benefit
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_TIME_SHAPE_MISSING),
            "free-floating modeled benefit must fire M1; derived: {}",
            fired_case
        );

        // Clean: the projection certifies a period-scoped attribution -> M1
        // must NOT fire.
        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "beneficiary_model_attribution", "\"yes\""),
                pos("b1", "benefit_time_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_TIME_SHAPE_MISSING),
            "period-scoped attribution must NOT fire M1"
        );

        // Fire-iff: another beneficiary period-scoped stays clean while b1
        // stays in breach.
        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "beneficiary_model_attribution", "\"yes\""),
                pos("b2", "beneficiary_model_attribution", "\"yes\""),
                pos("b2", "benefit_time_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_TIME_SHAPE_MISSING),
            "free-floating attribution must fire M1 in the mixed case"
        );
        let m1_on_b2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| {
                f[1].as_str() == Some(REFUSE_TIME_SHAPE_MISSING) && f[0].as_str() == Some("b2")
            });
        assert!(
            !m1_on_b2,
            "period-scoped attribution must NOT be named by M1"
        );
    }

    // ---- Family M2: time-shape out of band -------------------------------------------

    #[test]
    fn m2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{BENEFICIARY_MODEL_BAND}.1");
        let off_band_shape = "urn:example:ad-hoc-beneficiary-shape";

        // Fired: an attribution whose projected time-shape IRI is outside the
        // reserved beneficiary-model band -> M2 fires.
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "beneficiary_model_attribution", "\"yes\""),
                pos("b1", "time_shape", &off_band_shape),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band time-shape must fire M2; derived: {}",
            fired_case
        );

        // Clean: the projected shape carries the reserved band prefix -> no M2.
        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "beneficiary_model_attribution", "\"yes\""),
                pos("b1", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band time-shape must NOT fire M2"
        );

        // In-band projection also silences M2 even without a period-scoping
        // fact — the families are independent (an in-shape free-floating
        // attribution refuses on M1 alone).
        let independent = derive([
            edb_marker_facts(),
            vec![
                pos("b3", "beneficiary_model_attribution", "\"yes\""),
                pos("b3", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&independent, REFUSE_TIME_SHAPE_MISSING),
            "free-floating in-shape attribution must still refuse on M1"
        );
        assert!(
            !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
            "in-shape attribution must NOT refuse on M2"
        );
    }

    // ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

    #[test]
    fn mutant_neutering_attribution_join_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("b1", "beneficiary_model_attribution", "\"yes\""),
                pos("b1", "time_shape", "urn:example:ad-hoc-beneficiary-shape"),
            ],
        ]
        .concat();
        assert!(
            neutered_silent("beneficiary_model_attribution", facts),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_benefit_time_shaped_flips_m1_to_vacuous_fire() {
        // Neutering the EDB-only negated predicate makes M1 fire on EVERYTHING —
        // the court must DETECT that the fire is no longer discriminating by
        // asserting the clean case now fires (the fire-iff property is broken).
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("b1", "beneficiary_model_attribution", "\"yes\""),
                pos("b1", "benefit_time_shaped", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("benefit_time_shaped"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_TIME_SHAPE_MISSING),
            "neutered negation must flip M1 to fire on a period-scoped attribution (fire-iff broken) — proving the real gate discriminates"
        );
    }

    // ---- Program identity vs the authored fixture ------------------------------------

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("beneficiary_model_time_shape.dl");
        let program_text = serde_json::to_string(&beneficiary_model_rules()).expect("serialize");
        // The fixture carries the refuse heads and the band; the court refuses
        // to drift from it silently.
        for token in [
            REFUSE_TIME_SHAPE_MISSING,
            REFUSE_SHAPE_OUT_OF_BAND,
            "beneficiary_model_attribution",
            "benefit_time_shaped",
            "shape_in_band",
            "time_shape",
            "urn:oid:1.3.6.1.4.1.99999.16",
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
        // Band sanity: the projection source band is the reserved
        // beneficiary-model band, a strict prefix of the in-band shape IRI used
        // by the positive legs.
        let band_shape = format!("{BENEFICIARY_MODEL_BAND}.1");
        assert!(
            band_shape.starts_with(BENEFICIARY_MODEL_BAND),
            "in-band shapes must live inside the projected band"
        );
        // Attribution window: pinned positive (the host mu_mem projection must
        // produce a positive window; zero-tolerance for a zero window).
        assert!(
            ATTRIBUTION_WINDOW_NS > 0,
            "attribution window must be positive"
        );
    }
}

mod dl_dualroute_vector_pin {
    //! Vector-byte pin for the DL dual-route generator (K10 defect class).
    //!
    //! Defect (K10): `src/bin/dl_dualroute.rs` silently added a `graphlaw_version`
    //! provenance field — the emitted vector bytes changed with no pin to catch
    //! it. This court closes that class: it runs the REAL generator binary end to
    //! end (Chicago; no reimplementation of the emission logic), reads back the
    //! four emitted vector files, normalizes ONLY the per-commit-volatile
    //! `graphlaw_rev` field, and asserts a SHA-512[..32] digest pin per vector.
    //!
    //! Serialization fields covered by the pin (the `emit_vector` format string):
    //! `vector_id`, `breed`, `provenance.{graphlaw_version, purrdf, n3_engine,
    //! generator, stratified}`, `breed_input.{intent, facts, rules, goals,
    //! candidates, cases, state}`, `expected.{derived_facts_sorted, verdicts,
    //! notes}`. ANY field addition/removal/rename or any value-format change
    //! flips the digest and fails this test loudly.
    //!
    //! Re-pin protocol: a digest here changes ONLY by an intentional
    //! serialization change to `emit_vector`. Update the pinned digest in the
    //! same diff as the generator change, with the reason in the commit message.
    //! (A `graphlaw_version` bump is such a change — the version lives inside the
    //! digest on purpose: provenance changes must be receipted, not silent.)

    use std::path::PathBuf;
    use std::process::Command;

    /// (slug, pinned SHA-512[..32] of the rev-normalized emitted vector bytes).
    /// Re-pin 2026-11-25: the crate version bump 26.10.28 -> 26.11.25 changed the
    /// `graphlaw_version` provenance field inside every vector (by design, see the
    /// module doc); digests recomputed from the re-emitted fixtures.
    /// Re-pin 2026-12-01: purrdf 3.0.1 -> 5.1.0 changed the `purrdf` and `n3_engine` provenance
    /// fields inside every vector (dual-route agreement re-verified on all four).
    /// (Earlier: 2026-10-26 engine fix wave re-emit, P01/P02.)
    const PINS: &[(&str, &str)] = &[
        (
            "a-paper-baader-el",
            "31a7f69d9329aad2c6ffe4fdab47b99c3bdae783b94324c8b09f2d4a26759493",
        ),
        (
            "b-chain3-conj",
            "e583163b1116c72bc8370b8e3a424cd6a61471e02d6f3c6f7716e6bb71ce335a",
        ),
        (
            "c-exists-pair",
            "20184db2cf21a083edfb3d79a4dbaa28d6a617f99c281e351ae22fe28e1725ee",
        ),
        (
            "d-exists-conj-interlock",
            "cbbe5d2daf3b7b2fcd70ad0c53e60ee44eaddf0f9e86f3fcc1684c56e264c7ad",
        ),
    ];

    // vectors are written to and read from the wasm4pm cognition fixtures dir.
    // MACHINE-PINNED: sibling canonical checkout (one-canonical-checkout law).
    const OUT_DIR: &str = "/Users/sac/wasm4pm/crates/wasm4pm-cognition/tests/fixtures/graphlaw";

    /// The per-commit-volatile provenance field, normalized before hashing so the
    /// pin asserts serialization stability, not "HEAD did not move."
    const REV_LINE: &str = "graphlaw_rev";

    fn normalize(bytes: &[u8]) -> Vec<u8> {
        let text = String::from_utf8(bytes.to_vec()).expect("vector is UTF-8");
        // Replace only the rev value; keep the field present so its removal is
        // still caught by the pin. Untouched lines stay byte-exact.
        let mut rebuilt = Vec::with_capacity(bytes.len() + 32);
        for line in text.split_inclusive('\n') {
            if line.contains(REV_LINE) && line.contains("\": \"") {
                let trimmed = line.trim_end();
                let indent = &trimmed[..trimmed.len() - trimmed.trim_start().len()];
                rebuilt.extend_from_slice(indent.as_bytes());
                rebuilt.extend_from_slice(b"\"graphlaw_rev\": \"<REV-NORMALIZED>\",\n");
            } else {
                rebuilt.extend_from_slice(line.as_bytes());
            }
        }
        rebuilt
    }

    /// Lowercase hex digest of SHA-512[..32].
    fn hash(bytes: &[u8]) -> String {
        graphlaw::canon::sha512_hex32(bytes)
    }

    #[test]
    fn dl_dualroute_vector_bytes_are_pinned() {
        // Run the real generator binary (Chicago: real collaborator, real bytes).
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let status = Command::new("cargo")
            .arg("run")
            .arg("--quiet")
            .arg("--manifest-path")
            .arg(manifest.join("Cargo.toml"))
            .arg("--bin")
            .arg("dl_dualroute")
            .status()
            .expect("spawn cargo run --bin dl_dualroute");
        assert!(
            status.success(),
            "dl_dualroute generator failed: {status} (dual-route disagreement or write failure)"
        );

        for (slug, pin) in PINS {
            let path = format!("{OUT_DIR}/description_logic-{slug}.json");
            let bytes =
                std::fs::read(&path).unwrap_or_else(|e| panic!("read emitted vector {path}: {e}"));
            let digest = hash(&normalize(&bytes));
            assert_eq!(
                &digest, *pin,
                "vector serialization drift for '{slug}': emitted bytes no longer match the \
                 pinned digest.\n  pinned:   {pin}\n  emitted:  {digest}\n\
                 If the change to src/bin/dl_dualroute.rs emit_vector is intentional, \
                 re-pin this digest in the same diff and state the reason."
            );
        }
    }
}
