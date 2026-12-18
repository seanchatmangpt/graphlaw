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
    /// 14-op list is not this refusal and is not REFUSAL-04.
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
    #[allow(dead_code)]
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
        Self::purrdf(kind, format!("shacl processor refused: {p:?}"))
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

/// True when the JSON-LD document's `@context` references a remote IRI.
///
/// Only string contexts (and arrays containing string contexts) that look like
/// IRIs count; inline object mappings are local by definition.
pub(super) fn jsonld_remote_context(bytes: &[u8]) -> bool {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        // Non-JSON inputs (e.g., YAML-LD): scan raw UTF-8 lines outside comments
        // for `@context` or `@import` keys referencing remote IRIs.
        let Ok(text) = std::str::from_utf8(bytes) else {
            return false;
        };
        let has_remote_token = |s: &str| {
            s.contains("://") || s.contains("//") || s.contains("data:") || s.contains("file:")
        };
        let mut in_context_block = false;
        for raw_line in text.lines() {
            let trimmed_raw = raw_line.trim();
            if trimmed_raw.is_empty() || trimmed_raw.starts_with('#') {
                continue;
            }
            let line = {
                let b = raw_line.as_bytes();
                let mut end = b.len();
                for i in 1..b.len() {
                    if b[i] == b'#' && (b[i - 1] == b' ' || b[i - 1] == b'\t') {
                        end = i;
                        break;
                    }
                }
                &raw_line[..end]
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_ascii_lowercase();
            let unquoted = lower.trim_start_matches('"').trim_start_matches('\'');
            let key_val = ["@context", "@import"].into_iter().find_map(|key| {
                let rest = unquoted.strip_prefix(key)?;
                let rest = rest
                    .trim_start_matches('"')
                    .trim_start_matches('\'')
                    .trim_start();
                rest.strip_prefix(':')
            });
            if let Some(val) = key_val {
                let val = val.trim();
                if has_remote_token(val) {
                    return true;
                }
                in_context_block = val.is_empty()
                    || (val.starts_with('[') && !val.contains(']'))
                    || (val.starts_with('{') && !val.contains('}'));
                continue;
            }
            if in_context_block {
                if raw_line.starts_with(' ')
                    || raw_line.starts_with('\t')
                    || trimmed.starts_with('-')
                {
                    if has_remote_token(&lower) {
                        return true;
                    }
                } else {
                    in_context_block = false;
                }
            }
        }
        return false;
    };
    fn is_remote(ctx: &serde_json::Value) -> bool {
        match ctx {
            serde_json::Value::String(s) => {
                let s = s.trim();
                let lower = s.to_ascii_lowercase();
                lower.contains("://")
                    || lower.starts_with("//")
                    || lower.starts_with("data:")
                    || lower.starts_with("file:")
            }
            serde_json::Value::Array(items) => items.iter().any(is_remote),
            serde_json::Value::Object(_) => walk(ctx),
            _ => false,
        }
    }
    fn walk(node: &serde_json::Value) -> bool {
        match node {
            serde_json::Value::Array(items) => items.iter().any(walk),
            serde_json::Value::Object(m) => {
                // Skip literal value objects (`@value`) and JSON literals (`@type: "@json"`)
                // so embedded `@context`/`@import` keys are treated as literal data, not
                // active remote context directives.
                if m.contains_key("@value")
                    || m.get("@type").and_then(serde_json::Value::as_str) == Some("@json")
                {
                    return false;
                }
                m.iter().any(|(k, val)| match k.as_str() {
                    "@context" | "@import" => is_remote(val),
                    _ => walk(val),
                })
            }
            _ => false,
        }
    }
    walk(&v)
}
