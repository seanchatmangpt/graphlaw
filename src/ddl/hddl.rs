//! HDDL emitter (v26.11.30, PRD-2): pure functions of `&Model`.
//!
//! Output grammar follows the published HDDL surface (`:task`, `:method` with
//! `:task`/`:precondition`/`:ordered-subtasks` or `:subtasks` + `:ordering`, primitive
//! `:action`). A method whose ordering constraints are exactly the total chain over its
//! subtasks is rendered with `:ordered-subtasks`; any other ordering set is rendered with
//! `:subtasks` + `:ordering`, so dropping an ordering edge changes the text.

use super::model::{Lit, Method, Model};
use super::refusal::DdlRefusal;
use std::fmt;

/// Typed refusal for HDDL emission (never a panic on input).
#[derive(Debug, Clone, PartialEq, Eq)]
enum HddlError {
    /// A method ordering constraint names a subtask index outside `subtasks`.
    OrderIndexOutOfRange {
        method: String,
        before: usize,
        after: usize,
        len: usize,
    },
    /// A method ordering constraint orders a subtask before itself.
    OrderSelfEdge { method: String, index: usize },
    /// The problem needs a root task but the model declares none.
    NoRootTask,
    /// No object of a task parameter's type (or a subtype) exists to ground the root task.
    NoObjectForType {
        task: String,
        param: String,
        ty: String,
    },
    /// `:init` holds a negative literal, which HDDL init lists cannot express.
    NegativeInit { pred: String },
    /// An empty identifier cannot be emitted.
    EmptyName { context: &'static str },
}

impl fmt::Display for HddlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HddlError::OrderIndexOutOfRange {
                method,
                before,
                after,
                len,
            } => write!(
                f,
                "hddl: method {method} ordering ({before},{after}) outside {len} subtasks"
            ),
            HddlError::OrderSelfEdge { method, index } => {
                write!(
                    f,
                    "hddl: method {method} orders subtask {index} before itself"
                )
            }
            HddlError::NoRootTask => {
                write!(f, "hddl: model declares no task for the problem :htn root")
            }
            HddlError::NoObjectForType { task, param, ty } => write!(
                f,
                "hddl: no object of type {ty} to ground parameter {param} of task {task}"
            ),
            HddlError::NegativeInit { pred } => write!(f, "hddl: negative :init literal on {pred}"),
            HddlError::EmptyName { context } => write!(f, "hddl: empty name in {context}"),
        }
    }
}

impl From<HddlError> for DdlRefusal {
    fn from(e: HddlError) -> Self {
        match e {
            HddlError::NegativeInit { .. } => DdlRefusal::Unsupported {
                construct: e.to_string(),
            },
            _ => DdlRefusal::Malformed {
                detail: e.to_string(),
            },
        }
    }
}

fn var(name: &str) -> String {
    format!("?{}", name.strip_prefix('?').unwrap_or(name))
}

fn typed(params: &[(String, String)]) -> String {
    params
        .iter()
        .map(|(n, t)| format!("{} - {}", var(n), t))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Variable if `a` names a declared parameter (with or without `?`), else a constant.
fn term(a: &str, params: &[(String, String)]) -> String {
    let bare = a.strip_prefix('?').unwrap_or(a);
    if params
        .iter()
        .any(|(n, _)| n.strip_prefix('?').unwrap_or(n) == bare)
    {
        format!("?{bare}")
    } else {
        a.to_string()
    }
}

fn atom(name: &str, args: &[String], params: &[(String, String)]) -> String {
    let mut s = format!("({name}");
    for a in args {
        s.push(' ');
        s.push_str(&term(a, params));
    }
    s.push(')');
    s
}

fn lit(l: &Lit, params: &[(String, String)]) -> String {
    let a = atom(&l.pred, &l.args, params);
    if l.neg { format!("(not {a})") } else { a }
}

fn conj(lits: &[Lit], params: &[(String, String)]) -> String {
    match lits {
        [one] => lit(one, params),
        _ => {
            let body: Vec<String> = lits.iter().map(|l| lit(l, params)).collect();
            format!(
                "(and{}{})",
                if body.is_empty() { "" } else { " " },
                body.join(" ")
            )
        }
    }
}

fn is_total_chain(m: &Method) -> bool {
    let n = m.subtasks.len();
    if n < 2 {
        return m.order.is_empty();
    }
    let mut seen = vec![false; n - 1];
    for &(b, a) in &m.order {
        if b >= n - 1 || b.checked_add(1) != Some(a) {
            return false;
        }
        seen[b] = true;
    }
    seen.iter().all(|s| *s)
}

fn check_nonempty(s: &str, context: &'static str) -> Result<(), HddlError> {
    if s.is_empty() {
        Err(HddlError::EmptyName { context })
    } else {
        Ok(())
    }
}

fn emit_method(m: &Method, out: &mut String) -> Result<(), HddlError> {
    check_nonempty(&m.name, "method")?;
    let n = m.subtasks.len();
    for &(b, a) in &m.order {
        if b >= n || a >= n {
            return Err(HddlError::OrderIndexOutOfRange {
                method: m.name.clone(),
                before: b,
                after: a,
                len: n,
            });
        }
        if a == b {
            return Err(HddlError::OrderSelfEdge {
                method: m.name.clone(),
                index: b,
            });
        }
    }
    out.push_str(&format!("  (:method {}\n", m.name));
    out.push_str(&format!("    :parameters ({})\n", typed(&m.params)));
    let head_args: Vec<String> = m.params.iter().map(|(p, _)| p.clone()).collect();
    out.push_str(&format!(
        "    :task {}\n",
        atom(&m.task, &head_args, &m.params)
    ));
    if !m.pre.is_empty() {
        out.push_str(&format!("    :precondition {}\n", conj(&m.pre, &m.params)));
    }
    let calls: Vec<String> = m
        .subtasks
        .iter()
        .enumerate()
        .map(|(i, (name, args))| format!("(t{} {})", i + 1, atom(name, args, &m.params)))
        .collect();
    let net = format!(
        "(and{}{})",
        if calls.is_empty() { "" } else { " " },
        calls.join(" ")
    );
    if is_total_chain(m) {
        out.push_str(&format!("    :ordered-subtasks {net})\n"));
    } else {
        out.push_str(&format!("    :subtasks {net}\n"));
        let edges: Vec<String> = m
            .order
            .iter()
            .map(|(b, a)| format!("(< t{} t{})", b + 1, a + 1))
            .collect();
        out.push_str(&format!(
            "    :ordering (and{}{}))\n",
            if edges.is_empty() { "" } else { " " },
            edges.join(" ")
        ));
    }
    Ok(())
}

/// Emit the HDDL domain text for `model`.
pub fn emit_domain(model: &Model) -> Result<String, DdlRefusal> {
    crate::ddl::budget::charge(model)?;
    domain_inner(model).map_err(DdlRefusal::from)
}

fn domain_inner(model: &Model) -> Result<String, HddlError> {
    check_nonempty(&model.name, "domain")?;
    let mut o = String::new();
    o.push_str(&format!("(define (domain {})\n", model.name));
    if !model.types.is_empty() {
        let ts: Vec<String> = model
            .types
            .iter()
            .map(|t| match &t.parent {
                Some(p) => format!("{} - {}", t.name, p),
                None => t.name.clone(),
            })
            .collect();
        o.push_str(&format!("  (:types {})\n", ts.join(" ")));
    }
    if !model.predicates.is_empty() {
        o.push_str("  (:predicates\n");
        for p in &model.predicates {
            check_nonempty(&p.name, "predicate")?;
            let ps = typed(&p.args);
            o.push_str(&format!(
                "    ({}{}{})\n",
                p.name,
                if ps.is_empty() { "" } else { " " },
                ps
            ));
        }
        o.push_str("  )\n");
    }
    for t in &model.tasks {
        check_nonempty(&t.name, "task")?;
        o.push_str(&format!(
            "  (:task {} :parameters ({}))\n",
            t.name,
            typed(&t.params)
        ));
    }
    for a in &model.actions {
        check_nonempty(&a.name, "action")?;
        if let Some(d) = a.duration {
            o.push_str(&format!("  ; duration {d}\n"));
        }
        o.push_str(&format!("  (:action {}\n", a.name));
        o.push_str(&format!("    :parameters ({})\n", typed(&a.params)));
        if !a.pre.is_empty() {
            o.push_str(&format!("    :precondition {}\n", conj(&a.pre, &a.params)));
        }
        if !a.eff.is_empty() {
            o.push_str(&format!("    :effect {}\n", conj(&a.eff, &a.params)));
        }
        o.push_str("  )\n");
    }
    for m in &model.methods {
        emit_method(m, &mut o)?;
    }
    o.push_str(")\n");
    Ok(o)
}

fn is_subtype(model: &Model, ty: &str, ancestor: &str) -> bool {
    let mut cur = ty.to_string();
    for _ in 0..=model.types.len() {
        if cur == ancestor || ancestor == "object" {
            return true;
        }
        match model
            .types
            .iter()
            .find(|t| t.name == cur)
            .and_then(|t| t.parent.clone())
        {
            Some(p) => cur = p,
            None => return false,
        }
    }
    false
}

/// Emit the HDDL problem text. The `:htn` root network is the declared tasks, in model
/// order, each grounded with the first model object whose type fits each parameter.
pub fn emit_problem(model: &Model) -> Result<String, DdlRefusal> {
    crate::ddl::budget::charge(model)?;
    problem_inner(model).map_err(DdlRefusal::from)
}

fn problem_inner(model: &Model) -> Result<String, HddlError> {
    check_nonempty(&model.name, "problem")?;
    if model.tasks.is_empty() {
        return Err(HddlError::NoRootTask);
    }
    let mut roots = Vec::new();
    for (i, t) in model.tasks.iter().enumerate() {
        let mut args = Vec::new();
        for (p, ty) in &t.params {
            let obj = model
                .objects
                .iter()
                .find(|o| is_subtype(model, &o.ty, ty))
                .ok_or_else(|| HddlError::NoObjectForType {
                    task: t.name.clone(),
                    param: p.clone(),
                    ty: ty.clone(),
                })?;
            args.push(obj.name.clone());
        }
        let mut s = format!("(m{} ({}", i + 1, t.name);
        for a in &args {
            s.push(' ');
            s.push_str(a);
        }
        s.push_str("))");
        roots.push(s);
    }
    let mut o = String::new();
    o.push_str(&format!("(define (problem {}-p1)\n", model.name));
    o.push_str(&format!("  (:domain {})\n", model.name));
    if !model.objects.is_empty() {
        let os: Vec<String> = model
            .objects
            .iter()
            .map(|ob| format!("{} - {}", ob.name, ob.ty))
            .collect();
        o.push_str(&format!("  (:objects {})\n", os.join(" ")));
    }
    o.push_str(&format!(
        "  (:htn\n    :parameters ()\n    :ordered-subtasks (and {}))\n",
        roots.join(" ")
    ));
    let mut init = Vec::new();
    for l in &model.init {
        if l.neg {
            return Err(HddlError::NegativeInit {
                pred: l.pred.clone(),
            });
        }
        init.push(atom(&l.pred, &l.args, &[]));
    }
    o.push_str(&format!(
        "  (:init{}{})\n",
        if init.is_empty() { "" } else { " " },
        init.join(" ")
    ));
    o.push_str(&format!("  (:goal {})\n", conj(&model.goal, &[])));
    o.push_str(")\n");
    Ok(o)
}
