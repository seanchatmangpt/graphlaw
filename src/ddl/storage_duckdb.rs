//! frozen-duckdb `.ddl` emitter (PRD-5). Pure function of `&Model`: tables are
//! ordered so every foreign-key target precedes its referrer (ties broken by
//! table name), so the output executes top to bottom on a fresh database.

use super::model::{Column, Model, Table};
use super::refusal::DdlRefusal;

/// Single construction point for refusals from this emitter.
fn refuse(construct: &str, detail: String) -> DdlRefusal {
    if construct == "datatype" {
        DdlRefusal::Unsupported { construct: detail }
    } else {
        DdlRefusal::Malformed {
            detail: format!("{construct}: {detail}"),
        }
    }
}

fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// XSD local name to DuckDB type. Unknown datatypes are refused, never defaulted.
fn duck_type(xsd: &str) -> Option<&'static str> {
    Some(match xsd {
        "string" | "normalizedString" | "token" | "anyURI" | "language" => "VARCHAR",
        "integer" | "long" | "nonNegativeInteger" | "positiveInteger" | "negativeInteger"
        | "nonPositiveInteger" => "BIGINT",
        "int" => "INTEGER",
        "short" => "SMALLINT",
        "byte" => "TINYINT",
        "unsignedLong" => "UBIGINT",
        "unsignedInt" => "UINTEGER",
        "unsignedShort" => "USMALLINT",
        "unsignedByte" => "UTINYINT",
        "decimal" => "DECIMAL(38,9)",
        "double" => "DOUBLE",
        "float" => "FLOAT",
        "boolean" => "BOOLEAN",
        "date" => "DATE",
        "dateTime" | "dateTimeStamp" => "TIMESTAMP",
        "time" => "TIME",
        "duration" => "INTERVAL",
        "hexBinary" | "base64Binary" => "BLOB",
        _ => return None,
    })
}

fn find_table<'a>(model: &'a Model, name: &str) -> Option<&'a Table> {
    model.tables.iter().find(|t| t.name == name)
}

fn validate(model: &Model) -> Result<(), DdlRefusal> {
    if model.name.chars().any(|c| matches!(c, '\n' | '\r' | '\0')) {
        return Err(refuse(
            "model",
            "model name contains control character (\\n, \\r, or \\0)".into(),
        ));
    }
    for (i, t) in model.tables.iter().enumerate() {
        if t.name.is_empty() {
            return Err(refuse("table", "empty table name".into()));
        }
        if t.name.contains('\0') {
            return Err(refuse("table", "table name contains NUL byte".into()));
        }
        if model.tables[..i].iter().any(|o| o.name == t.name) {
            return Err(refuse("table", format!("duplicate table {}", t.name)));
        }
        if t.columns.is_empty() {
            return Err(refuse("table", format!("table {} has no columns", t.name)));
        }
        for (j, c) in t.columns.iter().enumerate() {
            if c.name.is_empty() {
                return Err(refuse("column", format!("empty column name in {}", t.name)));
            }
            if c.name.contains('\0') {
                return Err(refuse(
                    "column",
                    format!("column name in {} contains NUL byte", t.name),
                ));
            }
            if t.columns[..j].iter().any(|o| o.name == c.name) {
                return Err(refuse(
                    "column",
                    format!("duplicate column {}.{}", t.name, c.name),
                ));
            }
            if duck_type(&c.xsd).is_none() {
                return Err(refuse(
                    "datatype",
                    format!("xsd:{} on {}.{} has no DuckDB type", c.xsd, t.name, c.name),
                ));
            }
        }
    }
    for t in &model.tables {
        for c in &t.columns {
            if let Some((rt, rc)) = &c.references {
                let target = find_table(model, rt).ok_or_else(|| {
                    refuse(
                        "foreign-key",
                        format!("{}.{} references missing table {}", t.name, c.name, rt),
                    )
                })?;
                let pk_cols: Vec<&Column> =
                    target.columns.iter().filter(|x| x.primary_key).collect();
                let ok = pk_cols.len() == 1 && pk_cols[0].name == *rc;
                if !ok {
                    return Err(refuse(
                        "foreign-key",
                        format!(
                            "{}.{} references {}.{}, which is not the sole primary key",
                            t.name, c.name, rt, rc
                        ),
                    ));
                }
                if duck_type(&c.xsd) != duck_type(&pk_cols[0].xsd) {
                    return Err(refuse(
                        "foreign-key",
                        format!(
                            "{}.{} (xsd:{}) references {}.{} (xsd:{}) with incompatible DuckDB type",
                            t.name, c.name, c.xsd, rt, rc, pk_cols[0].xsd
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Deterministic dependency order: repeatedly take the name-sorted tables whose
/// non-self FK targets are already emitted. A cycle is refused.
fn ordered(model: &Model) -> Result<Vec<&Table>, DdlRefusal> {
    let mut remaining: Vec<&Table> = model.tables.iter().collect();
    remaining.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out: Vec<&Table> = Vec::with_capacity(remaining.len());
    while !remaining.is_empty() {
        let pos = remaining.iter().position(|t| {
            t.columns.iter().all(|c| match &c.references {
                Some((rt, _)) => *rt == t.name || out.iter().any(|d| d.name == *rt),
                None => true,
            })
        });
        match pos {
            Some(p) => out.push(remaining.remove(p)),
            None => {
                let names: Vec<&str> = remaining.iter().map(|t| t.name.as_str()).collect();
                return Err(refuse(
                    "foreign-key",
                    format!("foreign-key cycle among tables {}", names.join(", ")),
                ));
            }
        }
    }
    Ok(out)
}

fn emit_table(t: &Table) -> Result<String, DdlRefusal> {
    let pk: Vec<&Column> = t.columns.iter().filter(|c| c.primary_key).collect();
    let single_pk = pk.len() == 1;
    let mut lines: Vec<String> = Vec::new();
    for c in &t.columns {
        let ty = duck_type(&c.xsd)
            .ok_or_else(|| refuse("datatype", format!("xsd:{} unmapped", c.xsd)))?;
        let mut l = format!("  {} {}", quote_ident(&c.name), ty);
        if single_pk && c.primary_key {
            l.push_str(" PRIMARY KEY");
        } else if c.not_null || c.primary_key {
            l.push_str(" NOT NULL");
        }
        lines.push(l);
    }
    if pk.len() > 1 {
        let cols: Vec<String> = pk.iter().map(|c| quote_ident(&c.name)).collect();
        lines.push(format!("  PRIMARY KEY ({})", cols.join(", ")));
    }
    for c in &t.columns {
        if let Some((rt, rc)) = &c.references {
            lines.push(format!(
                "  FOREIGN KEY ({}) REFERENCES {} ({})",
                quote_ident(&c.name),
                quote_ident(rt),
                quote_ident(rc)
            ));
        }
    }
    Ok(format!(
        "CREATE TABLE {} (\n{}\n);\n",
        quote_ident(&t.name),
        lines.join(",\n")
    ))
}

/// Emit frozen-duckdb DDL for every table in the model.
pub fn emit(model: &Model) -> Result<String, DdlRefusal> {
    crate::ddl::budget::charge(model)?;
    validate(model)?;
    let mut out = format!("-- graphlaw ddl: duckdb storage for {}\n", model.name);
    for t in ordered(model)? {
        out.push_str(&emit_table(t)?);
    }
    Ok(out)
}
