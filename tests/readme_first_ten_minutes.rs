//! Pins the README "First 10 minutes" claims: the three featureless examples must
//! produce exactly the outputs the README quotes. Real examples, real subprocesses,
//! asserted outputs — Chicago, no mocks. If this fails, either the examples' output
//! changed (update the README *and* this test in the same change) or the README's
//! credibility claim ("expected outputs are real") has rotted.

use std::process::Command;

/// Run a no-feature example, capture stdout.
fn run_example(name: &str) -> String {
    let out = Command::new(env!("CARGO"))
        .args(["run", "-q", "--offline", "--example", name])
        .output()
        .expect("cargo available");
    assert!(
        out.status.success(),
        "{name} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn quickstart_plan_matches_readme_hashes() {
    let out = run_example("quickstart_plan");
    // Re-pinned to current SHA-512[..32] output (legacy `blake3:` prefix retained
    // after the BLAKE3 -> SHA-512[..32] migration in commit `930c03d`).
    assert!(out.contains("plan-action -> blake3:9ec41fe3"), "{out}");
    assert!(out.contains("plan-action -> blake3:05bcdb09"), "{out}");
    assert!(out.contains("plan-action -> blake3:ef135e7e"), "{out}");
    assert!(
        out.contains(
            "final state: blake3:ef135e7efcab609a9d02038d4b01e931c11043f5076a0cda9d371be3d89b36e6"
        ),
        "{out}"
    );
}

#[test]
fn refused_plan_matches_readme_text() {
    let out = run_example("refused_plan");
    assert!(out.contains("REFUSED at index 1, action `paint`"), "{out}");
    assert!(
        out.contains("<urn:d:door> <urn:p:has> <urn:v:key> ."),
        "{out}"
    );
}

#[test]
fn receipt_feedback_matches_readme_lines() {
    let out = run_example("receipt_feedback");
    assert!(
        out.contains("before record: receipt required: no recorded receipt for step `derive:rdfs`"),
        "{out}"
    );
    assert!(
        out.contains("after record:  admitted by `admit:require-receipt`"),
        "{out}"
    );
}
