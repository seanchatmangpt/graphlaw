//! Integration court for the Elixir AST parser and emitter (`graphlaw::elixir_ast`).
//!
//! Covers:
//! - Positive parsing & emission across modules, directives, structs, docs/specs,
//!   guarded `def`/`defp`, control flow (`case`, `cond`, `with`, `if`, `fn`), pipes,
//!   unary/binary operators, composite data structures, literals & string escapes.
//! - Emit -> re-parse fixed-point equality for programs, modules, and expressions.
//! - Negative mutants: unbalanced delimiters, embedded NUL, empty module name,
//!   excessive nesting depth (`> MAX_EX_AST_DEPTH`), malformed literals/syntax,
//!   and oversize source (`> MAX_EX_SOURCE_BYTES`).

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
    let parsed_1 = parse_expr(src).unwrap_or_else(|e| panic!("parse_expr failed for `{src}`: {e}"));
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
        let err = parse_source(src).expect_err(&format!("empty module name must refuse: `{src}`"));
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
                RefusalCode::BadLiteral | RefusalCode::ParseError | RefusalCode::UnbalancedDelim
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
