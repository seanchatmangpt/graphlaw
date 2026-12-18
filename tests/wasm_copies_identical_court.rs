//! GAP-043 court: every shipped copy of graphlaw.wasm is byte-identical to the
//! pinned canonical `priv/graphlaw.wasm`, and the documented wasm refused-op list
//! (docs/WASM_CAPABILITY_SET.md) matches the fmam source text it was derived from.
//!
//! Real files, real hashes, no test doubles. Repair: `bash scripts/sync_wasm_copies.sh`.
//! The sibling repos (`../ash_graphlaw`, `../fmam`) are external to this checkout: when absent
//! the dependent check prints a loud `SKIP` with its reason, and
//! `GRAPHLAW_REQUIRE_SIBLINGS=1` turns that skip into a hard failure.

use sha2::{Digest, Sha512};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const CANONICAL_REL: &str = "priv/graphlaw.wasm";
const PIN_REL: &str = "priv/graphlaw.wasm.blake3";
const GRAPHLAW_EX_REL: &str = "graphlaw_ex/priv/graphlaw/graphlaw.wasm";
const JS_NPM_REL: &str = "js/npm/wasm/graphlaw.wasm";
const ASH_REL: &str = "../ash_graphlaw/priv/graphlaw/graphlaw.wasm";
const FMAM_BANK_REL: &str = "../fmam/crates/fmam-core/src/bank_01_logic.rs";
const CAPABILITY_DOC_REL: &str = "docs/WASM_CAPABILITY_SET.md";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[derive(Debug, PartialEq, Eq)]
struct Fingerprint {
    len: u64,
    sha512_hex32: String,
}

/// Streaming length + SHA-512[..32] hex of one file (the wasm is ~60 MB; never hold two at once).
fn fingerprint(path: &Path) -> Result<Fingerprint, String> {
    let mut f = File::open(path).map_err(|e| format!("{}: open failed: {e}", path.display()))?;
    let mut hasher = Sha512::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut len = 0u64;
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("{}: read failed: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        len += n as u64;
    }
    let digest = hasher.finalize();
    let hex32: String = digest[..32].iter().map(|b| format!("{b:02x}")).collect();
    Ok(Fingerprint {
        len,
        sha512_hex32: hex32,
    })
}

/// Describe every copy that is missing, unreadable, or not byte-identical to `canonical`.
fn divergent_copies(canonical: &Path, copies: &[PathBuf]) -> Result<Vec<String>, String> {
    let want = fingerprint(canonical)?;
    let mut out = Vec::new();
    for c in copies {
        match fingerprint(c) {
            Ok(got) if got == want => {}
            Ok(got) => out.push(format!(
                "{}: len {} sha512[..32] {} (canonical len {} sha512[..32] {})",
                c.display(),
                got.len,
                got.sha512_hex32,
                want.len,
                want.sha512_hex32
            )),
            Err(e) => out.push(format!("{}: unreadable: {e}", c.display())),
        }
    }
    Ok(out)
}

fn require_siblings() -> bool {
    std::env::var_os("GRAPHLAW_REQUIRE_SIBLINGS").is_some()
}

/// True when `path` exists. When absent: panic under GRAPHLAW_REQUIRE_SIBLINGS, else loud SKIP.
fn present_or_loud_skip(path: &Path, what: &str) -> bool {
    if path.exists() {
        return true;
    }
    if require_siblings() {
        panic!(
            "{what} required (GRAPHLAW_REQUIRE_SIBLINGS set) but missing: {}",
            path.display()
        );
    }
    eprintln!(
        "SKIP: {what} not found at {} (sibling checkout absent; set GRAPHLAW_REQUIRE_SIBLINGS=1 to fail)",
        path.display()
    );
    false
}

fn scratch_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("graphlaw_{tag}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).expect("scratch dir creatable");
    dir
}

fn remove_scratch(dir: &Path, files: &[&Path]) {
    for f in files {
        if f.exists() {
            fs::remove_file(f).expect("scratch file removable");
        }
    }
    fs::remove_dir(dir).expect("scratch dir empty and removable");
}

// ---------------------------------------------------------------------------
// GAP-043: copies identical to the pinned canonical
// ---------------------------------------------------------------------------

#[test]
fn canonical_wasm_matches_its_blake3_pin() {
    let r = root();
    let pin_text = fs::read_to_string(r.join(PIN_REL)).expect("pin file readable");
    let pinned = pin_text
        .split_whitespace()
        .next()
        .expect("pin file carries a hash on its first line");
    let fp = fingerprint(&r.join(CANONICAL_REL)).expect("canonical wasm fingerprintable");
    assert_eq!(
        fp.sha512_hex32, pinned,
        "priv/graphlaw.wasm SHA-512[..32] does not match priv/graphlaw.wasm.blake3 (legacy BLAKE3 pin; b3sum matches)"
    );
}

#[test]
fn every_wasm_copy_is_byte_identical_to_canonical() {
    let r = root();
    let mut copies = vec![r.join(GRAPHLAW_EX_REL), r.join(JS_NPM_REL)];
    let ash = r.join(ASH_REL);
    if present_or_loud_skip(&ash, "ash_graphlaw wasm copy") {
        copies.push(ash);
    }
    let bad = divergent_copies(&r.join(CANONICAL_REL), &copies).expect("canonical readable");
    assert!(
        bad.is_empty(),
        "graphlaw.wasm copies diverge from priv/graphlaw.wasm (repair: bash scripts/sync_wasm_copies.sh):\n{}",
        bad.join("\n")
    );
}

/// Red Witness: the detector must flag a stale (+68 bytes), a same-length bit-flipped, and a
/// missing copy, and must stay silent for an identical copy.
#[test]
fn red_witness_planted_divergent_copies_are_detected() {
    let dir = scratch_dir("wasm_court");
    let canonical = dir.join("canonical.wasm");
    let same = dir.join("same.wasm");
    let stale = dir.join("stale.wasm");
    let flipped = dir.join("flipped.wasm");
    let missing = dir.join("missing.wasm");

    let body: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(31) % 251) as u8)
        .collect();
    fs::write(&canonical, &body).expect("write canonical");
    fs::write(&same, &body).expect("write same");
    let mut longer = body.clone();
    longer.extend(std::iter::repeat(0xAB).take(68));
    fs::write(&stale, &longer).expect("write stale");
    let mut bitflip = body.clone();
    bitflip[2048] ^= 0x01;
    fs::write(&flipped, &bitflip).expect("write flipped");

    let clean = divergent_copies(&canonical, &[same.clone()]).expect("clean run");
    let dirty = divergent_copies(
        &canonical,
        &[
            same.clone(),
            stale.clone(),
            flipped.clone(),
            missing.clone(),
        ],
    )
    .expect("dirty run");

    remove_scratch(&dir, &[&canonical, &same, &stale, &flipped]);

    assert!(
        clean.is_empty(),
        "identical copy must not be flagged: {clean:?}"
    );
    assert_eq!(
        dirty.len(),
        3,
        "stale, flipped and missing must all be flagged: {dirty:?}"
    );
    assert!(
        dirty
            .iter()
            .any(|d| d.contains("stale.wasm") && d.contains("len 4164"))
    );
    assert!(dirty.iter().any(|d| d.contains("flipped.wasm")));
    assert!(
        dirty
            .iter()
            .any(|d| d.contains("missing.wasm") && d.contains("unreadable"))
    );
    assert!(!dirty.iter().any(|d| d.contains("same.wasm")));
}

// ---------------------------------------------------------------------------
// WASM_CAPABILITY_SET.md pinned against the fmam source text
// ---------------------------------------------------------------------------

/// Quoted names of the `#[cfg(target_arch = "wasm32")] const LIVENESS_REFUSED_OPS` array.
fn refused_ops_from_source(text: &str) -> Result<Vec<String>, String> {
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if line.trim() != "#[cfg(target_arch = \"wasm32\")]" {
            continue;
        }
        let Some(next) = lines.get(i + 1) else {
            continue;
        };
        if !next.trim_start().starts_with("const LIVENESS_REFUSED_OPS") {
            continue;
        }
        let Some((_, rhs)) = next.split_once("= [") else {
            return Err("wasm32 LIVENESS_REFUSED_OPS has no `= [` initializer".to_string());
        };
        let body = rhs.split(']').next().ok_or("unterminated array")?;
        return Ok(body
            .split(',')
            .map(|s| s.trim().trim_matches('"').to_string())
            .filter(|s| !s.is_empty())
            .collect());
    }
    Err("no wasm32-gated LIVENESS_REFUSED_OPS const found".to_string())
}

/// Backtick-quoted names on the `/// - \`10..=13\`: ...` ordinal doc line.
fn ordinal_names_from_source(text: &str) -> Result<Vec<String>, String> {
    let line = text
        .lines()
        .map(str::trim_start)
        .find(|l| l.starts_with("/// - `10..=13`:"))
        .ok_or("no `10..=13` ordinal doc line in source")?;
    let after = line
        .split_once("`:")
        .map(|(_, rest)| rest)
        .ok_or("ordinal line has no `: separator")?;
    Ok(after
        .split('`')
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, s)| s.to_string())
        .collect())
}

/// Names on the doc's machine-readable line `<key> a b c`.
fn names_from_doc(doc: &str, key: &str) -> Result<Vec<String>, String> {
    let line = doc
        .lines()
        .find(|l| l.starts_with(key))
        .ok_or_else(|| format!("doc has no `{key}` line"))?;
    Ok(line[key.len()..]
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect())
}

#[test]
fn capability_doc_pins_fmam_wasm32_refused_ops() {
    let r = root();
    let src_path = r.join(FMAM_BANK_REL);
    if !present_or_loud_skip(&src_path, "fmam bank_01_logic.rs") {
        return;
    }
    let src = fs::read_to_string(&src_path).expect("fmam source readable");
    let doc = fs::read_to_string(r.join(CAPABILITY_DOC_REL)).expect("capability doc readable");

    let from_const = refused_ops_from_source(&src).expect("const extractable");
    let from_ordinals = ordinal_names_from_source(&src).expect("ordinal line extractable");
    let doc_ops = names_from_doc(&doc, "REFUSED_OPS_WASM32:").expect("doc refused-op line");
    let doc_ordinals = names_from_doc(&doc, "ORDINALS_10_13:").expect("doc ordinal line");

    assert_eq!(
        from_const, doc_ops,
        "doc REFUSED_OPS_WASM32 drifted from fmam const"
    );
    assert_eq!(
        from_ordinals, doc_ops,
        "fmam ordinals 10..=13 drifted from its own const"
    );
    assert_eq!(
        doc_ordinals, doc_ops,
        "doc ORDINALS_10_13 drifted from REFUSED_OPS_WASM32"
    );
    assert_eq!(doc_ops, ["hooks", "n3", "shacl", "sparql"]);
}

/// Red Witness: a planted source with a fifth refused op, and a source whose only const is the
/// host (non-wasm32) empty array, must both be distinguishable from the documented list.
#[test]
fn red_witness_capability_extractor_detects_planted_drift() {
    let planted = "#[cfg(target_arch = \"wasm32\")]\n\
                   const LIVENESS_REFUSED_OPS: [&str; 5] = [\"hooks\", \"n3\", \"shacl\", \"sparql\", \"duckdb\"];\n";
    let host_only = "#[cfg(not(target_arch = \"wasm32\"))]\n\
                     const LIVENESS_REFUSED_OPS: [&str; 0] = [];\n";
    let baseline = "#[cfg(target_arch = \"wasm32\")]\n\
                    const LIVENESS_REFUSED_OPS: [&str; 4] = [\"hooks\", \"n3\", \"shacl\", \"sparql\"];\n";
    let doc_ops: Vec<String> = ["hooks", "n3", "shacl", "sparql"]
        .iter()
        .map(|s| s.to_string())
        .collect();

    let drifted = refused_ops_from_source(planted).expect("planted parses");
    let host = refused_ops_from_source(host_only);
    let same = refused_ops_from_source(baseline).expect("baseline parses");

    assert_ne!(drifted, doc_ops, "fifth op must register as drift");
    assert_eq!(drifted.len(), 5);
    assert!(
        host.is_err(),
        "host-only const must not be mistaken for the wasm32 list"
    );
    assert_eq!(same, doc_ops);
}
