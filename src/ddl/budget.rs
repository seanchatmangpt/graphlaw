//! ARD-6 emit budget: a deterministic work estimate charged by every emitter before it runs.

use super::model::Model;
use super::refusal::DdlRefusal;

/// Mirrors `crate::hooks::MAX_WORK_QUADS` (200_000).
pub const MAX_EMIT_WORK_ITEMS: usize = 200_000;

/// Deterministic work estimate: counts of every model element an emitter walks.
pub fn estimate(m: &Model) -> usize {
    let mut n = m.types.len() + m.objects.len() + m.predicates.len() + m.actions.len();
    n += m.tasks.len() + m.methods.len() + m.init.len() + m.goal.len() + m.shocks.len();
    n += m.tables.len();
    for p in &m.predicates {
        n = n.saturating_add(p.args.len());
    }
    for a in &m.actions {
        n = n.saturating_add(a.params.len() + a.pre.len() + a.eff.len());
    }
    for t in &m.tasks {
        n = n.saturating_add(t.params.len());
    }
    for me in &m.methods {
        n = n.saturating_add(me.params.len() + me.pre.len() + me.subtasks.len() + me.order.len());
    }
    for t in &m.tables {
        n = n.saturating_add(t.columns.len());
    }
    n
}

/// Refuse when the estimate exceeds `budget`.
pub fn charge_with(m: &Model, budget: usize) -> Result<(), DdlRefusal> {
    if estimate(m) > budget {
        return Err(DdlRefusal::ResourceLimit {
            limit: "DDL_EMIT_WORK_ITEMS",
        });
    }
    Ok(())
}

/// Charge the standing budget `MAX_EMIT_WORK_ITEMS`.
pub fn charge(m: &Model) -> Result<(), DdlRefusal> {
    charge_with(m, MAX_EMIT_WORK_ITEMS)
}
