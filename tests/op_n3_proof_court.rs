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

#![cfg(feature = "abi")]

use graphlaw::abi::call_json;
use serde_json::{Value, json};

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

fn refused(out: &Value, kind: &str) {
    assert_eq!(out["ok"], false, "expected refusal, got {out}");
    assert_eq!(out["error"]["kind"], kind, "got {out}");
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
    let out =
        call_json(&json!({"op": "n3_check", "source": SOCRATES, "proof": "this is { not n3 ."}));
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

fn assert_limit(out: &Value, name: &str, observed: usize) {
    refused(out, "ResourceLimit");
    let d = &out["error"]["details"];
    assert_eq!(d["limit"], name, "got {out}");
    assert_eq!(d["observed"], observed, "got {out}");
    assert!(
        d["max"].as_u64().is_some_and(|m| (m as usize) < observed),
        "max must be below observed, got {out}"
    );
}

#[test]
fn caps_are_enforced_with_typed_resource_limit() {
    // Source cap (4 MiB) on both ops.
    let big_source = format!("# {}\n", "x".repeat(4 * 1024 * 1024));
    let n = big_source.len();
    assert_limit(
        &call_json(&json!({"op": "n3_prove", "text": big_source})),
        "n3_proof_source_bytes",
        n,
    );
    assert_limit(
        &call_json(&json!({"op": "n3_check", "source": big_source, "proof": ""})),
        "n3_proof_source_bytes",
        n,
    );
    // Proof byte cap (8 MiB).
    let big_proof = format!("# {}\n", "y".repeat(8 * 1024 * 1024));
    let m = big_proof.len();
    assert_limit(
        &call_json(&json!({"op": "n3_check", "source": SOCRATES, "proof": big_proof})),
        "n3_proof_bytes",
        m,
    );
    // Label cap.
    let label = "l".repeat(257);
    assert_limit(
        &call_json(&json!({"op": "n3_prove", "text": SOCRATES, "label": label})),
        "n3_proof_label_bytes",
        257,
    );
    // Line cap (200_000 lines, well under the byte cap).
    let many_lines = "\n".repeat(200_001);
    assert_limit(
        &call_json(&json!({"op": "n3_check", "source": SOCRATES, "proof": many_lines})),
        "n3_proof_lines",
        200_001,
    );
}

#[test]
fn label_at_cap_is_not_a_resource_limit_but_one_over_is() {
    let at_cap = call_json(&json!({"op": "n3_prove", "text": SOCRATES, "label": "l".repeat(256)}));
    assert_eq!(at_cap["ok"], true, "256-byte label is within cap: {at_cap}");
    assert_limit(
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
