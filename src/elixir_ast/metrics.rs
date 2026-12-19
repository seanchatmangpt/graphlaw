//! Deterministic AST metrics and unsafe-call census for Elixir AST programs.
//!
//! Computes structural counts (modules, functions, directives, nodes, nesting
//! depth), branch and cyclomatic complexity counts, and collects every unsafe
//! remote call site flagged by [`super::validate::is_unsafe_remote_call`].

use serde_json::{Value, json};

use super::ast::{ExExpr, ExFunction, ExModule, ExPattern, ExProgram, FnClause, MatchClause};
use super::validate::is_unsafe_remote_call;

/// A single unsafe remote call site discovered during AST analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsafeCallSite {
    /// Enclosing module name containing the unsafe call.
    pub module: String,
    /// Enclosing function or macro name, or empty if inside a module attribute
    /// or struct default outside any function.
    pub function: String,
    /// Qualified target call formatted as `Module.function`.
    pub target: String,
}

/// Deterministic structural metrics and safety census for an Elixir AST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AstMetrics {
    /// Number of modules analyzed.
    pub module_count: usize,
    /// Total number of function and macro definitions.
    pub function_count: usize,
    /// Total number of module directives (`alias`, `import`, `require`, `use`).
    pub directive_count: usize,
    /// Total number of AST nodes visited.
    pub node_count: usize,
    /// Maximum nesting depth reached during traversal.
    pub max_depth: usize,
    /// Total number of branching constructs (`if`, `case` clause, `cond`
    /// clause, `with` clause, and `MatchClause` guard).
    pub branch_count: usize,
    /// Aggregate cyclomatic complexity (`function_count + branch_count`, `0`
    /// for an empty program).
    pub cyclomatic_complexity: usize,
    /// Unsafe remote call sites discovered in traversal order.
    pub unsafe_calls: Vec<UnsafeCallSite>,
}

impl AstMetrics {
    /// Serializes these metrics to a deterministic [`serde_json::Value`].
    #[must_use]
    pub fn to_json(&self) -> Value {
        let unsafe_calls: Vec<Value> = self
            .unsafe_calls
            .iter()
            .map(|site| {
                json!({
                    "module": site.module,
                    "function": site.function,
                    "target": site.target,
                })
            })
            .collect();

        json!({
            "module_count": self.module_count,
            "function_count": self.function_count,
            "directive_count": self.directive_count,
            "node_count": self.node_count,
            "max_depth": self.max_depth,
            "branch_count": self.branch_count,
            "cyclomatic_complexity": self.cyclomatic_complexity,
            "unsafe_calls": unsafe_calls,
        })
    }
}

/// Computes deterministic AST metrics and safety census for an entire program.
#[must_use]
pub fn analyze_program(p: &ExProgram) -> AstMetrics {
    let mut walker = MetricsWalker::new();
    let mut function_count = 0usize;
    let mut directive_count = 0usize;

    for module in &p.modules {
        function_count += module.functions.len();
        directive_count += module.directives.len();
        walker.visit_module(module, 1);
    }

    let module_count = p.modules.len();
    let cyclomatic_complexity = if module_count == 0 {
        0
    } else {
        function_count + walker.branch_count
    };

    AstMetrics {
        module_count,
        function_count,
        directive_count,
        node_count: walker.node_count,
        max_depth: walker.max_depth,
        branch_count: walker.branch_count,
        cyclomatic_complexity,
        unsafe_calls: walker.unsafe_calls,
    }
}

/// Computes deterministic AST metrics and safety census for a single module.
#[must_use]
pub fn analyze_module(m: &ExModule) -> AstMetrics {
    let mut walker = MetricsWalker::new();
    walker.visit_module(m, 1);

    let function_count = m.functions.len();
    let directive_count = m.directives.len();

    AstMetrics {
        module_count: 1,
        function_count,
        directive_count,
        node_count: walker.node_count,
        max_depth: walker.max_depth,
        branch_count: walker.branch_count,
        cyclomatic_complexity: function_count + walker.branch_count,
        unsafe_calls: walker.unsafe_calls,
    }
}

struct MetricsWalker {
    node_count: usize,
    max_depth: usize,
    branch_count: usize,
    unsafe_calls: Vec<UnsafeCallSite>,
    current_module: String,
    current_function: String,
}

impl MetricsWalker {
    fn new() -> Self {
        Self {
            node_count: 0,
            max_depth: 0,
            branch_count: 0,
            unsafe_calls: Vec::new(),
            current_module: String::new(),
            current_function: String::new(),
        }
    }

    fn bump_node(&mut self, depth: usize) {
        self.node_count += 1;
        if depth > self.max_depth {
            self.max_depth = depth;
        }
    }

    fn visit_module(&mut self, m: &ExModule, depth: usize) {
        self.current_module = m.name.as_str().to_owned();
        self.current_function.clear();
        self.bump_node(depth);

        for _directive in &m.directives {
            self.bump_node(depth + 1);
        }

        if let Some(fields) = &m.struct_def {
            for field in fields {
                self.bump_node(depth + 1);
                if let Some(default) = &field.default {
                    self.visit_expr(default, depth + 2);
                }
            }
        }

        for (_attr_name, value) in &m.attributes {
            self.bump_node(depth + 1);
            self.visit_expr(value, depth + 2);
        }

        for func in &m.functions {
            self.visit_function(func, depth + 1);
        }
        self.current_function.clear();
    }

    fn visit_function(&mut self, f: &ExFunction, depth: usize) {
        self.current_function = f.name.as_str().to_owned();
        self.bump_node(depth);

        for param in &f.params {
            self.visit_pattern(param, depth + 1);
        }
        if let Some(guard) = &f.guard {
            self.visit_expr(guard, depth + 1);
        }
        self.visit_expr(&f.body, depth + 1);
    }

    fn visit_pattern(&mut self, pattern: &ExPattern, depth: usize) {
        self.bump_node(depth);
        match pattern {
            ExPattern::Var(_) | ExPattern::Wildcard | ExPattern::Lit(_) | ExPattern::Pin(_) => {}
            ExPattern::Tuple(items) => {
                for item in items {
                    self.visit_pattern(item, depth + 1);
                }
            }
            ExPattern::List(items, tail) => {
                for item in items {
                    self.visit_pattern(item, depth + 1);
                }
                if let Some(tail_pat) = tail {
                    self.visit_pattern(tail_pat, depth + 1);
                }
            }
            ExPattern::Map(entries) => {
                for (_key, value) in entries {
                    self.visit_pattern(value, depth + 1);
                }
            }
            ExPattern::Match(left, right) => {
                self.visit_pattern(left, depth + 1);
                self.visit_pattern(right, depth + 1);
            }
            ExPattern::Struct { fields, .. } => {
                for (_field_name, pat) in fields {
                    self.visit_pattern(pat, depth + 1);
                }
            }
        }
    }

    fn visit_expr(&mut self, expr: &ExExpr, depth: usize) {
        self.bump_node(depth);
        match expr {
            ExExpr::Var(_) | ExExpr::Lit(_) | ExExpr::Alias(_) => {}
            ExExpr::Tuple(items) => {
                for item in items {
                    self.visit_expr(item, depth + 1);
                }
            }
            ExExpr::List(items, tail) => {
                for item in items {
                    self.visit_expr(item, depth + 1);
                }
                if let Some(tail_expr) = tail {
                    self.visit_expr(tail_expr, depth + 1);
                }
            }
            ExExpr::Map(entries) => {
                for (key, value) in entries {
                    self.visit_expr(key, depth + 1);
                    self.visit_expr(value, depth + 1);
                }
            }
            ExExpr::Keyword(entries) => {
                for (_key, value) in entries {
                    self.visit_expr(value, depth + 1);
                }
            }
            ExExpr::Struct { fields, .. } => {
                for (_field_name, value) in fields {
                    self.visit_expr(value, depth + 1);
                }
            }
            ExExpr::Unary { expr, .. } => {
                self.visit_expr(expr, depth + 1);
            }
            ExExpr::Binary { left, right, .. } => {
                self.visit_expr(left, depth + 1);
                self.visit_expr(right, depth + 1);
            }
            ExExpr::Call { args, .. } => {
                for arg in args {
                    self.visit_expr(arg, depth + 1);
                }
            }
            ExExpr::RemoteCall { module, name, args } => {
                if is_unsafe_remote_call(module.as_str(), name.as_str()) {
                    self.unsafe_calls.push(UnsafeCallSite {
                        module: self.current_module.clone(),
                        function: self.current_function.clone(),
                        target: format!("{}.{}", module.as_str(), name.as_str()),
                    });
                }
                for arg in args {
                    self.visit_expr(arg, depth + 1);
                }
            }
            ExExpr::Pipe { left, right } => {
                self.visit_expr(left, depth + 1);
                self.visit_expr(right, depth + 1);
            }
            ExExpr::Case { subject, clauses } => {
                self.visit_expr(subject, depth + 1);
                for clause in clauses {
                    self.branch_count += 1;
                    self.visit_match_clause(clause, depth + 1);
                }
            }
            ExExpr::Cond { clauses } => {
                for clause in clauses {
                    self.branch_count += 1;
                    self.visit_expr(&clause.condition, depth + 1);
                    self.visit_expr(&clause.body, depth + 1);
                }
            }
            ExExpr::With {
                clauses,
                body,
                else_clauses,
            } => {
                for clause in clauses {
                    self.branch_count += 1;
                    self.visit_pattern(&clause.pattern, depth + 1);
                    self.visit_expr(&clause.expr, depth + 1);
                }
                self.visit_expr(body, depth + 1);
                for clause in else_clauses {
                    self.visit_match_clause(clause, depth + 1);
                }
            }
            ExExpr::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.branch_count += 1;
                self.visit_expr(cond, depth + 1);
                self.visit_expr(then_branch, depth + 1);
                if let Some(else_expr) = else_branch {
                    self.visit_expr(else_expr, depth + 1);
                }
            }
            ExExpr::Fn { clauses } => {
                for clause in clauses {
                    self.visit_fn_clause(clause, depth + 1);
                }
            }
            ExExpr::Block(exprs) => {
                for item in exprs {
                    self.visit_expr(item, depth + 1);
                }
            }
            ExExpr::Access { target, key } => {
                self.visit_expr(target, depth + 1);
                self.visit_expr(key, depth + 1);
            }
            ExExpr::ModuleAttr { value, .. } => {
                if let Some(val_expr) = value {
                    self.visit_expr(val_expr, depth + 1);
                }
            }
            ExExpr::Raise { message } => {
                self.visit_expr(message, depth + 1);
            }
        }
    }

    fn visit_match_clause(&mut self, clause: &MatchClause, depth: usize) {
        self.visit_pattern(&clause.pattern, depth);
        if let Some(guard) = &clause.guard {
            self.branch_count += 1;
            self.visit_expr(guard, depth);
        }
        self.visit_expr(&clause.body, depth);
    }

    fn visit_fn_clause(&mut self, clause: &FnClause, depth: usize) {
        for param in &clause.params {
            self.visit_pattern(param, depth);
        }
        if let Some(guard) = &clause.guard {
            self.visit_expr(guard, depth);
        }
        self.visit_expr(&clause.body, depth);
    }
}

#[cfg(test)]
mod tests {
    use super::super::ast::{DefKind, ExLiteral, Ident, ModuleName};
    use super::*;

    fn remote_call(module: &str, name: &str, args: Vec<ExExpr>) -> ExExpr {
        ExExpr::RemoteCall {
            module: ModuleName(module.to_owned()),
            name: Ident(name.to_owned()),
            args,
        }
    }

    #[test]
    fn analyze_empty_program() {
        let metrics = analyze_program(&ExProgram { modules: vec![] });
        assert_eq!(metrics.module_count, 0);
        assert_eq!(metrics.function_count, 0);
        assert_eq!(metrics.branch_count, 0);
        assert_eq!(metrics.cyclomatic_complexity, 0);
        assert!(metrics.unsafe_calls.is_empty());
    }

    #[test]
    fn analyze_program_counts_branches_and_unsafe_calls() {
        let program = ExProgram {
            modules: vec![ExModule {
                name: ModuleName("Demo.Unsafe".to_owned()),
                moduledoc: None,
                directives: vec![],
                struct_def: None,
                attributes: vec![],
                functions: vec![
                    ExFunction {
                        kind: DefKind::Def,
                        name: Ident("run".to_owned()),
                        params: vec![ExPattern::Var("flag".to_owned())],
                        guard: None,
                        body: ExExpr::If {
                            cond: Box::new(ExExpr::Var("flag".to_owned())),
                            then_branch: Box::new(ExExpr::Block(vec![
                                remote_call(
                                    "System",
                                    "cmd",
                                    vec![ExExpr::Lit(ExLiteral::String("ls".to_owned()))],
                                ),
                                remote_call(
                                    "Code",
                                    "eval_string",
                                    vec![ExExpr::Lit(ExLiteral::String("1 + 1".to_owned()))],
                                ),
                            ])),
                            else_branch: Some(Box::new(remote_call(
                                ":os",
                                "cmd",
                                vec![ExExpr::Lit(ExLiteral::String("id".to_owned()))],
                            ))),
                        },
                        doc: None,
                        spec: None,
                    },
                    ExFunction {
                        kind: DefKind::Def,
                        name: Ident("classify".to_owned()),
                        params: vec![ExPattern::Var("val".to_owned())],
                        guard: None,
                        body: ExExpr::Case {
                            subject: Box::new(ExExpr::Var("val".to_owned())),
                            clauses: vec![
                                MatchClause {
                                    pattern: ExPattern::Var("n".to_owned()),
                                    guard: Some(ExExpr::Lit(ExLiteral::Bool(true))),
                                    body: ExExpr::Lit(ExLiteral::Atom("ok".to_owned())),
                                },
                                MatchClause {
                                    pattern: ExPattern::Wildcard,
                                    guard: None,
                                    body: ExExpr::Lit(ExLiteral::Atom("err".to_owned())),
                                },
                            ],
                        },
                        doc: None,
                        spec: None,
                    },
                ],
            }],
        };

        let metrics = analyze_program(&program);

        assert_eq!(metrics.module_count, 1);
        assert_eq!(metrics.function_count, 2);
        assert_eq!(metrics.branch_count, 4);
        assert_eq!(metrics.cyclomatic_complexity, 6);
        assert_eq!(
            metrics.unsafe_calls,
            vec![
                UnsafeCallSite {
                    module: "Demo.Unsafe".to_owned(),
                    function: "run".to_owned(),
                    target: "System.cmd".to_owned(),
                },
                UnsafeCallSite {
                    module: "Demo.Unsafe".to_owned(),
                    function: "run".to_owned(),
                    target: "Code.eval_string".to_owned(),
                },
                UnsafeCallSite {
                    module: "Demo.Unsafe".to_owned(),
                    function: "run".to_owned(),
                    target: ":os.cmd".to_owned(),
                },
            ]
        );
    }
}
