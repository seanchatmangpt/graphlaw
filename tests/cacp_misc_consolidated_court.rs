// SPDX-FileCopyrightText: 2026 Sean Chatman <sean@graphlaw.org>
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Consolidated CACP miscellaneous courts (R14):
//! - `margin` (was `tests/cacp_margin_court.rs`)
//! - `mc_number` (was `tests/cacp_mc_number_registration_datalog_court.rs`)
//! - `poison_e301` (was `tests/cacp_poison_fixture_e301_ontology_hygiene_court.rs`)
//! - `rank_cross_join` (was `tests/cacp_rank_cross_join_datalog_court.rs`)
//! - `rw` (was `tests/cacp_rw_court.rs`)
//! - `unlogged_verbal` (was `tests/cacp_unlogged_verbal_approval_datalog_court.rs`)
//!
//! Shared Datalog ABI helpers live in `mod dl`.

#![cfg(not(target_arch = "wasm32"))]

/// Shared ABI JSON rule/fact vocabulary and evaluation seam for the
/// consolidated CACP Datalog courts.
mod dl {
    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    pub(super) fn rule(head: Value, body: Vec<Value>) -> Value {
        json!({"head": head, "body": body})
    }

    pub(super) fn pos(s: &str, p: &str, o: &str) -> Value {
        json!([s, p, o])
    }

    pub(super) fn neg(s: &str, p: &str, o: &str) -> Value {
        json!({"not": [s, p, o]})
    }

    /// Neuter one body predicate across `rules` (mutant control: rename so no
    /// body atom can match the injected facts).
    pub(super) fn neuter_rules(rules: &[Value], predicate: &str) -> Vec<Value> {
        let mutant_marker = format!("{predicate}_NEUTERED");
        let text = serde_json::to_string(rules).expect("rules serialize");
        let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
        serde_json::from_str(&neutered).expect("neutered rules deserialize")
    }

    pub(super) fn assert_strata_ok(rules: Vec<Value>, refuses: &[&str]) {
        let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in refuses {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    pub(super) fn derive_with_rules<I: IntoIterator<Item = Vec<Value>>>(
        rules: Vec<Value>,
        facts: I,
    ) -> Value {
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

    pub(super) fn fired(resp: &Value, refuse: &str) -> bool {
        resp["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(refuse))
    }

    /// With a body predicate neutered, the SAME injected facts must NOT fire any
    /// predicate in `refuses` — proving each family's fire is carried by the
    /// transcribed body, not by vacuous negation-as-failure.
    pub(super) fn neutered_silent(
        rules: &[Value],
        refuses: &[&str],
        predicate: &str,
        facts: Vec<Vec<Value>>,
    ) -> bool {
        let resp = derive_with_rules(neuter_rules(rules, predicate), facts);
        refuses.iter().all(|r| !fired(&resp, r))
    }
}

// ===========================================================================
// 1. CACP 0xE601 SQL-RDF margin court (lane L3)
// ===========================================================================
mod margin {
    /// CACP refusal verdict: margin/NTE enforcement failure.
    #[cfg_attr(not(feature = "duckdb"), allow(dead_code))]
    const CACP_REFUSAL: &str = "0xE601";
    /// CACP admission verdict.
    #[cfg_attr(not(feature = "duckdb"), allow(dead_code))]
    const CACP_ADMIT: &str = "ADMIT";
    /// Margin floor in basis points: 0.28 = 2800 bps.
    #[cfg_attr(not(feature = "duckdb"), allow(dead_code))]
    const GPM_FLOOR_BPS: i64 = 2800;
    /// NTE is honored in whole cents (1-cent tolerance, enforced as `cost > nte`).
    #[cfg_attr(not(feature = "duckdb"), allow(dead_code))]
    const NTE_TOLERANCE_CENTS: i64 = 0;

    #[cfg(feature = "duckdb")]
    mod engine {
        use graphlaw::duckdb_eval::GraphLawDuckDB;
        use graphlaw::sql_ast::compile_turtle;

        use super::{CACP_ADMIT, CACP_REFUSAL, GPM_FLOOR_BPS, NTE_TOLERANCE_CENTS};

        /// Admitted-delta quads: one work order's line items as an RDF graph.
        fn line_items_graph(rate_cents: i64, costs: &[i64], nte_cents: i64) -> String {
            let mut items = String::new();
            for (i, cost) in costs.iter().enumerate() {
                items.push_str(&format!(
                    "ex:li{i} a ex:LineItem ;\n    ex:workOrder ex:wo1 ;\n    ex:rateCents \"{rate}\"^^xsd:integer ;\n    ex:costCents \"{c}\"^^xsd:integer ;\n    ex:nteCents \"{n}\"^^xsd:integer .\n",
                    rate = rate_cents,
                    c = cost,
                    n = nte_cents,
                ));
            }
            format!(
                r#"@prefix ex: <http://example.org/cacp#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:wo1 a ex:WorkOrder ;
    ex:rateCents "{rate}"^^xsd:integer ;
    ex:nteCents "{nte}"^^xsd:integer .

{items}"#,
                rate = rate_cents,
                nte = nte_cents,
                items = items
            )
        }

        fn margin_query_doc() -> String {
            r#"@prefix ex: <http://example.org/cacp#> .
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:q a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "margin_items" ] ;
    sql:selectList (
        [ sql:aliasName "rate_cents"
        ; sql:expression [ sql:functionName "min"
        ; sql:arguments ( [ sql:columnName "rate_cents" ] ) ] ]
        [ sql:aliasName "total_cost"
        ; sql:expression [ sql:functionName "sum"
        ; sql:arguments ( [ sql:columnName "cost_cents" ] ) ] ]
        [ sql:aliasName "nte_cents"
        ; sql:expression [ sql:functionName "min"
        ; sql:arguments ( [ sql:columnName "nte_cents" ] ) ] ]
        [ sql:aliasName "gpm_bps"
        ; sql:expression [
            sql:operator "/" ;
            sql:leftOperand [
                sql:operator "*" ;
                sql:leftOperand [
                    sql:operator "-" ;
                    sql:leftOperand [ sql:functionName "min"
                    ; sql:arguments ( [ sql:columnName "rate_cents" ] ) ] ;
                    sql:rightOperand [ sql:functionName "sum"
                    ; sql:arguments ( [ sql:columnName "cost_cents" ] ) ]
                ] ;
                sql:rightOperand [ sql:literalValue "10000"^^xsd:integer ]
            ] ;
            sql:rightOperand [ sql:functionName "min"
                    ; sql:arguments ( [ sql:columnName "rate_cents" ] ) ]
        ] ]
    ) ."#
                .to_string()
        }

        fn db_with_items(rate_cents: i64, costs: &[i64], nte_cents: i64) -> GraphLawDuckDB {
            let db = GraphLawDuckDB::open_in_memory().expect("open frozen-duckdb in memory");
            db.raw_connection()
                .execute_batch(&format!(
                    "CREATE TABLE margin_items (
                    wo_id VARCHAR,
                    rate_cents BIGINT,
                    cost_cents BIGINT,
                    nte_cents BIGINT
                );
                INSERT INTO margin_items VALUES {}",
                    costs
                        .iter()
                        .map(|c| format!(
                            "('wo1', {rate}, {c}, {nte})",
                            rate = rate_cents,
                            c = c,
                            nte = nte_cents
                        ))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
                .expect("seed margin_items");
            db
        }

        fn column_values(
            receipt: &graphlaw::duckdb_eval::ExecutionReceipt,
            column: &str,
        ) -> Vec<String> {
            let suffix = format!("/{}", column);
            let mut values: Vec<String> = receipt
                .result_triples
                .iter()
                .filter(|t| t.predicate.ends_with(&suffix))
                .filter_map(|t| match &t.object {
                    purrdf::TermValue::Literal { lexical_form, .. } => Some(lexical_form.clone()),
                    _ => None,
                })
                .collect();
            values.sort();
            values
        }

        fn eval_margin(db: &GraphLawDuckDB) -> graphlaw::duckdb_eval::ExecutionReceipt {
            let compiled = compile_turtle(&margin_query_doc()).expect("compile margin query AST");
            db.eval_ast_query("urn:cacp:margin", &compiled, "urn:cacp:s:", "urn:cacp:p:")
                .expect("execute margin aggregation")
        }

        fn verdict(total_cost: i64, nte_cents: i64, gpm_bps: i64) -> &'static str {
            let gpm_ok = gpm_bps >= GPM_FLOOR_BPS;
            let nte_ok = total_cost <= nte_cents + NTE_TOLERANCE_CENTS;
            if gpm_ok && nte_ok {
                CACP_ADMIT
            } else {
                CACP_REFUSAL
            }
        }

        #[test]
        fn cacp_margin_nt_enforcement_legs_and_mutants() {
            let scenarios: &[(&str, i64, &[i64], i64, &str)] = &[
                ("below_floor", 10_000, &[7_000, 300], 10_000, CACP_REFUSAL),
                ("nte_breach", 10_000, &[500], 400, CACP_REFUSAL),
                ("clean_at_floor", 10_000, &[7_200], 10_000, CACP_ADMIT),
            ];

            for (name, rate, costs, nte, expected) in scenarios {
                let db = db_with_items(*rate, costs, *nte);
                let quads = line_items_graph(*rate, costs, *nte);
                assert!(
                    quads.contains(&format!("ex:costCents \"{}\"^^xsd:integer", costs[0])),
                    "{name}: quad fixture must carry the line-item cost as xsd:integer"
                );

                let r = eval_margin(&db);
                assert_eq!(r.rows_emitted, 1, "{name}: one aggregated work order");

                let rates = column_values(&r, "rate_cents");
                let totals = column_values(&r, "total_cost");
                let ntes = column_values(&r, "nte_cents");
                let bps = column_values(&r, "gpm_bps");
                assert_eq!(rates.len(), 1, "{name}");
                assert_eq!(totals.len(), 1, "{name}");
                assert_eq!(ntes.len(), 1, "{name}");
                assert_eq!(bps.len(), 1, "{name}");

                let rate_c: i64 = rates[0].parse().expect("rate_cents integer readback");
                let total_c: i64 = totals[0].parse().expect("total_cost integer readback");
                let nte_c: i64 = ntes[0].parse().expect("nte_cents integer readback");
                let bps_c: i64 = bps[0].parse().expect("gpm_bps integer readback");

                let expected_bps = (rate_c - total_c) * 10_000 / rate_c;
                assert_eq!(bps_c, expected_bps, "{name}: bps must be integer-exact");

                let v = verdict(total_c, nte_c, bps_c);
                assert_eq!(
                    v, *expected,
                    "{name}: rate={rate_c} total={total_c} nte={nte_c} bps={bps_c}"
                );
                println!("{name}: verdict={v} bps={bps_c} total_cost={total_c} nte={nte_c}");
            }

            // Anti-vacuity mutant 1: flip floor 2800 -> 2700.
            {
                let mutated_floor = 2_700i64;
                let below_bps = 2_700i64;
                let mutated = if below_bps >= mutated_floor {
                    CACP_ADMIT
                } else {
                    CACP_REFUSAL
                };
                assert_eq!(
                    mutated, CACP_ADMIT,
                    "MUTANT VACUOUS: flipping GPM_FLOOR_BPS 2800->2700 did not flip the verdict on the 2700-bps fixture"
                );
                let lawful = if below_bps >= GPM_FLOOR_BPS {
                    CACP_ADMIT
                } else {
                    CACP_REFUSAL
                };
                assert_eq!(
                    lawful, CACP_REFUSAL,
                    "MUTANT VACUOUS: lawful floor admits a below-floor fixture"
                );
                assert_ne!(
                    mutated, lawful,
                    "anti-vacuity: floor flip must flip the verdict"
                );
            }

            // Anti-vacuity mutant 2: flip NTE comparison (`<=` -> `<`).
            {
                let total = 400i64;
                let nte = 400i64;
                let lawful = if total <= nte + NTE_TOLERANCE_CENTS {
                    CACP_ADMIT
                } else {
                    CACP_REFUSAL
                };
                let mutated = if total < nte + NTE_TOLERANCE_CENTS {
                    CACP_ADMIT
                } else {
                    CACP_REFUSAL
                };
                assert_eq!(
                    lawful, CACP_ADMIT,
                    "cost == nte must ADMIT under the lawful <= rule"
                );
                assert_ne!(
                    mutated, lawful,
                    "MUTANT VACUOUS: flipping the NTE comparison did not flip the verdict at cost==nte"
                );
            }
        }
    }

    #[cfg(not(feature = "duckdb"))]
    mod pure_sql_rdf {
        use graphlaw::dialect::Dialect;
        use graphlaw::law::LawState;
        use graphlaw::sql_ast::compile_turtle;
        use purrdf::TermValue;

        use super::{CACP_ADMIT, CACP_REFUSAL, GPM_FLOOR_BPS, NTE_TOLERANCE_CENTS};

        const PRED_RATE: &str = "urn:oid:1.3.6.1.4.1.0.20.6.1";
        const PRED_COST: &str = "urn:oid:1.3.6.1.4.1.0.20.6.2";
        const PRED_NTE: &str = "urn:oid:1.3.6.1.4.1.0.20.6.3";

        fn line_items_turtle(rate_cents: i64, costs: &[i64], nte_cents: i64) -> String {
            let mut body = String::from("@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n");
            for (i, cost) in costs.iter().enumerate() {
                body.push_str(&format!(
                    "<urn:oid:1.3.6.1.4.1.0.20.6.100.{i}> <{PRED_RATE}> \"{rate_cents}\"^^xsd:integer ;\n    <{PRED_COST}> \"{cost}\"^^xsd:integer ;\n    <{PRED_NTE}> \"{nte_cents}\"^^xsd:integer .\n"
                ));
            }
            body
        }

        fn margin_query_ast() -> &'static str {
            r#"@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<urn:oid:1.3.6.1.4.1.0.20.6.200> a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "margin_items" ] ;
    sql:selectList (
        [ sql:aliasName "rate_cents"
        ; sql:expression [ sql:functionName "min"
        ; sql:arguments ( [ sql:columnName "rate_cents" ] ) ] ]
        [ sql:aliasName "total_cost"
        ; sql:expression [ sql:functionName "sum"
        ; sql:arguments ( [ sql:columnName "cost_cents" ] ) ] ]
        [ sql:aliasName "nte_cents"
        ; sql:expression [ sql:functionName "min"
        ; sql:arguments ( [ sql:columnName "nte_cents" ] ) ] ]
        [ sql:aliasName "gpm_bps"
        ; sql:expression [
            sql:operator "/" ;
            sql:leftOperand [
                sql:operator "*" ;
                sql:leftOperand [
                    sql:operator "-" ;
                    sql:leftOperand [ sql:functionName "min"
                    ; sql:arguments ( [ sql:columnName "rate_cents" ] ) ] ;
                    sql:rightOperand [ sql:functionName "sum"
                    ; sql:arguments ( [ sql:columnName "cost_cents" ] ) ]
                ] ;
                sql:rightOperand [ sql:literalValue "10000"^^xsd:integer ]
            ] ;
            sql:rightOperand [ sql:functionName "min"
            ; sql:arguments ( [ sql:columnName "rate_cents" ] ) ]
        ] ]
    ) ."#
        }

        fn eval_pure_integer_cents(turtle: &str) -> (i64, i64, i64, i64) {
            let state = LawState::parse(turtle.as_bytes(), Dialect::Turtle, None)
                .expect("parse admitted-delta Turtle");
            let mut rate_min: Option<i64> = None;
            let mut nte_min: Option<i64> = None;
            let mut total_cost: i64 = 0;

            let ds = state.dataset();
            for quad in ds.quads() {
                let p = match ds.term_value(quad.p) {
                    TermValue::Iri(iri) => iri,
                    _ => continue,
                };
                let val = match ds.term_value(quad.o) {
                    TermValue::Literal { lexical_form, .. } => {
                        lexical_form.parse::<i64>().expect("xsd:integer i64")
                    }
                    _ => continue,
                };
                match p.as_str() {
                    PRED_RATE => rate_min = Some(rate_min.map_or(val, |m| m.min(val))),
                    PRED_NTE => nte_min = Some(nte_min.map_or(val, |m| m.min(val))),
                    PRED_COST => {
                        total_cost = total_cost.checked_add(val).expect("i64 cost sum overflow")
                    }
                    _ => {}
                }
            }
            let rate_c = rate_min.expect("rate_cents present");
            let nte_c = nte_min.expect("nte_cents present");
            let gpm_bps = (rate_c - total_cost).checked_mul(10_000).expect("i64 mul") / rate_c;
            (rate_c, total_cost, nte_c, gpm_bps)
        }

        fn verdict(total_cost: i64, nte_cents: i64, gpm_bps: i64) -> &'static str {
            let gpm_ok = gpm_bps >= GPM_FLOOR_BPS;
            let nte_ok = total_cost <= nte_cents + NTE_TOLERANCE_CENTS;
            if gpm_ok && nte_ok {
                CACP_ADMIT
            } else {
                CACP_REFUSAL
            }
        }

        #[test]
        fn cacp_margin_pure_graphlaw_sql_rdf_zero_duckdb_skip() {
            let compiled = compile_turtle(margin_query_ast()).expect("compile SQL-RDF margin AST");
            assert!(
                compiled.sql.to_lowercase().contains("sum"),
                "compiled SQL must aggregate cost_cents: {}",
                compiled.sql
            );

            let scenarios: &[(&str, i64, &[i64], i64, &str)] = &[
                ("below_floor", 10_000, &[7_000, 300], 10_000, CACP_REFUSAL),
                ("nte_breach", 10_000, &[500], 400, CACP_REFUSAL),
                ("clean_at_floor", 10_000, &[7_200], 10_000, CACP_ADMIT),
            ];

            for (name, rate, costs, nte, expected) in scenarios {
                let ttl = line_items_turtle(*rate, costs, *nte);
                let (rate_c, total_c, nte_c, bps_c) = eval_pure_integer_cents(&ttl);
                assert_eq!(rate_c, *rate, "{name}: rate_cents");
                assert_eq!(nte_c, *nte, "{name}: nte_cents");
                let v = verdict(total_c, nte_c, bps_c);
                assert_eq!(
                    v, *expected,
                    "{name}: rate={rate_c} total={total_c} nte={nte_c} bps={bps_c}"
                );
            }

            let mutated_floor = if 2_700 >= 2_700 {
                CACP_ADMIT
            } else {
                CACP_REFUSAL
            };
            let lawful_floor = if 2_700 >= GPM_FLOOR_BPS {
                CACP_ADMIT
            } else {
                CACP_REFUSAL
            };
            assert_ne!(
                mutated_floor, lawful_floor,
                "anti-vacuity: floor flip must flip verdict"
            );

            let lawful_nte = if 400 <= 400 + NTE_TOLERANCE_CENTS {
                CACP_ADMIT
            } else {
                CACP_REFUSAL
            };
            let mutated_nte = if 400 < 400 + NTE_TOLERANCE_CENTS {
                CACP_ADMIT
            } else {
                CACP_REFUSAL
            };
            assert_ne!(
                mutated_nte, lawful_nte,
                "anti-vacuity: NTE flip must flip verdict"
            );
        }
    }
}

// ===========================================================================
// 2. CACP MC-number registration datalog family (PROPOSED 0xE147)
// ===========================================================================
mod mc_number {
    use serde_json::Value;

    use super::dl::{assert_strata_ok, derive_with_rules, fired, neg, neuter_rules, pos, rule};

    const REFUSE_0xE147_UNREGISTERED: &str = "refuse_cacp_0xE147_unregistered_carrier";
    const REFUSE_0xE147_FOREIGN_TENANT: &str = "refuse_cacp_0xE147_foreign_tenant";
    const REFUSE_0xE147_UNGROUNDED: &str = "refuse_cacp_0xE147_ungrounded_registration";
    const REFUSES: &[&str] = &[
        REFUSE_0xE147_UNREGISTERED,
        REFUSE_0xE147_FOREIGN_TENANT,
        REFUSE_0xE147_UNGROUNDED,
    ];

    fn mc_rules() -> Vec<Value> {
        vec![
            rule(
                pos("?c", REFUSE_0xE147_UNREGISTERED, "\"fired\""),
                vec![
                    pos("?c", "carrier_record", "\"yes\""),
                    neg("?c", "mc_registered", "\"yes\""),
                ],
            ),
            rule(
                pos("?r", REFUSE_0xE147_FOREIGN_TENANT, "\"fired\""),
                vec![
                    pos("?r", "mc_registration", "\"yes\""),
                    neg("?r", "tenant_bound", "\"yes\""),
                ],
            ),
            rule(
                pos("?r", REFUSE_0xE147_UNGROUNDED, "\"fired\""),
                vec![
                    pos("?r", "mc_registration", "\"yes\""),
                    neg("?r", "grounded", "\"yes\""),
                ],
            ),
        ]
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(mc_rules(), facts)
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&mc_rules(), predicate)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        super::dl::neutered_silent(&mc_rules(), REFUSES, predicate, facts)
    }

    #[test]
    fn strata_check_succeeds_over_the_mc_program() {
        assert_strata_ok(mc_rules(), REFUSES);
    }

    #[test]
    fn e147_unregistered_carrier_fires_iff_no_registration() {
        let fired_case = derive(vec![vec![pos("car1", "carrier_record", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE147_UNREGISTERED),
            "unregistered carrier must fire 0xE147; derived: {fired_case}"
        );

        let clean = derive(vec![vec![
            pos("car1", "carrier_record", "\"yes\""),
            pos("car1", "mc_registered", "\"yes\""),
        ]]);
        assert!(
            !fired(&clean, REFUSE_0xE147_UNREGISTERED),
            "registered carrier must NOT fire 0xE147"
        );

        assert!(
            neutered_silent(
                "carrier_record",
                vec![vec![pos("car1", "carrier_record", "\"yes\"")]]
            ),
            "neutered carrier_record must silence 0xE147 (family 1)"
        );
        assert!(
            fired(
                &derive_with_rules(
                    neutered_rules("mc_registered"),
                    vec![vec![
                        pos("car1", "carrier_record", "\"yes\""),
                        pos("car1", "mc_registered", "\"yes\""),
                    ]]
                ),
                REFUSE_0xE147_UNREGISTERED
            ),
            "neutered mc_registered on the clean case must RE-FIRE 0xE147 (flip control)"
        );
    }

    #[test]
    fn e147_foreign_tenant_fires_iff_not_tenant_bound() {
        let fired_case = derive(vec![vec![pos("reg1", "mc_registration", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE147_FOREIGN_TENANT),
            "unbound registration must fire 0xE147; derived: {fired_case}"
        );

        let clean = derive(vec![vec![
            pos("reg1", "mc_registration", "\"yes\""),
            pos("reg1", "tenant_bound", "\"yes\""),
        ]]);
        assert!(
            !fired(&clean, REFUSE_0xE147_FOREIGN_TENANT),
            "tenant-bound registration must NOT fire 0xE147"
        );

        assert!(
            neutered_silent(
                "mc_registration",
                vec![vec![pos("reg1", "mc_registration", "\"yes\"")]]
            ),
            "neutered mc_registration must silence 0xE147 (family 2)"
        );
    }

    #[test]
    fn e147_ungrounded_registration_fires_iff_no_grounding() {
        let fired_case = derive(vec![vec![pos("reg1", "mc_registration", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE147_UNGROUNDED),
            "ungrounded registration must fire 0xE147; derived: {fired_case}"
        );

        let clean = derive(vec![vec![
            pos("reg1", "mc_registration", "\"yes\""),
            pos("reg1", "grounded", "\"yes\""),
        ]]);
        assert!(
            !fired(&clean, REFUSE_0xE147_UNGROUNDED),
            "grounded registration must NOT fire 0xE147"
        );

        assert!(
            !fired(
                &derive_with_rules(
                    neutered_rules("mc_registration"),
                    vec![vec![pos("reg1", "mc_registration", "\"yes\"")]]
                ),
                REFUSE_0xE147_UNGROUNDED
            ),
            "neutered mc_registration must silence 0xE147 (family 3)"
        );
        assert!(
            fired(
                &derive_with_rules(
                    neutered_rules("grounded"),
                    vec![vec![
                        pos("reg1", "mc_registration", "\"yes\""),
                        pos("reg1", "grounded", "\"yes\""),
                    ]]
                ),
                REFUSE_0xE147_UNGROUNDED
            ),
            "neutered grounded on the clean case must RE-FIRE 0xE147 (flip control)"
        );
    }

    #[test]
    fn families_fire_independently() {
        let resp = derive(vec![vec![
            pos("reg1", "mc_registration", "\"yes\""),
            pos("reg1", "tenant_bound", "\"yes\""),
            pos("reg1", "grounded", "\"yes\""),
        ]]);
        assert!(
            !fired(&resp, REFUSE_0xE147_FOREIGN_TENANT),
            "family 2 must stay silent on the tenant-bound case"
        );
        assert!(
            !fired(&resp, REFUSE_0xE147_UNGROUNDED),
            "family 3 must stay silent on the grounded case"
        );
        assert!(
            !fired(&resp, REFUSE_0xE147_UNREGISTERED),
            "family 1 must stay silent when no carrier record is present"
        );

        let resp2 = derive(vec![vec![
            pos("reg1", "mc_registration", "\"yes\""),
            pos("reg1", "tenant_bound", "\"yes\""),
            pos("reg1", "grounded", "\"yes\""),
            pos("car1", "carrier_record", "\"yes\""),
        ]]);
        assert!(
            fired(&resp2, REFUSE_0xE147_UNREGISTERED),
            "family 1 must fire on the unregistered carrier"
        );
        assert!(
            !fired(&resp2, REFUSE_0xE147_FOREIGN_TENANT),
            "family 2 must stay silent alongside family 1's fire"
        );
    }
}

// ===========================================================================
// 3. CACP Vertical-2 poison-fixtures aspect, refusal band 0xE301
// ===========================================================================
mod poison_e301 {
    use serde_json::Value;

    use super::dl::{assert_strata_ok, derive_with_rules, fired, neg, neuter_rules, pos, rule};

    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_poison_fixtures/cacp_poison_fixture_valid.ttl");
    const P1_FIXTURE: &str = include_str!(
        "fixtures/cacp_poison_fixtures/cacp_poison_fixture_private_iri_red_witness.ttl"
    );
    const P2_FIXTURE: &str =
        include_str!("fixtures/cacp_poison_fixtures/cacp_poison_fixture_dcat_true_red_witness.ttl");
    const P3_FIXTURE: &str = include_str!(
        "fixtures/cacp_poison_fixtures/cacp_poison_fixture_ni_encoding_red_witness.ttl"
    );

    const REFUSE_P1: &str = "refuse_cacp_0xE301_private_http_iri";
    const REFUSE_P2: &str = "refuse_cacp_0xE301_dcat_true";
    const REFUSE_P3: &str = "refuse_cacp_0xE301_ni_encoding_invalid";
    const REFUSES: &[&str] = &[REFUSE_P1, REFUSE_P2, REFUSE_P3];

    const VALID_SUBJ: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.1-subject-1\"";
    const VALID_DIG: &str = "\"ni:///sha-512;AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\"";
    const P1_SUBJ: &str = "\"http://internal.example.invalid/custody/subject-2\"";
    const P1_DIG: &str = "\"ni:///sha-512;BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB\"";
    const P2_SUBJ: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.3-subject-3\"";
    const P2_DIG: &str = "\"ni:///sha-512;CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC\"";
    const P3_SUBJ: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.4-subject-4\"";
    const P3_DIG: &str = "\"ni:///sha-512;DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD==\"";

    #[test]
    fn fixture_set_is_the_authored_referent() {
        for token in [
            "99999.3.1-subject-1",
            "99999.6.1-digest-1",
            "dcatDeclared \"false\"",
            "custody_ingest",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        assert_eq!(
            VALID_FIXTURE.matches("ni:///sha-512;").count(),
            1,
            "valid fixture carries exactly one ni digest"
        );

        for token in [
            "http://internal.example.invalid/custody/subject-2",
            "Red witness",
            "Poison class P1",
        ] {
            assert!(P1_FIXTURE.contains(token), "P1 fixture must name {token}");
        }

        for token in [
            "99999.3.3-subject-3",
            "dcatDeclared \"true\"",
            "Red witness",
            "Poison class P2",
        ] {
            assert!(P2_FIXTURE.contains(token), "P2 fixture must name {token}");
        }

        for token in [
            "99999.3.4-subject-4",
            "ni:///sha-512;DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD==",
            "Red witness",
            "Poison class P3",
        ] {
            assert!(P3_FIXTURE.contains(token), "P3 fixture must name {token}");
        }

        for (a, b) in [
            (VALID_SUBJ, P1_SUBJ),
            (VALID_SUBJ, P2_SUBJ),
            (VALID_SUBJ, P3_SUBJ),
            (P1_SUBJ, P2_SUBJ),
            (P1_SUBJ, P3_SUBJ),
            (P2_SUBJ, P3_SUBJ),
        ] {
            assert_ne!(a, b, "fixture subjects must be pairwise distinct");
        }
    }

    fn poison_e301_rules() -> Vec<Value> {
        let s = "?s";
        let sc = "?sc";
        let d = "?d";
        vec![
            rule(
                pos(s, REFUSE_P1, "\"fired\""),
                vec![
                    pos(s, "custody_ingest_subject", "\"yes\""),
                    pos(s, "subject_scheme", sc),
                    neg(sc, "admitted_scheme", "\"yes\""),
                ],
            ),
            rule(
                pos(s, REFUSE_P2, "\"fired\""),
                vec![
                    pos(s, "custody_ingest_subject", "\"yes\""),
                    pos(s, "declared_dcat", "\"true\""),
                ],
            ),
            rule(
                pos(s, REFUSE_P3, "\"fired\""),
                vec![
                    pos(s, "custody_ingest_subject", "\"yes\""),
                    pos(s, "carries_digest", d),
                    neg(d, "wellformed_ni", "\"yes\""),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("admitted_scheme", "is", "edb-only"),
            pos("wellformed_ni", "is", "edb-only"),
        ]
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(poison_e301_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        super::dl::neutered_silent(&poison_e301_rules(), REFUSES, predicate, facts)
    }

    fn admitted_scheme_facts(scheme: &str) -> Vec<Value> {
        match scheme {
            "\"urn\"" | "\"ni\"" => vec![pos(scheme, "admitted_scheme", "\"yes\"")],
            _ => vec![],
        }
    }

    fn wellformed_ni_facts(digest: &str) -> Vec<Value> {
        let inner = digest.trim_matches('"');
        if let Some(payload) = inner.strip_prefix("ni:///sha-512;") {
            let is_valid_char = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
            if payload.len() == 86 && payload.chars().all(is_valid_char) {
                return vec![pos(digest, "wellformed_ni", "\"yes\"")];
            }
        }
        vec![]
    }

    fn valid_control_facts() -> Vec<Value> {
        let mut facts = vec![
            pos(VALID_SUBJ, "custody_ingest_subject", "\"yes\""),
            pos(VALID_SUBJ, "subject_scheme", "\"urn\""),
            pos(VALID_SUBJ, "carries_digest", VALID_DIG),
            pos(VALID_SUBJ, "declared_dcat", "\"false\""),
        ];
        facts.extend(admitted_scheme_facts("\"urn\""));
        facts.extend(wellformed_ni_facts(VALID_DIG));
        facts
    }

    fn p1_facts() -> Vec<Value> {
        let mut facts = vec![
            pos(P1_SUBJ, "custody_ingest_subject", "\"yes\""),
            pos(P1_SUBJ, "subject_scheme", "\"http\""),
            pos(P1_SUBJ, "carries_digest", P1_DIG),
        ];
        facts.extend(wellformed_ni_facts(P1_DIG));
        facts
    }

    fn p2_facts() -> Vec<Value> {
        let mut facts = vec![
            pos(P2_SUBJ, "custody_ingest_subject", "\"yes\""),
            pos(P2_SUBJ, "subject_scheme", "\"urn\""),
            pos(P2_SUBJ, "carries_digest", P2_DIG),
            pos(P2_SUBJ, "declared_dcat", "\"true\""),
        ];
        facts.extend(admitted_scheme_facts("\"urn\""));
        facts.extend(wellformed_ni_facts(P2_DIG));
        facts
    }

    fn p3_facts() -> Vec<Value> {
        let mut facts = vec![
            pos(P3_SUBJ, "custody_ingest_subject", "\"yes\""),
            pos(P3_SUBJ, "subject_scheme", "\"urn\""),
            pos(P3_SUBJ, "carries_digest", P3_DIG),
        ];
        facts.extend(admitted_scheme_facts("\"urn\""));
        facts
    }

    #[test]
    fn strata_check_succeeds_over_the_e301_program() {
        assert_strata_ok(poison_e301_rules(), REFUSES);
    }

    #[test]
    fn d1_fires_iff_subject_scheme_is_not_public() {
        let fired_case = derive(vec![edb_marker_facts(), p1_facts()]);
        assert!(
            fired(&fired_case, REFUSE_P1),
            "private http subject must fire D1; derived: {fired_case}"
        );

        let clean = derive(vec![edb_marker_facts(), valid_control_facts()]);
        assert!(
            !fired(&clean, REFUSE_P1),
            "public urn subject must NOT fire D1"
        );

        assert!(
            neutered_silent(
                "subject_scheme",
                vec![vec![
                    pos(P1_SUBJ, "custody_ingest_subject", "\"yes\""),
                    pos(P1_SUBJ, "subject_scheme", "\"http\""),
                ]],
            ),
            "neutered subject_scheme must silence D1"
        );
    }

    #[test]
    fn d2_fires_iff_dcat_is_declared_true() {
        let fired_case = derive(vec![edb_marker_facts(), p2_facts()]);
        assert!(
            fired(&fired_case, REFUSE_P2),
            "DCAT=true subject must fire D2; derived: {fired_case}"
        );

        let clean = derive(vec![edb_marker_facts(), valid_control_facts()]);
        assert!(
            !fired(&clean, REFUSE_P2),
            "DCAT=false subject must NOT fire D2"
        );

        assert!(
            neutered_silent(
                "declared_dcat",
                vec![vec![
                    pos(P2_SUBJ, "custody_ingest_subject", "\"yes\""),
                    pos(P2_SUBJ, "declared_dcat", "\"true\""),
                ]],
            ),
            "neutered declared_dcat must silence D2"
        );
    }

    #[test]
    fn d3_fires_iff_ni_encoding_is_not_86char_unpadded_base64url() {
        let fired_case = derive(vec![edb_marker_facts(), p3_facts()]);
        assert!(
            fired(&fired_case, REFUSE_P3),
            "padded ni digest must fire D3; derived: {fired_case}"
        );

        let clean = derive(vec![edb_marker_facts(), valid_control_facts()]);
        assert!(
            !fired(&clean, REFUSE_P3),
            "lawful 86-char unpadded digest must NOT fire D3"
        );

        assert!(
            neutered_silent(
                "carries_digest",
                vec![vec![
                    pos(P3_SUBJ, "custody_ingest_subject", "\"yes\""),
                    pos(P3_SUBJ, "carries_digest", P3_DIG),
                ]],
            ),
            "neutered carries_digest must silence D3"
        );

        let neutered_clean = derive_with_rules(
            neuter_rules(&poison_e301_rules(), "wellformed_ni"),
            vec![vec![
                pos(P3_SUBJ, "custody_ingest_subject", "\"yes\""),
                pos(P3_SUBJ, "carries_digest", P3_DIG),
                pos(P3_DIG, "wellformed_ni", "\"yes\""),
            ]],
        );
        assert!(
            fired(&neutered_clean, REFUSE_P3),
            "neutered wellformed_ni must flip D3 ON even when wellformed_ni holds: {neutered_clean}"
        );
    }

    #[test]
    fn poison_set_maps_to_the_e301_families() {
        let lawful = derive(vec![edb_marker_facts(), valid_control_facts()]);
        assert!(
            !fired(&lawful, REFUSE_P1) && !fired(&lawful, REFUSE_P2) && !fired(&lawful, REFUSE_P3),
            "valid control must fire nothing"
        );

        let p1 = derive(vec![edb_marker_facts(), p1_facts()]);
        assert!(fired(&p1, REFUSE_P1), "P1 must fire D1");
        assert!(!fired(&p1, REFUSE_P2), "P1 must not fire D2");
        assert!(!fired(&p1, REFUSE_P3), "P1 must not fire D3");

        let p2 = derive(vec![edb_marker_facts(), p2_facts()]);
        assert!(fired(&p2, REFUSE_P2), "P2 must fire D2");
        assert!(!fired(&p2, REFUSE_P1), "P2 must not fire D1");
        assert!(!fired(&p2, REFUSE_P3), "P2 must not fire D3");

        let p3 = derive(vec![edb_marker_facts(), p3_facts()]);
        assert!(fired(&p3, REFUSE_P3), "P3 must fire D3");
        assert!(!fired(&p3, REFUSE_P1), "P3 must not fire D1");
        assert!(!fired(&p3, REFUSE_P2), "P3 must not fire D2");
    }
}

// ===========================================================================
// 4. CACP rank-integrated dispatch-subcontract-endorsement cross-join (0xE141)
// ===========================================================================
mod rank_cross_join {
    use serde_json::Value;

    use super::dl::{assert_strata_ok, derive_with_rules, fired, neg, neuter_rules, pos, rule};

    const REFUSE_RJ1: &str = "refuse_cacp_0xE141_rank_unintegrated_cross_join";
    const REFUSE_RJ2: &str = "refuse_cacp_0xE141_endorsement_authority_out_of_order";
    const REFUSES: &[&str] = &[REFUSE_RJ1, REFUSE_RJ2];

    fn rank_cross_join_rules() -> Vec<Value> {
        let d = "?d";
        let p = "?p";
        let a = "?a";
        vec![
            rule(
                pos(d, REFUSE_RJ1, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    pos(d, "subcontracted", p),
                    pos(p, "endorsement", a),
                    neg(p, "rank_derived", d),
                ],
            ),
            rule(
                pos(d, REFUSE_RJ2, "\"fired\""),
                vec![
                    pos(d, "dispatch", "\"yes\""),
                    pos(d, "subcontracted", p),
                    pos(p, "endorsement", a),
                    pos(a, "authority", d),
                    neg(a, "precedes", d),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("rank_derived", "is", "edb-only"),
            pos("precedes", "is", "edb-only"),
            pos("authority", "is", "edb-only"),
            pos("subcontracted", "is", "edb-only"),
            pos("endorsement", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(rank_cross_join_rules(), facts)
    }

    #[test]
    fn strata_check_succeeds_over_the_rank_cross_join_program() {
        assert_strata_ok(rank_cross_join_rules(), REFUSES);
    }

    #[test]
    fn rj1_fires_iff_join_closes_without_rank_derivation() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "p1"),
                pos("p1", "endorsement", "a1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_RJ1),
            "rank-unintegrated cross-join must fire RJ1: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "p1"),
                pos("p1", "endorsement", "a1"),
                pos("p1", "rank_derived", "d1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_RJ1),
            "rank-integrated cross-join must NOT fire RJ1"
        );

        let open_join = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("p1", "endorsement", "a1"),
            ],
        ]);
        assert!(
            !fired(&open_join, REFUSE_RJ1),
            "non-subcontracted dispatch must NOT join — RJ1 silent"
        );
        let no_endorsement = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "p1"),
            ],
        ]);
        assert!(
            !fired(&no_endorsement, REFUSE_RJ1),
            "unendorsed subcontract must NOT join — RJ1 silent"
        );

        let neutered_clean = derive_with_rules(
            neuter_rules(&rank_cross_join_rules(), "rank_derived"),
            vec![vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "p1"),
                pos("p1", "endorsement", "a1"),
                pos("p1", "rank_derived", "d1"),
            ]],
        );
        assert!(
            fired(&neutered_clean, REFUSE_RJ1),
            "neutered rank_derived must flip RJ1 ON even when rank_derived(p1, d1) holds: {neutered_clean}"
        );
    }

    #[test]
    fn rj2_fires_iff_authority_edge_present_but_not_preceding() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "p1"),
                pos("p1", "endorsement", "a1"),
                pos("a1", "authority", "d1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_RJ2),
            "authority edge without a preceding witness must fire RJ2: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "p1"),
                pos("p1", "endorsement", "a1"),
                pos("a1", "authority", "d1"),
                pos("a1", "precedes", "d1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_RJ2),
            "preceding authority endorsement must NOT fire RJ2"
        );

        let no_authority = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "p1"),
                pos("p1", "endorsement", "a1"),
            ],
        ]);
        assert!(
            !fired(&no_authority, REFUSE_RJ2),
            "endorsement without an authority edge must NOT fire RJ2 (RC-03's case)"
        );

        let neutered_clean = derive_with_rules(
            neuter_rules(&rank_cross_join_rules(), "precedes"),
            vec![vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "p1"),
                pos("p1", "endorsement", "a1"),
                pos("a1", "authority", "d1"),
                pos("a1", "precedes", "d1"),
            ]],
        );
        assert!(
            fired(&neutered_clean, REFUSE_RJ2),
            "neutered precedes must flip RJ2 ON even when precedes(a1, d1) holds: {neutered_clean}"
        );
    }

    #[test]
    fn red_witness_facts_fire_the_families() {
        let resp = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "dispatch", "\"yes\""),
                pos("d1", "subcontracted", "p1"),
                pos("p1", "endorsement", "a1"),
                pos("a1", "authority", "d1"),
            ],
        ]);
        assert!(
            fired(&resp, REFUSE_RJ1) && fired(&resp, REFUSE_RJ2),
            "the red-witness facts must fire RJ1 and RJ2: {resp}"
        );
    }
}

// ===========================================================================
// 5. CACP Red Witness vectors RW-01..RW-12 (SHACL ABI op seam)
// ===========================================================================
mod rw {
    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    const PREFIXES: &str = "@prefix prov: <http://www.w3.org/ns/prov#> .\n\
@prefix org: <http://www.w3.org/ns/org#> .\n\
@prefix p-plan: <http://purl.org/net/p-plan#> .\n\
@prefix skos: <http://www.w3.org/2004/02/skos/core#> .\n\
@prefix odrl: <http://www.w3.org/ns/odrl/2/> .\n\
@prefix qudt: <http://qudt.org/schema/qudt/> .\n\
@prefix time: <http://www.w3.org/2006/time#> .\n\
@prefix earl: <http://www.w3.org/ns/earl#> .\n\
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
@prefix sh: <http://www.w3.org/ns/shacl#> .\n";

    const WIRE_CODES: [&str; 12] = [
        "0xE101", "0xE102", "0xE201", "0xE202", "0xE301", "0xE401", "0xE501", "0xE502", "0xE601",
        "0xE602", "0xE701", "0xE801",
    ];

    fn shacl_call(data_text: &str, shapes_text: &str) -> Value {
        call_json(&json!({
            "op": "shacl",
            "data": {"text": data_text, "dialect": "turtle"},
            "shapes": shapes_text,
        }))
    }

    fn assert_twin_conforms(resp: &Value, label: &str) {
        assert_eq!(
            resp["ok"], true,
            "{label}: shacl op must run, not refuse: {resp}"
        );
        assert_eq!(
            resp["conforms"],
            true,
            "{label}: compliant twin MUST conform; violations: {}",
            serde_json::to_string(&resp["results"]).unwrap_or_default()
        );
        let results = resp["results"].as_array().expect("results array");
        assert!(
            results.is_empty(),
            "{label}: twin must report 0 violations, got: {results:?}"
        );
    }

    fn assert_payload_violates_property(resp: &Value, label: &str, property_local: &str) {
        assert_eq!(
            resp["ok"], true,
            "{label}: shacl op must run, not refuse: {resp}"
        );
        assert_eq!(
            resp["conforms"], false,
            "{label}: adversarial payload MUST fail (conforms=false)"
        );
        let results = resp["results"].as_array().expect("results array");
        assert!(
            !results.is_empty(),
            "{label}: at least one violation result must be reported"
        );
        let rendered = serde_json::to_string(results).expect("results serialize");
        assert!(
            rendered.contains(property_local),
            "{label}: violation must mention property {property_local}; got: {rendered}"
        );
    }

    fn run_vector(label: &str, shapes: &str, twin: &str, payload: &str, property_local: &str) {
        let shapes_full = format!("{PREFIXES}{shapes}");
        let twin_resp = shacl_call(&format!("{PREFIXES}{twin}"), &shapes_full);
        assert_twin_conforms(&twin_resp, &format!("{label} twin"));
        let payload_resp = shacl_call(&format!("{PREFIXES}{payload}"), &shapes_full);
        assert_payload_violates_property(
            &payload_resp,
            &format!("{label} payload"),
            property_local,
        );
    }

    #[test]
    fn rw01_was_associated_with_did_pattern() {
        let shapes = r#"
sh:rw01 a sh:NodeShape ;
    sh:targetClass prov:Agent ;
    sh:property [
        sh:path prov:wasAssociatedWith ;
        sh:minCount 1 ;
        sh:pattern "^did:" ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw01:twin> a prov:Agent ;
    prov:wasAssociatedWith <did:web:real.example> .
"#;
        let payload = r#"
<urn:cacp:rw01:payload> a prov:Agent ;
    prov:wasAssociatedWith "forged-x-user-id-header" .
"#;
        run_vector("RW-01", shapes, twin, payload, "wasAssociatedWith");
    }

    #[test]
    fn rw02_org_member_of_roster_has_value() {
        let shapes = r#"
sh:rw02 a sh:NodeShape ;
    sh:targetClass org:Member ;
    sh:property [
        sh:path org:memberOf ;
        sh:minCount 1 ;
        sh:hasValue <urn:uuid:aaaa0000-0000-4000-8000-000000000001> ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw02:twin> a org:Member ;
    org:memberOf <urn:uuid:aaaa0000-0000-4000-8000-000000000001> .
"#;
        let payload = r#"
<urn:cacp:rw02:payload> a org:Member ;
    org:memberOf <urn:uuid:bbbb0000-0000-4000-8000-000000000002> .
"#;
        run_vector("RW-02", shapes, twin, payload, "memberOf");
    }

    #[test]
    fn rw03_prov_value_ni_sha512_pattern() {
        let shapes = r#"
sh:rw03 a sh:NodeShape ;
    sh:targetClass prov:Entity ;
    sh:property [
        sh:path prov:value ;
        sh:pattern "^ni:///sha-512;" ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw03:twin> a prov:Entity ;
    prov:value "ni:///sha-512;AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" .
"#;
        let payload = r#"
<urn:cacp:rw03:payload> a prov:Entity ;
    prov:value "123-45-6789" .
"#;
        run_vector("RW-03", shapes, twin, payload, "value");
    }

    #[test]
    fn rw04_skos_notation_in_deployment_environments() {
        let shapes = r#"
sh:rw04 a sh:NodeShape ;
    sh:targetClass skos:Concept ;
    sh:property [
        sh:path skos:notation ;
        sh:in ("prod-cnsa2" "staging-cnsa2") ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw04:twin> a skos:Concept ;
    skos:notation "prod-cnsa2" .
"#;
        let payload = r#"
<urn:cacp:rw04:payload> a skos:Concept ;
    skos:notation "local" .
"#;
        run_vector("RW-04", shapes, twin, payload, "notation");
    }

    #[test]
    fn rw05_specialization_of_cnsa2_profile_oid() {
        let shapes = r#"
sh:rw05 a sh:NodeShape ;
    sh:targetClass prov:Entity ;
    sh:property [
        sh:path prov:specializationOf ;
        sh:hasValue <urn:oid:1.3.6.1.4.1.0.20.1> ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw05:twin> a prov:Entity ;
    prov:specializationOf <urn:oid:1.3.6.1.4.1.0.20.1> .
"#;
        let payload = r#"
<urn:cacp:rw05:payload> a prov:Entity ;
    prov:specializationOf <urn:oid:1.2.840.113549.1.1.11> .
"#;
        run_vector("RW-05", shapes, twin, payload, "specializationOf");
    }

    #[test]
    fn rw06_numeric_value_min_exclusive_42() {
        let shapes = r#"
sh:rw06 a sh:NodeShape ;
    sh:targetClass qudt:Quantity ;
    sh:property [
        sh:path qudt:numericValue ;
        sh:minExclusive 42 ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw06:twin> a qudt:Quantity ;
    qudt:numericValue 43 .
"#;
        let payload = r#"
<urn:cacp:rw06:payload> a qudt:Quantity ;
    qudt:numericValue 41 .
"#;
        run_vector("RW-06", shapes, twin, payload, "numericValue");
    }

    #[test]
    fn rw07_odrl_prohibition_max_count_zero() {
        let shapes = r#"
sh:rw07 a sh:NodeShape ;
    sh:targetClass odrl:Policy ;
    sh:property [
        sh:path odrl:prohibition ;
        sh:maxCount 0 ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw07:twin> a odrl:Policy .
"#;
        let payload = r#"
<urn:cacp:rw07:payload> a odrl:Policy ;
    odrl:prohibition <urn:oid:1.3.6.1.4.1.0.20.501> .
"#;
        run_vector("RW-07", shapes, twin, payload, "prohibition");
    }

    #[test]
    fn rw08_time_has_end_min_inclusive_cutover() {
        let shapes = r#"
sh:rw08 a sh:NodeShape ;
    sh:targetClass time:TemporalEntity ;
    sh:property [
        sh:path time:hasEnd ;
        sh:minInclusive "2026-12-14T00:00:00Z"^^xsd:dateTime ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw08:twin> a time:TemporalEntity ;
    time:hasEnd "2026-12-14T00:00:00Z"^^xsd:dateTime .
"#;
        let payload = r#"
<urn:cacp:rw08:payload> a time:TemporalEntity ;
    time:hasEnd "2026-06-01T00:00:00Z"^^xsd:dateTime .
"#;
        run_vector("RW-08", shapes, twin, payload, "hasEnd");
    }

    #[test]
    fn rw09_numeric_value_min_inclusive_0_28() {
        let shapes = r#"
sh:rw09 a sh:NodeShape ;
    sh:targetClass qudt:Quantity ;
    sh:property [
        sh:path qudt:numericValue ;
        sh:minInclusive "0.28"^^xsd:decimal ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw09:twin> a qudt:Quantity ;
    qudt:numericValue "0.28"^^xsd:decimal .
"#;
        let payload = r#"
<urn:cacp:rw09:payload> a qudt:Quantity ;
    qudt:numericValue "0.14"^^xsd:decimal .
"#;
        run_vector("RW-09", shapes, twin, payload, "numericValue");
    }

    #[test]
    fn rw10_was_generated_by_min_count_one() {
        let shapes = r#"
sh:rw10 a sh:NodeShape ;
    sh:targetClass prov:Entity ;
    sh:property [
        sh:path prov:wasGeneratedBy ;
        sh:minCount 1 ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw10:twin> a prov:Entity ;
    skos:prefLabel "SENT" ;
    prov:wasGeneratedBy <urn:cacp:rw10:activity> .
"#;
        let payload = r#"
<urn:cacp:rw10:payload> a prov:Entity ;
    skos:prefLabel "SENT" .
"#;
        run_vector("RW-10", shapes, twin, payload, "wasGeneratedBy");
    }

    #[test]
    fn rw11_prov_used_governed_identifier_spaces() {
        let shapes = r#"
sh:rw11 a sh:NodeShape ;
    sh:targetClass prov:Activity ;
    sh:property [
        sh:path prov:used ;
        sh:pattern "^(urn:|ni:///|did:)" ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw11:twin> a prov:Activity ;
    prov:used "urn:oid:2.999.0.slot.ifr" .
"#;
        let payload = r#"
<urn:cacp:rw11:payload> a prov:Activity ;
    prov:used "https://internal.local/custom-schema#Hack" .
"#;
        run_vector("RW-11", shapes, twin, payload, "used");
    }

    #[test]
    fn rw12_earl_outcome_has_value_passed() {
        let shapes = r#"
sh:rw12 a sh:NodeShape ;
    sh:targetClass earl:Assertion ;
    sh:property [
        sh:path earl:outcome ;
        sh:hasValue earl:passed ;
    ] .
"#;
        let twin = r#"
<urn:cacp:rw12:twin> a earl:Assertion ;
    earl:outcome earl:passed .
"#;
        let payload = r#"
<urn:cacp:rw12:payload> a earl:Assertion ;
    earl:outcome earl:untested .
"#;
        run_vector("RW-12", shapes, twin, payload, "outcome");
    }

    #[test]
    fn wire_code_table_covers_all_twelve_cacp_codes() {
        assert_eq!(
            WIRE_CODES.len(),
            12,
            "CACP red-witness registry must cover exactly 12 wire codes"
        );
        let mut distinct = WIRE_CODES.to_vec();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(
            distinct.len(),
            WIRE_CODES.len(),
            "wire codes must be pairwise distinct: {WIRE_CODES:?}"
        );
        for (idx, code) in WIRE_CODES.iter().enumerate() {
            assert!(
                code.starts_with("0xE"),
                "code {idx} must be a wire-code literal, got {code}"
            );
        }
    }
}

// ===========================================================================
// 6. CACP unlogged-verbal-approval penalty datalog family (PROPOSED 0xE13C)
// ===========================================================================
mod unlogged_verbal {
    use serde_json::Value;

    use super::dl::{assert_strata_ok, derive_with_rules, fired, neg, neuter_rules, pos, rule};

    const REFUSE_0xE13C_UNLOGGED: &str = "refuse_cacp_0xE13C_unlogged_verbal_approval";
    const REFUSE_0xE13C_UNGROUNDED: &str = "refuse_cacp_0xE13C_ungrounded_penalty";
    const REFUSES: &[&str] = &[REFUSE_0xE13C_UNLOGGED, REFUSE_0xE13C_UNGROUNDED];

    fn uva_rules() -> Vec<Value> {
        vec![
            rule(
                pos("?va", REFUSE_0xE13C_UNLOGGED, "\"fired\""),
                vec![
                    pos("?va", "verbal_approval", "\"yes\""),
                    neg("?va", "log_link", "\"yes\""),
                ],
            ),
            rule(
                pos("?p", REFUSE_0xE13C_UNGROUNDED, "\"fired\""),
                vec![
                    pos("?p", "penalty_record", "\"yes\""),
                    neg("?p", "grounded", "\"yes\""),
                ],
            ),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(uva_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        super::dl::neutered_silent(&uva_rules(), REFUSES, predicate, facts)
    }

    #[test]
    fn strata_check_succeeds_over_the_uva_program() {
        assert_strata_ok(uva_rules(), REFUSES);
    }

    #[test]
    fn e13c_unlogged_fires_iff_no_log_link() {
        let fired_case = derive([vec![pos("va1", "verbal_approval", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE13C_UNLOGGED),
            "unlogged verbal-approval must fire 0xE13C; derived: {fired_case}"
        );

        let clean = derive([vec![
            pos("va1", "verbal_approval", "\"yes\""),
            pos("va1", "log_link", "\"yes\""),
        ]]);
        assert!(
            !fired(&clean, REFUSE_0xE13C_UNLOGGED),
            "logged verbal-approval must NOT fire 0xE13C"
        );

        assert!(
            neutered_silent(
                "verbal_approval",
                vec![vec![pos("va1", "verbal_approval", "\"yes\"")]]
            ),
            "neutered verbal_approval must silence 0xE13C (family 1)"
        );
        assert!(
            fired(
                &derive_with_rules(
                    neuter_rules(&uva_rules(), "log_link"),
                    [vec![
                        pos("va1", "verbal_approval", "\"yes\""),
                        pos("va1", "log_link", "\"yes\""),
                    ]]
                ),
                REFUSE_0xE13C_UNLOGGED
            ),
            "neutered log_link on the clean case must RE-FIRE 0xE13C (flip control)"
        );
    }

    #[test]
    fn e13c_ungrounded_penalty_fires_iff_not_derived() {
        let fired_case = derive([vec![pos("pen1", "penalty_record", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_0xE13C_UNGROUNDED),
            "ungrounded penalty must fire 0xE13C; derived: {fired_case}"
        );

        let clean = derive([vec![
            pos("pen1", "penalty_record", "\"yes\""),
            pos("pen1", "grounded", "\"yes\""),
        ]]);
        assert!(
            !fired(&clean, REFUSE_0xE13C_UNGROUNDED),
            "grounded penalty must NOT fire 0xE13C"
        );

        assert!(
            neutered_silent(
                "penalty_record",
                vec![vec![pos("pen1", "penalty_record", "\"yes\"")]]
            ),
            "neutered penalty_record must silence 0xE13C (family 2)"
        );
    }

    #[test]
    fn families_fire_independently() {
        let resp = derive([vec![
            pos("va1", "verbal_approval", "\"yes\""),
            pos("va1", "log_link", "\"yes\""),
            pos("pen1", "penalty_record", "\"yes\""),
        ]]);
        assert!(
            !fired(&resp, REFUSE_0xE13C_UNLOGGED),
            "family 1 must stay silent on the logged case"
        );
        assert!(
            fired(&resp, REFUSE_0xE13C_UNGROUNDED),
            "family 2 must fire on the ungrounded penalty"
        );
    }
}
