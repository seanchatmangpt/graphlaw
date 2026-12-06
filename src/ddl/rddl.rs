//! RDDL emitter (PRD-3). Pure function of `&Model`; integer-only probability formatting.
//!
//! Mapping: predicates -> bool state-fluents; actions -> bool action-fluents; each
//! predicate cpf applies action add/delete effects, else persists, else (for a
//! `Model.shocks` predicate) draws `Bernoulli(ppm/1e6)`; goal literals -> reward.

use super::model::{Lit, Model};
use super::refusal::DdlRefusal;

fn unsupported(what: String) -> DdlRefusal {
    DdlRefusal::Unsupported {
        construct: format!("rddl: {what}"),
    }
}

fn malformed(what: String) -> DdlRefusal {
    DdlRefusal::Malformed {
        detail: format!("rddl: {what}"),
    }
}

/// Render `ppm` (0..=1_000_000) as a decimal with six fractional digits, integer arithmetic only.
pub fn ppm_decimal(ppm: u32) -> String {
    format!("{}.{:06}", ppm / 1_000_000, ppm % 1_000_000)
}

fn call(name: &str, args: &[String]) -> String {
    if args.is_empty() {
        name.to_string()
    } else {
        format!("{}({})", name, args.join(", "))
    }
}

/// Condition under which action effects of polarity `neg` fire on predicate `pred`
/// with head variables `?v0..`.
fn effect_cond(
    m: &Model,
    pred: &str,
    arity: usize,
    neg: bool,
) -> Result<Option<String>, DdlRefusal> {
    let mut terms: Vec<String> = Vec::new();
    for a in &m.actions {
        for l in a.eff.iter().filter(|l| l.pred == pred && l.neg == neg) {
            if l.args.len() != arity {
                return Err(malformed(format!(
                    "effect {} in action {} has arity {}, predicate arity {}",
                    pred,
                    a.name,
                    l.args.len(),
                    arity
                )));
            }
            let mut conj: Vec<String> = Vec::new();
            let act_args: Vec<String> = a
                .params
                .iter()
                .map(|(p, _)| format!("?q_{}", p.trim_start_matches('?')))
                .collect();
            conj.push(call(&a.name, &act_args));
            for (i, arg) in l.args.iter().enumerate() {
                let key = arg.trim_start_matches('?');
                if !a
                    .params
                    .iter()
                    .any(|(p, _)| p.trim_start_matches('?') == key)
                {
                    return Err(malformed(format!(
                        "effect argument {} of {} in action {} is not an action parameter",
                        arg, pred, a.name
                    )));
                }
                conj.push(format!("(?v{} == ?q_{})", i, key));
            }
            let body = conj.join(" ^ ");
            if a.params.is_empty() {
                terms.push(body);
            } else {
                let qs: Vec<String> = a
                    .params
                    .iter()
                    .map(|(p, t)| format!("?q_{} : {}", p.trim_start_matches('?'), t))
                    .collect();
                terms.push(format!("(exists_{{{}}} [{}])", qs.join(", "), body));
            }
        }
    }
    if terms.is_empty() {
        Ok(None)
    } else {
        Ok(Some(terms.join(" | ")))
    }
}

fn goal_term(m: &Model, l: &Lit) -> Result<String, DdlRefusal> {
    let p = m
        .predicates
        .iter()
        .find(|p| p.name == l.pred)
        .ok_or_else(|| malformed(format!("goal predicate {} is undeclared", l.pred)))?;
    if p.args.len() != l.args.len() {
        return Err(malformed(format!("goal literal {} arity mismatch", l.pred)));
    }
    let args: Vec<String> = l.args.iter().map(|a| format!("@{}", a)).collect();
    let t = call(&l.pred, &args);
    Ok(if l.neg { format!("~{}", t) } else { t })
}

pub fn emit(m: &Model) -> Result<String, DdlRefusal> {
    crate::ddl::budget::charge(m)?;
    if m.name.is_empty() {
        return Err(malformed("model has empty name".to_string()));
    }
    for t in &m.types {
        if t.parent.is_some() {
            return Err(unsupported(format!(
                "type {} has a parent; RDDL object types are flat",
                t.name
            )));
        }
        if !m.objects.iter().any(|o| o.ty == t.name) {
            return Err(malformed(format!(
                "type {} has no objects; RDDL instance needs a non-empty domain",
                t.name
            )));
        }
    }
    for p in &m.predicates {
        if m.actions.iter().any(|a| a.name == p.name) {
            return Err(malformed(format!(
                "name {} is both predicate and action",
                p.name
            )));
        }
    }
    for s in &m.shocks {
        if s.ppm > 1_000_000 {
            return Err(malformed(format!(
                "shock {} ppm {} exceeds 1000000",
                s.pred, s.ppm
            )));
        }
        if !m.predicates.iter().any(|p| p.name == s.pred) {
            return Err(malformed(format!(
                "shock predicate {} is undeclared",
                s.pred
            )));
        }
    }

    let mut o = String::new();
    o.push_str(&format!("domain {} {{\n", m.name));
    o.push_str("    requirements = {\n        reward-deterministic\n    };\n\n");

    o.push_str("    types {\n");
    for t in &m.types {
        o.push_str(&format!("        {} : object;\n", t.name));
    }
    o.push_str("    };\n\n");

    o.push_str("    pvariables {\n");
    for p in &m.predicates {
        let tys: Vec<&str> = p.args.iter().map(|(_, t)| t.as_str()).collect();
        let sig = if tys.is_empty() {
            p.name.clone()
        } else {
            format!("{}({})", p.name, tys.join(", "))
        };
        o.push_str(&format!(
            "        {} : {{ state-fluent, bool, default = false }};\n",
            sig
        ));
    }
    for a in &m.actions {
        let tys: Vec<&str> = a.params.iter().map(|(_, t)| t.as_str()).collect();
        let sig = if tys.is_empty() {
            a.name.clone()
        } else {
            format!("{}({})", a.name, tys.join(", "))
        };
        o.push_str(&format!(
            "        {} : {{ action-fluent, bool, default = false }};\n",
            sig
        ));
    }
    o.push_str("    };\n\n");

    o.push_str("    cpfs {\n");
    for p in &m.predicates {
        let heads: Vec<String> = (0..p.args.len()).map(|i| format!("?v{}", i)).collect();
        // prime goes after the name: p'(?v0) / p'
        let lhs = if heads.is_empty() {
            format!("{}'", p.name)
        } else {
            format!("{}'({})", p.name, heads.join(", "))
        };
        let base = match m.shocks.iter().find(|s| s.pred == p.name) {
            Some(s) => format!("Bernoulli({})", ppm_decimal(s.ppm)),
            None => call(&p.name, &heads),
        };
        let del = effect_cond(m, &p.name, p.args.len(), true)?;
        let add = effect_cond(m, &p.name, p.args.len(), false)?;
        let mut rhs = base;
        if let Some(a) = add {
            rhs = format!("if ({}) then true else {}", a, rhs);
        }
        if let Some(d) = del {
            rhs = format!("if ({}) then false else {}", d, rhs);
        }
        o.push_str(&format!("        {} = {};\n", lhs, rhs));
    }
    o.push_str("    };\n\n");

    if m.goal.is_empty() {
        o.push_str("    reward = 0;\n");
    } else {
        let mut ts: Vec<String> = Vec::new();
        for g in &m.goal {
            ts.push(goal_term(m, g)?);
        }
        o.push_str(&format!(
            "    reward = if ({}) then 1 else 0;\n",
            ts.join(" ^ ")
        ));
    }
    o.push_str("}\n\n");

    o.push_str(&format!(
        "non-fluents {}_nf {{\n    domain = {};\n    objects {{\n",
        m.name, m.name
    ));
    for t in &m.types {
        let names: Vec<&str> = m
            .objects
            .iter()
            .filter(|x| x.ty == t.name)
            .map(|x| x.name.as_str())
            .collect();
        o.push_str(&format!("        {} : {{{}}};\n", t.name, names.join(", ")));
    }
    o.push_str("    };\n}\n\n");

    o.push_str(&format!(
        "instance {}_inst {{\n    domain = {};\n    non-fluents = {}_nf;\n",
        m.name, m.name, m.name
    ));
    let mut inits: Vec<String> = Vec::new();
    for l in m.init.iter().filter(|l| !l.neg) {
        if !m.predicates.iter().any(|p| p.name == l.pred) {
            return Err(malformed(format!(
                "init predicate {} is undeclared",
                l.pred
            )));
        }
        inits.push(format!("        {};\n", call(&l.pred, &l.args)));
    }
    // The real parser rejects an empty init-state block; omit it (all fluents default false).
    if !inits.is_empty() {
        o.push_str("    init-state {\n");
        for i in &inits {
            o.push_str(i);
        }
        o.push_str("    };\n");
    }
    o.push_str("    max-nondef-actions = pos-inf;\n    horizon = 40;\n    discount = 1.0;\n}\n");
    Ok(o)
}
