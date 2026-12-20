//! Structural and safety validation for the Elixir AST subset.
//!
//! Enforces naming rules, literal sanity, nesting depth and node-count bounds,
//! arity/parameter/clause limits, and a fail-closed denylist of unsafe calls.

use std::collections::BTreeMap;

use super::ast::{
    DirectiveKind, ExExpr, ExFunction, ExLiteral, ExModule, ExPattern, ExProgram, Ident,
    MAX_EX_ARITY, MAX_EX_AST_DEPTH, MAX_EX_CLAUSES, MAX_EX_NODES, MAX_EX_PARAMS, ModuleName,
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

/// Rejects NUL bytes and CR/LF newlines inside single-line metadata strings
/// (such as directive options and `@spec` headers) to block newline code injection
/// into emitted Elixir source.
fn validate_no_nul_or_newline(text: &str, node_label: &str, kind: &str) -> Result<(), ExAstError> {
    if text.contains(['\0', '\n', '\r']) {
        return Err(ExAstError::new(
            RefusalCode::BadLiteral,
            refusal_arm::BAD_LITERAL,
            node_label,
            format!("{kind} contains NUL byte or newline"),
        ));
    }
    Ok(())
}

/// Extracts the alias short name from an `alias` directive's `opts` string
/// (for example `"as: S"` yields `Some("S")`).
fn parse_alias_as_opt(opts: &str) -> Option<&str> {
    let trimmed_opts = opts.trim();
    let inner = trimmed_opts
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed_opts);
    for part in inner.split(',') {
        let trimmed = part.trim();
        if let Some(rest) = trimmed.strip_prefix("as:") {
            let target = rest.trim();
            if !target.is_empty() {
                return Some(target);
            }
        }
    }
    None
}

/// Per-module directive scope used to resolve `alias` and `import` targets
/// when checking for unsafe calls.
#[derive(Default)]
struct ModuleScope {
    /// Maps alias short name (e.g. `"S"`) to target module name (e.g. `"System"`).
    aliases: BTreeMap<String, String>,
    /// Imported module names whose unqualified calls must pass [`is_unsafe_remote_call`].
    imports: Vec<String>,
}

impl ModuleScope {
    fn resolve_alias(&self, module: &str) -> String {
        let normalized = module.strip_prefix("Elixir.").unwrap_or(module);
        if let Some(target) = self.aliases.get(normalized) {
            return target.clone();
        }
        if let Some((head, tail)) = normalized.split_once('.')
            && let Some(target) = self.aliases.get(head)
        {
            return format!("{target}.{tail}");
        }
        module.to_string()
    }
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
                | "eval_quoted_with_env"
                | "eval_file"
                | "require_file"
                | "compile_string"
                | "compile_quoted"
                | "compile_file"
        ),
        ":os" => name == "cmd",
        "System" => matches!(name, "cmd" | "shell"),
        ":erlang" => matches!(
            name,
            "binary_to_term" | "open_port" | "apply" | "binary_to_atom" | "list_to_atom"
        ),
        "String" => name == "to_atom",
        "Kernel" => name == "apply",
        "Port" => name == "open",
        "File" => matches!(name, "rm_rf" | "rm_rf!"),
        "Node" => matches!(name, "spawn" | "spawn_link" | "spawn_monitor"),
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
    validate_expr_with_scope(expr, depth, nodes, &ModuleScope::default())
}

/// Validates an [`ExExpr`] recursively within a module's `alias`/`import` scope.
fn validate_expr_with_scope(
    expr: &ExExpr,
    depth: usize,
    nodes: &mut usize,
    scope: &ModuleScope,
) -> Result<(), ExAstError> {
    check_depth(depth, "expr")?;
    bump_nodes(nodes, "expr")?;

    match expr {
        ExExpr::Var(name) => validate_ident_str(name, "variable"),
        ExExpr::Lit(lit) => validate_literal(lit),
        ExExpr::Alias(module) => validate_module_name(module),
        ExExpr::Tuple(items) | ExExpr::Block(items) => {
            for item in items {
                validate_expr_with_scope(item, depth + 1, nodes, scope)?;
            }
            Ok(())
        }
        ExExpr::List(items, tail) => {
            for item in items {
                validate_expr_with_scope(item, depth + 1, nodes, scope)?;
            }
            if let Some(t) = tail {
                validate_expr_with_scope(t, depth + 1, nodes, scope)?;
            }
            Ok(())
        }
        ExExpr::Map(entries) => {
            for (k, v) in entries {
                validate_expr_with_scope(k, depth + 1, nodes, scope)?;
                validate_expr_with_scope(v, depth + 1, nodes, scope)?;
            }
            Ok(())
        }
        ExExpr::Keyword(entries) => {
            for (k, v) in entries {
                validate_ident(k)?;
                validate_expr_with_scope(v, depth + 1, nodes, scope)?;
            }
            Ok(())
        }
        ExExpr::Struct { module, fields } => {
            validate_module_name(module)?;
            for (field, value) in fields {
                validate_ident(field)?;
                validate_expr_with_scope(value, depth + 1, nodes, scope)?;
            }
            Ok(())
        }
        ExExpr::Unary { expr: inner, .. } => {
            validate_expr_with_scope(inner, depth + 1, nodes, scope)
        }
        ExExpr::Binary { left, right, .. } => {
            validate_expr_with_scope(left, depth + 1, nodes, scope)?;
            validate_expr_with_scope(right, depth + 1, nodes, scope)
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
            if name.as_str() == "apply" && (args.len() == 2 || args.len() == 3) {
                return Err(ExAstError::new(
                    RefusalCode::UnsafeCall,
                    refusal_arm::UNSAFE_CALL,
                    format!("apply/{}", args.len()),
                    format!("local call to apply/{} is forbidden", args.len()),
                ));
            }
            for imported in &scope.imports {
                if is_unsafe_remote_call(imported, name.as_str()) {
                    return Err(ExAstError::new(
                        RefusalCode::UnsafeCall,
                        refusal_arm::UNSAFE_CALL,
                        format!("{imported}.{}/{}", name.as_str(), args.len()),
                        "unqualified call to imported unsafe function is forbidden",
                    ));
                }
            }
            for arg in args {
                validate_expr_with_scope(arg, depth + 1, nodes, scope)?;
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
            let resolved = scope.resolve_alias(module.as_str());
            if is_unsafe_remote_call(&resolved, name.as_str()) {
                return Err(ExAstError::new(
                    RefusalCode::UnsafeCall,
                    refusal_arm::UNSAFE_CALL,
                    format!("{resolved}.{}/{}", name.as_str(), args.len()),
                    "remote call is forbidden by safety policy",
                ));
            }
            for arg in args {
                validate_expr_with_scope(arg, depth + 1, nodes, scope)?;
            }
            Ok(())
        }
        ExExpr::Pipe { left, right } => {
            validate_expr_with_scope(left, depth + 1, nodes, scope)?;
            if let ExExpr::Call { name, args } = right.as_ref()
                && name.as_str() == "apply"
                && (args.len() == 1 || args.len() == 2)
            {
                let total_arity = args.len() + 1;
                return Err(ExAstError::new(
                    RefusalCode::UnsafeCall,
                    refusal_arm::UNSAFE_CALL,
                    format!("apply/{total_arity}"),
                    format!("piped call to apply/{total_arity} is forbidden"),
                ));
            }
            validate_expr_with_scope(right, depth + 1, nodes, scope)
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
            validate_expr_with_scope(subject, depth + 1, nodes, scope)?;
            for clause in clauses {
                validate_pattern(&clause.pattern, depth + 1, nodes)?;
                if let Some(guard) = &clause.guard {
                    validate_expr_with_scope(guard, depth + 1, nodes, scope)?;
                }
                validate_expr_with_scope(&clause.body, depth + 1, nodes, scope)?;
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
                validate_expr_with_scope(&clause.condition, depth + 1, nodes, scope)?;
                validate_expr_with_scope(&clause.body, depth + 1, nodes, scope)?;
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
                validate_expr_with_scope(&clause.expr, depth + 1, nodes, scope)?;
            }
            validate_expr_with_scope(body, depth + 1, nodes, scope)?;
            for clause in else_clauses {
                validate_pattern(&clause.pattern, depth + 1, nodes)?;
                if let Some(guard) = &clause.guard {
                    validate_expr_with_scope(guard, depth + 1, nodes, scope)?;
                }
                validate_expr_with_scope(&clause.body, depth + 1, nodes, scope)?;
            }
            Ok(())
        }
        ExExpr::If {
            cond,
            then_branch,
            else_branch,
        } => {
            validate_expr_with_scope(cond, depth + 1, nodes, scope)?;
            validate_expr_with_scope(then_branch, depth + 1, nodes, scope)?;
            if let Some(eb) = else_branch {
                validate_expr_with_scope(eb, depth + 1, nodes, scope)?;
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
                    validate_expr_with_scope(guard, depth + 1, nodes, scope)?;
                }
                validate_expr_with_scope(&clause.body, depth + 1, nodes, scope)?;
            }
            Ok(())
        }
        ExExpr::Access { target, key } => {
            validate_expr_with_scope(target, depth + 1, nodes, scope)?;
            validate_expr_with_scope(key, depth + 1, nodes, scope)
        }
        ExExpr::ModuleAttr { name, value } => {
            validate_ident(name)?;
            if let Some(v) = value {
                validate_expr_with_scope(v, depth + 1, nodes, scope)?;
            }
            Ok(())
        }
        ExExpr::Raise { message } => validate_expr_with_scope(message, depth + 1, nodes, scope),
    }
}

/// Validates a single [`ExFunction`] against a shared node budget and module directive scope.
fn validate_function(
    func: &ExFunction,
    nodes: &mut usize,
    scope: &ModuleScope,
) -> Result<(), ExAstError> {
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
        validate_expr_with_scope(guard, 1, nodes, scope)?;
    }
    validate_expr_with_scope(&func.body, 1, nodes, scope)?;

    if let Some(doc) = &func.doc {
        validate_no_nul(doc, func.name.as_str(), "@doc")?;
    }
    if let Some(spec) = &func.spec {
        validate_no_nul_or_newline(spec, func.name.as_str(), "@spec")?;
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

    let mut scope = ModuleScope::default();
    for directive in &m.directives {
        bump_nodes(nodes, "directive")?;
        validate_module_name(&directive.module)?;
        if let Some(opts) = &directive.opts {
            validate_no_nul_or_newline(opts, directive.module.as_str(), "directive opts")?;
        }

        let raw_mod = directive.module.as_str();
        match directive.kind {
            DirectiveKind::Alias => {
                let alias_name = directive
                    .opts
                    .as_deref()
                    .and_then(parse_alias_as_opt)
                    .or_else(|| {
                        if raw_mod.starts_with(':') {
                            None
                        } else {
                            raw_mod.rsplit('.').next()
                        }
                    });
                if let Some(name) = alias_name {
                    let resolved_target = scope.resolve_alias(raw_mod);
                    let normalized_name = name.strip_prefix("Elixir.").unwrap_or(name);
                    scope
                        .aliases
                        .insert(normalized_name.to_string(), resolved_target);
                }
            }
            DirectiveKind::Import => {
                scope.imports.push(scope.resolve_alias(raw_mod));
            }
            DirectiveKind::Require | DirectiveKind::Use => {}
        }
    }

    if let Some(fields) = &m.struct_def {
        for field in fields {
            bump_nodes(nodes, "struct_field")?;
            validate_ident(&field.name)?;
            if let Some(default) = &field.default {
                validate_expr_with_scope(default, 1, nodes, &scope)?;
            }
        }
    }

    for (name, value) in &m.attributes {
        bump_nodes(nodes, "attribute")?;
        validate_ident(name)?;
        validate_expr_with_scope(value, 1, nodes, &scope)?;
    }

    for func in &m.functions {
        validate_function(func, nodes, &scope)?;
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
            ("Code", "eval_quoted_with_env"),
            ("Code", "eval_file"),
            ("Code", "require_file"),
            ("Code", "compile_string"),
            ("Code", "compile_quoted"),
            ("Code", "compile_file"),
            (":os", "cmd"),
            ("System", "cmd"),
            ("System", "shell"),
            (":erlang", "binary_to_term"),
            (":erlang", "open_port"),
            (":erlang", "apply"),
            (":erlang", "binary_to_atom"),
            (":erlang", "list_to_atom"),
            ("String", "to_atom"),
            ("Kernel", "apply"),
            ("Port", "open"),
            ("File", "rm_rf"),
            ("File", "rm_rf!"),
            ("Node", "spawn"),
            ("Node", "spawn_link"),
            ("Node", "spawn_monitor"),
        ] {
            assert!(is_unsafe_remote_call(m, f), "{m}.{f} should be unsafe");
        }
        assert!(!is_unsafe_remote_call("Enum", "map"));

        let mut nodes = 0;
        let local_apply_3 = ExExpr::Call {
            name: Ident("apply".to_string()),
            args: vec![
                ExExpr::Alias(ModuleName("Enum".to_string())),
                ExExpr::Lit(ExLiteral::Atom("map".to_string())),
                ExExpr::List(vec![], None),
            ],
        };
        let err = validate_expr(&local_apply_3, 0, &mut nodes).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);

        let mut nodes = 0;
        let local_apply_2 = ExExpr::Call {
            name: Ident("apply".to_string()),
            args: vec![ExExpr::Var("f".to_string()), ExExpr::List(vec![], None)],
        };
        let err = validate_expr(&local_apply_2, 0, &mut nodes).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);
    }

    fn base_module(directives: Vec<ExDirective>, body: ExExpr, spec: Option<String>) -> ExModule {
        ExModule {
            name: ModuleName("MyApp.Test".to_string()),
            moduledoc: None,
            directives,
            struct_def: None,
            attributes: vec![],
            functions: vec![ExFunction {
                kind: DefKind::Def,
                name: Ident("run".to_string()),
                params: vec![],
                guard: None,
                body,
                doc: None,
                spec,
            }],
        }
    }

    #[test]
    fn rejects_newlines_in_directive_opts_and_spec() {
        for bad in ["as: S\nSystem.cmd(\"id\", [])", "as: S\rbad", "as: S\0bad"] {
            let m = base_module(
                vec![ExDirective {
                    kind: DirectiveKind::Alias,
                    module: ModuleName("MyApp.Safe".to_string()),
                    opts: Some(bad.to_string()),
                }],
                ExExpr::Lit(ExLiteral::Atom("ok".to_string())),
                None,
            );
            let err = validate_module(&m).unwrap_err();
            assert_eq!(err.code, RefusalCode::BadLiteral, "opts={bad:?}");
        }

        for bad in [
            "run() :: :ok\nSystem.cmd(\"id\", [])",
            "run() :: :ok\rbad",
            "run() :: :ok\0",
        ] {
            let m = base_module(
                vec![],
                ExExpr::Lit(ExLiteral::Atom("ok".to_string())),
                Some(bad.to_string()),
            );
            let err = validate_module(&m).unwrap_err();
            assert_eq!(err.code, RefusalCode::BadLiteral, "spec={bad:?}");
        }
    }

    #[test]
    fn rejects_aliased_and_imported_unsafe_calls() {
        // alias System, as: S; S.cmd("id", [])
        let aliased_system = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("System".to_string()),
                opts: Some("as: S".to_string()),
            }],
            ExExpr::RemoteCall {
                module: ModuleName("S".to_string()),
                name: Ident("cmd".to_string()),
                args: vec![
                    ExExpr::Lit(ExLiteral::String("id".to_string())),
                    ExExpr::List(vec![], None),
                ],
            },
            None,
        );
        let err = validate_module(&aliased_system).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);

        // alias Code, as: C; C.eval_string("1")
        let aliased_code = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("Code".to_string()),
                opts: Some("as: C".to_string()),
            }],
            ExExpr::RemoteCall {
                module: ModuleName("C".to_string()),
                name: Ident("eval_string".to_string()),
                args: vec![ExExpr::Lit(ExLiteral::String("1".to_string()))],
            },
            None,
        );
        let err = validate_module(&aliased_code).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);

        // import System; cmd("id", [])
        let imported_system = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Import,
                module: ModuleName("System".to_string()),
                opts: None,
            }],
            ExExpr::Call {
                name: Ident("cmd".to_string()),
                args: vec![
                    ExExpr::Lit(ExLiteral::String("id".to_string())),
                    ExExpr::List(vec![], None),
                ],
            },
            None,
        );
        let err = validate_module(&imported_system).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);

        // Safe alias & import continue to pass.
        let safe = base_module(
            vec![
                ExDirective {
                    kind: DirectiveKind::Alias,
                    module: ModuleName("MyApp.Repo".to_string()),
                    opts: None,
                },
                ExDirective {
                    kind: DirectiveKind::Import,
                    module: ModuleName("Enum".to_string()),
                    opts: Some("only: [map: 2]".to_string()),
                },
            ],
            ExExpr::Call {
                name: Ident("map".to_string()),
                args: vec![ExExpr::List(vec![], None), ExExpr::Var("f".to_string())],
            },
            None,
        );
        assert!(validate_module(&safe).is_ok());
    }

    #[test]
    fn admits_aliased_nested_system_module() {
        // alias Foo.System, as: S; S.cmd("id", [])
        let nested_system = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("Foo.System".to_string()),
                opts: Some("as: S".to_string()),
            }],
            ExExpr::RemoteCall {
                module: ModuleName("S".to_string()),
                name: Ident("cmd".to_string()),
                args: vec![
                    ExExpr::Lit(ExLiteral::String("id".to_string())),
                    ExExpr::List(vec![], None),
                ],
            },
            None,
        );
        assert!(validate_module(&nested_system).is_ok());
    }

    #[test]
    fn rejects_default_short_alias_system_calls() {
        // alias System; System.cmd("id", [])
        let default_alias_cmd = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("System".to_string()),
                opts: None,
            }],
            ExExpr::RemoteCall {
                module: ModuleName("System".to_string()),
                name: Ident("cmd".to_string()),
                args: vec![
                    ExExpr::Lit(ExLiteral::String("id".to_string())),
                    ExExpr::List(vec![], None),
                ],
            },
            None,
        );
        let err = validate_module(&default_alias_cmd).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);

        // alias System; System.shell("id")
        let default_alias_shell = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("System".to_string()),
                opts: None,
            }],
            ExExpr::RemoteCall {
                module: ModuleName("System".to_string()),
                name: Ident("shell".to_string()),
                args: vec![ExExpr::Lit(ExLiteral::String("id".to_string()))],
            },
            None,
        );
        let err = validate_module(&default_alias_shell).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);

        // alias Elixir.System; System.cmd("id", [])
        let elixir_default_alias = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("Elixir.System".to_string()),
                opts: None,
            }],
            ExExpr::RemoteCall {
                module: ModuleName("System".to_string()),
                name: Ident("cmd".to_string()),
                args: vec![
                    ExExpr::Lit(ExLiteral::String("id".to_string())),
                    ExExpr::List(vec![], None),
                ],
            },
            None,
        );
        let err = validate_module(&elixir_default_alias).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);
    }

    #[test]
    fn rejects_imported_code_eval_string() {
        // import Code; eval_string("1")
        let imported_code = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Import,
                module: ModuleName("Code".to_string()),
                opts: None,
            }],
            ExExpr::Call {
                name: Ident("eval_string".to_string()),
                args: vec![ExExpr::Lit(ExLiteral::String("1".to_string()))],
            },
            None,
        );
        let err = validate_module(&imported_code).unwrap_err();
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

    #[test]
    fn rejects_atom_aliases_imports_and_kernel_alias() {
        // alias :os, as: O; O.cmd("id")
        let aliased_os = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName(":os".to_string()),
                opts: Some("as: O".to_string()),
            }],
            ExExpr::RemoteCall {
                module: ModuleName("O".to_string()),
                name: Ident("cmd".to_string()),
                args: vec![ExExpr::Lit(ExLiteral::Charlist("id".to_string()))],
            },
            None,
        );
        let err = validate_module(&aliased_os).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);

        // import :os; cmd('id')
        let imported_os = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Import,
                module: ModuleName(":os".to_string()),
                opts: None,
            }],
            ExExpr::Call {
                name: Ident("cmd".to_string()),
                args: vec![ExExpr::Lit(ExLiteral::Charlist("id".to_string()))],
            },
            None,
        );
        let err = validate_module(&imported_os).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);

        // import :erlang; binary_to_term(x)
        let imported_erlang = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Import,
                module: ModuleName(":erlang".to_string()),
                opts: None,
            }],
            ExExpr::Call {
                name: Ident("binary_to_term".to_string()),
                args: vec![ExExpr::Var("x".to_string())],
            },
            None,
        );
        let err = validate_module(&imported_erlang).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);

        // alias Kernel, as: K; K.apply(Enum, :map, [[]])
        let aliased_kernel = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("Kernel".to_string()),
                opts: Some("as: K".to_string()),
            }],
            ExExpr::RemoteCall {
                module: ModuleName("K".to_string()),
                name: Ident("apply".to_string()),
                args: vec![
                    ExExpr::Alias(ModuleName("Enum".to_string())),
                    ExExpr::Lit(ExLiteral::Atom("map".to_string())),
                    ExExpr::List(vec![], None),
                ],
            },
            None,
        );
        let err = validate_module(&aliased_kernel).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
    }

    #[test]
    fn rejects_chained_aliases_aliased_imports_and_elixir_prefix() {
        // alias System, as: A; alias A, as: B; B.cmd("id", [])
        let chained = base_module(
            vec![
                ExDirective {
                    kind: DirectiveKind::Alias,
                    module: ModuleName("System".to_string()),
                    opts: Some("as: A".to_string()),
                },
                ExDirective {
                    kind: DirectiveKind::Alias,
                    module: ModuleName("A".to_string()),
                    opts: Some("as: B".to_string()),
                },
            ],
            ExExpr::RemoteCall {
                module: ModuleName("B".to_string()),
                name: Ident("cmd".to_string()),
                args: vec![
                    ExExpr::Lit(ExLiteral::String("id".to_string())),
                    ExExpr::List(vec![], None),
                ],
            },
            None,
        );
        let err = validate_module(&chained).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);

        // alias :os, as: A; alias A, as: B; B.cmd('id')
        let chained_os = base_module(
            vec![
                ExDirective {
                    kind: DirectiveKind::Alias,
                    module: ModuleName(":os".to_string()),
                    opts: Some("as: A".to_string()),
                },
                ExDirective {
                    kind: DirectiveKind::Alias,
                    module: ModuleName("A".to_string()),
                    opts: Some("as: B".to_string()),
                },
            ],
            ExExpr::RemoteCall {
                module: ModuleName("B".to_string()),
                name: Ident("cmd".to_string()),
                args: vec![ExExpr::Lit(ExLiteral::Charlist("id".to_string()))],
            },
            None,
        );
        let err = validate_module(&chained_os).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);

        // alias System, as: S; import S; cmd("id", [])
        let aliased_import = base_module(
            vec![
                ExDirective {
                    kind: DirectiveKind::Alias,
                    module: ModuleName("System".to_string()),
                    opts: Some("as: S".to_string()),
                },
                ExDirective {
                    kind: DirectiveKind::Import,
                    module: ModuleName("S".to_string()),
                    opts: None,
                },
            ],
            ExExpr::Call {
                name: Ident("cmd".to_string()),
                args: vec![
                    ExExpr::Lit(ExLiteral::String("id".to_string())),
                    ExExpr::List(vec![], None),
                ],
            },
            None,
        );
        let err = validate_module(&aliased_import).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);

        // alias System, as: Elixir.S; S.cmd("id", [])
        let elixir_as_target = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("System".to_string()),
                opts: Some("as: Elixir.S".to_string()),
            }],
            ExExpr::RemoteCall {
                module: ModuleName("S".to_string()),
                name: Ident("cmd".to_string()),
                args: vec![
                    ExExpr::Lit(ExLiteral::String("id".to_string())),
                    ExExpr::List(vec![], None),
                ],
            },
            None,
        );
        let err = validate_module(&elixir_as_target).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);

        // alias System, as: S; Elixir.S.cmd("id", [])
        let elixir_call_site = base_module(
            vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("System".to_string()),
                opts: Some("[as: S]".to_string()),
            }],
            ExExpr::RemoteCall {
                module: ModuleName("Elixir.S".to_string()),
                name: Ident("cmd".to_string()),
                args: vec![
                    ExExpr::Lit(ExLiteral::String("id".to_string())),
                    ExExpr::List(vec![], None),
                ],
            },
            None,
        );
        let err = validate_module(&elixir_call_site).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
    }

    #[test]
    fn rejects_piped_local_apply_and_new_denylist_calls() {
        // f |> apply([])
        let mut nodes = 0;
        let piped_apply_2 = ExExpr::Pipe {
            left: Box::new(ExExpr::Var("f".to_string())),
            right: Box::new(ExExpr::Call {
                name: Ident("apply".to_string()),
                args: vec![ExExpr::List(vec![], None)],
            }),
        };
        let err = validate_expr(&piped_apply_2, 0, &mut nodes).unwrap_err();
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, refusal_arm::UNSAFE_CALL);

        // Port.open, File.rm_rf!, Node.spawn, System.shell
        for (module, fun, args) in [
            (
                "Port",
                "open",
                vec![ExExpr::Tuple(vec![]), ExExpr::List(vec![], None)],
            ),
            (
                "File",
                "rm_rf!",
                vec![ExExpr::Lit(ExLiteral::String("/tmp/x".to_string()))],
            ),
            (
                "Node",
                "spawn",
                vec![
                    ExExpr::Lit(ExLiteral::Atom("node".to_string())),
                    ExExpr::Var("f".to_string()),
                ],
            ),
            (
                "System",
                "shell",
                vec![ExExpr::Lit(ExLiteral::String("id".to_string()))],
            ),
        ] {
            let m = base_module(
                vec![],
                ExExpr::RemoteCall {
                    module: ModuleName(module.to_string()),
                    name: Ident(fun.to_string()),
                    args,
                },
                None,
            );
            let err = validate_module(&m).unwrap_err();
            assert_eq!(
                err.code,
                RefusalCode::UnsafeCall,
                "expected {module}.{fun} to be rejected"
            );
        }
    }
}
