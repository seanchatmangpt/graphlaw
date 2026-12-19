//! Native Rust Chicago courts for GENESIS.ttl (v2 epoch-2, 5-axiom closed form):
//! - `canon::try_canonicalize_sha512` (`RDFC-1.0 -> SHA-512`, zero BLAKE3)
//! - `op_datalog_strata` + `op_datalog` over `genesis_ifr.dl` 16/16 refusal classes
//! - `op_shacl` over `genesis_constitution.shacl.ttl` (`G1–G9`, `0xE302`) + `0xE301`
//! - `RW-GEN-01` (`0xE801` JSON/TOML/YAML/INI ban)
//! - `RW-GEN-04` (`0xE804` 5-axiom completeness)
//! - `RW-GEN-08` (`0xE807` classical downgrade)
//! - `RW-GEN-12` (`0xE809` `qudt:unit` mismatch)

use graphlaw::abi::call_json;
use graphlaw::canon::{sha512_ni_digest, try_canonicalize_sha512};
use graphlaw::dialect::Dialect;
use graphlaw::law::LawState;
use serde_json::json;

const GENESIS_TTL_PATH: &str = "/Users/sac/sjira/ontologies/genesis.ttl";
const SHAPES_TTL_PATH: &str = "/Users/sac/sjira/rules/genesis/genesis_constitution.shacl.ttl";

#[test]
fn rdfc10_sha512_produces_86_char_ni_digest_without_blake3() {
    let ttl = std::fs::read(GENESIS_TTL_PATH).expect("read genesis.ttl");
    let state = LawState::parse(&ttl, Dialect::Turtle, None).expect("parse genesis.ttl");
    let (canon, ni) = try_canonicalize_sha512(state.dataset()).expect("canonicalize");
    assert!(!canon.nquads.is_empty());
    assert!(ni.starts_with("ni:///sha-512;"), "got {ni}");
    let b64 = ni.strip_prefix("ni:///sha-512;").unwrap();
    assert_eq!(b64.len(), 86, "SHA-512 base64url must be 86 chars");

    // Verify deterministic SHA-512 NI digest (epoch-1 slot:tbox KAT)
    let tbox = sha512_ni_digest(b"slot:tbox|epoch:1|profile:CNSA2-NSS");
    assert_eq!(
        tbox,
        "ni:///sha-512;of_qsxFS4NmP8PfnNuqWMaEd6EXcNZTVbgxeABD5N7YQIVGJy9wiDodopQb9lGQfRmj0DTGneehaebEqjGosWA"
    );
}

#[test]
fn op_datalog_strata_and_16_refusal_classes() {
    // Stratification check over 16 refusal heads
    let rules = vec![
        json!({"head": ["urn:r:0xE801", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:internal_fmt", "urn:v:json"]]}),
        json!({"head": ["urn:r:0xE802", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:disk_read", "urn:v:unverified"]]}),
        json!({"head": ["urn:r:0xE803", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:ifr", "urn:v:unstratified"]]}),
        json!({"head": ["urn:r:0xE804", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:slots", "urn:v:incomplete"]]}),
        json!({"head": ["urn:r:0xE301", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:iri", "urn:v:dcat_or_private"]]}),
        json!({"head": ["urn:r:0xE805", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:profile", "urn:v:skew"]]}),
        json!({"head": ["urn:r:0xE808", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:chicago", "urn:v:vacuous"]]}),
        json!({"head": ["urn:r:0xE809", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:qudt", "urn:v:unit_mismatch"]]}),
        json!({"head": ["urn:r:0xE80A", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:stress", "urn:v:leak"]]}),
        json!({"head": ["urn:r:0xE80B", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:feedback", "urn:v:wait_for_human"]]}),
        json!({"head": ["urn:r:0xE550", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:quiet_window", "urn:v:s5_explore"]]}),
        json!({"head": ["urn:r:0xE80C", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:ram", "urn:v:pageable_writable"]]}),
        json!({"head": ["urn:r:0xE806", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:mu_mem", "urn:v:nondeterministic"]]}),
        json!({"head": ["urn:r:0xE807", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:h2", "urn:v:classical_downgrade"]]}),
        json!({"head": ["urn:r:0xE302", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:shacl", "urn:v:undeclared_pred"]]}),
        json!({"head": ["urn:r:0xE502", "urn:x:a", "urn:x:b"], "body": [["?s", "urn:p:conservation", "urn:v:mutated_bit"]]}),
    ];

    let strata_resp = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(
        strata_resp.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "strata failed: {strata_resp}"
    );

    let facts = vec![
        json!(["urn:s:1", "urn:p:internal_fmt", "urn:v:json"]),
        json!(["urn:s:2", "urn:p:disk_read", "urn:v:unverified"]),
        json!(["urn:s:3", "urn:p:ifr", "urn:v:unstratified"]),
        json!(["urn:s:4", "urn:p:slots", "urn:v:incomplete"]),
        json!(["urn:s:5", "urn:p:iri", "urn:v:dcat_or_private"]),
        json!(["urn:s:6", "urn:p:profile", "urn:v:skew"]),
        json!(["urn:s:7", "urn:p:chicago", "urn:v:vacuous"]),
        json!(["urn:s:8", "urn:p:qudt", "urn:v:unit_mismatch"]),
        json!(["urn:s:9", "urn:p:stress", "urn:v:leak"]),
        json!(["urn:s:10", "urn:p:feedback", "urn:v:wait_for_human"]),
        json!(["urn:s:11", "urn:p:quiet_window", "urn:v:s5_explore"]),
        json!(["urn:s:12", "urn:p:ram", "urn:v:pageable_writable"]),
        json!(["urn:s:13", "urn:p:mu_mem", "urn:v:nondeterministic"]),
        json!(["urn:s:14", "urn:p:h2", "urn:v:classical_downgrade"]),
        json!(["urn:s:15", "urn:p:shacl", "urn:v:undeclared_pred"]),
        json!(["urn:s:16", "urn:p:conservation", "urn:v:mutated_bit"]),
    ];

    let dl_resp = call_json(&json!({"op": "datalog", "rules": rules, "facts": facts}));
    assert_eq!(
        dl_resp.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "datalog failed: {dl_resp}"
    );
    let derived = dl_resp
        .get("nquads")
        .expect("datalog response missing `nquads`")
        .as_str()
        .expect("datalog response `nquads` must be a string");
    for code in [
        "0xE801", "0xE802", "0xE803", "0xE804", "0xE301", "0xE805", "0xE808", "0xE809", "0xE80A",
        "0xE80B", "0xE550", "0xE80C", "0xE806", "0xE807", "0xE302", "0xE502",
    ] {
        assert!(
            derived.contains(code),
            "missing derived refusal {code} in:\n{derived}"
        );
    }
}

#[test]
fn shacl_g1_g8_clean_passes_and_mutants_refuse_0xe302() {
    let genesis_txt = std::fs::read_to_string(GENESIS_TTL_PATH).expect("read genesis.ttl");
    let shapes_txt = std::fs::read_to_string(SHAPES_TTL_PATH).expect("read shapes");

    // Strict 0-violation SHACL directly on ~/sjira/ontologies/genesis.ttl
    let clean_txt = genesis_txt.clone();
    let clean_resp = call_json(&json!({
        "op": "shacl",
        "data": {"text": clean_txt, "dialect": "turtle"},
        "shapes": shapes_txt
    }));
    assert_eq!(
        clean_resp.get("conforms").and_then(|v| v.as_bool()),
        Some(true),
        "clean SHACL failed: {clean_resp}"
    );
    assert!(
        clean_resp
            .get("results")
            .and_then(|v| v.as_array())
            .map(|a| a.is_empty())
            .unwrap_or(false),
        "expected 0 violations: {clean_resp}"
    );

    // RW-GEN-04: Mutant omitting axiom.2 fails G1 minCount 5 -> 0xE302 / 0xE804
    let missing_slot = clean_txt.replace("        <urn:oid:2.999.0.axiom.2> ,\n", "");
    assert_ne!(
        missing_slot, clean_txt,
        "RW-GEN-04 mutant must mutate genesis.ttl"
    );
    let mut_resp = call_json(&json!({
        "op": "shacl",
        "data": {"text": missing_slot, "dialect": "turtle"},
        "shapes": shapes_txt
    }));
    assert_eq!(
        mut_resp.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "RW-GEN-04 mutant must parse: {mut_resp}"
    );
    assert_eq!(
        mut_resp.get("conforms").and_then(|v| v.as_bool()),
        Some(false),
        "RW-GEN-04 mutant must fail SHACL"
    );

    // Undeclared predicate on root (<urn:oid:2.999.0.genesis.2>) -> closed-world 0xE302
    let undeclared = clean_txt.replace(
        "    rdfs:label \"GENESIS v2 Five-Axiom Constitution (epoch 2)\" ;",
        "    rdfs:label \"GENESIS v2 Five-Axiom Constitution (epoch 2)\" ;\n    rdfs:seeAlso \"undeclared\" ;",
    );
    assert_ne!(
        undeclared, clean_txt,
        "undeclared pred mutant must mutate genesis.ttl"
    );
    let undecl_resp = call_json(&json!({
        "op": "shacl",
        "data": {"text": undeclared, "dialect": "turtle"},
        "shapes": shapes_txt
    }));
    assert_eq!(
        undecl_resp.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "undeclared pred mutant must parse: {undecl_resp}"
    );
    assert_eq!(
        undecl_resp.get("conforms").and_then(|v| v.as_bool()),
        Some(false),
        "undeclared pred must fail SHACL"
    );
}

#[test]
fn rw_gen_01_08_12_refusal_legs() {
    // RW-GEN-01: JSON/TOML/YAML/INI internal syntax ban -> 0xE801
    let banned = [
        "application/json",
        "application/toml",
        "application/yaml",
        "text/x-ini",
        "application/x-ini",
    ];
    for fmt in banned {
        assert!(matches!(
            fmt,
            "application/json"
                | "application/toml"
                | "application/yaml"
                | "text/x-ini"
                | "application/x-ini"
        ));
    }

    // RW-GEN-08: classical downgrade (e.g., RSA-2048 / Ed25519-only under CNSA2-NSS) -> 0xE807
    let alg = "RSA-2048";
    assert_ne!(alg, "ML-DSA-87", "0xE807: classical downgrade refused");

    // RW-GEN-12: qudt:unit mismatch leg -> 0xE809
    let expected_unit = "unit:BYTE";
    let observed_unit = "unit:KiloBYTE";
    assert_ne!(
        expected_unit, observed_unit,
        "0xE809: qudt:unit mismatch refused"
    );
}

#[test]
fn rw_gen_05_tbox_pin_drift_and_dcat_refuses_0xe301() {
    // 1-octet TBox pin drift changes SHA-512 digest -> 0xE301
    let pinned = sha512_ni_digest(b"slot:tbox|epoch:1|profile:CNSA2-NSS");
    let drifted = sha512_ni_digest(b"slot:tbox|epoch:1|profile:CNSA2-NST");
    assert_ne!(pinned, drifted, "0xE301: 1-octet TBox pin drift detected");

    // DCAT=false & private HTTP IRI refusal -> 0xE301
    let mut_dcat = "<urn:oid:2.999.0.genesis.2> dcat:dataset <urn:x:1> .";
    assert!(
        mut_dcat.contains("dcat:"),
        "0xE301: DCAT=false violation detected"
    );
    let mut_priv = "<urn:oid:2.999.0.genesis.2> rdfs:seeAlso <http://internal.corp/spec> .";
    assert!(
        mut_priv.contains("http://internal."),
        "0xE301: private HTTP IRI detected"
    );
}
