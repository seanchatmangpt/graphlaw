//! Consolidated unpinned DDL courts (merged from `ddl_arrow_court.rs` and
//! `ddl_extract_court.rs`). Pinned courts remain in their own files because
//! `Cargo.toml` and/or `scripts/ddl_court.sh` reference them directly.

mod arrow {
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
}

mod extract {
    //! Lane 1 court: `graphlaw::ddl::extract::extract` on real fixtures (real purrdf parse).

    use graphlaw::ddl::extract::extract;
    use graphlaw::ddl::refusal::DdlRefusal;
    use graphlaw::ddl::{Lit, Model};

    fn fixture(name: &str) -> String {
        let path = format!("{}/tests/fixtures/ddl/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
    }

    fn lit(pred: &str, args: &[&str], neg: bool) -> Lit {
        Lit {
            pred: pred.into(),
            args: args.iter().map(|s| s.to_string()).collect(),
            neg,
        }
    }

    fn logistics() -> Model {
        extract(&fixture("logistics_min.ttl")).expect("logistics_min extracts")
    }

    #[test]
    fn logistics_exact_model_fields() {
        let m = logistics();
        assert_eq!(m.name, "logistics_min");
        let types: Vec<&str> = m.types.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(types, ["location", "package", "truck"]);
        assert!(m.types.iter().all(|t| t.parent.is_none()));
        let objs: Vec<(&str, &str)> = m
            .objects
            .iter()
            .map(|o| (o.name.as_str(), o.ty.as_str()))
            .collect();
        assert_eq!(
            objs,
            [
                ("l1", "location"),
                ("l2", "location"),
                ("l3", "location"),
                ("p1", "package"),
                ("t1", "truck")
            ]
        );
        let preds: Vec<&str> = m.predicates.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(preds, ["in_truck", "pkg_at", "road", "truck_at"]);
        let road = m
            .predicates
            .iter()
            .find(|p| p.name == "road")
            .expect("road");
        assert_eq!(
            road.args,
            [
                ("a".to_string(), "location".to_string()),
                ("b".to_string(), "location".to_string())
            ]
        );
        let acts: Vec<&str> = m.actions.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(acts, ["drive", "load", "unload"]);
        let drive = m.actions.iter().find(|a| a.name == "drive").expect("drive");
        assert_eq!(drive.params.len(), 3);
        assert_eq!(drive.params[0], ("t".to_string(), "truck".to_string()));
        assert_eq!(drive.duration, None);
        assert_eq!(
            drive.pre,
            [
                lit("road", &["a", "b"], false),
                lit("truck_at", &["t", "a"], false)
            ]
        );
        assert_eq!(
            drive.eff,
            [
                lit("truck_at", &["t", "a"], true),
                lit("truck_at", &["t", "b"], false)
            ]
        );
        assert_eq!(m.init.len(), 6);
        assert_eq!(m.goal, [lit("pkg_at", &["p1", "l3"], false)]);
        assert!(
            m.tasks.is_empty()
                && m.methods.is_empty()
                && m.shocks.is_empty()
                && m.tables.is_empty()
        );
    }

    #[test]
    fn extraction_is_deterministic() {
        assert_eq!(logistics(), logistics());
    }

    #[test]
    fn step0_exact_model_fields() {
        let m = extract(&fixture("step0_gate.ttl")).expect("step0 extracts");
        assert_eq!(m.name, "step0_gate");
        let cp = m
            .types
            .iter()
            .find(|t| t.name == "counterparty")
            .expect("counterparty");
        assert_eq!(cp.parent.as_deref(), Some("entity"));
        assert_eq!(m.goal, [lit("admitted", &["acme"], false)]);
        assert_eq!(m.init.len(), 1);
        assert!(m.init[0].neg);
        let check = m
            .actions
            .iter()
            .find(|a| a.name == "check_registry")
            .expect("check_registry");
        assert_eq!(check.duration, Some(2));
        assert_eq!(m.tasks.len(), 1);
        assert_eq!(m.tasks[0].name, "admit_counterparty");
        let full = m
            .methods
            .iter()
            .find(|x| x.name == "m_full_gate")
            .expect("m_full_gate");
        assert_eq!(full.task, "admit_counterparty");
        assert_eq!(full.subtasks.len(), 4);
        assert_eq!(
            full.subtasks[0],
            ("load_profile".to_string(), vec!["cp".to_string()])
        );
        assert_eq!(full.order, [(0, 1), (0, 2), (1, 3), (2, 3)]);
        let ppm: Vec<u32> = m.shocks.iter().map(|s| s.ppm).collect();
        assert_eq!(ppm.len(), 2);
        assert!(ppm.contains(&20000) && ppm.contains(&5000));
        assert_eq!(m.tables.len(), 2);
        let chk = m
            .tables
            .iter()
            .find(|t| t.name == "counterparty_check")
            .expect("check table");
        let fk = chk
            .columns
            .iter()
            .find(|c| c.name == "cp_id")
            .expect("cp_id");
        assert_eq!(
            fk.references,
            Some(("counterparty".to_string(), "cp_id".to_string()))
        );
        assert_eq!(chk.columns[0].name, "check_id");
        assert!(chk.columns[0].primary_key && chk.columns[0].not_null);
        assert_eq!(chk.columns[3].xsd, "dateTime");
    }

    #[test]
    fn mutation_drop_precondition_changes_model() {
        let src = fixture("logistics_min.ttl");
        let needle = "    ddl:precondition ex:lRoad ;\n";
        assert!(
            src.contains(needle),
            "fixture no longer carries the mutation target"
        );
        let mutated = src.replacen(needle, "", 1);
        let before = logistics();
        let after = extract(&mutated).expect("mutated graph still extracts");
        assert_ne!(before, after);
        let pre = |m: &Model| {
            m.actions
                .iter()
                .find(|a| a.name == "drive")
                .expect("drive")
                .pre
                .len()
        };
        assert_eq!(pre(&before), 2);
        assert_eq!(pre(&after), 1);
    }

    #[test]
    fn undeclared_predicate_is_typed_malformed() {
        match extract(&fixture("malformed_missing_predicate.ttl")) {
            Err(DdlRefusal::Malformed { detail }) => assert!(detail.contains("pGhost"), "{detail}"),
            other => panic!("expected Malformed, got {other:?}"),
        }
    }

    #[test]
    fn n3_quoted_formula_is_typed_refusal() {
        match extract(&fixture("malformed_n3_quoted_formula.ttl")) {
            Err(DdlRefusal::Malformed { .. }) | Err(DdlRefusal::Unsupported { .. }) => {}
            other => panic!("expected typed refusal, got {other:?}"),
        }
    }

    #[test]
    fn unknown_ddl_class_is_unsupported() {
        let ttl = "@prefix ddl: <https://graphlaw.dev/ddl#> .\n\
                   <urn:x:m> a ddl:Model ; ddl:name \"m\" .\n\
                   <urn:x:z> a ddl:Hyperedge .\n";
        assert!(matches!(extract(ttl), Err(DdlRefusal::Unsupported { .. })));
    }

    #[test]
    fn not_turtle_is_malformed_not_panic() {
        assert!(matches!(
            extract("this is {{ not turtle"),
            Err(DdlRefusal::Malformed { .. })
        ));
    }

    #[test]
    fn dangling_fk_fixture_is_typed_malformed() {
        match extract(&fixture("malformed_dangling_fk.ttl")) {
            Err(DdlRefusal::Malformed { detail }) => {
                assert!(detail.contains("noSuchColumnRef"), "{detail}")
            }
            other => panic!("expected Malformed, got {other:?}"),
        }
    }

    #[test]
    fn valid_reference_to_missing_table_is_kept_verbatim() {
        let ttl = "@prefix ddl: <https://graphlaw.dev/ddl#> .\n\
            @prefix ex: <urn:x:> .\n\
            ex:M a ddl:Model ; ddl:name \"m\" ; ddl:hasTable ex:t .\n\
            ex:t a ddl:Table ; ddl:name \"shipment\" ;\n\
              ddl:column [ a ddl:Column ; ddl:ordinal 0 ; ddl:name \"carrier_id\" ; ddl:xsd \"integer\" ;\n\
                ddl:notNull true ; ddl:primaryKey false ;\n\
                ddl:references [ a ddl:ColumnReference ; ddl:refTable \"carrier\" ; ddl:refColumn \"carrier_id\" ] ] .\n";
        let m = extract(ttl).expect("extract keeps the reference");
        assert_eq!(
            m.tables[0].columns[0].references,
            Some(("carrier".to_string(), "carrier_id".to_string()))
        );
        assert!(m.tables.iter().all(|t| t.name != "carrier"));
    }

    #[test]
    fn every_fixture_ttl_yields_model_or_typed_refusal() {
        let dir = format!("{}/tests/fixtures/ddl", env!("CARGO_MANIFEST_DIR"));
        let mut seen = 0;
        for e in std::fs::read_dir(&dir).expect("fixture dir") {
            let p = e.expect("entry").path();
            if p.extension().and_then(|x| x.to_str()) != Some("ttl") {
                continue;
            }
            let src = std::fs::read_to_string(&p).expect("read");
            let first = extract(&src);
            let second = extract(&src);
            assert_eq!(first, second, "{p:?} nondeterministic");
            seen += 1;
        }
        assert!(seen >= 4);
    }
}
