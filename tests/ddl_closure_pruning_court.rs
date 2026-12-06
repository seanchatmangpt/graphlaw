//! PRD-8 court: closure pruning keeps exactly the reachable objects.
use graphlaw::ddl::closure::{prune, prune_with_budget};
use graphlaw::ddl::refusal::DdlRefusal;
use graphlaw::ddl::{Action, Lit, Model, Obj, Pred, TypeDecl};

fn lit(p: &str, a: &[&str]) -> Lit {
    Lit {
        pred: p.into(),
        args: a.iter().map(|s| s.to_string()).collect(),
        neg: false,
    }
}

fn names(m: &Model) -> Vec<String> {
    m.objects.iter().map(|o| o.name.clone()).collect()
}

/// Objects a..d; only `a` has a fact. Chain: step1 makes p(b), step2 makes p(c); d is isolated.
fn chain() -> Model {
    Model {
        name: "closure".into(),
        types: vec![TypeDecl {
            name: "thing".into(),
            parent: None,
        }],
        objects: ["a", "b", "c", "d"]
            .iter()
            .map(|n| Obj {
                name: (*n).into(),
                ty: "thing".into(),
            })
            .collect(),
        predicates: vec![Pred {
            name: "p".into(),
            args: vec![("x".into(), "thing".into())],
        }],
        actions: vec![
            Action {
                name: "step1".into(),
                params: vec![],
                pre: vec![lit("p", &["a"])],
                eff: vec![lit("p", &["b"])],
                duration: None,
            },
            Action {
                name: "step2".into(),
                params: vec![],
                pre: vec![lit("p", &["b"])],
                eff: vec![lit("p", &["c"])],
                duration: None,
            },
            Action {
                name: "dead".into(),
                params: vec![],
                pre: vec![lit("p", &["d"])],
                eff: vec![lit("p", &["a"])],
                duration: None,
            },
        ],
        init: vec![lit("p", &["a"])],
        ..Model::default()
    }
}

#[test]
fn fixpoint_keeps_chain_and_prunes_unreachable() {
    let out = prune(&chain()).expect("prune");
    assert_eq!(names(&out), vec!["a", "b", "c"]);
    let acts: Vec<_> = out.actions.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(acts, vec!["step1", "step2"]);
}

#[test]
fn mutation_enabling_effect_makes_object_reachable() {
    let mut m = chain();
    assert!(!names(&prune(&m).unwrap()).contains(&"d".to_string()));
    m.actions.push(Action {
        name: "enable_d".into(),
        params: vec![],
        pre: vec![lit("p", &["c"])],
        eff: vec![lit("p", &["d"])],
        duration: None,
    });
    let out = prune(&m).unwrap();
    assert_eq!(names(&out), vec!["a", "b", "c", "d"]);
    // `dead` becomes applicable too once d is reachable.
    assert!(out.actions.iter().any(|a| a.name == "dead"));
}

#[test]
fn mutation_removing_first_step_collapses_chain() {
    let mut m = chain();
    m.actions.retain(|a| a.name != "step1");
    assert_eq!(names(&prune(&m).unwrap()), vec!["a"]);
}

#[test]
fn parameterised_action_binds_typed_objects_only() {
    let mut m = chain();
    m.types.push(TypeDecl {
        name: "other".into(),
        parent: None,
    });
    m.objects.push(Obj {
        name: "o1".into(),
        ty: "other".into(),
    });
    m.actions = vec![Action {
        name: "mark".into(),
        params: vec![("?x".into(), "thing".into())],
        pre: vec![],
        eff: vec![lit("p", &["?x"])],
        duration: None,
    }];
    let out = prune(&m).unwrap();
    assert_eq!(names(&out), vec!["a", "b", "c", "d"]);
}

#[test]
fn prune_is_deterministic_and_idempotent() {
    let m = chain();
    let once = prune(&m).unwrap();
    assert_eq!(once, prune(&m).unwrap());
    assert_eq!(once, prune(&once).unwrap());
}

#[test]
fn tiny_derived_fact_budget_refuses_and_adequate_budget_admits() {
    let m = chain();
    // chain derives p(b), p(c) on top of init p(a): 3 facts total.
    assert_eq!(
        prune_with_budget(&m, 2),
        Err(DdlRefusal::ResourceLimit {
            limit: "MAX_DATALOG_DERIVED_FACTS"
        })
    );
    assert_eq!(prune_with_budget(&m, 3).unwrap(), prune(&m).unwrap());
}
