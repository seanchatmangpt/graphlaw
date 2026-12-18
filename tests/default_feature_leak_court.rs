//! Red Witness court: the default dependency graph of package `graphlaw` must not
//! contain the libclang build chain (clang-sys, bindgen, frozen-duckdb-sys, frozen-duckdb).
//! The `--features duckdb` control graph must contain it, proving the detector can see it.
//!
//! Always queries `-p graphlaw`: the workspace also holds graphlaw-wasm, which enables
//! duckdb, so a workspace-root query would show the leak falsely.

use std::process::Command;

fn tree(extra: &[&str], krate: &str) -> (Option<i32>, String, String) {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut cmd = Command::new(cargo);
    cmd.current_dir(env!("CARGO_MANIFEST_DIR"))
        .args([
            "tree",
            "--offline",
            "-p",
            "graphlaw",
            "-e",
            "normal,build",
            "-i",
            krate,
        ])
        .args(extra);
    let out = cmd
        .output()
        .expect("failed to spawn cargo tree (never skipped)");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn default_graph_has_no_leak() {
    for krate in ["clang-sys", "bindgen", "frozen-duckdb-sys", "frozen-duckdb"] {
        let (code, stdout, stderr) = tree(&[], krate);
        assert_eq!(
            code,
            Some(101),
            "default graph leaks `{krate}`: stdout={stdout} stderr={stderr}"
        );
        assert!(
            stderr.contains("did not match any packages"),
            "unexpected cargo tree stderr for `{krate}`: {stderr}"
        );
    }
}

#[test]
fn duckdb_feature_control_has_leak() {
    let (code, stdout, stderr) = tree(&["--features", "duckdb"], "clang-sys");
    assert_eq!(code, Some(0), "control query failed: stderr={stderr}");
    assert!(
        stdout.contains("bindgen"),
        "control graph lacks bindgen: {stdout}"
    );
    assert!(
        stdout.contains("frozen-duckdb-sys"),
        "control graph lacks frozen-duckdb-sys: {stdout}"
    );
}

#[test]
fn manifest_default_excludes_duckdb() {
    let manifest = include_str!("../Cargo.toml");
    let line = manifest
        .lines()
        .find(|l| l.trim_start().starts_with("default ="))
        .expect("Cargo.toml has no `default =` features line");
    assert!(
        line.contains("abi"),
        "default features must include abi: {line}"
    );
    assert!(
        !line.contains("duckdb"),
        "default features must exclude duckdb: {line}"
    );
}
