//! PostgreSQL `CREATE TABLE` projection of `Model::tables` (PRD-5).
//!
//! Pure function of `&Model`: tables are emitted in dependency order (referenced
//! tables first, ties broken by table name); columns keep declared order.
//! Every identifier is double-quoted. Unprojectable input is a typed refusal.

use std::collections::BTreeMap;

use super::model::{Column, Model, Table};
use super::refusal::DdlRefusal;

fn refuse(construct: String) -> DdlRefusal {
    DdlRefusal::Unsupported { construct }
}

fn malformed(detail: String) -> DdlRefusal {
    DdlRefusal::Malformed { detail }
}

/// Double-quote an identifier (`"` doubled). Empty or NUL-bearing names refuse.
fn quote_ident(name: &str) -> Result<String, DdlRefusal> {
    if name.is_empty() || name.contains('\0') {
        return Err(malformed(format!("unquotable identifier {name:?}")));
    }
    Ok(format!("\"{}\"", name.replace('"', "\"\"")))
}

/// Every XSD local name this emitter maps. Must equal the DuckDB emitter's set
/// (`storage_duckdb`), asserted by `tests/ddl_postgres_court.rs`.
pub const SUPPORTED_XSD: &[&str] = &[
    "string",
    "normalizedString",
    "token",
    "anyURI",
    "language",
    "integer",
    "long",
    "int",
    "short",
    "byte",
    "nonNegativeInteger",
    "positiveInteger",
    "negativeInteger",
    "nonPositiveInteger",
    "unsignedLong",
    "unsignedInt",
    "unsignedShort",
    "unsignedByte",
    "decimal",
    "double",
    "float",
    "boolean",
    "date",
    "dateTime",
    "dateTimeStamp",
    "time",
    "duration",
    "hexBinary",
    "base64Binary",
];

/// XSD local name -> (PostgreSQL type, optional CHECK predicate template with `{c}`).
/// PostgreSQL has no unsigned integers: value-space bounds become CHECKs.
fn xsd_type(xsd: &str) -> Result<(&'static str, Option<&'static str>), DdlRefusal> {
    Ok(match xsd {
        "string" | "normalizedString" | "token" | "anyURI" | "language" => ("TEXT", None),
        "integer" | "long" => ("BIGINT", None),
        "int" => ("INTEGER", None),
        "short" => ("SMALLINT", None),
        "byte" => ("SMALLINT", Some("{c} BETWEEN -128 AND 127")),
        "nonNegativeInteger" => ("BIGINT", Some("{c} >= 0")),
        "positiveInteger" => ("BIGINT", Some("{c} > 0")),
        "negativeInteger" => ("BIGINT", Some("{c} < 0")),
        "nonPositiveInteger" => ("BIGINT", Some("{c} <= 0")),
        "unsignedLong" => (
            "NUMERIC(20,0)",
            Some("{c} BETWEEN 0 AND 18446744073709551615"),
        ),
        "unsignedInt" => ("BIGINT", Some("{c} BETWEEN 0 AND 4294967295")),
        "unsignedShort" => ("INTEGER", Some("{c} BETWEEN 0 AND 65535")),
        "unsignedByte" => ("SMALLINT", Some("{c} BETWEEN 0 AND 255")),
        "decimal" => ("NUMERIC(38,9)", None),
        "double" => ("DOUBLE PRECISION", None),
        "float" => ("REAL", None),
        "boolean" => ("BOOLEAN", None),
        "date" => ("DATE", None),
        "dateTime" | "dateTimeStamp" => ("TIMESTAMP", None),
        "time" => ("TIME", None),
        "duration" => ("INTERVAL", None),
        "hexBinary" | "base64Binary" => ("BYTEA", None),
        other => return Err(refuse(format!("xsd:{other}"))),
    })
}

fn column_def(col: &Column) -> Result<String, DdlRefusal> {
    let q = quote_ident(&col.name)?;
    let (ty, check) = xsd_type(&col.xsd)?;
    let mut out = format!("  {q} {ty}");
    if col.not_null || col.primary_key {
        out.push_str(" NOT NULL");
    }
    if let Some(tpl) = check {
        out.push_str(&format!(" CHECK ({})", tpl.replace("{c}", &q)));
    } else if col.primary_key && ty == "TEXT" {
        // A text key that is the empty string is not an identity.
        out.push_str(&format!(" CHECK (char_length({q}) > 0)"));
    }
    Ok(out)
}

fn validate(model: &Model) -> Result<(), DdlRefusal> {
    let mut by_name: BTreeMap<&str, &Table> = BTreeMap::new();
    for t in &model.tables {
        if t.columns.is_empty() {
            return Err(malformed(format!("table {:?} has no columns", t.name)));
        }
        if by_name.insert(t.name.as_str(), t).is_some() {
            return Err(malformed(format!("duplicate table {:?}", t.name)));
        }
        let mut seen: BTreeMap<&str, ()> = BTreeMap::new();
        for c in &t.columns {
            if seen.insert(c.name.as_str(), ()).is_some() {
                return Err(malformed(format!(
                    "duplicate column {:?}.{:?}",
                    t.name, c.name
                )));
            }
        }
    }
    for t in &model.tables {
        for c in &t.columns {
            if let Some((rt, rc)) = &c.references {
                let target = by_name.get(rt.as_str()).ok_or_else(|| {
                    malformed(format!(
                        "{}.{} references unknown table {rt:?}",
                        t.name, c.name
                    ))
                })?;
                let tcol = target
                    .columns
                    .iter()
                    .find(|x| &x.name == rc)
                    .ok_or_else(|| {
                        malformed(format!(
                            "{}.{} references unknown column {rt}.{rc}",
                            t.name, c.name
                        ))
                    })?;
                let pk_count = target.columns.iter().filter(|x| x.primary_key).count();
                if !tcol.primary_key || pk_count != 1 {
                    return Err(malformed(format!(
                        "{}.{} references {rt}.{rc}, which is not a single-column primary key",
                        t.name, c.name
                    )));
                }
                if xsd_type(&c.xsd)?.0 != xsd_type(&tcol.xsd)?.0 {
                    return Err(malformed(format!(
                        "{}.{} type differs from referenced {rt}.{rc}",
                        t.name, c.name
                    )));
                }
            }
        }
    }
    Ok(())
}

/// Dependency order: repeatedly take the name-smallest table whose non-self
/// references are already emitted. A cycle is a typed refusal.
fn ordered(model: &Model) -> Result<Vec<&Table>, DdlRefusal> {
    let mut remaining: Vec<&Table> = model.tables.iter().collect();
    remaining.sort_by(|a, b| a.name.cmp(&b.name));
    let mut done: Vec<&Table> = Vec::with_capacity(remaining.len());
    while !remaining.is_empty() {
        let pos = remaining.iter().position(|t| {
            t.columns.iter().all(|c| match &c.references {
                Some((rt, _)) => rt == &t.name || done.iter().any(|d| &d.name == rt),
                None => true,
            })
        });
        match pos {
            Some(i) => done.push(remaining.remove(i)),
            None => {
                return Err(malformed(format!(
                    "foreign-key cycle among tables starting at {:?}",
                    remaining[0].name
                )));
            }
        }
    }
    Ok(done)
}

/// Emit PostgreSQL DDL for every table in `model`.
pub fn emit(model: &Model) -> Result<String, DdlRefusal> {
    crate::ddl::budget::charge(model)?;
    validate(model)?;
    let mut out = String::new();
    for t in ordered(model)? {
        let mut lines: Vec<String> = Vec::new();
        for c in &t.columns {
            lines.push(column_def(c)?);
        }
        let pks: Vec<String> = t
            .columns
            .iter()
            .filter(|c| c.primary_key)
            .map(|c| quote_ident(&c.name))
            .collect::<Result<_, _>>()?;
        if !pks.is_empty() {
            lines.push(format!("  PRIMARY KEY ({})", pks.join(", ")));
        }
        for c in &t.columns {
            if let Some((rt, rc)) = &c.references {
                lines.push(format!(
                    "  FOREIGN KEY ({}) REFERENCES {} ({})",
                    quote_ident(&c.name)?,
                    quote_ident(rt)?,
                    quote_ident(rc)?
                ));
            }
        }
        out.push_str(&format!("CREATE TABLE {} (\n", quote_ident(&t.name)?));
        out.push_str(&lines.join(",\n"));
        out.push_str("\n);\n");
    }
    Ok(out)
}
