//! JTBD cross-product benchmark court: safe ontology-to-DDL projection.
//!
//! Job to be done:
//!   Project ontologies to PostgreSQL / DuckDB DDL safely across valid schemas
//!   and hostile/malformed inputs with zero SQL-injection escapes, deterministic
//!   byte-for-byte emission, and typed `DdlRefusal` rejection.
//!
//! Matrix cells:
//!   - `duckdb_valid`                     (`#[cfg(feature = "duckdb")]`)
//!   - `duckdb_newline_model_name_refused`(`#[cfg(feature = "duckdb")]`)
//!   - `duckdb_nul_ident_refused`         (`#[cfg(feature = "duckdb")]`)
//!   - `duckdb_fk_pk_mismatch_refused`    (`#[cfg(feature = "duckdb")]`)
//!   - `sql_valid`                        (unconditional)
//!   - `dm_ctas_refused`                  (`#[cfg(feature = "duckdb")]`)
//!   - `dm_block_comment_refused`         (`#[cfg(feature = "duckdb")]`)
//!   - `dm_dollar_quote_refused`          (`#[cfg(feature = "duckdb")]`)
//!
//! Note: `direct_mapping` and `storage_duckdb` are gated by `#[cfg(feature = "duckdb")]`
//! in `src/ddl/mod.rs`, and `direct_mapping::split_statements` is private; pure
//! `storage_sql` checks remain unconditional.

use std::time::Instant;

use graphlaw::ddl::refusal::DdlRefusal;
use graphlaw::ddl::storage_sql;
use graphlaw::ddl::{Column, Model, Table};

#[derive(Debug)]
struct CellResult {
    cell: &'static str,
    outcome: &'static str,
    elapsed_us: u128,
    detail: String,
}

fn col(name: &str, xsd: &str, not_null: bool, pk: bool, r: Option<(&str, &str)>) -> Column {
    Column {
        name: name.into(),
        xsd: xsd.into(),
        not_null,
        primary_key: pk,
        references: r.map(|(t, c)| (t.to_string(), c.to_string())),
    }
}

fn valid_model(model_name: &str) -> Model {
    Model {
        name: model_name.into(),
        tables: vec![
            Table {
                name: "orders".into(),
                pred: None,
                columns: vec![
                    col("order_id", "integer", true, true, None),
                    col(
                        "customer_id",
                        "integer",
                        true,
                        false,
                        Some(("customer", "id")),
                    ),
                    col("note", "string", false, false, None),
                ],
            },
            Table {
                name: "customer".into(),
                pred: None,
                columns: vec![
                    col("id", "integer", true, true, None),
                    col("name", "string", true, false, None),
                    col("active", "boolean", true, false, None),
                ],
            },
        ],
        ..Model::default()
    }
}

fn sqli_quoted_model() -> Model {
    Model {
        name: "sqli_escape_probe".into(),
        tables: vec![Table {
            name: "user\"; DROP TABLE customer; --".into(),
            pred: None,
            columns: vec![
                col("id", "integer", true, true, None),
                col("note\"injected", "string", false, false, None),
            ],
        }],
        ..Model::default()
    }
}

fn record_cell(cell: &'static str, f: impl FnOnce() -> (&'static str, String)) -> CellResult {
    let start = Instant::now();
    let (outcome, detail) = f();
    let elapsed_us = start.elapsed().as_micros();
    CellResult {
        cell,
        outcome,
        elapsed_us,
        detail,
    }
}

fn print_report(results: &[CellResult]) {
    eprintln!("--- jtbd_ddl_projection_matrix ---");
    for r in results {
        eprintln!(
            "{:<34} | {:<8} | {:>6} us | {}",
            r.cell, r.outcome, r.elapsed_us, r.detail
        );
    }
}

fn assert_no_unquoted_sqli(ddl: &str) {
    // Embedded double-quote must be doubled (`""`) inside a double-quoted identifier.
    assert!(
        ddl.contains("\"user\"\"; DROP TABLE customer; --\""),
        "expected doubled-quote escaped identifier in DDL:\n{ddl}"
    );
    assert!(
        ddl.contains("\"note\"\"injected\""),
        "expected doubled-quote escaped column in DDL:\n{ddl}"
    );
    // Walk top-level characters outside double-quoted identifiers (respecting `""` escapes)
    // and confirm no extra SQL statement or DROP TABLE keyword escaped the quotes.
    let mut outside = String::with_capacity(ddl.len());
    let mut chars = ddl.chars().peekable();
    let mut in_quote = false;
    while let Some(c) = chars.next() {
        if in_quote {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                } else {
                    in_quote = false;
                }
            }
        } else if c == '"' {
            in_quote = true;
        } else {
            outside.push(c);
        }
    }
    assert!(
        !outside.to_ascii_uppercase().contains("DROP TABLE"),
        "SQL injection breakout detected outside quoted identifiers:\n{ddl}"
    );
    let outside_body: String = outside
        .lines()
        .filter(|l| !l.starts_with("-- graphlaw ddl:"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !outside_body.contains("--"),
        "comment injection breakout detected outside quoted identifiers:\n{ddl}"
    );
    assert_eq!(
        outside_body.matches(';').count(),
        1,
        "expected exactly one SQL statement outside quotes, got:\n{ddl}"
    );
}

#[test]
fn jtbd_ddl_projection_matrix() {
    let mut results = Vec::new();

    // Unconditional cell: PostgreSQL DDL emission, determinism, dependency order, and SQLi escaping.
    results.push(record_cell("sql_valid", || {
        let model = valid_model("jtbd_court");
        let first = storage_sql::emit(&model).expect("sql_valid first emit");
        let second = storage_sql::emit(&model).expect("sql_valid second emit");
        assert_eq!(first, second, "storage_sql::emit must be deterministic");

        let parent_pos = first
            .find("CREATE TABLE \"customer\"")
            .expect("customer table emitted");
        let child_pos = first
            .find("CREATE TABLE \"orders\"")
            .expect("orders table emitted");
        assert!(
            parent_pos < child_pos,
            "referenced table must precede referrer:\n{first}"
        );
        assert!(first.contains("PRIMARY KEY (\"id\")"));
        assert!(first.contains("FOREIGN KEY (\"customer_id\") REFERENCES \"customer\" (\"id\")"));

        let escaped = storage_sql::emit(&sqli_quoted_model()).expect("sql quoted emit");
        assert_no_unquoted_sqli(&escaped);

        // Pure NUL-identifier refusal check on storage_sql (unconditional).
        let mut nul_model = valid_model("jtbd_sql_nul");
        nul_model.tables[0].name = "bad\0table".into();
        let err = storage_sql::emit(&nul_model).expect_err("storage_sql must refuse NUL ident");
        assert_eq!(err.code(), "DDL-REFUSAL-02");
        match &err {
            DdlRefusal::Malformed { detail } => assert_eq!(
                detail, "unquotable identifier \"bad\\0table\"",
                "unexpected NUL ident refusal detail: {detail}"
            ),
            other => panic!("expected Malformed for NUL ident, got {other:?}"),
        }

        (
            "PASS",
            format!("{} bytes deterministic, escaped", first.len()),
        )
    }));

    #[cfg(feature = "duckdb")]
    {
        use graphlaw::ddl::direct_mapping;
        use graphlaw::ddl::storage_duckdb;

        // 1. duckdb_valid
        results.push(record_cell("duckdb_valid", || {
            let model = valid_model("jtbd_court");
            let first = storage_duckdb::emit(&model).expect("duckdb_valid first emit");
            let second = storage_duckdb::emit(&model).expect("duckdb_valid second emit");
            assert_eq!(first, second, "storage_duckdb::emit must be deterministic");

            let parent_pos = first
                .find("CREATE TABLE \"customer\"")
                .expect("customer table emitted");
            let child_pos = first
                .find("CREATE TABLE \"orders\"")
                .expect("orders table emitted");
            assert!(
                parent_pos < child_pos,
                "referenced table must precede referrer:\n{first}"
            );
            assert!(
                first.contains("FOREIGN KEY (\"customer_id\") REFERENCES \"customer\" (\"id\")")
            );

            let escaped = storage_duckdb::emit(&sqli_quoted_model()).expect("duckdb quoted emit");
            assert_no_unquoted_sqli(&escaped);

            (
                "PASS",
                format!("{} bytes deterministic, escaped", first.len()),
            )
        }));

        // 2. duckdb_newline_model_name_refused
        results.push(record_cell("duckdb_newline_model_name_refused", || {
            for bad_name in [
                "m\nDROP TABLE customer;",
                "m\rDROP TABLE customer;",
                "m\0DROP TABLE customer;",
            ] {
                let model = valid_model(bad_name);
                let err = storage_duckdb::emit(&model)
                    .expect_err("newline/CR/NUL in model name must be refused");
                assert_eq!(err.code(), "DDL-REFUSAL-02");
                match &err {
                    DdlRefusal::Malformed { detail } => assert_eq!(
                        detail, "model: model name contains control character (\\n, \\r, or \\0)",
                        "unexpected control-char refusal detail for {bad_name:?}: {detail}"
                    ),
                    other => {
                        panic!("expected Malformed for model name {bad_name:?}, got {other:?}")
                    }
                }
            }
            ("REFUSED", "DDL-REFUSAL-02 (LF, CR, and NUL)".into())
        }));

        // 3. duckdb_nul_ident_refused
        results.push(record_cell("duckdb_nul_ident_refused", || {
            let mut bad_table = valid_model("jtbd_nul_table");
            bad_table.tables[1].name = "cust\0omer".into();
            let err_t = storage_duckdb::emit(&bad_table).expect_err("NUL table name must refuse");
            assert_eq!(err_t.code(), "DDL-REFUSAL-02");
            match &err_t {
                DdlRefusal::Malformed { detail } => assert_eq!(
                    detail, "table: table name contains NUL byte",
                    "unexpected NUL table refusal detail: {detail}"
                ),
                other => panic!("expected Malformed for NUL table name, got {other:?}"),
            }

            let mut bad_col = valid_model("jtbd_nul_col");
            bad_col.tables[1].columns[1].name = "na\0me".into();
            let err_c = storage_duckdb::emit(&bad_col).expect_err("NUL column name must refuse");
            assert_eq!(err_c.code(), "DDL-REFUSAL-02");
            match &err_c {
                DdlRefusal::Malformed { detail } => assert_eq!(
                    detail, "column: column name in customer contains NUL byte",
                    "unexpected NUL column refusal detail: {detail}"
                ),
                other => panic!("expected Malformed for NUL column name, got {other:?}"),
            }
            ("REFUSED", "DDL-REFUSAL-02 (table and column NUL)".into())
        }));

        // 4. duckdb_fk_pk_mismatch_refused
        results.push(record_cell("duckdb_fk_pk_mismatch_refused", || {
            // Incompatible type: FK is xsd:string while referenced PK is xsd:integer.
            let mut bad_type = valid_model("jtbd_fk_type");
            bad_type.tables[0].columns[1].xsd = "string".into();
            let err_type =
                storage_duckdb::emit(&bad_type).expect_err("FK type mismatch must refuse");
            assert_eq!(err_type.code(), "DDL-REFUSAL-02");
            match &err_type {
                DdlRefusal::Malformed { detail } => assert_eq!(
                    detail,
                    "foreign-key: orders.customer_id (xsd:string) references customer.id (xsd:integer) with incompatible DuckDB type",
                    "unexpected FK type mismatch detail: {detail}"
                ),
                other => panic!("expected Malformed for FK type mismatch, got {other:?}"),
            }

            // Non-PK target column: customer.name is not the primary key.
            let mut bad_target = valid_model("jtbd_fk_target");
            bad_target.tables[0].columns[1].references = Some(("customer".into(), "name".into()));
            bad_target.tables[0].columns[1].xsd = "string".into();
            let err_target =
                storage_duckdb::emit(&bad_target).expect_err("FK to non-PK column must refuse");
            assert_eq!(err_target.code(), "DDL-REFUSAL-02");
            match &err_target {
                DdlRefusal::Malformed { detail } => assert_eq!(
                    detail,
                    "foreign-key: orders.customer_id references customer.name, which is not the sole primary key",
                    "unexpected FK non-PK detail: {detail}"
                ),
                other => panic!("expected Malformed for FK to non-PK, got {other:?}"),
            }
            ("REFUSED", "DDL-REFUSAL-02 (type and non-PK)".into())
        }));

        // 5. dm_ctas_refused
        results.push(record_cell("dm_ctas_refused", || {
            for ctas in [
                "CREATE TABLE t AS SELECT 1;",
                "CREATE TABLE t AS(SELECT 1);",
                "CREATE TABLE evil AS SELECT 1 AS id;",
            ] {
                let err = direct_mapping::from_sql_ddl(ctas).expect_err("CTAS must be refused");
                assert_eq!(err.code(), "DDL-REFUSAL-01");
                match &err {
                    DdlRefusal::Unsupported { construct } => assert!(
                        construct.starts_with("only CREATE TABLE lifts: "),
                        "expected is_create_table refusal for {ctas:?}, got {construct:?}"
                    ),
                    other => panic!("expected Unsupported for CTAS {ctas:?}, got {other:?}"),
                }
            }
            ("REFUSED", "DDL-REFUSAL-01 (CTAS variants)".into())
        }));

        // 6. dm_block_comment_refused
        results.push(record_cell("dm_block_comment_refused", || {
            let err =
                direct_mapping::from_sql_ddl("CREATE TABLE t (id INTEGER) /* ; DROP TABLE t */;")
                    .expect_err("block comment must be refused");
            assert_eq!(err.code(), "DDL-REFUSAL-01");
            match &err {
                DdlRefusal::Unsupported { construct } => assert_eq!(
                    construct, "block comments (/* ... */) are not allowed",
                    "unexpected block comment refusal construct: {construct:?}"
                ),
                other => panic!("expected Unsupported for block comment, got {other:?}"),
            }
            ("REFUSED", "DDL-REFUSAL-01 (block comment)".into())
        }));

        // 7. dm_dollar_quote_refused
        results.push(record_cell("dm_dollar_quote_refused", || {
            let err = direct_mapping::from_sql_ddl(
                "CREATE TABLE t (id INTEGER DEFAULT $$1; DROP TABLE t$$);",
            )
            .expect_err("dollar-quote must be refused");
            assert_eq!(err.code(), "DDL-REFUSAL-01");
            match &err {
                DdlRefusal::Unsupported { construct } => assert_eq!(
                    construct,
                    "dollar-quoted strings ($$ ... $$ or $tag$ ... $tag$) are not allowed",
                    "unexpected dollar-quote refusal construct: {construct:?}"
                ),
                other => panic!("expected Unsupported for dollar-quote, got {other:?}"),
            }
            ("REFUSED", "DDL-REFUSAL-01 (dollar-quote)".into())
        }));
    }

    print_report(&results);
}
