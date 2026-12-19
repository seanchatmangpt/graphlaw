//! Chicago-pure integration court for the Elixir AST <-> RDF Turtle codec.
//!
//! Exercises `graphlaw::elixir_ast::{parse_source, to_turtle, from_turtle, RefusalCode}`
//! across lossless round-trip laws, byte determinism, and fail-closed negative mutants.

use graphlaw::elixir_ast::{MAX_EX_AST_DEPTH, RefusalCode, from_turtle, parse_source, to_turtle};

const TTL_PREFIXES: &str = "\
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
";

const COMPLEX_MODULE_SRC: &str = r#"
defmodule MyApp.Ledger do
  @moduledoc "Pure ledger helpers."
  alias MyApp.Math

  def add(a, b) when a > 0 do
    a + b
  end

  def classify(value) do
    case value do
      {:ok, n} -> n
      _ -> 0
    end
  end

  defp check(flag, label) do
    if flag do
      label
    else
      "none"
    end
  end
end
"#;

#[test]
fn positive_round_trip_multi_function_module() {
    let parsed = parse_source(COMPLEX_MODULE_SRC).expect("complex module should parse");
    let turtle = to_turtle(&parsed);
    let decoded = from_turtle(&turtle).expect("encoded Turtle should decode");

    assert_eq!(decoded, parsed);
    assert_eq!(decoded.modules.len(), 1);
    assert_eq!(decoded.modules[0].functions.len(), 3);
    assert!(!turtle.contains("_:"));
}

#[test]
fn positive_round_trip_empty_program() {
    let parsed = parse_source("").expect("empty source should parse");
    assert!(parsed.modules.is_empty());

    let turtle = to_turtle(&parsed);
    let decoded = from_turtle(&turtle).expect("empty program Turtle should decode");

    assert_eq!(decoded, parsed);
}

#[test]
fn positive_round_trip_string_escaping() {
    let src = r#"
defmodule EscapeTest do
  def sample do
    "line1\nline2\t\"quoted\"\\slash"
  end
end
"#;
    let parsed = parse_source(src).expect("escaped string module should parse");
    let turtle = to_turtle(&parsed);
    let decoded = from_turtle(&turtle).expect("escaped string Turtle should decode");

    assert_eq!(decoded, parsed);
}

#[test]
fn positive_deterministic_turtle_bytes() {
    let parsed = parse_source(COMPLEX_MODULE_SRC).expect("complex module should parse");
    let first = to_turtle(&parsed);
    let second = to_turtle(&parsed);

    assert_eq!(first, second);
    assert_eq!(first.as_bytes(), second.as_bytes());
    assert!(first.contains("@prefix ex: <http://graphlaw.org/elixir-ast#> ."));
    assert!(first.contains("@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> ."));
    assert!(first.contains("@prefix xsd: <http://www.w3.org/2001/XMLSchema#> ."));
    assert!(!first.contains("_:"));
}

#[test]
fn negative_unknown_ex_class_refused() {
    let ttl = format!(
        "{TTL_PREFIXES}
<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:UnknownWidget .
<http://graphlaw.org/elixir-ast/n/1> ex:index \"0\"^^xsd:integer .
"
    );

    let err = from_turtle(&ttl).expect_err("unknown ex: class must be refused");
    assert_eq!(err.code, RefusalCode::UnsupportedNode);
}

#[test]
fn negative_missing_required_property_refused() {
    let ttl = format!(
        "{TTL_PREFIXES}
<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index \"0\"^^xsd:integer .
"
    );

    let err = from_turtle(&ttl).expect_err("missing ex:name must be refused");
    assert_eq!(err.code, RefusalCode::MissingProperty);
}

#[test]
fn negative_duplicate_single_valued_predicate_refused() {
    let ttl = format!(
        "{TTL_PREFIXES}
<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index \"0\"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/1> ex:name \"First\"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:name \"Second\"^^xsd:string .
"
    );

    let err = from_turtle(&ttl).expect_err("duplicate single-valued ex:name must be refused");
    assert_eq!(err.code, RefusalCode::DuplicateClause);
}

#[test]
fn negative_cyclic_node_reference_refused() {
    // Note: `rdf_codec::Decoder::enter` reports active-set cycles as `MalformedAst`
    // (distinct from depth-bound overflow, which returns `NestingDepth`).
    let ttl = format!(
        "{TTL_PREFIXES}
<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index \"0\"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/1> ex:name \"Cycle\"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:function <http://graphlaw.org/elixir-ast/n/2> .
<http://graphlaw.org/elixir-ast/n/2> rdf:type ex:Function .
<http://graphlaw.org/elixir-ast/n/2> ex:index \"0\"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/2> ex:kind \"def\"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:name \"loop\"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:body <http://graphlaw.org/elixir-ast/n/3> .
<http://graphlaw.org/elixir-ast/n/3> rdf:type ex:ExprRaise .
<http://graphlaw.org/elixir-ast/n/3> ex:message <http://graphlaw.org/elixir-ast/n/3> .
"
    );

    let err = from_turtle(&ttl).expect_err("cyclic node reference must be refused");
    assert_eq!(err.code, RefusalCode::MalformedAst);
}

#[test]
fn negative_excessive_nesting_depth_refused() {
    let mut ttl = String::from(TTL_PREFIXES);
    ttl.push_str(
        "\n\
<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index \"0\"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/1> ex:name \"Deep\"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:function <http://graphlaw.org/elixir-ast/n/2> .
<http://graphlaw.org/elixir-ast/n/2> rdf:type ex:Function .
<http://graphlaw.org/elixir-ast/n/2> ex:index \"0\"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/2> ex:kind \"def\"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:name \"f\"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:body <http://graphlaw.org/elixir-ast/n/3> .
",
    );

    let chain_len = MAX_EX_AST_DEPTH + 2;
    for i in 0..chain_len {
        let cur = 3 + i;
        let next = cur + 1;
        ttl.push_str(&format!(
            "<http://graphlaw.org/elixir-ast/n/{cur}> rdf:type ex:ExprRaise .\n\
<http://graphlaw.org/elixir-ast/n/{cur}> ex:message <http://graphlaw.org/elixir-ast/n/{next}> .\n"
        ));
    }
    let leaf = 3 + chain_len;
    ttl.push_str(&format!(
        "<http://graphlaw.org/elixir-ast/n/{leaf}> rdf:type ex:ExprVar .\n\
<http://graphlaw.org/elixir-ast/n/{leaf}> ex:name \"x\"^^xsd:string .\n"
    ));

    let err = from_turtle(&ttl).expect_err("nesting beyond MAX_EX_AST_DEPTH must be refused");
    assert_eq!(err.code, RefusalCode::NestingDepth);
}

#[test]
fn negative_malformed_turtle_refused() {
    let err = from_turtle("@prefix ex: <http://graphlaw.org/elixir-ast# . broken")
        .expect_err("malformed Turtle must be refused");
    assert_eq!(err.code, RefusalCode::ParseError);
}
