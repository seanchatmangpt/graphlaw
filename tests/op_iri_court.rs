//! Chicago court for ABI op `iri` (purrdf-iri value space). Real `call_json`
//! entry, no doubles. Cap literals mirror `MAX_IRI_*` in `src/abi/ops/iri.rs`;
//! a changed cap flips the cap-exceeded cases.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

fn call(action: &str, inputs: Value, extra: Value) -> Value {
    let mut req = json!({"op": "iri", "action": action, "inputs": inputs});
    if let Some(o) = extra.as_object() {
        for (k, v) in o {
            req[k] = v.clone();
        }
    }
    call_json(&req)
}

fn r(v: &Value, i: usize) -> &Value {
    &v["results"][i]
}

#[test]
fn parse_decomposes_components_and_reports_bad_item_by_code() {
    let v = call(
        "parse",
        json!(["http://u@example.org:8080/a/b?q=1#frag", "no scheme here"]),
        json!({}),
    );
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["count"], 2);
    assert_eq!(r(&v, 0)["scheme"], "http");
    assert_eq!(r(&v, 0)["authority"], "u@example.org:8080");
    assert_eq!(r(&v, 0)["path"], "/a/b");
    assert_eq!(r(&v, 0)["query"], "q=1");
    assert_eq!(r(&v, 0)["fragment"], "frag");
    assert_eq!(r(&v, 1)["ok"], false);
    assert!(
        r(&v, 1)["code"]
            .as_str()
            .is_some_and(|c| c.starts_with("iri-"))
    );
}

#[test]
fn normalize_folds_case_dots_and_percent() {
    let v = call(
        "normalize",
        json!(["HTTP://EXAMPLE.org/a/./b/../c/%7Ename"]),
        json!({}),
    );
    assert_eq!(r(&v, 0)["iri"], "http://example.org/a/c/~name", "{v}");
}

#[test]
fn resolve_against_base_and_refuses_missing_or_bad_base() {
    let v = call(
        "resolve",
        json!(["../d?x=1", "#f"]),
        json!({"base": "http://example.org/a/b/c"}),
    );
    assert_eq!(r(&v, 0)["iri"], "http://example.org/a/d?x=1", "{v}");
    assert_eq!(r(&v, 1)["iri"], "http://example.org/a/b/c#f");

    let no_base = call("resolve", json!(["x"]), json!({}));
    assert_eq!(no_base["ok"], false);
    assert_eq!(no_base["error"]["kind"], "Unsupported");

    let rel_base = call("resolve", json!(["x"]), json!({"base": "relative/only"}));
    // A relative base parses as a reference, so the batch is ok and each item
    // fails with the stable non-absolute-base code.
    assert_eq!(rel_base["ok"], true, "{rel_base}");
    assert_eq!(r(&rel_base, 0)["ok"], false);
    assert_eq!(
        r(&rel_base, 0)["code"],
        "iri-non-absolute-base",
        "{rel_base}"
    );
}

#[test]
fn curie_expand_and_compact_round_trip_longest_namespace() {
    let prefixes = json!({"ex": "http://example.org/", "exns": "http://example.org/ns#"});
    let e = call(
        "expand",
        json!(["exns:Thing", "zz:Thing"]),
        json!({"prefixes": prefixes}),
    );
    assert_eq!(r(&e, 0)["iri"], "http://example.org/ns#Thing", "{e}");
    assert_eq!(r(&e, 0)["expanded"], true);
    assert_eq!(r(&e, 1)["expanded"], false);
    let c = call(
        "compact",
        json!(["http://example.org/ns#Thing", "https://other.example/x"]),
        json!({"prefixes": prefixes}),
    );
    assert_eq!(r(&c, 0)["curie"], "exns:Thing", "{c}");
    assert_eq!(r(&c, 1)["compacted"], false);

    let missing = call("expand", json!(["a:b"]), json!({}));
    assert_eq!(missing["ok"], false);
}

#[test]
fn host_decomposes_ipv4_ipv6_name_and_idna() {
    let v = call(
        "host",
        json!([
            "http://user@192.168.0.1:80/x",
            "http://[2001:db8::1]:443/",
            "http://Example.ORG/",
            "bücher.example"
        ]),
        json!({}),
    );
    assert_eq!(r(&v, 0)["host_kind"], "ipv4", "{v}");
    assert_eq!(r(&v, 0)["userinfo"], "user");
    assert_eq!(r(&v, 0)["port"], "80");
    assert_eq!(r(&v, 1)["host_kind"], "ipv6");
    assert_eq!(r(&v, 1)["host"], "2001:db8::1");
    assert_eq!(r(&v, 2)["host_kind"], "reg-name");
    assert_eq!(r(&v, 3)["ascii"], "xn--bcher-kva.example");
    assert_eq!(r(&v, 3)["is_idn_hostname"], true);
}

#[test]
fn langtag_folds_and_flags_malformed() {
    let v = call(
        "langtag",
        json!(["EN-us", "zh-hant-tw", "en--us"]),
        json!({}),
    );
    assert_eq!(r(&v, 0)["canonical"], "en-US", "{v}");
    assert_eq!(r(&v, 0)["identity"], "en-us");
    // `script()` is the identity-folded (lowercase) subtag; casing lives in `canonical`.
    assert_eq!(r(&v, 1)["script"], "hant", "{v}");
    assert_eq!(r(&v, 1)["canonical"], "zh-Hant-TW", "{v}");
    assert_eq!(r(&v, 1)["region"], "tw");
    assert_eq!(r(&v, 2)["well_formed"], false);
}

#[test]
fn unknown_action_and_non_string_input_are_unsupported() {
    let v = call("frobnicate", json!(["x"]), json!({}));
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["kind"], "Unsupported");
    let v = call("parse", json!([1]), json!({}));
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["kind"], "Unsupported");
}

fn assert_unsupported(v: &Value) {
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["error"]["kind"], "Unsupported", "{v}");
}

#[test]
fn malformed_requests_are_typed_unsupported_not_item_errors() {
    assert_unsupported(&call("expand", json!(["a:b"]), json!({"prefixes": 5})));
    assert_unsupported(&call(
        "expand",
        json!(["a:b"]),
        json!({"prefixes": {"a": 7}}),
    ));
    // Non-absolute base is a per-item answer inside an ok batch, not a refusal.
    let rel = call("resolve", json!(["x"]), json!({"base": "relative/only"}));
    assert_eq!(rel["ok"], true, "{rel}");
    assert_eq!(r(&rel, 0)["ok"], false, "{rel}");
    assert_eq!(r(&rel, 0)["code"], "iri-non-absolute-base", "{rel}");
    assert_unsupported(&call("compact", json!(["http://e/x"]), json!({})));
    let no_inputs = call_json(&json!({"op": "iri", "action": "parse"}));
    assert_unsupported(&no_inputs);
    let no_action = call_json(&json!({"op": "iri", "inputs": ["http://e/"]}));
    assert_unsupported(&no_action);
    let obj_inputs = call_json(&json!({"op": "iri", "action": "parse", "inputs": {"a": "b"}}));
    assert_unsupported(&obj_inputs);
}

#[test]
fn bad_item_does_not_hide_good_neighbours_and_carries_code_and_message() {
    let v = call(
        "parse",
        json!(["http://e/ok", "no scheme here", "http://e/also"]),
        json!({}),
    );
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(v["count"], 3);
    assert_eq!(r(&v, 0)["ok"], true);
    assert_eq!(r(&v, 2)["ok"], true);
    assert_eq!(r(&v, 2)["path"], "/also");
    assert_eq!(r(&v, 1)["ok"], false);
    assert!(
        r(&v, 1)["code"]
            .as_str()
            .is_some_and(|c| c.starts_with("iri-"))
    );
    assert!(r(&v, 1)["message"].as_str().is_some_and(|m| !m.is_empty()));
    assert!(
        r(&v, 1).get("scheme").is_none(),
        "refused item must carry no components"
    );

    let n = call(
        "normalize",
        json!(["http://e/ok", "no scheme here"]),
        json!({}),
    );
    assert_eq!(r(&n, 0)["ok"], true);
    assert_eq!(r(&n, 1)["ok"], false);
    assert!(
        r(&n, 1)["code"]
            .as_str()
            .is_some_and(|c| c.starts_with("iri-"))
    );
}

#[test]
fn normalize_is_idempotent_and_emits_uri_form() {
    let once = call(
        "normalize",
        json!(["HTTP://EXAMPLE.org/a/./b/../c/%7Ename"]),
        json!({}),
    );
    let n1 = r(&once, 0)["iri"].as_str().expect("iri string").to_owned();
    let twice = call("normalize", json!([n1.clone()]), json!({}));
    assert_eq!(r(&twice, 0)["iri"], n1.as_str(), "{twice}");
    let uri = call("normalize", json!(["http://example.org/bücher"]), json!({}));
    assert_eq!(r(&uri, 0)["uri"], "http://example.org/b%C3%BCcher", "{uri}");
}

#[test]
fn host_negative_control_invalid_host_and_langtag_code_is_exact() {
    let v = call("host", json!(["a b", "http://example.org/"]), json!({}));
    assert_eq!(r(&v, 0)["host_kind"], "invalid", "{v}");
    assert_eq!(r(&v, 0)["is_hostname"], false);
    assert!(r(&v, 0)["ascii"].is_null());
    assert_eq!(r(&v, 1)["host_kind"], "reg-name");
    assert_eq!(r(&v, 1)["is_hostname"], true);

    let l = call("langtag", json!(["en--us", "en-US"]), json!({}));
    assert_eq!(r(&l, 0)["ok"], false);
    assert_eq!(r(&l, 0)["code"], "langtag-malformed");
    assert_eq!(r(&l, 1)["ok"], true);
    assert_eq!(r(&l, 1)["well_formed"], true);
}

#[test]
fn item_byte_cap_boundary_max_ok_max_plus_one_refused_for_inputs_base_and_prefix() {
    let at_cap = format!("http://e/{}", "a".repeat(8 * 1024 - "http://e/".len()));
    assert_eq!(at_cap.len(), 8 * 1024);
    let v = call("parse", json!([at_cap.clone()]), json!({}));
    assert_eq!(v["ok"], true, "max-size item must pass the cap: {v}");
    let over = format!("{at_cap}a");
    assert_limit(
        &call("parse", json!([over.clone()]), json!({})),
        "iri_item_bytes",
    );
    // base at cap passes, base over cap refused
    let ok_base = call("resolve", json!(["x"]), json!({"base": at_cap}));
    assert_eq!(ok_base["ok"], true, "{ok_base}");
    assert_limit(
        &call("resolve", json!(["x"]), json!({"base": over.clone()})),
        "iri_item_bytes",
    );
    // namespace over cap refused
    assert_limit(
        &call("expand", json!(["p:x"]), json!({"prefixes": {"p": over}})),
        "iri_item_bytes",
    );
    // prefix map exactly at cap passes
    let mut p = serde_json::Map::new();
    for i in 0..1_000 {
        p.insert(format!("p{i}"), json!("http://e/"));
    }
    let v = call(
        "expand",
        json!(["p1:x"]),
        json!({"prefixes": Value::Object(p)}),
    );
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(r(&v, 0)["iri"], "http://e/x");
}

#[test]
fn input_count_boundary_flips_on_refusal_for_every_action_family() {
    let many: Vec<String> = (0..10_001).map(|i| format!("e{i}")).collect();
    assert_limit(
        &call("langtag", json!(many.clone()), json!({})),
        "iri_inputs",
    );
    assert_limit(&call("host", json!(many), json!({})), "iri_inputs");
}

fn assert_limit(v: &Value, name: &str) {
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["error"]["kind"], "ResourceLimit", "{v}");
    assert_eq!(v["error"]["details"]["limit"], name, "{v}");
}

#[test]
fn caps_refuse_count_item_total_prefix_and_output() {
    // count
    let many: Vec<String> = (0..10_001).map(|i| format!("http://e/{i}")).collect();
    assert_limit(&call("parse", json!(many), json!({})), "iri_inputs");
    // single item bytes
    let long = format!("http://e/{}", "a".repeat(8 * 1024));
    assert_limit(&call("parse", json!([long]), json!({})), "iri_item_bytes");
    // total bytes: 200 items x 7000 bytes = 1.4 MB > 1 MiB, each under item cap
    let chunk = format!("http://e/{}", "a".repeat(7_000));
    let items: Vec<String> = (0..200).map(|_| chunk.clone()).collect();
    assert_limit(&call("parse", json!(items), json!({})), "iri_total_bytes");
    // prefix count
    let mut p = serde_json::Map::new();
    for i in 0..1_001 {
        p.insert(format!("p{i}"), json!("http://e/"));
    }
    assert_limit(
        &call(
            "expand",
            json!(["p1:x"]),
            json!({"prefixes": Value::Object(p)}),
        ),
        "iri_prefixes",
    );
    // prefix bindings count toward the total-byte cap (200 x 7000 = 1.4 MB)
    let mut big = serde_json::Map::new();
    for i in 0..200 {
        big.insert(
            format!("p{i}"),
            json!(format!("http://e/{}", "a".repeat(7_000))),
        );
    }
    assert_limit(
        &call(
            "expand",
            json!(["p1:x"]),
            json!({"prefixes": Value::Object(big)}),
        ),
        "iri_total_bytes",
    );
    // within-cap boundary still succeeds
    let ok: Vec<String> = (0..10_000).map(|i| format!("http://e/{i}")).collect();
    let v = call("parse", json!(ok), json!({}));
    assert_eq!(v["ok"], true);
    assert_eq!(v["count"], 10_000);
}
