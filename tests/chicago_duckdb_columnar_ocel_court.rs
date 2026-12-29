// SPDX-FileCopyrightText: 2026 Sean Chatman <sean@graphlaw.org>
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Chicago court consolidating PurRDF 5-table Parquet columnar roundtrip,
//! SQL-in-RDF execution against Parquet views, and cold-chain OCEL
//! Hive-partitioned verification. Every positive leg is paired with real
//! negative mutants (bad path/glob, SQLi identifier, corrupt Parquet,
//! tampered admission seal, invalid SHACL AST, bounded row envelope).

use graphlaw::duckdb_eval::{EvaluatorError, GraphLawDuckDB};
use graphlaw::sql_ast::{compile_turtle, validate_ast_shacl};
use purrdf_columnar::{Compression, ParquetFiles, Table, project, read};
use std::fs;
use std::path::{Path, PathBuf};

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_purrdf_parquet(ttl: &str, dir: &Path) -> std::sync::Arc<purrdf::RdfDataset> {
    let dataset =
        purrdf::parse_dataset(ttl.as_bytes(), "text/turtle", None).expect("parse turtle dataset");
    let blobs = purrdf::ContentStore::default();
    let projection = project(dataset.as_ref(), &blobs).expect("project 5-table schema");
    let columnar_write = projection
        .to_parquet(Compression::Uncompressed)
        .expect("encode parquet");
    for (table, bytes) in columnar_write.files.iter() {
        fs::write(dir.join(table.file_name()), bytes).expect("write parquet table");
    }
    dataset
}

#[test]
fn court_purrdf_columnar_duckdb_roundtrip_and_mutants() {
    let ttl = r#"
        @prefix ex: <http://example.org/> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

        ex:SovereigntyEngine a ex:System ;
            rdfs:label "GraphLaw Instant Insights" ;
            ex:vectorSpeed 1000000 ;
            ex:status "ALIVE" .

        ex:LitigationCase a ex:Case ;
            rdfs:label "In re Enterprise Audit" ;
            ex:uses ex:SovereigntyEngine .
    "#;

    let dir = TempDir::new("chicago-purrdf-columnar");
    let dataset = write_purrdf_parquet(ttl, dir.path());

    // Positive: mount 5-table views and execute relational semantic join.
    let db = GraphLawDuckDB::open_in_memory().expect("open DuckDB");
    db.register_purrdf_parquet_views(dir.path())
        .expect("register PurRDF 5-table Parquet views");

    let terms_count: i64 = db
        .raw_connection()
        .prepare("SELECT count(*) FROM terms")
        .unwrap()
        .query_row(frozen_duckdb::params![], |row| row.get(0))
        .unwrap();
    let quads_count: i64 = db
        .raw_connection()
        .prepare("SELECT count(*) FROM quads")
        .unwrap()
        .query_row(frozen_duckdb::params![], |row| row.get(0))
        .unwrap();
    assert!(terms_count > 0 && quads_count > 0);

    let join_sql = r#"
        SELECT s_term.lex AS subject, o_term.lex AS label
        FROM quads q
        JOIN terms s_term ON q.s = s_term.id
        JOIN terms p_term ON q.p = p_term.id
        JOIN terms o_term ON q.o = o_term.id
        WHERE p_term.lex = 'http://www.w3.org/2000/01/rdf-schema#label'
        ORDER BY subject;
    "#;
    let mut stmt = db.raw_connection().prepare(join_sql).unwrap();
    let results: Vec<(String, String)> = stmt
        .query_map(frozen_duckdb::params![], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(
        results,
        vec![
            (
                "http://example.org/LitigationCase".to_string(),
                "In re Enterprise Audit".to_string(),
            ),
            (
                "http://example.org/SovereigntyEngine".to_string(),
                "GraphLaw Instant Insights".to_string(),
            ),
        ]
    );

    // Positive: round-trip Parquet files back through purrdf_columnar::read.
    let mut file_array: [Vec<u8>; 5] = Default::default();
    for (i, table) in Table::ALL.iter().enumerate() {
        file_array[i] = fs::read(dir.path().join(table.file_name())).unwrap();
    }
    let columnar_read = read(&ParquetFiles::from_array(file_array.clone())).expect("read parquet");
    let orig_canon = graphlaw::canon::try_canonicalize(&dataset).expect("canon orig");
    let read_canon = graphlaw::canon::try_canonicalize(&columnar_read.dataset).expect("canon read");
    assert_eq!(orig_canon.nquads, read_canon.nquads);

    // Negative mutant 1: missing Parquet directory must fail.
    let missing_dir = dir.path().join("does_not_exist");
    let missing_err = db.register_purrdf_parquet_views(&missing_dir);
    assert!(
        matches!(missing_err, Err(EvaluatorError::DuckDb(_))),
        "expected DuckDb error for missing parquet dir, got {missing_err:?}"
    );

    // Negative mutant 2: SQLi view identifier must be refused.
    let quads_path = dir.path().join("quads.parquet");
    let sqli_err = db.register_parquet_view(
        "quads; DROP TABLE terms--",
        quads_path.to_str().unwrap(),
        false,
    );
    assert!(
        matches!(sqli_err, Err(EvaluatorError::ReceiptError(_))),
        "expected ReceiptError for SQLi view name, got {sqli_err:?}"
    );

    // Negative mutant 3: tampered Parquet payload must fail columnar read.
    let mut corrupt_array = file_array;
    let last = corrupt_array[1].len() - 1;
    corrupt_array[1][last] ^= 0xFF;
    assert!(
        read(&ParquetFiles::from_array(corrupt_array)).is_err(),
        "corrupted quads.parquet must fail read()"
    );
}

#[test]
fn court_sql_in_rdf_parquet_eval_seal_and_envelope() {
    let ttl_data = r#"
        @prefix ex: <http://example.org/> .
        @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .

        ex:contract_001 a ex:Contract ;
            rdfs:label "Sovereign Analytics Master Agreement" ;
            ex:value 150000 .

        ex:contract_002 a ex:Contract ;
            rdfs:label "Air-gapped Cloud Tenant Provision" ;
            ex:value 75000 .
    "#;

    let dir = TempDir::new("chicago-sql-rdf-parquet");
    let dataset = write_purrdf_parquet(ttl_data, dir.path());
    assert_eq!(
        dataset.quad_count(),
        6,
        "write_purrdf_parquet must parse and project all 6 contract quads"
    );

    let db = GraphLawDuckDB::open_in_memory().expect("open DuckDB");
    db.register_purrdf_parquet_views(dir.path())
        .expect("register 5-table Parquet views");

    let query_turtle = r#"
        @prefix sql: <http://graphlaw.org/sql#> .
        @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
        @prefix ex:  <http://example.org/queries#> .

        ex:ParquetJoinQuery a sql:SelectStatement ;
            sql:statementIndex 1 ;
            sql:fromTable [
                sql:tableName "quads" ;
                sql:tableAlias "q"
            ] ;
            sql:selectList (
                [ sql:columnName "s" ]
                [ sql:columnName "p" ]
                [ sql:columnName "o" ]
            ) ;
            sql:limit 10 .
    "#;

    // Positive: compile, explain, and evaluate admitted SQL-in-RDF query.
    let compiled = compile_turtle(query_turtle).expect("compile SQL AST");
    assert!(compiled.verify_seal());
    assert!(!db.explain_ast_query(&compiled).unwrap().is_empty());

    let receipt = db
        .eval_ast_query(
            "http://example.org/queries#ParquetJoinQuery",
            &compiled,
            "http://example.org/results",
            "http://example.org/vocab#",
        )
        .expect("eval AST query on Parquet views");
    assert!(receipt.rows_emitted > 1);
    assert!(!receipt.result_triples.is_empty());
    assert_ne!(receipt.query_hash, [0u8; 32]);

    // Negative mutant 1: tampered CompiledQuery SQL invalidates admission seal.
    let mut tampered = compiled.clone();
    tampered.sql = "DROP TABLE quads".to_string();
    assert!(!tampered.verify_seal());
    assert!(matches!(
        db.explain_ast_query(&tampered),
        Err(EvaluatorError::ReceiptError(_))
    ));
    assert!(matches!(
        db.eval_ast_query(
            "http://example.org/queries#ParquetJoinQuery",
            &tampered,
            "http://example.org/results",
            "http://example.org/vocab#",
        ),
        Err(EvaluatorError::ReceiptError(_))
    ));

    // Negative mutant 2: bounded row envelope refuses unbounded result sets.
    let envelope_err = db.eval_ast_query_bounded(
        "http://example.org/queries#ParquetJoinQuery",
        &compiled,
        "http://example.org/results",
        "http://example.org/vocab#",
        1,
    );
    assert!(
        matches!(
            envelope_err,
            Err(EvaluatorError::RowEnvelopeExceeded { .. })
        ),
        "expected RowEnvelopeExceeded, got {envelope_err:?}"
    );

    // Negative mutant 3: SQLi / DDL inside sql:tableName is refused at compile time.
    let sqli_query_ttl = r#"
        @prefix sql: <http://graphlaw.org/sql#> .
        @prefix ex:  <http://example.org/queries#> .

        ex:BadTable a sql:SelectStatement ;
            sql:statementIndex 1 ;
            sql:fromTable [ sql:tableName "quads; DROP TABLE terms--" ] ;
            sql:selectList ( [ sql:columnName "s" ] ) .
    "#;
    assert!(
        compile_turtle(sqli_query_ttl).is_err(),
        "SQLi tableName must be refused by compile_turtle"
    );
}

#[test]
fn court_cold_chain_ocel_parquet_shacl_and_mutants() {
    let dir = TempDir::new("chicago-ocel");
    let base_dir = dir.path().to_str().unwrap();

    let db = GraphLawDuckDB::open_in_memory().expect("open DuckDB");

    // 1. Write Hive-partitioned events and event-object relationship Parquet.
    let gen_events = format!(
        "COPY (
            SELECT 'FAC-US-01' AS facility_id, 'EVT-101' AS event_id, -18.2 AS temp_celsius, 140 AS duration_seconds
            UNION ALL
            SELECT 'FAC-US-01' AS facility_id, 'EVT-201' AS event_id, -12.4 AS temp_celsius, 450 AS duration_seconds
        ) TO '{base_dir}/events' (FORMAT PARQUET, PARTITION_BY (facility_id));"
    );
    db.raw_connection().execute_batch(&gen_events).unwrap();

    let gen_rel = format!(
        "COPY (
            SELECT 'EVT-101' AS event_id, 'BATCH-MAB-9042' AS object_id, 'contains_product' AS qualifier
            UNION ALL
            SELECT 'EVT-201' AS event_id, 'BATCH-MAB-9043' AS object_id, 'contains_product' AS qualifier
        ) TO '{base_dir}/event_object_map.parquet' (FORMAT PARQUET);"
    );
    db.raw_connection().execute_batch(&gen_rel).unwrap();

    // 2. Mount zero-copy views.
    db.register_parquet_view(
        "ocel_events",
        &format!("{base_dir}/events/**/*.parquet"),
        true,
    )
    .unwrap();
    db.register_parquet_view(
        "ocel_event_object_rel",
        &format!("{base_dir}/event_object_map.parquet"),
        false,
    )
    .unwrap();

    // 3. Positive: SHACL validate, compile, and evaluate cold-chain excursion query.
    let shapes_ttl = include_str!("../ontologies/sql-ast.ttl");
    let query_ast_ttl = r#"
        @prefix sql:  <http://graphlaw.org/sql#> .
        @prefix fn:   <http://graphlaw.org/functions#> .
        @prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
        @prefix ex:   <http://biopharma.org/queries#> .

        ex:ColdChainExcursionQuery a sql:SelectStatement ;
            sql:statementIndex 1 ;
            sql:fromTable [
                sql:tableName "ocel_events" ;
                sql:tableAlias "e"
            ] ;
            sql:joinClause [
                sql:joinType sql:InnerJoin ;
                sql:joinTable [
                    sql:tableName "ocel_event_object_rel" ;
                    sql:tableAlias "r"
                ] ;
                sql:joinCondition [
                    sql:operator sql:Equals ;
                    sql:leftOperand  [ sql:columnName "event_id" ; sql:tableAlias "e" ] ;
                    sql:rightOperand [ sql:columnName "event_id" ; sql:tableAlias "r" ]
                ]
            ] ;
            sql:selectList (
                [ sql:columnName "object_id" ; sql:tableAlias "r" ]
                [
                    sql:aliasName "max_excursion_temp" ;
                    sql:expression [
                        sql:function fn:MAX ;
                        sql:argument [ sql:columnName "temp_celsius" ; sql:tableAlias "e" ]
                    ]
                ]
                [
                    sql:aliasName "total_excursion_duration" ;
                    sql:expression [
                        sql:function fn:SUM ;
                        sql:argument [ sql:columnName "duration_seconds" ; sql:tableAlias "e" ]
                    ]
                ]
            ) ;
            sql:whereClause [
                sql:operator sql:And ;
                sql:leftOperand [
                    sql:operator sql:GreaterThan ;
                    sql:leftOperand  [ sql:columnName "temp_celsius" ; sql:tableAlias "e" ] ;
                    sql:rightOperand [ sql:literalValue "-20.0"^^xsd:double ]
                ] ;
                sql:rightOperand [
                    sql:operator sql:Equals ;
                    sql:leftOperand  [ sql:columnName "qualifier" ; sql:tableAlias "r" ] ;
                    sql:rightOperand [ sql:literalValue "contains_product"^^xsd:string ]
                ]
            ] ;
            sql:groupBy (
                [ sql:columnName "object_id" ; sql:tableAlias "r" ]
            ) .
    "#;

    validate_ast_shacl(query_ast_ttl, shapes_ttl).expect("SHACL validation must pass");
    let compiled = compile_turtle(query_ast_ttl).expect("compile cold-chain AST");
    let receipt = db
        .eval_ast_query(
            "http://biopharma.org/queries#ColdChainExcursionQuery",
            &compiled,
            "http://biopharma.org/data",
            "http://biopharma.org/vocab",
        )
        .expect("evaluate cold-chain query");
    assert_eq!(receipt.rows_emitted, 2);
    assert_ne!(receipt.query_hash, [0u8; 32]);

    // Negative mutant 1: invalid AST missing sql:fromTable must fail SHACL.
    let invalid_ast_ttl = r#"
        @prefix sql: <http://graphlaw.org/sql#> .
        @prefix ex:  <http://biopharma.org/queries#> .

        ex:MissingFromQuery a sql:SelectStatement ;
            sql:statementIndex 1 ;
            sql:selectList ( [ sql:columnName "object_id" ] ) .
    "#;
    assert!(
        validate_ast_shacl(invalid_ast_ttl, shapes_ttl).is_err(),
        "AST missing sql:fromTable must fail SHACL"
    );

    // Negative mutant 2: bad Parquet glob path must fail registration.
    assert!(matches!(
        db.register_parquet_view(
            "ocel_missing",
            &format!("{base_dir}/nonexistent/**/*.parquet"),
            true,
        ),
        Err(EvaluatorError::DuckDb(_))
    ));

    // Negative mutant 3: bounded row envelope refuses the 2-row OCEL join at max=1.
    assert!(matches!(
        db.eval_ast_query_bounded(
            "http://biopharma.org/queries#ColdChainExcursionQuery",
            &compiled,
            "http://biopharma.org/data",
            "http://biopharma.org/vocab",
            1,
        ),
        Err(EvaluatorError::RowEnvelopeExceeded { .. })
    ));
}
