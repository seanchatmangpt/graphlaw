//! Arrow schema emitter court (PRD-5). Parses emitted JSON with serde_json and
//! checks field names/types/nullability against the Model; mutation flips nullable.

use graphlaw::ddl::arrow_schema::emit;
use graphlaw::ddl::{Column, Model, Table};

fn col(name: &str, xsd: &str, not_null: bool, pk: bool) -> Column {
    Column {
        name: name.into(),
        xsd: xsd.into(),
        not_null,
        primary_key: pk,
        references: None,
    }
}

fn model() -> Model {
    Model {
        name: "m".into(),
        tables: vec![
            Table {
                name: "person".into(),
                pred: None,
                columns: vec![
                    col("id", "integer", false, true),
                    col("name", "string", true, false),
                    col("nick", "string", false, false),
                    col("born", "date", false, false),
                    col("seen", "dateTime", false, false),
                    col("ok", "boolean", true, false),
                    col("score", "double", false, false),
                    col("bal", "decimal", false, false),
                ],
            },
            Table {
                name: "empty\"q".into(),
                pred: None,
                columns: vec![],
            },
        ],
        ..Default::default()
    }
}

fn parse(s: &str) -> serde_json::Value {
    serde_json::from_str(s).expect("emitted JSON parses")
}

#[test]
fn fields_match_model_in_ordinal_order() {
    let m = model();
    let v = parse(&emit(&m).expect("emit"));
    let tables = v["tables"].as_array().expect("tables array");
    assert_eq!(tables.len(), m.tables.len());
    for (jt, mt) in tables.iter().zip(&m.tables) {
        assert_eq!(jt["name"].as_str(), Some(mt.name.as_str()));
        let fields = jt["schema"]["fields"].as_array().expect("fields");
        assert_eq!(fields.len(), mt.columns.len());
        for (jf, mc) in fields.iter().zip(&mt.columns) {
            assert_eq!(jf["name"].as_str(), Some(mc.name.as_str()));
            assert_eq!(
                jf["nullable"].as_bool(),
                Some(!(mc.not_null || mc.primary_key))
            );
            let tname = jf["type"]["name"].as_str().expect("type name");
            let want = match mc.xsd.as_str() {
                "integer" => "int",
                "string" => "utf8",
                "boolean" => "bool",
                "double" => "floatingpoint",
                "decimal" => "decimal",
                "date" => "date",
                "dateTime" => "timestamp",
                other => panic!("court fixture has unmapped {other}"),
            };
            assert_eq!(tname, want);
        }
    }
    assert_eq!(tables[0]["schema"]["fields"][0]["type"]["bitWidth"], 64);
}

#[test]
fn deterministic() {
    assert_eq!(emit(&model()).expect("a"), emit(&model()).expect("b"));
}

#[test]
fn mutation_flipping_not_null_flips_nullable() {
    let base = model();
    let mut mutated = base.clone();
    mutated.tables[0].columns[2].not_null = true; // nick: nullable -> required
    let a = emit(&base).expect("base");
    let b = emit(&mutated).expect("mutated");
    assert_ne!(a, b);
    assert_eq!(
        parse(&a)["tables"][0]["schema"]["fields"][2]["nullable"],
        true
    );
    assert_eq!(
        parse(&b)["tables"][0]["schema"]["fields"][2]["nullable"],
        false
    );
}

#[test]
fn unmapped_datatype_is_typed_refusal() {
    let mut m = model();
    m.tables[0].columns[1].xsd = "noSuchXsdType".into();
    assert!(emit(&m).is_err());
}

type ArrowCase<'a> = (&'a str, &'a str, &'a [(&'a str, serde_json::Value)]);

#[test]
fn covers_duckdb_xsd_set_with_equivalent_widths() {
    // (xsd, expected type name, expected key/value pairs) mirroring storage_duckdb.rs.
    let cases: &[ArrowCase] = &[
        (
            "unsignedLong",
            "int",
            &[("bitWidth", 64.into()), ("isSigned", false.into())],
        ),
        (
            "unsignedInt",
            "int",
            &[("bitWidth", 32.into()), ("isSigned", false.into())],
        ),
        (
            "unsignedShort",
            "int",
            &[("bitWidth", 16.into()), ("isSigned", false.into())],
        ),
        (
            "unsignedByte",
            "int",
            &[("bitWidth", 8.into()), ("isSigned", false.into())],
        ),
        (
            "long",
            "int",
            &[("bitWidth", 64.into()), ("isSigned", true.into())],
        ),
        (
            "nonNegativeInteger",
            "int",
            &[("bitWidth", 64.into()), ("isSigned", true.into())],
        ),
        (
            "int",
            "int",
            &[("bitWidth", 32.into()), ("isSigned", true.into())],
        ),
        (
            "short",
            "int",
            &[("bitWidth", 16.into()), ("isSigned", true.into())],
        ),
        (
            "byte",
            "int",
            &[("bitWidth", 8.into()), ("isSigned", true.into())],
        ),
        (
            "decimal",
            "decimal",
            &[("precision", 38.into()), ("scale", 9.into())],
        ),
        ("float", "floatingpoint", &[("precision", "SINGLE".into())]),
        ("duration", "interval", &[("unit", "MONTH_DAY_NANO".into())]),
        ("hexBinary", "binary", &[]),
        ("base64Binary", "binary", &[]),
        ("time", "time", &[("bitWidth", 64.into())]),
        ("dateTimeStamp", "timestamp", &[]),
        ("anyURI", "utf8", &[]),
    ];
    for (xsd, name, kv) in cases {
        let m = Model {
            tables: vec![Table {
                name: "t".into(),
                pred: None,
                columns: vec![col("c", xsd, false, false)],
            }],
            ..Default::default()
        };
        let v = parse(&emit(&m).unwrap_or_else(|e| panic!("{xsd} refused: {e}")));
        let ty = &v["tables"][0]["schema"]["fields"][0]["type"];
        assert_eq!(ty["name"].as_str(), Some(*name), "{xsd}");
        for (k, want) in kv.iter() {
            assert_eq!(&ty[*k], want, "{xsd}.{k}");
        }
    }
}
