//! Court: TBox pin + zero-Python inventory gate over the sjira GENESIS surface
//! (RW-GEN-05, sjira code 0xE301), driving the crate's real SHACL path.
//!
//! Pinned APIs (same seam as tests/genesis_shacl_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs:423);
//!   `"shacl"` routes to `op_shacl`
//!   (src/abi/ops/query_engines.rs:214, `pub(in crate::abi)`) -> guard
//!   `crate::shacl_guard::check_shape_limits_with_base` ->
//!   `crate::law::parse_shapes_selecting_recursion` ->
//!   `crate::shacl::engine::validate_dataset`.
//!
//! Chicago-style: real files from disk, real validator, zero mocks. Every
//! mutation leg asserts the mutation actually changed bytes (anti-vacuity on
//! the mutation itself) and that the validator fails closed on the mutant
//! while the clean baseline admits in the same run.
//!
//! Baseline standing (inherited from genesis_shacl_court.rs): the real
//! genesis.ttl currently carries exactly 4 known PARTIAL violations (the two
//! earl:untested mcp/a2a slots and their propagation through G1 prov:hadMember,
//! ni:///sha-512;Le_cGJF3vE… and ni:///sha-512;ueXhLZv4H_…). "Baseline
//! conforms" below means exactly that pinned known set — any NEW violation
//! fails; a mutant must produce a violation surface OUTSIDE that set or a
//! guard/parse refusal.
//!
//! Refusal-code note (same as genesis_shacl_court.rs): graphlaw carries no
//! 0xE301 constant; detection is asserted here, the code lives at the sjira
//! layer.

use graphlaw::abi::call_json;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const GENESIS_TTL: &str = "/Users/sac/sjira/ontologies/genesis.ttl";
const CONSTITUTION: &str = "/Users/sac/sjira/rules/genesis/genesis_constitution.shacl.ttl";
const SJIRA_RULES_GENESIS: &str = "/Users/sac/sjira/rules/genesis";
const SJIRA_ONTOLOGIES: &str = "/Users/sac/sjira/ontologies";
const GRAPHLAW_SRC: &str = "/Users/sac/graphlaw/src";
const GRAPHLAW_TESTS: &str = "/Users/sac/graphlaw/tests";

// ---- shared helper (verbatim copy of tests/genesis_shacl_court.rs; the two
// ---- genesis courts keep per-file copies because tests/common is the wasm
// ---- harness and carries a `#![cfg(feature = "abi", ...)]` gate) ----------

fn read(p: &str) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("court fixture must exist on disk: {p}: {e}"))
}

fn shacl_call(data_text: &str, shapes_text: &str) -> Value {
    call_json(&json!({
        "op": "shacl",
        "data": {"text": data_text, "dialect": "turtle"},
        "shapes": shapes_text,
    }))
}

/// Baseline admission law: `ok` must be true (guard + parse admitted) and the
/// violation set must be EXACTLY the pinned 4-violation known-PARTIAL set.
fn assert_baseline_admits(resp: &Value, label: &str) {
    assert_eq!(
        resp["ok"], true,
        "{label}: clean baseline must pass guard + parse: {resp}"
    );
    let results = resp["results"].as_array().expect("results array");
    // Strict zero-violation baseline (slots 6/7 courted ALIVE — F1 landed).
    assert!(
        results.is_empty(),
        "{label}: baseline must strictly conform with 0 violations: {resp}"
    );
}

fn is_known_partial(v: &Value) -> bool {
    let focus = v["focus"].as_str().unwrap_or("");
    if focus.starts_with("<ni:///sha-512;Le_cGJF3vE") || focus.starts_with("<ni:///sha-512;ueXhLZv4H_") {
        return true;
    }
    let path = v["path"].as_str().unwrap_or("");
    focus == "<urn:oid:2.999.0.genesis.1>"
        && path.contains("prov#hadMember")
        && v["value"]
            .as_str()
            .map(|val| val.contains("Le_cGJF3vE") || val.contains("ueXhLZv4H_"))
            .unwrap_or(false)
}

/// Fail-closed law for mutants: the response must NOT be an admitting pass —
/// either the guard/parse refuses (`ok != true`) or the validator reports a
/// violation surface outside the pinned known-PARTIAL set.
fn assert_mutant_fails_closed(resp: &Value, label: &str) {
    let admitted_clean = resp["ok"] == json!(true)
        && resp["conforms"] == json!(true);
    assert!(
        !admitted_clean,
        "{label}: mutant must FAIL CLOSED, but the validator admitted it: {resp}"
    );
    let new_violation = resp["results"]
        .as_array()
        .map(|rs| {
            rs.iter()
                .any(|v| !is_known_partial(v))
        })
        .unwrap_or(false);
    assert!(
        resp["ok"] != json!(true) || new_violation,
        "{label}: ok=true but the violation surface carries no new (non-pinned) violation: {resp}"
    );
}

/// The failure surface (serialized response, plus error text when present)
/// must mention `needle` — the injected IRI must be visible in the refusal.
fn assert_surface_mentions(resp: &Value, needle: &str, label: &str) {
    let surface = format!("{resp}");
    assert!(
        surface.contains(needle),
        "{label}: the dcat/violation surface must name {needle}; surface was: {surface}"
    );
}

fn inject_after_anchor(genesis: &str, triple_line: &str, label: &str) -> String {
    let anchor = "<urn:oid:2.999.0.genesis.2> a owl:Ontology ;\n    rdfs:label \"GENESIS v2 Five-Axiom Constitution (epoch 2)\" ;\n";
    assert!(
        genesis.contains(anchor),
        "{label} precondition: root urn:oid:2.999.0.genesis.2 rdfs:label anchor must exist verbatim"
    );
    let injected = format!("{anchor}    {triple_line}\n");
    let mutated = genesis.replacen(anchor, &injected, 1);
    assert_ne!(mutated, *genesis, "{label} must actually mutate the graph");
    mutated
}

// ---- Legs (a)-(c): TBox injection / 1-octet drift / private-HTTP IRI ------

/// (a) DCAT injection: one `dcat#Dataset` predicate triple on the root. G1 is
/// sh:closed, so the undeclared predicate must surface as a violation naming
/// the dcat IRI.
#[test]
fn dcat_injection_fails_closed_with_dcat_in_surface() {
    let genesis = read(GENESIS_TTL);
    let baseline = shacl_call(&genesis, &read(CONSTITUTION));
    assert_baseline_admits(&baseline, "baseline (clean genesis)");

    let mutated = inject_after_anchor(
        &genesis,
        "<http://www.w3.org/ns/dcat#Dataset> \"x\" ;",
        "dcat injection",
    );
    let resp = shacl_call(&mutated, &read(CONSTITUTION));
    assert_mutant_fails_closed(&resp, "dcat injection");
    assert_surface_mentions(&resp, "dcat#Dataset", "dcat injection");
}

/// (b) 1-octet TBox drift: flip exactly one byte inside the pinned earl:
/// namespace IRIREF in the constitution (`#` -> space is illegal in a Turtle
/// IRIREF), so parse/guard must refuse closed. The same clean baseline is
/// admitted in the same test.
#[test]
fn one_octet_tbox_drift_in_constitution_fails_closed() {
    let genesis = read(GENESIS_TTL);
    let baseline = shacl_call(&genesis, &read(CONSTITUTION));
    assert_baseline_admits(&baseline, "baseline (clean constitution)");

    let shapes = read(CONSTITUTION);
    let iri = "<http://www.w3.org/ns/earl#>";
    assert!(
        shapes.contains(iri),
        "drift precondition: pinned earl namespace IRIREF must exist verbatim"
    );
    let drifted_iri = "<http://www.w3.org/ns/earl >"; // 1 byte: `#` -> ` `
    let mutated = shapes.replacen(iri, drifted_iri, 1);
    assert_ne!(mutated, shapes, "1-octet drift must actually change bytes");
    assert_eq!(
        mutated.len(),
        shapes.len(),
        "drift must be exactly 1 octet (same length)"
    );

    let resp = shacl_call(&genesis, &mutated);
    // Fail closed = not admitted clean: either guard/parse refusal (ok=false)
    // or a non-pinned violation surface. A vacuous re-bind-and-conform pass
    // (drifted shapes stop targeting the real earl: data) is a FAIL.
    assert_mutant_fails_closed(&resp, "1-octet tbox drift");
    let surface = format!("{resp}");
    assert!(
        surface.contains("earl")
            || resp["ok"] != json!(true)
            || resp["conforms"] == json!(false),
        "drift failure surface must evidence the refusal: {resp}"
    );
    println!("1-octet drift response: {resp}");
}

/// (c) Private-HTTP-IRI injection: a triple whose predicate is an
/// `example.invalid` private IRI on the closed root must fail closed, with
/// the IRI visible in the failure surface.
#[test]
fn private_http_iri_injection_fails_closed() {
    let genesis = read(GENESIS_TTL);
    let baseline = shacl_call(&genesis, &read(CONSTITUTION));
    assert_baseline_admits(&baseline, "baseline (clean genesis)");

    let mutated = inject_after_anchor(
        &genesis,
        "<https://example.invalid/ns#x> \"y\" ;",
        "private IRI injection",
    );
    let resp = shacl_call(&mutated, &read(CONSTITUTION));
    assert_mutant_fails_closed(&resp, "private IRI injection");
    assert_surface_mentions(&resp, "example.invalid/ns#x", "private IRI injection");
}

// ---- Zero-Python inventory gate (RW-GEN-05) --------------------------------

/// Recursively collect `*.py` files under `dir`. Symlinks are not followed
/// (fs::read_dir entries' file_type is the link itself), so the gate cannot
/// be escaped into by a link out of the audited tree.
fn collect_py_files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        // An unreadable subtree is a finding, not a silent skip.
        Err(e) => panic!("inventory gate cannot read {dir:?}: {e}"),
    };
    for entry in entries {
        let entry = entry.expect("read_dir entry");
        let path = entry.path();
        let file_type = entry.file_type().expect("file_type");
        if file_type.is_dir() {
            found.extend(collect_py_files(&path));
        } else if !file_type.is_symlink() && path.extension().map(|e| e == "py").unwrap_or(false) {
            found.push(path);
        }
    }
    found
}

/// Negative control (anti-vacuity): the walker given a synthetic tree with a
/// planted `fake.py` MUST return the finding. If the walker cannot find a
/// planted file, the gate below is vacuous and this test fails.
#[test]
fn py_walker_finds_a_planted_fake_py_negative_control() {
    let tmp = std::env::temp_dir().join(format!(
        "genesis-tbox-py-court-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    fs::create_dir_all(tmp.join("nested/deeper")).expect("tempdir");
    fs::write(tmp.join("nested/deeper/fake.py"), "# planted mutant").expect("plant");
    fs::write(tmp.join("clean.txt"), "not python").expect("plant");

    let findings = collect_py_files(&tmp);
    assert_eq!(
        findings.len(),
        1,
        "walker must find exactly the planted fake.py: {findings:?}"
    );
    assert!(
        findings[0].ends_with("fake.py"),
        "the finding must be the planted file: {findings:?}"
    );

    fs::remove_dir_all(&tmp).expect("cleanup tempdir");
}

/// The real trees must carry zero Python. Currently-failing on disk = a REAL
/// finding reported loudly (no skip, no allowlist growth).
#[test]
fn real_trees_carry_zero_python() {
    for dir in [GRAPHLAW_SRC, GRAPHLAW_TESTS, SJIRA_RULES_GENESIS, SJIRA_ONTOLOGIES] {
        let findings = collect_py_files(Path::new(dir));
        assert!(
            findings.is_empty(),
            "zero-Python inventory gate (RW-GEN-05, 0xE301): {dir} carries .py files: {findings:?}"
        );
    }
}
