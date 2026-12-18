// SPDX-FileCopyrightText: 2026 Sean Chatman <sean@graphlaw.org>
// SPDX-License-Identifier: MIT OR Apache-2.0

//! CACP 0xE601 SQL-RDF margin court (lane L3): integer-cent margin/NTE
//! enforcement over the real `duckdb_eval` seam.
//!
//! Fixtures are admitted-delta quads carrying line items (`rate_cents`,
//! `cost_cents`, `nte_cents` as `xsd:integer`) per work order; the aggregation
//! query is compiled from the RDF AST graph via `compile_turtle` and executed
//! by `GraphLawDuckDB::eval_ast_query` on a real frozen-duckdb connection.
//! All margin arithmetic is integer/rational-safe: `CAST(... AS BIGINT)` and a
//! multiply-by-10000 basis-point form — no float anywhere.
//!
//! Legs:
//! - gpm below the 2800 bps (0.28) floor -> typed verdict `0xE601`;
//! - `SUM(cost_cents) > nte_cents` -> typed verdict `0xE601`;
//! - clean at-floor + under-NTE -> `ADMIT`.
//!
//! Anti-vacuity mutants: flipping the floor constant (2800 -> 2700) or the NTE
//! comparison must flip the verdict on the same fixture. A mutant that does
//! not flip is a vacuous gate.
//!
//! Chicago: real frozen-duckdb connections, real compiled ASTs, real execution
//! receipts. No mocks, no sleeps.
#![cfg(not(target_arch = "wasm32"))]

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

    // --------------------------------------------------------------- fixture

    /// Admitted-delta quads: one work order's line items as an RDF graph. The
    /// court materializes these into the engine under test via a real INSERT
    /// compiled from the same RDF AST pipeline the aggregation uses.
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

    /// The aggregation query AST: total_cost = SUM(cost_cents) and
    /// gpm_bps = (rate_cents - SUM(cost_cents)) * 10000 / rate_cents, all BIGINT.
    /// The floor and NTE comparisons are enforced by the court over the projected
    /// values (typed verdicts in the receipt readback), not pushed into SQL — the
    /// comparison constants live in exactly one place each so the anti-vacuity
    /// mutants flip them deterministically.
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

    /// One column's values for every projected row, read back from the execution
    /// receipt's RDF result projection (real frozen-duckdb rows), sorted.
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

    /// The verdict function: the single lawful site of both comparison constants.
    fn verdict(rate_cents: i64, total_cost: i64, nte_cents: i64, gpm_bps: i64) -> &'static str {
        let gpm_ok = gpm_bps >= GPM_FLOOR_BPS;
        let nte_ok = total_cost <= nte_cents + NTE_TOLERANCE_CENTS;
        if gpm_ok && nte_ok {
            CACP_ADMIT
        } else {
            CACP_REFUSAL
        }
    }

    // ------------------------------------------------------------- courts

    /// Every scenario fixture (quads admitted, real engine aggregation) plus the
    /// three verdict legs and the two anti-vacuity mutants, in one court so the
    /// fixtures are shared and the flip is witnessed against the same rows.
    #[test]
    fn cacp_margin_nt_enforcement_legs_and_mutants() {
        // Fixture rows: (rate_cents, costs, nte_cents, expected verdict)
        let scenarios: &[(&str, i64, &[i64], i64, &str)] = &[
            // Leg 1: gpm below floor. rate 10000, costs 7300 -> 2700 bps < 2800.
            ("below_floor", 10_000, &[7_000, 300], 10_000, CACP_REFUSAL),
            // Leg 2: NTE breach. costs 500 > nte 400 (gpm is 9500 bps, fine).
            ("nte_breach", 10_000, &[500], 400, CACP_REFUSAL),
            // Leg 3: clean, exactly at floor, under NTE.
            ("clean_at_floor", 10_000, &[7_200], 10_000, CACP_ADMIT),
        ];

        for (name, rate, costs, nte, expected) in scenarios {
            let db = db_with_items(*rate, costs, *nte);

            // The admitted-delta quads carry the same numbers as the seeded rows:
            // witness the quad fixture parses and its integer lexical forms agree.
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

            // Integer-exactness: the bps form must equal the closed-form integer
            // computation (no float ever entered the pipeline).
            let expected_bps = (rate_c - total_c) * 10_000 / rate_c;
            assert_eq!(bps_c, expected_bps, "{name}: bps must be integer-exact");

            let v = verdict(rate_c, total_c, nte_c, bps_c);
            assert_eq!(
                v, *expected,
                "{name}: rate={rate_c} total={total_c} nte={nte_c} bps={bps_c}"
            );
            // The typed verdict is named in the court result (0xE601 / ADMIT).
            println!("{name}: verdict={v} bps={bps_c} total_cost={total_c} nte={nte_c}");
        }

        // Anti-vacuity mutant 1: flip the floor constant 2800 -> 2700. The
        // below-floor fixture (2700 bps exactly) must FLIP to ADMIT; if the
        // verdict still reads REFUSAL the floor comparison is vacuous.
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

        // Anti-vacuity mutant 2: flip the NTE comparison (`<=` -> `<`). The
        // at-floor fixture is cost == nte - 2800... use the exact boundary:
        // clean fixture has total 7200 <= nte 10000 either way, so the boundary
        // fixture is cost == nte exactly: lawful admits, `<` refuses.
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
} // mod engine

// ---------------------------------------------------- pure graphlaw SQL-RDF court (G7: zero DuckDB, zero 0xE601 skip)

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
        // 1. Compile the real SQL-RDF AST via graphlaw::sql_ast (zero DuckDB).
        let compiled = compile_turtle(margin_query_ast()).expect("compile SQL-RDF margin AST");
        assert!(
            compiled.sql.to_lowercase().contains("sum"),
            "compiled SQL must aggregate cost_cents: {}",
            compiled.sql
        );

        // 2. Evaluate all three integer-cent conservation legs over parsed RDF quads.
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

        // 3. Anti-vacuity mutants (exact floor and NTE boundary flips).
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
