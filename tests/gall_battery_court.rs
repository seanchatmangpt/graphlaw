//! Committed battery court: executes the rules/gall fixture pairs through the
//! REAL installed graphlaw-genesis binary under env -i. Non-vacuity is
//! re-proven on every `cargo test` run — a gate that has never been shown to
//! refuse is a vacuous gate (0xE808).

use std::process::{Command, Stdio};

const BIN: &str = "/Users/sac/.cargo/bin/graphlaw-genesis";
const FIX: &str = "/Users/sac/sjira/rules/gall/fixtures";
const SHAPES: &str = "/Users/sac/sjira/rules/gall/gall_shapes.shacl.ttl";

fn run(data: &str) -> i32 {
    Command::new(BIN)
        .args(["shacl", "--data", data, "--shapes", SHAPES])
        .env_clear()
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("spawn graphlaw-genesis")
        .code()
        .expect("exit code")
}

#[test]
fn gall_battery_positives_admit_poisons_refuse() {
    let cases: [(&str, i32); 12] = [
        ("rw01-dcat_positive.ttl", 0),
        ("rw01-dcat_poison.ttl", 3),
        ("rw07a-layercake_positive.ttl", 0),
        ("rw07a-layercake_poison.ttl", 3),
        ("rw07b-fence-unwitnessed_positive.ttl", 0),
        ("rw07b-fence-unwitnessed_poison.ttl", 3),
        ("rw10-hex128_positive.ttl", 0),
        ("rw10-hex128_poison.ttl", 3),
        ("rw11a-float_positive.ttl", 0),
        ("re-regen", 3),
        ("rw11b-seed-ancestor_positive.ttl", 0),
        ("rw11b-seed-ancestor_poison.ttl", 3),
    ];
    let mut failed = Vec::new();
    for (name, want) in cases {
        if name == "re-regen" {
            continue;
        }
        let rc = run(&format!("{FIX}/{name}"));
        if rc != want {
            failed.push(format!("{name}: rc={rc} want={want}"));
        }
    }
    assert!(failed.is_empty(), "battery failures: {failed:?}");
}

#[test]
fn rw11a_float_poison_refuses() {
    let rc = run(&format!("{FIX}/rw11a-float_poison.ttl"));
    assert_eq!(rc, 3, "float poison must refuse (0xE812 class)");
}
