//! ARD-6 budget court: every emitter charges the work budget before emitting.

use graphlaw::ddl::budget::{charge, charge_with, estimate, MAX_EMIT_WORK_ITEMS};
use graphlaw::ddl::{arrow_schema, extract, hddl, pddl, powl, rddl, storage_duckdb, storage_sql};
use graphlaw::ddl::refusal::DdlRefusal;
use graphlaw::ddl::{Model, Obj};

fn padded(n: usize) -> Model {
    Model {
        name: "pad".into(),
        objects: (0..n).map(|i| Obj { name: format!("o{i}"), ty: "t".into() }).collect(),
        ..Model::default()
    }
}

fn is_limit(r: Result<String, DdlRefusal>) -> bool {
    matches!(r, Err(DdlRefusal::ResourceLimit { limit: "DDL_EMIT_WORK_ITEMS" }))
}

#[test]
fn real_fixture_passes_and_tiny_budget_refuses() {
    let ttl = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ddl/logistics_min.ttl"))
        .expect("fixture readable");
    let m = extract::extract(&ttl).expect("extract");
    assert!(estimate(&m) > 0);
    assert!(charge(&m).is_ok());
    assert_eq!(
        charge_with(&m, estimate(&m) - 1),
        Err(DdlRefusal::ResourceLimit { limit: "DDL_EMIT_WORK_ITEMS" })
    );
    assert!(charge_with(&m, estimate(&m)).is_ok());
}

#[test]
fn every_emitter_refuses_over_budget_model() {
    let big = padded(MAX_EMIT_WORK_ITEMS + 1);
    assert!(is_limit(pddl::emit_domain(&big)));
    assert!(is_limit(pddl::emit_problem(&big)));
    assert!(is_limit(hddl::emit_domain(&big)));
    assert!(is_limit(hddl::emit_problem(&big)));
    assert!(is_limit(rddl::emit(&big)));
    assert!(is_limit(powl::emit(&big)));
    assert!(is_limit(storage_sql::emit(&big)));
    assert!(is_limit(storage_duckdb::emit(&big)));
    assert!(is_limit(arrow_schema::emit(&big)));
}

#[test]
fn anti_vacuity_one_pad_fewer_passes_charge() {
    let big = padded(MAX_EMIT_WORK_ITEMS + 1);
    let ok = padded(MAX_EMIT_WORK_ITEMS);
    assert!(charge(&big).is_err());
    assert!(charge(&ok).is_ok());
}
