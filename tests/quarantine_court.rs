//! Quarantine admission court: real shapes, real validators, no doubles.

use graphlaw::dialect::Dialect;
use graphlaw::quarantine::{RefusedKind, ShapesDialect, Verdict, admit};

const SHAPES: &str = "\
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix ex: <http://example.org/> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
ex:PersonShape a sh:NodeShape ;
    sh:targetClass ex:Person ;
    sh:property [ sh:path ex:name ; sh:minCount 1 ; sh:datatype xsd:string ] .
";

const CONFORMING: &str = "\
@prefix ex: <http://example.org/> .
ex:alice a ex:Person ; ex:name \"Alice\" .
";

const VIOLATING: &str = "\
@prefix ex: <http://example.org/> .
ex:bob a ex:Person .
";

fn shacl(data: &str, shapes: &str) -> Verdict {
    admit(data, Dialect::Turtle, shapes, &ShapesDialect::Shacl)
}

#[test]
fn conforming_data_is_admitted_with_deterministic_receipt() {
    let a = shacl(CONFORMING, SHAPES);
    let b = shacl(CONFORMING, SHAPES);
    let Verdict::Admitted { receipt_blake3: ra } = a else {
        panic!("conforming data must be admitted, got {a:?}");
    };
    let Verdict::Admitted { receipt_blake3: rb } = b else {
        panic!("conforming data must be admitted, got {b:?}");
    };
    assert_eq!(ra, rb);
    assert_ne!(ra, [0u8; 32]);
}

#[test]
fn receipt_binds_data_and_shapes() {
    let base = shacl(CONFORMING, SHAPES);
    let other_data = shacl(
        "@prefix ex: <http://example.org/> .\nex:carol a ex:Person ; ex:name \"Carol\" .\n",
        SHAPES,
    );
    let other_shapes = shacl(CONFORMING, &format!("{SHAPES}\n# trailing comment\n"));
    let (
        Verdict::Admitted { receipt_blake3: r0 },
        Verdict::Admitted { receipt_blake3: r1 },
        Verdict::Admitted { receipt_blake3: r2 },
    ) = (base, other_data, other_shapes)
    else {
        panic!("all three inputs conform");
    };
    assert_ne!(r0, r1);
    assert_ne!(r0, r2);
}

#[test]
fn violating_data_is_refused_with_exact_violated_constraint() {
    let v = shacl(VIOLATING, SHAPES);
    let Verdict::Refused { kind, details } = v else {
        panic!("violating data must be refused");
    };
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
    let v = shacl(
        "@prefix ex: <http://example.org/> .\nex:x ex:p \"unterminated .\n",
        SHAPES,
    );
    let Verdict::Refused { kind, details } = v else {
        panic!("malformed data must be refused");
    };
    assert_eq!(kind, RefusedKind::MalformedData);
    assert_eq!(details[0].component, "parse");
}

#[test]
fn malformed_shapes_are_refused() {
    let v = shacl(CONFORMING, "this is { not turtle");
    let Verdict::Refused { kind, .. } = v else {
        panic!("malformed shapes must be refused");
    };
    assert_eq!(kind, RefusedKind::MalformedShapes);
}

const SHEX: &str = "<http://example.org/PersonShape> { <http://example.org/name> . }";

#[test]
fn shex_conforming_admitted_and_violating_refused() {
    let dialect = |node: &str| ShapesDialect::ShExC {
        shape_map: format!("<http://example.org/{node}>@<http://example.org/PersonShape>"),
    };
    let ok = admit(CONFORMING, Dialect::Turtle, SHEX, &dialect("alice"));
    assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");

    let bad = admit(VIOLATING, Dialect::Turtle, SHEX, &dialect("bob"));
    let Verdict::Refused { kind, details } = bad else {
        panic!("bob lacks ex:name and must be refused");
    };
    assert_eq!(kind, RefusedKind::ShapeViolation);
    assert!(details.iter().any(|d| d.component.contains("PersonShape")));
}

fn refusal_kind(v: Verdict) -> RefusedKind {
    match v {
        Verdict::Refused { kind, .. } => kind,
        other => panic!("expected refusal, got {other:?}"),
    }
}

fn receipt_of(v: Verdict) -> [u8; 32] {
    match v {
        Verdict::Admitted { receipt_blake3 } => receipt_blake3,
        other => panic!("expected admission, got {other:?}"),
    }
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
    let shexc = ShapesDialect::ShExC {
        shape_map: "<http://example.org/alice>@<http://example.org/PersonShape>".into(),
    };
    assert_eq!(
        refusal_kind(admit(CONFORMING, Dialect::Turtle, "  ", &shexc)),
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
        let c = ShapesDialect::ShExC {
            shape_map: shape_map.into(),
        };
        assert_eq!(
            refusal_kind(admit(CONFORMING, Dialect::Turtle, SHEX, &c)),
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

const SHEXJ: &str = "{\"type\":\"Schema\",\"@context\":\"http://www.w3.org/ns/shex.jsonld\",\"shapes\":[{\"type\":\"Shape\",\"id\":\"http://e/S\",\"expression\":{\"type\":\"TripleConstraint\",\"predicate\":\"http://e/p\"}}]}";
const SHEXJ_DATA: &str = "<http://e/n> <http://e/p> \"v\" .\n<http://e/m> <http://e/p> \"w\" .\n<http://e/bad> <http://e/q> \"v\" .\n";

fn shexj_map(node: &str) -> ShapesDialect {
    ShapesDialect::ShExJ {
        shape_map: format!("<http://e/{node}>@<http://e/S>"),
    }
}

#[test]
fn shexj_conforming_admitted_and_violating_refused() {
    let ok = admit(SHEXJ_DATA, Dialect::Turtle, SHEXJ, &shexj_map("n"));
    assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");
    let bad = admit(SHEXJ_DATA, Dialect::Turtle, SHEXJ, &shexj_map("bad"));
    let Verdict::Refused { kind, details } = bad else {
        panic!("node lacking http://e/p must be refused");
    };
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
        let v = admit(CONFORMING, d, SHAPES, &ShapesDialect::Shacl);
        let Verdict::Refused { kind, details } = v else {
            panic!("{d:?} must be refused as data dialect");
        };
        assert_eq!(kind, RefusedKind::MalformedData);
        assert_eq!(details[0].component, "dialect");
    }
}

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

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
fn every_supported_rdf_dialect_admits_conforming_data_with_nonzero_receipt() {
    for (dialect, doc) in per_dialect_alice() {
        let v = admit(&doc, dialect, SHAPES, &ShapesDialect::Shacl);
        let r = receipt_of(v);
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
    let bare = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\nex:EmptyShape a sh:NodeShape .\n";
    assert_eq!(
        refusal_kind(shacl(CONFORMING, bare)),
        RefusedKind::VacuousShapes
    );
    assert_eq!(
        refusal_kind(shacl(VIOLATING, bare)),
        RefusedKind::VacuousShapes
    );
}

#[test]
fn shacl_shape_with_target_but_no_constraint_is_refused_as_vacuous() {
    let targeted_only = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\nex:S a sh:NodeShape ; sh:targetClass ex:Person .\n";
    assert_eq!(
        refusal_kind(shacl(VIOLATING, targeted_only)),
        RefusedKind::VacuousShapes
    );
}

#[test]
fn shacl_shape_with_constraint_but_no_target_is_refused_as_vacuous() {
    let untargeted = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\nex:S a sh:NodeShape ; sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n";
    assert_eq!(
        refusal_kind(shacl(VIOLATING, untargeted)),
        RefusedKind::VacuousShapes
    );
}

#[test]
fn shex_map_over_absent_node_is_refused_never_admitted() {
    let ghost = |shape_map: &str| ShapesDialect::ShExC {
        shape_map: shape_map.into(),
    };
    let v = admit(
        CONFORMING,
        Dialect::Turtle,
        SHEX,
        &ghost("<http://example.org/nobody>@<http://example.org/PersonShape>"),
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

const SHACL_PFX: &str =
    "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n";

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
    let shapes = format!("{SHACL_PFX}ex:S sh:targetClass ex:Person ; sh:nodeKind sh:BlankNode .\n");
    assert_eq!(
        refusal_kind(shacl(CONFORMING, &shapes)),
        RefusedKind::ShapeViolation
    );
    let shapes_ok = format!("{SHACL_PFX}ex:S sh:targetClass ex:Person ; sh:nodeKind sh:IRI .\n");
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
    let c = ShapesDialect::ShExC {
        shape_map: "<http://example.org/alice>@<http://example.org/PersonShape>".into(),
    };
    assert_eq!(
        refusal_kind(admit(
            CONFORMING,
            Dialect::Turtle,
            "PREFIX ex: <http://example.org/>\n",
            &c
        )),
        RefusedKind::VacuousShapes
    );
}

#[test]
fn malformed_shexc_is_refused() {
    let v = admit(
        CONFORMING,
        Dialect::Turtle,
        "<http://example.org/PersonShape> { <http://example.org/name",
        &ShapesDialect::ShExC {
            shape_map: "<http://example.org/alice>@<http://example.org/PersonShape>".into(),
        },
    );
    let Verdict::Refused { kind, .. } = v else {
        panic!("malformed ShExC must be refused");
    };
    assert_eq!(kind, RefusedKind::MalformedShapes);
}
