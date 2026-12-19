//! Consolidated Chicago-pure court for `graphlaw::elixir_ast`.
//!
//! Covers the full Elixir AST-in-RDF pipeline across 8 cohesive modules:
//! - `e2e`: full source -> AST -> RDF -> seal -> quoted-JSON -> emit -> analyze pipeline
//! - `metrics`: `AstMetrics`, branching/cyclomatic complexity, and unsafe-call census
//! - `parser_emitter`: parser/emitter round-trip fixed points and lexer/parser refusals
//! - `quoted`: 3-tuple quoted-AST JSON round-trip and negative mutants
//! - `rdf_codec`: RDF Turtle codec round-trip, determinism, and structural refusals
//! - `seal`: domain-separated SHA-512[..32] sealing and 1-bit tamper rejection
//! - `security_matrix`: unsafe call refusal, safe twins, injection, and bound limits
//! - `shacl`: SHACL conformance against `ontologies/elixir-ast.ttl` and shapes

use graphlaw::elixir_ast::{
    DefKind, ExDirective, ExExpr, ExFunction, ExModule, ExPattern, ExProgram, Ident, ModuleName,
};

const TTL_PREFIXES: &str = "\
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
";

fn single_fn_program(
    module_name: &str,
    directives: Vec<ExDirective>,
    fn_name: &str,
    params: Vec<ExPattern>,
    body: ExExpr,
) -> ExProgram {
    ExProgram {
        modules: vec![ExModule {
            name: ModuleName(module_name.to_string()),
            moduledoc: None,
            directives,
            struct_def: None,
            attributes: Vec::new(),
            functions: vec![ExFunction {
                kind: DefKind::Def,
                name: Ident(fn_name.to_string()),
                params,
                guard: None,
                body,
                doc: None,
                spec: None,
            }],
        }],
    }
}

fn assert_seal_shape(ni_digest: &str, seal_hex: &str) {
    assert!(
        ni_digest.starts_with("ni:///sha-512;"),
        "ni_digest must use RFC 6920 ni:///sha-512; prefix, got {ni_digest}"
    );
    assert_eq!(seal_hex.len(), 64, "seal_hex must be 32 bytes hex-encoded");
    assert!(
        seal_hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "seal_hex must be lowercase hex: {seal_hex}"
    );
}

mod e2e {
    use super::assert_seal_shape;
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
        let parsed = parse_source(SAFE_SOURCE).expect("safe source should parse");
        validate_program(&parsed).expect("safe program should validate");

        let turtle = to_turtle(&parsed);
        let from_rdf = from_turtle(&turtle).expect("emitted Turtle should parse back");
        assert_eq!(
            from_rdf, parsed,
            "AST must be fixed-point equal across RDF round-trip"
        );

        let compiled = compile_turtle(&turtle).expect("valid Turtle should compile and seal");
        assert_eq!(
            compiled.program, parsed,
            "compiled program must match parsed AST"
        );
        assert!(
            compiled.verify_seal(),
            "freshly compiled artifact seal must verify"
        );
        assert_seal_shape(&compiled.ni_digest, &compiled.seal_hex);

        let quoted = program_to_quoted_json(&compiled.program);
        let from_quoted =
            quoted_json_to_program(&quoted).expect("emitted Quoted-JSON should parse back");
        assert_eq!(
            from_quoted, parsed,
            "AST must be fixed-point equal across Quoted-JSON round-trip"
        );

        let emitted = emit_program(&from_quoted);
        let reparsed = parse_source(&emitted).expect("emitted source should re-parse");
        assert_eq!(
            reparsed, parsed,
            "AST must be fixed-point equal across emit_program + parse_source round-trip"
        );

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

        let err_compile_src =
            compile_source(UNSAFE_SOURCE).expect_err("compile_source must refuse");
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
}

mod metrics {
    use graphlaw::elixir_ast::{ExProgram, analyze_module, analyze_program, parse_source};
    use serde_json::json;

    #[test]
    fn empty_program_yields_all_zeros_and_matching_json() {
        let empty = ExProgram { modules: vec![] };
        let metrics = analyze_program(&empty);

        assert_eq!(metrics.module_count, 0);
        assert_eq!(metrics.function_count, 0);
        assert_eq!(metrics.directive_count, 0);
        assert_eq!(metrics.node_count, 0);
        assert_eq!(metrics.max_depth, 0);
        assert_eq!(metrics.branch_count, 0);
        assert_eq!(metrics.cyclomatic_complexity, 0);
        assert!(metrics.unsafe_calls.is_empty());

        assert_eq!(
            metrics.to_json(),
            json!({
                "module_count": 0,
                "function_count": 0,
                "directive_count": 0,
                "node_count": 0,
                "max_depth": 0,
                "branch_count": 0,
                "cyclomatic_complexity": 0,
                "unsafe_calls": [],
            })
        );
    }

    #[test]
    fn simple_module_yields_exact_counts_and_matching_json() {
        let src = r#"
defmodule Sample.Math do
  alias Sample.Helpers

  def add(a, b) do
    a + b
  end
end
"#;

        let program = parse_source(src).expect("simple module should parse");
        let metrics = analyze_program(&program);

        assert_eq!(metrics.module_count, 1);
        assert_eq!(metrics.function_count, 1);
        assert_eq!(metrics.directive_count, 1);
        assert_eq!(metrics.node_count, 8);
        assert_eq!(metrics.max_depth, 4);
        assert_eq!(metrics.branch_count, 0);
        assert_eq!(metrics.cyclomatic_complexity, 1);
        assert!(metrics.unsafe_calls.is_empty());

        assert_eq!(analyze_module(&program.modules[0]), metrics);

        assert_eq!(
            metrics.to_json(),
            json!({
                "module_count": metrics.module_count,
                "function_count": metrics.function_count,
                "directive_count": metrics.directive_count,
                "node_count": metrics.node_count,
                "max_depth": metrics.max_depth,
                "branch_count": metrics.branch_count,
                "cyclomatic_complexity": metrics.cyclomatic_complexity,
                "unsafe_calls": [],
            })
        );
    }

    #[test]
    fn branching_constructs_increase_branch_count_and_complexity_monotonically() {
        let base = r#"
defmodule Sample.Flow do
  def decide(x) do
    x
  end
end
"#;

        let with_if = r#"
defmodule Sample.Flow do
  def decide(x) do
    if x > 0 do
      1
    else
      0
    end
  end
end
"#;

        let with_if_case = r#"
defmodule Sample.Flow do
  def decide(x) do
    if x > 0 do
      case x do
        1 -> :one
        _ -> :many
      end
    else
      0
    end
  end
end
"#;

        let with_if_case_cond = r#"
defmodule Sample.Flow do
  def decide(x) do
    if x > 0 do
      case x do
        1 -> :one
        _ ->
          cond do
            x > 10 -> :big
            true -> :small
          end
      end
    else
      0
    end
  end
end
"#;

        let with_if_case_cond_with = r#"
defmodule Sample.Flow do
  def decide(x) do
    if x > 0 do
      case x do
        1 -> :one
        _ ->
          cond do
            x > 10 ->
              with {:ok, y} <- fetch(x),
                   {:ok, z} <- check(y) do
                z
              else
                _ -> :err
              end
            true -> :small
          end
      end
    else
      0
    end
  end
end
"#;

        let cases = [
            ("base", base, 0usize),
            ("if", with_if, 1),
            ("if+case(2)", with_if_case, 3),
            ("if+case(2)+cond(2)", with_if_case_cond, 5),
            ("if+case(2)+cond(2)+with(2)", with_if_case_cond_with, 7),
        ];

        let mut prev: Option<(usize, usize)> = None;
        for (label, src, expected_branches) in cases {
            let program = parse_source(src).unwrap_or_else(|e| panic!("{label} should parse: {e}"));
            let metrics = analyze_program(&program);

            assert_eq!(metrics.module_count, 1, "{label}: module_count");
            assert_eq!(metrics.function_count, 1, "{label}: function_count");
            assert_eq!(
                metrics.branch_count, expected_branches,
                "{label}: branch_count"
            );
            assert_eq!(
                metrics.cyclomatic_complexity,
                metrics.function_count + metrics.branch_count,
                "{label}: cyclomatic_complexity"
            );

            if let Some((prev_branches, prev_cc)) = prev {
                assert!(
                    metrics.branch_count > prev_branches,
                    "{label}: expected branch_count {} > {prev_branches}",
                    metrics.branch_count
                );
                assert!(
                    metrics.cyclomatic_complexity > prev_cc,
                    "{label}: expected cyclomatic_complexity {} > {prev_cc}",
                    metrics.cyclomatic_complexity
                );
            }
            prev = Some((metrics.branch_count, metrics.cyclomatic_complexity));
        }
    }

    #[test]
    fn unsafe_census_reports_code_eval_string_and_system_cmd_without_validation() {
        let src = r#"
defmodule Sample.Unsafe do
  def run_eval(code) do
    Code.eval_string(code)
  end

  def run_cmd(bin) do
    System.cmd(bin, [])
  end
end
"#;

        let program = parse_source(src).expect("unsafe module should parse without validation");
        let metrics = analyze_program(&program);

        assert_eq!(metrics.module_count, 1);
        assert_eq!(metrics.function_count, 2);
        assert_eq!(metrics.unsafe_calls.len(), 2);

        assert_eq!(metrics.unsafe_calls[0].module, "Sample.Unsafe");
        assert_eq!(metrics.unsafe_calls[0].function, "run_eval");
        assert_eq!(metrics.unsafe_calls[0].target, "Code.eval_string");

        assert_eq!(metrics.unsafe_calls[1].module, "Sample.Unsafe");
        assert_eq!(metrics.unsafe_calls[1].function, "run_cmd");
        assert_eq!(metrics.unsafe_calls[1].target, "System.cmd");

        assert_eq!(
            metrics.to_json()["unsafe_calls"],
            json!([
                {
                    "module": "Sample.Unsafe",
                    "function": "run_eval",
                    "target": "Code.eval_string",
                },
                {
                    "module": "Sample.Unsafe",
                    "function": "run_cmd",
                    "target": "System.cmd",
                },
            ])
        );
    }
}

mod parser_emitter {
    use graphlaw::elixir_ast::{
        BinaryOp, DefKind, DirectiveKind, ExExpr, ExLiteral, MAX_EX_AST_DEPTH, MAX_EX_SOURCE_BYTES,
        RefusalCode, UnaryOp, emit_expr, emit_module, emit_program, parse_expr, parse_module,
        parse_source,
    };

    const FULL_MODULE_SRC: &str = r#"
defmodule MyApp.Orders.Processor do
  @moduledoc "Processes incoming orders."

  alias MyApp.Repo
  import Enum, only: [map: 2]
  require Logger
  use GenServer

  defstruct [:id, status: :pending, total: 0]

  @doc "Compute discounted total."
  @spec discount(integer(), integer()) :: integer()
  def discount(amount, pct) when is_integer(amount) and pct > 0 do
    amount - div(amount * pct, 100)
  end

  defp normalize(tag) when is_atom(tag) do
    Atom.to_string(tag)
  end
end
"#;

    fn assert_expr_roundtrip(src: &str) -> ExExpr {
        let parsed_1 =
            parse_expr(src).unwrap_or_else(|e| panic!("parse_expr failed for `{src}`: {e}"));
        let emitted_1 = emit_expr(&parsed_1);
        let parsed_2 = parse_expr(&emitted_1)
            .unwrap_or_else(|e| panic!("re-parse failed for `{emitted_1}` (from `{src}`): {e}"));
        let emitted_2 = emit_expr(&parsed_2);

        assert_eq!(parsed_1, parsed_2, "AST mismatch on roundtrip of `{src}`");
        assert_eq!(
            emitted_1, emitted_2,
            "emitted source not at fixed point for `{src}`"
        );
        parsed_1
    }

    #[test]
    fn parse_and_emit_full_module_fixed_point() {
        let prog_1 = parse_source(FULL_MODULE_SRC).expect("parse_source succeeds");
        assert_eq!(prog_1.modules.len(), 1);

        let m = &prog_1.modules[0];
        assert_eq!(m.name.as_str(), "MyApp.Orders.Processor");
        assert_eq!(m.moduledoc.as_deref(), Some("Processes incoming orders."));

        let kinds: Vec<DirectiveKind> = m.directives.iter().map(|d| d.kind).collect();
        assert_eq!(
            kinds,
            vec![
                DirectiveKind::Alias,
                DirectiveKind::Import,
                DirectiveKind::Require,
                DirectiveKind::Use,
            ]
        );

        let fields = m.struct_def.as_ref().expect("defstruct present");
        assert_eq!(fields.len(), 3);
        assert_eq!(fields[0].name.as_str(), "id");
        assert!(fields[0].default.is_none());
        assert_eq!(fields[1].name.as_str(), "status");
        assert_eq!(
            fields[1].default,
            Some(ExExpr::Lit(ExLiteral::Atom("pending".to_string())))
        );
        assert_eq!(fields[2].name.as_str(), "total");
        assert_eq!(fields[2].default, Some(ExExpr::Lit(ExLiteral::Integer(0))));

        assert_eq!(m.functions.len(), 2);
        assert_eq!(m.functions[0].kind, DefKind::Def);
        assert_eq!(m.functions[0].name.as_str(), "discount");
        assert_eq!(m.functions[0].arity(), 2);
        assert!(m.functions[0].guard.is_some());
        assert_eq!(
            m.functions[0].doc.as_deref(),
            Some("Compute discounted total.")
        );
        assert!(m.functions[0].spec.is_some());

        assert_eq!(m.functions[1].kind, DefKind::Defp);
        assert_eq!(m.functions[1].name.as_str(), "normalize");
        assert_eq!(m.functions[1].arity(), 1);
        assert!(m.functions[1].guard.is_some());

        let emitted_1 = emit_program(&prog_1);
        let prog_2 = parse_source(&emitted_1).expect("re-parse emitted program succeeds");
        let emitted_2 = emit_program(&prog_2);

        assert_eq!(prog_1, prog_2, "program AST roundtrip mismatch");
        assert_eq!(emitted_1, emitted_2, "program emit fixed-point mismatch");
    }

    #[test]
    fn parse_and_emit_single_module_fixed_point() {
        let mod_1 = parse_module(FULL_MODULE_SRC).expect("parse_module succeeds");
        let emitted_1 = emit_module(&mod_1);
        let mod_2 = parse_module(&emitted_1).expect("re-parse emitted module succeeds");
        let emitted_2 = emit_module(&mod_2);

        assert_eq!(mod_1, mod_2, "module AST roundtrip mismatch");
        assert_eq!(emitted_1, emitted_2, "module emit fixed-point mismatch");
    }

    #[test]
    fn control_flow_expressions_roundtrip() {
        let case_expr = "case x do\n  {:ok, v} when v > 0 -> v\n  _ -> 0\nend";
        assert!(matches!(
            assert_expr_roundtrip(case_expr),
            ExExpr::Case { .. }
        ));

        let cond_expr = "cond do\n  x > 0 -> :pos\n  true -> :nonpos\nend";
        assert!(matches!(
            assert_expr_roundtrip(cond_expr),
            ExExpr::Cond { .. }
        ));

        let with_expr =
            "with {:ok, a} <- fetch(x), {:ok, b} <- parse(a) do\n  b\nelse\n  err -> err\nend";
        assert!(matches!(
            assert_expr_roundtrip(with_expr),
            ExExpr::With { .. }
        ));

        let if_expr = "if flag do\n  1\nelse\n  2\nend";
        assert!(matches!(assert_expr_roundtrip(if_expr), ExExpr::If { .. }));

        let fn_expr = "fn x when x > 0 -> x + 1; _ -> 0 end";
        assert!(matches!(assert_expr_roundtrip(fn_expr), ExExpr::Fn { .. }));
    }

    #[test]
    fn pipe_binary_and_unary_operators_roundtrip() {
        let piped = assert_expr_roundtrip("x |> foo(1) |> Bar.baz(2)");
        assert!(matches!(piped, ExExpr::Pipe { .. }));

        let bin_cases = [
            ("a + b", BinaryOp::Add),
            ("a - b", BinaryOp::Sub),
            ("a * b", BinaryOp::Mul),
            ("a / b", BinaryOp::Div),
            ("a == b", BinaryOp::Eq),
            ("a != b", BinaryOp::Neq),
            ("a === b", BinaryOp::StrictEq),
            ("a !== b", BinaryOp::StrictNeq),
            ("a < b", BinaryOp::Lt),
            ("a <= b", BinaryOp::Le),
            ("a > b", BinaryOp::Gt),
            ("a >= b", BinaryOp::Ge),
            ("a and b", BinaryOp::And),
            ("a or b", BinaryOp::Or),
            ("a && b", BinaryOp::AndAlso),
            ("a || b", BinaryOp::OrElse),
            ("a <> b", BinaryOp::Concat),
            ("a ++ b", BinaryOp::ListConcat),
            ("a -- b", BinaryOp::ListSub),
            ("a in b", BinaryOp::In),
            ("a not in b", BinaryOp::NotIn),
        ];
        for (src, expected_op) in bin_cases {
            match assert_expr_roundtrip(src) {
                ExExpr::Binary { op, .. } => assert_eq!(op, expected_op, "for `{src}`"),
                other => panic!("expected Binary for `{src}`, got {other:?}"),
            }
        }

        let unary_cases = [
            ("not flag", UnaryOp::Not),
            ("!flag", UnaryOp::Bang),
            ("-x", UnaryOp::Neg),
            ("bnot bits", UnaryOp::Bnot),
        ];
        for (src, expected_op) in unary_cases {
            match assert_expr_roundtrip(src) {
                ExExpr::Unary { op, .. } => assert_eq!(op, expected_op, "for `{src}`"),
                other => panic!("expected Unary for `{src}`, got {other:?}"),
            }
        }
    }

    #[test]
    fn collections_structs_and_literals_roundtrip() {
        assert!(matches!(
            assert_expr_roundtrip("{1, :ok, \"hi\"}"),
            ExExpr::Tuple(_)
        ));
        assert!(matches!(
            assert_expr_roundtrip("[1, 2, 3]"),
            ExExpr::List(_, None)
        ));
        assert!(matches!(
            assert_expr_roundtrip("[head | tail]"),
            ExExpr::List(_, Some(_))
        ));
        assert!(matches!(
            assert_expr_roundtrip("%{a: 1, b: 2}"),
            ExExpr::Map(_)
        ));
        assert!(matches!(
            assert_expr_roundtrip("[foo: 1, bar: :two]"),
            ExExpr::Keyword(_)
        ));
        assert!(matches!(
            assert_expr_roundtrip("%MyApp.User{name: \"Ada\", active: true}"),
            ExExpr::Struct { .. }
        ));

        assert_eq!(
            assert_expr_roundtrip("42"),
            ExExpr::Lit(ExLiteral::Integer(42))
        );
        assert_eq!(
            assert_expr_roundtrip("3.14"),
            ExExpr::Lit(ExLiteral::Float("3.14".to_string()))
        );
        assert_eq!(
            assert_expr_roundtrip(":ready"),
            ExExpr::Lit(ExLiteral::Atom("ready".to_string()))
        );
        assert_eq!(
            assert_expr_roundtrip("true"),
            ExExpr::Lit(ExLiteral::Bool(true))
        );
        assert_eq!(
            assert_expr_roundtrip("false"),
            ExExpr::Lit(ExLiteral::Bool(false))
        );
        assert_eq!(assert_expr_roundtrip("nil"), ExExpr::Lit(ExLiteral::Nil));
        assert_eq!(
            assert_expr_roundtrip("\"line1\\n\\t\\\"quoted\\\"\\\\end\""),
            ExExpr::Lit(ExLiteral::String("line1\n\t\"quoted\"\\end".to_string()))
        );
    }

    #[test]
    fn refuses_unbalanced_delimiters() {
        for src in ["(1 + 2", "1 + 2)", "case x do :ok -> 1", "end"] {
            let err = parse_expr(src).expect_err(&format!("expected refusal for `{src}`"));
            assert!(
                matches!(
                    err.code,
                    RefusalCode::UnbalancedDelim | RefusalCode::ParseError
                ),
                "unexpected refusal for `{src}`: {err}"
            );
        }

        let unclosed_mod = "defmodule Foo do\n  def bar do\n    1\n";
        let err = parse_source(unclosed_mod).expect_err("unclosed defmodule must refuse");
        assert!(
            matches!(
                err.code,
                RefusalCode::UnbalancedDelim | RefusalCode::ParseError
            ),
            "unexpected refusal for unclosed defmodule: {err}"
        );
    }

    #[test]
    fn refuses_embedded_nul_byte() {
        let err = parse_source("defmodule Foo do\n  def bar, do: \"a\0b\"\nend")
            .expect_err("embedded NUL in source must refuse");
        assert!(
            matches!(err.code, RefusalCode::ParseError | RefusalCode::BadLiteral),
            "unexpected refusal for embedded NUL: {err}"
        );

        let err_expr = parse_expr("1 + \0 2").expect_err("embedded NUL in expr must refuse");
        assert_eq!(err_expr.code, RefusalCode::ParseError, "actual: {err_expr}");
    }

    #[test]
    fn refuses_empty_module_name() {
        for src in ["defmodule do\nend", "defmodule  do\n  def f, do: 1\nend"] {
            let err =
                parse_source(src).expect_err(&format!("empty module name must refuse: `{src}`"));
            assert!(
                matches!(
                    err.code,
                    RefusalCode::InvalidModuleName | RefusalCode::ParseError
                ),
                "unexpected refusal for `{src}`: {err}"
            );
        }
    }

    #[test]
    fn refuses_nesting_depth_over_limit() {
        let depth = MAX_EX_AST_DEPTH + 4;
        let mut nested = String::with_capacity(depth * 2 + 1);
        for _ in 0..depth {
            nested.push('{');
        }
        nested.push('1');
        for _ in 0..depth {
            nested.push('}');
        }

        let err = parse_expr(&nested).expect_err("nesting > MAX_EX_AST_DEPTH must refuse");
        assert_eq!(err.code, RefusalCode::NestingDepth, "actual: {err}");
    }

    #[test]
    fn refuses_malformed_literal_and_syntax() {
        for src in ["\"unterminated string", "1 + * 2", "defmodule Foo bar"] {
            let err = if src.starts_with("defmodule") {
                parse_source(src).expect_err(&format!("expected refusal for `{src}`"))
            } else {
                parse_expr(src).expect_err(&format!("expected refusal for `{src}`"))
            };
            assert!(
                matches!(
                    err.code,
                    RefusalCode::BadLiteral
                        | RefusalCode::ParseError
                        | RefusalCode::UnbalancedDelim
                ),
                "unexpected refusal for `{src}`: {err}"
            );
        }
    }

    #[test]
    fn refuses_oversize_source() {
        let prefix = "defmodule Big do\n  # ";
        let suffix = "\nend\n";
        let pad_len = MAX_EX_SOURCE_BYTES + 16;
        let mut src = String::with_capacity(prefix.len() + pad_len + suffix.len());
        src.push_str(prefix);
        src.extend(std::iter::repeat_n('x', pad_len));
        src.push_str(suffix);

        let err = parse_source(&src).expect_err("oversize source must refuse");
        assert!(
            matches!(err.code, RefusalCode::NodeLimit | RefusalCode::ParseError),
            "unexpected refusal for oversize source: {err}"
        );
    }
}

mod quoted {
    use graphlaw::elixir_ast::{
        MAX_EX_AST_DEPTH, RefusalCode, expr_to_quoted_json, parse_expr, parse_source,
        program_to_quoted_json, quoted_json_to_expr, quoted_json_to_program,
    };
    use serde_json::{Value, json};

    fn assert_is_tuple3(v: &Value, ctx: &str) {
        let obj = v
            .as_object()
            .unwrap_or_else(|| panic!("{ctx}: expected JSON object, got {v}"));
        assert!(
            obj.get("form").is_some_and(Value::is_string),
            "{ctx}: expected string \"form\" field, got {v}"
        );
        assert!(
            obj.get("meta").is_some_and(Value::is_array),
            "{ctx}: expected array \"meta\" field, got {v}"
        );
        assert!(
            obj.get("args").is_some_and(Value::is_array),
            "{ctx}: expected array \"args\" field, got {v}"
        );
    }

    #[test]
    fn roundtrip_expressions_through_3_tuple_quoted_json() {
        let cases = [
            ("int", "42"),
            ("float", "3.14"),
            ("string", r#""hello""#),
            ("atom", ":ok"),
            ("bool_true", "true"),
            ("bool_false", "false"),
            ("nil", "nil"),
            ("charlist", "'abc'"),
            ("sigil", "~r/abc/i"),
            ("var", "foo"),
            ("call", "add(1, 2)"),
            ("remote_call", "Enum.map(xs, f)"),
            ("pipe", "xs |> Enum.map(f) |> Enum.sum()"),
            (
                "case",
                "case x do\n  {:ok, v} when v > 0 -> v\n  _ -> 0\nend",
            ),
            ("cond", "cond do\n  x > 0 -> :pos\n  true -> :non_pos\nend"),
            ("if", "if ok, do: 1, else: 2"),
            ("fn", "fn x, y -> x + y end"),
            ("tuple", r#"{1, :two, "three"}"#),
            ("list", "[1, 2, 3]"),
            ("list_cons", "[head | tail]"),
            ("map", r#"%{"a" => 1, :b => 2}"#),
            ("struct", r#"%User{name: "Ada", active: true}"#),
        ];

        for (label, src) in cases {
            let expr = parse_expr(src)
                .unwrap_or_else(|e| panic!("{label}: parse_expr({src:?}) failed: {e}"));
            let q1 = expr_to_quoted_json(&expr);
            assert_is_tuple3(&q1, label);

            let decoded = quoted_json_to_expr(&q1)
                .unwrap_or_else(|e| panic!("{label}: quoted_json_to_expr failed: {e}"));
            assert_eq!(decoded, expr, "{label}: AST round-trip mismatch");

            let q2 = expr_to_quoted_json(&decoded);
            assert_eq!(q1, q2, "{label}: quoted JSON changed after round-trip");
            assert_eq!(
                serde_json::to_string(&q1).expect("serialize q1"),
                serde_json::to_string(&q2).expect("serialize q2"),
                "{label}: serialized JSON is not deterministic"
            );
        }
    }

    #[test]
    fn roundtrip_full_module_program_through_quoted_json() {
        let src = r#"
defmodule MyApp.Scoring do
  @moduledoc "Scoring helpers."
  alias MyApp.Accounts.User

  defstruct name: "anon", score: 0

  @default_bonus 10

  @doc "Compute adjusted score."
  def evaluate(user, raw) when raw > 0 do
    base = %User{name: user, score: raw}
    raw
    |> clamp(100)
    |> apply_bonus(base)
  end

  defp apply_bonus(value, base) do
    case {:ok, value} do
      {:ok, v} when v > 50 -> v + @default_bonus
      _ ->
        if base do
          cond do
            value < 0 -> 0
            true -> value
          end
        else
          fn x -> x + 1 end
        end
    end
  end

  defp clamp(v, limit) do
    meta = %{"limit" => limit, :tags => [1, 2]}
    {v, meta}
  end
end
"#;

        let program = parse_source(src).expect("parse_source full module");
        let q1 = program_to_quoted_json(&program);
        assert_is_tuple3(&q1, "program");
        assert_eq!(q1["form"], "__program__");
        assert_eq!(q1["args"].as_array().expect("program args").len(), 1);
        assert_is_tuple3(&q1["args"][0], "module");
        assert_eq!(q1["args"][0]["form"], "defmodule");

        let decoded = quoted_json_to_program(&q1).expect("quoted_json_to_program");
        assert_eq!(decoded, program, "program AST round-trip mismatch");

        let q2 = program_to_quoted_json(&decoded);
        assert_eq!(q1, q2, "program quoted JSON changed after round-trip");
        assert_eq!(
            serde_json::to_string(&q1).expect("serialize program q1"),
            serde_json::to_string(&q2).expect("serialize program q2"),
            "program serialized JSON is not deterministic"
        );
    }

    #[test]
    fn refuses_missing_form_or_args() {
        let missing_form = json!({"meta": [], "args": []});
        let err = quoted_json_to_expr(&missing_form).expect_err("missing form must fail");
        assert_eq!(err.code, RefusalCode::MalformedAst);

        let missing_args = json!({"form": "var", "meta": []});
        let err = quoted_json_to_expr(&missing_args).expect_err("missing args must fail");
        assert_eq!(err.code, RefusalCode::MalformedAst);

        let prog_missing_form = json!({"meta": [], "args": []});
        let err =
            quoted_json_to_program(&prog_missing_form).expect_err("program missing form must fail");
        assert_eq!(err.code, RefusalCode::MalformedAst);

        let prog_missing_args = json!({"form": "__program__", "meta": []});
        let err =
            quoted_json_to_program(&prog_missing_args).expect_err("program missing args must fail");
        assert_eq!(err.code, RefusalCode::MalformedAst);
    }

    #[test]
    fn refuses_non_string_form() {
        for bad in [
            json!({"form": 123, "meta": [], "args": []}),
            json!({"form": null, "meta": [], "args": []}),
            json!({"form": ["var"], "meta": [], "args": []}),
        ] {
            let err = quoted_json_to_expr(&bad).expect_err("non-string form must fail");
            assert_eq!(err.code, RefusalCode::MalformedAst, "input={bad}");
        }
    }

    #[test]
    fn refuses_unknown_form_with_unsupported_node() {
        let unknown_expr = json!({"form": "bogus_form", "meta": [], "args": []});
        let err = quoted_json_to_expr(&unknown_expr).expect_err("unknown expr form must fail");
        assert_eq!(err.code, RefusalCode::UnsupportedNode);

        let unknown_prog = json!({"form": "not_a_program", "meta": [], "args": []});
        let err =
            quoted_json_to_program(&unknown_prog).expect_err("unknown program form must fail");
        assert_eq!(err.code, RefusalCode::UnsupportedNode);
    }

    #[test]
    fn refuses_excessive_nesting_depth() {
        let mut node = json!({
            "form": "lit",
            "meta": [],
            "args": [{
                "form": "lit_integer",
                "meta": [],
                "args": [1]
            }]
        });
        for _ in 0..=MAX_EX_AST_DEPTH {
            node = json!({
                "form": "unary",
                "meta": ["-"],
                "args": [node]
            });
        }
        let err = quoted_json_to_expr(&node).expect_err("excessive nesting depth must fail");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn refuses_wrong_typed_literal_arg_with_bad_literal() {
        let cases = [
            ("lit_integer", json!("not_an_int")),
            ("lit_bool", json!(1)),
            ("lit_string", json!(42)),
        ];
        for (lit_form, bad_arg) in cases {
            let node = json!({
                "form": "lit",
                "meta": [],
                "args": [{
                    "form": lit_form,
                    "meta": [],
                    "args": [bad_arg]
                }]
            });
            let err = quoted_json_to_expr(&node)
                .expect_err(&format!("{lit_form} with wrong-typed arg must fail"));
            assert_eq!(
                err.code,
                RefusalCode::BadLiteral,
                "literal form {lit_form} with wrong-typed arg should return BadLiteral"
            );
        }
    }
}

mod rdf_codec {
    use super::TTL_PREFIXES;
    use graphlaw::elixir_ast::{
        MAX_EX_AST_DEPTH, RefusalCode, from_turtle, parse_source, to_turtle,
    };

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
}

mod seal {
    use super::{assert_seal_shape, single_fn_program};
    use graphlaw::elixir_ast::{
        BinaryOp, ExExpr, ExLiteral, ExPattern, ExProgram, Ident, ModuleName, RefusalCode,
        compile_program, compile_source, compile_turtle, compute_seal, to_turtle,
    };

    const SAFE_SOURCE: &str = "\
defmodule Math.Adder do
  def add(a, b) do
    a + b
  end
end
";

    const UNSAFE_SOURCE: &str = "\
defmodule Danger.Runner do
  def run() do
    Code.eval_string(\"1 + 1\")
  end
end
";

    fn safe_program() -> ExProgram {
        single_fn_program(
            "Math.Adder",
            Vec::new(),
            "add",
            vec![
                ExPattern::Var("a".to_string()),
                ExPattern::Var("b".to_string()),
            ],
            ExExpr::Binary {
                op: BinaryOp::Add,
                left: Box::new(ExExpr::Var("a".to_string())),
                right: Box::new(ExExpr::Var("b".to_string())),
            },
        )
    }

    fn unsafe_program() -> ExProgram {
        single_fn_program(
            "Danger.Runner",
            Vec::new(),
            "run",
            Vec::new(),
            ExExpr::RemoteCall {
                module: ModuleName("Code".to_string()),
                name: Ident("eval_string".to_string()),
                args: vec![ExExpr::Lit(ExLiteral::String("1 + 1".to_string()))],
            },
        )
    }

    /// Flip the least-significant bit of the first ASCII byte in `s`, preserving UTF-8.
    fn flip_one_bit(s: &str) -> String {
        let mut bytes = s.as_bytes().to_vec();
        let idx = bytes
            .iter()
            .position(|b| b.is_ascii())
            .expect("sealed string must contain at least one ASCII byte");
        bytes[idx] ^= 0x01;
        String::from_utf8(bytes).expect("flipping bit 0 of an ASCII byte preserves UTF-8")
    }

    #[test]
    fn compile_source_seals_deterministically_and_roundtrips_turtle() {
        let first = compile_source(SAFE_SOURCE).expect("safe source must compile");
        let second = compile_source(SAFE_SOURCE).expect("repeated compile must succeed");

        assert!(first.verify_seal(), "freshly compiled artifact must verify");
        assert_seal_shape(&first.ni_digest, &first.seal_hex);
        assert_eq!(
            first.admission_seal,
            compute_seal(&first.turtle, &first.source),
            "admission_seal must match compute_seal(turtle, source)"
        );

        assert_eq!(first.source, second.source);
        assert_eq!(first.turtle, second.turtle);
        assert_eq!(first.admission_seal, second.admission_seal);
        assert_eq!(first.seal_hex, second.seal_hex);
        assert_eq!(first.ni_digest, second.ni_digest);

        let from_ttl = compile_turtle(&first.turtle).expect("canonical turtle must recompile");
        assert!(from_ttl.verify_seal(), "recompiled artifact must verify");
        assert_eq!(from_ttl.admission_seal, first.admission_seal);
        assert_eq!(from_ttl.seal_hex, first.seal_hex);
        assert_eq!(from_ttl.ni_digest, first.ni_digest);
    }

    #[test]
    fn compile_program_matches_compile_source_seal() {
        let from_src = compile_source(SAFE_SOURCE).expect("safe source must compile");
        let from_prog = compile_program(safe_program()).expect("safe program must compile");

        assert!(from_prog.verify_seal());
        assert_eq!(from_prog.admission_seal, from_src.admission_seal);
        assert_eq!(from_prog.seal_hex, from_src.seal_hex);
        assert_eq!(from_prog.ni_digest, from_src.ni_digest);
    }

    #[test]
    fn one_bit_flip_in_any_sealed_field_fails_verify_seal() {
        let base = compile_source(SAFE_SOURCE).expect("safe source must compile");
        assert!(base.verify_seal(), "baseline must verify before mutation");

        let mut bad_source = base.clone();
        bad_source.source = flip_one_bit(&bad_source.source);
        assert!(!bad_source.verify_seal(), "1-bit flip in source must fail");

        let mut bad_turtle = base.clone();
        bad_turtle.turtle = flip_one_bit(&bad_turtle.turtle);
        assert!(!bad_turtle.verify_seal(), "1-bit flip in turtle must fail");

        let mut bad_seal = base.clone();
        bad_seal.admission_seal[0] ^= 0x01;
        assert!(
            !bad_seal.verify_seal(),
            "1-bit flip in admission_seal must fail"
        );

        let mut bad_hex = base.clone();
        bad_hex.seal_hex = flip_one_bit(&bad_hex.seal_hex);
        assert!(!bad_hex.verify_seal(), "1-bit flip in seal_hex must fail");

        let mut bad_ni = base.clone();
        bad_ni.ni_digest = flip_one_bit(&bad_ni.ni_digest);
        assert!(!bad_ni.verify_seal(), "1-bit flip in ni_digest must fail");
    }

    #[test]
    fn unsafe_call_refuses_at_compile_source_and_compile_turtle() {
        let src_err = compile_source(UNSAFE_SOURCE).expect_err("unsafe source must refuse");
        assert_eq!(
            src_err.code,
            RefusalCode::UnsafeCall,
            "expected UnsafeCall from compile_source, got {src_err}"
        );

        let unsafe_ttl = to_turtle(&unsafe_program());
        let ttl_err = compile_turtle(&unsafe_ttl).expect_err("unsafe turtle must refuse");
        assert_eq!(
            ttl_err.code,
            RefusalCode::UnsafeCall,
            "expected UnsafeCall from compile_turtle, got {ttl_err}"
        );
    }
}

mod security_matrix {
    use super::single_fn_program;
    use graphlaw::elixir_ast::ast::{
        ExExpr, ExLiteral, ExPattern, ExProgram, Ident, ModuleName, UnaryOp,
    };
    use graphlaw::elixir_ast::{
        MAX_EX_AST_DEPTH, MAX_EX_PARAMS, RefusalCode, is_unsafe_remote_call, parse_source,
        validate_ident, validate_literal, validate_module_name, validate_program,
    };

    fn wrap_module_body(body: ExExpr) -> ExProgram {
        single_fn_program(
            "Safe.Matrix",
            Vec::new(),
            "run",
            vec![ExPattern::Var("x".to_string())],
            body,
        )
    }

    fn wrap_source(expr: &str) -> String {
        format!("defmodule Safe.Matrix do\n  def run(x) do\n    {expr}\n  end\nend\n")
    }

    #[test]
    fn unsafe_remote_calls_are_refused_with_unsafe_call() {
        let cases = [
            ("Code", "eval_string", r#"Code.eval_string("1 + 1")"#),
            ("Code", "eval_quoted", r#"Code.eval_quoted(x)"#),
            ("Code", "compile_string", r#"Code.compile_string("x")"#),
            (":os", "cmd", r#":os.cmd(~c"id")"#),
            ("System", "cmd", r#"System.cmd("id", [])"#),
            ("System", "shell", r#"System.shell("id")"#),
            (":erlang", "binary_to_term", r#":erlang.binary_to_term(x)"#),
            ("String", "to_atom", r#"String.to_atom(x)"#),
            ("Kernel", "apply", r#"Kernel.apply(Enum, :count, [x])"#),
        ];

        for (module, fun, expr) in cases {
            assert!(
                is_unsafe_remote_call(module, fun),
                "expected {module}.{fun} to be flagged unsafe"
            );

            let ast_program = wrap_module_body(ExExpr::RemoteCall {
                module: ModuleName(module.to_string()),
                name: Ident(fun.to_string()),
                args: vec![ExExpr::Var("x".to_string())],
            });
            let err = validate_program(&ast_program)
                .expect_err(&format!("validate_program must refuse {module}.{fun}"));
            assert_eq!(
                err.code,
                RefusalCode::UnsafeCall,
                "{module}.{fun} returned {err}"
            );

            let src = wrap_source(expr);
            let parsed = parse_source(&src).expect(&format!("parse_source must parse {expr}"));
            let err =
                validate_program(&parsed).expect_err(&format!("parsed program must refuse {expr}"));
            assert_eq!(err.code, RefusalCode::UnsafeCall, "{expr} returned {err}");
        }
    }

    #[test]
    fn local_apply_arity_three_is_refused_with_unsafe_call() {
        let ast_program = wrap_module_body(ExExpr::Call {
            name: Ident("apply".to_string()),
            args: vec![
                ExExpr::Alias(ModuleName("Enum".to_string())),
                ExExpr::Lit(ExLiteral::Atom("count".to_string())),
                ExExpr::List(vec![ExExpr::Var("x".to_string())], None),
            ],
        });
        let err = validate_program(&ast_program).expect_err("apply/3 must be refused");
        assert_eq!(err.code, RefusalCode::UnsafeCall, "apply/3 returned {err}");

        let src = wrap_source("apply(Enum, :count, [x])");
        let parsed = parse_source(&src).expect("parse_source must parse apply/3");
        let err = validate_program(&parsed).expect_err("parsed apply/3 must be refused");
        assert_eq!(
            err.code,
            RefusalCode::UnsafeCall,
            "parsed apply/3 returned {err}"
        );
    }

    #[test]
    fn safe_remote_call_twins_admit() {
        let cases = [
            ("Enum", "map", "Enum.map(x, fn v -> v end)"),
            ("String", "upcase", "String.upcase(x)"),
            ("Map", "get", "Map.get(x, :k)"),
            (":math", "sqrt", ":math.sqrt(x)"),
        ];

        for (module, fun, expr) in cases {
            assert!(
                !is_unsafe_remote_call(module, fun),
                "safe twin {module}.{fun} must not be flagged unsafe"
            );

            let ast_program = wrap_module_body(ExExpr::RemoteCall {
                module: ModuleName(module.to_string()),
                name: Ident(fun.to_string()),
                args: vec![ExExpr::Var("x".to_string())],
            });
            assert!(
                validate_program(&ast_program).is_ok(),
                "validate_program must admit safe twin {module}.{fun}"
            );

            let src = wrap_source(expr);
            let parsed = parse_source(&src).expect(&format!("parse_source must parse {expr}"));
            assert!(
                validate_program(&parsed).is_ok(),
                "parsed safe twin {expr} must admit"
            );
        }
    }

    #[test]
    fn module_name_and_ident_injection_refused() {
        let bad_modules = ["Foo; Bar", "foo\0bar", "lowercase_mod", "123bad"];
        for name in bad_modules {
            let err = validate_module_name(&ModuleName(name.to_string()))
                .expect_err(&format!("module name {name:?} must be refused"));
            assert_eq!(
                err.code,
                RefusalCode::InvalidModuleName,
                "module {name:?} returned {err}"
            );
        }
        assert_eq!(
            validate_module_name(&ModuleName("Valid.Module".to_string())),
            Ok(())
        );

        let bad_idents = ["Foo; Bar", "foo\0bar", "123bad"];
        for name in bad_idents {
            let err = validate_ident(&Ident(name.to_string()))
                .expect_err(&format!("ident {name:?} must be refused"));
            assert_eq!(
                err.code,
                RefusalCode::InvalidIdent,
                "ident {name:?} returned {err}"
            );
        }
        assert_eq!(validate_ident(&Ident("valid_ident".to_string())), Ok(()));
    }

    #[test]
    fn non_finite_floats_and_embedded_nul_literals_refused() {
        for raw in ["NaN", "inf", "-inf", "Infinity"] {
            let lit = ExLiteral::Float(raw.to_string());
            let err = validate_literal(&lit).expect_err(&format!("float {raw:?} must be refused"));
            assert_eq!(
                err.code,
                RefusalCode::BadLiteral,
                "float {raw:?} returned {err}"
            );
        }
        assert!(validate_literal(&ExLiteral::Float("3.14".to_string())).is_ok());

        let nul_literals = [
            ExLiteral::String("hello\0world".to_string()),
            ExLiteral::Atom("bad\0atom".to_string()),
            ExLiteral::Charlist("a\0b".to_string()),
        ];
        for lit in &nul_literals {
            let err =
                validate_literal(lit).expect_err(&format!("NUL literal {lit:?} must be refused"));
            assert_eq!(
                err.code,
                RefusalCode::BadLiteral,
                "NUL literal {lit:?} returned {err}"
            );
        }
    }

    #[test]
    fn ast_depth_overflow_refused() {
        let mut expr = ExExpr::Var("x".to_string());
        for _ in 0..=(MAX_EX_AST_DEPTH + 1) {
            expr = ExExpr::Unary {
                op: UnaryOp::Pos,
                expr: Box::new(expr),
            };
        }
        let program = wrap_module_body(expr);
        let err = validate_program(&program).expect_err("depth overflow must be refused");
        assert_eq!(err.code, RefusalCode::NestingDepth, "returned {err}");
    }

    #[test]
    fn param_count_overflow_refused_and_limit_admits() {
        let make_program = |count: usize| {
            single_fn_program(
                "Safe.Params",
                Vec::new(),
                "arity_test",
                (0..count)
                    .map(|i| ExPattern::Var(format!("p{i}")))
                    .collect(),
                ExExpr::Lit(ExLiteral::Nil),
            )
        };

        assert!(
            validate_program(&make_program(MAX_EX_PARAMS)).is_ok(),
            "exactly MAX_EX_PARAMS ({MAX_EX_PARAMS}) must admit"
        );

        let err = validate_program(&make_program(MAX_EX_PARAMS + 1))
            .expect_err("MAX_EX_PARAMS + 1 must be refused");
        assert_eq!(err.code, RefusalCode::BadArity, "returned {err}");
    }
}

mod shacl {
    use super::{TTL_PREFIXES, single_fn_program};
    use graphlaw::elixir_ast::{
        DirectiveKind, ExDirective, ExExpr, ExLiteral, ExPattern, ExProgram, ModuleName, to_turtle,
    };
    use graphlaw::purrdf::parse_dataset;
    use graphlaw::purrdf::shapes::engine::{parse_shapes, validate_dataset};

    const ONTOLOGY_TTL_PATH: &str = "ontologies/elixir-ast.ttl";
    const SHAPES_TTL_PATH: &str = "ontologies/shapes/elixir-ast.shapes.ttl";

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
        let doc = format!("{TTL_PREFIXES}{body_ttl}");
        let (conforms, _results) = validate_ttl(&doc);
        assert!(
            !conforms,
            "{label}: expected non-conformance, but report conformed:\n{doc}"
        );
    }

    fn sample_valid_program() -> ExProgram {
        single_fn_program(
            "MyApp.Math",
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("MyApp.Helper".to_string()),
                opts: None,
            }],
            "clamp_positive",
            vec![ExPattern::Var("x".to_string())],
            ExExpr::If {
                cond: Box::new(ExExpr::Lit(ExLiteral::Bool(true))),
                then_branch: Box::new(ExExpr::Var("x".to_string())),
                else_branch: Some(Box::new(ExExpr::Lit(ExLiteral::Integer(0)))),
            },
        )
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
}
