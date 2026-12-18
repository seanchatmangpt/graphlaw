//! Joe Armstrong-style JTBD cross-product benchmark court for RDF SQL-AST compilation security.
//!
//! Job: Compile RDF SQL-AST safely with zero injection across the 23-cell security matrix:
//!   - `select_valid`
//!   - `update_bounded_valid`
//!   - `update_unbounded_refused`
//!   - `update_sqli_integer_tautology_refused`
//!   - `delete_duplicate_where_refused`
//!   - `custom_integer_iri_refused`
//!   - `empty_all_digits_refused`
//!   - `deep_composite_in_binary_refused`
//!   - `xsd_string_digits_stays_quoted`
//!   - `update_string_quote_escaped`
//!   - `update_nul_byte_in_string_refused`
//!   - `update_custom_integer_uppercase_refused`
//!   - `update_integer_overflow_refused`
//!   - `delete_mixed_where_column_dup_refused`
//!   - `select_sqli_identifier_comment_refused`
//!   - `select_sqli_identifier_comment_ast_refused`
//!   - `select_custom_integer_iri_refused`
//!   - `select_xsd_double_nan_refused`
//!   - `select_xsd_double_inf_refused`
//!   - `select_invalid_boolean_refused`
//!   - `composite_at_max_depth_minus_one_valid`
//!   - `composite_at_max_depth_refused`
//!   - `columns_nul_byte_refused`
//!
//! Every valid query must compile cleanly with a verifiable `admission_seal`.
//! Every injection, bypass, duplicate-clause, or excessive-depth case must fail closed with `Err`.
//! Each cell measures elapsed microseconds with `std::time::Instant`.

use std::time::Instant;

use graphlaw::sql_ast::{
    Operator, RefusalCode, SQL_AST_MAX_DEPTH, SelectItem, SelectStatement, SqlExpr, SqlLiteral,
    TableRef, compile_turtle, refusal_arm,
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
        expected_sql: &'static str,
        cacheable: bool,
    },
    Refused {
        code: RefusalCode,
        shape_id: u16,
        message_contains: &'static str,
    },
}

struct CellOutput {
    sql: String,
    seal_ok: bool,
    tamper_rejected: bool,
    cacheable: bool,
}

struct Cell {
    name: &'static str,
    expected: ExpectedOutcome,
    run: fn() -> Result<CellOutput, (RefusalCode, u16, String)>,
}

fn run_turtle(doc: String) -> Result<CellOutput, (RefusalCode, u16, String)> {
    match compile_turtle(&doc) {
        Ok(cq) => {
            let seal_ok = cq.verify_seal();
            let mut tampered = cq.clone();
            let mut bytes = tampered.sql.into_bytes();
            assert!(!bytes.is_empty(), "compiled SQL must be non-empty");
            bytes[0] ^= 0x01;
            tampered.sql =
                String::from_utf8(bytes).expect("flipped ASCII byte remains valid UTF-8");
            let tamper_rejected = !tampered.verify_seal();
            Ok(CellOutput {
                sql: cq.sql,
                seal_ok,
                tamper_rejected,
                cacheable: cq.cacheable,
            })
        }
        Err(err) => Err((err.code, err.ctx.shape_id, err.to_string())),
    }
}

fn run_deep_composite_at(depth: usize) -> Result<CellOutput, (RefusalCode, u16, String)> {
    let expr = deep_composite_in_binary(depth);
    match expr.validate_composite() {
        Ok(()) => Ok(CellOutput {
            sql: "validated".to_string(),
            seal_ok: true,
            tamper_rejected: true,
            cacheable: false,
        }),
        Err(err) => Err((err.code, err.ctx.shape_id, err.to_string())),
    }
}

fn run_deep_composite() -> Result<CellOutput, (RefusalCode, u16, String)> {
    run_deep_composite_at(SQL_AST_MAX_DEPTH + 2)
}

fn select_where_literal(lit: &str) -> String {
    format!(
        "{PREFIXES}\
<http://example.org/q> a sql:SelectStatement ;\n\
    sql:statementIndex \"0\"^^xsd:integer ;\n\
    sql:selectList ( [ sql:columnName \"id\" ] ) ;\n\
    sql:fromTable [ sql:tableName \"accounts\" ] ;\n\
    sql:whereClause [\n\
        sql:operator sql:Equals ;\n\
        sql:leftOperand [ sql:columnName \"val\" ] ;\n\
        sql:rightOperand [ sql:literalValue {lit} ] ] ."
    )
}

fn select_with_table(table: &str) -> String {
    format!(
        "{PREFIXES}\
<http://example.org/q> a sql:SelectStatement ;\n\
    sql:statementIndex \"0\"^^xsd:integer ;\n\
    sql:selectList ( [ sql:columnName \"id\" ] ) ;\n\
    sql:fromTable [ sql:tableName \"{table}\" ] ."
    )
}

fn update_assign_where(assign_value: &str, where_clause: &str) -> String {
    format!(
        "{PREFIXES}\
<http://example.org/u> a sql:UpdateStatement ;\n\
    sql:statementIndex \"0\"^^xsd:integer ;\n\
    sql:targetTable \"accounts\" ;\n\
    sql:assignColumn \"status\" ;\n\
    sql:assignValue {assign_value}{where_clause} ."
    )
}

fn delete_mixed_where_column_dup_doc() -> String {
    format!(
        "{PREFIXES}\
<http://example.org/d> a sql:DeleteStatement ;\n\
    sql:statementIndex \"0\"^^xsd:integer ;\n\
    sql:targetTable \"accounts\" ;\n\
    sql:whereColumn \"id\" ;\n\
    sql:whereColumn [ sql:columnName \"tenant_id\" ] ;\n\
    sql:whereValue \"42\"^^xsd:integer ."
    )
}

fn run_select_ident_comment_compile() -> Result<CellOutput, (RefusalCode, u16, String)> {
    let stmt = SelectStatement {
        ctes: Vec::new(),
        from: TableRef {
            name: "accounts--".to_string(),
            alias: None,
            schema: None,
        },
        joins: Vec::new(),
        select_list: vec![SelectItem::Expr(SqlExpr::ColumnRef {
            column: "id".to_string(),
            table_alias: None,
        })],
        where_clause: None,
        group_by: Vec::new(),
        having: None,
        order_by: Vec::new(),
        limit: None,
        offset: None,
        qualify: None,
    };
    match stmt.compile() {
        Ok(cq) => {
            let seal_ok = cq.verify_seal();
            Ok(CellOutput {
                sql: cq.sql,
                seal_ok,
                tamper_rejected: true,
                cacheable: cq.cacheable,
            })
        }
        Err(err) => Err((err.code, err.ctx.shape_id, err.to_string())),
    }
}

fn run_columns_nul() -> Result<CellOutput, (RefusalCode, u16, String)> {
    let stmt = SelectStatement {
        ctes: Vec::new(),
        from: TableRef {
            name: "accounts".to_string(),
            alias: None,
            schema: None,
        },
        joins: Vec::new(),
        select_list: vec![SelectItem::Columns("acct\0_.*".to_string())],
        where_clause: None,
        group_by: Vec::new(),
        having: None,
        order_by: Vec::new(),
        limit: None,
        offset: None,
        qualify: None,
    };
    match stmt.compile() {
        Ok(cq) => {
            let seal_ok = cq.verify_seal();
            Ok(CellOutput {
                sql: cq.sql,
                seal_ok,
                tamper_rejected: true,
                cacheable: cq.cacheable,
            })
        }
        Err(err) => Err((err.code, err.ctx.shape_id, err.to_string())),
    }
}

fn security_matrix() -> Vec<Cell> {
    vec![
        Cell {
            name: "select_valid",
            expected: ExpectedOutcome::Valid {
                expected_sql: "SELECT id FROM accounts",
                cacheable: true,
            },
            run: || run_turtle(select_valid_doc()),
        },
        Cell {
            name: "update_bounded_valid",
            expected: ExpectedOutcome::Valid {
                expected_sql: "UPDATE accounts SET status = 'frozen' WHERE id = 42",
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
                // SHACL gate now preserves [REFUSAL-05] as RefusalCode::UnboundedMutation
                // with refusal_arm::UNBOUNDED_MUTATION instead of wrapping it in MalformedAst.
                code: RefusalCode::UnboundedMutation,
                shape_id: refusal_arm::UNBOUNDED_MUTATION,
                message_contains: "[REFUSAL-05] UnboundedMutationRefusal:",
            },
            run: || run_turtle(update_doc("")),
        },
        Cell {
            name: "update_sqli_integer_tautology_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::LiteralNotInt,
                shape_id: 0,
                message_contains: "1 OR 1=1",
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
                code: RefusalCode::MalformedAst,
                shape_id: refusal_arm::DUP_CLAUSE_PREDICATE,
                message_contains: "whereColumn",
            },
            run: || run_turtle(delete_duplicate_where_doc()),
        },
        Cell {
            name: "custom_integer_iri_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::LiteralNotInt,
                shape_id: 0,
                message_contains: "http://evil.example/integer",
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
                code: RefusalCode::LiteralNotInt,
                shape_id: 0,
                message_contains: "does not parse as an integer",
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
                code: RefusalCode::MalformedAst,
                shape_id: refusal_arm::COMPOSITE_DEPTH,
                message_contains: "depth 65 exceeds the cap of 64",
            },
            run: run_deep_composite,
        },
        Cell {
            name: "xsd_string_digits_stays_quoted",
            expected: ExpectedOutcome::Valid {
                expected_sql: "UPDATE accounts SET status = '42' WHERE id = 1",
                cacheable: false,
            },
            run: || {
                run_turtle(update_assign_where(
                    "\"42\"^^xsd:string",
                    " ;\n    sql:whereColumn \"id\" ;\n    sql:whereValue \"1\"^^xsd:integer",
                ))
            },
        },
        Cell {
            name: "update_string_quote_escaped",
            expected: ExpectedOutcome::Valid {
                expected_sql: "UPDATE accounts SET status = 'o''brien' WHERE id = 1",
                cacheable: false,
            },
            run: || {
                run_turtle(update_assign_where(
                    "\"o'brien\"",
                    " ;\n    sql:whereColumn \"id\" ;\n    sql:whereValue \"1\"^^xsd:integer",
                ))
            },
        },
        Cell {
            name: "update_nul_byte_in_string_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::MalformedAst,
                shape_id: refusal_arm::LEGACY_MESSAGE,
                message_contains: "NUL byte forbidden",
            },
            run: || {
                run_turtle(update_assign_where(
                    "\"a\0b\"",
                    " ;\n    sql:whereColumn \"id\" ;\n    sql:whereValue \"1\"^^xsd:integer",
                ))
            },
        },
        Cell {
            name: "update_custom_integer_uppercase_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::LiteralNotInt,
                shape_id: 0,
                message_contains: "XMLSchema#INTEGER",
            },
            run: || {
                run_turtle(update_doc(
                    " ;\n    sql:whereColumn \"id\" ;\n    sql:whereValue \"1 OR 1=1\"^^<http://www.w3.org/2001/XMLSchema#INTEGER>",
                ))
            },
        },
        Cell {
            name: "update_integer_overflow_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::LiteralNotInt,
                shape_id: 0,
                message_contains: "999999999999999999999999999999",
            },
            run: || {
                run_turtle(update_doc(
                    " ;\n    sql:whereColumn \"id\" ;\n    sql:whereValue \"999999999999999999999999999999\"^^xsd:integer",
                ))
            },
        },
        Cell {
            name: "delete_mixed_where_column_dup_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::MalformedAst,
                shape_id: refusal_arm::DUP_CLAUSE_PREDICATE,
                message_contains: "whereColumn",
            },
            run: || run_turtle(delete_mixed_where_column_dup_doc()),
        },
        Cell {
            name: "select_sqli_identifier_comment_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::MalformedAst,
                shape_id: refusal_arm::SHACL_VIOLATIONS,
                message_contains: "[REFUSAL-01] MalformedAstRefusal:",
            },
            run: || run_turtle(select_with_table("accounts--")),
        },
        Cell {
            name: "select_sqli_identifier_comment_ast_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::InvalidIdentifier,
                shape_id: 0,
                message_contains: "accounts--",
            },
            run: run_select_ident_comment_compile,
        },
        Cell {
            name: "select_custom_integer_iri_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::LiteralNotInt,
                shape_id: 0,
                message_contains: "http://evil.example/integer",
            },
            run: || {
                run_turtle(select_where_literal(
                    "\"1 OR 1=1\"^^<http://evil.example/integer>",
                ))
            },
        },
        Cell {
            name: "select_xsd_double_nan_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::LiteralNotFloat,
                shape_id: 0,
                message_contains: "NaN",
            },
            run: || run_turtle(select_where_literal("\"NaN\"^^xsd:double")),
        },
        Cell {
            name: "select_xsd_double_inf_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::LiteralNotFloat,
                shape_id: 0,
                message_contains: "inf",
            },
            run: || run_turtle(select_where_literal("\"inf\"^^xsd:double")),
        },
        Cell {
            name: "select_invalid_boolean_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::MalformedAst,
                shape_id: refusal_arm::LEGACY_MESSAGE,
                message_contains: "invalid xsd:boolean lexical",
            },
            run: || run_turtle(select_where_literal("\"true OR 1=1\"^^xsd:boolean")),
        },
        Cell {
            name: "composite_at_max_depth_minus_one_valid",
            expected: ExpectedOutcome::Valid {
                expected_sql: "validated",
                cacheable: false,
            },
            run: || run_deep_composite_at(SQL_AST_MAX_DEPTH - 1),
        },
        Cell {
            name: "composite_at_max_depth_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::MalformedAst,
                shape_id: refusal_arm::COMPOSITE_DEPTH,
                message_contains: "depth 65 exceeds the cap of 64",
            },
            run: || run_deep_composite_at(SQL_AST_MAX_DEPTH),
        },
        Cell {
            name: "columns_nul_byte_refused",
            expected: ExpectedOutcome::Refused {
                code: RefusalCode::MalformedAst,
                shape_id: refusal_arm::COLUMNS_PATTERN,
                message_contains: "acct\0_.*",
            },
            run: run_columns_nul,
        },
    ]
}

#[test]
fn jtbd_sql_ast_security_matrix_court() {
    let cells = security_matrix();
    assert_eq!(
        cells.len(),
        23,
        "matrix must cover all 23 JTBD security cells"
    );

    for cell in &cells {
        let start = Instant::now();
        let outcome = (cell.run)();
        let elapsed_us = start.elapsed().as_micros();

        match (&cell.expected, outcome) {
            (
                ExpectedOutcome::Valid {
                    expected_sql,
                    cacheable,
                },
                Ok(out),
            ) => {
                assert_eq!(
                    out.sql, *expected_sql,
                    "cell `{}`: expected exact SQL `{expected_sql}`, got `{}`",
                    cell.name, out.sql
                );
                assert!(
                    out.seal_ok,
                    "cell `{}`: valid compiled query must carry a verifiable admission_seal",
                    cell.name
                );
                assert!(
                    out.tamper_rejected,
                    "cell `{}`: flipping a byte in compiled SQL must invalidate verify_seal()",
                    cell.name
                );
                assert_eq!(
                    out.cacheable, *cacheable,
                    "cell `{}`: unexpected cacheable flag",
                    cell.name
                );
                println!(
                    "JTBD_CELL {} => PASS (valid, {} us) sql={}",
                    cell.name, elapsed_us, out.sql
                );
            }
            (ExpectedOutcome::Valid { .. }, Err((code, shape_id, msg))) => {
                panic!(
                    "cell `{}`: expected valid compile, got Err({code:?}, shape_id={shape_id}, {msg}) in {elapsed_us} us",
                    cell.name
                );
            }
            (
                ExpectedOutcome::Refused {
                    code,
                    shape_id,
                    message_contains,
                },
                Err((actual_code, actual_shape, msg)),
            ) => {
                assert_eq!(
                    actual_code, *code,
                    "cell `{}`: expected refusal code {code:?}, got {actual_code:?} ({msg})",
                    cell.name
                );
                assert_eq!(
                    actual_shape, *shape_id,
                    "cell `{}`: expected shape_id {shape_id}, got {actual_shape} ({msg})",
                    cell.name
                );
                assert!(
                    msg.contains(message_contains),
                    "cell `{}`: expected refusal message containing `{message_contains}`, got `{msg}`",
                    cell.name
                );
                println!(
                    "JTBD_CELL {} => PASS (refused {:?}/shape={}, {} us)",
                    cell.name, actual_code, actual_shape, elapsed_us
                );
            }
            (ExpectedOutcome::Refused { .. }, Ok(out)) => {
                panic!(
                    "cell `{}`: injection/bypass/depth case MUST fail closed with Err, got Ok({}) in {elapsed_us} us",
                    cell.name, out.sql
                );
            }
        }
    }
}
