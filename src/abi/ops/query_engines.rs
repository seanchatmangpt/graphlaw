use purrdf::{SparqlEngine, SparqlRequest, SparqlResult};
use serde_json::{Value, json};

use super::super::{
    Fail, MAX_DATALOG_DERIVED_FACTS, MAX_DATALOG_FACTS, MAX_DATALOG_JOIN_STEPS,
    MAX_DATALOG_OUTPUT_BYTES, MAX_DATALOG_RULES, Res, bad, check_limit, limit, nquads_of,
    opt_str_strict, state_field, str_field, term_json,
};
use crate::dialect::{Dialect, Engine, Refusal, RefusalKind};

/// Maximum SPARQL query text bytes accepted by `sparql`.
pub const MAX_SPARQL_QUERY_BYTES: usize = 1024 * 1024;
/// Maximum number of `substitutions` pre-bindings accepted by `sparql`.
pub const MAX_SPARQL_SUBSTITUTIONS: usize = 64;
/// Maximum bytes of one substitution literal/IRI/variable name.
pub const MAX_SPARQL_SUBSTITUTION_BYTES: usize = 64 * 1024;
/// Maximum solution rows (or graph quads) returned by `sparql`.
pub const MAX_SPARQL_ROWS: usize = 100_000;
/// Maximum serialized result bytes returned by `sparql`.
pub const MAX_SPARQL_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

/// Maximum ShEx schema text bytes.
pub const MAX_SHEX_SCHEMA_BYTES: usize = 1024 * 1024;
/// Maximum ShEx shape-map text bytes.
pub const MAX_SHEX_MAP_BYTES: usize = 256 * 1024;
/// Maximum bracket nesting depth of a ShEx schema text.
pub const MAX_SHEX_SCHEMA_DEPTH: usize = 512;
/// Maximum assignment-search states per ambiguous neighbourhood (the purrdf default).
pub const MAX_SHEX_MATCHER_STATES: usize = 200_000;
/// Maximum result-shape-map entries returned by `shex`.
pub const MAX_SHEX_ENTRIES: usize = 100_000;

/// Maximum SHACL shapes text bytes.
pub const MAX_SHACL_SHAPES_BYTES: usize = 4 * 1024 * 1024;
/// Maximum inferred N-Quads lines returned by `shacl` rule entailment.
pub const MAX_SHACL_INFERRED_QUADS: usize = 200_000;
/// Maximum inferred N-Quads bytes returned by `shacl` rule entailment.
pub const MAX_SHACL_INFERRED_BYTES: usize = 8 * 1024 * 1024;
/// Maximum stored facts the SHACL-AF rule evaluation may hold.
pub const MAX_SHACL_ENTAIL_STORED_FACTS: usize = 400_000;
/// Maximum join steps the SHACL-AF rule evaluation may take.
pub const MAX_SHACL_ENTAIL_JOIN_STEPS: usize = 50_000_000;
/// Maximum generated terms the SHACL-AF rule evaluation may mint.
pub const MAX_SHACL_ENTAIL_GENERATED_TERMS: usize = 65_536;
/// Maximum term-generating rounds of the SHACL-AF rule evaluation.
pub const MAX_SHACL_ENTAIL_ROUNDS: usize = 16_384;

/// Maximum term-arena bytes of a `datalog` evaluation.
pub const MAX_DATALOG_TERM_ARENA_BYTES: usize = 64 * 1024 * 1024;

/// Optional request field `key`: a non-negative integer no greater than `cap`.
/// Absent -> `None`; non-integer -> `bad`; above `cap` -> typed `ResourceLimit`.
fn opt_capped(v: &Value, key: &str, name: &str, cap: usize) -> Res<Option<usize>> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(n) => {
            let n = n
                .as_u64()
                .ok_or_else(|| bad(format!("`{key}` must be a non-negative integer")))?;
            let n = usize::try_from(n).unwrap_or(usize::MAX);
            check_limit(name, n, cap)?;
            Ok(Some(n))
        }
    }
}

fn substitution(s: &Value) -> Res<(String, purrdf::TermValue)> {
    let var = s
        .get("var")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("substitution needs a string `var`"))?;
    let var = var.trim_start_matches(['?', '$']);
    if var.is_empty() {
        return Err(bad("substitution `var` is empty"));
    }
    check_limit(
        "sparql_substitution_bytes",
        var.len(),
        MAX_SPARQL_SUBSTITUTION_BYTES,
    )?;
    let field = |k: &str| -> Res<Option<&str>> {
        match s.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(t)) => {
                check_limit(
                    "sparql_substitution_bytes",
                    t.len(),
                    MAX_SPARQL_SUBSTITUTION_BYTES,
                )?;
                Ok(Some(t.as_str()))
            }
            Some(_) => Err(bad(format!("substitution `{k}` must be a string"))),
        }
    };
    let term = match (field("iri")?, field("literal")?) {
        (Some(iri), None) => purrdf::TermValue::Iri(iri.to_owned()),
        (None, Some(lex)) => {
            let language = field("lang")?.map(str::to_lowercase);
            let datatype = match (field("datatype")?, &language) {
                (Some(dt), None) => dt.to_owned(),
                (None, Some(_)) => {
                    "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString".to_owned()
                }
                (None, None) => "http://www.w3.org/2001/XMLSchema#string".to_owned(),
                (Some(_), Some(_)) => {
                    return Err(bad("substitution takes `datatype` or `lang`, not both"));
                }
            };
            purrdf::TermValue::Literal {
                lexical_form: lex.to_owned(),
                datatype,
                language,
                direction: None,
            }
        }
        _ => return Err(bad("substitution needs exactly one of `iri` or `literal`")),
    };
    Ok((var.to_owned(), term))
}

pub(in crate::abi) fn op_sparql(v: &Value) -> Res<Value> {
    let data = state_field(v, "data")?;
    let query = str_field(v, "query")?;
    check_limit("sparql_query_bytes", query.len(), MAX_SPARQL_QUERY_BYTES)?;
    let max_rows = opt_capped(v, "max_rows", "sparql_max_rows_request", MAX_SPARQL_ROWS)?
        .unwrap_or(MAX_SPARQL_ROWS);
    let max_bytes = opt_capped(
        v,
        "max_output_bytes",
        "sparql_max_output_bytes_request",
        MAX_SPARQL_OUTPUT_BYTES,
    )?
    .unwrap_or(MAX_SPARQL_OUTPUT_BYTES);
    let subs: Vec<(String, purrdf::TermValue)> = match v.get("substitutions") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => {
            check_limit("sparql_substitutions", a.len(), MAX_SPARQL_SUBSTITUTIONS)?;
            a.iter().map(substitution).collect::<Res<Vec<_>>>()?
        }
        Some(_) => return Err(bad("`substitutions` must be an array")),
    };
    let result = crate::sparql::NativeSparqlEngine::new()
        .query(
            data.dataset(),
            SparqlRequest {
                query,
                base_iri: opt_str_strict(v, "base")?,
                substitutions: &subs,
            },
        )
        .map_err(|e| Refusal::engine(Dialect::Sparql, e))?;
    Ok(match result {
        SparqlResult::Solutions {
            variables, rows, ..
        } => {
            check_limit("sparql_rows", rows.len(), max_rows)?;
            let mut bytes = 0usize;
            let mut out = Vec::with_capacity(rows.len());
            for r in &rows {
                let row: Vec<Value> = r
                    .iter()
                    .map(|c| c.as_ref().map_or(Value::Null, term_json))
                    .collect();
                bytes = bytes.saturating_add(Value::Array(row.clone()).to_string().len());
                check_limit("sparql_output_bytes", bytes, max_bytes)?;
                out.push(Value::Array(row));
            }
            json!({"kind": "solutions", "variables": variables, "rows": out})
        }
        SparqlResult::Graph(g) => {
            check_limit("sparql_rows", g.quad_count(), max_rows)?;
            let nq = nquads_of(&g)?;
            check_limit("sparql_output_bytes", nq.len(), max_bytes)?;
            json!({"kind": "graph", "nquads": nq, "quads": g.quad_count()})
        }
        SparqlResult::Boolean(b) => json!({"kind": "boolean", "value": b}),
    })
}

/// Bracket nesting depth (`{`, `(`, `[`) of `text`; decrements saturate at zero.
/// Skips string literals (single/double quoted, honoring backslash escapes),
/// `<...>` IRI references, and `#` line comments so unbalanced brackets or `#`
/// inside them do not perturb depth.
fn bracket_depth(text: &str) -> usize {
    let bytes = text.as_bytes();
    let (mut i, mut d, mut max) = (0usize, 0usize, 0usize);
    while i < bytes.len() {
        match bytes[i] {
            b'#' => {
                while i < bytes.len() && !matches!(bytes[i], b'\n' | b'\r') {
                    i += 1;
                }
            }
            b'<' => {
                let mut j = i + 1;
                while j < bytes.len() && !matches!(bytes[j], b'>' | b' ' | b'\t' | b'\n' | b'\r') {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'>' {
                    i = j + 1;
                    continue;
                }
            }
            quote @ (b'"' | b'\'') => {
                let triple = i + 2 < bytes.len() && bytes[i + 1] == quote && bytes[i + 2] == quote;
                i += if triple { 3 } else { 1 };
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if triple {
                        if i + 2 < bytes.len()
                            && bytes[i] == quote
                            && bytes[i + 1] == quote
                            && bytes[i + 2] == quote
                        {
                            i += 3;
                            break;
                        }
                    } else if bytes[i] == quote {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            b'{' | b'(' | b'[' => {
                d += 1;
                max = max.max(d);
            }
            b'}' | b')' | b']' => d = d.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    max
}

/// Name the rule-evaluation limit from a purrdf shapes error's debug text.
fn rule_limit_name(dbg: &str) -> Option<&'static str> {
    if !dbg.contains("LimitExceeded") {
        return None;
    }
    Some(if dbg.contains("StoredFacts") {
        "shacl_entail_stored_facts"
    } else if dbg.contains("JoinSteps") {
        "shacl_entail_join_steps"
    } else if dbg.contains("GeneratedTerms") {
        "shacl_entail_generated_terms"
    } else if dbg.contains("TermGeneratingRounds") {
        "shacl_entail_rounds"
    } else {
        "shacl_entail_budget"
    })
}

pub(in crate::abi) fn op_shacl(v: &Value) -> Res<Value> {
    let data = state_field(v, "data")?;
    let shapes_text = str_field(v, "shapes")?;
    check_limit(
        "shacl_shapes_bytes",
        shapes_text.len(),
        MAX_SHACL_SHAPES_BYTES,
    )?;
    // Bound shape-nesting depth / degree / quads / bytes BEFORE the evaluator
    // recurses (see law.rs Step::AdmitShacl for the same guard, rendered
    // there as a SHACL result); here it surfaces as the typed ResourceLimit
    // refusal.
    let base = opt_str_strict(v, "base")?;
    if let Err(over) = crate::shacl_guard::check_shape_limits_with_base(shapes_text, base)
        .or_else(|e| if e.is_parse_failure() { Ok(()) } else { Err(e) })
    {
        return Err(limit(over.limit_name(), over.observed(), over.cap()));
    }
    let shapes =
        crate::law::parse_shapes_selecting_recursion(shapes_text, base).map_err(|e| match e {
            purrdf::shapes::ShapesError::ShaclJs(js) => super::super::fail_with_details(
                Refusal {
                    kind: RefusalKind::ShaclJs,
                    dialect: Some(Dialect::Turtle),
                    engine: Some(Dialect::Turtle.engine()),
                    message: js.message().to_owned().into(),
                },
                json!({"code": "SHACL-JS-REFUSED", "message": js.message()}),
            ),
            other => Fail::from(Refusal::engine(Dialect::Turtle, other)),
        })?;
    let report = crate::shacl::engine::validate_dataset(data.dataset(), &shapes)
        .map_err(|e| Refusal::engine(Dialect::Turtle, e))?;
    // SHACL-AF rules run only under a declared sh:entailment regime (same gate
    // as validation); `inferred` is the N-Quads lines the rules added to the data.
    let inferred: Vec<String> =
        if shapes.rules.entailment || !shapes.rules.entailment_rule_sets.is_empty() {
            let pick = |key: &str, name: &str, cap: usize| -> Res<u64> {
                Ok(opt_capped(v, key, name, cap)?.unwrap_or(cap) as u64)
            };
            let options = purrdf::shapes::RuleOptions::default()
                .with_max_stored_facts(pick(
                    "max_entail_stored_facts",
                    "shacl_entail_stored_facts_request",
                    MAX_SHACL_ENTAIL_STORED_FACTS,
                )?)
                .with_max_join_steps(pick(
                    "max_entail_join_steps",
                    "shacl_entail_join_steps_request",
                    MAX_SHACL_ENTAIL_JOIN_STEPS,
                )?)
                .with_max_generated_terms(pick(
                    "max_entail_generated_terms",
                    "shacl_entail_generated_terms_request",
                    MAX_SHACL_ENTAIL_GENERATED_TERMS,
                )?)
                .with_max_term_generating_rounds(pick(
                    "max_entail_rounds",
                    "shacl_entail_rounds_request",
                    MAX_SHACL_ENTAIL_ROUNDS,
                )?);
            let entailed = purrdf::shapes::run_rules_with_options(
                purrdf::shapes::RuleSource::Shapes(&shapes),
                data.dataset(),
                &options,
            )
            .map(|inf| inf.dataset().clone())
            .map_err(|e| match rule_limit_name(&format!("{e:?}")) {
                Some(name) => super::super::fail_with_details(
                    Refusal {
                        kind: RefusalKind::ResourceLimit,
                        dialect: Some(Dialect::Turtle),
                        engine: Some(Dialect::Turtle.engine()),
                        message: format!("resource limit `{name}` exceeded").into(),
                    },
                    json!({"code": "ResourceLimit", "limit": name}),
                ),
                None => Fail::from(Refusal::engine(Dialect::Turtle, e)),
            })?;
            let base: std::collections::HashSet<String> = nquads_of(data.dataset())?
                .lines()
                .map(str::to_owned)
                .collect();
            let mut out: Vec<String> = nquads_of(&entailed)?
                .lines()
                .filter(|l| !l.is_empty() && !base.contains(*l))
                .map(str::to_owned)
                .collect();
            out.sort();
            out.dedup();
            check_limit("shacl_inferred_quads", out.len(), MAX_SHACL_INFERRED_QUADS)?;
            check_limit(
                "shacl_inferred_bytes",
                out.iter().map(String::len).sum::<usize>(),
                MAX_SHACL_INFERRED_BYTES,
            )?;
            out
        } else {
            Vec::new()
        };
    Ok(json!({
        "conforms": report.conforms,
        "inferred": inferred,
        "results": report.results.iter().map(|r| json!({
            "focus": r.focus_node.to_string(),
            "path": r.result_path.as_ref().map(ToString::to_string),
            "value": r.value.as_ref().map(ToString::to_string),
            "severity": format!("{:?}", r.severity),
            "component": r.source_constraint_component.to_string(),
            "shape": r.source_shape.to_string(),
            "message": r.messages.first().map(|l| l.value().to_string()),
        })).collect::<Vec<_>>(),
    }))
}

pub(in crate::abi) fn op_shex(v: &Value) -> Res<Value> {
    let data = state_field(v, "data")?;
    let text = str_field(v, "schema")?;
    check_limit("shex_schema_bytes", text.len(), MAX_SHEX_SCHEMA_BYTES)?;
    check_limit(
        "shex_schema_depth",
        bracket_depth(text),
        MAX_SHEX_SCHEMA_DEPTH,
    )?;
    let map_text = str_field(v, "map")?;
    check_limit("shex_map_bytes", map_text.len(), MAX_SHEX_MAP_BYTES)?;
    let matcher_states = opt_capped(
        v,
        "max_matcher_states",
        "shex_matcher_states",
        MAX_SHEX_MATCHER_STATES,
    )?
    .unwrap_or(MAX_SHEX_MATCHER_STATES);
    let max_entries = opt_capped(v, "max_entries", "shex_entries_request", MAX_SHEX_ENTRIES)?
        .unwrap_or(MAX_SHEX_ENTRIES);
    let base = opt_str_strict(v, "base")?;
    let (dialect, schema) = match opt_str_strict(v, "schema_dialect")?.unwrap_or("shexc") {
        "shexc" => (Dialect::ShExC, crate::shex::parse_shexc(text, base)),
        "shexj" => (Dialect::ShExJ, crate::shex::parse_shexj(text, base)),
        other => return Err(bad(format!("unknown schema_dialect `{other}`"))),
    };
    let schema = schema.map_err(|e| Refusal::engine(dialect, e))?;
    crate::shex::check_structure(&schema).map_err(|e| Refusal::engine(dialect, e))?;
    let map = crate::shex::validate_shape_map(
        &schema,
        data.dataset(),
        map_text,
        base,
        &crate::shex::ValidationOptions::default()
            .with_matcher_limits(purrdf::shex::MatcherLimits::new(matcher_states as u64)),
    )
    .map_err(|e| Refusal::engine(dialect, e))?;
    check_limit("shex_entries", map.entries.len(), max_entries)?;
    Ok(json!({
        "conforms": map.all_conformant(),
        "entries": map.entries.iter().map(|e| json!({
            "node": term_json(&e.node),
            "shape": format!("{:?}", e.shape),
            "status": format!("{:?}", e.status),
            "reason": e.reason,
        })).collect::<Vec<_>>(),
    }))
}

/// Maximum input quads accepted by `entail`.
pub const ENTAIL_MAX_INPUT_QUADS: usize = 20_000;
/// Maximum estimated closure size (transitive subClassOf/subPropertyOf pairs
/// plus type-propagation) accepted by `entail`.
pub const ENTAIL_MAX_CLOSURE_ESTIMATE: usize = 200_000;

/// Cheap, bounded closure-size estimate; stops counting once `cap` is exceeded.
fn entail_closure_estimate(nq: &str, cap: usize) -> usize {
    use std::collections::{HashMap, HashSet};
    const SUB: [&str; 2] = [
        "<http://www.w3.org/2000/01/rdf-schema#subClassOf>",
        "<http://www.w3.org/2000/01/rdf-schema#subPropertyOf>",
    ];
    const TYPE: &str = "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>";
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut types = 0usize;
    for line in nq.lines() {
        let mut it = line.splitn(3, ' ');
        let (Some(s), Some(p), Some(o)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        if SUB.contains(&p) {
            let o = o.trim_end_matches(" .").split(' ').next().unwrap_or(o);
            adj.entry(s).or_default().push(o);
        } else if p == TYPE {
            types += 1;
        }
    }
    let mut total = 0usize;
    let mut max_reach = 0usize;
    for &start in adj.keys() {
        let mut seen: HashSet<&str> = HashSet::new();
        let mut stack = vec![start];
        while let Some(n) = stack.pop() {
            for &m in adj.get(n).map_or(&[][..], Vec::as_slice) {
                if seen.insert(m) {
                    total += 1;
                    if total > cap {
                        return total;
                    }
                    stack.push(m);
                }
            }
        }
        max_reach = max_reach.max(seen.len());
    }
    total.saturating_add(types.saturating_mul(max_reach))
}

pub(in crate::abi) fn op_entail(v: &Value) -> Res<Value> {
    use crate::entailment::Materialization as M;
    let data = state_field(v, "data")?;
    check_limit(
        "entail_input_quads",
        data.quad_count(),
        ENTAIL_MAX_INPUT_QUADS,
    )?;
    let est = entail_closure_estimate(
        &nquads_of(data.dataset().as_ref())?,
        ENTAIL_MAX_CLOSURE_ESTIMATE,
    );
    check_limit("entail_closure_estimate", est, ENTAIL_MAX_CLOSURE_ESTIMATE)?;
    let plan = match str_field(v, "regime")? {
        "simple" => M::Simple,
        "rdf" => M::Rdf,
        "rdfs" => M::Rdfs,
        "owl-rl" => M::OwlRl,
        "d" => M::D,
        other => return Err(bad(format!("unknown regime `{other}`"))),
    };
    let (closure, _report) = crate::entailment::materialize(data.dataset().as_ref(), plan)
        .map_err(|e| Refusal::engine(Dialect::Turtle, e))?;
    Ok(json!({
        "nquads": nquads_of(&closure)?,
        "added": closure.quad_count().saturating_sub(data.quad_count()),
    }))
}

fn clause_term(t: &Value) -> Res<crate::datalog::clause::ClauseTerm> {
    use crate::datalog::clause::ClauseTerm;
    let s = t.as_str().ok_or_else(|| bad("datalog terms are strings"))?;
    Ok(if let Some(var) = s.strip_prefix('?') {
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

fn atom(t: &Value) -> Res<crate::datalog::clause::ClauseAtom> {
    let [s, p, o] = triple(t)?;
    let p = p
        .as_str()
        .ok_or_else(|| bad("datalog predicate must be an IRI string"))?;
    Ok(crate::datalog::clause::ClauseAtom::positive(
        clause_term(s)?,
        p,
        clause_term(o)?,
    ))
}

fn surface(t: &Value) -> Res<String> {
    let s = t
        .as_str()
        .ok_or_else(|| bad("datalog fact terms are strings"))?;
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

pub(in crate::abi) fn op_datalog(v: &Value) -> Res<Value> {
    use crate::datalog::{
        clause::DlClause,
        seminaive::{BudgetResource, EvalError, EvalOptions, compile, evaluate_guarded},
        store::RelationStore,
    };
    let dl = |e: &dyn std::fmt::Debug| Refusal {
        kind: RefusalKind::EngineRejected,
        dialect: None,
        engine: Some(Engine::PurRdf),
        message: format!("datalog: {e:?}").into(),
    };
    let mut rules = Vec::new();
    let rules_arr = v
        .get("rules")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("missing `rules` array"))?;
    check_limit("datalog_rules", rules_arr.len(), MAX_DATALOG_RULES)?;
    for r in rules_arr {
        let body = r
            .get("body")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("rule needs a `body` array"))?
            .iter()
            .map(atom)
            .collect::<Res<Vec<_>>>()?;
        rules.push(DlClause::datalog(
            atom(r.get("head").ok_or_else(|| bad("rule needs a `head`"))?)?,
            body,
        ));
    }
    let exe = compile(rules).map_err(|e| dl(&e))?;
    let mut facts = RelationStore::new();
    let facts_arr = v
        .get("facts")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("missing `facts` array"))?;
    check_limit("datalog_facts", facts_arr.len(), MAX_DATALOG_FACTS)?;
    for f in facts_arr {
        let [s, p, o] = triple(f)?;
        facts
            .insert(
                &surface(s)?,
                &surface(p)?,
                &surface(o)?,
                RelationStore::DEFAULT_GRAPH,
            )
            .map_err(|e| Refusal {
                kind: RefusalKind::EngineRejected,
                dialect: None,
                engine: Some(Dialect::Turtle.engine()),
                message: format!("datalog fact storage refused: {e}").into(),
            })?;
    }
    let max_derived = opt_capped(
        v,
        "max_derived_facts",
        "datalog_derived_facts_request",
        MAX_DATALOG_DERIVED_FACTS,
    )?
    .unwrap_or(MAX_DATALOG_DERIVED_FACTS);
    let max_steps = opt_capped(
        v,
        "max_join_steps",
        "datalog_join_steps_request",
        usize::try_from(MAX_DATALOG_JOIN_STEPS).unwrap_or(usize::MAX),
    )?
    .map_or(MAX_DATALOG_JOIN_STEPS, |n| n as u64);
    let options = EvalOptions::default()
        .with_round_execution(purrdf::datalog::seminaive::RoundExecution::Sequential)
        .with_max_stored_facts(max_derived as u64)
        .with_max_join_steps(max_steps)
        .with_max_term_arena_bytes(MAX_DATALOG_TERM_ARENA_BYTES as u64);
    let ev = evaluate_guarded(
        &exe,
        facts,
        &purrdf::datalog::guard::NoGuards,
        &options,
        None,
    )
    .map_err(|e| match e {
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
        other => dl(&other).into(),
    })?;
    let all = ev.facts().facts_sorted();
    let mut nquads = String::new();
    for f in &all {
        use std::fmt::Write as _;
        let _ = writeln!(nquads, "{} {} {} .", f.subject, f.predicate, f.object);
        check_limit(
            "datalog_output_bytes",
            nquads.len(),
            MAX_DATALOG_OUTPUT_BYTES,
        )?;
    }
    Ok(json!({
        "count": all.len(),
        "facts": all.iter().map(|f| json!([unsurface(&f.subject), unsurface(&f.predicate), unsurface(&f.object)])).collect::<Vec<_>>(),
        "nquads": nquads,
    }))
}

pub(in crate::abi) fn op_n3(v: &Value) -> Res<Value> {
    let out = crate::law::reason_n3_bounded(str_field(v, "text")?).map_err(|e| match e {
        crate::law::N3Error::Refused(r) => Fail::from(r),
        crate::law::N3Error::Fuse { report } => super::super::fail_with_details(
            Refusal {
                kind: RefusalKind::Fuse,
                dialect: Some(Dialect::N3),
                engine: Some(Dialect::N3.engine()),
                message: report.clone().into(),
            },
            json!({"code": "Fuse", "message": report}),
        ),
        crate::law::N3Error::Limit {
            limit: name,
            observed,
            max,
            ..
        } => limit(name, observed, max),
    })?;
    Ok(json!({"derived": out}))
}
