//! SHACL conformance court for the GraphLaw Elixir AST ontology and shapes.
//!
//! Uses `graphlaw::purrdf::parse_dataset` and
//! `graphlaw::purrdf::shapes::engine::{parse_shapes, validate_dataset}` directly
//! against the real ontology and shape files on disk and real emitted output
//! from `graphlaw::elixir_ast::to_turtle`.

use graphlaw::elixir_ast::{
    DefKind, DirectiveKind, ExDirective, ExExpr, ExFunction, ExLiteral, ExModule, ExPattern,
    ExProgram, Ident, ModuleName, to_turtle,
};
use graphlaw::purrdf::parse_dataset;
use graphlaw::purrdf::shapes::engine::{parse_shapes, validate_dataset};

const ONTOLOGY_TTL_PATH: &str = "ontologies/elixir-ast.ttl";
const SHAPES_TTL_PATH: &str = "ontologies/shapes/elixir-ast.shapes.ttl";

const PFX: &str = "@prefix ex: <http://graphlaw.org/elixir-ast#> .\n\
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n";

fn read_repo_file(rel_path: &str) -> String {
    let full = format!("{}/{rel_path}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("failed to read {full}: {e}"))
}

fn validate_ttl(data_ttl: &str) -> (bool, String) {
    let shapes_ttl = read_repo_file(SHAPES_TTL_PATH);
    let shapes = parse_shapes(&shapes_ttl, None)
        .unwrap_or_else(|e| panic!("{SHAPES_TTL_PATH} must parse cleanly: {e}"));
    let dataset = parse_dataset(data_ttl.as_bytes(), "text/turtle", None)
        .unwrap_or_else(|e| panic!("data Turtle must parse cleanly: {e}\n---\n{data_ttl}"));
    let report = validate_dataset(&dataset, &shapes)
        .unwrap_or_else(|e| panic!("SHACL validation must execute without error: {e}"));
    (report.conforms, format!("{:?}", report.results))
}

fn assert_non_conforming(body_ttl: &str, label: &str) {
    let doc = format!("{PFX}{body_ttl}");
    let (conforms, _results) = validate_ttl(&doc);
    assert!(
        !conforms,
        "{label}: expected non-conformance, but report conformed:\n{doc}"
    );
}

fn sample_valid_program() -> ExProgram {
    ExProgram {
        modules: vec![ExModule {
            name: ModuleName("MyApp.Math".to_string()),
            moduledoc: None,
            directives: vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("MyApp.Helper".to_string()),
                opts: None,
            }],
            struct_def: None,
            attributes: Vec::new(),
            functions: vec![ExFunction {
                kind: DefKind::Def,
                name: Ident("clamp_positive".to_string()),
                params: vec![ExPattern::Var("x".to_string())],
                guard: None,
                body: ExExpr::If {
                    cond: Box::new(ExExpr::Lit(ExLiteral::Bool(true))),
                    then_branch: Box::new(ExExpr::Var("x".to_string())),
                    else_branch: Some(Box::new(ExExpr::Lit(ExLiteral::Integer(0)))),
                },
                doc: None,
                spec: None,
            }],
        }],
    }
}

#[test]
fn ontology_and_shapes_parse_cleanly() {
    let ontology_ttl = read_repo_file(ONTOLOGY_TTL_PATH);
    let _ontology = parse_dataset(ontology_ttl.as_bytes(), "text/turtle", None)
        .unwrap_or_else(|e| panic!("{ONTOLOGY_TTL_PATH} must parse cleanly: {e}"));

    let shapes_ttl = read_repo_file(SHAPES_TTL_PATH);
    let _shapes = parse_shapes(&shapes_ttl, None)
        .unwrap_or_else(|e| panic!("{SHAPES_TTL_PATH} must parse cleanly: {e}"));
}

#[test]
fn valid_emitted_program_conforms() {
    let program = sample_valid_program();
    let turtle = to_turtle(&program);
    let (conforms, results) = validate_ttl(&turtle);
    assert!(
        conforms,
        "valid emitted Elixir AST Turtle must conform to {SHAPES_TTL_PATH}; results: {results}\n---\n{turtle}"
    );
}

#[test]
fn negative_mutant_invalid_module_name_rejected() {
    assert_non_conforming(
        "ex:m1 a ex:Module ; ex:name \"lowercase\" .\n",
        "invalid ex:Module name (\"lowercase\")",
    );
}

#[test]
fn negative_mutant_missing_function_body_rejected() {
    assert_non_conforming(
        "ex:f1 a ex:Function ; ex:name \"foo\" ; ex:kind \"def\" .\n",
        "missing ex:body on ex:Function",
    );
}

#[test]
fn negative_mutant_invalid_def_kind_rejected() {
    assert_non_conforming(
        "ex:f2 a ex:Function ; ex:name \"foo\" ; ex:kind \"evil\" ; ex:body ex:b1 .\n",
        "invalid ex:kind (\"evil\") on ex:Function",
    );
}

#[test]
fn negative_mutant_invalid_directive_kind_rejected() {
    assert_non_conforming(
        "ex:d1 a ex:Directive ; ex:kind \"exec\" ; ex:module \"Kernel\" .\n",
        "invalid ex:kind (\"exec\") on ex:Directive",
    );
}

#[test]
fn negative_mutant_missing_if_then_branch_rejected() {
    assert_non_conforming(
        "ex:i1 a ex:ExprIf ; ex:cond ex:c1 .\n",
        "missing ex:then on ex:ExprIf",
    );
}
