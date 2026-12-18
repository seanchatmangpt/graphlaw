//! Chicago-pure condensed court for `graphlaw::hooks` blank-node/refuse-guard
//! ordering, `graphlaw::wasm_host_source`, and the `purrdf-sparql-eval` 5.1.0
//! WASI host-source contract (replacing `hooks_blank_node_binding_court`,
//! `hooks_guard_court`, `wasm_host_source_court`, and `wasi_patch_guard`).
#![cfg(feature = "abi")]

use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[cfg(not(target_arch = "wasm32"))]
mod common;

const DEADLINE: Duration = Duration::from_secs(10);
const TRIGGER: &str = "SELECT ?x WHERE { ?x a <https://e/A> }";
const ADD_B: &str = "CONSTRUCT { ?x a <https://e/B> } WHERE { ?x a <https://e/A> }";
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

fn hook_pack(effect: &str, reason: Option<&str>, construct: &str) -> String {
    let reason_triple = reason
        .map(|r| format!("kh:reason \"{r}\" ; "))
        .unwrap_or_default();
    format!(
        "@prefix kh: <{}> . @prefix ex: <https://e/> .\n\
         ex:h a kh:Hook ; kh:kind \"sparql\" ; kh:effect \"{effect}\" ; {reason_triple}kh:action ex:a ; kh:query \"{TRIGGER}\" .\n\
         ex:a a kh:Action ; kh:handler <{HANDLER}> ; kh:query \"{construct}\" .\n",
        graphlaw::hooks::KH
    )
}

fn run_hooks(data: &str, pack: &str) -> Value {
    call(json!({
        "op": "hooks",
        "data": {"dialect": "turtle", "text": data},
        "pack": {"dialect": "turtle", "text": pack}
    }))
}

fn err_msg(v: &Value) -> &str {
    v["error"]["message"].as_str().unwrap_or_default()
}

fn assert_blank_refusal(label: &str, v: &Value) {
    assert_eq!(v["ok"], json!(false), "{label}: {v}");
    assert_eq!(v["error"]["kind"], json!("Unsupported"), "{label}: {v}");
    let msg = err_msg(v);
    assert!(
        msg.contains("blank node"),
        "{label}: lacks `blank node`: {v}"
    );
    assert!(!msg.contains("hook_work_quads"), "{label}: {v}");
    assert!(!msg.contains("firings"), "{label}: {v}");
}

#[test]
fn hooks_iri_only_and_unselected_blank_fire_normally() {
    let pack = hook_pack("emit-delta", None, ADD_B);

    let two = run_hooks("@prefix : <https://e/> .\n:a a :A .\n:c a :A .\n", &pack);
    assert_eq!(two["ok"], json!(true), "{two}");
    assert_eq!(two["firings"].as_array().map(Vec::len), Some(2), "{two}");

    let unselected = run_hooks(
        "@prefix : <https://e/> .\n:a a :A .\n_:z :p \"v\" .\n",
        &pack,
    );
    assert_eq!(unselected["ok"], json!(true), "{unselected}");
    assert_eq!(
        unselected["firings"].as_array().map(Vec::len),
        Some(1),
        "{unselected}"
    );
}

#[test]
fn hooks_blank_trigger_and_self_feeding_mint_refuse_typed() {
    let direct = run_hooks(
        "@prefix : <https://e/> .\n_:b a :A .\n",
        &hook_pack("emit-delta", None, ADD_B),
    );
    assert_blank_refusal("blank-selected", &direct);

    let self_feed = run_hooks(
        "@prefix : <https://e/> .\n:a a :A .\n",
        &hook_pack(
            "emit-delta",
            None,
            "CONSTRUCT { [] a <https://e/A> } WHERE { ?x a <https://e/A> }",
        ),
    );
    assert_blank_refusal("self-feeding", &self_feed);
}

#[test]
fn hooks_refuse_effect_precedes_blank_guard() {
    let data = "@prefix : <https://e/> .\n_:b a :A .\n";

    let refused = run_hooks(data, &hook_pack("refuse", Some("fuse blown"), ADD_B));
    assert_eq!(refused["ok"], json!(false), "{refused}");
    assert!(err_msg(&refused).contains("hook-refused"), "{refused}");
    assert!(err_msg(&refused).contains("fuse blown"), "{refused}");
    assert!(
        !err_msg(&refused).contains("blank node"),
        "guard must not mask refuse fuse: {refused}"
    );

    let delta = run_hooks(data, &hook_pack("emit-delta", Some("fuse blown"), ADD_B));
    assert_blank_refusal("emit-delta-on-blank", &delta);
}

#[test]
fn wasm_host_source_live_install_and_second_install_refusal() {
    use graphlaw::wasm_host_source::{WasiHostSource, ensure_installed, install};
    use purrdf::sparql::host_source::{self, HostSource};

    assert!(ensure_installed());
    let installed = host_source::installed().expect("host source installed");
    let t0 = installed.unix_millis();
    let t1 = WasiHostSource.unix_millis();
    assert!(t0 > 1_704_067_200_000.0, "clock too early: {t0}");
    assert!(t1 >= t0, "clock regressed: {t0} -> {t1}");

    let seeds: Vec<u64> = (0..8).map(|_| WasiHostSource.entropy_seed()).collect();
    assert!(
        seeds.iter().any(|s| *s != seeds[0]),
        "8 entropy draws returned constant value: {:?}",
        seeds[0]
    );

    // Negative witness: second install is refused and keeps the original source.
    assert!(install().is_err(), "second install must refuse overwrite");
    assert!(host_source::installed().is_some());
}

fn eval_crate_src() -> PathBuf {
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("HOME or CARGO_HOME must be set"))
                .join(".cargo")
        });
    let reg = cargo_home.join("registry").join("src");
    for entry in fs::read_dir(&reg)
        .unwrap_or_else(|e| panic!("registry src {reg:?}: {e}"))
        .flatten()
    {
        let p = entry.path().join("purrdf-sparql-eval-5.1.0").join("src");
        if p.is_dir() {
            return p;
        }
    }
    panic!("purrdf-sparql-eval-5.1.0 not found under {reg:?}; run cargo fetch (no fake pass)");
}

#[test]
fn wasi_patch_guard_eval_host_source_contract() {
    let src_dir = eval_crate_src();
    let clock = fs::read_to_string(src_dir.join("clock.rs")).expect("read clock.rs");
    let wasm_sections: Vec<&str> = clock
        .split("#[cfg(target_arch = \"wasm32\")]")
        .skip(1)
        .collect();
    assert!(
        wasm_sections
            .iter()
            .any(|s| s.contains("fn os_unix_seconds")
                && s.contains("HostSourceMissing::new(host_source::HostInput::Clock)")),
        "wasm32 os_unix_seconds must refuse with HostSourceMissing(Clock)"
    );
    assert!(
        wasm_sections
            .iter()
            .any(|s| s.contains("fn os_entropy_seed")
                && s.contains("HostSourceMissing::new(host_source::HostInput::Entropy)")),
        "wasm32 os_entropy_seed must refuse with HostSourceMissing(Entropy)"
    );
    assert!(clock.contains("host_source::installed()"));

    let hs = fs::read_to_string(src_dir.join("host_source.rs")).expect("read host_source.rs");
    assert!(hs.contains("pub fn install(source: &'static dyn HostSource)"));
    assert!(hs.contains("pub fn installed()"));
    assert!(hs.contains("pub struct HostSourceMissing"));

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let whs =
        fs::read_to_string(root.join("src/wasm_host_source.rs")).expect("read wasm_host_source.rs");
    assert!(whs.contains("host_source::install"));
    assert!(whs.contains("unix_millis") && whs.contains("entropy_seed"));
    assert!(
        fs::read_to_string(root.join("src/lib.rs"))
            .expect("read lib.rs")
            .contains("wasm_host_source")
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wasm_artifact_now_rand_and_capabilities() {
    let Some(path) = std::env::var_os("GRAPHLAW_WASM").map(PathBuf::from) else {
        common::require_or_skip(
            "GRAPHLAW_WASM unset; wasm host-source court needs a prebuilt artifact",
        );
        return;
    };
    assert!(path.is_file(), "GRAPHLAW_WASM missing: {}", path.display());

    let select = |expr: &str| {
        json!({
            "op": "sparql",
            "data": {"text": "<https://e/s> <https://e/p> <https://e/o> .", "dialect": "ntriples"},
            "query": format!("SELECT ({expr} AS ?v) WHERE {{ <https://e/s> <https://e/p> ?o }}")
        })
    };

    let now = common::wasm(&select("NOW()"));
    assert_eq!(now["ok"], true, "NOW() failed on wasm: {now}");
    let rows = now["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 1, "{now}");
    assert!(rows[0].to_string().contains("dateTime"), "{now}");

    let draws: Vec<String> = (0..4)
        .map(|_| {
            let r = common::wasm(&select("RAND()"));
            assert_eq!(r["ok"], true, "RAND() failed on wasm: {r}");
            r["rows"].to_string()
        })
        .collect();
    assert!(
        draws.iter().any(|d| d != &draws[0]),
        "constant RAND(): {draws:?}"
    );

    let caps = common::wasm(&json!({"op": "capabilities"}));
    assert_eq!(caps["ok"], true, "{caps}");
}
