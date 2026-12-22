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

use graphlaw::abi::{self, ABI_VERSION, MAX_JSON_DEPTH, MAX_NUMBER_DIGITS, MAX_REQUEST_BYTES};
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
        // digest fields (`registry_sha512`, `surface_sha512`) prefixed with `sha512:`.
        // Verify no other key in `capabilities` carries `blake3:`.
        let caps_obj = resp.as_object().expect("capabilities must be an object");
        for (k, v) in caps_obj {
            if k == "registry_sha512" || k == "surface_sha512" {
                let digest = v
                    .as_str()
                    .unwrap_or_else(|| panic!("capabilities.{k} must be a string"));
                assert!(
                    digest.starts_with("sha512:") && digest.len() == 135,
                    "capabilities.{k} must be a 135-char sha512: digest, got {digest}"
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
        assert_eq!(
            resp.get("action")
                .expect("iri_valid: missing action")
                .as_str()
                .expect("iri_valid: action must be a string"),
            "parse"
        );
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
            item.get("iri")
                .expect("iri_valid: missing iri")
                .as_str()
                .expect("iri_valid: iri must be a string"),
            "https://example.org/a/b?c=1#d"
        );
        assert_eq!(
            item.get("scheme")
                .expect("iri_valid: missing scheme")
                .as_str()
                .expect("iri_valid: scheme must be a string"),
            "https"
        );
        assert_eq!(
            item.get("authority")
                .expect("iri_valid: missing authority")
                .as_str()
                .expect("iri_valid: authority must be a string"),
            "example.org"
        );
        assert_eq!(
            item.get("path")
                .expect("iri_valid: missing path")
                .as_str()
                .expect("iri_valid: path must be a string"),
            "/a/b"
        );
        assert_eq!(
            item.get("query")
                .expect("iri_valid: missing query")
                .as_str()
                .expect("iri_valid: query must be a string"),
            "c=1"
        );
        assert_eq!(
            item.get("fragment")
                .expect("iri_valid: missing fragment")
                .as_str()
                .expect("iri_valid: fragment must be a string"),
            "d"
        );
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
        assert_eq!(
            resp.get("action")
                .expect("iri_invalid_host_ok_false: missing action")
                .as_str()
                .expect("iri_invalid_host_ok_false: action must be a string"),
            "host"
        );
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
            item.get("code")
                .expect("iri_invalid_host_ok_false: missing code")
                .as_str()
                .expect("iri_invalid_host_ok_false: code must be a string"),
            "host-invalid"
        );
        assert_eq!(
            item.get("host_kind")
                .expect("iri_invalid_host_ok_false: missing host_kind")
                .as_str()
                .expect("iri_invalid_host_ok_false: host_kind must be a string"),
            "invalid"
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
        assert_eq!(
            resp.get("codec")
                .expect("carrier_roundtrip_ok: missing codec")
                .as_str()
                .expect("carrier_roundtrip_ok: codec must be a string"),
            "json"
        );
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
    // Must use valid RDF `text` so a refusal cannot happen vacuously on
    // sniff/parse failure.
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

    // 9. parse_bad_hint_type
    {
        let req = json!({
            "op": "parse",
            "text": "<https://example.org/s> <https://example.org/p> <https://example.org/o> .",
            "hint": 123
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "parse_bad_hint_type");
        let msg = resp
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(
            msg.contains("hint"),
            "parse_bad_hint_type: expected refusal about `hint`, got {resp}"
        );
        assert!(!resp.to_string().contains("blake3:"));
        reports.push(CellReport {
            cell: "parse_bad_hint_type",
            elapsed_us,
        });
    }

    // 10. state_bad_base_type (exercises `src/abi.rs::state_of` via `sparql.data.base`)
    {
        let req = json!({
            "op": "sparql",
            "data": {
                "text": "<https://example.org/s> <https://example.org/p> <https://example.org/o> .",
                "base": true
            },
            "query": "ASK { ?s ?p ?o }"
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "state_bad_base_type");
        let msg = resp
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(
            msg.contains("base"),
            "state_bad_base_type: expected refusal about `base`, got {resp}"
        );
        assert!(!resp.to_string().contains("blake3:"));
        reports.push(CellReport {
            cell: "state_bad_base_type",
            elapsed_us,
        });
    }

    // 11. sparql_bad_data_type
    {
        let req = json!({
            "op": "sparql",
            "data": 123,
            "query": "ASK { ?s ?p ?o }"
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "sparql_bad_data_type");
        let msg = resp
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(
            msg.contains("data spec object"),
            "sparql_bad_data_type: expected data spec object refusal, got {resp}"
        );
        reports.push(CellReport {
            cell: "sparql_bad_data_type",
            elapsed_us,
        });
    }

    // 12. sparql_bad_base_type
    {
        let req = json!({
            "op": "sparql",
            "data": {"text": "<https://example.org/s> <https://example.org/p> <https://example.org/o> ."},
            "query": "ASK { ?s ?p ?o }",
            "base": 123
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "sparql_bad_base_type");
        let msg = resp
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(
            msg.contains("base"),
            "sparql_bad_base_type: expected refusal about `base`, got {resp}"
        );
        reports.push(CellReport {
            cell: "sparql_bad_base_type",
            elapsed_us,
        });
    }

    // 13. shacl_bad_base_type
    {
        let req = json!({
            "op": "shacl",
            "data": {"text": "<https://example.org/s> <https://example.org/p> <https://example.org/o> ."},
            "shapes": "",
            "base": []
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "shacl_bad_base_type");
        let msg = resp
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(
            msg.contains("base"),
            "shacl_bad_base_type: expected refusal about `base`, got {resp}"
        );
        reports.push(CellReport {
            cell: "shacl_bad_base_type",
            elapsed_us,
        });
    }

    // 14. shex_bad_schema_dialect_type
    {
        let req = json!({
            "op": "shex",
            "data": {"text": "<https://example.org/s> <https://example.org/p> <https://example.org/o> ."},
            "schema": "<https://example.org/S> {}",
            "map": "<https://example.org/s>@<https://example.org/S>",
            "schema_dialect": 123
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "shex_bad_schema_dialect_type");
        let msg = resp
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(
            msg.contains("schema_dialect"),
            "shex_bad_schema_dialect_type: expected refusal about `schema_dialect`, got {resp}"
        );
        reports.push(CellReport {
            cell: "shex_bad_schema_dialect_type",
            elapsed_us,
        });
    }

    // 15. shex_bad_base_type
    {
        let req = json!({
            "op": "shex",
            "data": {"text": "<https://example.org/s> <https://example.org/p> <https://example.org/o> ."},
            "schema": "<https://example.org/S> {}",
            "map": "<https://example.org/s>@<https://example.org/S>",
            "base": false
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "shex_bad_base_type");
        let msg = resp
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(
            msg.contains("base"),
            "shex_bad_base_type: expected refusal about `base`, got {resp}"
        );
        reports.push(CellReport {
            cell: "shex_bad_base_type",
            elapsed_us,
        });
    }

    // 16. invalid_utf8_refused
    {
        let (resp, elapsed_us) = call_timed(&[0xff, 0xfe, b'{', b'}']);
        assert_typed_refusal(&resp, "invalid_utf8_refused");
        assert_eq!(
            resp.pointer("/error/kind").and_then(Value::as_str),
            Some("Unsupported")
        );
        reports.push(CellReport {
            cell: "invalid_utf8_refused",
            elapsed_us,
        });
    }

    // 17. embedded_null_byte_refused
    {
        let (resp, elapsed_us) = call_timed(b"{\"op\":\"capabilities\0\"}");
        assert_typed_refusal(&resp, "embedded_null_byte_refused");
        assert_eq!(
            resp.pointer("/error/kind").and_then(Value::as_str),
            Some("Unsupported")
        );
        reports.push(CellReport {
            cell: "embedded_null_byte_refused",
            elapsed_us,
        });
    }

    // 18. number_digits_limit_refused
    {
        let digits = "9".repeat(MAX_NUMBER_DIGITS + 1);
        let req = format!("{{\"op\":\"capabilities\",\"n\":{digits}}}");
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "number_digits_limit_refused");
        assert_eq!(
            resp.pointer("/error/kind").and_then(Value::as_str),
            Some("ResourceLimit")
        );
        assert_eq!(
            resp.pointer("/error/details/limit").and_then(Value::as_str),
            Some("number_digits")
        );
        reports.push(CellReport {
            cell: "number_digits_limit_refused",
            elapsed_us,
        });
    }

    // 19. unknown_op_refused
    {
        let req = json!({"op": "nonexistent_op_probe"}).to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "unknown_op_refused");
        assert!(
            resp.pointer("/error/message")
                .and_then(Value::as_str)
                .is_some_and(|m| m.contains("unknown op")),
            "unknown_op_refused: unexpected message in {resp}"
        );
        assert!(
            !resp.to_string().contains("blake3:"),
            "unexpected `blake3:` inside unknown_op_refused response: {resp}"
        );
        reports.push(CellReport {
            cell: "unknown_op_refused",
            elapsed_us,
        });
    }

    // 20. shex_depth_513_refused
    {
        let schema = format!("{}{}", "{".repeat(513), "}".repeat(513));
        let req = json!({
            "op": "shex",
            "data": {"text": "<https://example.org/s> <https://example.org/p> <https://example.org/o> ."},
            "schema": schema,
            "map": "<https://example.org/s>@<https://example.org/S>"
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "shex_depth_513_refused");
        assert_eq!(
            resp.pointer("/error/details/limit").and_then(Value::as_str),
            Some("shex_schema_depth")
        );
        reports.push(CellReport {
            cell: "shex_depth_513_refused",
            elapsed_us,
        });
    }

    // 21. parse_bad_base_type
    {
        let req = json!({
            "op": "parse",
            "text": "<https://example.org/s> <https://example.org/p> <https://example.org/o> .",
            "base": true
        })
        .to_string();
        let (resp, elapsed_us) = call_timed(req.as_bytes());
        assert_typed_refusal(&resp, "parse_bad_base_type");
        let msg = resp
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("");
        assert!(
            msg.contains("base"),
            "parse_bad_base_type: expected refusal about `base`, got {resp}"
        );
        reports.push(CellReport {
            cell: "parse_bad_base_type",
            elapsed_us,
        });
    }

    assert_eq!(reports.len(), 21);
    for r in &reports {
        eprintln!("jtbd_abi_matrix | {:<28} | {:>8} us", r.cell, r.elapsed_us);
    }
}
