//! Court for `graphlaw::elixir_ast::metrics` (`AstMetrics`, `UnsafeCallSite`,
//! `analyze_program`, `analyze_module`).
//!
//! Responsibilities:
//! 1. Positive baselines: empty `ExProgram` yields all zeros; simple module
//!    yields exact structural counts, empty `unsafe_calls`, parity between
//!    `analyze_program` and `analyze_module`, and exact `to_json()` parity.
//! 2. Branching and cyclomatic complexity: incrementally adding `if`, `case`,
//!    `cond`, and `with` clauses strictly increases both `branch_count` and
//!    `cyclomatic_complexity` in exact correspondence with the AST clauses.
//! 3. Unsafe-call census: parsing (without validating) a module calling
//!    `Code.eval_string` and `System.cmd` reports both call sites in
//!    `unsafe_calls` with exact enclosing module, enclosing function, and
//!    target name.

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

    // Depth/node trace:
    // 1: module Sample.Math (depth 1)
    // 2: directive alias Sample.Helpers (depth 2)
    // 3: function add (depth 2)
    // 4: param a (depth 3)
    // 5: param b (depth 3)
    // 6: Binary Add (depth 3)
    // 7: Var a (depth 4)
    // 8: Var b (depth 4)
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
