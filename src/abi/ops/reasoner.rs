//! ABI ops over `purrdf::entail`: `entail_report`, `reason_check`, `entail_explain`.
//!
//! * `entail_report` — materialize a regime and return the run's
//!   `ReasoningReport` (completeness, fired rules, boundaries, budget,
//!   contract hash). An inconsistent knowledge base is a typed refusal that
//!   carries the `InconsistencyWitness`.
//! * `reason_check` — the Description-Logic `Reasoner` services
//!   (consistency, class satisfiability, classification, realization,
//!   instance retrieval), each with its `DlCertificate`.
//! * `entail_explain` — a checked `ChaseProof` for one conclusion.
//!
//! RIF is not exposed: it needs a caller-authored rule set document and no
//! bounded wire shape for one exists yet. `owl-direct` is exposed only with the
//! empty (query-independent) pattern, under the tableau's own step/work caps.
//!
//! Every op enforces count caps and byte caps below. There is no wall-clock
//! deadline in the ABI; the tableau is bounded by narrowed step/work caps and
//! the datalog lanes by `EvalOptions` stored-fact and join-step limits.
//! wasm32-wasip1 hazards surface as typed refusals, never `#[cfg]` gating.

use std::fmt::Display;
use std::sync::Arc;

use purrdf::entail::{
    Completeness, DlCertificate, EntailError, ExplainError, Materialization, Reasoner,
    ReasoningReport, Regime, Verdict, materialize_with, prepare_explanations,
};
use purrdf::{RdfDataset, RdfDatasetBuilder, TermValue};
use purrdf_core::TermRef;
use serde_json::{Value, json};

use super::super::{
    Fail, Res, bad, check_limit, fail_with_details, limit, opt_str_strict, state_field, str_field,
    term_json,
};
use crate::datalog::seminaive::EvalOptions;
use crate::dialect::{Dialect, Refusal, RefusalKind};
use crate::law::LawState;

/// Maximum bytes of a `data.text` accepted by any op in this module.
pub const MAX_REASONER_INPUT_BYTES: usize = 1024 * 1024;
/// Maximum input quads for the tableau services and `owl-direct` reports.
pub const MAX_REASONER_INPUT_QUADS: usize = 5_000;
/// Maximum input quads for the rule-table regimes of `entail_report`.
pub const MAX_ENTAIL_REPORT_INPUT_QUADS: usize = 20_000;
/// Maximum input quads for `entail_explain` (derivations are recorded).
pub const MAX_EXPLAIN_INPUT_QUADS: usize = 5_000;
/// Ceiling on the datalog stored-fact limit (a request may only narrow it).
pub const MAX_ENTAIL_REPORT_STORED_FACTS: u64 = 200_000;
/// Ceiling on the datalog join-step limit (a request may only narrow it).
pub const MAX_ENTAIL_REPORT_JOIN_STEPS: u64 = 5_000_000;
/// Ceiling on the tableau per-decision step cap (narrow-only in purrdf).
pub const MAX_REASONER_STEP_CAP: u64 = 10_000;
/// Ceiling on the tableau per-decision work cap (narrow-only in purrdf).
pub const MAX_REASONER_WORK_CAP: u64 = 5_000_000;
/// Maximum list items (pairs, individuals, types) in one response.
pub const MAX_REASONER_OUTPUT_ITEMS: usize = 50_000;
/// Maximum bytes of an IRI-valued request field.
pub const MAX_REASONER_IRI_BYTES: usize = 2048;
/// Maximum bytes of an upstream cause string echoed in `details`.
pub const MAX_REASONER_CAUSE_BYTES: usize = 512;

const SKOS_PREFIX: &str = "http://www.w3.org/2004/02/skos/core#";
const DCTERMS_PREFIX: &str = "http://purl.org/dc/terms/";
const RDFS_LABEL: &str = "http://www.w3.org/2000/01/rdf-schema#label";
const RDFS_COMMENT: &str = "http://www.w3.org/2000/01/rdf-schema#comment";

// ---------------------------------------------------------------- helpers

fn is_annotation_predicate(iri: &str) -> bool {
    iri.starts_with(SKOS_PREFIX)
        || iri.starts_with(DCTERMS_PREFIX)
        || iri == RDFS_LABEL
        || iri == RDFS_COMMENT
}

/// Drop non-semantic annotation triples (`skos:*`, `dcterms:*`, `rdfs:label`,
/// `rdfs:comment`) before feeding a dataset to [`Reasoner::new`].
fn strip_annotations(ds: &Arc<RdfDataset>) -> Res<Arc<RdfDataset>> {
    let is_annot = |p| matches!(ds.resolve(p), TermRef::Iri(iri) if is_annotation_predicate(iri));
    if !ds.quads().any(|q| is_annot(q.p)) {
        return Ok(Arc::clone(ds));
    }
    let engine_err = |e: &dyn Display| Fail::from(Refusal::engine_display(Dialect::Turtle, e));
    let mut builder = RdfDatasetBuilder::new();
    for q in ds.quads() {
        if is_annot(q.p) {
            continue;
        }
        let s = builder
            .intern_owned_term(&ds.to_owned_term(q.s))
            .map_err(|e| engine_err(&e))?;
        let p = builder
            .intern_owned_term(&ds.to_owned_term(q.p))
            .map_err(|e| engine_err(&e))?;
        let o = builder
            .intern_owned_term(&ds.to_owned_term(q.o))
            .map_err(|e| engine_err(&e))?;
        let g = q
            .g
            .map(|g| builder.intern_owned_term(&ds.to_owned_term(g)))
            .transpose()
            .map_err(|e| engine_err(&e))?;
        builder.push_quad(s, p, o, g).map_err(|e| engine_err(&e))?;
    }
    builder.freeze().map_err(|e| engine_err(&e))
}

fn bounded(s: &str) -> String {
    let mut end = s.len().min(MAX_REASONER_CAUSE_BYTES);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

/// Typed refusal for a governor / resource stop of an upstream engine.
fn resource_stop(name: &str, max: u64, cause: &str) -> Fail {
    let cause = bounded(cause);
    fail_with_details(
        Refusal {
            kind: RefusalKind::ResourceLimit,
            dialect: None,
            engine: None,
            message: format!("resource limit `{name}` reached: {cause}").into(),
        },
        json!({"code": "ResourceLimit", "limit": name, "max": max, "cause": cause}),
    )
}

/// Typed engine refusal with a stable `details.code`.
fn coded(code: &'static str, message: String, extra: Value) -> Fail {
    let message = bounded(&message);
    let mut details = json!({"code": code, "detail": message});
    if let (Some(d), Some(e)) = (details.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            d.insert(k.clone(), v.clone());
        }
    }
    fail_with_details(
        Refusal {
            kind: RefusalKind::EngineRejected,
            dialect: Some(Dialect::Turtle),
            engine: Some(Dialect::Turtle.engine()),
            message: format!("{code}: {message}").into(),
        },
        details,
    )
}

fn t(term: &TermValue) -> Value {
    match term {
        TermValue::Iri(i) => json!(i),
        other => term_json(other),
    }
}

fn pairs(items: &[(TermValue, TermValue)]) -> Value {
    Value::Array(items.iter().map(|(a, b)| json!([t(a), t(b)])).collect())
}

fn report_json(r: &ReasoningReport) -> Value {
    let completeness = r.completeness();
    let label = match completeness {
        Completeness::Exact => "exact",
        Completeness::ExactWithinBoundaries => "exact-within-boundaries",
        _ => "sound-incomplete",
    };
    let budget = r.budget();
    json!({
        "regime": r.regime().name(),
        "completeness": label,
        "missing_rules": completeness.missing().iter().map(|x| x.as_str()).collect::<Vec<_>>(),
        "rules_fired": r.rules_fired().iter()
            .map(|&(id, n)| json!({"rule": id.as_str(), "count": n}))
            .collect::<Vec<_>>(),
        "boundaries": r.boundaries().iter().map(|b| b.construct().as_str()).collect::<Vec<_>>(),
        "extensions": r.extensions().iter().map(|x| x.as_str()).collect::<Vec<_>>(),
        "contract_hash": r.contract_hash().to_hex(),
        "withheld_surrogates": r.withheld_surrogates(),
        "budget": {
            "join_steps": budget.join_steps(),
            "stored_facts": budget.stored_facts(),
            "term_arena_bytes": budget.term_arena_bytes(),
        },
        "termination": r.termination().map(ToString::to_string),
        "inconsistency": r.inconsistency().map(|w| w.rule().as_str()),
    })
}

fn inconsistent_fail(run: &purrdf::entail::InconsistentRun) -> Fail {
    let w = run.witness();
    let total_premises = w.premises().len();
    let premises: Vec<Value> = w
        .premises()
        .iter()
        .take(MAX_REASONER_OUTPUT_ITEMS)
        .map(|p| {
            json!({
                "subject": term_json(p.subject()),
                "predicate": term_json(p.predicate()),
                "object": term_json(p.object()),
            })
        })
        .collect();
    coded(
        "ENTAIL-INCONSISTENT",
        format!(
            "knowledge base is inconsistent: rule {} was satisfied by {} asserted triple(s)",
            w.rule().as_str(),
            total_premises
        ),
        json!({
            "witness": {
                "rule": w.rule().as_str(),
                "premises": premises,
                "truncated": total_premises > MAX_REASONER_OUTPUT_ITEMS,
                "graph": w.graph().map(term_json),
            },
            "report": report_json(run.report()),
        }),
    )
}

/// Map an `EntailError` to a typed refusal. `name`/`max` label a resource stop.
fn entail_fail<E: Display>(e: EntailError<E>, name: &str, max: u64) -> Fail {
    match e {
        EntailError::Inconsistent(run) => inconsistent_fail(&run),
        EntailError::Unsatisfiable => coded(
            "REASONER-UNSATISFIABLE",
            "the OWL-Direct knowledge base has no model".to_owned(),
            json!({}),
        ),
        e @ (EntailError::Evaluate(_)
        | EntailError::Chase(_)
        | EntailError::Storage(_)
        | EntailError::MatchBudget
        | EntailError::Stopped) => resource_stop(name, max, &e.to_string()),
        EntailError::Decision(cert) => budget_fail(&cert).unwrap_or_else(|| {
            coded(
                "REASONER-UNDECIDED",
                "the OWL-Direct decision could not complete".to_owned(),
                json!({}),
            )
        }),
        other => Fail::from(Refusal::engine_display(Dialect::Turtle, other)),
    }
}

/// `Some(refusal)` when the certificate says the search did not decide.
fn budget_fail(cert: &DlCertificate) -> Option<Fail> {
    let c = cert.completeness();
    if c.is_decided() {
        return None;
    }
    let name = if matches!(c, purrdf::entail::DlCompleteness::StorageRefused) {
        "reasoner_storage"
    } else {
        "reasoner_budget"
    };
    Some(resource_stop(
        name,
        MAX_REASONER_STEP_CAP,
        &format!(
            "{c}: steps {} of {}, work {} of {}",
            cert.steps(),
            cert.budget(),
            cert.work(),
            cert.work_budget()
        ),
    ))
}

fn cert_json(cert: &DlCertificate) -> Value {
    json!({
        "completeness": cert.completeness().to_string(),
        "boundaries": cert.boundaries().iter().map(|b| b.construct().as_str()).collect::<Vec<_>>(),
        "steps": cert.steps(),
        "budget": cert.budget(),
        "work": cert.work(),
        "work_budget": cert.work_budget(),
        "decisions": cert.decisions(),
        "peak_nodes": cert.peak_nodes(),
        "disjunctions": cert.disjunctions(),
        "peak_depth": cert.peak_depth(),
        "stopped": cert.stopped(),
    })
}

/// Read a data spec under byte and quad caps (bytes are checked pre-parse).
fn read_data(v: &Value, key: &str, quad_cap: usize, quad_name: &str) -> Res<LawState> {
    let bytes = v
        .get(key)
        .and_then(|d| d.get("text"))
        .and_then(Value::as_str)
        .map_or(0, str::len);
    check_limit("reasoner_input_bytes", bytes, MAX_REASONER_INPUT_BYTES)?;
    let data = state_field(v, key)?;
    check_limit(quad_name, data.quad_count(), quad_cap)?;
    Ok(data)
}

/// A request knob that may only narrow `ceiling`.
fn narrow(v: &Value, key: &str, limit_name: &str, ceiling: u64) -> Res<u64> {
    match v.get(key) {
        None => Ok(ceiling),
        Some(x) => {
            let n = x
                .as_u64()
                .ok_or_else(|| bad(format!("`{key}` must be a non-negative integer")))?;
            if n > ceiling {
                return Err(limit(
                    limit_name,
                    usize::try_from(n).unwrap_or(usize::MAX),
                    usize::try_from(ceiling).unwrap_or(usize::MAX),
                ));
            }
            Ok(n)
        }
    }
}

fn eval_options(v: &Value) -> Res<(EvalOptions, u64)> {
    let facts = narrow(
        v,
        "max_stored_facts",
        "request_max_stored_facts",
        MAX_ENTAIL_REPORT_STORED_FACTS,
    )?;
    let steps = narrow(
        v,
        "max_join_steps",
        "request_max_join_steps",
        MAX_ENTAIL_REPORT_JOIN_STEPS,
    )?;
    Ok((
        EvalOptions::default()
            .with_round_execution(purrdf::datalog::seminaive::RoundExecution::Sequential)
            .with_max_stored_facts(facts)
            .with_max_join_steps(steps),
        facts,
    ))
}

fn iri_field(v: &Value, k: &str) -> Res<TermValue> {
    let s = str_field(v, k)?;
    check_limit("reasoner_iri_bytes", s.len(), MAX_REASONER_IRI_BYTES)?;
    Ok(TermValue::iri(s))
}

// ------------------------------------------------------------ entail_report

/// `entail_report`: materialize `regime`, return the `ReasoningReport`.
pub(in crate::abi) fn op_entail_report(v: &Value) -> Res<Value> {
    use Materialization as M;
    let (plan, quad_cap, quad_name) = match str_field(v, "regime")? {
        "simple" => (
            M::Simple,
            MAX_ENTAIL_REPORT_INPUT_QUADS,
            "entail_report_input_quads",
        ),
        "rdf" => (
            M::Rdf,
            MAX_ENTAIL_REPORT_INPUT_QUADS,
            "entail_report_input_quads",
        ),
        "rdfs" => (
            M::Rdfs,
            MAX_ENTAIL_REPORT_INPUT_QUADS,
            "entail_report_input_quads",
        ),
        "owl-rl" => (
            M::OwlRl,
            MAX_ENTAIL_REPORT_INPUT_QUADS,
            "entail_report_input_quads",
        ),
        "d" => (
            M::D,
            MAX_ENTAIL_REPORT_INPUT_QUADS,
            "entail_report_input_quads",
        ),
        "owl-direct" => (
            M::OwlDirect(&[]),
            MAX_REASONER_INPUT_QUADS,
            "reasoner_input_quads",
        ),
        other => return Err(bad(format!("unknown regime `{other}`"))),
    };
    let (opts, facts) = eval_options(v)?;
    let data = read_data(v, "data", quad_cap, quad_name)?;
    let (closure, report) = materialize_with(data.dataset().as_ref(), plan, &opts, None)
        .map_err(|e| entail_fail(e, "entail_report_eval", facts))?;
    let mut out = report_json(&report);
    out["added"] = json!(closure.quad_count().saturating_sub(data.quad_count()));
    out["closure_quads"] = json!(closure.quad_count());
    Ok(out)
}

// -------------------------------------------------------------- reason_check

/// `reason_check`: DL `Reasoner` services with their certificates.
pub(in crate::abi) fn op_reason_check(v: &Value) -> Res<Value> {
    let service = str_field(v, "service")?;
    if !matches!(
        service,
        "consistency" | "satisfiability" | "classify" | "realize" | "instances"
    ) {
        return Err(bad(format!("unknown service `{service}`")));
    }
    let class = if matches!(service, "satisfiability" | "instances") {
        Some(iri_field(v, "class")?)
    } else {
        None
    };
    let max_steps = narrow(v, "max_steps", "request_max_steps", MAX_REASONER_STEP_CAP)?;
    let data = read_data(v, "data", MAX_REASONER_INPUT_QUADS, "reasoner_input_quads")?;
    let reasoner_ds = strip_annotations(data.dataset())?;
    let fail = |e| entail_fail(e, "reasoner_budget", max_steps);
    let mut reasoner = Reasoner::new(reasoner_ds.as_ref())
        .map_err(fail)?
        .with_step_cap(max_steps)
        .with_work_cap(MAX_REASONER_WORK_CAP);
    let class_ref = class.as_ref();

    let (mut out, cert) = match service {
        "consistency" => {
            let c = reasoner.consistency();
            let verdict = verdict_str(*c.answer());
            (json!({"verdict": verdict}), c.certificate().clone())
        }
        "satisfiability" => {
            let class = class_ref.ok_or_else(|| bad("missing class"))?;
            let c = reasoner.class_satisfiability(class).map_err(fail)?;
            let verdict = verdict_str(*c.answer());
            (json!({"verdict": verdict}), c.certificate().clone())
        }
        "classify" => {
            let c = reasoner.classify().map_err(fail)?;
            let h = c.answer();
            check_limit(
                "reasoner_output_items",
                h.subsumptions().len() + h.equivalences().len() + h.unsatisfiable().len(),
                MAX_REASONER_OUTPUT_ITEMS,
            )?;
            (
                json!({
                    "subsumptions": pairs(h.subsumptions()),
                    "equivalences": pairs(h.equivalences()),
                    "unsatisfiable": h.unsatisfiable().iter().map(t).collect::<Vec<_>>(),
                }),
                c.certificate().clone(),
            )
        }
        "realize" => {
            let c = reasoner.realize().map_err(fail)?;
            let r = c.answer();
            check_limit(
                "reasoner_output_items",
                r.types().len(),
                MAX_REASONER_OUTPUT_ITEMS,
            )?;
            (json!({"types": pairs(r.types())}), c.certificate().clone())
        }
        _ => {
            let class = class_ref.ok_or_else(|| bad("missing class"))?;
            let c = reasoner.instances(class).map_err(fail)?;
            let list = c.answer();
            check_limit(
                "reasoner_output_items",
                list.len(),
                MAX_REASONER_OUTPUT_ITEMS,
            )?;
            (
                json!({"instances": list.iter().map(t).collect::<Vec<_>>()}),
                c.certificate().clone(),
            )
        }
    };
    if let Some(f) = budget_fail(&cert) {
        return Err(f);
    }
    out["service"] = json!(service);
    out["certificate"] = cert_json(&cert);
    Ok(out)
}

fn verdict_str(v: Verdict) -> &'static str {
    match v {
        Verdict::True => "true",
        Verdict::False => "false",
        Verdict::Unknown => "unknown",
    }
}

// ------------------------------------------------------------ entail_explain

fn explain_fail(e: ExplainError, facts: u64) -> Fail {
    match e {
        ExplainError::Entail(inner) => entail_fail(*inner, "explain_eval", facts),
        ExplainError::NotDerived { conclusion } => coded(
            "EXPLAIN-NOT-DERIVED",
            format!("no derivation for {conclusion}: neither asserted nor inferred"),
            json!({}),
        ),
        ExplainError::Existential(regime) => coded(
            "EXPLAIN-EXISTENTIAL",
            format!(
                "the {} lane has existential rules with no checkable proof term",
                regime.token()
            ),
            json!({"regime": regime.token()}),
        ),
        ExplainError::BackwardDisagreement { conclusion } => coded(
            "EXPLAIN-BACKWARD-DISAGREEMENT",
            format!("forward chase and backward resolution disagree on {conclusion}"),
            json!({}),
        ),
        ExplainError::Unchecked(cause) => coded(
            "EXPLAIN-UNCHECKED",
            format!("the proof term did not check: {cause}"),
            json!({}),
        ),
        other => Fail::from(Refusal::engine_display(Dialect::Turtle, other)),
    }
}

/// `entail_explain`: a checked `ChaseProof` for one triple of a regime's closure.
pub(in crate::abi) fn op_entail_explain(v: &Value) -> Res<Value> {
    let regime = match str_field(v, "regime")? {
        "simple" => Regime::Simple,
        "rdf" => Regime::Rdf,
        "rdfs" => Regime::Rdfs,
        "owl-rl" => Regime::OwlRl,
        "d" => Regime::D,
        other => return Err(bad(format!("unknown regime `{other}`"))),
    };
    let (s, p, o) = (
        iri_field(v, "subject")?,
        iri_field(v, "predicate")?,
        iri_field(v, "object")?,
    );
    let graph = match opt_str_strict(v, "graph")? {
        Some(g) => {
            check_limit("reasoner_iri_bytes", g.len(), MAX_REASONER_IRI_BYTES)?;
            Some(TermValue::iri(g))
        }
        None => None,
    };
    let (opts, facts) = eval_options(v)?;
    let data = read_data(v, "data", MAX_EXPLAIN_INPUT_QUADS, "explain_input_quads")?;
    let fail = |e| explain_fail(e, facts);
    let prepared =
        prepare_explanations(data.dataset().as_ref(), regime, graph.as_ref(), &opts, None)
            .map_err(fail)?;
    let session = prepared.session().map_err(fail)?;
    let proof = session.explain(&s, &p, &o).map_err(fail)?;
    // Re-derive: the checker computes the fact itself rather than re-reading the claim.
    let derived = proof.check().map_err(fail)?;
    Ok(json!({
        "regime": regime.token(),
        "conclusion": {"subject": t(&s), "predicate": t(&p), "object": t(&o)},
        "asserted": proof.is_asserted(),
        "steps": proof.steps(),
        "rules": proof.rules().iter().map(|r| r.as_str()).collect::<Vec<_>>(),
        "backward": proof.backward().as_str(),
        "digest": proof.digest_hex(),
        "checked": true,
        "derived": {
            "subject": derived.subject,
            "predicate": derived.predicate,
            "object": derived.object,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANNOTATED_ONTO: &str = "\
@prefix ex: <https://e/> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix skos: <http://www.w3.org/2004/02/skos/core#> .
@prefix dcterms: <http://purl.org/dc/terms/> .

ex:Animal a owl:Class ;
    rdfs:label \"Animal\" ;
    skos:prefLabel \"Animal\" ;
    dcterms:title \"Animal\" .
ex:Cat a owl:Class ;
    rdfs:subClassOf ex:Animal ;
    rdfs:comment \"A feline\" ;
    skos:definition \"Domestic cat\" ;
    dcterms:description \"Small carnivore\" ;
    rdfs:seeAlso ex:Animal ;
    ex:note \"keep me\" .
ex:tom a ex:Cat .
";

    fn ttl_data(text: &str) -> Value {
        json!({"text": text, "dialect": "turtle"})
    }

    #[test]
    fn strip_annotations_removes_only_target_predicates() {
        let state = LawState::parse(ANNOTATED_ONTO.as_bytes(), Dialect::Turtle, None).unwrap();
        let stripped = strip_annotations(state.dataset()).unwrap();
        let preds: Vec<String> = stripped
            .quads()
            .filter_map(|q| match stripped.resolve(q.p) {
                TermRef::Iri(iri) => Some(iri.to_owned()),
                _ => None,
            })
            .collect();
        assert!(!preds.iter().any(|p| p.starts_with(SKOS_PREFIX)));
        assert!(!preds.iter().any(|p| p.starts_with(DCTERMS_PREFIX)));
        assert!(!preds.iter().any(|p| p == RDFS_LABEL || p == RDFS_COMMENT));
        assert!(preds.iter().any(|p| p == "http://www.w3.org/2000/01/rdf-schema#seeAlso"));
        assert!(preds.iter().any(|p| p == "https://e/note"));
        assert_eq!(stripped.quad_count(), state.quad_count() - 6);

        let clean = LawState::parse(
            b"<https://e/a> <https://e/p> <https://e/b> .",
            Dialect::NTriples,
            None,
        )
        .unwrap();
        let same = strip_annotations(clean.dataset()).unwrap();
        assert!(Arc::ptr_eq(clean.dataset(), &same));
    }

    #[test]
    fn reason_check_max_steps_narrows_and_enforces_ceiling() {
        let out = op_reason_check(&json!({
            "data": ttl_data(ANNOTATED_ONTO),
            "service": "classify",
            "max_steps": 25,
        }))
        .unwrap();
        assert!(out["certificate"]["budget"].as_u64().unwrap() <= 25, "{out}");
        assert!(
            out["subsumptions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|pair| pair == &json!(["https://e/Cat", "https://e/Animal"])),
            "{out}"
        );

        let over = op_reason_check(&json!({
            "data": ttl_data(ANNOTATED_ONTO),
            "service": "consistency",
            "max_steps": MAX_REASONER_STEP_CAP + 1,
        }))
        .unwrap_err();
        assert_eq!(over.refusal.kind, RefusalKind::ResourceLimit);
        assert_eq!(over.details.unwrap()["limit"], "request_max_steps");

        let bad_type = op_reason_check(&json!({
            "data": ttl_data(ANNOTATED_ONTO),
            "service": "consistency",
            "max_steps": "25",
        }))
        .unwrap_err();
        assert_eq!(bad_type.refusal.kind, RefusalKind::Unsupported);
    }

    #[test]
    fn reason_check_zero_max_steps_is_narrowed_fuel() {
        let res = op_reason_check(&json!({
            "data": ttl_data(ANNOTATED_ONTO),
            "service": "classify",
            "max_steps": 0,
        }));
        match res {
            Ok(out) => assert_eq!(out["certificate"]["budget"].as_u64(), Some(0), "{out}"),
            Err(e) => {
                assert_eq!(e.refusal.kind, RefusalKind::ResourceLimit);
                assert_eq!(e.details.unwrap()["limit"], "reasoner_budget");
            }
        }
    }
}
