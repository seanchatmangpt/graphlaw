//! Pure, bounded `purrdf-core` utilities exposed over the JSON ABI:
//! `describe` (symmetric CBD), `dataset_statistics`, `sssom_parse`,
//! `sssom_serialize`, `imports_closure` (offline only).
//!
//! Not exposed: `content_id` (whole-dataset identity is the `canonical` op),
//! `graph_roles` and `cover` (module not re-exported by the `purrdf` facade;
//! `cover` also needs original source bytes).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::{Value, json};

use super::super::{
    Res, bad, check_limit, nquads_of, opt_str_strict, state_field, state_of, str_field,
};
use crate::dialect::{Engine, Refusal, RefusalKind};

/// Most input quads accepted by `describe`, `dataset_statistics` and each
/// `imports_closure` document.
pub const MAX_CORE_INPUT_QUADS: usize = 200_000;
/// Most bytes of N-Quads `describe` will return.
pub const MAX_CORE_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Most bytes of SSSOM TSV accepted by `sssom_parse`.
pub const MAX_SSSOM_BYTES: usize = 4 * 1024 * 1024;
/// Most SSSOM mappings accepted or produced by one request.
pub const MAX_SSSOM_MAPPINGS: usize = 100_000;
/// Most bytes of TSV `sssom_serialize` will return.
pub const MAX_SSSOM_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Most documents supplied to one `imports_closure` request.
pub const MAX_IMPORT_DOCUMENTS: usize = 64;
/// Most import edges collected by one `imports_closure` request.
pub const MAX_IMPORT_EDGES: usize = 10_000;

const OWL_IMPORTS: &str = "<http://www.w3.org/2002/07/owl#imports>";

fn core_refusal(what: &str, e: &dyn std::fmt::Debug) -> Refusal {
    Refusal {
        kind: RefusalKind::EngineRejected,
        dialect: None,
        engine: Some(Engine::PurRdf),
        message: format!("{what}: {e:?}").into(),
    }
}

pub(in crate::abi) fn op_describe(v: &Value) -> Res<Value> {
    let data = state_field(v, "data")?;
    check_limit("core_input_quads", data.quad_count(), MAX_CORE_INPUT_QUADS)?;
    let subject = str_field(v, "subject")?;
    let described = purrdf::describe::describe(data.dataset(), subject)
        .map_err(|e| core_refusal("describe", &e))?;
    let nquads = nquads_of(&described)?;
    check_limit("core_output_bytes", nquads.len(), MAX_CORE_OUTPUT_BYTES)?;
    Ok(json!({"nquads": nquads, "quads": described.quad_count()}))
}

/// Split one canonical N-Quads line into (subject, predicate, object, graph).
fn quad_terms(line: &str) -> Option<(&str, &str, &str, Option<&str>)> {
    let line = line.trim_end().strip_suffix('.')?.trim_end();
    let (s, rest) = line.split_once(' ')?;
    let (p, rest) = rest.split_once(' ')?;
    let rest = rest.trim_start();
    if rest.starts_with("<<") {
        return Some((s, p, rest, None));
    }
    let obj_end = if rest.starts_with('"') {
        let b = rest.as_bytes();
        let mut i = 1;
        while i < b.len() {
            match b[i] {
                b'\\' => i += 2,
                b'"' => break,
                _ => i += 1,
            }
        }
        // Skip a datatype / language suffix (no spaces inside it).
        let after = rest.get(i + 1..)?;
        i + 1 + after.find(' ').unwrap_or(after.len())
    } else {
        rest.find(' ').unwrap_or(rest.len())
    };
    let o = rest.get(..obj_end)?;
    let g = rest.get(obj_end..)?.trim();
    Some((s, p, o, if g.is_empty() { None } else { Some(g) }))
}

pub(in crate::abi) fn op_dataset_statistics(v: &Value) -> Res<Value> {
    let data = state_field(v, "data")?;
    check_limit("core_input_quads", data.quad_count(), MAX_CORE_INPUT_QUADS)?;
    let nq = nquads_of(data.dataset())?;
    let (mut s, mut p, mut o, mut g) = (
        HashSet::new(),
        HashSet::new(),
        HashSet::new(),
        BTreeSet::new(),
    );
    let mut default_graph_quads = 0usize;
    let mut lines = 0usize;
    let mut per_pred: BTreeMap<&str, usize> = BTreeMap::new();
    for line in nq.lines().filter(|l| !l.trim().is_empty()) {
        let Some((ls, lp, lo, lg)) = quad_terms(line) else {
            return Err(bad(format!("unparseable canonical line: {line}")));
        };
        lines += 1;
        s.insert(ls);
        p.insert(lp);
        o.insert(lo);
        *per_pred.entry(lp).or_default() += 1;
        match lg {
            Some(name) => {
                g.insert(name);
            }
            None => default_graph_quads += 1,
        }
    }
    Ok(json!({
        "quads": data.quad_count(),
        "terms": data.dataset().term_count(),
        "serialized_statements": lines,
        "distinct_subjects": s.len(),
        "distinct_predicates": p.len(),
        "distinct_objects": o.len(),
        "named_graphs": g.iter().collect::<Vec<_>>(),
        "default_graph_quads": default_graph_quads,
        "predicate_counts": per_pred,
    }))
}

fn set_to_json(set: &purrdf::sssom::SssomMappingSet) -> Value {
    json!({
        "meta": {
            "mapping_set_id": set.meta.mapping_set_id,
            "mapping_set_version": set.meta.mapping_set_version,
            "license": set.meta.license,
            "mapping_tool": set.meta.mapping_tool,
            "mapping_tool_version": set.meta.mapping_tool_version,
            "mapping_date": set.meta.mapping_date,
            "comment": set.meta.comment,
            "curie_map": set.meta.curie_map,
            "extra": set.meta.extra,
        },
        "mappings": set.mappings.iter().map(|m| json!({
            "subject_id": m.subject_id,
            "subject_label": m.subject_label,
            "predicate_id": m.predicate_id,
            "object_id": m.object_id,
            "object_label": m.object_label,
            "mapping_justification": m.mapping_justification,
            "confidence": m.confidence,
            "comment": m.comment,
            "extras": m.extras,
        })).collect::<Vec<_>>(),
    })
}

fn opt_bool(v: &Value, key: &str) -> Res<bool> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(bad(format!("`{key}` must be a boolean"))),
    }
}

pub(in crate::abi) fn op_sssom_parse(v: &Value) -> Res<Value> {
    let text = str_field(v, "text")?;
    check_limit("sssom_bytes", text.len(), MAX_SSSOM_BYTES)?;
    let set = purrdf::sssom::parse_tsv(text).map_err(|e| core_refusal("sssom_parse", &e))?;
    check_limit("sssom_mappings", set.mappings.len(), MAX_SSSOM_MAPPINGS)?;
    let diagnostics: Vec<Value> = purrdf::sssom::validate(&set)
        .iter()
        .map(|d| {
            json!({
                "severity": format!("{:?}", d.severity),
                "code": d.code,
                "message": d.message,
                "instance": d.instance,
                "check": d.check,
            })
        })
        .collect();
    let mut out = set_to_json(&set);
    out["diagnostics"] = Value::Array(diagnostics);
    if opt_bool(v, "rdf")? {
        let quads = purrdf::sssom::to_rdf(&set);
        let ds = purrdf::dataset_from_quads(&quads).map_err(|e| core_refusal("sssom_rdf", &e))?;
        let nq = nquads_of(&ds)?;
        check_limit("core_output_bytes", nq.len(), MAX_CORE_OUTPUT_BYTES)?;
        out["nquads"] = Value::String(nq);
    }
    Ok(out)
}

fn str_map(v: Option<&Value>, what: &str) -> Res<BTreeMap<String, String>> {
    let Some(v) = v.filter(|x| !x.is_null()) else {
        return Ok(BTreeMap::new());
    };
    let obj = v
        .as_object()
        .ok_or_else(|| bad(format!("`{what}` must be an object of strings")))?;
    obj.iter()
        .map(|(k, val)| {
            val.as_str()
                .map(|s| (k.clone(), s.to_owned()))
                .ok_or_else(|| bad(format!("`{what}.{k}` must be a string")))
        })
        .collect()
}

fn opt_owned(v: &Value, k: &str) -> Res<Option<String>> {
    Ok(opt_str_strict(v, k)?.map(str::to_owned))
}

fn req_owned(v: &Value, k: &str) -> Res<String> {
    Ok(str_field(v, k)?.to_owned())
}

pub(in crate::abi) fn op_sssom_serialize(v: &Value) -> Res<Value> {
    use purrdf::sssom::{SssomMapping, SssomMappingSet, SssomMeta};
    let arr = v
        .get("mappings")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("missing `mappings` array"))?;
    check_limit("sssom_mappings", arr.len(), MAX_SSSOM_MAPPINGS)?;
    let empty_meta = json!({});
    let meta_v = match v.get("meta") {
        None | Some(Value::Null) => &empty_meta,
        Some(m) if m.is_object() => m,
        Some(_) => return Err(bad("`meta` must be an object")),
    };
    let meta = SssomMeta {
        mapping_set_id: opt_owned(meta_v, "mapping_set_id")?,
        mapping_set_version: opt_owned(meta_v, "mapping_set_version")?,
        license: opt_owned(meta_v, "license")?,
        mapping_tool: opt_owned(meta_v, "mapping_tool")?,
        mapping_tool_version: opt_owned(meta_v, "mapping_tool_version")?,
        mapping_date: opt_owned(meta_v, "mapping_date")?,
        comment: opt_owned(meta_v, "comment")?,
        curie_map: str_map(meta_v.get("curie_map"), "meta.curie_map")?,
        extra: str_map(meta_v.get("extra"), "meta.extra")?,
    };
    let mut mappings = Vec::with_capacity(arr.len());
    for m in arr {
        mappings.push(SssomMapping {
            subject_id: req_owned(m, "subject_id")?,
            subject_label: opt_owned(m, "subject_label")?,
            predicate_id: req_owned(m, "predicate_id")?,
            object_id: req_owned(m, "object_id")?,
            object_label: opt_owned(m, "object_label")?,
            mapping_justification: req_owned(m, "mapping_justification")?,
            confidence: match m.get("confidence") {
                None | Some(Value::Null) => None,
                Some(c) => Some(
                    c.as_f64()
                        .ok_or_else(|| bad("`confidence` must be a number"))?,
                ),
            },
            comment: opt_owned(m, "comment")?,
            extras: str_map(m.get("extras"), "extras")?,
        });
    }
    let tsv = purrdf::sssom::serialize_tsv(&SssomMappingSet::new(meta, mappings));
    check_limit("sssom_output_bytes", tsv.len(), MAX_SSSOM_OUTPUT_BYTES)?;
    Ok(json!({"text": tsv}))
}

/// `owl:imports` edges `(importing subject, imported IRI)` of one document.
fn import_edges(nq: &str) -> Vec<(String, String)> {
    nq.lines()
        .filter_map(quad_terms)
        .filter(|(_, p, _, _)| *p == OWL_IMPORTS)
        .filter_map(|(s, _, o, _)| {
            let iri = o.strip_prefix('<')?.strip_suffix('>')?;
            let from = s
                .strip_prefix('<')
                .and_then(|x| x.strip_suffix('>'))
                .unwrap_or(s);
            Some((from.to_owned(), iri.to_owned()))
        })
        .collect()
}

pub(in crate::abi) fn op_imports_closure(v: &Value) -> Res<Value> {
    if opt_bool(v, "fetch")? {
        return Err(bad(
            "imports_closure never fetches remote documents; supply them in `documents`",
        ));
    }
    let root = state_field(v, "data")?;
    check_limit("core_input_quads", root.quad_count(), MAX_CORE_INPUT_QUADS)?;
    let docs = match v.get("documents") {
        None | Some(Value::Null) => None,
        Some(d) => Some(
            d.as_object()
                .ok_or_else(|| bad("`documents` must be an object {iri: data spec}"))?,
        ),
    };
    if let Some(d) = docs {
        check_limit("import_documents", d.len(), MAX_IMPORT_DOCUMENTS)?;
    }
    let mut edges: Vec<(String, String)> = Vec::new();
    let mut queue: Vec<String> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut order: Vec<String> = Vec::new();
    let mut unresolved: BTreeSet<String> = BTreeSet::new();
    fn push_edges(
        found: Vec<(String, String)>,
        edges: &mut Vec<(String, String)>,
        seen: &mut BTreeSet<String>,
        queue: &mut Vec<String>,
    ) -> Res<()> {
        for (from, to) in found {
            edges.push((from, to.clone()));
            check_limit("import_edges", edges.len(), MAX_IMPORT_EDGES)?;
            if seen.insert(to.clone()) {
                queue.push(to);
            }
        }
        Ok(())
    }
    push_edges(
        import_edges(&nquads_of(root.dataset())?),
        &mut edges,
        &mut seen,
        &mut queue,
    )?;
    let mut cursor = 0usize;
    while cursor < queue.len() {
        let iri = queue[cursor].clone();
        cursor += 1;
        match docs.and_then(|d| d.get(&iri)) {
            None => {
                unresolved.insert(iri);
            }
            Some(spec) => {
                if !spec.is_object() {
                    return Err(bad(format!("document `{iri}` must be a data spec object")));
                }
                let st = state_of(spec)?;
                check_limit("core_input_quads", st.quad_count(), MAX_CORE_INPUT_QUADS)?;
                order.push(iri);
                push_edges(
                    import_edges(&nquads_of(st.dataset())?),
                    &mut edges,
                    &mut seen,
                    &mut queue,
                )?;
            }
        }
    }
    Ok(json!({
        "resolved": order,
        "unresolved": unresolved,
        "edges": edges.iter().map(|(f, t)| json!([f, t])).collect::<Vec<_>>(),
    }))
}
