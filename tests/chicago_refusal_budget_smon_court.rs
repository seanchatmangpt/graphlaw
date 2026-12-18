//! Chicago-pure condensed court for:
//! 1. SQL AST refusal shapes & typed `RdfTriple` deserialization (`sql_ast_refusal_shape_court`)
//! 2. SHACL cyclic recursion (Gfp) budget admission & over-budget refusal (`shacl_gfp_budget_court`)
//! 3. Self-monitoring pack `kh:query` execution & malformed-input refusal (`self_monitoring_pack`)

#![cfg(all(feature = "abi", feature = "duckdb"))]

use graphlaw::dialect::Dialect;
use graphlaw::duckdb_eval::RdfTriple;
use graphlaw::law::{
    LawState, SHACL_GFP_MAX_ITERATIONS, SHACL_GFP_MAX_PAIRS,
    parse_shapes_selecting_recursion_with_limits,
};
use graphlaw::rdf::{SparqlEngine, SparqlRequest, SparqlResult, TermValue};
use graphlaw::sparql::NativeSparqlEngine;
use graphlaw::sql_ast::AstError;
use serde_json::{Value, json};

const PFX: &str =
    "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n";

const CYCLIC: &str = "ex:A a sh:NodeShape ; sh:targetClass ex:T ;\n\
  sh:property [ sh:path ex:next ; sh:node ex:B ] .\n\
ex:B a sh:NodeShape ;\n\
  sh:property [ sh:path ex:next ; sh:node ex:A ] .\n";

fn shacl_abi(shapes: &str, data: &str) -> Value {
    graphlaw::abi::call_json(&json!({
        "op": "shacl",
        "data": {"text": format!("{PFX}{data}"), "dialect": "turtle"},
        "shapes": format!("{PFX}{shapes}"),
    }))
}

fn load_pack(path: &str) -> LawState {
    let bytes = std::fs::read(format!(
        "{}/packs/self-monitoring-pack/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("read pack fixture");
    LawState::parse(&bytes, Dialect::Turtle, None).expect("parse pack turtle")
}

fn query_rows(state: &LawState, query: &str) -> Result<Vec<Vec<Option<TermValue>>>, String> {
    match NativeSparqlEngine::new().query(
        state.dataset(),
        SparqlRequest {
            query,
            base_iri: None,
            substitutions: &[],
        },
    ) {
        Ok(SparqlResult::Solutions { rows, .. }) => Ok(rows),
        Ok(other) => Err(format!("expected solutions, got {other:?}")),
        Err(e) => Err(e.to_string()),
    }
}

fn hook_query() -> String {
    let hook = load_pack("hook.ttl");
    let r = query_rows(
        &hook,
        "SELECT ?q WHERE { <http://seanchatmangpt.github.io/packs/self-monitoring#derive_escalation_obligation> <http://seanchatmangpt.github.io/graphlaw/kh#query> ?q }",
    )
    .expect("kh:query lookup");
    assert_eq!(r.len(), 1, "exactly one kh:query");
    match r[0][0].as_ref().expect("bound") {
        TermValue::Literal { lexical_form, .. } => lexical_form.clone(),
        other => panic!("kh:query is not a literal: {other:?}"),
    }
}

#[test]
fn sql_ast_refusal_shape_and_truncation_mutants() {
    assert!(
        std::mem::size_of::<AstError>() <= 32,
        "AstError is {} bytes",
        std::mem::size_of::<AstError>()
    );

    let ascii_msg = AstError::InvalidIdentifier("x".repeat(500)).to_string();
    assert!(ascii_msg.contains("…[truncated 308 bytes]"), "{ascii_msg}");
    let utf8_msg = AstError::InvalidIdentifier("é".repeat(200)).to_string();
    assert!(utf8_msg.contains("…[truncated "), "{utf8_msg}");
    assert_eq!(
        AstError::InvalidIdentifier("ok".into()).to_string(),
        "Invalid SQL identifier: ok"
    );

    let obs = AstError::RecursionLimitObserved(77, 64);
    assert_eq!((obs.ctx.aux_num, obs.ctx.num), (77, 64));
    let obs_msg = obs.to_string();
    assert!(
        obs_msg.contains("(64)") && obs_msg.contains("observed 77, max 64"),
        "{obs_msg}"
    );
    assert_eq!(
        AstError::RecursionLimitExceeded(32).to_string(),
        "Recursion depth limit exceeded (32) while traversing AST"
    );
}

#[test]
fn rdf_triple_direction_accepts_valid_and_refuses_malformed() {
    let bad = r#"{"subject":"s","predicate":"p","object":{"Literal":{"lexical_form":"a","datatype":"http://www.w3.org/2001/XMLSchema#string","language":null,"direction":"sideways"}}}"#;
    let err = serde_json::from_str::<RdfTriple>(bad).expect_err("malformed direction must refuse");
    assert!(err.to_string().contains("[REFUSAL-01]"), "{err}");

    let nested = r#"{"subject":"s","predicate":"p","object":{"Triple":{"s":{"Iri":"a"},"p":{"Iri":"b"},"o":{"Literal":{"lexical_form":"a","datatype":"d","language":null,"direction":"up"}}}}}"#;
    assert!(serde_json::from_str::<RdfTriple>(nested).is_err());

    let good = r#"{"subject":"s","predicate":"p","object":{"Literal":{"lexical_form":"a","datatype":"d","language":"en","direction":"Rtl"}}}"#;
    let parsed: RdfTriple =
        serde_json::from_str(good).expect("valid Rtl direction token must deserialize");
    assert_eq!(parsed.subject, "s");
    assert_eq!(parsed.predicate, "p");
    assert_eq!(
        parsed.object,
        purrdf::TermValue::Literal {
            lexical_form: "a".into(),
            datatype: "d".into(),
            language: Some("en".into()),
            direction: Some(purrdf::RdfTextDirection::Rtl),
        }
    );
}

#[test]
fn shacl_gfp_cyclic_admits_under_prod_caps_and_refuses_tiny_budget() {
    assert_eq!(SHACL_GFP_MAX_PAIRS, 100_000);
    assert_eq!(SHACL_GFP_MAX_ITERATIONS, 1_000);

    let ok = shacl_abi(CYCLIC, "ex:x a ex:T ; ex:next ex:y . ex:y ex:next ex:x .\n");
    assert_eq!(ok["ok"], json!(true), "cyclic shapes must admit: {ok}");
    assert_eq!(ok["conforms"], json!(true), "{ok}");

    let bad_shapes = shacl_abi(
        "ex:A a sh:NodeShape ; sh:targetClass [ .\n",
        "ex:x a ex:T .\n",
    );
    assert_eq!(
        bad_shapes["ok"],
        json!(false),
        "malformed shapes must refuse: {bad_shapes}"
    );

    let shapes_ttl = format!("{PFX}{CYCLIC}");
    let tight_shapes = parse_shapes_selecting_recursion_with_limits(&shapes_ttl, None, 1, 1)
        .expect("parse-time admission does not consume the validation budget");
    let data = format!(
        "{PFX}ex:x a ex:T ; ex:next ex:y . ex:y ex:next ex:z . ex:z ex:next ex:w . ex:w ex:next ex:x .\n"
    );
    let state = LawState::parse(data.as_bytes(), Dialect::Turtle, None).expect("parse cyclic data");
    let res = purrdf::shapes::engine::validate_dataset(state.dataset(), &tight_shapes);
    assert!(
        res.is_err(),
        "tiny Gfp budget (max_pairs=1, max_iterations=1) must refuse cyclic validation, got: {res:?}"
    );
}

#[test]
fn self_monitoring_hook_fires_broad_quiet_narrow_and_refuses_invalid_query() {
    let q = hook_query();
    let broad = query_rows(&load_pack("fixtures/session-real-broad-topic.ttl"), &q)
        .expect("broad session query");
    assert_eq!(broad.len(), 3, "the pack documents a 3-pair counterfactual");

    let narrow =
        query_rows(&load_pack("fixtures/session-real.ttl"), &q).expect("narrow session query");
    assert!(
        narrow.len() < 3,
        "narrow session must not exhibit the broad pattern, got {}",
        narrow.len()
    );

    let err = query_rows(
        &load_pack("fixtures/session-real.ttl"),
        "SELECT ?x WHERE { INVALID SPARQL {{",
    )
    .expect_err("malformed self-monitoring SPARQL must refuse");
    assert!(!err.is_empty());

    let missing = query_rows(
        &load_pack("hook.ttl"),
        "SELECT ?q WHERE { <http://example.org/nonexistent> <http://seanchatmangpt.github.io/graphlaw/kh#query> ?q }",
    )
    .expect("missing hook lookup");
    assert!(missing.is_empty());
}
