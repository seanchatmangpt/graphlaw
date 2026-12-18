//! PRD-6 court: planner predicates map 1:1 to the Model and to storage columns.
//! Real emitters (pddl, hddl, storage_sql) over a real fixture Model; the checker
//! re-parses the emitted text with its own tokenizers.

use graphlaw::ddl::cross_identity::{check, check_storage_types};
use graphlaw::ddl::{
    Action, Column, Lit, Method, Model, Obj, Pred, Table, Task, TypeDecl, arrow_schema, hddl, pddl,
    storage_duckdb, storage_sql,
};

fn s(x: &str) -> String {
    x.to_string()
}

fn lit(pred: &str, args: &[&str], neg: bool) -> Lit {
    Lit {
        pred: s(pred),
        args: args.iter().map(|a| s(a)).collect(),
        neg,
    }
}

fn col(name: &str, pk: bool) -> Column {
    Column {
        name: s(name),
        xsd: s("string"),
        not_null: true,
        primary_key: pk,
        references: None,
    }
}

fn fixture() -> Model {
    Model {
        name: s("depot"),
        types: vec![
            TypeDecl {
                name: s("item"),
                parent: None,
            },
            TypeDecl {
                name: s("place"),
                parent: None,
            },
        ],
        objects: vec![
            Obj {
                name: s("box1"),
                ty: s("item"),
            },
            Obj {
                name: s("dock"),
                ty: s("place"),
            },
        ],
        predicates: vec![
            Pred {
                name: s("located"),
                args: vec![(s("i"), s("item")), (s("p"), s("place"))],
            },
            Pred {
                name: s("held"),
                args: vec![(s("i"), s("item"))],
            },
        ],
        actions: vec![Action {
            name: s("pick"),
            params: vec![(s("i"), s("item")), (s("p"), s("place"))],
            pre: vec![lit("located", &["i", "p"], false)],
            eff: vec![
                lit("held", &["i"], false),
                lit("located", &["i", "p"], true),
            ],
            duration: None,
        }],
        tasks: vec![Task {
            name: s("deliver"),
            params: vec![(s("i"), s("item")), (s("p"), s("place"))],
        }],
        methods: vec![Method {
            name: s("m_deliver"),
            task: s("deliver"),
            params: vec![(s("i"), s("item")), (s("p"), s("place"))],
            pre: vec![lit("located", &["i", "p"], false)],
            subtasks: vec![(s("pick"), vec![s("i"), s("p")])],
            order: vec![],
        }],
        init: vec![lit("located", &["box1", "dock"], false)],
        goal: vec![lit("held", &["box1"], false)],
        shocks: vec![],
        tables: vec![
            Table {
                name: s("located"),
                columns: vec![col("i", true), col("p", true)],
                pred: Some(s("located")),
            },
            Table {
                name: s("held"),
                columns: vec![col("i", true)],
                pred: Some(s("held")),
            },
        ],
    }
}

struct Emitted {
    pddl_domain: String,
    pddl_problem: String,
    hddl_domain: String,
    hddl_problem: String,
    sql: String,
}

fn emit_all(m: &Model) -> Emitted {
    Emitted {
        pddl_domain: pddl::emit_domain(m).expect("pddl domain"),
        pddl_problem: pddl::emit_problem(m).expect("pddl problem"),
        hddl_domain: hddl::emit_domain(m).expect("hddl domain"),
        hddl_problem: hddl::emit_problem(m).expect("hddl problem"),
        sql: storage_sql::emit(m).expect("storage sql"),
    }
}

fn texts(e: &Emitted) -> Vec<(&str, &str)> {
    vec![
        ("domain.pddl", e.pddl_domain.as_str()),
        ("problem.pddl", e.pddl_problem.as_str()),
        ("domain.hddl", e.hddl_domain.as_str()),
        ("problem.hddl", e.hddl_problem.as_str()),
    ]
}

#[test]
fn real_emitters_satisfy_cross_identity() {
    let m = fixture();
    let e = emit_all(&m);
    let r = check(&m, &texts(&e), &e.sql);
    assert!(
        r.is_ok(),
        "cross-identity refused real emitter output: {r:?}"
    );
}

#[test]
fn anti_vacuity_renamed_declaration_is_refused() {
    let m = fixture();
    let mut e = emit_all(&m);
    let mutated = e.pddl_domain.replacen("(held ", "(hold ", 1);
    assert_ne!(mutated, e.pddl_domain, "mutation must change the text");
    e.pddl_domain = mutated;
    let verdict = check(&m, &texts(&e), &e.sql);
    assert!(
        verdict.is_err(),
        "mutated text must be refused: {verdict:?}"
    );
}

#[test]
fn anti_vacuity_renamed_usage_is_refused() {
    let m = fixture();
    let mut e = emit_all(&m);
    let mutated = e.pddl_problem.replacen("(held ", "(hold ", 1);
    assert_ne!(mutated, e.pddl_problem, "mutation must change the text");
    e.pddl_problem = mutated;
    let verdict = check(&m, &texts(&e), &e.sql);
    assert!(
        verdict.is_err(),
        "mutated text must be refused: {verdict:?}"
    );
}

#[test]
fn anti_vacuity_arity_drift_is_refused() {
    let m = fixture();
    let mut e = emit_all(&m);
    let mutated = e
        .pddl_problem
        .replacen("(held box1)", "(held box1 dock)", 1);
    assert_ne!(mutated, e.pddl_problem, "mutation must change the text");
    e.pddl_problem = mutated;
    let verdict = check(&m, &texts(&e), &e.sql);
    assert!(
        verdict.is_err(),
        "mutated text must be refused: {verdict:?}"
    );
}

#[test]
fn anti_vacuity_hddl_precondition_rename_is_refused() {
    let m = fixture();
    let mut e = emit_all(&m);
    let mutated = e
        .hddl_domain
        .replacen(":precondition (located", ":precondition (locatd", 1);
    assert_ne!(mutated, e.hddl_domain, "mutation must change the text");
    e.hddl_domain = mutated;
    let verdict = check(&m, &texts(&e), &e.sql);
    assert!(
        verdict.is_err(),
        "mutated text must be refused: {verdict:?}"
    );
}

#[test]
fn anti_vacuity_storage_column_drop_is_refused() {
    let m = fixture();
    let e = emit_all(&m);
    let sql: String = e
        .sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("\"p\" "))
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(
        sql,
        e.sql.trim_end_matches('\n'),
        "mutation must drop a column line"
    );
    assert!(check(&m, &texts(&e), &sql).is_err());
}

#[test]
fn anti_vacuity_storage_table_missing_is_refused() {
    let m = fixture();
    let e = emit_all(&m);
    assert!(check(&m, &texts(&e), "").is_err());
}

#[test]
fn unbalanced_planner_text_is_typed_refusal() {
    let m = fixture();
    let e = emit_all(&m);
    let r = check(&m, &[("bad.pddl", "(define (domain x)")], &e.sql);
    assert!(r.is_err());
}

#[test]
fn surplus_close_paren_is_typed_malformed_refusal() {
    let m = fixture();
    let mut e = emit_all(&m);
    e.pddl_domain.push_str(")\n");
    let r = check(&m, &texts(&e), &e.sql);
    assert!(
        matches!(r, Err(graphlaw::ddl::refusal::DdlRefusal::Malformed { .. })),
        "{r:?}"
    );
}

#[test]
fn model_predicates_with_no_declaring_planning_text_is_refused() {
    let m = fixture();
    let e = emit_all(&m);
    let r = check(&m, &[("problem.pddl", e.pddl_problem.as_str())], &e.sql);
    assert!(
        r.is_err(),
        "problem-only texts declare nothing; must not silently pass: {r:?}"
    );
}

// ---- datatype identity across PostgreSQL / DuckDB / Arrow

fn all_xsd_model() -> Model {
    let mut columns = vec![col("id", true)];
    for x in storage_sql::SUPPORTED_XSD {
        columns.push(Column {
            name: format!("c_{}", x.to_lowercase()),
            xsd: s(x),
            not_null: false,
            primary_key: false,
            references: None,
        });
    }
    Model {
        name: s("alltypes"),
        tables: vec![Table {
            name: s("allxsd"),
            columns,
            pred: None,
        }],
        ..Model::default()
    }
}

struct Storage {
    pg: String,
    dd: String,
    arrow: String,
}

fn storage_all(m: &Model) -> Storage {
    Storage {
        pg: storage_sql::emit(m).expect("pg"),
        dd: storage_duckdb::emit(m).expect("duckdb"),
        arrow: arrow_schema::emit(m).expect("arrow"),
    }
}

fn types_ok(m: &Model, s: &Storage) -> Result<(), graphlaw::ddl::refusal::DdlRefusal> {
    check_storage_types(m, &s.pg, &s.dd, &s.arrow)
}

fn replaced(text: &str, from: &str, to: &str) -> String {
    let out = text.replacen(from, to, 1);
    assert_ne!(
        out, text,
        "mutation `{from}` -> `{to}` must change the text"
    );
    out
}

#[test]
fn every_supported_xsd_agrees_across_three_engines() {
    let m = all_xsd_model();
    let st = storage_all(&m);
    let r = types_ok(&m, &st);
    assert_eq!(r.map_err(|e| format!("{e:?}")), Ok(()));
}

#[test]
fn anti_vacuity_postgres_type_change_is_refused() {
    let m = all_xsd_model();
    let mut st = storage_all(&m);
    st.pg = replaced(&st.pg, "\"c_int\" INTEGER", "\"c_int\" BIGINT");
    let verdict = types_ok(&m, &st);
    assert!(verdict.is_err(), "type drift must be refused: {verdict:?}");
}

#[test]
fn anti_vacuity_duckdb_type_change_is_refused() {
    let m = all_xsd_model();
    let mut st = storage_all(&m);
    st.dd = replaced(
        &st.dd,
        "\"c_unsignedint\" UINTEGER",
        "\"c_unsignedint\" INTEGER",
    );
    let verdict = types_ok(&m, &st);
    assert!(verdict.is_err(), "type drift must be refused: {verdict:?}");
}

#[test]
fn anti_vacuity_arrow_type_change_is_refused() {
    let m = all_xsd_model();
    let mut st = storage_all(&m);
    st.arrow = replaced(
        &st.arrow,
        "\"name\":\"c_int\",\"nullable\":true,\"type\":{\"name\":\"int\",\"bitWidth\":32",
        "\"name\":\"c_int\",\"nullable\":true,\"type\":{\"name\":\"int\",\"bitWidth\":64",
    );
    let verdict = types_ok(&m, &st);
    assert!(verdict.is_err(), "type drift must be refused: {verdict:?}");
}

#[test]
fn anti_vacuity_decimal_scale_change_is_refused() {
    let m = all_xsd_model();
    let mut st = storage_all(&m);
    st.pg = replaced(&st.pg, "NUMERIC(38,9)", "NUMERIC(38,2)");
    let verdict = types_ok(&m, &st);
    assert!(verdict.is_err(), "type drift must be refused: {verdict:?}");
}

#[test]
fn anti_vacuity_lawful_widening_without_check_is_refused() {
    let m = all_xsd_model();
    let mut st = storage_all(&m);
    st.pg = replaced(&st.pg, "BETWEEN 0 AND 255", "BETWEEN 0 AND 256");
    let verdict = types_ok(&m, &st);
    assert!(verdict.is_err(), "type drift must be refused: {verdict:?}");
}

#[test]
fn anti_vacuity_sign_check_dropped_is_refused() {
    let m = all_xsd_model();
    let mut st = storage_all(&m);
    st.pg = replaced(
        &st.pg,
        "\"c_positiveinteger\" > 0)",
        "\"c_positiveinteger\" > 1)",
    );
    let verdict = types_ok(&m, &st);
    assert!(verdict.is_err(), "type drift must be refused: {verdict:?}");
}
