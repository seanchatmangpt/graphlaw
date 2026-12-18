//! Cross-emitter identity check (v26.11.30, PRD-6).
//!
//! Independently re-reads emitted planner text (PDDL/HDDL s-expressions) and storage SQL
//! (`CREATE TABLE`) with its own tokenizers -- no emitter code is reused -- and verifies that
//! every predicate name+arity the planner files declare or use maps 1:1 to a declared
//! [`Pred`](super::model::Pred) of the [`Model`], and that every predicate with a
//! [`Table`](super::model::Table) maps to a column set present in the SQL.

use super::model::Model;
use super::refusal::DdlRefusal;
use std::collections::{BTreeMap, BTreeSet};

fn invalid(detail: String) -> DdlRefusal {
    DdlRefusal::Validator {
        detail: format!("cross-identity: {detail}"),
    }
}

fn malformed(detail: String) -> DdlRefusal {
    DdlRefusal::Malformed {
        detail: format!("cross-identity: {detail}"),
    }
}

// ---------------------------------------------------------------- s-expressions

#[derive(Debug, Clone)]
enum Node {
    Atom(String),
    List(Vec<Node>),
}

const MAX_SEXP_DEPTH: usize = 64;

fn parse_sexps(file: &str, text: &str) -> Result<Vec<Node>, DdlRefusal> {
    let mut stack: Vec<Vec<Node>> = vec![Vec::new()];
    let mut atom = String::new();
    let mut in_comment = false;
    fn flush(atom: &mut String, stack: &mut [Vec<Node>]) {
        if !atom.is_empty() {
            if let Some(top) = stack.last_mut() {
                top.push(Node::Atom(atom.to_lowercase()));
            }
            atom.clear();
        }
    }
    for c in text.chars() {
        if in_comment {
            if c == '\n' {
                in_comment = false;
            }
            continue;
        }
        match c {
            ';' => {
                flush(&mut atom, &mut stack);
                in_comment = true;
            }
            '(' => {
                flush(&mut atom, &mut stack);
                if stack.len() > MAX_SEXP_DEPTH {
                    return Err(malformed(format!(
                        "{file}: s-expression nesting exceeds maximum depth {MAX_SEXP_DEPTH}"
                    )));
                }
                stack.push(Vec::new());
            }
            ')' => {
                flush(&mut atom, &mut stack);
                if stack.len() < 2 {
                    return Err(malformed(format!("{file}: unbalanced ')'")));
                }
                let done = stack.pop().unwrap_or_default();
                if let Some(top) = stack.last_mut() {
                    top.push(Node::List(done));
                }
            }
            c if c.is_whitespace() => flush(&mut atom, &mut stack),
            c => atom.push(c),
        }
    }
    flush(&mut atom, &mut stack);
    if stack.len() != 1 {
        return Err(malformed(format!("{file}: unbalanced '('")));
    }
    Ok(stack.pop().unwrap_or_default())
}

#[derive(Default)]
struct PlanFacts {
    decls: Vec<(String, usize)>,
    uses: Vec<(String, usize)>,
}

// Heads that are NOT predicate atoms and are therefore skipped by `walk_formula`:
//  - connectives/quantifiers (`and or not imply when forall exists`): their children are walked;
//  - temporal wrappers `(at start|end F)` and `(over all F)` (PDDL 2.1 durative conditions and
//    effects): the wrapper is skipped, `F` is walked;
//  - timed initial literals `(at <number> F)`: skipped wrapper, `F` is walked. A predicate that
//    is itself named `at` is still a predicate when its first argument is not `start`, `end`
//    or a number; `(at start ...)` / `(at <number> ...)` can therefore never be read as a use
//    of a predicate `at`;
//  - numeric fluent operators below (`= < > <= >= + - * /`, `increase decrease assign
//    scale-up scale-down`): metric expressions over numeric fluents, not boolean predicates;
//    the whole form is skipped.
const SKIP_HEADS: &[&str] = &[
    "=",
    "<",
    ">",
    "<=",
    ">=",
    "+",
    "-",
    "*",
    "/",
    "increase",
    "decrease",
    "assign",
    "scale-up",
    "scale-down",
];

fn walk_formula(file: &str, n: &Node, out: &mut PlanFacts) -> Result<(), DdlRefusal> {
    let items = match n {
        Node::Atom(_) => return Ok(()),
        Node::List(items) => items,
    };
    let head = match items.first() {
        None => return Ok(()),
        Some(Node::Atom(h)) => h.as_str(),
        Some(Node::List(_)) => {
            return Err(malformed(format!(
                "{file}: formula list with a non-atom head"
            )));
        }
    };
    let second = match items.get(1) {
        Some(Node::Atom(s)) => Some(s.as_str()),
        _ => None,
    };
    let rest_from = |k: usize, out: &mut PlanFacts| -> Result<(), DdlRefusal> {
        for it in items.iter().skip(k) {
            walk_formula(file, it, out)?;
        }
        Ok(())
    };
    match head {
        "and" | "or" | "not" | "imply" | "when" => rest_from(1, out),
        "forall" | "exists" => rest_from(2, out),
        "at" if matches!(second, Some("start") | Some("end")) => rest_from(2, out),
        "at" if second.map(|s| s.parse::<f64>().is_ok()).unwrap_or(false) => rest_from(2, out),
        "over" if second == Some("all") => rest_from(2, out),
        h if SKIP_HEADS.contains(&h) => Ok(()),
        h => {
            out.uses.push((h.to_string(), items.len() - 1));
            Ok(())
        }
    }
}

fn discover(file: &str, n: &Node, out: &mut PlanFacts) -> Result<(), DdlRefusal> {
    let items = match n {
        Node::Atom(_) => return Ok(()),
        Node::List(items) => items,
    };
    if let Some(Node::Atom(h)) = items.first() {
        match h.as_str() {
            ":predicates" => {
                for d in items.iter().skip(1) {
                    match d {
                        Node::List(di) => match di.first() {
                            Some(Node::Atom(name)) => {
                                let arity = di
                                    .iter()
                                    .skip(1)
                                    .filter(|a| matches!(a, Node::Atom(s) if s.starts_with('?')))
                                    .count();
                                out.decls.push((name.clone(), arity));
                            }
                            _ => {
                                return Err(malformed(format!(
                                    "{file}: predicate declaration without a name"
                                )));
                            }
                        },
                        Node::Atom(a) => {
                            return Err(malformed(format!(
                                "{file}: stray atom `{a}` in :predicates"
                            )));
                        }
                    }
                }
                return Ok(());
            }
            ":init" | ":goal" => {
                for f in items.iter().skip(1) {
                    walk_formula(file, f, out)?;
                }
                return Ok(());
            }
            _ => {}
        }
    }
    let mut i = 0;
    while i < items.len() {
        if let Node::Atom(k) = &items[i]
            && matches!(k.as_str(), ":precondition" | ":effect" | ":condition")
        {
            if let Some(f) = items.get(i + 1) {
                walk_formula(file, f, out)?;
            }
            i += 2;
            continue;
        }
        discover(file, &items[i], out)?;
        i += 1;
    }
    Ok(())
}

fn plan_facts(file: &str, text: &str) -> Result<PlanFacts, DdlRefusal> {
    let roots = parse_sexps(file, text)?;
    if roots.is_empty() {
        return Err(malformed(format!("{file}: empty planning text")));
    }
    let mut facts = PlanFacts::default();
    for r in &roots {
        discover(file, r, &mut facts)?;
    }
    Ok(facts)
}

// ---------------------------------------------------------------- SQL

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    Ident(String),
    Str,
    Punct(char),
}

fn sql_tokens(text: &str) -> Result<Vec<Tok>, DdlRefusal> {
    let cs: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '-' && cs.get(i + 1) == Some(&'-') {
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && cs.get(i + 1) == Some(&'*') {
            i += 2;
            loop {
                if i + 1 >= cs.len() {
                    return Err(malformed(
                        "storage sql: unterminated block comment".to_string(),
                    ));
                }
                if cs[i] == '*' && cs[i + 1] == '/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
        } else if c == '\'' || c == '"' || c == '`' {
            let q = c;
            i += 1;
            let mut s = String::new();
            loop {
                match cs.get(i) {
                    None => {
                        return Err(malformed(
                            "storage sql: unterminated quoted token".to_string(),
                        ));
                    }
                    Some(&x) if x == q => {
                        if cs.get(i + 1) == Some(&q) {
                            s.push(q);
                            i += 2;
                        } else {
                            i += 1;
                            break;
                        }
                    }
                    Some(&x) => {
                        s.push(x);
                        i += 1;
                    }
                }
            }
            out.push(if q == '\'' {
                Tok::Str
            } else {
                Tok::Ident(s.to_lowercase())
            });
        } else if c.is_alphanumeric() || c == '_' || c == '$' {
            let mut s = String::new();
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || cs[i] == '$') {
                s.push(cs[i]);
                i += 1;
            }
            out.push(Tok::Word(s.to_lowercase()));
        } else {
            out.push(Tok::Punct(c));
            i += 1;
        }
    }
    Ok(out)
}

fn name_of(t: &Tok) -> Option<&str> {
    match t {
        Tok::Word(s) | Tok::Ident(s) => Some(s.as_str()),
        _ => None,
    }
}

/// table name (lowercase) -> its top-level body elements (column defs and table constraints).
fn sql_table_elems(text: &str) -> Result<BTreeMap<String, Vec<Vec<Tok>>>, DdlRefusal> {
    let toks = sql_tokens(text)?;
    let mut tables: BTreeMap<String, Vec<Vec<Tok>>> = BTreeMap::new();
    let mut i = 0;
    while i < toks.len() {
        if toks[i] != Tok::Word("create".to_string()) {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while matches!(toks.get(j), Some(Tok::Word(w)) if matches!(w.as_str(),
            "or" | "replace" | "temp" | "temporary" | "unlogged" | "global" | "local" | "transient"))
        {
            j += 1;
        }
        if toks.get(j) != Some(&Tok::Word("table".to_string())) {
            i += 1;
            continue;
        }
        j += 1;
        if toks.get(j) == Some(&Tok::Word("if".to_string())) {
            j += 3; // if not exists
        }
        let mut name = match toks.get(j).and_then(name_of) {
            Some(n) => n.to_string(),
            None => {
                return Err(malformed(
                    "storage sql: CREATE TABLE without a name".to_string(),
                ));
            }
        };
        j += 1;
        while toks.get(j) == Some(&Tok::Punct('.')) {
            name = match toks.get(j + 1).and_then(name_of) {
                Some(n) => n.to_string(),
                None => {
                    return Err(malformed(
                        "storage sql: dangling '.' in table name".to_string(),
                    ));
                }
            };
            j += 2;
        }
        if toks.get(j) != Some(&Tok::Punct('(')) {
            i = j;
            continue;
        }
        j += 1;
        let mut depth = 1usize;
        let mut elems: Vec<Vec<Tok>> = vec![Vec::new()];
        while depth > 0 {
            let t = toks
                .get(j)
                .ok_or_else(|| malformed(format!("storage sql: table `{name}` body not closed")))?;
            match t {
                Tok::Punct('(') => {
                    depth += 1;
                    if let Some(e) = elems.last_mut() {
                        e.push(t.clone());
                    }
                }
                Tok::Punct(')') => {
                    depth -= 1;
                    if depth > 0
                        && let Some(e) = elems.last_mut()
                    {
                        e.push(t.clone());
                    }
                }
                Tok::Punct(',') if depth == 1 => elems.push(Vec::new()),
                _ => {
                    if let Some(e) = elems.last_mut() {
                        e.push(t.clone());
                    }
                }
            }
            j += 1;
        }
        if tables.insert(name.clone(), elems).is_some() {
            return Err(malformed(format!("storage sql: duplicate table `{name}`")));
        }
        i = j;
    }
    Ok(tables)
}

/// table name (lowercase) -> column names (lowercase), in declared order.
fn sql_tables(text: &str) -> Result<BTreeMap<String, Vec<String>>, DdlRefusal> {
    let mut tables: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, elems) in sql_table_elems(text)? {
        let mut cols: Vec<String> = Vec::new();
        for e in &elems {
            if let Some(c) = column_name(&name, e)? {
                if cols.contains(&c) {
                    return Err(malformed(format!(
                        "storage sql: duplicate column `{name}.{c}`"
                    )));
                }
                cols.push(c);
            }
        }
        tables.insert(name, cols);
    }
    Ok(tables)
}

/// `None` for table constraints; the lowercase column name otherwise.
fn column_name(table: &str, e: &[Tok]) -> Result<Option<String>, DdlRefusal> {
    let first = match e.first() {
        Some(f) => f,
        None => return Ok(None),
    };
    if let Tok::Word(w) = first
        && matches!(
            w.as_str(),
            "constraint" | "primary" | "foreign" | "unique" | "check" | "exclude" | "like"
        )
    {
        return Ok(None);
    }
    name_of(first).map(|s| Some(s.to_string())).ok_or_else(|| {
        malformed(format!(
            "storage sql: table `{table}` has a non-identifier column entry"
        ))
    })
}

// ---------------------------------------------------------------- check

/// Verify planner-text predicates and storage-SQL tables against `model`.
///
/// `planning_texts` is `(file label, emitted text)` for each PDDL/HDDL domain/problem file.
pub fn check(
    model: &Model,
    planning_texts: &[(&str, &str)],
    storage_sql: &str,
) -> Result<(), DdlRefusal> {
    let mut preds: BTreeMap<String, usize> = BTreeMap::new();
    for p in &model.predicates {
        if preds.insert(p.name.to_lowercase(), p.args.len()).is_some() {
            return Err(malformed(format!(
                "model declares predicate `{}` twice",
                p.name
            )));
        }
    }

    let mut declared: BTreeSet<String> = BTreeSet::new();
    for (file, text) in planning_texts {
        let facts = plan_facts(file, text)?;
        for (name, arity) in &facts.decls {
            match preds.get(name) {
                None => {
                    return Err(invalid(format!(
                        "{file}: declares predicate `{name}` unknown to the model"
                    )));
                }
                Some(a) if a != arity => {
                    return Err(invalid(format!(
                        "{file}: predicate `{name}` declared with arity {arity}, model arity {a}"
                    )));
                }
                Some(_) => {
                    declared.insert(name.clone());
                }
            }
        }
        for (name, arity) in &facts.uses {
            match preds.get(name) {
                None => {
                    return Err(invalid(format!(
                        "{file}: uses undeclared predicate `{name}`"
                    )));
                }
                Some(a) if a != arity => {
                    return Err(invalid(format!(
                        "{file}: predicate `{name}` used with arity {arity}, model arity {a}"
                    )));
                }
                Some(_) => {}
            }
        }
    }
    if !preds.is_empty() && declared.is_empty() {
        return Err(invalid(
            "model has predicates but no planning text declares any (:predicates section missing)"
                .to_string(),
        ));
    }
    {
        for name in preds.keys() {
            if !declared.contains(name) {
                return Err(invalid(format!(
                    "model predicate `{name}` is declared by no planning file"
                )));
            }
        }
    }

    let sql = sql_tables(storage_sql)?;
    let mut model_tables: BTreeSet<String> = BTreeSet::new();
    for t in &model.tables {
        let tname = t.name.to_lowercase();
        model_tables.insert(tname.clone());
        let cols = sql
            .get(&tname)
            .ok_or_else(|| invalid(format!("table `{}` absent from storage SQL", t.name)))?;
        let want: BTreeSet<String> = t.columns.iter().map(|c| c.name.to_lowercase()).collect();
        let have: BTreeSet<String> = cols.iter().cloned().collect();
        if want != have {
            return Err(invalid(format!(
                "table `{}` column set differs: model {want:?}, sql {have:?}",
                t.name
            )));
        }
        if let Some(pn) = &t.pred {
            let p = model
                .predicates
                .iter()
                .find(|p| p.name.eq_ignore_ascii_case(pn))
                .ok_or_else(|| {
                    invalid(format!(
                        "table `{}` maps to unknown predicate `{pn}`",
                        t.name
                    ))
                })?;
            for (arg, _) in &p.args {
                let a = arg.trim_start_matches('?').to_lowercase();
                if !have.contains(&a) {
                    return Err(invalid(format!(
                        "predicate `{pn}` argument `{arg}` has no column in table `{}`",
                        t.name
                    )));
                }
            }
        }
    }
    for t in sql.keys() {
        if !model_tables.contains(t) {
            return Err(invalid(format!(
                "storage SQL table `{t}` has no model table"
            )));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- datatype identity

/// Engine-neutral semantic class of a column type.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Class {
    Str,
    Bool,
    Int { bits: u8, signed: bool },
    Dec { p: u32, s: u32 },
    Float { bits: u8 },
    Date,
    Time,
    Timestamp,
    Binary,
    Interval,
}

fn int(bits: u8, signed: bool) -> Class {
    Class::Int { bits, signed }
}

/// Class of an XSD datatype by its value space (independent of every emitter).
/// The four sign-restricted integer types (`nonNegativeInteger`, `positiveInteger`,
/// `negativeInteger`, `nonPositiveInteger`) are unbounded integers in XSD; every engine here
/// represents them as signed 64-bit.
fn xsd_class(xsd: &str) -> Option<Class> {
    Some(match xsd {
        "string" | "normalizedString" | "token" | "anyURI" | "language" => Class::Str,
        "boolean" => Class::Bool,
        "integer" | "long" | "nonNegativeInteger" | "positiveInteger" | "negativeInteger"
        | "nonPositiveInteger" => int(64, true),
        "int" => int(32, true),
        "short" => int(16, true),
        "byte" => int(8, true),
        "unsignedLong" => int(64, false),
        "unsignedInt" => int(32, false),
        "unsignedShort" => int(16, false),
        "unsignedByte" => int(8, false),
        "decimal" => Class::Dec { p: 38, s: 9 },
        "double" => Class::Float { bits: 64 },
        "float" => Class::Float { bits: 32 },
        "date" => Class::Date,
        "dateTime" | "dateTimeStamp" => Class::Timestamp,
        "time" => Class::Time,
        "duration" => Class::Interval,
        "hexBinary" | "base64Binary" => Class::Binary,
        _ => return None,
    })
}

/// LAWFUL PER-ENGINE DIFFERENCES, asserted (not ignored) by [`check_storage_types`].
///
/// DuckDB and Arrow must carry exactly `xsd_class`. PostgreSQL has no unsigned or 8-bit
/// integers, so for each row below the PostgreSQL column must be the listed *wider* class AND
/// carry a CHECK containing the listed bound (token sequence). The sign-restricted XSD
/// integers stay signed 64-bit everywhere, but PostgreSQL must additionally carry the sign
/// CHECK (DuckDB/Arrow emitters carry none; that asymmetry is the documented difference).
/// Rows: (xsd, postgres class, required PostgreSQL CHECK fragment).
fn pg_lawful() -> Vec<(&'static str, Class, &'static str)> {
    vec![
        ("byte", int(16, true), "BETWEEN -128 AND 127"),
        ("unsignedByte", int(16, true), "BETWEEN 0 AND 255"),
        ("unsignedShort", int(32, true), "BETWEEN 0 AND 65535"),
        ("unsignedInt", int(64, true), "BETWEEN 0 AND 4294967295"),
        (
            "unsignedLong",
            Class::Dec { p: 20, s: 0 },
            "BETWEEN 0 AND 18446744073709551615",
        ),
        ("nonNegativeInteger", int(64, true), ">= 0"),
        ("positiveInteger", int(64, true), "> 0"),
        ("negativeInteger", int(64, true), "< 0"),
        ("nonPositiveInteger", int(64, true), "<= 0"),
    ]
}

struct SqlCol {
    class: Result<Class, String>,
    checks: Vec<Vec<Tok>>,
}

fn nums(toks: &[Tok]) -> Vec<u32> {
    toks.iter()
        .filter_map(|t| match t {
            Tok::Word(w) => w.parse::<u32>().ok(),
            _ => None,
        })
        .collect()
}

fn sql_class(dialect: &str, base: &str, args: &[u32]) -> Result<Class, String> {
    let pg = dialect == "postgres";
    Ok(match base {
        "text" | "varchar" | "character varying" => Class::Str,
        "boolean" | "bool" => Class::Bool,
        "bigint" => int(64, true),
        "integer" | "int" => int(32, true),
        "smallint" => int(16, true),
        "tinyint" if !pg => int(8, true),
        "ubigint" if !pg => int(64, false),
        "uinteger" if !pg => int(32, false),
        "usmallint" if !pg => int(16, false),
        "utinyint" if !pg => int(8, false),
        "numeric" | "decimal" => match args {
            [p, s] => Class::Dec { p: *p, s: *s },
            [p] => Class::Dec { p: *p, s: 0 },
            _ => return Err(format!("{dialect}: decimal without precision")),
        },
        "double precision" | "double" => Class::Float { bits: 64 },
        "real" | "float" => Class::Float { bits: 32 },
        "date" => Class::Date,
        "time" => Class::Time,
        "timestamp" => Class::Timestamp,
        "interval" => Class::Interval,
        "bytea" if pg => Class::Binary,
        "blob" if !pg => Class::Binary,
        other => return Err(format!("{dialect}: unrecognised column type `{other}`")),
    })
}

fn sql_columns(
    dialect: &str,
    text: &str,
) -> Result<BTreeMap<String, BTreeMap<String, SqlCol>>, DdlRefusal> {
    const STOP: &[&str] = &[
        "not",
        "null",
        "primary",
        "check",
        "default",
        "references",
        "unique",
        "constraint",
        "collate",
        "generated",
    ];
    let mut out = BTreeMap::new();
    for (tname, elems) in sql_table_elems(text)? {
        let mut cols: BTreeMap<String, SqlCol> = BTreeMap::new();
        for e in &elems {
            let cname = match column_name(&tname, e)? {
                Some(c) => c,
                None => continue,
            };
            let mut i = 1;
            let mut words: Vec<String> = Vec::new();
            let mut targs: Vec<u32> = Vec::new();
            while i < e.len() {
                match &e[i] {
                    Tok::Word(w) if STOP.contains(&w.as_str()) => break,
                    Tok::Word(w) => {
                        words.push(w.clone());
                        i += 1;
                    }
                    Tok::Punct('(') => {
                        let mut depth = 1;
                        let start = i + 1;
                        i += 1;
                        while i < e.len() && depth > 0 {
                            match e[i] {
                                Tok::Punct('(') => depth += 1,
                                Tok::Punct(')') => depth -= 1,
                                _ => {}
                            }
                            i += 1;
                        }
                        targs = nums(&e[start..i.saturating_sub(1)]);
                    }
                    _ => break,
                }
            }
            let mut checks: Vec<Vec<Tok>> = Vec::new();
            let mut k = i;
            while k < e.len() {
                if e[k] == Tok::Word("check".to_string()) && e.get(k + 1) == Some(&Tok::Punct('('))
                {
                    let mut depth = 1;
                    let start = k + 2;
                    k += 2;
                    while k < e.len() && depth > 0 {
                        match e[k] {
                            Tok::Punct('(') => depth += 1,
                            Tok::Punct(')') => depth -= 1,
                            _ => {}
                        }
                        k += 1;
                    }
                    checks.push(e[start..k.saturating_sub(1)].to_vec());
                } else {
                    k += 1;
                }
            }
            cols.insert(
                cname,
                SqlCol {
                    class: sql_class(dialect, &words.join(" "), &targs),
                    checks,
                },
            );
        }
        out.insert(tname, cols);
    }
    Ok(out)
}

fn contains_seq(hay: &[Tok], needle: &[Tok]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

fn arrow_class(ty: &serde_json::Value) -> Result<Class, String> {
    let name = ty
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or("arrow type without name")?;
    let s = |k: &str| ty.get(k).and_then(|v| v.as_str());
    let n = |k: &str| ty.get(k).and_then(|v| v.as_u64());
    Ok(match name {
        "utf8" | "largeutf8" => Class::Str,
        "bool" => Class::Bool,
        "int" => Class::Int {
            bits: u8::try_from(n("bitWidth").ok_or("arrow int without bitWidth")?)
                .map_err(|_| "arrow int bitWidth out of u8 range")?,
            signed: ty
                .get("isSigned")
                .and_then(|v| v.as_bool())
                .ok_or("arrow int without isSigned")?,
        },
        "floatingpoint" => Class::Float {
            bits: match s("precision") {
                Some("DOUBLE") => 64,
                Some("SINGLE") => 32,
                other => return Err(format!("arrow float precision {other:?}")),
            },
        },
        "decimal" => Class::Dec {
            p: u32::try_from(n("precision").ok_or("arrow decimal without precision")?)
                .map_err(|_| "arrow decimal precision out of u32 range")?,
            s: u32::try_from(n("scale").ok_or("arrow decimal without scale")?)
                .map_err(|_| "arrow decimal scale out of u32 range")?,
        },
        "date" => Class::Date,
        "time" => Class::Time,
        "timestamp" => Class::Timestamp,
        "binary" | "largebinary" => Class::Binary,
        "interval" => Class::Interval,
        other => return Err(format!("unrecognised arrow type `{other}`")),
    })
}

/// Verify that, for every column of every model table, the datatype emitted to PostgreSQL SQL,
/// DuckDB SQL and Arrow JSON is the semantic class of the column's XSD type, modulo the
/// documented [`pg_lawful`] differences (which are asserted: wider class plus required CHECK).
pub fn check_storage_types(
    model: &Model,
    postgres_sql: &str,
    duckdb_sql: &str,
    arrow_json: &str,
) -> Result<(), DdlRefusal> {
    let pg = sql_columns("postgres", postgres_sql)?;
    let dd = sql_columns("duckdb", duckdb_sql)?;
    let arrow: serde_json::Value =
        serde_json::from_str(arrow_json).map_err(|e| malformed(format!("arrow json: {e}")))?;
    let mut arrow_tables: BTreeMap<String, BTreeMap<String, Result<Class, String>>> =
        BTreeMap::new();
    let tabs = arrow
        .get("tables")
        .and_then(|v| v.as_array())
        .ok_or_else(|| malformed("arrow json: no `tables` array".to_string()))?;
    for t in tabs {
        let tn = t
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| malformed("arrow json: table without name".to_string()))?
            .to_lowercase();
        let fields = t
            .pointer("/schema/fields")
            .and_then(|v| v.as_array())
            .ok_or_else(|| malformed(format!("arrow json: table `{tn}` without schema.fields")))?;
        let mut m = BTreeMap::new();
        for f in fields {
            let fname = f
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or_else(|| malformed(format!("arrow json: `{tn}` field without name")))?
                .to_lowercase();
            let cls = match f.get("type") {
                Some(ty) => arrow_class(ty),
                None => Err("arrow field without type".to_string()),
            };
            m.insert(fname, cls);
        }
        arrow_tables.insert(tn, m);
    }
    let lawful = pg_lawful();
    for t in &model.tables {
        let tn = t.name.to_lowercase();
        for c in &t.columns {
            let cn = c.name.to_lowercase();
            let want = xsd_class(&c.xsd).ok_or_else(|| {
                invalid(format!("{tn}.{cn}: xsd:{} has no semantic class", c.xsd))
            })?;
            let at = format!("{tn}.{cn} (xsd:{})", c.xsd);

            let a = arrow_tables
                .get(&tn)
                .and_then(|m| m.get(&cn))
                .ok_or_else(|| invalid(format!("{at}: absent from arrow schema")))?;
            let a = a.clone().map_err(|e| invalid(format!("{at}: {e}")))?;
            if a != want {
                return Err(invalid(format!("{at}: arrow {a:?}, expected {want:?}")));
            }

            let d = dd
                .get(&tn)
                .and_then(|m| m.get(&cn))
                .ok_or_else(|| invalid(format!("{at}: absent from duckdb sql")))?;
            let d = d.class.clone().map_err(|e| invalid(format!("{at}: {e}")))?;
            if d != want {
                return Err(invalid(format!("{at}: duckdb {d:?}, expected {want:?}")));
            }

            let p = pg
                .get(&tn)
                .and_then(|m| m.get(&cn))
                .ok_or_else(|| invalid(format!("{at}: absent from postgres sql")))?;
            let pc = p.class.clone().map_err(|e| invalid(format!("{at}: {e}")))?;
            match lawful.iter().find(|(x, _, _)| *x == c.xsd) {
                None => {
                    if pc != want {
                        return Err(invalid(format!("{at}: postgres {pc:?}, expected {want:?}")));
                    }
                }
                Some((_, wide, frag)) => {
                    if pc != *wide {
                        return Err(invalid(format!(
                            "{at}: postgres {pc:?}, lawful widening is {wide:?}"
                        )));
                    }
                    let needle = sql_tokens(frag)?;
                    if !p.checks.iter().any(|ck| contains_seq(ck, &needle)) {
                        return Err(invalid(format!(
                            "{at}: postgres lacks required CHECK `{frag}` for lawful widening"
                        )));
                    }
                }
            }
        }
    }
    Ok(())
}
