#![cfg(feature = "abi")]
//! Hostile-bytes court: all 14 dialects x 6 hostile inputs x {sniff, parse,
//! convert} through the real ABI (`graphlaw::abi::call`). Every cell runs on a
//! 64 MB-stack worker thread with a 20 s `recv_timeout`. Law: no panic, no
//! timeout, and the answer is either ok or a typed refusal whose
//! `error.kind` is in the ten-kind set with a non-empty message. The observed
//! kind per cell is eprintln'd so it can be pinned later.

use serde_json::{Value, json};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const DIALECTS: [&str; 14] = [
    "turtle",
    "trig",
    "ntriples",
    "nquads",
    "rdfxml",
    "jsonld",
    "yamlld",
    "trix",
    "hextuples",
    "n3",
    "shexc",
    "shexj",
    "sparql",
    "sql",
];

const KINDS: [&str; 10] = [
    "NotSemanticContent",
    "Ambiguous",
    "EngineRejected",
    "Unsupported",
    "ResourceLimit",
    "TierMismatch",
    "DuckDb",
    "BareSql",
    "Fuse",
    "ShaclJs",
];

/// Request body bytes for a hostile payload. `Some(text)` is JSON-encoded;
/// `None` marks the invalid-UTF-8 case, spliced raw into the JSON string.
fn request(op: &str, dialect: &str, payload: &Payload) -> Vec<u8> {
    match payload {
        Payload::Text(t) => {
            let mut v = json!({"op": op, "text": t, "dialect": dialect, "hint": dialect});
            if op == "convert" {
                v["to"] = json!("ntriples");
            }
            v.to_string().into_bytes()
        }
        Payload::InvalidUtf8 => {
            let to = if op == "convert" {
                r#","to":"ntriples""#
            } else {
                ""
            };
            let mut out =
                format!(r#"{{"op":"{op}","dialect":"{dialect}","hint":"{dialect}"{to},"text":""#)
                    .into_bytes();
            out.extend_from_slice(&[0xFF, 0xFE]);
            out.extend_from_slice(b"\"}");
            out
        }
    }
}

enum Payload {
    Text(String),
    InvalidUtf8,
}

fn nesting(dialect: &str) -> String {
    const N: usize = 10_000;
    match dialect {
        "rdfxml" | "trix" => "<a>".repeat(N),
        "sql" | "sparql" | "ntriples" | "nquads" => "(".repeat(N),
        "turtle" | "trig" | "n3" | "shexc" => "[".repeat(N),
        // jsonld, shexj, hextuples, yamlld: JSON/flow arrays
        _ => "[".repeat(N),
    }
}

fn token(dialect: &str) -> &'static str {
    match dialect {
        "rdfxml" | "trix" => "<a/>",
        "jsonld" | "shexj" | "hextuples" | "yamlld" => "{} ",
        _ => "<urn:x> ",
    }
}

fn cases(dialect: &str) -> Vec<(&'static str, Payload)> {
    let mut rep = String::new();
    let tok = token(dialect);
    while rep.len() < 64 * 1024 {
        rep.push_str(tok);
    }
    vec![
        ("empty", Payload::Text(String::new())),
        ("nul", Payload::Text("\0\0\0\0".into())),
        ("invalid_utf8", Payload::InvalidUtf8),
        ("repeat_64k", Payload::Text(rep)),
        ("nest_10k", Payload::Text(nesting(dialect))),
        ("line_1mib", Payload::Text("a".repeat(1024 * 1024))),
    ]
}

fn run_cell(bytes: Vec<u8>) -> Result<Value, String> {
    let (tx, rx) = mpsc::channel();
    let h = thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let out = graphlaw::abi::call(&bytes);
            let _ = tx.send(out);
        })
        .map_err(|e| format!("spawn failed: {e}"))?;
    match rx.recv_timeout(Duration::from_secs(20)) {
        Ok(out) => {
            let _ = h.join();
            serde_json::from_slice(&out).map_err(|e| format!("response not JSON: {e}"))
        }
        Err(mpsc::RecvTimeoutError::Timeout) => Err("TIMEOUT after 20s".into()),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err("worker PANICKED".into()),
    }
}

#[test]
fn hostile_inputs_never_panic_hang_or_untyped_refuse() {
    let mut failures: Vec<String> = Vec::new();
    for dialect in DIALECTS {
        for (label, payload) in cases(dialect) {
            for op in ["sniff", "parse", "convert"] {
                let cell = format!("{dialect}/{label}/{op}");
                let r = match run_cell(request(op, dialect, &payload)) {
                    Ok(r) => r,
                    Err(e) => {
                        failures.push(format!("{cell}: {e}"));
                        continue;
                    }
                };
                if r["ok"] == true {
                    eprintln!("CELL {cell} => ok");
                    continue;
                }
                let kind = r["error"]["kind"].as_str().unwrap_or("<missing>");
                let msg = r["error"]["message"].as_str().unwrap_or("");
                eprintln!("CELL {cell} => {kind}");
                if !KINDS.contains(&kind) {
                    failures.push(format!("{cell}: kind `{kind}` outside ten-kind set"));
                }
                if msg.is_empty() {
                    failures.push(format!("{cell}: empty message (kind {kind})"));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} failing cells:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
