//! Chicago-pure end-to-end court for the Elixir AST-in-RDF pipeline.
//!
//! Exercises:
//! `source -> parse_source -> validate_program -> to_turtle -> from_turtle
//!  -> compile_turtle -> verify_seal -> program_to_quoted_json
//!  -> quoted_json_to_program -> emit_program -> re-parse_source -> analyze_program`
//!
//! Paired negative mutants verify fail-closed refusal at each trust boundary.

use graphlaw::elixir_ast::{
    RefusalCode, analyze_program, compile_source, compile_turtle, emit_program, from_turtle,
    parse_source, program_to_quoted_json, quoted_json_to_program, to_turtle, validate_program,
};

const SAFE_SOURCE: &str = "\
defmodule MyApp.Calculator do
  @moduledoc \"Deterministic arithmetic helpers.\"
  alias MyApp.Math

  def add(a, b) do
    a + b
  end

  def check(x) do
    if x > 0 do
      :positive
    else
      :non_positive
    end
  end

  defp double(n) do
    n * 2
  end
end
";

const UNSAFE_SOURCE: &str = "\
defmodule MyApp.Unsafe do
  def run(expr) do
    Code.eval_string(expr)
  end
end
";

#[test]
fn elixir_ast_full_pipeline_fixed_point_and_seal() {
    // 1. Parse and validate source.
    let parsed = parse_source(SAFE_SOURCE).expect("safe source should parse");
    validate_program(&parsed).expect("safe program should validate");

    // 2. RDF Turtle round-trip.
    let turtle = to_turtle(&parsed);
    let from_rdf = from_turtle(&turtle).expect("emitted Turtle should parse back");
    assert_eq!(
        from_rdf, parsed,
        "AST must be fixed-point equal across RDF round-trip"
    );

    // 3. Proof-carrying compilation from Turtle and seal verification.
    let compiled = compile_turtle(&turtle).expect("valid Turtle should compile and seal");
    assert_eq!(
        compiled.program, parsed,
        "compiled program must match parsed AST"
    );
    assert!(
        compiled.verify_seal(),
        "freshly compiled artifact seal must verify"
    );
    assert!(
        compiled.ni_digest.starts_with("ni:///sha-512;"),
        "ni_digest must use RFC 6920 ni:///sha-512; prefix, got {}",
        compiled.ni_digest
    );
    assert_eq!(
        compiled.seal_hex.len(),
        64,
        "seal_hex must be 32 bytes hex-encoded"
    );

    // 4. Quoted-JSON round-trip.
    let quoted = program_to_quoted_json(&compiled.program);
    let from_quoted =
        quoted_json_to_program(&quoted).expect("emitted Quoted-JSON should parse back");
    assert_eq!(
        from_quoted, parsed,
        "AST must be fixed-point equal across Quoted-JSON round-trip"
    );

    // 5. Source emission and re-parse fixed-point.
    let emitted = emit_program(&from_quoted);
    let reparsed = parse_source(&emitted).expect("emitted source should re-parse");
    assert_eq!(
        reparsed, parsed,
        "AST must be fixed-point equal across emit_program + parse_source round-trip"
    );

    // 6. Safety census and structural metrics.
    let metrics = analyze_program(&reparsed);
    assert!(
        metrics.unsafe_calls.is_empty(),
        "safe program must have zero unsafe calls, found {:?}",
        metrics.unsafe_calls
    );
    assert_eq!(metrics.module_count, 1);
    assert_eq!(metrics.function_count, 3);
    assert_eq!(metrics.directive_count, 1);
    assert!(metrics.node_count > 0);
    assert!(metrics.branch_count >= 1);
}

#[test]
fn unsafe_call_refuses_at_validate_compile_source_and_compile_turtle() {
    let parsed = parse_source(UNSAFE_SOURCE).expect("unsafe source is syntactically valid");

    let metrics = analyze_program(&parsed);
    assert!(
        !metrics.unsafe_calls.is_empty(),
        "analyzer must report Code.eval_string as unsafe"
    );

    let err_validate = validate_program(&parsed).expect_err("validate_program must refuse");
    assert_eq!(err_validate.code, RefusalCode::UnsafeCall);

    let err_compile_src = compile_source(UNSAFE_SOURCE).expect_err("compile_source must refuse");
    assert_eq!(err_compile_src.code, RefusalCode::UnsafeCall);

    let turtle = to_turtle(&parsed);
    let err_compile_ttl = compile_turtle(&turtle).expect_err("compile_turtle must refuse");
    assert_eq!(err_compile_ttl.code, RefusalCode::UnsafeCall);
}

#[test]
fn tampered_seal_or_payload_fails_verify_seal() {
    let compiled = compile_source(SAFE_SOURCE).expect("safe source should compile");
    assert!(compiled.verify_seal());

    let mut bad_bytes = compiled.clone();
    bad_bytes.admission_seal[0] ^= 0xFF;
    assert!(
        !bad_bytes.verify_seal(),
        "flipped seal byte must fail verify_seal"
    );

    let mut bad_source = compiled.clone();
    bad_source.source.push_str("\n# tampered\n");
    assert!(
        !bad_source.verify_seal(),
        "mutated source must fail verify_seal"
    );

    let mut bad_turtle = compiled.clone();
    bad_turtle.turtle.push_str("\n# tampered\n");
    assert!(
        !bad_turtle.verify_seal(),
        "mutated turtle must fail verify_seal"
    );

    let mut bad_digest = compiled.clone();
    bad_digest.ni_digest.push('X');
    assert!(
        !bad_digest.verify_seal(),
        "mutated ni_digest must fail verify_seal"
    );
}

#[test]
fn corrupted_turtle_fails_compile_turtle() {
    let truncated = "@prefix ex: <http://graphlaw.org/elixir-ast#> .\nex:bad a";
    assert!(
        compile_turtle(truncated).is_err(),
        "truncated Turtle must fail compile_turtle"
    );

    let garbage = "<<<not valid turtle>>>";
    assert!(
        compile_turtle(garbage).is_err(),
        "garbage Turtle must fail compile_turtle"
    );
}

#[test]
fn malformed_source_fails_parse_source() {
    let unclosed_module = "defmodule Broken do\n  def f(x) do\n    x + 1\n";
    assert!(
        parse_source(unclosed_module).is_err(),
        "unclosed defmodule must fail parse_source"
    );

    let unbalanced_parens = "defmodule Bad do\n  def f(x do\n    x\n  end\nend\n";
    assert!(
        parse_source(unbalanced_parens).is_err(),
        "unbalanced parenthesis must fail parse_source"
    );
}
