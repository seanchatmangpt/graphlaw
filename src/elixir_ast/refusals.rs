//! Refusal codes and structured error types for Elixir AST processing.

use std::fmt;

/// Exhaustive refusal codes emitted during Elixir AST validation and projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RefusalCode {
    /// The input AST structure is malformed or structurally invalid.
    MalformedAst,
    /// A module name violates Elixir module naming rules.
    InvalidModuleName,
    /// An identifier violates Elixir identifier naming rules.
    InvalidIdent,
    /// A call targets a disallowed or unsafe operation.
    UnsafeCall,
    /// AST nesting exceeded the configured depth limit.
    NestingDepth,
    /// Total AST node count exceeded the configured limit.
    NodeLimit,
    /// A function, macro, or operator has an invalid arity.
    BadArity,
    /// A literal value is malformed or out of bounds.
    BadLiteral,
    /// A required AST or graph property is missing.
    MissingProperty,
    /// Duplicate clause detected where uniqueness is required.
    DuplicateClause,
    /// Delimiters are unbalanced in the parsed source or AST.
    UnbalancedDelim,
    /// Encountered an AST node kind that is not supported.
    UnsupportedNode,
    /// The AST graph failed a SHACL shape constraint.
    ShaclViolation,
    /// A computed seal or digest did not match the expected value.
    SealMismatch,
    /// A general syntax or parsing error occurred.
    ParseError,
}

impl RefusalCode {
    /// Returns the stable string code (`"EXAST-01"`..`"EXAST-15"`) for this refusal.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MalformedAst => "EXAST-01",
            Self::InvalidModuleName => "EXAST-02",
            Self::InvalidIdent => "EXAST-03",
            Self::UnsafeCall => "EXAST-04",
            Self::NestingDepth => "EXAST-05",
            Self::NodeLimit => "EXAST-06",
            Self::BadArity => "EXAST-07",
            Self::BadLiteral => "EXAST-08",
            Self::MissingProperty => "EXAST-09",
            Self::DuplicateClause => "EXAST-10",
            Self::UnbalancedDelim => "EXAST-11",
            Self::UnsupportedNode => "EXAST-12",
            Self::ShaclViolation => "EXAST-13",
            Self::SealMismatch => "EXAST-14",
            Self::ParseError => "EXAST-15",
        }
    }
}

impl fmt::Display for RefusalCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Numeric refusal arm identifiers corresponding to [`RefusalCode`] variants.
pub mod refusal_arm {
    /// Arm identifier for [`super::RefusalCode::MalformedAst`].
    pub const MALFORMED_AST: u16 = 1;
    /// Arm identifier for [`super::RefusalCode::InvalidModuleName`].
    pub const INVALID_MODULE_NAME: u16 = 2;
    /// Arm identifier for [`super::RefusalCode::InvalidIdent`].
    pub const INVALID_IDENT: u16 = 3;
    /// Arm identifier for [`super::RefusalCode::UnsafeCall`].
    pub const UNSAFE_CALL: u16 = 4;
    /// Arm identifier for [`super::RefusalCode::NestingDepth`].
    pub const NESTING_DEPTH: u16 = 5;
    /// Arm identifier for [`super::RefusalCode::NodeLimit`].
    pub const NODE_LIMIT: u16 = 6;
    /// Arm identifier for [`super::RefusalCode::BadArity`].
    pub const BAD_ARITY: u16 = 7;
    /// Arm identifier for [`super::RefusalCode::BadLiteral`].
    pub const BAD_LITERAL: u16 = 8;
    /// Arm identifier for [`super::RefusalCode::MissingProperty`].
    pub const MISSING_PROPERTY: u16 = 9;
    /// Arm identifier for [`super::RefusalCode::DuplicateClause`].
    pub const DUPLICATE_CLAUSE: u16 = 10;
    /// Arm identifier for [`super::RefusalCode::UnbalancedDelim`].
    pub const UNBALANCED_DELIM: u16 = 11;
    /// Arm identifier for [`super::RefusalCode::UnsupportedNode`].
    pub const UNSUPPORTED_NODE: u16 = 12;
    /// Arm identifier for [`super::RefusalCode::ShaclViolation`].
    pub const SHACL_VIOLATION: u16 = 13;
    /// Arm identifier for [`super::RefusalCode::SealMismatch`].
    pub const SEAL_MISMATCH: u16 = 14;
    /// Arm identifier for [`super::RefusalCode::ParseError`].
    pub const PARSE_ERROR: u16 = 15;
}

/// Diagnostic context attached to an [`ExAstError`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalContext {
    /// Numeric shape or rule identifier associated with the refusal (`0` if unspecified).
    pub shape_id: u16,
    /// Identifier or path of the offending AST node.
    pub node: String,
    /// Human-readable description of the refusal condition.
    pub detail: String,
}

/// Error returned when Elixir AST validation, parsing, or projection fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExAstError {
    /// Canonical refusal code categorizing the failure.
    pub code: RefusalCode,
    /// Additional diagnostic context for the failure.
    pub ctx: RefusalContext,
}

impl ExAstError {
    /// Constructs a new [`ExAstError`] with full shape, node, and detail context.
    pub fn new(
        code: RefusalCode,
        shape_id: u16,
        node: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code,
            ctx: RefusalContext {
                shape_id,
                node: node.into(),
                detail: detail.into(),
            },
        }
    }

    /// Constructs a new [`ExAstError`] with default shape ID (`0`) and empty node name.
    pub fn with_code(code: RefusalCode, detail: impl Into<String>) -> Self {
        Self::new(code, 0, String::new(), detail)
    }
}

impl fmt::Display for ExAstError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (shape={}, node={}): {}",
            self.code, self.ctx.shape_id, self.ctx.node, self.ctx.detail
        )
    }
}

impl std::error::Error for ExAstError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusal_codes_match_expected_strings() {
        let cases = [
            (
                RefusalCode::MalformedAst,
                "EXAST-01",
                refusal_arm::MALFORMED_AST,
            ),
            (
                RefusalCode::InvalidModuleName,
                "EXAST-02",
                refusal_arm::INVALID_MODULE_NAME,
            ),
            (
                RefusalCode::InvalidIdent,
                "EXAST-03",
                refusal_arm::INVALID_IDENT,
            ),
            (
                RefusalCode::UnsafeCall,
                "EXAST-04",
                refusal_arm::UNSAFE_CALL,
            ),
            (
                RefusalCode::NestingDepth,
                "EXAST-05",
                refusal_arm::NESTING_DEPTH,
            ),
            (RefusalCode::NodeLimit, "EXAST-06", refusal_arm::NODE_LIMIT),
            (RefusalCode::BadArity, "EXAST-07", refusal_arm::BAD_ARITY),
            (
                RefusalCode::BadLiteral,
                "EXAST-08",
                refusal_arm::BAD_LITERAL,
            ),
            (
                RefusalCode::MissingProperty,
                "EXAST-09",
                refusal_arm::MISSING_PROPERTY,
            ),
            (
                RefusalCode::DuplicateClause,
                "EXAST-10",
                refusal_arm::DUPLICATE_CLAUSE,
            ),
            (
                RefusalCode::UnbalancedDelim,
                "EXAST-11",
                refusal_arm::UNBALANCED_DELIM,
            ),
            (
                RefusalCode::UnsupportedNode,
                "EXAST-12",
                refusal_arm::UNSUPPORTED_NODE,
            ),
            (
                RefusalCode::ShaclViolation,
                "EXAST-13",
                refusal_arm::SHACL_VIOLATION,
            ),
            (
                RefusalCode::SealMismatch,
                "EXAST-14",
                refusal_arm::SEAL_MISMATCH,
            ),
            (
                RefusalCode::ParseError,
                "EXAST-15",
                refusal_arm::PARSE_ERROR,
            ),
        ];

        for (idx, (code, expected, arm)) in cases.iter().enumerate() {
            assert_eq!(code.as_str(), *expected);
            assert_eq!(code.to_string(), *expected);
            assert_eq!(*arm as usize, idx + 1);
        }
    }

    #[test]
    fn error_constructors_and_display() {
        let err = ExAstError::new(
            RefusalCode::UnsafeCall,
            42,
            "Code.eval_string/1",
            "forbidden",
        );
        assert_eq!(err.code, RefusalCode::UnsafeCall);
        assert_eq!(err.ctx.shape_id, 42);
        assert_eq!(err.ctx.node, "Code.eval_string/1");
        assert_eq!(err.ctx.detail, "forbidden");
        assert_eq!(
            err.to_string(),
            "EXAST-04 (shape=42, node=Code.eval_string/1): forbidden"
        );

        let short = ExAstError::with_code(RefusalCode::ParseError, "unexpected eof");
        assert_eq!(short.ctx.shape_id, 0);
        assert!(short.ctx.node.is_empty());
        assert_eq!(
            short.to_string(),
            "EXAST-15 (shape=0, node=): unexpected eof"
        );
    }

    #[test]
    fn refusal_codes_are_unique_and_prefixed() {
        let all_codes = [
            RefusalCode::MalformedAst,
            RefusalCode::InvalidModuleName,
            RefusalCode::InvalidIdent,
            RefusalCode::UnsafeCall,
            RefusalCode::NestingDepth,
            RefusalCode::NodeLimit,
            RefusalCode::BadArity,
            RefusalCode::BadLiteral,
            RefusalCode::MissingProperty,
            RefusalCode::DuplicateClause,
            RefusalCode::UnbalancedDelim,
            RefusalCode::UnsupportedNode,
            RefusalCode::ShaclViolation,
            RefusalCode::SealMismatch,
            RefusalCode::ParseError,
        ];

        let mut seen = std::collections::HashSet::with_capacity(all_codes.len());
        for code in all_codes {
            let s = code.as_str();
            assert!(
                s.starts_with("EXAST-"),
                "RefusalCode::{code:?} string {s:?} must start with \"EXAST-\""
            );
            assert!(
                seen.insert(s),
                "duplicate RefusalCode string {s:?} for {code:?}"
            );
        }
        assert_eq!(seen.len(), all_codes.len());
    }
}
