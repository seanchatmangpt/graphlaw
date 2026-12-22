#![cfg(feature = "abi")]
//! Consolidated OP core court suite (EC12 compression).
//!
//! Modules merged verbatim (preserving 100% of assertions):
//! - `canonical_modes`  <- `tests/op_canonical_modes_court.rs`
//! - `carriers`         <- `tests/op_carriers_court.rs`
//! - `columnar`         <- `tests/op_columnar_court.rs`
//! - `core_utils`       <- `tests/op_core_utils_court.rs`
//! - `datalog_evidence` <- `tests/op_datalog_evidence_court.rs`
//! - `engine_caps`      <- `tests/op_engine_caps_court.rs`

use graphlaw::abi::call_json;
use serde_json::{Value, json};

mod canonical_modes {
    //! `canonical` hash/profile modes + `capabilities` authority filter, through the real ABI.

    use super::*;

    const NQ: &str = "_:a <http://e/p> _:b .\n_:b <http://e/q> \"x\" .\n";

    fn data() -> Value {
        json!({"dialect": "nquads", "text": NQ})
    }

    #[test]
    fn default_is_sha256_rdfc10_and_matches_explicit_sha256() {
        let d = call_json(&json!({"op": "canonical", "data": data()}));
        assert_eq!(d["ok"], json!(true), "{d}");
        assert_eq!(d["hash"], "sha256");
        assert_eq!(d["profile"]["id"], "purrdf-rdfc12");
        assert!(d["profile"]["version"].is_u64(), "{d}");
        let e = call_json(&json!({"op": "canonical", "data": data(), "hash": "sha256"}));
        assert_eq!(d["nquads"], e["nquads"]);
        let n = d["nquads"].as_str().expect("nquads");
        assert!(
            n.contains("_:c14n0"),
            "default must be c14nN labelling: {n}"
        );
        assert!(n.ends_with('\n'));
    }

    #[test]
    fn sha384_is_accepted_and_reported() {
        let r = call_json(&json!({"op": "canonical", "data": data(), "hash": "sha384"}));
        assert_eq!(r["ok"], json!(true), "{r}");
        assert_eq!(r["hash"], "sha384");
        assert!(r["nquads"].as_str().expect("nquads").contains("_:c14n"));
    }

    #[test]
    fn unknown_hash_is_typed_refusal() {
        let r = call_json(&json!({"op": "canonical", "data": data(), "hash": "md5"}));
        assert_eq!(r["ok"], json!(false), "{r}");
        assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
    }

    #[test]
    fn nested_refinement_labelling_refused_by_design() {
        let r = call_json(
            &json!({"op": "canonical", "data": data(), "labelling": "nested-refinement"}),
        );
        assert_eq!(r["ok"], json!(false), "{r}");
        assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
        assert!(
            r["error"]["message"]
                .as_str()
                .expect("msg")
                .contains("nested-refinement"),
            "{r}"
        );
        let ok = call_json(&json!({"op": "canonical", "data": data(), "labelling": "rdfc10"}));
        assert_eq!(ok["ok"], json!(true), "{ok}");
    }

    #[test]
    fn quad_cap_exceeded_is_resource_limit() {
        let mut text = String::new();
        for i in 0..200_001 {
            text.push_str(&format!("<http://e/s{i}> <http://e/p> \"v\" .\n"));
        }
        let r = call_json(&json!({"op": "canonical", "data": {"dialect": "nquads", "text": text}}));
        assert_eq!(r["ok"], json!(false));
        assert!(
            r["error"]["kind"] == "ResourceLimit",
            "expected ResourceLimit: {}",
            r["error"]
        );
    }

    #[test]
    fn quad_cap_refusal_carries_exact_limit_details() {
        let mut text = String::new();
        for i in 0..200_001 {
            text.push_str(&format!("<http://e/s{i}> <http://e/p> \"v\" .\n"));
        }
        let r = call_json(&json!({"op": "canonical", "data": {"dialect": "nquads", "text": text}}));
        assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
        assert_eq!(r["error"]["details"]["limit"], "canonical_quads", "{r}");
        assert_eq!(r["error"]["details"]["max"], json!(200_000), "{r}");
        assert_eq!(r["error"]["details"]["observed"], json!(200_001), "{r}");
    }

    #[test]
    fn quad_cap_exact_max_is_admitted() {
        let mut text = String::new();
        for i in 0..200_000 {
            text.push_str(&format!("<http://e/s{i}> <http://e/p> \"v\" .\n"));
        }
        let r = call_json(&json!({"op": "canonical", "data": {"dialect": "nquads", "text": text}}));
        assert_eq!(
            r["ok"],
            json!(true),
            "max quads must be admitted: {}",
            r["error"]
        );
        assert_eq!(r["quads"], json!(200_000));
    }

    #[test]
    fn refusal_does_not_leak_canonical_output() {
        let r = call_json(&json!({"op": "canonical", "data": data(), "hash": "md5"}));
        assert_eq!(r["ok"], json!(false), "{r}");
        assert!(
            r.get("nquads").is_none(),
            "refusal must carry no canon: {r}"
        );
    }

    #[test]
    fn labelling_aliases_accepted_and_case_insensitive_hash() {
        for l in ["rdfc10", "RDFC-1.0", "c14n"] {
            let r = call_json(&json!({"op": "canonical", "data": data(), "labelling": l}));
            assert_eq!(r["ok"], json!(true), "{l}: {r}");
            assert_eq!(r["labelling"], "rdfc10", "{r}");
        }
        let r = call_json(&json!({"op": "canonical", "data": data(), "labeling": "x-other"}));
        assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
        let r = call_json(&json!({"op": "canonical", "data": data(), "hash": "SHA384"}));
        assert_eq!(r["ok"], json!(true), "{r}");
        assert_eq!(r["hash"], "sha384", "{r}");
    }

    #[test]
    fn unknown_hash_message_names_the_hash_and_alternatives() {
        let r = call_json(&json!({"op": "canonical", "data": data(), "hash": "md5"}));
        let m = r["error"]["message"].as_str().expect("msg");
        assert!(m.contains("md5") && m.contains("sha256|sha384"), "{r}");
    }

    #[test]
    fn canonical_is_label_invariant_and_flips_on_planted_change() {
        let renamed = "_:zz <http://e/p> _:yy .\n_:yy <http://e/q> \"x\" .\n";
        let a = call_json(&json!({"op": "canonical", "data": data()}));
        let b =
            call_json(&json!({"op": "canonical", "data": {"dialect": "nquads", "text": renamed}}));
        assert_eq!(a["ok"], json!(true), "{a}");
        assert_eq!(
            a["nquads"], b["nquads"],
            "bnode renaming must not change canon"
        );
        // Planted change: different literal must flip the output.
        let changed = "_:a <http://e/p> _:b .\n_:b <http://e/q> \"y\" .\n";
        let c =
            call_json(&json!({"op": "canonical", "data": {"dialect": "nquads", "text": changed}}));
        assert_eq!(c["ok"], json!(true), "{c}");
        assert_ne!(a["nquads"], c["nquads"]);
        assert_eq!(a["quads"], json!(2));
    }

    #[test]
    fn canonical_missing_data_is_typed_refusal() {
        let r = call_json(&json!({"op": "canonical"}));
        assert_eq!(r["ok"], json!(false), "{r}");
        assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
    }

    #[test]
    fn sniff_missing_text_is_typed_refusal() {
        let r = call_json(&json!({"op": "sniff"}));
        assert_eq!(r["ok"], json!(false), "{r}");
        assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
    }

    #[test]
    fn capabilities_authority_filter_filters() {
        let all = call_json(&json!({"op": "capabilities"}));
        let n_all = all["authorities"].as_array().expect("authorities").len();
        assert!(n_all > 1);
        let one = call_json(&json!({"op": "capabilities", "authority": "purrdf::sparql"}));
        let list = one["authorities"].as_array().expect("authorities");
        assert_eq!(list.len(), 2, "{one}");
        for row in list {
            assert_eq!(row["authority"], "purrdf::sparql", "{one}");
        }
        let mut caps: Vec<&str> = list
            .iter()
            .map(|r| r["capability"].as_str().expect("capability"))
            .collect();
        caps.sort_unstable();
        let mut want = vec![
            "SPARQL 1.1/1.2",
            "Knowledge hooks (kh: orchestration over SPARQL)",
        ];
        want.sort_unstable();
        assert_eq!(caps, want, "{one}");
        assert!(
            list.len() < n_all,
            "filter must drop non-matching authority rows: {one}"
        );
        let none = call_json(&json!({"op": "capabilities", "authority": "no-such-authority"}));
        assert_eq!(
            none["authorities"].as_array().expect("authorities").len(),
            0
        );
    }
}

mod carriers {
    //! Court for ABI ops `carrier_project` / `carrier_decode` (feature `abi`).
    //! Chicago: real `graphlaw::abi::call_json`, real purrdf byte-cover codecs, no doubles.
    //! Anti-vacuity mutations (coordinator runs): (1) make decode skip digest/cover
    //! verification -> `decode_refuses_tampered_cover` flips; (2) change `MAX_CARRIER_DEPTH` to 1000 -> `json_depth_over_cap_is_resource_limit`
    //! flips; (3) drop the `source_cap` check -> `caller_tightened_source_cap_is_resource_limit` flips.

    use super::*;

    const YAML: &str =
        "# lead comment\r\nname: graphlaw  # trailing\r\nitems:\r\n  - 1\r\n  - [a, b]\r\n";
    const JSON: &str = "{ \"b\" : 1,\n \"a\":[true,null,\"x\\u00e9\"], \"b\": 2.50 }\n";
    const TOML: &str =
        "# top\ntitle = \"carrier\"\n\n[owner]\nname = 'Sean'  # who\nids = [1, 2,3]\n";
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
            assert!(p["quads"].as_u64().expect("quads u64") > 0, "{codec}: {p}");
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
}

mod columnar {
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

    use super::*;

    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    /// Independent encoder/decoder (the court does not trust the op's own).
    fn enc(input: &[u8]) -> String {
        let mut out = String::new();
        for c in input.chunks(3) {
            let b1 = if c.len() > 1 { u32::from(c[1]) } else { 0 };
            let b2 = if c.len() > 2 { u32::from(c[2]) } else { 0 };
            let n = (u32::from(c[0]) << 16) | (b1 << 8) | b2;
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
            let expected_sha512 = graphlaw::canon::sha512_hex(&bytes);
            assert_eq!(expected_sha512.len(), 128, "{t}");
            assert_eq!(
                t["sha512"].as_str(),
                Some(expected_sha512.as_str()),
                "{t}"
            );
            assert_eq!(&bytes[..4], b"PAR1", "{t}");
            sum += bytes.len() as u64;
        }
        let manifest_sha512 = p["manifest"]["source_manifest_sha512"]
            .as_str()
            .expect("source_manifest_sha512");
        assert_eq!(manifest_sha512.len(), 128, "{p}");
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
        let msg = r["error"]["message"].as_str().expect("error message");
        assert!(msg.contains(&name), "must name missing: {r}");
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
}

mod core_utils {
    //! Court for the core-utility ops (`describe`, `dataset_statistics`,
    //! `sssom_parse`, `sssom_serialize`, `imports_closure`).
    //! Chicago: real `graphlaw::abi::call_json`, assertions on response state.
    //!
    //! Mutation flips (each assertion fails under the named mutation):
    //! - describe returns the whole dataset instead of the CBD  -> `describe_returns_only_subject_cbd`
    //! - cap check removed/raised                               -> the `*_cap_*` tests
    //! - statistics counts subject twice / drops graph handling -> `statistics_*`
    //! - imports closure fetches/ignores `fetch`                -> `imports_fetch_is_refused`
    //! - serialize drops a field                                -> `sssom_round_trip_*`

    use super::*;

    fn ttl(text: &str) -> Value {
        json!({"text": text, "dialect": "turtle"})
    }

    fn assert_ok(r: &Value) {
        assert_eq!(r["ok"], json!(true), "expected ok, got {r}");
    }

    fn refusal_kind(r: &Value) -> &str {
        assert_eq!(r["ok"], json!(false), "expected refusal, got {r}");
        r["error"]["kind"].as_str().expect("error kind")
    }

    const DOC: &str = "@prefix ex: <http://e/> .\n\
    ex:a ex:p ex:b .\n\
    ex:a ex:q \"hello\" .\n\
    ex:c ex:p ex:d .\n";

    #[test]
    fn describe_returns_only_subject_cbd() {
        let r = call_json(&json!({"op": "describe", "data": ttl(DOC), "subject": "http://e/a"}));
        assert_ok(&r);
        assert_eq!(r["quads"], json!(2));
        let nq = r["nquads"].as_str().expect("nquads");
        assert!(nq.contains("<http://e/b>"), "{nq}");
        assert!(nq.contains("\"hello\""), "{nq}");
        assert!(
            !nq.contains("<http://e/c>"),
            "unrelated subject leaked: {nq}"
        );
    }

    #[test]
    fn describe_missing_subject_field_is_refused() {
        let r = call_json(&json!({"op": "describe", "data": ttl(DOC)}));
        assert_eq!(refusal_kind(&r), "Unsupported");
    }

    #[test]
    fn describe_cap_input_quads_is_resource_limit() {
        let mut nt = String::with_capacity(8 * 1024 * 1024);
        for i in 0..200_001u32 {
            nt.push_str(&format!("<http://e/s> <http://e/p> <http://e/o{i}> .\n"));
        }
        let r = call_json(&json!({
            "op": "describe",
            "data": {"text": nt, "dialect": "ntriples"},
            "subject": "http://e/s",
        }));
        assert_eq!(refusal_kind(&r), "ResourceLimit");
        assert_eq!(r["error"]["details"]["limit"], json!("core_input_quads"));
    }

    #[test]
    fn statistics_counts_match_hand_count() {
        let nq = "<http://e/a> <http://e/p> <http://e/b> .\n\
    <http://e/a> <http://e/q> \"x y\"@en <http://e/g> .\n\
    <http://e/c> <http://e/p> \"1\"^^<http://www.w3.org/2001/XMLSchema#integer> <http://e/g> .\n";
        let r = call_json(&json!({
            "op": "dataset_statistics",
            "data": {"text": nq, "dialect": "nquads"},
        }));
        assert_ok(&r);
        assert_eq!(r["quads"], json!(3));
        assert_eq!(r["distinct_subjects"], json!(2));
        assert_eq!(r["distinct_predicates"], json!(2));
        assert_eq!(r["distinct_objects"], json!(3));
        assert_eq!(r["default_graph_quads"], json!(1));
        assert_eq!(r["named_graphs"], json!(["<http://e/g>"]));
        assert_eq!(r["predicate_counts"]["<http://e/p>"], json!(2));
    }

    #[test]
    fn statistics_empty_dataset_is_zero() {
        let r = call_json(&json!({
            "op": "dataset_statistics",
            "data": {"text": "", "dialect": "nquads"},
        }));
        // Empty input may be refused as non-semantic at routing; either outcome
        // must be typed, and an ok response must be all zeros.
        if r["ok"] == json!(true) {
            assert_eq!(r["quads"], json!(0));
            assert_eq!(r["distinct_subjects"], json!(0));
        } else {
            assert!(!refusal_kind(&r).is_empty());
        }
    }

    fn sample_set() -> Value {
        json!({
            "meta": {
                "mapping_set_id": "http://e/set",
                "license": "http://e/license",
                "curie_map": {"ex": "http://e/", "skos": "http://www.w3.org/2004/02/skos/core#"},
            },
            "mappings": [{
                "subject_id": "ex:a",
                "subject_label": "Alpha",
                "predicate_id": "skos:exactMatch",
                "object_id": "ex:b",
                "object_label": "Beta",
                "mapping_justification": "semapv:ManualMappingCuration",
                "confidence": 0.5,
            }],
        })
    }

    #[test]
    fn sssom_round_trip_preserves_every_field() {
        let mut req = json!({"op": "sssom_serialize"});
        for (k, v) in sample_set().as_object().expect("sample set is an object") {
            if k != "op" {
                req[k] = v.clone();
            }
        }
        let ser = call_json(&req);
        assert_ok(&ser);
        let tsv = ser["text"].as_str().expect("text").to_owned();
        assert!(tsv.contains("skos:exactMatch"), "{tsv}");

        let parsed = call_json(&json!({"op": "sssom_parse", "text": tsv, "rdf": true}));
        assert_ok(&parsed);
        assert_eq!(parsed["meta"]["mapping_set_id"], json!("http://e/set"));
        assert_eq!(parsed["meta"]["curie_map"]["ex"], json!("http://e/"));
        let m = &parsed["mappings"][0];
        assert_eq!(m["subject_id"], json!("ex:a"));
        assert_eq!(m["object_label"], json!("Beta"));
        assert_eq!(m["confidence"], json!(0.5));
        assert_eq!(
            m["mapping_justification"],
            json!("semapv:ManualMappingCuration")
        );
        assert!(parsed["diagnostics"].is_array());
        assert!(
            parsed["nquads"]
                .as_str()
                .is_some_and(|n| n.contains("http://e/a")),
            "rdf projection missing: {parsed}"
        );
    }

    #[test]
    fn sssom_serialize_missing_required_field_is_refused() {
        let mut req = sample_set();
        req["op"] = json!("sssom_serialize");
        req["mappings"][0]
            .as_object_mut()
            .map(|o| o.remove("subject_id"));
        assert_eq!(refusal_kind(&call_json(&req)), "Unsupported");
    }

    #[test]
    fn sssom_parse_cap_bytes_is_resource_limit() {
        let big = "x".repeat(4 * 1024 * 1024 + 1);
        let r = call_json(&json!({"op": "sssom_parse", "text": big}));
        assert_eq!(refusal_kind(&r), "ResourceLimit");
        assert_eq!(r["error"]["details"]["limit"], json!("sssom_bytes"));
    }

    #[test]
    fn imports_closure_walks_supplied_documents_and_reports_unresolved() {
        let root = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
    <http://e/root> owl:imports <http://e/a> .\n";
        let a = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
    <http://e/a> owl:imports <http://e/b> .\n";
        let r = call_json(&json!({
            "op": "imports_closure",
            "data": ttl(root),
            "documents": {"http://e/a": ttl(a)},
        }));
        assert_ok(&r);
        assert_eq!(r["resolved"], json!(["http://e/a"]));
        assert_eq!(r["unresolved"], json!(["http://e/b"]));
        assert_eq!(
            r["edges"],
            json!([
                ["http://e/root", "http://e/a"],
                ["http://e/a", "http://e/b"]
            ])
        );
    }

    #[test]
    fn imports_fetch_is_refused() {
        let root = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
    <http://e/root> owl:imports <http://e/a> .\n";
        let r = call_json(&json!({"op": "imports_closure", "data": ttl(root), "fetch": true}));
        assert_eq!(refusal_kind(&r), "Unsupported");
    }

    #[test]
    fn imports_documents_at_exact_cap_are_accepted() {
        let root = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
    <http://e/root> owl:imports <http://e/a> .\n";
        let mut docs = serde_json::Map::new();
        for i in 0..64 {
            docs.insert(format!("http://e/d{i}"), ttl(root));
        }
        let r = call_json(&json!({"op": "imports_closure", "data": ttl(root), "documents": docs}));
        assert_ok(&r);
    }

    #[test]
    fn describe_at_exact_input_cap_is_not_resource_limited() {
        let mut nt = String::with_capacity(8 * 1024 * 1024);
        for i in 0..200_000u32 {
            nt.push_str(&format!("<http://e/s> <http://e/p> <http://e/o{i}> .\n"));
        }
        let r = call_json(&json!({
            "op": "describe",
            "data": {"text": nt, "dialect": "ntriples"},
            "subject": "http://e/s",
        }));
        if r["ok"] != json!(true) {
            // Any refusal must not be the input-quad cap.
            assert_ne!(
                r["error"]["details"]["limit"],
                json!("core_input_quads"),
                "{r}"
            );
        }
    }

    #[test]
    fn sssom_parse_at_exact_byte_cap_is_not_byte_limited() {
        let at_cap = "x".repeat(4 * 1024 * 1024);
        let r = call_json(&json!({"op": "sssom_parse", "text": at_cap}));
        assert_ne!(r["error"]["details"]["limit"], json!("sssom_bytes"), "{r}");
        let over = "x".repeat(4 * 1024 * 1024 + 1);
        let r2 = call_json(&json!({"op": "sssom_parse", "text": over}));
        assert_eq!(r2["error"]["details"]["limit"], json!("sssom_bytes"));
    }

    #[test]
    fn statistics_planted_extra_subject_flips_count() {
        let base = "<http://e/a> <http://e/p> <http://e/b> .\n";
        let planted =
            "<http://e/a> <http://e/p> <http://e/b> .\n<http://e/z> <http://e/p> <http://e/b> .\n";
        let f = |t: &str| {
            call_json(
                &json!({"op": "dataset_statistics", "data": {"text": t, "dialect": "nquads"}}),
            )
        };
        let (a, b) = (f(base), f(planted));
        assert_ok(&a);
        assert_ok(&b);
        assert_eq!(a["distinct_subjects"], json!(1));
        assert_eq!(b["distinct_subjects"], json!(2));
        assert_eq!(b["distinct_objects"], json!(1));
    }

    #[test]
    fn describe_other_subject_flips_result() {
        let r = call_json(&json!({"op": "describe", "data": ttl(DOC), "subject": "http://e/c"}));
        assert_ok(&r);
        assert_eq!(r["quads"], json!(1));
        let nq = r["nquads"].as_str().expect("nquads");
        assert!(nq.contains("<http://e/d>"), "{nq}");
        assert!(!nq.contains("hello"), "{nq}");
    }

    #[test]
    fn unknown_op_is_typed_refusal_with_message() {
        let r = call_json(&json!({"op": "core_utils_no_such_op"}));
        assert!(!refusal_kind(&r).is_empty(), "{r}");
    }

    #[test]
    fn imports_cap_documents_is_resource_limit() {
        let root = "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n\
    <http://e/root> owl:imports <http://e/a> .\n";
        let mut docs = serde_json::Map::new();
        for i in 0..65 {
            docs.insert(format!("http://e/d{i}"), ttl(root));
        }
        let r = call_json(&json!({"op": "imports_closure", "data": ttl(root), "documents": docs}));
        assert_eq!(refusal_kind(&r), "ResourceLimit");
        assert_eq!(r["error"]["details"]["limit"], json!("import_documents"));
    }
}

mod datalog_evidence {
    //! Court: ABI ops `datalog_evidence`, `datalog_check`, `datalog_strata`.
    //! Real ABI dispatch, real purrdf evaluator, assertions on response state.

    use super::*;

    const P: &str = "http://e/p";
    const T: &str = "http://e/t";
    const Q: &str = "http://e/q";

    fn closure_rules() -> Value {
        json!([
            {"head": ["?x", T, "?y"], "body": [["?x", P, "?y"]]},
            {"head": ["?x", T, "?z"], "body": [["?x", T, "?y"], ["?y", P, "?z"]]},
        ])
    }

    fn chain(n: usize) -> Vec<Value> {
        (0..n)
            .map(|i| json!([format!("http://e/n{i}"), P, format!("http://e/n{}", i + 1)]))
            .collect()
    }

    #[test]
    fn evidence_positive_reports_every_row_complete() {
        let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
            "facts": chain(3)}));
        assert_eq!(r["ok"], true, "{r}");
        let res = &r;
        assert_eq!(res["outcome"], "complete");
        // 3 seeds + t over a 3-chain (6 pairs)
        assert_eq!(res["count"], 9, "{res}");
        assert_eq!(res["evidence"]["rows"], 9);
        assert_eq!(res["evidence"]["complete"], 9);
    }

    #[test]
    fn evidence_undetermined_scope_is_reflected_in_rows() {
        let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
            "facts": chain(2), "completeness": "undetermined", "closure_declared": false}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["evidence"]["scope"], "undetermined");
    }

    #[test]
    fn evidence_unknown_completeness_refuses_typed() {
        let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
            "facts": [], "completeness": "bogus"}));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["kind"], "Unsupported");
    }

    #[test]
    fn evidence_exploding_closure_refuses_resource_limit() {
        let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
            "facts": chain(99_000)}));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
    }

    #[test]
    fn check_returns_proof_checked_answers_with_bindings() {
        let r = call_json(&json!({"op": "datalog_check", "rules": closure_rules(),
            "facts": chain(3), "goal": ["http://e/n0", T, "?z"]}));
        assert_eq!(r["ok"], true, "{r}");
        let res = &r;
        assert_eq!(res["status"], "complete");
        assert_eq!(res["count"], 3, "{res}");
        for a in res["answers"].as_array().expect("answers array") {
            assert_eq!(a["checked"], true);
            assert!(a["bindings"]["z"].is_string());
            assert!(!a["derivation_id"].as_str().expect("derivation_id").is_empty());
        }
    }

    #[test]
    fn check_underivable_goal_has_zero_answers() {
        let r = call_json(&json!({"op": "datalog_check", "rules": closure_rules(),
            "facts": chain(2), "goal": ["http://e/n2", T, "?z"]}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["count"], 0);
    }

    #[test]
    fn check_missing_goal_refuses_typed() {
        let r = call_json(&json!({"op": "datalog_check", "rules": closure_rules(), "facts": []}));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["kind"], "Unsupported");
    }

    #[test]
    fn check_overwide_body_refuses_resource_limit() {
        let body: Vec<Value> = (0..65).map(|_| json!(["?x", P, "?y"])).collect();
        let r = call_json(&json!({"op": "datalog_check", "facts": [],
            "rules": [{"head": ["?x", T, "?y"], "body": body}],
            "goal": ["?a", T, "?b"]}));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
        assert_eq!(r["error"]["details"]["limit"], "datalog_body_atoms");
    }

    #[test]
    fn strata_places_negated_read_above_its_source() {
        let rules = json!([
            {"head": ["?x", Q, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", T, "?y"]}]},
            {"head": ["?x", T, "?y"], "body": [["?x", P, "?y"]]},
        ]);
        let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
        assert_eq!(r["ok"], true, "{r}");
        let s = &r["strata"];
        // strata keys are N-Triples style IRIs: "<http://e/q>"
        let lvl = |iri: &str| s[format!("<{iri}>").as_str()].as_u64();
        let (p, q, t) = (lvl(P), lvl(Q), lvl(T));
        assert!(p.is_some() && q.is_some() && t.is_some(), "{s}");
        // t is positive over p only: same base stratum as p; q negates t: strictly above it.
        assert_eq!(
            t, p,
            "positive-only derived predicate stays at its source's stratum: {s}"
        );
        assert!(q > t, "negated read must sit in a higher stratum: {s}");
        assert_eq!(q, Some(t.unwrap() + 1), "q sits exactly one above t: {s}");
    }

    fn body_rule(n: usize) -> Value {
        let body: Vec<Value> = (0..n).map(|_| json!(["?x", P, "?y"])).collect();
        json!([{"head": ["?x", T, "?y"], "body": body}])
    }

    #[test]
    fn evidence_body_atoms_max_accepted_and_max_plus_one_refused() {
        let at_max = call_json(&json!({"op": "datalog_evidence", "facts": [],
            "rules": body_rule(64)}));
        assert_eq!(at_max["ok"], true, "{at_max}");
        assert_eq!(at_max["count"], 0);
        let over = call_json(&json!({"op": "datalog_evidence", "facts": [],
            "rules": body_rule(65)}));
        assert_eq!(over["ok"], false);
        assert_eq!(over["error"]["kind"], "ResourceLimit", "{over}");
        assert_eq!(over["error"]["details"]["limit"], "datalog_body_atoms");
    }

    #[test]
    fn evidence_derives_exact_closure_and_no_reverse_edges() {
        let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
            "facts": chain(3)}));
        assert_eq!(r["ok"], true, "{r}");
        let facts = r["facts"].as_array().expect("facts array");
        let has = |s: &str, p: &str, o: &str| facts.iter().any(|f| f == &json!([s, p, o]));
        assert!(has("http://e/n0", T, "http://e/n3"), "{r}");
        assert!(has("http://e/n1", T, "http://e/n3"), "{r}");
        // negative controls: closure must not invent reverse or reflexive edges
        assert!(!has("http://e/n3", T, "http://e/n0"), "{r}");
        assert!(!has("http://e/n0", T, "http://e/n0"), "{r}");
        assert_eq!(facts.len(), 9);
    }

    #[test]
    fn evidence_empty_facts_derives_nothing() {
        let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
            "facts": []}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["count"], 0);
        assert_eq!(r["evidence"]["rows"], 0);
        assert_eq!(r["evidence"]["complete"], 0);
    }

    #[test]
    fn evidence_missing_rules_and_facts_refuse_typed() {
        let no_rules = call_json(&json!({"op": "datalog_evidence", "facts": []}));
        assert_eq!(no_rules["ok"], false);
        assert_eq!(no_rules["error"]["kind"], "Unsupported", "{no_rules}");
        let no_facts = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules()}));
        assert_eq!(no_facts["ok"], false);
        assert_eq!(no_facts["error"]["kind"], "Unsupported", "{no_facts}");
    }

    #[test]
    fn evidence_malformed_fact_refuses_typed() {
        let r = call_json(&json!({"op": "datalog_evidence", "rules": closure_rules(),
            "facts": [["http://e/a", P]]}));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
    }

    #[test]
    fn check_body_atoms_max_accepted() {
        let r = call_json(&json!({"op": "datalog_check", "facts": [],
            "rules": body_rule(64), "goal": ["?a", T, "?b"]}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["count"], 0);
    }

    #[test]
    fn check_bindings_are_exactly_the_reachable_set() {
        let r = call_json(&json!({"op": "datalog_check", "rules": closure_rules(),
            "facts": chain(3), "goal": ["http://e/n0", T, "?z"]}));
        assert_eq!(r["ok"], true, "{r}");
        let mut zs: Vec<String> = r["answers"]
            .as_array()
            .expect("answers array")
            .iter()
            .map(|a| a["bindings"]["z"].as_str().expect("z binding").to_string())
            .collect();
        zs.sort();
        assert_eq!(zs.len(), 3, "{r}");
        for (z, n) in zs.iter().zip(1..=3) {
            assert!(z.contains(&format!("http://e/n{n}")), "{z} vs n{n}");
        }
    }

    #[test]
    fn check_planted_edge_flips_underivable_goal() {
        let goal = json!(["http://e/n2", T, "?z"]);
        let before = call_json(&json!({"op": "datalog_check", "rules": closure_rules(),
            "facts": chain(2), "goal": goal}));
        assert_eq!(before["count"], 0, "{before}");
        let after = call_json(&json!({"op": "datalog_check", "rules": closure_rules(),
            "facts": chain(3), "goal": goal}));
        assert_eq!(after["ok"], true, "{after}");
        assert_eq!(after["count"], 1, "{after}");
    }

    #[test]
    fn check_missing_rules_refuses_typed() {
        let r = call_json(&json!({"op": "datalog_check", "facts": [],
            "goal": ["?a", T, "?b"]}));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
    }

    #[test]
    fn strata_positive_program_is_single_level_and_negation_raises_max() {
        let positive = call_json(&json!({"op": "datalog_strata", "rules": closure_rules()}));
        assert_eq!(positive["ok"], true, "{positive}");
        assert_eq!(positive["max_stratum"], 0, "{positive}");
        let negated = call_json(&json!({"op": "datalog_strata", "rules": [
            {"head": ["?x", Q, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", T, "?y"]}]},
            {"head": ["?x", T, "?y"], "body": [["?x", P, "?y"]]},
        ]}));
        assert_eq!(negated["ok"], true, "{negated}");
        assert!(negated["max_stratum"].as_u64() >= Some(1), "{negated}");
    }

    #[test]
    fn strata_overwide_body_refuses_resource_limit() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": body_rule(65)}));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
        assert_eq!(r["error"]["details"]["limit"], "datalog_body_atoms");
    }

    #[test]
    fn strata_negation_cycle_refuses_typed() {
        let rules = json!([
            {"head": ["?x", Q, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", T, "?y"]}]},
            {"head": ["?x", T, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", Q, "?y"]}]},
        ]);
        let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["kind"], "Unsupported");
    }
}

mod engine_caps {
    //! Engine-caps court: additive optional fields and resource caps of the
    //! `sparql`, `shex`, `shacl` (rule entailment) and `datalog` ops.
    //! Real `graphlaw::abi::call_json` dispatch over real engines; no mocks, no sleeps.
    //! Every cap test is paired with a positive twin that succeeds, so removing the
    //! cap check (or the field wiring) flips exactly one side.

    use super::*;

    const NT: &str = "<urn:s> <urn:p> <urn:o> .\n\
                      <urn:s> <urn:q> <urn:o2> .\n\
                      <urn:t> <urn:p> <urn:o3> .\n";

    fn data() -> Value {
        json!({"text": NT, "dialect": "ntriples"})
    }

    fn ok(req: &Value) -> Value {
        let r = call_json(req);
        assert_eq!(r["ok"], json!(true), "expected ok: {r}");
        r
    }

    fn refused_limit(req: &Value, limit: &str) -> Value {
        let r = call_json(req);
        assert_eq!(r["ok"], json!(false), "expected refusal: {r}");
        assert_eq!(r["error"]["kind"], json!("ResourceLimit"), "{r}");
        assert_eq!(r["error"]["details"]["limit"], json!(limit), "{r}");
        r
    }

    fn sparql(query: &str, extra: Value) -> Value {
        let mut req = json!({"op": "sparql", "data": data(), "query": query});
        for (k, v) in extra.as_object().expect("extra object") {
            req[k] = v.clone();
        }
        req
    }

    const SELECT_P: &str = "SELECT ?o WHERE { ?s <urn:p> ?o }";

    // ---- sparql ----

    #[test]
    fn sparql_unchanged_without_new_fields() {
        let r = ok(&sparql(SELECT_P, json!({})));
        assert_eq!(r["rows"].as_array().map(Vec::len), Some(2), "{r}");
    }

    #[test]
    fn sparql_substitution_prebinds_variable() {
        let r = ok(&sparql(
            SELECT_P,
            json!({"substitutions": [{"var": "s", "iri": "urn:s"}]}),
        ));
        let rows = r["rows"].as_array().expect("rows");
        assert_eq!(rows.len(), 1, "{r}");
        assert_eq!(rows[0][0]["value"], json!("urn:o"), "{r}");
        // Different binding flips the answer.
        let r = ok(&sparql(
            SELECT_P,
            json!({"substitutions": [{"var": "?s", "iri": "urn:t"}]}),
        ));
        assert_eq!(r["rows"][0][0]["value"], json!("urn:o3"), "{r}");
        // Binding to a node with no match yields zero rows.
        let r = ok(&sparql(
            SELECT_P,
            json!({"substitutions": [{"var": "s", "iri": "urn:none"}]}),
        ));
        assert_eq!(r["rows"].as_array().map(Vec::len), Some(0), "{r}");
    }

    #[test]
    fn sparql_substitution_malformed_is_typed_refusal() {
        for bad in [
            json!({"var": "s"}),
            json!({"var": "s", "iri": "urn:a", "literal": "x"}),
            json!({"iri": "urn:a"}),
            json!({"var": "?", "iri": "urn:a"}),
            json!({"var": "s", "literal": "x", "datatype": "urn:d", "lang": "en"}),
        ] {
            let r = call_json(&sparql(SELECT_P, json!({"substitutions": [bad.clone()]})));
            assert_eq!(r["ok"], json!(false), "{bad}: {r}");
            assert_eq!(r["error"]["kind"], json!("Unsupported"), "{bad}: {r}");
        }
    }

    #[test]
    fn sparql_substitution_count_cap() {
        let many: Vec<Value> = (0..65)
            .map(|i| json!({"var": format!("v{i}"), "iri": "urn:a"}))
            .collect();
        let r = refused_limit(
            &sparql(SELECT_P, json!({"substitutions": many})),
            "sparql_substitutions",
        );
        assert_eq!(r["error"]["details"]["max"], json!(64), "{r}");
        let few: Vec<Value> = (0..64)
            .map(|i| json!({"var": format!("v{i}"), "iri": "urn:a"}))
            .collect();
        ok(&sparql(SELECT_P, json!({"substitutions": few})));
    }

    #[test]
    fn sparql_query_bytes_cap() {
        let pad = "#".repeat(1024 * 1024);
        let q = format!("{SELECT_P}\n{pad}");
        let r = refused_limit(&sparql(&q, json!({})), "sparql_query_bytes");
        assert_eq!(r["error"]["details"]["max"], json!(1024 * 1024), "{r}");
    }

    #[test]
    fn sparql_row_cap_request_lowers_ceiling() {
        let r = refused_limit(&sparql(SELECT_P, json!({"max_rows": 1})), "sparql_rows");
        assert_eq!(r["error"]["details"]["observed"], json!(2), "{r}");
        assert_eq!(r["error"]["details"]["max"], json!(1), "{r}");
        ok(&sparql(SELECT_P, json!({"max_rows": 2})));
    }

    #[test]
    fn sparql_output_bytes_cap_request_lowers_ceiling() {
        refused_limit(
            &sparql(SELECT_P, json!({"max_output_bytes": 8})),
            "sparql_output_bytes",
        );
        ok(&sparql(SELECT_P, json!({"max_output_bytes": 4096})));
    }

    #[test]
    fn sparql_request_cap_above_ceiling_refused() {
        refused_limit(
            &sparql(SELECT_P, json!({"max_rows": 100_001})),
            "sparql_max_rows_request",
        );
    }

    // ---- shex ----

    const SHEX_SCHEMA: &str = "<urn:S> { <urn:p> . }";

    fn shex(extra: Value) -> Value {
        let mut req = json!({
            "op": "shex",
            "data": data(),
            "schema": SHEX_SCHEMA,
            "map": "<urn:s>@<urn:S>, <urn:t>@<urn:S>",
        });
        for (k, v) in extra.as_object().expect("extra object") {
            req[k] = v.clone();
        }
        req
    }

    #[test]
    fn shex_unchanged_without_new_fields() {
        let r = ok(&shex(json!({})));
        assert_eq!(r["conforms"], json!(true), "{r}");
        assert_eq!(r["entries"].as_array().map(Vec::len), Some(2), "{r}");
    }

    #[test]
    fn shex_nonconformant_node_still_reported() {
        let r = ok(&shex(json!({"map": "<urn:o>@<urn:S>"})));
        assert_eq!(r["conforms"], json!(false), "{r}");
    }

    #[test]
    fn shex_schema_bytes_cap() {
        let pad = format!("{SHEX_SCHEMA}\n#{}", "a".repeat(1024 * 1024));
        refused_limit(&shex(json!({"schema": pad})), "shex_schema_bytes");
    }

    #[test]
    fn shex_schema_depth_cap() {
        let deep = format!("{}{}", "(".repeat(513), ")".repeat(513));
        let r = refused_limit(&shex(json!({"schema": deep})), "shex_schema_depth");
        assert_eq!(r["error"]["details"]["observed"], json!(513), "{r}");
    }

    #[test]
    fn shex_map_bytes_cap() {
        let map = format!("<urn:s>@<urn:S>{}", " ".repeat(256 * 1024));
        refused_limit(&shex(json!({"map": map})), "shex_map_bytes");
    }

    #[test]
    fn shex_matcher_states_request_above_cap_refused() {
        let r = refused_limit(
            &shex(json!({"max_matcher_states": 200_001})),
            "shex_matcher_states",
        );
        assert_eq!(r["error"]["details"]["max"], json!(200_000), "{r}");
        ok(&shex(json!({"max_matcher_states": 200_000})));
    }

    #[test]
    fn shex_entries_cap_request_lowers_ceiling() {
        let r = refused_limit(&shex(json!({"max_entries": 1})), "shex_entries");
        assert_eq!(r["error"]["details"]["observed"], json!(2), "{r}");
        ok(&shex(json!({"max_entries": 2})));
    }

    // ---- shacl rule entailment ----

    const PFX: &str = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n\
    @prefix ex: <http://example.org/> .\n";

    const RULE_SHAPES: &str = "ex:G sh:entailment sh:RulesEntailment .\n\
    ex:S a sh:NodeShape ; sh:targetNode ex:x ;\n\
      sh:rule [ a sh:TripleRule ; sh:subject sh:this ; sh:predicate ex:q ; sh:object ex:o ] .\n";

    fn shacl(extra: Value) -> Value {
        let mut req = json!({
            "op": "shacl",
            "data": {"text": format!("{PFX}ex:x a ex:T .\n"), "dialect": "turtle"},
            "shapes": format!("{PFX}{RULE_SHAPES}"),
        });
        for (k, v) in extra.as_object().expect("extra object") {
            req[k] = v.clone();
        }
        req
    }

    #[test]
    fn shacl_entail_unchanged_without_new_fields() {
        let r = ok(&shacl(json!({})));
        assert_eq!(
            r["inferred"],
            json!(["<http://example.org/x> <http://example.org/q> <http://example.org/o> ."]),
            "{r}"
        );
    }

    #[test]
    fn shacl_entail_stored_fact_limit_is_typed_resource_limit() {
        // Base graph holds 1 triple; the rule adds a 2nd: a ceiling of 1 refuses.
        refused_limit(
            &shacl(json!({"max_entail_stored_facts": 1})),
            "shacl_entail_stored_facts",
        );
        ok(&shacl(json!({"max_entail_stored_facts": 1000})));
    }

    #[test]
    fn shacl_entail_request_above_ceiling_refused() {
        refused_limit(
            &shacl(json!({"max_entail_stored_facts": 400_001})),
            "shacl_entail_stored_facts_request",
        );
    }

    #[test]
    fn shacl_shapes_bytes_cap() {
        let big = format!("{PFX}{RULE_SHAPES}#{}", "a".repeat(4 * 1024 * 1024));
        refused_limit(&shacl(json!({"shapes": big})), "shacl_shapes_bytes");
    }

    // ---- datalog ----

    fn datalog(extra: Value) -> Value {
        let mut req = json!({
            "op": "datalog",
            "rules": [{
                "head": ["?x", "urn:anc", "?z"],
                "body": [["?x", "urn:par", "?y"], ["?y", "urn:par", "?z"]],
            }],
            "facts": [
                ["urn:a", "urn:par", "urn:b"],
                ["urn:b", "urn:par", "urn:c"],
                ["urn:c", "urn:par", "urn:d"],
            ],
        });
        for (k, v) in extra.as_object().expect("extra object") {
            req[k] = v.clone();
        }
        req
    }

    #[test]
    fn datalog_unchanged_without_new_fields() {
        let r = ok(&datalog(json!({})));
        // 3 base facts + a->c, b->d.
        assert_eq!(r["count"], json!(5), "{r}");
    }

    #[test]
    fn datalog_derived_fact_request_lowers_ceiling() {
        refused_limit(
            &datalog(json!({"max_derived_facts": 4})),
            "datalog_derived_facts",
        );
        ok(&datalog(json!({"max_derived_facts": 5})));
    }

    #[test]
    fn datalog_join_step_request_lowers_ceiling() {
        refused_limit(&datalog(json!({"max_join_steps": 1})), "datalog_join_steps");
        ok(&datalog(json!({"max_join_steps": 1_000_000})));
    }

    #[test]
    fn shex_depth_at_cap_is_not_a_resource_limit_but_cap_plus_one_is() {
        // max (512) passes the depth guard (any later refusal is not ResourceLimit);
        // max+1 (513) is the typed ResourceLimit asserted above.
        let at_cap = format!("{}{}", "(".repeat(512), ")".repeat(512));
        let r = call_json(&shex(json!({"schema": at_cap})));
        if r["ok"] == json!(false) {
            assert_ne!(r["error"]["kind"], json!("ResourceLimit"), "{r}");
        }
        let over = format!("{}{}", "(".repeat(513), ")".repeat(513));
        refused_limit(&shex(json!({"schema": over})), "shex_schema_depth");
    }

    #[test]
    fn shex_entries_request_above_ceiling_refused() {
        refused_limit(
            &shex(json!({"max_entries": 100_000_000u64})),
            "shex_entries_request",
        );
    }

    #[test]
    fn shex_matcher_states_request_refusal_flips_to_ok_at_ceiling_only() {
        // Planted violation: ceiling+1 refuses, ceiling accepts, a tiny valid value accepts.
        refused_limit(
            &shex(json!({"max_matcher_states": 200_001})),
            "shex_matcher_states",
        );
        let r = ok(&shex(json!({"max_matcher_states": 200_000})));
        assert_eq!(r["conforms"], json!(true), "{r}");
    }

    #[test]
    fn sparql_row_cap_boundary_max_ok_max_minus_one_refused() {
        let r = ok(&sparql(SELECT_P, json!({"max_rows": 2})));
        assert_eq!(r["rows"].as_array().map(Vec::len), Some(2), "{r}");
        let r = refused_limit(&sparql(SELECT_P, json!({"max_rows": 1})), "sparql_rows");
        assert_eq!(r["error"]["kind"], json!("ResourceLimit"), "{r}");
        assert!(r.get("rows").is_none(), "refusal must not leak rows: {r}");
    }

    #[test]
    fn sparql_nonmatching_query_zero_rows_is_ok_under_tight_cap() {
        // Negative control: zero rows never trips a row cap of 1.
        let r = ok(&sparql(
            "SELECT ?o WHERE { ?s <urn:none> ?o }",
            json!({"max_rows": 1}),
        ));
        assert_eq!(r["rows"].as_array().map(Vec::len), Some(0), "{r}");
    }

    #[test]
    fn datalog_derived_boundary_max_ok_max_minus_one_refused_with_details() {
        let r = refused_limit(
            &datalog(json!({"max_derived_facts": 4})),
            "datalog_derived_facts",
        );
        assert_eq!(r["error"]["details"]["max"], json!(4), "{r}");
        let r = ok(&datalog(json!({"max_derived_facts": 5})));
        assert_eq!(r["count"], json!(5), "{r}");
    }

    #[test]
    fn refusals_never_leak_partial_results() {
        // Planted violations across engines: a refusal must carry no result payload,
        // while the paired accepted twin carries it.
        let r = refused_limit(
            &sparql(SELECT_P, json!({"max_output_bytes": 8})),
            "sparql_output_bytes",
        );
        assert!(r.get("rows").is_none(), "{r}");
        let r = refused_limit(&datalog(json!({"max_join_steps": 1})), "datalog_join_steps");
        assert!(r.get("count").is_none(), "{r}");
        let r = refused_limit(&shex(json!({"max_entries": 1})), "shex_entries");
        assert!(
            r.get("entries").is_none() && r.get("conforms").is_none(),
            "{r}"
        );
        let r = refused_limit(
            &shacl(json!({"max_entail_stored_facts": 1})),
            "shacl_entail_stored_facts",
        );
        assert!(r.get("inferred").is_none(), "{r}");
        assert_eq!(
            ok(&shex(json!({"max_entries": 2})))["entries"]
                .as_array()
                .map(Vec::len),
            Some(2)
        );
    }

    #[test]
    fn request_cap_above_ceiling_reports_ceiling_not_request() {
        let r = refused_limit(
            &datalog(json!({"max_derived_facts": 200_001})),
            "datalog_derived_facts_request",
        );
        assert_ne!(r["error"]["details"]["max"], json!(200_001), "{r}");
        let r = refused_limit(
            &sparql(SELECT_P, json!({"max_rows": 100_001})),
            "sparql_max_rows_request",
        );
        assert_ne!(r["error"]["details"]["max"], json!(100_001), "{r}");
    }

    #[test]
    fn sparql_substitution_bound_value_filters_other_subjects() {
        // Negative control: binding ?s to urn:s must exclude urn:t's object.
        let r = ok(&sparql(
            SELECT_P,
            json!({"substitutions": [{"var": "s", "iri": "urn:s"}]}),
        ));
        let rows = r["rows"].as_array().expect("rows");
        assert!(
            rows.iter().all(|row| row[0]["value"] != json!("urn:o3")),
            "{r}"
        );
    }

    #[test]
    fn datalog_request_above_ceiling_refused() {
        refused_limit(
            &datalog(json!({"max_derived_facts": 200_001})),
            "datalog_derived_facts_request",
        );
    }
}
