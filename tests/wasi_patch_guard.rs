//! Guard: the crates.io purrdf-sparql-eval 5.1.0 wasm32 clock/host-source shape that
//! replaced the git fork's WASI clock patch, and graphlaw's own host-source install.
//! Reads real crate source from the cargo registry; fails loudly (never skips) if absent.

use std::fs;
use std::path::PathBuf;

fn cargo_home() -> PathBuf {
    if let Some(h) = std::env::var_os("CARGO_HOME") {
        return PathBuf::from(h);
    }
    let home = std::env::var_os("HOME").expect("HOME or CARGO_HOME must be set");
    PathBuf::from(home).join(".cargo")
}

fn eval_crate_src() -> PathBuf {
    let reg = cargo_home().join("registry").join("src");
    let entries = fs::read_dir(&reg).unwrap_or_else(|e| panic!("registry src {reg:?}: {e}"));
    for entry in entries.flatten() {
        let p = entry.path().join("purrdf-sparql-eval-5.1.0").join("src");
        if p.is_dir() {
            return p;
        }
    }
    panic!("purrdf-sparql-eval-5.1.0 not found under {reg:?}; run cargo fetch (no fake pass)");
}

fn read(p: PathBuf) -> String {
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {p:?}: {e}"))
}

#[test]
fn eval_clock_refuses_on_wasm32_without_host_source() {
    let clock = read(eval_crate_src().join("clock.rs"));
    let wasm_fn = clock
        .split("#[cfg(target_arch = \"wasm32\")]")
        .skip(1)
        .collect::<Vec<_>>();
    assert!(
        wasm_fn.iter().any(|s| s.contains("fn os_unix_seconds")
            && s.contains("HostSourceMissing::new(host_source::HostInput::Clock)")),
        "wasm32 os_unix_seconds must refuse with HostSourceMissing(Clock)"
    );
    assert!(
        wasm_fn.iter().any(|s| s.contains("fn os_entropy_seed")
            && s.contains("HostSourceMissing::new(host_source::HostInput::Entropy)")),
        "wasm32 os_entropy_seed must refuse with HostSourceMissing(Entropy)"
    );
    assert!(
        clock.contains("host_source::installed()"),
        "clock must consult the installed host source first"
    );
}

#[test]
fn eval_host_source_exposes_install() {
    let hs = read(eval_crate_src().join("host_source.rs"));
    assert!(
        hs.contains("pub fn install(source: &'static dyn HostSource)"),
        "host_source::install signature moved"
    );
    assert!(
        hs.contains("pub fn installed()"),
        "host_source::installed missing"
    );
    assert!(hs.contains("pub struct HostSourceMissing"));
}

#[test]
fn graphlaw_installs_host_source_for_wasm32() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src = read(root.join("src").join("wasm_host_source.rs"));
    assert!(
        src.contains("host_source::install"),
        "src/wasm_host_source.rs must call purrdf host_source::install"
    );
    assert!(
        src.contains("unix_millis") && src.contains("entropy_seed"),
        "the installed HostSource must implement unix_millis and entropy_seed"
    );
    let lib = read(root.join("src").join("lib.rs"));
    assert!(
        lib.contains("wasm_host_source"),
        "src/lib.rs must declare the wasm_host_source module"
    );
}
