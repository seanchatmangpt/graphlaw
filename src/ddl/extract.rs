//! Lane 1: admitted RDF (Turtle, `ddl:` vocabulary) -> emitter-neutral [`Model`].
//!
//! Parsing is `purrdf::parse_dataset` (the same law `sql_ast` uses); the quads are
//! indexed into ordered maps, so extraction is a pure function of the graph: no
//! hash-map iteration, no clocks. Unknown `ddl:` classes/properties are a typed
//! `Unsupported` refusal (ARD-4), never a silent skip.
//!
//! Vocabulary: `ontologies/ddl.ttl` (closed shapes: `ontologies/shapes/ddl.shacl.ttl`).
//! The single `ddl:Model` root names its members via `ddl:hasType/hasObject/hasPredicate/
//! hasAction/hasTask/hasMethod/hasShock/hasTable` and `ddl:init/goal`. Names come from
//! `ddl:name`; ordered collections carry `ddl:ordinal`. `ddl:negated` defaults to false.
//! A `ddl:predicate`/`ddl:type`/`ddl:parent` link to a node that is not typed with the
//! expected class is `Malformed` (undeclared reference).

use std::collections::BTreeMap;

use crate::ddl::model::*;
use crate::ddl::refusal::DdlRefusal;

const DDL: &str = "https://graphlaw.dev/ddl#";
const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const MAX_QUADS: usize = 1_000_000;

const KNOWN_CLASSES: &[&str] = &[
    "Model",
    "Type",
    "Object",
    "Predicate",
    "Parameter",
    "Literal",
    "Argument",
    "Action",
    "Task",
    "Method",
    "Subtask",
    "Ordering",
    "Shock",
    "Table",
    "Column",
    "ColumnReference",
];
const KNOWN_PROPS: &[&str] = &[
    "name",
    "ordinal",
    "value",
    "ref",
    "negated",
    "duration",
    "ppm",
    "before",
    "after",
    "xsd",
    "notNull",
    "primaryKey",
    "refTable",
    "refColumn",
    "parent",
    "type",
    "parameter",
    "precondition",
    "effect",
    "argument",
    "predicate",
    "task",
    "subtask",
    "ordering",
    "column",
    "references",
    "hasType",
    "hasObject",
    "hasPredicate",
    "hasAction",
    "hasTask",
    "hasMethod",
    "hasShock",
    "hasTable",
    "init",
    "goal",
];

fn mal(detail: impl Into<String>) -> DdlRefusal {
    DdlRefusal::Malformed {
        detail: detail.into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum O {
    Node(String),
    Lit(String),
}

struct G {
    /// subject -> predicate -> sorted objects
    spo: BTreeMap<String, BTreeMap<String, Vec<O>>>,
}

impl G {
    fn parse(turtle: &str) -> Result<Self, DdlRefusal> {
        let dataset = purrdf::parse_dataset(turtle.as_bytes(), "text/turtle", None)
            .map_err(|e| mal(format!("turtle parse failed: {e:?}")))?;
        let mut spo: BTreeMap<String, BTreeMap<String, Vec<O>>> = BTreeMap::new();
        let mut n = 0usize;
        for q in dataset.quads() {
            n += 1;
            if n > MAX_QUADS {
                return Err(DdlRefusal::ResourceLimit {
                    limit: "ddl extract quads",
                });
            }
            let s = match dataset.term_value(q.s) {
                purrdf::TermValue::Iri(i) => i,
                purrdf::TermValue::Blank { label, scope } => format!("_:{label}_{}", scope.0),
                _ => return Err(mal("subject is neither IRI nor blank node")),
            };
            let p = match dataset.term_value(q.p) {
                purrdf::TermValue::Iri(i) => i,
                _ => return Err(mal("predicate is not an IRI")),
            };
            let o = match dataset.term_value(q.o) {
                purrdf::TermValue::Iri(i) => O::Node(i),
                purrdf::TermValue::Blank { label, scope } => {
                    O::Node(format!("_:{label}_{}", scope.0))
                }
                purrdf::TermValue::Literal { lexical_form, .. } => O::Lit(lexical_form),
                _ => {
                    return Err(DdlRefusal::Unsupported {
                        construct: "non-IRI/blank/literal object term".into(),
                    });
                }
            };
            spo.entry(s).or_default().entry(p).or_default().push(o);
        }
        for preds in spo.values_mut() {
            for objs in preds.values_mut() {
                objs.sort();
                objs.dedup();
            }
        }
        let g = G { spo };
        g.check_vocabulary()?;
        Ok(g)
    }

    fn check_vocabulary(&self) -> Result<(), DdlRefusal> {
        for preds in self.spo.values() {
            for (p, objs) in preds {
                if let Some(local) = p.strip_prefix(DDL)
                    && !KNOWN_PROPS.contains(&local)
                {
                    return Err(DdlRefusal::Unsupported {
                        construct: format!("ddl property {p}"),
                    });
                }
                if p == RDF_TYPE {
                    for o in objs {
                        if let O::Node(c) = o
                            && let Some(local) = c.strip_prefix(DDL)
                            && !KNOWN_CLASSES.contains(&local)
                        {
                            return Err(DdlRefusal::Unsupported {
                                construct: format!("ddl class {c}"),
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn objs(&self, s: &str, p: &str) -> &[O] {
        self.spo
            .get(s)
            .and_then(|m| m.get(&format!("{DDL}{p}")))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    fn nodes(&self, s: &str, p: &str) -> Vec<&str> {
        self.objs(s, p)
            .iter()
            .filter_map(|o| match o {
                O::Node(n) => Some(n.as_str()),
                _ => None,
            })
            .collect()
    }

    fn lit(&self, s: &str, p: &str) -> Result<Option<&str>, DdlRefusal> {
        let lits: Vec<&str> = self
            .objs(s, p)
            .iter()
            .filter_map(|o| match o {
                O::Lit(l) => Some(l.as_str()),
                _ => None,
            })
            .collect();
        match lits.len() {
            0 => Ok(None),
            1 => Ok(Some(lits[0])),
            _ => Err(mal(format!("{s}: multiple ddl:{p} values"))),
        }
    }

    fn node(&self, s: &str, p: &str) -> Result<Option<&str>, DdlRefusal> {
        let n = self.nodes(s, p);
        match n.len() {
            0 => Ok(None),
            1 => Ok(Some(n[0])),
            _ => Err(mal(format!("{s}: multiple ddl:{p} values"))),
        }
    }

    fn need_node(&self, s: &str, p: &str) -> Result<&str, DdlRefusal> {
        self.node(s, p)?
            .ok_or_else(|| mal(format!("{s}: missing ddl:{p}")))
    }

    fn subjects_of(&self, class: &str) -> Vec<&str> {
        let want = O::Node(format!("{DDL}{class}"));
        self.spo
            .iter()
            .filter(|(_, m)| m.get(RDF_TYPE).is_some_and(|v| v.contains(&want)))
            .map(|(s, _)| s.as_str())
            .collect()
    }

    fn uint(&self, s: &str, p: &str) -> Result<Option<u32>, DdlRefusal> {
        match self.lit(s, p)? {
            None => Ok(None),
            Some(t) => t
                .trim()
                .parse::<u32>()
                .map(Some)
                .map_err(|_| mal(format!("{s}: ddl:{p} {t:?} is not an unsigned integer"))),
        }
    }

    fn flag(&self, s: &str, p: &str) -> Result<bool, DdlRefusal> {
        match self.lit(s, p)? {
            None => Ok(false),
            Some("true") | Some("1") => Ok(true),
            Some("false") | Some("0") => Ok(false),
            Some(t) => Err(mal(format!("{s}: ddl:{p} {t:?} is not a boolean"))),
        }
    }
}

fn sanitize(raw: &str) -> Result<String, DdlRefusal> {
    let mut out: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        return Err(mal("empty identifier"));
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    Ok(out)
}

fn is_a(g: &G, node: &str, class: &str) -> bool {
    g.spo
        .get(node)
        .and_then(|m| m.get(RDF_TYPE))
        .is_some_and(|v| v.contains(&O::Node(format!("{DDL}{class}"))))
}

fn name(g: &G, node: &str) -> Result<String, DdlRefusal> {
    let n = g
        .lit(node, "name")?
        .ok_or_else(|| mal(format!("{node}: missing ddl:name")))?;
    sanitize(n)
}

/// Resolve a link to a node that must be typed `class`; returns its sanitised `ddl:name`.
fn resolve(g: &G, node: &str, class: &str) -> Result<String, DdlRefusal> {
    if !is_a(g, node, class) {
        return Err(mal(format!(
            "{node}: undeclared reference, expected a ddl:{class}"
        )));
    }
    name(g, node)
}

fn ordinal(g: &G, node: &str) -> Result<u32, DdlRefusal> {
    g.uint(node, "ordinal")?
        .ok_or_else(|| mal(format!("{node}: missing ddl:ordinal")))
}

/// Ordered collection: nodes under `p`, sorted by ordinal, duplicate ordinals refused.
fn ordered<'a>(g: &'a G, s: &str, p: &str) -> Result<Vec<(u32, &'a str)>, DdlRefusal> {
    let mut v = Vec::new();
    for n in g.nodes(s, p) {
        v.push((ordinal(g, n)?, n));
    }
    v.sort();
    for w in v.windows(2) {
        if w[0].0 == w[1].0 {
            return Err(mal(format!(
                "{s}: duplicate ddl:ordinal {} under ddl:{p}",
                w[0].0
            )));
        }
    }
    Ok(v)
}

fn params(g: &G, s: &str) -> Result<Vec<(String, String)>, DdlRefusal> {
    let mut out = Vec::new();
    for (_, p) in ordered(g, s, "parameter")? {
        out.push((name(g, p)?, resolve(g, g.need_node(p, "type")?, "Type")?));
    }
    Ok(out)
}

fn arg_values(g: &G, s: &str) -> Result<Vec<String>, DdlRefusal> {
    let mut out = Vec::new();
    for (_, a) in ordered(g, s, "argument")? {
        let v = g
            .lit(a, "value")?
            .ok_or_else(|| mal(format!("{a}: missing ddl:value")))?;
        out.push(sanitize(v)?);
    }
    Ok(out)
}

fn lit_node(g: &G, n: &str) -> Result<Lit, DdlRefusal> {
    if !is_a(g, n, "Literal") {
        return Err(mal(format!("{n}: expected a ddl:Literal")));
    }
    Ok(Lit {
        pred: resolve(g, g.need_node(n, "predicate")?, "Predicate")?,
        args: arg_values(g, n)?,
        neg: g.flag(n, "negated")?,
    })
}

fn lits(g: &G, s: &str, p: &str) -> Result<Vec<Lit>, DdlRefusal> {
    let mut v = g
        .nodes(s, p)
        .into_iter()
        .map(|n| lit_node(g, n))
        .collect::<Result<Vec<_>, _>>()?;
    v.sort_by(|a, b| (&a.pred, &a.args, a.neg).cmp(&(&b.pred, &b.args, b.neg)));
    v.dedup();
    Ok(v)
}

fn members<'a>(g: &'a G, root: &str, p: &str, class: &str) -> Result<Vec<&'a str>, DdlRefusal> {
    let v = g.nodes(root, p);
    for n in &v {
        if !is_a(g, n, class) {
            return Err(mal(format!("{n}: ddl:{p} member is not a ddl:{class}")));
        }
    }
    Ok(v)
}

fn finish<T>(mut v: Vec<T>, key: impl Fn(&T) -> &str, what: &str) -> Result<Vec<T>, DdlRefusal> {
    v.sort_by(|a, b| key(a).cmp(key(b)));
    for w in v.windows(2) {
        if key(&w[0]) == key(&w[1]) {
            return Err(mal(format!("duplicate {what} name {:?}", key(&w[0]))));
        }
    }
    Ok(v)
}

/// Extract the emitter-neutral [`Model`] from an admitted Turtle graph.
pub fn extract(turtle: &str) -> Result<Model, DdlRefusal> {
    let g = G::parse(turtle)?;
    let roots = g.subjects_of("Model");
    let root = match roots.as_slice() {
        [r] => *r,
        [] => return Err(mal("no ddl:Model root")),
        _ => return Err(mal("multiple ddl:Model roots")),
    };

    let mut types = Vec::new();
    for s in members(&g, root, "hasType", "Type")? {
        let parent = g
            .node(s, "parent")?
            .map(|p| resolve(&g, p, "Type"))
            .transpose()?;
        types.push(TypeDecl {
            name: name(&g, s)?,
            parent,
        });
    }
    let types = finish(types, |t| &t.name, "type")?;

    let mut objects = Vec::new();
    for s in members(&g, root, "hasObject", "Object")? {
        objects.push(Obj {
            name: name(&g, s)?,
            ty: resolve(&g, g.need_node(s, "type")?, "Type")?,
        });
    }
    let objects = finish(objects, |o| &o.name, "object")?;

    let mut predicates = Vec::new();
    for s in members(&g, root, "hasPredicate", "Predicate")? {
        predicates.push(Pred {
            name: name(&g, s)?,
            args: params(&g, s)?,
        });
    }
    let predicates = finish(predicates, |p| &p.name, "predicate")?;

    let mut actions = Vec::new();
    for s in members(&g, root, "hasAction", "Action")? {
        actions.push(Action {
            name: name(&g, s)?,
            params: params(&g, s)?,
            pre: lits(&g, s, "precondition")?,
            eff: lits(&g, s, "effect")?,
            duration: g.uint(s, "duration")?,
        });
    }
    let actions = finish(actions, |a| &a.name, "action")?;

    let mut tasks = Vec::new();
    for s in members(&g, root, "hasTask", "Task")? {
        tasks.push(Task {
            name: name(&g, s)?,
            params: params(&g, s)?,
        });
    }
    let tasks = finish(tasks, |t| &t.name, "task")?;

    let mut methods = Vec::new();
    for s in members(&g, root, "hasMethod", "Method")? {
        let subs = ordered(&g, s, "subtask")?;
        let mut pos: BTreeMap<u32, usize> = BTreeMap::new();
        let mut subtasks = Vec::new();
        for (i, (ord, n)) in subs.iter().enumerate() {
            if !is_a(&g, n, "Subtask") {
                return Err(mal(format!("{n}: expected a ddl:Subtask")));
            }
            pos.insert(*ord, i);
            let r = g
                .lit(n, "ref")?
                .ok_or_else(|| mal(format!("{n}: missing ddl:ref")))?;
            subtasks.push((sanitize(r)?, arg_values(&g, n)?));
        }
        let mut order = Vec::new();
        for o in g.nodes(s, "ordering") {
            let b = g
                .uint(o, "before")?
                .ok_or_else(|| mal(format!("{o}: missing ddl:before")))?;
            let a = g
                .uint(o, "after")?
                .ok_or_else(|| mal(format!("{o}: missing ddl:after")))?;
            match (pos.get(&b), pos.get(&a)) {
                (Some(x), Some(y)) => order.push((*x, *y)),
                _ => {
                    return Err(mal(format!(
                        "{o}: ordering names a missing subtask ordinal"
                    )));
                }
            }
        }
        order.sort();
        order.dedup();
        methods.push(Method {
            name: name(&g, s)?,
            task: resolve(&g, g.need_node(s, "task")?, "Task")?,
            params: params(&g, s)?,
            pre: lits(&g, s, "precondition")?,
            subtasks,
            order,
        });
    }
    let methods = finish(methods, |m| &m.name, "method")?;

    let init = lits(&g, root, "init")?;
    let goal = lits(&g, root, "goal")?;

    let mut shocks = Vec::new();
    for s in members(&g, root, "hasShock", "Shock")? {
        let ppm = g
            .uint(s, "ppm")?
            .ok_or_else(|| mal(format!("{s}: missing ddl:ppm")))?;
        if ppm > 1_000_000 {
            return Err(mal(format!("{s}: ddl:ppm {ppm} exceeds 1000000")));
        }
        shocks.push(Shock {
            pred: resolve(&g, g.need_node(s, "predicate")?, "Predicate")?,
            ppm,
        });
    }
    shocks.sort_by(|a, b| (&a.pred, a.ppm).cmp(&(&b.pred, b.ppm)));

    let mut tables = Vec::new();
    for s in members(&g, root, "hasTable", "Table")? {
        let mut columns = Vec::new();
        for (_, c) in ordered(&g, s, "column")? {
            if !is_a(&g, c, "Column") {
                return Err(mal(format!("{c}: expected a ddl:Column")));
            }
            let xsd = g
                .lit(c, "xsd")?
                .ok_or_else(|| mal(format!("{c}: missing ddl:xsd")))?;
            let references = match g.node(c, "references")? {
                None => None,
                Some(r) => {
                    let t = g
                        .lit(r, "refTable")?
                        .ok_or_else(|| mal(format!("{r}: missing ddl:refTable")))?;
                    let col = g
                        .lit(r, "refColumn")?
                        .ok_or_else(|| mal(format!("{r}: missing ddl:refColumn")))?;
                    Some((sanitize(t)?, sanitize(col)?))
                }
            };
            columns.push(Column {
                name: name(&g, c)?,
                xsd: xsd.to_string(),
                not_null: g.flag(c, "notNull")?,
                primary_key: g.flag(c, "primaryKey")?,
                references,
            });
        }
        let mut seen = std::collections::BTreeSet::new();
        for c in &columns {
            if !seen.insert(c.name.clone()) {
                return Err(mal(format!("duplicate column {:?} in table {s}", c.name)));
            }
        }
        let pred = g
            .node(s, "predicate")?
            .map(|p| resolve(&g, p, "Predicate"))
            .transpose()?;
        tables.push(Table {
            name: name(&g, s)?,
            columns,
            pred,
        });
    }
    let tables = finish(tables, |t| &t.name, "table")?;

    let model_name = name(&g, root)?;
    Ok(Model {
        name: model_name,
        types,
        objects,
        predicates,
        actions,
        tasks,
        methods,
        init,
        goal,
        shocks,
        tables,
    })
}
