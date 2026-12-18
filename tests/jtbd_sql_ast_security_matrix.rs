//! Joe Armstrong-style JTBD cross-product benchmark court for RDF SQL-AST compilation security.
//!
//! Job: Compile RDF SQL-AST safely with zero injection across the 8-cell security matrix:
//!   - `select_valid`
//!   - `update_bounded_valid`
//!   - `update_unbounded_refused`
//!   - `update_sqli_integer_tautology_refused`
//!   - `delete_duplicate_where_refused`
//!   - `custom_integer_iri_refused`
//!   - `empty_all_digits_refused`
//!   - `deep_composite_in_binary_refused`
//!
//! Every valid query must compile cleanly with a verifiable `admission_seal`.
//! Every injection, bypass, duplicate-clause, or excessive-depth case must fail closed with `Err`.
//! Each cell measures elapsed microseconds with `std::time::Instant`.

use std::time::Instant;

use graphlaw::sql_ast::{
    Operator, RefusalCode, SQL_AST_MAX_DEPTH, SqlExpr, SqlLiteral, compile_turtle, refusal_arm,
};

const PREFIXES: &str = "\
@prefix sql: <http://graphlaw.org/sql#> .\n\
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n";

fn select_valid_doc() -> String {
    format!(
        "{PREFIXES}\
<http://example.org/q> a sql:SelectStatement ;\n\
    sql:statementIndex \"0\"^^xsd:integer ;\n\
    sql:selectList ( [ sql:columnName \"id\" ] ) ;\n\
    sql:fromTable [ sql:tableName \"accounts\" ] ."
    )
}

fn update_doc(where_clause: &str) -> String {
    format!(
        "{PREFIXES}\
<http://example.org/u> a sql:UpdateStatement ;\n\
    sql:statementIndex \"0\"^^xsd:integer ;\n\
    sql:targetTable \"accounts\" ;\n\
    sql:assignColumn \"status\" ;\n\
    sql:assignValue \"frozen\"{where_clause} ."
    )
}

fn delete_duplicate_where_doc() -> String {
    format!(
        "{PREFIXES}\
<http://example.org/d> a sql:DeleteStatement ;\n\
    sql:statementIndex \"0\"^^xsd:integer ;\n\
    sql:targetTable \"accounts\" ;\n\
    sql:whereColumn \"id\" ;\n\
    sql:whereColumn \"tenant_id\" ;\n\
    sql:whereValue \"42\"^^xsd:integer ."
    )
}

fn deep_composite_in_binary(depth: usize) -> SqlExpr {
    let mut inner = SqlExpr::Literal(SqlLiteral::Integer(1));
    for _ in 0..depth {
        inner = SqlExpr::ListLiteral { items: vec![inner] };
    }
    SqlExpr::Binary {
        op: Operator::Equals,
        left: Box::new(SqlExpr::ColumnRef {
            column: "payload".to_string(),
            table_alias: None,
        }),
        right: Box::new(inner),
    }
}

enum ExpectedOutcome {
    Valid {
        sql_prefix: &'static str,
        cacheable: bool,
    },
    Refused {
        code: Option<RefusalCode>,
        shape_id: Option<u16>,
    },
}

struct Cell {
    name: &'static str,
    expected: ExpectedOutcome,
    run: fn() -> Result<(String, bool, bool), (RefusalCode, u16, String)>,
}

fn run_turtle(doc: String) -> Result<(String, bool, bool), (RefusalCode, u16, String)> {
    match compile_turtle(&doc) {
        Ok(cq) => Ok((cq.sql.clone(), cq.verify_seal(), cq.cacheable)),
        Err(err) => Err((err.code, err.ctx.shape_id, err.to_string())),
    }
}

fn run_deep_composite() -> Result<(String, bool, bool), (RefusalCode, u16, String)> {
    let expr = deep_composite_in_binary(SQL_AST_MAX_DEPTH + 2);
    match expr.validate_composite() {
        Ok(()) => Ok(("validated".to_string(), false, false)),
        Err(err) => Err((err.code, err.ctx.shape_id, err.to_string())),
    }
}

fn security_matrix() -> Vec<Cell> {
    vec![
        Cell {
            name: "select_valid",
            expected: ExpectedOutcome::Valid {
                sql_prefix: "SELECT",
                cacheable: true,
            },
            run: || run_turtle(select_valid_doc()),
        },
        Cell {
            name: "update_bounded_valid",
            expected: ExpectedOutcome::Valid {
                sql_prefix: "UPDATE",
                cacheable: false,
            },
            run: || {
                run_turtle(update_doc(
                    " ;\n    sql:whereColumn \"id\" ;\n    sql:whereValue \"42\"^^xsd:integer",
                ))
            },
        },
        Cell {
            name: "update_unbounded_refused",
            expected: ExpectedOutcome::Refused {
                code: None, // SHACL or compiler layer may refuse with MalformedAst or UnboundedMutation
                shape_id: None,
            },
            run: || run_turtle(update_doc("")),
        },
        Cell {
            name: "update_sqli_integer_tautology_refused",
            expected: ExpectedOutcome::Refused {
                code: Some(RefusalCode::LiteralNotInt),
                shape_id: None,
            },
            run: || {
                run_turtle(update_doc(
                    " ;\n    sql:whereColumn \"id\" ;\n    sql:whereValue \"1 OR 1=1\"^^xsd:integer",
                ))
            },
        },
        Cell {
            name: "delete_duplicate_where_refused",
            expected: ExpectedOutcome::Refused {
                code: Some(RefusalCode::MalformedAst),
                shape_id: Some(refusal_arm::DUP_CLAUSE_PREDICATE),
            },
            run: || run_turtle(delete_duplicate_where_doc()),
        },
        Cell {
            name: "custom_integer_iri_refused",
            expected: ExpectedOutcome::Refused {
                code: Some(RefusalCode::LiteralNotInt),
                shape_id: None,
            },
            run: || {
                run_turtle(update_doc(
                    " ;\n    sql:whereColumn \"id\" ;\n    sql:whereValue \"1 OR 1=1\"^^<http://evil.example/integer>",
                ))
            },
        },
        Cell {
            name: "empty_all_digits_refused",
            expected: ExpectedOutcome::Refused {
                code: Some(RefusalCode::LiteralNotInt),
                shape_id: None,
            },
            run: || {
                run_turtle(update_doc(
                    " ;\n    sql:whereColumn \"id\" ;\n    sql:whereValue \"\"^^xsd:integer",
                ))
            },
        },
        Cell {
            name: "deep_composite_in_binary_refused",
            expected: ExpectedOutcome::Refused {
                code: Some(RefusalCode::MalformedAst),
                shape_id: Some(refusal_arm::COMPOSITE_DEPTH),
            },
            run: run_deep_composite,
        },
    ]
}

#[test]
fn jtbd_sql_ast_security_matrix_court() {
    let cells = security_matrix();
    assert_eq!(
        cells.len(),
        8,
        "matrix must cover all 8 JTBD security cells"
    );

    for cell in &cells {
        let start = Instant::now();
        let outcome = (cell.run)();
        let elapsed_us = start.elapsed().as_micros();

        match (&cell.expected, outcome) {
            (
                ExpectedOutcome::Valid {
                    sql_prefix,
                    cacheable,
                },
                Ok((sql, seal_ok, is_cacheable)),
            ) => {
                assert!(
                    sql.starts_with(sql_prefix),
                    "cell `{}`: expected SQL starting with `{sql_prefix}`, got `{sql}`",
                    cell.name
                );
                assert!(
                    seal_ok,
                    "cell `{}`: valid compiled query must carry a verifiable admission_seal",
                    cell.name
                );
                assert_eq!(
                    is_cacheable, *cacheable,
                    "cell `{}`: unexpected cacheable flag",
                    cell.name
                );
                println!(
                    "JTBD_CELL {} => PASS (valid, {} us) sql={sql}",
                    cell.name, elapsed_us
                );
            }
            (ExpectedOutcome::Valid { .. }, Err((code, shape_id, msg))) => {
                panic!(
                    "cell `{}`: expected valid compile, got Err({code:?}, shape_id={shape_id}, {msg}) in {elapsed_us} us",
                    cell.name
                );
            }
            (
                ExpectedOutcome::Refused { code, shape_id },
                Err((actual_code, actual_shape, msg)),
            ) => {
                if let Some(expected_code) = code {
                    assert_eq!(
                        actual_code, *expected_code,
                        "cell `{}`: expected refusal code {expected_code:?}, got {actual_code:?} ({msg})",
                        cell.name
                    );
                }
                if let Some(expected_shape) = shape_id {
                    assert_eq!(
                        actual_shape, *expected_shape,
                        "cell `{}`: expected shape_id {expected_shape}, got {actual_shape} ({msg})",
                        cell.name
                    );
                }
                println!(
                    "JTBD_CELL {} => PASS (refused {:?}/shape={}, {} us)",
                    cell.name, actual_code, actual_shape, elapsed_us
                );
            }
            (ExpectedOutcome::Refused { .. }, Ok((sql, _, _))) => {
                panic!(
                    "cell `{}`: injection/bypass/depth case MUST fail closed with Err, got Ok({sql}) in {elapsed_us} us",
                    cell.name
                );
            }
        }
    }
}
