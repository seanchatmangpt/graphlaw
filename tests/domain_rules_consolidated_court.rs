// SPDX-FileCopyrightText: 2026 Sean Chatman <sean@graphlaw.org>
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Consolidated domain rules courts:
//! - `acrd_0001_rules`: ACRD-0001 SHACL, N3, stratified Datalog, and SQL-in-RDF AST checks
//! - `autonomic_closure_court`: GENESIS.ttl (Slots 1-11) x GALL.ttl (C0-C7) cybernetic closure court
//! - `dfcm_divergence`: DfCM divergence-register court (docs/dfcm-surface-law.md section 4)

#[cfg(feature = "abi")]
mod acrd_0001_rules {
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
        let r_pos =
            call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": pos_facts}));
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
        let r_bad =
            call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": bad_facts}));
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
}

#[cfg(feature = "abi")]
mod autonomic_closure_court {
    //! Autonomic Cybernetic Closure Court: GENESIS.ttl (Slots 1-11) x GALL.ttl (C0-C7).
    //!
    //! Real-binary verification over:
    //! 1. `ontologies/autonomic_closure_bridge.ttl` (public ontologies only, zero dcterms/DCAT/99999,
    //!    RDFC-1.0 SHA-512 `ni:///sha-512;` canonical digest);
    //! 2. `rules/autonomic_closure_court.dl` transcribed 1:1 into `graphlaw::abi::call_json`
    //!    (`datalog_strata` + `datalog_evidence`), with Green Witness (`WAVE_SEALED_PASS`) and
    //!    7 anti-vacuity Red Witnesses (`0xE620`, `0xE871`, `0xE840`, `0xE812`, `0xE861`, `0xE80B`, `0xE550`).

    use graphlaw::abi::call_json;
    use graphlaw::canon::try_canonicalize_sha512;
    use graphlaw::dialect::Dialect;
    use graphlaw::law::LawState;
    use serde_json::{Value, json};

    const BRIDGE_TTL: &str = "ontologies/autonomic_closure_bridge.ttl";
    const COURT_DL: &str = "rules/autonomic_closure_court.dl";

    const ROOT: &str = "urn:oid:1.3.6.1.4.1.0.20.8.0";

    fn rule(head: Value, body: Vec<Value>) -> Value {
        json!({"head": head, "body": body})
    }

    fn pos(s: &str, p: &str, o: &str) -> Value {
        json!([s, p, o])
    }

    fn neg(s: &str, p: &str, o: &str) -> Value {
        json!({"not": [s, p, o]})
    }

    fn closure_rules() -> Vec<Value> {
        vec![
            // Stratum 0: positive closure facts
            rule(
                pos("?s", "slot_closed", "\"yes\""),
                vec![pos("?s", "genesis_slot_status", "\"earl:passed\"")],
            ),
            rule(
                pos("?r", "rung_closed", "\"yes\""),
                vec![
                    pos("?r", "gall_rung_legs_7", "\"true\""),
                    pos("?r", "gall_rung_red_witness", "\"true\""),
                    pos("?r", "gall_rung_transitive_ok", "\"true\""),
                ],
            ),
            rule(
                pos("?h", "a2a_closed", "\"yes\""),
                vec![
                    pos("?h", "ash_a2a_earl", "\"earl:passed\""),
                    pos("?h", "ash_a2a_strict_boot", "\"true\""),
                ],
            ),
            rule(
                pos("?g", "gap_closed", "\"yes\""),
                vec![pos("?g", "gap_closure_status", "\"CLOSED_SEALED\"")],
            ),
            // Stratum 1: fail-closed blockers (stratified negation)
            rule(
                pos("?s", "open_blocker", "\"0xE620\""),
                vec![
                    pos(ROOT, "required_slot", "?s"),
                    neg("?s", "slot_closed", "\"yes\""),
                ],
            ),
            rule(
                pos("?r", "open_blocker", "\"0xE871\""),
                vec![
                    pos(ROOT, "required_rung", "?r"),
                    neg("?r", "rung_closed", "\"yes\""),
                ],
            ),
            rule(
                pos("?h", "open_blocker", "\"0xE840\""),
                vec![
                    pos(ROOT, "required_a2a_hex", "?h"),
                    neg("?h", "a2a_closed", "\"yes\""),
                ],
            ),
            rule(
                pos("?g", "open_blocker", "\"0xE812\""),
                vec![
                    pos(ROOT, "required_gap", "?g"),
                    neg("?g", "gap_closed", "\"yes\""),
                ],
            ),
            rule(
                pos("?p", "open_blocker", "\"0xE861\""),
                vec![pos("?p", "unanchored_script", "\"false\"")],
            ),
            rule(
                pos("\"AUTONOMOUS_HARDENING\"", "open_blocker", "\"0xE80B\""),
                vec![pos(
                    "\"AUTONOMOUS_HARDENING\"",
                    "plane_policy_verdict",
                    "\"WAIT_FOR_HUMAN\"",
                )],
            ),
            rule(
                pos("\"PRODUCTION_SEAL\"", "open_blocker", "\"0xE550\""),
                vec![
                    pos("\"PRODUCTION_SEAL\"", "weekend_pt_event", "\"true\""),
                    neg("\"PRODUCTION_SEAL\"", "weekend_pt_verdict", "\"0xE550\""),
                ],
            ),
            rule(
                pos(ROOT, "has_open_blocker", "\"yes\""),
                vec![pos("?x", "open_blocker", "?code")],
            ),
            // Stratum 2: final cybernetic closure seal
            rule(
                pos(ROOT, "autonomic_foundry_sealed", "\"WAVE_SEALED_PASS\""),
                vec![
                    pos(ROOT, "closure_root", "\"yes\""),
                    neg(ROOT, "has_open_blocker", "\"yes\""),
                ],
            ),
        ]
    }

    fn green_edb() -> Vec<Value> {
        let mut facts = vec![
            pos(ROOT, "closure_root", "\"yes\""),
            pos("\"PRODUCTION_SEAL\"", "weekend_pt_event", "\"true\""),
            pos("\"PRODUCTION_SEAL\"", "weekend_pt_verdict", "\"0xE550\""),
        ];
        for slot in 1..=11 {
            let s = format!("\"slot:{slot}\"");
            facts.push(pos(ROOT, "required_slot", &s));
            facts.push(pos(&s, "genesis_slot_status", "\"earl:passed\""));
        }
        for rung in ["C0", "C1", "C2", "C3", "C4", "C5", "C6", "C7"] {
            let r = format!("\"{rung}\"");
            facts.push(pos(ROOT, "required_rung", &r));
            facts.push(pos(&r, "gall_rung_legs_7", "\"true\""));
            facts.push(pos(&r, "gall_rung_red_witness", "\"true\""));
            facts.push(pos(&r, "gall_rung_transitive_ok", "\"true\""));
        }
        for hex in ["0xE840", "0xE843", "0xE844", "0xE847"] {
            let h = format!("\"{hex}\"");
            facts.push(pos(ROOT, "required_a2a_hex", &h));
            facts.push(pos(&h, "ash_a2a_earl", "\"earl:passed\""));
            facts.push(pos(&h, "ash_a2a_strict_boot", "\"true\""));
        }
        for gap in ["G1", "G2", "G3", "G4", "G5", "G6", "G7", "CH-01"] {
            let g = format!("\"{gap}\"");
            facts.push(pos(ROOT, "required_gap", &g));
            facts.push(pos(&g, "gap_closure_status", "\"CLOSED_SEALED\""));
        }
        facts
    }

    fn eval_closure(facts: Vec<Value>) -> Value {
        let resp = call_json(&json!({
            "op": "datalog_evidence",
            "rules": closure_rules(),
            "facts": facts,
            "completeness": "complete",
        }));
        assert_eq!(resp["ok"], true, "datalog_evidence failed: {resp}");
        assert_eq!(resp["outcome"], "complete", "{resp}");
        resp
    }

    fn is_sealed(resp: &Value) -> bool {
        resp["facts"].as_array().unwrap().iter().any(|f| {
            f[1].as_str() == Some("autonomic_foundry_sealed")
                && f[2].as_str() == Some("\"WAVE_SEALED_PASS\"")
        })
    }

    fn has_blocker(resp: &Value, hex: &str) -> bool {
        let want = format!("\"{hex}\"");
        resp["facts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f[1].as_str() == Some("open_blocker") && f[2].as_str() == Some(want.as_str()))
    }

    #[test]
    fn bridge_ttl_hygiene_and_rdfc10_sha512_seal() {
        let ttl = std::fs::read_to_string(BRIDGE_TTL).expect("read autonomic_closure_bridge.ttl");
        let lower = ttl.to_lowercase();
        assert!(
            !lower.contains("dcterms:"),
            "Epoch 2 zero-dcterms law violated"
        );
        assert!(!lower.contains("dcat:"), "DCAT=false law violated");
        assert!(
            !lower.contains("99999"),
            "Option A OID root 1.3.6.1.4.1.0.20.* violated"
        );
        assert!(!lower.contains("blake3"), "Zero BLAKE3 law violated");

        let state =
            LawState::parse(ttl.as_bytes(), Dialect::Turtle, None).expect("parse bridge Turtle");
        let (_canon, ni) =
            try_canonicalize_sha512(state.dataset()).expect("RDFC-1.0 SHA-512 canon");
        assert!(
            ni.starts_with("ni:///sha-512;"),
            "must be RFC 6920 ni:///sha-512; URI: {ni}"
        );
        assert_eq!(
            ni.len(),
            "ni:///sha-512;".len() + 86,
            "must be 86-char unpadded Base64url: {ni}"
        );

        let dl = std::fs::read_to_string(COURT_DL).expect("read autonomic_closure_court.dl");
        for sym in [
            "slot_closed",
            "rung_closed",
            "a2a_closed",
            "gap_closed",
            "open_blocker",
            "autonomic_foundry_sealed",
        ] {
            assert!(dl.contains(sym), ".dl missing {sym}");
        }
    }

    #[test]
    fn closure_program_is_stratified() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": closure_rules()}));
        assert_eq!(r["ok"], true, "stratification failed: {r}");
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(
            max >= 2,
            "expected >= 2 strata (blockers + seal), got {max}"
        );
    }

    #[test]
    fn green_witness_and_seven_red_witnesses() {
        // Green Witness: all closed -> WAVE_SEALED_PASS
        let green = eval_closure(green_edb());
        assert!(
            is_sealed(&green),
            "Green Witness must seal WAVE_SEALED_PASS: {green}"
        );

        // RW-1 (0xE620): drop Slot 7 earl:passed
        let mut f1 = green_edb();
        f1.retain(|x| !(x[0] == "\"slot:7\"" && x[1] == "genesis_slot_status"));
        let r1 = eval_closure(f1);
        assert!(
            !is_sealed(&r1) && has_blocker(&r1, "0xE620"),
            "RW-1 0xE620 vacuous: {r1}"
        );

        // RW-2 (0xE871): drop GALL C4 red witness
        let mut f2 = green_edb();
        f2.retain(|x| !(x[0] == "\"C4\"" && x[1] == "gall_rung_red_witness"));
        let r2 = eval_closure(f2);
        assert!(
            !is_sealed(&r2) && has_blocker(&r2, "0xE871"),
            "RW-2 0xE871 vacuous: {r2}"
        );

        // RW-3 (0xE840): drop ash_a2a 0xE847 strict boot
        let mut f3 = green_edb();
        f3.retain(|x| !(x[0] == "\"0xE847\"" && x[1] == "ash_a2a_strict_boot"));
        let r3 = eval_closure(f3);
        assert!(
            !is_sealed(&r3) && has_blocker(&r3, "0xE840"),
            "RW-3 0xE840 vacuous: {r3}"
        );

        // RW-4 (0xE812): drop tracked gap G7 closure
        let mut f4 = green_edb();
        f4.retain(|x| !(x[0] == "\"G7\"" && x[1] == "gap_closure_status"));
        let r4 = eval_closure(f4);
        assert!(
            !is_sealed(&r4) && has_blocker(&r4, "0xE812"),
            "RW-4 0xE812 vacuous: {r4}"
        );

        // RW-5 (0xE861): inject unanchored non-GALL script
        let mut f5 = green_edb();
        f5.push(pos("\"bin/rogue.py\"", "unanchored_script", "\"false\""));
        let r5 = eval_closure(f5);
        assert!(
            !is_sealed(&r5) && has_blocker(&r5, "0xE861"),
            "RW-5 0xE861 vacuous: {r5}"
        );

        // RW-6 (0xE80B): AUTONOMOUS_HARDENING emits WAIT_FOR_HUMAN
        let mut f6 = green_edb();
        f6.push(pos(
            "\"AUTONOMOUS_HARDENING\"",
            "plane_policy_verdict",
            "\"WAIT_FOR_HUMAN\"",
        ));
        let r6 = eval_closure(f6);
        assert!(
            !is_sealed(&r6) && has_blocker(&r6, "0xE80B"),
            "RW-6 0xE80B vacuous: {r6}"
        );

        // RW-7 (0xE550): PRODUCTION_SEAL weekend PT bypass (no 0xE550 refusal)
        let mut f7 = green_edb();
        f7.retain(|x| !(x[0] == "\"PRODUCTION_SEAL\"" && x[1] == "weekend_pt_verdict"));
        let r7 = eval_closure(f7);
        assert!(
            !is_sealed(&r7) && has_blocker(&r7, "0xE550"),
            "RW-7 0xE550 vacuous: {r7}"
        );
    }
}

mod dfcm_divergence {
    //! DfCM divergence-register court (docs/dfcm-surface-law.md section 4).
    //!
    //! The register `ontologies/dfcm-divergences.ttl` must (a) parse with graphlaw's real
    //! Turtle parser, (b) carry every required field per row, (c) use only the closed class
    //! set with unique ids, (d) cover EX-01..EX-07 of the exclusions doc, and (e) never
    //! collide with a real ABI op name (an excluded surface must not be exposed).
    //! A planted-violation control proves the validator refuses bad registers.

    use graphlaw::dialect::{Dialect, parse_rdf};
    use graphlaw::registry::op_names;
    use std::collections::BTreeSet;

    const REGISTER: &str = include_str!("../ontologies/dfcm-divergences.ttl");
    const CLASSES: &[&str] = &[
        "plumbing",
        "ambient-authority",
        "digest-breaking",
        "unverified-target",
    ];
    const REQUIRED: &[&str] = &["id", "surface", "class", "reason", "closeCondition"];

    #[derive(Debug, Default)]
    struct Row {
        fields: Vec<(String, String)>,
    }

    impl Row {
        fn get(&self, k: &str) -> Vec<&str> {
            self.fields
                .iter()
                .filter(|(f, _)| f == k)
                .map(|(_, v)| v.as_str())
                .collect()
        }
    }

    /// Reads the one-property-per-line layout; a row starts at `dfcm:EX-.. a dfcm:Divergence`.
    fn rows(src: &str) -> Vec<Row> {
        let mut out: Vec<Row> = Vec::new();
        for line in src.lines() {
            let t = line.trim();
            if t.starts_with("dfcm:") && t.contains(" a dfcm:Divergence") {
                out.push(Row::default());
            } else if let (Some(rest), Some(row)) = (t.strip_prefix("dfcm:"), out.last_mut())
                && let Some((key, val)) = rest.split_once(' ')
            {
                let v = val.trim().trim_end_matches(['.', ';']).trim();
                if let Some(s) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                    row.fields.push((key.to_string(), s.to_string()));
                }
            }
        }
        out
    }

    /// Returns every violation found; empty means the register is lawful.
    fn violations(src: &str, ops: &[&str]) -> Vec<String> {
        let mut v = Vec::new();
        if let Err(r) = parse_rdf(src.as_bytes(), Dialect::Turtle, None) {
            v.push(format!("register does not parse: {r:?}"));
            return v;
        }
        let rs = rows(src);
        let mut ids = BTreeSet::new();
        for (i, r) in rs.iter().enumerate() {
            for f in REQUIRED {
                let vals = r.get(f);
                if vals.len() != 1 || vals[0].trim().is_empty() {
                    v.push(format!("row {i}: field {f} missing, empty or repeated"));
                }
            }
            if let Some(c) = r.get("class").first()
                && !CLASSES.contains(c)
            {
                v.push(format!("row {i}: class {c:?} outside closed set"));
            }
            if let Some(id) = r.get("id").first()
                && !ids.insert(id.to_string())
            {
                v.push(format!("duplicate id {id}"));
            }
            for b in r.get("blockedOp") {
                if ops.contains(&b) {
                    v.push(format!(
                        "row {i}: excluded surface {b:?} is exposed as an ABI op"
                    ));
                }
            }
        }
        v
    }

    #[test]
    fn register_is_lawful_against_real_registry() {
        let ops = op_names();
        let v = violations(REGISTER, &ops);
        assert!(v.is_empty(), "violations: {v:#?}");
    }

    #[test]
    fn register_covers_every_exclusion_in_the_doc() {
        let ids: BTreeSet<String> = rows(REGISTER)
            .iter()
            .filter_map(|r| r.get("id").first().map(|s| s.to_string()))
            .collect();
        let want: BTreeSet<String> = (1..=7).map(|n| format!("EX-{n:02}")).collect();
        assert_eq!(ids, want);
    }

    #[test]
    fn every_abi_op_is_wired_with_a_unique_nonempty_name() {
        let ops = op_names();
        let set: BTreeSet<&str> = ops.iter().copied().collect();
        assert!(!ops.is_empty());
        assert_eq!(set.len(), ops.len(), "duplicate op names");
        assert!(ops.iter().all(|o| !o.trim().is_empty()));
    }

    #[test]
    fn planted_violations_are_refused() {
        let ops = op_names();
        // Missing field.
        let missing = REGISTER.replacen("    dfcm:reason ", "    dfcm:why ", 1);
        assert!(
            violations(&missing, &ops)
                .iter()
                .any(|m| m.contains("reason"))
        );
        // Class outside the closed set.
        let bad_class = REGISTER.replacen("\"plumbing\"", "\"vibes\"", 1);
        assert!(
            violations(&bad_class, &ops)
                .iter()
                .any(|m| m.contains("closed set"))
        );
        // Duplicate id.
        let dup = REGISTER.replacen("\"EX-02\"", "\"EX-01\"", 1);
        assert!(
            violations(&dup, &ops)
                .iter()
                .any(|m| m.contains("duplicate id"))
        );
        // Excluded surface exposed as a real op.
        let real = ops[0];
        let exposed = REGISTER.replacen("\"hash\"", &format!("\"{real}\""), 1);
        assert!(
            violations(&exposed, &ops)
                .iter()
                .any(|m| m.contains("exposed as an ABI op"))
        );
        // Unparseable Turtle.
        let broken = format!("{REGISTER}\ndfcm:EX-99 a dfcm:Divergence ; dfcm:id");
        assert!(
            violations(&broken, &ops)
                .iter()
                .any(|m| m.contains("does not parse"))
        );
    }
}
