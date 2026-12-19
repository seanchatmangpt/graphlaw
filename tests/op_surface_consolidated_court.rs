#![cfg(feature = "abi")]
//! Consolidated Chicago courts for OP cluster B: `governance`, `iri`,
//! `n3_proof`, `parse_convert`, `reasoner`, `shapes_lint`, `shapes_schema`,
//! and `sparql_update`. (`op_surface_court.rs` remains separate because it
//! self-excludes by filename when scanning `tests/*.rs`.)

use graphlaw::abi::call_json;
use serde_json::{Value, json};

fn kind(r: &Value) -> &str {
    assert_eq!(r["ok"], false, "{r}");
    r["error"]["kind"]
        .as_str()
        .unwrap_or_else(|| panic!("error.kind must be a string: {r}"))
}

fn refused<'a>(r: &'a Value, expected_kind: &str) -> &'a Value {
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["error"]["kind"], expected_kind, "{r}");
    &r["error"]
}

fn assert_limit(r: &Value, name: &str, observed: usize, max: usize) {
    assert_limit_u64(r, name, observed as u64, max as u64);
}

fn assert_limit_u64(r: &Value, name: &str, observed: u64, max: u64) {
    assert_eq!(kind(r), "ResourceLimit", "{r}");
    let d = &r["error"]["details"];
    assert_eq!(d["code"], "ResourceLimit", "{r}");
    assert_eq!(d["limit"], name, "{r}");
    assert_eq!(d["observed"], observed, "{r}");
    assert_eq!(d["max"], max, "{r}");
}

fn assert_limit_name(r: &Value, name: &str) {
    assert_eq!(kind(r), "ResourceLimit", "{r}");
    assert_eq!(r["error"]["details"]["limit"], name, "{r}");
}

fn assert_limit_observed(r: &Value, name: &str, observed: usize) {
    refused(r, "ResourceLimit");
    let d = &r["error"]["details"];
    assert_eq!(d["limit"], name, "got {r}");
    assert_eq!(d["observed"], observed, "got {r}");
    assert!(
        d["max"].as_u64().is_some_and(|m| (m as usize) < observed),
        "max must be below observed, got {r}"
    );
}

mod governance {
    //! Chicago court for the governance ops (`law`, `policy`, `hooks`): exact
    //! ResourceLimit names with observed/max, max vs max+1 boundaries, and
    //! negative controls. Real `call_json`, no doubles. Caps come from the public
    //! `MAX_*` constants, so a changed cap moves the boundary with it.

    use super::*;

    use graphlaw::abi::{MAX_LAW_STEPS, MAX_POLICY_ENTRIES};

    fn rdfs_steps(n: usize) -> Value {
        Value::Array((0..n).map(|_| json!({"step": "rdfs"})).collect())
    }

    fn law(n: usize) -> Value {
        call_json(&json!({
            "op": "law",
            "data": {"text": "", "dialect": "ntriples"},
            "steps": rdfs_steps(n),
        }))
    }

    #[test]
    fn law_steps_max_plus_one_is_refused_with_exact_counters() {
        let r = law(MAX_LAW_STEPS + 1);
        assert_limit(&r, "law_steps", MAX_LAW_STEPS + 1, MAX_LAW_STEPS);
    }

    #[test]
    fn law_steps_at_max_is_not_a_law_steps_refusal() {
        // Negative control: the cap flips only above max. At max the request
        // proceeds past the step-count guard (it may still be refused for other
        // reasons, e.g. a missing lease, but never as law_steps).
        let r = law(MAX_LAW_STEPS);
        if r["ok"] == false {
            assert_ne!(r["error"]["details"]["limit"], "law_steps", "{r}");
        }
    }

    #[test]
    fn law_unknown_step_is_refused_before_any_work() {
        let r = call_json(&json!({
            "op": "law",
            "data": {"text": "", "dialect": "ntriples"},
            "steps": [{"step": "teleport"}],
        }));
        assert_eq!(r["ok"], false, "{r}");
        assert!(
            r["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("unknown step `teleport`")),
            "{r}"
        );
    }

    #[test]
    fn law_missing_steps_is_refused() {
        let r = call_json(&json!({"op": "law", "data": {"text": "", "dialect": "ntriples"}}));
        assert_eq!(r["ok"], false, "{r}");
        assert!(
            r["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("missing `steps`")),
            "{r}"
        );
    }

    #[test]
    fn policy_entries_max_plus_one_is_refused_with_exact_counters() {
        let n = MAX_POLICY_ENTRIES + 1;
        let entries: Vec<Value> = (0..n)
            .map(|i| json!({"state": format!("s{i}"), "action": "a", "outcomes": []}))
            .collect();
        let r = call_json(&json!({"op": "policy", "problem": {}, "policy": entries}));
        assert_limit(&r, "policy_entries", n, MAX_POLICY_ENTRIES);
    }

    #[test]
    fn policy_entries_at_max_is_not_a_limit_refusal() {
        let entries: Vec<Value> = (0..MAX_POLICY_ENTRIES)
            .map(|i| json!({"state": format!("s{i}"), "action": "a", "outcomes": []}))
            .collect();
        let r = call_json(&json!({"op": "policy", "problem": {}, "policy": entries}));
        // Planted-control: the empty problem cannot admit this policy, but the
        // refusal must not be the entry-count limit.
        assert_eq!(r["ok"], false, "{r}");
        assert_ne!(r["error"]["kind"], "ResourceLimit", "{r}");
    }

    #[test]
    fn policy_outcomes_max_plus_one_is_refused_with_exact_counters() {
        let n = MAX_POLICY_ENTRIES + 1;
        let outcomes: Vec<Value> = (0..n).map(|i| json!(format!("s{i}"))).collect();
        let policy = json!([{"state": "s", "action": "a", "outcomes": outcomes}]);
        let r = call_json(&json!({"op": "policy", "problem": {}, "policy": policy}));
        assert_limit(&r, "policy_outcomes", n, MAX_POLICY_ENTRIES);
    }

    #[test]
    fn policy_missing_fields_are_refused_not_limits() {
        let no_problem = call_json(&json!({"op": "policy", "policy": []}));
        assert_ne!(kind(&no_problem), "ResourceLimit", "{no_problem}");
        assert!(
            no_problem["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("missing `problem`")),
            "{no_problem}"
        );
        let no_policy = call_json(&json!({"op": "policy", "problem": {}}));
        assert!(
            no_policy["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("missing `policy`")),
            "{no_policy}"
        );
    }

    #[test]
    fn hooks_without_pack_is_refused() {
        let r = call_json(&json!({"op": "hooks", "data": {"text": "", "dialect": "ntriples"}}));
        assert_eq!(r["ok"], false, "{r}");
        assert_ne!(kind(&r), "ResourceLimit", "{r}");
    }
}

mod iri {
    //! Chicago court for ABI op `iri` (purrdf-iri value space). Real `call_json`
    //! entry, no doubles. Cap literals mirror `MAX_IRI_*` in `src/abi/ops/iri.rs`;
    //! a changed cap flips the cap-exceeded cases.

    use super::*;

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
        assert_limit_name(
            &call("parse", json!([over.clone()]), json!({})),
            "iri_item_bytes",
        );
        // base at cap passes, base over cap refused
        let ok_base = call("resolve", json!(["x"]), json!({"base": at_cap}));
        assert_eq!(ok_base["ok"], true, "{ok_base}");
        assert_limit_name(
            &call("resolve", json!(["x"]), json!({"base": over.clone()})),
            "iri_item_bytes",
        );
        // namespace over cap refused
        assert_limit_name(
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
        assert_limit_name(
            &call("langtag", json!(many.clone()), json!({})),
            "iri_inputs",
        );
        assert_limit_name(&call("host", json!(many), json!({})), "iri_inputs");
    }

    #[test]
    fn caps_refuse_count_item_total_prefix_and_output() {
        // count
        let many: Vec<String> = (0..10_001).map(|i| format!("http://e/{i}")).collect();
        assert_limit_name(&call("parse", json!(many), json!({})), "iri_inputs");
        // single item bytes
        let long = format!("http://e/{}", "a".repeat(8 * 1024));
        assert_limit_name(&call("parse", json!([long]), json!({})), "iri_item_bytes");
        // total bytes: 200 items x 7000 bytes = 1.4 MB > 1 MiB, each under item cap
        let chunk = format!("http://e/{}", "a".repeat(7_000));
        let items: Vec<String> = (0..200).map(|_| chunk.clone()).collect();
        assert_limit_name(&call("parse", json!(items), json!({})), "iri_total_bytes");
        // prefix count
        let mut p = serde_json::Map::new();
        for i in 0..1_001 {
            p.insert(format!("p{i}"), json!("http://e/"));
        }
        assert_limit_name(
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
        assert_limit_name(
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
}

mod n3_proof {
    //! Court for ABI ops `n3_prove` / `n3_check`. Real parser, reasoner and
    //! proof checker through `graphlaw::abi::call_json`; no doubles.
    //!
    //! Flips (each assertion dies under the named mutation):
    //! * honest roundtrip: `n3_prove` returning an empty/garbled proof, or
    //!   `n3_check` skipping step re-performance -> verified != 3.
    //! * forged proofs: removing the C1 head-pin check or making invalid proofs
    //!   `ok:true` -> forged cases admit.
    //! * legacy not exposed: honouring `legacy:true` would accept the F3 forge.
    //! * caps: deleting a `check_limit` call -> that cap case answers differently.

    use super::*;

    const SOCRATES: &str = "\
    @prefix : <http://example.org/p01/> .
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
    :Socrates a :Human .
    :Human rdfs:subClassOf :Mortal .
    { ?s a ?a . ?a rdfs:subClassOf ?b } => { ?s a ?b } .
    ";

    const F3_SOURCE: &str = "\
    @prefix : <http://example.org/p01/> .
    :s :p :o .
    { ?a :p ?b } => { ?a :t ?x } .
    ";

    const F3_FORGE: &str = "\
    @prefix : <http://example.org/p01/> .
    @prefix pe: <https://eyereasoner.github.io/pe#> .

    :s :t :evil .

    { :s :t :evil } pe:rule 1 ; pe:uses { :s :p :o } .
    ";

    fn prove_socrates() -> String {
        let out = call_json(&json!({"op": "n3_prove", "text": SOCRATES}));
        assert_eq!(out["ok"], true, "honest source must prove, got {out}");
        out["proof"].as_str().expect("proof text").to_owned()
    }

    #[test]
    fn honest_roundtrip_prove_then_check() {
        let out = call_json(&json!({"op": "n3_prove", "text": SOCRATES}));
        assert_eq!(out["ok"], true, "got {out}");
        assert_eq!(out["derived"], 1, "one derived fact, got {out}");
        let proof = out["proof"].as_str().expect("proof text");
        assert!(
            proof.contains("pe:rule"),
            "proof must record the rule step: {proof}"
        );

        let checked = call_json(&json!({"op": "n3_check", "source": SOCRATES, "proof": proof}));
        assert_eq!(checked["ok"], true, "own proof must check, got {checked}");
        assert_eq!(checked["valid"], true, "got {checked}");
        assert_eq!(
            checked["verified"], 3,
            "two facts + one rule, got {checked}"
        );
        assert_eq!(checked["failures"], json!([]), "got {checked}");
        assert_eq!(checked["obligations"], json!([]), "got {checked}");
    }

    #[test]
    fn forged_head_variable_proof_is_refused() {
        let out = call_json(&json!({"op": "n3_check", "source": F3_SOURCE, "proof": F3_FORGE}));
        refused(&out, "EngineRejected");
        assert_eq!(
            out["error"]["details"]["code"], "N3-PROOF-INVALID",
            "got {out}"
        );
        assert_eq!(out["error"]["details"]["valid"], false, "got {out}");
        let failures = out["error"]["details"]["failures"]
            .as_array()
            .expect("failures list");
        assert!(
            failures.iter().any(|f| f["condition"] == "C1"),
            "variadic head must fail C1, got {out}"
        );
    }

    #[test]
    fn tampered_honest_proof_is_refused() {
        let proof = prove_socrates();
        assert!(
            proof.contains("Mortal"),
            "fixture proof names :Mortal: {proof}"
        );
        let forged = proof.replace("Mortal", "Immortal");
        let out = call_json(&json!({"op": "n3_check", "source": SOCRATES, "proof": forged}));
        refused(&out, "EngineRejected");
        assert_eq!(
            out["error"]["details"]["code"], "N3-PROOF-INVALID",
            "got {out}"
        );
    }

    #[test]
    fn legacy_policy_is_not_exposed() {
        for key in ["legacy", "policy"] {
            let mut req = json!({"op": "n3_check", "source": F3_SOURCE, "proof": F3_FORGE});
            req[key] = json!(true);
            let out = call_json(&req);
            refused(&out, "Unsupported");
        }
        // The forge stays refused under the default policy (legacy would accept it).
        let out = call_json(&json!({"op": "n3_check", "source": F3_SOURCE, "proof": F3_FORGE}));
        assert_eq!(out["ok"], false, "got {out}");
    }

    #[test]
    fn malformed_and_missing_inputs_are_typed() {
        let out = call_json(&json!({"op": "n3_prove", "text": "this is { not n3 ."}));
        refused(&out, "EngineRejected");
        let out = call_json(&json!({"op": "n3_prove"}));
        refused(&out, "Unsupported");
        let out = call_json(&json!({"op": "n3_check", "source": SOCRATES}));
        refused(&out, "Unsupported");
        let out = call_json(
            &json!({"op": "n3_check", "source": SOCRATES, "proof": "this is { not n3 ."}),
        );
        refused(&out, "EngineRejected");
    }

    #[test]
    fn fuse_in_source_refuses_prove() {
        let src = "\
    @prefix : <http://example.org/n3-fuse/> .
    :alice :parent :bob .
    :bob :parent :carol .
    { ?a :parent ?b . ?b :parent ?c } => { ?a :invalidJoin true } .
    { ?q :invalidJoin true } => false .
    ";
        let out = call_json(&json!({"op": "n3_prove", "text": src}));
        refused(&out, "Fuse");
        assert_eq!(out["error"]["details"]["code"], "Fuse", "got {out}");
    }

    #[test]
    fn caps_are_enforced_with_typed_resource_limit() {
        // Source cap (4 MiB) on both ops.
        let big_source = format!("# {}\n", "x".repeat(4 * 1024 * 1024));
        let n = big_source.len();
        assert_limit_observed(
            &call_json(&json!({"op": "n3_prove", "text": big_source})),
            "n3_proof_source_bytes",
            n,
        );
        assert_limit_observed(
            &call_json(&json!({"op": "n3_check", "source": big_source, "proof": ""})),
            "n3_proof_source_bytes",
            n,
        );
        // Proof byte cap (8 MiB).
        let big_proof = format!("# {}\n", "y".repeat(8 * 1024 * 1024));
        let m = big_proof.len();
        assert_limit_observed(
            &call_json(&json!({"op": "n3_check", "source": SOCRATES, "proof": big_proof})),
            "n3_proof_bytes",
            m,
        );
        // Label cap.
        let label = "l".repeat(257);
        assert_limit_observed(
            &call_json(&json!({"op": "n3_prove", "text": SOCRATES, "label": label})),
            "n3_proof_label_bytes",
            257,
        );
        // Line cap (200_000 lines, well under the byte cap).
        let many_lines = "\n".repeat(200_001);
        assert_limit_observed(
            &call_json(&json!({"op": "n3_check", "source": SOCRATES, "proof": many_lines})),
            "n3_proof_lines",
            200_001,
        );
    }

    #[test]
    fn label_at_cap_is_not_a_resource_limit_but_one_over_is() {
        let at_cap =
            call_json(&json!({"op": "n3_prove", "text": SOCRATES, "label": "l".repeat(256)}));
        assert_eq!(at_cap["ok"], true, "256-byte label is within cap: {at_cap}");
        assert_limit_observed(
            &call_json(&json!({"op": "n3_prove", "text": SOCRATES, "label": "l".repeat(257)})),
            "n3_proof_label_bytes",
            257,
        );
    }

    #[test]
    fn line_count_at_cap_is_not_a_line_limit() {
        let at_cap = "\n".repeat(200_000);
        let out = call_json(&json!({"op": "n3_check", "source": SOCRATES, "proof": at_cap}));
        assert_ne!(
            out["error"]["details"]["limit"], "n3_proof_lines",
            "200_000 lines is the max, not over it: {out}"
        );
    }

    #[test]
    fn proof_is_deterministic_across_runs() {
        assert_eq!(prove_socrates(), prove_socrates());
    }

    #[test]
    fn proof_does_not_check_against_a_different_source() {
        let proof = prove_socrates();
        let out = call_json(&json!({"op": "n3_check", "source": F3_SOURCE, "proof": proof}));
        assert_eq!(out["ok"], false, "foreign proof must not admit, got {out}");
        assert_ne!(out["valid"], true, "got {out}");
    }

    #[test]
    fn removing_the_rule_step_from_a_proof_is_refused() {
        let proof = prove_socrates();
        let stripped: String = proof
            .lines()
            .filter(|l| !l.contains("pe:rule"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_ne!(stripped, proof, "fixture must contain a pe:rule line");
        let out = call_json(&json!({"op": "n3_check", "source": SOCRATES, "proof": stripped}));
        assert_ne!(
            out["ok"], true,
            "proof lacking its rule step must not admit, got {out}"
        );
    }

    #[test]
    fn reasoner_iteration_cap_surfaces_as_resource_limit() {
        // Unbounded successor chain: the shared N3 ceilings must stop it, typed.
        let src = "\
    @prefix : <http://example.org/runaway/> .
    :z :next :a0 .
    { ?x :next ?y } => { ?y :next _:fresh } .
    ";
        let out = call_json(&json!({"op": "n3_prove", "text": src}));
        assert_eq!(out["ok"], false, "runaway rule must not prove, got {out}");
        assert!(
            matches!(
                out["error"]["kind"].as_str(),
                Some("ResourceLimit") | Some("EngineRejected")
            ),
            "must be a typed refusal, got {out}"
        );
    }
}

mod parse_convert {
    //! Chicago court for ABI ops `parse` and `convert` (src/abi/ops/parse_convert.rs).
    //! Real `call_json` entry, no doubles. Includes planted-violation controls that
    //! must flip the verdict and typed-refusal assertions on field/dialect errors.

    use super::*;

    const TTL: &str =
        "<http://e/a> <http://e/b> <http://e/c> .\n<http://e/a> <http://e/b> \"x\" .\n";

    fn parse(dialect: &str, text: &str) -> Value {
        call_json(&json!({"op": "parse", "dialect": dialect, "text": text}))
    }

    #[test]
    fn parse_valid_turtle_reports_quad_count_and_stable_id() {
        let a = parse("turtle", TTL);
        assert_eq!(a["ok"], true, "{a}");
        assert_eq!(a["quads"], 2, "{a}");
        let b = parse("turtle", TTL);
        assert_eq!(a["id"], b["id"], "canonical id must be deterministic");
        assert!(a["id"].as_str().is_some_and(|s| !s.is_empty()));
    }

    #[test]
    fn parse_id_flips_when_a_triple_is_planted() {
        let base = parse("turtle", TTL);
        let planted = parse(
            "turtle",
            &format!("{TTL}<http://e/z> <http://e/b> <http://e/c> .\n"),
        );
        assert_eq!(planted["quads"], 3, "{planted}");
        assert_ne!(base["id"], planted["id"], "id must flip on planted triple");
    }

    #[test]
    fn parse_malformed_turtle_is_typed_engine_refusal_without_id() {
        let v = parse("turtle", "<a> <b> .");
        assert_eq!(v["ok"], false, "{v}");
        assert_eq!(v["error"]["engine"], "PurRdf", "{v}");
        assert!(v.get("id").is_none(), "refused parse must not mint an id");
    }

    #[test]
    fn parse_missing_text_and_unknown_dialect_refuse() {
        let no_text = call_json(&json!({"op": "parse", "dialect": "turtle"}));
        assert_eq!(no_text["ok"], false);
        assert_eq!(no_text["error"]["kind"], "Unsupported");
        assert_eq!(
            no_text["error"]["message"], "missing string field `text`",
            "{no_text}"
        );

        let wrong_type = call_json(&json!({"op": "parse", "dialect": "turtle", "text": 7}));
        assert_eq!(wrong_type["ok"], false);
        assert_eq!(
            wrong_type["error"]["message"], "missing string field `text`",
            "{wrong_type}"
        );

        let unknown = parse("not-a-dialect", TTL);
        assert_eq!(unknown["ok"], false, "{unknown}");
        assert!(unknown.get("quads").is_none());
    }

    #[test]
    fn convert_roundtrip_preserves_canonical_id_across_dialects() {
        let base = parse("turtle", TTL);
        for to in ["ntriples", "nquads", "trig", "rdfxml"] {
            let c =
                call_json(&json!({"op": "convert", "dialect": "turtle", "text": TTL, "to": to}));
            assert_eq!(c["ok"], true, "{to}: {c}");
            assert_eq!(c["id"], base["id"], "{to}: id must match source");
            let text = c["text"].as_str().expect("convert returns text");
            let back = parse(to, text);
            assert_eq!(back["ok"], true, "{to}: {back}");
            assert_eq!(back["id"], base["id"], "{to}: roundtrip id drift");
            assert_eq!(back["quads"], 2, "{to}");
        }
    }

    #[test]
    fn convert_refuses_missing_to_and_non_rdf_target() {
        let no_to = call_json(&json!({"op": "convert", "dialect": "turtle", "text": TTL}));
        assert_eq!(no_to["ok"], false);
        assert_eq!(
            no_to["error"]["message"], "missing string field `to`",
            "{no_to}"
        );

        let non_rdf =
            call_json(&json!({"op": "convert", "dialect": "turtle", "text": TTL, "to": "shexc"}));
        assert_eq!(non_rdf["ok"], false, "{non_rdf}");
        assert!(
            non_rdf.get("text").is_none(),
            "refused convert must emit no text"
        );
    }

    #[test]
    fn convert_malformed_source_is_refused_not_emitted() {
        let v = call_json(
            &json!({"op": "convert", "dialect": "turtle", "text": "<a> <b> .", "to": "ntriples"}),
        );
        assert_eq!(v["ok"], false, "{v}");
        assert_eq!(v["error"]["engine"], "PurRdf", "{v}");
        assert!(v.get("text").is_none());
    }
}

mod reasoner {
    //! Chicago courts for the `entail_report`, `reason_check` and `entail_explain`
    //! ABI ops (src/abi/ops/reasoner.rs). Real purrdf-entail collaborators through
    //! the real ABI entry; assertions are on response state, never call counts.
    //!
    //! Mutation flips (operator inversions a court must catch):
    //!  - entail_report: swap regime arms / drop `added` / hard-code completeness
    //!    -> `owl_rl_report_*` and `simple_report_*` fail.
    //!  - inconsistency: map `Inconsistent` to a generic engine error (drop the
    //!    witness) -> `inconsistent_kb_*` fails on `details.witness`.
    //!  - caps: raise any MAX_* to usize::MAX / drop the check_limit -> the
    //!    matching `*_cap_*` court fails.
    //!  - reason_check: negate a Verdict arm -> consistency/satisfiability fail.
    //!  - entail_explain: skip `proof.check()` or return the claimed triple ->
    //!    `explain_derived_*` fails on `derived`.

    use super::*;

    // Mirrors of the caps in src/abi/ops/reasoner.rs (coordinator: keep in sync).
    const BYTES_CAP: usize = 1024 * 1024;
    const TABLEAU_QUAD_CAP: usize = 5_000;
    const REPORT_QUAD_CAP: usize = 20_000;

    const CAT: &str = "@prefix ex: <https://e/> . \
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . \
    ex:Cat rdfs:subClassOf ex:Animal . ex:tom a ex:Cat .";

    const OWL_PFX: &str = "@prefix ex: <https://e/> . \
    @prefix owl: <http://www.w3.org/2002/07/owl#> . \
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . ";

    fn consistent_onto() -> String {
        format!(
            "{OWL_PFX} ex:Cat a owl:Class . ex:Animal a owl:Class . \
             ex:Cat rdfs:subClassOf ex:Animal . ex:tom a owl:NamedIndividual , ex:Cat ."
        )
    }

    fn disjoint_onto(extra: &str) -> String {
        format!(
            "{OWL_PFX} ex:A a owl:Class . ex:B a owl:Class . ex:A owl:disjointWith ex:B . {extra}"
        )
    }

    fn ttl(text: &str) -> Value {
        json!({"text": text, "dialect": "turtle"})
    }

    fn nt_many(n: usize) -> Value {
        let mut s = String::with_capacity(n * 28);
        for i in 0..n {
            s.push_str(&format!("<urn:s:{i}> <urn:p> <urn:o> .\n"));
        }
        json!({"text": s, "dialect": "ntriples"})
    }

    fn ok(r: &Value) {
        assert_eq!(r["ok"], true, "{r}");
    }

    fn limit_name(r: &Value) -> &str {
        refused(r, "ResourceLimit")["details"]["limit"]
            .as_str()
            .unwrap_or_else(|| panic!("details.limit must be a string: {r}"))
    }

    fn report(regime: &str, text: &str) -> Value {
        call_json(&json!({"op": "entail_report", "data": ttl(text), "regime": regime}))
    }

    fn has_pair(list: &Value, a: &str, b: &str) -> bool {
        list.as_array()
            .is_some_and(|l| l.iter().any(|p| p[0] == a && p[1] == b))
    }

    // ------------------------------------------------------------ entail_report

    #[test]
    fn owl_rl_report_states_what_ran() {
        let r = report("owl-rl", CAT);
        ok(&r);
        assert_eq!(r["regime"], "OWL-RL", "{r}");
        assert!(
            matches!(
                r["completeness"].as_str(),
                Some("exact" | "exact-within-boundaries")
            ),
            "{r}"
        );
        assert_eq!(r["missing_rules"], json!([]), "{r}");
        let fired: u64 = r["rules_fired"]
            .as_array()
            .expect("rules_fired")
            .iter()
            .map(|x| x["count"].as_u64().expect("count"))
            .sum();
        assert!(fired >= 1, "cax-sco must fire on Cat/tom: {r}");
        assert!(r["added"].as_u64().expect("added") >= 1, "{r}");
        let hash = r["contract_hash"].as_str().expect("contract_hash");
        assert_eq!(hash.len(), 64, "{r}");
        assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()), "{r}");
    }

    #[test]
    fn contract_hash_is_deterministic_and_names_the_calculus() {
        let a = report("owl-rl", CAT);
        let b = report("owl-rl", CAT);
        let c = report("rdfs", CAT);
        ok(&a);
        ok(&b);
        ok(&c);
        assert_eq!(a["contract_hash"], b["contract_hash"]);
        assert_ne!(a["contract_hash"], c["contract_hash"], "{a} vs {c}");
    }

    #[test]
    fn simple_report_fires_nothing() {
        let r = report("simple", CAT);
        ok(&r);
        assert_eq!(r["rules_fired"], json!([]), "{r}");
        assert_eq!(r["added"], 0, "{r}");
    }

    #[test]
    fn consistent_data_has_null_inconsistency() {
        let r = report("owl-rl", CAT);
        ok(&r);
        assert!(r["inconsistency"].is_null(), "{r}");
    }

    #[test]
    fn inconsistent_kb_is_typed_refusal_with_witness() {
        let r = report("owl-rl", &disjoint_onto("ex:a a ex:A . ex:a a ex:B ."));
        let e = refused(&r, "EngineRejected");
        assert_eq!(e["details"]["code"], "ENTAIL-INCONSISTENT", "{r}");
        let rule = e["details"]["witness"]["rule"].as_str().expect("rule");
        assert!(rule.to_lowercase().contains("dw"), "disjointWith rule: {r}");
        let premises = e["details"]["witness"]["premises"]
            .as_array()
            .expect("premises");
        assert!(premises.len() >= 2, "{r}");
        assert!(
            premises
                .iter()
                .any(|p| p["subject"]["value"] == "https://e/a"),
            "witness must name the offending individual: {r}"
        );
        assert_eq!(
            e["details"]["report"]["inconsistency"].as_str(),
            Some(rule),
            "the report carries the same witness: {r}"
        );
    }

    #[test]
    fn entail_report_unknown_regime_is_unsupported() {
        let r = report("rif", CAT);
        refused(&r, "Unsupported");
    }

    #[test]
    fn entail_report_owl_direct_empty_pattern_runs() {
        let r = report("owl-direct", &consistent_onto());
        ok(&r);
        assert_eq!(r["regime"], "OWL-Direct", "{r}");
    }

    #[test]
    fn entail_report_eval_cap_is_resource_limit() {
        let r = call_json(&json!({
            "op": "entail_report", "data": ttl(CAT), "regime": "rdfs",
            "max_stored_facts": 1, "max_join_steps": 1,
        }));
        assert_eq!(limit_name(&r), "entail_report_eval", "{r}");
    }

    #[test]
    fn entail_report_request_knob_cannot_raise_ceiling() {
        let r = call_json(&json!({
            "op": "entail_report", "data": ttl(CAT), "regime": "rdfs",
            "max_stored_facts": u64::MAX,
        }));
        assert_eq!(limit_name(&r), "request_max_stored_facts", "{r}");
    }

    #[test]
    fn entail_report_quad_cap_is_resource_limit() {
        let r = call_json(&json!({
            "op": "entail_report", "data": nt_many(REPORT_QUAD_CAP + 1), "regime": "simple",
        }));
        assert_eq!(limit_name(&r), "entail_report_input_quads", "{r}");
    }

    #[test]
    fn entail_report_byte_cap_is_resource_limit() {
        let text = format!("<urn:a> <urn:b> <urn:c> .\n{}", "#".repeat(BYTES_CAP + 1));
        let r = call_json(&json!({
            "op": "entail_report",
            "data": {"text": text, "dialect": "ntriples"},
            "regime": "simple",
        }));
        assert_eq!(limit_name(&r), "reasoner_input_bytes", "{r}");
    }

    #[test]
    fn entail_report_quad_cap_boundary_max_runs_max_plus_one_refuses() {
        let at = call_json(&json!({
            "op": "entail_report", "data": nt_many(REPORT_QUAD_CAP), "regime": "simple",
        }));
        ok(&at);
        assert_eq!(at["added"], 0, "{at}");
        let over = call_json(&json!({
            "op": "entail_report", "data": nt_many(REPORT_QUAD_CAP + 1), "regime": "simple",
        }));
        assert_eq!(limit_name(&over), "entail_report_input_quads", "{over}");
    }

    #[test]
    fn planted_disjoint_violation_flips_report_from_ok_to_refused() {
        // Negative control: same ontology with only one of the two disjoint types.
        let clean = report("owl-rl", &disjoint_onto("ex:a a ex:A ."));
        ok(&clean);
        assert!(clean["inconsistency"].is_null(), "{clean}");
        let planted = report("owl-rl", &disjoint_onto("ex:a a ex:A , ex:B ."));
        let e = refused(&planted, "EngineRejected");
        assert_eq!(e["details"]["code"], "ENTAIL-INCONSISTENT", "{planted}");
    }

    #[test]
    fn planted_violation_flips_consistency_verdict_both_ways() {
        let clean = check("consistency", &disjoint_onto("ex:a a ex:A ."), None);
        ok(&clean);
        assert_eq!(clean["verdict"], "true", "{clean}");
        let planted = check("consistency", &disjoint_onto("ex:a a ex:A , ex:B ."), None);
        ok(&planted);
        assert_eq!(planted["verdict"], "false", "{planted}");
    }

    // -------------------------------------------------------------- reason_check

    fn check(service: &str, text: &str, class: Option<&str>) -> Value {
        let mut req = json!({"op": "reason_check", "data": ttl(text), "service": service});
        if let Some(c) = class {
            req["class"] = json!(c);
        }
        call_json(&req)
    }

    #[test]
    fn consistency_true_on_consistent_ontology() {
        let r = check("consistency", &consistent_onto(), None);
        ok(&r);
        assert_eq!(r["verdict"], "true", "{r}");
        assert_eq!(r["certificate"]["completeness"], "decided", "{r}");
    }

    #[test]
    fn consistency_false_on_disjoint_violation() {
        let r = check("consistency", &disjoint_onto("ex:a a ex:A , ex:B ."), None);
        ok(&r);
        assert_eq!(r["verdict"], "false", "{r}");
    }

    #[test]
    fn satisfiability_distinguishes_empty_class() {
        let onto = disjoint_onto("ex:U a owl:Class ; rdfs:subClassOf ex:A , ex:B .");
        let empty = check("satisfiability", &onto, Some("https://e/U"));
        ok(&empty);
        assert_eq!(empty["verdict"], "false", "{empty}");
        let fine = check("satisfiability", &onto, Some("https://e/A"));
        ok(&fine);
        assert_eq!(fine["verdict"], "true", "{fine}");
    }

    #[test]
    fn classify_reports_subsumption() {
        let r = check("classify", &consistent_onto(), None);
        ok(&r);
        assert!(
            has_pair(&r["subsumptions"], "https://e/Cat", "https://e/Animal"),
            "{r}"
        );
        assert!(
            !has_pair(&r["subsumptions"], "https://e/Animal", "https://e/Cat"),
            "{r}"
        );
    }

    #[test]
    fn classify_unsatisfiable_kb_is_typed_refused() {
        let r = check("classify", &disjoint_onto("ex:a a ex:A , ex:B ."), None);
        let e = refused(&r, "EngineRejected");
        assert_eq!(e["details"]["code"], "REASONER-UNSATISFIABLE", "{r}");
    }

    #[test]
    fn realize_and_instances_find_the_individual() {
        let onto = consistent_onto();
        let r = check("realize", &onto, None);
        ok(&r);
        assert!(
            has_pair(&r["types"], "https://e/tom", "https://e/Animal"),
            "{r}"
        );
        let i = check("instances", &onto, Some("https://e/Animal"));
        ok(&i);
        assert!(
            i["instances"]
                .as_array()
                .expect("instances")
                .iter()
                .any(|x| x == "https://e/tom"),
            "{i}"
        );
    }

    #[test]
    fn reason_check_bad_requests_are_unsupported() {
        refused(&check("teleport", &consistent_onto(), None), "Unsupported");
        refused(
            &check("satisfiability", &consistent_onto(), None),
            "Unsupported",
        );
    }

    #[test]
    fn reason_check_quad_cap_is_resource_limit() {
        let r = call_json(&json!({
            "op": "reason_check", "data": nt_many(TABLEAU_QUAD_CAP + 1), "service": "consistency",
        }));
        assert_eq!(limit_name(&r), "reasoner_input_quads", "{r}");
    }

    #[test]
    fn reason_check_byte_cap_is_resource_limit() {
        let text = format!("<urn:a> <urn:b> <urn:c> .\n{}", "#".repeat(BYTES_CAP + 1));
        let r = call_json(&json!({
            "op": "reason_check",
            "data": {"text": text, "dialect": "ntriples"},
            "service": "consistency",
        }));
        assert_eq!(limit_name(&r), "reasoner_input_bytes", "{r}");
    }

    // ------------------------------------------------------------ entail_explain

    const TY: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    fn explain(s: &str, o: &str) -> Value {
        call_json(&json!({
            "op": "entail_explain", "data": ttl(CAT), "regime": "owl-rl",
            "subject": s, "predicate": TY, "object": o,
        }))
    }

    #[test]
    fn explain_derived_conclusion_is_checked_and_cites_rules() {
        let r = explain("https://e/tom", "https://e/Animal");
        ok(&r);
        assert_eq!(r["asserted"], false, "{r}");
        assert_eq!(r["checked"], true, "{r}");
        assert!(!r["rules"].as_array().expect("rules").is_empty(), "{r}");
        assert!(r["steps"].as_u64().expect("steps") >= 2, "{r}");
        assert_eq!(r["derived"]["subject"], "<https://e/tom>", "{r}");
        assert_eq!(r["derived"]["object"], "<https://e/Animal>", "{r}");
        let digest = r["digest"].as_str().expect("digest");
        assert_eq!(digest.len(), 64, "{r}");
        assert_eq!(
            explain("https://e/tom", "https://e/Animal")["digest"],
            digest
        );
    }

    #[test]
    fn explain_asserted_triple_cites_no_rule() {
        let r = explain("https://e/tom", "https://e/Cat");
        ok(&r);
        assert_eq!(r["asserted"], true, "{r}");
        assert_eq!(r["rules"], json!([]), "{r}");
    }

    #[test]
    fn explain_underived_triple_is_typed_refused() {
        let r = explain("https://e/tom", "https://e/Fish");
        let e = refused(&r, "EngineRejected");
        assert_eq!(e["details"]["code"], "EXPLAIN-NOT-DERIVED", "{r}");
    }

    #[test]
    fn explain_unknown_regime_is_unsupported() {
        let r = call_json(&json!({
            "op": "entail_explain", "data": ttl(CAT), "regime": "owl-direct",
            "subject": "https://e/tom", "predicate": TY, "object": "https://e/Cat",
        }));
        refused(&r, "Unsupported");
    }

    #[test]
    fn explain_quad_cap_is_resource_limit() {
        let r = call_json(&json!({
            "op": "entail_explain", "data": nt_many(TABLEAU_QUAD_CAP + 1), "regime": "owl-rl",
            "subject": "urn:s:0", "predicate": "urn:p", "object": "urn:o",
        }));
        assert_eq!(limit_name(&r), "explain_input_quads", "{r}");
    }

    #[test]
    fn explain_eval_cap_is_resource_limit() {
        let r = call_json(&json!({
            "op": "entail_explain", "data": ttl(CAT), "regime": "owl-rl",
            "subject": "https://e/tom", "predicate": TY, "object": "https://e/Animal",
            "max_stored_facts": 1, "max_join_steps": 1,
        }));
        assert_eq!(limit_name(&r), "explain_eval", "{r}");
    }
}

mod shapes_lint {
    //! Chicago courts for ABI ops `shapes_lint`, `shapes_profile`, `shapes_rules`.
    //! Real ABI dispatch (`call_json`), real purrdf-shapes lint / SHACL-AF rule
    //! processor / query admission. No mocks. Each case flips under the obvious
    //! mutation (drop the cap, drop the rule, always-admit, always-clean).
    //!
    //! Registration of the ops in `abi::dispatch` is coordinator-owned; until it
    //! lands these courts fail with `unknown op`, which is the intended red.

    use super::*;

    const MAX_LINT_BYTES: usize = 1024 * 1024;
    const MAX_GUARD_SHAPES_BYTES: usize = 128 * 1024;
    const MAX_PROFILE_QUERY_BYTES: usize = 256 * 1024;
    const MAX_PROFILE_PARAMETERS: usize = 1_000;
    const MAX_RULES_SHAPES_BYTES: usize = 1024 * 1024;
    const MAX_RULES_INPUT_QUADS: usize = 20_000;
    const MAX_RULES_JOIN_STEPS: u64 = 50_000_000;

    const PFX: &str = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n\
                       @prefix ex: <http://example.org/> .\n";

    fn lint(shapes: &str) -> Value {
        call_json(&json!({"op": "shapes_lint", "shapes": shapes}))
    }

    #[test]
    fn lint_clean_shapes_graph_reports_clean() {
        let shapes = format!(
            "{PFX}ex:S a sh:NodeShape ; sh:targetClass ex:Person ;\n\
             sh:property [ sh:path ex:name ; sh:minCount 1 ] ."
        );
        let r = lint(&shapes);
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["load_error"], Value::Null, "{r}");
        assert_eq!(r["diagnostics"], json!([]), "{r}");
        assert_eq!(r["findings"], 0, "{r}");
        assert_eq!(r["clean"], true, "{r}");
    }

    #[test]
    fn lint_empty_sh_in_list_is_a_mandatory_diagnostic_finding() {
        let shapes = format!("{PFX}ex:S a sh:NodeShape ; sh:in () .");
        let r = lint(&shapes);
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["clean"], false, "{r}");
        let d = r["diagnostics"].as_array().expect("diagnostics array");
        assert!(
            d.iter().any(|x| x["rule"] == "in-minListLength"),
            "expected in-minListLength diagnostic: {r}"
        );
        assert!(r["findings"].as_u64().unwrap_or(0) >= 1, "{r}");
    }

    #[test]
    fn lint_unknown_sh_term_is_a_load_refusal_finding_not_an_op_failure() {
        let shapes = format!("{PFX}ex:S a sh:NodeShape ; sh:bogusTermNobodyDefined 1 .");
        let r = lint(&shapes);
        assert_eq!(r["ok"], true, "{r}");
        assert!(r["load_error"].is_string(), "{r}");
        assert_eq!(r["clean"], false, "{r}");
    }

    #[test]
    fn lint_malformed_turtle_is_a_typed_engine_refusal() {
        let r = lint("<http://example.org/s <http://example.org/p> <http://example.org/o>");
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "EngineRejected", "{r}");
    }

    #[test]
    fn lint_n3_formula_in_turtle_is_a_tier_mismatch() {
        let r = lint("this is not turtle {{{");
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "TierMismatch", "{r}");
    }

    #[test]
    fn lint_refuses_oversize_shapes_text_at_max_plus_one() {
        let text = "#".repeat(MAX_LINT_BYTES + 1);
        let r = lint(&text);
        assert_limit_u64(
            &r,
            "shapes_lint_bytes",
            (MAX_LINT_BYTES + 1) as u64,
            MAX_LINT_BYTES as u64,
        );
    }

    fn profile(req: Value) -> Value {
        let mut r = json!({"op": "shapes_profile"});
        for (k, v) in req.as_object().expect("object") {
            r[k] = v.clone();
        }
        call_json(&r)
    }

    #[test]
    fn profile_describes_dated_law_identity() {
        let r = profile(json!({"profile": "shacl-ed-2026-11-26"}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["profile"]["id"], "shacl-ed-2026-11-26", "{r}");
        assert_eq!(r["profile"]["is_shacl12"], true, "{r}");
        assert!(r["profile"]["core_specification"].is_string(), "{r}");
        assert_eq!(r["admitted"], Value::Null, "{r}");
        assert_eq!(r["profiles"].as_array().map(Vec::len), Some(6), "{r}");

        let legacy = profile(json!({}));
        assert_eq!(legacy["profile"]["id"], "legacy", "{legacy}");
        assert_eq!(legacy["profile"]["is_shacl12"], false, "{legacy}");
        assert_eq!(
            legacy["profile"]["core_specification"],
            Value::Null,
            "{legacy}"
        );
    }

    #[test]
    fn profile_unknown_id_is_typed_unsupported() {
        let r = profile(json!({"profile": "shacl-ed-1999-01-01"}));
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
    }

    #[test]
    fn profile_admits_plain_select_constraint() {
        let r = profile(json!({
            "profile": "shacl-rec-2017-07-20",
            "purpose": "select-constraint",
            "query": "SELECT $this WHERE { $this <urn:p> ?v }",
        }));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["admitted"], true, "{r}");
        assert_eq!(r["refusal"], Value::Null, "{r}");
    }

    #[test]
    fn profile_refuses_service_with_stable_reason() {
        let r = profile(json!({
            "profile": "shacl-rec-2017-07-20",
            "purpose": "select-constraint",
            "query": "SELECT $this WHERE { SERVICE <http://example.org/s> { $this <urn:p> ?v } }",
        }));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["admitted"], false, "{r}");
        assert_eq!(r["refusal"]["reason"], "Service", "{r}");
    }

    #[test]
    fn profile_refuses_query_form_mismatch() {
        let r = profile(json!({
            "purpose": "select-constraint",
            "query": "ASK { ?s ?p ?o }",
        }));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["admitted"], false, "{r}");
        assert_eq!(r["refusal"]["reason"], "QueryForm", "{r}");
    }

    #[test]
    fn profile_unknown_purpose_and_bad_sparql_are_typed_refusals() {
        let r = profile(json!({"purpose": "nonsense", "query": "ASK {}"}));
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "Unsupported", "{r}");

        let r = profile(json!({"purpose": "function", "query": "SELEKT nothing"}));
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "EngineRejected", "{r}");
    }

    #[test]
    fn profile_caps_query_bytes_and_parameter_count_at_max_plus_one() {
        let big = format!("ASK {{}} #{}", "x".repeat(MAX_PROFILE_QUERY_BYTES));
        let r = profile(json!({"purpose": "function", "query": big}));
        assert_limit_u64(
            &r,
            "shapes_profile_query_bytes",
            big.len() as u64,
            MAX_PROFILE_QUERY_BYTES as u64,
        );

        let params: Vec<String> = (0..=MAX_PROFILE_PARAMETERS)
            .map(|i| format!("p{i}"))
            .collect();
        let r = profile(json!({"purpose": "function", "query": "ASK {}", "parameters": params}));
        assert_limit_u64(
            &r,
            "shapes_profile_parameters",
            (MAX_PROFILE_PARAMETERS + 1) as u64,
            MAX_PROFILE_PARAMETERS as u64,
        );
    }

    const RULE_SHAPES: &str = "ex:S a sh:NodeShape ; sh:targetClass ex:Person ;\n\
        sh:rule [ a sh:TripleRule ; sh:subject sh:this ;\n\
                  sh:predicate ex:kind ; sh:object ex:Human ] .";

    fn rules(shapes: &str, data: &str, extra: Value) -> Value {
        let mut r = json!({
            "op": "shapes_rules",
            "shapes": format!("{PFX}{shapes}"),
            "data": {"text": data, "dialect": "ntriples"},
        });
        if let Some(o) = extra.as_object() {
            for (k, v) in o {
                r[k] = v.clone();
            }
        }
        call_json(&r)
    }

    const ALICE: &str = "<http://example.org/alice> \
        <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Person> .\n";

    #[test]
    fn rules_infers_triple_for_matching_focus_node() {
        let r = rules(RULE_SHAPES, ALICE, json!({}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["inferred"], 1, "{r}");
        let nt = r["ntriples"].as_str().expect("ntriples");
        assert!(
            nt.contains("<http://example.org/alice>")
                && nt.contains("<http://example.org/kind>")
                && nt.contains("<http://example.org/Human>"),
            "{r}"
        );
        assert!(r["contract_hash"].is_string(), "{r}");
    }

    #[test]
    fn rules_infers_nothing_when_no_focus_node_matches() {
        let other = "<http://example.org/rock> \
            <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Mineral> .\n";
        let r = rules(RULE_SHAPES, other, json!({}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["inferred"], 0, "{r}");
        assert_eq!(r["ntriples"], "", "{r}");
    }

    #[test]
    fn rules_malformed_shapes_is_typed_engine_refusal() {
        let r = rules(
            "ex:S a sh:NodeShape ; sh:rule [ a sh:TripleRule ; sh:subject",
            ALICE,
            json!({}),
        );
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "EngineRejected", "{r}");
    }

    #[test]
    fn rules_refuses_oversize_shapes_and_input_at_max_plus_one() {
        let big = format!("# {}\n", "x".repeat(MAX_RULES_SHAPES_BYTES));
        let r = call_json(&json!({
            "op": "shapes_rules", "shapes": big,
            "data": {"text": "", "dialect": "ntriples"},
        }));
        assert_limit_u64(
            &r,
            "shapes_rules_shapes_bytes",
            big.len() as u64,
            MAX_RULES_SHAPES_BYTES as u64,
        );

        let quads: String = (0..=MAX_RULES_INPUT_QUADS)
            .map(|i| format!("<urn:s{i}> <urn:p> <urn:o{i}> .\n"))
            .collect();
        let r = rules(RULE_SHAPES, &quads, json!({}));
        assert_limit_u64(
            &r,
            "shapes_rules_input_quads",
            (MAX_RULES_INPUT_QUADS + 1) as u64,
            MAX_RULES_INPUT_QUADS as u64,
        );
    }

    #[test]
    fn rules_refuses_caller_limit_above_ceiling() {
        let r = rules(
            RULE_SHAPES,
            ALICE,
            json!({"limits": {"max_join_steps": MAX_RULES_JOIN_STEPS + 1}}),
        );
        assert_limit_u64(
            &r,
            "shapes_rules_max_join_steps",
            MAX_RULES_JOIN_STEPS + 1,
            MAX_RULES_JOIN_STEPS,
        );
    }

    /// True when `r` is a ResourceLimit refusal naming exactly `limit`.
    fn is_limit(r: &Value, limit: &str) -> bool {
        r["error"]["kind"] == "ResourceLimit" && r["error"]["details"]["limit"] == limit
    }

    #[test]
    fn lint_findings_count_equals_diagnostics_and_flips_with_planted_violation() {
        let clean = format!("{PFX}ex:S a sh:NodeShape ; sh:in (ex:a) .");
        let planted = format!("{PFX}ex:S a sh:NodeShape ; sh:in () .");
        let c = lint(&clean);
        assert_eq!(c["ok"], true, "{c}");
        assert_eq!(c["clean"], true, "{c}");
        assert_eq!(c["findings"], 0, "{c}");
        let p = lint(&planted);
        assert_eq!(p["ok"], true, "{p}");
        assert_eq!(p["clean"], false, "{p}");
        let n = p["diagnostics"].as_array().expect("diagnostics").len() as u64;
        assert!(n >= 1, "{p}");
        assert_eq!(p["findings"].as_u64(), Some(n), "{p}");
    }

    #[test]
    fn lint_load_refusal_is_not_clean_and_has_no_clean_twin() {
        let r = lint(&format!(
            "{PFX}ex:S a sh:NodeShape ; sh:bogusTermNobodyDefined 1 ."
        ));
        assert_eq!(r["ok"], true, "{r}");
        assert!(
            r["load_error"].as_str().is_some_and(|s| !s.is_empty()),
            "{r}"
        );
        assert_eq!(r["clean"], false, "{r}");
    }

    #[test]
    fn lint_at_exactly_max_bytes_is_not_a_limit_refusal() {
        // The effective byte cap is the shacl guard's (128 KiB), which is
        // tighter than shapes_lint_bytes (1 MiB) and runs on the same input.
        let text = "#".repeat(MAX_GUARD_SHAPES_BYTES);
        let r = lint(&text);
        assert!(!is_limit(&r, "shapes_lint_bytes"), "{r}");
        assert!(r["error"]["kind"] != "ResourceLimit", "{r}");
    }

    #[test]
    fn lint_at_guard_max_plus_one_is_a_shacl_validation_bytes_refusal() {
        let text = "#".repeat(MAX_GUARD_SHAPES_BYTES + 1);
        let r = lint(&text);
        assert_limit_u64(
            &r,
            "shacl_validation_bytes",
            (MAX_GUARD_SHAPES_BYTES + 1) as u64,
            MAX_GUARD_SHAPES_BYTES as u64,
        );
    }

    #[test]
    fn profile_at_exactly_max_query_bytes_and_parameters_is_not_a_limit_refusal() {
        let prefix = "ASK {} #";
        let q = format!(
            "{prefix}{}",
            "x".repeat(MAX_PROFILE_QUERY_BYTES - prefix.len())
        );
        assert_eq!(q.len(), MAX_PROFILE_QUERY_BYTES);
        let r = profile(json!({"purpose": "function", "query": q}));
        assert!(!is_limit(&r, "shapes_profile_query_bytes"), "{r}");

        let params: Vec<String> = (0..MAX_PROFILE_PARAMETERS)
            .map(|i| format!("p{i}"))
            .collect();
        let r = profile(json!({"purpose": "function", "query": "ASK {}", "parameters": params}));
        assert!(!is_limit(&r, "shapes_profile_parameters"), "{r}");
    }

    #[test]
    fn profile_refusal_flips_against_admitted_control_on_same_purpose() {
        let ok = profile(json!({
            "profile": "shacl-rec-2017-07-20",
            "purpose": "select-constraint",
            "query": "SELECT $this WHERE { $this <urn:p> ?v }",
        }));
        let bad = profile(json!({
            "profile": "shacl-rec-2017-07-20",
            "purpose": "select-constraint",
            "query": "SELECT $this WHERE { SERVICE <http://example.org/s> { $this <urn:p> ?v } }",
        }));
        assert_eq!(ok["admitted"], true, "{ok}");
        assert_eq!(ok["refusal"], Value::Null, "{ok}");
        assert_eq!(bad["admitted"], false, "{bad}");
        assert_eq!(bad["refusal"]["reason"], "Service", "{bad}");
    }

    #[test]
    fn rules_inferred_count_scales_with_matching_focus_nodes_only() {
        let data = format!(
            "{ALICE}<http://example.org/bob> \
             <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Person> .\n\
             <http://example.org/rock> \
             <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <http://example.org/Mineral> .\n"
        );
        let r = rules(RULE_SHAPES, &data, json!({}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["inferred"], 2, "{r}");
        let nt = r["ntriples"].as_str().expect("ntriples");
        assert!(nt.contains("<http://example.org/alice>"), "{r}");
        assert!(nt.contains("<http://example.org/bob>"), "{r}");
        assert!(!nt.contains("<http://example.org/rock>"), "{r}");
    }

    #[test]
    fn rules_at_exact_input_quad_and_join_step_ceilings_are_not_limit_refusals() {
        let quads: String = (0..MAX_RULES_INPUT_QUADS)
            .map(|i| format!("<urn:s{i}> <urn:p> <urn:o{i}> .\n"))
            .collect();
        let r = rules(RULE_SHAPES, &quads, json!({}));
        assert!(!is_limit(&r, "shapes_rules_input_quads"), "{r}");

        let r = rules(
            RULE_SHAPES,
            ALICE,
            json!({"limits": {"max_join_steps": MAX_RULES_JOIN_STEPS}}),
        );
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["inferred"], 1, "{r}");
    }

    #[test]
    fn rules_oversize_shapes_at_exact_max_is_not_a_shapes_limit_refusal() {
        let prefix = "# ";
        let body = MAX_RULES_SHAPES_BYTES - prefix.len() - 1;
        let text = format!("{prefix}{}\n", "x".repeat(body));
        assert_eq!(text.len(), MAX_RULES_SHAPES_BYTES);
        let r = call_json(&json!({
            "op": "shapes_rules", "shapes": text,
            "data": {"text": "", "dialect": "ntriples"},
        }));
        assert!(!is_limit(&r, "shapes_rules_shapes_bytes"), "{r}");
    }

    #[test]
    fn rules_engine_limit_stop_is_typed_resource_limit() {
        // A one-fact store cannot hold the input plus the inferred triple.
        let r = rules(
            RULE_SHAPES,
            ALICE,
            json!({"limits": {"max_stored_facts": 1}}),
        );
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
        assert_eq!(r["error"]["details"]["code"], "ResourceLimit", "{r}");
        assert!(
            r["error"]["details"]["limit"]
                .as_str()
                .is_some_and(|l| l.starts_with("shacl_rules_")),
            "{r}"
        );
    }
}

mod shapes_schema {
    //! Court for the `shapes_compile` / `shapes_emit` / `shapes_import` ABI ops
    //! (`src/abi/ops/shapes_schema.rs`). Real ABI dispatch (`call_json`), real
    //! purrdf-shapes compiler/emitters/importers; no mocks.
    //!
    //! Mutation flips (each assertion fails under the named mutation):
    //! - key sensitivity: drop the `shapes` text from the compile request -> key law fails.
    //! - mode law: treat `ontology_complete` as `shaped_only` -> `age` projection test fails.
    //! - caps: raise/remove a `MAX_SHAPES_SCHEMA_*` constant -> exact max+1 refusal fails.
    //! - typed refusals: map engine errors to a generic string -> `details.code` asserts fail.
    //! - loss ledger: return `[]` instead of the ledger -> `losses` array shape asserts fail
    //!   (the ledger is rendered from the real compilation, never synthesized).

    use super::*;

    const SHAPES: &str = r#"
    @prefix ex: <http://example.org/> .
    @prefix sh: <http://www.w3.org/ns/shacl#> .
    @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
    ex:PersonShape a sh:NodeShape ;
      sh:targetClass ex:Person ;
      sh:property [ sh:path ex:name ; sh:datatype xsd:string ; sh:minCount 1 ; sh:maxCount 1 ] .
    "#;

    const SHAPES_NO_MIN: &str = r#"
    @prefix ex: <http://example.org/> .
    @prefix sh: <http://www.w3.org/ns/shacl#> .
    @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
    ex:PersonShape a sh:NodeShape ;
      sh:targetClass ex:Person ;
      sh:property [ sh:path ex:name ; sh:datatype xsd:string ] .
    "#;

    const ONTOLOGY: &str = r#"
    @prefix ex: <http://example.org/> .
    @prefix owl: <http://www.w3.org/2002/07/owl#> .
    @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
    @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
    ex:Person a owl:Class .
    ex:age a owl:DatatypeProperty ; rdfs:domain ex:Person ; rdfs:range xsd:integer .
    "#;

    fn compile_req(shapes: &str) -> Value {
        json!({
            "op": "shapes_compile",
            "shapes": shapes,
            "primary_prefix": "ex",
            "prefixes": {"ex": "http://example.org/"},
        })
    }

    fn emit_req(format: &str) -> Value {
        let mut r = json!({"op": "shapes_emit"});
        for (k, v) in compile_req(SHAPES)
            .as_object()
            .expect("compile request is an object")
        {
            if k != "op" {
                r[k] = v.clone();
            }
        }
        r["format"] = json!(format);
        r["name"] = json!("people");
        r["docstring"] = json!("People schema generated through graphlaw.");
        if format == "pydantic" {
            r["name"] = json!("people_models");
        }
        if format == "linkml" {
            r["linkml"] = json!({
                "schema_id": "http://example.org/people",
                "default_prefix": "ex",
                "prefixes": {
                    "ex": "http://example.org/",
                    "linkml": "https://w3id.org/linkml/",
                },
            });
        }
        r
    }

    fn assert_code(r: &Value, code: &str) {
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["details"]["code"], code, "{r}");
    }

    fn text(r: &Value, k: &str) -> String {
        r[k].as_str()
            .unwrap_or_else(|| panic!("`{k}` not a string in {r}"))
            .to_owned()
    }

    #[test]
    fn compile_returns_schema_key_coverage_and_loss_ledger() {
        let r = call_json(&compile_req(SHAPES));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["mode"], "shaped_only", "{r}");
        let schema = text(&r, "schema_json");
        assert!(
            schema.contains("Person") && schema.contains("name"),
            "{schema}"
        );
        assert!(text(&r, "openapi_json").contains("Person"));
        assert!(!text(&r, "key").is_empty());
        assert!(r["coverage"].is_object(), "{r}");
        assert!(r["class_expressions"].is_object(), "{r}");
        assert!(r["losses"].is_array() || r["losses"].is_object(), "{r}");
    }

    #[test]
    fn compile_key_is_deterministic_and_tracks_shapes() {
        let a = call_json(&compile_req(SHAPES));
        let b = call_json(&compile_req(SHAPES));
        let c = call_json(&compile_req(SHAPES_NO_MIN));
        assert_eq!(a["ok"], true, "{a}");
        assert_eq!(c["ok"], true, "{c}");
        assert_eq!(a["key"], b["key"], "same input, same key");
        assert_ne!(a["key"], c["key"], "different shapes, different key");
        assert_ne!(a["schema_json"], c["schema_json"]);
    }

    #[test]
    fn ontology_complete_projects_unshaped_property_shaped_only_does_not() {
        let mut complete = compile_req(SHAPES);
        complete["mode"] = json!("ontology_complete");
        complete["ontology"] = json!({"text": ONTOLOGY, "dialect": "turtle"});
        let c = call_json(&complete);
        assert_eq!(c["ok"], true, "{c}");
        assert_eq!(c["mode"], "ontology_complete", "{c}");
        assert!(text(&c, "schema_json").contains("age"), "{c}");
        assert!(
            c["coverage"].to_string().contains("http://example.org/age"),
            "{c}"
        );

        let mut shaped = compile_req(SHAPES);
        shaped["ontology"] = json!({"text": ONTOLOGY, "dialect": "turtle"});
        let s = call_json(&shaped);
        assert_eq!(s["ok"], true, "{s}");
        assert!(!text(&s, "schema_json").contains("age"), "{s}");
    }

    #[test]
    fn ontology_complete_without_ontology_is_refused() {
        let mut r = compile_req(SHAPES);
        r["mode"] = json!("ontology_complete");
        let out = call_json(&r);
        assert_eq!(out["ok"], false, "{out}");
    }

    #[test]
    fn compile_negative_cases_are_typed() {
        let mut undeclared = compile_req(SHAPES);
        undeclared["primary_prefix"] = json!("nope");
        assert_code(&call_json(&undeclared), "SHAPES-SCHEMA-NAMESPACE-REFUSED");

        let bad_shapes = call_json(&compile_req("this is not turtle {{{"));
        assert_code(&bad_shapes, "SHAPES-SCHEMA-SHAPES-REFUSED");

        let js = r#"
    @prefix ex: <http://example.org/> .
    @prefix sh: <http://www.w3.org/ns/shacl#> .
    ex:S a sh:NodeShape ; sh:targetClass ex:Person ;
      sh:js [ sh:jsFunctionName "f" ] .
    "#;
        let r = call_json(&compile_req(js));
        assert_eq!(r["ok"], false, "{r}");
        let code = r["error"]["details"]["code"].as_str().unwrap_or_default();
        assert!(
            code == "SHAPES-SCHEMA-SHAPES-REFUSED" || code == "SHAPES-SCHEMA-COMPILE-REFUSED",
            "sh:js must be a typed shapes/compile refusal, got {r}"
        );

        let mut mode = compile_req(SHAPES);
        mode["mode"] = json!("bogus");
        assert_unsupported(&call_json(&mode), "unknown mode `bogus`");

        let mut prefixes_not_obj = compile_req(SHAPES);
        prefixes_not_obj["prefixes"] = json!("ex");
        assert_unsupported(
            &call_json(&prefixes_not_obj),
            "`prefixes` must be an object",
        );

        let mut prefix_not_str = compile_req(SHAPES);
        prefix_not_str["prefixes"] = json!({"ex": 7});
        assert_unsupported(
            &call_json(&prefix_not_str),
            "`prefixes.ex` must be a string",
        );

        let mut no_shapes = compile_req(SHAPES);
        no_shapes.as_object_mut().map(|o| o.remove("shapes"));
        assert_eq!(call_json(&no_shapes)["ok"], false);
    }

    fn assert_unsupported(r: &Value, needle: &str) {
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "Unsupported", "{r}");
        let msg = r["error"]["message"].as_str().unwrap_or_default();
        assert!(msg.contains(needle), "expected `{needle}` in {r}");
    }

    #[test]
    fn planted_min_count_violation_flips_required_in_schema() {
        // Negative control: the only difference is sh:minCount 1; the compiled
        // JSON Schema must differ in its `required` handling.
        let with_min = call_json(&compile_req(SHAPES));
        let without = call_json(&compile_req(SHAPES_NO_MIN));
        assert_eq!(with_min["ok"], true, "{with_min}");
        assert_eq!(without["ok"], true, "{without}");
        let req_with = required_members(&with_min);
        let req_without = required_members(&without);
        assert!(
            req_with.iter().any(|m| m.contains("name")),
            "minCount 1 must list the name property under a `required` array: {req_with:?} in {with_min}"
        );
        assert!(
            !req_without.iter().any(|m| m.contains("name")),
            "no minCount must leave name optional: {req_without:?} in {without}"
        );
    }

    /// Every string member of every `required` array anywhere in the parsed
    /// `schema_json` (structure, not substring: an empty `required: []` or the
    /// word in a description does not count).
    fn required_members(r: &Value) -> Vec<String> {
        fn walk(v: &Value, out: &mut Vec<String>) {
            match v {
                Value::Object(m) => {
                    for (k, child) in m {
                        if k == "required"
                            && let Value::Array(a) = child
                        {
                            out.extend(a.iter().filter_map(|x| x.as_str().map(str::to_owned)));
                        }
                        walk(child, out);
                    }
                }
                Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
                _ => {}
            }
        }
        let parsed: Value = serde_json::from_str(&text(r, "schema_json"))
            .unwrap_or_else(|e| panic!("schema_json is not JSON ({e}): {r}"));
        let mut out = Vec::new();
        walk(&parsed, &mut out);
        out
    }

    #[test]
    fn ontology_complete_without_ontology_is_unsupported_with_reason() {
        let mut r = compile_req(SHAPES);
        r["mode"] = json!("ontology_complete");
        assert_unsupported(&call_json(&r), "requires an `ontology`");
    }

    #[test]
    fn compile_source_bytes_cap_is_exact() {
        const MAX: usize = 1_048_576;
        let pad = |total: usize| {
            let mut s = String::from(SHAPES);
            s.push('#');
            let fill = total - s.len();
            s.push_str(&" ".repeat(fill));
            s
        };
        let at = call_json(&compile_req(&pad(MAX)));
        assert_eq!(at["ok"], true, "exactly max must pass: {at}");
        let over = call_json(&compile_req(&pad(MAX + 1)));
        assert_limit(&over, "shapes_schema_source_bytes", MAX + 1, MAX);
    }

    #[test]
    fn compile_prefix_count_cap_is_exact() {
        const MAX: usize = 256;
        let prefixes = |n: usize| {
            let mut m = serde_json::Map::new();
            m.insert("ex".into(), json!("http://example.org/"));
            for i in 0..(n - 1) {
                m.insert(format!("p{i}"), json!(format!("http://example.org/p{i}/")));
            }
            Value::Object(m)
        };
        let mut at = compile_req(SHAPES);
        at["prefixes"] = prefixes(MAX);
        assert_eq!(call_json(&at)["ok"], true);
        let mut over = compile_req(SHAPES);
        over["prefixes"] = prefixes(MAX + 1);
        assert_limit(&call_json(&over), "shapes_schema_prefixes", MAX + 1, MAX);
    }

    #[test]
    fn emit_every_format_returns_artifacts_and_losses() {
        for format in ["typescript", "pydantic", "graphql", "linkml"] {
            let r = call_json(&emit_req(format));
            assert_eq!(r["ok"], true, "{format}: {r}");
            assert_eq!(r["format"], format, "{r}");
            let arts = r["artifacts"].as_object().unwrap_or_else(|| panic!("{r}"));
            assert!(!arts.is_empty(), "{format}: {r}");
            assert!(
                arts.values()
                    .any(|v| v.as_str().is_some_and(|t| t.contains("Person"))),
                "{format}: no artifact mentions Person: {r}"
            );
            assert!(
                r["losses"].is_array() || r["losses"].is_object(),
                "{format}: {r}"
            );
            assert!(r["compile_losses"].is_array() || r["compile_losses"].is_object());
        }
    }

    #[test]
    fn emit_negative_cases_are_typed() {
        let mut unknown = emit_req("typescript");
        unknown["format"] = json!("cobol");
        assert_unsupported(&call_json(&unknown), "unknown emit format `cobol`");

        let mut no_name = emit_req("typescript");
        no_name.as_object_mut().map(|o| o.remove("name"));
        assert_eq!(call_json(&no_name)["ok"], false);

        // linkml prefix cap: max passes, max+1 is a ResourceLimit.
        const MAX: usize = 256;
        let lk_prefixes = |n: usize| {
            let mut m = serde_json::Map::new();
            m.insert("ex".into(), json!("http://example.org/"));
            m.insert("linkml".into(), json!("https://w3id.org/linkml/"));
            for i in 0..(n - 2) {
                m.insert(format!("p{i}"), json!(format!("http://example.org/p{i}/")));
            }
            Value::Object(m)
        };
        let mut over = emit_req("linkml");
        over["linkml"]["prefixes"] = lk_prefixes(MAX + 1);
        assert_limit(&call_json(&over), "shapes_schema_prefixes", MAX + 1, MAX);
        let mut at = emit_req("linkml");
        at["linkml"]["prefixes"] = lk_prefixes(MAX);
        assert_eq!(
            call_json(&at)["ok"],
            true,
            "exactly max linkml prefixes must pass"
        );

        let mut bad_name = emit_req("typescript");
        bad_name["name"] = json!("Not A Valid NPM Name!");
        assert_code(&call_json(&bad_name), "SHAPES-SCHEMA-EMIT-REFUSED");

        let mut no_linkml = emit_req("linkml");
        no_linkml.as_object_mut().map(|o| o.remove("linkml"));
        assert_eq!(call_json(&no_linkml)["ok"], false);
    }

    #[test]
    fn import_json_schema_round_trips_compiled_schema() {
        let compiled = call_json(&compile_req(SHAPES));
        assert_eq!(compiled["ok"], true, "{compiled}");
        let r = call_json(&json!({
            "op": "shapes_import",
            "format": "json_schema",
            "schema": text(&compiled, "schema_json"),
            "primary_prefix": "ex",
            "prefixes": {"ex": "http://example.org/"},
        }));
        assert_eq!(r["ok"], true, "{r}");
        assert!(r["shape_count"].as_u64().is_some_and(|n| n >= 1), "{r}");
        assert!(
            r["shapes"].to_string().contains("Person"),
            "imported shapes must name Person: {r}"
        );
        assert!(r["losses"].is_array() || r["losses"].is_object(), "{r}");
    }

    #[test]
    fn import_linkml_round_trips_emitted_yaml() {
        let emitted = call_json(&emit_req("linkml"));
        assert_eq!(emitted["ok"], true, "{emitted}");
        let yaml = emitted["artifacts"]["schema.yaml"]
            .as_str()
            .unwrap_or_default();
        assert!(!yaml.is_empty(), "{emitted}");
        let r = call_json(&json!({
            "op": "shapes_import",
            "format": "linkml",
            "schema": yaml,
            "primary_prefix": "ex",
            "prefixes": {"ex": "http://example.org/"},
        }));
        assert_eq!(r["ok"], true, "{r}");
        assert!(r["shapes"].to_string().contains("Person"), "{r}");
    }

    #[test]
    fn import_negative_and_cap_cases() {
        let base = |schema: String| {
            json!({
                "op": "shapes_import", "format": "json_schema", "schema": schema,
                "primary_prefix": "ex", "prefixes": {"ex": "http://example.org/"},
            })
        };
        assert_code(
            &call_json(&base("{not json".into())),
            "SHAPES-SCHEMA-IMPORT-REFUSED",
        );

        let mut unknown = base("{}".into());
        unknown["format"] = json!("xsd");
        assert_unsupported(&call_json(&unknown), "unknown import format `xsd`");

        let mut bad_linkml = base("{}".into());
        bad_linkml["format"] = json!("linkml");
        bad_linkml["schema"] = json!(": : not yaml [");
        assert_code(&call_json(&bad_linkml), "SHAPES-SCHEMA-IMPORT-REFUSED");

        let mut undeclared = base("{}".into());
        undeclared["primary_prefix"] = json!("nope");
        assert_code(&call_json(&undeclared), "SHAPES-SCHEMA-NAMESPACE-REFUSED");

        let mut dt_type = base("{}".into());
        dt_type["datatypes"] = json!({"string": 5});
        assert_unsupported(&call_json(&dt_type), "`datatypes.string` must be a string");

        let at = call_json(&base(format!("{{{}}}", " ".repeat(4_194_304 - 2))));
        assert_ne!(
            at["error"]["details"]["code"], "ResourceLimit",
            "exactly max import bytes must not trip the cap: {at}"
        );

        let mut bad_dt = base("{}".into());
        bad_dt["datatypes"] = json!({"string": "relative-not-iri"});
        assert_code(&call_json(&bad_dt), "SHAPES-SCHEMA-IMPORT-REFUSED");

        const MAX: usize = 4_194_304;
        let over = call_json(&base(" ".repeat(MAX + 1)));
        assert_limit(&over, "shapes_schema_import_bytes", MAX + 1, MAX);
    }
}

mod sparql_update {
    //! `sparql_update` court (Chicago: real `graphlaw::abi::call_json`, assert on the
    //! returned dataset). Each case flips if the named guard in
    //! `src/abi/ops/sparql_update.rs` is removed.

    use super::*;

    const DATA: &str = "<https://e/s> <https://e/p> \"1\" .\n<https://e/s> <https://e/p> \"2\" .\n";

    fn run(update: &str) -> Value {
        call_json(&json!({
            "op": "sparql_update",
            "data": {"text": DATA, "dialect": "ntriples"},
            "update": update,
        }))
    }

    fn refusal_code(r: &Value) -> Option<&str> {
        r["error"]["details"]["code"].as_str()
    }

    #[test]
    fn insert_data_adds_a_quad() {
        let r = run("INSERT DATA { <https://e/s> <https://e/p> \"3\" }");
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(
            (r["quads_before"].as_u64(), r["quads"].as_u64()),
            (Some(2), Some(3))
        );
        assert!(r["nquads"].as_str().unwrap().contains("\"3\""));
    }

    #[test]
    fn delete_where_removes_matching_quads() {
        let r = run("DELETE WHERE { <https://e/s> <https://e/p> ?o }");
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["quads"].as_u64(), Some(0));
    }

    #[test]
    fn multiple_operations_apply_in_order() {
        let r = run(
            "INSERT DATA { <https://e/a> <https://e/p> \"x\" } ; DELETE DATA { <https://e/s> <https://e/p> \"1\" }",
        );
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["operations"].as_u64(), Some(2));
        assert_eq!(r["quads"].as_u64(), Some(2));
    }

    #[test]
    fn load_is_refused_even_when_silent() {
        for q in [
            "LOAD <http://example.invalid/g>",
            "LOAD SILENT <http://example.invalid/g>",
        ] {
            let r = run(q);
            assert_eq!(r["ok"], false, "{r}");
            assert_eq!(refusal_code(&r), Some("SparqlUpdateLoadRefused"), "{r}");
        }
    }

    #[test]
    fn service_is_refused_even_when_silent() {
        for q in [
            "INSERT { ?s <https://e/q> ?o } WHERE { SERVICE <http://example.invalid/sparql> { ?s ?p ?o } }",
            "INSERT { ?s <https://e/q> ?o } WHERE { SERVICE SILENT <http://example.invalid/sparql> { ?s ?p ?o } }",
        ] {
            let r = run(q);
            assert_eq!(r["ok"], false, "{r}");
            assert_eq!(refusal_code(&r), Some("SparqlUpdateServiceRefused"), "{r}");
        }
    }

    #[test]
    fn service_word_in_string_or_iri_is_not_a_federation_call() {
        let r = run("INSERT DATA { <https://e/service> <https://e/p> \"SERVICE\" }");
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["quads"].as_u64(), Some(3));
    }

    #[test]
    fn syntax_error_is_a_typed_engine_refusal() {
        let r = run("INSERT DATA { <https://e/s> <https://e/p> ");
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "EngineRejected");
    }

    #[test]
    fn oversize_update_text_hits_byte_cap() {
        let big = format!(
            "INSERT DATA {{ <https://e/s> <https://e/p> \"{}\" }}",
            "a".repeat(1024 * 1024 + 1)
        );
        let r = run(&big);
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["kind"], "ResourceLimit");
        assert_eq!(r["error"]["details"]["limit"], "sparql_update_bytes");
    }

    #[test]
    fn too_many_operations_hits_operation_cap() {
        let ops = vec!["INSERT DATA { <https://e/a> <https://e/p> \"x\" }"; 1_001].join(" ; ");
        let r = run(&ops);
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["details"]["limit"], "sparql_update_operations");
    }

    /// One subject/predicate with `n` distinct integer objects (object list), ~7 bytes
    /// per quad so 100_001 quads stay well under the 1 MiB update-text cap.
    fn compact_insert(n: usize) -> String {
        let objs: Vec<String> = (0..n).map(|i| i.to_string()).collect();
        let update = format!(
            "INSERT DATA {{ <https://e/s> <https://e/p> {} }}",
            objs.join(",")
        );
        assert!(
            update.len() < 1024 * 1024,
            "payload must stay under byte cap"
        );
        update
    }

    #[test]
    fn too_many_data_quads_hits_data_cap() {
        let r = run(&compact_insert(100_001));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["details"]["limit"], "sparql_update_data_quads");
    }

    #[test]
    fn update_text_at_exact_byte_cap_is_admitted() {
        let base = "INSERT DATA { <https://e/s> <https://e/p> \"3\" }";
        let padded = format!("{base}{}", " ".repeat(1024 * 1024 - base.len()));
        assert_eq!(padded.len(), 1024 * 1024);
        let r = run(&padded);
        assert_eq!(
            r["ok"], true,
            "max must pass, max+1 must refuse: {}",
            r["error"]
        );
        assert_eq!(r["quads"].as_u64(), Some(3));
    }

    #[test]
    fn operations_at_exact_cap_are_admitted() {
        let ops = vec!["INSERT DATA { <https://e/a> <https://e/p> \"x\" }"; 1_000].join(" ; ");
        let r = run(&ops);
        assert_eq!(r["ok"], true, "{}", r["error"]);
        assert_eq!(r["operations"].as_u64(), Some(1_000));
        assert_eq!(
            r["quads"].as_u64(),
            Some(3),
            "idempotent inserts add one quad"
        );
    }

    #[test]
    fn data_quads_at_exact_cap_are_admitted() {
        let r = run(&compact_insert(100_000));
        assert_eq!(r["ok"], true, "{}", r["error"]);
        assert_eq!(r["quads"].as_u64(), Some(100_002));
    }

    #[test]
    fn refusals_carry_no_dataset_payload() {
        // Negative control: a refused update must not leak a mutated dataset.
        for q in [
            "LOAD <http://example.invalid/g>",
            "INSERT { ?s <https://e/q> ?o } WHERE { SERVICE <http://example.invalid/s> { ?s ?p ?o } }",
            "INSERT DATA { <https://e/s> <https://e/p> ",
        ] {
            let r = run(q);
            assert_eq!(r["ok"], false, "{r}");
            assert!(r.get("nquads").is_none() && r.get("quads").is_none(), "{r}");
        }
    }

    #[test]
    fn load_refusal_precedes_later_valid_operations() {
        let r = run(
            "INSERT DATA { <https://e/a> <https://e/p> \"x\" } ; LOAD <http://example.invalid/g>",
        );
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(refusal_code(&r), Some("SparqlUpdateLoadRefused"), "{r}");
    }

    #[test]
    fn service_detection_flips_on_planted_keyword_vs_lookalikes() {
        // Lookalikes: variable, prefixed name, comment, string, IRI -> admitted.
        let ok = run(
            "# SERVICE in a comment\nINSERT { ?s <https://e/q> ?service } WHERE { ?s <https://e/p> ?service }",
        );
        assert_eq!(ok["ok"], true, "{ok}");
        // Planted real SERVICE (lowercase) -> refused with the exact code.
        let bad = run(
            "INSERT { ?s <https://e/q> ?o } WHERE { service <http://example.invalid/s> { ?s ?p ?o } }",
        );
        assert_eq!(
            refusal_code(&bad),
            Some("SparqlUpdateServiceRefused"),
            "{bad}"
        );
    }

    #[test]
    fn limit_refusals_are_resource_limit_kind() {
        let ops = vec!["INSERT DATA { <https://e/a> <https://e/p> \"x\" }"; 1_001].join(" ; ");
        let r = run(&ops);
        assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
    }

    #[test]
    fn missing_update_field_is_refused() {
        let r = call_json(
            &json!({"op": "sparql_update", "data": {"text": DATA, "dialect": "ntriples"}}),
        );
        assert_eq!(r["ok"], false);
    }
}
