//! JTBD cross-product benchmark court for the GraphLaw JSON ABI boundary.
//!
//! Exercises the 39-op ABI boundary (`graphlaw::abi::call`) safely across:
//! `{capabilities, iri_valid, iri_invalid_host_ok_false, carrier_roundtrip_ok,
//!   parse_bad_dialect_type, oversize_request_refused, depth_65_request_refused,
//!   empty_request_refused}`.
//!
//! Every cell times the real `abi::call` invocation with `std::time::Instant`
//! (elapsed microseconds) and asserts the exact typed wire contract without
//! trapping.

use std::time::Instant;

use graphlaw::abi::{self, ABI_VERSION, MAX_JSON_DEPTH, MAX_REQUEST_BYTES};
use serde_json::{Value, json};

#[derive(Debug)]
struct CellReport {
    cell: &'static str,
    elapsed_us: u128,
}

fn call_timed(request: &[u8]) -> (Value, u128) {
    let start = Instant::now();
    let raw = abi::call(request);
    let elapsed_us = start.elapsed().as_micros();
    let parsed: Value = serde_json::from_slice(&raw)
        .unwrap_or_else(|e| panic!("ABI response must always be valid JSON: {e}"));
    (parsed, elapsed_us)
}

fn assert_typed_refusal(resp: &Value, cell: &str) {
    assert_eq!(
        resp.get("ok").and_then(Value::as_bool),
        Some(false),
        "{cell}: expected ok: false, got {resp}"
    );
    let err = resp
        .get("error")
        .and_then(Value::as_object)
        .unwrap_or_else(|| panic!("{cell}: missing error object in {resp}"));
    assert!(
        err.get("kind")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty()),
        "{cell}: error.kind must be a non-empty string in {resp}"
    );
    assert!(
        err.get("message")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty()),
        "{cell}: error.message must be a non-empty string in {resp}"
    );
}

#[test]
fn jtbd_abi_matrix() {
    let mut reports: Vec<CellReport> = Vec::with_capacity(8);

    // 1. capabilities
    {
        let req = json!({"op": "capabilities"}).to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_eq!(resp.get("ok").and_then(Value::as_bool), Some(true));
        assert_eq!(
            resp.get("abi_version").and_then(Value::as_u64),
            Some(ABI_VERSION as u64)
        );
        let ops: Vec<&str> = resp
            .get("ops")
            .and_then(Value::as_array)
            .expect("capabilities.ops must be an array")
            .iter()
            .map(|v| v.as_str().expect("capabilities.ops entry must be a string"))
            .collect();
        assert_eq!(
            ops.len(),
            39,
            "expected exactly 39 ABI ops in capabilities, got {}",
            ops.len()
        );
        assert_eq!(
            ops,
            graphlaw::registry::op_names(),
            "capabilities.ops must match the exact 39-op registry list"
        );
        assert!(
            !ops.contains(&"duckdb"),
            "hidden op `duckdb` must not appear in capabilities.ops"
        );
        // Honest disclosure: `capabilities` intentionally exposes two registry
        // digest fields (`registry_blake3`, `surface_blake3`) prefixed with `blake3:`.
        // Verify no other key in `capabilities` carries `blake3:`.
        let caps_obj = resp.as_object().expect("capabilities must be an object");
        for (k, v) in caps_obj {
            if k == "registry_blake3" || k == "surface_blake3" {
                let digest = v
                    .as_str()
                    .unwrap_or_else(|| panic!("capabilities.{k} must be a string"));
                assert!(
                    digest.starts_with("blake3:") && digest.len() == 71,
                    "capabilities.{k} must be a 71-char blake3: digest, got {digest}"
                );
            } else {
                assert!(
                    !v.to_string().contains("blake3:"),
                    "unexpected `blake3:` inside capabilities.{k}: {v}"
                );
            }
        }
        reports.push(CellReport {
            cell: "capabilities",
            elapsed_us,
        });
    }

    // 2. iri_valid
    {
        let req = json!({
            "op": "iri",
            "action": "parse",
            "inputs": ["https://example.org/a/b?c=1#d"]
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_eq!(resp.get("ok").and_then(Value::as_bool), Some(true));
        assert_eq!(resp.get("action").and_then(Value::as_str), Some("parse"));
        assert_eq!(resp.get("count").and_then(Value::as_u64), Some(1));
        assert_eq!(
            resp.get("results").and_then(Value::as_array).map(Vec::len),
            Some(1),
            "iri_valid: expected exactly 1 result"
        );
        let item = resp
            .pointer("/results/0")
            .expect("iri_valid: missing results[0]");
        assert_eq!(item.get("ok").and_then(Value::as_bool), Some(true));
        assert_eq!(
            item.get("iri").and_then(Value::as_str),
            Some("https://example.org/a/b?c=1#d")
        );
        assert_eq!(item.get("scheme").and_then(Value::as_str), Some("https"));
        assert_eq!(
            item.get("authority").and_then(Value::as_str),
            Some("example.org")
        );
        assert_eq!(item.get("path").and_then(Value::as_str), Some("/a/b"));
        assert_eq!(item.get("query").and_then(Value::as_str), Some("c=1"));
        assert_eq!(item.get("fragment").and_then(Value::as_str), Some("d"));
        assert!(
            !resp.to_string().contains("blake3:"),
            "unexpected `blake3:` inside iri_valid response: {resp}"
        );
        reports.push(CellReport {
            cell: "iri_valid",
            elapsed_us,
        });
    }

    // 3. iri_invalid_host_ok_false
    {
        let req = json!({
            "op": "iri",
            "action": "host",
            "inputs": ["bad host with spaces"]
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_eq!(resp.get("ok").and_then(Value::as_bool), Some(true));
        assert_eq!(resp.get("action").and_then(Value::as_str), Some("host"));
        assert_eq!(resp.get("count").and_then(Value::as_u64), Some(1));
        assert_eq!(
            resp.get("results").and_then(Value::as_array).map(Vec::len),
            Some(1),
            "iri_invalid_host_ok_false: expected exactly 1 result"
        );
        let item = resp
            .pointer("/results/0")
            .expect("iri_invalid_host_ok_false: missing results[0]");
        assert_eq!(
            item.get("ok").and_then(Value::as_bool),
            Some(false),
            "expected per-item ok: false for invalid host, got {item}"
        );
        assert_eq!(
            item.get("code").and_then(Value::as_str),
            Some("host-invalid")
        );
        assert_eq!(
            item.get("host_kind").and_then(Value::as_str),
            Some("invalid")
        );
        assert!(
            item.get("message")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty()),
            "iri_invalid_host_ok_false: expected non-empty message in {item}"
        );
        assert!(
            !resp.to_string().contains("blake3:"),
            "unexpected `blake3:` inside iri_invalid_host_ok_false response: {resp}"
        );
        reports.push(CellReport {
            cell: "iri_invalid_host_ok_false",
            elapsed_us,
        });
    }

    // 4. carrier_roundtrip_ok
    {
        let input = r#"{"a":1,"b":[true,null]}"#;
        let req = json!({
            "op": "carrier_project",
            "codec": "json",
            "text": input
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_eq!(
            resp.get("ok").and_then(Value::as_bool),
            Some(true),
            "carrier_roundtrip_ok failed: {resp}"
        );
        assert_eq!(resp.get("codec").and_then(Value::as_str), Some("json"));
        let root = resp
            .get("root")
            .and_then(Value::as_str)
            .expect("root string");
        assert!(
            root.starts_with("https://w3id.org/purrdf/json/document-"),
            "unexpected carrier root: {root}"
        );
        assert_eq!(
            resp.get("source_bytes").and_then(Value::as_u64),
            Some(input.len() as u64)
        );
        assert_eq!(resp.get("roundtrip").and_then(Value::as_bool), Some(true));
        assert!(
            resp.get("quads").and_then(Value::as_u64).unwrap_or(0) > 0,
            "carrier_roundtrip_ok: expected non-zero quads in {resp}"
        );
        assert!(
            resp.get("nquads")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty()),
            "carrier_roundtrip_ok: expected non-empty nquads in {resp}"
        );
        assert!(
            !resp.to_string().contains("blake3:"),
            "unexpected `blake3:` inside carrier_roundtrip_ok response: {resp}"
        );
        reports.push(CellReport {
            cell: "carrier_roundtrip_ok",
            elapsed_us,
        });
    }

    // 5. parse_bad_dialect_type
    // NOTE: Must use valid RDF `text` so a refusal cannot happen vacuously on
    // sniff/parse failure. Currently exposes a real bug in `src/abi.rs:313`
    // (`spec_dialect` calls `opt_str(spec, "dialect")`, silently treating a
    // non-string `dialect` like `123` as `None` and falling back to `sniff`).
    {
        let req = json!({
            "op": "parse",
            "text": "<https://example.org/s> <https://example.org/p> <https://example.org/o> .",
            "dialect": 123
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "parse_bad_dialect_type");
        let msg = resp
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(
            msg.contains("dialect"),
            "parse_bad_dialect_type: expected refusal specifically about `dialect`, got {resp}"
        );
        reports.push(CellReport {
            cell: "parse_bad_dialect_type",
            elapsed_us,
        });
    }

    // 6. oversize_request_refused
    {
        let oversized = vec![b' '; MAX_REQUEST_BYTES + 1];
        let (resp, elapsed_us) = call_timed(&oversized);
        assert_typed_refusal(&resp, "oversize_request_refused");
        assert_eq!(
            resp.pointer("/error/kind").and_then(Value::as_str),
            Some("ResourceLimit")
        );
        assert_eq!(
            resp.pointer("/error/details/code").and_then(Value::as_str),
            Some("ResourceLimit")
        );
        assert_eq!(
            resp.pointer("/error/details/limit").and_then(Value::as_str),
            Some("request_bytes")
        );
        assert_eq!(
            resp.pointer("/error/details/observed")
                .and_then(Value::as_u64),
            Some((MAX_REQUEST_BYTES + 1) as u64)
        );
        assert_eq!(
            resp.pointer("/error/details/max").and_then(Value::as_u64),
            Some(MAX_REQUEST_BYTES as u64)
        );
        reports.push(CellReport {
            cell: "oversize_request_refused",
            elapsed_us,
        });
    }

    // 7. depth_65_request_refused
    {
        let depth = MAX_JSON_DEPTH + 1;
        assert_eq!(depth, 65, "expected MAX_JSON_DEPTH + 1 == 65");
        let mut nested = Vec::with_capacity(depth * 2);
        nested.extend(std::iter::repeat_n(b'[', depth));
        nested.extend(std::iter::repeat_n(b']', depth));
        let (resp, elapsed_us) = call_timed(&nested);
        assert_typed_refusal(&resp, "depth_65_request_refused");
        assert_eq!(
            resp.pointer("/error/kind").and_then(Value::as_str),
            Some("ResourceLimit")
        );
        assert_eq!(
            resp.pointer("/error/details/code").and_then(Value::as_str),
            Some("ResourceLimit")
        );
        assert_eq!(
            resp.pointer("/error/details/limit").and_then(Value::as_str),
            Some("json_depth")
        );
        assert_eq!(
            resp.pointer("/error/details/observed")
                .and_then(Value::as_u64),
            Some(depth as u64)
        );
        assert_eq!(
            resp.pointer("/error/details/max").and_then(Value::as_u64),
            Some(MAX_JSON_DEPTH as u64)
        );
        reports.push(CellReport {
            cell: "depth_65_request_refused",
            elapsed_us,
        });
    }

    // 8. empty_request_refused
    {
        let (resp, elapsed_us) = call_timed(b"");
        assert_typed_refusal(&resp, "empty_request_refused");
        assert_eq!(
            resp.pointer("/error/kind").and_then(Value::as_str),
            Some("Unsupported")
        );
        let msg = resp
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(
            msg.contains("request is not JSON"),
            "empty_request_refused: expected non-JSON refusal message, got {resp}"
        );
        reports.push(CellReport {
            cell: "empty_request_refused",
            elapsed_us,
        });
    }

    assert_eq!(reports.len(), 8);
    for r in &reports {
        eprintln!("jtbd_abi_matrix | {:<28} | {:>8} us", r.cell, r.elapsed_us);
    }
}
