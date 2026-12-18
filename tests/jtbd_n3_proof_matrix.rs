//! Joe Armstrong-style JTBD cross-product benchmark court for the Notation3
//! derive/prove/check ABI surface (`n3`, `n3_prove`, `n3_check`).
//!
//! Covers 15 matrix cells through `graphlaw::abi::call_json` (no mocks, no
//! direct engine shortcuts):
//! 1. `modus_ponens_valid` — 1-step modus ponens derives `:Socrates a :Mortal .`, proves, and checks `ok`.
//! 2. `chain_3_steps` — 3-step inference chain derives all 3 triples, proves, and checks `ok`.
//! 3. `tampered_conclusion` — mutating only the conclusion (keeping premises intact) fails `C1`.
//! 4. `empty_rules` — facts-only input derives 0 facts, proves empty proof, and checks `ok` with 0 verified.
//! 5. `malformed_syntax` — invalid N3 refuses typed (`EngineRejected`, non-`N3-PROOF-INVALID`) on all 3 ops.
//! 6. `multi_byte_utf8_source_digest` — multi-byte UTF-8 text/label roundtrips AND a mismatched
//!    multi-byte `pe:sourceDigest` hits `check_fact`'s `.chars().take(12)` path without panicking.
//! 7. `source_digest_omission_obligation` — stripping `pe:sourceDigest` from a fact step keeps it as
//!    an `"unverified source digest"` obligation instead of counting it as `verified`.
//! 8. `swapped_premises` — swapping two `pe:uses` premises on a rule step fails `C1`.
//! 9. `missing_rule_step` — dropping the `pe:rule` step while keeping claim & facts fails `C4` and `C7`.
//! 10. `extra_unproven_assertion` — appending an unproven claim fails `C4`.
//! 11. `duplicate_claim` — claiming the derived triple twice fails `C3`.
//! 12. `wrong_source_digest_hex` — replacing `pe:sourceDigest` with a wrong hex digest fails `C1`.
//! 13. `wrong_source_label_with_valid_digest` — changing `pe:fact` label while keeping valid digest fails `C1`.
//! 14. `forged_rule_index` — replacing `pe:rule 2` with `pe:rule 99` in a 3-step chain fails `C1`.
//! 15. `forged_binding_mismatch` — tampering a `pe:binding` value on a rule step fails `C1`.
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

fn replace_first_source_digest(proof: &str, new_digest: &str) -> String {
    let prefix = "pe:sourceDigest \"";
    let start = proof
        .find(prefix)
        .expect("proof must contain pe:sourceDigest")
        + prefix.len();
    let end = start
        + proof[start..]
            .find('"')
            .expect("pe:sourceDigest literal must close");
    format!("{}{new_digest}{}", &proof[..start], &proof[end..])
}

fn strip_first_source_digest(proof: &str) -> String {
    let mut lines: Vec<String> = proof.lines().map(str::to_owned).collect();
    let idx = lines
        .iter()
        .position(|line| line.contains("pe:sourceDigest \""))
        .expect("proof must contain pe:sourceDigest");
    assert!(idx > 0, "pe:sourceDigest must follow a pe:fact line");
    let prev = lines[idx - 1]
        .trim_end()
        .strip_suffix(';')
        .expect("line before pe:sourceDigest must end with ';'");
    lines[idx - 1] = format!("{prev}.");
    lines.remove(idx);
    format!("{}\n", lines.join("\n"))
}

fn cell_modus_ponens_valid() -> u128 {
    let ((), us) = measure("modus_ponens_valid", || {
        let derived = call_json(&json!({"op": "n3", "text": MODUS_PONENS}));
        assert_eq!(derived["ok"], true, "n3 derive failed: {derived}");
        let derived_text = derived["derived"].as_str().expect("derived string");
        assert!(
            derived_text.contains(":Socrates a :Mortal ."),
            "expected exact derived triple `:Socrates a :Mortal .`: {derived_text}"
        );

        let proved = call_json(&json!({"op": "n3_prove", "text": MODUS_PONENS}));
        assert_eq!(proved["ok"], true, "n3_prove failed: {proved}");
        assert_eq!(proved["derived"], 1, "expected 1 derived fact: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        assert!(
            proof.contains("pe:rule"),
            "proof must record pe:rule step: {proof}"
        );
        assert!(
            proof.contains("pe:sourceDigest"),
            "proof must record pe:sourceDigest on fact steps: {proof}"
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
        for expected in [":a :step1 :b .", ":a :step2 :b .", ":a :step3 :b ."] {
            assert!(
                derived_text.contains(expected),
                "expected derived output to contain `{expected}`: {derived_text}"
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
            proof.contains(":Socrates a :Mortal"),
            "proof must contain conclusion `:Socrates a :Mortal`: {proof}"
        );

        // Mutate only the conclusion triple so the source fact step and
        // `pe:uses` premise stay intact.
        let tampered = proof.replace(":Socrates a :Mortal", ":Socrates a :Immortal");
        assert_ne!(tampered, proof, "tampering must change proof text");
        assert!(
            tampered.contains(":Human rdfs:subClassOf :Mortal"),
            "premise must remain untampered so failure targets the conclusion: {tampered}"
        );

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
        let failures = checked["error"]["details"]["failures"]
            .as_array()
            .expect("failures array");
        assert!(
            failures.iter().any(|f| {
                f["condition"] == "C1"
                    && f["detail"]
                        .as_str()
                        .is_some_and(|d| d.contains("does not follow from rule 1"))
            }),
            "expected C1 rule-reperformance failure, got: {failures:?}"
        );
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
        assert!(
            proof.trim().is_empty(),
            "facts-only proof must be empty, got: {proof}"
        );

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": EMPTY_RULES,
            "proof": proof,
        }));
        assert_eq!(checked["ok"], true, "n3_check failed: {checked}");
        assert_eq!(checked["valid"], true, "proof must be valid: {checked}");
        assert_eq!(
            checked["verified"], 0,
            "expected 0 verified steps: {checked}"
        );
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
        assert!(
            checked["error"]["details"].is_null(),
            "malformed syntax must refuse as a parse error, not N3-PROOF-INVALID: {checked}"
        );
    });
    us
}

fn cell_multi_byte_utf8_source_digest() -> u128 {
    let ((), us) = measure("multi_byte_utf8_source_digest", || {
        let derived = call_json(&json!({"op": "n3", "text": MULTI_BYTE_UTF8}));
        assert_eq!(derived["ok"], true, "n3 derive failed: {derived}");
        let derived_text = derived["derived"].as_str().expect("derived string");
        assert!(
            derived_text.contains(":item :verifiedLabel \"café 日本語 Σοκράτης 🚀\" ."),
            "expected exact derived triple with multi-byte UTF-8 literal: {derived_text}"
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
        assert!(
            proof.contains("pe:sourceDigest"),
            "proof must record pe:sourceDigest: {proof}"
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

        // Exercise `check_fact`'s `recorded != source_digest` truncation path
        // (`.chars().take(12)`). Byte index 12 lands inside a 2-byte `é` code
        // point in `"aéééééééééééé"`, so byte slicing would panic.
        let forged_utf8_digest = "aéééééééééééé";
        let mismatched = replace_first_source_digest(proof, forged_utf8_digest);
        let checked_mismatch = call_json(&json!({
            "op": "n3_check",
            "source": MULTI_BYTE_UTF8,
            "proof": mismatched,
            "label": UTF8_LABEL,
        }));
        assert_refused(&checked_mismatch, "EngineRejected");
        assert_eq!(
            checked_mismatch["error"]["details"]["code"], "N3-PROOF-INVALID",
            "expected N3-PROOF-INVALID detail code: {checked_mismatch}"
        );
        let failures = checked_mismatch["error"]["details"]["failures"]
            .as_array()
            .expect("failures array");
        assert!(
            failures.iter().any(|f| {
                f["condition"] == "C1"
                    && f["detail"].as_str().is_some_and(|d| {
                        d.contains("cross-document splice") && d.contains("aééééééééééé…")
                    })
            }),
            "expected C1 cross-document splice with 12-char UTF-8 prefix, got: {failures:?}"
        );
    });
    us
}

fn cell_source_digest_omission_obligation() -> u128 {
    let ((), us) = measure("source_digest_omission_obligation", || {
        let proved = call_json(&json!({"op": "n3_prove", "text": MODUS_PONENS}));
        assert_eq!(proved["ok"], true, "baseline n3_prove failed: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        let stripped = strip_first_source_digest(proof);

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": stripped,
        }));
        assert_eq!(checked["ok"], true, "n3_check failed: {checked}");
        assert_eq!(checked["valid"], true, "proof must remain valid: {checked}");
        assert_eq!(
            checked["verified"], 2,
            "omitting one pe:sourceDigest must keep that fact out of verified: {checked}"
        );
        assert_eq!(checked["failures"], json!([]), "got {checked}");
        let obligations = checked["obligations"]
            .as_array()
            .expect("obligations array");
        assert_eq!(
            obligations.len(),
            1,
            "expected 1 unverified source digest obligation: {checked}"
        );
        assert_eq!(
            obligations[0]["kind"], "unverified source digest",
            "unexpected obligation kind: {checked}"
        );
    });
    us
}

fn assert_proof_invalid_condition(checked: &Value, expected_condition: &str, needle: &str) {
    assert_refused(checked, "EngineRejected");
    assert_eq!(
        checked["error"]["details"]["code"], "N3-PROOF-INVALID",
        "expected N3-PROOF-INVALID detail code: {checked}"
    );
    assert_eq!(checked["error"]["details"]["valid"], false, "got {checked}");
    let failures = checked["error"]["details"]["failures"]
        .as_array()
        .expect("failures array");
    assert!(
        failures.iter().any(|f| {
            f["condition"] == expected_condition
                && f["detail"].as_str().is_some_and(|d| d.contains(needle))
        }),
        "expected {expected_condition} failure containing `{needle}`, got: {failures:?}"
    );
}

fn cell_swapped_premises() -> u128 {
    let ((), us) = measure("swapped_premises", || {
        let proved = call_json(&json!({"op": "n3_prove", "text": MODUS_PONENS}));
        assert_eq!(proved["ok"], true, "baseline n3_prove failed: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        let p1 = "{ :Socrates a :Human . },";
        let p2 = "{ :Human rdfs:subClassOf :Mortal . }.";
        assert!(
            proof.contains(p1) && proof.contains(p2),
            "expected both pe:uses lines in proof: {proof}"
        );
        let placeholder = "__SWAPPED_PREMISE__";
        let swapped = proof
            .replace(p1, placeholder)
            .replace(p2, "{ :Socrates a :Human . }.")
            .replace(placeholder, "{ :Human rdfs:subClassOf :Mortal . },");
        assert_ne!(swapped, proof, "swapping must change proof text");

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": swapped,
        }));
        assert_proof_invalid_condition(&checked, "C1", "premise 1");
    });
    us
}

fn cell_missing_rule_step() -> u128 {
    let ((), us) = measure("missing_rule_step", || {
        let proved = call_json(&json!({"op": "n3_prove", "text": MODUS_PONENS}));
        assert_eq!(proved["ok"], true, "baseline n3_prove failed: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        // Drop the blank-line-separated block that carries `pe:rule 1`.
        let blocks: Vec<&str> = proof.split("\n\n").collect();
        let kept: Vec<&str> = blocks
            .into_iter()
            .filter(|b| !b.contains("pe:rule"))
            .collect();
        let truncated = format!("{}\n", kept.join("\n\n"));
        assert_ne!(truncated, proof, "dropping rule step must change proof");
        assert!(
            !truncated.contains("pe:rule"),
            "truncated proof must not contain pe:rule: {truncated}"
        );

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": truncated,
        }));
        assert_proof_invalid_condition(&checked, "C4", "no step concludes it");
        assert_proof_invalid_condition(&checked, "C7", "serves no claim");
    });
    us
}

fn cell_extra_unproven_assertion() -> u128 {
    let ((), us) = measure("extra_unproven_assertion", || {
        let proved = call_json(&json!({"op": "n3_prove", "text": MODUS_PONENS}));
        assert_eq!(proved["ok"], true, "baseline n3_prove failed: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        let forged = format!("{proof}\n:Socrates a :Immortal .\n");

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": forged,
        }));
        assert_proof_invalid_condition(&checked, "C4", "no step concludes it");
    });
    us
}

fn cell_duplicate_claim() -> u128 {
    let ((), us) = measure("duplicate_claim", || {
        let proved = call_json(&json!({"op": "n3_prove", "text": MODUS_PONENS}));
        assert_eq!(proved["ok"], true, "baseline n3_prove failed: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        let forged = format!("{proof}\n:Socrates a :Mortal .\n");

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": forged,
        }));
        assert_proof_invalid_condition(&checked, "C3", "claimed more than once");
    });
    us
}

fn cell_wrong_source_digest_hex() -> u128 {
    let ((), us) = measure("wrong_source_digest_hex", || {
        let proved = call_json(&json!({"op": "n3_prove", "text": MODUS_PONENS}));
        assert_eq!(proved["ok"], true, "baseline n3_prove failed: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        let forged = replace_first_source_digest(proof, "deadbeefdeadbeefdeadbeefdeadbeef");
        assert_ne!(forged, proof, "digest replacement must change proof");

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": forged,
        }));
        assert_proof_invalid_condition(&checked, "C1", "cross-document splice");
    });
    us
}

fn cell_wrong_source_label_with_valid_digest() -> u128 {
    let ((), us) = measure("wrong_source_label_with_valid_digest", || {
        let proved = call_json(&json!({
            "op": "n3_prove",
            "text": MODUS_PONENS,
            "label": "real.n3",
        }));
        assert_eq!(proved["ok"], true, "baseline n3_prove failed: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        let forged = proof.replacen("pe:fact \"real.n3\"", "pe:fact \"forged.n3\"", 1);
        assert_ne!(forged, proof, "label replacement must change proof");

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": forged,
            "label": "real.n3",
        }));
        assert_proof_invalid_condition(&checked, "C1", "names source \"forged.n3\"");
    });
    us
}

fn cell_forged_rule_index() -> u128 {
    let ((), us) = measure("forged_rule_index", || {
        let proved = call_json(&json!({"op": "n3_prove", "text": CHAIN_3_STEPS}));
        assert_eq!(proved["ok"], true, "baseline n3_prove failed: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        let forged = proof.replacen("pe:rule 2", "pe:rule 99", 1);
        assert_ne!(forged, proof, "rule index replacement must change proof");

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": CHAIN_3_STEPS,
            "proof": forged,
        }));
        assert_proof_invalid_condition(&checked, "C1", "cites rule 99");
    });
    us
}

fn cell_forged_binding_mismatch() -> u128 {
    let ((), us) = measure("forged_binding_mismatch", || {
        let proved = call_json(&json!({"op": "n3_prove", "text": MODUS_PONENS}));
        assert_eq!(proved["ok"], true, "baseline n3_prove failed: {proved}");
        let proof = proved["proof"].as_str().expect("proof text");
        let target = "pe:var \"s\"; pe:value :Socrates";
        assert!(
            proof.contains(target),
            "expected binding `{target}` in proof: {proof}"
        );
        let forged = proof.replace(target, "pe:var \"s\"; pe:value :Plato");
        assert_ne!(forged, proof, "binding tamper must change proof");

        let checked = call_json(&json!({
            "op": "n3_check",
            "source": MODUS_PONENS,
            "proof": forged,
        }));
        assert_proof_invalid_condition(&checked, "C1", "premise 1");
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
fn source_digest_omission_obligation() {
    cell_source_digest_omission_obligation();
}

#[test]
fn swapped_premises() {
    cell_swapped_premises();
}

#[test]
fn missing_rule_step() {
    cell_missing_rule_step();
}

#[test]
fn extra_unproven_assertion() {
    cell_extra_unproven_assertion();
}

#[test]
fn duplicate_claim() {
    cell_duplicate_claim();
}

#[test]
fn wrong_source_digest_hex() {
    cell_wrong_source_digest_hex();
}

#[test]
fn wrong_source_label_with_valid_digest() {
    cell_wrong_source_label_with_valid_digest();
}

#[test]
fn forged_rule_index() {
    cell_forged_rule_index();
}

#[test]
fn forged_binding_mismatch() {
    cell_forged_binding_mismatch();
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
        (
            "source_digest_omission_obligation",
            cell_source_digest_omission_obligation(),
        ),
        ("swapped_premises", cell_swapped_premises()),
        ("missing_rule_step", cell_missing_rule_step()),
        ("extra_unproven_assertion", cell_extra_unproven_assertion()),
        ("duplicate_claim", cell_duplicate_claim()),
        ("wrong_source_digest_hex", cell_wrong_source_digest_hex()),
        (
            "wrong_source_label_with_valid_digest",
            cell_wrong_source_label_with_valid_digest(),
        ),
        ("forged_rule_index", cell_forged_rule_index()),
        ("forged_binding_mismatch", cell_forged_binding_mismatch()),
    ];
    let total_us: u128 = rows.iter().map(|(_, us)| *us).sum();
    eprintln!(
        "[jtbd_n3_proof_matrix] cells={} total_us={total_us}",
        rows.len()
    );
    assert_eq!(rows.len(), 15);
}
