#![cfg(feature = "abi")]
//! Chicago courts for the `entail_report`, `reason_check` and `entail_explain`
//! ABI ops (src/abi/ops/reasoner.rs). Real purrdf-entail collaborators through
//! the real ABI entry; assertions are on response state, never call counts.
//!
//! Mutation flips (operator inversions a court must catch):
//!  - entail_report: swap regime arms / drop `added` / hard-code completeness
//!    -> `owl_rl_report_*` and `simple_report_*` fail.
//!  - inconsistency: map `Inconsistent` to a generic engine error (drop the
//!    witness) -> `inconsistent_kb_*` fails on `details.witness`.
//!  - caps: raise any MAX_* to usize::MAX / drop the check_limit -> the
//!    matching `*_cap_*` court fails.
//!  - reason_check: negate a Verdict arm -> consistency/satisfiability fail.
//!  - entail_explain: skip `proof.check()` or return the claimed triple ->
//!    `explain_derived_*` fails on `derived`.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// Mirrors of the caps in src/abi/ops/reasoner.rs (coordinator: keep in sync).
const BYTES_CAP: usize = 1024 * 1024;
const TABLEAU_QUAD_CAP: usize = 5_000;
const REPORT_QUAD_CAP: usize = 20_000;

const CAT: &str = "@prefix ex: <https://e/> . \
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . \
ex:Cat rdfs:subClassOf ex:Animal . ex:tom a ex:Cat .";

const OWL_PFX: &str = "@prefix ex: <https://e/> . \
@prefix owl: <http://www.w3.org/2002/07/owl#> . \
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . ";

fn consistent_onto() -> String {
    format!(
        "{OWL_PFX} ex:Cat a owl:Class . ex:Animal a owl:Class . \
         ex:Cat rdfs:subClassOf ex:Animal . ex:tom a owl:NamedIndividual , ex:Cat ."
    )
}

fn disjoint_onto(extra: &str) -> String {
    format!("{OWL_PFX} ex:A a owl:Class . ex:B a owl:Class . ex:A owl:disjointWith ex:B . {extra}")
}

fn ttl(text: &str) -> Value {
    json!({"text": text, "dialect": "turtle"})
}

fn nt_many(n: usize) -> Value {
    let mut s = String::with_capacity(n * 28);
    for i in 0..n {
        s.push_str(&format!("<urn:s:{i}> <urn:p> <urn:o> .\n"));
    }
    json!({"text": s, "dialect": "ntriples"})
}

fn ok(r: &Value) {
    assert_eq!(r["ok"], true, "{r}");
}

fn refusal<'a>(r: &'a Value, kind: &str) -> &'a Value {
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], kind, "{r}");
    &r["error"]
}

fn limit_name(r: &Value) -> &str {
    refusal(r, "ResourceLimit")["details"]["limit"]
        .as_str()
        .unwrap_or_else(|| panic!("details.limit must be a string: {r}"))
}

fn report(regime: &str, text: &str) -> Value {
    call_json(&json!({"op": "entail_report", "data": ttl(text), "regime": regime}))
}

fn has_pair(list: &Value, a: &str, b: &str) -> bool {
    list.as_array()
        .is_some_and(|l| l.iter().any(|p| p[0] == a && p[1] == b))
}

// ------------------------------------------------------------ entail_report

#[test]
fn owl_rl_report_states_what_ran() {
    let r = report("owl-rl", CAT);
    ok(&r);
    assert_eq!(r["regime"], "OWL-RL", "{r}");
    assert!(
        matches!(
            r["completeness"].as_str(),
            Some("exact" | "exact-within-boundaries")
        ),
        "{r}"
    );
    assert_eq!(r["missing_rules"], json!([]), "{r}");
    let fired: u64 = r["rules_fired"]
        .as_array()
        .expect("rules_fired")
        .iter()
        .map(|x| x["count"].as_u64().expect("count"))
        .sum();
    assert!(fired >= 1, "cax-sco must fire on Cat/tom: {r}");
    assert!(r["added"].as_u64().expect("added") >= 1, "{r}");
    let hash = r["contract_hash"].as_str().expect("contract_hash");
    assert_eq!(hash.len(), 64, "{r}");
    assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()), "{r}");
}

#[test]
fn contract_hash_is_deterministic_and_names_the_calculus() {
    let a = report("owl-rl", CAT);
    let b = report("owl-rl", CAT);
    let c = report("rdfs", CAT);
    ok(&a);
    ok(&b);
    ok(&c);
    assert_eq!(a["contract_hash"], b["contract_hash"]);
    assert_ne!(a["contract_hash"], c["contract_hash"], "{a} vs {c}");
}

#[test]
fn simple_report_fires_nothing() {
    let r = report("simple", CAT);
    ok(&r);
    assert_eq!(r["rules_fired"], json!([]), "{r}");
    assert_eq!(r["added"], 0, "{r}");
}

#[test]
fn consistent_data_has_null_inconsistency() {
    let r = report("owl-rl", CAT);
    ok(&r);
    assert!(r["inconsistency"].is_null(), "{r}");
}

#[test]
fn inconsistent_kb_is_typed_refusal_with_witness() {
    let r = report("owl-rl", &disjoint_onto("ex:a a ex:A . ex:a a ex:B ."));
    let e = refusal(&r, "EngineRejected");
    assert_eq!(e["details"]["code"], "ENTAIL-INCONSISTENT", "{r}");
    let rule = e["details"]["witness"]["rule"].as_str().expect("rule");
    assert!(rule.to_lowercase().contains("dw"), "disjointWith rule: {r}");
    let premises = e["details"]["witness"]["premises"]
        .as_array()
        .expect("premises");
    assert!(premises.len() >= 2, "{r}");
    assert!(
        premises
            .iter()
            .any(|p| p["subject"]["value"] == "https://e/a"),
        "witness must name the offending individual: {r}"
    );
    assert_eq!(
        e["details"]["report"]["inconsistency"].as_str(),
        Some(rule),
        "the report carries the same witness: {r}"
    );
}

#[test]
fn entail_report_unknown_regime_is_unsupported() {
    let r = report("rif", CAT);
    refusal(&r, "Unsupported");
}

#[test]
fn entail_report_owl_direct_empty_pattern_runs() {
    let r = report("owl-direct", &consistent_onto());
    ok(&r);
    assert_eq!(r["regime"], "OWL-Direct", "{r}");
}

#[test]
fn entail_report_eval_cap_is_resource_limit() {
    let r = call_json(&json!({
        "op": "entail_report", "data": ttl(CAT), "regime": "rdfs",
        "max_stored_facts": 1, "max_join_steps": 1,
    }));
    assert_eq!(limit_name(&r), "entail_report_eval", "{r}");
}

#[test]
fn entail_report_request_knob_cannot_raise_ceiling() {
    let r = call_json(&json!({
        "op": "entail_report", "data": ttl(CAT), "regime": "rdfs",
        "max_stored_facts": u64::MAX,
    }));
    assert_eq!(limit_name(&r), "request_max_stored_facts", "{r}");
}

#[test]
fn entail_report_quad_cap_is_resource_limit() {
    let r = call_json(&json!({
        "op": "entail_report", "data": nt_many(REPORT_QUAD_CAP + 1), "regime": "simple",
    }));
    assert_eq!(limit_name(&r), "entail_report_input_quads", "{r}");
}

#[test]
fn entail_report_byte_cap_is_resource_limit() {
    let text = format!("<urn:a> <urn:b> <urn:c> .\n{}", "#".repeat(BYTES_CAP + 1));
    let r = call_json(&json!({
        "op": "entail_report",
        "data": {"text": text, "dialect": "ntriples"},
        "regime": "simple",
    }));
    assert_eq!(limit_name(&r), "reasoner_input_bytes", "{r}");
}

#[test]
fn entail_report_quad_cap_boundary_max_runs_max_plus_one_refuses() {
    let at = call_json(&json!({
        "op": "entail_report", "data": nt_many(REPORT_QUAD_CAP), "regime": "simple",
    }));
    ok(&at);
    assert_eq!(at["added"], 0, "{at}");
    let over = call_json(&json!({
        "op": "entail_report", "data": nt_many(REPORT_QUAD_CAP + 1), "regime": "simple",
    }));
    assert_eq!(limit_name(&over), "entail_report_input_quads", "{over}");
}

#[test]
fn planted_disjoint_violation_flips_report_from_ok_to_refusal() {
    // Negative control: same ontology with only one of the two disjoint types.
    let clean = report("owl-rl", &disjoint_onto("ex:a a ex:A ."));
    ok(&clean);
    assert!(clean["inconsistency"].is_null(), "{clean}");
    let planted = report("owl-rl", &disjoint_onto("ex:a a ex:A , ex:B ."));
    let e = refusal(&planted, "EngineRejected");
    assert_eq!(e["details"]["code"], "ENTAIL-INCONSISTENT", "{planted}");
}

#[test]
fn planted_violation_flips_consistency_verdict_both_ways() {
    let clean = check("consistency", &disjoint_onto("ex:a a ex:A ."), None);
    ok(&clean);
    assert_eq!(clean["verdict"], "true", "{clean}");
    let planted = check("consistency", &disjoint_onto("ex:a a ex:A , ex:B ."), None);
    ok(&planted);
    assert_eq!(planted["verdict"], "false", "{planted}");
}

// -------------------------------------------------------------- reason_check

fn check(service: &str, text: &str, class: Option<&str>) -> Value {
    let mut req = json!({"op": "reason_check", "data": ttl(text), "service": service});
    if let Some(c) = class {
        req["class"] = json!(c);
    }
    call_json(&req)
}

#[test]
fn consistency_true_on_consistent_ontology() {
    let r = check("consistency", &consistent_onto(), None);
    ok(&r);
    assert_eq!(r["verdict"], "true", "{r}");
    assert_eq!(r["certificate"]["completeness"], "decided", "{r}");
}

#[test]
fn consistency_false_on_disjoint_violation() {
    let r = check("consistency", &disjoint_onto("ex:a a ex:A , ex:B ."), None);
    ok(&r);
    assert_eq!(r["verdict"], "false", "{r}");
}

#[test]
fn satisfiability_distinguishes_empty_class() {
    let onto = disjoint_onto("ex:U a owl:Class ; rdfs:subClassOf ex:A , ex:B .");
    let empty = check("satisfiability", &onto, Some("https://e/U"));
    ok(&empty);
    assert_eq!(empty["verdict"], "false", "{empty}");
    let fine = check("satisfiability", &onto, Some("https://e/A"));
    ok(&fine);
    assert_eq!(fine["verdict"], "true", "{fine}");
}

#[test]
fn classify_reports_subsumption() {
    let r = check("classify", &consistent_onto(), None);
    ok(&r);
    assert!(
        has_pair(&r["subsumptions"], "https://e/Cat", "https://e/Animal"),
        "{r}"
    );
    assert!(
        !has_pair(&r["subsumptions"], "https://e/Animal", "https://e/Cat"),
        "{r}"
    );
}

#[test]
fn classify_unsatisfiable_kb_is_typed_refusal() {
    let r = check("classify", &disjoint_onto("ex:a a ex:A , ex:B ."), None);
    let e = refusal(&r, "EngineRejected");
    assert_eq!(e["details"]["code"], "REASONER-UNSATISFIABLE", "{r}");
}

#[test]
fn realize_and_instances_find_the_individual() {
    let onto = consistent_onto();
    let r = check("realize", &onto, None);
    ok(&r);
    assert!(
        has_pair(&r["types"], "https://e/tom", "https://e/Animal"),
        "{r}"
    );
    let i = check("instances", &onto, Some("https://e/Animal"));
    ok(&i);
    assert!(
        i["instances"]
            .as_array()
            .expect("instances")
            .iter()
            .any(|x| x == "https://e/tom"),
        "{i}"
    );
}

#[test]
fn reason_check_bad_requests_are_unsupported() {
    refusal(&check("teleport", &consistent_onto(), None), "Unsupported");
    refusal(
        &check("satisfiability", &consistent_onto(), None),
        "Unsupported",
    );
}

#[test]
fn reason_check_quad_cap_is_resource_limit() {
    let r = call_json(&json!({
        "op": "reason_check", "data": nt_many(TABLEAU_QUAD_CAP + 1), "service": "consistency",
    }));
    assert_eq!(limit_name(&r), "reasoner_input_quads", "{r}");
}

#[test]
fn reason_check_byte_cap_is_resource_limit() {
    let text = format!("<urn:a> <urn:b> <urn:c> .\n{}", "#".repeat(BYTES_CAP + 1));
    let r = call_json(&json!({
        "op": "reason_check",
        "data": {"text": text, "dialect": "ntriples"},
        "service": "consistency",
    }));
    assert_eq!(limit_name(&r), "reasoner_input_bytes", "{r}");
}

// ------------------------------------------------------------ entail_explain

const TY: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

fn explain(s: &str, o: &str) -> Value {
    call_json(&json!({
        "op": "entail_explain", "data": ttl(CAT), "regime": "owl-rl",
        "subject": s, "predicate": TY, "object": o,
    }))
}

#[test]
fn explain_derived_conclusion_is_checked_and_cites_rules() {
    let r = explain("https://e/tom", "https://e/Animal");
    ok(&r);
    assert_eq!(r["asserted"], false, "{r}");
    assert_eq!(r["checked"], true, "{r}");
    assert!(!r["rules"].as_array().expect("rules").is_empty(), "{r}");
    assert!(r["steps"].as_u64().expect("steps") >= 2, "{r}");
    assert_eq!(r["derived"]["subject"], "<https://e/tom>", "{r}");
    assert_eq!(r["derived"]["object"], "<https://e/Animal>", "{r}");
    let digest = r["digest"].as_str().expect("digest");
    assert_eq!(digest.len(), 64, "{r}");
    assert_eq!(
        explain("https://e/tom", "https://e/Animal")["digest"],
        digest
    );
}

#[test]
fn explain_asserted_triple_cites_no_rule() {
    let r = explain("https://e/tom", "https://e/Cat");
    ok(&r);
    assert_eq!(r["asserted"], true, "{r}");
    assert_eq!(r["rules"], json!([]), "{r}");
}

#[test]
fn explain_underived_triple_is_typed_refusal() {
    let r = explain("https://e/tom", "https://e/Fish");
    let e = refusal(&r, "EngineRejected");
    assert_eq!(e["details"]["code"], "EXPLAIN-NOT-DERIVED", "{r}");
}

#[test]
fn explain_unknown_regime_is_unsupported() {
    let r = call_json(&json!({
        "op": "entail_explain", "data": ttl(CAT), "regime": "owl-direct",
        "subject": "https://e/tom", "predicate": TY, "object": "https://e/Cat",
    }));
    refusal(&r, "Unsupported");
}

#[test]
fn explain_quad_cap_is_resource_limit() {
    let r = call_json(&json!({
        "op": "entail_explain", "data": nt_many(TABLEAU_QUAD_CAP + 1), "regime": "owl-rl",
        "subject": "urn:s:0", "predicate": "urn:p", "object": "urn:o",
    }));
    assert_eq!(limit_name(&r), "explain_input_quads", "{r}");
}

#[test]
fn explain_eval_cap_is_resource_limit() {
    let r = call_json(&json!({
        "op": "entail_explain", "data": ttl(CAT), "regime": "owl-rl",
        "subject": "https://e/tom", "predicate": TY, "object": "https://e/Animal",
        "max_stored_facts": 1, "max_join_steps": 1,
    }));
    assert_eq!(limit_name(&r), "explain_eval", "{r}");
}
