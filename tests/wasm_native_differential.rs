//! W08 differential court: N >= 30 canonical, keyless/clockless inputs (every
//! law request carries an explicit `now_unix`) run natively via
//! `graphlaw::abi::call` and through the compiled wasm module via the shared
//! Host harness in `tests/common`. Raw-byte `assert_eq` per case — never a
//! parsed-JSON compare.
//!
//! Reuse disclosure: the Host/build helpers are imported from
//! `tests/common/mod.rs` (extracted from `tests/wasm_abi.rs`), not duplicated.
//! `wasm_artifact()` resolves `GRAPHLAW_WASM` or builds `graphlaw-wasm`, and
//! both differential tests fail closed (panic) if the artifact is unavailable —
//! missing/unbuilt wasm never produces a green pass.
#![cfg(all(feature = "abi", not(target_arch = "wasm32")))]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use serde_json::{Value, json};

mod common;

// ---------------------------------------------------------------------------
// wasm artifact availability (fallible variant of common::wasm_path)
// ---------------------------------------------------------------------------

fn wasm_artifact() -> Result<PathBuf, String> {
    static OK: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    OK.get_or_init(|| {
        if let Some(p) = std::env::var_os("GRAPHLAW_WASM") {
            let p = PathBuf::from(p);
            return if p.exists() {
                Ok(p)
            } else {
                Err(format!(
                    "GRAPHLAW_WASM set but artifact missing: {}",
                    p.display()
                ))
            };
        }
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let target = root.join("target/wasm-abi");
        let status = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
            .current_dir(&root)
            .args([
                "build",
                "-p",
                "graphlaw-wasm",
                "--target",
                "wasm32-wasip1",
                "--profile",
                "wasm",
                "--target-dir",
            ])
            .arg(&target)
            .status()
            .map_err(|e| format!("cargo failed to launch: {e}"))?;
        if !status.success() {
            return Err("wasm build failed (is the wasm32-wasip1 target installed?)".into());
        }
        let p = target.join("wasm32-wasip1/wasm/graphlaw_wasm.wasm");
        if p.exists() {
            Ok(p)
        } else {
            Err(format!("wasm artifact not found at {}", p.display()))
        }
    })
    .clone()
}

// ---------------------------------------------------------------------------
// raw-byte differential with a typed Divergence panic
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct Divergence {
    op: String,
    index: usize,
    native_len: usize,
    wasm_len: usize,
    /// byte offset of the first differing byte, or None if one is a prefix
    first_diff: Option<usize>,
}

impl Divergence {
    fn panic_for(&self, name: &str, req: &Value, native: &[u8], wasm: &[u8]) -> ! {
        panic!(
            "DIVERGENCE {name}\nop: {}\nindex: {}\nnative_len: {}\nwasm_len: {}\nfirst_diff: {:?}\nrequest: {req}\nnative: {}\nwasm:   {}",
            self.op,
            self.index,
            self.native_len,
            self.wasm_len,
            self.first_diff,
            String::from_utf8_lossy(native),
            String::from_utf8_lossy(wasm),
        )
    }
}

fn check_byte_identity(
    _name: &str,
    index: usize,
    req: &Value,
    native: &[u8],
    wasm: &[u8],
) -> Result<(), Divergence> {
    if native == wasm {
        return Ok(());
    }
    let first_diff = native.iter().zip(wasm.iter()).position(|(a, b)| a != b);
    Err(Divergence {
        op: req["op"]
            .as_str()
            .expect("differential request missing string `op`")
            .to_string(),
        index,
        native_len: native.len(),
        wasm_len: wasm.len(),
        first_diff,
    })
}

fn compare(name: &str, index: usize, req: &Value) {
    let native = common::native_bytes(req);
    let wasm = common::wasm_bytes(req);
    if name == "capabilities" {
        compare_capabilities(&native, &wasm);
    }
    if let Err(d) = check_byte_identity(name, index, req, &native, &wasm) {
        d.panic_for(name, req, &native, &wasm);
    }
}

/// Since the EH closure the wasm module links frozen-duckdb as part of the
/// ONE unit (repo law: DuckDB is not a feature), so host and wasm advertise
/// the SAME authority list — compared for full equality now. Every field,
/// including both digests, stays byte-for-field identical.
fn compare_capabilities(native: &[u8], wasm: &[u8]) {
    let n: Value = serde_json::from_slice(native).expect("native capabilities JSON");
    let w: Value = serde_json::from_slice(wasm).expect("wasm capabilities JSON");
    assert_eq!(
        n, w,
        "native and wasm capabilities JSON diverged: {{native: {n}, wasm: {w}}}"
    );
    assert!(
        n["authorities"]
            .as_array()
            .expect("native authorities")
            .iter()
            .any(|a| a["authority"] == "frozen-duckdb"),
        "capabilities dropped frozen-duckdb — the ONE-unit law broke: {n}"
    );
}

/// Differential ok: byte-identical and admitted on both engines.
fn diff_ok(name: &str, index: usize, req: &Value) -> Value {
    compare(name, index, req);
    let v: Value = serde_json::from_slice(&common::native_bytes(req)).expect("native JSON");
    assert_eq!(v["ok"], json!(true), "{name}: request {req} failed: {v}");
    v
}

/// Differential refusal: byte-identical and refused on both engines.
fn diff_refused(name: &str, index: usize, req: &Value) -> Value {
    compare(name, index, req);
    let v: Value = serde_json::from_slice(&common::native_bytes(req)).expect("native JSON");
    assert_eq!(
        v["ok"],
        json!(false),
        "{name}: request {req} was admitted: {v}"
    );
    v
}

// ---------------------------------------------------------------------------
// canonical, keyless/clockless inputs
// ---------------------------------------------------------------------------

const DOC_TTL: &str = r#"@prefix ex: <http://example.org/> .
ex:alice ex:knows ex:bob .
ex:bob ex:knows ex:carol .
"#;

const DOC_TTL_REORDERED: &str = r#"@prefix p: <http://example.org/> .
p:bob p:knows p:carol .
p:alice p:knows p:bob .
"#;

const BNQ_AB: &str = "_:x <http://example.org/knows> _:y .\n_:y <http://example.org/knows> _:x .\n";
const BNQ_PQ: &str = "_:p <http://example.org/knows> _:q .\n_:q <http://example.org/knows> _:p .\n";

fn at(o: &str) -> String {
    format!("<urn:p:robot> <urn:p:at> <urn:p:{o}> .\n")
}

fn law(data: Value, steps: Value) -> Value {
    json!({"op": "law", "data": data, "now_unix": 1_700_000_000u64, "steps": steps})
}

fn ttl(text: &str) -> Value {
    json!({"text": text, "dialect": "turtle"})
}

const HOOK_PACK: &str = "packs/self-monitoring-pack/hook.ttl";
const HOOK_SESSION: &str = "packs/self-monitoring-pack/fixtures/session-real-broad-topic.ttl";

/// Declared expectation per case; never inferred from the case name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expect {
    Admitted,
    Refused,
}

type Case = (String, Expect, Value);

fn canonical_cases() -> Vec<Case> {
    let mut v = vec![
        (
            "canonical_doc".to_string(),
            Expect::Admitted,
            json!({"op": "canonical", "data": ttl(DOC_TTL)}),
        ),
        (
            "canonical_reordered_prefix_renamed".to_string(),
            Expect::Admitted,
            json!({"op": "canonical", "data": ttl(DOC_TTL_REORDERED)}),
        ),
        (
            "canonical_changed_statement".to_string(),
            Expect::Admitted,
            json!({"op": "canonical",
                   "data": ttl(&DOC_TTL.replace("ex:carol", "ex:dave"))}),
        ),
        (
            "canonical_bnode_iso_a".to_string(),
            Expect::Admitted,
            json!({"op": "canonical", "data": {"text": BNQ_AB, "dialect": "nquads"}}),
        ),
        (
            "canonical_bnode_iso_b".to_string(),
            Expect::Admitted,
            json!({"op": "canonical", "data": {"text": BNQ_PQ, "dialect": "nquads"}}),
        ),
        (
            "canonical_invalid_rdf_refused".to_string(),
            Expect::Refused,
            json!({"op": "canonical", "data": ttl("not rdf at all <<<")}),
        ),
    ];
    // six run12 portability vectors through the canonical op
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/sa2a/portable/run12");
    let mut files: Vec<_> = std::fs::read_dir(&root)
        .expect("run12 corpus present")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("ttl"))
        .collect();
    files.sort();
    for (i, p) in files.into_iter().take(6).enumerate() {
        let text = std::fs::read_to_string(&p).unwrap();
        v.push((
            format!("canonical_run12_{i:02}"),
            Expect::Admitted,
            json!({"op": "canonical", "data": ttl(&text)}),
        ));
    }
    v
}

fn cases() -> Vec<Case> {
    let shapes = "@prefix sh: <http://www.w3.org/ns/shacl#> . @prefix ex: <https://e/> . @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
                  ex:S a sh:NodeShape ; sh:targetClass ex:T ; sh:property [ sh:path ex:p ; sh:datatype xsd:integer ] .";
    let min_count_shapes = "@prefix sh: <http://www.w3.org/ns/shacl#> . @prefix ex: <https://e/> .\n\
                            ex:S a sh:NodeShape ; sh:targetClass ex:T ; sh:property [ sh:path ex:name ; sh:minCount 1 ] .";
    let sample = "@prefix ex: <https://e/> . ex:s ex:p ex:o, \"caf\\u00e9\"@fr, 42 ; a ex:T .";
    let two_bad = "<https://e/a> a <https://e/T> .\n<https://e/b> a <https://e/T> .\n";
    let rdfs_data = json!({"text": "<urn:a:C> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <urn:a:D> .\n<urn:a:x> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:a:C> .\n", "dialect": "ntriples"});
    let entail_data = json!({"text": "@prefix ex: <https://e/> . @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . ex:Cat rdfs:subClassOf ex:Animal . ex:tom a ex:Cat .", "dialect": "turtle"});
    let policy_problem = json!({
        "states": [{"id": "s0"}, {"id": "g", "facts": ["done"]}],
        "initial_states": ["s0"], "goal": {"facts": ["done"]},
        "transitions": [
            {"action": "flip", "from": "s0", "to": "g", "probability_ppm": 500000},
            {"action": "flip", "from": "s0", "to": "s0", "probability_ppm": 500000}]});
    let skewed = json!({"policy": [{"state": "s0", "action": "flip", "outcomes": [
        {"state": "g", "probability_ppm": 400000}, {"state": "s0", "probability_ppm": 500000}]}]});
    let good_policy = json!({"policy": [{"state": "s0", "action": "flip", "outcomes": [
        {"state": "g", "probability_ppm": 500000}, {"state": "s0", "probability_ppm": 500000}]}]});

    let mut v: Vec<Case> = vec![
        (
            "capabilities".into(),
            Expect::Admitted,
            json!({"op": "capabilities"}),
        ),
        // law steps: n3, rdfs, one entailment regime, datalog, hooks
        (
            "law_rdfs".into(),
            Expect::Admitted,
            law(rdfs_data.clone(), json!([{"step": "rdfs"}])),
        ),
        (
            "law_n3".into(),
            Expect::Admitted,
            law(
                ttl("@prefix : <https://e/> . :s a :Human ."),
                json!([{"step": "n3", "rules": "@prefix : <https://e/> . { ?x a :Human } => { ?x a :Mortal } ."}]),
            ),
        ),
        (
            "entail_regime_rdfs".into(),
            Expect::Admitted,
            json!({"op": "entail", "data": entail_data, "regime": "rdfs"}),
        ),
        (
            "entail_regime_owl_rl".into(),
            Expect::Admitted,
            json!({"op": "entail", "data": entail_data, "regime": "owl-rl"}),
        ),
        (
            "datalog_least_fixpoint".into(),
            Expect::Admitted,
            json!({"op": "datalog",
                "rules": [
                    {"head": ["?x", "https://e/anc", "?y"], "body": [["?x", "https://e/par", "?y"]]},
                    {"head": ["?x", "https://e/anc", "?z"], "body": [["?x", "https://e/anc", "?y"], ["?y", "https://e/par", "?z"]]}],
                "facts": [["https://e/a", "https://e/par", "https://e/b"], ["https://e/b", "https://e/par", "https://e/c"]]}),
        ),
        (
            "hooks_firings".into(),
            Expect::Admitted,
            json!({"op": "hooks",
                "pack": {"text": common::read(HOOK_PACK), "dialect": "turtle"},
                "data": {"text": common::read(HOOK_SESSION), "dialect": "turtle"}}),
        ),
        // SHACL conforming + 2-violation (byte-identical violation arrays)
        (
            "shacl_conforming".into(),
            Expect::Admitted,
            json!({"op": "shacl", "data": ttl("@prefix ex: <https://e/> . ex:s a ex:T ; ex:p 1 ."), "shapes": shapes}),
        ),
        (
            "shacl_two_violations".into(),
            Expect::Admitted,
            json!({"op": "shacl", "data": ttl(sample), "shapes": shapes}),
        ),
        // receipt chaining
        (
            "receipt_chain_record_require".into(),
            Expect::Admitted,
            law(
                json!({"text": at("a"), "dialect": "ntriples"}),
                json!([
                    {"step": "plan", "plan": {
                        "actions": [{"name": "a-b", "pre": at("a"), "add": at("b"), "del": at("a")}],
                        "goal": at("b")}},
                    {"step": "record-receipts"},
                    {"step": "require-receipt", "step_name": "plan-action"}]),
            ),
        ),
        // plan admission: happy, pre_not refusal, goal_not refusal
        (
            "plan_admission_happy".into(),
            Expect::Admitted,
            law(
                json!({"text": at("a"), "dialect": "ntriples"}),
                json!([{"step": "plan", "plan": {
                    "actions": [{"name": "a-b", "pre": at("a"), "add": at("b"), "del": at("a")},
                                {"name": "b-c", "pre": at("b"), "add": at("c"), "del": at("b")}],
                    "goal": at("c")}}]),
            ),
        ),
        (
            "plan_pre_not_blocked".into(),
            Expect::Refused,
            law(
                json!({"text": format!("{}<urn:c:b> <urn:p:occupied> <urn:v:yes> .\n", at("a")), "dialect": "ntriples"}),
                json!([{"step": "plan", "plan": {
                    "actions": [{"name": "a-b", "pre": at("a"), "pre_not": "<urn:c:b> <urn:p:occupied> <urn:v:yes> .\n",
                                 "add": at("b"), "del": at("a")}],
                    "goal": at("b")}}]),
            ),
        ),
        (
            "plan_pre_not_free".into(),
            Expect::Admitted,
            law(
                json!({"text": at("a"), "dialect": "ntriples"}),
                json!([{"step": "plan", "plan": {
                    "actions": [{"name": "a-b", "pre": at("a"), "pre_not": "<urn:c:b> <urn:p:occupied> <urn:v:yes> .\n",
                                 "add": at("b"), "del": at("a")}],
                    "goal": at("b"), "goal_not": at("a")}}]),
            ),
        ),
        (
            "plan_goal_not_refusal".into(),
            Expect::Refused,
            law(
                json!({"text": at("a"), "dialect": "ntriples"}),
                json!([{"step": "plan", "plan": {
                    "actions": [{"name": "a-b", "pre": at("a"), "add": at("b"), "del": at("a")}],
                    "goal": at("b"), "goal_not": at("b")}}]),
            ),
        ),
        // all five typed refusals
        (
            "refusal_NotAdmitted".into(),
            Expect::Refused,
            law(
                ttl(two_bad),
                json!([{"step": "shacl", "shapes": min_count_shapes}]),
            ),
        ),
        (
            "refusal_PlanRefused".into(),
            Expect::Refused,
            law(
                json!({"text": at("a"), "dialect": "ntriples"}),
                json!([{"step": "plan", "plan": {"actions": [
                    {"name": "a-b", "pre": at("z"), "add": at("b"), "del": at("a")}], "goal": at("b")}}]),
            ),
        ),
        (
            "refusal_PolicyRefused".into(),
            Expect::Refused,
            json!({"op": "policy", "problem": policy_problem, "policy": skewed}),
        ),
        (
            "refusal_ReceiptRequired".into(),
            Expect::Refused,
            law(
                json!({"text": at("a"), "dialect": "ntriples"}),
                json!([{"step": "require-receipt", "step_name": "derive:rdfs"}]),
            ),
        ),
        // signed-lease refusals (LeaseRefused / UnverifiedLeaseRefused), deterministic from_seed keys
        (
            "lease_signed_happy".into(),
            Expect::Admitted,
            signed_req(&issuer_key(), 4_000_000_000, 50),
        ),
        (
            "refusal_LeaseRefused_untrusted".into(),
            Expect::Refused,
            signed_req(&other_key(), 4_000_000_000, 50),
        ),
        (
            "refusal_LeaseRefused_expired".into(),
            Expect::Refused,
            signed_req(&issuer_key(), 100, 100),
        ),
        (
            "refusal_UnverifiedLeaseRefused".into(),
            Expect::Refused,
            unsigned_lease_req(),
        ),
        (
            "policy_happy".into(),
            Expect::Admitted,
            json!({"op": "policy", "problem": policy_problem, "policy": good_policy}),
        ),
    ];

    // the six ops that had no differential coverage: admitted + refused each,
    // minimal requests from registry/op-examples.json
    let ex_ttl = "@prefix ex: <https://e/> . ex:s ex:p ex:o, \"caf\\u00e9\"@fr, 42 ; a ex:T .";
    let ex_data = json!({"dialect": "turtle", "text": ex_ttl});
    let shex_data = json!({"text": "@prefix ex: <https://e/> . ex:cat ex:says \"meow\" . ex:rock ex:weight 5 ."});
    let shex_map = "<https://e/cat>@<https://e/Cat>, <https://e/rock>@<https://e/Cat>";
    v.extend([
        ("sniff_turtle".to_string(), Expect::Admitted,
         json!({"op": "sniff", "text": "@prefix e: <https://e/> . e:s e:p e:o ."})),
        ("sniff_html_refused".to_string(), Expect::Refused,
         json!({"op": "sniff", "text": "<!DOCTYPE html><html></html>"})),
        ("parse_turtle".to_string(), Expect::Admitted,
         json!({"op": "parse", "dialect": "turtle", "text": ex_ttl})),
        ("parse_turtle_invalid_refused".to_string(), Expect::Refused,
         json!({"op": "parse", "dialect": "turtle", "text": "<a> <b> ."})),
        ("convert_turtle_to_ntriples".to_string(), Expect::Admitted,
         json!({"op": "convert", "dialect": "turtle", "text": ex_ttl, "to": "ntriples"})),
        ("convert_non_rdf_target_refused".to_string(), Expect::Refused,
         json!({"op": "convert", "dialect": "turtle", "text": ex_ttl, "to": "n3"})),
        ("sparql_select".to_string(), Expect::Admitted,
         json!({"op": "sparql", "data": ex_data,
                "query": "SELECT ?o WHERE { <https://e/s> <https://e/p> ?o } ORDER BY ?o"})),
        ("sparql_syntax_refused".to_string(), Expect::Refused,
         json!({"op": "sparql", "data": ex_data, "query": "SELEKT nope"})),
        ("shex_shexc".to_string(), Expect::Admitted,
         json!({"op": "shex", "data": shex_data, "map": shex_map,
                "schema": "PREFIX ex: <https://e/>\nex:Cat { ex:says . }"})),
        ("shex_bad_schema_refused".to_string(), Expect::Refused,
         json!({"op": "shex", "data": shex_data, "map": shex_map, "schema": "ex:Cat {{{"})),
        ("n3_reason".to_string(), Expect::Admitted,
         json!({"op": "n3", "text": "@prefix : <https://e/> . :s a :Human . { ?x a :Human } => { ?x a :Mortal } ."})),
        ("n3_syntax_refused".to_string(), Expect::Refused,
         json!({"op": "n3", "text": "{ ?x a } =>"})),
    ]);
    v.extend(expansion_cases(&entail_data));
    v.extend(canonical_cases());
    v
}

/// Deterministic, keyless/clockless admitted + refused cases covering all 25
/// purrdf 5.1.0 expansion ops and their reachable typed refusal codes.
fn expansion_cases(entail_data: &Value) -> Vec<Case> {
    let compiled_shapes = "\n@prefix ex: <http://example.org/> .\n@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\nex:PersonShape a sh:NodeShape ;\n  sh:targetClass ex:Person ;\n  sh:property [ sh:path ex:name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ] .\n";
    let compile_prefixes = json!({"ex": "http://example.org/"});
    let datalog_rules = json!([
        {"body": [["?x", "http://e/p", "?y"]], "head": ["?x", "http://e/t", "?y"]},
        {"body": [["?x", "http://e/t", "?y"], ["?y", "http://e/p", "?z"]], "head": ["?x", "http://e/t", "?z"]}
    ]);
    let datalog_facts = json!([
        ["http://e/n0", "http://e/p", "http://e/n1"],
        ["http://e/n1", "http://e/p", "http://e/n2"],
        ["http://e/n2", "http://e/p", "http://e/n3"]
    ]);
    let sparql_update_data = json!({
        "dialect": "ntriples",
        "text": "<https://e/s> <https://e/p> \"1\" .\n<https://e/s> <https://e/p> \"2\" .\n"
    });
    let carrier_cover_nquads = concat!(
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#s0> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://w3id.org/purrdf/json#Structure> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#s0> <https://w3id.org/purrdf/json#byteEnd> \"5\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#s0> <https://w3id.org/purrdf/json#byteStart> \"0\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#s0> <https://w3id.org/purrdf/json#document> <https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#s0> <https://w3id.org/purrdf/json#verbatim> \"{\\\"a\\\":\"^^<https://w3id.org/purrdf/json#verbatimText> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#s1> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://w3id.org/purrdf/json#Structure> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#s1> <https://w3id.org/purrdf/json#byteEnd> \"7\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#s1> <https://w3id.org/purrdf/json#byteStart> \"6\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#s1> <https://w3id.org/purrdf/json#document> <https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#s1> <https://w3id.org/purrdf/json#verbatim> \"}\"^^<https://w3id.org/purrdf/json#verbatimText> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://w3id.org/purrdf/json#Value> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> <https://w3id.org/purrdf/json#byteEnd> \"7\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> <https://w3id.org/purrdf/json#byteStart> \"0\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> <https://w3id.org/purrdf/json#document> <https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> <https://w3id.org/purrdf/json#kind> \"object\" .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> <https://w3id.org/purrdf/json#occurrence> \"0\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> <https://w3id.org/purrdf/json#ordinal> \"0\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> <https://w3id.org/purrdf/json#parent> <https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> <https://w3id.org/purrdf/json#path> \"\" .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> <https://w3id.org/purrdf/json#size> \"1\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v1> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://w3id.org/purrdf/json#Value> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v1> <https://w3id.org/purrdf/json#byteEnd> \"6\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v1> <https://w3id.org/purrdf/json#byteStart> \"5\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v1> <https://w3id.org/purrdf/json#document> <https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v1> <https://w3id.org/purrdf/json#kind> \"number\" .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v1> <https://w3id.org/purrdf/json#occurrence> \"1\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v1> <https://w3id.org/purrdf/json#ordinal> \"0\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v1> <https://w3id.org/purrdf/json#parent> <https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v0> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v1> <https://w3id.org/purrdf/json#path> \"/a\" .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7#v1> <https://w3id.org/purrdf/json#text> \"1\" .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://w3id.org/purrdf/json#Document> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7> <https://w3id.org/purrdf/json#byteLength> \"7\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7> <https://w3id.org/purrdf/json#profile> \"46facb1dd2ba6dceed509a9371d2c539a0c7d99eed2dfaed81d6ceb245d0f666\" .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7> <https://w3id.org/purrdf/json#source> <https://example.org/carrier/source> .\n",
        "<https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7> <https://w3id.org/purrdf/json#sourceDigest> \"sha256:015abd7f5cc57a2dd94b7590f04ad8084273905ee33ec5cebeae62276a97f862\"^^<https://w3id.org/purrdf/json#digest> .\n"
    );

    vec![
        (
            "carrier_project_json".into(),
            Expect::Admitted,
            json!({"op": "carrier_project", "codec": "json", "text": "{\"a\":1}"}),
        ),
        (
            "carrier_project_malformed_refused".into(),
            Expect::Refused,
            json!({"op": "carrier_project", "codec": "json", "text": "{\"a\":"}),
        ),
        (
            "carrier_project_xml_unsupported_refused".into(),
            Expect::Refused,
            json!({"op": "carrier_project", "codec": "xml", "text": "<a/>"}),
        ),
        (
            "carrier_decode_json".into(),
            Expect::Admitted,
            json!({
                "op": "carrier_decode",
                "codec": "json",
                "root": "https://w3id.org/purrdf/json/document-27bb4c9783a1f00e224404537d7cbba7f264fa36c8a3ba1b1f89054feafff0e7",
                "data": {"dialect": "nquads", "text": carrier_cover_nquads}
            }),
        ),
        (
            "carrier_decode_missing_root_refused".into(),
            Expect::Refused,
            json!({"op": "carrier_decode", "codec": "json"}),
        ),
        (
            "columnar_project_nquads".into(),
            Expect::Admitted,
            json!({
                "op": "columnar_project",
                "data": {
                    "dialect": "nquads",
                    "text": "<http://example.org/s> <http://example.org/p> \"v\" .\n<http://example.org/s> <http://example.org/q> \"7\"^^<http://www.w3.org/2001/XMLSchema#integer> <http://example.org/g> .\n<http://example.org/s> <http://example.org/r> \"hi\"@en .\n"
                }
            }),
        ),
        (
            "columnar_project_missing_data_refused".into(),
            Expect::Refused,
            json!({"op": "columnar_project"}),
        ),
        (
            "columnar_read_nquads".into(),
            Expect::Admitted,
            json!({
                "op": "columnar_read",
                "files": {
                    "annotations": "UEFSMRUCGVxIBnNjaGVtYRUIABUEJQAYB3JlaWZpZXIAFQQlABgJcHJlZGljYXRlABUEJQAYBXZhbHVlABUEJQIYAWcAFgAZDBksGB5wdXJyZGYuY29sdW1uYXIuc2NoZW1hLXZlcnNpb24YATEAGBVwdXJyZGYuY29sdW1uYXIudGFibGUYC2Fubm90YXRpb25zAClMHAAAHAAAHAAAHAAAAJ8AAABQQVIx",
                    "blobs": "UEFSMRUCGTxIBnNjaGVtYRUEABUMJQAYBmRpZ2VzdCUATBwAAAAVDCUAGAVieXRlcwAWABkMGSwYHnB1cnJkZi5jb2x1bW5hci5zY2hlbWEtdmVyc2lvbhgBMQAYFXB1cnJkZi5jb2x1bW5hci50YWJsZRgFYmxvYnMAKSwcAAAcAAAAgAAAAFBBUjE=",
                    "quads": "UEFSMRUGFQoVClwVAhUAFQIVChUAFQASHDYAKAgBAAAAAAAAABgIAQAAAAAAAAAREQAAAIABBAECFQYVChUKXBUCFQAVAhUKFQAVABIcNgAoCAAAAAAAAAAAGAgAAAAAAAAAABERAAAAgAEEAQAVBhUKFQpcFQIVABUCFQoVABUAEhw2ACgIAwAAAAAAAAAYCAMAAAAAAAAAEREAAACAAQQBBhUGFQQVBFwVAhUCFQIVABUEFQASHDYCAAAAAgAZEQIZGAgBAAAAAAAAABkYCAEAAAAAAAAAFQAZFgAAGRwWCBVqFgAAABkRAhkYCAAAAAAAAAAAGRgIAAAAAAAAAAAVABkWAAAZHBZyFWoWAAAAGRECGRgIAwAAAAAAAAAZGAgDAAAAAAAAABUAGRYAABkcFtwBFWoWAAAAGREBGRgAGRgAFQAZFgIAGRwWxgIVOBYAAAAVAhlcSAZzY2hlbWEVCAAVBCUAGAFzABUEJQAYAXAAFQQlABgBbwAVBCUCGAFnABYCGRwZTCYAHBUEGRUKGRgBcxUAFgIWahZqJgg8NgAoCAEAAAAAAAAAGAgBAAAAAAAAABERAAAWvAMVFBb+AhU+ACYAHBUEGRUKGRgBcBUAFgIWahZqJnI8NgAoCAAAAAAAAAAAGAgAAAAAAAAAABERAAAWjgQVFBbQAxU+ACYAHBUEGRUKGRgBbxUAFgIWahZqJtwBPDYAKAgDAAAAAAAAABgIAwAAAAAAAAAREQAAFuAEFRYWogQVPgAmABwVBBklAAYZGAFnFQAWAhY4FjgmxgI8NgIAABaUBRUWFvYEFR4AFvYCFgImCBb2AgAZLBgecHVycmRmLmNvbHVtbmFyLnNjaGVtYS12ZXJzaW9uGAExABgVcHVycmRmLmNvbHVtbmFyLnRhYmxlGAVxdWFkcwApTBwAABwAABwAABwAAABxAQAAUEFSMQ==",
                    "reifiers": "UEFSMRUCGWxIBnNjaGVtYRUKABUEJQAYB3JlaWZpZXIAFQQlABgBcwAVBCUAGAFwABUEJQAYAW8AFQQlAhgBZwAWABkMGSwYHnB1cnJkZi5jb2x1bW5hci5zY2hlbWEtdmVyc2lvbhgBMQAYFXB1cnJkZi5jb2x1bW5hci50YWJsZRgIcmVpZmllcnMAKVwcAAAcAAAcAAAcAAAcAAAAmwAAAFBBUjE=",
                    "terms": "UEFSMRUGFRQVFFwVCBUAFQgVChUAFQASHDYAKAgDAAAAAAAAABgIAAAAAAAAAAAREQAAAIABBAQAAgAAAAAVBhUcFRxcFQgVABUIFQoVABUAEhw2ACgIAQAAAAAAAAAYCAAAAAAAAAAAEREAAACAAQQEAAABAAAABAAAABUGFcQBFcQBXBUIFQAVCBUAFQQVABIcNgAoAXYYFGh0dHA6Ly9leGFtcGxlLm9yZy9wEREAAAAIARQAAABodHRwOi8vZXhhbXBsZS5vcmcvcBQAAABodHRwOi8vZXhhbXBsZS5vcmcvcycAAABodHRwOi8vd3d3LnczLm9yZy8yMDAxL1hNTFNjaGVtYSNzdHJpbmcBAAAAdhUGFRIVElwVCBUGFQgVChUIFQASHDYGKAgCAAAAAAAAABgIAgAAAAAAAAAREQAAAAYAAgGAAQQBBBUGFQQVBFwVCBUIFQgVABUEFQASHDYIAAAACAAVBhUEFQRcFQgVCBUIFQAVBBUAEhw2CAAAAAgAFQYVBBUEXBUIFQgVCBUAFQQVABIcNggAAAAIABUGFQQVBFwVCBUIFQgVABUEFQASHDYIAAAACAAVBhUEFQRcFQgVCBUIFQAVBBUAEhw2CAAAAAgAFQYVBBUEXBUIFQgVCBUAFQQVABIcNggAAAAIABUGFRQVFFwVCBUAFQgVChUAFQASHDYAKAgAAAAAAAAAABgIAAAAAAAAAAAREQAAAIABBAQAAAAAAAAZEQIZGAgAAAAAAAAAABkYCAMAAAAAAAAAFQAZFgAAGRwWCBV0FgAAABkRAhkYCAAAAAAAAAAAGRgIAQAAAAAAAAAVABkWAAAZHBZ8FXwWAAAAGRECGRgUaHR0cDovL2V4YW1wbGUub3JnL3AZGAF2FQAZFgAAGRwW+AEVsgIWAAAAGRECGRgIAgAAAAAAAAAZGAgCAAAAAAAAABUAGRYGABkcFqoEFXIWAAAAGREBGRgAGRgAFQAZFggAGRwWnAUVOBYAAAAZEQEZGAAZGAAVABkWCAAZHBbUBRU4FgAAABkRARkYABkYABUAGRYIABkcFowGFTgWAAAAGREBGRgAGRgAFQAZFggAGRwWxAYVOBYAAAAZEQEZGAAZGAAVABkWCAAZHBb8BhU4FgAAABkRARkYABkYABUAGRYIABkcFrQHFTgWAAAAGRECGRgIAAAAAAAAAAAZGAgAAAAAAAAAABUAGRYAABkcFuwHFXQWAAAAFQIZzEgGc2NoZW1hFRYAFQQlABgCaWQAFQQlABgEa2luZAAVDCUCGANsZXglAEwcAAAAFQQlAhgIZGF0YXR5cGUAFQwlAhgEbGFuZyUATBwAAAAVBCUCGAlkaXJlY3Rpb24AFQQlAhgFc2NvcGUAFQQlAhgIdHJpcGxlX3MAFQQlAhgIdHJpcGxlX3AAFQQlAhgIdHJpcGxlX28AFQQlABgLbmFtZWRfZ3JhcGgAFggZHBm8JgAcFQQZFQoZGAJpZBUAFggWdBZ0Jgg8NgAoCAMAAAAAAAAAGAgAAAAAAAAAABERAAAWngkVFBbgCBU+ACYAHBUEGRUKGRgEa2luZBUAFggWfBZ8Jnw8NgAoCAEAAAAAAAAAGAgAAAAAAAAAABERAAAW8AkVFBayCRU+ACYAHBUMGSUABhkYA2xleBUAFggWsgIWsgIm+AE8NgAoAXYYFGh0dHA6Ly9leGFtcGxlLm9yZy9wEREAABbMChUYFoQKFUgAJgAcFQQZJQYKGRgIZGF0YXR5cGUVABYIFnIWciaqBDw2BigIAgAAAAAAAAAYCAIAAAAAAAAAEREAABaiCxUWFuQKFT4AJgAcFQwZJQAGGRgEbGFuZxUAFggWOBY4JpwFPDYIAAAW1gsVFha4CxUeACYAHBUEGSUABhkYCWRpcmVjdGlvbhUAFggWOBY4JtQFPDYIAAAWigwVFhbsCxUeACYAHBUEGSUABhkYBXNjb3BlFQAWCBY4FjgmjAY8NggAABa+DBUWFqAMFR4AJgAcFQQZJQAGGRgIdHJpcGxlX3MVABYIFjgWOCbEBjw2CAAAFvIMFRYW1AwVHgAmABwVBBklAAYZGAh0cmlwbGVfcBUAFggWOBY4JvwGPDYIAAAWpg0VFhaIDRUeACYAHBUEGSUABhkYCHRyaXBsZV9vFQAWCBY4FjgmtAc8NggAABbaDRUWFrwNFR4AJgAcFQQZFQoZGAtuYW1lZF9ncmFwaBUAFggWdBZ0JuwHPDYAKAgAAAAAAAAAABgIAAAAAAAAAAAREQAAFq4OFRYW8A0VPgAW2AgWCCYIFtgIABksGB5wdXJyZGYuY29sdW1uYXIuc2NoZW1hLXZlcnNpb24YATEAGBVwdXJyZGYuY29sdW1uYXIudGFibGUYBXRlcm1zACm8HAAAHAAAHAAAHAAAHAAAHAAAHAAAHAAAHAAAHAAAHAAAAIsDAABQQVIx"
                }
            }),
        ),
        (
            "columnar_read_files_wrong_type_refused".into(),
            Expect::Refused,
            json!({"op": "columnar_read", "files": "AAAA"}),
        ),
        (
            "describe_subject_cbd".into(),
            Expect::Admitted,
            json!({
                "op": "describe",
                "subject": "http://e/a",
                "data": {"dialect": "turtle", "text": "@prefix ex: <http://e/> .\nex:a ex:p ex:b .\nex:a ex:q \"hello\" .\nex:c ex:p ex:d .\n"}
            }),
        ),
        (
            "describe_missing_subject_refused".into(),
            Expect::Refused,
            json!({
                "op": "describe",
                "data": {"dialect": "turtle", "text": "@prefix ex: <http://e/> .\nex:a ex:p ex:b .\n"}
            }),
        ),
        (
            "dataset_statistics_nquads".into(),
            Expect::Admitted,
            json!({
                "op": "dataset_statistics",
                "data": {
                    "dialect": "nquads",
                    "text": "<http://e/a> <http://e/p> <http://e/b> .\n<http://e/a> <http://e/q> \"x y\"@en <http://e/g> .\n<http://e/c> <http://e/p> \"1\"^^<http://www.w3.org/2001/XMLSchema#integer> <http://e/g> .\n"
                }
            }),
        ),
        (
            "dataset_statistics_missing_data_refused".into(),
            Expect::Refused,
            json!({"op": "dataset_statistics"}),
        ),
        (
            "sssom_parse_tsv".into(),
            Expect::Admitted,
            json!({
                "op": "sssom_parse",
                "rdf": true,
                "text": "#curie_map:\n#  ex: http://e/\n#  skos: http://www.w3.org/2004/02/skos/core#\n#mapping_set_id: http://e/set\n#license: http://e/license\nsubject_id\tpredicate_id\tobject_id\tmapping_justification\nex:a\tskos:exactMatch\tex:b\tsemapv:ManualMappingCuration\n"
            }),
        ),
        (
            "sssom_parse_missing_text_refused".into(),
            Expect::Refused,
            json!({"op": "sssom_parse"}),
        ),
        (
            "sssom_serialize_mapping_set".into(),
            Expect::Admitted,
            json!({
                "op": "sssom_serialize",
                "mappings": [{
                    "mapping_justification": "semapv:ManualMappingCuration",
                    "object_id": "ex:b",
                    "object_label": "Beta",
                    "predicate_id": "skos:exactMatch",
                    "subject_id": "ex:a",
                    "subject_label": "Alpha"
                }],
                "meta": {
                    "curie_map": {"ex": "http://e/", "skos": "http://www.w3.org/2004/02/skos/core#"},
                    "license": "http://e/license",
                    "mapping_set_id": "http://e/set"
                }
            }),
        ),
        (
            "sssom_serialize_missing_subject_refused".into(),
            Expect::Refused,
            json!({
                "op": "sssom_serialize",
                "mappings": [{
                    "mapping_justification": "semapv:ManualMappingCuration",
                    "object_id": "ex:b",
                    "predicate_id": "skos:exactMatch"
                }]
            }),
        ),
        (
            "imports_closure_supplied_documents".into(),
            Expect::Admitted,
            json!({
                "op": "imports_closure",
                "data": {"dialect": "turtle", "text": "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<http://e/root> owl:imports <http://e/a> .\n"},
                "documents": {
                    "http://e/a": {"dialect": "turtle", "text": "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<http://e/a> owl:imports <http://e/b> .\n"}
                }
            }),
        ),
        (
            "imports_closure_fetch_refused".into(),
            Expect::Refused,
            json!({
                "op": "imports_closure",
                "data": {"dialect": "turtle", "text": "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<http://e/root> owl:imports <http://e/a> .\n"},
                "fetch": true
            }),
        ),
        (
            "iri_parse".into(),
            Expect::Admitted,
            json!({"op": "iri", "action": "parse", "inputs": ["http://u@example.org:8080/a/b?q=1#frag", "no scheme here"]}),
        ),
        (
            "iri_unknown_action_refused".into(),
            Expect::Refused,
            json!({"op": "iri", "action": "frobnicate", "inputs": ["x"]}),
        ),
        (
            "datalog_evidence_closure".into(),
            Expect::Admitted,
            json!({"op": "datalog_evidence", "facts": datalog_facts, "rules": datalog_rules}),
        ),
        (
            "datalog_evidence_unknown_completeness_refused".into(),
            Expect::Refused,
            json!({
                "op": "datalog_evidence",
                "completeness": "bogus",
                "facts": [],
                "rules": [{"body": [["?x", "http://e/p", "?y"]], "head": ["?x", "http://e/t", "?y"]}]
            }),
        ),
        (
            "datalog_check_goal".into(),
            Expect::Admitted,
            json!({
                "op": "datalog_check",
                "facts": datalog_facts,
                "goal": ["http://e/n0", "http://e/t", "?z"],
                "rules": datalog_rules
            }),
        ),
        (
            "datalog_check_missing_goal_refused".into(),
            Expect::Refused,
            json!({
                "op": "datalog_check",
                "facts": [],
                "rules": [{"body": [["?x", "http://e/p", "?y"]], "head": ["?x", "http://e/t", "?y"]}]
            }),
        ),
        (
            "datalog_strata_negation".into(),
            Expect::Admitted,
            json!({
                "op": "datalog_strata",
                "rules": [
                    {"body": [["?x", "http://e/p", "?y"], {"not": ["?x", "http://e/t", "?y"]}], "head": ["?x", "http://e/q", "?y"]},
                    {"body": [["?x", "http://e/p", "?y"]], "head": ["?x", "http://e/t", "?y"]}
                ]
            }),
        ),
        (
            "datalog_strata_negation_cycle_refused".into(),
            Expect::Refused,
            json!({
                "op": "datalog_strata",
                "rules": [
                    {"body": [["?x", "http://e/p", "?y"], {"not": ["?x", "http://e/t", "?y"]}], "head": ["?x", "http://e/q", "?y"]},
                    {"body": [["?x", "http://e/p", "?y"], {"not": ["?x", "http://e/q", "?y"]}], "head": ["?x", "http://e/t", "?y"]}
                ]
            }),
        ),
        (
            "n3_prove_socrates".into(),
            Expect::Admitted,
            json!({
                "op": "n3_prove",
                "text": "@prefix : <http://example.org/p01/> .\n@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n:Socrates a :Human .\n:Human rdfs:subClassOf :Mortal .\n{ ?s a ?a . ?a rdfs:subClassOf ?b } => { ?s a ?b } .\n"
            }),
        ),
        (
            "n3_prove_fuse_refused".into(),
            Expect::Refused,
            json!({
                "op": "n3_prove",
                "text": "@prefix : <http://example.org/n3-fuse/> .\n:alice :parent :bob .\n:bob :parent :carol .\n{ ?a :parent ?b . ?b :parent ?c } => { ?a :invalidJoin true } .\n{ ?q :invalidJoin true } => false .\n"
            }),
        ),
        (
            "n3_check_source_fact".into(),
            Expect::Admitted,
            json!({
                "op": "n3_check",
                "proof": "@prefix : <http://example.org/p01/> .\n@prefix pe: <https://eyereasoner.github.io/pe#> .\n\n:s :p :o .\n\n{ :s :p :o }\n  pe:fact \"source.n3\" .\n",
                "source": "@prefix : <http://example.org/p01/> .\n:s :p :o .\n"
            }),
        ),
        (
            "n3_check_forged_proof_refused".into(),
            Expect::Refused,
            json!({
                "op": "n3_check",
                "proof": "@prefix : <http://example.org/p01/> .\n@prefix pe: <https://eyereasoner.github.io/pe#> .\n\n:s :t :evil .\n\n{ :s :t :evil } pe:rule 1 ; pe:uses { :s :p :o } .\n",
                "source": "@prefix : <http://example.org/p01/> .\n:s :p :o .\n{ ?a :p ?b } => { ?a :t ?x } .\n"
            }),
        ),
        (
            "entail_report_owl_rl".into(),
            Expect::Admitted,
            json!({"op": "entail_report", "data": entail_data, "regime": "owl-rl"}),
        ),
        (
            "entail_report_inconsistent_refused".into(),
            Expect::Refused,
            json!({
                "op": "entail_report",
                "regime": "owl-rl",
                "data": {
                    "dialect": "turtle",
                    "text": "@prefix ex: <https://e/> . @prefix owl: <http://www.w3.org/2002/07/owl#> . @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . ex:A a owl:Class . ex:B a owl:Class . ex:A owl:disjointWith ex:B . ex:a a ex:A . ex:a a ex:B ."
                }
            }),
        ),
        (
            "reason_check_consistency".into(),
            Expect::Admitted,
            json!({
                "op": "reason_check",
                "service": "consistency",
                "data": {
                    "dialect": "turtle",
                    "text": "@prefix ex: <https://e/> . @prefix owl: <http://www.w3.org/2002/07/owl#> . @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . ex:Cat a owl:Class . ex:Animal a owl:Class . ex:Cat rdfs:subClassOf ex:Animal . ex:tom a owl:NamedIndividual , ex:Cat ."
                }
            }),
        ),
        (
            "reason_check_unsatisfiable_refused".into(),
            Expect::Refused,
            json!({
                "op": "reason_check",
                "service": "classify",
                "data": {
                    "dialect": "turtle",
                    "text": "@prefix ex: <https://e/> . @prefix owl: <http://www.w3.org/2002/07/owl#> . @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . ex:A a owl:Class . ex:B a owl:Class . ex:A owl:disjointWith ex:B . ex:a a ex:A , ex:B ."
                }
            }),
        ),
        (
            "entail_explain_derived".into(),
            Expect::Admitted,
            json!({
                "op": "entail_explain",
                "data": entail_data,
                "regime": "owl-rl",
                "subject": "https://e/tom",
                "predicate": "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
                "object": "https://e/Animal"
            }),
        ),
        (
            "entail_explain_not_derived_refused".into(),
            Expect::Refused,
            json!({
                "op": "entail_explain",
                "data": entail_data,
                "regime": "owl-rl",
                "subject": "https://e/tom",
                "predicate": "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
                "object": "https://e/Fish"
            }),
        ),
        (
            "entail_explain_existential_refused".into(),
            Expect::Refused,
            json!({
                "op": "entail_explain",
                "data": entail_data,
                "regime": "rdfs",
                "subject": "https://e/Fish",
                "predicate": "http://www.w3.org/2000/01/rdf-schema#subClassOf",
                "object": "https://e/Cat"
            }),
        ),
        (
            "shapes_lint_clean".into(),
            Expect::Admitted,
            json!({
                "op": "shapes_lint",
                "shapes": "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\nex:S a sh:NodeShape ; sh:targetClass ex:Person ;\nsh:property [ sh:path ex:name ; sh:minCount 1 ] ."
            }),
        ),
        (
            "shapes_lint_malformed_refused".into(),
            Expect::Refused,
            json!({"op": "shapes_lint", "shapes": "<http://example.org/s <http://example.org/p> <http://example.org/o> ."}),
        ),
        (
            "shapes_profile_law_identity".into(),
            Expect::Admitted,
            json!({"op": "shapes_profile", "profile": "shacl-ed-2026-11-26"}),
        ),
        (
            "shapes_profile_unknown_profile_refused".into(),
            Expect::Refused,
            json!({"op": "shapes_profile", "profile": "shacl-ed-1999-01-01"}),
        ),
        (
            "shapes_rules_triple_rule".into(),
            Expect::Admitted,
            json!({
                "op": "shapes_rules",
                "data": {
                    "dialect": "ntriples",
                    "text": "<http://example.org/alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Person> .\n"
                },
                "shapes": "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\nex:S a sh:NodeShape ; sh:targetClass ex:Person ;\n    sh:rule [ a sh:TripleRule ; sh:subject sh:this ;\n              sh:predicate ex:kind ; sh:object ex:Human ] ."
            }),
        ),
        (
            "shapes_rules_malformed_shapes_refused".into(),
            Expect::Refused,
            json!({
                "op": "shapes_rules",
                "data": {
                    "dialect": "ntriples",
                    "text": "<http://example.org/alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Person> .\n"
                },
                "shapes": "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\nex:S a sh:NodeShape ; sh:rule [ a sh:TripleRule ; sh:subject"
            }),
        ),
        (
            "shapes_compile_person".into(),
            Expect::Admitted,
            json!({
                "op": "shapes_compile",
                "prefixes": compile_prefixes,
                "primary_prefix": "ex",
                "shapes": compiled_shapes
            }),
        ),
        (
            "shapes_compile_undeclared_prefix_refused".into(),
            Expect::Refused,
            json!({
                "op": "shapes_compile",
                "prefixes": compile_prefixes,
                "primary_prefix": "nope",
                "shapes": compiled_shapes
            }),
        ),
        (
            "shapes_compile_malformed_shapes_refused".into(),
            Expect::Refused,
            json!({
                "op": "shapes_compile",
                "prefixes": compile_prefixes,
                "primary_prefix": "ex",
                "shapes": "this is not turtle {{{"
            }),
        ),
        (
            "shapes_compile_undeclared_target_refused".into(),
            Expect::Refused,
            json!({
                "op": "shapes_compile",
                "prefixes": compile_prefixes,
                "primary_prefix": "ex",
                "shapes": "@prefix ex: <http://example.org/> .\n@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix und: <https://undeclared.example/> .\nex:BadShape a sh:NodeShape ;\n  sh:targetClass und:Person ;\n  sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n"
            }),
        ),
        (
            "shapes_emit_typescript".into(),
            Expect::Admitted,
            json!({
                "op": "shapes_emit",
                "docstring": "People schema generated through graphlaw.",
                "format": "typescript",
                "name": "people",
                "prefixes": compile_prefixes,
                "primary_prefix": "ex",
                "shapes": compiled_shapes
            }),
        ),
        (
            "shapes_emit_bad_name_refused".into(),
            Expect::Refused,
            json!({
                "op": "shapes_emit",
                "docstring": "People schema generated through graphlaw.",
                "format": "typescript",
                "name": "Not A Valid NPM Name!",
                "prefixes": compile_prefixes,
                "primary_prefix": "ex",
                "shapes": compiled_shapes
            }),
        ),
        (
            "shapes_import_json_schema".into(),
            Expect::Admitted,
            json!({
                "op": "shapes_import",
                "format": "json_schema",
                "prefixes": compile_prefixes,
                "primary_prefix": "ex",
                "schema": "{\"$defs\":{\"ex:Person\":{\"properties\":{\"ex:name\":{\"type\":\"string\"}},\"type\":\"object\"}}}"
            }),
        ),
        (
            "shapes_import_malformed_refused".into(),
            Expect::Refused,
            json!({
                "op": "shapes_import",
                "format": "json_schema",
                "prefixes": compile_prefixes,
                "primary_prefix": "ex",
                "schema": "{not json"
            }),
        ),
        (
            "sparql_update_insert_data".into(),
            Expect::Admitted,
            json!({
                "op": "sparql_update",
                "data": sparql_update_data,
                "update": "INSERT DATA { <https://e/s> <https://e/p> \"3\" }"
            }),
        ),
        (
            "sparql_update_load_refused".into(),
            Expect::Refused,
            json!({
                "op": "sparql_update",
                "data": sparql_update_data,
                "update": "LOAD <http://example.invalid/g>"
            }),
        ),
        (
            "sparql_update_service_refused".into(),
            Expect::Refused,
            json!({
                "op": "sparql_update",
                "data": sparql_update_data,
                "update": "INSERT { ?s <https://e/q> ?o } WHERE { SERVICE <http://example.invalid/sparql> { ?s ?p ?o } }"
            }),
        ),
    ]
}

// ---- deterministic SHA-512 keys and signed leases (attest::from_seed) ------

fn issuer_key() -> graphlaw::attest::SigningKey {
    graphlaw::attest::SigningKey::from_seed([3; 32])
}

fn other_key() -> graphlaw::attest::SigningKey {
    graphlaw::attest::SigningKey::from_seed([4; 32])
}

fn signed_lease_json(key: &graphlaw::attest::SigningKey, expires: u64) -> Value {
    use graphlaw::law::{Ceiling, Lease};
    let signed = graphlaw::attest::sign_lease(
        key,
        Lease {
            id: "L1".into(),
            holder: "h".into(),
            ceiling: Ceiling::Construct,
            scope: vec!["derive:rdfs".into()],
            expires_unix: expires,
            issued_unix: 0,
        },
    );
    json!({
        "lease": {"id": "L1", "holder": "h", "ceiling": "construct", "scope": ["derive:rdfs"],
                  "expires_unix": expires, "issued_unix": 0},
        "attestation": {"key_id": signed.attestation.key_id,
                        "payload_sha512": signed.attestation.payload_sha512,
                        "signature": signed.attestation.signature},
    })
}

fn signed_req(key: &graphlaw::attest::SigningKey, expires: u64, now: u64) -> Value {
    json!({"op": "law",
        "data": {"text": "<urn:a:C> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <urn:a:D> .\n<urn:a:x> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:a:C> .\n", "dialect": "ntriples"},
        "signed_lease": signed_lease_json(key, expires),
        "trusted_keys": [issuer_key().verifying_key().to_hex()],
        "now_unix": now,
        "steps": [{"step": "rdfs"}]})
}

fn unsigned_lease_req() -> Value {
    json!({"op": "law",
        "data": {"text": "<urn:a:C> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <urn:a:D> .\n<urn:a:x> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:a:C> .\n", "dialect": "ntriples"},
        "lease": {"id": "L1", "holder": "h", "ceiling": "construct", "scope": ["derive:rdfs"], "expires_unix": 100, "issued_unix": 0},
        "now_unix": 50,
        "steps": [{"step": "rdfs"}]})
}

// ---------------------------------------------------------------------------
// enumeration + refusal-code coverage courts (no artifact needed)
// ---------------------------------------------------------------------------

/// Refusal codes the differential does not witness, each with the reason.
/// Adding a code to the registry without a case or an entry here fails.
const UNWITNESSED: &[(&str, &str)] = &[
    (
        "Refused",
        "generic engine-refusal wrapper; kind-specific codes are the witnessed forms",
    ),
    (
        "ResourceLimit",
        "needs multi-MiB payloads; covered by wasm_abi resource-limit courts",
    ),
    (
        "ReceiptRefused",
        "needs a signed-receipt chain mutation; covered by wasm_abi f_wasm_require_signed_receipt_step",
    ),
    (
        "DuckDb",
        "op `duckdb` is unadvertised from capabilities.ops; covered by the SQL-in-RDF courts",
    ),
    (
        "REASONER-UNDECIDED",
        "fallback in entail_fail when EntailError::Decision carries an already-decided certificate; undecided certificates map to ResourceLimit via budget_fail",
    ),
    (
        "EXPLAIN-BACKWARD-DISAGREEMENT",
        "defensive cross-check mismatch when backward SLG resolution finds no proof for a forward-chased goal; unreachable on a sound reasoner run",
    ),
    (
        "EXPLAIN-UNCHECKED",
        "defensive proof-checker mismatch when a ChaseProof fails re-derivation or goal equality; unreachable unless the proof arena is internally corrupted",
    ),
];

fn op_of(req: &Value) -> String {
    req["op"]
        .as_str()
        .expect("differential request missing string `op`")
        .to_string()
}

#[test]
fn case_ops_equal_registry_op_names() {
    let used: std::collections::BTreeSet<String> =
        cases().iter().map(|(_, _, r)| op_of(r)).collect();
    let all: std::collections::BTreeSet<String> = graphlaw::registry::op_names()
        .iter()
        .map(|s| s.to_string())
        .collect();
    let missing: Vec<_> = all.difference(&used).collect();
    let extra: Vec<_> = used.difference(&all).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "differential cases must cover exactly the registry ops; missing: {missing:?}; unknown: {extra:?}"
    );
}

#[test]
fn every_case_has_an_admitted_and_refused_witness_per_refusable_op() {
    // every op that has a refused case also has an admitted one
    for (_, e, r) in cases().iter().filter(|(_, e, _)| *e == Expect::Refused) {
        let op = op_of(r);
        assert!(
            cases()
                .iter()
                .any(|(_, e2, r2)| *e2 == Expect::Admitted && op_of(r2) == op),
            "op {op} ({e:?}) has a refused case but no admitted case"
        );
    }
}

#[test]
fn refusal_codes_are_witnessed_or_explicitly_unwitnessed() {
    // witnesses come from real native responses, not from case names
    let mut witnessed = std::collections::BTreeSet::new();
    for (name, e, req) in cases() {
        if e != Expect::Refused {
            continue;
        }
        let v: Value = serde_json::from_slice(&common::native_bytes(&req)).expect("native JSON");
        assert_eq!(
            v["ok"],
            json!(false),
            "{name}: declared Refused but admitted: {v}"
        );
        if let Some(c) = v["error"]["details"]["code"].as_str() {
            witnessed.insert(c.to_string());
        }
    }
    let mut uncovered = Vec::new();
    for row in graphlaw::registry::REFUSAL_CODES {
        let listed = UNWITNESSED.iter().any(|(c, _)| *c == row.code);
        let seen = witnessed.contains(row.code);
        assert!(
            !(listed && seen),
            "{} is witnessed; remove it from UNWITNESSED",
            row.code
        );
        if !listed && !seen {
            uncovered.push(row.code);
        }
    }
    assert!(
        uncovered.is_empty(),
        "refusal codes with no case and no UNWITNESSED entry: {uncovered:?} (witnessed: {witnessed:?})"
    );
    for (c, reason) in UNWITNESSED {
        assert!(!reason.is_empty(), "{c}: empty reason");
        assert!(
            graphlaw::registry::REFUSAL_CODES
                .iter()
                .any(|r| r.code == *c),
            "UNWITNESSED lists unknown code {c}"
        );
    }
}

// ---------------------------------------------------------------------------
// the court
// ---------------------------------------------------------------------------

#[test]
fn all_canonical_inputs_are_byte_identical_native_vs_wasm() {
    let cs = cases();
    if let Err(r) = wasm_artifact() {
        panic!("wasm_native_differential: {r}");
    }
    let mut refused_count = 0usize;
    for (index, (name, expect, req)) in cs.iter().enumerate() {
        match expect {
            Expect::Refused => {
                diff_refused(name, index, req);
                refused_count += 1;
            }
            Expect::Admitted => {
                diff_ok(name, index, req);
            }
        }
    }
    println!(
        "wasm_native_differential: {} cases, byte-identical ({} admitted, {} refused)",
        cs.len(),
        cs.len() - refused_count,
        refused_count
    );
    assert!(
        cs.len() >= 30,
        "court must run >= 30 canonical inputs, ran {}",
        cs.len()
    );
}

/// Non-vacuity: the byte-identity gate must be able to fail. Corrupt one byte
/// of a wasm response's receipt digest and assert `check_byte_identity` trips
/// with `Err(Divergence { first_diff: Some(_), .. })`.
#[test]
fn corrupting_one_receipt_digest_byte_breaks_byte_identity() {
    if let Err(r) = wasm_artifact() {
        panic!("wasm_native_differential: {r}");
    }
    let req = law(
        json!({"text": "<urn:a:C> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <urn:a:D> .\n<urn:a:x> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:a:C> .\n", "dialect": "ntriples"}),
        json!([{"step": "rdfs"}]),
    );
    // sanity: the uncorrupted pair passes check_byte_identity (this is the gate under test)
    let native = common::native_bytes(&req);
    let wasm = common::wasm_bytes(&req);
    assert!(
        check_byte_identity(
            "corrupting_one_receipt_digest_byte_breaks_byte_identity",
            0,
            &req,
            &native,
            &wasm,
        )
        .is_ok(),
        "uncorrupted pair must pass check_byte_identity"
    );

    // corrupt one hex char of a sha512 digest inside the wasm response
    let hay = String::from_utf8_lossy(&wasm).into_owned();
    let marker = "sha512:";
    let pos = hay.find(marker).expect("response carries a sha512 digest");
    let mut corrupt = wasm.clone();
    let corrupt_at = pos + marker.len();
    let flip = |b: &mut u8| {
        *b = if *b == b'0' { b'1' } else { b'0' };
    };
    flip(&mut corrupt[corrupt_at]);
    let err = check_byte_identity(
        "corrupting_one_receipt_digest_byte_breaks_byte_identity",
        0,
        &req,
        &native,
        &corrupt,
    );
    assert!(
        matches!(err, Err(Divergence { first_diff: Some(_), .. })),
        "corrupting a digest byte must trip check_byte_identity with first_diff: Some(_), got {err:?}"
    );
}
