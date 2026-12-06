//! Courts for the SHACL surface reached through `graphlaw::abi::call_json`
//! op `shacl` (`src/abi/ops/query_engines.rs::op_shacl`): SHACL-SPARQL
//! (`sh:sparql`), SHACL-AF rules (`sh:rule`), SHACL-JS (`sh:js`), and the core
//! components that were pinned only by comments (`sh:pattern`, `sh:hasValue`,
//! `sh:languageIn`, `sh:uniqueLang`, `sh:xone`, `sh:qualifiedValueShape`).
//!
//! Expected outcomes are derived from the purrdf shapes engine source:
//! - `sh:sparql`: evaluated by `validate_dataset` (engine.rs complete_reports);
//!   a row from `sh:select` is a violation of SPARQLConstraintComponent.
//! - `sh:rule`: `validate_dataset` runs rules only when the shapes graph declares
//!   `sh:entailment sh:RulesEntailment` (engine.rs `entailed_for_validation`);
//!   otherwise rules are inert for the report and graphlaw exposes no inferred
//!   triples either way (op_shacl emits only the report).
//! - `sh:js`: refused typed at `parse_shapes` (error.rs `ShaclJsRefusal`),
//!   which op_shacl maps through `Refusal::engine` to kind `EngineRejected`.
//!
//! Real ABI envelopes over a real engine; no mocks, no sleeps.

use serde_json::{Value, json};

const PFX: &str = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n\
@prefix ex: <http://example.org/> .\n\
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n";

fn call(shapes_body: &str, data_body: &str) -> Value {
    graphlaw::abi::call_json(&json!({
        "op": "shacl",
        "data": {"text": format!("{PFX}{data_body}"), "dialect": "turtle"},
        "shapes": format!("{PFX}{shapes_body}"),
    }))
}

fn conforms(resp: &Value) -> bool {
    assert_eq!(resp["ok"], json!(true), "envelope must be ok: {resp}");
    resp["conforms"]
        .as_bool()
        .unwrap_or_else(|| panic!("conforms must be bool: {resp}"))
}

fn results(resp: &Value) -> Vec<Value> {
    resp["results"].as_array().cloned().unwrap_or_default()
}

/// Valid data conforms with zero results; violating data yields exactly one
/// result naming `component`.
fn valid_and_violating(shapes: &str, valid: &str, bad: &str, component: &str) {
    let ok = call(shapes, valid);
    assert!(conforms(&ok), "{component}: valid data must conform: {ok}");
    assert!(
        results(&ok).is_empty(),
        "{component}: valid data: no results: {ok}"
    );

    let ko = call(shapes, bad);
    assert!(
        !conforms(&ko),
        "{component}: violating data must not conform: {ko}"
    );
    let rs = results(&ko);
    assert_eq!(rs.len(), 1, "{component}: exactly one result: {ko}");
    let c = rs[0]["component"]
        .as_str()
        .unwrap_or_else(|| panic!("{component}: component must be a string: {ko}"));
    assert!(
        c.contains(&format!("http://www.w3.org/ns/shacl#{component}")),
        "{component}: got component {c}: {ko}"
    );
    assert_eq!(
        ko["inferred"],
        json!([]),
        "{component}: no regime, no inference: {ko}"
    );
}

// ------------------------------------------------------------ (a) SHACL-SPARQL

const SPARQL_SHAPES: &str = "ex:S a sh:NodeShape ; sh:targetClass ex:T ;\n\
  sh:sparql [ sh:message \"bad flag\" ;\n\
    sh:select \"SELECT $this WHERE { $this <http://example.org/bad> true }\" ] .\n";

#[test]
fn sparql_constraint_flags_violating_node_and_admits_conforming_node() {
    valid_and_violating(
        SPARQL_SHAPES,
        "ex:good a ex:T .\n",
        "ex:bad1 a ex:T ; ex:bad true .\n",
        "SPARQLConstraintComponent",
    );
    // Mixed dataset: only the violating focus is reported.
    let mixed = call(
        SPARQL_SHAPES,
        "ex:good a ex:T .\nex:bad1 a ex:T ; ex:bad true .\n",
    );
    assert!(!conforms(&mixed));
    let rs = results(&mixed);
    assert_eq!(rs.len(), 1, "{mixed}");
    assert!(
        rs[0]["focus"].as_str().unwrap_or_default().contains("bad1"),
        "{mixed}"
    );
    assert_eq!(rs[0]["message"], json!("bad flag"), "{mixed}");
}

// ------------------------------------------------------------ (b) SHACL-AF rules

/// Shape demanding ex:q on ex:x, plus a TripleRule that derives ex:q.
const RULE_SHAPES: &str = "ex:S a sh:NodeShape ; sh:targetNode ex:x ;\n\
  sh:property [ sh:path ex:q ; sh:minCount 1 ] ;\n\
  sh:rule [ a sh:TripleRule ; sh:subject sh:this ; sh:predicate ex:q ; sh:object ex:o ] .\n";

#[test]
fn triple_rule_is_inert_without_rules_entailment_declaration() {
    // No `sh:entailment sh:RulesEntailment`: the rule is not executed, so the
    // minCount shape sees no ex:q and violates.
    let resp = call(RULE_SHAPES, "ex:x a ex:T .\n");
    assert!(
        !conforms(&resp),
        "rule must NOT be applied without the regime: {resp}"
    );
    let rs = results(&resp);
    assert_eq!(rs.len(), 1, "{resp}");
    assert!(
        rs[0]["component"]
            .as_str()
            .unwrap_or_default()
            .contains("MinCountConstraintComponent"),
        "{resp}"
    );
    assert_eq!(
        resp["inferred"],
        json!([]),
        "no regime, no inference: {resp}"
    );
}

#[test]
fn triple_rule_applies_under_rules_entailment_declaration() {
    // With the regime declared, validate_dataset executes the rule first
    // (engine.rs entailed_for_validation), so the minCount shape is satisfied.
    let shapes = format!("ex:G sh:entailment sh:RulesEntailment .\n{RULE_SHAPES}");
    let resp = call(&shapes, "ex:x a ex:T .\n");
    assert!(
        conforms(&resp),
        "rule must apply under RulesEntailment: {resp}"
    );
    assert!(results(&resp).is_empty(), "{resp}");
    // op_shacl: inferred = entailed N-Quads minus base N-Quads, sorted, deduped.
    // The only rule adds exactly one default-graph triple.
    assert_eq!(
        resp["inferred"],
        json!(["<http://example.org/x> <http://example.org/q> <http://example.org/o> ."]),
        "inferred must be exactly the one derived quad: {resp}"
    );
}

#[test]
fn rules_entailment_inferred_set_is_exact_for_multiple_focus_nodes() {
    // Two targets, each derives one ex:q; base data already holds ex:y ex:q ex:o,
    // which must be subtracted from `inferred`.
    let shapes = "ex:G sh:entailment sh:RulesEntailment .\n\
      ex:S a sh:NodeShape ; sh:targetClass ex:T ;\n\
      sh:rule [ a sh:TripleRule ; sh:subject sh:this ; sh:predicate ex:q ; sh:object ex:o ] .\n";
    let resp = call(
        shapes,
        "ex:x a ex:T .\nex:y a ex:T ; ex:q ex:o .\nex:z a ex:T .\n",
    );
    assert!(conforms(&resp), "{resp}");
    assert_eq!(
        resp["inferred"],
        json!([
            "<http://example.org/x> <http://example.org/q> <http://example.org/o> .",
            "<http://example.org/z> <http://example.org/q> <http://example.org/o> ."
        ]),
        "{resp}"
    );
}

// ------------------------------------------------------------ (c) SHACL-JS

#[test]
fn sh_js_constraint_refuses_typed_never_validates_as_absent() {
    let shapes = "ex:S a sh:NodeShape ; sh:targetClass ex:T ;\n\
      sh:js [ a sh:JSConstraint ; sh:jsFunctionName \"f\" ] .\n";
    let resp = call(shapes, "ex:x a ex:T .\n");
    assert_eq!(resp["ok"], json!(false), "sh:js must refuse: {resp}");
    assert_eq!(resp["error"]["kind"], json!("ShaclJs"), "{resp}");
    assert_eq!(
        resp["error"]["details"]["code"],
        json!("SHACL-JS-REFUSED"),
        "{resp}"
    );
    let detail_msg = resp["error"]["details"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("details.message must be a string: {resp}"));
    assert!(!detail_msg.is_empty(), "{resp}");
    assert_eq!(resp["error"]["message"], json!(detail_msg), "{resp}");
}

// ------------------------------------------------------------ core components

#[test]
fn pattern_valid_and_violating() {
    let s = "ex:S a sh:NodeShape ; sh:targetClass ex:T ;\n\
      sh:property [ sh:path ex:name ; sh:pattern \"^a\" ] .\n";
    valid_and_violating(
        s,
        "ex:n a ex:T ; ex:name \"abc\" .\n",
        "ex:n a ex:T ; ex:name \"xbc\" .\n",
        "PatternConstraintComponent",
    );
}

#[test]
fn has_value_valid_and_violating() {
    let s = "ex:S a sh:NodeShape ; sh:targetClass ex:T ;\n\
      sh:property [ sh:path ex:p ; sh:hasValue ex:v ] .\n";
    valid_and_violating(
        s,
        "ex:n a ex:T ; ex:p ex:v, ex:w .\n",
        "ex:n a ex:T ; ex:p ex:w .\n",
        "HasValueConstraintComponent",
    );
}

#[test]
fn language_in_valid_and_violating() {
    let s = "ex:S a sh:NodeShape ; sh:targetClass ex:T ;\n\
      sh:property [ sh:path ex:l ; sh:languageIn ( \"en\" \"fr\" ) ] .\n";
    valid_and_violating(
        s,
        "ex:n a ex:T ; ex:l \"a\"@en, \"b\"@fr .\n",
        "ex:n a ex:T ; ex:l \"a\"@de .\n",
        "LanguageInConstraintComponent",
    );
}

#[test]
fn unique_lang_valid_and_violating() {
    let s = "ex:S a sh:NodeShape ; sh:targetClass ex:T ;\n\
      sh:property [ sh:path ex:l ; sh:uniqueLang true ] .\n";
    valid_and_violating(
        s,
        "ex:n a ex:T ; ex:l \"a\"@en, \"b\"@fr .\n",
        "ex:n a ex:T ; ex:l \"a\"@en, \"b\"@en .\n",
        "UniqueLangConstraintComponent",
    );
}

#[test]
fn xone_valid_and_violating() {
    let s = "ex:A a sh:NodeShape ; sh:property [ sh:path ex:a ; sh:minCount 1 ] .\n\
      ex:B a sh:NodeShape ; sh:property [ sh:path ex:b ; sh:minCount 1 ] .\n\
      ex:S a sh:NodeShape ; sh:targetClass ex:T ; sh:xone ( ex:A ex:B ) .\n";
    // Exactly one alternative holds: valid. Both hold: violating.
    valid_and_violating(
        s,
        "ex:n a ex:T ; ex:a 1 .\n",
        "ex:n a ex:T ; ex:a 1 ; ex:b 2 .\n",
        "XoneConstraintComponent",
    );
    // Neither holds: also violating.
    let none = call(s, "ex:n a ex:T .\n");
    assert!(
        !conforms(&none),
        "xone with zero matches must violate: {none}"
    );
}

#[test]
fn qualified_value_shape_valid_and_violating() {
    let s = "ex:S a sh:NodeShape ; sh:targetClass ex:T ;\n\
      sh:property [ sh:path ex:p ; sh:qualifiedValueShape [ sh:class ex:C ] ;\n\
        sh:qualifiedMinCount 1 ] .\n";
    valid_and_violating(
        s,
        "ex:n a ex:T ; ex:p ex:c1 .\nex:c1 a ex:C .\n",
        "ex:n a ex:T ; ex:p ex:d1 .\nex:d1 a ex:D .\n",
        "QualifiedMinCountConstraintComponent",
    );
}
