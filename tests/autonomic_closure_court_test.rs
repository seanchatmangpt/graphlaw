// SPDX-FileCopyrightText: 2026 Sean Chatman <sean@graphlaw.org>
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Autonomic Cybernetic Closure Court: GENESIS.ttl (Slots 1-11) x GALL.ttl (C0-C7).
//!
//! Real-binary verification over:
//! 1. `ontologies/autonomic_closure_bridge.ttl` (public ontologies only, zero dcterms/DCAT/99999,
//!    RDFC-1.0 SHA-512 `ni:///sha-512;` canonical digest);
//! 2. `rules/autonomic_closure_court.dl` transcribed 1:1 into `graphlaw::abi::call_json`
//!    (`datalog_strata` + `datalog_evidence`), with Green Witness (`WAVE_SEALED_PASS`) and
//!    7 anti-vacuity Red Witnesses (`0xE620`, `0xE871`, `0xE840`, `0xE812`, `0xE861`, `0xE80B`, `0xE550`).

use graphlaw::abi::call_json;
use graphlaw::canon::try_canonicalize_sha512;
use graphlaw::dialect::Dialect;
use graphlaw::law::LawState;
use serde_json::{Value, json};

const BRIDGE_TTL: &str = "ontologies/autonomic_closure_bridge.ttl";
const COURT_DL: &str = "rules/autonomic_closure_court.dl";

const ROOT: &str = "urn:oid:1.3.6.1.4.1.0.20.8.0";

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn closure_rules() -> Vec<Value> {
    vec![
        // Stratum 0: positive closure facts
        rule(
            pos("?s", "slot_closed", "\"yes\""),
            vec![pos("?s", "genesis_slot_status", "\"earl:passed\"")],
        ),
        rule(
            pos("?r", "rung_closed", "\"yes\""),
            vec![
                pos("?r", "gall_rung_legs_7", "\"true\""),
                pos("?r", "gall_rung_red_witness", "\"true\""),
                pos("?r", "gall_rung_transitive_ok", "\"true\""),
            ],
        ),
        rule(
            pos("?h", "a2a_closed", "\"yes\""),
            vec![
                pos("?h", "ash_a2a_earl", "\"earl:passed\""),
                pos("?h", "ash_a2a_strict_boot", "\"true\""),
            ],
        ),
        rule(
            pos("?g", "gap_closed", "\"yes\""),
            vec![pos("?g", "gap_closure_status", "\"CLOSED_SEALED\"")],
        ),
        // Stratum 1: fail-closed blockers (stratified negation)
        rule(
            pos("?s", "open_blocker", "\"0xE620\""),
            vec![
                pos(ROOT, "required_slot", "?s"),
                neg("?s", "slot_closed", "\"yes\""),
            ],
        ),
        rule(
            pos("?r", "open_blocker", "\"0xE871\""),
            vec![
                pos(ROOT, "required_rung", "?r"),
                neg("?r", "rung_closed", "\"yes\""),
            ],
        ),
        rule(
            pos("?h", "open_blocker", "\"0xE840\""),
            vec![
                pos(ROOT, "required_a2a_hex", "?h"),
                neg("?h", "a2a_closed", "\"yes\""),
            ],
        ),
        rule(
            pos("?g", "open_blocker", "\"0xE812\""),
            vec![
                pos(ROOT, "required_gap", "?g"),
                neg("?g", "gap_closed", "\"yes\""),
            ],
        ),
        rule(
            pos("?p", "open_blocker", "\"0xE861\""),
            vec![pos("?p", "unanchored_script", "\"false\"")],
        ),
        rule(
            pos("\"AUTONOMOUS_HARDENING\"", "open_blocker", "\"0xE80B\""),
            vec![pos(
                "\"AUTONOMOUS_HARDENING\"",
                "plane_policy_verdict",
                "\"WAIT_FOR_HUMAN\"",
            )],
        ),
        rule(
            pos("\"PRODUCTION_SEAL\"", "open_blocker", "\"0xE550\""),
            vec![
                pos("\"PRODUCTION_SEAL\"", "weekend_pt_event", "\"true\""),
                neg("\"PRODUCTION_SEAL\"", "weekend_pt_verdict", "\"0xE550\""),
            ],
        ),
        rule(
            pos(ROOT, "has_open_blocker", "\"yes\""),
            vec![pos("?x", "open_blocker", "?code")],
        ),
        // Stratum 2: final cybernetic closure seal
        rule(
            pos(ROOT, "autonomic_foundry_sealed", "\"WAVE_SEALED_PASS\""),
            vec![
                pos(ROOT, "closure_root", "\"yes\""),
                neg(ROOT, "has_open_blocker", "\"yes\""),
            ],
        ),
    ]
}

fn green_edb() -> Vec<Value> {
    let mut facts = vec![
        pos(ROOT, "closure_root", "\"yes\""),
        pos("\"PRODUCTION_SEAL\"", "weekend_pt_event", "\"true\""),
        pos("\"PRODUCTION_SEAL\"", "weekend_pt_verdict", "\"0xE550\""),
    ];
    for slot in 1..=11 {
        let s = format!("\"slot:{slot}\"");
        facts.push(pos(ROOT, "required_slot", &s));
        facts.push(pos(&s, "genesis_slot_status", "\"earl:passed\""));
    }
    for rung in ["C0", "C1", "C2", "C3", "C4", "C5", "C6", "C7"] {
        let r = format!("\"{rung}\"");
        facts.push(pos(ROOT, "required_rung", &r));
        facts.push(pos(&r, "gall_rung_legs_7", "\"true\""));
        facts.push(pos(&r, "gall_rung_red_witness", "\"true\""));
        facts.push(pos(&r, "gall_rung_transitive_ok", "\"true\""));
    }
    for hex in ["0xE840", "0xE843", "0xE844", "0xE847"] {
        let h = format!("\"{hex}\"");
        facts.push(pos(ROOT, "required_a2a_hex", &h));
        facts.push(pos(&h, "ash_a2a_earl", "\"earl:passed\""));
        facts.push(pos(&h, "ash_a2a_strict_boot", "\"true\""));
    }
    for gap in ["G1", "G2", "G3", "G4", "G5", "G6", "G7", "CH-01"] {
        let g = format!("\"{gap}\"");
        facts.push(pos(ROOT, "required_gap", &g));
        facts.push(pos(&g, "gap_closure_status", "\"CLOSED_SEALED\""));
    }
    facts
}

fn eval_closure(facts: Vec<Value>) -> Value {
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": closure_rules(),
        "facts": facts,
        "completeness": "complete",
    }));
    assert_eq!(resp["ok"], true, "datalog_evidence failed: {resp}");
    assert_eq!(resp["outcome"], "complete", "{resp}");
    resp
}

fn is_sealed(resp: &Value) -> bool {
    resp["facts"].as_array().unwrap().iter().any(|f| {
        f[1].as_str() == Some("autonomic_foundry_sealed")
            && f[2].as_str() == Some("\"WAVE_SEALED_PASS\"")
    })
}

fn has_blocker(resp: &Value, hex: &str) -> bool {
    let want = format!("\"{hex}\"");
    resp["facts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f[1].as_str() == Some("open_blocker") && f[2].as_str() == Some(want.as_str()))
}

#[test]
fn bridge_ttl_hygiene_and_rdfc10_sha512_seal() {
    let ttl = std::fs::read_to_string(BRIDGE_TTL).expect("read autonomic_closure_bridge.ttl");
    let lower = ttl.to_lowercase();
    assert!(
        !lower.contains("dcterms:"),
        "Epoch 2 zero-dcterms law violated"
    );
    assert!(!lower.contains("dcat:"), "DCAT=false law violated");
    assert!(
        !lower.contains("99999"),
        "Option A OID root 1.3.6.1.4.1.0.20.* violated"
    );
    assert!(!lower.contains("blake3"), "Zero BLAKE3 law violated");

    let state =
        LawState::parse(ttl.as_bytes(), Dialect::Turtle, None).expect("parse bridge Turtle");
    let (_canon, ni) = try_canonicalize_sha512(state.dataset()).expect("RDFC-1.0 SHA-512 canon");
    assert!(
        ni.starts_with("ni:///sha-512;"),
        "must be RFC 6920 ni:///sha-512; URI: {ni}"
    );
    assert_eq!(
        ni.len(),
        "ni:///sha-512;".len() + 86,
        "must be 86-char unpadded Base64url: {ni}"
    );

    let dl = std::fs::read_to_string(COURT_DL).expect("read autonomic_closure_court.dl");
    for sym in [
        "slot_closed",
        "rung_closed",
        "a2a_closed",
        "gap_closed",
        "open_blocker",
        "autonomic_foundry_sealed",
    ] {
        assert!(dl.contains(sym), ".dl missing {sym}");
    }
}

#[test]
fn closure_program_is_stratified() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": closure_rules()}));
    assert_eq!(r["ok"], true, "stratification failed: {r}");
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(
        max >= 2,
        "expected >= 2 strata (blockers + seal), got {max}"
    );
}

#[test]
fn green_witness_and_seven_red_witnesses() {
    // Green Witness: all closed -> WAVE_SEALED_PASS
    let green = eval_closure(green_edb());
    assert!(
        is_sealed(&green),
        "Green Witness must seal WAVE_SEALED_PASS: {green}"
    );

    // RW-1 (0xE620): drop Slot 7 earl:passed
    let mut f1 = green_edb();
    f1.retain(|x| !(x[0] == "\"slot:7\"" && x[1] == "genesis_slot_status"));
    let r1 = eval_closure(f1);
    assert!(
        !is_sealed(&r1) && has_blocker(&r1, "0xE620"),
        "RW-1 0xE620 vacuous: {r1}"
    );

    // RW-2 (0xE871): drop GALL C4 red witness
    let mut f2 = green_edb();
    f2.retain(|x| !(x[0] == "\"C4\"" && x[1] == "gall_rung_red_witness"));
    let r2 = eval_closure(f2);
    assert!(
        !is_sealed(&r2) && has_blocker(&r2, "0xE871"),
        "RW-2 0xE871 vacuous: {r2}"
    );

    // RW-3 (0xE840): drop ash_a2a 0xE847 strict boot
    let mut f3 = green_edb();
    f3.retain(|x| !(x[0] == "\"0xE847\"" && x[1] == "ash_a2a_strict_boot"));
    let r3 = eval_closure(f3);
    assert!(
        !is_sealed(&r3) && has_blocker(&r3, "0xE840"),
        "RW-3 0xE840 vacuous: {r3}"
    );

    // RW-4 (0xE812): drop tracked gap G7 closure
    let mut f4 = green_edb();
    f4.retain(|x| !(x[0] == "\"G7\"" && x[1] == "gap_closure_status"));
    let r4 = eval_closure(f4);
    assert!(
        !is_sealed(&r4) && has_blocker(&r4, "0xE812"),
        "RW-4 0xE812 vacuous: {r4}"
    );

    // RW-5 (0xE861): inject unanchored non-GALL script
    let mut f5 = green_edb();
    f5.push(pos("\"bin/rogue.py\"", "unanchored_script", "\"false\""));
    let r5 = eval_closure(f5);
    assert!(
        !is_sealed(&r5) && has_blocker(&r5, "0xE861"),
        "RW-5 0xE861 vacuous: {r5}"
    );

    // RW-6 (0xE80B): AUTONOMOUS_HARDENING emits WAIT_FOR_HUMAN
    let mut f6 = green_edb();
    f6.push(pos(
        "\"AUTONOMOUS_HARDENING\"",
        "plane_policy_verdict",
        "\"WAIT_FOR_HUMAN\"",
    ));
    let r6 = eval_closure(f6);
    assert!(
        !is_sealed(&r6) && has_blocker(&r6, "0xE80B"),
        "RW-6 0xE80B vacuous: {r6}"
    );

    // RW-7 (0xE550): PRODUCTION_SEAL weekend PT bypass (no 0xE550 refusal)
    let mut f7 = green_edb();
    f7.retain(|x| !(x[0] == "\"PRODUCTION_SEAL\"" && x[1] == "weekend_pt_verdict"));
    let r7 = eval_closure(f7);
    assert!(
        !is_sealed(&r7) && has_blocker(&r7, "0xE550"),
        "RW-7 0xE550 vacuous: {r7}"
    );
}
