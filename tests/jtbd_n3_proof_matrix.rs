//! Joe Armstrong-style JTBD cross-product benchmark court for the Notation3
//! derive/prove/check ABI surface (`n3`, `n3_prove`, `n3_check`).
//!
//! Covers 6 matrix cells through `graphlaw::abi::call_json` (no mocks, no
//! direct engine shortcuts):
//! 1. `modus_ponens_valid` — 1-step modus ponens derives, proves, and checks `ok`.
//! 2. `chain_3_steps` — 3-step inference chain derives 3 facts, proves, and checks `ok`.
//! 3. `tampered_conclusion` — mutating a valid proof's conclusion refuses fail-closed.
//! 4. `empty_rules` — facts-only input derives 0 facts, proves, and checks `ok`.
//! 5. `malformed_syntax` — invalid N3 refuses typed (`EngineRejected`) on all 3 ops.
//! 6. `multi_byte_utf8_source_digest` — multi-byte UTF-8 text and label never panic
//!    and roundtrip through derive/prove/check.
//!
//! Each cell measures elapsed microseconds via `std::time::Instant`.

#![cfg(feature = "abi")]

use std::time::Instant;

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const MODUS_PONENS: &str = "\
@prefix : <http://example.org/jtbd/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
:Socrates a :Human .
:Human rdfs:subClassOf :Mortal .
{ ?s a ?a . ?a rdfs:subClassOf ?b } => { ?s a ?b } .
";

const CHAIN_3_STEPS: &str = "\
@prefix : <http://example.org/jtbd/> .
:a :step0 :b .
{ ?x :step0 ?y } => { ?x :step1 ?y } .
{ ?x :step1 ?y } => { ?x :step2 ?y } .
{ ?x :step2 ?y } => { ?x :step3 ?y } .
";

const EMPTY_RULES: &str = "\
@prefix : <http://example.org/jtbd/> .
:fact1 :prop :val1 .
";

const MALFORMED_N3: &str = "this is { not n3 .";

const MULTI_BYTE_UTF8: &str = "\
@prefix : <http://example.org/jtbd/> .
# Σοκράτης 日本語 café 🚀
:item :label \"café 日本語 Σοκράτης 🚀\" .
{ ?x :label ?l } => { ?x :verifiedLabel ?l } .
";

const UTF8_LABEL: &str = "source-utf8-café.n3";

fn assert_refused(out: &Value, expected_kind: &str) {
    assert_eq!(out["ok"], false, "expected refusal, got {out}");
    assert_eq!(
        out["error"]["kind"], expected_kind,
        "unexpected refusal kind in {out}"
    );
}

fn measure<F: FnOnce() -> T, T>(cell: &str, f: F) -> (T, u128) {
    let start = Instant::now();
    let result = f();
    let elapsed_us = start.elapsed().as_micros();
    eprintln!("[jtbd_n3_proof_matrix] cell={cell} elapsed_us={elapsed_us}");
    (result, elapsed_us)
}

fn cell_modus_ponens_valid() -> u128 {
    let ((), us) = measure("modus_ponens_valid", || {
        let derived = call_json(&json!({"op": "n3", "text": MODUS_PONENS}));
        assert_eq!(derived["ok"], true, "n3 derive failed: {derived}");
        let derived_text = derived["derived"].as_str().expect("derived string");
        assert!(
            derived_text.contains("Mortal"),
            "expected derived conclusion to mention Mortal: {derived_text}"
        );

        let proved = call_json(&json!({"op": "n3_prove", "text": MODUS_PONENS}));
        assert_eq!(proved["ok"], true, "n3_prove failed: {proved}");
        assert_eq!(proved["derived"], 1, "expected 1 derived fact: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        assert!(
            proof.contains("pe:rule"),
            "proof must record pe:rule step: {proof}"
        );

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": proof,
        }));
        assert_eq!(checked["ok"], true, "n3_check failed: {checked}");
        assert_eq!(checked["valid"], true, "proof must be valid: {checked}");
        assert_eq!(checked["verified"], 3, "two facts + one rule: {checked}");
        assert_eq!(checked["failures"], json!([]), "got {checked}");
        assert_eq!(checked["obligations"], json!([]), "got {checked}");
    });
    us
}

fn cell_chain_3_steps() -> u128 {
    let ((), us) = measure("chain_3_steps", || {
        let derived = call_json(&json!({"op": "n3", "text": CHAIN_3_STEPS}));
        assert_eq!(derived["ok"], true, "n3 derive failed: {derived}");
        let derived_text = derived["derived"].as_str().expect("derived string");
        for step in ["step1", "step2", "step3"] {
            assert!(
                derived_text.contains(step),
                "expected derived output to contain {step}: {derived_text}"
            );
        }

        let proved = call_json(&json!({"op": "n3_prove", "text": CHAIN_3_STEPS}));
        assert_eq!(proved["ok"], true, "n3_prove failed: {proved}");
        assert_eq!(proved["derived"], 3, "expected 3 derived facts: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        assert!(
            proof.contains("pe:rule"),
            "proof must record pe:rule steps: {proof}"
        );

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": CHAIN_3_STEPS,
            "proof": proof,
        }));
        assert_eq!(checked["ok"], true, "n3_check failed: {checked}");
        assert_eq!(checked["valid"], true, "proof must be valid: {checked}");
        assert_eq!(checked["verified"], 4, "one fact + three rules: {checked}");
        assert_eq!(checked["failures"], json!([]), "got {checked}");
        assert_eq!(checked["obligations"], json!([]), "got {checked}");
    });
    us
}

fn cell_tampered_conclusion() -> u128 {
    let ((), us) = measure("tampered_conclusion", || {
        let proved = call_json(&json!({"op": "n3_prove", "text": MODUS_PONENS}));
        assert_eq!(proved["ok"], true, "baseline n3_prove failed: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        assert!(
            proof.contains("Mortal"),
            "proof must mention Mortal: {proof}"
        );

        let tampered = proof.replace("Mortal", "Immortal");
        assert_ne!(tampered, proof, "tampering must change proof text");

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": tampered,
        }));
        assert_refused(&checked, "EngineRejected");
        assert_eq!(
            checked["error"]["details"]["code"], "N3-PROOF-INVALID",
            "expected N3-PROOF-INVALID detail code: {checked}"
        );
        assert_eq!(checked["error"]["details"]["valid"], false, "got {checked}");
    });
    us
}

fn cell_empty_rules() -> u128 {
    let ((), us) = measure("empty_rules", || {
        let derived = call_json(&json!({"op": "n3", "text": EMPTY_RULES}));
        assert_eq!(derived["ok"], true, "n3 derive failed: {derived}");
        let derived_text = derived["derived"].as_str().expect("derived string");
        assert!(
            derived_text.trim().is_empty(),
            "facts-only input must derive 0 triples, got: {derived_text}"
        );

        let proved = call_json(&json!({"op": "n3_prove", "text": EMPTY_RULES}));
        assert_eq!(proved["ok"], true, "n3_prove failed: {proved}");
        assert_eq!(proved["derived"], 0, "expected 0 derived facts: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": EMPTY_RULES,
            "proof": proof,
        }));
        assert_eq!(checked["ok"], true, "n3_check failed: {checked}");
        assert_eq!(checked["valid"], true, "proof must be valid: {checked}");
        assert_eq!(checked["failures"], json!([]), "got {checked}");
        assert_eq!(checked["obligations"], json!([]), "got {checked}");
    });
    us
}

fn cell_malformed_syntax() -> u128 {
    let ((), us) = measure("malformed_syntax", || {
        let derived = call_json(&json!({"op": "n3", "text": MALFORMED_N3}));
        assert_refused(&derived, "EngineRejected");

        let proved = call_json(&json!({"op": "n3_prove", "text": MALFORMED_N3}));
        assert_refused(&proved, "EngineRejected");

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": MALFORMED_N3,
        }));
        assert_refused(&checked, "EngineRejected");
    });
    us
}

fn cell_multi_byte_utf8_source_digest() -> u128 {
    let ((), us) = measure("multi_byte_utf8_source_digest", || {
        let derived = call_json(&json!({"op": "n3", "text": MULTI_BYTE_UTF8}));
        assert_eq!(derived["ok"], true, "n3 derive failed: {derived}");
        let derived_text = derived["derived"].as_str().expect("derived string");
        assert!(
            derived_text.contains("verifiedLabel"),
            "expected derived output to contain verifiedLabel: {derived_text}"
        );

        let proved = call_json(&json!({
            "op": "n3_prove",
            "text": MULTI_BYTE_UTF8,
            "label": UTF8_LABEL,
        }));
        assert_eq!(proved["ok"], true, "n3_prove failed: {proved}");
        assert_eq!(proved["derived"], 1, "expected 1 derived fact: {proved}");
        assert_eq!(
            proved["label"], UTF8_LABEL,
            "label must roundtrip: {proved}"
        );
        let proof = proved["proof"].as_str().expect("proof text");
        assert!(
            proof.contains("verifiedLabel"),
            "proof must mention verifiedLabel: {proof}"
        );

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MULTI_BYTE_UTF8,
            "proof": proof,
            "label": UTF8_LABEL,
        }));
        assert_eq!(checked["ok"], true, "n3_check failed: {checked}");
        assert_eq!(checked["valid"], true, "proof must be valid: {checked}");
        assert_eq!(checked["failures"], json!([]), "got {checked}");
        assert_eq!(checked["obligations"], json!([]), "got {checked}");
    });
    us
}

#[test]
fn modus_ponens_valid() {
    cell_modus_ponens_valid();
}

#[test]
fn chain_3_steps() {
    cell_chain_3_steps();
}

#[test]
fn tampered_conclusion() {
    cell_tampered_conclusion();
}

#[test]
fn empty_rules() {
    cell_empty_rules();
}

#[test]
fn malformed_syntax() {
    cell_malformed_syntax();
}

#[test]
fn multi_byte_utf8_source_digest() {
    cell_multi_byte_utf8_source_digest();
}

#[test]
fn jtbd_n3_proof_matrix_summary() {
    let rows = [
        ("modus_ponens_valid", cell_modus_ponens_valid()),
        ("chain_3_steps", cell_chain_3_steps()),
        ("tampered_conclusion", cell_tampered_conclusion()),
        ("empty_rules", cell_empty_rules()),
        ("malformed_syntax", cell_malformed_syntax()),
        (
            "multi_byte_utf8_source_digest",
            cell_multi_byte_utf8_source_digest(),
        ),
    ];
    let total_us: u128 = rows.iter().map(|(_, us)| *us).sum();
    eprintln!(
        "[jtbd_n3_proof_matrix] cells={} total_us={total_us}",
        rows.len()
    );
    assert_eq!(rows.len(), 6);
}
