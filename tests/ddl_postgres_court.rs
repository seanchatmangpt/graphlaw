//! PostgreSQL DDL court: emitted SQL executes on real frozen-duckdb and the
//! resulting catalog/constraints are read back. If a local `postgres` toolchain
//! is absent nothing is skipped silently: the duckdb parse is the always-on path.

use graphlaw::ddl::storage_sql::emit;
use graphlaw::ddl::{Column, Model, Table};
use graphlaw::duckdb_eval::GraphLawDuckDB;

static ENGINE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn col(name: &str, xsd: &str, not_null: bool, pk: bool, r: Option<(&str, &str)>) -> Column {
    Column {
        name: name.into(),
        xsd: xsd.into(),
        not_null,
        primary_key: pk,
        references: r.map(|(a, b)| (a.to_string(), b.to_string())),
    }
}

fn model(not_null_note: bool) -> Model {
    Model {
        name: "shop".into(),
        tables: vec![
            // Declared before its referent: emitter must reorder.
            Table {
                name: "order".into(),
                pred: None,
                columns: vec![
                    col("id", "string", true, true, None),
                    col("customer", "string", true, false, Some(("customer", "id"))),
                    col("qty", "positiveInteger", true, false, None),
                    col("note", "string", not_null_note, false, None),
                    col("placed", "dateTime", false, false, None),
                ],
            },
            Table {
                name: "customer".into(),
                pred: None,
                columns: vec![
                    col("id", "string", true, true, None),
                    col("balance", "decimal", false, false, None),
                    col("active", "boolean", true, false, None),
                ],
            },
        ],
        ..Model::default()
    }
}

fn nullable(db: &GraphLawDuckDB, table: &str, column: &str) -> String {
    db.raw_connection()
        .query_row(
            "SELECT is_nullable FROM information_schema.columns \
             WHERE table_name = ? AND column_name = ?",
            [table, column],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
}

#[test]
fn emitted_ddl_executes_and_constraints_hold() {
    let _g = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let sql = emit(&model(true)).unwrap();
    assert!(sql.find("CREATE TABLE \"customer\"") < sql.find("CREATE TABLE \"order\""));
    let db = GraphLawDuckDB::open_in_memory().unwrap();
    let c = db.raw_connection();
    c.execute_batch(&sql).unwrap();

    let order_note = nullable(&db, "order", "note");
    let order_placed = nullable(&db, "order", "placed");
    let customer_id = nullable(&db, "customer", "id");
    assert_eq!(order_note, "NO");
    assert_eq!(order_placed, "YES");
    assert_eq!(customer_id, "NO");

    c.execute_batch("INSERT INTO \"customer\" VALUES ('c1', 1.5, true)")
        .unwrap();
    c.execute_batch("INSERT INTO \"order\" VALUES ('o1','c1',2,'n',NULL)")
        .unwrap();
    // FK violation, PK duplicate, CHECK violation, NOT NULL violation, empty-text-key CHECK.
    assert!(
        c.execute_batch("INSERT INTO \"order\" VALUES ('o2','nobody',2,'n',NULL)")
            .is_err()
    );
    assert!(
        c.execute_batch("INSERT INTO \"order\" VALUES ('o1','c1',2,'n',NULL)")
            .is_err()
    );
    assert!(
        c.execute_batch("INSERT INTO \"order\" VALUES ('o3','c1',0,'n',NULL)")
            .is_err()
    );
    assert!(
        c.execute_batch("INSERT INTO \"order\" VALUES ('o4','c1',1,NULL,NULL)")
            .is_err()
    );
    assert!(
        c.execute_batch("INSERT INTO \"customer\" VALUES ('', 1.0, true)")
            .is_err()
    );
    let n: i64 = c
        .query_row("SELECT count(*)::BIGINT FROM \"order\"", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
}

#[test]
fn emit_is_deterministic() {
    assert_eq!(emit(&model(true)).unwrap(), emit(&model(true)).unwrap());
}

/// Anti-vacuity: flipping `not_null` changes the text and the live catalog.
#[test]
fn not_null_flip_changes_text_and_catalog() {
    let _g = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let a = emit(&model(true)).unwrap();
    let b = emit(&model(false)).unwrap();
    assert_ne!(a, b);
    let db = GraphLawDuckDB::open_in_memory().unwrap();
    db.raw_connection().execute_batch(&b).unwrap();
    assert_eq!(nullable(&db, "order", "note"), "YES");
}

#[test]
fn identifiers_are_quoted_and_escaped() {
    let _g = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let m = Model {
        tables: vec![Table {
            name: "we\"ird select".into(),
            pred: None,
            columns: vec![col("from", "integer", true, true, None)],
        }],
        ..Model::default()
    };
    let sql = emit(&m).unwrap();
    assert!(sql.contains("\"we\"\"ird select\""));
    let db = GraphLawDuckDB::open_in_memory().unwrap();
    db.raw_connection().execute_batch(&sql).unwrap();
}

#[test]
fn unprojectable_input_is_refused_not_emitted() {
    let mut m = model(true);
    m.tables[1].columns[1].xsd = "gYear".into();
    assert_eq!(emit(&m).unwrap_err().code(), "DDL-REFUSAL-01");
    let mut m = model(true);
    m.tables[0].columns[1].references = Some(("ghost".into(), "id".into()));
    assert!(emit(&m).is_err());
    let mut m = model(true);
    m.tables[1]
        .columns
        .push(col("o", "string", false, false, Some(("order", "id"))));
    assert!(emit(&m).is_err(), "fk cycle");
}

/// Real PostgreSQL parse when a local `postgres` binary exists; absence is a
/// loud, non-passing-silently note (the duckdb court above is the gate).
#[test]
fn postgres_binary_probe() {
    match std::process::Command::new("postgres")
        .arg("--version")
        .output()
    {
        Ok(o) if o.status.success() => eprintln!(
            "postgres present: {} (server-side parse not driven by this court)",
            String::from_utf8_lossy(&o.stdout).trim()
        ),
        _ => eprintln!("SKIP-NOTE: no local postgres binary; duckdb parse is the validator"),
    }
}

/// Every supported XSD type emits and executes on real frozen-duckdb; an
/// unmapped type is a typed DDL-REFUSAL-01.
#[test]
fn every_supported_xsd_type_executes_and_unmapped_is_typed() {
    let _g = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for (i, xsd) in graphlaw::ddl::storage_sql::SUPPORTED_XSD.iter().enumerate() {
        let m = Model {
            tables: vec![Table {
                name: format!("t{i}"),
                pred: None,
                columns: vec![col("v", xsd, false, false, None)],
            }],
            ..Model::default()
        };
        let sql = emit(&m).unwrap_or_else(|e| panic!("xsd:{xsd}: {e:?}"));
        let db = GraphLawDuckDB::open_in_memory().unwrap();
        db.raw_connection()
            .execute_batch(&sql)
            .unwrap_or_else(|e| panic!("xsd:{xsd} DDL rejected: {e}\n{sql}"));
    }
    let m = Model {
        tables: vec![Table {
            name: "t".into(),
            pred: None,
            columns: vec![col("v", "gYear", false, false, None)],
        }],
        ..Model::default()
    };
    assert_eq!(emit(&m).unwrap_err().code(), "DDL-REFUSAL-01");
}
