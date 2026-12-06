//! PDDL 2.1 emitter (typing, negative preconditions, durative actions).
//! Pure function of `&Model` (ARD-1). Unprojectable input is a typed refusal, never a skip.

use crate::ddl::model::{Action, Lit, Model};
use crate::ddl::refusal::DdlRefusal;
use std::fmt::Write as _;

/// Structural problems in the model (undeclared names, arity, bad identifiers).
fn refuse(construct: &str, detail: String) -> DdlRefusal {
    DdlRefusal::Malformed {
        detail: format!("{construct}: {detail}"),
    }
}

/// Constructs PDDL cannot express.
fn unsupported(construct: &str, detail: String) -> DdlRefusal {
    DdlRefusal::Unsupported {
        construct: format!("{construct}: {detail}"),
    }
}

fn ident(kind: &str, s: &str) -> Result<(), DdlRefusal> {
    let mut chars = s.chars();
    let ok = match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {
            chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        }
        _ => false,
    };
    if ok {
        Ok(())
    } else {
        Err(refuse(
            "pddl-identifier",
            format!("{kind} `{s}` is not a PDDL name"),
        ))
    }
}

fn var(s: &str) -> &str {
    s.trim_start_matches('?')
}

fn type_known(m: &Model, t: &str) -> bool {
    t == "object" || m.types.iter().any(|d| d.name == t)
}

fn typed_list(m: &Model, kind: &str, items: &[(String, String)]) -> Result<String, DdlRefusal> {
    let mut out = String::new();
    for (i, (n, t)) in items.iter().enumerate() {
        ident(kind, var(n))?;
        ident("type", t).or_else(|e| if t == "object" { Ok(()) } else { Err(e) })?;
        if !type_known(m, t) {
            return Err(refuse(
                "pddl-type",
                format!("undeclared type `{t}` in {kind} `{n}`"),
            ));
        }
        if i > 0 {
            out.push(' ');
        }
        let _ = write!(out, "?{} - {}", var(n), t);
    }
    Ok(out)
}

fn lit_text(m: &Model, l: &Lit, vars: &[&str], allow_vars: bool) -> Result<String, DdlRefusal> {
    let p = m
        .predicates
        .iter()
        .find(|p| p.name == l.pred)
        .ok_or_else(|| {
            refuse(
                "pddl-predicate",
                format!("undeclared predicate `{}`", l.pred),
            )
        })?;
    if p.args.len() != l.args.len() {
        return Err(refuse(
            "pddl-arity",
            format!(
                "predicate `{}` takes {} args, literal has {}",
                p.name,
                p.args.len(),
                l.args.len()
            ),
        ));
    }
    let mut atom = format!("({}", l.pred);
    for a in &l.args {
        let bare = var(a);
        if allow_vars && vars.contains(&bare) {
            let _ = write!(atom, " ?{bare}");
        } else if m.objects.iter().any(|o| o.name == *a) {
            let _ = write!(atom, " {a}");
        } else {
            return Err(refuse(
                "pddl-term",
                format!(
                    "argument `{a}` of `{}` is neither a parameter nor a declared object",
                    l.pred
                ),
            ));
        }
    }
    atom.push(')');
    Ok(if l.neg { format!("(not {atom})") } else { atom })
}

fn conj(items: &[String]) -> String {
    if items.is_empty() {
        "(and)".to_string()
    } else {
        format!("(and {})", items.join(" "))
    }
}

fn emit_action(m: &Model, a: &Action, out: &mut String) -> Result<(), DdlRefusal> {
    ident("action", &a.name)?;
    let params = typed_list(m, "parameter", &a.params)?;
    let vars: Vec<&str> = a.params.iter().map(|(n, _)| var(n)).collect();
    let mut pre = Vec::new();
    for l in &a.pre {
        pre.push(lit_text(m, l, &vars, true)?);
    }
    let mut eff = Vec::new();
    for l in &a.eff {
        eff.push(lit_text(m, l, &vars, true)?);
    }
    match a.duration {
        None => {
            let _ = write!(
                out,
                "  (:action {}\n    :parameters ({})\n    :precondition {}\n    :effect {})\n",
                a.name,
                params,
                conj(&pre),
                conj(&eff)
            );
        }
        Some(0) => {
            return Err(unsupported(
                "pddl-duration",
                format!("durative action `{}` has zero duration", a.name),
            ));
        }
        Some(d) => {
            let cond: Vec<String> = pre.iter().map(|p| format!("(at start {p})")).collect();
            let effs: Vec<String> = eff.iter().map(|e| format!("(at end {e})")).collect();
            let _ = write!(
                out,
                "  (:durative-action {}\n    :parameters ({})\n    :duration (= ?duration {})\n    :condition {}\n    :effect {})\n",
                a.name,
                params,
                d,
                conj(&cond),
                conj(&effs)
            );
        }
    }
    Ok(())
}

/// Emit a PDDL 2.1 domain file.
pub fn emit_domain(m: &Model) -> Result<String, DdlRefusal> {
    crate::ddl::budget::charge(m)?;
    ident("domain", &m.name)?;
    for t in &m.types {
        ident("type", &t.name)?;
        if let Some(p) = &t.parent
            && !type_known(m, p)
        {
            return Err(refuse(
                "pddl-type",
                format!("type `{}` has undeclared parent `{p}`", t.name),
            ));
        }
    }
    let mut reqs = vec![":strips"];
    if !m.types.is_empty() {
        reqs.push(":typing");
    }
    if m.actions.iter().any(|a| a.pre.iter().any(|l| l.neg)) {
        reqs.push(":negative-preconditions");
    }
    if m.actions.iter().any(|a| a.duration.is_some()) {
        reqs.push(":durative-actions");
    }
    let mut out = String::new();
    let _ = writeln!(out, "(define (domain {})", m.name);
    let _ = writeln!(out, "  (:requirements {})", reqs.join(" "));
    if !m.types.is_empty() {
        let items: Vec<String> = m
            .types
            .iter()
            .filter(|t| t.name != "object")
            .map(|t| format!("{} - {}", t.name, t.parent.as_deref().unwrap_or("object")))
            .collect();
        let _ = writeln!(out, "  (:types {})", items.join(" "));
    }
    if !m.predicates.is_empty() {
        let _ = writeln!(out, "  (:predicates");
        for p in &m.predicates {
            ident("predicate", &p.name)?;
            let args = typed_list(m, "predicate argument", &p.args)?;
            if args.is_empty() {
                let _ = writeln!(out, "    ({})", p.name);
            } else {
                let _ = writeln!(out, "    ({} {})", p.name, args);
            }
        }
        let _ = writeln!(out, "  )");
    }
    for a in &m.actions {
        emit_action(m, a, &mut out)?;
    }
    out.push_str(")\n");
    Ok(out)
}

/// Emit a PDDL 2.1 problem file.
pub fn emit_problem(m: &Model) -> Result<String, DdlRefusal> {
    crate::ddl::budget::charge(m)?;
    ident("problem", &m.name)?;
    let mut out = String::new();
    let _ = writeln!(out, "(define (problem {}-problem)", m.name);
    let _ = writeln!(out, "  (:domain {})", m.name);
    if !m.objects.is_empty() {
        let mut items = Vec::new();
        for o in &m.objects {
            ident("object", &o.name)?;
            if !type_known(m, &o.ty) {
                return Err(refuse(
                    "pddl-type",
                    format!("object `{}` has undeclared type `{}`", o.name, o.ty),
                ));
            }
            items.push(format!("{} - {}", o.name, o.ty));
        }
        let _ = writeln!(out, "  (:objects {})", items.join(" "));
    }
    let mut init = Vec::new();
    for l in &m.init {
        if l.neg {
            return Err(unsupported(
                "pddl-init-negation",
                format!(
                    "negative init literal over `{}` (closed-world init has no negation)",
                    l.pred
                ),
            ));
        }
        init.push(lit_text(m, l, &[], false)?);
    }
    let _ = writeln!(out, "  (:init {})", init.join(" "));
    let mut goal = Vec::new();
    for l in &m.goal {
        goal.push(lit_text(m, l, &[], false)?);
    }
    let _ = writeln!(out, "  (:goal {})", conj(&goal));
    out.push_str(")\n");
    Ok(out)
}
