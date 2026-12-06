//! Court: blank-node guard ordering and refuse-hook precedence in `HookPack::materialize`.
//! Calls run on a worker thread joined on an `Instant` deadline (no sleeps).

use serde_json::{Value, json};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const DEADLINE: Duration = Duration::from_secs(10);
const HANDLER: &str = "http://seanchatmangpt.github.io/graphlaw/handler#sparql-construct";

fn call(req: Value) -> Value {
    let bytes = serde_json::to_vec(&req).expect("request serializes");
    let (tx, rx) = mpsc::channel();
    let t0 = Instant::now();
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let _ = tx.send(graphlaw::abi::call(&bytes));
        })
        .expect("spawn");
    let out = rx.recv_timeout(DEADLINE).unwrap_or_else(|e| {
        panic!(
            "hooks call exceeded {DEADLINE:?} (t={:?}): {e}",
            t0.elapsed()
        )
    });
    serde_json::from_slice(&out).expect("response is JSON")
}

fn pack(effect: &str) -> String {
    format!(
        "@prefix kh: <{}> . @prefix ex: <https://e/> .\n\
         ex:h a kh:Hook ; kh:kind \"sparql\" ; kh:effect \"{effect}\" ; kh:reason \"fuse blown\" ;\n\
           kh:action ex:a ; kh:query \"SELECT ?x WHERE {{ ?x a <https://e/A> }}\" .\n\
         ex:a a kh:Action ; kh:handler <{HANDLER}> ;\n\
           kh:query \"CONSTRUCT {{ ?x a <https://e/B> }} WHERE {{ ?x a <https://e/A> }}\" .\n",
        graphlaw::hooks::KH
    )
}

fn run(data: &str, effect: &str) -> Value {
    call(json!({
        "op": "hooks",
        "data": {"dialect": "turtle", "text": data},
        "pack": {"dialect": "turtle", "text": pack(effect)}
    }))
}

fn msg(v: &Value) -> String {
    v["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[test]
fn refuse_hook_with_blank_trigger_yields_hook_refused() {
    let v = run("@prefix : <https://e/> .\n_:b a :A .\n", "refuse");
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(msg(&v).contains("hook-refused"), "{v}");
    assert!(msg(&v).contains("fuse blown"), "{v}");
    assert!(
        !msg(&v).contains("blank node"),
        "guard must not mask the fuse: {v}"
    );
}

#[test]
fn blank_guard_precedes_firing_accounting() {
    let v = run("@prefix : <https://e/> .\n_:b a :A .\n", "emit-delta");
    assert_eq!(v["ok"], json!(false), "{v}");
    assert!(msg(&v).contains("blank node"), "{v}");
    assert!(!msg(&v).contains("hook_work_quads"), "{v}");
    assert!(!msg(&v).contains("firings"), "{v}");
}

#[test]
fn iri_only_data_unchanged() {
    let v = run(
        "@prefix : <https://e/> .\n:a a :A .\n:c a :A .\n",
        "emit-delta",
    );
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["firings"].as_array().map(Vec::len), Some(2), "{v}");
}
