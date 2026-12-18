//! PRD-7 inward path: raw `CREATE TABLE` DDL -> W3C Direct Mapping RDF (tables->classes,
//! columns->properties, foreign keys->reference properties) plus the `ddl:` vocabulary
//! (`ddl:Table` / `ddl:Column`). The schema is parsed and bound by real frozen-duckdb;
//! catalog readback (`duckdb_columns()`, `duckdb_constraints()`) supplies the facts.
//! Output is a pure function of the catalog: tables and columns in sorted/declared order.

use crate::ddl::refusal::DdlRefusal;
use crate::duckdb_eval::GraphLawDuckDB;
use std::fmt::Write as _;

/// Direct Mapping base IRI for tables and columns.
pub const DM_BASE: &str = "https://graphlaw.dev/db/";
/// `ddl:` vocabulary namespace.
pub const DDL_NS: &str = "https://graphlaw.dev/ddl#";
/// Maximum input SQL size accepted by [`from_sql_ddl`] (bytes).
pub const MAX_DDL_INPUT_BYTES: usize = 1_048_576;
/// Maximum number of `CREATE TABLE` statements accepted by [`from_sql_ddl`].
pub const MAX_DDL_STATEMENTS: usize = 1_024;

// Single seam to the lane-owned refusal type.
fn refuse(code: &'static str, detail: String) -> DdlRefusal {
    match code {
        "UNSUPPORTED-STATEMENT"
        | "UNSUPPORTED-TYPE"
        | "UNSUPPORTED-CONSTRAINT"
        | "UNSUPPORTED-IDENTIFIER" => DdlRefusal::Unsupported { construct: detail },
        "ENGINE" => DdlRefusal::Validator { detail },
        _ => DdlRefusal::Malformed { detail },
    }
}

struct Col {
    table: String,
    name: String,
    xsd: &'static str,
    not_null: bool,
    pk: bool,
    fk: Option<(String, String)>,
}

fn ident_ok(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn xsd_of(table: &str, col: &str, ty: &str) -> Result<&'static str, DdlRefusal> {
    let t = ty.trim().to_ascii_uppercase();
    let base = t.split('(').next().unwrap_or("").trim();
    Ok(match base {
        "VARCHAR" | "TEXT" | "STRING" | "UUID" | "CHAR" | "BPCHAR" => "string",
        "INTEGER" | "INT" | "BIGINT" | "SMALLINT" | "TINYINT" | "HUGEINT" => "integer",
        "DECIMAL" | "NUMERIC" => "decimal",
        "DOUBLE" => "double",
        "FLOAT" | "REAL" => "float",
        "BOOLEAN" | "BOOL" => "boolean",
        "DATE" => "date",
        "TIMESTAMP" => "dateTime",
        "TIME" => "time",
        _ => {
            return Err(refuse(
                "UNSUPPORTED-TYPE",
                format!("{table}.{col}: SQL type {ty} has no XSD mapping"),
            ));
        }
    })
}

/// Splits DDL into statements on top-level `;`, honouring quotes and `--` comments.
/// Returns each statement with comments removed.
fn split_statements(sql: &str) -> Result<Vec<String>, DdlRefusal> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = sql.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                cur.push(c);
                if c == q {
                    if chars.peek() == Some(&q) {
                        // Doubled quote escape ('' or "") stays inside the literal/identifier.
                        cur.push(chars.next().unwrap());
                    } else {
                        quote = None;
                    }
                }
            }
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    cur.push(c);
                }
                '-' if chars.peek() == Some(&'-') => {
                    for n in chars.by_ref() {
                        if n == '\n' {
                            cur.push('\n');
                            break;
                        }
                        if n == '\r' {
                            if chars.peek() == Some(&'\n') {
                                chars.next();
                            }
                            cur.push('\n');
                            break;
                        }
                    }
                }
                '/' if chars.peek() == Some(&'*') => {
                    return Err(refuse(
                        "UNSUPPORTED-STATEMENT",
                        "block comments (/* ... */) are not allowed".to_string(),
                    ));
                }
                '$' => {
                    let look = chars.clone();
                    let mut is_dollar_quote = false;
                    for n in look {
                        if n == '$' {
                            is_dollar_quote = true;
                            break;
                        }
                        if !(n.is_ascii_alphanumeric() || n == '_') {
                            break;
                        }
                    }
                    if is_dollar_quote {
                        return Err(refuse(
                            "UNSUPPORTED-STATEMENT",
                            "dollar-quoted strings ($$ ... $$ or $tag$ ... $tag$) are not allowed"
                                .to_string(),
                        ));
                    }
                    cur.push(c);
                }
                ';' => {
                    out.push(std::mem::take(&mut cur));
                }
                _ => cur.push(c),
            },
        }
    }
    if let Some(q) = quote {
        return Err(refuse(
            "MALFORMED-DDL",
            format!("unterminated quote ({q}) in DDL"),
        ));
    }
    out.push(cur);
    Ok(out.into_iter().filter(|s| !s.trim().is_empty()).collect())
}

fn is_create_table(stmt: &str) -> bool {
    let s = stmt.trim_start();
    let mut it = s.split_whitespace();
    let Some(first) = it.next() else {
        return false;
    };
    if !first.eq_ignore_ascii_case("CREATE") {
        return false;
    }
    let Some(second) = it.next() else {
        return false;
    };
    if !second.eq_ignore_ascii_case("TABLE") {
        return false;
    }
    let second_end = (second.as_ptr() as usize - s.as_ptr() as usize) + second.len();
    let rest = &s[second_end..];

    let mut depth: usize = 0;
    let mut saw_paren = false;
    let mut quote: Option<char> = None;
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b as char == q {
                if i + 1 < bytes.len() && bytes[i + 1] as char == q {
                    // Skip doubled quote escape ('' or "") inside literal/identifier.
                    i += 2;
                    continue;
                }
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' => {
                quote = Some(b as char);
                i += 1;
            }
            b'(' => {
                saw_paren = true;
                depth += 1;
                i += 1;
            }
            b')' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            _ if depth == 0 && b.is_ascii_alphabetic() => {
                let start = i;
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                if rest[start..i].eq_ignore_ascii_case("AS") {
                    return false;
                }
            }
            _ => {
                i += 1;
            }
        }
    }
    saw_paren
}

/// Lifts `CREATE TABLE` statements to Turtle (Direct Mapping + `ddl:` vocabulary).
pub fn from_sql_ddl(sql: &str) -> Result<String, DdlRefusal> {
    if sql.len() > MAX_DDL_INPUT_BYTES {
        return Err(DdlRefusal::ResourceLimit {
            limit: "MAX_DDL_INPUT_BYTES",
        });
    }
    if sql.contains('\0') {
        return Err(refuse(
            "MALFORMED-DDL",
            "input SQL contains NUL byte".to_string(),
        ));
    }
    let stmts = split_statements(sql)?;
    if stmts.len() > MAX_DDL_STATEMENTS {
        return Err(DdlRefusal::ResourceLimit {
            limit: "MAX_DDL_STATEMENTS",
        });
    }
    if stmts.is_empty() {
        return Err(refuse("MALFORMED-DDL", "no statements".to_string()));
    }
    for s in &stmts {
        if !is_create_table(s) {
            return Err(refuse(
                "UNSUPPORTED-STATEMENT",
                format!(
                    "only CREATE TABLE lifts: {}",
                    s.trim().chars().take(60).collect::<String>()
                ),
            ));
        }
    }
    let db = GraphLawDuckDB::open_in_memory()
        .map_err(|e| refuse("ENGINE", format!("open duckdb: {e:?}")))?;
    let conn = db.raw_connection();
    conn.execute_batch(&stmts.join(";\n"))
        .map_err(|e| refuse("MALFORMED-DDL", format!("duckdb refused DDL: {e}")))?;

    let mut cols: Vec<Col> = Vec::new();
    {
        let mut st = conn
            .prepare(
                "SELECT table_name, column_name, data_type, is_nullable FROM duckdb_columns() \
                 WHERE schema_name = 'main' AND NOT internal \
                 ORDER BY table_name, column_index",
            )
            .map_err(|e| refuse("ENGINE", format!("columns readback: {e}")))?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, bool>(3)?,
                ))
            })
            .map_err(|e| refuse("ENGINE", format!("columns readback: {e}")))?;
        for row in rows {
            let (t, c, ty, nullable) =
                row.map_err(|e| refuse("ENGINE", format!("columns row: {e}")))?;
            if !ident_ok(&t) || !ident_ok(&c) {
                return Err(refuse(
                    "UNSUPPORTED-IDENTIFIER",
                    format!("{t}.{c}: not IRI-safe ([A-Za-z0-9_])"),
                ));
            }
            let xsd = xsd_of(&t, &c, &ty)?;
            cols.push(Col {
                table: t,
                name: c,
                xsd,
                not_null: !nullable,
                pk: false,
                fk: None,
            });
        }
    }
    {
        let mut st = conn
            .prepare(
                "SELECT table_name, constraint_type, \
                        array_to_string(constraint_column_names, ','), \
                        referenced_table, \
                        array_to_string(referenced_column_names, ',') \
                 FROM duckdb_constraints() \
                 WHERE schema_name = 'main' \
                   AND constraint_type IN ('PRIMARY KEY', 'FOREIGN KEY') \
                 ORDER BY table_name, constraint_index",
            )
            .map_err(|e| refuse("ENGINE", format!("constraints readback: {e}")))?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            })
            .map_err(|e| refuse("ENGINE", format!("constraints readback: {e}")))?;
        for row in rows {
            let (t, kind, names, rtable, rnames) =
                row.map_err(|e| refuse("ENGINE", format!("constraints row: {e}")))?;
            let names = names.unwrap_or_default();
            let target: Vec<&str> = names.split(',').filter(|s| !s.is_empty()).collect();
            if kind == "PRIMARY KEY" {
                // Composite keys: every member column is flagged primary_key.
                for n in &target {
                    if let Some(c) = cols.iter_mut().find(|c| c.table == t && c.name == *n) {
                        c.pk = true;
                    }
                }
            } else {
                let rnames = rnames.unwrap_or_default();
                let rcols: Vec<&str> = rnames.split(',').filter(|s| !s.is_empty()).collect();
                let rt = rtable.unwrap_or_default();
                if target.len() != 1 || rcols.len() != 1 || !ident_ok(&rt) {
                    return Err(refuse(
                        "UNSUPPORTED-CONSTRAINT",
                        format!("{t}: only single-column foreign keys lift (got {names} -> {rt})"),
                    ));
                }
                if let Some(c) = cols
                    .iter_mut()
                    .find(|c| c.table == t && c.name == target[0])
                {
                    c.fk = Some((rt, rcols[0].to_string()));
                }
            }
        }
    }
    if cols.is_empty() {
        return Err(refuse("MALFORMED-DDL", "no tables bound".to_string()));
    }
    Ok(render(&cols))
}

fn render(cols: &[Col]) -> String {
    let mut o = String::new();
    let _ = writeln!(
        o,
        "@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> ."
    );
    let _ = writeln!(o, "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .");
    let _ = writeln!(o, "@prefix owl: <http://www.w3.org/2002/07/owl#> .");
    let _ = writeln!(o, "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .");
    let _ = writeln!(o, "@prefix ddl: <{DDL_NS}> .");
    let _ = writeln!(o, "@prefix db: <{DM_BASE}> .");
    let _ = writeln!(o);
    // cols are ordered by (table_name, column_index); group per table.
    let mut groups: Vec<&[Col]> = Vec::new();
    let mut i = 0;
    while i < cols.len() {
        let mut j = i;
        while j < cols.len() && cols[j].table == cols[i].table {
            j += 1;
        }
        groups.push(&cols[i..j]);
        i = j;
    }
    // ddl:Model root (shape-closed: name + hasTable only).
    let tabs: Vec<String> = groups
        .iter()
        .map(|g| format!("db:{}", g[0].table))
        .collect();
    let _ = writeln!(o, "db:model a ddl:Model ;");
    let _ = writeln!(o, "    ddl:name \"schema\" ;");
    let _ = writeln!(o, "    ddl:hasTable {} .", tabs.join(", "));
    let _ = writeln!(o);
    for g in groups {
        let t = &g[0].table;
        // Table node: ddl:Table (closed shape) and Direct Mapping rdfs:Class (rdf:type is ignored).
        let _ = writeln!(o, "db:{t} a ddl:Table, rdfs:Class ;");
        let _ = writeln!(o, "    ddl:name \"{t}\" ;");
        let refs: Vec<String> = g.iter().map(|c| format!("db:{t}_{}", c.name)).collect();
        let _ = writeln!(o, "    ddl:column {} .", refs.join(", "));
        let _ = writeln!(o);
        for (ord, c) in g.iter().enumerate() {
            let n = &c.name;
            let _ = writeln!(o, "db:{t}_{n} a ddl:Column ;");
            let _ = writeln!(o, "    ddl:ordinal \"{ord}\"^^xsd:nonNegativeInteger ;");
            let _ = writeln!(o, "    ddl:name \"{n}\" ;");
            let _ = writeln!(o, "    ddl:xsd \"{}\" ;", c.xsd);
            let _ = writeln!(o, "    ddl:notNull {} ;", c.not_null);
            if let Some((rt, rc)) = &c.fk {
                let _ = writeln!(o, "    ddl:primaryKey {} ;", c.pk);
                let _ = writeln!(o, "    ddl:references db:{t}_{n}_ref .");
                let _ = writeln!(o);
                let _ = writeln!(o, "db:{t}_{n}_ref a ddl:ColumnReference ;");
                let _ = writeln!(o, "    ddl:refTable \"{rt}\" ;");
                let _ = writeln!(o, "    ddl:refColumn \"{rc}\" .");
            } else {
                let _ = writeln!(o, "    ddl:primaryKey {} .", c.pk);
            }
            let _ = writeln!(o);
            // Direct Mapping property node (separate IRI: column nodes are closed shapes).
            let _ = writeln!(
                o,
                "<{DM_BASE}{t}#{n}> a rdf:Property, owl:DatatypeProperty ;"
            );
            let _ = writeln!(o, "    rdfs:domain db:{t} ;");
            let _ = writeln!(o, "    rdfs:range xsd:{} .", c.xsd);
            let _ = writeln!(o);
            if let Some((rt, _)) = &c.fk {
                let _ = writeln!(
                    o,
                    "<{DM_BASE}{t}#ref-{n}> a rdf:Property, owl:ObjectProperty ;"
                );
                let _ = writeln!(o, "    rdfs:domain db:{t} ;");
                let _ = writeln!(o, "    rdfs:range db:{rt} .");
                let _ = writeln!(o);
            }
        }
    }
    o
}
