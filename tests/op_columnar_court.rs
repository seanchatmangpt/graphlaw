#![cfg(feature = "abi")]
//! Court for ABI ops `columnar_project` / `columnar_read` (`src/abi/ops/columnar.rs`).
//! Chicago: real `graphlaw::abi::call_json`, real purrdf-columnar codec, in-memory only.
//!
//! Gate: `cargo test --test op_columnar_court` (requires coordinator registration of both ops).
//!
//! Mutations each case flips under (coordinator may verify by shim):
//! * round trip / determinism: break `b64_encode` or drop a table from `files`.
//! * truncated / bad-base64 / missing / unknown table: remove the strict decode,
//!   the key checks, or `columnar_fail` mapping.
//! * caps: raise any `MAX_COLUMNAR_*` or delete its `check_limit`/sink guard.
//!   Cap numbers are pinned here against `details.max`, not imported.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Independent encoder/decoder (the court does not trust the op's own).
fn enc(input: &[u8]) -> String {
    let mut out = String::new();
    for c in input.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn dec(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for g in s.as_bytes().chunks(4) {
        let pad = g.iter().filter(|c| **c == b'=').count();
        let mut n = 0u32;
        for c in g {
            let v = if *c == b'=' {
                0
            } else {
                B64.iter()
                    .position(|a| a == c)
                    .expect("valid base64 from op") as u32
            };
            n = (n << 6) | v;
        }
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    out
}

const NQ: &str = "<http://example.org/s> <http://example.org/p> \"v\" .\n\
<http://example.org/s> <http://example.org/q> \"7\"^^<http://www.w3.org/2001/XMLSchema#integer> <http://example.org/g> .\n\
<http://example.org/s> <http://example.org/r> \"hi\"@en .\n";

fn project(text: &str) -> Value {
    call_json(&json!({
        "op": "columnar_project",
        "data": {"text": text, "dialect": "nquads"},
    }))
}

fn read_req(files: &Value) -> Value {
    call_json(&json!({"op": "columnar_read", "files": files}))
}

fn lines(nq: &str) -> Vec<String> {
    let mut v: Vec<String> = nq
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    v.sort();
    v
}

fn assert_refused(r: &Value, kind: &str) {
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], kind, "{r}");
}

fn assert_limit(r: &Value, name: &str, max: usize) {
    assert_refused(r, "ResourceLimit");
    let d = &r["error"]["details"];
    assert_eq!(d["code"], "ResourceLimit", "{r}");
    assert_eq!(d["limit"], name, "{r}");
    assert_eq!(d["max"], max, "{r}");
    assert!(
        d["observed"].as_u64().expect("observed") > max as u64,
        "{r}"
    );
}

#[test]
fn project_then_read_round_trips_and_manifest_matches_bytes() {
    let p = project(NQ);
    assert_eq!(p["ok"], true, "{p}");
    assert_eq!(p["lossless"], true, "{p}");
    let files = p["files"].as_object().expect("files object");
    assert_eq!(files.len(), 5, "{p}");
    let tables = p["manifest"]["tables"].as_array().expect("tables");
    assert_eq!(tables.len(), 5);
    let mut sum = 0u64;
    for t in tables {
        let name = t["table"].as_str().expect("table name");
        let bytes = dec(files[name].as_str().expect("b64"));
        assert_eq!(t["bytes"].as_u64(), Some(bytes.len() as u64), "{t}");
        assert_eq!(
            t["blake3"].as_str(),
            Some(graphlaw::canon::sha512_hex32(&bytes).as_str()),
            "{t}"
        );
        assert_eq!(&bytes[..4], b"PAR1", "{t}");
        sum += bytes.len() as u64;
    }
    assert_eq!(p["manifest"]["total_bytes"].as_u64(), Some(sum));
    let quad_rows: u64 = tables
        .iter()
        .filter(|t| t["rows"].as_u64() == Some(3))
        .count() as u64;
    assert!(quad_rows >= 1, "a table holds the 3 quads: {p}");

    let r = read_req(&p["files"]);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["quads"], 3, "{r}");
    assert_eq!(r["blobs"], 0, "{r}");
    assert_eq!(lines(r["nquads"].as_str().expect("nquads")), lines(NQ));

    // Read output re-projects to byte-identical files (canonical, deterministic).
    let again = call_json(&json!({
        "op": "columnar_project",
        "data": {"text": r["nquads"], "dialect": "nquads"},
    }));
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(again["files"], p["files"]);
}

#[test]
fn project_is_deterministic_and_content_sensitive() {
    let a = project(NQ);
    let b = project(NQ);
    assert_eq!(a["files"], b["files"]);
    let other = project("<http://example.org/s> <http://example.org/p> \"w\" .\n");
    assert_eq!(other["ok"], true, "{other}");
    assert_ne!(a["files"], other["files"]);
}

#[test]
fn truncated_table_is_refused_typed() {
    let p = project(NQ);
    let mut files = p["files"].clone();
    let name = files
        .as_object()
        .expect("obj")
        .keys()
        .next()
        .expect("key")
        .clone();
    let victim = dec(files[&name].as_str().expect("b64"));
    assert!(victim.len() > 8);
    files[&name] = json!(enc(&victim[..victim.len() / 2]));
    let r = read_req(&files);
    assert_refused(&r, "EngineRejected");
}

#[test]
fn malformed_requests_are_refused_unsupported() {
    let p = project(NQ);
    let name = p["files"]
        .as_object()
        .expect("obj")
        .keys()
        .next()
        .expect("key")
        .clone();

    // Missing table.
    let mut missing = p["files"].clone();
    missing.as_object_mut().expect("obj").remove(&name);
    assert_refused(&read_req(&missing), "Unsupported");

    // Unknown table.
    let mut extra = p["files"].clone();
    extra["not_a_table"] = json!("AAAA");
    assert_refused(&read_req(&extra), "Unsupported");

    // Invalid base64.
    let mut badb = p["files"].clone();
    badb[&name] = json!("not*base64!");
    assert_refused(&read_req(&badb), "Unsupported");

    // `files` absent / wrong type.
    assert_refused(&call_json(&json!({"op": "columnar_read"})), "Unsupported");
    assert_refused(
        &call_json(&json!({"op": "columnar_read", "files": "AAAA"})),
        "Unsupported",
    );
    // Project without a data spec.
    assert_refused(
        &call_json(&json!({"op": "columnar_project"})),
        "Unsupported",
    );
}

fn first_table(files: &Value) -> String {
    files
        .as_object()
        .expect("obj")
        .keys()
        .next()
        .expect("key")
        .clone()
}

#[test]
fn planted_magic_corruption_flips_read_from_ok_to_engine_rejected() {
    let p = project(NQ);
    // Negative control: the untouched files read OK.
    assert_eq!(read_req(&p["files"])["ok"], true);
    let name = first_table(&p["files"]);
    let mut bytes = dec(p["files"][&name].as_str().expect("b64"));
    bytes[0] ^= 0xff;
    let mut files = p["files"].clone();
    files[&name] = json!(enc(&bytes));
    let r = read_req(&files);
    assert_refused(&r, "EngineRejected");
    assert!(r["error"]["details"]["limit"].is_null(), "not a limit: {r}");
}

#[test]
fn planted_trailing_magic_corruption_is_engine_rejected() {
    let p = project(NQ);
    let name = first_table(&p["files"]);
    let mut bytes = dec(p["files"][&name].as_str().expect("b64"));
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    let mut files = p["files"].clone();
    files[&name] = json!(enc(&bytes));
    assert_refused(&read_req(&files), "EngineRejected");
}

#[test]
fn strict_base64_shapes_are_each_refused_unsupported() {
    let p = project(NQ);
    let name = first_table(&p["files"]);
    for (label, bad) in [
        ("length not multiple of 4", "AAA"),
        ("interior padding", "AA==AAAA"),
        ("three pads", "A==="),
        ("whitespace", "AAA A"),
        ("url-safe alphabet", "AA-_"),
    ] {
        let mut files = p["files"].clone();
        files[&name] = json!(bad);
        let r = read_req(&files);
        assert_eq!(r["ok"], false, "{label}: {r}");
        assert_eq!(r["error"]["kind"], "Unsupported", "{label}: {r}");
    }
}

#[test]
fn non_string_table_value_is_refused_unsupported() {
    let p = project(NQ);
    let name = first_table(&p["files"]);
    for v in [json!(7), json!(null), json!(["AAAA"]), json!({"b": 1})] {
        let mut files = p["files"].clone();
        files[&name] = v;
        assert_refused(&read_req(&files), "Unsupported");
    }
}

#[test]
fn read_refusal_messages_name_the_offending_table() {
    let p = project(NQ);
    let mut extra = p["files"].clone();
    extra["zzz_unknown"] = json!("AAAA");
    let r = read_req(&extra);
    assert_refused(&r, "Unsupported");
    assert!(
        r.to_string().contains("zzz_unknown"),
        "message must name key: {r}"
    );
    let name = first_table(&p["files"]);
    let mut missing = p["files"].clone();
    missing.as_object_mut().expect("obj").remove(&name);
    let r = read_req(&missing);
    assert!(r.to_string().contains(&name), "must name missing: {r}");
}

#[test]
fn project_rejects_non_nquads_garbage_without_panicking() {
    let r = project("this is not n-quads <<<\n");
    assert_eq!(r["ok"], false, "{r}");
    assert_ne!(r["error"]["kind"], "ResourceLimit", "{r}");
}

#[test]
fn project_input_quad_cap_refused_at_max_plus_one_and_admitted_at_max() {
    let build = |n: usize| -> String {
        (0..n)
            .map(|i| format!("<urn:s:{i}> <urn:p> \"v\" .\n"))
            .collect()
    };
    let over = project(&build(20_001));
    assert_limit(&over, "columnar_input_quads", 20_000);
    assert_eq!(over["error"]["details"]["observed"], 20_001);
    let at = project(&build(20_000));
    assert_eq!(at["ok"], true, "{}", at["error"]);
}

#[test]
fn project_output_byte_cap_is_typed_resource_limit() {
    // 20_000 distinct ~450-byte literals: Parquet terms table exceeds 8 MiB.
    let text: String = (0..20_000)
        .map(|i| {
            format!(
                "<urn:s:{i}> <urn:p> \"{}\" .\n",
                format!("{i:05}").repeat(90)
            )
        })
        .collect();
    let r = project(&text);
    assert_limit(&r, "columnar_output_bytes", 8 * 1024 * 1024);
}

#[test]
fn read_input_byte_cap_is_enforced_before_decode() {
    // 11_184_820 base64 chars ~ 8_388_615 decoded bytes > 8 MiB; never decoded.
    let huge = "A".repeat(11_184_820);
    let p = project(NQ);
    let mut files = p["files"].clone();
    let name = files
        .as_object()
        .expect("obj")
        .keys()
        .next()
        .expect("key")
        .clone();
    files[&name] = json!(huge);
    let r = read_req(&files);
    assert_limit(&r, "columnar_read_input_bytes", 8 * 1024 * 1024);
}
