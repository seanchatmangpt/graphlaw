//! Hand-written, bounded Elixir tokenizer and recursive-descent parser.
//!
//! Enforces [`MAX_EX_SOURCE_BYTES`], [`MAX_EX_AST_DEPTH`], [`MAX_EX_NODES`],
//! rejects embedded null bytes, reports unbalanced delimiters with
//! [`RefusalCode::UnbalancedDelim`], and fails closed on malformed syntax with
//! [`RefusalCode::ParseError`].

use super::ast::{
    BinaryOp, CondClause, DefKind, DirectiveKind, ExDirective, ExExpr, ExFunction, ExLiteral,
    ExModule, ExPattern, ExProgram, ExStructField, FnClause, Ident, MAX_EX_ARITY, MAX_EX_AST_DEPTH,
    MAX_EX_CLAUSES, MAX_EX_NODES, MAX_EX_PARAMS, MAX_EX_SOURCE_BYTES, MatchClause, ModuleName,
    UnaryOp, WithClause,
};
use super::refusals::{ExAstError, RefusalCode, refusal_arm};

/// Parses an Elixir source unit containing zero or more `defmodule` definitions.
///
/// Enforces [`MAX_EX_SOURCE_BYTES`], [`MAX_EX_AST_DEPTH`], and [`MAX_EX_NODES`],
/// and rejects embedded null bytes or trailing non-module tokens.
pub fn parse_source(src: &str) -> Result<ExProgram, ExAstError> {
    let tokens = tokenize(src)?;
    check_delim_depth(&tokens)?;
    let mut parser = Parser::new(tokens);
    parser.parse_program()
}

/// Iterative delimiter/block nesting pre-flight guard matching `MAX_EX_AST_DEPTH`.
fn check_delim_depth(tokens: &[Token]) -> Result<(), ExAstError> {
    let mut depth: usize = 0;
    for tok in tokens {
        match tok.kind {
            TokenKind::LParen
            | TokenKind::LBracket
            | TokenKind::LBrace
            | TokenKind::KwDo
            | TokenKind::KwFn => {
                depth += 1;
                if depth > MAX_EX_AST_DEPTH {
                    return Err(ExAstError::new(
                        RefusalCode::NestingDepth,
                        refusal_arm::NESTING_DEPTH,
                        "parser",
                        format!("delimiter nesting depth {depth} exceeds limit {MAX_EX_AST_DEPTH}"),
                    ));
                }
            }
            TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace | TokenKind::KwEnd => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
    }
    Ok(())
}

/// Parses an Elixir source unit containing exactly one `defmodule` definition.
///
/// Returns [`RefusalCode::ParseError`] if zero or more than one module is found.
pub fn parse_module(src: &str) -> Result<ExModule, ExAstError> {
    let mut program = parse_source(src)?;
    if program.modules.len() != 1 {
        return Err(ExAstError::new(
            RefusalCode::ParseError,
            refusal_arm::PARSE_ERROR,
            "module",
            format!("expected exactly 1 module, found {}", program.modules.len()),
        ));
    }
    Ok(program.modules.remove(0))
}

/// Parses a single Elixir expression.
///
/// Rejects trailing tokens after the expression (other than newlines or
/// semicolons) with [`RefusalCode::ParseError`].
pub fn parse_expr(src: &str) -> Result<ExExpr, ExAstError> {
    let tokens = tokenize(src)?;
    check_delim_depth(&tokens)?;
    let mut parser = Parser::new(tokens);
    parser.skip_seps();
    if parser.at_eof() {
        return Err(parser.parse_err("expression", "expected expression, found end of input"));
    }
    let expr = parser.parse_expr()?;
    parser.skip_seps();
    if !parser.at_eof() {
        let tok = parser.peek();
        return Err(parser.parse_err(
            "expression",
            format!(
                "unexpected trailing token {:?} at {}:{}",
                tok.kind, tok.line, tok.col
            ),
        ));
    }
    Ok(expr)
}

// ---------------------------------------------------------------------------
// Tokenizer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    kind: TokenKind,
    line: usize,
    col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    // Identifiers & literals
    Ident(String),
    Alias(String),
    KwKey(String),
    Int(i64),
    Float(String),
    Str(String),
    Charlist(String),
    Atom(String),
    Sigil {
        sigil: char,
        body: String,
        modifiers: String,
    },

    // Keywords
    KwDefmodule,
    KwDef,
    KwDefp,
    KwDefmacro,
    KwDefmacrop,
    KwDefstruct,
    KwAlias,
    KwImport,
    KwRequire,
    KwUse,
    KwDo,
    KwEnd,
    KwElse,
    KwWhen,
    KwCase,
    KwCond,
    KwWith,
    KwIf,
    KwFn,
    KwRaise,
    KwAnd,
    KwOr,
    KwNot,
    KwIn,
    KwBnot,
    KwTrue,
    KwFalse,
    KwNil,

    // Punctuation & delimiters
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    PercentBrace,
    Percent,
    Comma,
    Dot,
    Colon,
    Pipe,
    At,
    Caret,
    Amp,

    // Operators
    Eq,
    EqEq,
    EqEqEq,
    BangEq,
    BangEqEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    PipeOp,
    Arrow,
    LeftArrow,
    FatArrow,
    AmpAmp,
    PipePipe,
    Concat,
    PlusPlus,
    MinusMinus,
    Plus,
    Minus,
    Star,
    Slash,
    Bang,
    DoubleColon,

    // Separators & EOF
    Newline,
    Semicolon,
    Eof,
}

struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    col: usize,
}

fn tokenize(src: &str) -> Result<Vec<Token>, ExAstError> {
    if src.len() > MAX_EX_SOURCE_BYTES {
        return Err(ExAstError::new(
            RefusalCode::ParseError,
            refusal_arm::PARSE_ERROR,
            "source",
            format!(
                "source length {} exceeds maximum {}",
                src.len(),
                MAX_EX_SOURCE_BYTES
            ),
        ));
    }
    if src.contains('\0') {
        return Err(ExAstError::new(
            RefusalCode::ParseError,
            refusal_arm::PARSE_ERROR,
            "source",
            "embedded null byte is not permitted",
        ));
    }

    let mut lexer = Lexer {
        src,
        bytes: src.as_bytes(),
        pos: 0,
        line: 1,
        col: 1,
    };
    let mut tokens = Vec::new();
    while let Some(tok) = lexer.next_token()? {
        tokens.push(tok);
    }
    tokens.push(Token {
        kind: TokenKind::Eof,
        line: lexer.line,
        col: lexer.col,
    });
    Ok(tokens)
}

impl<'a> Lexer<'a> {
    fn peek_byte(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_byte_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    fn advance_byte(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(b)
    }

    fn advance_char(&mut self) -> Option<char> {
        let rest = self.src.get(self.pos..)?;
        let ch = rest.chars().next()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            match self.peek_byte() {
                Some(b' ' | b'\t' | b'\r') => {
                    self.advance_byte();
                }
                Some(b'#') => {
                    while let Some(b) = self.peek_byte() {
                        if b == b'\n' {
                            break;
                        }
                        self.advance_byte();
                    }
                }
                _ => break,
            }
        }
    }

    fn next_token(&mut self) -> Result<Option<Token>, ExAstError> {
        self.skip_ws_and_comments();
        let line = self.line;
        let col = self.col;
        let Some(b) = self.peek_byte() else {
            return Ok(None);
        };

        let make = |kind| Ok(Some(Token { kind, line, col }));

        match b {
            b'\n' => {
                self.advance_byte();
                make(TokenKind::Newline)
            }
            b';' => {
                self.advance_byte();
                make(TokenKind::Semicolon)
            }
            b'(' => {
                self.advance_byte();
                make(TokenKind::LParen)
            }
            b')' => {
                self.advance_byte();
                make(TokenKind::RParen)
            }
            b'[' => {
                self.advance_byte();
                make(TokenKind::LBracket)
            }
            b']' => {
                self.advance_byte();
                make(TokenKind::RBracket)
            }
            b'{' => {
                self.advance_byte();
                make(TokenKind::LBrace)
            }
            b'}' => {
                self.advance_byte();
                make(TokenKind::RBrace)
            }
            b',' => {
                self.advance_byte();
                make(TokenKind::Comma)
            }
            b'.' => {
                self.advance_byte();
                make(TokenKind::Dot)
            }
            b'@' => {
                self.advance_byte();
                make(TokenKind::At)
            }
            b'^' => {
                self.advance_byte();
                make(TokenKind::Caret)
            }
            b'*' => {
                self.advance_byte();
                make(TokenKind::Star)
            }
            b'/' => {
                self.advance_byte();
                make(TokenKind::Slash)
            }
            b'%' => {
                self.advance_byte();
                if self.peek_byte() == Some(b'{') {
                    self.advance_byte();
                    make(TokenKind::PercentBrace)
                } else {
                    make(TokenKind::Percent)
                }
            }
            b'&' => {
                self.advance_byte();
                if self.peek_byte() == Some(b'&') {
                    self.advance_byte();
                    make(TokenKind::AmpAmp)
                } else {
                    make(TokenKind::Amp)
                }
            }
            b'|' => {
                self.advance_byte();
                match self.peek_byte() {
                    Some(b'|') => {
                        self.advance_byte();
                        make(TokenKind::PipePipe)
                    }
                    Some(b'>') => {
                        self.advance_byte();
                        make(TokenKind::PipeOp)
                    }
                    _ => make(TokenKind::Pipe),
                }
            }
            b'=' => {
                self.advance_byte();
                match self.peek_byte() {
                    Some(b'=') => {
                        self.advance_byte();
                        if self.peek_byte() == Some(b'=') {
                            self.advance_byte();
                            make(TokenKind::EqEqEq)
                        } else {
                            make(TokenKind::EqEq)
                        }
                    }
                    Some(b'>') => {
                        self.advance_byte();
                        make(TokenKind::FatArrow)
                    }
                    _ => make(TokenKind::Eq),
                }
            }
            b'!' => {
                self.advance_byte();
                if self.peek_byte() == Some(b'=') {
                    self.advance_byte();
                    if self.peek_byte() == Some(b'=') {
                        self.advance_byte();
                        make(TokenKind::BangEqEq)
                    } else {
                        make(TokenKind::BangEq)
                    }
                } else {
                    make(TokenKind::Bang)
                }
            }
            b'<' => {
                self.advance_byte();
                match self.peek_byte() {
                    Some(b'=') => {
                        self.advance_byte();
                        make(TokenKind::LtEq)
                    }
                    Some(b'>') => {
                        self.advance_byte();
                        make(TokenKind::Concat)
                    }
                    Some(b'-') => {
                        self.advance_byte();
                        make(TokenKind::LeftArrow)
                    }
                    _ => make(TokenKind::Lt),
                }
            }
            b'>' => {
                self.advance_byte();
                if self.peek_byte() == Some(b'=') {
                    self.advance_byte();
                    make(TokenKind::GtEq)
                } else {
                    make(TokenKind::Gt)
                }
            }
            b'+' => {
                self.advance_byte();
                if self.peek_byte() == Some(b'+') {
                    self.advance_byte();
                    make(TokenKind::PlusPlus)
                } else {
                    make(TokenKind::Plus)
                }
            }
            b'-' => {
                self.advance_byte();
                match self.peek_byte() {
                    Some(b'-') => {
                        self.advance_byte();
                        make(TokenKind::MinusMinus)
                    }
                    Some(b'>') => {
                        self.advance_byte();
                        make(TokenKind::Arrow)
                    }
                    _ => make(TokenKind::Minus),
                }
            }
            b':' => self.lex_colon_or_atom(line, col),
            b'"' => {
                if self.peek_byte_at(1) == Some(b'"') && self.peek_byte_at(2) == Some(b'"') {
                    let s = self.lex_heredoc(b'"', line, col)?;
                    make(TokenKind::Str(s))
                } else {
                    let s = self.lex_quoted(b'"', line, col)?;
                    make(TokenKind::Str(s))
                }
            }
            b'\'' => {
                if self.peek_byte_at(1) == Some(b'\'') && self.peek_byte_at(2) == Some(b'\'') {
                    let s = self.lex_heredoc(b'\'', line, col)?;
                    make(TokenKind::Charlist(s))
                } else {
                    let s = self.lex_quoted(b'\'', line, col)?;
                    make(TokenKind::Charlist(s))
                }
            }
            b'~' => self.lex_sigil(line, col),
            b'0'..=b'9' => self.lex_number(line, col),
            b'A'..=b'Z' => self.lex_alias(line, col),
            b'a'..=b'z' | b'_' => self.lex_ident_or_keyword(line, col),
            _ => {
                let ch = self.advance_char().unwrap_or('?');
                Err(ExAstError::new(
                    RefusalCode::ParseError,
                    refusal_arm::PARSE_ERROR,
                    "lexer",
                    format!("unexpected character {ch:?} at {line}:{col}"),
                ))
            }
        }
    }

    fn lex_colon_or_atom(&mut self, line: usize, col: usize) -> Result<Option<Token>, ExAstError> {
        self.advance_byte(); // consume ':'
        if self.peek_byte() == Some(b':') {
            self.advance_byte();
            return Ok(Some(Token {
                kind: TokenKind::DoubleColon,
                line,
                col,
            }));
        }
        match self.peek_byte() {
            Some(b'"') => {
                let name = self.lex_quoted(b'"', line, col)?;
                Ok(Some(Token {
                    kind: TokenKind::Atom(name),
                    line,
                    col,
                }))
            }
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'_') => {
                let start = self.pos;
                self.advance_byte();
                while let Some(b) = self.peek_byte() {
                    if b.is_ascii_alphanumeric() || b == b'_' || b == b'@' {
                        self.advance_byte();
                    } else {
                        break;
                    }
                }
                if matches!(self.peek_byte(), Some(b'?' | b'!'))
                    && self.peek_byte_at(1) != Some(b'=')
                {
                    self.advance_byte();
                }
                let name = self.src[start..self.pos].to_string();
                Ok(Some(Token {
                    kind: TokenKind::Atom(name),
                    line,
                    col,
                }))
            }
            _ => Ok(Some(Token {
                kind: TokenKind::Colon,
                line,
                col,
            })),
        }
    }

    fn lex_quoted(&mut self, quote: u8, line: usize, col: usize) -> Result<String, ExAstError> {
        self.advance_byte(); // opening quote
        let mut out = String::new();
        while let Some(b) = self.peek_byte() {
            if b == quote {
                self.advance_byte();
                return Ok(out);
            }
            if b == b'\\' {
                self.advance_byte();
                let esc = self.advance_char().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::UnbalancedDelim,
                        refusal_arm::UNBALANCED_DELIM,
                        "string",
                        format!("unterminated escape sequence at {line}:{col}"),
                    )
                })?;
                match esc {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '0' => out.push('\0'),
                    '\\' => out.push('\\'),
                    '"' => out.push('"'),
                    '\'' => out.push('\''),
                    'a' => out.push('\x07'),
                    'b' => out.push('\x08'),
                    'f' => out.push('\x0c'),
                    'v' => out.push('\x0b'),
                    'e' => out.push('\x1b'),
                    's' => out.push(' '),
                    'x' => {
                        let h1 = self.advance_char().ok_or_else(|| {
                            ExAstError::new(
                                RefusalCode::BadLiteral,
                                refusal_arm::BAD_LITERAL,
                                "string",
                                format!("incomplete hex escape at {line}:{col}"),
                            )
                        })?;
                        let h2 = self.advance_char().ok_or_else(|| {
                            ExAstError::new(
                                RefusalCode::BadLiteral,
                                refusal_arm::BAD_LITERAL,
                                "string",
                                format!("incomplete hex escape at {line}:{col}"),
                            )
                        })?;
                        let mut hex = String::with_capacity(2);
                        hex.push(h1);
                        hex.push(h2);
                        let code = u8::from_str_radix(&hex, 16).map_err(|_| {
                            ExAstError::new(
                                RefusalCode::BadLiteral,
                                refusal_arm::BAD_LITERAL,
                                "string",
                                format!("invalid hex escape \\x{hex} at {line}:{col}"),
                            )
                        })?;
                        out.push(code as char);
                    }
                    'u' => {
                        let ch = self.lex_unicode_escape(line, col)?;
                        out.push(ch);
                    }
                    '\n' => {}
                    other => out.push(other),
                }
            } else {
                let ch = self.advance_char().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::UnbalancedDelim,
                        refusal_arm::UNBALANCED_DELIM,
                        "string",
                        format!("unterminated string literal at {line}:{col}"),
                    )
                })?;
                out.push(ch);
            }
        }
        Err(ExAstError::new(
            RefusalCode::UnbalancedDelim,
            refusal_arm::UNBALANCED_DELIM,
            if quote == b'"' { "string" } else { "charlist" },
            format!("unterminated literal starting at {line}:{col}"),
        ))
    }

    fn lex_unicode_escape(&mut self, line: usize, col: usize) -> Result<char, ExAstError> {
        let hex = if self.peek_byte() == Some(b'{') {
            self.advance_byte();
            let mut buf = String::new();
            loop {
                let ch = self.advance_char().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::UnbalancedDelim,
                        refusal_arm::UNBALANCED_DELIM,
                        "string",
                        format!("unterminated unicode escape at {line}:{col}"),
                    )
                })?;
                if ch == '}' {
                    break;
                }
                buf.push(ch);
            }
            buf
        } else {
            let mut buf = String::with_capacity(4);
            for _ in 0..4 {
                let ch = self.advance_char().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        "string",
                        format!("incomplete unicode escape at {line}:{col}"),
                    )
                })?;
                buf.push(ch);
            }
            buf
        };
        let code = u32::from_str_radix(&hex, 16).map_err(|_| {
            ExAstError::new(
                RefusalCode::BadLiteral,
                refusal_arm::BAD_LITERAL,
                "string",
                format!("invalid unicode escape \\u{{{hex}}} at {line}:{col}"),
            )
        })?;
        char::from_u32(code).ok_or_else(|| {
            ExAstError::new(
                RefusalCode::BadLiteral,
                refusal_arm::BAD_LITERAL,
                "string",
                format!("invalid unicode scalar 0x{code:x} at {line}:{col}"),
            )
        })
    }

    fn lex_heredoc(&mut self, quote: u8, line: usize, col: usize) -> Result<String, ExAstError> {
        // consume opening 3 quotes
        self.advance_byte();
        self.advance_byte();
        self.advance_byte();
        if self.peek_byte() == Some(b'\r') {
            self.advance_byte();
        }
        if self.peek_byte() == Some(b'\n') {
            self.advance_byte();
        }
        let mut out = String::new();
        while let Some(b) = self.peek_byte() {
            if b == quote
                && self.peek_byte_at(1) == Some(quote)
                && self.peek_byte_at(2) == Some(quote)
            {
                self.advance_byte();
                self.advance_byte();
                self.advance_byte();
                return Ok(out);
            }
            let ch = self.advance_char().ok_or_else(|| {
                ExAstError::new(
                    RefusalCode::UnbalancedDelim,
                    refusal_arm::UNBALANCED_DELIM,
                    "heredoc",
                    format!("unterminated heredoc starting at {line}:{col}"),
                )
            })?;
            out.push(ch);
        }
        Err(ExAstError::new(
            RefusalCode::UnbalancedDelim,
            refusal_arm::UNBALANCED_DELIM,
            "heredoc",
            format!("unterminated heredoc starting at {line}:{col}"),
        ))
    }

    fn lex_sigil(&mut self, line: usize, col: usize) -> Result<Option<Token>, ExAstError> {
        self.advance_byte(); // consume '~'
        let Some(sigil_b) = self.peek_byte() else {
            return Err(ExAstError::new(
                RefusalCode::ParseError,
                refusal_arm::PARSE_ERROR,
                "sigil",
                format!("expected sigil letter at {line}:{col}"),
            ));
        };
        if !sigil_b.is_ascii_alphabetic() {
            return Err(ExAstError::new(
                RefusalCode::ParseError,
                refusal_arm::PARSE_ERROR,
                "sigil",
                format!("expected ASCII letter after '~' at {line}:{col}"),
            ));
        }
        let sigil = sigil_b as char;
        self.advance_byte();
        let Some(open) = self.peek_byte() else {
            return Err(ExAstError::new(
                RefusalCode::UnbalancedDelim,
                refusal_arm::UNBALANCED_DELIM,
                "sigil",
                format!("expected sigil delimiter after '~{sigil}' at {line}:{col}"),
            ));
        };
        let close = match open {
            b'/' => b'/',
            b'|' => b'|',
            b'"' => b'"',
            b'\'' => b'\'',
            b'(' => b')',
            b'[' => b']',
            b'{' => b'}',
            b'<' => b'>',
            _ => {
                return Err(ExAstError::new(
                    RefusalCode::ParseError,
                    refusal_arm::PARSE_ERROR,
                    "sigil",
                    format!(
                        "unsupported sigil delimiter {:?} at {line}:{col}",
                        open as char
                    ),
                ));
            }
        };
        self.advance_byte();
        let mut body = String::new();
        let mut closed = false;
        while let Some(b) = self.peek_byte() {
            if b == b'\\' && self.peek_byte_at(1) == Some(close) {
                self.advance_byte();
                self.advance_byte();
                body.push(close as char);
                continue;
            }
            if b == close {
                self.advance_byte();
                closed = true;
                break;
            }
            let ch = self.advance_char().ok_or_else(|| {
                ExAstError::new(
                    RefusalCode::UnbalancedDelim,
                    refusal_arm::UNBALANCED_DELIM,
                    "sigil",
                    format!("unterminated sigil '~{sigil}' at {line}:{col}"),
                )
            })?;
            body.push(ch);
        }
        if !closed {
            return Err(ExAstError::new(
                RefusalCode::UnbalancedDelim,
                refusal_arm::UNBALANCED_DELIM,
                "sigil",
                format!("unterminated sigil '~{sigil}' at {line}:{col}"),
            ));
        }
        let mut modifiers = String::new();
        while let Some(b) = self.peek_byte() {
            if b.is_ascii_alphabetic() {
                modifiers.push(b as char);
                self.advance_byte();
            } else {
                break;
            }
        }
        Ok(Some(Token {
            kind: TokenKind::Sigil {
                sigil,
                body,
                modifiers,
            },
            line,
            col,
        }))
    }

    fn lex_number(&mut self, line: usize, col: usize) -> Result<Option<Token>, ExAstError> {
        let start = self.pos;
        if self.peek_byte() == Some(b'0') {
            match self.peek_byte_at(1) {
                Some(b'x' | b'X') => {
                    self.advance_byte();
                    self.advance_byte();
                    let digits_start = self.pos;
                    while let Some(b) = self.peek_byte() {
                        if b.is_ascii_hexdigit() || b == b'_' {
                            self.advance_byte();
                        } else {
                            break;
                        }
                    }
                    let clean: String = self.src[digits_start..self.pos]
                        .chars()
                        .filter(|c| *c != '_')
                        .collect();
                    let val = i64::from_str_radix(&clean, 16).map_err(|_| {
                        ExAstError::new(
                            RefusalCode::BadLiteral,
                            refusal_arm::BAD_LITERAL,
                            "int",
                            format!("invalid hex integer literal at {line}:{col}"),
                        )
                    })?;
                    return Ok(Some(Token {
                        kind: TokenKind::Int(val),
                        line,
                        col,
                    }));
                }
                Some(b'b' | b'B') => {
                    self.advance_byte();
                    self.advance_byte();
                    let digits_start = self.pos;
                    while let Some(b) = self.peek_byte() {
                        if matches!(b, b'0' | b'1' | b'_') {
                            self.advance_byte();
                        } else {
                            break;
                        }
                    }
                    let clean: String = self.src[digits_start..self.pos]
                        .chars()
                        .filter(|c| *c != '_')
                        .collect();
                    let val = i64::from_str_radix(&clean, 2).map_err(|_| {
                        ExAstError::new(
                            RefusalCode::BadLiteral,
                            refusal_arm::BAD_LITERAL,
                            "int",
                            format!("invalid binary integer literal at {line}:{col}"),
                        )
                    })?;
                    return Ok(Some(Token {
                        kind: TokenKind::Int(val),
                        line,
                        col,
                    }));
                }
                Some(b'o' | b'O') => {
                    self.advance_byte();
                    self.advance_byte();
                    let digits_start = self.pos;
                    while let Some(b) = self.peek_byte() {
                        if matches!(b, b'0'..=b'7' | b'_') {
                            self.advance_byte();
                        } else {
                            break;
                        }
                    }
                    let clean: String = self.src[digits_start..self.pos]
                        .chars()
                        .filter(|c| *c != '_')
                        .collect();
                    let val = i64::from_str_radix(&clean, 8).map_err(|_| {
                        ExAstError::new(
                            RefusalCode::BadLiteral,
                            refusal_arm::BAD_LITERAL,
                            "int",
                            format!("invalid octal integer literal at {line}:{col}"),
                        )
                    })?;
                    return Ok(Some(Token {
                        kind: TokenKind::Int(val),
                        line,
                        col,
                    }));
                }
                _ => {}
            }
        }

        while let Some(b) = self.peek_byte() {
            if b.is_ascii_digit() || b == b'_' {
                self.advance_byte();
            } else {
                break;
            }
        }

        let mut is_float = false;
        if self.peek_byte() == Some(b'.')
            && self.peek_byte_at(1).is_some_and(|b| b.is_ascii_digit())
        {
            is_float = true;
            self.advance_byte(); // '.'
            while let Some(b) = self.peek_byte() {
                if b.is_ascii_digit() || b == b'_' {
                    self.advance_byte();
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek_byte(), Some(b'e' | b'E')) {
            is_float = true;
            self.advance_byte();
            if matches!(self.peek_byte(), Some(b'+' | b'-')) {
                self.advance_byte();
            }
            let exp_start = self.pos;
            while let Some(b) = self.peek_byte() {
                if b.is_ascii_digit() || b == b'_' {
                    self.advance_byte();
                } else {
                    break;
                }
            }
            if self.pos == exp_start {
                return Err(ExAstError::new(
                    RefusalCode::BadLiteral,
                    refusal_arm::BAD_LITERAL,
                    "float",
                    format!("missing exponent digits at {line}:{col}"),
                ));
            }
        }

        let raw: String = self.src[start..self.pos]
            .chars()
            .filter(|c| *c != '_')
            .collect();
        if is_float {
            if raw.parse::<f64>().is_err() {
                return Err(ExAstError::new(
                    RefusalCode::BadLiteral,
                    refusal_arm::BAD_LITERAL,
                    "float",
                    format!("invalid float literal {raw:?} at {line}:{col}"),
                ));
            }
            Ok(Some(Token {
                kind: TokenKind::Float(raw),
                line,
                col,
            }))
        } else {
            let val = raw.parse::<i64>().map_err(|_| {
                ExAstError::new(
                    RefusalCode::BadLiteral,
                    refusal_arm::BAD_LITERAL,
                    "int",
                    format!("integer literal {raw:?} out of i64 range at {line}:{col}"),
                )
            })?;
            Ok(Some(Token {
                kind: TokenKind::Int(val),
                line,
                col,
            }))
        }
    }

    fn lex_alias(&mut self, line: usize, col: usize) -> Result<Option<Token>, ExAstError> {
        let start = self.pos;
        self.advance_byte();
        while let Some(b) = self.peek_byte() {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.advance_byte();
            } else {
                break;
            }
        }
        let name = self.src[start..self.pos].to_string();
        Ok(Some(Token {
            kind: TokenKind::Alias(name),
            line,
            col,
        }))
    }

    fn lex_ident_or_keyword(
        &mut self,
        line: usize,
        col: usize,
    ) -> Result<Option<Token>, ExAstError> {
        let start = self.pos;
        self.advance_byte();
        while let Some(b) = self.peek_byte() {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.advance_byte();
            } else {
                break;
            }
        }
        if matches!(self.peek_byte(), Some(b'?' | b'!')) && self.peek_byte_at(1) != Some(b'=') {
            self.advance_byte();
        }
        let ident = &self.src[start..self.pos];
        if self.peek_byte() == Some(b':') && self.peek_byte_at(1) != Some(b':') {
            self.advance_byte();
            return Ok(Some(Token {
                kind: TokenKind::KwKey(ident.to_string()),
                line,
                col,
            }));
        }
        let kind = match ident {
            "defmodule" => TokenKind::KwDefmodule,
            "def" => TokenKind::KwDef,
            "defp" => TokenKind::KwDefp,
            "defmacro" => TokenKind::KwDefmacro,
            "defmacrop" => TokenKind::KwDefmacrop,
            "defstruct" => TokenKind::KwDefstruct,
            "alias" => TokenKind::KwAlias,
            "import" => TokenKind::KwImport,
            "require" => TokenKind::KwRequire,
            "use" => TokenKind::KwUse,
            "do" => TokenKind::KwDo,
            "end" => TokenKind::KwEnd,
            "else" => TokenKind::KwElse,
            "when" => TokenKind::KwWhen,
            "case" => TokenKind::KwCase,
            "cond" => TokenKind::KwCond,
            "with" => TokenKind::KwWith,
            "if" => TokenKind::KwIf,
            "fn" => TokenKind::KwFn,
            "raise" => TokenKind::KwRaise,
            "and" => TokenKind::KwAnd,
            "or" => TokenKind::KwOr,
            "not" => TokenKind::KwNot,
            "in" => TokenKind::KwIn,
            "bnot" => TokenKind::KwBnot,
            "true" => TokenKind::KwTrue,
            "false" => TokenKind::KwFalse,
            "nil" => TokenKind::KwNil,
            _ => TokenKind::Ident(ident.to_string()),
        };
        Ok(Some(Token { kind, line, col }))
    }
}

// ---------------------------------------------------------------------------
// Recursive-descent parser
// ---------------------------------------------------------------------------

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
    nodes: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            depth: 0,
            nodes: 0,
        }
    }

    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("EOF token always present"))
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    fn peek_at(&self, offset: usize) -> &TokenKind {
        self.tokens
            .get(self.pos + offset)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek_kind(), TokenKind::Eof)
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos < self.tokens.len().saturating_sub(1) {
            self.pos += 1;
        }
        tok
    }

    fn skip_seps(&mut self) {
        while matches!(self.peek_kind(), TokenKind::Newline | TokenKind::Semicolon) {
            self.advance();
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek_kind(), TokenKind::Newline) {
            self.advance();
        }
    }

    fn enter(&mut self) -> Result<(), ExAstError> {
        self.depth += 1;
        if self.depth > MAX_EX_AST_DEPTH {
            return Err(ExAstError::new(
                RefusalCode::NestingDepth,
                refusal_arm::NESTING_DEPTH,
                "parser",
                format!("AST nesting depth exceeds maximum {MAX_EX_AST_DEPTH}"),
            ));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn bump_node(&mut self) -> Result<(), ExAstError> {
        self.nodes += 1;
        if self.nodes > MAX_EX_NODES {
            return Err(ExAstError::new(
                RefusalCode::NodeLimit,
                refusal_arm::NODE_LIMIT,
                "parser",
                format!("AST node count exceeds maximum {MAX_EX_NODES}"),
            ));
        }
        Ok(())
    }

    fn parse_err(&self, node: &str, detail: impl Into<String>) -> ExAstError {
        ExAstError::new(
            RefusalCode::ParseError,
            refusal_arm::PARSE_ERROR,
            node,
            detail,
        )
    }

    fn delim_err(&self, node: &str, detail: impl Into<String>) -> ExAstError {
        ExAstError::new(
            RefusalCode::UnbalancedDelim,
            refusal_arm::UNBALANCED_DELIM,
            node,
            detail,
        )
    }

    fn expect_end(&mut self, ctx: &str) -> Result<(), ExAstError> {
        self.skip_seps();
        if matches!(self.peek_kind(), TokenKind::KwEnd) {
            self.advance();
            Ok(())
        } else {
            let tok = self.peek();
            Err(self.delim_err(
                ctx,
                format!(
                    "expected 'end' to close {ctx}, found {:?} at {}:{}",
                    tok.kind, tok.line, tok.col
                ),
            ))
        }
    }

    fn expect_delim(&mut self, expected: &TokenKind, label: &str) -> Result<(), ExAstError> {
        if self.peek_kind() == expected {
            self.advance();
            Ok(())
        } else {
            let tok = self.peek();
            Err(self.delim_err(
                label,
                format!(
                    "expected {label}, found {:?} at {}:{}",
                    tok.kind, tok.line, tok.col
                ),
            ))
        }
    }

    // --- Program & Module ---

    fn parse_program(&mut self) -> Result<ExProgram, ExAstError> {
        let mut modules = Vec::new();
        loop {
            self.skip_seps();
            if self.at_eof() {
                break;
            }
            if !matches!(self.peek_kind(), TokenKind::KwDefmodule) {
                let tok = self.peek();
                return Err(self.parse_err(
                    "program",
                    format!(
                        "expected 'defmodule', found {:?} at {}:{}",
                        tok.kind, tok.line, tok.col
                    ),
                ));
            }
            modules.push(self.parse_module()?);
        }
        Ok(ExProgram { modules })
    }

    fn parse_module(&mut self) -> Result<ExModule, ExAstError> {
        self.enter()?;
        self.bump_node()?;
        self.advance(); // consume 'defmodule'
        let name = self.parse_module_name()?;
        if !matches!(self.peek_kind(), TokenKind::KwDo) {
            let tok = self.peek();
            return Err(self.parse_err(
                "defmodule",
                format!(
                    "expected 'do' after module name {}, found {:?} at {}:{}",
                    name.as_str(),
                    tok.kind,
                    tok.line,
                    tok.col
                ),
            ));
        }
        self.advance(); // consume 'do'

        let mut moduledoc: Option<String> = None;
        let mut directives = Vec::new();
        let mut struct_def: Option<Vec<ExStructField>> = None;
        let mut attributes = Vec::new();
        let mut functions = Vec::new();
        let mut pending_doc: Option<String> = None;
        let mut pending_spec: Option<String> = None;

        loop {
            self.skip_seps();
            match self.peek_kind() {
                TokenKind::KwEnd => {
                    self.advance();
                    break;
                }
                TokenKind::Eof => {
                    return Err(self.delim_err(
                        "defmodule",
                        format!("unclosed 'defmodule {}' (missing 'end')", name.as_str()),
                    ));
                }
                TokenKind::KwAlias
                | TokenKind::KwImport
                | TokenKind::KwRequire
                | TokenKind::KwUse => {
                    directives.push(self.parse_directive()?);
                }
                TokenKind::KwDefstruct => {
                    let fields = self.parse_defstruct()?;
                    struct_def = Some(fields);
                }
                TokenKind::At => {
                    self.parse_module_attr(
                        &mut moduledoc,
                        &mut pending_doc,
                        &mut pending_spec,
                        &mut attributes,
                    )?;
                }
                TokenKind::KwDef
                | TokenKind::KwDefp
                | TokenKind::KwDefmacro
                | TokenKind::KwDefmacrop => {
                    let doc = pending_doc.take();
                    let spec = pending_spec.take();
                    functions.push(self.parse_function(doc, spec)?);
                }
                _ => {
                    let tok = self.peek();
                    return Err(self.parse_err(
                        "defmodule",
                        format!(
                            "unexpected token {:?} inside module {} at {}:{}",
                            tok.kind,
                            name.as_str(),
                            tok.line,
                            tok.col
                        ),
                    ));
                }
            }
        }

        self.leave();
        Ok(ExModule {
            name,
            moduledoc,
            directives,
            struct_def,
            attributes,
            functions,
        })
    }

    fn parse_module_name(&mut self) -> Result<ModuleName, ExAstError> {
        let mut parts = Vec::new();
        match self.advance().kind {
            TokenKind::Alias(seg) => parts.push(seg),
            other => {
                return Err(self.parse_err(
                    "module_name",
                    format!("expected module alias segment, found {other:?}"),
                ));
            }
        }
        while matches!(self.peek_kind(), TokenKind::Dot)
            && matches!(self.peek_at(1), TokenKind::Alias(_))
        {
            self.advance(); // '.'
            if let TokenKind::Alias(seg) = self.advance().kind {
                parts.push(seg);
            }
        }
        Ok(ModuleName(parts.join(".")))
    }

    fn parse_directive(&mut self) -> Result<ExDirective, ExAstError> {
        self.bump_node()?;
        let kind = match self.advance().kind {
            TokenKind::KwAlias => DirectiveKind::Alias,
            TokenKind::KwImport => DirectiveKind::Import,
            TokenKind::KwRequire => DirectiveKind::Require,
            TokenKind::KwUse => DirectiveKind::Use,
            other => {
                return Err(
                    self.parse_err("directive", format!("unexpected directive token {other:?}"))
                );
            }
        };
        let module = self.parse_module_name()?;
        let opts = if matches!(self.peek_kind(), TokenKind::Comma) {
            self.advance();
            Some(self.consume_line_text())
        } else {
            None
        };
        Ok(ExDirective { kind, module, opts })
    }

    fn consume_line_text(&mut self) -> String {
        let mut parts = Vec::new();
        let mut depth: usize = 0;
        loop {
            match self.peek_kind() {
                TokenKind::Eof => break,
                TokenKind::Newline | TokenKind::Semicolon if depth == 0 => break,
                TokenKind::LParen
                | TokenKind::LBracket
                | TokenKind::LBrace
                | TokenKind::PercentBrace => {
                    depth += 1;
                    parts.push(format_token(&self.advance().kind));
                }
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    depth = depth.saturating_sub(1);
                    parts.push(format_token(&self.advance().kind));
                }
                _ => {
                    parts.push(format_token(&self.advance().kind));
                }
            }
        }
        parts.join(" ")
    }

    fn parse_defstruct(&mut self) -> Result<Vec<ExStructField>, ExAstError> {
        self.bump_node()?;
        self.advance(); // consume 'defstruct'
        let has_paren = if matches!(self.peek_kind(), TokenKind::LParen) {
            self.advance();
            true
        } else {
            false
        };
        let has_bracket = if matches!(self.peek_kind(), TokenKind::LBracket) {
            self.advance();
            true
        } else {
            false
        };
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if has_bracket && matches!(self.peek_kind(), TokenKind::RBracket) {
                self.advance();
                break;
            }
            if !has_bracket
                && fields.is_empty()
                && matches!(self.peek_kind(), TokenKind::Eof | TokenKind::RParen)
            {
                break;
            }
            if self.at_eof() {
                if has_bracket {
                    return Err(self.delim_err("defstruct", "unclosed '[' in defstruct"));
                }
                break;
            }
            match self.advance().kind {
                TokenKind::Atom(name) => {
                    fields.push(ExStructField {
                        name: Ident(name),
                        default: None,
                    });
                }
                TokenKind::KwKey(name) => {
                    let default = self.parse_expr()?;
                    fields.push(ExStructField {
                        name: Ident(name),
                        default: Some(default),
                    });
                }
                other => {
                    return Err(self.parse_err(
                        "defstruct",
                        format!("expected struct field atom or keyword, found {other:?}"),
                    ));
                }
            }
            if has_bracket {
                self.skip_newlines();
                if matches!(self.peek_kind(), TokenKind::Comma) {
                    self.advance();
                } else if !matches!(self.peek_kind(), TokenKind::RBracket) {
                    return Err(self.parse_err(
                        "defstruct",
                        format!(
                            "expected ',' or ']' in defstruct, found {:?}",
                            self.peek_kind()
                        ),
                    ));
                }
            } else if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        if has_paren {
            self.expect_delim(&TokenKind::RParen, "')'")?;
        }
        Ok(fields)
    }

    fn parse_module_attr(
        &mut self,
        moduledoc: &mut Option<String>,
        pending_doc: &mut Option<String>,
        pending_spec: &mut Option<String>,
        attributes: &mut Vec<(Ident, ExExpr)>,
    ) -> Result<(), ExAstError> {
        self.bump_node()?;
        self.advance(); // consume '@'
        let attr_name = match self.advance().kind {
            TokenKind::Ident(s) => s,
            other => {
                return Err(self.parse_err(
                    "module_attr",
                    format!("expected attribute name after '@', found {other:?}"),
                ));
            }
        };
        match attr_name.as_str() {
            "moduledoc" => {
                let expr = self.parse_expr()?;
                match expr {
                    ExExpr::Lit(ExLiteral::String(s)) => *moduledoc = Some(s),
                    ExExpr::Lit(ExLiteral::Bool(false)) => *moduledoc = None,
                    other => attributes.push((Ident(attr_name), other)),
                }
            }
            "doc" => {
                let expr = self.parse_expr()?;
                match expr {
                    ExExpr::Lit(ExLiteral::String(s)) => *pending_doc = Some(s),
                    ExExpr::Lit(ExLiteral::Bool(false)) => *pending_doc = None,
                    other => attributes.push((Ident(attr_name), other)),
                }
            }
            "spec" => {
                let text = self.consume_line_text();
                *pending_spec = Some(text);
            }
            "type" | "typep" | "opaque" | "callback" | "macrocallback" => {
                let text = self.consume_line_text();
                attributes.push((Ident(attr_name), ExExpr::Lit(ExLiteral::String(text))));
            }
            _ => {
                let expr = self.parse_expr()?;
                attributes.push((Ident(attr_name), expr));
            }
        }
        Ok(())
    }

    fn parse_function(
        &mut self,
        doc: Option<String>,
        spec: Option<String>,
    ) -> Result<ExFunction, ExAstError> {
        self.enter()?;
        self.bump_node()?;
        let kind = match self.advance().kind {
            TokenKind::KwDef => DefKind::Def,
            TokenKind::KwDefp => DefKind::Defp,
            TokenKind::KwDefmacro => DefKind::Defmacro,
            TokenKind::KwDefmacrop => DefKind::Defmacrop,
            other => {
                return Err(self.parse_err(
                    "function",
                    format!("expected def/defp/defmacro/defmacrop, found {other:?}"),
                ));
            }
        };
        let name = self.parse_ident_token("function name")?;
        let params = if matches!(self.peek_kind(), TokenKind::LParen) {
            self.advance();
            self.parse_pattern_list(&TokenKind::RParen, "')'")?
        } else {
            self.parse_bare_params()?
        };
        if params.len() > MAX_EX_PARAMS {
            return Err(ExAstError::new(
                RefusalCode::BadArity,
                refusal_arm::BAD_ARITY,
                name.as_str(),
                format!(
                    "function parameter count {} exceeds maximum {MAX_EX_PARAMS}",
                    params.len()
                ),
            ));
        }

        let guard = if matches!(self.peek_kind(), TokenKind::KwWhen) {
            self.advance();
            Some(self.parse_expr()?)
        } else {
            None
        };

        let body = if matches!(self.peek_kind(), TokenKind::Comma) {
            self.advance();
            self.skip_newlines();
            match self.advance().kind {
                TokenKind::KwKey(k) if k == "do" => self.parse_expr()?,
                other => {
                    return Err(self.parse_err(
                        "function",
                        format!("expected 'do:' in inline function definition, found {other:?}"),
                    ));
                }
            }
        } else if matches!(self.peek_kind(), TokenKind::KwDo) {
            self.advance();
            let b = self.parse_block_until(&[TokenKind::KwEnd], "function")?;
            self.expect_end(name.as_str())?;
            b
        } else {
            return Err(self.parse_err(
                "function",
                format!(
                    "expected 'do' or ', do:' for function {}, found {:?}",
                    name.as_str(),
                    self.peek_kind()
                ),
            ));
        };

        self.leave();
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

    fn parse_ident_token(&mut self, ctx: &str) -> Result<Ident, ExAstError> {
        match self.advance().kind {
            TokenKind::Ident(s) => Ok(Ident(s)),
            other => Err(self.parse_err(ctx, format!("expected {ctx}, found {other:?}"))),
        }
    }

    fn parse_bare_params(&mut self) -> Result<Vec<ExPattern>, ExAstError> {
        let mut params = Vec::new();
        loop {
            match self.peek_kind() {
                TokenKind::KwDo
                | TokenKind::KwWhen
                | TokenKind::Comma
                | TokenKind::Newline
                | TokenKind::Semicolon
                | TokenKind::Eof => break,
                _ => {
                    params.push(self.parse_pattern()?);
                    if matches!(self.peek_kind(), TokenKind::Comma) {
                        if matches!(self.peek_at(1), TokenKind::KwKey(k) if k == "do") {
                            break;
                        }
                        self.advance();
                    } else {
                        break;
                    }
                }
            }
        }
        Ok(params)
    }

    fn parse_pattern_list(
        &mut self,
        end: &TokenKind,
        label: &str,
    ) -> Result<Vec<ExPattern>, ExAstError> {
        let mut items = Vec::new();
        loop {
            self.skip_newlines();
            if self.peek_kind() == end {
                self.advance();
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err(label, format!("unclosed delimiter, expected {label}")));
            }
            items.push(self.parse_pattern()?);
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else if self.peek_kind() != end {
                let tok = self.peek();
                return Err(self.delim_err(
                    label,
                    format!(
                        "expected ',' or {label}, found {:?} at {}:{}",
                        tok.kind, tok.line, tok.col
                    ),
                ));
            }
        }
        Ok(items)
    }

    // --- Patterns ---

    fn parse_pattern(&mut self) -> Result<ExPattern, ExAstError> {
        self.enter()?;
        let left = self.parse_pattern_atom()?;
        let pat = if matches!(self.peek_kind(), TokenKind::Eq) {
            self.advance();
            self.bump_node()?;
            let right = self.parse_pattern()?;
            ExPattern::Match(Box::new(left), Box::new(right))
        } else {
            left
        };
        self.leave();
        Ok(pat)
    }

    fn parse_pattern_atom(&mut self) -> Result<ExPattern, ExAstError> {
        self.bump_node()?;
        match self.peek_kind().clone() {
            TokenKind::Ident(s) => {
                self.advance();
                if s == "_" {
                    Ok(ExPattern::Wildcard)
                } else {
                    Ok(ExPattern::Var(s))
                }
            }
            TokenKind::Caret => {
                self.advance();
                match self.advance().kind {
                    TokenKind::Ident(s) => Ok(ExPattern::Pin(s)),
                    other => Err(self.parse_err(
                        "pin_pattern",
                        format!("expected variable name after '^', found {other:?}"),
                    )),
                }
            }
            TokenKind::Minus => {
                if let TokenKind::Int(n) = self.peek_at(1).clone() {
                    self.advance();
                    self.advance();
                    let neg = n.checked_neg().ok_or_else(|| {
                        ExAstError::new(
                            RefusalCode::BadLiteral,
                            refusal_arm::BAD_LITERAL,
                            "int",
                            "negative integer literal overflow",
                        )
                    })?;
                    Ok(ExPattern::Lit(ExLiteral::Integer(neg)))
                } else {
                    Err(self.parse_err("pattern", "unexpected '-' in pattern"))
                }
            }
            TokenKind::Int(n) => {
                self.advance();
                Ok(ExPattern::Lit(ExLiteral::Integer(n)))
            }
            TokenKind::Float(s) => {
                self.advance();
                Ok(ExPattern::Lit(ExLiteral::Float(s)))
            }
            TokenKind::Str(s) => {
                self.advance();
                Ok(ExPattern::Lit(ExLiteral::String(s)))
            }
            TokenKind::Charlist(s) => {
                self.advance();
                Ok(ExPattern::Lit(ExLiteral::Charlist(s)))
            }
            TokenKind::Atom(s) => {
                self.advance();
                Ok(ExPattern::Lit(ExLiteral::Atom(s)))
            }
            TokenKind::KwTrue => {
                self.advance();
                Ok(ExPattern::Lit(ExLiteral::Bool(true)))
            }
            TokenKind::KwFalse => {
                self.advance();
                Ok(ExPattern::Lit(ExLiteral::Bool(false)))
            }
            TokenKind::KwNil => {
                self.advance();
                Ok(ExPattern::Lit(ExLiteral::Nil))
            }
            TokenKind::Sigil {
                sigil,
                body,
                modifiers,
            } => {
                self.advance();
                Ok(ExPattern::Lit(ExLiteral::Sigil {
                    sigil,
                    body,
                    modifiers,
                }))
            }
            TokenKind::LBrace => {
                self.advance();
                let elems = self.parse_pattern_list(&TokenKind::RBrace, "'}'")?;
                Ok(ExPattern::Tuple(elems))
            }
            TokenKind::LBracket => {
                self.advance();
                self.parse_list_pattern()
            }
            TokenKind::PercentBrace => {
                self.advance();
                self.parse_map_pattern()
            }
            TokenKind::Percent => {
                self.advance();
                let module = self.parse_module_name()?;
                self.expect_delim(&TokenKind::LBrace, "'{'")?;
                let fields = self.parse_struct_pattern_fields()?;
                Ok(ExPattern::Struct { module, fields })
            }
            other => {
                Err(self.parse_err("pattern", format!("unexpected token in pattern: {other:?}")))
            }
        }
    }

    fn parse_list_pattern(&mut self) -> Result<ExPattern, ExAstError> {
        let mut items = Vec::new();
        let mut tail = None;
        loop {
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::RBracket) {
                self.advance();
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err("list_pattern", "unclosed '[' in pattern"));
            }
            items.push(self.parse_pattern()?);
            self.skip_newlines();
            match self.peek_kind() {
                TokenKind::Comma => {
                    self.advance();
                }
                TokenKind::Pipe => {
                    self.advance();
                    tail = Some(Box::new(self.parse_pattern()?));
                    self.skip_newlines();
                    self.expect_delim(&TokenKind::RBracket, "']'")?;
                    break;
                }
                TokenKind::RBracket => {
                    self.advance();
                    break;
                }
                other => {
                    return Err(self.delim_err(
                        "list_pattern",
                        format!("expected ',', '|', or ']' in list pattern, found {other:?}"),
                    ));
                }
            }
        }
        Ok(ExPattern::List(items, tail))
    }

    fn parse_map_pattern(&mut self) -> Result<ExPattern, ExAstError> {
        let mut entries = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::RBrace) {
                self.advance();
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err("map_pattern", "unclosed '%{' in pattern"));
            }
            let (key, val) = if let TokenKind::KwKey(k) = self.peek_kind().clone() {
                self.advance();
                (ExLiteral::Atom(k), self.parse_pattern()?)
            } else {
                let k = self.parse_literal_only("map pattern key")?;
                if !matches!(self.peek_kind(), TokenKind::FatArrow) {
                    return Err(self.parse_err(
                        "map_pattern",
                        format!("expected '=>' after map key, found {:?}", self.peek_kind()),
                    ));
                }
                self.advance();
                (k, self.parse_pattern()?)
            };
            entries.push((key, val));
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else if !matches!(self.peek_kind(), TokenKind::RBrace) {
                return Err(self.delim_err(
                    "map_pattern",
                    format!(
                        "expected ',' or '}}' in map pattern, found {:?}",
                        self.peek_kind()
                    ),
                ));
            }
        }
        Ok(ExPattern::Map(entries))
    }

    fn parse_struct_pattern_fields(&mut self) -> Result<Vec<(Ident, ExPattern)>, ExAstError> {
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::RBrace) {
                self.advance();
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err("struct_pattern", "unclosed '%Struct{' in pattern"));
            }
            let name = match self.advance().kind {
                TokenKind::KwKey(k) => Ident(k),
                other => {
                    return Err(self.parse_err(
                        "struct_pattern",
                        format!("expected field keyword in struct pattern, found {other:?}"),
                    ));
                }
            };
            let pat = self.parse_pattern()?;
            fields.push((name, pat));
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else if !matches!(self.peek_kind(), TokenKind::RBrace) {
                return Err(self.delim_err(
                    "struct_pattern",
                    format!(
                        "expected ',' or '}}' in struct pattern, found {:?}",
                        self.peek_kind()
                    ),
                ));
            }
        }
        Ok(fields)
    }

    fn parse_literal_only(&mut self, ctx: &str) -> Result<ExLiteral, ExAstError> {
        match self.advance().kind {
            TokenKind::Int(n) => Ok(ExLiteral::Integer(n)),
            TokenKind::Float(s) => Ok(ExLiteral::Float(s)),
            TokenKind::Str(s) => Ok(ExLiteral::String(s)),
            TokenKind::Charlist(s) => Ok(ExLiteral::Charlist(s)),
            TokenKind::Atom(s) => Ok(ExLiteral::Atom(s)),
            TokenKind::KwTrue => Ok(ExLiteral::Bool(true)),
            TokenKind::KwFalse => Ok(ExLiteral::Bool(false)),
            TokenKind::KwNil => Ok(ExLiteral::Nil),
            TokenKind::Sigil {
                sigil,
                body,
                modifiers,
            } => Ok(ExLiteral::Sigil {
                sigil,
                body,
                modifiers,
            }),
            other => {
                Err(self.parse_err(ctx, format!("expected literal for {ctx}, found {other:?}")))
            }
        }
    }

    // --- Expressions (precedence climbing / recursive descent) ---

    fn parse_expr(&mut self) -> Result<ExExpr, ExAstError> {
        self.enter()?;
        let expr = self.parse_match()?;
        self.leave();
        Ok(expr)
    }

    fn parse_match(&mut self) -> Result<ExExpr, ExAstError> {
        let left = self.parse_pipe()?;
        if matches!(self.peek_kind(), TokenKind::Eq) {
            self.advance();
            self.bump_node()?;
            self.enter()?;
            let right = self.parse_match();
            self.leave();
            let right = right?;
            Ok(ExExpr::Binary {
                op: BinaryOp::Match,
                left: Box::new(left),
                right: Box::new(right),
            })
        } else {
            Ok(left)
        }
    }

    fn parse_pipe(&mut self) -> Result<ExExpr, ExAstError> {
        let saved_depth = self.depth;
        let mut expr = self.parse_or()?;
        loop {
            let mut look = 0;
            while matches!(self.peek_at(look), TokenKind::Newline) {
                look += 1;
            }
            if !matches!(self.peek_at(look), TokenKind::PipeOp) {
                break;
            }
            for _ in 0..look {
                self.advance();
            }
            self.advance(); // '|>'
            self.skip_newlines();
            self.bump_node()?;
            self.enter()?;
            let right = self.parse_or()?;
            expr = ExExpr::Pipe {
                left: Box::new(expr),
                right: Box::new(right),
            };
        }
        self.depth = saved_depth;
        Ok(expr)
    }

    fn parse_or(&mut self) -> Result<ExExpr, ExAstError> {
        let saved_depth = self.depth;
        let mut expr = self.parse_and()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::KwOr => BinaryOp::Or,
                TokenKind::PipePipe => BinaryOp::OrElse,
                _ => break,
            };
            self.advance();
            self.bump_node()?;
            self.enter()?;
            let right = self.parse_and()?;
            expr = ExExpr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
            };
        }
        self.depth = saved_depth;
        Ok(expr)
    }

    fn parse_and(&mut self) -> Result<ExExpr, ExAstError> {
        let saved_depth = self.depth;
        let mut expr = self.parse_comparison()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::KwAnd => BinaryOp::And,
                TokenKind::AmpAmp => BinaryOp::AndAlso,
                _ => break,
            };
            self.advance();
            self.bump_node()?;
            self.enter()?;
            let right = self.parse_comparison()?;
            expr = ExExpr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
            };
        }
        self.depth = saved_depth;
        Ok(expr)
    }

    fn parse_comparison(&mut self) -> Result<ExExpr, ExAstError> {
        let saved_depth = self.depth;
        let mut expr = self.parse_concat()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::EqEq => BinaryOp::Eq,
                TokenKind::BangEq => BinaryOp::Neq,
                TokenKind::EqEqEq => BinaryOp::StrictEq,
                TokenKind::BangEqEq => BinaryOp::StrictNeq,
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::LtEq => BinaryOp::Le,
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::GtEq => BinaryOp::Ge,
                TokenKind::KwIn => BinaryOp::In,
                TokenKind::KwNot if matches!(self.peek_at(1), TokenKind::KwIn) => {
                    self.advance();
                    BinaryOp::NotIn
                }
                _ => break,
            };
            self.advance();
            self.bump_node()?;
            self.enter()?;
            let right = self.parse_concat()?;
            expr = ExExpr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
            };
        }
        self.depth = saved_depth;
        Ok(expr)
    }

    fn parse_concat(&mut self) -> Result<ExExpr, ExAstError> {
        let left = self.parse_add()?;
        let op = match self.peek_kind() {
            TokenKind::Concat => BinaryOp::Concat,
            TokenKind::PlusPlus => BinaryOp::ListConcat,
            TokenKind::MinusMinus => BinaryOp::ListSub,
            _ => return Ok(left),
        };
        self.advance();
        self.bump_node()?;
        self.enter()?;
        let right = self.parse_concat();
        self.leave();
        let right = right?;
        Ok(ExExpr::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        })
    }

    fn parse_add(&mut self) -> Result<ExExpr, ExAstError> {
        let saved_depth = self.depth;
        let mut expr = self.parse_mul()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _ => break,
            };
            self.advance();
            self.bump_node()?;
            self.enter()?;
            let right = self.parse_mul()?;
            expr = ExExpr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
            };
        }
        self.depth = saved_depth;
        Ok(expr)
    }

    fn parse_mul(&mut self) -> Result<ExExpr, ExAstError> {
        let saved_depth = self.depth;
        let mut expr = self.parse_unary()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                _ => break,
            };
            self.advance();
            self.bump_node()?;
            self.enter()?;
            let right = self.parse_unary()?;
            expr = ExExpr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
            };
        }
        self.depth = saved_depth;
        Ok(expr)
    }

    fn parse_unary(&mut self) -> Result<ExExpr, ExAstError> {
        let op = match self.peek_kind() {
            TokenKind::Bang => Some(UnaryOp::Bang),
            TokenKind::KwNot => Some(UnaryOp::Not),
            TokenKind::Minus => Some(UnaryOp::Neg),
            TokenKind::Plus => Some(UnaryOp::Pos),
            TokenKind::KwBnot => Some(UnaryOp::Bnot),
            TokenKind::Amp => Some(UnaryOp::Capture),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            self.bump_node()?;
            if matches!(op, UnaryOp::Neg)
                && matches!(self.peek_kind(), TokenKind::Int(_))
                && let TokenKind::Int(n) = self.advance().kind
            {
                let neg = n.checked_neg().ok_or_else(|| {
                    ExAstError::new(
                        RefusalCode::BadLiteral,
                        refusal_arm::BAD_LITERAL,
                        "int",
                        "negative integer literal overflow",
                    )
                })?;
                return Ok(ExExpr::Lit(ExLiteral::Integer(neg)));
            }
            self.enter()?;
            let expr = self.parse_unary();
            self.leave();
            let expr = expr?;
            return Ok(ExExpr::Unary {
                op,
                expr: Box::new(expr),
            });
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<ExExpr, ExAstError> {
        let saved_depth = self.depth;
        let mut expr = self.parse_primary()?;
        while matches!(self.peek_kind(), TokenKind::LBracket) {
            self.advance();
            self.bump_node()?;
            self.enter()?;
            let key = self.parse_expr()?;
            self.expect_delim(&TokenKind::RBracket, "']'")?;
            expr = ExExpr::Access {
                target: Box::new(expr),
                key: Box::new(key),
            };
        }
        self.depth = saved_depth;
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<ExExpr, ExAstError> {
        self.bump_node()?;
        match self.peek_kind().clone() {
            TokenKind::Int(n) => {
                self.advance();
                Ok(ExExpr::Lit(ExLiteral::Integer(n)))
            }
            TokenKind::Float(s) => {
                self.advance();
                Ok(ExExpr::Lit(ExLiteral::Float(s)))
            }
            TokenKind::Str(s) => {
                self.advance();
                Ok(ExExpr::Lit(ExLiteral::String(s)))
            }
            TokenKind::Charlist(s) => {
                self.advance();
                Ok(ExExpr::Lit(ExLiteral::Charlist(s)))
            }
            TokenKind::Atom(s) => {
                self.advance();
                if matches!(self.peek_kind(), TokenKind::Dot)
                    && matches!(self.peek_at(1), TokenKind::Ident(_))
                {
                    self.advance(); // '.'
                    let name = self.parse_ident_token("remote call name")?;
                    let args = if matches!(self.peek_kind(), TokenKind::LParen) {
                        self.advance();
                        self.parse_arg_list(&TokenKind::RParen, "')'")?
                    } else {
                        Vec::new()
                    };
                    if args.len() > MAX_EX_ARITY {
                        return Err(ExAstError::new(
                            RefusalCode::BadArity,
                            refusal_arm::BAD_ARITY,
                            name.as_str(),
                            format!("call arity {} exceeds maximum {MAX_EX_ARITY}", args.len()),
                        ));
                    }
                    Ok(ExExpr::RemoteCall {
                        module: ModuleName(format!(":{s}")),
                        name,
                        args,
                    })
                } else {
                    Ok(ExExpr::Lit(ExLiteral::Atom(s)))
                }
            }
            TokenKind::KwTrue => {
                self.advance();
                Ok(ExExpr::Lit(ExLiteral::Bool(true)))
            }
            TokenKind::KwFalse => {
                self.advance();
                Ok(ExExpr::Lit(ExLiteral::Bool(false)))
            }
            TokenKind::KwNil => {
                self.advance();
                Ok(ExExpr::Lit(ExLiteral::Nil))
            }
            TokenKind::Sigil {
                sigil,
                body,
                modifiers,
            } => {
                self.advance();
                Ok(ExExpr::Lit(ExLiteral::Sigil {
                    sigil,
                    body,
                    modifiers,
                }))
            }
            TokenKind::Alias(_) => {
                let module = self.parse_module_name()?;
                if matches!(self.peek_kind(), TokenKind::Dot)
                    && matches!(self.peek_at(1), TokenKind::Ident(_))
                {
                    self.advance(); // '.'
                    let name = self.parse_ident_token("remote call name")?;
                    let args = if matches!(self.peek_kind(), TokenKind::LParen) {
                        self.advance();
                        self.parse_arg_list(&TokenKind::RParen, "')'")?
                    } else {
                        Vec::new()
                    };
                    if args.len() > MAX_EX_ARITY {
                        return Err(ExAstError::new(
                            RefusalCode::BadArity,
                            refusal_arm::BAD_ARITY,
                            name.as_str(),
                            format!("call arity {} exceeds maximum {MAX_EX_ARITY}", args.len()),
                        ));
                    }
                    Ok(ExExpr::RemoteCall { module, name, args })
                } else {
                    Ok(ExExpr::Alias(module))
                }
            }
            TokenKind::Ident(s) => {
                self.advance();
                if matches!(self.peek_kind(), TokenKind::LParen) {
                    self.advance();
                    let args = self.parse_arg_list(&TokenKind::RParen, "')'")?;
                    if args.len() > MAX_EX_ARITY {
                        return Err(ExAstError::new(
                            RefusalCode::BadArity,
                            refusal_arm::BAD_ARITY,
                            &s,
                            format!("call arity {} exceeds maximum {MAX_EX_ARITY}", args.len()),
                        ));
                    }
                    Ok(ExExpr::Call {
                        name: Ident(s),
                        args,
                    })
                } else {
                    Ok(ExExpr::Var(s))
                }
            }
            TokenKind::At => {
                self.advance();
                let name = self.parse_ident_token("module attribute name")?;
                Ok(ExExpr::ModuleAttr { name, value: None })
            }
            TokenKind::LParen => {
                self.advance();
                self.skip_seps();
                if matches!(self.peek_kind(), TokenKind::RParen) {
                    self.advance();
                    return Ok(ExExpr::Tuple(Vec::new()));
                }
                let mut exprs = Vec::new();
                loop {
                    self.skip_seps();
                    if matches!(self.peek_kind(), TokenKind::RParen) {
                        self.advance();
                        break;
                    }
                    if self.at_eof() {
                        return Err(self.delim_err("group", "unclosed '('"));
                    }
                    exprs.push(self.parse_expr()?);
                    self.skip_seps();
                    if matches!(self.peek_kind(), TokenKind::RParen) {
                        self.advance();
                        break;
                    }
                }
                if exprs.len() == 1 {
                    Ok(exprs.remove(0))
                } else {
                    Ok(ExExpr::Block(exprs))
                }
            }
            TokenKind::LBrace => {
                self.advance();
                let elems = self.parse_arg_list(&TokenKind::RBrace, "'}'")?;
                Ok(ExExpr::Tuple(elems))
            }
            TokenKind::LBracket => {
                self.advance();
                self.parse_list_or_keyword()
            }
            TokenKind::PercentBrace => {
                self.advance();
                self.parse_map_expr()
            }
            TokenKind::Percent => {
                self.advance();
                let module = self.parse_module_name()?;
                self.expect_delim(&TokenKind::LBrace, "'{'")?;
                let fields = self.parse_struct_expr_fields()?;
                Ok(ExExpr::Struct { module, fields })
            }
            TokenKind::KwCase => self.parse_case(),
            TokenKind::KwCond => self.parse_cond(),
            TokenKind::KwWith => self.parse_with(),
            TokenKind::KwIf => self.parse_if(),
            TokenKind::KwFn => self.parse_fn(),
            TokenKind::KwRaise => self.parse_raise(),
            other => {
                let tok = self.peek();
                Err(self.parse_err(
                    "expression",
                    format!("unexpected token {other:?} at {}:{}", tok.line, tok.col),
                ))
            }
        }
    }

    fn parse_arg_list(&mut self, end: &TokenKind, label: &str) -> Result<Vec<ExExpr>, ExAstError> {
        let mut items = Vec::new();
        loop {
            self.skip_newlines();
            if self.peek_kind() == end {
                self.advance();
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err(label, format!("unclosed delimiter, expected {label}")));
            }
            items.push(self.parse_expr()?);
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else if self.peek_kind() != end {
                let tok = self.peek();
                return Err(self.delim_err(
                    label,
                    format!(
                        "expected ',' or {label}, found {:?} at {}:{}",
                        tok.kind, tok.line, tok.col
                    ),
                ));
            }
        }
        Ok(items)
    }

    fn parse_list_or_keyword(&mut self) -> Result<ExExpr, ExAstError> {
        self.skip_newlines();
        if matches!(self.peek_kind(), TokenKind::RBracket) {
            self.advance();
            return Ok(ExExpr::List(Vec::new(), None));
        }
        if matches!(self.peek_kind(), TokenKind::KwKey(_)) {
            let mut pairs = Vec::new();
            loop {
                self.skip_newlines();
                if matches!(self.peek_kind(), TokenKind::RBracket) {
                    self.advance();
                    break;
                }
                if self.at_eof() {
                    return Err(self.delim_err("keyword", "unclosed '[' in keyword list"));
                }
                let key = match self.advance().kind {
                    TokenKind::KwKey(k) => Ident(k),
                    other => {
                        return Err(self.parse_err(
                            "keyword",
                            format!("expected keyword key, found {other:?}"),
                        ));
                    }
                };
                let val = self.parse_expr()?;
                pairs.push((key, val));
                self.skip_newlines();
                if matches!(self.peek_kind(), TokenKind::Comma) {
                    self.advance();
                } else if !matches!(self.peek_kind(), TokenKind::RBracket) {
                    return Err(self.delim_err(
                        "keyword",
                        format!(
                            "expected ',' or ']' in keyword list, found {:?}",
                            self.peek_kind()
                        ),
                    ));
                }
            }
            return Ok(ExExpr::Keyword(pairs));
        }

        let mut items = Vec::new();
        let mut tail = None;
        loop {
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::RBracket) {
                self.advance();
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err("list", "unclosed '[' in list literal"));
            }
            items.push(self.parse_expr()?);
            self.skip_newlines();
            match self.peek_kind() {
                TokenKind::Comma => {
                    self.advance();
                }
                TokenKind::Pipe => {
                    self.advance();
                    tail = Some(Box::new(self.parse_expr()?));
                    self.skip_newlines();
                    self.expect_delim(&TokenKind::RBracket, "']'")?;
                    break;
                }
                TokenKind::RBracket => {
                    self.advance();
                    break;
                }
                other => {
                    return Err(self.delim_err(
                        "list",
                        format!("expected ',', '|', or ']' in list, found {other:?}"),
                    ));
                }
            }
        }
        Ok(ExExpr::List(items, tail))
    }

    fn parse_map_expr(&mut self) -> Result<ExExpr, ExAstError> {
        let mut entries = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::RBrace) {
                self.advance();
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err("map", "unclosed '%{' in map literal"));
            }
            let (k, v) = if let TokenKind::KwKey(name) = self.peek_kind().clone() {
                self.advance();
                (ExExpr::Lit(ExLiteral::Atom(name)), self.parse_expr()?)
            } else {
                let key = self.parse_expr()?;
                if !matches!(self.peek_kind(), TokenKind::FatArrow) {
                    return Err(self.parse_err(
                        "map",
                        format!("expected '=>' in map entry, found {:?}", self.peek_kind()),
                    ));
                }
                self.advance();
                (key, self.parse_expr()?)
            };
            entries.push((k, v));
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else if !matches!(self.peek_kind(), TokenKind::RBrace) {
                return Err(self.delim_err(
                    "map",
                    format!("expected ',' or '}}' in map, found {:?}", self.peek_kind()),
                ));
            }
        }
        Ok(ExExpr::Map(entries))
    }

    fn parse_struct_expr_fields(&mut self) -> Result<Vec<(Ident, ExExpr)>, ExAstError> {
        let mut fields = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::RBrace) {
                self.advance();
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err("struct", "unclosed '%Struct{'"));
            }
            let name = match self.advance().kind {
                TokenKind::KwKey(k) => Ident(k),
                other => {
                    return Err(self.parse_err(
                        "struct",
                        format!("expected field keyword in struct, found {other:?}"),
                    ));
                }
            };
            let val = self.parse_expr()?;
            fields.push((name, val));
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else if !matches!(self.peek_kind(), TokenKind::RBrace) {
                return Err(self.delim_err(
                    "struct",
                    format!(
                        "expected ',' or '}}' in struct, found {:?}",
                        self.peek_kind()
                    ),
                ));
            }
        }
        Ok(fields)
    }

    fn parse_block_until(
        &mut self,
        terminators: &[TokenKind],
        ctx: &str,
    ) -> Result<ExExpr, ExAstError> {
        let mut exprs = Vec::new();
        loop {
            self.skip_seps();
            if terminators.contains(self.peek_kind()) {
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err(ctx, format!("unclosed '{ctx}' block (missing 'end')")));
            }
            exprs.push(self.parse_expr()?);
        }
        Ok(match exprs.len() {
            0 => ExExpr::Lit(ExLiteral::Nil),
            1 => exprs.remove(0),
            _ => ExExpr::Block(exprs),
        })
    }

    fn parse_match_clauses(&mut self, ctx: &str) -> Result<Vec<MatchClause>, ExAstError> {
        let mut clauses = Vec::new();
        loop {
            self.skip_seps();
            if matches!(self.peek_kind(), TokenKind::KwEnd) {
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err(ctx, format!("unclosed '{ctx}' (missing 'end')")));
            }
            if clauses.len() >= MAX_EX_CLAUSES {
                return Err(self.parse_err(
                    ctx,
                    format!("clause count exceeds maximum {MAX_EX_CLAUSES}"),
                ));
            }
            let pattern = self.parse_pattern()?;
            let guard = if matches!(self.peek_kind(), TokenKind::KwWhen) {
                self.advance();
                Some(self.parse_expr()?)
            } else {
                None
            };
            if !matches!(self.peek_kind(), TokenKind::Arrow) {
                return Err(self.parse_err(
                    ctx,
                    format!(
                        "expected '->' in {ctx} clause, found {:?}",
                        self.peek_kind()
                    ),
                ));
            }
            self.advance();
            self.skip_seps();
            let body = self.parse_expr()?;
            clauses.push(MatchClause {
                pattern,
                guard,
                body,
            });
        }
        Ok(clauses)
    }

    fn parse_case(&mut self) -> Result<ExExpr, ExAstError> {
        self.advance(); // 'case'
        let subject = self.parse_expr()?;
        if !matches!(self.peek_kind(), TokenKind::KwDo) {
            return Err(self.parse_err(
                "case",
                format!("expected 'do' in case, found {:?}", self.peek_kind()),
            ));
        }
        self.advance();
        let clauses = self.parse_match_clauses("case")?;
        self.expect_end("case")?;
        Ok(ExExpr::Case {
            subject: Box::new(subject),
            clauses,
        })
    }

    fn parse_cond(&mut self) -> Result<ExExpr, ExAstError> {
        self.advance(); // 'cond'
        if !matches!(self.peek_kind(), TokenKind::KwDo) {
            return Err(self.parse_err(
                "cond",
                format!("expected 'do' in cond, found {:?}", self.peek_kind()),
            ));
        }
        self.advance();
        let mut clauses = Vec::new();
        loop {
            self.skip_seps();
            if matches!(self.peek_kind(), TokenKind::KwEnd) {
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err("cond", "unclosed 'cond' (missing 'end')"));
            }
            if clauses.len() >= MAX_EX_CLAUSES {
                return Err(self.parse_err(
                    "cond",
                    format!("clause count exceeds maximum {MAX_EX_CLAUSES}"),
                ));
            }
            let condition = self.parse_expr()?;
            if !matches!(self.peek_kind(), TokenKind::Arrow) {
                return Err(self.parse_err(
                    "cond",
                    format!("expected '->' in cond clause, found {:?}", self.peek_kind()),
                ));
            }
            self.advance();
            self.skip_seps();
            let body = self.parse_expr()?;
            clauses.push(CondClause { condition, body });
        }
        self.expect_end("cond")?;
        Ok(ExExpr::Cond { clauses })
    }

    fn parse_with(&mut self) -> Result<ExExpr, ExAstError> {
        self.advance(); // 'with'
        let mut clauses = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::KwDo) {
                self.advance();
                break;
            }
            if clauses.len() >= MAX_EX_CLAUSES {
                return Err(self.parse_err(
                    "with",
                    format!("clause count exceeds maximum {MAX_EX_CLAUSES}"),
                ));
            }
            let pattern = self.parse_pattern()?;
            if !matches!(self.peek_kind(), TokenKind::LeftArrow) {
                return Err(self.parse_err(
                    "with",
                    format!("expected '<-' in with clause, found {:?}", self.peek_kind()),
                ));
            }
            self.advance();
            let expr = self.parse_expr()?;
            clauses.push(WithClause { pattern, expr });
            self.skip_newlines();
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            }
        }
        let body = self.parse_block_until(&[TokenKind::KwElse, TokenKind::KwEnd], "with")?;
        let else_clauses = if matches!(self.peek_kind(), TokenKind::KwElse) {
            self.advance();
            self.parse_match_clauses("with else")?
        } else {
            Vec::new()
        };
        self.expect_end("with")?;
        Ok(ExExpr::With {
            clauses,
            body: Box::new(body),
            else_clauses,
        })
    }

    fn parse_if(&mut self) -> Result<ExExpr, ExAstError> {
        self.advance(); // 'if'
        let cond = self.parse_expr()?;
        if matches!(self.peek_kind(), TokenKind::Comma) {
            self.advance();
            self.skip_newlines();
            match self.advance().kind {
                TokenKind::KwKey(k) if k == "do" => {}
                other => {
                    return Err(self.parse_err(
                        "if",
                        format!("expected 'do:' in inline if, found {other:?}"),
                    ));
                }
            }
            let then_branch = self.parse_expr()?;
            let else_branch = if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
                self.skip_newlines();
                match self.advance().kind {
                    TokenKind::KwKey(k) if k == "else" => Some(Box::new(self.parse_expr()?)),
                    other => {
                        return Err(self.parse_err(
                            "if",
                            format!("expected 'else:' in inline if, found {other:?}"),
                        ));
                    }
                }
            } else {
                None
            };
            return Ok(ExExpr::If {
                cond: Box::new(cond),
                then_branch: Box::new(then_branch),
                else_branch,
            });
        }
        if !matches!(self.peek_kind(), TokenKind::KwDo) {
            return Err(self.parse_err(
                "if",
                format!(
                    "expected 'do' in if expression, found {:?}",
                    self.peek_kind()
                ),
            ));
        }
        self.advance();
        let then_branch = self.parse_block_until(&[TokenKind::KwElse, TokenKind::KwEnd], "if")?;
        let else_branch = if matches!(self.peek_kind(), TokenKind::KwElse) {
            self.advance();
            Some(Box::new(
                self.parse_block_until(&[TokenKind::KwEnd], "if else")?,
            ))
        } else {
            None
        };
        self.expect_end("if")?;
        Ok(ExExpr::If {
            cond: Box::new(cond),
            then_branch: Box::new(then_branch),
            else_branch,
        })
    }

    fn parse_fn(&mut self) -> Result<ExExpr, ExAstError> {
        self.advance(); // 'fn'
        let mut clauses = Vec::new();
        loop {
            self.skip_seps();
            if matches!(self.peek_kind(), TokenKind::KwEnd) {
                break;
            }
            if self.at_eof() {
                return Err(self.delim_err("fn", "unclosed 'fn' (missing 'end')"));
            }
            if clauses.len() >= MAX_EX_CLAUSES {
                return Err(self.parse_err(
                    "fn",
                    format!("clause count exceeds maximum {MAX_EX_CLAUSES}"),
                ));
            }
            let mut params = Vec::new();
            while !matches!(
                self.peek_kind(),
                TokenKind::Arrow | TokenKind::KwWhen | TokenKind::Eof
            ) {
                params.push(self.parse_pattern()?);
                if matches!(self.peek_kind(), TokenKind::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
            if params.len() > MAX_EX_PARAMS {
                return Err(ExAstError::new(
                    RefusalCode::BadArity,
                    refusal_arm::BAD_ARITY,
                    "fn",
                    format!(
                        "fn parameter count {} exceeds maximum {MAX_EX_PARAMS}",
                        params.len()
                    ),
                ));
            }
            let guard = if matches!(self.peek_kind(), TokenKind::KwWhen) {
                self.advance();
                Some(self.parse_expr()?)
            } else {
                None
            };
            if !matches!(self.peek_kind(), TokenKind::Arrow) {
                return Err(self.parse_err(
                    "fn",
                    format!("expected '->' in fn clause, found {:?}", self.peek_kind()),
                ));
            }
            self.advance();
            self.skip_seps();
            let body = self.parse_expr()?;
            clauses.push(FnClause {
                params,
                guard,
                body,
            });
        }
        self.expect_end("fn")?;
        Ok(ExExpr::Fn { clauses })
    }

    fn parse_raise(&mut self) -> Result<ExExpr, ExAstError> {
        self.advance(); // 'raise'
        let message = if matches!(self.peek_kind(), TokenKind::LParen) {
            self.advance();
            let expr = self.parse_expr()?;
            self.expect_delim(&TokenKind::RParen, "')'")?;
            expr
        } else {
            self.parse_expr()?
        };
        Ok(ExExpr::Raise {
            message: Box::new(message),
        })
    }
}

fn format_token(kind: &TokenKind) -> String {
    match kind {
        TokenKind::Ident(s) | TokenKind::Alias(s) => s.clone(),
        TokenKind::KwKey(s) => format!("{s}:"),
        TokenKind::Int(n) => n.to_string(),
        TokenKind::Float(s) => s.clone(),
        TokenKind::Str(s) => format!("\"{s}\""),
        TokenKind::Charlist(s) => format!("'{s}'"),
        TokenKind::Atom(s) => format!(":{s}"),
        TokenKind::Sigil {
            sigil,
            body,
            modifiers,
        } => format!("~{sigil}/{body}/{modifiers}"),
        TokenKind::LParen => "(".to_string(),
        TokenKind::RParen => ")".to_string(),
        TokenKind::LBracket => "[".to_string(),
        TokenKind::RBracket => "]".to_string(),
        TokenKind::LBrace => "{".to_string(),
        TokenKind::RBrace => "}".to_string(),
        TokenKind::PercentBrace => "%{".to_string(),
        TokenKind::Percent => "%".to_string(),
        TokenKind::Comma => ",".to_string(),
        TokenKind::Dot => ".".to_string(),
        TokenKind::Colon => ":".to_string(),
        TokenKind::DoubleColon => "::".to_string(),
        TokenKind::Pipe => "|".to_string(),
        TokenKind::At => "@".to_string(),
        TokenKind::Caret => "^".to_string(),
        TokenKind::Amp => "&".to_string(),
        TokenKind::Eq => "=".to_string(),
        TokenKind::EqEq => "==".to_string(),
        TokenKind::EqEqEq => "===".to_string(),
        TokenKind::BangEq => "!=".to_string(),
        TokenKind::BangEqEq => "!==".to_string(),
        TokenKind::Lt => "<".to_string(),
        TokenKind::LtEq => "<=".to_string(),
        TokenKind::Gt => ">".to_string(),
        TokenKind::GtEq => ">=".to_string(),
        TokenKind::PipeOp => "|>".to_string(),
        TokenKind::Arrow => "->".to_string(),
        TokenKind::LeftArrow => "<-".to_string(),
        TokenKind::FatArrow => "=>".to_string(),
        TokenKind::AmpAmp => "&&".to_string(),
        TokenKind::PipePipe => "||".to_string(),
        TokenKind::Concat => "<>".to_string(),
        TokenKind::PlusPlus => "++".to_string(),
        TokenKind::MinusMinus => "--".to_string(),
        TokenKind::Plus => "+".to_string(),
        TokenKind::Minus => "-".to_string(),
        TokenKind::Star => "*".to_string(),
        TokenKind::Slash => "/".to_string(),
        TokenKind::Bang => "!".to_string(),
        TokenKind::KwTrue => "true".to_string(),
        TokenKind::KwFalse => "false".to_string(),
        TokenKind::KwNil => "nil".to_string(),
        TokenKind::KwAnd => "and".to_string(),
        TokenKind::KwOr => "or".to_string(),
        TokenKind::KwNot => "not".to_string(),
        TokenKind::KwIn => "in".to_string(),
        TokenKind::KwBnot => "bnot".to_string(),
        TokenKind::KwDefmodule => "defmodule".to_string(),
        TokenKind::KwDef => "def".to_string(),
        TokenKind::KwDefp => "defp".to_string(),
        TokenKind::KwDefmacro => "defmacro".to_string(),
        TokenKind::KwDefmacrop => "defmacrop".to_string(),
        TokenKind::KwDefstruct => "defstruct".to_string(),
        TokenKind::KwAlias => "alias".to_string(),
        TokenKind::KwImport => "import".to_string(),
        TokenKind::KwRequire => "require".to_string(),
        TokenKind::KwUse => "use".to_string(),
        TokenKind::KwDo => "do".to_string(),
        TokenKind::KwEnd => "end".to_string(),
        TokenKind::KwElse => "else".to_string(),
        TokenKind::KwWhen => "when".to_string(),
        TokenKind::KwCase => "case".to_string(),
        TokenKind::KwCond => "cond".to_string(),
        TokenKind::KwWith => "with".to_string(),
        TokenKind::KwIf => "if".to_string(),
        TokenKind::KwFn => "fn".to_string(),
        TokenKind::KwRaise => "raise".to_string(),
        TokenKind::Newline => "\n".to_string(),
        TokenKind::Semicolon => ";".to_string(),
        TokenKind::Eof => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_unary_respects_nesting_depth() {
        let src = format!("{}true", "!".repeat(200));
        let err = parse_expr(&src).expect_err("deep unary chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_match_respects_nesting_depth() {
        let src = format!("{}1", "a = ".repeat(200));
        let err = parse_expr(&src).expect_err("deep match chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_concat_respects_nesting_depth() {
        let src = format!("{}b", "a <> ".repeat(200));
        let err = parse_expr(&src).expect_err("deep concat chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_pipe_respects_nesting_depth() {
        let src = format!("x{}", " |> f()".repeat(200));
        let err = parse_expr(&src).expect_err("deep pipe chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_or_respects_nesting_depth() {
        let src = format!("{}a", "a or ".repeat(200));
        let err = parse_expr(&src).expect_err("deep or chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_and_respects_nesting_depth() {
        let src = format!("{}a", "a and ".repeat(200));
        let err = parse_expr(&src).expect_err("deep and chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_comparison_respects_nesting_depth() {
        let src = format!("{}a", "a == ".repeat(200));
        let err =
            parse_expr(&src).expect_err("deep comparison chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_add_respects_nesting_depth() {
        let src = format!("{}1", "1 + ".repeat(200));
        let err = parse_expr(&src).expect_err("deep add chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_mul_respects_nesting_depth() {
        let src = format!("{}1", "1 * ".repeat(200));
        let err = parse_expr(&src).expect_err("deep mul chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_postfix_respects_nesting_depth() {
        let src = format!("a{}", "[0]".repeat(200));
        let err = parse_expr(&src).expect_err("deep postfix chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_pattern_respects_nesting_depth() {
        let src = format!("defmodule M do def f({}a) do a end end", "x = ".repeat(200));
        let err =
            parse_module(&src).expect_err("deep pattern match chain must refuse with NestingDepth");
        assert_eq!(err.code, RefusalCode::NestingDepth);
    }

    #[test]
    fn parse_erlang_atom_remote_call() {
        let expr = parse_expr(":math.sqrt(x)").expect("erlang atom remote call should parse");
        assert_eq!(
            expr,
            ExExpr::RemoteCall {
                module: ModuleName(":math".to_string()),
                name: Ident("sqrt".to_string()),
                args: vec![ExExpr::Var("x".to_string())],
            }
        );
    }

    #[test]
    fn parse_bracketless_defstruct_with_defaults() {
        let module = parse_module("defmodule Sample do\n  defstruct name: \"x\", count: 0\nend")
            .expect("bracketless defstruct should parse");
        assert_eq!(
            module.struct_def,
            Some(vec![
                ExStructField {
                    name: Ident("name".to_string()),
                    default: Some(ExExpr::Lit(ExLiteral::String("x".to_string()))),
                },
                ExStructField {
                    name: Ident("count".to_string()),
                    default: Some(ExExpr::Lit(ExLiteral::Integer(0))),
                },
            ])
        );
    }

    #[test]
    fn parse_multiline_pipe() {
        let expr = parse_expr("x\n  |> foo()").expect("multiline pipe should parse");
        assert_eq!(
            expr,
            ExExpr::Pipe {
                left: Box::new(ExExpr::Var("x".to_string())),
                right: Box::new(ExExpr::Call {
                    name: Ident("foo".to_string()),
                    args: Vec::new(),
                }),
            }
        );
    }

    #[test]
    fn parse_case_clause_body_after_newline() {
        let expr = parse_expr("case x do\n  :ok ->\n    1\n  _ ->\n    2\nend")
            .expect("case clause body after arrow newline should parse");
        assert_eq!(
            expr,
            ExExpr::Case {
                subject: Box::new(ExExpr::Var("x".to_string())),
                clauses: vec![
                    MatchClause {
                        pattern: ExPattern::Lit(ExLiteral::Atom("ok".to_string())),
                        guard: None,
                        body: ExExpr::Lit(ExLiteral::Integer(1)),
                    },
                    MatchClause {
                        pattern: ExPattern::Wildcard,
                        guard: None,
                        body: ExExpr::Lit(ExLiteral::Integer(2)),
                    },
                ],
            }
        );
    }
}
