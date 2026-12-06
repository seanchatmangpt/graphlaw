//! PRD-7 court: real schema.sql -> Direct Mapping Turtle -> real Turtle parser -> lane 1 extract.

use graphlaw::ddl::direct_mapping::from_sql_ddl;
use graphlaw::ddl::{Column, Table};

const SCHEMA: &str = include_str!("fixtures/ddl/schema.sql");

fn col(name: &str, xsd: &str, not_null: bool, pk: bool, r: Option<(&str, &str)>) -> Column {
    Column {
        name: name.into(),
        xsd: xsd.into(),
        not_null,
        primary_key: pk,
        references: r.map(|(a, b)| (a.to_string(), b.to_string())),
    }
}

fn expected() -> Vec<Table> {
    vec![
        Table {
            name: "customer".into(),
            pred: None,
            columns: vec![
                col("active", "boolean", false, false, None),
                col("balance", "decimal", false, false, None),
                col("id", "integer", true, true, None),
                col("name", "string", true, false, None),
            ],
        },
        Table {
            name: "orders".into(),
            pred: None,
            columns: vec![
                col(
                    "customer_id",
                    "integer",
                    true,
                    false,
                    Some(("customer", "id")),
                ),
                col("note", "string", false, false, None),
                col("order_id", "integer", true, true, None),
                col("placed", "date", false, false, None),
            ],
        },
    ]
}

fn normalized(mut t: Vec<Table>) -> Vec<Table> {
    for x in &mut t {
        x.columns.sort_by(|a, b| a.name.cmp(&b.name));
    }
    t.sort_by(|a, b| a.name.cmp(&b.name));
    t
}

fn tables_of(turtle: &str) -> Vec<Table> {
    // Real parser first: the Turtle must parse as a dataset.
    purrdf::parse_dataset(turtle.as_bytes(), "text/turtle", None).expect("turtle reparses");
    let m = graphlaw::ddl::extract::extract(turtle).expect("lane 1 extract");
    normalized(m.tables)
}

#[test]
fn direct_mapping_roundtrip_matches_expected_tables() {
    let ttl = from_sql_ddl(SCHEMA).expect("lift");
    assert!(ttl.contains("ddl:Table") && ttl.contains("ddl:Column"));
    assert!(ttl.contains("rdfs:Class") && ttl.contains("owl:ObjectProperty"));
    let got = tables_of(&ttl);
    let want = normalized(expected());
    assert_eq!(got, want);
}

#[test]
fn lift_is_deterministic() {
    assert_eq!(from_sql_ddl(SCHEMA).unwrap(), from_sql_ddl(SCHEMA).unwrap());
}

#[test]
fn mutation_dropping_fk_removes_reference() {
    let mutated = SCHEMA.replace(" REFERENCES customer(id)", "");
    assert_ne!(mutated, SCHEMA, "mutation must change the input");
    let ttl = from_sql_ddl(&mutated).expect("lift mutated");
    assert!(!ttl.contains("ddl:references"));
    assert!(!ttl.contains("owl:ObjectProperty"));
    let tables = tables_of(&ttl);
    assert!(
        tables
            .iter()
            .flat_map(|t| &t.columns)
            .all(|c| c.references.is_none())
    );
    assert_ne!(tables, normalized(expected()));
}

#[test]
fn non_create_table_is_typed_refusal() {
    assert!(from_sql_ddl("DROP TABLE customer;").is_err());
    assert!(from_sql_ddl("").is_err());
    assert!(from_sql_ddl("CREATE TABLE t (a INTEGER, ").is_err());
    assert!(from_sql_ddl("CREATE TABLE t (a INTERVAL);").is_err());
}

const DDL_SHAPES: &str = include_str!("../ontologies/shapes/ddl.shacl.ttl");

#[test]
fn lifted_graph_admits_under_ddl_shapes_and_mutation_is_refused() {
    let ttl = from_sql_ddl(SCHEMA).expect("lift");
    graphlaw::sql_ast::validate_ast_shacl(&ttl, DDL_SHAPES).expect("admits under ddl shapes");
    // Anti-vacuity: break the closed ColumnReference shape (drop refColumn).
    let broken: String = ttl
        .lines()
        .filter(|l| !l.contains("ddl:refColumn"))
        .collect::<Vec<_>>()
        .join("\n");
    let broken = broken.replace("ddl:refTable \"customer\" ;", "ddl:refTable \"customer\" .");
    assert_ne!(broken, ttl);
    assert!(graphlaw::sql_ast::validate_ast_shacl(&broken, DDL_SHAPES).is_err());
}
