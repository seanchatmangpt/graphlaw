//! Chicago-pure round-trip and negative-mutant court for the Elixir 3-tuple
//! quoted-AST JSON projection (`graphlaw::elixir_ast::quoted`).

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
        // literals
        ("int", "42"),
        ("float", "3.14"),
        ("string", r#""hello""#),
        ("atom", ":ok"),
        ("bool_true", "true"),
        ("bool_false", "false"),
        ("nil", "nil"),
        ("charlist", "'abc'"),
        ("sigil", "~r/abc/i"),
        // var
        ("var", "foo"),
        // calls & remote calls
        ("call", "add(1, 2)"),
        ("remote_call", "Enum.map(xs, f)"),
        // pipe
        ("pipe", "xs |> Enum.map(f) |> Enum.sum()"),
        // control flow
        (
            "case",
            "case x do\n  {:ok, v} when v > 0 -> v\n  _ -> 0\nend",
        ),
        ("cond", "cond do\n  x > 0 -> :pos\n  true -> :non_pos\nend"),
        ("if", "if ok, do: 1, else: 2"),
        ("fn", "fn x, y -> x + y end"),
        // composite data
        ("tuple", r#"{1, :two, "three"}"#),
        ("list", "[1, 2, 3]"),
        ("list_cons", "[head | tail]"),
        ("map", r#"%{"a" => 1, :b => 2}"#),
        ("struct", r#"%User{name: "Ada", active: true}"#),
    ];

    for (label, src) in cases {
        let expr =
            parse_expr(src).unwrap_or_else(|e| panic!("{label}: parse_expr({src:?}) failed: {e}"));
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
    let err = quoted_json_to_program(&unknown_prog).expect_err("unknown program form must fail");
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
