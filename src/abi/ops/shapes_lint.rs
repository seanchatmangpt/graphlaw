//! ABI ops over `purrdf-shapes`: `shapes_lint` (cold certify report for a
//! shapes graph), `shapes_profile` (dated SHACL law identities and SPARQL
//! query admission under a law), and `shapes_rules` (the SHACL-AF rule
//! processor under explicit resource limits).
//!
//! All three are pure functions of their request: no filesystem, network or
//! wall clock. Every input and output is capped by the `MAX_SHAPES_*`
//! constants below; stops surface as typed `ResourceLimit` refusals with the
//! standard `{code, limit, observed, max}` details.

use purrdf::shapes::lint::lint;
use purrdf::shapes::rules::RulesError;
use purrdf::shapes::{
    LimitKnobs, QueryPurpose, RuleLimits, RuleSource, ShaclProfile, ShapesError, ShapesImports,
    run_rules_with_options,
};
use serde_json::{Value, json};

use super::super::{
    Fail, Res, bad, check_limit, fail_with_details, limit, opt_str_strict, state_field, str_field,
};
use crate::dialect::{Dialect, Refusal, RefusalKind};

/// Maximum bytes of Turtle shapes text accepted by `shapes_lint`.
pub const MAX_SHAPES_LINT_BYTES: usize = 1024 * 1024;
/// Maximum quads of the parsed shapes graph accepted by `shapes_lint`.
pub const MAX_SHAPES_LINT_QUADS: usize = 20_000;
/// Maximum `shacl-shacl` results plus diagnostics a `shapes_lint` report may carry.
pub const MAX_SHAPES_LINT_RESULTS: usize = 10_000;
/// Maximum bytes of the rendered `shapes_lint` report text.
pub const MAX_SHAPES_LINT_REPORT_BYTES: usize = 4 * 1024 * 1024;

/// Maximum bytes of the SPARQL query text accepted by `shapes_profile`.
pub const MAX_SHAPES_PROFILE_QUERY_BYTES: usize = 256 * 1024;
/// Maximum declared pre-bound parameter names accepted by `shapes_profile`.
pub const MAX_SHAPES_PROFILE_PARAMETERS: usize = 1_000;
/// Maximum bytes of one parameter name accepted by `shapes_profile`.
pub const MAX_SHAPES_PROFILE_PARAMETER_BYTES: usize = 256;

/// Maximum bytes of Turtle shapes text accepted by `shapes_rules`.
pub const MAX_SHAPES_RULES_SHAPES_BYTES: usize = 1024 * 1024;
/// Maximum input data quads accepted by `shapes_rules`.
pub const MAX_SHAPES_RULES_INPUT_QUADS: usize = 20_000;
/// Maximum inferred triples a `shapes_rules` response may carry.
pub const MAX_SHAPES_RULES_INFERRED: usize = 100_000;
/// Maximum bytes of the inferred N-Triples text in a `shapes_rules` response.
pub const MAX_SHAPES_RULES_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Ceiling (and default) for the term-generating round limit.
pub const MAX_SHAPES_RULES_ROUNDS: u64 = 1_000;
/// Ceiling (and default) for the generated-term budget.
pub const MAX_SHAPES_RULES_GENERATED_TERMS: u64 = 1_000_000;
/// Ceiling (and default) for the stored-fact limit.
pub const MAX_SHAPES_RULES_STORED_FACTS: u64 = 200_000;
/// Ceiling (and default) for the join-step limit.
pub const MAX_SHAPES_RULES_JOIN_STEPS: u64 = 50_000_000;

fn clamp(n: u64) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

/// Parse `text` as Turtle into a frozen state, refusing on parse failure.
fn turtle_state(text: &str, base: Option<&str>) -> Res<crate::LawState> {
    Ok(crate::LawState::parse(
        text.as_bytes(),
        Dialect::Turtle,
        base,
    )?)
}

/// Run the same shape-nesting guard `op_shacl` runs before the evaluator
/// recurses; a parse failure is left to the loader to report.
fn guard_shapes(text: &str, base: Option<&str>) -> Res<()> {
    if let Err(over) = crate::shacl_guard::check_shape_limits_with_base(text, base)
        .or_else(|e| if e.is_parse_failure() { Ok(()) } else { Err(e) })
    {
        return Err(limit(over.limit_name(), over.observed(), over.cap()));
    }
    Ok(())
}

pub(in crate::abi) fn op_shapes_lint(v: &Value) -> Res<Value> {
    let text = str_field(v, "shapes")?;
    check_limit("shapes_lint_bytes", text.len(), MAX_SHAPES_LINT_BYTES)?;
    let base = opt_str_strict(v, "base")?;
    let state = turtle_state(text, base)?;
    check_limit(
        "shapes_lint_quads",
        state.quad_count(),
        MAX_SHAPES_LINT_QUADS,
    )?;
    guard_shapes(text, base)?;
    let report = lint(state.dataset(), &[], None, None, &ShapesImports::new())
        .map_err(|e| Refusal::engine(Dialect::Turtle, e))?;
    check_limit(
        "shapes_lint_results",
        report.shacl_shacl().len() + report.diagnostics().len(),
        MAX_SHAPES_LINT_RESULTS,
    )?;
    let rendered = report.render();
    check_limit(
        "shapes_lint_report_bytes",
        rendered.len(),
        MAX_SHAPES_LINT_REPORT_BYTES,
    )?;
    Ok(json!({
        "clean": report.is_clean(),
        "findings": report.findings(),
        "load_error": report.load_error(),
        "shacl_shacl": report.shacl_shacl().iter().map(|r| json!({
            "focus": r.focus.to_string(),
            "path": r.path.as_ref().map(ToString::to_string),
            "value": r.value.as_ref().map(ToString::to_string),
            "component": r.component,
            "shape": r.source_shape.to_string(),
            "severity": r.severity,
            "messages": r.messages,
            "superseded": r.superseded.map(|s| s.name),
            "diagnosed": r.diagnosed,
        })).collect::<Vec<_>>(),
        "diagnostics": report.diagnostics().iter().map(|d| json!({
            "rule": d.rule,
            "shape": d.shape.to_string(),
            "message": d.message(),
        })).collect::<Vec<_>>(),
        "unexecuted": report.unexecuted().map(<[_]>::len),
        "unanchored_imports": report.unanchored_imports().len(),
        "report": rendered,
    }))
}

const PROFILES: [ShaclProfile; 6] = [
    ShaclProfile::LEGACY,
    ShaclProfile::REC_20170720,
    ShaclProfile::WD_20260918,
    ShaclProfile::ED_20261016,
    ShaclProfile::ED_20261106,
    ShaclProfile::ED_20261126,
];

fn profile_json(p: ShaclProfile) -> Value {
    json!({
        "id": p.id(),
        "core_specification": p.core_specification(),
        "sparql_specification": p.sparql_specification(),
        "xpath_specification": p.xpath_specification(),
        "is_shacl12": p.is_shacl12(),
    })
}

fn purpose_by_name(name: &str) -> Res<QueryPurpose> {
    Ok(match name {
        "select-constraint" => QueryPurpose::SelectConstraint,
        "select-validator" => QueryPurpose::SelectValidator,
        "ask-validator" => QueryPurpose::AskValidator,
        "construct-rule" => QueryPurpose::ConstructRule,
        "global-construct-rule" => QueryPurpose::GlobalConstructRule,
        "function" => QueryPurpose::Function,
        "target-type" => QueryPurpose::TargetType,
        "select-target" => QueryPurpose::SelectTarget,
        "ask-target" => QueryPurpose::AskTarget,
        "select-expression" => QueryPurpose::SelectExpression,
        "scalar-expression" => QueryPurpose::ScalarExpression,
        other => return Err(bad(format!("unknown query purpose `{other}`"))),
    })
}

pub(in crate::abi) fn op_shapes_profile(v: &Value) -> Res<Value> {
    let profile = match opt_str_strict(v, "profile")? {
        Some(id) => ShaclProfile::from_id(id).map_err(|e| bad(e.to_string()))?,
        None => ShaclProfile::LEGACY,
    };
    let mut out = json!({
        "profile": profile_json(profile),
        "profiles": PROFILES.iter().map(|p| profile_json(*p)).collect::<Vec<_>>(),
        "admitted": Value::Null,
        "refusal": Value::Null,
    });
    let Some(query) = opt_str_strict(v, "query")? else {
        return Ok(out);
    };
    check_limit(
        "shapes_profile_query_bytes",
        query.len(),
        MAX_SHAPES_PROFILE_QUERY_BYTES,
    )?;
    let purpose = purpose_by_name(str_field(v, "purpose")?)?;
    let names: Vec<&str> = match v.get("parameters") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => {
            check_limit(
                "shapes_profile_parameters",
                a.len(),
                MAX_SHAPES_PROFILE_PARAMETERS,
            )?;
            let mut names = Vec::with_capacity(a.len());
            for p in a {
                let s = p
                    .as_str()
                    .ok_or_else(|| bad("`parameters` entries must be strings"))?;
                check_limit(
                    "shapes_profile_parameter_bytes",
                    s.len(),
                    MAX_SHAPES_PROFILE_PARAMETER_BYTES,
                )?;
                names.push(s);
            }
            names
        }
        Some(_) => return Err(bad("`parameters` must be an array of strings")),
    };
    let parsed = purrdf::sparql::SparqlParser::new()
        .parse_query(query)
        .map_err(|e| Refusal::engine(Dialect::Sparql, e))?;
    match profile.admit_query(purpose, &parsed, &names) {
        Ok(()) => out["admitted"] = json!(true),
        Err(r) => {
            out["admitted"] = json!(false);
            out["refusal"] = json!({
                "reason": format!("{:?}", r.reason()),
                "variable": r.variable(),
                "message": r.to_string(),
            });
        }
    }
    Ok(out)
}

/// One caller-stated rule limit, defaulting to (and capped at) `max`.
fn rule_limit_arg(v: &Value, key: &str, max: u64) -> Res<u64> {
    let limits = match v.get("limits") {
        None | Some(Value::Null) => return Ok(max),
        Some(l) if l.is_object() => l,
        Some(_) => return Err(bad("`limits` must be an object")),
    };
    match limits.get(key) {
        None | Some(Value::Null) => Ok(max),
        Some(n) => {
            let n = n
                .as_u64()
                .ok_or_else(|| bad(format!("`limits.{key}` must be a non-negative integer")))?;
            if n > max {
                return Err(limit(&format!("shapes_rules_{key}"), clamp(n), clamp(max)));
            }
            Ok(n)
        }
    }
}

fn rules_fail(e: ShapesError) -> Fail {
    match e {
        ShapesError::RuleExecution(x) => match (*x).into_cause() {
            RulesError::LimitExceeded(l) => limit(
                &format!("shacl_rules_{:?}", l.limit()),
                clamp(l.observed()),
                clamp(l.permitted()),
            ),
            other => Refusal::engine(Dialect::Turtle, other).into(),
        },
        ShapesError::Storage(s) => fail_with_details(
            Refusal {
                kind: RefusalKind::ResourceLimit,
                dialect: None,
                engine: None,
                message: format!("shacl rules storage limit: {s:?}").into(),
            },
            json!({"code": "ResourceLimit", "limit": "shacl_rules_storage"}),
        ),
        other => Refusal::engine(Dialect::Turtle, other).into(),
    }
}

pub(in crate::abi) fn op_shapes_rules(v: &Value) -> Res<Value> {
    let text = str_field(v, "shapes")?;
    check_limit(
        "shapes_rules_shapes_bytes",
        text.len(),
        MAX_SHAPES_RULES_SHAPES_BYTES,
    )?;
    let data = state_field(v, "data")?;
    check_limit(
        "shapes_rules_input_quads",
        data.quad_count(),
        MAX_SHAPES_RULES_INPUT_QUADS,
    )?;
    let limits = RuleLimits {
        max_term_generating_rounds: Some(rule_limit_arg(
            v,
            "max_term_generating_rounds",
            MAX_SHAPES_RULES_ROUNDS,
        )?),
        max_generated_terms: Some(rule_limit_arg(
            v,
            "max_generated_terms",
            MAX_SHAPES_RULES_GENERATED_TERMS,
        )?),
        max_stored_facts: Some(rule_limit_arg(
            v,
            "max_stored_facts",
            MAX_SHAPES_RULES_STORED_FACTS,
        )?),
        max_join_steps: Some(rule_limit_arg(
            v,
            "max_join_steps",
            MAX_SHAPES_RULES_JOIN_STEPS,
        )?),
    };
    let base = opt_str_strict(v, "base")?;
    guard_shapes(text, base)?;
    let shapes = crate::law::parse_shapes_selecting_recursion(text, base)
        .map_err(|e| Refusal::engine(Dialect::Turtle, e))?;
    let options = limits.rule_options(LimitKnobs::new(
        "limits.max_term_generating_rounds",
        "limits.max_generated_terms",
        "limits.max_stored_facts",
        "limits.max_join_steps",
    ));
    let inference = run_rules_with_options(
        RuleSource::Shapes(&shapes),
        data.dataset().as_ref(),
        &options,
    )
    .map_err(rules_fail)?;
    check_limit(
        "shapes_rules_inferred",
        inference.inferred().len(),
        MAX_SHAPES_RULES_INFERRED,
    )?;
    let ntriples = inference.inferred_ntriples();
    check_limit(
        "shapes_rules_output_bytes",
        ntriples.len(),
        MAX_SHAPES_RULES_OUTPUT_BYTES,
    )?;
    Ok(json!({
        "inferred": inference.inferred().len(),
        "ntriples": ntriples,
        "contract_hash": inference.contract_hash(),
    }))
}
