//! Consolidated court for quarantine admission/vacuity and SMON pack tools.
//!
//! Merges `quarantine_court`, `quarantine_vacuity_extra_court`, and `smon_tools`.
//! `smon_cli_court.rs` remains separate because it is pinned in `tests/no_mock_markers.rs`.
//!
//! FEATURE GATE (`mod smon_tools`): the real SMON tool coverage lives in
//! `smon_tools::pack_tools`, gated on `#[cfg(feature = "pack-tools")]`, which is
//! OFF by default (`pack-tools = ["dep:regex"]`). Build with `--features pack-tools`
//! to run those tests.

mod quarantine_shared {
    pub use graphlaw::dialect::Dialect;
    pub use graphlaw::quarantine::{RefusalDetail, RefusedKind, ShapesDialect, Verdict, admit};

    pub const SHACL_PFX: &str =
        "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n";

    pub const CONFORMING: &str = "\
@prefix ex: <http://example.org/> .
ex:alice a ex:Person ; ex:name \"Alice\" .
";

    pub const VIOLATING: &str = "\
@prefix ex: <http://example.org/> .
ex:bob a ex:Person .
";

    pub fn shacl(data: &str, shapes: &str) -> Verdict {
        admit(data, Dialect::Turtle, shapes, &ShapesDialect::Shacl)
    }

    pub fn refusal(v: Verdict) -> (RefusedKind, Vec<RefusalDetail>) {
        match v {
            Verdict::Refused { kind, details } => (kind, details),
            other => panic!("expected refusal, got {other:?}"),
        }
    }

    pub fn refusal_kind(v: Verdict) -> RefusedKind {
        refusal(v).0
    }

    pub fn receipt_of(v: Verdict) -> [u8; 32] {
        match v {
            Verdict::Admitted { receipt_sha512 } => receipt_sha512,
            other => panic!("expected admission, got {other:?}"),
        }
    }

    pub fn shexc(map: &str) -> ShapesDialect {
        ShapesDialect::ShExC {
            shape_map: map.into(),
        }
    }
}

/// Quarantine admission court: real shapes, real validators, no doubles.
mod quarantine_court {
    use super::quarantine_shared::*;

    const SHAPES: &str = "\
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://example.org/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
ex:PersonShape a sh:NodeShape ;
    sh:targetClass ex:Person ;
    sh:property [ sh:path ex:name ; sh:minCount 1 ; sh:datatype xsd:string ] .
";

    const SHEX: &str = "<http://example.org/PersonShape> { <http://example.org/name> . }";
    const SHEXJ: &str = "{\"type\":\"Schema\",\"@context\":\"http://www.w3.org/ns/shex.jsonld\",\"shapes\":[{\"type\":\"Shape\",\"id\":\"http://e/S\",\"expression\":{\"type\":\"TripleConstraint\",\"predicate\":\"http://e/p\"}}]}";
    const SHEXJ_DATA: &str = "<http://e/n> <http://e/p> \"v\" .\n<http://e/m> <http://e/p> \"w\" .\n<http://e/bad> <http://e/q> \"v\" .\n";
    const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    fn shexj_map(node: &str) -> ShapesDialect {
        ShapesDialect::ShExJ {
            shape_map: format!("<http://e/{node}>@<http://e/S>"),
        }
    }

    /// (dialect, alice-conforming document) for every RDF data dialect the court admits.
    fn per_dialect_alice() -> Vec<(Dialect, String)> {
        let nt = format!(
            "<http://example.org/alice> <{RDF_TYPE}> <http://example.org/Person> .\n\
             <http://example.org/alice> <http://example.org/name> \"Alice\" .\n"
        );
        let nq = format!(
            "<http://example.org/alice> <{RDF_TYPE}> <http://example.org/Person> <http://example.org/g> .\n\
             <http://example.org/alice> <http://example.org/name> \"Alice\" <http://example.org/g> .\n"
        );
        let trig = "@prefix ex: <http://example.org/> .\nex:g { ex:alice a ex:Person ; ex:name \"Alice\" . }\n"
            .to_string();
        let rdfxml = "<?xml version=\"1.0\"?>\n\
            <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns:ex=\"http://example.org/\">\n\
            <ex:Person rdf:about=\"http://example.org/alice\"><ex:name>Alice</ex:name></ex:Person>\n\
            </rdf:RDF>\n"
            .to_string();
        let jsonld = "{\"@context\":{\"ex\":\"http://example.org/\"},\"@id\":\"ex:alice\",\"@type\":\"ex:Person\",\"ex:name\":\"Alice\"}"
            .to_string();
        let yamlld = "\"@context\":\n  ex: \"http://example.org/\"\n\"@id\": \"ex:alice\"\n\"@type\": \"ex:Person\"\n\"ex:name\": \"Alice\"\n"
            .to_string();
        let trix = format!(
            "<TriX xmlns=\"http://www.w3.org/2004/03/trix/trix-1/\"><graph>\
             <triple><uri>http://example.org/alice</uri><uri>{RDF_TYPE}</uri><uri>http://example.org/Person</uri></triple>\
             <triple><uri>http://example.org/alice</uri><uri>http://example.org/name</uri><plainLiteral>Alice</plainLiteral></triple>\
             </graph></TriX>"
        );
        let hex = format!(
            "[\"http://example.org/alice\",\"{RDF_TYPE}\",\"http://example.org/Person\",\"globalId\",\"\",\"\"]\n\
             [\"http://example.org/alice\",\"http://example.org/name\",\"Alice\",\"http://www.w3.org/2001/XMLSchema#string\",\"\",\"\"]\n"
        );
        vec![
            (Dialect::Turtle, CONFORMING.to_string()),
            (Dialect::NTriples, nt),
            (Dialect::NQuads, nq),
            (Dialect::TriG, trig),
            (Dialect::RdfXml, rdfxml),
            (Dialect::JsonLd, jsonld),
            (Dialect::YamlLd, yamlld),
            (Dialect::TriX, trix),
            (Dialect::HexTuples, hex),
        ]
    }

    #[test]
    fn conforming_data_is_admitted_with_deterministic_receipt() {
        let ra = receipt_of(shacl(CONFORMING, SHAPES));
        let rb = receipt_of(shacl(CONFORMING, SHAPES));
        assert_eq!(ra, rb);
        assert_ne!(ra, [0u8; 32]);
    }

    #[test]
    fn receipt_binds_data_and_shapes() {
        let r0 = receipt_of(shacl(CONFORMING, SHAPES));
        let r1 = receipt_of(shacl(
            "@prefix ex: <http://example.org/> .\nex:carol a ex:Person ; ex:name \"Carol\" .\n",
            SHAPES,
        ));
        let r2 = receipt_of(shacl(
            CONFORMING,
            &format!("{SHAPES}\n# trailing comment\n"),
        ));
        assert_ne!(r0, r1);
        assert_ne!(r0, r2);
    }

    #[test]
    fn violating_data_is_refused_with_exact_violated_constraint() {
        let (kind, details) = refusal(shacl(VIOLATING, SHAPES));
        assert_eq!(kind, RefusedKind::ShapeViolation);
        assert_eq!(details.len(), 1);
        let d = &details[0];
        assert!(
            d.focus.contains("http://example.org/bob"),
            "focus: {}",
            d.focus
        );
        assert!(
            d.component.contains("MinCountConstraintComponent"),
            "component: {}",
            d.component
        );
        let path = d
            .path
            .as_ref()
            .expect("minCount violation carries its path");
        assert!(path.contains("http://example.org/name"), "path: {path}");
    }

    #[test]
    fn malformed_turtle_data_is_refused() {
        let (kind, details) = refusal(shacl(
            "@prefix ex: <http://example.org/> .\nex:x ex:p \"unterminated .\n",
            SHAPES,
        ));
        assert_eq!(kind, RefusedKind::MalformedData);
        assert_eq!(details[0].component, "parse");
    }

    #[test]
    fn malformed_shapes_are_refused() {
        assert_eq!(
            refusal_kind(shacl(CONFORMING, "this is { not turtle")),
            RefusedKind::MalformedShapes
        );
    }

    #[test]
    fn shex_conforming_admitted_and_violating_refused() {
        let dialect = |node: &str| {
            shexc(&format!(
                "<http://example.org/{node}>@<http://example.org/PersonShape>"
            ))
        };
        let ok = admit(CONFORMING, Dialect::Turtle, SHEX, &dialect("alice"));
        assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");

        let (kind, details) = refusal(admit(VIOLATING, Dialect::Turtle, SHEX, &dialect("bob")));
        assert_eq!(kind, RefusedKind::ShapeViolation);
        assert!(details.iter().any(|d| d.component.contains("PersonShape")));
    }

    #[test]
    fn empty_and_whitespace_shapes_are_refused_as_vacuous() {
        assert_eq!(
            refusal_kind(shacl(CONFORMING, "")),
            RefusedKind::VacuousShapes
        );
        assert_eq!(
            refusal_kind(shacl(CONFORMING, " \n\t ")),
            RefusedKind::VacuousShapes
        );
        assert_eq!(
            refusal_kind(admit(
                CONFORMING,
                Dialect::Turtle,
                "  ",
                &shexc("<http://example.org/alice>@<http://example.org/PersonShape>")
            )),
            RefusedKind::VacuousShapes
        );
    }

    #[test]
    fn shapes_without_any_shape_subject_are_refused_as_vacuous() {
        let prefixes_only = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n";
        assert_eq!(
            refusal_kind(shacl(CONFORMING, prefixes_only)),
            RefusedKind::VacuousShapes
        );
        let unrelated = "@prefix ex: <http://example.org/> .\nex:x ex:p ex:o .\n";
        assert_eq!(
            refusal_kind(shacl(CONFORMING, unrelated)),
            RefusedKind::VacuousShapes
        );
    }

    #[test]
    fn empty_shape_map_is_refused_as_vacuous() {
        for shape_map in ["", "  \n "] {
            assert_eq!(
                refusal_kind(admit(CONFORMING, Dialect::Turtle, SHEX, &shexc(shape_map))),
                RefusedKind::VacuousShapes
            );
            let j = ShapesDialect::ShExJ {
                shape_map: shape_map.into(),
            };
            assert_eq!(
                refusal_kind(admit(CONFORMING, Dialect::Turtle, SHEXJ, &j)),
                RefusedKind::VacuousShapes
            );
        }
    }

    #[test]
    fn shexj_conforming_admitted_and_violating_refused() {
        let ok = admit(SHEXJ_DATA, Dialect::Turtle, SHEXJ, &shexj_map("n"));
        assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");
        let (kind, details) = refusal(admit(SHEXJ_DATA, Dialect::Turtle, SHEXJ, &shexj_map("bad")));
        assert_eq!(kind, RefusedKind::ShapeViolation);
        assert!(
            details.iter().any(|d| d.component.contains("http://e/S")),
            "{details:?}"
        );
    }

    #[test]
    fn receipt_changes_with_shape_map() {
        let a = receipt_of(admit(SHEXJ_DATA, Dialect::Turtle, SHEXJ, &shexj_map("n")));
        let b = receipt_of(admit(SHEXJ_DATA, Dialect::Turtle, SHEXJ, &shexj_map("m")));
        assert_ne!(a, b);
    }

    #[test]
    fn receipt_changes_with_data_dialect() {
        let nt = "<http://example.org/alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Person> .\n<http://example.org/alice> <http://example.org/name> \"Alice\" .\n";
        let as_ttl = receipt_of(admit(nt, Dialect::Turtle, SHAPES, &ShapesDialect::Shacl));
        let as_nt = receipt_of(admit(nt, Dialect::NTriples, SHAPES, &ShapesDialect::Shacl));
        assert_ne!(as_ttl, as_nt);
    }

    #[test]
    fn non_rdf_data_dialects_are_refused_as_malformed_data() {
        for d in [
            Dialect::N3,
            Dialect::Sparql,
            Dialect::ShExC,
            Dialect::ShExJ,
            Dialect::SqlRdf,
        ] {
            let (kind, details) = refusal(admit(CONFORMING, d, SHAPES, &ShapesDialect::Shacl));
            assert_eq!(kind, RefusedKind::MalformedData);
            assert_eq!(details[0].component, "dialect");
        }
    }

    #[test]
    fn every_supported_rdf_dialect_admits_conforming_data_with_nonzero_receipt() {
        for (dialect, doc) in per_dialect_alice() {
            let r = receipt_of(admit(&doc, dialect, SHAPES, &ShapesDialect::Shacl));
            assert_ne!(r, [0u8; 32], "{dialect:?}");
        }
    }

    #[test]
    fn every_supported_rdf_dialect_receipt_is_distinct() {
        let receipts: Vec<[u8; 32]> = per_dialect_alice()
            .into_iter()
            .map(|(d, doc)| receipt_of(admit(&doc, d, SHAPES, &ShapesDialect::Shacl)))
            .collect();
        for i in 0..receipts.len() {
            for j in (i + 1)..receipts.len() {
                assert_ne!(
                    receipts[i], receipts[j],
                    "dialect rows {i} and {j} share a receipt"
                );
            }
        }
    }

    #[test]
    fn shacl_shape_without_target_or_constraint_is_refused_as_vacuous() {
        let bare = format!("{SHACL_PFX}ex:EmptyShape a sh:NodeShape .\n");
        assert_eq!(
            refusal_kind(shacl(CONFORMING, &bare)),
            RefusedKind::VacuousShapes
        );
        assert_eq!(
            refusal_kind(shacl(VIOLATING, &bare)),
            RefusedKind::VacuousShapes
        );
    }

    #[test]
    fn shacl_shape_with_target_but_no_constraint_is_refused_as_vacuous() {
        let targeted_only =
            format!("{SHACL_PFX}ex:S a sh:NodeShape ; sh:targetClass ex:Person .\n");
        assert_eq!(
            refusal_kind(shacl(VIOLATING, &targeted_only)),
            RefusedKind::VacuousShapes
        );
    }

    #[test]
    fn shacl_shape_with_constraint_but_no_target_is_refused_as_vacuous() {
        let untargeted = format!(
            "{SHACL_PFX}ex:S a sh:NodeShape ; sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n"
        );
        assert_eq!(
            refusal_kind(shacl(VIOLATING, &untargeted)),
            RefusedKind::VacuousShapes
        );
    }

    #[test]
    fn shex_map_over_absent_node_is_refused_never_admitted() {
        let v = admit(
            CONFORMING,
            Dialect::Turtle,
            SHEX,
            &shexc("<http://example.org/nobody>@<http://example.org/PersonShape>"),
        );
        assert!(
            matches!(v, Verdict::Refused { .. }),
            "absent node must not be admitted: {v:?}"
        );

        let j = admit(
            SHEXJ_DATA,
            Dialect::Turtle,
            SHEXJ,
            &ShapesDialect::ShExJ {
                shape_map: "<http://e/nobody>@<http://e/S>".into(),
            },
        );
        assert!(
            matches!(j, Verdict::Refused { .. }),
            "absent node must not be admitted: {j:?}"
        );
    }

    #[test]
    fn implicit_shape_via_sh_property_object_is_admitted_and_enforced() {
        let shapes = format!(
            "{SHACL_PFX}ex:S sh:targetClass ex:Person ; sh:property ex:NameProp .\n\
             ex:NameProp sh:path ex:name ; sh:minCount 1 .\n"
        );
        let ok = shacl(CONFORMING, &shapes);
        assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");
        assert_eq!(
            refusal_kind(shacl(VIOLATING, &shapes)),
            RefusedKind::ShapeViolation
        );
    }

    #[test]
    fn implicit_shape_via_target_class_with_constraint_is_admitted_and_enforced() {
        let shapes =
            format!("{SHACL_PFX}ex:S sh:targetClass ex:Person ; sh:nodeKind sh:BlankNode .\n");
        assert_eq!(
            refusal_kind(shacl(CONFORMING, &shapes)),
            RefusedKind::ShapeViolation
        );
        let shapes_ok =
            format!("{SHACL_PFX}ex:S sh:targetClass ex:Person ; sh:nodeKind sh:IRI .\n");
        let ok = shacl(CONFORMING, &shapes_ok);
        assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");
    }

    #[test]
    fn deactivated_typed_shape_is_refused_as_vacuous() {
        let shapes = format!(
            "{SHACL_PFX}ex:S a sh:NodeShape ; sh:deactivated true ; sh:targetClass ex:Person ; \
             sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n"
        );
        assert_eq!(
            refusal_kind(shacl(VIOLATING, &shapes)),
            RefusedKind::VacuousShapes
        );
    }

    #[test]
    fn typed_shape_with_no_target_is_refused_as_vacuous() {
        let shapes = format!("{SHACL_PFX}ex:S a sh:NodeShape ; sh:nodeKind sh:IRI .\n");
        assert_eq!(
            refusal_kind(shacl(CONFORMING, &shapes)),
            RefusedKind::VacuousShapes
        );
    }

    #[test]
    fn typed_shape_whose_target_matches_nothing_in_data_is_refused_as_vacuous() {
        let shapes = format!(
            "{SHACL_PFX}ex:S a sh:NodeShape ; sh:targetClass ex:Robot ; \
             sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n"
        );
        assert_eq!(
            refusal_kind(shacl(VIOLATING, &shapes)),
            RefusedKind::VacuousShapes
        );
        assert_eq!(
            refusal_kind(shacl(CONFORMING, &shapes)),
            RefusedKind::VacuousShapes
        );
    }

    #[test]
    fn shex_schema_with_zero_shapes_is_refused_as_vacuous() {
        let empty_j =
            "{\"type\":\"Schema\",\"@context\":\"http://www.w3.org/ns/shex.jsonld\",\"shapes\":[]}";
        let j = ShapesDialect::ShExJ {
            shape_map: "<http://example.org/alice>@<http://example.org/PersonShape>".into(),
        };
        assert_eq!(
            refusal_kind(admit(CONFORMING, Dialect::Turtle, empty_j, &j)),
            RefusedKind::VacuousShapes
        );
        assert_eq!(
            refusal_kind(admit(
                CONFORMING,
                Dialect::Turtle,
                "PREFIX ex: <http://example.org/>\n",
                &shexc("<http://example.org/alice>@<http://example.org/PersonShape>")
            )),
            RefusedKind::VacuousShapes
        );
    }

    #[test]
    fn malformed_shexc_is_refused() {
        assert_eq!(
            refusal_kind(admit(
                CONFORMING,
                Dialect::Turtle,
                "<http://example.org/PersonShape> { <http://example.org/name",
                &shexc("<http://example.org/alice>@<http://example.org/PersonShape>")
            )),
            RefusedKind::MalformedShapes
        );
    }
}

/// Quarantine vacuity court (extra): start-only ShEx, sh:closed-only shapes,
/// minCount liveness, and shape-map comments. Real validators, no doubles.
mod quarantine_vacuity_extra_court {
    use super::quarantine_shared::*;

    #[test]
    fn start_only_shex_schema_is_admitted_and_enforced() {
        let schema = "start = { <http://example.org/name> . }";
        let ok = admit(
            CONFORMING,
            Dialect::Turtle,
            schema,
            &shexc("<http://example.org/alice>@START"),
        );
        assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");

        let (kind, _) = refusal(admit(
            VIOLATING,
            Dialect::Turtle,
            schema,
            &shexc("<http://example.org/bob>@START"),
        ));
        assert_eq!(kind, RefusedKind::ShapeViolation);
    }

    #[test]
    fn dangling_start_is_refused_as_malformed_shapes() {
        let schema = "start = @<http://example.org/Nope>";
        let (kind, _) = refusal(admit(
            CONFORMING,
            Dialect::Turtle,
            schema,
            &shexc("<http://example.org/alice>@START"),
        ));
        assert_eq!(kind, RefusedKind::MalformedShapes);
    }

    #[test]
    fn shape_with_only_sh_closed_false_is_refused_vacuous_but_minimum_constraint_is_live() {
        let closed_only = format!("{SHACL_PFX}ex:S sh:targetClass ex:Person ; sh:closed false .\n");
        assert_eq!(
            refusal_kind(shacl(CONFORMING, &closed_only)),
            RefusedKind::VacuousShapes
        );
        assert_eq!(
            refusal_kind(shacl(VIOLATING, &closed_only)),
            RefusedKind::VacuousShapes
        );

        let live = format!(
            "{SHACL_PFX}ex:S sh:targetClass ex:Person ; sh:closed false ; \
             sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n"
        );
        let ok = shacl(CONFORMING, &live);
        assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");
    }

    #[test]
    fn min_count_shape_is_live_admits_or_violates_per_data() {
        let shapes = format!(
            "{SHACL_PFX}ex:S a sh:NodeShape ; sh:targetClass ex:Person ; \
             sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n"
        );
        let ok = shacl(CONFORMING, &shapes);
        assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");
        let (kind, details) = refusal(shacl(VIOLATING, &shapes));
        assert_eq!(kind, RefusedKind::ShapeViolation);
        assert!(
            details
                .iter()
                .any(|d| d.focus.contains("http://example.org/bob")),
            "{details:?}"
        );
    }

    #[test]
    fn shape_map_comment_with_iri_at_is_not_an_absent_node() {
        let schema = "<http://example.org/PersonShape> { <http://example.org/name> . }";
        let map = "# retired: <http://example.org/ghost>@<http://example.org/PersonShape>\n\
                   <http://example.org/alice>@<http://example.org/PersonShape>";
        let (kind, details) = refusal(admit(CONFORMING, Dialect::Turtle, schema, &shexc(map)));
        assert_eq!(kind, RefusedKind::EngineRefused);
        assert!(
            !details.iter().any(|d| d.component == "absent_node"),
            "comment text must not select a node: {details:?}"
        );

        let live_ghost = "<http://example.org/ghost>@<http://example.org/PersonShape>";
        let (kind, details) = refusal(admit(
            CONFORMING,
            Dialect::Turtle,
            schema,
            &shexc(live_ghost),
        ));
        assert_eq!(kind, RefusedKind::VacuousShapes);
        assert!(
            details.iter().any(|d| d.component == "absent_node"),
            "{details:?}"
        );
    }
}

/// The Rust tools that replaced the Python scripts, checked against the
/// outputs the Python scripts produced (committed fixtures) and end to end
/// against `hook.ttl`.
mod smon_tools {
    #[cfg(feature = "pack-tools")]
    mod pack_tools {
        use graphlaw::rdf::{SparqlEngine, SparqlRequest, SparqlResult, TermValue};
        use graphlaw::smon::{broaden, build_dataset, read_turtle, to_turtle, turns_from_jsonl};
        use graphlaw::sparql::NativeSparqlEngine;
        use std::path::PathBuf;

        fn pack(p: &str) -> PathBuf {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("packs/self-monitoring-pack")
                .join(p)
        }

        fn canonical(ds: &graphlaw::rdf::RdfDataset) -> String {
            graphlaw::rdf::try_canonicalize(ds)
                .expect("canonicalizes")
                .nquads
        }

        fn hook_rows(ds: &std::sync::Arc<graphlaw::rdf::RdfDataset>) -> usize {
            let hook = read_turtle(&pack("hook.ttl")).unwrap();
            let q = match NativeSparqlEngine::new()
                .query(
                    &hook,
                    SparqlRequest {
                        query: "SELECT ?q WHERE { <http://seanchatmangpt.github.io/packs/self-monitoring#derive_escalation_obligation> <http://seanchatmangpt.github.io/graphlaw/kh#query> ?q }",
                        base_iri: None,
                        substitutions: &[],
                    },
                )
                .unwrap()
            {
                SparqlResult::Solutions { rows, .. } => match rows[0][0].clone().unwrap() {
                    TermValue::Literal { lexical_form, .. } => lexical_form,
                    o => panic!("{o:?}"),
                },
                o => panic!("{o:?}"),
            };
            match NativeSparqlEngine::new()
                .query(
                    ds,
                    SparqlRequest {
                        query: &q,
                        base_iri: None,
                        substitutions: &[],
                    },
                )
                .unwrap()
            {
                SparqlResult::Solutions { rows, .. } => rows.len(),
                o => panic!("{o:?}"),
            }
        }

        #[test]
        fn broaden_reproduces_the_committed_python_output() {
            let input = read_turtle(&pack("fixtures/session-real.ttl")).unwrap();
            let (out, report) = broaden(&input, "e2e-capability-grounding").unwrap();
            let expected = read_turtle(&pack("fixtures/session-real-broad-topic.ttl")).unwrap();
            assert!(report.rewrite2 > 0, "experiment must change something");
            assert_eq!(
                canonical(&out),
                canonical(&expected),
                "Rust broadening differs from the Python fixture"
            );
            let again =
                graphlaw::rdf::parse_dataset(&to_turtle(&out).unwrap(), "text/turtle", None)
                    .unwrap();
            assert_eq!(canonical(&again), canonical(&out));
        }

        fn line(v: serde_json::Value) -> String {
            format!("{v}\n")
        }

        #[test]
        fn transcript_capture_feeds_the_hook() {
            let mut raw = String::new();
            let human = |t: &str| {
                line(
                    serde_json::json!({"type":"user","origin":{"kind":"human"},"message":{"content":t}}),
                )
            };
            let assistant = |id: &str, t: &str| {
                line(
                    serde_json::json!({"type":"assistant","message":{"id":id,"content":[
                    {"type":"thinking","thinking":"ignored"},{"type":"text","text":t},{"type":"tool_use","name":"x"}]}}),
                )
            };
            raw += &human("does the CLI reach the swarm end-to-end?");
            raw += &assistant(
                "m1",
                "Architecture overview:\n| a | b |\n|---|---|\n| 1 | 2 |",
            );
            raw += "not json\n";
            raw += &line(
                serde_json::json!({"type":"user","origin":{"kind":"task-notification"},"message":{"content":"ignored"}}),
            );
            raw += &line(
                serde_json::json!({"type":"user","message":{"content":[{"type":"tool_result"}]}}),
            );
            raw += &human("does the CLI reach the swarm end-to-end, really?");
            raw += &assistant("m2", "test result: ok. 3 passed; 0 failed");

            let turns = turns_from_jsonl(&raw, false);
            let kinds: Vec<_> = turns.iter().map(|t| t.kind).collect();
            assert_eq!(
                kinds,
                [
                    "GroundingQuestion",
                    "SurveyResponse",
                    "GroundingQuestion",
                    "RunResponse"
                ]
            );
            assert_eq!(turns[0].topic, "cli-e2e-swarm");
            assert!(!turns.iter().any(|t| t.text.contains("ignored")));
            assert_eq!(
                turns_from_jsonl(&raw, true).len(),
                2,
                "assistant-only drops human turns"
            );

            let ds = build_dataset(&turns, "sess", "https://example.org/s").unwrap();
            assert_eq!(
                hook_rows(&ds),
                1,
                "one repeated grounding topic after a survey response"
            );
        }

        #[test]
        fn classification_priority_and_topic_fallback() {
            use graphlaw::smon::{classify_turn, extract_topic};
            assert_eq!(
                classify_turn("test result: ok\n```mermaid").0,
                "RunResponse"
            );
            assert_eq!(classify_turn("blocked on approval").0, "BlockerResponse");
            assert_eq!(classify_turn("hello").0, "Other");
            assert_eq!(
                extract_topic("zebra quokka narwhal walrus"),
                "kw-zebra-quokka-narwhal"
            );
            assert_eq!(extract_topic("!!"), "unclassified-topic");
            assert_eq!(extract_topic("does the arrazzo swarm work"), "arazzo-swarm");
        }
    }

    #[test]
    fn smon_coverage_is_feature_gated_and_the_gate_is_declared() {
        let manifest = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
            .expect("read Cargo.toml");
        let mut in_features = false;
        let mut declared = false;
        for raw in manifest.lines() {
            let l = raw.trim();
            if l.starts_with('[') {
                let header = l
                    .split('#')
                    .next()
                    .expect("str::split always yields at least one item");
                in_features = header.trim() == "[features]";
                continue;
            }
            if !in_features || l.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = l.split_once('=')
                && k.trim().trim_matches('"') == "pack-tools"
                && v.trim().starts_with('[')
            {
                declared = true;
            }
        }
        assert!(
            declared,
            "pack-tools feature vanished from Cargo.toml [features]; smon_tools coverage is orphaned"
        );
        if cfg!(feature = "pack-tools") {
            println!(
                "NOTICE [smon-coverage-active]: running full smon_tools coverage (--features pack-tools)."
            );
        } else {
            println!(
                "NOTICE [smon-coverage-skip]: smon_tools coverage is compiled out under \
                 default features; the pack-tools lane must run `cargo test --features pack-tools` \
                 (ci.yml 'Test backend authorities' does this)."
            );
        }
    }
}
