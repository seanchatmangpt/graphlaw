//! PRD-8 closure pass: delete-relaxed reachability of facts, objects and actions from
//! `init` under action effects (a real least fixpoint, deterministic: all state lives in
//! `BTree*` collections and effects are applied in sorted order per round).
//!
//! Soundness: negative preconditions are ignored (delete relaxation), so the computed
//! set over-approximates what any plan can reach; pruning never drops a reachable object.
//! Budgets mirror the Datalog ABI limits (`MAX_DATALOG_*`); exceeding one is a
//! `ResourceLimit` refusal.

use std::collections::{BTreeMap, BTreeSet};

use super::model::{Action, Lit, Model};
use super::refusal::DdlRefusal;

#[cfg(feature = "abi")]
use crate::abi::{
    MAX_DATALOG_DERIVED_FACTS, MAX_DATALOG_FACTS, MAX_DATALOG_JOIN_STEPS, MAX_DATALOG_RULES,
};

#[cfg(not(feature = "abi"))]
const MAX_DATALOG_RULES: usize = 10_000;
#[cfg(not(feature = "abi"))]
const MAX_DATALOG_FACTS: usize = 100_000;
#[cfg(not(feature = "abi"))]
const MAX_DATALOG_DERIVED_FACTS: usize = 200_000;
#[cfg(not(feature = "abi"))]
const MAX_DATALOG_JOIN_STEPS: u64 = 50_000_000;

/// Single construction point for the budget refusal.
fn limit(budget: &'static str) -> DdlRefusal {
    DdlRefusal::ResourceLimit { limit: budget }
}

type Fact = (String, Vec<String>);

struct Ctx<'a> {
    obj_ty: BTreeMap<&'a str, &'a str>,
    parent: BTreeMap<&'a str, &'a str>,
    objects: Vec<&'a str>,
    steps: u64,
}

impl Ctx<'_> {
    fn is_subtype(&self, ty: &str, want: &str) -> bool {
        if want == "object" || want == ty {
            return true;
        }
        let mut cur = ty;
        for _ in 0..=self.parent.len() {
            match self.parent.get(cur) {
                Some(p) => {
                    if *p == want {
                        return true;
                    }
                    cur = p;
                }
                None => return false,
            }
        }
        false
    }

    fn admits(&self, obj: &str, want: &str) -> bool {
        match self.obj_ty.get(obj) {
            Some(t) => self.is_subtype(t, want),
            None => false,
        }
    }

    fn tick(&mut self) -> Result<(), DdlRefusal> {
        self.steps += 1;
        if self.steps > MAX_DATALOG_JOIN_STEPS {
            return Err(limit("MAX_DATALOG_JOIN_STEPS"));
        }
        Ok(())
    }
}

fn ground(arg: &str, binding: &BTreeMap<String, String>) -> String {
    binding.get(arg).cloned().unwrap_or_else(|| arg.to_string())
}

struct SolveCtx<'a> {
    a: &'a Action,
    pos: &'a [&'a Lit],
    facts: &'a BTreeMap<String, BTreeSet<Vec<String>>>,
    out: &'a mut BTreeSet<Fact>,
    fired: &'a mut bool,
}

/// Join the positive preconditions of `s.a` against `s.facts`, then enumerate any parameter
/// still free over its typed objects; push every ground positive effect into `s.out`.
fn solve(
    ctx: &mut Ctx<'_>,
    s: &mut SolveCtx<'_>,
    i: usize,
    binding: &mut BTreeMap<String, String>,
) -> Result<(), DdlRefusal> {
    if i == s.pos.len() {
        return bind_free(ctx, s.a, 0, binding, s.out, s.fired);
    }
    let lit = s.pos[i];
    let Some(rows) = s.facts.get(&lit.pred) else {
        return Ok(());
    };
    for row in rows {
        ctx.tick()?;
        if row.len() != lit.args.len() {
            continue;
        }
        let mut newly: Vec<&str> = Vec::new();
        let mut ok = true;
        for (arg, val) in lit.args.iter().zip(row.iter()) {
            if let Some((_, ty)) = s.a.params.iter().find(|(n, _)| n == arg) {
                match binding.get(arg) {
                    Some(b) => {
                        if b != val {
                            ok = false;
                            break;
                        }
                    }
                    None => {
                        if !ctx.admits(val, ty) {
                            ok = false;
                            break;
                        }
                        binding.insert(arg.clone(), val.clone());
                        newly.push(arg.as_str());
                    }
                }
            } else if arg != val {
                ok = false;
                break;
            }
        }
        if ok {
            solve(ctx, s, i + 1, binding)?;
        }
        for n in newly {
            binding.remove(n);
        }
    }
    Ok(())
}

fn bind_free(
    ctx: &mut Ctx<'_>,
    a: &Action,
    p: usize,
    binding: &mut BTreeMap<String, String>,
    out: &mut BTreeSet<Fact>,
    fired: &mut bool,
) -> Result<(), DdlRefusal> {
    if p == a.params.len() {
        *fired = true;
        for e in a.eff.iter().filter(|e| !e.neg) {
            out.insert((
                e.pred.clone(),
                e.args.iter().map(|x| ground(x, binding)).collect(),
            ));
        }
        return Ok(());
    }
    let (name, ty) = &a.params[p];
    if binding.contains_key(name) {
        return bind_free(ctx, a, p + 1, binding, out, fired);
    }
    let candidates: Vec<&str> = ctx
        .objects
        .iter()
        .copied()
        .filter(|o| ctx.admits(o, ty))
        .collect();
    for o in candidates {
        ctx.tick()?;
        binding.insert(name.clone(), o.to_string());
        bind_free(ctx, a, p + 1, binding, out, fired)?;
        binding.remove(name);
    }
    Ok(())
}

/// Prune `m` to its reachable closure: unreachable objects, never-applicable actions
/// (unless a method names them) and negative init facts over dropped objects are removed.
pub fn prune(m: &Model) -> Result<Model, DdlRefusal> {
    prune_with_budget(m, MAX_DATALOG_DERIVED_FACTS)
}

/// `prune` with an explicit cap on stored facts (seeded plus derived).
pub fn prune_with_budget(m: &Model, derived_fact_budget: usize) -> Result<Model, DdlRefusal> {
    if m.actions.len() > MAX_DATALOG_RULES {
        return Err(limit("MAX_DATALOG_RULES"));
    }
    if m.init.len() > MAX_DATALOG_FACTS {
        return Err(limit("MAX_DATALOG_FACTS"));
    }
    let mut obj_ty: BTreeMap<&str, &str> = BTreeMap::new();
    for o in &m.objects {
        if obj_ty.insert(o.name.as_str(), o.ty.as_str()).is_some() {
            return Err(DdlRefusal::Malformed {
                detail: format!("duplicate object name `{}`", o.name),
            });
        }
    }
    let mut seen_types: BTreeSet<&str> = BTreeSet::new();
    let mut parent: BTreeMap<&str, &str> = BTreeMap::new();
    for t in &m.types {
        if !seen_types.insert(t.name.as_str()) {
            return Err(DdlRefusal::Malformed {
                detail: format!("duplicate type name `{}`", t.name),
            });
        }
        if let Some(p) = t.parent.as_deref() {
            parent.insert(t.name.as_str(), p);
        }
    }
    let mut ctx = Ctx {
        obj_ty,
        parent,
        objects: m.objects.iter().map(|o| o.name.as_str()).collect(),
        steps: 0,
    };

    let mut facts: BTreeMap<String, BTreeSet<Vec<String>>> = BTreeMap::new();
    let mut total = 0usize;
    for l in m.init.iter().filter(|l| !l.neg) {
        if facts
            .entry(l.pred.clone())
            .or_default()
            .insert(l.args.clone())
        {
            total += 1;
        }
    }
    if total > derived_fact_budget {
        return Err(limit("MAX_DATALOG_DERIVED_FACTS"));
    }
    let mut fired_actions: BTreeSet<&str> = BTreeSet::new();

    loop {
        let mut new_facts: BTreeSet<Fact> = BTreeSet::new();
        for a in &m.actions {
            let pos: Vec<&Lit> = a.pre.iter().filter(|l| !l.neg).collect();
            let mut fired = false;
            let mut binding = BTreeMap::new();
            let mut s = SolveCtx {
                a,
                pos: &pos,
                facts: &facts,
                out: &mut new_facts,
                fired: &mut fired,
            };
            solve(&mut ctx, &mut s, 0, &mut binding)?;
            if fired {
                fired_actions.insert(a.name.as_str());
            }
        }
        let mut grew = false;
        for (p, args) in new_facts {
            if facts.entry(p).or_default().insert(args) {
                grew = true;
                total += 1;
                if total > derived_fact_budget {
                    return Err(limit("MAX_DATALOG_DERIVED_FACTS"));
                }
            }
        }
        if !grew {
            break;
        }
    }

    let mut keep: BTreeSet<&str> = BTreeSet::new();
    for rows in facts.values() {
        for row in rows {
            keep.extend(row.iter().map(String::as_str));
        }
    }
    for l in &m.goal {
        keep.extend(l.args.iter().map(String::as_str));
    }

    let method_actions: BTreeSet<&str> = m
        .methods
        .iter()
        .flat_map(|me| me.subtasks.iter().map(|(n, _)| n.as_str()))
        .collect();

    let mut out = m.clone();
    out.objects.retain(|o| keep.contains(o.name.as_str()));
    out.init.retain(|l| {
        !l.neg
            || l.args
                .iter()
                .all(|a| keep.contains(a.as_str()) || !ctx.obj_ty.contains_key(a.as_str()))
    });
    out.actions.retain(|a| {
        fired_actions.contains(a.name.as_str()) || method_actions.contains(a.name.as_str())
    });
    Ok(out)
}
