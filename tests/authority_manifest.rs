//! Authority manifest court: purrdf* is registry-sourced at 5.1.0 everywhere
//! (Cargo.toml, Cargo.lock, deny.toml) and BACKEND_AUTHORITIES agrees.
//! Reads the real files on disk; flips if any purrdf dep regains a git source/rev.

use graphlaw::BACKEND_AUTHORITIES;
use std::fs;

const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";
const VERSION: &str = "5.1.0";

fn read(rel: &str) -> String {
    let p = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), rel);
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("cannot read {p}: {e}"))
}

/// Non-comment lines of a TOML file.
fn code_lines(s: &str) -> Vec<String> {
    s.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

#[test]
fn cargo_toml_purrdf_deps_are_registry_5_1_0() {
    let lines = code_lines(&read("Cargo.toml"));
    let purrdf: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("purrdf") && l.contains('='))
        .collect();
    assert!(
        !purrdf.is_empty(),
        "no purrdf* dependencies found in Cargo.toml"
    );
    for l in &purrdf {
        for banned in ["git", "rev", "branch", "tag", "path"] {
            let key = format!("{banned} =");
            let key2 = format!("{banned}=");
            assert!(
                !l.contains(&key) && !l.contains(&key2),
                "purrdf dep carries `{banned}`: {l}"
            );
        }
        assert!(
            l.contains(&format!("\"{VERSION}\"")),
            "purrdf dep not at {VERSION}: {l}"
        );
    }
    for l in &lines {
        assert!(!l.contains("git ="), "git dependency in Cargo.toml: {l}");
        assert!(
            !l.starts_with("[patch"),
            "[patch] section in Cargo.toml: {l}"
        );
    }
}

#[test]
fn cargo_lock_purrdf_packages_are_registry_5_1_0_and_no_git_sources() {
    let lock = read("Cargo.lock");
    assert!(!lock.contains("git+"), "Cargo.lock contains a git source");
    let mut seen = 0usize;
    for block in lock.split("[[package]]") {
        let field = |k: &str| {
            block
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{k} = \"")))
                .and_then(|r| r.strip_suffix('"'))
                .map(str::to_string)
        };
        let Some(name) = field("name") else { continue };
        if !name.starts_with("purrdf") {
            continue;
        }
        seen += 1;
        assert_eq!(field("version").as_deref(), Some(VERSION), "{name} version");
        assert_eq!(field("source").as_deref(), Some(REGISTRY), "{name} source");
        assert!(
            field("checksum").is_some(),
            "{name} has no registry checksum"
        );
    }
    assert!(
        seen >= 4,
        "expected the purrdf family in Cargo.lock, saw {seen}"
    );
}

#[test]
fn deny_toml_forbids_git_sources() {
    let lines = code_lines(&read("deny.toml"));
    assert!(
        lines.iter().any(|l| l == "allow-git = []"),
        "deny.toml allow-git must be []"
    );
    assert!(
        lines.iter().any(|l| l == "unknown-git = \"deny\""),
        "unknown-git must be deny"
    );
}

#[test]
fn backend_authorities_purrdf_revisions_match_lockfile() {
    let purrdf: Vec<_> = BACKEND_AUTHORITIES
        .iter()
        .filter(|a| a.authority.starts_with("purrdf") && a.authority != "purrdf::n3")
        .collect();
    assert!(!purrdf.is_empty());
    for a in purrdf {
        assert_eq!(a.revision, VERSION, "{} ({})", a.capability, a.authority);
    }
    // The N3 engine is vendored (src/n3_engine), not sourced from the purrdf registry crate.
    let n3: Vec<_> = BACKEND_AUTHORITIES
        .iter()
        .filter(|a| a.authority == "purrdf::n3")
        .collect();
    assert_eq!(n3.len(), 1, "exactly one purrdf::n3 authority row");
    assert_eq!(n3[0].revision, "vendored@2223f89");
    // No other authority may be pinned by a git revision hash.
    for a in BACKEND_AUTHORITIES {
        if a.authority == "purrdf::n3" {
            continue;
        }
        assert!(
            !a.revision.contains("2223f89"),
            "stale fork rev in {} ({})",
            a.capability,
            a.authority
        );
    }
}
