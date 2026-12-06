//! `canonical` hash/profile modes + `capabilities` authority filter, through the real ABI.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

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
    let r =
        call_json(&json!({"op": "canonical", "data": data(), "labelling": "nested-refinement"}));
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
    let b = call_json(&json!({"op": "canonical", "data": {"dialect": "nquads", "text": renamed}}));
    assert_eq!(a["ok"], json!(true), "{a}");
    assert_eq!(
        a["nquads"], b["nquads"],
        "bnode renaming must not change canon"
    );
    // Planted change: different literal must flip the output.
    let changed = "_:a <http://e/p> _:b .\n_:b <http://e/q> \"y\" .\n";
    let c = call_json(&json!({"op": "canonical", "data": {"dialect": "nquads", "text": changed}}));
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
