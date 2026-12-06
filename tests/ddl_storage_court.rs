//! PRD-5 court: emitted DuckDB DDL executes on real frozen-duckdb and the
//! constraints it declares reject violating rows (real table readbacks).

use graphlaw::ddl::storage_duckdb::emit;
use graphlaw::ddl::{Column, Model, Table};
use graphlaw::duckdb_eval::GraphLawDuckDB;

static ENGINE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn col(name: &str, xsd: &str, not_null: bool, pk: bool, r: Option<(&str, &str)>) -> Column {
    Column {
        name: name.into(),
        xsd: xsd.into(),
        not_null,
        primary_key: pk,
        references: r.map(|(t, c)| (t.to_string(), c.to_string())),
    }
}

fn model() -> Model {
    Model {
        name: "court".into(),
        tables: vec![
            Table {
                name: "child".into(),
                pred: None,
                columns: vec![
                    col("id", "integer", true, true, None),
                    col("parent_id", "integer", false, false, Some(("parent", "id"))),
                    col("label", "string", true, false, None),
                ],
            },
            Table {
                name: "parent".into(),
                pred: None,
                columns: vec![
                    col("id", "integer", true, true, None),
                    col("name", "string", true, false, None),
                ],
            },
        ],
        ..Model::default()
    }
}

fn count(db: &GraphLawDuckDB, table: &str) -> i64 {
    db.raw_connection()
        .query_row(&format!("SELECT count(*) FROM \"{table}\""), [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
}

fn setup(m: &Model) -> GraphLawDuckDB {
    let ddl = emit(m).unwrap();
    let db = GraphLawDuckDB::open_in_memory().unwrap();
    db.raw_connection().execute_batch(&ddl).unwrap();
    db
}

#[test]
fn emitted_ddl_executes_and_valid_rows_persist() {
    let _g = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let db = setup(&model());
    let c = db.raw_connection();
    c.execute_batch("INSERT INTO parent VALUES (1, 'p')")
        .unwrap();
    c.execute_batch("INSERT INTO child VALUES (10, 1, 'c')")
        .unwrap();
    let parents = count(&db, "parent");
    let children = count(&db, "child");
    assert_eq!(parents, 1);
    assert_eq!(children, 1);
}

#[test]
fn violating_rows_are_rejected_and_state_is_unchanged() {
    let _g = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let db = setup(&model());
    let c = db.raw_connection();
    c.execute_batch("INSERT INTO parent VALUES (1, 'p')")
        .unwrap();
    c.execute_batch("INSERT INTO child VALUES (10, 1, 'c')")
        .unwrap();
    // NOT NULL
    assert!(
        c.execute_batch("INSERT INTO parent VALUES (2, NULL)")
            .is_err()
    );
    // PK duplicate
    assert!(
        c.execute_batch("INSERT INTO parent VALUES (1, 'dup')")
            .is_err()
    );
    // FK to missing parent
    assert!(
        c.execute_batch("INSERT INTO child VALUES (11, 99, 'orphan')")
            .is_err()
    );
    let parents = count(&db, "parent");
    let children = count(&db, "child");
    assert_eq!(parents, 1);
    assert_eq!(children, 1);
}

#[test]
fn mutation_dropping_not_null_flips_the_court() {
    let _g = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut m = model();
    for t in m.tables.iter_mut().filter(|t| t.name == "parent") {
        for c in t.columns.iter_mut().filter(|c| c.name == "name") {
            c.not_null = false;
        }
    }
    assert_ne!(emit(&m).unwrap(), emit(&model()).unwrap());
    let db = setup(&m);
    db.raw_connection()
        .execute_batch("INSERT INTO parent VALUES (2, NULL)")
        .expect("mutated model must now accept the NULL row");
    let parents = count(&db, "parent");
    assert_eq!(parents, 1);
}

#[test]
fn emit_is_deterministic_and_orders_fk_targets_first() {
    let ddl = emit(&model()).unwrap();
    assert_eq!(ddl, emit(&model()).unwrap());
    let p = ddl.find("CREATE TABLE \"parent\"").unwrap();
    let c = ddl.find("CREATE TABLE \"child\"").unwrap();
    assert!(p < c);
}

const MAPPED: &[(&str, &str)] = &[
    ("string", "VARCHAR"),
    ("anyURI", "VARCHAR"),
    ("normalizedString", "VARCHAR"),
    ("token", "VARCHAR"),
    ("language", "VARCHAR"),
    ("integer", "BIGINT"),
    ("long", "BIGINT"),
    ("nonNegativeInteger", "BIGINT"),
    ("positiveInteger", "BIGINT"),
    ("negativeInteger", "BIGINT"),
    ("nonPositiveInteger", "BIGINT"),
    ("int", "INTEGER"),
    ("short", "SMALLINT"),
    ("byte", "TINYINT"),
    ("unsignedLong", "UBIGINT"),
    ("unsignedInt", "UINTEGER"),
    ("unsignedShort", "USMALLINT"),
    ("unsignedByte", "UTINYINT"),
    ("decimal", "DECIMAL(38,9)"),
    ("double", "DOUBLE"),
    ("float", "FLOAT"),
    ("boolean", "BOOLEAN"),
    ("date", "DATE"),
    ("dateTime", "TIMESTAMP"),
    ("dateTimeStamp", "TIMESTAMP"),
    ("time", "TIME"),
    ("duration", "INTERVAL"),
    ("hexBinary", "BLOB"),
    ("base64Binary", "BLOB"),
];

#[test]
fn every_mapped_xsd_type_lands_as_the_declared_duckdb_type() {
    let _g = ENGINE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let m = Model {
        name: "types".into(),
        tables: vec![Table {
            name: "t".into(),
            pred: None,
            columns: MAPPED
                .iter()
                .enumerate()
                .map(|(i, (x, _))| col(&format!("c{i}"), x, false, false, None))
                .collect(),
        }],
        ..Model::default()
    };
    let db = setup(&m);
    for (i, (xsd, want)) in MAPPED.iter().enumerate() {
        let got: String = db
            .raw_connection()
            .query_row(
                "SELECT data_type FROM information_schema.columns \
                 WHERE table_name = 't' AND column_name = ?",
                [format!("c{i}")],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(&got, want, "xsd:{xsd}");
    }
}

#[test]
fn unprojectable_models_are_refused_not_emitted() {
    let mut m = model();
    m.tables[1].columns[1].xsd = "nosuchtype".into();
    assert!(emit(&m).is_err());
    let mut m = model();
    m.tables[0].columns[1].references = Some(("ghost".into(), "id".into()));
    assert!(emit(&m).is_err());
}
