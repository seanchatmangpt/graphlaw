//! `graphlaw-genesis`: native Rust CLI for GENESIS.ttl SHACL (`0xE302`),
//! ontology hygiene (`0xE301`), and `RDFC-1.0 -> SHA-512` (`ni:///sha-512;`) digests.
//! Zero Python, zero `fmam.wasm`.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use graphlaw::abi::call_json;
use graphlaw::canon::{sha512_ni_digest, try_canonicalize_sha512};
use graphlaw::dialect::Dialect;
use graphlaw::law::LawState;
use serde_json::json;

// GENESIS v2 (epoch 2): the five-axiom mount replaced the v1 11-slot layout.
// v1 slot digests remain available honestly: the subcommand refuses v1 with a
// typed note rather than minting stale epoch-1 digests (0xE111 honest-claim law).
const AXIOMS: [&str; 5] = [
    "tbox-ifr",
    "hex-bands",
    "decidability",
    "system5-covenant",
    "gall-mount",
];
const AXIOM_RECIPES: [&str; 5] = [
    "axiom:1|epoch:2|profile:CNSA2-NSS",
    "axiom:2|epoch:2|profile:CNSA2-NSS",
    "axiom:3|epoch:2|profile:CNSA2-NSS",
    "axiom:4|epoch:2|profile:CNSA2-NSS",
    "axiom:5|epoch:2|profile:CNSA2-NSS",
];

const ALLOWED_HTTP_HOSTS: &[&str] = &[
    "www.w3.org",
    "schema.org",
    "purl.org",
    "xmlns.com",
    "qudt.org",
    "dublincore.org",
    "www.opengis.net",
    "www.ontologydesignpatterns.org",
    "www.semanticdesktop.org",
    "usefulinc.com",
    "rdfs.org",
    "creativecommons.org",
    "example.org",
    "example.com",
];

fn extract_http_host(after_scheme: &str) -> &str {
    let end = after_scheme
        .find(|c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    '/' | '>' | '?' | '#' | ':' | '"' | '\'' | ')' | ']' | ',' | ';'
                )
        })
        .unwrap_or(after_scheme.len());
    &after_scheme[..end]
}

fn check_ontology_hygiene(turtle: &str) -> Result<(), String> {
    for (idx, raw_line) in turtle.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.contains("dcat:") || lower.contains("www.w3.org/ns/dcat") {
            return Err(format!("0xE301: DCAT=false violation at line {}", idx + 1));
        }

        let mut rest = lower.as_str();
        while let Some(pos) = rest.find("http://") {
            let after_scheme = &rest[pos + "http://".len()..];
            let host = extract_http_host(after_scheme);
            if !ALLOWED_HTTP_HOSTS.contains(&host) {
                return Err(format!(
                    "0xE301: non-allowlisted HTTP IRI host '{host}' at line {}",
                    idx + 1
                ));
            }
            rest = &after_scheme[host.len()..];
        }
    }
    Ok(())
}

fn cmd_shacl(data: PathBuf, shapes: PathBuf) -> ExitCode {
    let data_txt = match fs::read_to_string(&data) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("graphlaw-genesis: failed to read {}: {e}", data.display());
            return ExitCode::from(2);
        }
    };
    let shapes_txt = match fs::read_to_string(&shapes) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("graphlaw-genesis: failed to read {}: {e}", shapes.display());
            return ExitCode::from(2);
        }
    };

    if let Err(msg) = check_ontology_hygiene(&data_txt) {
        eprintln!("REFUSED {msg}");
        return ExitCode::from(2);
    }

    let resp = call_json(&json!({
        "op": "shacl",
        "data": { "text": data_txt, "dialect": "turtle" },
        "shapes": shapes_txt
    }));
    if !matches!(resp.get("ok"), Some(serde_json::Value::Bool(true))) {
        eprintln!("REFUSED 0xE302: SHACL engine error: {resp}");
        return ExitCode::from(3);
    }
    if !matches!(resp.get("conforms"), Some(serde_json::Value::Bool(true))) {
        eprintln!("REFUSED 0xE302: SHACL conformance failed: {resp}");
        return ExitCode::from(3);
    }
    println!("ADMITTED: SHACL G1-G8 conforms=true (DCAT=false)");
    ExitCode::SUCCESS
}

fn cmd_canon_sha512(data: PathBuf) -> ExitCode {
    let bytes = match fs::read(&data) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("graphlaw-genesis: failed to read {}: {e}", data.display());
            return ExitCode::from(2);
        }
    };
    let state = match LawState::parse(&bytes, Dialect::Turtle, None) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("REFUSED 0xE302: Turtle parse error: {e:?}");
            return ExitCode::from(2);
        }
    };
    match try_canonicalize_sha512(state.dataset()) {
        Ok((_canon, ni)) => {
            println!("{ni}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("REFUSED 0xE302: canonicalization error: {e:?}");
            ExitCode::from(2)
        }
    }
}

fn cmd_slot_digests() -> ExitCode {
    // v2 five-axiom digests (epoch 2, recipe-bound — the same recipes the
    // admitted genesis.ttl pins were minted from).
    for (i, (axiom, recipe)) in AXIOMS.iter().zip(AXIOM_RECIPES.iter()).enumerate() {
        let ni = sha512_ni_digest(recipe.as_bytes());
        println!("axiom.{} {axiom} {ni}", i + 1);
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(sub) = args.next() else {
        eprintln!("usage: graphlaw-genesis <shacl|canon-sha512|slot-digests> ...");
        return ExitCode::from(2);
    };
    match sub.as_str() {
        "shacl" => {
            let mut data = None;
            let mut shapes = None;
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--data" => data = args.next().map(PathBuf::from),
                    "--shapes" => shapes = args.next().map(PathBuf::from),
                    other => {
                        eprintln!("unknown flag: {other}");
                        return ExitCode::from(2);
                    }
                }
            }
            match (data, shapes) {
                (Some(d), Some(s)) => cmd_shacl(d, s),
                _ => {
                    eprintln!("shacl requires --data <path> --shapes <path>");
                    ExitCode::from(2)
                }
            }
        }
        "canon-sha512" => {
            let mut data = None;
            while let Some(flag) = args.next() {
                if flag == "--data" {
                    data = args.next().map(PathBuf::from);
                }
            }
            match data {
                Some(d) => cmd_canon_sha512(d),
                None => {
                    eprintln!("canon-sha512 requires --data <path>");
                    ExitCode::from(2)
                }
            }
        }
        "slot-digests" => cmd_slot_digests(),
        other => {
            eprintln!("unknown subcommand: {other}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::check_ontology_hygiene;

    #[test]
    fn refuses_dcat_in_prefix_and_uri_forms() {
        for sample in [
            "@prefix dcat: <http://www.w3.org/ns/dcat#> .",
            "PREFIX DCAT: <http://www.w3.org/ns/dcat#>",
            "@prefix x: <https://www.w3.org/ns/dcat#> .",
            "<urn:oid:1.2.3> a dcat:Dataset .",
            "<http://www.w3.org/ns/dcat#Dataset> a <http://www.w3.org/2002/07/owl#Class> .",
        ] {
            let err = check_ontology_hygiene(sample).expect_err(sample);
            assert!(err.contains("0xE301"), "{sample}: {err}");
        }
    }

    #[test]
    fn refuses_non_allowlisted_http_hosts_fail_closed() {
        for sample in [
            "<http://internal.foo/bar> a <http://www.w3.org/2002/07/owl#Class> .",
            "<http://graphlaw.org/x> a <http://www.w3.org/2002/07/owl#Class> .",
            "@prefix gl: <http://graphlaw.org/ns#> .",
            "<HTTP://LOCALHOST:8080/x> a <http://www.w3.org/2002/07/owl#Class> .",
            "<http://www.w3.org.evil.com/x> a <http://www.w3.org/2002/07/owl#Class> .",
            "<http://www.w3.org/ns/prov#> <http://graphlaw.org/x> \"v\" .",
        ] {
            let err = check_ontology_hygiene(sample).expect_err(sample);
            assert!(err.contains("0xE301"), "{sample}: {err}");
        }
    }

    #[test]
    fn allows_public_standards_http_and_sovereign_schemes() {
        let ttl = "\
# DCAT = false comment is allowed
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix pplan: <http://purl.org/net/p-plan#> .
@prefix qudt: <http://qudt.org/schema/qudt/> .
@prefix ex: <http://example.org/ns#> .
<https://graphlaw.dev/> a prov:Entity ;
    prov:wasDerivedFrom <ni:///sha-512;abc> ;
    prov:wasAttributedTo <did:example:123> ;
    pplan:isStepOfPlan <urn:oid:1.3.6.1.4.1.0.34.0.1> .
";
        assert_eq!(check_ontology_hygiene(ttl), Ok(()));
    }
}
