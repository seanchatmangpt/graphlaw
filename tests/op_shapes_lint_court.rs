#![cfg(feature = "abi")]
//! Chicago courts for ABI ops `shapes_lint`, `shapes_profile`, `shapes_rules`.
//! Real ABI dispatch (`call_json`), real purrdf-shapes lint / SHACL-AF rule
//! processor / query admission. No mocks. Each case flips under the obvious
//! mutation (drop the cap, drop the rule, always-admit, always-clean).
//!
//! Registration of the ops in `abi::dispatch` is coordinator-owned; until it
//! lands these courts fail with `unknown op`, which is the intended red.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const MAX_LINT_BYTES: usize = 1024 * 1024;
const MAX_GUARD_SHAPES_BYTES: usize = 128 * 1024;
const MAX_PROFILE_QUERY_BYTES: usize = 256 * 1024;
const MAX_PROFILE_PARAMETERS: usize = 1_000;
const MAX_RULES_SHAPES_BYTES: usize = 1024 * 1024;
const MAX_RULES_INPUT_QUADS: usize = 20_000;
const MAX_RULES_JOIN_STEPS: u64 = 50_000_000;

const PFX: &str = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n\
                   @prefix ex: <http://example.org/> .\n";

fn assert_limit(r: &Value, limit: &str, observed: u64, max: u64) {
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
    let d = &r["error"]["details"];
    assert_eq!(d["code"], "ResourceLimit", "{r}");
    assert_eq!(d["limit"], limit, "{r}");
    assert_eq!(d["observed"], observed, "{r}");
    assert_eq!(d["max"], max, "{r}");
}

fn lint(shapes: &str) -> Value {
    call_json(&json!({"op": "shapes_lint", "shapes": shapes}))
}

#[test]
fn lint_clean_shapes_graph_reports_clean() {
    let shapes = format!(
        "{PFX}ex:S a sh:NodeShape ; sh:targetClass ex:Person ;\n\
         sh:property [ sh:path ex:name ; sh:minCount 1 ] ."
    );
    let r = lint(&shapes);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["load_error"], Value::Null, "{r}");
    assert_eq!(r["diagnostics"], json!([]), "{r}");
    assert_eq!(r["findings"], 0, "{r}");
    assert_eq!(r["clean"], true, "{r}");
}

#[test]
fn lint_empty_sh_in_list_is_a_mandatory_diagnostic_finding() {
    let shapes = format!("{PFX}ex:S a sh:NodeShape ; sh:in () .");
    let r = lint(&shapes);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["clean"], false, "{r}");
    let d = r["diagnostics"].as_array().expect("diagnostics array");
    assert!(
        d.iter().any(|x| x["rule"] == "in-minListLength"),
        "expected in-minListLength diagnostic: {r}"
    );
    assert!(r["findings"].as_u64().unwrap_or(0) >= 1, "{r}");
}

#[test]
fn lint_unknown_sh_term_is_a_load_refusal_finding_not_an_op_failure() {
    let shapes = format!("{PFX}ex:S a sh:NodeShape ; sh:bogusTermNobodyDefined 1 .");
    let r = lint(&shapes);
    assert_eq!(r["ok"], true, "{r}");
    assert!(r["load_error"].is_string(), "{r}");
    assert_eq!(r["clean"], false, "{r}");
}

#[test]
fn lint_malformed_turtle_is_a_typed_engine_refusal() {
    let r = lint("<http://example.org/s <http://example.org/p> <http://example.org/o>");
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "EngineRejected", "{r}");
}

#[test]
fn lint_n3_formula_in_turtle_is_a_tier_mismatch() {
    let r = lint("this is not turtle {{{");
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "TierMismatch", "{r}");
}

#[test]
fn lint_refuses_oversize_shapes_text_at_max_plus_one() {
    let text = "#".repeat(MAX_LINT_BYTES + 1);
    let r = lint(&text);
    assert_limit(
        &r,
        "shapes_lint_bytes",
        (MAX_LINT_BYTES + 1) as u64,
        MAX_LINT_BYTES as u64,
    );
}

fn profile(req: Value) -> Value {
    let mut r = json!({"op": "shapes_profile"});
    for (k, v) in req.as_object().expect("object") {
        r[k] = v.clone();
    }
    call_json(&r)
}

#[test]
fn profile_describes_dated_law_identity() {
    let r = profile(json!({"profile": "shacl-ed-2026-11-26"}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["profile"]["id"], "shacl-ed-2026-11-26", "{r}");
    assert_eq!(r["profile"]["is_shacl12"], true, "{r}");
    assert!(r["profile"]["core_specification"].is_string(), "{r}");
    assert_eq!(r["admitted"], Value::Null, "{r}");
    assert_eq!(r["profiles"].as_array().map(Vec::len), Some(6), "{r}");

    let legacy = profile(json!({}));
    assert_eq!(legacy["profile"]["id"], "legacy", "{legacy}");
    assert_eq!(legacy["profile"]["is_shacl12"], false, "{legacy}");
    assert_eq!(
        legacy["profile"]["core_specification"],
        Value::Null,
        "{legacy}"
    );
}

#[test]
fn profile_unknown_id_is_typed_unsupported() {
    let r = profile(json!({"profile": "shacl-ed-1999-01-01"}));
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
}

#[test]
fn profile_admits_plain_select_constraint() {
    let r = profile(json!({
        "profile": "shacl-rec-2017-07-20",
        "purpose": "select-constraint",
        "query": "SELECT $this WHERE { $this <urn:p> ?v }",
    }));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["admitted"], true, "{r}");
    assert_eq!(r["refusal"], Value::Null, "{r}");
}

#[test]
fn profile_refuses_service_with_stable_reason() {
    let r = profile(json!({
        "profile": "shacl-rec-2017-07-20",
        "purpose": "select-constraint",
        "query": "SELECT $this WHERE { SERVICE <http://example.org/s> { $this <urn:p> ?v } }",
    }));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["admitted"], false, "{r}");
    assert_eq!(r["refusal"]["reason"], "Service", "{r}");
}

#[test]
fn profile_refuses_query_form_mismatch() {
    let r = profile(json!({
        "purpose": "select-constraint",
        "query": "ASK { ?s ?p ?o }",
    }));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["admitted"], false, "{r}");
    assert_eq!(r["refusal"]["reason"], "QueryForm", "{r}");
}

#[test]
fn profile_unknown_purpose_and_bad_sparql_are_typed_refusals() {
    let r = profile(json!({"purpose": "nonsense", "query": "ASK {}"}));
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "Unsupported", "{r}");

    let r = profile(json!({"purpose": "function", "query": "SELEKT nothing"}));
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "EngineRejected", "{r}");
}

#[test]
fn profile_caps_query_bytes_and_parameter_count_at_max_plus_one() {
    let big = format!("ASK {{}} #{}", "x".repeat(MAX_PROFILE_QUERY_BYTES));
    let r = profile(json!({"purpose": "function", "query": big}));
    assert_limit(
        &r,
        "shapes_profile_query_bytes",
        big.len() as u64,
        MAX_PROFILE_QUERY_BYTES as u64,
    );

    let params: Vec<String> = (0..=MAX_PROFILE_PARAMETERS)
        .map(|i| format!("p{i}"))
        .collect();
    let r = profile(json!({"purpose": "function", "query": "ASK {}", "parameters": params}));
    assert_limit(
        &r,
        "shapes_profile_parameters",
        (MAX_PROFILE_PARAMETERS + 1) as u64,
        MAX_PROFILE_PARAMETERS as u64,
    );
}

const RULE_SHAPES: &str = "ex:S a sh:NodeShape ; sh:targetClass ex:Person ;\n\
    sh:rule [ a sh:TripleRule ; sh:subject sh:this ;\n\
              sh:predicate ex:kind ; sh:object ex:Human ] .";

fn rules(shapes: &str, data: &str, extra: Value) -> Value {
    let mut r = json!({
        "op": "shapes_rules",
        "shapes": format!("{PFX}{shapes}"),
        "data": {"text": data, "dialect": "ntriples"},
    });
    if let Some(o) = extra.as_object() {
        for (k, v) in o {
            r[k] = v.clone();
        }
    }
    call_json(&r)
}

const ALICE: &str = "<http://example.org/alice> \
    <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Person> .\n";

#[test]
fn rules_infers_triple_for_matching_focus_node() {
    let r = rules(RULE_SHAPES, ALICE, json!({}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["inferred"], 1, "{r}");
    let nt = r["ntriples"].as_str().expect("ntriples");
    assert!(
        nt.contains("<http://example.org/alice>")
            && nt.contains("<http://example.org/kind>")
            && nt.contains("<http://example.org/Human>"),
        "{r}"
    );
    assert!(r["contract_hash"].is_string(), "{r}");
}

#[test]
fn rules_infers_nothing_when_no_focus_node_matches() {
    let other = "<http://example.org/rock> \
        <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Mineral> .\n";
    let r = rules(RULE_SHAPES, other, json!({}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["inferred"], 0, "{r}");
    assert_eq!(r["ntriples"], "", "{r}");
}

#[test]
fn rules_malformed_shapes_is_typed_engine_refusal() {
    let r = rules(
        "ex:S a sh:NodeShape ; sh:rule [ a sh:TripleRule ; sh:subject",
        ALICE,
        json!({}),
    );
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "EngineRejected", "{r}");
}

#[test]
fn rules_refuses_oversize_shapes_and_input_at_max_plus_one() {
    let big = format!("# {}\n", "x".repeat(MAX_RULES_SHAPES_BYTES));
    let r = call_json(&json!({
        "op": "shapes_rules", "shapes": big,
        "data": {"text": "", "dialect": "ntriples"},
    }));
    assert_limit(
        &r,
        "shapes_rules_shapes_bytes",
        big.len() as u64,
        MAX_RULES_SHAPES_BYTES as u64,
    );

    let quads: String = (0..=MAX_RULES_INPUT_QUADS)
        .map(|i| format!("<urn:s{i}> <urn:p> <urn:o{i}> .\n"))
        .collect();
    let r = rules(RULE_SHAPES, &quads, json!({}));
    assert_limit(
        &r,
        "shapes_rules_input_quads",
        (MAX_RULES_INPUT_QUADS + 1) as u64,
        MAX_RULES_INPUT_QUADS as u64,
    );
}

#[test]
fn rules_refuses_caller_limit_above_ceiling() {
    let r = rules(
        RULE_SHAPES,
        ALICE,
        json!({"limits": {"max_join_steps": MAX_RULES_JOIN_STEPS + 1}}),
    );
    assert_limit(
        &r,
        "shapes_rules_max_join_steps",
        MAX_RULES_JOIN_STEPS + 1,
        MAX_RULES_JOIN_STEPS,
    );
}

/// True when `r` is a ResourceLimit refusal naming exactly `limit`.
fn is_limit(r: &Value, limit: &str) -> bool {
    r["error"]["kind"] == "ResourceLimit" && r["error"]["details"]["limit"] == limit
}

#[test]
fn lint_findings_count_equals_diagnostics_and_flips_with_planted_violation() {
    let clean = format!("{PFX}ex:S a sh:NodeShape ; sh:in (ex:a) .");
    let planted = format!("{PFX}ex:S a sh:NodeShape ; sh:in () .");
    let c = lint(&clean);
    assert_eq!(c["ok"], true, "{c}");
    assert_eq!(c["clean"], true, "{c}");
    assert_eq!(c["findings"], 0, "{c}");
    let p = lint(&planted);
    assert_eq!(p["ok"], true, "{p}");
    assert_eq!(p["clean"], false, "{p}");
    let n = p["diagnostics"].as_array().expect("diagnostics").len() as u64;
    assert!(n >= 1, "{p}");
    assert_eq!(p["findings"].as_u64(), Some(n), "{p}");
}

#[test]
fn lint_load_refusal_is_not_clean_and_has_no_clean_twin() {
    let r = lint(&format!(
        "{PFX}ex:S a sh:NodeShape ; sh:bogusTermNobodyDefined 1 ."
    ));
    assert_eq!(r["ok"], true, "{r}");
    assert!(
        r["load_error"].as_str().is_some_and(|s| !s.is_empty()),
        "{r}"
    );
    assert_eq!(r["clean"], false, "{r}");
}

#[test]
fn lint_at_exactly_max_bytes_is_not_a_limit_refusal() {
    // The effective byte cap is the shacl guard's (128 KiB), which is
    // tighter than shapes_lint_bytes (1 MiB) and runs on the same input.
    let text = "#".repeat(MAX_GUARD_SHAPES_BYTES);
    let r = lint(&text);
    assert!(!is_limit(&r, "shapes_lint_bytes"), "{r}");
    assert!(r["error"]["kind"] != "ResourceLimit", "{r}");
}

#[test]
fn lint_at_guard_max_plus_one_is_a_shacl_validation_bytes_refusal() {
    let text = "#".repeat(MAX_GUARD_SHAPES_BYTES + 1);
    let r = lint(&text);
    assert_limit(
        &r,
        "shacl_validation_bytes",
        (MAX_GUARD_SHAPES_BYTES + 1) as u64,
        MAX_GUARD_SHAPES_BYTES as u64,
    );
}

#[test]
fn profile_at_exactly_max_query_bytes_and_parameters_is_not_a_limit_refusal() {
    let prefix = "ASK {} #";
    let q = format!(
        "{prefix}{}",
        "x".repeat(MAX_PROFILE_QUERY_BYTES - prefix.len())
    );
    assert_eq!(q.len(), MAX_PROFILE_QUERY_BYTES);
    let r = profile(json!({"purpose": "function", "query": q}));
    assert!(!is_limit(&r, "shapes_profile_query_bytes"), "{r}");

    let params: Vec<String> = (0..MAX_PROFILE_PARAMETERS)
        .map(|i| format!("p{i}"))
        .collect();
    let r = profile(json!({"purpose": "function", "query": "ASK {}", "parameters": params}));
    assert!(!is_limit(&r, "shapes_profile_parameters"), "{r}");
}

#[test]
fn profile_refusal_flips_against_admitted_control_on_same_purpose() {
    let ok = profile(json!({
        "profile": "shacl-rec-2017-07-20",
        "purpose": "select-constraint",
        "query": "SELECT $this WHERE { $this <urn:p> ?v }",
    }));
    let bad = profile(json!({
        "profile": "shacl-rec-2017-07-20",
        "purpose": "select-constraint",
        "query": "SELECT $this WHERE { SERVICE <http://example.org/s> { $this <urn:p> ?v } }",
    }));
    assert_eq!(ok["admitted"], true, "{ok}");
    assert_eq!(ok["refusal"], Value::Null, "{ok}");
    assert_eq!(bad["admitted"], false, "{bad}");
    assert_eq!(bad["refusal"]["reason"], "Service", "{bad}");
}

#[test]
fn rules_inferred_count_scales_with_matching_focus_nodes_only() {
    let data = format!(
        "{ALICE}<http://example.org/bob> \
         <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Person> .\n\
         <http://example.org/rock> \
         <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Mineral> .\n"
    );
    let r = rules(RULE_SHAPES, &data, json!({}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["inferred"], 2, "{r}");
    let nt = r["ntriples"].as_str().expect("ntriples");
    assert!(nt.contains("<http://example.org/alice>"), "{r}");
    assert!(nt.contains("<http://example.org/bob>"), "{r}");
    assert!(!nt.contains("<http://example.org/rock>"), "{r}");
}

#[test]
fn rules_at_exact_input_quad_and_join_step_ceilings_are_not_limit_refusals() {
    let quads: String = (0..MAX_RULES_INPUT_QUADS)
        .map(|i| format!("<urn:s{i}> <urn:p> <urn:o{i}> .\n"))
        .collect();
    let r = rules(RULE_SHAPES, &quads, json!({}));
    assert!(!is_limit(&r, "shapes_rules_input_quads"), "{r}");

    let r = rules(
        RULE_SHAPES,
        ALICE,
        json!({"limits": {"max_join_steps": MAX_RULES_JOIN_STEPS}}),
    );
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["inferred"], 1, "{r}");
}

#[test]
fn rules_oversize_shapes_at_exact_max_is_not_a_shapes_limit_refusal() {
    let prefix = "# ";
    let body = MAX_RULES_SHAPES_BYTES - prefix.len() - 1;
    let text = format!("{prefix}{}\n", "x".repeat(body));
    assert_eq!(text.len(), MAX_RULES_SHAPES_BYTES);
    let r = call_json(&json!({
        "op": "shapes_rules", "shapes": text,
        "data": {"text": "", "dialect": "ntriples"},
    }));
    assert!(!is_limit(&r, "shapes_rules_shapes_bytes"), "{r}");
}

#[test]
fn rules_engine_limit_stop_is_typed_resource_limit() {
    // A one-fact store cannot hold the input plus the inferred triple.
    let r = rules(
        RULE_SHAPES,
        ALICE,
        json!({"limits": {"max_stored_facts": 1}}),
    );
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
    assert_eq!(r["error"]["details"]["code"], "ResourceLimit", "{r}");
    assert!(
        r["error"]["details"]["limit"]
            .as_str()
            .is_some_and(|l| l.starts_with("shacl_rules_")),
        "{r}"
    );
}
