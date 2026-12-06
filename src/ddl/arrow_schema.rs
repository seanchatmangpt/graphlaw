//! Arrow schema projection (PRD-5). Emits deterministic JSON in the Arrow
//! integration-test JSON schema form: one schema per `Table`, fields in ordinal
//! (column) order. Pure function of `&Model`; no clocks, no unordered iteration.

use super::model::{Column, Model, Table};
use super::refusal::DdlRefusal;

/// Single construction point for the typed refusal of an unmapped XSD datatype.
fn refuse_type(table: &str, column: &str, xsd: &str) -> DdlRefusal {
    DdlRefusal::Unsupported {
        construct: format!("xsd:{xsd} (column {table}.{column})"),
    }
}

fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// XSD local name -> Arrow JSON `type` object.
fn arrow_type(xsd: &str) -> Option<&'static str> {
    Some(match xsd {
        "string" | "anyURI" | "normalizedString" | "token" | "language" => r#"{"name":"utf8"}"#,
        "boolean" => r#"{"name":"bool"}"#,
        "integer" | "long" | "nonNegativeInteger" | "positiveInteger" | "negativeInteger"
        | "nonPositiveInteger" => r#"{"name":"int","bitWidth":64,"isSigned":true}"#,
        "unsignedLong" => r#"{"name":"int","bitWidth":64,"isSigned":false}"#,
        "unsignedInt" => r#"{"name":"int","bitWidth":32,"isSigned":false}"#,
        "unsignedShort" => r#"{"name":"int","bitWidth":16,"isSigned":false}"#,
        "unsignedByte" => r#"{"name":"int","bitWidth":8,"isSigned":false}"#,
        "duration" => r#"{"name":"interval","unit":"MONTH_DAY_NANO"}"#,
        "hexBinary" | "base64Binary" => r#"{"name":"binary"}"#,
        "int" => r#"{"name":"int","bitWidth":32,"isSigned":true}"#,
        "short" => r#"{"name":"int","bitWidth":16,"isSigned":true}"#,
        "byte" => r#"{"name":"int","bitWidth":8,"isSigned":true}"#,
        "double" => r#"{"name":"floatingpoint","precision":"DOUBLE"}"#,
        "float" => r#"{"name":"floatingpoint","precision":"SINGLE"}"#,
        "decimal" => r#"{"name":"decimal","precision":38,"scale":9,"bitWidth":128}"#,
        "date" => r#"{"name":"date","unit":"DAY"}"#,
        "dateTime" | "dateTimeStamp" => r#"{"name":"timestamp","unit":"MICROSECOND"}"#,
        "time" => r#"{"name":"time","unit":"MICROSECOND","bitWidth":64}"#,
        _ => return None,
    })
}

fn field(table: &Table, col: &Column) -> Result<String, DdlRefusal> {
    let ty = arrow_type(&col.xsd).ok_or_else(|| refuse_type(&table.name, &col.name, &col.xsd))?;
    let nullable = !(col.not_null || col.primary_key);
    Ok(format!(
        r#"{{"name":{},"nullable":{},"type":{},"children":[]}}"#,
        json_str(&col.name),
        nullable,
        ty
    ))
}

pub fn emit(m: &Model) -> Result<String, DdlRefusal> {
    crate::ddl::budget::charge(m)?;
    let mut tables = Vec::with_capacity(m.tables.len());
    for t in &m.tables {
        let mut fields = Vec::with_capacity(t.columns.len());
        for c in &t.columns {
            fields.push(field(t, c)?);
        }
        tables.push(format!(
            r#"{{"name":{},"schema":{{"fields":[{}]}}}}"#,
            json_str(&t.name),
            fields.join(",")
        ));
    }
    Ok(format!("{{\"tables\":[{}]}}\n", tables.join(",")))
}
