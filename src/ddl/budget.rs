//! ARD-6 emit budget: a deterministic work estimate charged by every emitter before it runs.

use super::model::Model;
use super::refusal::DdlRefusal;

/// Mirrors `crate::hooks::MAX_WORK_QUADS` (200_000).
pub const MAX_EMIT_WORK_ITEMS: usize = 200_000;

/// Deterministic work estimate: counts of every model element an emitter walks.
pub fn estimate(m: &Model) -> usize {
    let mut n = m
        .types
        .len()
        .saturating_add(m.objects.len())
        .saturating_add(m.predicates.len())
        .saturating_add(m.actions.len())
        .saturating_add(m.tasks.len())
        .saturating_add(m.methods.len())
        .saturating_add(m.init.len())
        .saturating_add(m.goal.len())
        .saturating_add(m.shocks.len())
        .saturating_add(m.tables.len());
    for p in &m.predicates {
        n = n.saturating_add(p.args.len());
    }
    for a in &m.actions {
        n = n
            .saturating_add(a.params.len())
            .saturating_add(a.pre.len())
            .saturating_add(a.eff.len());
    }
    for t in &m.tasks {
        n = n.saturating_add(t.params.len());
    }
    for me in &m.methods {
        n = n
            .saturating_add(me.params.len())
            .saturating_add(me.pre.len())
            .saturating_add(me.subtasks.len())
            .saturating_add(me.order.len());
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
