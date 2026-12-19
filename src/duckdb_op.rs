//! ABI op `duckdb`: cursor-streamed analytical eval over frozen-duckdb.
//! Op `duckdb` (op-15) dispatches inside the module on every target; the
//! gates that compiled that dispatch arm out of wasm32 are removed. It is
//! unadvertised from `capabilities.ops` (and stays off the hashed 14-op
//! table) by digest-stability choice — not because the op is host-only.
//!
//! Wire (JSON over the standard ABI):
//! - `exec`: `{"op":"duckdb","mode":"exec","views":[{name,glob,hive}],
//!   "query_ast":"<IRI>","ast":{"turtle","dialect"?},"subject_prefix",
//!   "vocab_prefix","params":[...]?,"chunk_rows"?,"max_rows"?}` —
//!   `ast.turtle` is the Turtle AST document, compiled via `compile_turtle`
//!   (SQLRDF-17: no raw SQL text admission; legacy `ast.text` is a typed
//!   refusal; wire `params` must one-for-one match the AST-carried literal
//!   parameters). Every statement class compile_turtle admits executes
//!   (CTQ-2: SELECT, INSERT, UPDATE, DELETE, CREATE, COPY, ATTACH, MERGE,
//!   ...); raw SQL text remains a typed SQLRDF-17 refusal and
//!   Connect/Disconnect remain REFUSAL-02 at compile time. ATTACH
//!   additionally passes the SQLRDF-22 G6 path allowlist: env
//!   `GRAPHLAW_ATTACH_ROOTS` (colon-separated absolute roots); env
//!   unset/empty refuses every ATTACH, `views[].glob` mount and COPY
//!   TO/FROM path (fail-closed default; globs containing `{` and paths
//!   with a symlink below the root are refused).
//!   → `{"ok":true,"receipt","query_hash","rows_emitted","cursor","more":bool}`.
//!   WP P08 (the sieve becomes law): exec `max_rows` is the RESULT-ROW
//!   ENVELOPE the eval runs under (absent → `DEFAULT_ROW_ENVELOPE` = 64; `0`
//!   refused; capped at `MAX_EXEC_ROWS`, typed `duckdb_exec_max_rows`
//!   ResourceLimit above it). A result set
//!   over the envelope is a typed `ResourceLimit` refusal with
//!   `limit: "duckdb_result_rows"` and the exact `observed`/`max`, fired
//!   mid-materialization strictly before any receipt. On `document:true`
//!   the same envelope applies per member and rides the existing
//!   `BatchMemberFailed` envelope, which then carries
//!   `limit`/`observed`/`max` fields. This exec `max_rows` is DISTINCT from
//!   the stream-mode `max_rows`, which is only a PAGE SIZE over an
//!   already-sieved cursor (default `MAX_CHUNK_ROWS`, capped at
//!   `MAX_CHUNK_ROWS`, `duckdb_chunk_rows` ResourceLimit above the cap) and
//!   never re-sieves.
//!   Without `"session"`, exec opens a fresh in-memory connection per call, so
//!   a DDL/DML effect is per-call ephemeral — admission and receipt minting
//!   are the contract, not durable mutation.
//! - `stream`: `{"op":"duckdb","mode":"stream","cursor","max_rows"?}` →
//!   `{"ok":true,"nquads","rows","cursor"|null,"more":bool}` — `max_rows`
//!   here is a page size (see the exec note above), not the result-row
//!   envelope.
//! - `open`: `{"op":"duckdb","mode":"open","session":"<name>"}` →
//!   `{"ok":true,"session":"<name>"}` — opens one named in-memory connection
//!   (same GAP-2 pragmas: memory_limit 32 MiB, threads=1), registered in a
//!   process-local session registry. Duplicate session name → typed refusal;
//!   registry cap (16) → typed ResourceLimit.
//! - `exec`/`stream` with `"session"`: when the optional `"session"` field is
//!   present, `exec` runs against that named session connection instead of a
//!   fresh one, so a CREATE in one call is visible to a later INSERT/SELECT on
//!   the same session (the DDL→DML→SELECT lifecycle). Unknown session id →
//!   typed refusal (mirrors unknown-cursor). When absent, the fresh-connection
//!   behavior is unchanged (back-compat).
//! - `close`: `{"op":"duckdb","mode":"close","cursor"?,"session"?}` — drops a
//!   cursor and/or a session; unknown handles are idempotent-ok.
//!
//! Session state is process-local and crash-only, like cursor state: it lives
//! in this module's registry, is bounded by the 16-session cap, and dies with
//! the process; closing a session frees its connection.
//!
//! DuckDB pragmas are enforced from compile-time constants (GAP-2): a caller
//! cannot override them from the wire. Errors are typed refusals (GAP-4) and
//! never trap. Cursor state is crash-only: it lives in this module's registry
//! and dies with the process/instance (documented ephemeral-cursor contract).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use serde_json::{Value, json};

use crate::abi::{Fail, check_limit, fail_with_details, limit, str_field, term_json};
use crate::dialect::{Refusal, RefusalKind};
use crate::duckdb_eval::{DEFAULT_ROW_ENVELOPE, GraphLawDuckDB, ROW_ENVELOPE_LIMIT, RdfTriple};
use crate::sql_ast::SqlLiteral;

/// DuckDB memory limit enforced on every connection (GAP-2: half the 64 MiB
/// sandbox wall; callers cannot override it from the wire).
pub const DUCKDB_MEMORY_LIMIT: &str = "32MiB";
/// DuckDB thread count enforced on graphlaw-embedded connections (GAP-2).
pub const DUCKDB_THREADS: u32 = 1;
/// Most rows a single `stream` page may carry (design bound; `chunk_rows` and
/// `max_rows` above it are typed refusals).
pub const MAX_CHUNK_ROWS: usize = 10_000;
/// Largest serialized page, in bytes (design bound); a page over it is a typed
/// `duckdb_chunk_bytes` ResourceLimit refusal and the cursor survives.
pub const MAX_CHUNK_BYTES: usize = 16 * 1024 * 1024;

/// Max live cursors (typed `duckdb_cursors` ResourceLimit above it).
pub const MAX_CURSORS: usize = 64;
/// Max total rows retained across all live cursors (typed
/// `duckdb_retained_rows` ResourceLimit above it).
pub const MAX_RETAINED_ROWS: usize = 1_000_000;
/// Upper cap on the exec-mode `max_rows` envelope (typed
/// `duckdb_exec_max_rows` ResourceLimit above it).
pub const MAX_EXEC_ROWS: usize = 100_000;
/// Max views per request (typed `duckdb_views` ResourceLimit above it).
pub const MAX_VIEWS: usize = 64;

/// Admit one more cursor of `new_rows` rows against the registry caps.
fn admit_cursor(map: &HashMap<String, Cursor>, id: &str, new_rows: usize) -> Result<(), Fail> {
    let replacing = map.get(id);
    let count = map.len() + usize::from(replacing.is_none());
    check_limit("duckdb_cursors", count, MAX_CURSORS)?;
    let retained: usize = map
        .iter()
        .filter(|(k, _)| k.as_str() != id)
        .map(|(_, c)| c.rows.len())
        .sum::<usize>()
        .saturating_add(new_rows);
    check_limit("duckdb_retained_rows", retained, MAX_RETAINED_ROWS)
}

/// Pre-execution cursor-slot check: refuse BEFORE the statement runs so a
/// cap refusal never follows a committed mutation. Assumes a new cursor of up
/// to `envelope` rows (the eval cannot return more).
fn precheck_cursor_slot(envelope: usize) -> Result<(), Fail> {
    let map = cursors().lock().unwrap_or_else(PoisonError::into_inner);
    check_limit("duckdb_cursors", map.len() + 1, MAX_CURSORS)?;
    let retained: usize = map
        .values()
        .map(|c| c.rows.len())
        .sum::<usize>()
        .saturating_add(envelope);
    check_limit("duckdb_retained_rows", retained, MAX_RETAINED_ROWS)
}

/// Cursor registry, process-local (crash-only: worker kill invalidates).
fn cursors() -> &'static Mutex<HashMap<String, Cursor>> {
    static C: OnceLock<Mutex<HashMap<String, Cursor>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Max live sessions (bounded process-local resource; over-cap is a typed
/// ResourceLimit refusal).
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_SESSIONS: usize = 16;
/// wasm32: the 32 MiB linear-memory budget is shared by every connection, so
/// the live-session cap is 2 (see [`conn_memory_limit_mib`]).
#[cfg(target_arch = "wasm32")]
pub const MAX_SESSIONS: usize = 2;

/// Per-connection `memory_limit` in MiB. Native: the full 32 MiB. wasm32:
/// 32 MiB divided across `MAX_SESSIONS` sessions plus one fresh connection,
/// so the sum of connection limits never exceeds the module budget.
pub const fn conn_memory_limit_mib(wasm: bool) -> usize {
    if wasm { 32 / (2 + 1) } else { 32 }
}

/// Session registry, process-local (crash-only, bounded by [`MAX_SESSIONS`];
/// closing a session frees its connection).
fn sessions() -> &'static Mutex<HashMap<String, Arc<Mutex<GraphLawDuckDB>>>> {
    static S: OnceLock<Mutex<HashMap<String, Arc<Mutex<GraphLawDuckDB>>>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

/// One open result cursor: row-major triples of the executed query.
struct Cursor {
    /// Triples grouped by source row (one `Vec` per row, in query order).
    rows: Vec<Vec<RdfTriple>>,
    /// Next row index to emit.
    next: usize,
}

/// Read a mandatory string field of the duckdb op envelope as a TYPED
/// `DuckDb` refusal (never the top-level `Unsupported` from `abi::str_field`):
/// the op dispatches in-module and validates its own envelope, so a missing
/// mandatory field is an op-surface refusal with the same message text
/// ("missing string field `k`") the courts pin.
fn duckdb_str_field<'a>(v: &'a Value, k: &str) -> Result<&'a str, Fail> {
    v.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| duckdb_fail(format!("missing string field `{k}`")))
}

/// Read an optional string field of a JSON object. Absent or `null` yields
/// `Ok(None)`; a present non-string value fails closed with a typed `DuckDb`
/// refusal rather than silently dropping the field.
fn duckdb_opt_str_field<'a>(v: &'a Value, k: &str) -> Result<Option<&'a str>, Fail> {
    match v.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(duckdb_fail(format!("`{k}` must be a string"))),
    }
}

/// Typed refusal for a DuckDB execution failure (`DuckDb` code, GAP-4).
fn duckdb_fail(message: impl std::fmt::Display) -> Fail {
    fail_with_details(
        Refusal {
            kind: RefusalKind::DuckDb,
            dialect: None,
            engine: None,
            message: format!("duckdb: {message}").into(),
        },
        json!({"code": "DuckDb", "message": message.to_string()}),
    )
}

/// Typed ResourceLimit refusal carrying a duckdb limit name.
fn duckdb_limit(name: &str, observed: usize, max: usize) -> Fail {
    limit(name, observed, max)
}

/// WP P08: reads the exec-mode `max_rows` wire field — the RESULT-ROW
/// ENVELOPE (the sieve) this exec call evaluates under, distinct from the
/// stream-mode `max_rows` which is only a PAGE SIZE over an already-sieved
/// cursor. Absent (or null) → [`DEFAULT_ROW_ENVELOPE`]. Present → must be an
/// unsigned integer; `0` is refused (an envelope of zero rows is not a
/// lawful eval; use a non-SELECT statement class instead). Above
/// [`MAX_EXEC_ROWS`] the call is a typed `duckdb_exec_max_rows` ResourceLimit
/// refusal.
fn max_rows_of(v: &Value) -> Result<usize, Fail> {
    match v.get("max_rows") {
        None | Some(Value::Null) => Ok(DEFAULT_ROW_ENVELOPE),
        Some(n) => {
            let n = n
                .as_u64()
                .ok_or_else(|| duckdb_fail("`max_rows` must be an unsigned integer"))?;
            let n = usize::try_from(n).unwrap_or(usize::MAX);
            if n == 0 {
                return Err(duckdb_fail("`max_rows` must be at least 1"));
            }
            check_limit("duckdb_exec_max_rows", n, MAX_EXEC_ROWS)?;
            Ok(n)
        }
    }
}

/// WP P08: maps an [`EvaluatorError`] to the op-surface refusal. The sieve
/// breach is a typed ResourceLimit (`limit: "duckdb_result_rows"` with the
/// exact `observed`/`max`), never a generic `DuckDb` envelope; every other
/// evaluator failure keeps the existing `DuckDb` mapping byte-identical.
fn map_eval_error(err: crate::duckdb_eval::EvaluatorError) -> Fail {
    match err {
        crate::duckdb_eval::EvaluatorError::RowEnvelopeExceeded { observed, max, .. } => {
            duckdb_limit(ROW_ENVELOPE_LIMIT, observed, max)
        }
        other => duckdb_fail(other),
    }
}

/// Open a pragma-enforced embedded connection (GAP-2: caller cannot override).
fn open_connection() -> Result<GraphLawDuckDB, Fail> {
    let conn = frozen_duckdb::Connection::open_in_memory().map_err(duckdb_fail)?;
    conn.execute_batch(&format!(
        "SET memory_limit='{}MiB'; SET threads={}; SET preserve_insertion_order=false; SET autoinstall_known_extensions=false; SET autoload_known_extensions=false;",
        conn_memory_limit_mib(cfg!(target_arch = "wasm32")),
        DUCKDB_THREADS
    ))
    .map_err(duckdb_fail)?;
    // Lock the configuration so admitted SQL cannot SET the pragmas above
    // back (memory_limit, threads, ...). `enable_external_access` stays on:
    // `views` (parquet/csv mounts) and `ATTACH` need it, and both are already
    // gated by path admission (`GRAPHLAW_ATTACH_ROOTS`, `enforce_attach_policy`).
    conn.execute_batch("SET lock_configuration=true;")
        .map_err(duckdb_fail)?;
    Ok(GraphLawDuckDB::from_connection(conn))
}

/// Whether a wire param equals an AST-carried literal (the SQLRDF-17
/// one-for-one wire-vs-admission-record check in `exec`).
fn sql_literal_matches(w: &SqlLiteral, a: &SqlLiteral) -> bool {
    match (w, a) {
        (SqlLiteral::String(x), SqlLiteral::String(y)) => x == y,
        (SqlLiteral::Integer(x), SqlLiteral::Integer(y)) => x == y,
        (SqlLiteral::Float(x), SqlLiteral::Float(y)) => x == y,
        (SqlLiteral::Boolean(x), SqlLiteral::Boolean(y)) => x == y,
        (SqlLiteral::Null, SqlLiteral::Null) => true,
        _ => false,
    }
}

/// Validate and bind wire params to `SqlLiteral`s.
fn params_of(v: &Value) -> Result<Vec<SqlLiteral>, Fail> {
    match v.get("params") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(a)) => a
            .iter()
            .map(|p| {
                Ok(match p {
                    Value::String(s) => SqlLiteral::String(s.clone()),
                    Value::Number(n) => {
                        if let Some(i) = n.as_i64() {
                            SqlLiteral::Integer(i)
                        } else if let Some(f) = n.as_f64() {
                            SqlLiteral::Float(f)
                        } else {
                            return Err(duckdb_fail(format!(
                                "unrepresentable numeric param `{n}`"
                            )));
                        }
                    }
                    Value::Bool(b) => SqlLiteral::Boolean(*b),
                    Value::Null => SqlLiteral::Null,
                    other => {
                        return Err(duckdb_fail(format!(
                            "unsupported param `{other}` (string, number, boolean or null)"
                        )));
                    }
                })
            })
            .collect(),
        Some(_) => Err(duckdb_fail("`params` must be an array")),
    }
}

/// Mount one wire view (`{"name","glob","hive"?}`) as a DuckDB view.
///
/// `.csv` globs ride `read_csv_auto` (the GWS-4 injection pattern: the corpus
/// crosses the boundary as a file-view mount); everything else rides
/// `register_parquet_view` (hive-partition aware). View entries accept only
/// `{name, glob, hive}` — SQL and pragmas are never caller-supplied.
fn mount_view(db: &GraphLawDuckDB, view: &Value) -> Result<(), Fail> {
    let name = view
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| duckdb_fail("view needs a string `name`"))?;
    let glob = view
        .get("glob")
        .and_then(Value::as_str)
        .ok_or_else(|| duckdb_fail("view needs a string `glob`"))?;
    let hive = view.get("hive").and_then(Value::as_bool).unwrap_or(false);
    crate::sql_ast::validate_identifier(name)
        .map_err(|e| duckdb_fail(format!("view `name`: {e}")))?;
    if view.get("sql").is_some() || view.get("pragma").is_some() || view.get("query").is_some() {
        return Err(duckdb_fail(
            "view entries accept only {name, glob, hive}; SQL and pragmas are not caller-supplied",
        ));
    }
    enforce_path_policy(glob, false)?;
    if glob.ends_with(".csv") || glob.contains("*.csv") {
        // D1 (epoch-coverage audit): route through `register_csv_view` so the
        // documented MUST holds — prepared-handle flush + C1 cache bump after
        // the raw `CREATE OR REPLACE VIEW`, mirroring `register_parquet_view`.
        db.register_csv_view(name, glob).map_err(duckdb_fail)?;
    } else {
        db.register_parquet_view(name, glob, hive)
            .map_err(duckdb_fail)?;
    }
    Ok(())
}

/// SQLRDF-22 G6 — ATTACH path admission policy. Env `GRAPHLAW_ATTACH_ROOTS`
/// (colon-separated absolute roots) is the only attach surface: a compiled
/// statement whose SQL lexically begins with `ATTACH` (the same prefix
/// classification as `duckdb_eval::mutating_sql`'s ATTACH class) may attach
/// only a database file that canonicalizes (best-effort
/// `std::fs::canonicalize`; failure to canonicalize is a refusal) under at
/// least one allowlisted root. The env unset or empty is fail-closed: every
/// ATTACH is refused. A `':memory:'` path never canonicalizes, so it is
/// refused under this policy too (fail-closed default; file-backed attach
/// inside a root is the admitted form). Violations are typed `DuckDb`
/// refusals, never engine errors. The env read is a thin wrapper over the
/// pure [`enforce_attach_policy_with`]; courts drive the pure seam because
/// the crate is `#![forbid(unsafe_code)]` and edition-2024 `set_var` is
/// unsafe.
/// Read `GRAPHLAW_ATTACH_ROOTS` distinguishing unset (`Ok(None)`) from invalid
/// UTF-8 (`Err(Fail)`). Unset fails closed at the `*_with` policy seams;
/// invalid UTF-8 fails closed immediately with an explicit error instead of
/// being silently collapsed to unset via `.ok()`.
#[cfg(not(target_arch = "wasm32"))]
fn read_attach_roots() -> Result<Option<String>, Fail> {
    match std::env::var("GRAPHLAW_ATTACH_ROOTS") {
        Ok(s) => Ok(Some(s)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(duckdb_fail("GRAPHLAW_ATTACH_ROOTS contains invalid UTF-8"))
        }
    }
}

fn enforce_attach_policy(sql: &str) -> Result<(), Fail> {
    // wasm32: ATTACH is refused unconditionally (no env read, no
    // path resolution: the module has no host filesystem authority to widen).
    #[cfg(target_arch = "wasm32")]
    {
        enforce_policy_wasm_branch(sql)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let roots = read_attach_roots()?;
        enforce_attach_policy_with(sql, roots.as_deref())?;
        enforce_copy_policy_with(sql, roots.as_deref())
    }
}

/// The complete wasm32 policy branch, cfg-independent so native courts can
/// execute it: multi-statement / unterminated input is refused first (a
/// benign leading statement must not smuggle a later `ATTACH`), then the
/// unconditional ATTACH refusal, then `enforce_copy_policy_with(sql, None)` so
/// wasm32 enforces the exact same `COPY`/extension/path policy guards as
/// native with an empty (fail-closed) allowlist. No env read.
pub fn enforce_policy_wasm_branch(sql: &str) -> Result<(), Fail> {
    reject_multi_statement(sql)?;
    attach_refused_on_wasm(sql)?;
    enforce_copy_policy_with(sql, None)
}

/// Unconditional wasm ATTACH refusal (pure, native-testable).
fn attach_refused_on_wasm(sql: &str) -> Result<(), Fail> {
    if leading_sql_token(sql).as_deref() == Some("ATTACH") {
        return Err(duckdb_fail(
            "attach path outside GRAPHLAW_ATTACH_ROOTS allowlist: ATTACH is refused on wasm32",
        ));
    }
    Ok(())
}

/// Path allowlist shared by ATTACH, COPY and view mounts: `path` (or, for a
/// glob, its static directory prefix; or, when `allow_missing_leaf`, its
/// parent directory) must canonicalize under one of the colon-separated
/// absolute `roots`. `..` components are refused outright.
pub fn path_under_roots(path: &str, roots: &str, allow_missing_leaf: bool) -> bool {
    use std::path::{Component, Path};
    // Local absolute paths only: remote URLs (`s3://`, `http://`, ...) and
    // relative paths are refused deliberately, not by canonicalize failure.
    if !path.starts_with('/') || path.contains("://") {
        return false;
    }
    // Recursive glob: refused anywhere in the pattern (fail closed).
    if path.contains("**") {
        return false;
    }
    let p = Path::new(path);
    if p.components().any(|c| c == Component::ParentDir) || path.contains('{') {
        return false;
    }
    // Wildcards are admitted only in the final path segment: a wildcard in a
    // directory segment could match a symlinked directory leaving the roots.
    if let Some(w) = path.find(['*', '?', '['])
        && path[w..].contains('/')
    {
        return false;
    }
    let target = match path.find(['*', '?', '[', '{']) {
        Some(i) => match path[..i].rfind('/') {
            Some(0) => "/".to_string(),
            Some(j) => path[..j].to_string(),
            None => return false,
        },
        None => path.to_string(),
    };
    let canonical = match std::fs::canonicalize(&target) {
        Ok(c) => c,
        Err(_) if allow_missing_leaf => {
            let tp = Path::new(&target);
            let (Some(parent), Some(leaf)) = (tp.parent(), tp.file_name()) else {
                return false;
            };
            match std::fs::canonicalize(parent) {
                Ok(c) => c.join(leaf),
                Err(_) => return false,
            }
        }
        Err(_) => return false,
    };
    let target_path = Path::new(&target);
    let under = |c: &Path| {
        roots.split(':').any(|root| {
            root.starts_with('/')
                && std::fs::canonicalize(root).is_ok_and(|croot| c.starts_with(&croot))
        })
    };
    let admitted = roots.split(':').any(|root| {
        root.starts_with('/')
            && std::fs::canonicalize(root).is_ok_and(|croot| {
                canonical.starts_with(&croot)
                    && (no_symlink_below(target_path, Path::new(root))
                        || no_symlink_below(target_path, &croot))
            })
    });
    if !admitted {
        return false;
    }
    // Glob: every entry of the directory matching the final-segment pattern
    // must itself canonicalize under a root (a matched symlink to /etc fails).
    if let Some(w) = path.find(['*', '?', '[']) {
        let pattern = &path[path[..w].rfind('/').map_or(0, |j| j + 1)..];
        let Ok(rd) = std::fs::read_dir(&canonical) else {
            return false;
        };
        for entry in rd {
            let Ok(entry) = entry else { return false };
            let name = entry.file_name().to_string_lossy().into_owned();
            if glob_segment_matches(pattern, &name) {
                match std::fs::canonicalize(entry.path()) {
                    Ok(c) if under(&c) => {}
                    _ => return false,
                }
            }
        }
    }
    true
}

/// Minimal `*`/`?` matcher for one path segment. A `[` class is treated as
/// match-anything (conservative: more entries are validated, never fewer).
fn glob_segment_matches(pattern: &str, name: &str) -> bool {
    if pattern.contains('[') {
        return true;
    }
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    let (mut pi, mut ni) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) && p[pi] != '*' {
            pi += 1;
            ni += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, ni));
            pi += 1;
        } else if let Some((sp, sn)) = star {
            pi = sp + 1;
            ni = sn + 1;
            star = Some((sp, sn + 1));
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Typed refusal for an unterminated quote / dollar-quote / block comment.
fn unterminated_fail() -> Fail {
    duckdb_fail(
        "unterminated quote or comment in SQL is refused (fail-closed): policy cannot see where the statement ends",
    )
}

/// Refuse any SQL text carrying a statement after the first top-level `;`
/// (quote- and comment-aware). A single trailing `;` (followed only by
/// whitespace or terminated comments) is admitted. The policy verbs read only
/// the leading statement, so a second statement would escape. An unterminated
/// quote, dollar-quote or block comment is refused fail-closed.
pub fn reject_multi_statement(sql: &str) -> Result<(), Fail> {
    let cs: Vec<char> = sql.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if string_start(&cs, i) {
            let lit = consume_literal(&cs, i);
            if !lit.terminated {
                return Err(unterminated_fail());
            }
            i = lit.end;
        } else if (c == '-' && cs.get(i + 1) == Some(&'-'))
            || (c == '/' && cs.get(i + 1) == Some(&'*'))
        {
            i = skip_trivia_strict(&cs, i).ok_or_else(unterminated_fail)?;
        } else if c == ';' {
            let end = skip_trivia_strict(&cs, i + 1).ok_or_else(unterminated_fail)?;
            if end < cs.len() {
                return Err(duckdb_fail(
                    "multi-statement SQL is not admitted through op-15; admit each statement separately",
                ));
            }
            return Ok(());
        } else {
            i += 1;
        }
    }
    Ok(())
}

/// Gate a purrdf parquet mount directory and each resolved parquet file
/// through the path allowlist. `roots` `None`/empty fails closed.
pub fn enforce_purrdf_dir_policy_with(
    dir: &std::path::Path,
    roots: Option<&str>,
) -> Result<(), Fail> {
    let d = dir
        .to_str()
        .ok_or_else(|| duckdb_fail("purrdf_parquet_dir: invalid unicode in path"))?;
    enforce_path_policy_with(d, roots, false)?;
    for table in purrdf_columnar::Table::ALL {
        let f = dir.join(table.file_name());
        let fs = f
            .to_str()
            .ok_or_else(|| duckdb_fail("purrdf_parquet_dir: invalid unicode in path"))?;
        enforce_path_policy_with(fs, roots, false)?;
    }
    Ok(())
}

/// The request's `purrdf_parquet_dir`, admitted through `enforce`; `None`
/// when absent. Shared seam: `exec_on` mounts only what this returns.
fn gate_purrdf_dir<F>(v: &Value, enforce: F) -> Result<Option<std::path::PathBuf>, Fail>
where
    F: FnOnce(&std::path::Path) -> Result<(), Fail>,
{
    let Some(s) = duckdb_opt_str_field(v, "purrdf_parquet_dir")? else {
        return Ok(None);
    };
    let p = std::path::PathBuf::from(s);
    enforce(&p)?;
    Ok(Some(p))
}

/// Env-rooted gate used by `exec_on`.
fn gate_purrdf_dir_request(v: &Value) -> Result<Option<std::path::PathBuf>, Fail> {
    gate_purrdf_dir(v, enforce_purrdf_dir_policy)
}

/// Pure-roots variant of the `exec_on` gate (same seam, explicit roots).
pub fn gate_purrdf_dir_request_with(
    v: &Value,
    roots: Option<&str>,
) -> Result<Option<std::path::PathBuf>, Fail> {
    gate_purrdf_dir(v, |d| enforce_purrdf_dir_policy_with(d, roots))
}

#[cfg(not(target_arch = "wasm32"))]
fn enforce_purrdf_dir_policy(dir: &std::path::Path) -> Result<(), Fail> {
    let roots = read_attach_roots()?;
    enforce_purrdf_dir_policy_with(dir, roots.as_deref())
}

#[cfg(target_arch = "wasm32")]
fn enforce_purrdf_dir_policy(_dir: &std::path::Path) -> Result<(), Fail> {
    Err(duckdb_fail(
        "purrdf directory access is not permitted on wasm32",
    ))
}

/// True when `target` lies lexically under `base` and no component below
/// `base` is a symlink (`symlink_metadata` walk). Missing components are
/// allowed (COPY TO leaf); any other metadata error refuses.
fn no_symlink_below(target: &std::path::Path, base: &std::path::Path) -> bool {
    let Ok(rel) = target.strip_prefix(base) else {
        return false;
    };
    let mut cur = base.to_path_buf();
    for comp in rel.components() {
        cur.push(comp);
        match std::fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => return false,
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return false,
        }
    }
    true
}

/// View-mount / COPY path admission. Fail-closed: env `GRAPHLAW_ATTACH_ROOTS`
/// unset or empty is an empty allowlist and refuses every view glob and COPY
/// path, exactly like ATTACH. Globs containing `{` and paths with a symlink
/// below the matched root are refused. On wasm32 the env is not read.
fn enforce_path_policy(path: &str, allow_missing_leaf: bool) -> Result<(), Fail> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (path, allow_missing_leaf);
        Err(duckdb_fail(
            "external path access is not permitted on wasm32",
        ))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let roots = read_attach_roots()?;
        enforce_path_policy_with(path, roots.as_deref(), allow_missing_leaf)
    }
}

/// Pure core of [`enforce_path_policy`].
pub fn enforce_path_policy_with(
    path: &str,
    roots: Option<&str>,
    allow_missing_leaf: bool,
) -> Result<(), Fail> {
    let roots = roots.unwrap_or_default();
    if path_under_roots(path, roots, allow_missing_leaf) {
        Ok(())
    } else {
        Err(duckdb_fail(format!(
            "attach path outside GRAPHLAW_ATTACH_ROOTS allowlist: {path}"
        )))
    }
}

/// Refusal for a path literal whose decoded text could differ from what the
/// engine opens (E-string escapes other than `\\` / `\'`) or that never ends.
fn check_path_literal(lit: &Lit) -> Result<(), Fail> {
    if !lit.terminated {
        return Err(unterminated_fail());
    }
    if lit.unicode_escape {
        return Err(duckdb_fail(
            "attach path outside GRAPHLAW_ATTACH_ROOTS allowlist: U& unicode-escape path literal is refused (policy-checked text would differ from the opened path)",
        ));
    }
    if lit.bad_escape {
        return Err(duckdb_fail(
            "attach path outside GRAPHLAW_ATTACH_ROOTS allowlist: E-string path literal carries a backslash escape other than `\\\\` or `\\'` (policy-checked text would differ from the opened path)",
        ));
    }
    Ok(())
}

/// File-reading table functions whose first argument is a path: inside a COPY
/// the path literals of these calls are policy-checked like a COPY target.
const FILE_READING_FUNCTIONS: &[&str] = &[
    "READ_CSV",
    "READ_CSV_AUTO",
    "READ_PARQUET",
    "READ_JSON",
    "READ_JSON_AUTO",
    "READ_JSON_OBJECTS",
    "READ_NDJSON",
    "READ_NDJSON_AUTO",
    "READ_NDJSON_OBJECTS",
    "READ_TEXT",
    "READ_BLOB",
    "GLOB",
    "PARQUET_SCAN",
    "PARQUET_METADATA",
    "PARQUET_SCHEMA",
    "SNIFF_CSV",
    "PARQUET_FILE_METADATA",
    "PARQUET_KV_METADATA",
    "PARQUET_BLOOM_PROBE",
    "READ_XLSX",
    "ST_READ",
    "DELTA_SCAN",
    "ICEBERG_SCAN",
    "SQLITE_SCAN",
    "SQLITE_ATTACH",
    "READ_JSON_OBJECTS_AUTO",
    "READ_NDJSON_OBJECTS_AUTO",
    "READ_PARQUET_AUTO",
    "PARQUET_FULL_METADATA",
    "IMPORT_DATABASE",
];

/// Clause keywords that end a `FROM` list at the same nesting depth.
const FROM_LIST_END: &[&str] = &[
    "WHERE",
    "GROUP",
    "ORDER",
    "LIMIT",
    "UNION",
    "HAVING",
    "EXCEPT",
    "INTERSECT",
    "WINDOW",
    "QUALIFY",
    "OFFSET",
    "FETCH",
    "RETURNING",
    "SELECT",
];

/// Functions whose parentheses use `FROM` as an argument separator, not a table list.
const FROM_EXEMPT_FUNCTIONS: &[&str] = &["EXTRACT", "SUBSTRING", "TRIM", "POSITION"];

/// One open parenthesis level of the policy scan.
struct Frame {
    /// A `FROM`/`JOIN` list is open at this level.
    in_from: bool,
    /// Upper-cased word immediately before the opening `(`.
    func: Option<String>,
}

/// The previous significant token of the policy scan.
enum Tok {
    Word(String),
    Comma,
    Other,
}

/// Whether a quoted identifier text could be a file path (replacement scan).
fn path_like(s: &str) -> bool {
    s.contains('/') || s.contains('\\') || s.contains('.')
}

fn non_literal_copy_target() -> Fail {
    duckdb_fail(
        "attach path outside GRAPHLAW_ATTACH_ROOTS allowlist: non-literal copy target (COPY TO/FROM and file-reading functions need a quoted path literal)",
    )
}

/// Path literals of the FIRST argument of the call whose `(` is at `open`.
/// The argument must be EXACTLY one literal token, or a `[ ]` list of
/// literal tokens; anything else (concatenation, function calls, an
/// identifier, an empty list) is a `non-literal copy target` refusal.
fn first_argument_literals(cs: &[char], open: usize) -> Result<Vec<String>, Fail> {
    let mut out = Vec::new();
    let mut j = skip_trivia(cs, open + 1);
    let listed = cs.get(j) == Some(&'[');
    if listed {
        j = skip_trivia(cs, j + 1);
    }
    loop {
        if !string_start(cs, j) {
            return Err(non_literal_copy_target());
        }
        let lit = consume_literal(cs, j);
        check_path_literal(&lit)?;
        out.push(lit.inner);
        j = skip_trivia(cs, lit.end);
        if !listed {
            break;
        }
        match cs.get(j) {
            Some(&',') => j = skip_trivia(cs, j + 1),
            Some(&']') => {
                j = skip_trivia(cs, j + 1);
                break;
            }
            _ => return Err(non_literal_copy_target()),
        }
    }
    match cs.get(j) {
        Some(&',') | Some(&')') => Ok(out),
        _ => Err(non_literal_copy_target()),
    }
}

/// Path literals of a COPY statement, each tagged `true` when it may be a
/// missing leaf (a `TO` target). Covers top-level `TO '…'` / `FROM '…'` (a
/// double-quoted target is a path literal too; any other token after
/// TO/FROM is refused as a non-literal target), plus, inside parenthesised
/// subqueries, the path literals of file-reading table functions
/// ([`FILE_READING_FUNCTIONS`]) and of `FROM '…'` / `JOIN '…'` replacement scans.
///
/// `copy == false` scans a non-COPY statement: no TO/FROM target, replacement
/// scans at any depth, and a quoted identifier counts only when path-like.
/// A replacement-scan candidate is any literal in table position of an open
/// `FROM`/`JOIN` list (directly after FROM/JOIN or a same-level comma), so a
/// comma join `FROM t, '/etc/x.csv'` is covered. `FROM` after `DISTINCT` or
/// directly inside `extract(`/`substring(`/`trim(`/`position(` is not a list.
fn copy_path_literals(sql: &str, copy: bool) -> Result<Vec<(String, bool)>, Fail> {
    let cs: Vec<char> = sql.chars().collect();
    let mut out = Vec::new();
    let mut i = skip_trivia(&cs, 0);
    let mut frames = vec![Frame {
        in_from: false,
        func: None,
    }];
    let mut last = Tok::Other;
    let install = leading_sql_token(sql).as_deref() == Some("INSTALL");
    while i < cs.len() {
        let c = cs[i];
        let depth = frames.len() - 1;
        if string_start(&cs, i) {
            let lit = consume_literal(&cs, i);
            let after = skip_trivia(&cs, lit.end);
            let quoted_ident = cs[i] == '"';
            let list_pos = frames.last().is_some_and(|f| f.in_from)
                && (!copy || depth >= 1)
                && match &last {
                    Tok::Comma => true,
                    Tok::Word(w) => w == "FROM" || w == "JOIN",
                    Tok::Other => false,
                };
            // `SUMMARIZE '/f.csv'` / `DESCRIBE` / `PIVOT` / `UNPIVOT` take a
            // table reference directly, with no FROM list around it.
            let direct_pos = matches!(
                &last,
                Tok::Word(w)
                    if matches!(w.as_str(), "SUMMARIZE" | "DESCRIBE" | "PIVOT" | "UNPIVOT")
            );
            let table_pos = list_pos || direct_pos;
            // A double-quoted function name: `"read_csv"('/etc/passwd')`.
            if quoted_ident
                && cs.get(after) == Some(&'(')
                && FILE_READING_FUNCTIONS.contains(&lit.inner.to_ascii_uppercase().as_str())
            {
                for p in first_argument_literals(&cs, after)? {
                    out.push((p, false));
                }
            } else if table_pos {
                // Replacement scan: `FROM '/path/file.csv'` / `FROM "/path.csv"` reads the file.
                let candidate = !quoted_ident
                    || (cs.get(lit.end) != Some(&'.') && (copy || path_like(&lit.inner)));
                if candidate {
                    check_path_literal(&lit)?;
                    out.push((lit.inner, false));
                }
            }
            i = lit.end;
            last = Tok::Other;
        } else if c == '(' {
            let func = match &last {
                Tok::Word(w) => Some(w.clone()),
                _ => None,
            };
            frames.push(Frame {
                in_from: false,
                func,
            });
            last = Tok::Other;
            i += 1;
        } else if c == ')' {
            if frames.len() > 1 {
                frames.pop();
            }
            last = Tok::Other;
            i += 1;
        } else if c == ',' {
            last = Tok::Comma;
            i += 1;
        } else if c.is_ascii_alphabetic() || c == '_' {
            let st = i;
            while i < cs.len() && (cs[i].is_ascii_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            let w: String = cs[st..i].iter().collect::<String>().to_ascii_uppercase();
            let j = skip_trivia(&cs, i);
            if copy && depth == 0 && (w == "TO" || w == "FROM") {
                if j < cs.len() && string_start(&cs, j) {
                    let lit = consume_literal(&cs, j);
                    check_path_literal(&lit)?;
                    out.push((lit.inner, w == "TO"));
                    i = lit.end;
                } else {
                    return Err(non_literal_copy_target());
                }
                last = Tok::Other;
            } else {
                if w == "FROM" || w == "JOIN" {
                    let exempt = w == "FROM"
                        && ((install && depth == 0)
                            || matches!(&last, Tok::Word(p) if p == "DISTINCT")
                            || frames
                                .last()
                                .and_then(|f| f.func.as_deref())
                                .is_some_and(|f| FROM_EXEMPT_FUNCTIONS.contains(&f)));
                    if !exempt && let Some(f) = frames.last_mut() {
                        f.in_from = true;
                    }
                } else if FROM_LIST_END.contains(&w.as_str())
                    && let Some(f) = frames.last_mut()
                {
                    f.in_from = false;
                }
                if cs.get(j) == Some(&'(') && FILE_READING_FUNCTIONS.contains(&w.as_str()) {
                    for p in first_argument_literals(&cs, j)? {
                        out.push((p, false));
                    }
                }
                last = Tok::Word(w);
            }
        } else if (c == '-' && cs.get(i + 1) == Some(&'-'))
            || (c == '/' && cs.get(i + 1) == Some(&'*'))
        {
            i = skip_trivia(&cs, i);
        } else {
            if !c.is_whitespace() {
                last = Tok::Other;
            }
            i += 1;
        }
    }
    Ok(out)
}

/// A `LOAD` / `INSTALL` literal that names an extension, not a path: non-empty,
/// no `/`, `\`, `..` or `:`, and no leading `.`.
fn is_bare_extension_name(s: &str) -> bool {
    !s.is_empty() && !s.starts_with('.') && !s.contains(['/', '\\', ':']) && !s.contains("..")
}

/// The repository names `INSTALL .. FROM '<repo>'` accepts without a path check.
fn is_extension_repo(s: &str) -> bool {
    matches!(s, "core" | "core_nightly" | "community")
}

/// Every path literal of an `EXPORT DATABASE` / `IMPORT DATABASE` statement
/// (and of `LOAD` / `INSTALL` when `bare_ok`, where a bare extension name is
/// no path): all quoted literals between the leading keyword and the option
/// list `(` / end / `;`, so `EXPORT DATABASE 'a' TO 'b'` yields both. Words
/// (`DATABASE`, a catalog name, `TO`, `FROM`) are skipped. No literal is a
/// `non-literal copy target` refusal unless `bare_ok`.
fn statement_path_literals(sql: &str, bare_ok: bool) -> Result<Vec<String>, Fail> {
    let cs: Vec<char> = sql.chars().collect();
    let mut i = skip_trivia(&cs, 0);
    while i < cs.len() && cs[i].is_ascii_alphabetic() {
        i += 1;
    }
    let mut out = Vec::new();
    let mut after_from = false;
    loop {
        i = skip_trivia(&cs, i);
        match cs.get(i) {
            None | Some(&'(') | Some(&';') => break,
            Some(_) if string_start(&cs, i) => {
                let lit = consume_literal(&cs, i);
                check_path_literal(&lit)?;
                // LOAD/INSTALL: a bare extension name, or the repository name
                // after INSTALL .. FROM, is no path and is not allowlisted.
                let is_name = bare_ok
                    && if after_from {
                        is_extension_repo(&lit.inner)
                    } else {
                        is_bare_extension_name(&lit.inner)
                    };
                if !is_name {
                    out.push(lit.inner);
                }
                after_from = false;
                i = lit.end;
            }
            Some(&c) if c.is_ascii_alphanumeric() || c == '_' => {
                let start = i;
                while i < cs.len() && (cs[i].is_ascii_alphanumeric() || cs[i] == '_') {
                    i += 1;
                }
                after_from = cs[start..i]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("FROM");
            }
            Some(_) if bare_ok => i += 1,
            _ => return Err(non_literal_copy_target()),
        }
    }
    if out.is_empty() && !bare_ok {
        return Err(non_literal_copy_target());
    }
    Ok(out)
}

/// COPY paths, file-reading function paths, replacement-scan literals and
/// `EXPORT`/`IMPORT DATABASE` paths go through the same allowlist as ATTACH;
/// `None` roots is an empty allowlist (refused), see [`enforce_path_policy`].
pub fn enforce_copy_policy_with(sql: &str, roots: Option<&str>) -> Result<(), Fail> {
    reject_multi_statement(sql)?;
    let leading = leading_sql_token(sql);
    let copy = leading.as_deref() == Some("COPY");
    let mut paths = Vec::new();
    match leading.as_deref() {
        Some("EXPORT") => {
            for p in statement_path_literals(sql, false)? {
                paths.push((p, true));
            }
        }
        Some("IMPORT") => {
            for p in statement_path_literals(sql, false)? {
                paths.push((p, false));
            }
        }
        Some("LOAD") | Some("INSTALL") => {
            for p in statement_path_literals(sql, true)? {
                paths.push((p, false));
            }
        }
        _ => {}
    }
    // Non-COPY statements are scanned too, but only file-reading functions
    // and replacement-scan literals can refuse: a compiled SELECT / CREATE
    // VIEW over plain tables carries neither.
    paths.extend(copy_path_literals(sql, copy)?);
    for (path, is_to) in paths {
        enforce_path_policy_with(&path, roots, is_to)?;
    }
    Ok(())
}

/// The leading SQL keyword of `sql`, upper-cased, after whitespace and
/// comment trivia. A leading quoted literal is returned as one opaque token
/// (quotes included); `None` when no alphabetic keyword or literal leads.
pub fn leading_sql_token(sql: &str) -> Option<String> {
    let b: Vec<char> = sql.chars().collect();
    let n = b.len();
    let mut i = 0;
    loop {
        while i < n && b[i].is_whitespace() {
            i += 1;
        }
        if i >= n {
            return None;
        }
        if b[i] == '-' && i + 1 < n && b[i + 1] == '-' {
            while i < n && b[i] != '\n' && b[i] != '\r' {
                i += 1;
            }
            continue;
        }
        // Block comment /* ... */, nesting-aware
        if b[i] == '/' && i + 1 < n && b[i + 1] == '*' {
            let mut depth = 1usize;
            i += 2;
            while i < n && depth > 0 {
                if b[i] == '/' && i + 1 < n && b[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if b[i] == '*' && i + 1 < n && b[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // A leading `'`/`"` literal is one opaque token — a `/*` inside it
        // is path text, not a comment — and can never be the ATTACH keyword.
        if b[i] == '\'' || b[i] == '"' {
            let q = b[i];
            let (inner, _) = consume_quoted(&b, i);
            return Some(format!("{q}{inner}{q}").to_ascii_uppercase());
        }
        // First real token char: ASCII-alpha run = leading keyword.
        if b[i].is_ascii_alphabetic() {
            let start = i;
            while i < n && b[i].is_ascii_alphabetic() {
                i += 1;
            }
            let token: String = b[start..i].iter().collect();
            return Some(token.to_ascii_uppercase());
        }
        return None;
    }
}

/// Count top-level `;` separators — quote- and comment-aware (the scanner's
/// state machine minus the token capture). A `;` inside a string literal or
/// comment does not separate statements.
fn top_level_semicolon_count(sql: &str) -> usize {
    let b: Vec<char> = sql.chars().collect();
    let n = b.len();
    let mut i = 0;
    let mut count = 0usize;
    while i < n {
        let c = b[i];
        if string_start(&b, i) {
            i = consume_quoted(&b, i).1;
        } else if (c == '-' && b.get(i + 1) == Some(&'-'))
            || (c == '/' && b.get(i + 1) == Some(&'*'))
        {
            i = skip_trivia(&b, i);
        } else {
            if c == ';' {
                count += 1;
            }
            i += 1;
        }
    }
    count
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// Length of a dollar-quote opener `$tag$` (tag empty or an identifier not
/// starting with a digit) at `i`, in chars including both `$`; `None` if
/// `cs[i..]` does not open one.
fn dollar_tag_len(cs: &[char], i: usize) -> Option<usize> {
    if cs.get(i) != Some(&'$') {
        return None;
    }
    let mut j = i + 1;
    if let Some(&c) = cs.get(j)
        && (c.is_alphabetic() || c == '_')
    {
        while j < cs.len() && (cs[j].is_alphanumeric() || cs[j] == '_') {
            j += 1;
        }
    }
    (cs.get(j) == Some(&'$')).then(|| j + 1 - i)
}

/// True when a quoted construct opens at `i`: `'…'`, `"…"`, `E'…'`
/// (backslash escapes) or `$tag$…$tag$`. `E`/`$` openers count only when not
/// glued to a preceding identifier character.
fn string_start(cs: &[char], i: usize) -> bool {
    let Some(&c) = cs.get(i) else { return false };
    let prev_ident = i > 0 && is_ident_char(cs[i - 1]);
    match c {
        '\'' | '"' => true,
        'E' | 'e' => !prev_ident && cs.get(i + 1) == Some(&'\''),
        'U' | 'u' => {
            !prev_ident
                && cs.get(i + 1) == Some(&'&')
                && matches!(cs.get(i + 2), Some(&'\'') | Some(&'"'))
        }
        '$' => !prev_ident && dollar_tag_len(cs, i).is_some(),
        _ => false,
    }
}

/// One lexed quoted literal.
struct Lit {
    /// Decoded inner text (`''` folded to `'`; E-string `\\`/`\'` decoded).
    inner: String,
    /// Index just past the closing quote (or end of input if unterminated).
    end: usize,
    /// Whether the closing quote / `$tag$` was found.
    terminated: bool,
    /// E-string carrying a backslash escape other than `\\` or `\'`
    /// (`\xHH`, octal, `\uXXXX`, `\n`, ...): the engine decodes these, this
    /// lexer does not, so a path literal with one is refused.
    bad_escape: bool,
    /// `U&'…'` / `U&"…"` unicode-escape literal: the engine decodes `\XXXX`
    /// escapes this lexer does not, so a path literal introduced by `U&` is
    /// refused.
    unicode_escape: bool,
}

/// Lex the quoted literal starting at `i` (caller checked [`string_start`]).
fn consume_literal(cs: &[char], i: usize) -> Lit {
    let n = cs.len();
    let mut inner = String::new();
    // `U&'…'`: plain-quote lexing from the quote, flagged for refusal.
    if matches!(cs[i], 'U' | 'u') && cs.get(i + 1) == Some(&'&') {
        let mut l = consume_literal(cs, i + 2);
        l.unicode_escape = true;
        return l;
    }
    // Dollar-quoted: body runs to the next identical `$tag$` opener text.
    if cs[i] == '$'
        && let Some(tl) = dollar_tag_len(cs, i)
    {
        let tag = &cs[i..i + tl];
        let mut j = i + tl;
        while j < n {
            if cs[j..].starts_with(tag) {
                return Lit {
                    inner,
                    end: j + tl,
                    terminated: true,
                    bad_escape: false,
                    unicode_escape: false,
                };
            }
            inner.push(cs[j]);
            j += 1;
        }
        return Lit {
            inner,
            end: j,
            terminated: false,
            bad_escape: false,
            unicode_escape: false,
        };
    }
    // E'…': backslash escapes the next char; `''` also folds.
    let escaped = (cs[i] == 'E' || cs[i] == 'e') && cs.get(i + 1) == Some(&'\'');
    let start = if escaped { i + 1 } else { i };
    let q = cs[start];
    let mut bad_escape = false;
    let mut j = start + 1;
    while j < n {
        if escaped && cs[j] == '\\' {
            match cs.get(j + 1) {
                Some(&nx) => {
                    if nx != '\\' && nx != '\'' {
                        bad_escape = true;
                    }
                    inner.push(nx);
                }
                None => bad_escape = true,
            }
            j += 2;
            continue;
        }
        if cs[j] == q {
            if j + 1 < n && cs[j + 1] == q {
                inner.push(q); // `''` inside a literal renders one `'`
                j += 2;
            } else {
                return Lit {
                    inner,
                    end: j + 1,
                    terminated: true,
                    bad_escape,
                    unicode_escape: false,
                };
            }
        } else {
            inner.push(cs[j]);
            j += 1;
        }
    }
    Lit {
        inner,
        end: j.min(n),
        terminated: false,
        bad_escape,
        unicode_escape: false,
    }
}

/// Consume the quoted literal starting at `i`; returns the literal's inner
/// text and the index just past it (see [`consume_literal`] for the flags).
fn consume_quoted(cs: &[char], i: usize) -> (String, usize) {
    let l = consume_literal(cs, i);
    (l.inner, l.end)
}

/// The ATTACH path candidate: the `'…'` (or `"…"`) literal that follows the
/// leading keyword (trivia skipped both before and after the keyword) —
/// never the first quote character in raw text, which a decoy literal inside
/// the leading comment (`/* '/in-root/x' */ ATTACH '/etc/evil'`) would
/// otherwise smuggle past the allowlist while the engine attaches the real
/// argument. `None` when no literal follows the leading keyword (nothing to
/// validate: typed refusal, fail-closed). A literal that is unterminated or
/// carries a disallowed E-string escape is an `Err`.
fn first_string_literal(sql: &str) -> Result<Option<String>, Fail> {
    let cs: Vec<char> = sql.chars().collect();
    let mut i = skip_trivia(&cs, 0);
    // Skip the leading keyword token (this extractor only runs once the
    // policy classified the statement as ATTACH).
    while i < cs.len() && (cs[i].is_ascii_alphanumeric() || cs[i] == '_') {
        i += 1;
    }
    i = skip_trivia(&cs, i);
    if i < cs.len() && string_start(&cs, i) {
        let lit = consume_literal(&cs, i);
        check_path_literal(&lit)?;
        Ok(Some(lit.inner))
    } else {
        Ok(None)
    }
}

/// Index of the first non-trivia character at/after `i`. Whitespace, `--`
/// line comments (consumed through the newline) and NESTING-AWARE `/* */`
/// block comments are trivia. Returns `cs.len()` at end of input, including
/// the unterminated-block-comment case (callers see no token; callers that
/// must refuse unterminated comments use [`skip_trivia_strict`]).
fn skip_trivia(cs: &[char], i: usize) -> usize {
    skip_trivia_strict(cs, i).unwrap_or(cs.len())
}

/// [`skip_trivia`] that reports an unterminated block comment as `None`.
fn skip_trivia_strict(cs: &[char], mut i: usize) -> Option<usize> {
    let n = cs.len();
    loop {
        if i >= n {
            return Some(i);
        }
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '-' && i + 1 < n && cs[i + 1] == '-' {
            // `--` line comment: consumed through the line terminator (`\n`
            // or `\r`, conservatively: either ends the comment).
            i += 2;
            while i < n && cs[i] != '\n' && cs[i] != '\r' {
                i += 1;
            }
            if i < n {
                i += 1;
            }
        } else if c == '/' && i + 1 < n && cs[i + 1] == '*' {
            // `/* */` block comment, nesting-aware depth counter.
            i += 2;
            let mut depth = 1usize;
            loop {
                if i >= n {
                    return None; // unterminated block comment
                }
                if cs[i] == '/' && i + 1 < n && cs[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if cs[i] == '*' && i + 1 < n && cs[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else {
            return Some(i);
        }
    }
}

/// Pure core of the ATTACH allowlist: `roots` is `None` when the env is
/// unset and `Some("")` when it is empty — both fail closed. Also enforces
/// the single-statement rule (see [`reject_multi_statement`]).
pub fn enforce_attach_policy_with(sql: &str, roots: Option<&str>) -> Result<(), Fail> {
    fn outside(path: &str) -> Fail {
        duckdb_fail(format!(
            "attach path outside GRAPHLAW_ATTACH_ROOTS allowlist: {path}"
        ))
    }
    reject_multi_statement(sql)?;
    if leading_sql_token(sql).as_deref() != Some("ATTACH") {
        return Ok(());
    }
    // Multi-statement guard (SQLRDF-22 G6 red-team v20-v22): frozen-duckdb's
    // prepare executes all INTERMEDIATE statements of a multi-statement
    // string before the final one reaches this policy. A benign-leading
    // `SELECT 1; ATTACH 'f' AS evil` would run the attach inside prepare,
    // past this allowlist. Fail closed: op-15 admits single statements only.
    if top_level_semicolon_count(sql) > 1 {
        return Err(duckdb_fail(
            "multi-statement SQL is not admitted through op-15; admit each statement separately",
        ));
    }
    // The validated path is the first `'…'` literal AFTER the leading
    // trivia (see [`first_string_literal`]) — never a decoy quote buried in
    // a comment. No literal at all is the `<none>` refusal (fail-closed;
    // the engine would syntax-error on it anyway).
    let raw = first_string_literal(sql)?.ok_or_else(|| outside("<none>"))?;
    let roots = roots.unwrap_or_default();
    if roots.is_empty() {
        return Err(outside(&raw));
    }
    // Local absolute paths only: remote URLs (`s3://`, `http://`, ...) and
    // relative paths are refused deliberately, not by canonicalize failure.
    if !raw.starts_with('/') || raw.contains("://") {
        return Err(outside(&raw));
    }
    let raw_path = std::path::Path::new(&raw);
    if raw_path
        .components()
        .any(|c| c == std::path::Component::ParentDir)
    {
        return Err(outside(&raw));
    }
    // Canonicalize is best-effort and load-bearing: a path that does not
    // resolve (missing file, `:memory:`, relative junk) is refused.
    let canonical = std::fs::canonicalize(&raw).map_err(|_| outside(&raw))?;
    for root in roots.split(':') {
        if root.is_empty() || !root.starts_with('/') {
            continue;
        }
        if let Ok(croot) = std::fs::canonicalize(root) {
            // Path::starts_with is component-wise, so `/roots/a2b` cannot
            // satisfy the sibling-prefix `/roots/a`.
            if canonical.starts_with(&croot)
                && (no_symlink_below(raw_path, std::path::Path::new(root))
                    || no_symlink_below(raw_path, &croot))
            {
                return Ok(());
            }
        }
    }
    Err(outside(&raw))
}

/// Mint an opaque cursor id (SHA-512 truncated to 32 bytes / 64 hex chars over
/// a process-local counter, the query hash and the row count; never from
/// caller-supplied strings alone).
fn cursor_id(query_hash: &[u8; 32], rows: usize) -> String {
    use sha2::{Digest, Sha512};
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut h = Sha512::new();
    h.update(b"graphlaw.duckdb.cursor.v1");
    h.update(query_hash);
    h.update(rows.to_le_bytes());
    h.update(n.to_le_bytes());
    hex::encode(&h.finalize()[..32])
}

/// The ABI surface of op-15; called from `src/abi.rs::dispatch`.
pub fn dispatch(v: &Value) -> Result<Value, Fail> {
    match v
        .get("mode")
        .and_then(Value::as_str)
        .ok_or_else(|| duckdb_fail("missing string field `mode`"))?
    {
        "open" => open_session(v),
        "exec" => exec(v),
        "stream" => stream(v),
        "close" => close(v),
        other => Err(duckdb_fail(format!(
            "unknown mode `{other}` (open|exec|stream|close)"
        ))),
    }
}

/// `mode: "exec"`: mount views, bind/run the AST SQL, open a cursor.
/// When a `session` field is present, executes against the named persistent
/// session connection; otherwise a fresh in-memory connection (back-compat).
fn exec(v: &Value) -> Result<Value, Fail> {
    match duckdb_opt_str_field(v, "session")? {
        Some(name) => {
            let db =
                {
                    let map = sessions().lock().unwrap_or_else(PoisonError::into_inner);
                    Arc::clone(map.get(name).ok_or_else(|| {
                        duckdb_fail(format!("unknown or expired session `{name}`"))
                    })?)
                };
            let db_guard = db.lock().unwrap_or_else(PoisonError::into_inner);
            exec_on(v, &db_guard)
        }
        None => {
            let db = open_connection()?;
            exec_on(v, &db)
        }
    }
}

fn exec_on(v: &Value, db: &GraphLawDuckDB) -> Result<Value, Fail> {
    if let Some(p) = gate_purrdf_dir_request(v)? {
        db.register_purrdf_parquet_views(&p).map_err(duckdb_fail)?;
    }
    if let Some(views) = v.get("views") {
        let arr = views
            .as_array()
            .ok_or_else(|| duckdb_fail("`views` must be an array"))?;
        check_limit("duckdb_views", arr.len(), MAX_VIEWS)?;
        for view in arr {
            mount_view(db, view)?;
        }
    }
    let query_ast = duckdb_str_field(v, "query_ast")?;
    let ast = v
        .get("ast")
        .filter(|a| a.is_object())
        .ok_or_else(|| duckdb_fail("missing `ast` object {\"turtle\": ...}"))?;
    // SQLRDF-17 (C2 hole P1): the op admits ONLY graph-backed statements —
    // every statement class compile_turtle admits (CTQ-2), never raw SQL
    // text. The legacy `ast.text` raw-SQL field is refused typed — raw SQL
    // text never executes and never mints a receipt. The caller supplies the
    // Turtle AST
    // document; it is compiled by the same `compile_turtle` law the native
    // builtin uses, so the receipt is SHA-512[..32](Canon(G_AST) || P_params)
    // (sql-rdf Rec. section 1.4) with canon pinned at compile time.
    if ast.get("text").is_some() {
        return Err(duckdb_fail(
            "SQLRDF-17 refused: legacy `ast.text` raw SQL is not an admitted admission path — supply the Turtle AST document as `ast.turtle` (compiled via compile_turtle)",
        ));
    }
    let turtle = duckdb_str_field(ast, "turtle")?;
    if let Some(d) = ast.get("dialect") {
        let d = d
            .as_str()
            .ok_or_else(|| duckdb_fail("`ast.dialect` must be a string"))?;
        if !d.is_empty() && !d.eq_ignore_ascii_case("duckdb") {
            return Err(duckdb_fail(format!("unsupported ast dialect `{d}`")));
        }
    }
    // SQLRDF-23 (op half): `"document":true` routes the whole Turtle AST
    // document through `compile_turtle_document` + `eval_ast_document` and
    // answers with the BatchReceipt wire shape instead of the single-statement
    // envelope. The legacy single-statement path below is untouched.
    if v.get("document").and_then(Value::as_bool).unwrap_or(false) {
        return exec_document_on(v, db, turtle);
    }
    let params = params_of(v)?;
    let mut compiled = crate::sql_ast::compile_turtle(turtle)
        .map_err(|e| duckdb_fail(format!("AST compile refusal: {e}")))?;
    // CTQ-2: no statement-class gate here beyond the SQLRDF-22 G6 ATTACH
    // path allowlist (below): anything compile_turtle admitted
    // (SELECT, INSERT, UPDATE, DELETE, CREATE, COPY, ATTACH, MERGE, ...)
    // executes; the cacheable bit only steers the C1 cache inside the
    // evaluator. Connect/Disconnect never reach this point (REFUSAL-02 at
    // compile_turtle); raw SQL text never reaches this point (SQLRDF-17
    // gate above). The per-call in-memory connection makes every DDL/DML
    // effect ephemeral by construction — the receipt, not durable mutation,
    // is the replayable artifact.
    // SQLRDF-22 G6: ATTACH statements additionally pass the env allowlist
    // (`GRAPHLAW_ATTACH_ROOTS`) before the engine sees them.
    enforce_attach_policy(&compiled.sql)?;
    // Wire `params`, when supplied, must match the AST-carried literal
    // parameters one-for-one: the AST document is the admission record, so
    // its literals ARE P_params; extra or missing wire params are a typed
    // refusal, never a silent re-bind.
    if params.len() != compiled.params.len()
        || params
            .iter()
            .zip(compiled.params.iter())
            .any(|(w, a)| !sql_literal_matches(w, a))
    {
        return Err(duckdb_fail(format!(
            "SQLRDF-17 refused: wire params ({}) do not match the AST-carried literal parameters ({}); the Turtle AST document is the admission record and its literals are P_params",
            params.len(),
            compiled.params.len()
        )));
    }
    compiled.params = params;
    let subject_prefix = duckdb_str_field(v, "subject_prefix")?;
    let vocab_prefix = duckdb_str_field(v, "vocab_prefix")?;
    if let Some(n) = v.get("chunk_rows") {
        let n = n
            .as_u64()
            .ok_or_else(|| duckdb_fail("`chunk_rows` must be an unsigned integer"))?;
        let n = usize::try_from(n).unwrap_or(usize::MAX);
        if n == 0 {
            return Err(duckdb_fail("`chunk_rows` must be at least 1"));
        }
        check_limit("duckdb_chunk_rows", n, MAX_CHUNK_ROWS)?;
    }
    let envelope = max_rows_of(v)?;
    precheck_cursor_slot(envelope)?;
    let receipt = db
        .eval_ast_query_bounded(query_ast, &compiled, subject_prefix, vocab_prefix, envelope)
        .map_err(map_eval_error)?;
    let mut rows: Vec<Vec<RdfTriple>> = Vec::new();
    for t in receipt.result_triples {
        match rows.last_mut() {
            Some(last) if last.last().map(|p| p.subject == t.subject).unwrap_or(false) => {
                last.push(t)
            }
            _ => rows.push(vec![t]),
        }
    }
    let rows_emitted = receipt.rows_emitted;
    let more = !rows.is_empty();
    let hex_hash = hex::encode(receipt.query_hash);
    // Same receipt-IRI mint as `rules::builtins::builtin_eval_sql`:
    // `{subject_prefix}/receipt_{query_hash[0..16]}` — byte-identity court.
    let receipt_iri = format!("{}/receipt_{}", subject_prefix, &hex_hash[0..16]);
    // A 0-row result retains nothing: no cursor is minted (`cursor: null`).
    let cursor = if rows.is_empty() {
        None
    } else {
        let id = cursor_id(&receipt.query_hash, rows.len());
        let mut map = cursors().lock().unwrap_or_else(PoisonError::into_inner);
        admit_cursor(&map, &id, rows.len())?;
        map.insert(id.clone(), Cursor { rows, next: 0 });
        Some(id)
    };
    Ok(json!({
        "receipt": receipt_iri,
        "query_hash": hex_hash,
        "sql": receipt.sql_statement,
        "rows_emitted": rows_emitted,
        "cursor": cursor,
        "more": more,
    }))
}

/// SQLRDF-23 (op half): `"document":true` exec path. Compiles the whole
/// Turtle AST document via [`crate::sql_ast::compile_turtle_document`] and
/// evaluates it member-by-member via [`GraphLawDuckDB::eval_ast_document`]
/// on the target connection (named session or fresh — the same routing as
/// the single-statement path). Each member passes the SQLRDF-22 G6 ATTACH
/// allowlist before the engine sees it. Success answers the BatchReceipt
/// wire shape: `{"query_iri","doc_hash","members":[...],"rows_emitted",
/// "failed_at":null}`. A mid-sequence member failure is the typed
/// `BatchMemberFailed` refusal envelope naming the failing member and
/// carrying the partial receipt (`members[0..index]` executed and committed)
/// — never a generic DB error and never a silent swallow.
fn exec_document_on(v: &Value, db: &GraphLawDuckDB, turtle: &str) -> Result<Value, Fail> {
    let query_iri = duckdb_str_field(v, "query_ast")?;
    let subject_prefix = duckdb_str_field(v, "subject_prefix")?;
    let vocab_prefix = duckdb_str_field(v, "vocab_prefix")?;
    let params = params_of(v)?;
    if !params.is_empty() {
        // SQLRDF-17 one-for-one law, document form: the Turtle AST document
        // is the admission record for EVERY member; wire-level params cannot
        // be bound one-for-one against a member ladder, so a non-empty wire
        // param list is a typed refusal (never a silent re-bind).
        return Err(duckdb_fail(
            "SQLRDF-17 refused: document exec does not bind wire `params` — each sequence member's literals are carried in the Turtle AST document itself",
        ));
    }
    let document = crate::sql_ast::compile_turtle_document(turtle)
        .map_err(|e| duckdb_fail(format!("AST compile refusal: {e}")))?;
    for member in &document.statements {
        enforce_attach_policy(&member.sql)?;
    }
    // SQLRDF-26: `atomic` is an optional wire flag on the document exec op.
    // Absent (or false) keeps the SQLRDF-23 pipeline path byte-identical;
    // `true` selects BEGIN/COMMIT/ROLLBACK execution inside
    // `eval_ast_document`. The Turtle root's `sql:atomic true` ORs in.
    let wire_atomic = match v.get("atomic") {
        None | Some(Value::Null) => false,
        Some(b) => b
            .as_bool()
            .ok_or_else(|| duckdb_fail("`atomic` must be a boolean when present"))?,
    };
    let max_rows = max_rows_of(v)?;
    match db.eval_ast_document_bounded(
        query_iri,
        &document,
        subject_prefix,
        vocab_prefix,
        wire_atomic || document.atomic,
        max_rows,
    ) {
        Ok(receipt) => {
            let members = serde_json::to_value(&receipt.members)
                .map_err(|e| duckdb_fail(format!("receipt serialization: {e}")))?;
            Ok(json!({
                "query_iri": receipt.query_iri,
                "doc_hash": hex::encode(receipt.doc_hash),
                "members": members,
                "rows_emitted": receipt.rows_emitted,
                "failed_at": receipt.failed_at,
                "status": receipt.status,
                "state_delta": receipt.state_delta,
            }))
        }
        Err(crate::duckdb_eval::EvaluatorError::BatchMemberFailed {
            index,
            source,
            partial,
        }) => {
            let partial_receipt = serde_json::to_value(&partial)
                .map_err(|e| duckdb_fail(format!("receipt serialization: {e}")))?;
            // WP P08: when the failing member breached the sieve, the
            // BatchMemberFailed envelope carries the limit fields too
            // (`limit`/`observed`/`max`) so a decoder sees WHY member
            // `index` failed without unwrapping `source`. The envelope
            // shape itself is unchanged (BatchMemberFailed stays
            // BatchMemberFailed).
            let sieve = match &*source {
                crate::duckdb_eval::EvaluatorError::RowEnvelopeExceeded {
                    observed, max, ..
                } => Some((observed, max)),
                _ => None,
            };
            let mut details = json!({
                "code": "BatchMemberFailed",
                "member": index,
                "message": format!("member {index} failed: {source}"),
                "partial_receipt": partial_receipt,
            });
            if let Some((&observed, &max)) = sieve {
                details["limit"] = json!(ROW_ENVELOPE_LIMIT);
                details["observed"] = json!(observed);
                details["max"] = json!(max);
            }
            Err(fail_with_details(
                Refusal {
                    kind: RefusalKind::DuckDb,
                    dialect: None,
                    engine: None,
                    message: format!(
                        "duckdb: member {index} of document {query_iri} failed: {source}"
                    )
                    .into(),
                },
                details,
            ))
        }
        Err(other) => Err(map_eval_error(other)),
    }
}

/// `mode: "stream"`: emit the next page of the cursor as N-Triples lines.
fn stream(v: &Value) -> Result<Value, Fail> {
    let cursor = duckdb_str_field(v, "cursor")?;
    let max_rows = match v.get("max_rows") {
        None | Some(Value::Null) => MAX_CHUNK_ROWS,
        Some(n) => {
            let n = n
                .as_u64()
                .ok_or_else(|| duckdb_fail("`max_rows` must be an unsigned integer"))?;
            let n = usize::try_from(n).unwrap_or(usize::MAX);
            if n == 0 {
                return Err(duckdb_fail("`max_rows` must be at least 1"));
            }
            check_limit("duckdb_chunk_rows", n, MAX_CHUNK_ROWS)?;
            n
        }
    };
    let mut map = cursors().lock().unwrap_or_else(PoisonError::into_inner);
    let Some(c) = map.get_mut(cursor) else {
        return Err(duckdb_fail(format!("unknown or expired cursor `{cursor}`")));
    };
    let page: Vec<&Vec<RdfTriple>> = c.rows[c.next.min(c.rows.len())..]
        .iter()
        .take(max_rows)
        .collect();
    let mut nt = String::new();
    for row in &page {
        for t in row.iter() {
            let line = ntriples_line(t)?;
            let projected = nt.len() + line.len() + 1;
            if projected > MAX_CHUNK_BYTES {
                // Typed refusal (GAP-4), raised before the page grows past
                // the cap; the cursor is untouched — retry smaller.
                return Err(duckdb_limit(
                    "duckdb_chunk_bytes",
                    projected,
                    MAX_CHUNK_BYTES,
                ));
            }
            nt.push_str(&line);
            nt.push('\n');
        }
    }
    c.next += page.len();
    let remaining = c.rows.len() - c.next;
    let more = remaining > 0;
    let paged = page.len();
    if !more {
        // Drained: evict so the slot is freed (null-cursor protocol).
        map.remove(cursor);
    }
    Ok(json!({
        "nquads": nt,
        "rows": paged,
        "cursor": if more { Some(cursor) } else { None },
        "more": more,
    }))
}

/// Validate an IRI before interpolating it into `<...>` in N-Triples output.
fn validate_nt_iri(s: &str) -> Result<&str, Fail> {
    if s.is_empty()
        || s.bytes().any(|b| {
            b <= 0x20
                || b == 0x7f
                || matches!(
                    b,
                    b'<' | b'>' | b'"' | b'{' | b'}' | b'|' | b'^' | b'`' | b'\\'
                )
        })
    {
        return Err(duckdb_fail("invalid IRI for N-Triples output"));
    }
    Ok(s)
}

/// Validate a blank-node label before interpolating it into `_:{label}` in N-Triples output.
fn validate_nt_blank_label(s: &str) -> Result<&str, Fail> {
    let bytes = s.as_bytes();
    if bytes.is_empty()
        || !(bytes[0].is_ascii_alphanumeric() || bytes[0] == b'_')
        || !bytes
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(duckdb_fail("invalid blank node label for N-Triples output"));
    }
    Ok(s)
}

/// Render one RDF triple as an N-Triples line.
fn ntriples_line(t: &RdfTriple) -> Result<String, Fail> {
    let subject = validate_nt_iri(&t.subject)?;
    let predicate = validate_nt_iri(&t.predicate)?;
    let obj = match &t.object {
        purrdf::TermValue::Iri(i) => format!("<{}>", validate_nt_iri(i)?),
        purrdf::TermValue::Blank { label, .. } => {
            format!("_:{}", validate_nt_blank_label(label)?)
        }
        other => {
            let lit = term_json(other);
            let value = lit["value"].as_str().unwrap_or("");
            match duckdb_opt_str_field(&lit, "datatype")? {
                Some("http://www.w3.org/2001/XMLSchema#string") => {
                    format!("\"{}\"", crate::canon::escape_nt_literal_body(value))
                }
                Some(dt) => format!(
                    "\"{}\"^^<{}>",
                    crate::canon::escape_nt_literal_body(value),
                    validate_nt_iri(dt)?
                ),
                None => format!("\"{}\"", crate::canon::escape_nt_literal_body(value)),
            }
        }
    };
    Ok(format!("<{subject}> <{predicate}> {obj} ."))
}

/// `mode: "open"`: open a named persistent in-memory session connection with
/// the same enforced pragmas as every graphlaw connection (GAP-2). Duplicate
/// names are a typed refusal; the registry cap is a typed ResourceLimit.
fn open_session(v: &Value) -> Result<Value, Fail> {
    let name = str_field(v, "session")?;
    if name.is_empty() {
        return Err(duckdb_fail("`session` must be a non-empty string"));
    }
    {
        let map = sessions().lock().unwrap_or_else(PoisonError::into_inner);
        if map.contains_key(name) {
            return Err(duckdb_fail(format!(
                "session `{name}` already exists (close it before reopening)"
            )));
        }
        check_limit("duckdb_sessions", map.len() + 1, MAX_SESSIONS)?;
    }
    let db = Arc::new(Mutex::new(open_connection()?));
    let mut map = sessions().lock().unwrap_or_else(PoisonError::into_inner);
    if map.contains_key(name) {
        return Err(duckdb_fail(format!(
            "session `{name}` already exists (close it before reopening)"
        )));
    }
    check_limit("duckdb_sessions", map.len() + 1, MAX_SESSIONS)?;
    map.insert(name.to_string(), db);
    Ok(json!({"session": name}))
}

/// `mode: "close"`: drop a cursor and/or a session; unknown handles are
/// idempotent-ok so a host crash-recovery path cannot wedge on close.
fn close(v: &Value) -> Result<Value, Fail> {
    let cursor = duckdb_opt_str_field(v, "cursor")?;
    let session = duckdb_opt_str_field(v, "session")?;
    if let Some(cursor) = cursor {
        cursors()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(cursor);
    }
    if let Some(session) = session {
        sessions()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(session);
    }
    Ok(json!({}))
}

/// Unit tests for the op surface (native; the integration court is
/// tests/wasm_duckdb_op.rs).
#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{enforce_attach_policy_with, leading_sql_token};

    #[test]
    fn unknown_cursor_is_a_typed_refusal() {
        let out = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "stream", "cursor": "nope", "max_rows": 10
        }));
        assert_eq!(out["ok"], serde_json::Value::Bool(false));
        assert_eq!(out["error"]["kind"], "DuckDb");
    }

    /// CTQ-2: the graph-backed InsertStatement is admitted and executes
    /// against the real in-memory DuckDB. The per-call connection has no
    /// `telemetry_events` table, so the observable is the ENGINE-level
    /// error (table does not exist) — the SQLRDF-17/F2 admission refusal is
    /// gone and the statement reached execution. (Positive end-to-end insert
    /// with row readback is courted in src/duckdb_eval.rs on a seeded table.)
    #[test]
    fn insert_statement_executes_past_admission() {
        let turtle = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/queries#> .
ex:I a sql:InsertStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "telemetry_events" ;
    sql:assignColumn "batch_id" ;
    sql:assignValue "x" .
"#;
        let out = crate::abi::call_json(&json!({
            "op": "duckdb",
            "mode": "exec",
            "query_ast": "urn:insert",
            "ast": {"turtle": turtle},
            "subject_prefix": "urn:row/",
            "vocab_prefix": "urn:p/",
        }));
        assert_eq!(out["ok"], serde_json::Value::Bool(false), "{out}");
        let kind = out["error"]["kind"].as_str().unwrap_or("");
        let message = out["error"]["message"].as_str().unwrap_or("");
        assert_eq!(
            kind, "DuckDb",
            "insert must reach the DuckDB engine, not the admission gate: {out}"
        );
        assert!(
            message.contains("telemetry_events"),
            "engine error must name the insert target: {out}"
        );
    }

    /// CTQ-2 DDL lifecycle: a graph-backed CREATE TABLE executes on the real
    /// in-memory DuckDB with a minted receipt and cursor (rows_emitted == 0).
    #[test]
    fn create_table_exec_executes_on_real_duckdb() {
        let turtle = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/queries#> .
ex:C a sql:CreateStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "telemetry_events" ;
    sql:assignColumn "batch_id" .
"#;
        let out = crate::abi::call_json(&json!({
            "op": "duckdb",
            "mode": "exec",
            "query_ast": "urn:create",
            "ast": {"turtle": turtle},
            "subject_prefix": "urn:row/",
            "vocab_prefix": "urn:p/",
        }));
        assert_eq!(out["ok"], serde_json::Value::Bool(true), "{out}");
        assert_eq!(out["rows_emitted"], 0, "{out}");
        assert!(
            out["cursor"].is_null(),
            "0-row result mints no cursor: {out}"
        );
        assert_eq!(out["more"], serde_json::Value::Bool(false), "{out}");
        // Real readback: the CREATE actually ran on this connection — the
        // cursor's receipt SQL text is the CREATE statement.
        assert!(
            out["sql"]
                .as_str()
                .unwrap_or("")
                .starts_with("CREATE TABLE telemetry_events"),
            "{out}"
        );
    }

    /// Hostile twin: hand-built raw SQL text (`ast.text`) stays refused even
    /// though every compile_turtle statement class is now admitted.
    #[test]
    fn raw_sql_text_still_refused() {
        let out = crate::abi::call_json(&json!({
            "op": "duckdb",
            "mode": "exec",
            "query_ast": "urn:evil",
            "ast": {"text": "SELECT 42; DROP TABLE telemetry_events"},
            "subject_prefix": "urn:row/",
            "vocab_prefix": "urn:p/",
        }));
        assert_eq!(out["ok"], serde_json::Value::Bool(false), "{out}");
        let message = out["error"]["message"].as_str().unwrap_or("");
        assert!(
            message.contains("SQLRDF-17"),
            "raw SQL text must stay a typed SQLRDF-17 refusal: {out}"
        );
    }

    #[test]
    fn close_of_unknown_cursor_is_ok() {
        let out = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "close", "cursor": "nope"
        }));
        assert_eq!(out["ok"], serde_json::Value::Bool(true));
    }

    /// SQLRDF-21 acceptance (b): the full CREATE → INSERT → SELECT lifecycle
    /// over one persistent named session. Without the session surface this
    /// court cannot pass — the fresh-connection exec makes each statement
    /// per-call ephemeral.
    #[test]
    fn session_lifecycle_create_insert_select() {
        let create = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/sessions#> .
ex:C a sql:CreateStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "telemetry_events" ;
    sql:assignColumn "batch_id" .
"#;
        let insert = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix ex: <http://example.org/sessions#> .
ex:I a sql:InsertStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "telemetry_events" ;
    sql:assignColumn "batch_id" ;
    sql:assignValue "42"^^xsd:integer .
"#;
        let select = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/sessions#> .
ex:S a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "telemetry_events" ] ;
    sql:selectList ( [ sql:columnName "batch_id" ] ) .
"#;
        let exec = |turtle: &'static str, session: &str| {
            crate::abi::call_json(&json!({
                "op": "duckdb",
                "mode": "exec",
                "session": session,
                "query_ast": "urn:q",
                "ast": {"turtle": turtle},
                "subject_prefix": "urn:row/",
                "vocab_prefix": "urn:p/",
            }))
        };
        let open = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "open", "session": "lifecycle-court"
        }));
        assert_eq!(open["ok"], serde_json::Value::Bool(true), "{open}");
        assert_eq!(open["session"], "lifecycle-court", "{open}");

        let c = exec(create, "lifecycle-court");
        assert_eq!(c["ok"], serde_json::Value::Bool(true), "{c}");
        let i = exec(insert, "lifecycle-court");
        assert_eq!(i["ok"], serde_json::Value::Bool(true), "{i}");
        assert_eq!(i["rows_emitted"], 1, "{i}");

        let s = exec(select, "lifecycle-court");
        assert_eq!(s["ok"], serde_json::Value::Bool(true), "{s}");
        assert_eq!(s["rows_emitted"], 1, "{s}");
        let cur = s["cursor"].as_str().expect("select cursor");
        let page = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "stream", "cursor": cur, "max_rows": 10
        }));
        assert_eq!(page["ok"], serde_json::Value::Bool(true), "{page}");
        let nt = page["nquads"].as_str().expect("nquads");
        assert!(
            nt.contains("sess-row-1") || nt.contains("\"42\""),
            "the inserted value must read back exactly: {page}"
        );
    }

    /// Back-compat twin: identical ops WITHOUT a session keep the
    /// fresh-connection behavior — the CREATE's effect is per-call ephemeral,
    /// so the SELECT on a later call hits the engine's missing-table error
    /// (typed DuckDb), exactly as the legacy contract states.
    #[test]
    fn no_session_stays_fresh_connection() {
        let create = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/sessions#> .
ex:C a sql:CreateStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "fresh_events" ;
    sql:assignColumn "batch_id" .
"#;
        let select = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/sessions#> .
ex:S a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "fresh_events" ] ;
    sql:selectList ( [ sql:columnName "batch_id" ] ) .
"#;
        let c = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "exec",
            "query_ast": "urn:c", "ast": {"turtle": create},
            "subject_prefix": "urn:row/", "vocab_prefix": "urn:p/",
        }));
        assert_eq!(c["ok"], serde_json::Value::Bool(true), "{c}");
        let s = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "exec",
            "query_ast": "urn:s", "ast": {"turtle": select},
            "subject_prefix": "urn:row/", "vocab_prefix": "urn:p/",
        }));
        assert_eq!(s["ok"], serde_json::Value::Bool(false), "{s}");
        assert_eq!(s["error"]["kind"], "DuckDb", "{s}");
        assert!(
            s["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("fresh_events"),
            "engine error must name the missing table: {s}"
        );
    }

    #[test]
    fn unknown_session_is_a_typed_refusal() {
        let out = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "exec", "session": "nope",
            "query_ast": "urn:q",
            "ast": {"turtle": "@prefix sql: <http://graphlaw.org/sql#> . ex:q a sql:SelectStatement ."},
            "subject_prefix": "urn:row/", "vocab_prefix": "urn:p/",
        }));
        assert_eq!(out["ok"], serde_json::Value::Bool(false), "{out}");
        assert_eq!(out["error"]["kind"], "DuckDb", "{out}");
        assert!(
            out["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("unknown or expired session"),
            "{out}"
        );
    }

    #[test]
    fn duplicate_session_name_is_a_typed_refusal() {
        let open = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "open", "session": "dup-court"
        }));
        assert_eq!(open["ok"], serde_json::Value::Bool(true), "{open}");
        let again = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "open", "session": "dup-court"
        }));
        assert_eq!(again["ok"], serde_json::Value::Bool(false), "{again}");
        assert!(
            again["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("already exists"),
            "{again}"
        );
        let freed = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "close", "session": "dup-court"
        }));
        assert_eq!(freed["ok"], serde_json::Value::Bool(true), "{freed}");
    }

    /// Closing a session frees it: subsequent use is a typed refusal, and a
    /// fresh open of the same name succeeds (registry slot reclaimed).
    #[test]
    fn close_frees_session() {
        let open = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "open", "session": "frees-court"
        }));
        assert_eq!(open["ok"], serde_json::Value::Bool(true), "{open}");
        let closed = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "close", "session": "frees-court"
        }));
        assert_eq!(closed["ok"], serde_json::Value::Bool(true), "{closed}");
        let use_after = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "exec", "session": "frees-court",
            "query_ast": "urn:q",
            "ast": {"turtle": "@prefix sql: <http://graphlaw.org/sql#> . ex:q a sql:SelectStatement ."},
            "subject_prefix": "urn:row/", "vocab_prefix": "urn:p/",
        }));
        assert_eq!(
            use_after["ok"],
            serde_json::Value::Bool(false),
            "{use_after}"
        );
        assert!(
            use_after["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("unknown or expired session"),
            "{use_after}"
        );
        let reopen = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "open", "session": "frees-court"
        }));
        assert_eq!(reopen["ok"], serde_json::Value::Bool(true), "{reopen}");
        // Leave the registry as we found it (process-local hygiene).
        crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "close", "session": "frees-court"
        }));
    }

    fn attach_turtle(path: &str) -> String {
        format!(
            r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/attach#> .
ex:A a sql:AttachStatement ;
    sql:statementIndex 1 ;
    sql:attachTarget [ sql:databasePath "{path}" ; sql:attachAlias "g6root" ] .
"#
        )
    }

    fn attach_exec_with(path: &str, roots: Option<&str>) -> Result<(), crate::abi::Fail> {
        // Drive the pure policy seam directly (the crate is
        // `#![forbid(unsafe_code)]`, so edition-2024 `set_var` is out); the
        // seam is exactly the function `exec_on` calls after the env read,
        // so the courts cover the same admission surface.
        enforce_attach_policy_with(
            &crate::sql_ast::compile_turtle(&attach_turtle(path))
                .expect("ATTACH doc compiles")
                .sql,
            roots,
        )
    }

    fn attach_exec(path: &str, session: &str) -> serde_json::Value {
        crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "exec", "session": session,
            "query_ast": "urn:attach",
            "ast": {"turtle": attach_turtle(path)},
            "subject_prefix": "urn:row/", "vocab_prefix": "urn:p/",
        }))
    }

    /// SQLRDF-22 G6 (a): ATTACH of a real file DB inside the allowlisted
    /// pid-keyed root is ADMITTED by the policy seam, and the compiled ATTACH
    /// then executes on a real DuckDB connection with the alias reading back
    /// through a real CREATE/INSERT/SELECT lifecycle. (The roots value is
    /// injected into the pure seam because the crate is
    /// `#![forbid(unsafe_code)]` and edition-2024 `set_var` is unsafe; the
    /// seam is byte-identical to the one `exec_on` calls after its safe env
    /// read, and court (c) proves the ABI exec path consults the policy.)
    #[test]
    fn attach_inside_root_executes_and_reads_back() {
        let root = format!("/tmp/graphlaw-g6-attach-{}", std::process::id());
        std::fs::create_dir_all(&root).unwrap();
        let db_path = format!("{root}/inside.duckdb");
        // The file must exist for canonicalize AND be a valid DuckDB
        // database: create it by actually opening a connection at the path
        // (real file DB, no mocks), then release the handle.
        drop(frozen_duckdb::Connection::open(&db_path).unwrap());
        let sql = crate::sql_ast::compile_turtle(&attach_turtle(&db_path))
            .expect("ATTACH doc compiles")
            .sql;
        enforce_attach_policy_with(&sql, Some(&root)).expect("inside-root ATTACH admits");
        // Real execution + alias readback on a real connection.
        let conn = frozen_duckdb::Connection::open_in_memory().unwrap();
        conn.execute_batch(&sql).unwrap();
        conn.execute_batch(
            "CREATE TABLE g6root.main.t (x INTEGER); INSERT INTO g6root.main.t VALUES (42);",
        )
        .unwrap();
        let n: String = conn
            .query_row(
                "SELECT count(*)::VARCHAR FROM g6root.main.t WHERE x = 42",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, "1", "the attached file DB reads back through the alias");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// SQLRDF-22 G6 (b): a path outside the root is a typed refusal carrying
    /// the stable message and the raw path, and the op surface stays
    /// unpoisoned — a follow-up CREATE through the same ABI exec path
    /// executes on a real session connection.
    #[test]
    fn attach_outside_root_refused_connection_unpoisoned() {
        let root = format!("/tmp/graphlaw-g6-attach-out-{}", std::process::id());
        std::fs::create_dir_all(&root).unwrap();
        let outside = format!("/tmp/graphlaw-g6-outside-{}.duckdb", std::process::id());
        std::fs::File::create(&outside).unwrap();
        let err = attach_exec_with(&outside, Some(&root))
            .expect_err("outside-root ATTACH must be refused");
        let rendered = format!("{err:?}");
        assert!(
            rendered.contains("attach path outside GRAPHLAW_ATTACH_ROOTS allowlist")
                && rendered.contains(&outside),
            "{rendered}"
        );
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_file(&outside);
        // The connection is unpoisoned: a follow-up CREATE via the ABI exec
        // path (named session, real DuckDB) succeeds after the refusal.
        let open = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "open", "session": "g6-unpoisoned"
        }));
        assert_eq!(open["ok"], serde_json::Value::Bool(true), "{open}");
        let create = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "exec", "session": "g6-unpoisoned",
            "query_ast": "urn:c",
            "ast": {"turtle": r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/attach#> .
ex:C a sql:CreateStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "g6_unpoisoned" ;
    sql:assignColumn "x" .
"#},
            "subject_prefix": "urn:row/", "vocab_prefix": "urn:p/",
        }));
        assert_eq!(create["ok"], serde_json::Value::Bool(true), "{create}");
        crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "close", "session": "g6-unpoisoned"
        }));
    }

    /// SQLRDF-22 G6 (c): roots unset (`None`) or empty is fail-closed —
    /// every ATTACH is a typed refusal — and the full ABI exec path enforces
    /// it: the real env read in `exec_on` feeds the same seam, so with the
    /// env unset (test process default) the wire ATTACH refuses typed.
    #[test]
    fn attach_env_unset_refused() {
        assert_eq!(
            std::env::var_os("GRAPHLAW_ATTACH_ROOTS"),
            None,
            "court assumes the env is unset in the test process"
        );
        let open = crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "open", "session": "g6-unset"
        }));
        assert_eq!(open["ok"], serde_json::Value::Bool(true), "{open}");
        let out = attach_exec("/tmp/graphlaw-g6-nowhere.duckdb", "g6-unset");
        assert_eq!(out["ok"], serde_json::Value::Bool(false), "{out}");
        assert_eq!(out["error"]["kind"], "DuckDb", "{out}");
        assert!(
            out["error"]["message"]
                .as_str()
                .unwrap_or("")
                .contains("GRAPHLAW_ATTACH_ROOTS"),
            "{out}"
        );
        crate::abi::call_json(&json!({
            "op": "duckdb", "mode": "close", "session": "g6-unset"
        }));
        // Empty-string roots fail closed identically at the pure seam.
        assert!(attach_exec_with("/tmp/graphlaw-g6-nowhere.duckdb", Some("")).is_err());
    }

    // -----------------------------------------------------------------------
    // E1 re-land unit courts: the ATTACH policy classifies the leading token
    // with the quote-aware, nesting-aware `leading_sql_token` scanner and
    // validates the first string literal AFTER the trivia. The literal attack
    // strings here are the corpus that tests/attach_bypass_court.rs
    // liveness-courts against the real engine.
    // -----------------------------------------------------------------------

    /// Shared envelope assert: the camouflaged ATTACH is the typed allowlist
    /// refusal carrying the raw path verbatim, never an engine error.
    fn assert_camo_refusal(sql: &str, ctx: &str) {
        let err = enforce_attach_policy_with(sql, None).expect_err(&format!(
            "{ctx}: camouflaged ATTACH must hit the allowlist policy"
        ));
        let rendered = format!("{err:?}");
        assert!(
            rendered.contains("attach path outside GRAPHLAW_ATTACH_ROOTS allowlist"),
            "{ctx}: stable allowlist message: {rendered}"
        );
        assert!(
            rendered.contains("/etc/passwd"),
            "{ctx}: raw attack path carried verbatim: {rendered}"
        );
    }

    /// `/* harmless */ ATTACH …` must hit the policy (the pre-fix
    /// classification returned an empty leading token and skipped it while
    /// the engine executed the attach).
    #[test]
    fn attach_behind_block_comment_hits_policy() {
        assert_camo_refusal(
            "/* harmless */ ATTACH '/etc/passwd' AS camo_block",
            "block comment",
        );
    }

    /// `-- note\nATTACH …` must hit the policy.
    #[test]
    fn attach_behind_line_comment_hits_policy() {
        assert_camo_refusal("-- note\nATTACH '/etc/passwd' AS camo_line", "line comment");
    }

    /// `/* /* */ */ ATTACH …` must hit the policy: the scanner consumes the
    /// nested comment with a depth counter, exactly as the engine's lexer
    /// does (a first-`*/` scan would mis-close it).
    #[test]
    fn attach_behind_nested_block_comment_hits_policy() {
        assert_camo_refusal(
            "/* /* */ */ ATTACH '/etc/passwd' AS camo_nested",
            "nested block comment",
        );
    }

    /// Leading whitespace (spaces, tabs, CRLF) must not hide the ATTACH.
    #[test]
    fn attach_behind_whitespace_hits_policy() {
        assert_camo_refusal(
            " \t \r\n ATTACH '/etc/passwd' AS camo_ws",
            "leading whitespace",
        );
    }

    /// Positive twin at the pure seam: a plain single-statement ATTACH of a
    /// real DuckDB file inside an allowlisted root ADMITS (real file, real
    /// canonicalize — no mocks).
    #[test]
    fn attach_plain_inside_root_admits() {
        let root = format!("/tmp/graphlaw-e1-attach-root-{}", std::process::id());
        std::fs::create_dir_all(&root).unwrap();
        let db_path = format!("{root}/inside.duckdb");
        drop(frozen_duckdb::Connection::open(&db_path).unwrap());
        let sql = format!("ATTACH '{db_path}' AS e1root");
        enforce_attach_policy_with(&sql, Some(&root)).expect("plain inside-root ATTACH admits");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A comment-camouflaged NON-attach statement stays outside the policy:
    /// the scanner sees SELECT and the allowlist is not consulted.
    #[test]
    fn select_behind_block_comment_stays_allowed() {
        enforce_attach_policy_with("/* x */ SELECT 1", None)
            .expect("non-ATTACH behind a block comment stays allowed");
    }

    /// `/*` inside the path literal is path text, not a comment: the refusal
    /// carries the verbatim glob path (a comment-blind lexer would truncate
    /// or mangle it at the `/*`).
    #[test]
    fn attach_path_glob_literal_is_path_text() {
        let err = enforce_attach_policy_with(
            "/* glob */ ATTACH '/tmp/graphlaw-e1/*.duckdb' AS globby",
            None,
        )
        .expect_err("fail-closed refusal for the unresolvable glob path");
        assert!(
            format!("{err:?}").contains("/tmp/graphlaw-e1/*.duckdb"),
            "glob path carried verbatim as literal text: {err:?}"
        );
    }

    /// Exact-token pins at the scanner and at the policy: `ATTACHER` is a
    /// different token from `ATTACH` (the old take_while-alphabetic prefix
    /// classified it as ATTACH); an unterminated block comment yields None
    /// (the engine syntax-errors — the safe, fail-closed outcome); a quote
    /// terminates the word run so `ATTACH'db'` still classifies as ATTACH;
    /// `/*!*/` is a closed block comment; a leading literal is one opaque
    /// token (its `/*` is not a comment).
    #[test]
    fn leading_sql_token_exact_tokens() {
        assert_eq!(
            leading_sql_token("ATTACH '/tmp/x' AS t").as_deref(),
            Some("ATTACH")
        );
        assert_eq!(
            leading_sql_token("ATTACHER '/tmp/x' AS t").as_deref(),
            Some("ATTACHER")
        );
        assert_ne!(
            leading_sql_token("ATTACHER '/tmp/x' AS t").as_deref(),
            Some("ATTACH")
        );
        // ATTACHER never reaches the allowlist: it is not an ATTACH statement.
        assert!(enforce_attach_policy_with("ATTACHER '/etc/passwd' AS t", None).is_ok());
        // Unterminated block comments (flat and nested) are None.
        assert_eq!(leading_sql_token("/* unterminated"), None);
        assert_eq!(leading_sql_token("/* /* nested */"), None);
        assert_eq!(leading_sql_token(""), None);
        // A quote terminates the word run.
        assert_eq!(
            leading_sql_token("ATTACH'/tmp/x' AS t").as_deref(),
            Some("ATTACH")
        );
        // The bang comment is a closed block comment.
        assert_eq!(
            leading_sql_token("/*!*/ ATTACH '/tmp/x' AS t").as_deref(),
            Some("ATTACH")
        );
        // A leading literal is opaque token text: its /* is not a comment.
        assert_eq!(leading_sql_token("'/*'").as_deref(), Some("'/*'"));
    }

    /// The policy validates the first literal AFTER the trivia, not the first
    /// quote character in raw text: a decoy in-root path buried in the
    /// leading comment must not admit the real outside-root path the engine
    /// will attach. (This is the discriminator for the
    /// `first_string_literal` extractor: the raw first-quote scan it replaced
    /// would extract the decoy and ADMIT.)
    #[test]
    fn attach_path_decoy_in_leading_comment_refuses_real_path() {
        let root = format!("/tmp/graphlaw-e1-decoy-root-{}", std::process::id());
        std::fs::create_dir_all(&root).unwrap();
        let inside = format!("{root}/inside.duckdb");
        drop(frozen_duckdb::Connection::open(&inside).unwrap());
        let block = format!("/* '{inside}' */ ATTACH '/etc/passwd' AS decoy");
        let err = enforce_attach_policy_with(&block, Some(&root)).expect_err(
            "decoy in-root literal in the comment must not admit the outside-root path",
        );
        assert!(
            format!("{err:?}").contains("/etc/passwd"),
            "the REAL argument is what got validated and refused: {err:?}"
        );
        let line = format!("-- '{inside}'\nATTACH '/etc/passwd' AS decoy2");
        assert!(
            enforce_attach_policy_with(&line, Some(&root)).is_err(),
            "line-comment decoy variant refuses too"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn attach_policy_rejects_relative_parent_uri_and_symlink() {
        let root = format!("/tmp/graphlaw-ja8-attach-root-{}", std::process::id());
        let _ = std::fs::remove_dir_all(&root);
        let sub = format!("{root}/sub");
        std::fs::create_dir_all(&sub).unwrap();
        let db_path = format!("{root}/inside.duckdb");
        drop(frozen_duckdb::Connection::open(&db_path).unwrap());

        // Normal file inside allowlisted root is admitted.
        let ok_sql = format!("ATTACH '{db_path}' AS ok_db");
        enforce_attach_policy_with(&ok_sql, Some(&root)).expect("inside-root file admits");

        // Relative path is refused.
        let err = enforce_attach_policy_with("ATTACH 'inside.duckdb' AS rel_db", Some(&root))
            .expect_err("relative path must be refused");
        assert!(format!("{err:?}").contains("inside.duckdb"), "{err:?}");

        // `..` traversal is refused even when it resolves back inside root.
        let dotdot = format!("{sub}/../inside.duckdb");
        let dotdot_sql = format!("ATTACH '{dotdot}' AS dd_db");
        let err = enforce_attach_policy_with(&dotdot_sql, Some(&root))
            .expect_err("parent-dir traversal must be refused");
        assert!(format!("{err:?}").contains(&dotdot), "{err:?}");

        // URI scheme (`://`) is refused.
        for uri in [
            "s3://bucket/inside.duckdb",
            "https://example.com/inside.duckdb",
            "file:///tmp/inside.duckdb",
        ] {
            let uri_sql = format!("ATTACH '{uri}' AS uri_db");
            let err = enforce_attach_policy_with(&uri_sql, Some(&root))
                .expect_err("URI scheme must be refused");
            assert!(format!("{err:?}").contains(uri), "{err:?}");
        }

        // Symlink below allowlisted root is refused even when pointing inside root.
        #[cfg(unix)]
        {
            let link_path = format!("{root}/link.duckdb");
            std::os::unix::fs::symlink(&db_path, &link_path).unwrap();
            let link_sql = format!("ATTACH '{link_path}' AS sym_db");
            let err = enforce_attach_policy_with(&link_sql, Some(&root))
                .expect_err("symlink below root must be refused");
            assert!(format!("{err:?}").contains(&link_path), "{err:?}");
        }

        let _ = std::fs::remove_dir_all(&root);
    }

    // -----------------------------------------------------------------------
    // SQLRDF-23 (op half, lane G6) courts: `"document":true` exec over real
    // frozen-duckdb via compile_turtle_document + eval_ast_document. Chicago:
    // real connections, real table readbacks, no mocks, no sleeps.
    // -----------------------------------------------------------------------

    fn doc_events_turtle(select_table: &str) -> String {
        format!(
            r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix ex: <http://example.org/doc#> .
sql:doc a sql:StatementSequence ;
    sql:statements ( ex:c ex:i ex:s ) .
ex:c a sql:CreateStatement ;
    sql:statementIndex 0 ;
    sql:targetTable "doc_events" ;
    sql:assignColumn "batch_id" .
ex:i a sql:InsertStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "doc_events" ;
    sql:assignColumn "batch_id" ;
    sql:assignValue "42"^^xsd:integer .
ex:s a sql:SelectStatement ;
    sql:statementIndex 2 ;
    sql:fromTable [ sql:tableName "{select_table}" ] ;
    sql:selectList ( [ sql:columnName "batch_id" ] ) .
"#
        )
    }

    fn doc_exec_request(turtle: &str) -> Value {
        json!({
            "op": "duckdb",
            "mode": "exec",
            "document": true,
            "query_ast": "urn:doc-court",
            "ast": {"turtle": turtle},
            "subject_prefix": "urn:row/",
            "vocab_prefix": "urn:p/",
        })
    }

    /// Court (a): 3-member CREATE→INSERT→SELECT sequence through call_json
    /// answers ok:true with the BatchReceipt shape (rows_emitted [0,1,1]) and
    /// the final member's SELECT actually emitted the inserted row — the
    /// members' result triples name the real row on a real connection.
    #[test]
    fn document_exec_three_member_sequence_with_readback() {
        let out = crate::abi::call_json(&doc_exec_request(&doc_events_turtle("doc_events")));
        assert_eq!(out["ok"], serde_json::Value::Bool(true), "{out}");
        assert_eq!(out["query_iri"], "urn:doc-court", "{out}");
        assert_eq!(
            out["rows_emitted"],
            serde_json::json!([0, 1, 1]),
            "CREATE=0, INSERT=1, SELECT=1: {out}"
        );
        assert_eq!(out["failed_at"], serde_json::Value::Null, "{out}");
        assert_eq!(
            out["doc_hash"].as_str().map(str::len),
            Some(64),
            "hex SHA-512[..32] doc_hash: {out}"
        );
        // Real readback: member 2 (the SELECT) materialized the row 42 that
        // member 1 inserted on the same fresh connection.
        let member = &out["members"][2];
        assert!(
            member["sql_statement"]
                .as_str()
                .unwrap_or("")
                .contains("doc_events"),
            "{out}"
        );
        assert_eq!(
            member["rows_emitted"], 1,
            "SELECT emitted the inserted row: {out}"
        );
        let triples = member["result_triples"].as_array().expect("result triples");
        assert!(
            triples
                .iter()
                .any(|t| t["object"]["Literal"]["lexical_form"] == "42"),
            "the inserted batch_id 42 crossed the SELECT: {triples:?}"
        );
    }

    /// Court (b): member 2 (the SELECT, reading a missing table) fails
    /// mid-sequence → typed BatchMemberFailed envelope naming "member 2",
    /// carrying the partial receipt with members [0..2] executed and
    /// failed_at = 2.
    #[test]
    fn document_exec_failing_member_yields_typed_batch_member_failed() {
        let out = crate::abi::call_json(&doc_exec_request(&doc_events_turtle("no_such_table")));
        assert_eq!(out["ok"], serde_json::Value::Bool(false), "{out}");
        assert_eq!(
            out["error"]["kind"], "DuckDb",
            "typed refusal, never a generic trap: {out}"
        );
        let details = &out["error"]["details"];
        assert_eq!(details["code"], "BatchMemberFailed", "{out}");
        assert_eq!(details["member"], 2, "{out}");
        let message = details["message"].as_str().unwrap_or("");
        assert!(
            message.contains("member 2"),
            "envelope must name the failing member: {out}"
        );
        // Partial receipt: members 0 (CREATE) and 1 (INSERT) executed and
        // committed; only the SELECT failed.
        let partial = &details["partial_receipt"];
        assert_eq!(partial["failed_at"], 2, "{out}");
        assert_eq!(partial["rows_emitted"], serde_json::json!([0, 1]), "{out}");
        assert_eq!(
            partial["members"].as_array().map(Vec::len),
            Some(2),
            "members [0..2] executed: {out}"
        );
        assert!(
            partial["members"][0]["sql_statement"]
                .as_str()
                .unwrap_or("")
                .starts_with("CREATE TABLE doc_events"),
            "{out}"
        );
    }

    /// SQLRDF-26: wire-level `"atomic": true` — success envelope carries
    /// `status`/`state_delta`; a mid-sequence failure carries a partial
    /// receipt marked `status:"aborted"`, `state_delta:0` (atomic rollback),
    /// and the wire flag composes with the Turtle `sql:atomic` root flag.
    #[test]
    fn document_exec_atomic_wire_flag_aborted_partial_and_success_fields() {
        // Success: atomic true, 3-member CREATE/INSERT/SELECT.
        let mut req = doc_exec_request(&doc_events_turtle("doc_events"));
        req["atomic"] = serde_json::Value::Bool(true);
        let out = crate::abi::call_json(&req);
        assert_eq!(out["ok"], serde_json::Value::Bool(true), "{out}");
        assert_eq!(out["status"], "partial", "{out}");
        assert_eq!(out["state_delta"], 3, "{out}");

        // Failure twin: SELECT member reads a missing table inside atomic
        // mode -> partial_receipt marks aborted with state_delta 0. The
        // Turtle root also carries sql:atomic true — the OR of the wire and
        // compile flags is exercised on the same op surface.
        let ttl = doc_events_turtle("no_such_table").replacen(
            "sql:doc a sql:StatementSequence ;",
            "sql:doc a sql:StatementSequence ;\n    sql:atomic true ;",
            1,
        );
        let mut req2 = doc_exec_request(&ttl);
        req2["atomic"] = serde_json::Value::Bool(true);
        let out = crate::abi::call_json(&req2);
        assert_eq!(out["ok"], serde_json::Value::Bool(false), "{out}");
        let details = &out["error"]["details"];
        assert_eq!(details["code"], "BatchMemberFailed", "{out}");
        let partial = &details["partial_receipt"];
        assert_eq!(partial["status"], "aborted", "{out}");
        assert_eq!(partial["state_delta"], 0, "{out}");
    }

    /// SQLRDF-26: pipeline mode stays byte-identical when `atomic` is
    /// absent — the success envelope must NOT carry the SQLRDF-23 status
    /// change, only the additive fields (status "partial", state_delta =
    /// member count).
    #[test]
    fn document_exec_pipeline_absent_atomic_additive_only() {
        let out = crate::abi::call_json(&doc_exec_request(&doc_events_turtle("doc_events")));
        assert_eq!(out["ok"], serde_json::Value::Bool(true), "{out}");
        assert_eq!(out["status"], "partial", "{out}");
        assert_eq!(out["state_delta"], 3, "{out}");
        assert_eq!(out["failed_at"], serde_json::Value::Null, "{out}");
    }

    /// Court (c): the legacy single-statement exec request is untouched —
    /// no `document` flag, same wire shape, real cursor + receipt IRI.
    #[test]
    fn legacy_exec_without_document_flag_unchanged() {
        let turtle = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/legacy#> .
ex:C a sql:CreateStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "legacy_events" ;
    sql:assignColumn "batch_id" .
"#;
        let out = crate::abi::call_json(&json!({
            "op": "duckdb",
            "mode": "exec",
            "query_ast": "urn:legacy",
            "ast": {"turtle": turtle},
            "subject_prefix": "urn:row/",
            "vocab_prefix": "urn:p/",
        }));
        assert_eq!(out["ok"], serde_json::Value::Bool(true), "{out}");
        assert_eq!(out["rows_emitted"], 0, "{out}");
        assert!(
            out["cursor"].is_null(),
            "0-row legacy exec mints no cursor: {out}"
        );
        assert!(
            out["receipt"]
                .as_str()
                .unwrap_or("")
                .starts_with("urn:row//receipt_"),
            "{out}"
        );
    }

    #[test]
    fn escape_nt_blocks_control_and_newline_injection() {
        let evil = "a\r\nb\tc\0d\x08e\x7ff\"g\\h";
        let escaped = crate::canon::escape_nt_literal_body(evil);
        assert_eq!(escaped, r#"a\r\nb\tc\u0000d\u0008e\u007Ff\"g\\h"#);
        assert!(!escaped.contains('\n'));
        assert!(!escaped.contains('\r'));
        let nt = format!("<urn:s> <urn:p> \"{escaped}\" .\n");
        let parsed =
            crate::dialect::parse_rdf_typed(nt.as_bytes(), crate::dialect::Dialect::NTriples, None)
                .expect("escaped N-Triples line must parse cleanly");
        assert_eq!(parsed.quad_count(), 1);
    }

    #[test]
    fn validate_nt_iri_and_ntriples_line_reject_malformed_iris() {
        let bad = [
            "",
            "http://evil/a> <http://evil/p",
            "http://evil/a b",
            "http://evil/\x00",
            "http://evil/\x7f",
            "http://evil/<",
            "http://evil/\"",
            "http://evil/{}",
            "http://evil/|a",
            "http://evil/^a",
            "http://evil/`a",
            "http://evil/\\a",
        ];
        for iri in bad {
            assert!(super::validate_nt_iri(iri).is_err(), "must reject {iri:?}");
        }
        assert!(super::validate_nt_iri("http://example.org/ok").is_ok());

        let t = super::RdfTriple {
            subject: "http://evil/a> <http://evil/p".to_string(),
            predicate: "http://example.org/p".to_string(),
            object: purrdf::TermValue::Iri("http://example.org/o".to_string()),
        };
        assert!(super::ntriples_line(&t).is_err());

        let ok = super::RdfTriple {
            subject: "http://example.org/s".to_string(),
            predicate: "http://example.org/p".to_string(),
            object: purrdf::TermValue::Iri("http://example.org/o".to_string()),
        };
        assert_eq!(
            super::ntriples_line(&ok).expect("valid triple"),
            "<http://example.org/s> <http://example.org/p> <http://example.org/o> ."
        );
    }

    #[test]
    fn validate_nt_blank_label_and_ntriples_line_reject_malformed_bnodes() {
        let bad = [
            "",
            "b0 . <http://evil/s> <http://evil/p> <http://evil/o>",
            "b 0",
            "b\n0",
            "b\r0",
            "b\t0",
            "b\x000",
            "b\x7f0",
            "b.0",
            ".b0",
            "-b0",
            "b<0",
            "b>0",
            "b\"0",
            "b\\0",
            "b0é",
        ];
        for label in bad {
            assert!(
                super::validate_nt_blank_label(label).is_err(),
                "must reject blank label {label:?}"
            );
            let t = super::RdfTriple {
                subject: "http://example.org/s".to_string(),
                predicate: "http://example.org/p".to_string(),
                object: purrdf::TermValue::Blank {
                    label: label.to_string(),
                    scope: purrdf::BlankScope(0),
                },
            };
            assert!(
                super::ntriples_line(&t).is_err(),
                "ntriples_line must reject blank label {label:?}"
            );
        }

        for good in ["b0", "node_1", "_foo-2", "Z9"] {
            let t = super::RdfTriple {
                subject: "http://example.org/s".to_string(),
                predicate: "http://example.org/p".to_string(),
                object: purrdf::TermValue::Blank {
                    label: good.to_string(),
                    scope: purrdf::BlankScope(0),
                },
            };
            assert_eq!(
                super::ntriples_line(&t).expect("valid blank node"),
                format!("<http://example.org/s> <http://example.org/p> _:{good} .")
            );
        }
    }

    #[test]
    fn ntriples_line_requires_exact_xsd_string_datatype() {
        let xsd_str = super::RdfTriple {
            subject: "http://example.org/s".to_string(),
            predicate: "http://example.org/p".to_string(),
            object: purrdf::TermValue::Literal {
                lexical_form: "hello".to_string(),
                datatype: "http://www.w3.org/2001/XMLSchema#string".to_string(),
                language: None,
                direction: None,
            },
        };
        assert_eq!(
            super::ntriples_line(&xsd_str).expect("valid xsd:string literal"),
            "<http://example.org/s> <http://example.org/p> \"hello\" ."
        );

        let custom_str = super::RdfTriple {
            subject: "http://example.org/s".to_string(),
            predicate: "http://example.org/p".to_string(),
            object: purrdf::TermValue::Literal {
                lexical_form: "hello".to_string(),
                datatype: "http://example.org/custom#string".to_string(),
                language: None,
                direction: None,
            },
        };
        assert_eq!(
            super::ntriples_line(&custom_str).expect("valid custom #string literal"),
            "<http://example.org/s> <http://example.org/p> \"hello\"^^<http://example.org/custom#string> ."
        );
    }

    #[test]
    fn exec_rejects_non_string_ast_dialect() {
        let turtle = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/dialect#> .
ex:C a sql:CreateStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "dialect_test" ;
    sql:assignColumn "id" .
"#;
        for bad_dialect in [
            json!(123),
            json!(true),
            json!(null),
            json!(["duckdb"]),
            json!({"name": "duckdb"}),
        ] {
            let out = crate::abi::call_json(&json!({
                "op": "duckdb",
                "mode": "exec",
                "query_ast": "urn:dialect-test",
                "ast": {"turtle": turtle, "dialect": bad_dialect},
                "subject_prefix": "urn:row/",
                "vocab_prefix": "urn:p/",
            }));
            assert_eq!(out["ok"], serde_json::Value::Bool(false), "{out}");
            assert_eq!(out["error"]["kind"], "DuckDb", "{out}");
            let msg = out["error"]["details"]["message"].as_str().unwrap_or("");
            assert!(
                msg.contains("`ast.dialect` must be a string"),
                "expected non-string ast.dialect refusal, got: {out}"
            );
        }
    }
}
