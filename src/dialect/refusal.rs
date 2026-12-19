use super::sniff::skeleton;
use super::{Dialect, Engine, ParseRefusal};
use crate::n3_engine as n3;

/// Why a document was refused.
///
/// This enum is `#[non_exhaustive]`: variants may be added in a minor release, so
/// downstream `match` expressions need a wildcard arm.
///
/// ```
/// use graphlaw::dialect::RefusalKind;
///
/// let k = RefusalKind::ResourceLimit;
/// let retryable = match k {
///     RefusalKind::ResourceLimit => false,
///     _ => true, // required: new kinds may be added
/// };
/// assert!(!retryable);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RefusalKind {
    /// Empty input, an HTML page, or an HTTP error body.
    NotSemanticContent,
    /// Routing cannot tell two dialects apart without a hint.
    Ambiguous,
    /// The owning engine rejected the document.
    EngineRejected,
    /// The document is valid but cannot be used in this operation.
    Unsupported,
    /// The request exceeded a documented resource cap (see `abi::MAX_*`).
    ResourceLimit,
    /// The document belongs to the other semantic tier (R04): e.g. N3 logic
    /// given to an RDF parser, or N3 logic sniffed with no tier declaration.
    /// See `crate::tier`.
    TierMismatch,
    /// The embedded DuckDB execution substrate (ABI op `duckdb`, linked into
    /// the wasm module) failed or the request misused it. Never traps:
    /// the caller gets this typed refusal instead. Absence from the hashed
    /// 39-op list is not this refusal and is not REFUSAL-04.
    DuckDb,
    /// SNIFF-01 (`docs/refusals.md`): the document is bare SQL — a leading
    /// SQL keyword plus a clause keyword with none of the SPARQL markers
    /// (`WHERE`, `FILTER`, graph-pattern `{`, `a` type token, `sql:`
    /// vocabulary). Typed refusal at routing, instead of admitting the text
    /// as [`Dialect::Sparql`] and failing SPARQL parse with a generic
    /// engine error. Refusal codes are append-only; this variant is never
    /// renumbered.
    BareSql,
    /// SNIFF-01's runtime sibling: an N3 derivation whose rules declared the
    /// derived situation forbidden — a `{ premise } => false .` inference
    /// fuse whose premise became provable mid-fixpoint. This is a semantic
    /// verdict about the *content*, not a resource cap ([`RefusalKind::ResourceLimit`])
    /// and not an engine rejection: the run completed, the verdict is just
    /// "the rules forbid this". Append-only (`docs/refusals.md`, `Fuse` row);
    /// never renumbered.
    Fuse,
    /// SHACL-JS (`sh:js` / `sh:JSConstraint`) in a shapes graph: the engine
    /// refuses it typed at `parse_shapes` (`ShapesError::ShaclJs`) and the
    /// constraint is never evaluated nor treated as absent. Distinct from
    /// [`RefusalKind::EngineRejected`] so callers can match it. Append-only
    /// (`docs/refusals.md`, `SHACL-JS-REFUSED` row); never renumbered.
    ShaclJs,
}

/// Diagnostic text on a [`Refusal`]. Literals stay a `'static` borrow so the
/// hot path does not allocate; engine and `format!` diagnostics own a `String`.
#[derive(Debug, Clone)]
pub enum RefusalMessage {
    /// A literal diagnostic. No heap allocation.
    Static(&'static str),
    /// A diagnostic built at runtime (`format!`, engine errors).
    Dynamic(String),
}

impl RefusalMessage {
    /// The diagnostic text, whether static or owned.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Static(s) => s,
            Self::Dynamic(s) => s,
        }
    }
}

impl std::ops::Deref for RefusalMessage {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl From<&'static str> for RefusalMessage {
    fn from(s: &'static str) -> Self {
        Self::Static(s)
    }
}

impl From<String> for RefusalMessage {
    fn from(s: String) -> Self {
        Self::Dynamic(s)
    }
}

impl From<RefusalMessage> for String {
    fn from(m: RefusalMessage) -> Self {
        match m {
            RefusalMessage::Static(s) => s.to_owned(),
            RefusalMessage::Dynamic(s) => s,
        }
    }
}

impl std::fmt::Display for RefusalMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A typed refusal naming the engine and dialect that refused.
#[derive(Debug, Clone)]
pub struct Refusal {
    /// Machine-readable refusal class.
    pub kind: RefusalKind,
    /// Dialect that was refused, when known.
    pub dialect: Option<Dialect>,
    /// Engine that refused, when known.
    pub engine: Option<Engine>,
    /// Diagnostic text from the refusing engine or router.
    pub message: RefusalMessage,
}

impl Refusal {
    pub(crate) fn engine(dialect: Dialect, message: impl std::fmt::Debug) -> Self {
        Refusal {
            kind: RefusalKind::EngineRejected,
            dialect: Some(dialect),
            engine: Some(dialect.engine()),
            message: RefusalMessage::Dynamic(engine_summary(&format!("{message:?}"))),
        }
    }

    /// Engine refusal from a `Display` error: the human-readable text, bounded.
    #[cfg(feature = "abi")]
    pub(crate) fn engine_display(dialect: Dialect, message: impl std::fmt::Display) -> Self {
        Refusal {
            kind: RefusalKind::EngineRejected,
            dialect: Some(dialect),
            engine: Some(dialect.engine()),
            message: RefusalMessage::Dynamic(bound_text(&message.to_string())),
        }
    }

    fn purrdf(kind: RefusalKind, message: String) -> Self {
        Refusal {
            kind,
            dialect: None,
            engine: Some(Engine::PurRdf),
            message: RefusalMessage::Dynamic(bound_text(&message)),
        }
    }

    /// Map a purrdf canonicalization error to a typed refusal. Storage, budget,
    /// stop, counter and workspace exhaustion are [`RefusalKind::ResourceLimit`];
    /// every other variant (invalid rewrite, reserved vocabulary, read/admission
    /// failure, lowering, inconsistent source, labelling refusal) is
    /// [`RefusalKind::EngineRejected`].
    #[doc(hidden)]
    pub fn from_canon_error<E: std::fmt::Display>(e: &purrdf::CanonError<E>) -> Self {
        use purrdf::CanonError as C;
        let kind = match e {
            C::Storage(_)
            | C::BudgetExceeded(_)
            | C::Stopped
            | C::CounterCapacity
            | C::OwnedWorkspaceUnavailable => RefusalKind::ResourceLimit,
            _ => RefusalKind::EngineRejected,
        };
        Self::purrdf(kind, format!("canonicalization refused: {e}"))
    }

    /// Map a purrdf SHACL processor failure to a typed refusal. Governor trips,
    /// host stop, call/expression/validation depth bounds and every physical
    /// stack-margin refusal are [`RefusalKind::ResourceLimit`]; any other
    /// processor failure is [`RefusalKind::EngineRejected`].
    #[doc(hidden)]
    pub fn from_processor_failure(p: &purrdf::shapes::ProcessorFailure) -> Self {
        use purrdf::shapes::ProcessorFailure as P;
        let kind = match p {
            P::Governor(_)
            | P::Stopped(_)
            | P::CallDepth { .. }
            | P::ExpressionDepth { .. }
            | P::ValidationDepth { .. }
            | P::UnknownStackFloor { .. }
            | P::ExpressionStackMargin
            | P::CallStackMargin { .. }
            | P::ReentryStackMargin { .. }
            | P::ValidationStackMargin { .. } => RefusalKind::ResourceLimit,
            _ => RefusalKind::EngineRejected,
        };
        Self::purrdf(kind, format!("shacl processor refused: {p}"))
    }

    /// A SPARQL host input (clock, entropy) had no installed host source: the
    /// operation is valid but unsupported on this build ([`RefusalKind::Unsupported`]).
    #[doc(hidden)]
    pub fn from_host_source_missing(e: &purrdf::sparql::host_source::HostSourceMissing) -> Self {
        Self::purrdf(
            RefusalKind::Unsupported,
            format!("host source missing: {e}"),
        )
    }

    pub(super) fn routing(kind: RefusalKind, message: &'static str) -> Self {
        Refusal {
            kind,
            dialect: None,
            engine: None,
            message: RefusalMessage::Static(message),
        }
    }
}

const ENGINE_MESSAGE_MAX_BYTES: usize = 512;

/// Bound a diagnostic to `ENGINE_MESSAGE_MAX_BYTES`, marking truncation.
fn bound_text(s: &str) -> String {
    if s.len() <= ENGINE_MESSAGE_MAX_BYTES {
        return s.to_owned();
    }
    let mut n = ENGINE_MESSAGE_MAX_BYTES;
    while n > 0 && !s.is_char_boundary(n) {
        n -= 1;
    }
    format!("{}…[truncated {} bytes]", &s[..n], s.len() - n)
}

/// Bounded rendering of a `Debug`-formatted engine error. A Debug-quoted string
/// (callers that pass pre-rendered text) is unquoted; any other Debug text is kept
/// verbatim, because engine diagnostics (e.g. N3's `quantifiers must precede ...`)
/// are the typed phrases callers and courts match on. The length bound is the
/// guard, not a collapse to the type name.
fn engine_summary(dbg: &str) -> String {
    if let Some(inner) = dbg.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        return bound_text(&inner.replace("\\\"", "\"").replace("\\n", " "));
    }
    bound_text(dbg)
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} refusal", self.kind)?;
        if let (Some(e), Some(d)) = (self.engine, self.dialect) {
            write!(f, " by {e:?} ({d:?})")?;
        }
        write!(f, ": {}", self.message.as_str())
    }
}

impl std::error::Error for Refusal {}

/// Why a backend or router refused to parse a document, at parse granularity.
///
/// This enum is `#[non_exhaustive]`: variants may be added in a minor release, so
/// downstream `match` expressions need a wildcard arm.
///
/// ```
/// use graphlaw::dialect::ReasonClass;
///
/// let r = ReasonClass::Syntax;
/// let is_limit = match r {
///     ReasonClass::Limit { .. } => true,
///     _ => false, // required: new classes may be added
/// };
/// assert!(!is_limit);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReasonClass {
    /// The document violates the dialect's grammar.
    Syntax,
    /// A prefixed name uses a prefix the document never declared.
    UndefinedPrefix,
    /// An IRI reference is malformed or not absolute where required.
    BadIri,
    /// N3 formula syntax (`{ ... }`, `=>`) was offered to an RDF dialect:
    /// the RDF layer cannot represent quoted graphs. Refused at routing, before
    /// any engine sees the document.
    FormulaInRdfLayer,
    /// The input is not a semantic document at all (HTML, empty, error body).
    NotSemanticContent,
    /// Routing cannot tell two dialects apart without a hint.
    AmbiguousDialect,
    /// A JSON-LD `@context` references a remote IRI; fetching is forbidden, so
    /// the document is refused without any network attempt.
    RemoteContext,
    /// A documented resource cap was hit.
    Limit {
        /// Machine name of the cap (`n3_match_steps`, `n3_derived_facts`, ...).
        name: String,
        /// What was measured against the cap.
        observed: u64,
        /// The configured ceiling.
        max: u64,
    },
}

impl std::fmt::Display for ReasonClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReasonClass::Syntax => write!(f, "syntax error"),
            ReasonClass::UndefinedPrefix => write!(f, "undefined prefix"),
            ReasonClass::BadIri => write!(f, "bad IRI"),
            ReasonClass::FormulaInRdfLayer => write!(f, "N3 formula in RDF layer"),
            ReasonClass::NotSemanticContent => write!(f, "not semantic content"),
            ReasonClass::AmbiguousDialect => write!(f, "ambiguous dialect"),
            ReasonClass::RemoteContext => write!(f, "remote @context forbidden"),
            ReasonClass::Limit { name, .. } => write!(f, "limit `{name}` reached"),
        }
    }
}

impl From<n3::ReasonerLimit> for ReasonClass {
    fn from(limit: n3::ReasonerLimit) -> Self {
        ReasonClass::Limit {
            name: limit.to_string(),
            observed: 0,
            max: 0,
        }
    }
}

/// N3 formula syntax seen in the structural skeleton of an RDF-dialect document.
pub(super) fn formula_in_rdf_layer(bytes: &[u8], dialect: Dialect) -> Option<ParseRefusal> {
    if !matches!(
        dialect,
        Dialect::Turtle | Dialect::NTriples | Dialect::NQuads
    ) {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let skel = skeleton(text.trim_start_matches('\u{feff}'));
    let token = if skel.contains("=>") {
        "=>"
    } else if skel.contains('{') {
        "{"
    } else {
        return None;
    };
    Some(ParseRefusal {
        dialect,
        engine: dialect.engine(),
        reason: ReasonClass::FormulaInRdfLayer,
        line: None,
        col: None,
        byte_offset: None,
        snippet: None,
        message: format!(
            "N3 formula syntax (`{token}`) cannot be parsed as {:?}; \
             re-route as N3 or expand the formula",
            dialect
        ),
    })
}

/// True when the JSON-LD or YAML-LD document's `@context` (or nested `@import`)
/// references a remote IRI.
///
/// Only string contexts (and arrays containing string contexts) that look like
/// absolute URIs / protocol-relative references count; inline object mappings
/// are local by definition. Leading UTF-8 BOMs, duplicate JSON keys, JSON/YAML
/// Unicode escapes, sibling `@context` on `@value` / `@type: "@json"` objects,
/// YAML list prefixes, folded/literal block scalars, flow maps, and anchors/
/// aliases are all handled without silently overwriting or bypassing.
///
/// Because this predicate returns `bool`, the YAML fallback fails closed
/// (returns `true`, refusing the document) whenever it cannot prove the input
/// is strictly local: alias cycles, unresolved aliases, conflicting anchor
/// redefinitions, recursion depth >= [`MAX_YAML_DEPTH`], scan steps >
/// [`MAX_YAML_STEPS`], or more than [`MAX_YAML_ANCHORS`] anchors. Failing
/// closed prevents adversarial YAML payloads from exhausting the scanner or
/// smuggling a remote `@context` past the no-fetch guard.
pub(super) fn jsonld_remote_context(bytes: &[u8]) -> bool {
    let Ok(raw_text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let text = raw_text.trim_start_matches('\u{feff}');
    if let Some(found) = json_remote_context_streaming(text) {
        return found;
    }
    yaml_remote_context_fallback(text)
}

fn is_remote_iri(s: &str) -> bool {
    // Strip Unicode whitespace, ASCII C0 control characters (0x00..=0x20, which
    // includes \t/\n/\r/space), and DEL (0x7f) — WHATWG URL parsers trim C0/space
    // and strip ASCII tabs/newlines, so control prefixes/infixes like `\x01//...`
    // or `\x08http:...` cannot slip past.
    let cleaned: String = s
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(*c as u32, 0x00..=0x20 | 0x7f))
        .collect();
    if cleaned.is_empty() {
        return false;
    }
    let lower = cleaned.to_ascii_lowercase();
    if lower.contains("://")
        || lower.starts_with("//")
        || lower.starts_with("\\\\")
        || lower.starts_with("/\\")
        || lower.starts_with("\\/")
    {
        return true;
    }
    // RFC 3986 §4.2: a relative-path reference cannot have `:` in its first path
    // segment, so any leading `<scheme>:` is an absolute URI (`http:`, `data:`,
    // `file:`, `ftp:`, `ws:`, `blob:`, etc.).
    has_uri_scheme(&lower)
}

fn has_uri_scheme(lower: &str) -> bool {
    let Some((scheme, _rest)) = lower.split_once(':') else {
        return false;
    };
    let mut chars = scheme.bytes();
    match chars.next() {
        Some(b) if b.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.'))
}

/// Streaming JSON scanner using `serde::de::DeserializeSeed` so duplicate keys
/// (e.g. `{"@context":"https://evil","@context":"ctx.jsonld"}`) are all
/// inspected instead of silently overwritten by `serde_json::Map`, and JSON
/// Unicode escapes (`\u0040context`, `\u0068ttp`) are decoded by `serde_json`.
///
/// Returns `Some(bool)` if `text` is valid JSON; `None` otherwise.
fn json_remote_context_streaming(text: &str) -> Option<bool> {
    use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
    use std::fmt;

    struct ContextSeed {
        in_context: bool,
    }

    struct ContextVisitor {
        in_context: bool,
    }

    struct TypeSeed;
    struct TypeVisitor;

    impl<'de> DeserializeSeed<'de> for TypeSeed {
        type Value = (bool, bool); // (is_json_literal, nested_remote)

        fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
        where
            D: serde::Deserializer<'de>,
        {
            deserializer.deserialize_any(TypeVisitor)
        }
    }

    impl<'de> Visitor<'de> for TypeVisitor {
        type Value = (bool, bool);

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a JSON-LD @type value")
        }

        fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
            Ok((false, false))
        }
        fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
            Ok((false, false))
        }
        fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
            Ok((false, false))
        }
        fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
            Ok((false, false))
        }
        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok((false, false))
        }
        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
            Ok((v == "@json", false))
        }
        fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            let mut nested_remote = false;
            while let Some(found) = seq.next_element_seed(ContextSeed { in_context: false })? {
                nested_remote |= found;
            }
            Ok((false, nested_remote))
        }
        fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let nested_remote = ContextVisitor { in_context: false }.visit_map(map)?;
            Ok((false, nested_remote))
        }
    }

    impl<'de> DeserializeSeed<'de> for ContextSeed {
        type Value = bool;

        fn deserialize<D>(self, deserializer: D) -> Result<bool, D::Error>
        where
            D: serde::Deserializer<'de>,
        {
            deserializer.deserialize_any(ContextVisitor {
                in_context: self.in_context,
            })
        }
    }

    impl<'de> Visitor<'de> for ContextVisitor {
        type Value = bool;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("any JSON value")
        }

        fn visit_bool<E>(self, _: bool) -> Result<bool, E> {
            Ok(false)
        }
        fn visit_i64<E>(self, _: i64) -> Result<bool, E> {
            Ok(false)
        }
        fn visit_u64<E>(self, _: u64) -> Result<bool, E> {
            Ok(false)
        }
        fn visit_f64<E>(self, _: f64) -> Result<bool, E> {
            Ok(false)
        }
        fn visit_unit<E>(self) -> Result<bool, E> {
            Ok(false)
        }
        fn visit_str<E>(self, v: &str) -> Result<bool, E> {
            Ok(self.in_context && is_remote_iri(v))
        }
        fn visit_seq<A>(self, mut seq: A) -> Result<bool, A::Error>
        where
            A: SeqAccess<'de>,
        {
            let mut found = false;
            while let Some(item_found) = seq.next_element_seed(ContextSeed {
                in_context: self.in_context,
            })? {
                found |= item_found;
            }
            Ok(found)
        }
        fn visit_map<A>(self, mut map: A) -> Result<bool, A::Error>
        where
            A: MapAccess<'de>,
        {
            // Keep `@context`/`@import` checks active even when `@value` or
            // `@type: "@json"` is present on the same object; only skip
            // descending into the `@value` payload of literal value objects.
            let mut has_value_key = false;
            let mut is_json_literal = false;
            let mut context_remote = false;
            let mut other_remote = false;
            let mut value_remote = false;

            while let Some(key) = map.next_key::<String>()? {
                match key.as_str() {
                    "@context" | "@import" => {
                        context_remote |= map.next_value_seed(ContextSeed { in_context: true })?;
                    }
                    "@type" => {
                        let (is_json, nested_remote) = map.next_value_seed(TypeSeed)?;
                        is_json_literal |= is_json;
                        other_remote |= nested_remote;
                    }
                    "@value" => {
                        has_value_key = true;
                        value_remote |= map.next_value_seed(ContextSeed { in_context: false })?;
                    }
                    _ => {
                        other_remote |= map.next_value_seed(ContextSeed { in_context: false })?;
                    }
                }
            }

            Ok(context_remote
                || other_remote
                || (!(has_value_key || is_json_literal) && value_remote))
        }
    }

    let mut de = serde_json::Deserializer::from_str(text);
    let found = ContextSeed { in_context: false }
        .deserialize(&mut de)
        .ok()?;
    de.end().ok()?;
    Some(found)
}

/// Unescape common YAML double-quoted escapes (`\"`, `\\`, `\t`, `\n`, `\r`,
/// `\xXX`, `\uXXXX`, `\UXXXXXXXX`) so escaped `@context` / `@import` keys or
/// remote IRIs cannot bypass the fallback scanner.
fn unescape_yaml_scalar(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        return inner.replace("''", "'");
    }
    let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return trimmed.to_owned();
    };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('/') => out.push('/'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('x') => {
                let hex: String = chars.by_ref().take(2).collect();
                if let Ok(code) = u8::from_str_radix(&hex, 16) {
                    out.push(code as char);
                } else {
                    out.push_str("\\x");
                    out.push_str(&hex);
                }
            }
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(c);
                } else {
                    out.push_str("\\u");
                    out.push_str(&hex);
                }
            }
            Some('U') => {
                let hex: String = chars.by_ref().take(8).collect();
                if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(c);
                } else {
                    out.push_str("\\U");
                    out.push_str(&hex);
                }
            }
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// Strip YAML comments outside single/double quotes.
fn strip_yaml_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_double && b == b'\\' {
            i += 2;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
        } else if b == b'"' && !in_single {
            in_double = !in_double;
        } else if b == b'#'
            && !in_single
            && !in_double
            && (i == 0 || bytes[i - 1] == b' ' || bytes[i - 1] == b'\t')
        {
            return &line[..i];
        }
        i += 1;
    }
    line
}

/// Split a YAML mapping line into `(key, value)` if it contains a top-level
/// unquoted `: ` (or trailing `:`).
fn split_yaml_kv(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_double && b == b'\\' {
            i += 2;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
        } else if b == b'"' && !in_single {
            in_double = !in_double;
        } else if b == b':' && !in_single && !in_double {
            let next = bytes.get(i + 1).copied();
            if next.is_none() || matches!(next, Some(b' ' | b'\t')) {
                return Some((s[..i].trim(), s[i + 1..].trim()));
            }
        }
        i += 1;
    }
    None
}

fn is_context_key(raw_key: &str) -> bool {
    matches!(
        unescape_yaml_scalar(raw_key).as_str(),
        "@context" | "@import"
    )
}

const MAX_YAML_DEPTH: usize = 64;
const MAX_YAML_STEPS: usize = 4096;
const MAX_YAML_ANCHORS: usize = 256;

struct YamlScanBudget<'a> {
    anchors: &'a std::collections::HashMap<String, String>,
    active_aliases: Vec<&'a str>,
    steps: usize,
}

/// Check a YAML flow/inline value (`"https://..."`, `[a, b]`, `{@import: ...}`,
/// `*alias`) for remote context IRIs.
///
/// Fails closed (returns `true`) on alias cycles, depth overflow, or step
/// budget exhaustion.
fn yaml_value_is_remote(
    val: &str,
    budget: &mut YamlScanBudget<'_>,
    in_context: bool,
    depth: usize,
) -> bool {
    if depth >= MAX_YAML_DEPTH {
        return true;
    }
    budget.steps = budget.steps.saturating_add(1);
    if budget.steps > MAX_YAML_STEPS {
        return true;
    }
    let mut v = val.trim();
    if v.is_empty() {
        return false;
    }
    // Strip YAML anchor prefix (`&name <value>`) if present.
    if let Some(rest) = v.strip_prefix('&') {
        let mut parts = rest.splitn(2, |c: char| c.is_whitespace());
        let _name = parts.next();
        v = parts.next().unwrap_or("").trim();
    }
    // Resolve YAML alias (`*name`) with active-alias cycle tracking.
    if let Some(alias) = v.strip_prefix('*') {
        let name = alias.trim_end_matches([',', ']', '}']).trim();
        if let Some((key, target)) = budget.anchors.get_key_value(name) {
            if budget.active_aliases.contains(&key.as_str()) {
                return true;
            }
            budget.active_aliases.push(key.as_str());
            let result = yaml_value_is_remote(target, budget, in_context, depth + 1);
            budget.active_aliases.pop();
            return result;
        }
        return true; // fail closed on unresolved alias
    }
    if let Some(inner) = v.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return split_yaml_flow(inner, ',')
            .into_iter()
            .any(|item| yaml_value_is_remote(item, budget, in_context, depth + 1));
    }
    if let Some(inner) = v.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
        let mut found = false;
        let mut has_value_key = false;
        let mut is_json_literal = false;
        let mut value_remote = false;
        for entry in split_yaml_flow(inner, ',') {
            if let Some((k, entry_val)) = split_yaml_kv(entry.trim()) {
                let key = unescape_yaml_scalar(k);
                match key.as_str() {
                    "@context" | "@import" => {
                        found |= yaml_value_is_remote(entry_val, budget, true, depth + 1);
                    }
                    "@type" => {
                        if unescape_yaml_scalar(entry_val) == "@json" {
                            is_json_literal = true;
                        }
                    }
                    "@value" => {
                        has_value_key = true;
                        value_remote |= yaml_value_is_remote(entry_val, budget, false, depth + 1);
                    }
                    _ => {
                        found |= yaml_value_is_remote(entry_val, budget, false, depth + 1);
                    }
                }
            }
        }
        return found || (!(has_value_key || is_json_literal) && value_remote);
    }
    in_context && is_remote_iri(&unescape_yaml_scalar(v))
}

/// Advance unquoted YAML flow bracket/brace depths across `s`, respecting
/// single/double quotes and double-quoted backslash escapes.
fn update_yaml_flow_depth(s: &str, depth_sq: &mut usize, depth_br: &mut usize) {
    let bytes = s.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_double && b == b'\\' {
            i += 2;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
        } else if b == b'"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double {
            match b {
                b'[' => *depth_sq += 1,
                b']' => *depth_sq = depth_sq.saturating_sub(1),
                b'{' => *depth_br += 1,
                b'}' => *depth_br = depth_br.saturating_sub(1),
                _ => {}
            }
        }
        i += 1;
    }
}

/// Trim trailing unquoted YAML flow delimiters (`,`, `]`, `}`) and whitespace.
fn strip_unquoted_flow_trail(s: &str) -> &str {
    s.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ']' | '}'))
        .trim_start()
}

/// Split a YAML flow collection body by `delim` at brace/bracket/quote depth 0.
fn split_yaml_flow(s: &str, delim: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth_sq = 0usize;
    let mut depth_br = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_double && b == b'\\' {
            i += 2;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
        } else if b == b'"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double {
            match b {
                b'[' => depth_sq += 1,
                b']' => depth_sq = depth_sq.saturating_sub(1),
                b'{' => depth_br += 1,
                b'}' => depth_br = depth_br.saturating_sub(1),
                _ if b == delim as u8 && depth_sq == 0 && depth_br == 0 => {
                    parts.push(s[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        i += 1;
    }
    let tail = s[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn is_yaml_block_scalar(val: &str) -> bool {
    let v = val.trim();
    let Some(first) = v.chars().next() else {
        return false;
    };
    if !matches!(first, '|' | '>') {
        return false;
    }
    v[1..]
        .bytes()
        .all(|b| matches!(b, b'-' | b'+' | b'0'..=b'9'))
}

/// Non-JSON fallback scanner (YAML-LD). Handles comments, indentation-scoped
/// context blocks, list-item prefixes (`- "@context": ...`), flow maps/arrays,
/// folded/literal block scalars (`|`, `>`), YAML double-quoted escapes, and
/// anchor/alias resolution without false-positiving on inline prefix mappings.
fn yaml_remote_context_fallback(text: &str) -> bool {
    let mut anchors: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    // Pass 1: record simple single-line `&anchor value` definitions.
    for raw_line in text.lines() {
        let line = strip_yaml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        let body = line.strip_prefix("- ").unwrap_or(line).trim();
        let val = split_yaml_kv(body).map_or(body, |(_, v)| v.trim());
        if let Some(rest) = val.strip_prefix('&') {
            let mut parts = rest.splitn(2, |c: char| c.is_whitespace());
            if let (Some(name), Some(target)) = (parts.next(), parts.next()) {
                let target = target.trim();
                if !name.is_empty() && !target.is_empty() {
                    if let Some(prev) = anchors.get(name) {
                        if prev != target {
                            return true;
                        }
                    } else if anchors.len() >= MAX_YAML_ANCHORS {
                        return true;
                    } else {
                        anchors.insert(name.to_owned(), target.to_owned());
                    }
                }
            }
        }
    }

    // Pass 2: scan for `@context` / `@import` directives and block contents.
    // Stack holds `(indent, is_block_scalar)`.
    let mut budget = YamlScanBudget {
        anchors: &anchors,
        active_aliases: Vec::new(),
        steps: 0,
    };
    let mut context_stack: Vec<(usize, bool)> = Vec::new();
    let mut flow_depth_sq = 0usize;
    let mut flow_depth_br = 0usize;
    for raw_line in text.lines() {
        let line = strip_yaml_comment(raw_line);
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed == "---" || trimmed == "..." {
            continue;
        }
        let indent = raw_line.len() - raw_line.trim_start().len();
        let (is_seq_item, body) = match trimmed.strip_prefix("- ") {
            Some(rest) => (true, rest.trim()),
            None if trimmed == "-" => (true, ""),
            None => (false, trimmed),
        };
        let effective_indent = if is_seq_item { indent + 2 } else { indent };

        let in_open_flow = !context_stack.is_empty() && (flow_depth_sq > 0 || flow_depth_br > 0);
        if in_open_flow {
            update_yaml_flow_depth(body, &mut flow_depth_sq, &mut flow_depth_br);
        } else {
            while let Some(&(ctx_indent, _)) = context_stack.last() {
                if is_seq_item && indent >= ctx_indent {
                    break;
                }
                if indent <= ctx_indent {
                    context_stack.pop();
                } else {
                    break;
                }
            }
        }

        // Flow map/array anywhere on a line (outside block scalar text).
        if !context_stack.last().is_some_and(|&(_, s)| s)
            && (body.starts_with('{') || body.starts_with('['))
            && yaml_value_is_remote(body, &mut budget, false, 0)
        {
            return true;
        }

        // Inside a folded/literal scalar belonging to `@context` / `@import`.
        if context_stack
            .last()
            .is_some_and(|&(_, is_scalar)| is_scalar)
        {
            if is_remote_iri(&unescape_yaml_scalar(body)) {
                return true;
            }
            continue;
        }

        if let Some((raw_key, val)) = split_yaml_kv(body) {
            if is_context_key(raw_key) {
                let val = val.trim();
                if is_yaml_block_scalar(val) {
                    context_stack.push((effective_indent, true));
                    continue;
                }
                if yaml_value_is_remote(val, &mut budget, true, 0) {
                    return true;
                }
                let (mut sq, mut br) = (0usize, 0usize);
                update_yaml_flow_depth(val, &mut sq, &mut br);
                if sq > 0 || br > 0 {
                    if let Some(inner) = val.strip_prefix('[')
                        && split_yaml_flow(inner, ',').into_iter().any(|item| {
                            let cleaned = strip_unquoted_flow_trail(item);
                            !cleaned.is_empty()
                                && yaml_value_is_remote(cleaned, &mut budget, true, 0)
                        })
                    {
                        return true;
                    }
                    context_stack.push((effective_indent, false));
                    flow_depth_sq = sq;
                    flow_depth_br = br;
                } else if val.is_empty() {
                    context_stack.push((effective_indent, false));
                }
                continue;
            }
            // Non-@context key inside an inline `@context: { ... }` mapping is
            // a local prefix/term definition (e.g. `ex: http://example.org/`),
            // NOT a remote context fetch — but an inline flow map/array value
            // under a non-@context key (e.g. `"@graph": [{"@context": ...}]`)
            // can still embed a nested `@context`/`@import`.
            let val = val.trim();
            if (val.starts_with('{') || val.starts_with('['))
                && yaml_value_is_remote(val, &mut budget, false, 0)
            {
                return true;
            }
            continue;
        }

        // Sequence item or scalar value directly inside a `@context` block
        // (e.g. `- https://...` or indented `https://...`).
        if !context_stack.is_empty() {
            if in_open_flow {
                if split_yaml_flow(body, ',').into_iter().any(|item| {
                    let cleaned = strip_unquoted_flow_trail(item);
                    !cleaned.is_empty() && yaml_value_is_remote(cleaned, &mut budget, true, 0)
                }) {
                    return true;
                }
            } else if yaml_value_is_remote(body, &mut budget, true, 0) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::is_remote_iri;

    #[test]
    fn is_remote_iri_strips_c0_controls_and_del() {
        assert!(is_remote_iri("\x01//evil.example/ctx"));
        assert!(is_remote_iri("\x08http:evil"));
        assert!(is_remote_iri("\x1fdata:text/plain,x"));
        assert!(is_remote_iri("\x7f//evil.example/ctx"));
        assert!(is_remote_iri("\x00https://evil.example/ctx"));
        assert!(is_remote_iri("ht\x09tp://evil.example/ctx"));
        assert!(is_remote_iri("\u{00a0}//evil.example/ctx"));
    }

    #[test]
    fn is_remote_iri_allows_relative_and_fragment_paths() {
        assert!(!is_remote_iri(""));
        assert!(!is_remote_iri("   \x01\x7f\t\n  "));
        assert!(!is_remote_iri("context.jsonld"));
        assert!(!is_remote_iri("./context.jsonld"));
        assert!(!is_remote_iri("../schemas/ctx.jsonld"));
        assert!(!is_remote_iri("#local-context"));
        assert!(!is_remote_iri("/local/path/ctx.jsonld"));
    }
}
