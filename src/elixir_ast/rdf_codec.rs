//! Lossless bidirectional RDF Turtle codec for the Elixir AST.
//!
//! Encodes [`ExProgram`] trees as deterministic, blank-node-free Turtle graphs
//! under [`EX_AST_NS`] (`http://graphlaw.org/elixir-ast#`), preserving ordered
//! collections via `ex:index` integer properties. Decoding parses Turtle via
//! `purrdf::parse_dataset` and enforces nesting depth, node count, cycle,
//! cardinality, required-property, type, and datatype invariants.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use purrdf::{TermValue, parse_dataset};

use super::ast::{
    BinaryOp, CondClause, DefKind, DirectiveKind, EX_AST_NS, ExDirective, ExExpr, ExFunction,
    ExLiteral, ExModule, ExPattern, ExProgram, ExStructField, FnClause, Ident, MAX_EX_AST_DEPTH,
    MAX_EX_NODES, MatchClause, ModuleName, UnaryOp, WithClause,
};
use super::refusals::{ExAstError, RefusalCode, refusal_arm};
use crate::canon::escape_nt_literal_body;

const RDF_NS: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XSD_NS: &str = "http://www.w3.org/2001/XMLSchema#";
const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";
const XSD_INTEGER: &str = "http://www.w3.org/2001/XMLSchema#integer";
const XSD_BOOLEAN: &str = "http://www.w3.org/2001/XMLSchema#boolean";
const NODE_IRI_PREFIX: &str = "http://graphlaw.org/elixir-ast/n/";

/// Serializes an [`ExProgram`] into deterministic, blank-node-free RDF Turtle.
///
/// Every AST node receives a sequential IRI of the form
/// `http://graphlaw.org/elixir-ast/n/{i}`. Ordered child collections are
/// encoded with `ex:index` integer literals so decoding restores exact source
/// order independent of graph triple order.
#[must_use]
pub fn to_turtle(program: &ExProgram) -> String {
    let mut enc = Encoder::new();
    enc.emit_program(program);
    enc.finish()
}

/// Parses an RDF Turtle representation back into an [`ExProgram`].
///
/// Enforces [`MAX_EX_AST_DEPTH`], [`MAX_EX_NODES`], cycle detection on active
/// node IRIs, closed `ex:` node types, required properties, single-valued
/// predicate cardinality, `ex:index` uniqueness in ordered lists, and XSD
/// literal datatypes.
pub fn from_turtle(turtle: &str) -> Result<ExProgram, ExAstError> {
    let dec = Decoder::from_turtle(turtle)?;
    dec.decode_program()
}

// =============================================================================
// Encoder
// =============================================================================

struct Encoder {
    out: String,
    next_id: usize,
}

impl Encoder {
    fn new() -> Self {
        let mut out = String::new();
        let _ = writeln!(out, "@prefix ex: <{EX_AST_NS}> .");
        let _ = writeln!(out, "@prefix rdf: <{RDF_NS}> .");
        let _ = writeln!(out, "@prefix xsd: <{XSD_NS}> .");
        let _ = writeln!(out);
        Self { out, next_id: 0 }
    }

    fn finish(self) -> String {
        self.out
    }

    fn mint_node(&mut self) -> String {
        let iri = format!("<{NODE_IRI_PREFIX}{}>", self.next_id);
        self.next_id += 1;
        iri
    }

    fn triple_type(&mut self, subj: &str, class: &str) {
        let _ = writeln!(self.out, "{subj} rdf:type ex:{class} .");
    }

    fn triple_iri(&mut self, subj: &str, pred: &str, obj: &str) {
        let _ = writeln!(self.out, "{subj} ex:{pred} {obj} .");
    }

    fn triple_str(&mut self, subj: &str, pred: &str, val: &str) {
        let escaped = escape_nt_literal_body(val);
        let _ = writeln!(self.out, "{subj} ex:{pred} \"{escaped}\"^^xsd:string .");
    }

    fn triple_int(&mut self, subj: &str, pred: &str, val: i64) {
        let _ = writeln!(self.out, "{subj} ex:{pred} \"{val}\"^^xsd:integer .");
    }

    fn triple_usize(&mut self, subj: &str, pred: &str, val: usize) {
        let _ = writeln!(self.out, "{subj} ex:{pred} \"{val}\"^^xsd:integer .");
    }

    fn triple_bool(&mut self, subj: &str, pred: &str, val: bool) {
        let _ = writeln!(self.out, "{subj} ex:{pred} \"{val}\"^^xsd:boolean .");
    }

    fn emit_program(&mut self, program: &ExProgram) -> String {
        let node = self.mint_node();
        self.triple_type(&node, "Program");
        for (idx, module) in program.modules.iter().enumerate() {
            let mod_node = self.emit_module(module);
            self.triple_usize(&mod_node, "index", idx);
            self.triple_iri(&node, "module", &mod_node);
        }
        node
    }

    fn emit_module(&mut self, module: &ExModule) -> String {
        let node = self.mint_node();
        self.triple_type(&node, "Module");
        self.triple_str(&node, "name", module.name.as_str());
        if let Some(ref moduledoc) = module.moduledoc {
            self.triple_str(&node, "moduledoc", moduledoc);
        }
        for (idx, directive) in module.directives.iter().enumerate() {
            let dir_node = self.emit_directive(directive);
            self.triple_usize(&dir_node, "index", idx);
            self.triple_iri(&node, "directive", &dir_node);
        }
        if let Some(ref fields) = module.struct_def {
            let sd_node = self.mint_node();
            self.triple_type(&sd_node, "StructDef");
            for (idx, field) in fields.iter().enumerate() {
                let f_node = self.emit_struct_field(field);
                self.triple_usize(&f_node, "index", idx);
                self.triple_iri(&sd_node, "field", &f_node);
            }
            self.triple_iri(&node, "structDef", &sd_node);
        }
        for (idx, (name, value)) in module.attributes.iter().enumerate() {
            let attr_node = self.mint_node();
            self.triple_type(&attr_node, "AttrPair");
            self.triple_usize(&attr_node, "index", idx);
            self.triple_str(&attr_node, "name", name.as_str());
            let val_node = self.emit_expr(value);
            self.triple_iri(&attr_node, "value", &val_node);
            self.triple_iri(&node, "attribute", &attr_node);
        }
        for (idx, func) in module.functions.iter().enumerate() {
            let fn_node = self.emit_function(func);
            self.triple_usize(&fn_node, "index", idx);
            self.triple_iri(&node, "function", &fn_node);
        }
        node
    }

    fn emit_directive(&mut self, directive: &ExDirective) -> String {
        let node = self.mint_node();
        self.triple_type(&node, "Directive");
        self.triple_str(&node, "kind", directive.kind.as_str());
        self.triple_str(&node, "module", directive.module.as_str());
        if let Some(ref opts) = directive.opts {
            self.triple_str(&node, "opts", opts);
        }
        node
    }

    fn emit_struct_field(&mut self, field: &ExStructField) -> String {
        let node = self.mint_node();
        self.triple_type(&node, "StructField");
        self.triple_str(&node, "name", field.name.as_str());
        if let Some(ref default) = field.default {
            let def_node = self.emit_expr(default);
            self.triple_iri(&node, "default", &def_node);
        }
        node
    }

    fn emit_function(&mut self, func: &ExFunction) -> String {
        let node = self.mint_node();
        self.triple_type(&node, "Function");
        self.triple_str(&node, "kind", func.kind.as_str());
        self.triple_str(&node, "name", func.name.as_str());
        for (idx, param) in func.params.iter().enumerate() {
            let p_node = self.emit_pattern(param);
            self.triple_usize(&p_node, "index", idx);
            self.triple_iri(&node, "param", &p_node);
        }
        if let Some(ref guard) = func.guard {
            let g_node = self.emit_expr(guard);
            self.triple_iri(&node, "guard", &g_node);
        }
        let b_node = self.emit_expr(&func.body);
        self.triple_iri(&node, "body", &b_node);
        if let Some(ref doc) = func.doc {
            self.triple_str(&node, "doc", doc);
        }
        if let Some(ref spec) = func.spec {
            self.triple_str(&node, "spec", spec);
        }
        node
    }

    fn emit_match_clause(&mut self, clause: &MatchClause) -> String {
        let node = self.mint_node();
        self.triple_type(&node, "MatchClause");
        let pat = self.emit_pattern(&clause.pattern);
        self.triple_iri(&node, "pattern", &pat);
        if let Some(ref guard) = clause.guard {
            let g = self.emit_expr(guard);
            self.triple_iri(&node, "guard", &g);
        }
        let body = self.emit_expr(&clause.body);
        self.triple_iri(&node, "body", &body);
        node
    }

    fn emit_cond_clause(&mut self, clause: &CondClause) -> String {
        let node = self.mint_node();
        self.triple_type(&node, "CondClause");
        let cond = self.emit_expr(&clause.condition);
        self.triple_iri(&node, "condition", &cond);
        let body = self.emit_expr(&clause.body);
        self.triple_iri(&node, "body", &body);
        node
    }

    fn emit_with_clause(&mut self, clause: &WithClause) -> String {
        let node = self.mint_node();
        self.triple_type(&node, "WithClause");
        let pat = self.emit_pattern(&clause.pattern);
        self.triple_iri(&node, "pattern", &pat);
        let expr = self.emit_expr(&clause.expr);
        self.triple_iri(&node, "expr", &expr);
        node
    }

    fn emit_fn_clause(&mut self, clause: &FnClause) -> String {
        let node = self.mint_node();
        self.triple_type(&node, "FnClause");
        for (idx, param) in clause.params.iter().enumerate() {
            let p = self.emit_pattern(param);
            self.triple_usize(&p, "index", idx);
            self.triple_iri(&node, "param", &p);
        }
        if let Some(ref guard) = clause.guard {
            let g = self.emit_expr(guard);
            self.triple_iri(&node, "guard", &g);
        }
        let body = self.emit_expr(&clause.body);
        self.triple_iri(&node, "body", &body);
        node
    }

    fn emit_literal(&mut self, lit: &ExLiteral) -> String {
        let node = self.mint_node();
        match lit {
            ExLiteral::Integer(v) => {
                self.triple_type(&node, "IntLit");
                self.triple_int(&node, "value", *v);
            }
            ExLiteral::Float(s) => {
                self.triple_type(&node, "FloatLit");
                self.triple_str(&node, "value", s);
            }
            ExLiteral::String(s) => {
                self.triple_type(&node, "StringLit");
                self.triple_str(&node, "value", s);
            }
            ExLiteral::Atom(s) => {
                self.triple_type(&node, "AtomLit");
                self.triple_str(&node, "value", s);
            }
            ExLiteral::Bool(b) => {
                self.triple_type(&node, "BoolLit");
                self.triple_bool(&node, "value", *b);
            }
            ExLiteral::Nil => {
                self.triple_type(&node, "NilLit");
            }
            ExLiteral::Charlist(s) => {
                self.triple_type(&node, "CharlistLit");
                self.triple_str(&node, "value", s);
            }
            ExLiteral::Sigil {
                sigil,
                body,
                modifiers,
            } => {
                self.triple_type(&node, "SigilLit");
                let mut buf = [0u8; 4];
                self.triple_str(&node, "sigil", sigil.encode_utf8(&mut buf));
                self.triple_str(&node, "body", body);
                self.triple_str(&node, "modifiers", modifiers);
            }
        }
        node
    }

    fn emit_pattern(&mut self, pat: &ExPattern) -> String {
        let node = self.mint_node();
        match pat {
            ExPattern::Var(name) => {
                self.triple_type(&node, "PatVar");
                self.triple_str(&node, "name", name);
            }
            ExPattern::Wildcard => {
                self.triple_type(&node, "PatWildcard");
            }
            ExPattern::Lit(lit) => {
                self.triple_type(&node, "PatLit");
                let l = self.emit_literal(lit);
                self.triple_iri(&node, "literal", &l);
            }
            ExPattern::Tuple(items) => {
                self.triple_type(&node, "PatTuple");
                for (idx, item) in items.iter().enumerate() {
                    let i_node = self.emit_pattern(item);
                    self.triple_usize(&i_node, "index", idx);
                    self.triple_iri(&node, "item", &i_node);
                }
            }
            ExPattern::List(items, tail) => {
                self.triple_type(&node, "PatList");
                for (idx, item) in items.iter().enumerate() {
                    let i_node = self.emit_pattern(item);
                    self.triple_usize(&i_node, "index", idx);
                    self.triple_iri(&node, "item", &i_node);
                }
                if let Some(t) = tail {
                    let t_node = self.emit_pattern(t);
                    self.triple_iri(&node, "tail", &t_node);
                }
            }
            ExPattern::Map(entries) => {
                self.triple_type(&node, "PatMap");
                for (idx, (k, v)) in entries.iter().enumerate() {
                    let entry = self.mint_node();
                    self.triple_type(&entry, "LitPatPair");
                    self.triple_usize(&entry, "index", idx);
                    let k_node = self.emit_literal(k);
                    let v_node = self.emit_pattern(v);
                    self.triple_iri(&entry, "key", &k_node);
                    self.triple_iri(&entry, "value", &v_node);
                    self.triple_iri(&node, "entry", &entry);
                }
            }
            ExPattern::Pin(name) => {
                self.triple_type(&node, "PatPin");
                self.triple_str(&node, "name", name);
            }
            ExPattern::Match(left, right) => {
                self.triple_type(&node, "PatMatch");
                let l = self.emit_pattern(left);
                let r = self.emit_pattern(right);
                self.triple_iri(&node, "left", &l);
                self.triple_iri(&node, "right", &r);
            }
            ExPattern::Struct { module, fields } => {
                self.triple_type(&node, "PatStruct");
                self.triple_str(&node, "module", module.as_str());
                for (idx, (name, pat)) in fields.iter().enumerate() {
                    let entry = self.mint_node();
                    self.triple_type(&entry, "IdentPatPair");
                    self.triple_usize(&entry, "index", idx);
                    self.triple_str(&entry, "name", name.as_str());
                    let v_node = self.emit_pattern(pat);
                    self.triple_iri(&entry, "value", &v_node);
                    self.triple_iri(&node, "field", &entry);
                }
            }
        }
        node
    }

    fn emit_expr(&mut self, expr: &ExExpr) -> String {
        let node = self.mint_node();
        match expr {
            ExExpr::Var(name) => {
                self.triple_type(&node, "ExprVar");
                self.triple_str(&node, "name", name);
            }
            ExExpr::Lit(lit) => {
                self.triple_type(&node, "ExprLit");
                let l = self.emit_literal(lit);
                self.triple_iri(&node, "literal", &l);
            }
            ExExpr::Alias(module) => {
                self.triple_type(&node, "ExprAlias");
                self.triple_str(&node, "module", module.as_str());
            }
            ExExpr::Tuple(items) => {
                self.triple_type(&node, "ExprTuple");
                for (idx, item) in items.iter().enumerate() {
                    let i_node = self.emit_expr(item);
                    self.triple_usize(&i_node, "index", idx);
                    self.triple_iri(&node, "item", &i_node);
                }
            }
            ExExpr::List(items, tail) => {
                self.triple_type(&node, "ExprList");
                for (idx, item) in items.iter().enumerate() {
                    let i_node = self.emit_expr(item);
                    self.triple_usize(&i_node, "index", idx);
                    self.triple_iri(&node, "item", &i_node);
                }
                if let Some(t) = tail {
                    let t_node = self.emit_expr(t);
                    self.triple_iri(&node, "tail", &t_node);
                }
            }
            ExExpr::Map(entries) => {
                self.triple_type(&node, "ExprMap");
                for (idx, (k, v)) in entries.iter().enumerate() {
                    let entry = self.mint_node();
                    self.triple_type(&entry, "ExprPair");
                    self.triple_usize(&entry, "index", idx);
                    let k_node = self.emit_expr(k);
                    let v_node = self.emit_expr(v);
                    self.triple_iri(&entry, "key", &k_node);
                    self.triple_iri(&entry, "value", &v_node);
                    self.triple_iri(&node, "entry", &entry);
                }
            }
            ExExpr::Keyword(entries) => {
                self.triple_type(&node, "ExprKeyword");
                for (idx, (name, val)) in entries.iter().enumerate() {
                    let entry = self.mint_node();
                    self.triple_type(&entry, "IdentExprPair");
                    self.triple_usize(&entry, "index", idx);
                    self.triple_str(&entry, "name", name.as_str());
                    let v_node = self.emit_expr(val);
                    self.triple_iri(&entry, "value", &v_node);
                    self.triple_iri(&node, "entry", &entry);
                }
            }
            ExExpr::Struct { module, fields } => {
                self.triple_type(&node, "ExprStruct");
                self.triple_str(&node, "module", module.as_str());
                for (idx, (name, val)) in fields.iter().enumerate() {
                    let entry = self.mint_node();
                    self.triple_type(&entry, "IdentExprPair");
                    self.triple_usize(&entry, "index", idx);
                    self.triple_str(&entry, "name", name.as_str());
                    let v_node = self.emit_expr(val);
                    self.triple_iri(&entry, "value", &v_node);
                    self.triple_iri(&node, "field", &entry);
                }
            }
            ExExpr::Unary { op, expr: inner } => {
                self.triple_type(&node, "ExprUnary");
                self.triple_str(&node, "op", op.as_str());
                let i_node = self.emit_expr(inner);
                self.triple_iri(&node, "expr", &i_node);
            }
            ExExpr::Binary { op, left, right } => {
                self.triple_type(&node, "ExprBinary");
                self.triple_str(&node, "op", op.as_str());
                let l = self.emit_expr(left);
                let r = self.emit_expr(right);
                self.triple_iri(&node, "left", &l);
                self.triple_iri(&node, "right", &r);
            }
            ExExpr::Call { name, args } => {
                self.triple_type(&node, "ExprCall");
                self.triple_str(&node, "name", name.as_str());
                for (idx, arg) in args.iter().enumerate() {
                    let a = self.emit_expr(arg);
                    self.triple_usize(&a, "index", idx);
                    self.triple_iri(&node, "arg", &a);
                }
            }
            ExExpr::RemoteCall { module, name, args } => {
                self.triple_type(&node, "ExprRemoteCall");
                self.triple_str(&node, "module", module.as_str());
                self.triple_str(&node, "name", name.as_str());
                for (idx, arg) in args.iter().enumerate() {
                    let a = self.emit_expr(arg);
                    self.triple_usize(&a, "index", idx);
                    self.triple_iri(&node, "arg", &a);
                }
            }
            ExExpr::Pipe { left, right } => {
                self.triple_type(&node, "ExprPipe");
                let l = self.emit_expr(left);
                let r = self.emit_expr(right);
                self.triple_iri(&node, "left", &l);
                self.triple_iri(&node, "right", &r);
            }
            ExExpr::Case { subject, clauses } => {
                self.triple_type(&node, "ExprCase");
                let s = self.emit_expr(subject);
                self.triple_iri(&node, "subject", &s);
                for (idx, clause) in clauses.iter().enumerate() {
                    let c = self.emit_match_clause(clause);
                    self.triple_usize(&c, "index", idx);
                    self.triple_iri(&node, "clause", &c);
                }
            }
            ExExpr::Cond { clauses } => {
                self.triple_type(&node, "ExprCond");
                for (idx, clause) in clauses.iter().enumerate() {
                    let c = self.emit_cond_clause(clause);
                    self.triple_usize(&c, "index", idx);
                    self.triple_iri(&node, "clause", &c);
                }
            }
            ExExpr::With {
                clauses,
                body,
                else_clauses,
            } => {
                self.triple_type(&node, "ExprWith");
                for (idx, clause) in clauses.iter().enumerate() {
                    let c = self.emit_with_clause(clause);
                    self.triple_usize(&c, "index", idx);
                    self.triple_iri(&node, "clause", &c);
                }
                let b = self.emit_expr(body);
                self.triple_iri(&node, "body", &b);
                for (idx, clause) in else_clauses.iter().enumerate() {
                    let c = self.emit_match_clause(clause);
                    self.triple_usize(&c, "index", idx);
                    self.triple_iri(&node, "elseClause", &c);
                }
            }
            ExExpr::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.triple_type(&node, "ExprIf");
                let c = self.emit_expr(cond);
                let t = self.emit_expr(then_branch);
                self.triple_iri(&node, "cond", &c);
                self.triple_iri(&node, "then", &t);
                if let Some(e) = else_branch {
                    let e_node = self.emit_expr(e);
                    self.triple_iri(&node, "else", &e_node);
                }
            }
            ExExpr::Fn { clauses } => {
                self.triple_type(&node, "ExprFn");
                for (idx, clause) in clauses.iter().enumerate() {
                    let c = self.emit_fn_clause(clause);
                    self.triple_usize(&c, "index", idx);
                    self.triple_iri(&node, "clause", &c);
                }
            }
            ExExpr::Block(items) => {
                self.triple_type(&node, "ExprBlock");
                for (idx, item) in items.iter().enumerate() {
                    let i_node = self.emit_expr(item);
                    self.triple_usize(&i_node, "index", idx);
                    self.triple_iri(&node, "item", &i_node);
                }
            }
            ExExpr::Access { target, key } => {
                self.triple_type(&node, "ExprAccess");
                let t = self.emit_expr(target);
                let k = self.emit_expr(key);
                self.triple_iri(&node, "target", &t);
                self.triple_iri(&node, "key", &k);
            }
            ExExpr::ModuleAttr { name, value } => {
                self.triple_type(&node, "ExprModuleAttr");
                self.triple_str(&node, "name", name.as_str());
                if let Some(v) = value {
                    let v_node = self.emit_expr(v);
                    self.triple_iri(&node, "value", &v_node);
                }
            }
            ExExpr::Raise { message } => {
                self.triple_type(&node, "ExprRaise");
                let m = self.emit_expr(message);
                self.triple_iri(&node, "message", &m);
            }
        }
        node
    }
}

// =============================================================================
// Decoder
// =============================================================================

#[derive(Debug, Clone)]
enum RdfTerm {
    Iri(String),
    Literal { lexical: String, datatype: String },
}

fn ex(local: &str) -> String {
    format!("{EX_AST_NS}{local}")
}

struct Decoder {
    outgoing: HashMap<String, HashMap<String, Vec<RdfTerm>>>,
}

impl Decoder {
    fn from_turtle(turtle: &str) -> Result<Self, ExAstError> {
        let dataset = parse_dataset(turtle.as_bytes(), "text/turtle", None).map_err(|e| {
            ExAstError::new(
                RefusalCode::ParseError,
                refusal_arm::PARSE_ERROR,
                "",
                format!("failed to parse Turtle dataset: {e:?}"),
            )
        })?;

        let mut outgoing: HashMap<String, HashMap<String, Vec<RdfTerm>>> = HashMap::new();
        for quad in dataset.quads() {
            let subj = match dataset.term_value(quad.s) {
                TermValue::Iri(i) => i,
                TermValue::Blank { label, scope } => format!("_:{label}_{}", scope.0),
                _ => continue,
            };
            let pred = match dataset.term_value(quad.p) {
                TermValue::Iri(i) => i,
                _ => continue,
            };
            let term = match dataset.term_value(quad.o) {
                TermValue::Iri(i) => RdfTerm::Iri(i),
                TermValue::Blank { label, scope } => RdfTerm::Iri(format!("_:{label}_{}", scope.0)),
                TermValue::Literal {
                    lexical_form,
                    datatype,
                    ..
                } => RdfTerm::Literal {
                    lexical: lexical_form,
                    datatype,
                },
                _ => continue,
            };
            if !outgoing.contains_key(&subj) && outgoing.len() >= MAX_EX_NODES {
                return Err(ExAstError::new(
                    RefusalCode::NodeLimit,
                    refusal_arm::NODE_LIMIT,
                    subj,
                    format!("AST node count exceeds MAX_EX_NODES ({MAX_EX_NODES})"),
                ));
            }
            outgoing
                .entry(subj)
                .or_default()
                .entry(pred)
                .or_default()
                .push(term);
        }
        Ok(Self { outgoing })
    }

    fn objects(&self, subj: &str, pred: &str) -> &[RdfTerm] {
        self.outgoing
            .get(subj)
            .and_then(|m| m.get(pred))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    fn opt_single<'a>(&'a self, subj: &str, pred: &str) -> Result<Option<&'a RdfTerm>, ExAstError> {
        let objs = self.objects(subj, pred);
        match objs.len() {
            0 => Ok(None),
            1 => Ok(Some(&objs[0])),
            n => Err(ExAstError::new(
                RefusalCode::DuplicateClause,
                refusal_arm::DUPLICATE_CLAUSE,
                subj,
                format!("duplicate predicate {pred} ({n} values)"),
            )),
        }
    }

    fn req_single<'a>(&'a self, subj: &str, pred: &str) -> Result<&'a RdfTerm, ExAstError> {
        self.opt_single(subj, pred)?.ok_or_else(|| {
            ExAstError::new(
                RefusalCode::MissingProperty,
                refusal_arm::MISSING_PROPERTY,
                subj,
                format!("missing required property {pred}"),
            )
        })
    }

    fn expect_iri(&self, term: &RdfTerm, subj: &str, pred: &str) -> Result<String, ExAstError> {
        match term {
            RdfTerm::Iri(i) => Ok(i.clone()),
            RdfTerm::Literal { .. } => Err(ExAstError::new(
                RefusalCode::BadLiteral,
                refusal_arm::BAD_LITERAL,
                subj,
                format!("expected IRI for predicate {pred}, got literal"),
            )),
        }
    }

    fn expect_string(&self, term: &RdfTerm, subj: &str, pred: &str) -> Result<String, ExAstError> {
        match term {
            RdfTerm::Literal { lexical, datatype } if datatype == XSD_STRING => Ok(lexical.clone()),
            RdfTerm::Literal { datatype, .. } => Err(ExAstError::new(
                RefusalCode::BadLiteral,
                refusal_arm::BAD_LITERAL,
                subj,
                format!("expected xsd:string for predicate {pred}, got {datatype}"),
            )),
            RdfTerm::Iri(_) => Err(ExAstError::new(
                RefusalCode::BadLiteral,
                refusal_arm::BAD_LITERAL,
                subj,
                format!("expected xsd:string literal for predicate {pred}, got IRI"),
            )),
        }
    }

    fn expect_int(&self, term: &RdfTerm, subj: &str, pred: &str) -> Result<i64, ExAstError> {
        match term {
            RdfTerm::Literal { lexical, datatype } if datatype == XSD_INTEGER => {
                lexical.parse::<i64>().map_err(|_| {
                    ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        subj,
                        format!("invalid xsd:integer '{lexical}' for predicate {pred}"),
                    )
                })
            }
            RdfTerm::Literal { datatype, .. } => Err(ExAstError::new(
                RefusalCode::BadLiteral,
                refusal_arm::BAD_LITERAL,
                subj,
                format!("expected xsd:integer for predicate {pred}, got {datatype}"),
            )),
            RdfTerm::Iri(_) => Err(ExAstError::new(
                RefusalCode::BadLiteral,
                refusal_arm::BAD_LITERAL,
                subj,
                format!("expected xsd:integer literal for predicate {pred}, got IRI"),
            )),
        }
    }

    fn expect_bool(&self, term: &RdfTerm, subj: &str, pred: &str) -> Result<bool, ExAstError> {
        match term {
            RdfTerm::Literal { lexical, datatype } if datatype == XSD_BOOLEAN => {
                match lexical.as_str() {
                    "true" => Ok(true),
                    "false" => Ok(false),
                    _ => Err(ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        subj,
                        format!("invalid xsd:boolean '{lexical}' for predicate {pred}"),
                    )),
                }
            }
            RdfTerm::Literal { datatype, .. } => Err(ExAstError::new(
                RefusalCode::BadLiteral,
                refusal_arm::BAD_LITERAL,
                subj,
                format!("expected xsd:boolean for predicate {pred}, got {datatype}"),
            )),
            RdfTerm::Iri(_) => Err(ExAstError::new(
                RefusalCode::BadLiteral,
                refusal_arm::BAD_LITERAL,
                subj,
                format!("expected xsd:boolean literal for predicate {pred}, got IRI"),
            )),
        }
    }

    fn req_iri(&self, subj: &str, local: &str) -> Result<String, ExAstError> {
        let pred = ex(local);
        let term = self.req_single(subj, &pred)?;
        self.expect_iri(term, subj, &pred)
    }

    fn opt_iri(&self, subj: &str, local: &str) -> Result<Option<String>, ExAstError> {
        let pred = ex(local);
        self.opt_single(subj, &pred)?
            .map(|t| self.expect_iri(t, subj, &pred))
            .transpose()
    }

    fn req_str(&self, subj: &str, local: &str) -> Result<String, ExAstError> {
        let pred = ex(local);
        let term = self.req_single(subj, &pred)?;
        self.expect_string(term, subj, &pred)
    }

    fn opt_str(&self, subj: &str, local: &str) -> Result<Option<String>, ExAstError> {
        let pred = ex(local);
        self.opt_single(subj, &pred)?
            .map(|t| self.expect_string(t, subj, &pred))
            .transpose()
    }

    fn req_int(&self, subj: &str, local: &str) -> Result<i64, ExAstError> {
        let pred = ex(local);
        let term = self.req_single(subj, &pred)?;
        self.expect_int(term, subj, &pred)
    }

    fn req_bool(&self, subj: &str, local: &str) -> Result<bool, ExAstError> {
        let pred = ex(local);
        let term = self.req_single(subj, &pred)?;
        self.expect_bool(term, subj, &pred)
    }

    fn req_type(&self, subj: &str) -> Result<String, ExAstError> {
        let term = self.req_single(subj, RDF_TYPE)?;
        self.expect_iri(term, subj, RDF_TYPE)
    }

    fn expect_class(&self, subj: &str, expected: &str) -> Result<(), ExAstError> {
        let actual = self.req_type(subj)?;
        let expected_iri = ex(expected);
        if actual != expected_iri {
            return Err(ExAstError::new(
                RefusalCode::UnsupportedNode,
                refusal_arm::UNSUPPORTED_NODE,
                subj,
                format!("expected rdf:type {expected_iri}, got {actual}"),
            ));
        }
        Ok(())
    }

    fn ordered_iris(&self, subj: &str, local: &str) -> Result<Vec<String>, ExAstError> {
        let pred = ex(local);
        let objs = self.objects(subj, &pred);
        let mut keyed: Vec<(i64, String)> = Vec::with_capacity(objs.len());
        let mut seen_indices = HashSet::with_capacity(objs.len());
        for obj in objs {
            let iri = self.expect_iri(obj, subj, &pred)?;
            let idx = self.req_int(&iri, "index")?;
            if idx < 0 {
                return Err(ExAstError::new(
                    RefusalCode::BadLiteral,
                    refusal_arm::BAD_LITERAL,
                    iri,
                    format!("negative ex:index {idx}"),
                ));
            }
            if !seen_indices.insert(idx) {
                return Err(ExAstError::new(
                    RefusalCode::DuplicateClause,
                    refusal_arm::DUPLICATE_CLAUSE,
                    subj,
                    format!("duplicate ex:index {idx} on predicate {pred}"),
                ));
            }
            keyed.push((idx, iri));
        }
        keyed.sort_by_key(|(idx, _)| *idx);
        Ok(keyed.into_iter().map(|(_, iri)| iri).collect())
    }

    fn enter(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<(), ExAstError> {
        if depth > MAX_EX_AST_DEPTH {
            return Err(ExAstError::new(
                RefusalCode::NestingDepth,
                refusal_arm::NESTING_DEPTH,
                node,
                format!("AST nesting depth {depth} exceeds MAX_EX_AST_DEPTH ({MAX_EX_AST_DEPTH})"),
            ));
        }
        *count += 1;
        if *count > MAX_EX_NODES {
            return Err(ExAstError::new(
                RefusalCode::NodeLimit,
                refusal_arm::NODE_LIMIT,
                node,
                format!("AST node count {count} exceeds MAX_EX_NODES ({MAX_EX_NODES})"),
            ));
        }
        if !active.insert(node.to_string()) {
            return Err(ExAstError::new(
                RefusalCode::MalformedAst,
                refusal_arm::MALFORMED_AST,
                node,
                format!("cycle detected at node {node}"),
            ));
        }
        Ok(())
    }

    fn decode_program(&self) -> Result<ExProgram, ExAstError> {
        let program_type = ex("Program");
        let mut roots: Vec<&str> = self
            .outgoing
            .iter()
            .filter_map(|(subj, preds)| {
                let is_prog = preds
                    .get(RDF_TYPE)
                    .map(|objs| {
                        objs.iter()
                            .any(|t| matches!(t, RdfTerm::Iri(i) if i == &program_type))
                    })
                    .unwrap_or(false);
                is_prog.then_some(subj.as_str())
            })
            .collect();
        roots.sort_unstable();

        let root = match roots.len() {
            0 => {
                return Err(ExAstError::new(
                    RefusalCode::MissingProperty,
                    refusal_arm::MISSING_PROPERTY,
                    "",
                    "no ex:Program root node found",
                ));
            }
            1 => roots[0],
            n => {
                return Err(ExAstError::new(
                    RefusalCode::DuplicateClause,
                    refusal_arm::DUPLICATE_CLAUSE,
                    roots[1],
                    format!("expected 1 ex:Program root node, found {n}"),
                ));
            }
        };

        self.check_depth_and_cycles(root)?;

        let mut active = HashSet::new();
        let mut count = 0usize;
        self.enter(root, 0, &mut active, &mut count)?;
        let _ = self.req_type(root)?;

        let mod_iris = self.ordered_iris(root, "module")?;
        let mut modules = Vec::with_capacity(mod_iris.len());
        for m_iri in mod_iris {
            modules.push(self.decode_module(&m_iri, 1, &mut active, &mut count)?);
        }
        active.remove(root);
        Ok(ExProgram { modules })
    }

    /// Iteratively checks nesting depth, total node visits, and cycles without
    /// growing the call stack.
    fn check_depth_and_cycles(&self, root: &str) -> Result<(), ExAstError> {
        let mut active: HashSet<&str> = HashSet::new();
        let mut count = 0usize;
        let mut queued = 1usize;
        let mut stack: Vec<(&str, usize, bool)> = vec![(root, 0, false)];

        while let Some((node, depth, exiting)) = stack.pop() {
            if exiting {
                active.remove(node);
                continue;
            }
            if depth > MAX_EX_AST_DEPTH {
                return Err(ExAstError::new(
                    RefusalCode::NestingDepth,
                    refusal_arm::NESTING_DEPTH,
                    node,
                    format!(
                        "AST nesting depth {depth} exceeds MAX_EX_AST_DEPTH ({MAX_EX_AST_DEPTH})"
                    ),
                ));
            }
            count += 1;
            if count > MAX_EX_NODES {
                return Err(ExAstError::new(
                    RefusalCode::NodeLimit,
                    refusal_arm::NODE_LIMIT,
                    node,
                    format!("AST node count {count} exceeds MAX_EX_NODES ({MAX_EX_NODES})"),
                ));
            }
            if !active.insert(node) {
                return Err(ExAstError::new(
                    RefusalCode::MalformedAst,
                    refusal_arm::MALFORMED_AST,
                    node,
                    format!("cycle detected at node {node}"),
                ));
            }
            stack.push((node, depth, true));
            if let Some(preds) = self.outgoing.get(node) {
                for (pred, objs) in preds {
                    if pred == RDF_TYPE {
                        continue;
                    }
                    for obj in objs {
                        if let RdfTerm::Iri(child) = obj {
                            if depth + 1 > MAX_EX_AST_DEPTH {
                                return Err(ExAstError::new(
                                    RefusalCode::NestingDepth,
                                    refusal_arm::NESTING_DEPTH,
                                    child.as_str(),
                                    format!(
                                        "AST nesting depth {} exceeds MAX_EX_AST_DEPTH ({MAX_EX_AST_DEPTH})",
                                        depth + 1
                                    ),
                                ));
                            }
                            queued += 1;
                            if queued > MAX_EX_NODES {
                                return Err(ExAstError::new(
                                    RefusalCode::NodeLimit,
                                    refusal_arm::NODE_LIMIT,
                                    child.as_str(),
                                    format!(
                                        "AST node count {queued} exceeds MAX_EX_NODES ({MAX_EX_NODES})"
                                    ),
                                ));
                            }
                            stack.push((child.as_str(), depth + 1, false));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn decode_module(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExModule, ExAstError> {
        self.enter(node, depth, active, count)?;
        self.expect_class(node, "Module")?;

        let name = ModuleName(self.req_str(node, "name")?);
        let moduledoc = self.opt_str(node, "moduledoc")?;

        let dir_iris = self.ordered_iris(node, "directive")?;
        let mut directives = Vec::with_capacity(dir_iris.len());
        for d in dir_iris {
            directives.push(self.decode_directive(&d, depth + 1, active, count)?);
        }

        let struct_def = match self.opt_iri(node, "structDef")? {
            Some(sd_iri) => {
                self.enter(&sd_iri, depth + 1, active, count)?;
                self.expect_class(&sd_iri, "StructDef")?;
                let field_iris = self.ordered_iris(&sd_iri, "field")?;
                let mut fields = Vec::with_capacity(field_iris.len());
                for f in field_iris {
                    fields.push(self.decode_struct_field(&f, depth + 2, active, count)?);
                }
                active.remove(&sd_iri);
                Some(fields)
            }
            None => None,
        };

        let attr_iris = self.ordered_iris(node, "attribute")?;
        let mut attributes = Vec::with_capacity(attr_iris.len());
        for a in attr_iris {
            self.enter(&a, depth + 1, active, count)?;
            self.expect_class(&a, "AttrPair")?;
            let a_name = Ident(self.req_str(&a, "name")?);
            let a_val_iri = self.req_iri(&a, "value")?;
            let a_val = self.decode_expr(&a_val_iri, depth + 2, active, count)?;
            active.remove(&a);
            attributes.push((a_name, a_val));
        }

        let fn_iris = self.ordered_iris(node, "function")?;
        let mut functions = Vec::with_capacity(fn_iris.len());
        for f in fn_iris {
            functions.push(self.decode_function(&f, depth + 1, active, count)?);
        }

        active.remove(node);
        Ok(ExModule {
            name,
            moduledoc,
            directives,
            struct_def,
            attributes,
            functions,
        })
    }

    fn decode_directive(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExDirective, ExAstError> {
        self.enter(node, depth, active, count)?;
        self.expect_class(node, "Directive")?;
        let kind_str = self.req_str(node, "kind")?;
        let kind = parse_directive_kind(&kind_str, node)?;
        let module = ModuleName(self.req_str(node, "module")?);
        let opts = self.opt_str(node, "opts")?;
        active.remove(node);
        Ok(ExDirective { kind, module, opts })
    }

    fn decode_struct_field(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExStructField, ExAstError> {
        self.enter(node, depth, active, count)?;
        self.expect_class(node, "StructField")?;
        let name = Ident(self.req_str(node, "name")?);
        let default = match self.opt_iri(node, "default")? {
            Some(d) => Some(self.decode_expr(&d, depth + 1, active, count)?),
            None => None,
        };
        active.remove(node);
        Ok(ExStructField { name, default })
    }

    fn decode_function(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExFunction, ExAstError> {
        self.enter(node, depth, active, count)?;
        self.expect_class(node, "Function")?;
        let kind_str = self.req_str(node, "kind")?;
        let kind = parse_def_kind(&kind_str, node)?;
        let name = Ident(self.req_str(node, "name")?);

        let param_iris = self.ordered_iris(node, "param")?;
        let mut params = Vec::with_capacity(param_iris.len());
        for p in param_iris {
            params.push(self.decode_pattern(&p, depth + 1, active, count)?);
        }

        let guard = match self.opt_iri(node, "guard")? {
            Some(g) => Some(self.decode_expr(&g, depth + 1, active, count)?),
            None => None,
        };
        let body_iri = self.req_iri(node, "body")?;
        let body = self.decode_expr(&body_iri, depth + 1, active, count)?;
        let doc = self.opt_str(node, "doc")?;
        let spec = self.opt_str(node, "spec")?;
        active.remove(node);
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

    fn decode_match_clause(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<MatchClause, ExAstError> {
        self.enter(node, depth, active, count)?;
        self.expect_class(node, "MatchClause")?;
        let pat_iri = self.req_iri(node, "pattern")?;
        let pattern = self.decode_pattern(&pat_iri, depth + 1, active, count)?;
        let guard = match self.opt_iri(node, "guard")? {
            Some(g) => Some(self.decode_expr(&g, depth + 1, active, count)?),
            None => None,
        };
        let body_iri = self.req_iri(node, "body")?;
        let body = self.decode_expr(&body_iri, depth + 1, active, count)?;
        active.remove(node);
        Ok(MatchClause {
            pattern,
            guard,
            body,
        })
    }

    fn decode_cond_clause(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<CondClause, ExAstError> {
        self.enter(node, depth, active, count)?;
        self.expect_class(node, "CondClause")?;
        let cond_iri = self.req_iri(node, "condition")?;
        let condition = self.decode_expr(&cond_iri, depth + 1, active, count)?;
        let body_iri = self.req_iri(node, "body")?;
        let body = self.decode_expr(&body_iri, depth + 1, active, count)?;
        active.remove(node);
        Ok(CondClause { condition, body })
    }

    fn decode_with_clause(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<WithClause, ExAstError> {
        self.enter(node, depth, active, count)?;
        self.expect_class(node, "WithClause")?;
        let pat_iri = self.req_iri(node, "pattern")?;
        let pattern = self.decode_pattern(&pat_iri, depth + 1, active, count)?;
        let expr_iri = self.req_iri(node, "expr")?;
        let expr = self.decode_expr(&expr_iri, depth + 1, active, count)?;
        active.remove(node);
        Ok(WithClause { pattern, expr })
    }

    fn decode_fn_clause(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<FnClause, ExAstError> {
        self.enter(node, depth, active, count)?;
        self.expect_class(node, "FnClause")?;
        let param_iris = self.ordered_iris(node, "param")?;
        let mut params = Vec::with_capacity(param_iris.len());
        for p in param_iris {
            params.push(self.decode_pattern(&p, depth + 1, active, count)?);
        }
        let guard = match self.opt_iri(node, "guard")? {
            Some(g) => Some(self.decode_expr(&g, depth + 1, active, count)?),
            None => None,
        };
        let body_iri = self.req_iri(node, "body")?;
        let body = self.decode_expr(&body_iri, depth + 1, active, count)?;
        active.remove(node);
        Ok(FnClause {
            params,
            guard,
            body,
        })
    }

    fn decode_literal(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExLiteral, ExAstError> {
        self.enter(node, depth, active, count)?;
        let ty = self.req_type(node)?;
        let local = ty.strip_prefix(EX_AST_NS).ok_or_else(|| {
            ExAstError::new(
                RefusalCode::UnsupportedNode,
                refusal_arm::UNSUPPORTED_NODE,
                node,
                format!("unsupported literal rdf:type {ty}"),
            )
        })?;
        let lit = match local {
            "IntLit" => ExLiteral::Integer(self.req_int(node, "value")?),
            "FloatLit" => ExLiteral::Float(self.req_str(node, "value")?),
            "StringLit" => ExLiteral::String(self.req_str(node, "value")?),
            "AtomLit" => ExLiteral::Atom(self.req_str(node, "value")?),
            "BoolLit" => ExLiteral::Bool(self.req_bool(node, "value")?),
            "NilLit" => ExLiteral::Nil,
            "CharlistLit" => ExLiteral::Charlist(self.req_str(node, "value")?),
            "SigilLit" => {
                let sigil_str = self.req_str(node, "sigil")?;
                let mut chars = sigil_str.chars();
                let sigil = chars.next().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        node,
                        "empty ex:sigil string",
                    )
                })?;
                if chars.next().is_some() {
                    return Err(ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        node,
                        format!("ex:sigil must be a single character, got '{sigil_str}'"),
                    ));
                }
                let body = self.req_str(node, "body")?;
                let modifiers = self.req_str(node, "modifiers")?;
                ExLiteral::Sigil {
                    sigil,
                    body,
                    modifiers,
                }
            }
            _ => {
                return Err(ExAstError::new(
                    RefusalCode::UnsupportedNode,
                    refusal_arm::UNSUPPORTED_NODE,
                    node,
                    format!("unsupported literal node type {ty}"),
                ));
            }
        };
        active.remove(node);
        Ok(lit)
    }

    fn decode_pattern(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExPattern, ExAstError> {
        self.enter(node, depth, active, count)?;
        let ty = self.req_type(node)?;
        let local = ty.strip_prefix(EX_AST_NS).ok_or_else(|| {
            ExAstError::new(
                RefusalCode::UnsupportedNode,
                refusal_arm::UNSUPPORTED_NODE,
                node,
                format!("unsupported pattern rdf:type {ty}"),
            )
        })?;
        let pat = match local {
            "PatVar" => ExPattern::Var(self.req_str(node, "name")?),
            "PatWildcard" => ExPattern::Wildcard,
            "PatLit" => {
                let l_iri = self.req_iri(node, "literal")?;
                ExPattern::Lit(self.decode_literal(&l_iri, depth + 1, active, count)?)
            }
            "PatTuple" => {
                let iris = self.ordered_iris(node, "item")?;
                let mut items = Vec::with_capacity(iris.len());
                for i in iris {
                    items.push(self.decode_pattern(&i, depth + 1, active, count)?);
                }
                ExPattern::Tuple(items)
            }
            "PatList" => {
                let iris = self.ordered_iris(node, "item")?;
                let mut items = Vec::with_capacity(iris.len());
                for i in iris {
                    items.push(self.decode_pattern(&i, depth + 1, active, count)?);
                }
                let tail = match self.opt_iri(node, "tail")? {
                    Some(t) => Some(Box::new(self.decode_pattern(
                        &t,
                        depth + 1,
                        active,
                        count,
                    )?)),
                    None => None,
                };
                ExPattern::List(items, tail)
            }
            "PatMap" => {
                let iris = self.ordered_iris(node, "entry")?;
                let mut entries = Vec::with_capacity(iris.len());
                for e in iris {
                    self.enter(&e, depth + 1, active, count)?;
                    self.expect_class(&e, "LitPatPair")?;
                    let k_iri = self.req_iri(&e, "key")?;
                    let v_iri = self.req_iri(&e, "value")?;
                    let k = self.decode_literal(&k_iri, depth + 2, active, count)?;
                    let v = self.decode_pattern(&v_iri, depth + 2, active, count)?;
                    active.remove(&e);
                    entries.push((k, v));
                }
                ExPattern::Map(entries)
            }
            "PatPin" => ExPattern::Pin(self.req_str(node, "name")?),
            "PatMatch" => {
                let l_iri = self.req_iri(node, "left")?;
                let r_iri = self.req_iri(node, "right")?;
                let l = self.decode_pattern(&l_iri, depth + 1, active, count)?;
                let r = self.decode_pattern(&r_iri, depth + 1, active, count)?;
                ExPattern::Match(Box::new(l), Box::new(r))
            }
            "PatStruct" => {
                let module = ModuleName(self.req_str(node, "module")?);
                let iris = self.ordered_iris(node, "field")?;
                let mut fields = Vec::with_capacity(iris.len());
                for f in iris {
                    self.enter(&f, depth + 1, active, count)?;
                    self.expect_class(&f, "IdentPatPair")?;
                    let f_name = Ident(self.req_str(&f, "name")?);
                    let v_iri = self.req_iri(&f, "value")?;
                    let v = self.decode_pattern(&v_iri, depth + 2, active, count)?;
                    active.remove(&f);
                    fields.push((f_name, v));
                }
                ExPattern::Struct { module, fields }
            }
            _ => {
                return Err(ExAstError::new(
                    RefusalCode::UnsupportedNode,
                    refusal_arm::UNSUPPORTED_NODE,
                    node,
                    format!("unsupported pattern node type {ty}"),
                ));
            }
        };
        active.remove(node);
        Ok(pat)
    }

    fn decode_expr(
        &self,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExExpr, ExAstError> {
        self.enter(node, depth, active, count)?;
        let ty = self.req_type(node)?;
        let local = ty.strip_prefix(EX_AST_NS).ok_or_else(|| {
            ExAstError::new(
                RefusalCode::UnsupportedNode,
                refusal_arm::UNSUPPORTED_NODE,
                node,
                format!("unsupported expression rdf:type {ty}"),
            )
        })?;
        let expr = self.decode_expr_by_local(local, &ty, node, depth, active, count)?;
        active.remove(node);
        Ok(expr)
    }

    fn decode_expr_by_local(
        &self,
        local: &str,
        ty: &str,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExExpr, ExAstError> {
        match local {
            "ExprVar" | "ExprLit" | "ExprAlias" | "ExprTuple" | "ExprList" | "ExprModuleAttr"
            | "ExprRaise" => self.decode_expr_basic(local, node, depth, active, count),
            "ExprMap" | "ExprKeyword" | "ExprStruct" | "ExprUnary" | "ExprBinary" | "ExprPipe"
            | "ExprAccess" => self.decode_expr_compound(local, node, depth, active, count),
            "ExprCall" | "ExprRemoteCall" | "ExprCase" | "ExprCond" | "ExprWith" | "ExprIf"
            | "ExprFn" | "ExprBlock" => self.decode_expr_control(local, node, depth, active, count),
            _ => Err(ExAstError::new(
                RefusalCode::UnsupportedNode,
                refusal_arm::UNSUPPORTED_NODE,
                node,
                format!("unsupported expression node type {ty}"),
            )),
        }
    }

    fn decode_expr_basic(
        &self,
        local: &str,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExExpr, ExAstError> {
        match local {
            "ExprVar" => Ok(ExExpr::Var(self.req_str(node, "name")?)),
            "ExprLit" => {
                let l_iri = self.req_iri(node, "literal")?;
                Ok(ExExpr::Lit(self.decode_literal(
                    &l_iri,
                    depth + 1,
                    active,
                    count,
                )?))
            }
            "ExprAlias" => Ok(ExExpr::Alias(ModuleName(self.req_str(node, "module")?))),
            "ExprTuple" => {
                let iris = self.ordered_iris(node, "item")?;
                let mut items = Vec::with_capacity(iris.len());
                for i in iris {
                    items.push(self.decode_expr(&i, depth + 1, active, count)?);
                }
                Ok(ExExpr::Tuple(items))
            }
            "ExprList" => {
                let iris = self.ordered_iris(node, "item")?;
                let mut items = Vec::with_capacity(iris.len());
                for i in iris {
                    items.push(self.decode_expr(&i, depth + 1, active, count)?);
                }
                let tail = match self.opt_iri(node, "tail")? {
                    Some(t) => Some(Box::new(self.decode_expr(&t, depth + 1, active, count)?)),
                    None => None,
                };
                Ok(ExExpr::List(items, tail))
            }
            "ExprModuleAttr" => {
                let name = Ident(self.req_str(node, "name")?);
                let value = match self.opt_iri(node, "value")? {
                    Some(v) => Some(Box::new(self.decode_expr(&v, depth + 1, active, count)?)),
                    None => None,
                };
                Ok(ExExpr::ModuleAttr { name, value })
            }
            "ExprRaise" => {
                let m_iri = self.req_iri(node, "message")?;
                let message = self.decode_expr(&m_iri, depth + 1, active, count)?;
                Ok(ExExpr::Raise {
                    message: Box::new(message),
                })
            }
            _ => unreachable!("handled by decode_expr_by_local"),
        }
    }

    fn decode_expr_compound(
        &self,
        local: &str,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExExpr, ExAstError> {
        match local {
            "ExprMap" => {
                let iris = self.ordered_iris(node, "entry")?;
                let mut entries = Vec::with_capacity(iris.len());
                for e in iris {
                    self.enter(&e, depth + 1, active, count)?;
                    self.expect_class(&e, "ExprPair")?;
                    let k_iri = self.req_iri(&e, "key")?;
                    let v_iri = self.req_iri(&e, "value")?;
                    let k = self.decode_expr(&k_iri, depth + 2, active, count)?;
                    let v = self.decode_expr(&v_iri, depth + 2, active, count)?;
                    active.remove(&e);
                    entries.push((k, v));
                }
                Ok(ExExpr::Map(entries))
            }
            "ExprKeyword" => {
                let iris = self.ordered_iris(node, "entry")?;
                let mut entries = Vec::with_capacity(iris.len());
                for e in iris {
                    self.enter(&e, depth + 1, active, count)?;
                    self.expect_class(&e, "IdentExprPair")?;
                    let k = Ident(self.req_str(&e, "name")?);
                    let v_iri = self.req_iri(&e, "value")?;
                    let v = self.decode_expr(&v_iri, depth + 2, active, count)?;
                    active.remove(&e);
                    entries.push((k, v));
                }
                Ok(ExExpr::Keyword(entries))
            }
            "ExprStruct" => {
                let module = ModuleName(self.req_str(node, "module")?);
                let iris = self.ordered_iris(node, "field")?;
                let mut fields = Vec::with_capacity(iris.len());
                for f in iris {
                    self.enter(&f, depth + 1, active, count)?;
                    self.expect_class(&f, "IdentExprPair")?;
                    let k = Ident(self.req_str(&f, "name")?);
                    let v_iri = self.req_iri(&f, "value")?;
                    let v = self.decode_expr(&v_iri, depth + 2, active, count)?;
                    active.remove(&f);
                    fields.push((k, v));
                }
                Ok(ExExpr::Struct { module, fields })
            }
            "ExprUnary" => {
                let op = parse_unary_op(&self.req_str(node, "op")?, node)?;
                let inner_iri = self.req_iri(node, "expr")?;
                let inner = self.decode_expr(&inner_iri, depth + 1, active, count)?;
                Ok(ExExpr::Unary {
                    op,
                    expr: Box::new(inner),
                })
            }
            "ExprBinary" => {
                let op = parse_binary_op(&self.req_str(node, "op")?, node)?;
                let l_iri = self.req_iri(node, "left")?;
                let r_iri = self.req_iri(node, "right")?;
                let left = self.decode_expr(&l_iri, depth + 1, active, count)?;
                let right = self.decode_expr(&r_iri, depth + 1, active, count)?;
                Ok(ExExpr::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                })
            }
            "ExprPipe" => {
                let l_iri = self.req_iri(node, "left")?;
                let r_iri = self.req_iri(node, "right")?;
                let left = self.decode_expr(&l_iri, depth + 1, active, count)?;
                let right = self.decode_expr(&r_iri, depth + 1, active, count)?;
                Ok(ExExpr::Pipe {
                    left: Box::new(left),
                    right: Box::new(right),
                })
            }
            "ExprAccess" => {
                let t_iri = self.req_iri(node, "target")?;
                let k_iri = self.req_iri(node, "key")?;
                let target = self.decode_expr(&t_iri, depth + 1, active, count)?;
                let key = self.decode_expr(&k_iri, depth + 1, active, count)?;
                Ok(ExExpr::Access {
                    target: Box::new(target),
                    key: Box::new(key),
                })
            }
            _ => unreachable!("handled by decode_expr_by_local"),
        }
    }

    fn decode_expr_control(
        &self,
        local: &str,
        node: &str,
        depth: usize,
        active: &mut HashSet<String>,
        count: &mut usize,
    ) -> Result<ExExpr, ExAstError> {
        match local {
            "ExprCall" => {
                let name = Ident(self.req_str(node, "name")?);
                let iris = self.ordered_iris(node, "arg")?;
                let mut args = Vec::with_capacity(iris.len());
                for a in iris {
                    args.push(self.decode_expr(&a, depth + 1, active, count)?);
                }
                Ok(ExExpr::Call { name, args })
            }
            "ExprRemoteCall" => {
                let module = ModuleName(self.req_str(node, "module")?);
                let name = Ident(self.req_str(node, "name")?);
                let iris = self.ordered_iris(node, "arg")?;
                let mut args = Vec::with_capacity(iris.len());
                for a in iris {
                    args.push(self.decode_expr(&a, depth + 1, active, count)?);
                }
                Ok(ExExpr::RemoteCall { module, name, args })
            }
            "ExprCase" => {
                let s_iri = self.req_iri(node, "subject")?;
                let subject = self.decode_expr(&s_iri, depth + 1, active, count)?;
                let c_iris = self.ordered_iris(node, "clause")?;
                let mut clauses = Vec::with_capacity(c_iris.len());
                for c in c_iris {
                    clauses.push(self.decode_match_clause(&c, depth + 1, active, count)?);
                }
                Ok(ExExpr::Case {
                    subject: Box::new(subject),
                    clauses,
                })
            }
            "ExprCond" => {
                let c_iris = self.ordered_iris(node, "clause")?;
                let mut clauses = Vec::with_capacity(c_iris.len());
                for c in c_iris {
                    clauses.push(self.decode_cond_clause(&c, depth + 1, active, count)?);
                }
                Ok(ExExpr::Cond { clauses })
            }
            "ExprWith" => {
                let c_iris = self.ordered_iris(node, "clause")?;
                let mut clauses = Vec::with_capacity(c_iris.len());
                for c in c_iris {
                    clauses.push(self.decode_with_clause(&c, depth + 1, active, count)?);
                }
                let b_iri = self.req_iri(node, "body")?;
                let body = self.decode_expr(&b_iri, depth + 1, active, count)?;
                let e_iris = self.ordered_iris(node, "elseClause")?;
                let mut else_clauses = Vec::with_capacity(e_iris.len());
                for c in e_iris {
                    else_clauses.push(self.decode_match_clause(&c, depth + 1, active, count)?);
                }
                Ok(ExExpr::With {
                    clauses,
                    body: Box::new(body),
                    else_clauses,
                })
            }
            "ExprIf" => {
                let c_iri = self.req_iri(node, "cond")?;
                let t_iri = self.req_iri(node, "then")?;
                let cond = self.decode_expr(&c_iri, depth + 1, active, count)?;
                let then_branch = self.decode_expr(&t_iri, depth + 1, active, count)?;
                let else_branch = match self.opt_iri(node, "else")? {
                    Some(e) => Some(Box::new(self.decode_expr(&e, depth + 1, active, count)?)),
                    None => None,
                };
                Ok(ExExpr::If {
                    cond: Box::new(cond),
                    then_branch: Box::new(then_branch),
                    else_branch,
                })
            }
            "ExprFn" => {
                let c_iris = self.ordered_iris(node, "clause")?;
                let mut clauses = Vec::with_capacity(c_iris.len());
                for c in c_iris {
                    clauses.push(self.decode_fn_clause(&c, depth + 1, active, count)?);
                }
                Ok(ExExpr::Fn { clauses })
            }
            "ExprBlock" => {
                let iris = self.ordered_iris(node, "item")?;
                let mut items = Vec::with_capacity(iris.len());
                for i in iris {
                    items.push(self.decode_expr(&i, depth + 1, active, count)?);
                }
                Ok(ExExpr::Block(items))
            }
            _ => unreachable!("handled by decode_expr_by_local"),
        }
    }
}

fn parse_directive_kind(s: &str, node: &str) -> Result<DirectiveKind, ExAstError> {
    match s {
        "alias" => Ok(DirectiveKind::Alias),
        "import" => Ok(DirectiveKind::Import),
        "require" => Ok(DirectiveKind::Require),
        "use" => Ok(DirectiveKind::Use),
        _ => Err(ExAstError::new(
            RefusalCode::BadLiteral,
            refusal_arm::BAD_LITERAL,
            node,
            format!("unknown directive kind '{s}'"),
        )),
    }
}

fn parse_def_kind(s: &str, node: &str) -> Result<DefKind, ExAstError> {
    match s {
        "def" => Ok(DefKind::Def),
        "defp" => Ok(DefKind::Defp),
        "defmacro" => Ok(DefKind::Defmacro),
        "defmacrop" => Ok(DefKind::Defmacrop),
        _ => Err(ExAstError::new(
            RefusalCode::BadLiteral,
            refusal_arm::BAD_LITERAL,
            node,
            format!("unknown def kind '{s}'"),
        )),
    }
}

fn parse_unary_op(s: &str, node: &str) -> Result<UnaryOp, ExAstError> {
    UnaryOp::parse_str(s).ok_or_else(|| {
        ExAstError::new(
            RefusalCode::BadLiteral,
            refusal_arm::BAD_LITERAL,
            node,
            format!("unknown unary operator '{s}'"),
        )
    })
}

fn parse_binary_op(s: &str, node: &str) -> Result<BinaryOp, ExAstError> {
    BinaryOp::parse_str(s).ok_or_else(|| {
        ExAstError::new(
            RefusalCode::BadLiteral,
            refusal_arm::BAD_LITERAL,
            node,
            format!("unknown binary operator '{s}'"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_program() -> ExProgram {
        ExProgram {
            modules: vec![ExModule {
                name: ModuleName("MyApp.Math".to_string()),
                moduledoc: Some("Math helpers.\nLine 2 \"quoted\" \\ end".to_string()),
                directives: vec![ExDirective {
                    kind: DirectiveKind::Alias,
                    module: ModuleName("MyApp.Core".to_string()),
                    opts: Some("as: Core".to_string()),
                }],
                struct_def: Some(vec![
                    ExStructField {
                        name: Ident("x".to_string()),
                        default: Some(ExExpr::Lit(ExLiteral::Integer(0))),
                    },
                    ExStructField {
                        name: Ident("label".to_string()),
                        default: None,
                    },
                ]),
                attributes: vec![(
                    Ident("version".to_string()),
                    ExExpr::Lit(ExLiteral::String("1.0".to_string())),
                )],
                functions: vec![ExFunction {
                    kind: DefKind::Def,
                    name: Ident("compute".to_string()),
                    params: vec![
                        ExPattern::Var("a".to_string()),
                        ExPattern::Struct {
                            module: ModuleName("MyApp.Math".to_string()),
                            fields: vec![(Ident("x".to_string()), ExPattern::Wildcard)],
                        },
                    ],
                    guard: Some(ExExpr::Binary {
                        op: BinaryOp::Gt,
                        left: Box::new(ExExpr::Var("a".to_string())),
                        right: Box::new(ExExpr::Lit(ExLiteral::Integer(0))),
                    }),
                    body: ExExpr::Block(vec![
                        ExExpr::Case {
                            subject: Box::new(ExExpr::Var("a".to_string())),
                            clauses: vec![MatchClause {
                                pattern: ExPattern::List(
                                    vec![ExPattern::Pin("h".to_string())],
                                    Some(Box::new(ExPattern::Var("t".to_string()))),
                                ),
                                guard: None,
                                body: ExExpr::Lit(ExLiteral::Sigil {
                                    sigil: 'r',
                                    body: "abc\\d+".to_string(),
                                    modifiers: "i".to_string(),
                                }),
                            }],
                        },
                        ExExpr::If {
                            cond: Box::new(ExExpr::Lit(ExLiteral::Bool(true))),
                            then_branch: Box::new(ExExpr::Lit(ExLiteral::Float(
                                "3.14".to_string(),
                            ))),
                            else_branch: Some(Box::new(ExExpr::Lit(ExLiteral::Nil))),
                        },
                    ]),
                    doc: Some("Computes a value.".to_string()),
                    spec: Some("compute(integer(), t()) :: float() | nil".to_string()),
                }],
            }],
        }
    }

    #[test]
    fn round_trip_program_is_lossless_and_deterministic() {
        let program = sample_program();
        let t1 = to_turtle(&program);
        let t2 = to_turtle(&program);
        assert_eq!(t1, t2);
        assert!(!t1.contains("_:"));
        assert!(t1.contains("@prefix ex: <http://graphlaw.org/elixir-ast#> ."));
        assert!(t1.contains("@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> ."));
        assert!(t1.contains("@prefix xsd: <http://www.w3.org/2001/XMLSchema#> ."));
        assert!(t1.contains("ex:index"));

        let decoded = from_turtle(&t1).expect("decode should succeed");
        assert_eq!(decoded, program);
    }

    #[test]
    fn rejects_unknown_node_type() {
        let ttl = r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:BogusNode .
<http://graphlaw.org/elixir-ast/n/1> ex:index "0"^^xsd:integer .
"#;
        let err = from_turtle(ttl).expect_err("must reject unknown type");
        assert_eq!(err.code, RefusalCode::UnsupportedNode);
    }

    #[test]
    fn rejects_missing_required_property() {
        let ttl = r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index "0"^^xsd:integer .
"#;
        let err = from_turtle(ttl).expect_err("must reject missing name");
        assert_eq!(err.code, RefusalCode::MissingProperty);
    }

    #[test]
    fn rejects_duplicate_single_valued_predicate() {
        let ttl = r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/1> ex:name "A"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:name "B"^^xsd:string .
"#;
        let err = from_turtle(ttl).expect_err("must reject duplicate ex:name");
        assert_eq!(err.code, RefusalCode::DuplicateClause);
    }

    #[test]
    fn rejects_bad_literal_datatype() {
        let ttl = r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index "zero"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:name "A"^^xsd:string .
"#;
        let err = from_turtle(ttl).expect_err("must reject bad datatype");
        assert_eq!(err.code, RefusalCode::BadLiteral);
    }

    #[test]
    fn rejects_cycle() {
        let ttl = r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/1> ex:name "A"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:function <http://graphlaw.org/elixir-ast/n/2> .
<http://graphlaw.org/elixir-ast/n/2> rdf:type ex:Function .
<http://graphlaw.org/elixir-ast/n/2> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/2> ex:kind "def"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:name "loop"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:body <http://graphlaw.org/elixir-ast/n/3> .
<http://graphlaw.org/elixir-ast/n/3> rdf:type ex:ExprRaise .
<http://graphlaw.org/elixir-ast/n/3> ex:message <http://graphlaw.org/elixir-ast/n/3> .
"#;
        let err = from_turtle(ttl).expect_err("must reject self-cycle");
        assert_eq!(err.code, RefusalCode::MalformedAst);
    }

    #[test]
    fn rejects_unknown_unary_operator() {
        let ttl = r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/1> ex:name "A"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:function <http://graphlaw.org/elixir-ast/n/2> .
<http://graphlaw.org/elixir-ast/n/2> rdf:type ex:Function .
<http://graphlaw.org/elixir-ast/n/2> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/2> ex:kind "def"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:name "f"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:body <http://graphlaw.org/elixir-ast/n/3> .
<http://graphlaw.org/elixir-ast/n/3> rdf:type ex:ExprUnary .
<http://graphlaw.org/elixir-ast/n/3> ex:op "unknown_op"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/3> ex:expr <http://graphlaw.org/elixir-ast/n/4> .
<http://graphlaw.org/elixir-ast/n/4> rdf:type ex:ExprVar .
<http://graphlaw.org/elixir-ast/n/4> ex:name "x"^^xsd:string .
"#;
        let err = from_turtle(ttl).expect_err("must reject unknown unary op");
        assert_eq!(err.code, RefusalCode::BadLiteral);
    }

    #[test]
    fn rejects_unknown_binary_operator() {
        let ttl = r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/1> ex:name "A"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:function <http://graphlaw.org/elixir-ast/n/2> .
<http://graphlaw.org/elixir-ast/n/2> rdf:type ex:Function .
<http://graphlaw.org/elixir-ast/n/2> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/2> ex:kind "def"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:name "f"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:body <http://graphlaw.org/elixir-ast/n/3> .
<http://graphlaw.org/elixir-ast/n/3> rdf:type ex:ExprBinary .
<http://graphlaw.org/elixir-ast/n/3> ex:op "unknown_op"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/3> ex:left <http://graphlaw.org/elixir-ast/n/4> .
<http://graphlaw.org/elixir-ast/n/3> ex:right <http://graphlaw.org/elixir-ast/n/5> .
<http://graphlaw.org/elixir-ast/n/4> rdf:type ex:ExprVar .
<http://graphlaw.org/elixir-ast/n/4> ex:name "a"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/5> rdf:type ex:ExprVar .
<http://graphlaw.org/elixir-ast/n/5> ex:name "b"^^xsd:string .
"#;
        let err = from_turtle(ttl).expect_err("must reject unknown binary op");
        assert_eq!(err.code, RefusalCode::BadLiteral);
    }

    #[test]
    fn rejects_excessive_nesting_depth() {
        let mut ttl = String::from(
            r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/1> ex:name "A"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:function <http://graphlaw.org/elixir-ast/n/2> .
<http://graphlaw.org/elixir-ast/n/2> rdf:type ex:Function .
<http://graphlaw.org/elixir-ast/n/2> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/2> ex:kind "def"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:name "deep"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:body <http://graphlaw.org/elixir-ast/n/3> .
"#,
        );
        let depth = MAX_EX_AST_DEPTH + 2;
        for i in 0..depth {
            let cur = 3 + i;
            let next = cur + 1;
            ttl.push_str(&format!(
                "<http://graphlaw.org/elixir-ast/n/{cur}> rdf:type ex:ExprRaise .\n\
                 <http://graphlaw.org/elixir-ast/n/{cur}> ex:message <http://graphlaw.org/elixir-ast/n/{next}> .\n"
            ));
        }
        let leaf = 3 + depth;
        ttl.push_str(&format!(
            "<http://graphlaw.org/elixir-ast/n/{leaf}> rdf:type ex:ExprVar .\n\
             <http://graphlaw.org/elixir-ast/n/{leaf}> ex:name \"x\"^^xsd:string .\n"
        ));
        let err = from_turtle(&ttl).expect_err("must reject excessive nesting depth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn accepts_diamond_dag_shared_node() {
        let ttl = r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/1> ex:name "A"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:function <http://graphlaw.org/elixir-ast/n/2> .
<http://graphlaw.org/elixir-ast/n/2> rdf:type ex:Function .
<http://graphlaw.org/elixir-ast/n/2> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/2> ex:kind "def"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:name "dup"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:body <http://graphlaw.org/elixir-ast/n/3> .
<http://graphlaw.org/elixir-ast/n/3> rdf:type ex:ExprBinary .
<http://graphlaw.org/elixir-ast/n/3> ex:op "+"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/3> ex:left <http://graphlaw.org/elixir-ast/n/4> .
<http://graphlaw.org/elixir-ast/n/3> ex:right <http://graphlaw.org/elixir-ast/n/4> .
<http://graphlaw.org/elixir-ast/n/4> rdf:type ex:ExprVar .
<http://graphlaw.org/elixir-ast/n/4> ex:name "x"^^xsd:string .
"#;
        let program = from_turtle(ttl).expect("diamond DAG must not be rejected as a cycle");
        assert_eq!(
            program.modules[0].functions[0].body,
            ExExpr::Binary {
                op: BinaryOp::Add,
                left: Box::new(ExExpr::Var("x".to_string())),
                right: Box::new(ExExpr::Var("x".to_string())),
            }
        );
    }

    #[test]
    fn rejects_two_node_cycle() {
        let ttl = r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/1> .
<http://graphlaw.org/elixir-ast/n/1> rdf:type ex:Module .
<http://graphlaw.org/elixir-ast/n/1> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/1> ex:name "A"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/1> ex:function <http://graphlaw.org/elixir-ast/n/2> .
<http://graphlaw.org/elixir-ast/n/2> rdf:type ex:Function .
<http://graphlaw.org/elixir-ast/n/2> ex:index "0"^^xsd:integer .
<http://graphlaw.org/elixir-ast/n/2> ex:kind "def"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:name "loop2"^^xsd:string .
<http://graphlaw.org/elixir-ast/n/2> ex:body <http://graphlaw.org/elixir-ast/n/3> .
<http://graphlaw.org/elixir-ast/n/3> rdf:type ex:ExprRaise .
<http://graphlaw.org/elixir-ast/n/3> ex:message <http://graphlaw.org/elixir-ast/n/4> .
<http://graphlaw.org/elixir-ast/n/4> rdf:type ex:ExprRaise .
<http://graphlaw.org/elixir-ast/n/4> ex:message <http://graphlaw.org/elixir-ast/n/3> .
"#;
        let err = from_turtle(ttl).expect_err("must reject two-node cycle");
        assert_eq!(err.code, RefusalCode::MalformedAst);
    }

    #[test]
    fn rejects_node_count_exceeding_budget_in_from_turtle() {
        let mut ttl = String::from(
            r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
"#,
        );
        for i in 1..=MAX_EX_NODES {
            ttl.push_str(&format!(
                "<http://graphlaw.org/elixir-ast/n/{i}> rdf:type ex:ExprVar .\n"
            ));
        }
        let err = from_turtle(&ttl).expect_err("must reject node count > MAX_EX_NODES");
        assert_eq!(err.code, RefusalCode::NodeLimit);
    }

    #[test]
    fn rejects_excessive_fanout_node_budget() {
        let mut ttl = String::from(
            r#"
@prefix ex: <http://graphlaw.org/elixir-ast#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
<http://graphlaw.org/elixir-ast/n/0> rdf:type ex:Program .
"#,
        );
        for i in 1..=MAX_EX_NODES {
            ttl.push_str(&format!(
                "<http://graphlaw.org/elixir-ast/n/0> ex:module <http://graphlaw.org/elixir-ast/n/{i}> .\n"
            ));
        }
        let err = from_turtle(&ttl).expect_err("must reject fanout exceeding MAX_EX_NODES");
        assert_eq!(err.code, RefusalCode::NodeLimit);
    }
}
