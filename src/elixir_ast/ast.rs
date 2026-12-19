//! Pure abstract syntax tree (AST) types for the Elixir subset used by GraphLaw.
//!
//! All types in this module are pure data structures with deterministic
//! equality and structural bounds expressed as public constants.

/// RDF namespace IRI for Elixir AST triples.
pub const EX_AST_NS: &str = "http://graphlaw.org/elixir-ast#";

/// Maximum permitted nesting depth of an Elixir AST.
pub const MAX_EX_AST_DEPTH: usize = 64;

/// Maximum permitted total node count in an Elixir AST.
pub const MAX_EX_NODES: usize = 10_000;

/// Maximum permitted call arity.
pub const MAX_EX_ARITY: usize = 32;

/// Maximum permitted parameter count in a function or clause definition.
pub const MAX_EX_PARAMS: usize = 32;

/// Maximum permitted clause count in a `case`, `cond`, `with`, or `fn` construct.
pub const MAX_EX_CLAUSES: usize = 256;

/// Maximum permitted Elixir source size in bytes (1 MiB).
pub const MAX_EX_SOURCE_BYTES: usize = 1_048_576;

/// Qualified Elixir module name (for example `MyApp.Accounts.User`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleName(pub String);

impl ModuleName {
    /// Returns the module name as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// Elixir identifier (function, variable, field, or attribute name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident(pub String);

impl Ident {
    /// Returns the identifier as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// Literal value in an Elixir pattern or expression.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExLiteral {
    /// Signed 64-bit integer literal.
    Integer(i64),
    /// Floating-point literal stored in its canonical source representation.
    Float(String),
    /// UTF-8 binary string literal.
    String(String),
    /// Atom literal without the leading colon.
    Atom(String),
    /// Boolean literal (`true` or `false`).
    Bool(bool),
    /// The `nil` literal.
    Nil,
    /// Single-quoted charlist literal.
    Charlist(String),
    /// Sigil literal such as `~r/abc/i`.
    Sigil {
        /// Sigil letter (for example `'r'`, `'s'`, or `'w'`).
        sigil: char,
        /// Unescaped body of the sigil.
        body: String,
        /// Trailing modifier characters.
        modifiers: String,
    },
}

/// Pattern used in function parameters, match expressions, `case`, and `with`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExPattern {
    /// Variable binding pattern.
    Var(String),
    /// Wildcard pattern (`_`).
    Wildcard,
    /// Literal pattern.
    Lit(ExLiteral),
    /// Tuple pattern (`{a, b}`).
    Tuple(Vec<ExPattern>),
    /// List pattern with optional cons tail (`[head | tail]`).
    List(Vec<ExPattern>, Option<Box<ExPattern>>),
    /// Map pattern (`%{key => value}`).
    Map(Vec<(ExLiteral, ExPattern)>),
    /// Pin operator pattern (`^var`).
    Pin(String),
    /// Compound match pattern (`left = right`).
    Match(Box<ExPattern>, Box<ExPattern>),
    /// Struct pattern (`%Module{field: pattern}`).
    Struct {
        /// Struct module name.
        module: ModuleName,
        /// Field name and nested pattern pairs.
        fields: Vec<(Ident, ExPattern)>,
    },
}

/// Unary prefix operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnaryOp {
    /// Strict boolean negation (`not`).
    Not,
    /// Relaxed boolean negation (`!`).
    Bang,
    /// Arithmetic negation (`-`).
    Neg,
    /// Unary plus (`+`).
    Pos,
    /// Bitwise NOT (`bnot`).
    Bnot,
    /// Capture operator (`&`).
    Capture,
}

impl UnaryOp {
    /// Returns the Elixir surface operator spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Not => "not",
            Self::Bang => "!",
            Self::Neg => "-",
            Self::Pos => "+",
            Self::Bnot => "bnot",
            Self::Capture => "&",
        }
    }

    /// Parses an Elixir surface unary operator spelling.
    #[must_use]
    pub fn parse_str(s: &str) -> Option<Self> {
        match s {
            "not" => Some(Self::Not),
            "!" => Some(Self::Bang),
            "-" => Some(Self::Neg),
            "+" => Some(Self::Pos),
            "bnot" => Some(Self::Bnot),
            "&" => Some(Self::Capture),
            _ => None,
        }
    }
}

/// Binary infix operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BinaryOp {
    /// Addition (`+`).
    Add,
    /// Subtraction (`-`).
    Sub,
    /// Multiplication (`*`).
    Mul,
    /// Division (`/`).
    Div,
    /// Pattern match (`=`).
    Match,
    /// Structural equality (`==`).
    Eq,
    /// Structural inequality (`!=`).
    Neq,
    /// Strict equality (`===`).
    StrictEq,
    /// Strict inequality (`!==`).
    StrictNeq,
    /// Less than (`<`).
    Lt,
    /// Less than or equal (`<=`).
    Le,
    /// Greater than (`>`).
    Gt,
    /// Greater than or equal (`>=`).
    Ge,
    /// Strict boolean conjunction (`and`).
    And,
    /// Strict boolean disjunction (`or`).
    Or,
    /// Relaxed boolean conjunction (`&&`).
    AndAlso,
    /// Relaxed boolean disjunction (`||`).
    OrElse,
    /// String concatenation (`<>`).
    Concat,
    /// List concatenation (`++`).
    ListConcat,
    /// List subtraction (`--`).
    ListSub,
    /// Membership test (`in`).
    In,
    /// Negated membership test (`not in`).
    NotIn,
}

impl BinaryOp {
    /// Returns the Elixir surface operator spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Match => "=",
            Self::Eq => "==",
            Self::Neq => "!=",
            Self::StrictEq => "===",
            Self::StrictNeq => "!==",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::And => "and",
            Self::Or => "or",
            Self::AndAlso => "&&",
            Self::OrElse => "||",
            Self::Concat => "<>",
            Self::ListConcat => "++",
            Self::ListSub => "--",
            Self::In => "in",
            Self::NotIn => "not in",
        }
    }

    /// Parses an Elixir surface binary operator spelling.
    #[must_use]
    pub fn parse_str(s: &str) -> Option<Self> {
        match s {
            "+" => Some(Self::Add),
            "-" => Some(Self::Sub),
            "*" => Some(Self::Mul),
            "/" => Some(Self::Div),
            "=" => Some(Self::Match),
            "==" => Some(Self::Eq),
            "!=" => Some(Self::Neq),
            "===" => Some(Self::StrictEq),
            "!==" => Some(Self::StrictNeq),
            "<" => Some(Self::Lt),
            "<=" => Some(Self::Le),
            ">" => Some(Self::Gt),
            ">=" => Some(Self::Ge),
            "and" => Some(Self::And),
            "or" => Some(Self::Or),
            "&&" => Some(Self::AndAlso),
            "||" => Some(Self::OrElse),
            "<>" => Some(Self::Concat),
            "++" => Some(Self::ListConcat),
            "--" => Some(Self::ListSub),
            "in" => Some(Self::In),
            "not in" => Some(Self::NotIn),
            _ => None,
        }
    }
}

/// Clause in a `case` expression or `with` `else` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchClause {
    /// Pattern to match against the subject.
    pub pattern: ExPattern,
    /// Optional `when` guard expression.
    pub guard: Option<ExExpr>,
    /// Clause body expression.
    pub body: ExExpr,
}

/// Clause in a `cond` expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CondClause {
    /// Condition expression evaluated for truthiness.
    pub condition: ExExpr,
    /// Body expression executed when the condition is truthy.
    pub body: ExExpr,
}

/// Generator/match clause in a `with` expression (`pattern <- expr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithClause {
    /// Pattern to match against the right-hand expression.
    pub pattern: ExPattern,
    /// Right-hand expression evaluated for the clause.
    pub expr: ExExpr,
}

/// Clause in an anonymous function (`fn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnClause {
    /// Parameter patterns for this clause.
    pub params: Vec<ExPattern>,
    /// Optional `when` guard expression.
    pub guard: Option<ExExpr>,
    /// Clause body expression.
    pub body: ExExpr,
}

/// Expression node in the Elixir AST.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExExpr {
    /// Variable reference.
    Var(String),
    /// Literal value.
    Lit(ExLiteral),
    /// Module alias reference.
    Alias(ModuleName),
    /// Tuple literal expression.
    Tuple(Vec<ExExpr>),
    /// List expression with optional cons tail.
    List(Vec<ExExpr>, Option<Box<ExExpr>>),
    /// Map expression with key-value expression pairs.
    Map(Vec<(ExExpr, ExExpr)>),
    /// Keyword list expression.
    Keyword(Vec<(Ident, ExExpr)>),
    /// Struct construction or update expression.
    Struct {
        /// Struct module name.
        module: ModuleName,
        /// Field name and value expression pairs.
        fields: Vec<(Ident, ExExpr)>,
    },
    /// Unary operator application.
    Unary {
        /// Unary operator.
        op: UnaryOp,
        /// Operand expression.
        expr: Box<ExExpr>,
    },
    /// Binary operator application.
    Binary {
        /// Binary operator.
        op: BinaryOp,
        /// Left-hand operand expression.
        left: Box<ExExpr>,
        /// Right-hand operand expression.
        right: Box<ExExpr>,
    },
    /// Local function or macro call.
    Call {
        /// Callee identifier.
        name: Ident,
        /// Positional argument expressions.
        args: Vec<ExExpr>,
    },
    /// Remote module function or macro call (`Module.fun(args)`).
    RemoteCall {
        /// Target module name.
        module: ModuleName,
        /// Callee identifier.
        name: Ident,
        /// Positional argument expressions.
        args: Vec<ExExpr>,
    },
    /// Pipe expression (`left |> right`).
    Pipe {
        /// Value expression piped into `right`.
        left: Box<ExExpr>,
        /// Receiving call expression.
        right: Box<ExExpr>,
    },
    /// `case` expression.
    Case {
        /// Subject expression being matched.
        subject: Box<ExExpr>,
        /// Ordered match clauses.
        clauses: Vec<MatchClause>,
    },
    /// `cond` expression.
    Cond {
        /// Ordered condition clauses.
        clauses: Vec<CondClause>,
    },
    /// `with` expression.
    With {
        /// Ordered `<-` clauses.
        clauses: Vec<WithClause>,
        /// Body expression executed when all clauses match.
        body: Box<ExExpr>,
        /// Optional `else` match clauses for non-matching results.
        else_clauses: Vec<MatchClause>,
    },
    /// `if` / `else` conditional expression.
    If {
        /// Condition expression.
        cond: Box<ExExpr>,
        /// Branch executed when `cond` is truthy.
        then_branch: Box<ExExpr>,
        /// Optional branch executed when `cond` is falsy.
        else_branch: Option<Box<ExExpr>>,
    },
    /// Anonymous function (`fn`).
    Fn {
        /// Function clauses.
        clauses: Vec<FnClause>,
    },
    /// Sequential block of expressions.
    Block(Vec<ExExpr>),
    /// Access lookup (`target[key]`).
    Access {
        /// Container expression being indexed.
        target: Box<ExExpr>,
        /// Key expression.
        key: Box<ExExpr>,
    },
    /// Module attribute read or definition (`@name` or `@name value`).
    ModuleAttr {
        /// Attribute name without the leading `@`.
        name: Ident,
        /// Optional assigned expression.
        value: Option<Box<ExExpr>>,
    },
    /// `raise` expression.
    Raise {
        /// Exception message or struct expression.
        message: Box<ExExpr>,
    },
}

/// Definition kind for a function or macro in a module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefKind {
    /// Public function (`def`).
    Def,
    /// Private function (`defp`).
    Defp,
    /// Public macro (`defmacro`).
    Defmacro,
    /// Private macro (`defmacrop`).
    Defmacrop,
}

impl DefKind {
    /// Returns the Elixir keyword spelling of the definition kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Def => "def",
            Self::Defp => "defp",
            Self::Defmacro => "defmacro",
            Self::Defmacrop => "defmacrop",
        }
    }
}

/// Function or macro definition inside an Elixir module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExFunction {
    /// Definition visibility and kind (`def`, `defp`, `defmacro`, `defmacrop`).
    pub kind: DefKind,
    /// Function or macro name.
    pub name: Ident,
    /// Parameter patterns.
    pub params: Vec<ExPattern>,
    /// Optional `when` guard expression.
    pub guard: Option<ExExpr>,
    /// Function body expression.
    pub body: ExExpr,
    /// Optional `@doc` text preceding the definition.
    pub doc: Option<String>,
    /// Optional `@spec` text preceding the definition.
    pub spec: Option<String>,
}

impl ExFunction {
    /// Returns the arity (number of parameters) of the function.
    #[must_use]
    pub fn arity(&self) -> usize {
        self.params.len()
    }
}

/// Module directive kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectiveKind {
    /// `alias` directive.
    Alias,
    /// `import` directive.
    Import,
    /// `require` directive.
    Require,
    /// `use` directive.
    Use,
}

impl DirectiveKind {
    /// Returns the Elixir keyword spelling of the directive kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Alias => "alias",
            Self::Import => "import",
            Self::Require => "require",
            Self::Use => "use",
        }
    }
}

/// Module directive (`alias`, `import`, `require`, or `use`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExDirective {
    /// Kind of directive.
    pub kind: DirectiveKind,
    /// Target module name.
    pub module: ModuleName,
    /// Optional trailing options rendered as text.
    pub opts: Option<String>,
}

/// Field declaration inside a `defstruct` definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExStructField {
    /// Field name.
    pub name: Ident,
    /// Optional default value expression.
    pub default: Option<ExExpr>,
}

/// Elixir module definition (`defmodule`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExModule {
    /// Qualified module name.
    pub name: ModuleName,
    /// Optional `@moduledoc` text.
    pub moduledoc: Option<String>,
    /// Module directives (`alias`, `import`, `require`, `use`).
    pub directives: Vec<ExDirective>,
    /// Optional `defstruct` field definitions.
    pub struct_def: Option<Vec<ExStructField>>,
    /// Module attribute definitions as `(name, value)` pairs.
    pub attributes: Vec<(Ident, ExExpr)>,
    /// Function and macro definitions in source order.
    pub functions: Vec<ExFunction>,
}

/// Root container for a parsed Elixir source unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExProgram {
    /// Modules declared in the source unit.
    pub modules: Vec<ExModule>,
}
