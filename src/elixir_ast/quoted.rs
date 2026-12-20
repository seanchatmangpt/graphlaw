//! Deterministic bidirectional Elixir 3-tuple quoted-AST JSON projection.
//!
//! Every projected node uses the lossless 3-tuple JSON shape
//! `{"form": "<name>", "meta": [...], "args": [...]}` mirroring Elixir's
//! quoted AST `{form, meta, args}`.

use super::ast::{
    BinaryOp, CondClause, DefKind, DirectiveKind, ExDirective, ExExpr, ExFunction, ExLiteral,
    ExModule, ExPattern, ExProgram, ExStructField, FnClause, Ident, MAX_EX_AST_DEPTH, MAX_EX_NODES,
    MatchClause, ModuleName, UnaryOp, WithClause,
};
use super::refusals::{ExAstError, RefusalCode, refusal_arm};
use serde_json::{Value, json};

/// Converts an [`ExExpr`] into its deterministic 3-tuple quoted-AST JSON value.
#[must_use]
pub fn expr_to_quoted_json(expr: &ExExpr) -> Value {
    match expr {
        ExExpr::Var(name) => tuple3("var", json!([]), vec![json!(name)]),
        ExExpr::Lit(lit) => tuple3("lit", json!([]), vec![literal_to_json(lit)]),
        ExExpr::Alias(module) => tuple3("__aliases__", json!([]), vec![json!(module.as_str())]),
        ExExpr::Tuple(elems) => tuple3(
            "{}",
            json!([]),
            elems.iter().map(expr_to_quoted_json).collect(),
        ),
        ExExpr::List(elems, tail) => {
            let items: Vec<Value> = elems.iter().map(expr_to_quoted_json).collect();
            let tail_val = opt_expr_to_json(tail.as_deref());
            tuple3("[]", json!([]), vec![Value::Array(items), tail_val])
        }
        ExExpr::Map(entries) => {
            let pairs = entries
                .iter()
                .map(|(k, v)| json!([expr_to_quoted_json(k), expr_to_quoted_json(v)]))
                .collect();
            tuple3("%{}", json!([]), pairs)
        }
        ExExpr::Keyword(entries) => {
            let pairs = entries
                .iter()
                .map(|(k, v)| json!([k.as_str(), expr_to_quoted_json(v)]))
                .collect();
            tuple3("keyword", json!([]), pairs)
        }
        ExExpr::Struct { module, fields } => {
            let pairs: Vec<Value> = fields
                .iter()
                .map(|(k, v)| json!([k.as_str(), expr_to_quoted_json(v)]))
                .collect();
            tuple3(
                "%",
                json!([]),
                vec![json!(module.as_str()), Value::Array(pairs)],
            )
        }
        ExExpr::Unary { op, expr } => tuple3(
            "unary",
            json!([op.as_str()]),
            vec![expr_to_quoted_json(expr)],
        ),
        ExExpr::Binary { op, left, right } => tuple3(
            "binary",
            json!([op.as_str()]),
            vec![expr_to_quoted_json(left), expr_to_quoted_json(right)],
        ),
        ExExpr::Call { name, args } => tuple3(
            "call",
            json!([name.as_str()]),
            args.iter().map(expr_to_quoted_json).collect(),
        ),
        ExExpr::RemoteCall { module, name, args } => tuple3(
            ".",
            json!([module.as_str(), name.as_str()]),
            args.iter().map(expr_to_quoted_json).collect(),
        ),
        ExExpr::Pipe { left, right } => tuple3(
            "|>",
            json!([]),
            vec![expr_to_quoted_json(left), expr_to_quoted_json(right)],
        ),
        ExExpr::Case { subject, clauses } => {
            let clause_vals: Vec<Value> = clauses.iter().map(match_clause_to_json).collect();
            tuple3(
                "case",
                json!([]),
                vec![expr_to_quoted_json(subject), Value::Array(clause_vals)],
            )
        }
        ExExpr::Cond { clauses } => tuple3(
            "cond",
            json!([]),
            clauses.iter().map(cond_clause_to_json).collect(),
        ),
        ExExpr::With {
            clauses,
            body,
            else_clauses,
        } => {
            let clause_vals: Vec<Value> = clauses.iter().map(with_clause_to_json).collect();
            let else_vals: Vec<Value> = else_clauses.iter().map(match_clause_to_json).collect();
            tuple3(
                "with",
                json!([]),
                vec![
                    Value::Array(clause_vals),
                    expr_to_quoted_json(body),
                    Value::Array(else_vals),
                ],
            )
        }
        ExExpr::If {
            cond,
            then_branch,
            else_branch,
        } => tuple3(
            "if",
            json!([]),
            vec![
                expr_to_quoted_json(cond),
                expr_to_quoted_json(then_branch),
                opt_expr_to_json(else_branch.as_deref()),
            ],
        ),
        ExExpr::Fn { clauses } => tuple3(
            "fn",
            json!([]),
            clauses.iter().map(fn_clause_to_json).collect(),
        ),
        ExExpr::Block(exprs) => tuple3(
            "__block__",
            json!([]),
            exprs.iter().map(expr_to_quoted_json).collect(),
        ),
        ExExpr::Access { target, key } => tuple3(
            "access",
            json!([]),
            vec![expr_to_quoted_json(target), expr_to_quoted_json(key)],
        ),
        ExExpr::ModuleAttr { name, value } => tuple3(
            "@",
            json!([]),
            vec![json!(name.as_str()), opt_expr_to_json(value.as_deref())],
        ),
        ExExpr::Raise { message } => tuple3("raise", json!([]), vec![expr_to_quoted_json(message)]),
    }
}

/// Decodes a 3-tuple quoted-AST JSON value into an [`ExExpr`].
///
/// Enforces strict JSON type checks, [`MAX_EX_AST_DEPTH`], and [`MAX_EX_NODES`].
/// Rejects malformed 3-tuples with [`RefusalCode::MalformedAst`] and unknown
/// forms with [`RefusalCode::UnsupportedNode`].
pub fn quoted_json_to_expr(v: &Value) -> Result<ExExpr, ExAstError> {
    check_json_depth(v, MAX_EX_AST_DEPTH)?;
    let mut dec = Decoder::new();
    dec.decode_expr(v, 0)
}

/// Converts an [`ExModule`] into its deterministic `defmodule` 3-tuple JSON value.
#[must_use]
pub fn module_to_quoted_json(m: &ExModule) -> Value {
    let directives: Vec<Value> = m.directives.iter().map(directive_to_json).collect();
    let struct_def = match &m.struct_def {
        Some(fields) => Value::Array(fields.iter().map(struct_field_to_json).collect()),
        None => Value::Null,
    };
    let attributes: Vec<Value> = m
        .attributes
        .iter()
        .map(|(k, v)| json!([k.as_str(), expr_to_quoted_json(v)]))
        .collect();
    let functions: Vec<Value> = m.functions.iter().map(function_to_json).collect();

    tuple3(
        "defmodule",
        json!([]),
        vec![
            json!(m.name.as_str()),
            opt_str_to_json(m.moduledoc.as_deref()),
            Value::Array(directives),
            struct_def,
            Value::Array(attributes),
            Value::Array(functions),
        ],
    )
}

/// Converts an [`ExProgram`] into its deterministic `__program__` 3-tuple JSON value.
#[must_use]
pub fn program_to_quoted_json(p: &ExProgram) -> Value {
    tuple3(
        "__program__",
        json!([]),
        p.modules.iter().map(module_to_quoted_json).collect(),
    )
}

/// Decodes a `__program__` 3-tuple quoted-AST JSON value into an [`ExProgram`].
///
/// Enforces strict JSON type checks, [`MAX_EX_AST_DEPTH`], and [`MAX_EX_NODES`].
/// Rejects malformed 3-tuples with [`RefusalCode::MalformedAst`] and unknown
/// forms with [`RefusalCode::UnsupportedNode`].
pub fn quoted_json_to_program(v: &Value) -> Result<ExProgram, ExAstError> {
    check_json_depth(v, MAX_EX_AST_DEPTH)?;
    let mut dec = Decoder::new();
    dec.decode_program(v, 0)
}

/// Iteratively checks AST tuple nesting depth without growing the call stack.
fn check_json_depth(root: &Value, max_depth: usize) -> Result<(), ExAstError> {
    let mut stack: Vec<(&Value, usize)> = vec![(root, 0)];
    while let Some((val, depth)) = stack.pop() {
        match val {
            Value::Object(map) => {
                if depth > max_depth {
                    return Err(ExAstError::new(
                        RefusalCode::NestingDepth,
                        refusal_arm::NESTING_DEPTH,
                        "quoted_json",
                        format!("quoted AST nesting depth {depth} exceeds limit {max_depth}"),
                    ));
                }
                if let Some(args) = map.get("args") {
                    stack.push((args, depth + 1));
                }
            }
            Value::Array(items) => {
                for item in items {
                    stack.push((item, depth));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn tuple3(form: &str, meta: Value, args: Vec<Value>) -> Value {
    json!({
        "form": form,
        "meta": meta,
        "args": args,
    })
}

fn opt_expr_to_json(expr: Option<&ExExpr>) -> Value {
    match expr {
        Some(e) => expr_to_quoted_json(e),
        None => Value::Null,
    }
}

fn opt_str_to_json(s: Option<&str>) -> Value {
    match s {
        Some(text) => json!(text),
        None => Value::Null,
    }
}

fn literal_to_json(lit: &ExLiteral) -> Value {
    match lit {
        ExLiteral::Integer(i) => tuple3("lit_integer", json!([]), vec![json!(i)]),
        ExLiteral::Float(f) => tuple3("lit_float", json!([]), vec![json!(f)]),
        ExLiteral::String(s) => tuple3("lit_string", json!([]), vec![json!(s)]),
        ExLiteral::Atom(a) => tuple3("lit_atom", json!([]), vec![json!(a)]),
        ExLiteral::Bool(b) => tuple3("lit_bool", json!([]), vec![json!(b)]),
        ExLiteral::Nil => tuple3("lit_nil", json!([]), vec![]),
        ExLiteral::Charlist(c) => tuple3("lit_charlist", json!([]), vec![json!(c)]),
        ExLiteral::Sigil {
            sigil,
            body,
            modifiers,
        } => tuple3(
            "lit_sigil",
            json!([]),
            vec![json!(sigil.to_string()), json!(body), json!(modifiers)],
        ),
    }
}

fn pattern_to_json(pat: &ExPattern) -> Value {
    match pat {
        ExPattern::Var(name) => tuple3("pat_var", json!([]), vec![json!(name)]),
        ExPattern::Wildcard => tuple3("pat_wildcard", json!([]), vec![]),
        ExPattern::Lit(lit) => tuple3("pat_lit", json!([]), vec![literal_to_json(lit)]),
        ExPattern::Tuple(elems) => tuple3(
            "pat_tuple",
            json!([]),
            elems.iter().map(pattern_to_json).collect(),
        ),
        ExPattern::List(elems, tail) => {
            let items: Vec<Value> = elems.iter().map(pattern_to_json).collect();
            let tail_val = match tail {
                Some(t) => pattern_to_json(t),
                None => Value::Null,
            };
            tuple3("pat_list", json!([]), vec![Value::Array(items), tail_val])
        }
        ExPattern::Map(entries) => {
            let pairs = entries
                .iter()
                .map(|(k, v)| json!([literal_to_json(k), pattern_to_json(v)]))
                .collect();
            tuple3("pat_map", json!([]), pairs)
        }
        ExPattern::Pin(name) => tuple3("pat_pin", json!([]), vec![json!(name)]),
        ExPattern::Match(left, right) => tuple3(
            "pat_match",
            json!([]),
            vec![pattern_to_json(left), pattern_to_json(right)],
        ),
        ExPattern::Struct { module, fields } => {
            let pairs: Vec<Value> = fields
                .iter()
                .map(|(k, v)| json!([k.as_str(), pattern_to_json(v)]))
                .collect();
            tuple3(
                "pat_struct",
                json!([]),
                vec![json!(module.as_str()), Value::Array(pairs)],
            )
        }
    }
}

fn match_clause_to_json(c: &MatchClause) -> Value {
    tuple3(
        "match_clause",
        json!([]),
        vec![
            pattern_to_json(&c.pattern),
            opt_expr_to_json(c.guard.as_ref()),
            expr_to_quoted_json(&c.body),
        ],
    )
}

fn cond_clause_to_json(c: &CondClause) -> Value {
    tuple3(
        "cond_clause",
        json!([]),
        vec![
            expr_to_quoted_json(&c.condition),
            expr_to_quoted_json(&c.body),
        ],
    )
}

fn with_clause_to_json(c: &WithClause) -> Value {
    tuple3(
        "with_clause",
        json!([]),
        vec![pattern_to_json(&c.pattern), expr_to_quoted_json(&c.expr)],
    )
}

fn fn_clause_to_json(c: &FnClause) -> Value {
    let params: Vec<Value> = c.params.iter().map(pattern_to_json).collect();
    tuple3(
        "fn_clause",
        json!([]),
        vec![
            Value::Array(params),
            opt_expr_to_json(c.guard.as_ref()),
            expr_to_quoted_json(&c.body),
        ],
    )
}

fn directive_to_json(d: &ExDirective) -> Value {
    tuple3(
        "directive",
        json!([]),
        vec![
            json!(d.kind.as_str()),
            json!(d.module.as_str()),
            opt_str_to_json(d.opts.as_deref()),
        ],
    )
}

fn struct_field_to_json(f: &ExStructField) -> Value {
    tuple3(
        "struct_field",
        json!([]),
        vec![json!(f.name.as_str()), opt_expr_to_json(f.default.as_ref())],
    )
}

fn function_to_json(f: &ExFunction) -> Value {
    let params: Vec<Value> = f.params.iter().map(pattern_to_json).collect();
    tuple3(
        f.kind.as_str(),
        json!([]),
        vec![
            json!(f.name.as_str()),
            Value::Array(params),
            opt_expr_to_json(f.guard.as_ref()),
            expr_to_quoted_json(&f.body),
            opt_str_to_json(f.doc.as_deref()),
            opt_str_to_json(f.spec.as_deref()),
        ],
    )
}

struct Decoder {
    nodes: usize,
}

impl Decoder {
    fn new() -> Self {
        Self { nodes: 0 }
    }

    fn enter(&mut self, depth: usize, node: &str) -> Result<(), ExAstError> {
        if depth > MAX_EX_AST_DEPTH {
            return Err(ExAstError::new(
                RefusalCode::NestingDepth,
                refusal_arm::NESTING_DEPTH,
                node,
                format!("quoted AST nesting depth {depth} exceeds limit {MAX_EX_AST_DEPTH}"),
            ));
        }
        self.nodes = self.nodes.saturating_add(1);
        if self.nodes > MAX_EX_NODES {
            return Err(ExAstError::new(
                RefusalCode::NodeLimit,
                refusal_arm::NODE_LIMIT,
                node,
                format!("quoted AST node count exceeds limit {MAX_EX_NODES}"),
            ));
        }
        Ok(())
    }

    fn expect_tuple3<'a>(
        &self,
        v: &'a Value,
        ctx: &str,
    ) -> Result<(&'a str, &'a [Value], &'a [Value]), ExAstError> {
        let obj = v.as_object().ok_or_else(|| {
            malformed(ctx, "expected JSON object representing 3-tuple quoted node")
        })?;
        let form = obj
            .get("form")
            .and_then(Value::as_str)
            .ok_or_else(|| malformed(ctx, "missing or non-string \"form\" field"))?;
        let meta = obj
            .get("meta")
            .and_then(Value::as_array)
            .ok_or_else(|| malformed(form, "missing or non-array \"meta\" field"))?;
        let args = obj
            .get("args")
            .and_then(Value::as_array)
            .ok_or_else(|| malformed(form, "missing or non-array \"args\" field"))?;
        Ok((form, meta.as_slice(), args.as_slice()))
    }

    fn expect_exact_len(vals: &[Value], expected: usize, ctx: &str) -> Result<(), ExAstError> {
        if vals.len() != expected {
            return Err(malformed(
                ctx,
                format!("expected {expected} elements, got {}", vals.len()),
            ));
        }
        Ok(())
    }

    fn expect_str<'a>(v: &'a Value, ctx: &str) -> Result<&'a str, ExAstError> {
        v.as_str()
            .ok_or_else(|| malformed(ctx, "expected JSON string"))
    }

    fn expect_opt_str(v: &Value, ctx: &str) -> Result<Option<String>, ExAstError> {
        match v {
            Value::Null => Ok(None),
            Value::String(s) => Ok(Some(s.clone())),
            _ => Err(malformed(ctx, "expected JSON string or null")),
        }
    }

    fn expect_array<'a>(v: &'a Value, ctx: &str) -> Result<&'a [Value], ExAstError> {
        v.as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| malformed(ctx, "expected JSON array"))
    }

    fn capped_vec<T>(&self, requested: usize) -> Vec<T> {
        Vec::with_capacity(requested.min(MAX_EX_NODES.saturating_sub(self.nodes)))
    }

    fn decode_program(&mut self, v: &Value, depth: usize) -> Result<ExProgram, ExAstError> {
        self.enter(depth, "__program__")?;
        let (form, meta, args) = self.expect_tuple3(v, "__program__")?;
        if form != "__program__" {
            return Err(unsupported(form, "expected \"__program__\" root form"));
        }
        Self::expect_exact_len(meta, 0, form)?;
        let mut modules = self.capped_vec(args.len());
        for m in args {
            modules.push(self.decode_module(m, depth + 1)?);
        }
        Ok(ExProgram { modules })
    }

    fn decode_module(&mut self, v: &Value, depth: usize) -> Result<ExModule, ExAstError> {
        self.enter(depth, "defmodule")?;
        let (form, meta, args) = self.expect_tuple3(v, "defmodule")?;
        if form != "defmodule" {
            return Err(unsupported(form, "expected \"defmodule\" form"));
        }
        Self::expect_exact_len(meta, 0, form)?;
        Self::expect_exact_len(args, 6, form)?;

        let name = ModuleName(Self::expect_str(&args[0], "defmodule.name")?.to_owned());
        let moduledoc = Self::expect_opt_str(&args[1], "defmodule.moduledoc")?;

        let raw_directives = Self::expect_array(&args[2], "defmodule.directives")?;
        let mut directives = self.capped_vec(raw_directives.len());
        for d in raw_directives {
            directives.push(self.decode_directive(d, depth + 1)?);
        }

        let struct_def = match &args[3] {
            Value::Null => None,
            Value::Array(items) => {
                let mut fields = self.capped_vec(items.len());
                for f in items {
                    fields.push(self.decode_struct_field(f, depth + 1)?);
                }
                Some(fields)
            }
            _ => {
                return Err(malformed(
                    "defmodule.struct_def",
                    "expected array or null for struct_def",
                ));
            }
        };

        let raw_attrs = Self::expect_array(&args[4], "defmodule.attributes")?;
        let mut attributes = self.capped_vec(raw_attrs.len());
        for pair in raw_attrs {
            let p = Self::expect_array(pair, "defmodule.attribute")?;
            Self::expect_exact_len(p, 2, "defmodule.attribute")?;
            let attr_name = Ident(Self::expect_str(&p[0], "defmodule.attribute.name")?.to_owned());
            let attr_val = self.decode_expr(&p[1], depth + 1)?;
            attributes.push((attr_name, attr_val));
        }

        let raw_fns = Self::expect_array(&args[5], "defmodule.functions")?;
        let mut functions = self.capped_vec(raw_fns.len());
        for f in raw_fns {
            functions.push(self.decode_function(f, depth + 1)?);
        }

        Ok(ExModule {
            name,
            moduledoc,
            directives,
            struct_def,
            attributes,
            functions,
        })
    }

    fn decode_directive(&mut self, v: &Value, depth: usize) -> Result<ExDirective, ExAstError> {
        self.enter(depth, "directive")?;
        let (form, meta, args) = self.expect_tuple3(v, "directive")?;
        if form != "directive" {
            return Err(unsupported(form, "expected \"directive\" form"));
        }
        Self::expect_exact_len(meta, 0, form)?;
        Self::expect_exact_len(args, 3, form)?;
        let kind_str = Self::expect_str(&args[0], "directive.kind")?;
        let kind = match kind_str {
            "alias" => DirectiveKind::Alias,
            "import" => DirectiveKind::Import,
            "require" => DirectiveKind::Require,
            "use" => DirectiveKind::Use,
            _ => {
                return Err(unsupported(
                    kind_str,
                    "unknown directive kind in quoted AST",
                ));
            }
        };
        let module = ModuleName(Self::expect_str(&args[1], "directive.module")?.to_owned());
        let opts = Self::expect_opt_str(&args[2], "directive.opts")?;
        Ok(ExDirective { kind, module, opts })
    }

    fn decode_struct_field(
        &mut self,
        v: &Value,
        depth: usize,
    ) -> Result<ExStructField, ExAstError> {
        self.enter(depth, "struct_field")?;
        let (form, meta, args) = self.expect_tuple3(v, "struct_field")?;
        if form != "struct_field" {
            return Err(unsupported(form, "expected \"struct_field\" form"));
        }
        Self::expect_exact_len(meta, 0, form)?;
        Self::expect_exact_len(args, 2, form)?;
        let name = Ident(Self::expect_str(&args[0], "struct_field.name")?.to_owned());
        let default = self.decode_opt_expr(&args[1], depth + 1)?;
        Ok(ExStructField { name, default })
    }

    fn decode_function(&mut self, v: &Value, depth: usize) -> Result<ExFunction, ExAstError> {
        self.enter(depth, "def")?;
        let (form, meta, args) = self.expect_tuple3(v, "def")?;
        let kind = match form {
            "def" => DefKind::Def,
            "defp" => DefKind::Defp,
            "defmacro" => DefKind::Defmacro,
            "defmacrop" => DefKind::Defmacrop,
            _ => return Err(unsupported(form, "unknown function definition form")),
        };
        Self::expect_exact_len(meta, 0, form)?;
        Self::expect_exact_len(args, 6, form)?;

        let name = Ident(Self::expect_str(&args[0], "def.name")?.to_owned());
        let raw_params = Self::expect_array(&args[1], "def.params")?;
        let mut params = self.capped_vec(raw_params.len());
        for p in raw_params {
            params.push(self.decode_pattern(p, depth + 1)?);
        }
        let guard = self.decode_opt_expr(&args[2], depth + 1)?;
        let body = self.decode_expr(&args[3], depth + 1)?;
        let doc = Self::expect_opt_str(&args[4], "def.doc")?;
        let spec = Self::expect_opt_str(&args[5], "def.spec")?;

        Ok(ExFunction {
            kind,
            name,
            params,
            guard,
            body,
            doc,
            spec,
        })
    }

    fn decode_opt_expr(&mut self, v: &Value, depth: usize) -> Result<Option<ExExpr>, ExAstError> {
        if v.is_null() {
            Ok(None)
        } else {
            self.decode_expr(v, depth).map(Some)
        }
    }

    fn decode_expr(&mut self, v: &Value, depth: usize) -> Result<ExExpr, ExAstError> {
        self.enter(depth, "expr")?;
        let (form, meta, args) = self.expect_tuple3(v, "expr")?;

        match form {
            "var" | "lit" | "__aliases__" | "{}" | "[]" | "@" | "raise" => {
                self.decode_expr_basic(form, meta, args, depth)
            }
            "%{}" | "keyword" | "%" | "unary" | "binary" | "|>" | "access" => {
                self.decode_expr_compound(form, meta, args, depth)
            }
            "call" | "." | "case" | "cond" | "with" | "if" | "fn" | "__block__" => {
                self.decode_expr_control(form, meta, args, depth)
            }
            _ => Err(unsupported(form, "unknown expression form in quoted AST")),
        }
    }

    fn decode_expr_basic(
        &mut self,
        form: &str,
        meta: &[Value],
        args: &[Value],
        depth: usize,
    ) -> Result<ExExpr, ExAstError> {
        match form {
            "var" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 1, form)?;
                Ok(ExExpr::Var(Self::expect_str(&args[0], form)?.to_owned()))
            }
            "lit" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 1, form)?;
                Ok(ExExpr::Lit(self.decode_literal(&args[0], depth + 1)?))
            }
            "__aliases__" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 1, form)?;
                Ok(ExExpr::Alias(ModuleName(
                    Self::expect_str(&args[0], form)?.to_owned(),
                )))
            }
            "{}" => {
                Self::expect_exact_len(meta, 0, form)?;
                let mut elems = self.capped_vec(args.len());
                for item in args {
                    elems.push(self.decode_expr(item, depth + 1)?);
                }
                Ok(ExExpr::Tuple(elems))
            }
            "[]" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 2, form)?;
                let raw_items = Self::expect_array(&args[0], form)?;
                let mut elems = self.capped_vec(raw_items.len());
                for item in raw_items {
                    elems.push(self.decode_expr(item, depth + 1)?);
                }
                let tail = self.decode_opt_expr(&args[1], depth + 1)?.map(Box::new);
                Ok(ExExpr::List(elems, tail))
            }
            "@" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 2, form)?;
                let name = Ident(Self::expect_str(&args[0], form)?.to_owned());
                let value = self.decode_opt_expr(&args[1], depth + 1)?.map(Box::new);
                Ok(ExExpr::ModuleAttr { name, value })
            }
            "raise" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 1, form)?;
                let message = Box::new(self.decode_expr(&args[0], depth + 1)?);
                Ok(ExExpr::Raise { message })
            }
            _ => Err(unsupported(form, "unknown expression form in quoted AST")),
        }
    }

    fn decode_expr_compound(
        &mut self,
        form: &str,
        meta: &[Value],
        args: &[Value],
        depth: usize,
    ) -> Result<ExExpr, ExAstError> {
        match form {
            "%{}" => {
                Self::expect_exact_len(meta, 0, form)?;
                let mut entries = self.capped_vec(args.len());
                for pair in args {
                    let p = Self::expect_array(pair, form)?;
                    Self::expect_exact_len(p, 2, form)?;
                    entries.push((
                        self.decode_expr(&p[0], depth + 1)?,
                        self.decode_expr(&p[1], depth + 1)?,
                    ));
                }
                Ok(ExExpr::Map(entries))
            }
            "keyword" => {
                Self::expect_exact_len(meta, 0, form)?;
                let mut entries = self.capped_vec(args.len());
                for pair in args {
                    let p = Self::expect_array(pair, form)?;
                    Self::expect_exact_len(p, 2, form)?;
                    entries.push((
                        Ident(Self::expect_str(&p[0], form)?.to_owned()),
                        self.decode_expr(&p[1], depth + 1)?,
                    ));
                }
                Ok(ExExpr::Keyword(entries))
            }
            "%" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 2, form)?;
                let module = ModuleName(Self::expect_str(&args[0], form)?.to_owned());
                let raw_fields = Self::expect_array(&args[1], form)?;
                let mut fields = self.capped_vec(raw_fields.len());
                for pair in raw_fields {
                    let p = Self::expect_array(pair, form)?;
                    Self::expect_exact_len(p, 2, form)?;
                    fields.push((
                        Ident(Self::expect_str(&p[0], form)?.to_owned()),
                        self.decode_expr(&p[1], depth + 1)?,
                    ));
                }
                Ok(ExExpr::Struct { module, fields })
            }
            "unary" => {
                Self::expect_exact_len(meta, 1, form)?;
                Self::expect_exact_len(args, 1, form)?;
                let op_str = Self::expect_str(&meta[0], form)?;
                let op = parse_unary_op(op_str)?;
                let expr = Box::new(self.decode_expr(&args[0], depth + 1)?);
                Ok(ExExpr::Unary { op, expr })
            }
            "binary" => {
                Self::expect_exact_len(meta, 1, form)?;
                Self::expect_exact_len(args, 2, form)?;
                let op_str = Self::expect_str(&meta[0], form)?;
                let op = parse_binary_op(op_str)?;
                let left = Box::new(self.decode_expr(&args[0], depth + 1)?);
                let right = Box::new(self.decode_expr(&args[1], depth + 1)?);
                Ok(ExExpr::Binary { op, left, right })
            }
            "|>" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 2, form)?;
                let left = Box::new(self.decode_expr(&args[0], depth + 1)?);
                let right = Box::new(self.decode_expr(&args[1], depth + 1)?);
                Ok(ExExpr::Pipe { left, right })
            }
            "access" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 2, form)?;
                let target = Box::new(self.decode_expr(&args[0], depth + 1)?);
                let key = Box::new(self.decode_expr(&args[1], depth + 1)?);
                Ok(ExExpr::Access { target, key })
            }
            _ => Err(unsupported(form, "unknown expression form in quoted AST")),
        }
    }

    fn decode_expr_control(
        &mut self,
        form: &str,
        meta: &[Value],
        args: &[Value],
        depth: usize,
    ) -> Result<ExExpr, ExAstError> {
        match form {
            "call" => {
                Self::expect_exact_len(meta, 1, form)?;
                let name = Ident(Self::expect_str(&meta[0], form)?.to_owned());
                let mut call_args = self.capped_vec(args.len());
                for a in args {
                    call_args.push(self.decode_expr(a, depth + 1)?);
                }
                Ok(ExExpr::Call {
                    name,
                    args: call_args,
                })
            }
            "." => {
                Self::expect_exact_len(meta, 2, form)?;
                let module = ModuleName(Self::expect_str(&meta[0], form)?.to_owned());
                let name = Ident(Self::expect_str(&meta[1], form)?.to_owned());
                let mut call_args = self.capped_vec(args.len());
                for a in args {
                    call_args.push(self.decode_expr(a, depth + 1)?);
                }
                Ok(ExExpr::RemoteCall {
                    module,
                    name,
                    args: call_args,
                })
            }
            "case" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 2, form)?;
                let subject = Box::new(self.decode_expr(&args[0], depth + 1)?);
                let raw_clauses = Self::expect_array(&args[1], form)?;
                let mut clauses = self.capped_vec(raw_clauses.len());
                for c in raw_clauses {
                    clauses.push(self.decode_match_clause(c, depth + 1)?);
                }
                Ok(ExExpr::Case { subject, clauses })
            }
            "cond" => {
                Self::expect_exact_len(meta, 0, form)?;
                let mut clauses = self.capped_vec(args.len());
                for c in args {
                    clauses.push(self.decode_cond_clause(c, depth + 1)?);
                }
                Ok(ExExpr::Cond { clauses })
            }
            "with" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 3, form)?;
                let raw_clauses = Self::expect_array(&args[0], form)?;
                let mut clauses = self.capped_vec(raw_clauses.len());
                for c in raw_clauses {
                    clauses.push(self.decode_with_clause(c, depth + 1)?);
                }
                let body = self.decode_expr(&args[1], depth + 1)?;
                let raw_else = Self::expect_array(&args[2], form)?;
                let mut else_clauses = self.capped_vec(raw_else.len());
                for c in raw_else {
                    else_clauses.push(self.decode_match_clause(c, depth + 1)?);
                }
                Ok(ExExpr::With {
                    clauses,
                    body: Box::new(body),
                    else_clauses,
                })
            }
            "if" => {
                Self::expect_exact_len(meta, 0, form)?;
                Self::expect_exact_len(args, 3, form)?;
                let cond = Box::new(self.decode_expr(&args[0], depth + 1)?);
                let then_branch = Box::new(self.decode_expr(&args[1], depth + 1)?);
                let else_branch = self.decode_opt_expr(&args[2], depth + 1)?.map(Box::new);
                Ok(ExExpr::If {
                    cond,
                    then_branch,
                    else_branch,
                })
            }
            "fn" => {
                Self::expect_exact_len(meta, 0, form)?;
                let mut clauses = self.capped_vec(args.len());
                for c in args {
                    clauses.push(self.decode_fn_clause(c, depth + 1)?);
                }
                Ok(ExExpr::Fn { clauses })
            }
            "__block__" => {
                Self::expect_exact_len(meta, 0, form)?;
                let mut exprs = self.capped_vec(args.len());
                for item in args {
                    exprs.push(self.decode_expr(item, depth + 1)?);
                }
                Ok(ExExpr::Block(exprs))
            }
            _ => Err(unsupported(form, "unknown expression form in quoted AST")),
        }
    }

    fn decode_literal(&mut self, v: &Value, depth: usize) -> Result<ExLiteral, ExAstError> {
        self.enter(depth, "lit")?;
        let (form, meta, args) = self.expect_tuple3(v, "lit")?;
        Self::expect_exact_len(meta, 0, form)?;
        match form {
            "lit_integer" => {
                Self::expect_exact_len(args, 1, form)?;
                let i = args[0].as_i64().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        form,
                        "expected signed 64-bit integer",
                    )
                })?;
                Ok(ExLiteral::Integer(i))
            }
            "lit_float" => {
                Self::expect_exact_len(args, 1, form)?;
                let s = args[0].as_str().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        form,
                        "expected float string",
                    )
                })?;
                if s.contains('\0') {
                    return Err(ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        form,
                        "float literal contains NUL byte",
                    ));
                }
                let parsed: f64 = s.parse().map_err(|_| {
                    ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        form,
                        "float literal is not parseable",
                    )
                })?;
                if !parsed.is_finite() {
                    return Err(ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        form,
                        "float literal must be finite",
                    ));
                }
                Ok(ExLiteral::Float(s.to_owned()))
            }
            "lit_string" => {
                Self::expect_exact_len(args, 1, form)?;
                let s = args[0].as_str().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        form,
                        "expected string literal",
                    )
                })?;
                Ok(ExLiteral::String(s.to_owned()))
            }
            "lit_atom" => {
                Self::expect_exact_len(args, 1, form)?;
                let s = args[0].as_str().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        form,
                        "expected atom string",
                    )
                })?;
                Ok(ExLiteral::Atom(s.to_owned()))
            }
            "lit_bool" => {
                Self::expect_exact_len(args, 1, form)?;
                let b = args[0].as_bool().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        form,
                        "expected JSON boolean",
                    )
                })?;
                Ok(ExLiteral::Bool(b))
            }
            "lit_nil" => {
                Self::expect_exact_len(args, 0, form)?;
                Ok(ExLiteral::Nil)
            }
            "lit_charlist" => {
                Self::expect_exact_len(args, 1, form)?;
                Ok(ExLiteral::Charlist(
                    Self::expect_str(&args[0], form)?.to_owned(),
                ))
            }
            "lit_sigil" => {
                Self::expect_exact_len(args, 3, form)?;
                let sigil_str = Self::expect_str(&args[0], form)?;
                let mut chars = sigil_str.chars();
                let sigil = chars
                    .next()
                    .filter(|_| chars.next().is_none())
                    .ok_or_else(|| malformed(form, "sigil must be a single character"))?;
                let body = Self::expect_str(&args[1], form)?.to_owned();
                let modifiers = Self::expect_str(&args[2], form)?.to_owned();
                Ok(ExLiteral::Sigil {
                    sigil,
                    body,
                    modifiers,
                })
            }
            _ => Err(unsupported(form, "unknown literal form in quoted AST")),
        }
    }

    fn decode_pattern(&mut self, v: &Value, depth: usize) -> Result<ExPattern, ExAstError> {
        self.enter(depth, "pat")?;
        let (form, meta, args) = self.expect_tuple3(v, "pat")?;
        Self::expect_exact_len(meta, 0, form)?;
        match form {
            "pat_var" => {
                Self::expect_exact_len(args, 1, form)?;
                Ok(ExPattern::Var(Self::expect_str(&args[0], form)?.to_owned()))
            }
            "pat_wildcard" => {
                Self::expect_exact_len(args, 0, form)?;
                Ok(ExPattern::Wildcard)
            }
            "pat_lit" => {
                Self::expect_exact_len(args, 1, form)?;
                Ok(ExPattern::Lit(self.decode_literal(&args[0], depth + 1)?))
            }
            "pat_tuple" => {
                let mut elems = self.capped_vec(args.len());
                for item in args {
                    elems.push(self.decode_pattern(item, depth + 1)?);
                }
                Ok(ExPattern::Tuple(elems))
            }
            "pat_list" => {
                Self::expect_exact_len(args, 2, form)?;
                let raw_items = Self::expect_array(&args[0], form)?;
                let mut elems = self.capped_vec(raw_items.len());
                for item in raw_items {
                    elems.push(self.decode_pattern(item, depth + 1)?);
                }
                let tail = if args[1].is_null() {
                    None
                } else {
                    Some(Box::new(self.decode_pattern(&args[1], depth + 1)?))
                };
                Ok(ExPattern::List(elems, tail))
            }
            "pat_map" => {
                let mut entries = self.capped_vec(args.len());
                for pair in args {
                    let p = Self::expect_array(pair, form)?;
                    Self::expect_exact_len(p, 2, form)?;
                    entries.push((
                        self.decode_literal(&p[0], depth + 1)?,
                        self.decode_pattern(&p[1], depth + 1)?,
                    ));
                }
                Ok(ExPattern::Map(entries))
            }
            "pat_pin" => {
                Self::expect_exact_len(args, 1, form)?;
                Ok(ExPattern::Pin(Self::expect_str(&args[0], form)?.to_owned()))
            }
            "pat_match" => {
                Self::expect_exact_len(args, 2, form)?;
                let left = Box::new(self.decode_pattern(&args[0], depth + 1)?);
                let right = Box::new(self.decode_pattern(&args[1], depth + 1)?);
                Ok(ExPattern::Match(left, right))
            }
            "pat_struct" => {
                Self::expect_exact_len(args, 2, form)?;
                let module = ModuleName(Self::expect_str(&args[0], form)?.to_owned());
                let raw_fields = Self::expect_array(&args[1], form)?;
                let mut fields = self.capped_vec(raw_fields.len());
                for pair in raw_fields {
                    let p = Self::expect_array(pair, form)?;
                    Self::expect_exact_len(p, 2, form)?;
                    fields.push((
                        Ident(Self::expect_str(&p[0], form)?.to_owned()),
                        self.decode_pattern(&p[1], depth + 1)?,
                    ));
                }
                Ok(ExPattern::Struct { module, fields })
            }
            _ => Err(unsupported(form, "unknown pattern form in quoted AST")),
        }
    }

    fn decode_match_clause(&mut self, v: &Value, depth: usize) -> Result<MatchClause, ExAstError> {
        self.enter(depth, "match_clause")?;
        let (form, meta, args) = self.expect_tuple3(v, "match_clause")?;
        if form != "match_clause" {
            return Err(unsupported(form, "expected \"match_clause\" form"));
        }
        Self::expect_exact_len(meta, 0, form)?;
        Self::expect_exact_len(args, 3, form)?;
        let pattern = self.decode_pattern(&args[0], depth + 1)?;
        let guard = self.decode_opt_expr(&args[1], depth + 1)?;
        let body = self.decode_expr(&args[2], depth + 1)?;
        Ok(MatchClause {
            pattern,
            guard,
            body,
        })
    }

    fn decode_cond_clause(&mut self, v: &Value, depth: usize) -> Result<CondClause, ExAstError> {
        self.enter(depth, "cond_clause")?;
        let (form, meta, args) = self.expect_tuple3(v, "cond_clause")?;
        if form != "cond_clause" {
            return Err(unsupported(form, "expected \"cond_clause\" form"));
        }
        Self::expect_exact_len(meta, 0, form)?;
        Self::expect_exact_len(args, 2, form)?;
        let condition = self.decode_expr(&args[0], depth + 1)?;
        let body = self.decode_expr(&args[1], depth + 1)?;
        Ok(CondClause { condition, body })
    }

    fn decode_with_clause(&mut self, v: &Value, depth: usize) -> Result<WithClause, ExAstError> {
        self.enter(depth, "with_clause")?;
        let (form, meta, args) = self.expect_tuple3(v, "with_clause")?;
        if form != "with_clause" {
            return Err(unsupported(form, "expected \"with_clause\" form"));
        }
        Self::expect_exact_len(meta, 0, form)?;
        Self::expect_exact_len(args, 2, form)?;
        let pattern = self.decode_pattern(&args[0], depth + 1)?;
        let expr = self.decode_expr(&args[1], depth + 1)?;
        Ok(WithClause { pattern, expr })
    }

    fn decode_fn_clause(&mut self, v: &Value, depth: usize) -> Result<FnClause, ExAstError> {
        self.enter(depth, "fn_clause")?;
        let (form, meta, args) = self.expect_tuple3(v, "fn_clause")?;
        if form != "fn_clause" {
            return Err(unsupported(form, "expected \"fn_clause\" form"));
        }
        Self::expect_exact_len(meta, 0, form)?;
        Self::expect_exact_len(args, 3, form)?;
        let raw_params = Self::expect_array(&args[0], form)?;
        let mut params = self.capped_vec(raw_params.len());
        for p in raw_params {
            params.push(self.decode_pattern(p, depth + 1)?);
        }
        let guard = self.decode_opt_expr(&args[1], depth + 1)?;
        let body = self.decode_expr(&args[2], depth + 1)?;
        Ok(FnClause {
            params,
            guard,
            body,
        })
    }
}

fn parse_unary_op(s: &str) -> Result<UnaryOp, ExAstError> {
    UnaryOp::parse_str(s).ok_or_else(|| unsupported(s, "unknown unary operator in quoted AST"))
}

fn parse_binary_op(s: &str) -> Result<BinaryOp, ExAstError> {
    BinaryOp::parse_str(s).ok_or_else(|| unsupported(s, "unknown binary operator in quoted AST"))
}

fn malformed(node: &str, detail: impl Into<String>) -> ExAstError {
    ExAstError::new(
        RefusalCode::MalformedAst,
        refusal_arm::MALFORMED_AST,
        node,
        detail,
    )
}

fn unsupported(node: &str, detail: impl Into<String>) -> ExAstError {
    ExAstError::new(
        RefusalCode::UnsupportedNode,
        refusal_arm::UNSUPPORTED_NODE,
        node,
        detail,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_depth_60_nested_raise_on_default_stack() {
        let mut expr = ExExpr::Var("boom".to_owned());
        for _ in 0..60 {
            expr = ExExpr::Raise {
                message: Box::new(expr),
            };
        }
        let encoded = expr_to_quoted_json(&expr);
        let decoded = quoted_json_to_expr(&encoded)
            .expect("depth-60 nested raise must decode on the default 2 MiB test stack");
        assert_eq!(decoded, expr);
    }

    #[test]
    fn decode_rejects_unknown_unary_and_binary_operators() {
        let unary = tuple3(
            "unary",
            json!(["~"]),
            vec![expr_to_quoted_json(&ExExpr::Var("x".to_owned()))],
        );
        let err = quoted_json_to_expr(&unary).expect_err("unknown unary op must fail");
        assert_eq!(err.code, RefusalCode::UnsupportedNode);

        let binary = tuple3(
            "binary",
            json!(["???"]),
            vec![
                expr_to_quoted_json(&ExExpr::Var("a".to_owned())),
                expr_to_quoted_json(&ExExpr::Var("b".to_owned())),
            ],
        );
        let err = quoted_json_to_expr(&binary).expect_err("unknown binary op must fail");
        assert_eq!(err.code, RefusalCode::UnsupportedNode);
    }

    #[test]
    fn decode_depth_64_nested_unary_succeeds() {
        let mut expr = ExExpr::Var("x".to_owned());
        for _ in 0..MAX_EX_AST_DEPTH {
            expr = ExExpr::Unary {
                op: UnaryOp::Not,
                expr: Box::new(expr),
            };
        }
        let encoded = expr_to_quoted_json(&expr);
        let decoded = quoted_json_to_expr(&encoded)
            .expect("depth-64 nested unary expression must decode cleanly");
        assert_eq!(decoded, expr);
    }

    #[test]
    fn decode_rejects_non_finite_and_invalid_float_literals() {
        for bad in [
            "NaN",
            "nan",
            "-NaN",
            "Infinity",
            "-Infinity",
            "inf",
            "-inf",
            "nope",
            "",
            "1.0\0",
        ] {
            let expr = tuple3(
                "lit",
                json!([]),
                vec![tuple3("lit_float", json!([]), vec![json!(bad)])],
            );
            let err = quoted_json_to_expr(&expr)
                .expect_err(&format!("float literal {bad:?} must be rejected"));
            assert_eq!(err.code, RefusalCode::BadLiteral);
        }

        for good in ["0.0", "3.14", "-2.5", "1.0e10", "-1.25e-4"] {
            let expr = ExExpr::Lit(ExLiteral::Float(good.to_owned()));
            let encoded = expr_to_quoted_json(&expr);
            let decoded =
                quoted_json_to_expr(&encoded).expect(&format!("valid float {good:?} must decode"));
            assert_eq!(decoded, expr);
        }
    }

    #[test]
    fn decode_enforces_node_limit_on_oversized_tuple_args() {
        let var = expr_to_quoted_json(&ExExpr::Var("x".to_owned()));
        let oversized = tuple3("{}", json!([]), vec![var; MAX_EX_NODES + 1]);
        let err = quoted_json_to_expr(&oversized).expect_err("oversized tuple must fail");
        assert_eq!(err.code, RefusalCode::NodeLimit);
    }

    #[test]
    fn decode_capped_vec_bounds_capacity_to_remaining_budget() {
        let mut dec = Decoder::new();
        dec.nodes = MAX_EX_NODES - 3;
        let v: Vec<u8> = dec.capped_vec(1_000_000);
        assert!(v.capacity() <= 3);

        dec.nodes = MAX_EX_NODES + 10;
        let v2: Vec<u8> = dec.capped_vec(1_000_000);
        assert_eq!(v2.capacity(), 0);
    }

    #[test]
    fn decode_enforces_depth_limit_on_nested_pattern() {
        let mut pat = tuple3("pat_wildcard", json!([]), vec![]);
        for _ in 0..=MAX_EX_AST_DEPTH {
            pat = tuple3("pat_tuple", json!([]), vec![pat]);
        }
        let prog = tuple3(
            "__program__",
            json!([]),
            vec![tuple3(
                "defmodule",
                json!([]),
                vec![
                    json!("Demo"),
                    Value::Null,
                    json!([]),
                    Value::Null,
                    json!([]),
                    json!([tuple3(
                        "def",
                        json!([]),
                        vec![
                            json!("f"),
                            json!([pat]),
                            Value::Null,
                            expr_to_quoted_json(&ExExpr::Var("x".to_owned())),
                            Value::Null,
                            Value::Null,
                        ],
                    )]),
                ],
            )],
        );
        let err = quoted_json_to_program(&prog).expect_err("over-deep pattern must fail");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }
}
