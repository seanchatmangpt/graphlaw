//! Court for ABI ops `carrier_project` / `carrier_decode` (feature `abi`).
//! Chicago: real `graphlaw::abi::call_json`, real purrdf byte-cover codecs, no doubles.
//! Anti-vacuity mutations (coordinator runs): (1) make decode skip digest/cover
//! verification -> `decode_refuses_tampered_cover` flips; (2) change `MAX_CARRIER_DEPTH` to 1000 -> `json_depth_over_cap_is_resource_limit`
//! flips; (3) drop the `source_cap` check -> `caller_tightened_source_cap_is_resource_limit` flips.
#![cfg(feature = "abi")]

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const YAML: &str =
    "# lead comment\r\nname: graphlaw  # trailing\r\nitems:\r\n  - 1\r\n  - [a, b]\r\n";
const JSON: &str = "{ \"b\" : 1,\n \"a\":[true,null,\"x\\u00e9\"], \"b\": 2.50 }\n";
const TOML: &str = "# top\ntitle = \"carrier\"\n\n[owner]\nname = 'Sean'  # who\nids = [1, 2,3]\n";
const MD: &str = "# Title\n\nFirst paragraph.\n\n## Part\n\n1. Verse one.\n2. Verse two.\n";

fn project(codec: &str, text: &str) -> Value {
    call_json(&json!({"op": "carrier_project", "codec": codec, "text": text}))
}

fn decode(codec: &str, root: &str, nquads: &str) -> Value {
    call_json(&json!({
        "op": "carrier_decode", "codec": codec, "root": root,
        "data": {"text": nquads, "dialect": "nquads"},
    }))
}

fn refused(r: &Value, kind: &str, code: &str) {
    assert_eq!(r["ok"], json!(false), "expected refusal: {r}");
    assert_eq!(r["error"]["kind"], json!(kind), "{r}");
    assert_eq!(r["error"]["details"]["code"], json!(code), "{r}");
}

#[test]
fn every_codec_round_trips_bytes_over_the_abi() {
    for (codec, text) in [
        ("yaml", YAML),
        ("json", JSON),
        ("toml", TOML),
        ("markdown", MD),
    ] {
        let p = project(codec, text);
        assert_eq!(p["ok"], json!(true), "{codec}: {p}");
        assert_eq!(p["roundtrip"], json!(true), "{codec}: {p}");
        assert_eq!(p["source_bytes"], json!(text.len()), "{codec}");
        assert!(p["quads"].as_u64().unwrap_or(0) > 0, "{codec}: {p}");
        let root = p["root"].as_str().expect("root");
        let nq = p["nquads"].as_str().expect("nquads");
        let d = decode(codec, root, nq);
        assert_eq!(d["ok"], json!(true), "{codec}: {d}");
        assert_eq!(
            d["text"],
            json!(text),
            "{codec}: bytes must survive exactly"
        );
        assert_eq!(d["bytes"], json!(text.len()), "{codec}");
    }
}

#[test]
fn projection_is_deterministic() {
    for (codec, text) in [
        ("yaml", YAML),
        ("json", JSON),
        ("toml", TOML),
        ("markdown", MD),
    ] {
        assert_eq!(
            project(codec, text)["nquads"],
            project(codec, text)["nquads"],
            "{codec}"
        );
    }
}

#[test]
fn different_bytes_give_different_covers() {
    let a = project("json", "{\"a\":1}");
    let b = project("json", "{\"a\": 1}");
    assert_ne!(a["nquads"], b["nquads"]);
    assert_ne!(a["root"], b["root"]);
}

#[test]
fn malformed_source_is_typed_refusal() {
    refused(
        &project("json", "{\"a\":"),
        "EngineRejected",
        "CarrierRefused",
    );
    refused(
        &project("toml", "a = = 1"),
        "EngineRejected",
        "CarrierRefused",
    );
    refused(
        &project("yaml", "a: [1, 2"),
        "EngineRejected",
        "CarrierRefused",
    );
}

#[test]
fn xml_and_cbor_are_unsupported_by_design() {
    for c in ["xml", "cbor"] {
        let r = project(c, "<a/>");
        refused(&r, "Unsupported", "CarrierUnsupportedCodec");
    }
    let r = project("nope", "x");
    assert_eq!(r["ok"], json!(false), "{r}");
}

#[test]
fn decode_refuses_tampered_cover() {
    for (codec, text) in [
        ("yaml", YAML),
        ("json", JSON),
        ("toml", TOML),
        ("markdown", MD),
    ] {
        let p = project(codec, text);
        let root = p["root"].as_str().expect("root");
        let tampered: String = p["nquads"]
            .as_str()
            .expect("nquads")
            .lines()
            .filter(|l| !l.contains("Digest"))
            .map(|l| format!("{l}\n"))
            .collect();
        let d = decode(codec, root, &tampered);
        assert_eq!(
            d["ok"],
            json!(false),
            "{codec} accepted a cover without its digest: {d}"
        );
    }
}

#[test]
fn decode_refuses_unknown_root() {
    let p = project("json", JSON);
    let d = decode(
        "json",
        "https://example.org/not-the-root",
        p["nquads"].as_str().expect("nq"),
    );
    assert_eq!(d["ok"], json!(false), "{d}");
}

#[test]
fn caller_tightened_source_cap_is_resource_limit() {
    let r = call_json(&json!({
        "op": "carrier_project", "codec": "json", "text": JSON, "max_source_bytes": 4,
    }));
    refused(&r, "ResourceLimit", "ResourceLimit");
    assert_eq!(
        r["error"]["details"]["limit"],
        json!("carrier_source_bytes"),
        "{r}"
    );
}

#[test]
fn source_cap_boundary_exact_len_passes_and_len_minus_one_refuses() {
    let n = JSON.len();
    let at = call_json(&json!({
        "op": "carrier_project", "codec": "json", "text": JSON, "max_source_bytes": n,
    }));
    assert_eq!(at["ok"], json!(true), "cap == len must pass: {at}");
    assert_eq!(at["roundtrip"], json!(true), "{at}");
    let under = call_json(&json!({
        "op": "carrier_project", "codec": "json", "text": JSON, "max_source_bytes": n - 1,
    }));
    refused(&under, "ResourceLimit", "ResourceLimit");
    assert_eq!(
        under["error"]["details"]["limit"],
        json!("carrier_source_bytes"),
        "{under}"
    );
}

#[test]
fn non_integer_source_cap_is_refused_not_ignored() {
    for bad in [json!("4"), json!(-1), json!(1.5)] {
        let r = call_json(&json!({
            "op": "carrier_project", "codec": "json", "text": JSON, "max_source_bytes": bad,
        }));
        assert_eq!(r["ok"], json!(false), "cap {bad} must be refused: {r}");
    }
}

#[test]
fn missing_required_fields_are_refused() {
    let no_text = call_json(&json!({"op": "carrier_project", "codec": "json"}));
    assert_eq!(no_text["ok"], json!(false), "{no_text}");
    let no_codec = call_json(&json!({"op": "carrier_project", "text": "{}"}));
    assert_eq!(no_codec["ok"], json!(false), "{no_codec}");
    let no_root = call_json(&json!({
        "op": "carrier_decode", "codec": "json",
        "data": {"text": "", "dialect": "nquads"},
    }));
    assert_eq!(no_root["ok"], json!(false), "{no_root}");
}

#[test]
fn unknown_codec_names_its_typed_code() {
    let r = project("nope", "x");
    assert_eq!(r["ok"], json!(false), "{r}");
    assert_eq!(r["error"]["kind"], json!("Unsupported"), "{r}");
    assert_eq!(
        r["error"]["message"],
        json!("unknown carrier codec `nope`"),
        "{r}"
    );
}

#[test]
fn empty_cover_is_refused_for_every_codec() {
    let p = project("json", JSON);
    let root = p["root"].as_str().expect("root");
    for codec in ["yaml", "json", "toml", "markdown"] {
        let d = decode(codec, root, "");
        assert_eq!(d["ok"], json!(false), "{codec} decoded an empty cover: {d}");
    }
}

#[test]
fn cover_of_one_codec_does_not_decode_as_another_to_same_bytes() {
    let p = project("json", JSON);
    let root = p["root"].as_str().expect("root");
    let nq = p["nquads"].as_str().expect("nq");
    for other in ["yaml", "toml", "markdown"] {
        let d = decode(other, root, nq);
        let same = d["ok"] == json!(true) && d["text"] == json!(JSON);
        assert!(!same, "{other} decoded a json cover as the json bytes: {d}");
    }
}

#[test]
fn planted_byte_flip_in_cover_changes_or_refuses_decode() {
    // Planted violation: alter the source's literal in the cover. The result must
    // never be an ok decode that still returns the original bytes.
    let p = project("json", "{\"a\":1}");
    let root = p["root"].as_str().expect("root");
    let nq = p["nquads"].as_str().expect("nq");
    let planted = nq.replace("\\\"a\\\"", "\\\"z\\\"");
    let d = decode("json", root, &planted);
    let same = d["ok"] == json!(true) && d["text"] == json!("{\"a\":1}");
    assert!(
        !same || planted == nq,
        "planted cover decoded as original: {d}"
    );
}

#[test]
fn json_depth_over_cap_is_resource_limit() {
    let deep = format!("{}{}", "[".repeat(70), "]".repeat(70));
    let r = project("json", &deep);
    refused(&r, "ResourceLimit", "ResourceLimit");
    let ok = format!("{}{}", "[".repeat(10), "]".repeat(10));
    assert_eq!(project("json", &ok)["ok"], json!(true));
}
