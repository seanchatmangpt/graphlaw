//! Host liveness court: ABI ops n3 / shacl / hooks / entail / datalog each
//! answer {valid, malformed, budget-exceeding} input within a hard deadline
//! with a correct `ok` or a typed refusal. The call runs on a worker thread;
//! the caller joins on a deadline (`recv_timeout`, no sleeps).

use serde_json::{Value, json};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Default 5s; `GRAPHLAW_COURT_DEADLINE_MS` overrides it for measurement runs.
fn deadline_or(default: Duration) -> Duration {
    std::env::var("GRAPHLAW_COURT_DEADLINE_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map_or(default, Duration::from_millis)
}

fn timed(req: Value) -> (Value, u128) {
    timed_with(req, Duration::from_secs(5))
}

fn timed_with(req: Value, default_deadline: Duration) -> (Value, u128) {
    let bytes = serde_json::to_vec(&req).expect("request serializes");
    let op = req["op"].clone();
    let (tx, rx) = mpsc::channel();
    let t0 = Instant::now();
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let _ = tx.send(graphlaw::abi::call(&bytes));
        })
        .expect("spawn");
    let deadline = deadline_or(default_deadline);
    let out = rx.recv_timeout(deadline).unwrap_or_else(|e| {
        println!("op {op}: TIMEOUT after {}ms", t0.elapsed().as_millis());
        panic!("op {op} exceeded {deadline:?}: {e}")
    });
    let ms = t0.elapsed().as_millis();
    let v: Value = serde_json::from_slice(&out).expect("response is JSON");
    println!(
        "op {op}: {ms}ms outcome={} details={}",
        if v["ok"] == json!(true) {
            "ok".to_string()
        } else {
            format!("refused {}", v["error"]["kind"])
        },
        v["error"]["details"]
    );
    (v, ms)
}

fn expect_ok(label: &str, req: Value) {
    let (v, ms) = timed(req);
    println!("{label}: ok={} {ms}ms", v["ok"]);
    assert_eq!(v["ok"], json!(true), "{label}: {v}");
}

/// Refusal pinned to an exact kind; returns the response for further checks.
fn expect_kind(label: &str, req: Value, kind: &str) -> Value {
    let (v, ms) = timed(req);
    println!("{label}: kind={} {ms}ms", v["error"]["kind"]);
    assert_eq!(v["ok"], json!(false), "{label}: {v}");
    assert_eq!(v["error"]["kind"], json!(kind), "{label}: {v}");
    v
}

fn ttl(text: &str) -> Value {
    json!({"dialect": "turtle", "text": text})
}

const PFX: &str = "@prefix : <https://e/> .\n@prefix sh: <http://www.w3.org/ns/shacl#> .\n";

#[test]
fn n3_valid_malformed_budget() {
    expect_ok(
        "n3/valid",
        json!({"op":"n3","text":"@prefix : <https://e/> .\n:a :p :b .\n{ ?x :p ?y } => { ?y :q ?x } .\n"}),
    );
    expect_kind(
        "n3/malformed",
        json!({"op":"n3","text":"{ ?x :p => ."}),
        "EngineRejected",
    );
    // Measured: `{?x a N} => {?x next _:n. _:n a N}` is stopped by the n3_iterations
    // cap (N3_MAX_ITERATIONS = 4_000) at ~1.1ms/iteration on a debug build (~4.5s total);
    // release is ~10x faster. Step cost is not metered on this path, so the lawful bound
    // is the typed ResourceLimit within a build-profile deadline (no sleeps).
    let budget_deadline = Duration::from_secs(if cfg!(debug_assertions) { 15 } else { 5 });
    let (v, _ms) = timed_with(
        json!({"op":"n3","text":"@prefix : <https://e/> .\n:a a :N .\n{ ?x a :N } => { ?x :next _:n . _:n a :N } .\n"}),
        budget_deadline,
    );
    assert_eq!(v["ok"], json!(false), "n3/budget: {v}");
    let d = &v["error"]["details"];
    assert_eq!(d["limit"], json!("n3_iterations"), "n3/budget: {v}");
    assert_eq!(d["max"], json!(4000), "n3/budget: {v}");
    assert_eq!(d["observed"], json!(4000), "n3/budget: {v}");
}

#[test]
fn shacl_valid_malformed_budget() {
    let shapes = format!(
        "{PFX}:S a sh:NodeShape ; sh:targetClass :C ; sh:property [ sh:path :p ; sh:minCount 1 ] .\n"
    );
    expect_ok(
        "shacl/valid",
        json!({"op":"shacl","data":ttl(&format!("{PFX}:a a :C ; :p 1 .\n")),"shapes":shapes}),
    );
    expect_kind(
        "shacl/malformed",
        json!({"op":"shacl","data":ttl(&format!("{PFX}:a a :C .\n")),"shapes":"@prefix sh: <"}),
        "EngineRejected",
    );
    let mut big = String::from(PFX);
    for i in 0..3000 {
        big.push_str(&format!(
            ":S{i} a sh:NodeShape ; sh:targetClass :C ; sh:node :S{} .\n",
            i + 1
        ));
    }
    let v = expect_kind(
        "shacl/budget",
        json!({"op":"shacl","data":ttl(&format!("{PFX}:a a :C .\n")),"shapes":big}),
        "ResourceLimit",
    );
    assert_eq!(
        v["error"]["details"]["limit"],
        json!("shacl_validation_bytes"),
        "shacl/budget: {v}"
    );
}

fn hook_pack(trigger: &str, construct: &str) -> String {
    format!(
        "@prefix kh: <{}> . @prefix ex: <https://e/> .\n\
         ex:h a kh:Hook ; kh:kind \"sparql\" ; kh:effect \"emit-delta\" ; kh:action ex:a ; kh:query \"{trigger}\" .\n\
         ex:a a kh:Action ; kh:handler <http://seanchatmangpt.github.io/graphlaw/handler#sparql-construct> ; kh:query \"{construct}\" .\n",
        graphlaw::hooks::KH
    )
}

#[test]
fn hooks_valid_malformed_budget() {
    let data = ttl("@prefix : <https://e/> .\n:a a :A .\n");
    let good = hook_pack(
        "SELECT ?x WHERE { ?x a <https://e/A> }",
        "CONSTRUCT { ?x a <https://e/B> } WHERE { ?x a <https://e/A> }",
    );
    expect_ok(
        "hooks/valid",
        json!({"op":"hooks","data":data,"pack":ttl(&good)}),
    );
    let bad = hook_pack(
        "SELEKT nope",
        "CONSTRUCT { ?x a <https://e/B> } WHERE { ?x a <https://e/A> }",
    );
    expect_kind(
        "hooks/malformed",
        json!({"op":"hooks","data":data,"pack":ttl(&bad)}),
        "EngineRejected",
    );
    let grow = hook_pack(
        "SELECT ?x WHERE { ?x a <https://e/A> }",
        "CONSTRUCT { [] a <https://e/A> } WHERE { ?x a <https://e/A> }",
    );
    // Self-feeding blank-node pack: refused typed (not a hang) at the first
    // blank-node binding (src/hooks.rs). This is NOT a hooks_max_* limit.
    let v = expect_kind(
        "hooks/budget",
        json!({"op":"hooks","data":data,"pack":ttl(&grow)}),
        "Unsupported",
    );
    let msg = v["error"]["message"]
        .as_str()
        .expect("refusal carries a message");
    assert!(msg.contains("blank node"), "hooks/budget: {v}");
}

/// IRI-only self-feeding pack: each round the trigger sees exactly one new
/// `next` edge and the CONSTRUCT mints a longer IRI, so the pack never reaches
/// a fixpoint and is stopped by `MAX_ROUNDS` (src/hooks.rs), a typed refusal.
#[test]
fn hooks_iri_only_self_feeding_hits_round_limit() {
    let data = ttl("@prefix : <https://e/> .\n:a :next :b .\n");
    let pack = hook_pack(
        "SELECT ?x ?y WHERE { ?x <https://e/next> ?y }",
        "CONSTRUCT { ?y <https://e/next> ?z } WHERE { BIND(IRI(CONCAT(STR(?y), \\\"x\\\")) AS ?z) }",
    );
    let v = expect_kind(
        "hooks/rounds",
        json!({"op":"hooks","data":data,"pack":ttl(&pack)}),
        "Unsupported",
    );
    let want = format!(
        "hook pack did not reach a fixpoint in {} rounds",
        graphlaw::hooks::MAX_ROUNDS
    );
    assert_eq!(v["error"]["message"], json!(want), "hooks/rounds: {v}");
}

#[test]
fn entail_valid_malformed_budget() {
    let pre = "@prefix : <https://e/> .\n@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n";
    let data = ttl(&format!("{pre}:A rdfs:subClassOf :B .\n:x a :A .\n"));
    expect_ok(
        "entail/valid",
        json!({"op":"entail","regime":"rdfs","data":data}),
    );
    let m = expect_kind(
        "entail/malformed",
        json!({"op":"entail","regime":"bogus","data":data}),
        "Unsupported",
    );
    let msg = m["error"]["message"]
        .as_str()
        .expect("refusal carries a message");
    assert!(msg.contains("unknown regime"), "entail/malformed: {m}");
    let mut big = String::from(pre);
    for i in 0..3000 {
        big.push_str(&format!(":C{i} rdfs:subClassOf :C{} .\n", i + 1));
    }
    let v = expect_kind(
        "entail/budget",
        json!({"op":"entail","regime":"rdfs","data":ttl(&big)}),
        "ResourceLimit",
    );
    let d = &v["error"]["details"];
    assert_eq!(
        d["limit"],
        json!("entail_closure_estimate"),
        "entail/budget: {v}"
    );
    assert_eq!(d["max"], json!(200000), "entail/budget: {v}");
    assert_eq!(d["observed"], json!(200001), "entail/budget: {v}");
}

#[test]
fn datalog_valid_malformed_budget() {
    let tc = json!([
        {"head":["?x","https://e/r","?y"],"body":[["?x","https://e/e","?y"]]},
        {"head":["?x","https://e/r","?z"],"body":[["?x","https://e/r","?y"],["?y","https://e/e","?z"]]}
    ]);
    expect_ok(
        "datalog/valid",
        json!({"op":"datalog","rules":tc,"facts":[["https://e/a","https://e/e","https://e/b"]]}),
    );
    let v = expect_kind(
        "datalog/malformed",
        json!({"op":"datalog","rules":[{"head":1}],"facts":[]}),
        "Unsupported",
    );
    assert_eq!(
        v["error"]["message"],
        json!("rule needs a `body` array"),
        "datalog/malformed: {v}"
    );
    let facts: Vec<Value> = (0..3000)
        .map(|i| {
            json!([
                format!("https://e/n{i}"),
                "https://e/e",
                format!("https://e/n{}", i + 1)
            ])
        })
        .collect();
    // Debug builds are ~10x slower than release; same build-profile deadline rule as n3/budget.
    let budget_deadline = Duration::from_secs(if cfg!(debug_assertions) { 15 } else { 5 });
    let (v, _ms) = timed_with(
        json!({"op":"datalog","rules":tc,"facts":facts}),
        budget_deadline,
    );
    assert_eq!(v["ok"], json!(false), "datalog/budget: {v}");
    let d = &v["error"]["details"];
    assert_eq!(
        d["limit"],
        json!("datalog_derived_facts"),
        "datalog/budget: {v}"
    );
    assert_eq!(d["max"], json!(200000), "datalog/budget: {v}");
}
