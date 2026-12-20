//! Deterministic, idiomatic Elixir source code emitter for [`super::ast`] nodes.
//!
//! All emitted source uses 2-space indentation, LF (`\n`) line endings, and a
//! trailing newline on top-level items (`emit_function`, `emit_module`, and
//! non-empty `emit_program`).

use super::ast::*;

const INDENT_UNIT: &str = "  ";

fn indent_str(level: usize) -> String {
    INDENT_UNIT.repeat(level)
}

fn indent_block(text: &str, level: usize) -> String {
    let prefix = indent_str(level);
    text.lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{prefix}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Escapes the body of a double-quoted Elixir string literal.
///
/// Escapes `\\`, `\"`, `\#{`, `\n`, `\r`, `\t`, and ASCII control characters
/// (`< 0x20` or `0x7f`) using `\u{XXXX}` notation.
#[must_use]
pub fn escape_elixir_string(s: &str) -> String {
    escape_quoted(s, '"')
}

fn escape_quoted(s: &str, quote: char) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => out.push_str("\\\\"),
            c if c == quote => {
                out.push('\\');
                out.push(quote);
            }
            '#' if chars.peek() == Some(&'{') => {
                out.push_str("\\#{");
                chars.next();
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || (c as u32) == 0x7f => {
                out.push_str(&format!("\\u{{{:04X}}}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn is_bare_atom(s: &str) -> bool {
    let mut chars = s.chars().peekable();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    while let Some(ch) = chars.next() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '@' {
            continue;
        }
        if (ch == '?' || ch == '!') && chars.peek().is_none() {
            return true;
        }
        return false;
    }
    true
}

fn sanitize_single_line(s: &str) -> String {
    s.chars()
        .filter_map(|ch| match ch {
            '\0' => None,
            '\n' | '\r' => Some(' '),
            c => Some(c),
        })
        .collect::<String>()
        .trim_end()
        .to_string()
}

fn escape_sigil_body(sigil: char, body: &str, escape_slash: bool) -> String {
    let escape_interp = sigil.is_ascii_lowercase();
    let mut out = String::with_capacity(body.len());
    let mut backslashes: usize = 0;
    let mut chars = body.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            backslashes += 1;
            out.push('\\');
            continue;
        }
        if backslashes.is_multiple_of(2)
            && ((escape_slash && ch == '/')
                || (escape_interp && ch == '#' && chars.peek() == Some(&'{')))
        {
            out.push('\\');
        }
        backslashes = 0;
        out.push(ch);
    }
    if backslashes % 2 == 1 {
        out.push('\\');
    }
    out
}

fn emit_sigil(sigil: char, body: &str, modifiers: &str) -> String {
    const DELIMITERS: [(char, char); 7] = [
        ('/', '/'),
        ('|', '|'),
        ('"', '"'),
        ('(', ')'),
        ('[', ']'),
        ('{', '}'),
        ('<', '>'),
    ];
    let safe_modifiers: String = modifiers
        .chars()
        .filter(char::is_ascii_alphabetic)
        .collect();
    for (open, close) in DELIMITERS {
        if !body.contains(open) && !body.contains(close) {
            let escaped = escape_sigil_body(sigil, body, false);
            return format!("~{sigil}{open}{escaped}{close}{safe_modifiers}");
        }
    }
    let escaped = escape_sigil_body(sigil, body, true);
    format!("~{sigil}/{escaped}/{safe_modifiers}")
}

/// Emits an Elixir literal value as source text.
#[must_use]
pub fn emit_literal(lit: &ExLiteral) -> String {
    match lit {
        ExLiteral::Integer(n) => n.to_string(),
        ExLiteral::Float(s) => s.clone(),
        ExLiteral::String(s) => format!("\"{}\"", escape_elixir_string(s)),
        ExLiteral::Atom(s) => {
            if is_bare_atom(s) {
                format!(":{s}")
            } else {
                format!(":\"{}\"", escape_elixir_string(s))
            }
        }
        ExLiteral::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        ExLiteral::Nil => "nil".to_string(),
        ExLiteral::Charlist(s) => format!("'{}'", escape_quoted(s, '\'')),
        ExLiteral::Sigil {
            sigil,
            body,
            modifiers,
        } => emit_sigil(*sigil, body, modifiers),
    }
}

/// Emits an Elixir pattern as source text.
#[must_use]
pub fn emit_pattern(pat: &ExPattern) -> String {
    match pat {
        ExPattern::Var(name) => name.clone(),
        ExPattern::Wildcard => "_".to_string(),
        ExPattern::Lit(lit) => emit_literal(lit),
        ExPattern::Tuple(elems) => {
            let inner = elems
                .iter()
                .map(emit_pattern)
                .collect::<Vec<_>>()
                .join(", ");
            format!("{{{inner}}}")
        }
        ExPattern::List(elems, tail) => {
            let head = elems
                .iter()
                .map(emit_pattern)
                .collect::<Vec<_>>()
                .join(", ");
            match tail {
                None => format!("[{head}]"),
                Some(t) if elems.is_empty() => emit_pattern(t),
                Some(t) => format!("[{head} | {}]", emit_pattern(t)),
            }
        }
        ExPattern::Map(entries) => {
            let inner = entries
                .iter()
                .map(|(k, v)| format!("{} => {}", emit_literal(k), emit_pattern(v)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("%{{{inner}}}")
        }
        ExPattern::Pin(name) => format!("^{name}"),
        ExPattern::Match(left, right) => {
            format!("{} = {}", emit_pattern(left), emit_pattern(right))
        }
        ExPattern::Struct { module, fields } => {
            let inner = fields
                .iter()
                .map(|(k, v)| format!("{}: {}", k.as_str(), emit_pattern(v)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("%{}{{{inner}}}", module.as_str())
        }
    }
}

const PREC_PIPE: u8 = 1;
const PREC_MATCH: u8 = 2;
const PREC_OR: u8 = 3;
const PREC_OR_ELSE: u8 = 4;
const PREC_AND: u8 = 5;
const PREC_AND_ALSO: u8 = 6;
const PREC_EQ: u8 = 7;
const PREC_CMP: u8 = 8;
const PREC_IN: u8 = 9;
const PREC_CONCAT: u8 = 10;
const PREC_ADD: u8 = 11;
const PREC_MUL: u8 = 12;
const PREC_UNARY: u8 = 13;
const PREC_ATOM: u8 = 14;

fn binary_precedence(op: BinaryOp) -> u8 {
    match op {
        BinaryOp::Match => PREC_MATCH,
        BinaryOp::Or => PREC_OR,
        BinaryOp::OrElse => PREC_OR_ELSE,
        BinaryOp::And => PREC_AND,
        BinaryOp::AndAlso => PREC_AND_ALSO,
        BinaryOp::Eq | BinaryOp::Neq | BinaryOp::StrictEq | BinaryOp::StrictNeq => PREC_EQ,
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => PREC_CMP,
        BinaryOp::In | BinaryOp::NotIn => PREC_IN,
        BinaryOp::Concat | BinaryOp::ListConcat | BinaryOp::ListSub => PREC_CONCAT,
        BinaryOp::Add | BinaryOp::Sub => PREC_ADD,
        BinaryOp::Mul | BinaryOp::Div => PREC_MUL,
    }
}

fn is_right_assoc(op: BinaryOp) -> bool {
    matches!(
        op,
        BinaryOp::Match | BinaryOp::Concat | BinaryOp::ListConcat | BinaryOp::ListSub
    )
}

fn expr_precedence(expr: &ExExpr) -> u8 {
    match expr {
        ExExpr::Pipe { .. } => PREC_PIPE,
        ExExpr::Binary { op, .. } => binary_precedence(*op),
        ExExpr::Unary { .. } => PREC_UNARY,
        ExExpr::Raise { .. } | ExExpr::ModuleAttr { value: Some(_), .. } => PREC_PIPE,
        ExExpr::Var(_)
        | ExExpr::Lit(_)
        | ExExpr::Alias(_)
        | ExExpr::Tuple(_)
        | ExExpr::List(_, _)
        | ExExpr::Map(_)
        | ExExpr::Keyword(_)
        | ExExpr::Struct { .. }
        | ExExpr::Call { .. }
        | ExExpr::RemoteCall { .. }
        | ExExpr::Case { .. }
        | ExExpr::Cond { .. }
        | ExExpr::With { .. }
        | ExExpr::If { .. }
        | ExExpr::Fn { .. }
        | ExExpr::Block(_)
        | ExExpr::Access { .. }
        | ExExpr::ModuleAttr { value: None, .. } => PREC_ATOM,
    }
}

fn wrap_if_needed(expr: &ExExpr, min_prec: u8, wrap_equal: bool, indent: usize) -> String {
    let text = emit_expr_indented(expr, indent);
    let prec = expr_precedence(expr);
    if prec < min_prec || (wrap_equal && prec == min_prec) {
        format!("({text})")
    } else {
        text
    }
}

fn emit_match_clause(clause: &MatchClause, indent: usize) -> String {
    let ind = indent_str(indent);
    let body_ind = indent + 1;
    let guard = match &clause.guard {
        Some(g) => format!(" when {}", emit_expr_indented(g, indent)),
        None => String::new(),
    };
    let body = emit_expr_indented(&clause.body, body_ind);
    format!(
        "{ind}{}{} ->\n{}{body}",
        emit_pattern(&clause.pattern),
        guard,
        indent_str(body_ind)
    )
}

fn emit_fn_clause_multiline(clause: &FnClause, indent: usize) -> String {
    let ind = indent_str(indent);
    let body_ind = indent + 1;
    let params = clause
        .params
        .iter()
        .map(emit_pattern)
        .collect::<Vec<_>>()
        .join(", ");
    let guard = match &clause.guard {
        Some(g) => format!(" when {}", emit_expr_indented(g, indent)),
        None => String::new(),
    };
    let body = emit_expr_indented(&clause.body, body_ind);
    format!("{ind}{params}{guard} ->\n{}{body}", indent_str(body_ind))
}

fn emit_expr_indented(expr: &ExExpr, indent: usize) -> String {
    match expr {
        ExExpr::Var(name) => name.clone(),
        ExExpr::Lit(lit) => emit_literal(lit),
        ExExpr::Alias(module) => module.as_str().to_string(),
        ExExpr::Tuple(elems) => {
            let inner = elems
                .iter()
                .map(|e| emit_expr_indented(e, indent))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{{{inner}}}")
        }
        ExExpr::List(elems, tail) => {
            let head = elems
                .iter()
                .map(|e| emit_expr_indented(e, indent))
                .collect::<Vec<_>>()
                .join(", ");
            match tail {
                None => format!("[{head}]"),
                Some(t) if elems.is_empty() => emit_expr_indented(t, indent),
                Some(t) => format!("[{head} | {}]", emit_expr_indented(t, indent)),
            }
        }
        ExExpr::Map(entries) => {
            let inner = entries
                .iter()
                .map(|(k, v)| {
                    format!(
                        "{} => {}",
                        emit_expr_indented(k, indent),
                        emit_expr_indented(v, indent)
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("%{{{inner}}}")
        }
        ExExpr::Keyword(entries) => {
            let inner = entries
                .iter()
                .map(|(k, v)| format!("{}: {}", k.as_str(), emit_expr_indented(v, indent)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("[{inner}]")
        }
        ExExpr::Struct { module, fields } => {
            let inner = fields
                .iter()
                .map(|(k, v)| format!("{}: {}", k.as_str(), emit_expr_indented(v, indent)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("%{}{{{inner}}}", module.as_str())
        }
        ExExpr::Unary { op, expr: inner } => {
            let inner_needs_parens = expr_precedence(inner) < PREC_UNARY
                || matches!(
                    (op, inner.as_ref()),
                    (
                        UnaryOp::Neg,
                        ExExpr::Unary {
                            op: UnaryOp::Neg,
                            ..
                        }
                    ) | (
                        UnaryOp::Pos,
                        ExExpr::Unary {
                            op: UnaryOp::Pos,
                            ..
                        }
                    )
                );
            let operand = emit_expr_indented(inner, indent);
            let operand = if inner_needs_parens {
                format!("({operand})")
            } else {
                operand
            };
            match op {
                UnaryOp::Not | UnaryOp::Bnot => format!("{} {operand}", op.as_str()),
                UnaryOp::Bang | UnaryOp::Neg | UnaryOp::Pos | UnaryOp::Capture => {
                    format!("{}{operand}", op.as_str())
                }
            }
        }
        ExExpr::Binary { op, left, right } => {
            let prec = binary_precedence(*op);
            let right_assoc = is_right_assoc(*op);
            let lhs = wrap_if_needed(left, prec, right_assoc, indent);
            let rhs = wrap_if_needed(right, prec, !right_assoc, indent);
            format!("{lhs} {} {rhs}", op.as_str())
        }
        ExExpr::Call { name, args } => {
            let rendered_args = args
                .iter()
                .map(|a| emit_expr_indented(a, indent))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{}({rendered_args})", name.as_str())
        }
        ExExpr::RemoteCall { module, name, args } => {
            let rendered_args = args
                .iter()
                .map(|a| emit_expr_indented(a, indent))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{}.{}({rendered_args})", module.as_str(), name.as_str())
        }
        ExExpr::Pipe { left, right } => {
            let lhs = emit_expr_indented(left, indent);
            let rhs = wrap_if_needed(right, PREC_PIPE + 1, false, indent);
            format!("{lhs} |> {rhs}")
        }
        ExExpr::Case { subject, clauses } => {
            let ind = indent_str(indent);
            let mut out = format!("case {} do\n", emit_expr_indented(subject, indent));
            for clause in clauses {
                out.push_str(&emit_match_clause(clause, indent + 1));
                out.push('\n');
            }
            out.push_str(&ind);
            out.push_str("end");
            out
        }
        ExExpr::Cond { clauses } => {
            let ind = indent_str(indent);
            let clause_ind = indent_str(indent + 1);
            let body_ind = indent + 2;
            let body_prefix = indent_str(body_ind);
            let mut out = String::from("cond do\n");
            for clause in clauses {
                let cond_str = emit_expr_indented(&clause.condition, indent + 1);
                let body_str = emit_expr_indented(&clause.body, body_ind);
                out.push_str(&format!(
                    "{clause_ind}{cond_str} ->\n{body_prefix}{body_str}\n"
                ));
            }
            out.push_str(&ind);
            out.push_str("end");
            out
        }
        ExExpr::With {
            clauses,
            body,
            else_clauses,
        } => {
            let ind = indent_str(indent);
            let mut out = String::from("with ");
            let cont_pad = " ".repeat(indent * 2 + 5);
            for (idx, clause) in clauses.iter().enumerate() {
                if idx > 0 {
                    out.push_str(",\n");
                    out.push_str(&cont_pad);
                }
                out.push_str(&emit_pattern(&clause.pattern));
                out.push_str(" <- ");
                out.push_str(&emit_expr_indented(&clause.expr, indent));
            }
            out.push_str(" do\n");
            out.push_str(&indent_str(indent + 1));
            out.push_str(&emit_expr_indented(body, indent + 1));
            out.push('\n');
            if !else_clauses.is_empty() {
                out.push_str(&ind);
                out.push_str("else\n");
                for clause in else_clauses {
                    out.push_str(&emit_match_clause(clause, indent + 1));
                    out.push('\n');
                }
            }
            out.push_str(&ind);
            out.push_str("end");
            out
        }
        ExExpr::If {
            cond,
            then_branch,
            else_branch,
        } => {
            let ind = indent_str(indent);
            let body_ind = indent + 1;
            let body_prefix = indent_str(body_ind);
            let mut out = format!("if {} do\n", emit_expr_indented(cond, indent));
            out.push_str(&body_prefix);
            out.push_str(&emit_expr_indented(then_branch, body_ind));
            out.push('\n');
            if let Some(else_expr) = else_branch {
                out.push_str(&ind);
                out.push_str("else\n");
                out.push_str(&body_prefix);
                out.push_str(&emit_expr_indented(else_expr, body_ind));
                out.push('\n');
            }
            out.push_str(&ind);
            out.push_str("end");
            out
        }
        ExExpr::Fn { clauses } => {
            if clauses.len() == 1 {
                let clause = &clauses[0];
                let body = emit_expr_indented(&clause.body, indent);
                if !body.contains('\n') {
                    let params = clause
                        .params
                        .iter()
                        .map(emit_pattern)
                        .collect::<Vec<_>>()
                        .join(", ");
                    let guard = match &clause.guard {
                        Some(g) => format!(" when {}", emit_expr_indented(g, indent)),
                        None => String::new(),
                    };
                    return format!("fn {params}{guard} -> {body} end");
                }
            }
            let ind = indent_str(indent);
            let mut out = String::from("fn\n");
            for clause in clauses {
                out.push_str(&emit_fn_clause_multiline(clause, indent + 1));
                out.push('\n');
            }
            out.push_str(&ind);
            out.push_str("end");
            out
        }
        ExExpr::Block(exprs) => match exprs.as_slice() {
            [] => "nil".to_string(),
            [single] => emit_expr_indented(single, indent),
            many => {
                let sep = format!("\n{}", indent_str(indent));
                many.iter()
                    .map(|e| emit_expr_indented(e, indent))
                    .collect::<Vec<_>>()
                    .join(&sep)
            }
        },
        ExExpr::Access { target, key } => {
            let lhs = wrap_if_needed(target, PREC_ATOM, false, indent);
            let rhs = emit_expr_indented(key, indent);
            format!("{lhs}[{rhs}]")
        }
        ExExpr::ModuleAttr { name, value } => match value {
            None => format!("@{}", name.as_str()),
            Some(v) => format!("@{} {}", name.as_str(), emit_expr_indented(v, indent)),
        },
        ExExpr::Raise { message } => {
            format!("raise {}", emit_expr_indented(message, indent))
        }
    }
}

/// Emits an Elixir expression as source text.
#[must_use]
pub fn emit_expr(expr: &ExExpr) -> String {
    emit_expr_indented(expr, 0)
}

/// Emits an Elixir function or macro definition with trailing newline.
#[must_use]
pub fn emit_function(f: &ExFunction) -> String {
    let mut out = String::new();
    if let Some(doc) = &f.doc {
        out.push_str(&format!("@doc \"{}\"\n", escape_elixir_string(doc)));
    }
    if let Some(spec) = &f.spec {
        let clean_spec = sanitize_single_line(spec);
        out.push_str(&format!("@spec {clean_spec}\n"));
    }
    let params = f
        .params
        .iter()
        .map(emit_pattern)
        .collect::<Vec<_>>()
        .join(", ");
    let guard = match &f.guard {
        Some(g) => format!(" when {}", emit_expr(g)),
        None => String::new(),
    };
    out.push_str(&format!(
        "{} {}({params}){guard} do\n",
        f.kind.as_str(),
        f.name.as_str()
    ));
    let body = emit_expr_indented(&f.body, 1);
    out.push_str(INDENT_UNIT);
    out.push_str(&body);
    out.push_str("\nend\n");
    out
}

fn emit_directive(d: &ExDirective) -> String {
    match &d.opts {
        Some(opts) => {
            let clean_opts = sanitize_single_line(opts);
            if clean_opts.is_empty() {
                format!("{} {}", d.kind.as_str(), d.module.as_str())
            } else {
                format!("{} {}, {clean_opts}", d.kind.as_str(), d.module.as_str())
            }
        }
        None => format!("{} {}", d.kind.as_str(), d.module.as_str()),
    }
}

fn emit_defstruct(fields: &[ExStructField]) -> String {
    if fields.is_empty() {
        return "defstruct []".to_string();
    }
    let items = fields
        .iter()
        .map(|f| match &f.default {
            Some(expr) => format!("{}: {}", f.name.as_str(), emit_expr_indented(expr, 1)),
            None => emit_literal(&ExLiteral::Atom(f.name.as_str().to_string())),
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("defstruct [{items}]")
}

/// Emits an Elixir module definition (`defmodule ... end`) with trailing newline.
#[must_use]
pub fn emit_module(m: &ExModule) -> String {
    let mut sections: Vec<String> = Vec::new();

    if let Some(moduledoc) = &m.moduledoc {
        sections.push(format!(
            "@moduledoc \"{}\"",
            escape_elixir_string(moduledoc)
        ));
    }

    if !m.directives.is_empty() {
        let lines = m
            .directives
            .iter()
            .map(emit_directive)
            .collect::<Vec<_>>()
            .join("\n");
        sections.push(lines);
    }

    if let Some(fields) = &m.struct_def {
        sections.push(emit_defstruct(fields));
    }

    if !m.attributes.is_empty() {
        let lines = m
            .attributes
            .iter()
            .map(|(name, value)| format!("@{} {}", name.as_str(), emit_expr_indented(value, 1)))
            .collect::<Vec<_>>()
            .join("\n");
        sections.push(lines);
    }

    for func in &m.functions {
        sections.push(emit_function(func).trim_end().to_string());
    }

    let mut out = format!("defmodule {} do\n", m.name.as_str());
    for (idx, section) in sections.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(&indent_block(section, 1));
        out.push('\n');
    }
    out.push_str("end\n");
    out
}

/// Emits an entire Elixir program containing zero or more modules.
#[must_use]
pub fn emit_program(p: &ExProgram) -> String {
    p.modules
        .iter()
        .map(emit_module)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_strings_and_control_chars() {
        assert_eq!(
            escape_elixir_string("a\\b\"c#{d}\ne\rf\tg\x00\x1f\x7f#x"),
            "a\\\\b\\\"c\\#{d}\\ne\\rf\\tg\\u{0000}\\u{001F}\\u{007F}#x"
        );
    }

    #[test]
    fn escape_quoted_handles_quotes_interpolation_and_controls() {
        assert_eq!(
            escape_quoted("#{x}\n\r\t\0\"'\\\x07\x1b\x1f\x7f#", '"'),
            "\\#{x}\\n\\r\\t\\u{0000}\\\"'\\\\\\u{0007}\\u{001B}\\u{001F}\\u{007F}#"
        );
        assert_eq!(
            escape_quoted("#{y}\n\r\t\0\"'\\\x08\x1f\x7f#z", '\''),
            "\\#{y}\\n\\r\\t\\u{0000}\"\\'\\\\\\u{0008}\\u{001F}\\u{007F}#z"
        );
    }

    #[test]
    fn emits_literals() {
        assert_eq!(emit_literal(&ExLiteral::Integer(-42)), "-42");
        assert_eq!(emit_literal(&ExLiteral::Float("3.14".into())), "3.14");
        assert_eq!(emit_literal(&ExLiteral::String("hi\n".into())), "\"hi\\n\"");
        assert_eq!(emit_literal(&ExLiteral::Atom("ok".into())), ":ok");
        assert_eq!(emit_literal(&ExLiteral::Atom("valid?".into())), ":valid?");
        assert_eq!(
            emit_literal(&ExLiteral::Atom("has space".into())),
            ":\"has space\""
        );
        assert_eq!(emit_literal(&ExLiteral::Bool(true)), "true");
        assert_eq!(emit_literal(&ExLiteral::Bool(false)), "false");
        assert_eq!(emit_literal(&ExLiteral::Nil), "nil");
        assert_eq!(emit_literal(&ExLiteral::Charlist("a'b".into())), "'a\\'b'");
        assert_eq!(
            emit_literal(&ExLiteral::Sigil {
                sigil: 'r',
                body: "\\d+".into(),
                modifiers: "i".into(),
            }),
            "~r/\\d+/i"
        );
    }

    #[test]
    fn emits_patterns() {
        assert_eq!(emit_pattern(&ExPattern::Var("x".into())), "x");
        assert_eq!(emit_pattern(&ExPattern::Wildcard), "_");
        assert_eq!(emit_pattern(&ExPattern::Pin("id".into())), "^id");
        assert_eq!(
            emit_pattern(&ExPattern::Tuple(vec![
                ExPattern::Lit(ExLiteral::Atom("ok".into())),
                ExPattern::Var("val".into()),
            ])),
            "{:ok, val}"
        );
        assert_eq!(
            emit_pattern(&ExPattern::List(
                vec![ExPattern::Var("h".into())],
                Some(Box::new(ExPattern::Var("t".into()))),
            )),
            "[h | t]"
        );
        assert_eq!(
            emit_pattern(&ExPattern::Map(vec![(
                ExLiteral::Atom("k".into()),
                ExPattern::Var("v".into()),
            )])),
            "%{:k => v}"
        );
        assert_eq!(
            emit_pattern(&ExPattern::Struct {
                module: ModuleName("User".into()),
                fields: vec![(Ident("id".into()), ExPattern::Var("id".into()))],
            }),
            "%User{id: id}"
        );
    }

    #[test]
    fn emits_expr_precedence_and_control_flow() {
        let arith = ExExpr::Binary {
            op: BinaryOp::Mul,
            left: Box::new(ExExpr::Binary {
                op: BinaryOp::Add,
                left: Box::new(ExExpr::Lit(ExLiteral::Integer(1))),
                right: Box::new(ExExpr::Lit(ExLiteral::Integer(2))),
            }),
            right: Box::new(ExExpr::Lit(ExLiteral::Integer(3))),
        };
        assert_eq!(emit_expr(&arith), "(1 + 2) * 3");

        let double_neg = ExExpr::Unary {
            op: UnaryOp::Neg,
            expr: Box::new(ExExpr::Unary {
                op: UnaryOp::Neg,
                expr: Box::new(ExExpr::Var("x".into())),
            }),
        };
        assert_eq!(emit_expr(&double_neg), "-(-x)");

        let pipe = ExExpr::Pipe {
            left: Box::new(ExExpr::Var("data".into())),
            right: Box::new(ExExpr::RemoteCall {
                module: ModuleName("Enum".into()),
                name: Ident("count".into()),
                args: vec![],
            }),
        };
        assert_eq!(emit_expr(&pipe), "data |> Enum.count()");

        let case_expr = ExExpr::Case {
            subject: Box::new(ExExpr::Var("res".into())),
            clauses: vec![MatchClause {
                pattern: ExPattern::Tuple(vec![
                    ExPattern::Lit(ExLiteral::Atom("ok".into())),
                    ExPattern::Var("v".into()),
                ]),
                guard: Some(ExExpr::Binary {
                    op: BinaryOp::Gt,
                    left: Box::new(ExExpr::Var("v".into())),
                    right: Box::new(ExExpr::Lit(ExLiteral::Integer(0))),
                }),
                body: ExExpr::Var("v".into()),
            }],
        };
        assert_eq!(
            emit_expr(&case_expr),
            "case res do\n  {:ok, v} when v > 0 ->\n    v\nend"
        );
    }

    #[test]
    fn emits_module_and_program() {
        let module = ExModule {
            name: ModuleName("Demo.Math".into()),
            moduledoc: Some("Math helpers".into()),
            directives: vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("Demo.Types".into()),
                opts: None,
            }],
            struct_def: Some(vec![ExStructField {
                name: Ident("value".into()),
                default: Some(ExExpr::Lit(ExLiteral::Integer(0))),
            }]),
            attributes: vec![(Ident("version".into()), ExExpr::Lit(ExLiteral::Integer(1)))],
            functions: vec![ExFunction {
                kind: DefKind::Def,
                name: Ident("add".into()),
                params: vec![ExPattern::Var("a".into()), ExPattern::Var("b".into())],
                guard: None,
                body: ExExpr::Binary {
                    op: BinaryOp::Add,
                    left: Box::new(ExExpr::Var("a".into())),
                    right: Box::new(ExExpr::Var("b".into())),
                },
                doc: Some("Adds two numbers.".into()),
                spec: Some("add(number(), number()) :: number()".into()),
            }],
        };
        let emitted = emit_program(&ExProgram {
            modules: vec![module],
        });
        assert!(emitted.starts_with("defmodule Demo.Math do\n"));
        assert!(emitted.contains("  @moduledoc \"Math helpers\"\n"));
        assert!(emitted.contains("  alias Demo.Types\n"));
        assert!(emitted.contains("  defstruct [value: 0]\n"));
        assert!(emitted.contains("  @version 1\n"));
        assert!(emitted.contains("  @doc \"Adds two numbers.\"\n"));
        assert!(emitted.contains("  @spec add(number(), number()) :: number()\n"));
        assert!(emitted.contains("  def add(a, b) do\n    a + b\n  end\n"));
        assert!(emitted.ends_with("end\n"));
    }

    #[test]
    fn prevents_sigil_delimiter_escape_interpolation_and_modifier_injection() {
        // Trailing unescaped backslash must not escape the closing delimiter.
        assert_eq!(
            emit_literal(&ExLiteral::Sigil {
                sigil: 's',
                body: "foo\\".into(),
                modifiers: String::new(),
            }),
            "~s/foo\\\\/"
        );

        // Even number of trailing backslashes stays as-is.
        assert_eq!(
            emit_literal(&ExLiteral::Sigil {
                sigil: 's',
                body: "foo\\\\".into(),
                modifiers: String::new(),
            }),
            "~s/foo\\\\/"
        );

        // Fallback delimiter path: `\/` must NOT become `\\/` (early close),
        // while `\\/` must become `\\\/` (keep slash escaped), and trailing `\`
        // must be escaped.
        let body = "/|\"()[]{}<>\\/keep\\\\/end\\";
        assert_eq!(
            emit_literal(&ExLiteral::Sigil {
                sigil: 's',
                body: body.into(),
                modifiers: String::new(),
            }),
            "~s/\\/|\"()[]{}<>\\/keep\\\\\\/end\\\\/"
        );

        // Lowercase sigils escape unescaped `#{` interpolation; uppercase do not.
        assert_eq!(
            emit_literal(&ExLiteral::Sigil {
                sigil: 's',
                body: "#{System.cmd(\"id\", [])}".into(),
                modifiers: String::new(),
            }),
            "~s/\\#{System.cmd(\"id\", [])}/"
        );
        assert_eq!(
            emit_literal(&ExLiteral::Sigil {
                sigil: 's',
                body: "\\#{already} \\\\#{even}".into(),
                modifiers: String::new(),
            }),
            "~s/\\#{already} \\\\\\#{even}/"
        );
        assert_eq!(
            emit_literal(&ExLiteral::Sigil {
                sigil: 'S',
                body: "#{literal}".into(),
                modifiers: String::new(),
            }),
            "~S/#{literal}/"
        );

        // Non-alphabetic characters are stripped from sigil modifiers.
        assert_eq!(
            emit_literal(&ExLiteral::Sigil {
                sigil: 'r',
                body: "abc".into(),
                modifiers: "i; System.cmd(\"id\", [])\n".into(),
            }),
            "~r/abc/iSystemcmdid"
        );
    }

    #[test]
    fn sanitizes_spec_and_directive_opts_newlines_and_escapes_docs() {
        let module = ExModule {
            name: ModuleName("Safe.Mod".into()),
            moduledoc: Some("line1\n\"#{evil}\"".into()),
            directives: vec![ExDirective {
                kind: DirectiveKind::Alias,
                module: ModuleName("Other".into()),
                opts: Some("as: O\nSystem.cmd(\"id\", [])\r\0".into()),
            }],
            struct_def: None,
            attributes: vec![],
            functions: vec![ExFunction {
                kind: DefKind::Def,
                name: Ident("f".into()),
                params: vec![],
                guard: None,
                body: ExExpr::Lit(ExLiteral::Atom("ok".into())),
                doc: Some("doc \"#{evil}\"".into()),
                spec: Some("f() :: :ok\n@after_compile Evil\r\0".into()),
            }],
        };
        let emitted = emit_module(&module);
        assert!(emitted.contains("  @moduledoc \"line1\\n\\\"\\#{evil}\\\"\"\n"));
        assert!(emitted.contains("  alias Other, as: O System.cmd(\"id\", [])\n"));
        assert!(emitted.contains("  @doc \"doc \\\"\\#{evil}\\\"\"\n"));
        assert!(emitted.contains("  @spec f() :: :ok @after_compile Evil\n"));
        assert!(!emitted.contains('\0'));
        assert!(!emitted.contains('\r'));
    }

    #[test]
    fn escapes_atoms_and_charlists_with_special_chars() {
        assert_eq!(
            emit_literal(&ExLiteral::Atom("evil\"#{System.cmd(\"id\", [])}\n".into())),
            ":\"evil\\\"\\#{System.cmd(\\\"id\\\", [])}\\n\""
        );
        assert_eq!(
            emit_literal(&ExLiteral::Charlist("it's #{x}\n\\".into())),
            "'it\\'s \\#{x}\\n\\\\'"
        );
    }
}
