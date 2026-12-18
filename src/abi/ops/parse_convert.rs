use serde_json::{Value, json};

use super::super::{
    Res, bad, check_limit, dialect_by_name, opt_str_strict, spec_dialect, str_field,
};
use super::core_utils::{MAX_CORE_INPUT_QUADS, MAX_CORE_OUTPUT_BYTES};
use crate::dialect::{Dialect, Refusal, check};
use crate::law::LawState;

pub(in crate::abi) fn op_parse(v: &Value) -> Res<Value> {
    let text = str_field(v, "text")?;
    let dialect = spec_dialect(v)?;
    let base = opt_str_strict(v, "base")?;
    // SQL-in-RDF is Turtle plus a closed-world shape check. The shape check
    // has to run before the dataset parse, or a malformed statement would
    // still receive a canonical id.
    if dialect == Dialect::SqlRdf {
        check(text.as_bytes(), dialect, base)?;
    }
    if dialect.media_type().is_some() {
        let s = LawState::parse(text.as_bytes(), dialect, base)?;
        return Ok(
            json!({"dialect": format!("{dialect:?}"), "quads": s.quad_count(), "id": s.id()}),
        );
    }
    check(text.as_bytes(), dialect, base)?;
    Ok(json!({"dialect": format!("{dialect:?}"), "valid": true}))
}

pub(in crate::abi) fn op_convert(v: &Value) -> Res<Value> {
    let s = LawState::parse(
        str_field(v, "text")?.as_bytes(),
        spec_dialect(v)?,
        opt_str_strict(v, "base")?,
    )?;
    check_limit("convert_input_quads", s.quad_count(), MAX_CORE_INPUT_QUADS)?;
    let to = dialect_by_name(str_field(v, "to")?)?;
    let media = to
        .media_type()
        .ok_or_else(|| bad("`to` must be an RDF dialect"))?;
    let bytes = purrdf::serialize_dataset(s.dataset(), media, purrdf::SerializeGraph::Dataset)
        .map_err(|e| Refusal::engine(to, e))?;
    check_limit("convert_output_bytes", bytes.len(), MAX_CORE_OUTPUT_BYTES)?;
    Ok(json!({"text": String::from_utf8(bytes).map_err(|e| Refusal::engine(to, e))?, "id": s.id()}))
}
