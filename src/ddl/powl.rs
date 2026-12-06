//! POWL emitter: pm4py-style POWL model strings, the grammar accepted by
//! `wasm4pm/src/powl_parser.rs::parse_powl_model_string` (mirror of
//! `pm4py/objects/powl/parser.py`):
//!
//! ```text
//! powl ::= "PO=(nodes={" n ("," n)* "}, order={" (a "-->" b) ("," ...)* "})"
//!        | "X (" powl ("," powl)* ")" | "tau" | label
//! ```
//!
//! Mapping: a `Method` becomes a partial order over its subtasks with the
//! `order` pairs as `-->` edges; a task with several methods becomes an `X`
//! (exclusive choice) over its methods; the model root is the single task, or a
//! unordered partial order over all tasks. Pure function of `&Model` (ARD-1).

use crate::ddl::model::{Method, Model};
use crate::ddl::refusal::DdlRefusal;

fn malformed(detail: String) -> DdlRefusal {
    DdlRefusal::Malformed { detail }
}

/// A POWL label is a bare token: it must not contain tokenizer metacharacters
/// and must not collide with the `tau` keyword.
fn check_label(s: &str) -> Result<(), DdlRefusal> {
    let ok = !s.is_empty()
        && s != "tau"
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if ok {
        Ok(())
    } else {
        Err(DdlRefusal::Unsupported {
            construct: format!("powl-label `{s}`"),
        })
    }
}

/// Unique node labels for one partial order (edges address nodes by label).
fn unique_labels(names: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(names.len());
    for (i, n) in names.iter().enumerate() {
        let mut cand = (*n).to_string();
        if out.contains(&cand) {
            cand = format!("{n}_{i}");
            let mut k = i;
            while out.contains(&cand) {
                k += 1;
                cand = format!("{n}_{k}");
            }
        }
        out.push(cand);
    }
    out
}

fn has_cycle(n: usize, edges: &[(usize, usize)]) -> bool {
    let mut indeg = vec![0usize; n];
    for &(_, b) in edges {
        indeg[b] += 1;
    }
    let mut stack: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut seen = 0usize;
    while let Some(v) = stack.pop() {
        seen += 1;
        for &(a, b) in edges {
            if a == v {
                indeg[b] -= 1;
                if indeg[b] == 0 {
                    stack.push(b);
                }
            }
        }
    }
    seen != n
}

fn emit_method(m: &Method) -> Result<String, DdlRefusal> {
    if m.subtasks.is_empty() {
        if !m.order.is_empty() {
            return Err(malformed(format!(
                "method `{}` has ordering over no subtasks",
                m.name
            )));
        }
        return Ok("tau".to_string());
    }
    let n = m.subtasks.len();
    for (name, _) in &m.subtasks {
        check_label(name)?;
    }
    for &(a, b) in &m.order {
        if a >= n || b >= n || a == b {
            return Err(malformed(format!(
                "method `{}` edge {a}->{b} invalid over {n} subtasks",
                m.name
            )));
        }
    }
    if has_cycle(n, &m.order) {
        return Err(malformed(format!("method `{}` ordering is cyclic", m.name)));
    }
    let names: Vec<&str> = m.subtasks.iter().map(|(s, _)| s.as_str()).collect();
    let labels = unique_labels(&names);
    // Labels are single-quoted: pm4py resolves edges by regex alternation over node
    // texts (a label that prefixes another, e.g. `a`/`a_1`, silently drops the edge) and
    // dispatches on leading keywords (`Xray` parses as XOR, `taut` as tau). Quoted
    // labels (`'a'`) are the grammar's literal form and avoid both.
    let q: Vec<String> = labels.iter().map(|l| format!("'{l}'")).collect();
    let edges: Vec<String> = m
        .order
        .iter()
        .map(|&(a, b)| format!("{}-->{}", q[a], q[b]))
        .collect();
    Ok(format!(
        "PO=(nodes={{{}}}, order={{{}}})",
        q.join(", "),
        edges.join(", ")
    ))
}

fn emit_task(m: &Model, task: &str) -> Result<String, DdlRefusal> {
    check_label(task)?;
    let methods: Vec<&Method> = m.methods.iter().filter(|x| x.task == task).collect();
    match methods.len() {
        0 => Ok(format!("'{task}'")),
        1 => emit_method(methods[0]),
        _ => {
            let parts: Result<Vec<String>, DdlRefusal> =
                methods.iter().map(|x| emit_method(x)).collect();
            Ok(format!("X ({})", parts?.join(", ")))
        }
    }
}

/// Emit the POWL model string for `m`.
pub fn emit(m: &Model) -> Result<String, DdlRefusal> {
    crate::ddl::budget::charge(m)?;
    for me in &m.methods {
        if !m.tasks.iter().any(|t| t.name == me.task) {
            return Err(malformed(format!(
                "method `{}` refines undeclared task `{}`",
                me.name, me.task
            )));
        }
    }
    if m.tasks.is_empty() {
        return Err(malformed(
            "model declares no tasks; nothing to project".to_string(),
        ));
    }
    let mut roots: Vec<String> = Vec::with_capacity(m.tasks.len());
    for t in &m.tasks {
        roots.push(emit_task(m, &t.name)?);
    }
    if roots.len() == 1 {
        return Ok(roots.remove(0));
    }
    // Several tasks: nodes are task sub-models; labels are not addressable, so
    // no edges are emitted at the root (tasks are unordered).
    Ok(format!("PO=(nodes={{{}}}, order={{}})", roots.join(", ")))
}
