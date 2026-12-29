//! Knowledge hooks (`kh:`): RDF-described, SPARQL-driven derivation rules.
//!
//! A hook pack is ordinary RDF (see `packs/self-monitoring-pack/hook.ttl`):
//!
//! ```turtle
//! smon:h a kh:Hook ; kh:name "..." ; kh:kind "sparql" ;
//!     kh:query "SELECT ..." ;              # trigger
//!     kh:effect "emit-delta" ;
//!     kh:action smon:a ; kh:priority 1 .
//! smon:a a kh:Action ;
//!     kh:handler <http://seanchatmangpt.github.io/graphlaw/handler#sparql-construct> ;
//!     kh:query "CONSTRUCT ... WHERE ..." .
//! ```
//!
//! GraphLaw owns only the orchestration; every query is parsed and executed by
//! PurRDF's SPARQL engine, and the pack itself is read by querying it.
//!
//! Effect vocabulary. `kh:effect "emit-delta"` merges the action's CONSTRUCT
//! into the state; `kh:effect "refuse"` emits no delta — instead each firing
//! surfaces a [`Verdict::Refuse`] carrying the hook's `kh:reason` (default:
//! its `kh:name`) in [`Materialized::verdicts`]. A refuse hook is a named,
//! pack-declared fuse: it is surfaced as a verdict, never an error, and the
//! consumer decides what to refuse.
//!
//! Semantics. A hook fires once per *distinct solution row* of its trigger
//! `SELECT`. Firing runs the action's `CONSTRUCT` with that row's variables
//! pre-bound, and the constructed triples are merged into the state (each
//! firing mints its own blank nodes). Hooks run in ascending `kh:priority`
//! (ties by IRI) and rounds repeat until no new row appears, so the result is a
//! fixpoint. Each firing also records a deterministic marker
//! (`<urn:graphlaw:hook-firing:sha512-32> a kh:Firing ; kh:hook <hook>`) in the
//! state, so a row fires at most once *per state lineage*: materializing an
//! already-saturated state changes nothing, and blank-node minting cannot make
//! a stable pack diverge or duplicate. Unknown `kh:kind`, `kh:effect` or handler is refused
//! rather than skipped; exceeding [`MAX_ROUNDS`] or [`MAX_FIRINGS`] is refused
//! rather than truncated.

use std::collections::BTreeSet;

type TriggerRows = (Vec<String>, Vec<Vec<Option<TermValue>>>);

use purrdf::{RdfDatasetBuilder, SparqlEngine, SparqlRequest, SparqlResult, TermValue};

use crate::dialect::{Dialect, Refusal, RefusalKind, RefusalMessage};
use crate::law::LawState;
use purrdf::sparql::NativeSparqlEngine;

/// The `kh:` vocabulary namespace.
pub const KH: &str = "http://seanchatmangpt.github.io/graphlaw/kh#";
/// The only supported action handler.
pub const HANDLER_SPARQL_CONSTRUCT: &str =
    "http://seanchatmangpt.github.io/graphlaw/handler#sparql-construct";
/// Hard ceiling on fixpoint rounds.
pub const MAX_ROUNDS: usize = 64;
/// Hard ceiling on total hook firings.
pub const MAX_FIRINGS: usize = 10_000;
/// Largest dataset, in quads, a pack may grow the state to. `MAX_FIRINGS` bounds
/// how often hooks fire, not how much each CONSTRUCT adds.
pub const MAX_STATE_QUADS: usize = 1_000_000;
/// Cumulative quads visited by firings: each firing rebuilds and re-queries the
/// whole state, so cost is quadratic in firings while `MAX_FIRINGS` and
/// `MAX_STATE_QUADS` stay far from firing. Deterministic step budget (no clock).
pub const MAX_WORK_QUADS: usize = 200_000;
/// Quads a pack may add over the input state (bounds blank nodes minted: a
/// CONSTRUCT whose WHERE matches all existing rows can double the state per
/// firing, and the final RDFC-1.0 pass is super-linear on symmetric blank nodes).
pub const MAX_ADDED_QUADS: usize = 2_048;

/// What a hook firing does, from `kh:effect`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Merge the action's `CONSTRUCT` into the state (`kh:effect "emit-delta"`).
    EmitDelta,
    /// Emit no delta; surface a [`Verdict::Refuse`] instead
    /// (`kh:effect "refuse"`).
    Refuse,
}

impl Effect {
    fn parse(iri: &str, value: &str) -> Result<Self, Refusal> {
        match value {
            "emit-delta" => Ok(Effect::EmitDelta),
            "refuse" => Ok(Effect::Refuse),
            other => Err(refuse(
                RefusalKind::Unsupported,
                format!("{iri}: unsupported kh:effect {other:?}"),
            )),
        }
    }
}

/// The verdict one hook firing produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The firing merged its CONSTRUCT delta into the state.
    Fired,
    /// The firing refuses the actuation; the payload is the refuse reason
    /// (`kh:reason`, defaulting to the hook's `kh:name`).
    Refuse(String),
}

/// One hook firing's verdict, in firing order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookVerdict {
    /// IRI of the hook that fired.
    pub hook: String,
    /// Fixpoint round in which the hook fired.
    pub round: usize,
    /// The trigger row, as `(variable, term)` in projection order.
    pub row: Vec<(String, String)>,
    /// What the firing did.
    pub verdict: Verdict,
}

/// One `kh:Hook` with its resolved action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    /// IRI identifying the hook.
    pub iri: String,
    /// Human-readable hook name.
    pub name: String,
    /// Trigger `SELECT`.
    pub trigger: String,
    /// Action `CONSTRUCT`.
    pub construct: String,
    /// Firing priority; lower values fire first.
    pub priority: i64,
    /// What a firing of this hook does.
    pub effect: Effect,
    /// Refuse reason for `Effect::Refuse` hooks (`kh:reason`; `None` falls
    /// back to [`Hook::name`] in the verdict).
    pub reason: Option<String>,
}

/// A validated, priority-ordered set of hooks.
#[derive(Debug, Clone, Default)]
pub struct HookPack {
    hooks: Vec<Hook>,
}

/// One firing of one hook for one trigger row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Firing {
    /// IRI of the hook that fired.
    pub hook: String,
    /// Fixpoint round in which the hook fired.
    pub round: usize,
    /// The trigger row, as `(variable, term)` in projection order.
    pub row: Vec<(String, String)>,
    /// Quads this firing added to the state.
    pub added: usize,
}

/// The fixpoint of a pack over a state.
#[derive(Debug, Clone)]
pub struct Materialized {
    /// The state after all hooks reached fixpoint.
    pub state: LawState,
    /// Every firing, in order.
    pub firings: Vec<Firing>,
    /// One verdict per firing, in the same order as [`Materialized::firings`].
    pub verdicts: Vec<HookVerdict>,
    /// Number of rounds executed.
    pub rounds: usize,
}

fn refuse(kind: RefusalKind, message: impl Into<String>) -> Refusal {
    Refusal {
        kind,
        dialect: Some(Dialect::Sparql),
        engine: Some(crate::dialect::Engine::PurRdf),
        message: RefusalMessage::Dynamic(message.into()),
    }
}

fn select(
    state: &LawState,
    query: &str,
    subs: &[(String, TermValue)],
) -> Result<Vec<Vec<Option<TermValue>>>, Refusal> {
    match NativeSparqlEngine::new()
        .query(
            state.dataset(),
            SparqlRequest {
                query,
                base_iri: None,
                substitutions: subs,
            },
        )
        .map_err(|e| Refusal::engine(Dialect::Sparql, e))?
    {
        SparqlResult::Solutions { rows, .. } => Ok(rows),
        other => Err(refuse(
            RefusalKind::Unsupported,
            format!("expected SELECT solutions, got {other:?}"),
        )),
    }
}

fn lexical(t: &Option<TermValue>) -> Option<String> {
    match t {
        Some(TermValue::Literal { lexical_form, .. }) => Some(lexical_form.clone()),
        Some(TermValue::Iri(i)) => Some(i.clone()),
        _ => None,
    }
}

fn local_name(iri: &str) -> String {
    iri.rsplit(['#', '/']).next().unwrap_or(iri).to_string()
}

impl HookPack {
    /// Read every `kh:Hook` in `pack`. A hook that cannot be fully resolved
    /// (missing action, query, kind or effect) is refused, never dropped.
    pub fn load(pack: &LawState) -> Result<Self, Refusal> {
        let declared = select(
            pack,
            &format!("SELECT DISTINCT ?h WHERE {{ ?h a <{KH}Hook> }}"),
            &[],
        )?;
        let rows = select(
            pack,
            &format!(
                "SELECT DISTINCT ?h ?name ?kind ?q ?effect ?handler ?aq ?prio ?reason WHERE {{ \
                   ?h a <{KH}Hook> ; <{KH}kind> ?kind ; <{KH}query> ?q ; \
                      <{KH}effect> ?effect ; <{KH}action> ?act . \
                   ?act a <{KH}Action> ; <{KH}handler> ?handler ; <{KH}query> ?aq . \
                   OPTIONAL {{ ?h <{KH}name> ?name }} \
                   OPTIONAL {{ ?h <{KH}priority> ?prio }} \
                   OPTIONAL {{ ?h <{KH}reason> ?reason }} }}"
            ),
            &[],
        )?;
        let declared_iris: std::collections::BTreeSet<String> = declared
            .iter()
            .filter_map(|r| lexical(&r[0]))
            .collect();
        let mut resolved_iris = std::collections::BTreeSet::new();
        let mut hooks = Vec::new();
        for r in &rows {
            let iri = lexical(&r[0])
                .ok_or_else(|| refuse(RefusalKind::Unsupported, "kh:Hook must be an IRI"))?;
            if !resolved_iris.insert(iri.clone()) {
                return Err(refuse(
                    RefusalKind::Unsupported,
                    format!("{iri}: duplicate kh:Hook definition or multi-valued hook property"),
                ));
            }
            let kind = lexical(&r[2]).ok_or_else(|| {
                refuse(
                    RefusalKind::Unsupported,
                    format!("{iri}: kh:kind must be a literal or IRI"),
                )
            })?;
            let effect = lexical(&r[4]).ok_or_else(|| {
                refuse(
                    RefusalKind::Unsupported,
                    format!("{iri}: kh:effect must be a literal or IRI"),
                )
            })?;
            let handler = lexical(&r[5]).ok_or_else(|| {
                refuse(
                    RefusalKind::Unsupported,
                    format!("{iri}: kh:handler must be a literal or IRI"),
                )
            })?;
            if kind != "sparql" {
                return Err(refuse(
                    RefusalKind::Unsupported,
                    format!("{iri}: unsupported kh:kind {kind:?}"),
                ));
            }
            let effect = Effect::parse(&iri, &effect)?;
            if handler != HANDLER_SPARQL_CONSTRUCT {
                return Err(refuse(
                    RefusalKind::Unsupported,
                    format!("{iri}: unsupported kh:handler <{handler}>"),
                ));
            }
            let priority = match &r[7] {
                None => 0,
                Some(TermValue::Literal { lexical_form, .. }) => {
                    lexical_form.parse().map_err(|_| {
                        refuse(
                            RefusalKind::Unsupported,
                            format!("{iri}: kh:priority is not an integer"),
                        )
                    })?
                }
                Some(_) => {
                    return Err(refuse(
                        RefusalKind::Unsupported,
                        format!("{iri}: kh:priority must be an integer literal"),
                    ));
                }
            };
            let trigger = match &r[3] {
                Some(TermValue::Literal { lexical_form, .. }) => lexical_form.clone(),
                _ => {
                    return Err(refuse(
                        RefusalKind::Unsupported,
                        format!("{iri}: kh:query must be a literal"),
                    ));
                }
            };
            let construct = match &r[6] {
                Some(TermValue::Literal { lexical_form, .. }) => lexical_form.clone(),
                _ => {
                    return Err(refuse(
                        RefusalKind::Unsupported,
                        format!("{iri}: kh:action kh:query must be a literal"),
                    ));
                }
            };
            hooks.push(Hook {
                name: lexical(&r[1]).unwrap_or_else(|| local_name(&iri)),
                iri,
                trigger,
                construct,
                priority,
                effect,
                reason: lexical(&r[8]),
            });
        }
        if resolved_iris != declared_iris {
            return Err(refuse(
                RefusalKind::Unsupported,
                format!(
                    "{} kh:Hook(s) declared but {} fully resolved (each needs kh:kind, kh:query, kh:effect and a kh:Action with kh:handler and kh:query)",
                    declared.len(),
                    resolved_iris.len()
                ),
            ));
        }
        hooks.sort_by(|a, b| (a.priority, &a.iri).cmp(&(b.priority, &b.iri)));
        // Reject queries PurRDF cannot parse now, not at first firing.
        for h in &hooks {
            let parser = purrdf::sparql::SparqlParser::new();
            parser.parse_query(&h.trigger).map_err(|e| {
                Refusal::engine(Dialect::Sparql, format!("{}: trigger: {e:?}", h.iri))
            })?;
            parser.parse_query(&h.construct).map_err(|e| {
                Refusal::engine(Dialect::Sparql, format!("{}: action: {e:?}", h.iri))
            })?;
        }
        Ok(HookPack { hooks })
    }

    /// The hooks of this pack, in priority order.
    pub fn hooks(&self) -> &[Hook] {
        &self.hooks
    }

    /// Run the pack to a fixpoint over `state`.
    pub fn materialize(&self, state: &LawState) -> Result<Materialized, Refusal> {
        // Intermediate states stay raw datasets: `LawState::from_dataset` runs RDFC-1.0
        // canonicalization, which is super-linear on many symmetric blank nodes and
        // was being paid once per firing. Canonicalize once, at the end.
        let mut current = state.dataset().clone();
        let mut fired: BTreeSet<String> = select(
            state,
            &format!("SELECT ?f WHERE {{ ?f a <{KH}Firing> }}"),
            &[],
        )?
        .iter()
        .filter_map(|r| lexical(&r[0]))
        .collect();
        let mut firings = Vec::new();
        let mut verdicts: Vec<HookVerdict> = Vec::new();
        let mut work: usize = 0;
        for round in 1..=MAX_ROUNDS {
            let mut progressed = false;
            for hook in &self.hooks {
                // Charge the trigger SELECT scan to the work budget (conservative:
                // one full pass over the current state per evaluation).
                work = work.saturating_add(current.quad_count());
                if work > MAX_WORK_QUADS {
                    return Err(refuse(
                        RefusalKind::ResourceLimit,
                        format!(
                            "resource limit `hook_work_quads` exceeded: {work} > {MAX_WORK_QUADS}"
                        ),
                    ));
                }
                let (vars, rows) = trigger_solutions_ds(&current, &hook.trigger)?;
                for row in rows {
                    let bound: Vec<(String, TermValue)> = vars
                        .iter()
                        .zip(row)
                        .filter_map(|(v, t)| t.map(|t| (v.clone(), t)))
                        .collect();
                    // A blank node cannot be substituted into the action query:
                    // the engine's blank-node matching is exponential on symmetric
                    // blank nodes (measured: a self-feeding `[] a A` pack stalls past
                    // 60s at ~60 nodes). Refuse typed instead of hanging. Runs before
                    // any firing/work accounting. Refuse hooks substitute nothing, so
                    // they skip the guard and surface their hook-refused reason.
                    if hook.effect != Effect::Refuse
                        && bound
                            .iter()
                            .any(|(_, t)| matches!(t, TermValue::Blank { .. }))
                    {
                        return Err(refuse(
                            RefusalKind::Unsupported,
                            format!(
                                "{}: trigger bound a blank node; blank-node substitution into a hook action is unsupported",
                                hook.iri
                            ),
                        ));
                    }
                    let marker = firing_marker(&hook.iri, &bound);
                    // Refuse hooks are fuses and always evaluate: a caller-supplied
                    // `kh:Firing` marker can never pre-suppress them. For other
                    // effects the seeded markers are ADVISORY idempotency only
                    // (no receipt-attested prior-state notion exists here).
                    let seen = !fired.insert(marker.clone());
                    if seen && hook.effect != Effect::Refuse {
                        continue;
                    }
                    if firings.len() >= MAX_FIRINGS {
                        return Err(refuse(
                            RefusalKind::Unsupported,
                            format!("hook pack exceeded {MAX_FIRINGS} firings"),
                        ));
                    }
                    work = work.saturating_add(current.quad_count());
                    if work > MAX_WORK_QUADS {
                        return Err(refuse(
                            RefusalKind::ResourceLimit,
                            format!(
                                "resource limit `hook_work_quads` exceeded: {work} > {MAX_WORK_QUADS}"
                            ),
                        ));
                    }
                    progressed = true;
                    // A refuse firing is a fuse: it halts the transaction. The
                    // typed refusal is returned and no state is committed —
                    // `state` is borrowed and `current` is dropped, so the
                    // caller's prior state is unchanged.
                    if hook.effect == Effect::Refuse {
                        let reason = hook.reason.clone().unwrap_or_else(|| hook.name.clone());
                        return Err(refuse(
                            RefusalKind::Unsupported,
                            format!("hook-refused: {}: {reason}", hook.iri),
                        ));
                    }
                    let mut b = RdfDatasetBuilder::new();
                    b.push_dataset(&current)
                        .map_err(|e| Refusal::engine(Dialect::NQuads, e))?;
                    match NativeSparqlEngine::new()
                        .query(
                            &current,
                            SparqlRequest {
                                query: &hook.construct,
                                base_iri: None,
                                substitutions: &bound,
                            },
                        )
                        .map_err(|e| Refusal::engine(Dialect::Sparql, e))?
                    {
                        SparqlResult::Graph(g) => {
                            let state_upper = current.quad_count().saturating_add(g.quad_count());
                            let added_upper = state_upper.saturating_sub(state.quad_count());
                            if added_upper > MAX_ADDED_QUADS {
                                return Err(refuse(
                                    RefusalKind::ResourceLimit,
                                    format!(
                                        "resource limit `hook_added_quads` exceeded: {added_upper} > {MAX_ADDED_QUADS}"
                                    ),
                                ));
                            }
                            if state_upper > MAX_STATE_QUADS {
                                return Err(refuse(
                                    RefusalKind::ResourceLimit,
                                    format!(
                                        "resource limit `state_quads` exceeded: {state_upper} > {MAX_STATE_QUADS}"
                                    ),
                                ));
                            }
                            b.push_dataset(&g)
                                .map_err(|e| Refusal::engine(Dialect::NQuads, e))?
                        }
                        other => {
                            return Err(refuse(
                                RefusalKind::Unsupported,
                                format!("{}: action must be CONSTRUCT, got {other:?}", hook.iri),
                            ));
                        }
                    }
                    let (f, ty, class, hook_p, hook_o) = (
                        b.intern_iri(&marker),
                        b.intern_iri("http://www.w3.org/1999/02/22-rdf-syntax-ns#type"),
                        b.intern_iri(&format!("{KH}Firing")),
                        b.intern_iri(&format!("{KH}hook")),
                        b.intern_iri(&hook.iri),
                    );
                    let (f, ty, class, hook_p, hook_o) = (
                        f.map_err(|e| Refusal::engine(Dialect::NQuads, e))?,
                        ty.map_err(|e| Refusal::engine(Dialect::NQuads, e))?,
                        class.map_err(|e| Refusal::engine(Dialect::NQuads, e))?,
                        hook_p.map_err(|e| Refusal::engine(Dialect::NQuads, e))?,
                        hook_o.map_err(|e| Refusal::engine(Dialect::NQuads, e))?,
                    );
                    b.push_quad(f, ty, class, None)
                        .map_err(|e| Refusal::engine(Dialect::NQuads, e))?;
                    b.push_quad(f, hook_p, hook_o, None)
                        .map_err(|e| Refusal::engine(Dialect::NQuads, e))?;
                    let merged = b
                        .freeze()
                        .map_err(|e| Refusal::engine(Dialect::NQuads, e))?;
                    let next = merged;
                    if next.quad_count().saturating_sub(state.quad_count()) > MAX_ADDED_QUADS {
                        return Err(refuse(
                            RefusalKind::ResourceLimit,
                            format!(
                                "resource limit `hook_added_quads` exceeded: {} > {MAX_ADDED_QUADS}",
                                next.quad_count().saturating_sub(state.quad_count())
                            ),
                        ));
                    }
                    if next.quad_count() > MAX_STATE_QUADS {
                        return Err(refuse(
                            RefusalKind::ResourceLimit,
                            format!(
                                "resource limit `state_quads` exceeded: {} > {MAX_STATE_QUADS}",
                                next.quad_count()
                            ),
                        ));
                    }
                    let row: Vec<(String, String)> = bound
                        .iter()
                        .map(|(v, t)| (v.clone(), canonical_term(t)))
                        .collect();
                    firings.push(Firing {
                        hook: hook.iri.clone(),
                        round,
                        row: row.clone(),
                        added: next.quad_count().saturating_sub(current.quad_count()),
                    });
                    verdicts.push(HookVerdict {
                        hook: hook.iri.clone(),
                        round,
                        row,
                        verdict: Verdict::Fired,
                    });
                    current = next;
                }
            }
            if !progressed {
                return Ok(Materialized {
                    state: if firings.is_empty() {
                        state.clone()
                    } else {
                        LawState::from_dataset(current)?
                    },
                    firings,
                    verdicts,
                    rounds: round,
                });
            }
        }
        Err(refuse(
            RefusalKind::Unsupported,
            format!("hook pack did not reach a fixpoint in {MAX_ROUNDS} rounds"),
        ))
    }
}

fn put(out: &mut String, tag: char, text: &str) {
    // length-prefixed: no separator collision is possible
    out.push(tag);
    out.push_str(&text.len().to_string());
    out.push(':');
    out.push_str(text);
}

/// Maximum RDF-star nesting depth accepted by [`try_canonical_term`].
const MAX_TERM_DEPTH: usize = 128;

fn encode_term(out: &mut String, t: &TermValue) {
    // Over-deep terms drop the partial encoding and degrade to a marker that
    // folds in the exact length + SHA-512[..32] of the WHOLE term (iterative walk),
    // so two distinct over-deep terms never collide. `try_canonical_term` is
    // the typed path.
    let start = out.len();
    if encode_term_depth(out, t, 0).is_err() {
        out.truncate(start);
        let (len, digest) = whole_term_digest(t);
        out.push_str(&format!("!DEPTH{len}:{digest}"));
    }
}

/// Exact byte length and SHA-512[..32] (hex) of the unbounded canonical encoding of
/// `t`, computed with an explicit stack so depth cannot overflow the call stack.
fn whole_term_digest(t: &TermValue) -> (usize, String) {
    enum Item<'a> {
        Term(&'a TermValue),
        Close,
    }
    use sha2::{Digest, Sha512};
    let mut hasher = Sha512::new();
    hasher.update(b"graphlaw hooks over-depth term v1");
    hasher.update([0u8]);
    let mut len = 0usize;
    let mut stack = vec![Item::Term(t)];
    while let Some(item) = stack.pop() {
        let mut piece = String::new();
        match item {
            Item::Close => piece.push('.'),
            Item::Term(TermValue::Triple { s, p, o }) => {
                piece.push('T');
                stack.push(Item::Close);
                stack.push(Item::Term(o));
                stack.push(Item::Term(p));
                stack.push(Item::Term(s));
            }
            Item::Term(leaf) => {
                // Leaves are never over-deep on their own: depth 0 cannot fail.
                let _ = encode_term_depth(&mut piece, leaf, 0);
            }
        }
        len = len.saturating_add(piece.len());
        hasher.update(piece.as_bytes());
    }
    let digest = hasher.finalize();
    (len, hex::encode(digest))
}

fn encode_term_depth(out: &mut String, t: &TermValue, depth: usize) -> Result<(), ()> {
    if depth > MAX_TERM_DEPTH {
        return Err(());
    }
    match t {
        TermValue::Iri(i) => put(out, 'I', i),
        TermValue::Blank { label, scope } => {
            put(out, 'B', label);
            put(out, 'S', &scope.ordinal().to_string());
        }
        // (arms below return through the trailing Ok(()))
        TermValue::Literal {
            lexical_form,
            datatype,
            language,
            direction,
        } => {
            put(out, 'L', lexical_form);
            put(out, 'D', datatype);
            put(out, 'G', language.as_deref().unwrap_or(""));
            put(out, 'R', direction.map_or("", |d| d.as_str()));
        }
        TermValue::Triple { s, p, o } => {
            out.push('T');
            encode_term_depth(out, s, depth + 1)?;
            encode_term_depth(out, p, depth + 1)?;
            encode_term_depth(out, o, depth + 1)?;
            out.push('.');
        }
    }
    Ok(())
}

/// Typed-failure canonical encoding: `Err` when RDF-star nesting exceeds 128.
pub fn try_canonical_term(t: &TermValue) -> Result<String, String> {
    let mut out = String::new();
    encode_term_depth(&mut out, t, 0)
        .map_err(|()| format!("RDF-star term nesting exceeds {MAX_TERM_DEPTH}"))?;
    Ok(out)
}

/// Canonical, explicit encoding of one term (no `Debug`). Terms nested deeper
/// than 128 RDF-star levels encode a `!DEPTH<len>:<sha512-32>` marker over the
/// whole term (distinct over-deep terms get distinct markers); use
/// [`try_canonical_term`] for a typed error.
pub fn canonical_term(t: &TermValue) -> String {
    let mut out = String::new();
    encode_term(&mut out, t);
    out
}

/// The idempotency marker IRI of one hook firing: SHA-512[..32] over the hook IRI and
/// the bound variables sorted by name, each explicitly length-prefix encoded.
/// Independent of projection/row order and of Rust `Debug` formatting.
pub fn firing_marker(hook_iri: &str, bound: &[(String, TermValue)]) -> String {
    let mut vars: Vec<(&String, String)> =
        bound.iter().map(|(v, t)| (v, canonical_term(t))).collect();
    vars.sort();
    let mut buf = String::new();
    put(&mut buf, 'H', hook_iri);
    for (v, t) in vars {
        put(&mut buf, 'V', v);
        buf.push_str(&t);
    }
    use sha2::{Digest, Sha512};
    let mut hasher = Sha512::new();
    hasher.update(b"graphlaw hooks firing v1");
    hasher.update([0u8]);
    hasher.update(buf.as_bytes());
    let digest = hasher.finalize();
    format!("urn:graphlaw:hook-firing:{}", hex::encode(digest))
}

/// Run a trigger SELECT exactly once, returning its variables and rows together.
pub fn trigger_solutions(state: &LawState, trigger: &str) -> Result<TriggerRows, Refusal> {
    trigger_solutions_ds(state.dataset(), trigger)
}

fn trigger_solutions_ds(
    dataset: &std::sync::Arc<purrdf::RdfDataset>,
    trigger: &str,
) -> Result<TriggerRows, Refusal> {
    match NativeSparqlEngine::new()
        .query(
            dataset,
            SparqlRequest {
                query: trigger,
                base_iri: None,
                substitutions: &[],
            },
        )
        .map_err(|e| Refusal::engine(Dialect::Sparql, e))?
    {
        SparqlResult::Solutions {
            variables, rows, ..
        } => Ok((variables, rows)),
        other => Err(refuse(
            RefusalKind::Unsupported,
            format!("trigger must be SELECT, got {other:?}"),
        )),
    }
}
