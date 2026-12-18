//! Quarantine vacuity court (extra): start-only ShEx, sh:closed-only shapes,
//! minCount liveness, and shape-map comments. Real validators, no doubles.

use graphlaw::dialect::Dialect;
use graphlaw::quarantine::{RefusedKind, ShapesDialect, Verdict, admit};

const SHACL_PFX: &str =
    "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n";

const CONFORMING: &str =
    "@prefix ex: <http://example.org/> .\nex:alice a ex:Person ; ex:name \"Alice\" .\n";
const VIOLATING: &str = "@prefix ex: <http://example.org/> .\nex:bob a ex:Person .\n";

fn refusal(v: Verdict) -> (RefusedKind, Vec<graphlaw::quarantine::RefusalDetail>) {
    match v {
        Verdict::Refused { kind, details } => (kind, details),
        other => panic!("expected refusal, got {other:?}"),
    }
}

fn shexc(map: &str) -> ShapesDialect {
    ShapesDialect::ShExC {
        shape_map: map.into(),
    }
}

#[test]
fn start_only_shex_schema_is_admitted_and_enforced() {
    let schema = "start = { <http://example.org/name> . }";
    let map = shexc("<http://example.org/alice>@START");
    let ok = admit(CONFORMING, Dialect::Turtle, schema, &map);
    assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");

    // Falsifier: same schema and map, node lacking ex:name must be refused.
    let bad = admit(
        VIOLATING,
        Dialect::Turtle,
        schema,
        &shexc("<http://example.org/bob>@START"),
    );
    let (kind, _) = refusal(bad);
    assert_eq!(kind, RefusedKind::ShapeViolation);
}

#[test]
fn dangling_start_is_refused_as_malformed_shapes() {
    let schema = "start = @<http://example.org/Nope>";
    let v = admit(
        CONFORMING,
        Dialect::Turtle,
        schema,
        &shexc("<http://example.org/alice>@START"),
    );
    let (kind, _) = refusal(v);
    assert_eq!(kind, RefusedKind::MalformedShapes);
}

#[test]
fn shape_with_only_sh_closed_false_is_refused_vacuous_but_minimum_constraint_is_live() {
    let closed_only = format!("{SHACL_PFX}ex:S sh:targetClass ex:Person ; sh:closed false .\n");
    let (kind, _) = refusal(admit(
        CONFORMING,
        Dialect::Turtle,
        &closed_only,
        &ShapesDialect::Shacl,
    ));
    assert_eq!(kind, RefusedKind::VacuousShapes);
    let (kind, _) = refusal(admit(
        VIOLATING,
        Dialect::Turtle,
        &closed_only,
        &ShapesDialect::Shacl,
    ));
    assert_eq!(kind, RefusedKind::VacuousShapes);

    // Paired positive: the same shape with a real constraint is live.
    let live = format!(
        "{SHACL_PFX}ex:S sh:targetClass ex:Person ; sh:closed false ; \
         sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n"
    );
    let ok = admit(CONFORMING, Dialect::Turtle, &live, &ShapesDialect::Shacl);
    assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");
}

#[test]
fn min_count_shape_is_live_admits_or_violates_per_data() {
    let shapes = format!(
        "{SHACL_PFX}ex:S a sh:NodeShape ; sh:targetClass ex:Person ; \
         sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n"
    );
    let ok = admit(CONFORMING, Dialect::Turtle, &shapes, &ShapesDialect::Shacl);
    assert!(matches!(ok, Verdict::Admitted { .. }), "got {ok:?}");
    let (kind, details) = refusal(admit(
        VIOLATING,
        Dialect::Turtle,
        &shapes,
        &ShapesDialect::Shacl,
    ));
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
    // The ShExC shape-map grammar has no comment syntax: the engine refuses it at parse time,
    // and the comment text must never be read as a live `absent_node` selection.
    let (kind, details) = refusal(admit(CONFORMING, Dialect::Turtle, schema, &shexc(map)));
    assert_eq!(kind, RefusedKind::EngineRefused);
    assert!(
        !details.iter().any(|d| d.component == "absent_node"),
        "comment text must not select a node: {details:?}"
    );

    // Falsifier: the same ghost written as a live entry is refused absent_node.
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
