//! Security matrix for `graphlaw::elixir_ast`.
//!
//! Covers fail-closed refusal of unsafe calls, safe-twin admissions,
//! identifier/module injection, non-finite floats, embedded NUL bytes,
//! AST depth overflow, and parameter-count overflow.

use graphlaw::elixir_ast::ast::{
    DefKind, ExExpr, ExFunction, ExLiteral, ExModule, ExPattern, ExProgram, Ident, ModuleName,
    UnaryOp,
};
use graphlaw::elixir_ast::{
    MAX_EX_AST_DEPTH, MAX_EX_PARAMS, RefusalCode, is_unsafe_remote_call, parse_source,
    validate_ident, validate_literal, validate_module_name, validate_program,
};

fn wrap_module_body(body: ExExpr) -> ExProgram {
    ExProgram {
        modules: vec![ExModule {
            name: ModuleName("Safe.Matrix".to_string()),
            moduledoc: None,
            directives: Vec::new(),
            struct_def: None,
            attributes: Vec::new(),
            functions: vec![ExFunction {
                kind: DefKind::Def,
                name: Ident("run".to_string()),
                params: vec![ExPattern::Var("x".to_string())],
                guard: None,
                body,
                doc: None,
                spec: None,
            }],
        }],
    }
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
        let err = validate_literal(lit).expect_err(&format!("NUL literal {lit:?} must be refused"));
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
    let make_program = |count: usize| ExProgram {
        modules: vec![ExModule {
            name: ModuleName("Safe.Params".to_string()),
            moduledoc: None,
            directives: Vec::new(),
            struct_def: None,
            attributes: Vec::new(),
            functions: vec![ExFunction {
                kind: DefKind::Def,
                name: Ident("arity_test".to_string()),
                params: (0..count)
                    .map(|i| ExPattern::Var(format!("p{i}")))
                    .collect(),
                guard: None,
                body: ExExpr::Lit(ExLiteral::Nil),
                doc: None,
                spec: None,
            }],
        }],
    };

    assert!(
        validate_program(&make_program(MAX_EX_PARAMS)).is_ok(),
        "exactly MAX_EX_PARAMS ({MAX_EX_PARAMS}) must admit"
    );

    let err = validate_program(&make_program(MAX_EX_PARAMS + 1))
        .expect_err("MAX_EX_PARAMS + 1 must be refused");
    assert_eq!(err.code, RefusalCode::BadArity, "returned {err}");
}
