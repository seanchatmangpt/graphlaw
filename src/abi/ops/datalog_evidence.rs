//! ABI ops that expose the purrdf Datalog evidence, proof-checking and
//! stratification surfaces:
//!
//! * `datalog_evidence`: semi-naive evaluation through `evaluate_evidenced_outcome`
//!   with per-row search-completeness evidence.
//! * `datalog_check`: SLG-tabled backward resolution (`solve_datalog_goal`); every
//!   answer proof is re-derived by `check_fol_proof` before it is reported.
//! * `datalog_strata`: the predicate stratification of a rule program.
//!
//! wasm32-wasip1 note: none of these paths build an explicit rayon pool; the
//! evaluation options are `EvalOptions::default()` as in `op_datalog`. Anything the
//! target cannot do surfaces as a typed refusal, never a `cfg` gate.

use purrdf::datalog::{
    clause::{ClauseAtom, ClauseTerm, DlClause},
    plan::stratify,
    resolve_fol::{
        FolBudget, FolControl, FolStatus, FolUnsupported, check_fol_proof, solve_datalog_goal,
    },
    seminaive::{
        BudgetResource, EvalError, EvalOptions, EvidencedOutcome, NegationScope, compile,
        evaluate_evidenced_outcome,
    },
    store::RelationStore,
};
use purrdf_core::evidence::{ReasonDescription, SearchCompleteness};
use purrdf_core::{TermBox, TermValue};
use purrdf_lex::allocation::{Ceiling, Memory, Resident};
use serde_json::{Map, Value, json};

use super::super::{
    Fail, MAX_DATALOG_DERIVED_FACTS, MAX_DATALOG_FACTS, MAX_DATALOG_JOIN_STEPS,
    MAX_DATALOG_OUTPUT_BYTES, MAX_DATALOG_RULES, Res, bad, check_limit, fail_with_details, limit,
};
use crate::dialect::{Engine, Refusal, RefusalKind};

/// Live-byte ceiling for the evidence workspace of one `datalog_evidence` call.
pub const MAX_DATALOG_EVIDENCE_BYTES: usize = 64 * 1024 * 1024;
/// Maximum atoms in one rule body (matches the backward resolver's own ceiling).
pub const MAX_DATALOG_BODY_ATOMS: usize = 64;
/// Maximum answers reported by one `datalog_check` call.
pub const MAX_DATALOG_CHECK_ANSWERS: usize = 10_000;
/// Maximum serialized bytes of the `datalog_check` answer list.
pub const MAX_DATALOG_CHECK_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Maximum predicates reported by one `datalog_strata` call.
pub const MAX_DATALOG_STRATA_PREDICATES: usize = 10_000;

fn engine_rejected(what: &str, e: &dyn std::fmt::Debug) -> Fail {
    Refusal {
        kind: RefusalKind::EngineRejected,
        dialect: None,
        engine: Some(Engine::PurRdf),
        message: format!("{what}: {e:?}").into(),
    }
    .into()
}

fn resource_stop(name: &str, why: &str) -> Fail {
    fail_with_details(
        Refusal {
            kind: RefusalKind::ResourceLimit,
            dialect: None,
            engine: Some(Engine::PurRdf),
            message: format!("resource limit `{name}` exceeded: {why}").into(),
        },
        json!({"code": "ResourceLimit", "limit": name, "reason": why}),
    )
}

fn term(t: &Value) -> Res<ClauseTerm> {
    let s = t.as_str().ok_or_else(|| bad("datalog terms are strings"))?;
    if s.is_empty() {
        return Err(bad("datalog term must not be empty"));
    }
    Ok(if let Some(var) = s.strip_prefix('?') {
        if var.is_empty() {
            return Err(bad("datalog variable name must not be empty"));
        }
        ClauseTerm::var(var)
    } else if s.starts_with('"') {
        ClauseTerm::literal(s)
    } else {
        ClauseTerm::iri(s)
    })
}

fn triple(t: &Value) -> Res<[&Value; 3]> {
    match t.as_array().map(Vec::as_slice) {
        Some([s, p, o]) => Ok([s, p, o]),
        _ => Err(bad("expected a [subject, predicate, object] triple")),
    }
}

/// `[s,p,o]` is a positive atom; `{"not": [s,p,o]}` is a negated one.
fn atom(t: &Value) -> Res<ClauseAtom> {
    let (inner, negated) = match t.as_object() {
        Some(obj) => match (obj.len(), obj.get("not")) {
            (1, Some(n)) => (n, true),
            _ => {
                return Err(bad(
                    "datalog atom must be a [s, p, o] triple or {\"not\": [s, p, o]}",
                ));
            }
        },
        None => (t, false),
    };
    let [s, p, o] = triple(inner)?;
    let p = p
        .as_str()
        .ok_or_else(|| bad("datalog predicate must be an IRI string"))?;
    if p.is_empty() || p.starts_with('?') || p.starts_with('"') {
        return Err(bad("datalog predicate must be a non-empty IRI string"));
    }
    let (s, o) = (term(s)?, term(o)?);
    Ok(if negated {
        ClauseAtom::negated(s, p, o)
    } else {
        ClauseAtom::positive(s, p, o)
    })
}

/// Parses an atom that must be positive (rule heads, facts, goals).
fn positive_atom(t: &Value, what: &str) -> Res<ClauseAtom> {
    let a = atom(t)?;
    if a.is_negated() {
        return Err(bad(format!("{what} may not be negated")));
    }
    Ok(a)
}

fn rules_of(v: &Value) -> Res<Vec<DlClause>> {
    let arr = v
        .get("rules")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("missing `rules` array"))?;
    check_limit("datalog_rules", arr.len(), MAX_DATALOG_RULES)?;
    let mut rules = Vec::with_capacity(arr.len());
    for r in arr {
        let body = r
            .get("body")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("rule needs a `body` array"))?;
        check_limit("datalog_body_atoms", body.len(), MAX_DATALOG_BODY_ATOMS)?;
        let body = body.iter().map(atom).collect::<Res<Vec<_>>>()?;
        rules.push(DlClause::datalog(
            positive_atom(
                r.get("head").ok_or_else(|| bad("rule needs a `head`"))?,
                "rule head",
            )?,
            body,
        ));
    }
    Ok(rules)
}

fn facts_arr(v: &Value) -> Res<&Vec<Value>> {
    let arr = v
        .get("facts")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("missing `facts` array"))?;
    check_limit("datalog_facts", arr.len(), MAX_DATALOG_FACTS)?;
    Ok(arr)
}

fn surface(t: &Value) -> Res<String> {
    let s = t
        .as_str()
        .ok_or_else(|| bad("datalog fact terms are strings"))?;
    if s.is_empty() {
        return Err(bad("datalog fact term must not be empty"));
    }
    if s.starts_with('?') {
        return Err(bad("datalog fact term may not be a variable"));
    }
    Ok(if s.starts_with('"') {
        s.to_string()
    } else {
        format!("<{s}>")
    })
}

fn unsurface(s: &str) -> String {
    s.strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(s)
        .to_string()
}

fn eval_fail<E: std::fmt::Debug>(e: EvalError<E>) -> Fail {
    match e {
        EvalError::BudgetExhausted { resource, report } => {
            let name = match resource {
                BudgetResource::JoinSteps => "datalog_join_steps",
                BudgetResource::StoredFacts => "datalog_derived_facts",
                _ => "datalog_budget",
            };
            let cl = |x: u64| usize::try_from(x).unwrap_or(usize::MAX);
            limit(
                name,
                cl(resource.observed(report)),
                cl(resource.limit(report)),
            )
        }
        EvalError::Evidence(_) => resource_stop(
            "datalog_evidence_bytes",
            "the evidence workspace refused the next allocation",
        ),
        other => engine_rejected("datalog", &other),
    }
}

fn completeness_of(v: &Value) -> Res<SearchCompleteness> {
    Ok(match v.get("completeness") {
        None | Some(Value::Null) => SearchCompleteness::Complete,
        Some(Value::String(s)) => match s.as_str() {
            "complete" => SearchCompleteness::Complete,
            "undetermined" => SearchCompleteness::Undetermined,
            "not_evaluated" => SearchCompleteness::NotEvaluated,
            other => return Err(bad(format!("unknown completeness `{other}`"))),
        },
        Some(_) => return Err(bad("`completeness` must be a string or null")),
    })
}

fn completeness_name(c: SearchCompleteness) -> &'static str {
    match c {
        SearchCompleteness::Complete => "complete",
        SearchCompleteness::Undetermined => "undetermined",
        SearchCompleteness::NotEvaluated => "not_evaluated",
    }
}

pub(in crate::abi) fn op_datalog_evidence(v: &Value) -> Res<Value> {
    let rules = rules_of(v)?;
    let exe = compile(rules).map_err(|e| engine_rejected("datalog", &e))?;
    let mut facts = RelationStore::new();
    for f in facts_arr(v)? {
        let [s, p, o] = triple(f)?;
        facts
            .insert(
                &surface(s)?,
                &surface(p)?,
                &surface(o)?,
                RelationStore::DEFAULT_GRAPH,
            )
            .map_err(|e| engine_rejected("datalog fact storage", &e))?;
    }
    let seed_rows = usize::try_from(facts.row_slots())
        .map_err(|_| bad("seed fact row count does not fit usize"))?;
    let options = EvalOptions::default()
        .with_round_execution(purrdf::datalog::seminaive::RoundExecution::Sequential)
        .with_max_stored_facts(MAX_DATALOG_DERIVED_FACTS as u64)
        .with_max_join_steps(MAX_DATALOG_JOIN_STEPS);

    let cause = TermValue::iri("urn:graphlaw:datalog-evidence:negation-scope");
    let concern = TermValue::Triple {
        s: TermBox::new(TermValue::iri("urn:graphlaw:datalog-evidence:scope")),
        p: TermBox::new(TermValue::iri("urn:graphlaw:datalog-evidence:declared")),
        o: TermBox::new(TermValue::simple_literal("caller-declared")),
    };
    let reason = ReasonDescription {
        cause: &cause,
        concern: &concern,
        constraint: None,
        vault: None,
        watermark: None,
    }
    .identity(&mut Memory::new(&mut Resident))
    .map_err(|e| engine_rejected("datalog evidence reason", &e))?;
    let closure_declared = match v.get("closure_declared") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(bad("`closure_declared` must be a boolean or null")),
    };
    let scope = NegationScope {
        completeness: completeness_of(v)?,
        closure_declared,
        missing_scope_reason: reason,
    };

    let rows = purrdf::datalog::evidence::DerivationEvidence::with_admission(
        seed_rows,
        Ceiling(MAX_DATALOG_EVIDENCE_BYTES),
    );
    let outcome = evaluate_evidenced_outcome(
        &exe,
        facts,
        &options,
        &purrdf::datalog::guard::NoGuards,
        None,
        rows,
        scope,
    )
    .map_err(eval_fail)?;

    match outcome {
        EvidencedOutcome::Undetermined(u) => Ok(json!({
            "outcome": "undetermined",
            "rule": u.rule,
            "site": format!("{:?}", u.site),
        })),
        EvidencedOutcome::Complete(done) => {
            let (mut complete, mut undetermined, mut not_evaluated) = (0usize, 0usize, 0usize);
            for (row, _) in done.evaluation.facts().rows_from(0) {
                let record = done
                    .evidence
                    .record(row)
                    .map_err(|e| engine_rejected("datalog evidence record", &e))?;
                match record.completeness() {
                    SearchCompleteness::Complete => complete += 1,
                    SearchCompleteness::Undetermined => undetermined += 1,
                    SearchCompleteness::NotEvaluated => not_evaluated += 1,
                }
            }
            let all = done.evaluation.facts().facts_sorted();
            let mut bytes = 0usize;
            let mut out = Vec::with_capacity(all.len());
            for f in &all {
                bytes += f.subject.len() + f.predicate.len() + f.object.len() + 6;
                check_limit("datalog_output_bytes", bytes, MAX_DATALOG_OUTPUT_BYTES)?;
                out.push(json!([
                    unsurface(&f.subject),
                    unsurface(&f.predicate),
                    unsurface(&f.object)
                ]));
            }
            Ok(json!({
                "outcome": "complete",
                "count": all.len(),
                "facts": out,
                "evidence": {
                    "rows": complete + undetermined + not_evaluated,
                    "complete": complete,
                    "undetermined": undetermined,
                    "not_evaluated": not_evaluated,
                    "scope": completeness_name(scope.completeness),
                },
            }))
        }
    }
}

pub(in crate::abi) fn op_datalog_check(v: &Value) -> Res<Value> {
    let mut clauses = rules_of(v)?;
    if stratify(&clauses).is_none() {
        return Err(engine_rejected(
            "datalog_check",
            &"NonStratifiable: program is not stratifiable (negation inside a cycle)",
        ));
    }
    for f in facts_arr(v)? {
        clauses.push(DlClause::datalog(positive_atom(f, "fact")?, Vec::new()));
    }
    check_limit(
        "datalog_clauses",
        clauses.len(),
        MAX_DATALOG_RULES + MAX_DATALOG_FACTS,
    )?;
    let goal = positive_atom(
        v.get("goal").ok_or_else(|| bad("missing `goal` triple"))?,
        "goal",
    )?;
    let budget = FolBudget {
        max_steps: MAX_DATALOG_JOIN_STEPS,
    };
    let (mut dag, control) = solve_datalog_goal(&clauses, &goal, &budget)
        .map_err(|e| engine_rejected("datalog_check", &e))?;
    let outcome = match control {
        FolControl::Decided(o) => o,
        FolControl::Unsupported(FolUnsupported::Floundering) => {
            return Err(engine_rejected("datalog_check", &"floundering negation"));
        }
        FolControl::Unsupported(other) => {
            return Err(engine_rejected("datalog_check", &other));
        }
    };
    check_limit(
        "datalog_check_answers",
        outcome.answers.len(),
        MAX_DATALOG_CHECK_ANSWERS,
    )?;
    let mut bytes = 0usize;
    let mut answers = Vec::with_capacity(outcome.answers.len());
    for a in &outcome.answers {
        check_fol_proof(&mut dag, a.proof(), outcome.checking_evidence())
            .map_err(|e| engine_rejected("datalog_check proof refused", &e))?;
        let mut bindings = Map::new();
        for b in a.bindings() {
            bindings.insert(b.name().to_string(), Value::String(b.value().render()));
        }
        let atom_text = a.atom().render();
        let derivation = a.derivation_id();
        bytes += atom_text.len() + derivation.len() + 32;
        for (k, val) in &bindings {
            bytes += k.len() + val.as_str().map_or(0, str::len);
        }
        check_limit(
            "datalog_check_output_bytes",
            bytes,
            MAX_DATALOG_CHECK_OUTPUT_BYTES,
        )?;
        answers.push(json!({
            "atom": atom_text,
            "bindings": bindings,
            "derivation_id": derivation,
            "checked": true,
        }));
    }
    Ok(json!({
        "status": match outcome.status() {
            FolStatus::Complete => "complete",
            FolStatus::Partial => "partial",
        },
        "count": answers.len(),
        "answers": answers,
    }))
}

pub(in crate::abi) fn op_datalog_strata(v: &Value) -> Res<Value> {
    let rules = rules_of(v)?;
    let levels = stratify(&rules).ok_or_else(|| {
        Fail::from(Refusal {
            kind: RefusalKind::Unsupported,
            dialect: None,
            engine: Some(Engine::PurRdf),
            message: "datalog_strata: program is not stratifiable (negation inside a cycle)".into(),
        })
    })?;
    check_limit(
        "datalog_strata_predicates",
        levels.len(),
        MAX_DATALOG_STRATA_PREDICATES,
    )?;
    let max = levels.values().copied().max().unwrap_or(0);
    let strata: Map<String, Value> = levels.into_iter().map(|(k, lvl)| (k, json!(lvl))).collect();
    Ok(json!({"strata": strata, "max_stratum": max}))
}
