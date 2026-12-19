//! Fail-closed, proof-carrying Elixir AST-in-RDF subsystem (`SHA-512[..32]`, zero BLAKE3).

pub mod ast;
pub mod emitter;
pub mod metrics;
pub mod parser;
pub mod quoted;
pub mod rdf_codec;
pub mod refusals;
pub mod seal;
pub mod validate;

pub use ast::{
    BinaryOp, CondClause, DefKind, DirectiveKind, EX_AST_NS, ExDirective, ExExpr, ExFunction,
    ExLiteral, ExModule, ExPattern, ExProgram, ExStructField, FnClause, Ident, MAX_EX_ARITY,
    MAX_EX_AST_DEPTH, MAX_EX_CLAUSES, MAX_EX_NODES, MAX_EX_PARAMS, MAX_EX_SOURCE_BYTES,
    MatchClause, ModuleName, UnaryOp, WithClause,
};
pub use emitter::{
    emit_expr, emit_function, emit_literal, emit_module, emit_pattern, emit_program,
    escape_elixir_string,
};
pub use metrics::{AstMetrics, UnsafeCallSite, analyze_module, analyze_program};
pub use parser::{parse_expr, parse_module, parse_source};
pub use quoted::{
    expr_to_quoted_json, module_to_quoted_json, program_to_quoted_json, quoted_json_to_expr,
    quoted_json_to_program,
};
pub use rdf_codec::{from_turtle, to_turtle};
pub use refusals::{ExAstError, RefusalCode, RefusalContext, refusal_arm};
pub use seal::{CompiledElixir, compile_program, compile_source, compile_turtle, compute_seal};
pub use validate::{
    is_unsafe_remote_call, validate_expr, validate_ident, validate_literal, validate_module,
    validate_module_name, validate_pattern, validate_program,
};
