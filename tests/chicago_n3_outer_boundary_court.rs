//! Chicago-pure outer-boundary court for the N3 engine.
//!
//! Drives the real JSON ABI (`graphlaw::abi::call_json` and raw `abi::call`)
//! across `parse` (`dialect: "n3"`), `n3`, `n3_prove`, and `n3_check`.
//! Consolidates the former internal parse/reason courts into a single
//! outer-boundary positive + negative-mutant matrix.

use graphlaw::abi::{call, call_json};
use serde_json::{Value, json};

const BASE: &str = "http://example.org/base/";
const HEAD: &str = "\
@prefix : <http://example.org/> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix log: <http://www.w3.org/2000/10/swap/log#> .
@prefix math: <http://www.w3.org/2000/10/swap/math#> .
@prefix string: <http://www.w3.org/2000/10/swap/string#> .
@prefix list: <http://www.w3.org/2000/10/swap/list#> .
";

fn parse_n3(text: &str, base: Option<&str>) -> Value {
    let mut req = json!({ "op": "parse", "dialect": "n3", "text": text });
    if let Some(b) = base {
        req["base"] = json!(b);
    }
    call_json(&req)
}

fn derive_n3(text: &str) -> Value {
    call_json(&json!({ "op": "n3", "text": text }))
}

fn derive_ok(text: &str) -> String {
    let resp = derive_n3(text);
    assert_eq!(resp["ok"], true, "n3 derive failed: {resp}");
    resp["derived"]
        .as_str()
        .expect("n3 response must contain string `derived`")
        .to_string()
}

fn assert_refused(resp: &Value, context: &str) -> String {
    assert_eq!(resp["ok"], false, "expected refusal for {context}: {resp}");
    resp["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

// ------------------------------------------------------------------ parse: positive

#[test]
fn parse_valid_n3_syntax_matrix() {
    let cases: &[(&str, &str)] = &[
        (
            "prefixes_and_relative_iri",
            "@prefix ex: <http://example.org/> .\n@prefix : <http://example.org/> .\nex:s ex:p <relative> .\n",
        ),
        (
            "literals_lang_datatype_plain_and_sci",
            "@prefix : <http://example.org/> .\n@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\
             :x :a \"hello\"@en ; :b \"v\"@EN ; :c \"lit\"@prefixfr ; :d \"42\"^^xsd:integer ; :e \"plain\" ; :f 1e5 .\n",
        ),
        (
            "nested_triple_terms",
            "@prefix : <http://example.org/> .\n:c :states << :s :p :o >> .\n:d :states << ( :s :p :o ) >> .\n",
        ),
        (
            "formula_term_and_forward_rule",
            "@prefix : <http://example.org/> .\n:doc :mentions { :s :p :o . } .\n{ ?s :p ?o . } => { ?o :p ?s . } .\n",
        ),
        (
            "quantifiers",
            "@prefix : <http://example.org/> .\n@forAll :x, :y .\n@forSome :w .\n:x :knows :y .\n:a :met :w .\n",
        ),
        (
            "verb_paths_forward_reverse_list_and_is_of",
            "@prefix : <http://example.org/> .\n\
             :s :a!:b :o ; :c^:d :e .\n\
             :s is :a!:b of :o .\n\
             :c :states << :s :a!:b :o >> .\n",
        ),
        (
            "spaced_path_operators",
            "@prefix : <http://example.org/> .\n\
             :s :p1 ! :p2 :o .\n\
             :s :p :o ^ :q .\n\
             :s :p1 ! :p2^:p3 :o .\n",
        ),
        (
            "blank_nodes_and_collections",
            "@prefix : <http://example.org/> .\n\
             _:b1 :rel [ :name \"anon\" ] .\n\
             :hand :cards ( 3 1 2 ) .\n",
        ),
    ];

    for (name, src) in cases {
        let resp = parse_n3(src, Some(BASE));
        assert_eq!(resp["ok"], true, "parse case `{name}` failed: {resp}");
        assert_eq!(resp["dialect"], "N3", "parse case `{name}` dialect: {resp}");
        assert_eq!(resp["valid"], true, "parse case `{name}` valid: {resp}");
    }
}

// ------------------------------------------------------------------ parse: negative mutants

#[test]
fn parse_malformed_n3_refused_matrix() {
    let cases: &[(&str, &str, &str)] = &[
        (
            "unclosed_triple_term",
            "@prefix : <http://example.org/> .\n:c :states << :s :p :o .\n",
            "triple",
        ),
        ("unknown_prefix", "nosuch:s nosuch:p nosuch:o .", "nosuch"),
        (
            "invalid_language_tag",
            "@prefix : <http://example.org/> .\n:x :label \"hi\"@e--n .\n",
            "language tag",
        ),
        (
            "dangling_statement",
            "@prefix : <http://example.org/> .\n:s :p\n",
            "",
        ),
        ("bare_word_subject", "nope nope nope .", "nope"),
        (
            "bare_word_datatype",
            "@prefix : <http://example.org/> .\n:x :p \"1\"^^foo .\n",
            "foo",
        ),
        (
            "eager_at_prefix_suffix",
            "@prefixfr: <http://x/> .\n",
            "prefixfr",
        ),
        (
            "exponent_missing_digits_plain",
            "@prefix : <http://example.org/> .\n:x :p 1e .\n",
            "exponent",
        ),
        (
            "exponent_missing_digits_plus",
            "@prefix : <http://example.org/> .\n:x :p 1e+ .\n",
            "exponent",
        ),
        (
            "exponent_missing_digits_minus",
            "@prefix : <http://example.org/> .\n:x :p 1e- .\n",
            "exponent",
        ),
        (
            "leading_path_operator",
            "@prefix : <http://example.org/> .\n! :p :q :r .\n",
            "path component",
        ),
        (
            "bad_string_escape",
            "@prefix : <http://example.org/> .\n:x :p \"bad\\qescape\" .\n",
            "",
        ),
    ];

    for (name, src, needle) in cases {
        let resp = parse_n3(src, Some(BASE));
        let msg = assert_refused(&resp, name);
        if !needle.is_empty() {
            assert!(
                msg.to_lowercase().contains(&needle.to_lowercase()),
                "case `{name}` expected `{needle}` in error message `{msg}`"
            );
        }
    }
}

#[test]
fn raw_abi_call_refuses_invalid_utf8_bytes() {
    let raw: &[u8] = &[b'{', b'"', b'o', b'p', b'"', 0xff, 0xfe, b'}'];
    let out = call(raw);
    let resp: Value = serde_json::from_slice(&out).expect("ABI must always return valid JSON");
    assert_refused(&resp, "invalid_utf8_bytes");
}

// ------------------------------------------------------------------ derive: chaining, recursion, cycles, blank nodes

#[test]
fn derive_chaining_recursion_cycles_and_blank_nodes() {
    let chained = derive_ok(&format!(
        "{HEAD}
        :alice :parent :bob .
        :bob :parent :carol .
        :bob :parent :dave .
        {{ ?x :parent ?y . ?y :parent ?z }} => {{ ?x :grandparent ?z }} .
        {{ ?x :grandparent ?z }} => {{ ?x :egp ?z }} ."
    ));
    assert!(chained.contains("egp"), "{chained}");
    assert!(chained.contains("carol"), "{chained}");
    assert!(chained.contains("dave"), "{chained}");

    let recursive = derive_ok(&format!(
        "{HEAD}
        :n0 :parent :n1 . :n1 :parent :n2 . :n2 :parent :n3 . :n3 :parent :n4 .
        {{ ?x :parent ?y }} => {{ ?x :ancestor ?y }} .
        {{ ?x :ancestor ?y . ?y :ancestor ?z }} => {{ ?x :ancestor ?z }} ."
    ));
    assert!(recursive.contains("ancestor"), "{recursive}");
    assert!(
        recursive.contains("n0") && recursive.contains("n4"),
        "{recursive}"
    );

    let cyclic = derive_ok(&format!(
        "{HEAD}
        :a :next :b . :b :next :c . :c :next :a .
        {{ ?x :next ?y }} => {{ ?x :reaches ?y }} .
        {{ ?x :reaches ?y . ?y :reaches ?z }} => {{ ?x :reaches ?z }} ."
    ));
    assert!(
        cyclic
            .lines()
            .any(|l| l.contains(":a") && l.contains("reaches")),
        "expected cyclic reachability facts: {cyclic}"
    );

    let bnodes = derive_ok(&format!(
        "{HEAD}
        _:node :tag \"live\" .
        {{ ?s :tag \"live\" }} => {{ ?s :active \"yes\" }} ."
    ));
    assert!(
        bnodes.contains("active") && bnodes.contains("yes"),
        "{bnodes}"
    );
}

// ------------------------------------------------------------------ builtins: math, string, list + negative mutants

#[test]
fn derive_builtins_math_string_list_and_decimal_safety() {
    let out = derive_ok(&format!(
        "{HEAD}
        :card :sum ( 2 3 ) .
        {{ ?e :sum ( ?a ?b ) . ( ?a ?b ) math:sum ?t . }} => {{ ?e :total ?t }} .

        {{ 0.30000000000000004 math:equalTo 0.3 . }} => {{ :w :eq \"bad\" }} .
        {{ 0.30000000000000004 math:notEqualTo 0.3 . }} => {{ :w :neq \"yes\" }} .
        {{ 0.3 math:equalTo 0.30 . }} => {{ :w :equiv \"yes\" }} .
        {{ 3 math:equalTo 3.0 . }} => {{ :w :cross \"yes\" }} .
        {{ \"NaN\"^^xsd:decimal math:notEqualTo 5 . }} => {{ :w :nanneq \"yes\" }} .
        {{ \"NaN\"^^xsd:decimal math:equalTo \"NaN\"^^xsd:decimal . }} => {{ :w :naneq \"bad\" }} .
        {{ \"100000000000000000001\"^^xsd:decimal math:notEqualTo \"100000000000000000000\"^^xsd:decimal . }} => {{ :w :bigdiff \"yes\" }} .
        {{ \"100000000000000000001\"^^xsd:decimal math:equalTo \"100000000000000000000\"^^xsd:decimal . }} => {{ :w :bigeq \"bad\" }} .

        {{ ( 2 10 ) math:exponentiation ?x . }} => {{ :w :pow ?x }} .
        {{ ( 2 ?e ) math:exponentiation 1024 . }} => {{ :w :loge ?e }} .
        {{ ( 9 0.5 ) math:exponentiation ?x . }} => {{ :w :sqrt ?x }} .
        {{ ( 2 10000000 ) math:exponentiation ?x . }} => {{ :w :overflow \"bad\" }} .
        {{ ( 1 ?e ) math:exponentiation 10 . }} => {{ :w :base1 \"bad\" }} .
        {{ ( -8 0.5 ) math:exponentiation ?x . }} => {{ :w :negbase \"bad\" }} .

        :g :head \"Hello, \" ; :tail \"world\" .
        {{ ?g :head ?a . ?g :tail ?b . ( ?a ?b ) string:concatenation ?c . }} => {{ ?g :text ?c }} .
        {{ ?g :text ?c . ?c string:startsWith \"Hello\" . }} => {{ ?g :greeted \"yes\" }} .

        :hand :cards ( 3 1 2 ) .
        {{ ?h :cards ?l . ?l list:reverse ?r . }} => {{ ?h :reversed ?r }} .
        {{ ?h :reversed ?r . ?r list:sort ?s . }} => {{ ?h :sorted ?s }} ."
    ));

    for expected in [
        "total",
        "5",
        "neq",
        "equiv",
        "cross",
        "nanneq",
        "bigdiff",
        "1024",
        "loge",
        "sqrt",
        "Hello, world",
        "greeted",
        "sorted",
    ] {
        assert!(out.contains(expected), "missing `{expected}` in:\n{out}");
    }
    for forbidden in ["\"bad\""] {
        assert!(
            !out.contains(forbidden),
            "unexpected `{forbidden}` in:\n{out}"
        );
    }
}

#[test]
fn derive_unknown_builtin_is_refused() {
    let resp = derive_n3(&format!(
        "{HEAD}
        :in :value 5 .
        {{ ?i :value ?v . ?v math:totallyUnknownOp ?y . }} => {{ :out :got ?y }} ."
    ));
    let msg = assert_refused(&resp, "unknown_builtin");
    assert!(
        msg.contains("totallyUnknownOp"),
        "expected builtin name in refusal message, got: {msg}"
    );
}

// ------------------------------------------------------------------ proof round-trip & negative mutants

#[test]
fn n3_prove_and_check_round_trip_and_negative_mutants() {
    let source = format!(
        "{HEAD}
        :alice :parent :bob .
        :bob :parent :carol .
        {{ ?x :parent ?y . ?y :parent ?z }} => {{ ?x :grandparent ?z }} ."
    );

    let proved = call_json(&json!({ "op": "n3_prove", "text": source, "label": "court.n3" }));
    assert_eq!(proved["ok"], true, "n3_prove failed: {proved}");
    let proof = proved["proof"].as_str().expect("proof string").to_string();
    assert!(proved["steps"].as_u64().unwrap_or(0) >= 1, "{proved}");

    // Positive: valid proof checks clean.
    let checked = call_json(&json!({
        "op": "n3_check",
        "source": source,
        "proof": proof,
        "label": "court.n3",
    }));
    assert_eq!(checked["ok"], true, "n3_check failed: {checked}");
    assert_eq!(checked["valid"], true, "{checked}");
    assert!(checked["verified"].as_u64().unwrap_or(0) >= 1, "{checked}");

    // Negative mutant 1: tampered proof is refused with N3-PROOF-INVALID.
    let tampered = proof.replace("grandparent", "forgedPredicate");
    let bad_proof = call_json(&json!({
        "op": "n3_check",
        "source": source,
        "proof": tampered,
        "label": "court.n3",
    }));
    assert_refused(&bad_proof, "tampered_proof");
    assert_eq!(
        bad_proof["error"]["details"]["code"], "N3-PROOF-INVALID",
        "expected N3-PROOF-INVALID: {bad_proof}"
    );

    // Negative mutant 2: legacy / policy overrides are refused.
    for key in ["legacy", "policy"] {
        let mut req = json!({
            "op": "n3_check",
            "source": source,
            "proof": proof,
        });
        req[key] = json!(true);
        let msg = assert_refused(&call_json(&req), key);
        assert!(msg.contains(key), "expected `{key}` in refusal: {msg}");
    }

    // Negative mutant 3: label limit refusal (MAX_N3_PROOF_LABEL_BYTES = 256).
    let huge_label = "a".repeat(300);
    let over_limit = call_json(&json!({
        "op": "n3_prove",
        "text": source,
        "label": huge_label,
    }));
    assert_refused(&over_limit, "n3_proof_label_bytes_limit");
    assert_eq!(
        over_limit["error"]["kind"], "ResourceLimit",
        "expected ResourceLimit: {over_limit}"
    );
}
