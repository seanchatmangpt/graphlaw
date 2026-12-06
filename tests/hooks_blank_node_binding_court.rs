//! Court: a hook trigger row that binds a blank node is refused typed
//! (`Unsupported`, "blank node") instead of stalling the engine's exponential
//! blank-node matching. The refusal fires on the BINDING, not on minting.
//! Each call runs on a worker thread joined on an `Instant` deadline (no sleeps).

use serde_json::{Value, json};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const DEADLINE: Duration = Duration::from_secs(10);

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

fn ttl(text: &str) -> Value {
    json!({"dialect": "turtle", "text": text})
}

fn hook_pack(trigger: &str, construct: &str) -> String {
    format!(
        "@prefix kh: <{}> . @prefix ex: <https://e/> .\n\
         ex:h a kh:Hook ; kh:kind \"sparql\" ; kh:effect \"emit-delta\" ; kh:action ex:a ; kh:query \"{trigger}\" .\n\
         ex:a a kh:Action ; kh:handler <http://seanchatmangpt.github.io/graphlaw/handler#sparql-construct> ; kh:query \"{construct}\" .\n",
        graphlaw::hooks::KH
    )
}

fn run(data: &str, pack: &str) -> Value {
    call(json!({"op": "hooks", "data": ttl(data), "pack": ttl(pack)}))
}

fn assert_blank_refusal(label: &str, v: &Value) {
    assert_eq!(v["ok"], json!(false), "{label}: {v}");
    assert_eq!(v["error"]["kind"], json!("Unsupported"), "{label}: {v}");
    let msg = v["error"]["message"].as_str().unwrap_or_default();
    assert!(
        msg.contains("blank node"),
        "{label}: message lacks `blank node`: {v}"
    );
}

const TRIGGER: &str = "SELECT ?x WHERE { ?x a <https://e/A> }";
const ADD_B: &str = "CONSTRUCT { ?x a <https://e/B> } WHERE { ?x a <https://e/A> }";

#[test]
fn self_feeding_blank_pack_is_refused_typed_in_time() {
    let pack = hook_pack(
        TRIGGER,
        "CONSTRUCT { [] a <https://e/A> } WHERE { ?x a <https://e/A> }",
    );
    // The seed subject is an IRI: the first firing binds an IRI and mints a blank
    // node; the next round's trigger then binds that blank node and is refused.
    let v = run("@prefix : <https://e/> .\n:a a :A .\n", &pack);
    assert_blank_refusal("self-feeding", &v);
}

#[test]
fn iri_only_trigger_still_fires() {
    let v = run(
        "@prefix : <https://e/> .\n:a a :A .\n:c a :A .\n",
        &hook_pack(TRIGGER, ADD_B),
    );
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["firings"].as_array().map(Vec::len), Some(2), "{v}");
}

#[test]
fn blank_subject_selected_by_trigger_is_refused_identically() {
    // No minting in the action: the refusal is on the binding of `_:b`.
    let v = run(
        "@prefix : <https://e/> .\n_:b a :A .\n",
        &hook_pack(TRIGGER, ADD_B),
    );
    assert_blank_refusal("blank-selected", &v);
}

#[test]
fn unselected_blank_nodes_do_not_trigger_refusal() {
    let data = "@prefix : <https://e/> .\n:a a :A .\n_:z :p \"v\" .\n";
    let v = run(data, &hook_pack(TRIGGER, ADD_B));
    assert_eq!(v["ok"], json!(true), "{v}");
    assert_eq!(v["firings"].as_array().map(Vec::len), Some(1), "{v}");
}
