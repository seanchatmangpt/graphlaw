//! Schema import/emit surface of `purrdf-shapes`, exposed as ABI ops:
//! `shapes_compile` (ontology-aware JSON Schema/OpenAPI compilation with the
//! coverage manifest, class-expression manifest and cache key), `shapes_emit`
//! (compile, then project to LinkML / TypeScript / GraphQL / Pydantic) and
//! `shapes_import` (JSON Schema or LinkML back to SHACL shapes). Every op
//! returns the loss ledger; nothing is silently dropped.
//!
//! No `#[cfg(target_arch)]` gating: the compiler, emitters and importers are
//! pure in-memory transforms (no fs, network, threads), so wasm32-wasip1 runs
//! the same code. Resource ceilings below are count- and byte-based.

use std::collections::BTreeMap;

use purrdf::shapes::{
    GraphqlConfig, LinkmlConfig, Namespaces, PydanticConfig, SchemaCompileError,
    SchemaCompileRequest, SchemaDatatypeMap, SchemaImportConfig, SchemaSurfaceMode,
    TypeScriptConfig, compile_schema_with_class_expressions, emit_graphql, emit_linkml,
    emit_pydantic, emit_typescript, import_json_schema, import_linkml, parse_linkml,
};
use serde_json::{Map, Value, json};

use super::super::{
    Fail, Res, bad, check_limit, fail_with_details, limit, opt_str_strict, str_field,
};
use crate::dialect::{Dialect, Refusal};
use crate::law::LawState;

/// Maximum bytes of SHACL shapes Turtle accepted by `shapes_compile`/`shapes_emit`.
pub const MAX_SHAPES_SCHEMA_SOURCE_BYTES: usize = 1_048_576;
/// Maximum bytes of a schema document accepted by `shapes_import`.
pub const MAX_SHAPES_SCHEMA_IMPORT_BYTES: usize = 4_194_304;
/// Maximum namespace prefixes in one request (compile namespaces or LinkML prefixes).
pub const MAX_SHAPES_SCHEMA_PREFIXES: usize = 256;
/// Maximum quads in the ontology graph of an ontology-complete compilation.
pub const MAX_SHAPES_SCHEMA_ONTOLOGY_QUADS: usize = 50_000;
/// Maximum bytes of generated schema/OpenAPI/package text returned in one response.
pub const MAX_SHAPES_SCHEMA_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Maximum files in one emitted package.
pub const MAX_SHAPES_SCHEMA_ARTIFACTS: usize = 512;
/// Maximum loss-ledger entries returned in one response.
pub const MAX_SHAPES_SCHEMA_LOSSES: usize = 10_000;
/// Maximum node shapes returned by `shapes_import`.
pub const MAX_SHAPES_SCHEMA_IMPORTED_SHAPES: usize = 10_000;

const CODE_COMPILE: &str = "SHAPES-SCHEMA-COMPILE-REFUSED";
const CODE_NAMESPACE: &str = "SHAPES-SCHEMA-NAMESPACE-REFUSED";
const CODE_SHAPES: &str = "SHAPES-SCHEMA-SHAPES-REFUSED";
const CODE_EMIT: &str = "SHAPES-SCHEMA-EMIT-REFUSED";
const CODE_IMPORT: &str = "SHAPES-SCHEMA-IMPORT-REFUSED";

fn refuse(code: &'static str, e: impl std::fmt::Display) -> Fail {
    let msg = e.to_string();
    fail_with_details(
        Refusal::engine_display(Dialect::Turtle, &msg),
        json!({"code": code, "message": msg}),
    )
}

fn compile_fail(e: SchemaCompileError) -> Fail {
    match e {
        SchemaCompileError::LimitExceeded {
            resource,
            limit: max,
            observed,
        } => limit(&format!("shapes_schema_{resource}"), observed, max),
        other => refuse(CODE_COMPILE, other),
    }
}

fn prefix_pairs(v: &Value, key: &str) -> Res<Vec<(String, String)>> {
    let Some(obj) = v.get(key) else {
        return Ok(Vec::new());
    };
    let obj = obj
        .as_object()
        .ok_or_else(|| bad(format!("`{key}` must be an object of prefix -> namespace")))?;
    check_limit(
        "shapes_schema_prefixes",
        obj.len(),
        MAX_SHAPES_SCHEMA_PREFIXES,
    )?;
    obj.iter()
        .map(|(k, val)| {
            val.as_str()
                .map(|s| (k.clone(), s.to_owned()))
                .ok_or_else(|| bad(format!("`{key}.{k}` must be a string")))
        })
        .collect()
}

fn json_of(text: &str) -> Res<Value> {
    serde_json::from_str(text).map_err(|e| refuse(CODE_COMPILE, e))
}

/// Cap-check then render a `LossLedger` (type named by inference only).
macro_rules! ledger_json {
    ($l:expr) => {{
        let l = &$l;
        check_limit(
            "shapes_schema_losses",
            l.entries().len(),
            MAX_SHAPES_SCHEMA_LOSSES,
        )
        .and_then(|()| json_of(&l.render_json()))
    }};
}

fn mode_name(m: SchemaSurfaceMode) -> &'static str {
    match m {
        SchemaSurfaceMode::ShapedOnly => "shaped_only",
        SchemaSurfaceMode::OntologyComplete => "ontology_complete",
    }
}

struct Compiled {
    compilation: purrdf::shapes::SchemaCompilation,
    class_expressions: Option<purrdf::shapes::SchemaClassExpressionReport>,
}

fn compile_inner(v: &Value, want_class_expressions: bool) -> Res<Compiled> {
    let shapes_text = str_field(v, "shapes")?;
    check_limit(
        "shapes_schema_source_bytes",
        shapes_text.len(),
        MAX_SHAPES_SCHEMA_SOURCE_BYTES,
    )?;
    let primary = str_field(v, "primary_prefix")?;
    let ns = Namespaces::new(primary, &prefix_pairs(v, "prefixes")?)
        .map_err(|e| refuse(CODE_NAMESPACE, format!("{e:?}")))?;
    let mode = match opt_str_strict(v, "mode")?.unwrap_or("shaped_only") {
        "shaped_only" => SchemaSurfaceMode::ShapedOnly,
        "ontology_complete" => SchemaSurfaceMode::OntologyComplete,
        other => return Err(bad(format!("unknown mode `{other}`"))),
    };
    let ontology = match (v.get("ontology"), mode) {
        (Some(_), _) => super::super::state_field(v, "ontology")?,
        (None, SchemaSurfaceMode::OntologyComplete) => {
            return Err(bad(
                "mode `ontology_complete` requires an `ontology` data spec",
            ));
        }
        (None, SchemaSurfaceMode::ShapedOnly) => LawState::parse(b"", Dialect::NTriples, None)?,
    };
    check_limit(
        "shapes_schema_ontology_quads",
        ontology.quad_count(),
        MAX_SHAPES_SCHEMA_ONTOLOGY_QUADS,
    )?;
    let base = opt_str_strict(v, "base")?;
    if let Err(over) = crate::shacl_guard::check_shape_limits_with_base(shapes_text, base)
        .or_else(|e| if e.is_parse_failure() { Ok(()) } else { Err(e) })
    {
        return Err(limit(over.limit_name(), over.observed(), over.cap()));
    }
    // The SHACL-JS refusal and every parse failure stay typed.
    let shapes = crate::law::parse_shapes_selecting_recursion(shapes_text, base)
        .map_err(|e| refuse(CODE_SHAPES, format!("{e:?}")))?;
    let request = SchemaCompileRequest::new(&shapes, &ns, ontology.dataset().as_ref(), mode);
    let mut control =
        purrdf::CanonicalizationControl::new(purrdf::rdfc12::RDFC_V2_CORPUS_POLICY, None);
    let (compilation, expressions) =
        compile_schema_with_class_expressions(&request, &mut control).map_err(compile_fail)?;
    let out_bytes = compilation
        .compiled
        .schema_json
        .len()
        .saturating_add(compilation.compiled.openapi_json.len());
    check_limit(
        "shapes_schema_output_bytes",
        out_bytes,
        MAX_SHAPES_SCHEMA_OUTPUT_BYTES,
    )?;
    Ok(Compiled {
        compilation,
        class_expressions: want_class_expressions.then_some(expressions),
    })
}

pub(in crate::abi) fn op_shapes_compile(v: &Value) -> Res<Value> {
    let c = compile_inner(v, true)?;
    let comp = &c.compilation;
    let class_expressions = match &c.class_expressions {
        Some(r) => json_of(&r.to_json())?,
        None => Value::Null,
    };
    Ok(json!({
        "key": comp.key.as_str(),
        "mode": mode_name(comp.coverage.mode),
        "coverage": json_of(&comp.coverage.to_json())?,
        "class_expressions": class_expressions,
        "schema_json": comp.compiled.schema_json,
        "openapi_json": comp.compiled.openapi_json,
        "losses": ledger_json!(comp.compiled.losses)?,
    }))
}

fn artifacts_json(files: &BTreeMap<String, Vec<u8>>) -> Res<Value> {
    check_limit(
        "shapes_schema_artifacts",
        files.len(),
        MAX_SHAPES_SCHEMA_ARTIFACTS,
    )?;
    let total: usize = files.values().map(Vec::len).sum();
    check_limit(
        "shapes_schema_output_bytes",
        total,
        MAX_SHAPES_SCHEMA_OUTPUT_BYTES,
    )?;
    let mut out = Map::new();
    for (path, bytes) in files {
        let text = std::str::from_utf8(bytes)
            .map_err(|e| refuse(CODE_EMIT, format!("artifact `{path}` is not UTF-8: {e}")))?;
        out.insert(path.clone(), Value::String(text.to_owned()));
    }
    Ok(Value::Object(out))
}

pub(in crate::abi) fn op_shapes_emit(v: &Value) -> Res<Value> {
    let format = str_field(v, "format")?;
    if !matches!(format, "linkml" | "typescript" | "graphql" | "pydantic") {
        return Err(bad(format!("unknown emit format `{format}`")));
    }
    let name = str_field(v, "name")?;
    let docstring = str_field(v, "docstring")?;
    let module_doc = opt_str_strict(v, "module_docstring")?.unwrap_or(docstring);
    let c = compile_inner(v, false)?;
    let compiled = &c.compilation.compiled;
    let emit = |e: &dyn std::fmt::Display| refuse(CODE_EMIT, e);
    let (artifacts, losses, extra) = match format {
        "typescript" => {
            let cfg = TypeScriptConfig::new(name, docstring, module_doc).map_err(|e| emit(&e))?;
            let p = emit_typescript(compiled, &cfg).map_err(|e| emit(&e))?;
            (
                artifacts_json(&p.artifacts)?,
                ledger_json!(p.losses)?,
                json!({}),
            )
        }
        "pydantic" => {
            let cfg = PydanticConfig::new(name, docstring, module_doc).map_err(|e| emit(&e))?;
            let p = emit_pydantic(compiled, &cfg).map_err(|e| emit(&e))?;
            (
                artifacts_json(&p.artifacts)?,
                ledger_json!(p.losses)?,
                json!({"model_paths": p.model_paths}),
            )
        }
        "graphql" => {
            let fallback = opt_str_strict(v, "fallback_scalar")?.unwrap_or("JSON");
            let cfg =
                GraphqlConfig::new(name, docstring, module_doc, fallback).map_err(|e| emit(&e))?;
            let p = emit_graphql(compiled, &cfg).map_err(|e| emit(&e))?;
            (
                artifacts_json(&p.artifacts)?,
                ledger_json!(p.losses)?,
                json!({}),
            )
        }
        _ => {
            let lk = v
                .get("linkml")
                .filter(|x| x.is_object())
                .ok_or_else(|| bad("format `linkml` requires a `linkml` object"))?;
            let prefixes: BTreeMap<String, String> =
                prefix_pairs(lk, "prefixes")?.into_iter().collect();
            let cfg = LinkmlConfig::new(
                str_field(lk, "schema_id")?,
                name,
                docstring,
                str_field(lk, "default_prefix")?,
                prefixes,
            )
            .map_err(|e| emit(&e))?;
            let p = emit_linkml(compiled, &cfg).map_err(|e| emit(&e))?;
            check_limit(
                "shapes_schema_output_bytes",
                p.yaml.len(),
                MAX_SHAPES_SCHEMA_OUTPUT_BYTES,
            )?;
            (
                json!({"schema.yaml": p.yaml}),
                ledger_json!(p.losses)?,
                json!({"element_names": p.element_names}),
            )
        }
    };
    Ok(json!({
        "format": format,
        "key": c.compilation.key.as_str(),
        "artifacts": artifacts,
        "details": extra,
        "losses": losses,
        "compile_losses": ledger_json!(compiled.losses)?,
    }))
}

fn datatype_map(v: &Value) -> Res<SchemaDatatypeMap> {
    const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
    let dt = match v.get("datatypes") {
        None | Some(Value::Null) => None,
        Some(d @ Value::Object(_)) => Some(d),
        Some(_) => return Err(bad("`datatypes` must be an object")),
    };
    let pick = |k: &str, default: &str| -> Res<String> {
        match dt.and_then(|d| d.get(k)) {
            None => Ok(format!("{XSD}{default}")),
            Some(Value::String(s)) => Ok(s.clone()),
            Some(_) => Err(bad(format!("`datatypes.{k}` must be a string"))),
        }
    };
    SchemaDatatypeMap::new(
        pick("string", "string")?,
        pick("boolean", "boolean")?,
        pick("integer", "integer")?,
        pick("number", "double")?,
        pick("date_time", "dateTime")?,
        pick("date", "date")?,
        pick("time", "time")?,
        pick("uri", "anyURI")?,
    )
    .map_err(|e| refuse(CODE_IMPORT, e))
}

pub(in crate::abi) fn op_shapes_import(v: &Value) -> Res<Value> {
    let format = str_field(v, "format")?;
    let text = str_field(v, "schema")?;
    check_limit(
        "shapes_schema_import_bytes",
        text.len(),
        MAX_SHAPES_SCHEMA_IMPORT_BYTES,
    )?;
    let primary = str_field(v, "primary_prefix")?;
    let ns = Namespaces::new(primary, &prefix_pairs(v, "prefixes")?)
        .map_err(|e| refuse(CODE_NAMESPACE, format!("{e:?}")))?;
    let cfg = SchemaImportConfig::new(ns, datatype_map(v)?);
    let imported = match format {
        "json_schema" => import_json_schema(text, &cfg).map_err(|e| refuse(CODE_IMPORT, e))?,
        "linkml" => {
            let doc = parse_linkml(text).map_err(|e| refuse(CODE_IMPORT, e))?;
            import_linkml(&doc, &cfg).map_err(|e| refuse(CODE_IMPORT, e))?
        }
        other => return Err(bad(format!("unknown import format `{other}`"))),
    };
    check_limit(
        "shapes_schema_imported_shapes",
        imported.shapes.node_shapes.len(),
        MAX_SHAPES_SCHEMA_IMPORTED_SHAPES,
    )?;
    let shapes: Vec<Value> = imported
        .shapes
        .node_shapes
        .iter()
        .map(|s| {
            json!({
                "id": s.id.to_string(),
                "property_shapes": s.property_shapes.len(),
                "constraints": s.constraints.len(),
            })
        })
        .collect();
    Ok(json!({
        "format": format,
        "shape_count": shapes.len(),
        "shapes": shapes,
        "losses": ledger_json!(imported.losses)?,
    }))
}
