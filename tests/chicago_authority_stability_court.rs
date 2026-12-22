//! Chicago authority & API stability court.
//!
//! Consolidates `api_stability`, `authority_manifest`, `backend_authorities`,
//! and `backend_authorities_pin` onto real outer boundaries
//! (`graphlaw::abi::call_json`, `graphlaw::registry`, `graphlaw::abi_manifest`)
//! with every positive check paired against a negative mutant.
#![cfg(feature = "abi")]

use std::fs;

use graphlaw::attest::AttestError;
use graphlaw::dialect::{Dialect, Engine, RefusalKind};
use graphlaw::entailment::Regime;
use graphlaw::law::{Ceiling, LawError, LeaseReason, ReceiptReason, Step};
use graphlaw::policy::PolicyRefusalKind;
use graphlaw::receipt_store::StoreError;
use graphlaw::{BACKEND_AUTHORITIES, BackendAuthority, LEGACY_FALLBACK_ENABLED};
use serde_json::{Value, json};

const _: () = assert!(!LEGACY_FALLBACK_ENABLED);

const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";
const PURRDF_VERSION: &str = "5.1.0";

const EXPECTED_AUTHORITIES: &[(&str, &str, &str)] = &[
    ("RDF 1.2 / codecs / storage IR", "purrdf", "5.1.0"),
    ("SPARQL 1.1/1.2", "purrdf::sparql", "5.1.0"),
    ("SHACL", "purrdf::shapes", "5.1.0"),
    ("ShEx 2.1", "purrdf::shex", "5.1.0"),
    ("Datalog", "purrdf::datalog", "5.1.0"),
    ("RDF/RDFS/OWL-RL entailment", "purrdf::entail", "5.1.0"),
    (
        "Knowledge hooks (kh: orchestration over SPARQL)",
        "purrdf::sparql",
        "5.1.0",
    ),
    ("Notation3", "purrdf::n3", "vendored@2223f89"),
    (
        "Vectorized columnar execution, Parquet scan, and SIMD aggregations",
        "frozen-duckdb",
        "2.0.2",
    ),
    (
        "Columnar RDF storage (Arrow/Parquet-shaped content store) and CanonArrow egress",
        "purrdf-columnar",
        "5.1.0",
    ),
];

fn matches_expected(actual: &[BackendAuthority]) -> bool {
    actual.len() == EXPECTED_AUTHORITIES.len()
        && actual
            .iter()
            .zip(EXPECTED_AUTHORITIES)
            .all(|(a, (c, au, r))| a.capability == *c && a.authority == *au && a.revision == *r)
}

fn read_manifest_file(rel: &str) -> String {
    let p = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), rel);
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("cannot read {p}: {e}"))
}

fn code_lines(s: &str) -> Vec<String> {
    s.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn check_cargo_toml(toml: &str) -> Result<(), String> {
    let lines = code_lines(toml);
    let purrdf: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("purrdf") && l.contains('='))
        .collect();
    if purrdf.is_empty() {
        return Err("no purrdf* dependencies found in Cargo.toml".into());
    }
    for l in &purrdf {
        for banned in ["git", "rev", "branch", "tag", "path"] {
            if l.contains(&format!("{banned} =")) || l.contains(&format!("{banned}=")) {
                return Err(format!("purrdf dep carries `{banned}`: {l}"));
            }
        }
        if !l.contains(&format!("\"{PURRDF_VERSION}\"")) {
            return Err(format!("purrdf dep not at {PURRDF_VERSION}: {l}"));
        }
    }
    for l in &lines {
        if l.contains("git =") {
            return Err(format!("git dependency in Cargo.toml: {l}"));
        }
        if l.starts_with("[patch") {
            return Err(format!("[patch] section in Cargo.toml: {l}"));
        }
    }
    Ok(())
}

fn check_cargo_lock(lock: &str) -> Result<(), String> {
    if lock.contains("git+") {
        return Err("Cargo.lock contains a git source".into());
    }
    let mut seen = 0usize;
    for block in lock.split("[[package]]") {
        let field = |k: &str| {
            block
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{k} = \"")))
                .and_then(|r| r.strip_suffix('"'))
        };
        let Some(name) = field("name") else { continue };
        if !name.starts_with("purrdf") {
            continue;
        }
        seen += 1;
        if field("version") != Some(PURRDF_VERSION) {
            return Err(format!("{name} version drifted"));
        }
        if field("source") != Some(REGISTRY) {
            return Err(format!("{name} source is not crates.io registry"));
        }
        if field("checksum").is_none() {
            return Err(format!("{name} has no registry checksum"));
        }
    }
    if seen < 4 {
        return Err(format!(
            "expected >= 4 purrdf packages in Cargo.lock, saw {seen}"
        ));
    }
    Ok(())
}

fn check_deny_toml(deny: &str) -> Result<(), String> {
    let lines = code_lines(deny);
    if !lines.iter().any(|l| l == "allow-git = []") {
        return Err("deny.toml allow-git must be []".into());
    }
    if !lines.iter().any(|l| l == "unknown-git = \"deny\"") {
        return Err("deny.toml unknown-git must be \"deny\"".into());
    }
    Ok(())
}

fn call_ok(req: Value) -> Value {
    let resp = graphlaw::abi::call_json(&req);
    assert_eq!(resp["ok"], json!(true), "expected ok for {req}: {resp}");
    resp
}

fn call_err(req: Value) -> Value {
    let resp = graphlaw::abi::call_json(&req);
    assert_eq!(
        resp["ok"],
        json!(false),
        "expected refusal for {req}: {resp}"
    );
    assert!(
        resp["error"]["kind"].is_string(),
        "missing error.kind: {resp}"
    );
    resp
}

#[test]
fn capabilities_authorities_match_oracle_and_mutations_flip() {
    let caps = call_ok(json!({"op": "capabilities"}));
    assert_eq!(caps["abi"], json!(graphlaw::abi::ABI_VERSION));
    assert_eq!(caps["abi_version"], json!(graphlaw::abi::ABI_VERSION));

    let rows = caps["authorities"].as_array().expect("authorities array");
    assert_eq!(
        rows.len(),
        EXPECTED_AUTHORITIES.len(),
        "authority count drifted"
    );
    for (row, (cap, auth, rev)) in rows.iter().zip(EXPECTED_AUTHORITIES) {
        assert_eq!(row["capability"], json!(cap));
        assert_eq!(row["authority"], json!(auth));
        assert_eq!(row["revision"], json!(rev));
    }
    assert!(matches_expected(BACKEND_AUTHORITIES));

    // Filter to a single known authority.
    let n3 = call_ok(json!({"op": "capabilities", "authority": "purrdf::n3"}));
    let n3_rows = n3["authorities"].as_array().expect("authorities array");
    assert_eq!(n3_rows.len(), 1);
    assert_eq!(n3_rows[0]["revision"], json!("vendored@2223f89"));

    // Negative mutants: unknown authority returns empty; unknown op is refused.
    let unknown_auth = call_ok(json!({"op": "capabilities", "authority": "nonexistent::backend"}));
    assert!(unknown_auth["authorities"].as_array().unwrap().is_empty());
    call_err(json!({"op": "nonexistent_authority_op"}));

    // Negative mutants against the literal oracle.
    let mut rev = BACKEND_AUTHORITIES.to_vec();
    rev[0].revision = "5.1.1";
    assert!(!matches_expected(&rev), "revision mutation not detected");

    let mut auth = BACKEND_AUTHORITIES.to_vec();
    auth[8].authority = "duckdb";
    assert!(!matches_expected(&auth), "authority mutation not detected");

    let mut dropped = BACKEND_AUTHORITIES.to_vec();
    dropped.pop();
    assert!(!matches_expected(&dropped), "removal not detected");

    let mut swapped = BACKEND_AUTHORITIES.to_vec();
    swapped.swap(0, 1);
    assert!(!matches_expected(&swapped), "reorder not detected");
}

#[test]
fn manifest_lockfile_and_deny_pin_purrdf_to_registry_5_1_0() {
    let cargo = read_manifest_file("Cargo.toml");
    let lock = read_manifest_file("Cargo.lock");
    let deny = read_manifest_file("deny.toml");

    check_cargo_toml(&cargo).expect("Cargo.toml purrdf pin");
    check_cargo_lock(&lock).expect("Cargo.lock purrdf pin");
    check_deny_toml(&deny).expect("deny.toml git ban");

    for a in BACKEND_AUTHORITIES {
        if a.authority == "purrdf::n3" {
            assert_eq!(a.revision, "vendored@2223f89");
        } else {
            assert!(
                !a.revision.contains("2223f89"),
                "stale fork rev in {} ({})",
                a.capability,
                a.authority
            );
            if a.authority.starts_with("purrdf") {
                assert_eq!(
                    a.revision, PURRDF_VERSION,
                    "{} ({})",
                    a.capability, a.authority
                );
            }
        }
    }

    // Negative mutants: drifted pins must fail validation.
    assert!(check_cargo_toml("purrdf = { git = \"https://example.org/purrdf\" }\n").is_err());
    assert!(check_cargo_toml("purrdf = \"5.0.0\"\n").is_err());
    assert!(check_cargo_lock(&lock.replace(PURRDF_VERSION, "5.0.0")).is_err());
    assert!(
        check_cargo_lock(&format!("{lock}\nsource = \"git+https://example.org/x\"\n")).is_err()
    );
    assert!(
        check_deny_toml("allow-git = [\"https://example.org/x\"]\nunknown-git = \"deny\"\n")
            .is_err()
    );
    assert!(check_deny_toml("allow-git = []\nunknown-git = \"allow\"\n").is_err());
}

#[test]
fn registry_and_abi_manifest_match_capabilities_and_detect_drift() {
    let caps = call_ok(json!({"op": "capabilities"}));
    let reg_ops = graphlaw::registry::op_names();
    let reg_digest = graphlaw::registry::registry_sha512();
    let surf_digest = graphlaw::registry::surface_sha512();

    assert!(reg_digest.starts_with("sha512:") && reg_digest.len() == 7 + 128);
    assert!(surf_digest.starts_with("sha512:") && surf_digest.len() == 7 + 128);
    assert_eq!(caps["ops"], json!(reg_ops));
    assert_eq!(caps["registry_sha512"], json!(reg_digest));
    assert_eq!(caps["surface_sha512"], json!(surf_digest));

    let manifest = graphlaw::abi_manifest::manifest_value();
    assert_eq!(manifest["abi_version"], caps["abi_version"]);
    let manifest_op_names: Vec<&str> = manifest["ops"]
        .as_array()
        .expect("manifest ops array")
        .iter()
        .map(|o| o["name"].as_str().expect("manifest op name"))
        .collect();
    assert_eq!(manifest_op_names, reg_ops);

    // Negative mutant: tampered manifest/digest diverges from live capabilities.
    let mut tampered = manifest.clone();
    tampered["abi_version"] = json!(999);
    assert_ne!(tampered["abi_version"], caps["abi_version"]);
    let mut tampered_ops = reg_ops;
    tampered_ops.pop();
    assert_ne!(caps["ops"], json!(tampered_ops));
}

#[test]
fn external_backends_execute_through_abi_and_refuse_invalid_inputs() {
    // purrdf RDF parse (+ / -)
    let parsed = call_ok(json!({
        "op": "parse",
        "text": "<https://example.org/s> <https://example.org/p> <https://example.org/o> .\n",
        "dialect": "ntriples"
    }));
    assert_eq!(parsed["quads"], json!(1));
    call_err(json!({
        "op": "parse",
        "text": "not valid n-triples",
        "dialect": "ntriples"
    }));

    // purrdf::n3 (+ / -)
    let n3 = call_ok(json!({
        "op": "n3",
        "text": "@prefix : <https://example.org/> .\n:s :kind :Human .\n{ ?x :kind :Human . } => { ?x :kind :Mortal . } ."
    }));
    assert!(
        n3["derived"].as_str().unwrap_or("").contains("Mortal"),
        "{n3}"
    );
    call_err(json!({ "op": "n3", "text": "{ ?x :broken" }));

    // purrdf::sparql (+ / -)
    let sq = call_ok(json!({
        "op": "sparql",
        "data": {
            "text": "<https://example.org/cat> <https://example.org/says> \"meow\" .\n",
            "dialect": "ntriples"
        },
        "query": "SELECT ?what WHERE { <https://example.org/cat> <https://example.org/says> ?what }"
    }));
    assert_eq!(sq["rows"].as_array().map(Vec::len), Some(1), "{sq}");
    call_err(json!({
        "op": "sparql",
        "data": { "text": "", "dialect": "ntriples" },
        "query": "SELECT ???"
    }));

    // purrdf::shapes SHACL (+ / -)
    let sh = call_ok(json!({
        "op": "shacl",
        "data": {
            "text": "<https://example.org/alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://example.org/Person> .\n<https://example.org/alice> <https://example.org/age> \"not-an-integer\" .\n",
            "dialect": "ntriples"
        },
        "shapes": "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <https://example.org/> .\n@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\nex:PersonShape a sh:NodeShape ; sh:targetClass ex:Person ; sh:property [ sh:path ex:age ; sh:datatype xsd:integer ] .\n"
    }));
    assert_eq!(sh["conforms"], json!(false), "{sh}");
    call_err(json!({
        "op": "shacl",
        "data": { "text": "", "dialect": "ntriples" },
        "shapes": "@prefix sh: <broken"
    }));

    // purrdf::shex (+ / -)
    let sx = call_ok(json!({
        "op": "shex",
        "data": {
            "text": "<https://example.org/c> <https://example.org/says> \"meow\" .\n",
            "dialect": "ntriples"
        },
        "schema": "PREFIX ex: <https://example.org/>\nex:Cat { ex:says . }",
        "map": "<https://example.org/c>@<https://example.org/Cat>"
    }));
    assert!(sx["entries"].is_array(), "{sx}");
    call_err(json!({
        "op": "shex",
        "data": { "text": "", "dialect": "ntriples" },
        "schema": "PREFIX ex: <broken",
        "map": "<https://example.org/c>@<https://example.org/Cat>"
    }));

    // purrdf::entail regime lookup (+ / -)
    assert_eq!(
        Regime::from_iri("http://www.w3.org/ns/entailment/RDFS"),
        Some(Regime::Rdfs)
    );
    assert_eq!(
        Regime::from_iri("http://www.w3.org/ns/entailment/OWL-RL"),
        Some(Regime::OwlRl)
    );
    assert_eq!(
        Regime::from_iri("http://www.w3.org/ns/entailment/UNKNOWN"),
        None
    );
}

#[test]
fn public_enums_are_non_exhaustive_and_refusal_codes_stable() {
    let tags = [
        match Dialect::N3 {
            Dialect::N3 => "n3",
            _ => "other",
        },
        match Dialect::N3.engine() {
            Engine::PurRdf => "purrdf",
            _ => "other",
        },
        match RefusalKind::Ambiguous {
            RefusalKind::Ambiguous => "ambiguous",
            _ => "other",
        },
        match Ceiling::Observe {
            Ceiling::Observe => "observe",
            _ => "other",
        },
        match LeaseReason::Expired {
            LeaseReason::Expired => "expired",
            _ => "other",
        },
        match ReceiptReason::Unattested {
            ReceiptReason::Unattested => "unattested",
            _ => "other",
        },
        match PolicyRefusalKind::BadMass {
            PolicyRefusalKind::BadMass => "bad_mass",
            _ => "other",
        },
        match Step::EntailOwlRl {
            Step::EntailOwlRl => "owl",
            _ => "other",
        },
        match AttestError::BadSignature {
            AttestError::BadSignature => "bad",
            _ => "other",
        },
        match StoreError::Io(String::new()) {
            StoreError::Io(_) => "io",
            _ => "other",
        },
        match (LawError::ReceiptRequired { step: "x".into() }) {
            LawError::ReceiptRequired { .. } => "req",
            _ => "other",
        },
    ];
    assert_eq!(
        tags,
        [
            "n3",
            "purrdf",
            "ambiguous",
            "observe",
            "expired",
            "unattested",
            "bad_mass",
            "owl",
            "bad",
            "io",
            "req",
        ]
    );

    // Positive + negative distinctiveness for stable ABI refusal strings.
    assert_eq!(LeaseReason::Expired.as_str(), "expired");
    assert_eq!(ReceiptReason::UntrustedKey.as_str(), "untrusted_key");
    assert_eq!(PolicyRefusalKind::DeadEnd.as_str(), "DeadEnd");
    assert_eq!(Ceiling::Construct.name(), "construct");
    assert_ne!(
        LeaseReason::Expired.as_str(),
        ReceiptReason::UntrustedKey.as_str()
    );
    assert_ne!(Ceiling::Observe.name(), Ceiling::Construct.name());
}
