//! Structural and safety validation for the Elixir AST subset.
//!
//! Enforces naming rules, literal sanity, nesting depth and node-count bounds,
//! arity/parameter/clause limits, and a fail-closed denylist of unsafe calls.

use super::ast::{
    ExExpr, ExFunction, ExLiteral, ExModule, ExPattern, ExProgram, Ident, MAX_EX_ARITY,
    MAX_EX_AST_DEPTH, MAX_EX_CLAUSES, MAX_EX_NODES, MAX_EX_PARAMS, ModuleName,
};
use super::refusals::{ExAstError, RefusalCode, refusal_arm};

/// Bumps the shared AST node counter and fails closed if [`MAX_EX_NODES`] is exceeded.
#[inline]
fn bump_nodes(nodes: &mut usize, node_label: &str) -> Result<(), ExAstError> {
    *nodes = nodes.saturating_add(1);
    if *nodes > MAX_EX_NODES {
        return Err(ExAstError::new(
            RefusalCode::NodeLimit,
            refusal_arm::NODE_LIMIT,
            node_label,
            format!("AST node count exceeds MAX_EX_NODES ({MAX_EX_NODES})"),
        ));
    }
    Ok(())
}

/// Checks AST nesting depth against [`MAX_EX_AST_DEPTH`].
#[inline]
fn check_depth(depth: usize, node_label: &str) -> Result<(), ExAstError> {
    if depth > MAX_EX_AST_DEPTH {
        return Err(ExAstError::new(
            RefusalCode::NestingDepth,
            refusal_arm::NESTING_DEPTH,
            node_label,
            format!("AST nesting depth {depth} exceeds MAX_EX_AST_DEPTH ({MAX_EX_AST_DEPTH})"),
        ));
    }
    Ok(())
}

/// Validates a raw Elixir identifier string (used for both [`Ident`] and variable names).
fn validate_ident_str(s: &str, kind: &str) -> Result<(), ExAstError> {
    if s.is_empty() {
        return Err(ExAstError::new(
            RefusalCode::InvalidIdent,
            refusal_arm::INVALID_IDENT,
            s,
            format!("{kind} must not be empty"),
        ));
    }

    let bytes = s.as_bytes();
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first == b'_') {
        return Err(ExAstError::new(
            RefusalCode::InvalidIdent,
            refusal_arm::INVALID_IDENT,
            s,
            format!("{kind} must start with [a-z_]"),
        ));
    }

    let last_idx = bytes.len() - 1;
    for (idx, &b) in bytes.iter().enumerate().skip(1) {
        if idx == last_idx && (b == b'?' || b == b'!') {
            continue;
        }
        if !(b.is_ascii_alphanumeric() || b == b'_') {
            return Err(ExAstError::new(
                RefusalCode::InvalidIdent,
                refusal_arm::INVALID_IDENT,
                s,
                format!("{kind} contains disallowed character"),
            ));
        }
    }

    Ok(())
}

/// Rejects NUL bytes inside an optional metadata string.
fn validate_no_nul(text: &str, node_label: &str, kind: &str) -> Result<(), ExAstError> {
    if text.contains('\0') {
        return Err(ExAstError::new(
            RefusalCode::BadLiteral,
            refusal_arm::BAD_LITERAL,
            node_label,
            format!("{kind} contains NUL byte"),
        ));
    }
    Ok(())
}

/// Validates an Elixir module alias name or Erlang atom module name.
///
/// Accepts:
/// - Dot-separated Elixir module segments, each starting with an ASCII uppercase letter
///   and containing only `[A-Za-z0-9_]`.
/// - Leading `:` Erlang atom modules (such as `:erlang`, `:os`, `:math`) whose body
///   is non-empty and contains only `[a-z0-9_]`.
///
/// Rejects empty strings, NUL bytes, whitespace, quotes, semicolons, and empty segments.
pub fn validate_module_name(name: &ModuleName) -> Result<(), ExAstError> {
    let raw = name.as_str();
    if raw.is_empty() {
        return Err(ExAstError::new(
            RefusalCode::InvalidModuleName,
            refusal_arm::INVALID_MODULE_NAME,
            raw,
            "module name must not be empty",
        ));
    }

    if raw
        .bytes()
        .any(|b| b == b'\0' || b.is_ascii_whitespace() || b == b'\'' || b == b'"' || b == b';')
    {
        return Err(ExAstError::new(
            RefusalCode::InvalidModuleName,
            refusal_arm::INVALID_MODULE_NAME,
            raw,
            "module name contains forbidden character",
        ));
    }

    if let Some(atom_body) = raw.strip_prefix(':') {
        if atom_body.is_empty() {
            return Err(ExAstError::new(
                RefusalCode::InvalidModuleName,
                refusal_arm::INVALID_MODULE_NAME,
                raw,
                "erlang atom module name must not be empty after ':'",
            ));
        }
        if !atom_body
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(ExAstError::new(
                RefusalCode::InvalidModuleName,
                refusal_arm::INVALID_MODULE_NAME,
                raw,
                "erlang atom module name may only contain [a-z0-9_]",
            ));
        }
        return Ok(());
    }

    for seg in raw.split('.') {
        if seg.is_empty() {
            return Err(ExAstError::new(
                RefusalCode::InvalidModuleName,
                refusal_arm::INVALID_MODULE_NAME,
                raw,
                "module name contains empty segment",
            ));
        }
        let bytes = seg.as_bytes();
        if !bytes[0].is_ascii_uppercase() {
            return Err(ExAstError::new(
                RefusalCode::InvalidModuleName,
                refusal_arm::INVALID_MODULE_NAME,
                raw,
                "module segment must start with an ASCII uppercase letter",
            ));
        }
        if !bytes[1..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
        {
            return Err(ExAstError::new(
                RefusalCode::InvalidModuleName,
                refusal_arm::INVALID_MODULE_NAME,
                raw,
                "module segment may only contain [A-Za-z0-9_]",
            ));
        }
    }

    Ok(())
}

/// Validates an Elixir identifier (function, field, or attribute name).
///
/// Identifiers must be non-empty, start with `[a-z_]`, contain only `[a-zA-Z0-9_]`
/// thereafter, and may end with at most one trailing `?` or `!`.
pub fn validate_ident(ident: &Ident) -> Result<(), ExAstError> {
    validate_ident_str(ident.as_str(), "identifier")
}

/// Validates an [`ExLiteral`] value.
///
/// Rejects NUL bytes in strings, charlists, sigils, and atoms; rejects non-finite or
/// unparseable floats; rejects empty atoms; and rejects sigils whose character is not
/// an ASCII letter.
pub fn validate_literal(lit: &ExLiteral) -> Result<(), ExAstError> {
    match lit {
        ExLiteral::Integer(_) | ExLiteral::Bool(_) | ExLiteral::Nil => Ok(()),
        ExLiteral::Float(s) => {
            if s.contains('\0') {
                return Err(ExAstError::new(
                    RefusalCode::BadLiteral,
                    refusal_arm::BAD_LITERAL,
                    s,
                    "float literal contains NUL byte",
                ));
            }
            let parsed: f64 = s.parse().map_err(|_| {
                ExAstError::new(
                    RefusalCode::BadLiteral,
                    refusal_arm::BAD_LITERAL,
                    s,
                    "float literal is not parseable",
                )
            })?;
            if !parsed.is_finite() {
                return Err(ExAstError::new(
                    RefusalCode::BadLiteral,
                    refusal_arm::BAD_LITERAL,
                    s,
                    "float literal must be finite",
                ));
            }
            Ok(())
        }
        ExLiteral::String(s) => validate_no_nul(s, "string", "string literal"),
        ExLiteral::Charlist(s) => validate_no_nul(s, "charlist", "charlist literal"),
        ExLiteral::Atom(s) => {
            if s.is_empty() {
                return Err(ExAstError::new(
                    RefusalCode::BadLiteral,
                    refusal_arm::BAD_LITERAL,
                    "atom",
                    "atom literal must not be empty",
                ));
            }
            validate_no_nul(s, "atom", "atom literal")
        }
        ExLiteral::Sigil {
            sigil,
            body,
            modifiers,
        } => {
            if !sigil.is_ascii_alphabetic() {
                return Err(ExAstError::new(
                    RefusalCode::BadLiteral,
                    refusal_arm::BAD_LITERAL,
                    sigil.to_string(),
                    "sigil delimiter must be an ASCII letter",
                ));
            }
            validate_no_nul(body, "sigil.body", "sigil body")?;
            validate_no_nul(modifiers, "sigil.modifiers", "sigil modifiers")
        }
    }
}

/// Returns `true` if `module.name` is a forbidden unsafe remote call.
///
/// Blocks dynamic code evaluation/compilation, OS shell execution, unsafe Erlang term
/// decoding/port creation, unbounded atom creation, and dynamic `Kernel.apply`.
pub fn is_unsafe_remote_call(module: &str, name: &str) -> bool {
    let normalized = module.strip_prefix("Elixir.").unwrap_or(module);
    match normalized {
        "Code" => matches!(
            name,
            "eval_string"
                | "eval_quoted"
                | "eval_file"
                | "compile_string"
                | "compile_quoted"
                | "compile_file"
        ),
        ":os" => name == "cmd",
        "System" => matches!(name, "cmd" | "shell"),
        ":erlang" => matches!(name, "binary_to_term" | "open_port"),
        "String" => name == "to_atom",
        "Kernel" => name == "apply",
        _ => false,
    }
}

/// Validates an [`ExPattern`] recursively, enforcing depth and node-count budgets.
pub fn validate_pattern(
    pat: &ExPattern,
    depth: usize,
    nodes: &mut usize,
) -> Result<(), ExAstError> {
    check_depth(depth, "pattern")?;
    bump_nodes(nodes, "pattern")?;

    match pat {
        ExPattern::Var(name) => validate_ident_str(name, "pattern variable"),
        ExPattern::Wildcard => Ok(()),
        ExPattern::Lit(lit) => validate_literal(lit),
        ExPattern::Tuple(items) => {
            for item in items {
                validate_pattern(item, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExPattern::List(items, tail) => {
            for item in items {
                validate_pattern(item, depth + 1, nodes)?;
            }
            if let Some(t) = tail {
                validate_pattern(t, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExPattern::Map(entries) => {
            for (key, value) in entries {
                validate_literal(key)?;
                validate_pattern(value, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExPattern::Pin(name) => validate_ident_str(name, "pinned variable"),
        ExPattern::Match(left, right) => {
            validate_pattern(left, depth + 1, nodes)?;
            validate_pattern(right, depth + 1, nodes)
        }
        ExPattern::Struct { module, fields } => {
            validate_module_name(module)?;
            for (field, value) in fields {
                validate_ident(field)?;
                validate_pattern(value, depth + 1, nodes)?;
            }
            Ok(())
        }
    }
}

/// Validates an [`ExExpr`] recursively, enforcing depth, node-count, arity, clause,
/// parameter, naming, literal, and unsafe-call invariants.
pub fn validate_expr(expr: &ExExpr, depth: usize, nodes: &mut usize) -> Result<(), ExAstError> {
    check_depth(depth, "expr")?;
    bump_nodes(nodes, "expr")?;

    match expr {
        ExExpr::Var(name) => validate_ident_str(name, "variable"),
        ExExpr::Lit(lit) => validate_literal(lit),
        ExExpr::Alias(module) => validate_module_name(module),
        ExExpr::Tuple(items) | ExExpr::Block(items) => {
            for item in items {
                validate_expr(item, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::List(items, tail) => {
            for item in items {
                validate_expr(item, depth + 1, nodes)?;
            }
            if let Some(t) = tail {
                validate_expr(t, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::Map(entries) => {
            for (k, v) in entries {
                validate_expr(k, depth + 1, nodes)?;
                validate_expr(v, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::Keyword(entries) => {
            for (k, v) in entries {
                validate_ident(k)?;
                validate_expr(v, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::Struct { module, fields } => {
            validate_module_name(module)?;
            for (field, value) in fields {
                validate_ident(field)?;
                validate_expr(value, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::Unary { expr: inner, .. } => validate_expr(inner, depth + 1, nodes),
        ExExpr::Binary { left, right, .. } => {
            validate_expr(left, depth + 1, nodes)?;
            validate_expr(right, depth + 1, nodes)
        }
        ExExpr::Call { name, args } => {
            validate_ident(name)?;
            if args.len() > MAX_EX_ARITY {
                return Err(ExAstError::new(
                    RefusalCode::BadArity,
                    refusal_arm::BAD_ARITY,
                    name.as_str(),
                    format!(
                        "call arity {} exceeds MAX_EX_ARITY ({MAX_EX_ARITY})",
                        args.len()
                    ),
                ));
            }
            if name.as_str() == "apply" && args.len() == 3 {
                return Err(ExAstError::new(
                    RefusalCode::UnsafeCall,
                    refusal_arm::UNSAFE_CALL,
                    "apply/3",
                    "local call to apply/3 is forbidden",
                ));
            }
            for arg in args {
                validate_expr(arg, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::RemoteCall { module, name, args } => {
            validate_module_name(module)?;
            validate_ident(name)?;
            if args.len() > MAX_EX_ARITY {
                return Err(ExAstError::new(
                    RefusalCode::BadArity,
                    refusal_arm::BAD_ARITY,
                    format!("{}.{}/{}", module.as_str(), name.as_str(), args.len()),
                    format!(
                        "call arity {} exceeds MAX_EX_ARITY ({MAX_EX_ARITY})",
                        args.len()
                    ),
                ));
            }
            if is_unsafe_remote_call(module.as_str(), name.as_str()) {
                return Err(ExAstError::new(
                    RefusalCode::UnsafeCall,
                    refusal_arm::UNSAFE_CALL,
                    format!("{}.{}/{}", module.as_str(), name.as_str(), args.len()),
                    "remote call is forbidden by safety policy",
                ));
            }
            for arg in args {
                validate_expr(arg, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::Pipe { left, right } => {
            validate_expr(left, depth + 1, nodes)?;
            validate_expr(right, depth + 1, nodes)
        }
        ExExpr::Case { subject, clauses } => {
            if clauses.len() > MAX_EX_CLAUSES {
                return Err(ExAstError::new(
                    RefusalCode::MalformedAst,
                    refusal_arm::MALFORMED_AST,
                    "case",
                    format!(
                        "clause count {} exceeds MAX_EX_CLAUSES ({MAX_EX_CLAUSES})",
                        clauses.len()
                    ),
                ));
            }
            validate_expr(subject, depth + 1, nodes)?;
            for clause in clauses {
                validate_pattern(&clause.pattern, depth + 1, nodes)?;
                if let Some(guard) = &clause.guard {
                    validate_expr(guard, depth + 1, nodes)?;
                }
                validate_expr(&clause.body, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::Cond { clauses } => {
            if clauses.len() > MAX_EX_CLAUSES {
                return Err(ExAstError::new(
                    RefusalCode::MalformedAst,
                    refusal_arm::MALFORMED_AST,
                    "cond",
                    format!(
                        "clause count {} exceeds MAX_EX_CLAUSES ({MAX_EX_CLAUSES})",
                        clauses.len()
                    ),
                ));
            }
            for clause in clauses {
                validate_expr(&clause.condition, depth + 1, nodes)?;
                validate_expr(&clause.body, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::With {
            clauses,
            body,
            else_clauses,
        } => {
            if clauses.len() > MAX_EX_CLAUSES || else_clauses.len() > MAX_EX_CLAUSES {
                return Err(ExAstError::new(
                    RefusalCode::MalformedAst,
                    refusal_arm::MALFORMED_AST,
                    "with",
                    format!("clause count exceeds MAX_EX_CLAUSES ({MAX_EX_CLAUSES})"),
                ));
            }
            for clause in clauses {
                validate_pattern(&clause.pattern, depth + 1, nodes)?;
                validate_expr(&clause.expr, depth + 1, nodes)?;
            }
            validate_expr(body, depth + 1, nodes)?;
            for clause in else_clauses {
                validate_pattern(&clause.pattern, depth + 1, nodes)?;
                if let Some(guard) = &clause.guard {
                    validate_expr(guard, depth + 1, nodes)?;
                }
                validate_expr(&clause.body, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::If {
            cond,
            then_branch,
            else_branch,
        } => {
            validate_expr(cond, depth + 1, nodes)?;
            validate_expr(then_branch, depth + 1, nodes)?;
            if let Some(eb) = else_branch {
                validate_expr(eb, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::Fn { clauses } => {
            if clauses.len() > MAX_EX_CLAUSES {
                return Err(ExAstError::new(
                    RefusalCode::MalformedAst,
                    refusal_arm::MALFORMED_AST,
                    "fn",
                    format!(
                        "clause count {} exceeds MAX_EX_CLAUSES ({MAX_EX_CLAUSES})",
                        clauses.len()
                    ),
                ));
            }
            for clause in clauses {
                if clause.params.len() > MAX_EX_PARAMS {
                    return Err(ExAstError::new(
                        RefusalCode::BadArity,
                        refusal_arm::BAD_ARITY,
                        "fn",
                        format!(
                            "parameter count {} exceeds MAX_EX_PARAMS ({MAX_EX_PARAMS})",
                            clause.params.len()
                        ),
                    ));
                }
                for param in &clause.params {
                    validate_pattern(param, depth + 1, nodes)?;
                }
                if let Some(guard) = &clause.guard {
                    validate_expr(guard, depth + 1, nodes)?;
                }
                validate_expr(&clause.body, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::Access { target, key } => {
            validate_expr(target, depth + 1, nodes)?;
            validate_expr(key, depth + 1, nodes)
        }
        ExExpr::ModuleAttr { name, value } => {
            validate_ident(name)?;
            if let Some(v) = value {
                validate_expr(v, depth + 1, nodes)?;
            }
            Ok(())
        }
        ExExpr::Raise { message } => validate_expr(message, depth + 1, nodes),
    }
}

/// Validates a single [`ExFunction`] against a shared node budget.
fn validate_function(func: &ExFunction, nodes: &mut usize) -> Result<(), ExAstError> {
    bump_nodes(nodes, "function")?;
    validate_ident(&func.name)?;

    if func.params.len() > MAX_EX_PARAMS {
        return Err(ExAstError::new(
            RefusalCode::BadArity,
            refusal_arm::BAD_ARITY,
            format!("{}/{}", func.name.as_str(), func.params.len()),
            format!(
                "parameter count {} exceeds MAX_EX_PARAMS ({MAX_EX_PARAMS})",
                func.params.len()
            ),
        ));
    }

    for param in &func.params {
        validate_pattern(param, 1, nodes)?;
    }
    if let Some(guard) = &func.guard {
        validate_expr(guard, 1, nodes)?;
    }
    validate_expr(&func.body, 1, nodes)?;

    if let Some(doc) = &func.doc {
        validate_no_nul(doc, func.name.as_str(), "@doc")?;
    }
    if let Some(spec) = &func.spec {
        validate_no_nul(spec, func.name.as_str(), "@spec")?;
    }

    Ok(())
}

/// Validates an [`ExModule`] using a caller-supplied shared node counter.
fn validate_module_with_budget(m: &ExModule, nodes: &mut usize) -> Result<(), ExAstError> {
    bump_nodes(nodes, "module")?;
    validate_module_name(&m.name)?;

    if let Some(doc) = &m.moduledoc {
        validate_no_nul(doc, m.name.as_str(), "@moduledoc")?;
    }

    for directive in &m.directives {
        bump_nodes(nodes, "directive")?;
        validate_module_name(&directive.module)?;
        if let Some(opts) = &directive.opts {
            validate_no_nul(opts, directive.module.as_str(), "directive opts")?;
        }
    }

    if let Some(fields) = &m.struct_def {
        for field in fields {
            bump_nodes(nodes, "struct_field")?;
            validate_ident(&field.name)?;
            if let Some(default) = &field.default {
                validate_expr(default, 1, nodes)?;
            }
        }
    }

    for (name, value) in &m.attributes {
        bump_nodes(nodes, "attribute")?;
        validate_ident(name)?;
        validate_expr(value, 1, nodes)?;
    }

    for func in &m.functions {
        validate_function(func, nodes)?;
    }

    Ok(())
}

/// Validates an [`ExModule`] with its own fresh node budget.
pub fn validate_module(m: &ExModule) -> Result<(), ExAstError> {
    let mut nodes = 0usize;
    validate_module_with_budget(m, &mut nodes)
}

/// Validates an entire [`ExProgram`], sharing a single node budget across all modules.
///
/// An empty program (`modules: vec![]`) is accepted cleanly.
pub fn validate_program(p: &ExProgram) -> Result<(), ExAstError> {
    let mut nodes = 0usize;
    for module in &p.modules {
        validate_module_with_budget(module, &mut nodes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elixir_ast::ast::{DefKind, DirectiveKind, ExDirective, ExStructField};

    #[test]
    fn valid_module_names() {
        for name in [
            "Foo",
            "MyApp.Accounts.User",
            "A1_b2.C3",
            ":erlang",
            ":os",
            ":math",
        ] {
            assert!(
                validate_module_name(&ModuleName(name.to_string())).is_ok(),
                "expected {name} to be valid"
            );
        }
    }

    #[test]
    fn invalid_module_names() {
        for name in [
            "",
            "lowercase",
            "Foo..Bar",
            "Foo.",
            ".Foo",
            "Foo.bar",
            "Foo\0Bar",
            "Foo Bar",
            "Foo'Bar",
            "Foo\"Bar",
            "Foo;Bar",
            ":",
            ":Erlang",
            ":os\0",
        ] {
            let err = validate_module_name(&ModuleName(name.to_string())).unwrap_err();
            assert_eq!(err.code, RefusalCode::InvalidModuleName, "case={name:?}");
            assert_eq!(err.ctx.shape_id, refusal_arm::INVALID_MODULE_NAME);
        }
    }

    #[test]
    fn ident_rules() {
        for ok in ["x", "_x", "foo_bar", "valid?", "bang!", "a1B2_3"] {
            assert!(validate_ident(&Ident(ok.to_string())).is_ok(), "ok={ok}");
        }
        for bad in ["", "Foo", "1abc", "foo??", "foo?!", "a-b", "a b", "a\0b"] {
            let err = validate_ident(&Ident(bad.to_string())).unwrap_err();
            assert_eq!(err.code, RefusalCode::InvalidIdent, "bad={bad:?}");
        }
    }

    #[test]
    fn literal_rules() {
        assert!(validate_literal(&ExLiteral::Integer(42)).is_ok());
        assert!(validate_literal(&ExLiteral::Float("3.14".to_string())).is_ok());
        assert!(validate_literal(&ExLiteral::String("ok".to_string())).is_ok());
        assert!(validate_literal(&ExLiteral::Atom("ok".to_string())).is_ok());
        assert!(
            validate_literal(&ExLiteral::Sigil {
                sigil: 'r',
                body: "abc".to_string(),
                modifiers: "i".to_string(),
            })
            .is_ok()
        );

        for bad in [
            ExLiteral::Float("NaN".to_string()),
            ExLiteral::Float("inf".to_string()),
            ExLiteral::Float("-inf".to_string()),
            ExLiteral::Float("nope".to_string()),
            ExLiteral::String("a\0b".to_string()),
            ExLiteral::Charlist("a\0b".to_string()),
            ExLiteral::Atom(String::new()),
            ExLiteral::Atom("a\0b".to_string()),
            ExLiteral::Sigil {
                sigil: '1',
                body: "abc".to_string(),
                modifiers: String::new(),
            },
            ExLiteral::Sigil {
                sigil: 's',
                body: "a\0b".to_string(),
                modifiers: String::new(),
            },
        ] {
            let err = validate_literal(&bad).unwrap_err();
            assert_eq!(err.code, RefusalCode::BadLiteral, "bad={bad:?}");
        }
    }

    #[test]
    fn unsafe_calls_blocked() {
        for (m, f) in [
            ("Code", "eval_string"),
            ("Code", "eval_quoted"),
            ("Code", "eval_file"),
            ("Code", "compile_string"),
            ("Code", "compile_quoted"),
            ("Code", "compile_file"),
            (":os", "cmd"),
            ("System", "cmd"),
            ("System", "shell"),
            (":erlang", "binary_to_term"),
            (":erlang", "open_port"),
            ("String", "to_atom"),
            ("Kernel", "apply"),
        ] {
            assert!(is_unsafe_remote_call(m, f), "{m}.{f} should be unsafe");
        }
        assert!(!is_unsafe_remote_call("Enum", "map"));

        let mut nodes = 0;
        let local_apply = ExExpr::Call {
            name: Ident("apply".to_string()),
            args: vec![
                ExExpr::Alias(ModuleName("Enum".to_string())),
                ExExpr::Lit(ExLiteral::Atom("map".to_string())),
                ExExpr::List(vec![], None),
            ],
        };
        let err = validate_expr(&local_apply, 0, &mut nodes).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);
    }

    #[test]
    fn validates_empty_program_and_simple_module() {
        assert!(validate_program(&ExProgram { modules: vec![] }).is_ok());

        let m = ExModule {
            name: ModuleName("MyApp.Math".to_string()),
            moduledoc: Some("Math helpers".to_string()),
            directives: vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("MyApp.Core".to_string()),
                opts: None,
            }],
            struct_def: Some(vec![ExStructField {
                name: Ident("value".to_string()),
                default: Some(ExExpr::Lit(ExLiteral::Integer(0))),
            }]),
            attributes: vec![(
                Ident("version".to_string()),
                ExExpr::Lit(ExLiteral::Integer(1)),
            )],
            functions: vec![ExFunction {
                kind: DefKind::Def,
                name: Ident("id".to_string()),
                params: vec![ExPattern::Var("x".to_string())],
                guard: None,
                body: ExExpr::Var("x".to_string()),
                doc: Some("Returns x.".to_string()),
                spec: None,
            }],
        };
        assert!(validate_module(&m).is_ok());
        assert!(validate_program(&ExProgram { modules: vec![m] }).is_ok());
    }
}
