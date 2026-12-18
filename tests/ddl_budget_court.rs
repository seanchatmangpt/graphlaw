//! ARD-6 budget court: every emitter charges the work budget before emitting.

use graphlaw::ddl::budget::{MAX_EMIT_WORK_ITEMS, charge, charge_with, estimate};
use graphlaw::ddl::refusal::DdlRefusal;
use graphlaw::ddl::{Model, Obj};
use graphlaw::ddl::{arrow_schema, extract, hddl, pddl, powl, rddl, storage_duckdb, storage_sql};

fn padded(n: usize) -> Model {
    Model {
        name: "pad".into(),
        objects: (0..n)
            .map(|i| Obj {
                name: format!("o{i}"),
                ty: "t".into(),
            })
            .collect(),
        ..Model::default()
    }
}

#[test]
fn real_fixture_passes_and_tiny_budget_refuses() {
    let ttl = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/ddl/logistics_min.ttl"
    ))
    .expect("fixture readable");
    let m = extract::extract(&ttl).expect("extract");
    assert!(estimate(&m) > 0);
    assert_eq!(charge(&m), Ok(()));
    assert_eq!(
        charge_with(&m, estimate(&m) - 1),
        Err(DdlRefusal::ResourceLimit {
            limit: "DDL_EMIT_WORK_ITEMS"
        })
    );
    assert_eq!(charge_with(&m, estimate(&m)), Ok(()));
}

#[test]
fn every_emitter_refuses_over_budget_model() {
    let big = padded(MAX_EMIT_WORK_ITEMS + 1);
    let results: Vec<(&str, Result<String, DdlRefusal>)> = vec![
        ("pddl domain", pddl::emit_domain(&big)),
        ("pddl problem", pddl::emit_problem(&big)),
        ("hddl domain", hddl::emit_domain(&big)),
        ("hddl problem", hddl::emit_problem(&big)),
        ("rddl", rddl::emit(&big)),
        ("powl", powl::emit(&big)),
        ("storage sql", storage_sql::emit(&big)),
        ("storage duckdb", storage_duckdb::emit(&big)),
        ("arrow", arrow_schema::emit(&big)),
    ];
    for (label, r) in &results {
        assert!(
            matches!(
                r,
                Err(DdlRefusal::ResourceLimit {
                    limit: "DDL_EMIT_WORK_ITEMS"
                })
            ),
            "{label} must refuse over-budget model with ResourceLimit, got {r:?}"
        );
    }
}

#[test]
fn anti_vacuity_one_pad_fewer_passes_charge() {
    let big = padded(MAX_EMIT_WORK_ITEMS + 1);
    let ok = padded(MAX_EMIT_WORK_ITEMS);
    assert!(charge(&big).is_err());
    assert_eq!(charge(&ok), Ok(()));
}
