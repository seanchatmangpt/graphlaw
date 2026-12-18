#![cfg(feature = "abi")]
//! JTBD cross-product benchmark court for `datalog_evidence`.
//!
//! Job: Evaluate stratified Datalog with honest search-completeness evidence
//! across `{positive_join, stratified_negation, unstratified_cycle,
//! bad_closure_declared_string, bad_completeness_int, empty_facts}` through
//! `graphlaw::abi::call_json`.
//!
//! Contract:
//! - Valid programs return `ok: true`, `outcome: "complete"`, exact derived row
//!   counts, and honest completeness counters matching every materialized row.
//! - Unstratified negation cycles refuse explicitly (`ok: false`).
//! - Wrong-typed `closure_declared: "false"` and `completeness: 123` refuse
//!   explicitly (`ok: false`, `error.kind: "Unsupported"`) instead of silently
//!   defaulting to `true` or `"complete"`.
//! - Every cell records elapsed microseconds via `std::time::Instant`.

use std::time::Instant;

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const P: &str = "http://e/p";
const B: &str = "http://e/b";
const Q: &str = "http://e/q";
const T: &str = "http://e/t";

const N0: &str = "http://e/n0";
const N1: &str = "http://e/n1";
const N2: &str = "http://e/n2";
const N3: &str = "http://e/n3";

#[derive(Clone, Copy)]
enum Expect {
    OkComplete {
        count: u64,
        scope: &'static str,
        must_contain: &'static [(&'static str, &'static str, &'static str)],
        must_exclude: &'static [(&'static str, &'static str, &'static str)],
    },
    Refused {
        kind: &'static str,
        message_needle: &'static str,
    },
}

struct Cell {
    name: &'static str,
    request: Value,
    expect: Expect,
}

fn closure_rules() -> Value {
    json!([
        {"head": ["?x", T, "?y"], "body": [["?x", P, "?y"]]},
        {"head": ["?x", T, "?z"], "body": [["?x", T, "?y"], ["?y", P, "?z"]]},
    ])
}

fn chain_3() -> Value {
    json!([[N0, P, N1], [N1, P, N2], [N2, P, N3],])
}

fn matrix() -> Vec<Cell> {
    vec![
        Cell {
            name: "positive_join",
            request: json!({
                "op": "datalog_evidence",
                "rules": closure_rules(),
                "facts": chain_3(),
                "completeness": "complete",
                "closure_declared": true,
            }),
            // 3 base P edges + 6 derived T pairs over a 3-edge chain.
            expect: Expect::OkComplete {
                count: 9,
                scope: "complete",
                must_contain: &[(N0, T, N3), (N1, T, N3)],
                must_exclude: &[(N3, T, N0), (N0, T, N0)],
            },
        },
        Cell {
            name: "stratified_negation",
            request: json!({
                "op": "datalog_evidence",
                "rules": [
                    {"head": ["?x", Q, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", B, "?y"]}]},
                ],
                "facts": [
                    [N0, P, N1],
                    [N1, P, N2],
                    [N1, B, N2],
                ],
                "completeness": "complete",
                "closure_declared": true,
            }),
            // 3 seed facts (2 P, 1 B) + 1 derived Q(n0, n1); Q(n1, n2) blocked by B(n1, n2).
            expect: Expect::OkComplete {
                count: 4,
                scope: "complete",
                must_contain: &[(N0, Q, N1)],
                must_exclude: &[(N1, Q, N2)],
            },
        },
        Cell {
            name: "unstratified_cycle",
            request: json!({
                "op": "datalog_evidence",
                "rules": [
                    {"head": ["?x", Q, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", T, "?y"]}]},
                    {"head": ["?x", T, "?y"], "body": [["?x", P, "?y"], {"not": ["?x", Q, "?y"]}]},
                ],
                "facts": [[N0, P, N1]],
            }),
            expect: Expect::Refused {
                kind: "EngineRejected",
                message_needle: "datalog",
            },
        },
        Cell {
            name: "bad_closure_declared_string",
            request: json!({
                "op": "datalog_evidence",
                "rules": closure_rules(),
                "facts": [[N0, P, N1]],
                "closure_declared": "false",
            }),
            expect: Expect::Refused {
                kind: "Unsupported",
                message_needle: "closure_declared",
            },
        },
        Cell {
            name: "bad_completeness_int",
            request: json!({
                "op": "datalog_evidence",
                "rules": closure_rules(),
                "facts": [[N0, P, N1]],
                "completeness": 123,
            }),
            expect: Expect::Refused {
                kind: "Unsupported",
                message_needle: "completeness",
            },
        },
        Cell {
            name: "empty_facts",
            request: json!({
                "op": "datalog_evidence",
                "rules": closure_rules(),
                "facts": [],
                "completeness": "complete",
                "closure_declared": true,
            }),
            expect: Expect::OkComplete {
                count: 0,
                scope: "complete",
                must_contain: &[],
                must_exclude: &[(N0, T, N1)],
            },
        },
    ]
}

fn check_cell(cell: &Cell, resp: &Value) {
    match cell.expect {
        Expect::OkComplete {
            count,
            scope,
            must_contain,
            must_exclude,
        } => {
            assert_eq!(
                resp["ok"], true,
                "{}: expected ok=true, got {resp}",
                cell.name
            );
            assert_eq!(resp["outcome"], "complete", "{}: {resp}", cell.name);
            assert_eq!(resp["count"], count, "{}: {resp}", cell.name);
            assert_eq!(resp["evidence"]["rows"], count, "{}: {resp}", cell.name);
            assert_eq!(resp["evidence"]["complete"], count, "{}: {resp}", cell.name);
            assert_eq!(resp["evidence"]["undetermined"], 0, "{}: {resp}", cell.name);
            assert_eq!(
                resp["evidence"]["not_evaluated"], 0,
                "{}: {resp}",
                cell.name
            );
            assert_eq!(resp["evidence"]["scope"], scope, "{}: {resp}", cell.name);

            let facts = resp["facts"].as_array().expect("facts array");
            assert_eq!(facts.len() as u64, count, "{}: {resp}", cell.name);
            let has = |s: &str, p: &str, o: &str| facts.iter().any(|f| f == &json!([s, p, o]));
            for &(s, p, o) in must_contain {
                assert!(
                    has(s, p, o),
                    "{}: missing ({s}, {p}, {o}) in {resp}",
                    cell.name
                );
            }
            for &(s, p, o) in must_exclude {
                assert!(
                    !has(s, p, o),
                    "{}: unexpected ({s}, {p}, {o}) in {resp}",
                    cell.name
                );
            }
        }
        Expect::Refused {
            kind,
            message_needle,
        } => {
            assert_eq!(
                resp["ok"], false,
                "{}: expected refusal (ok=false), got {resp}",
                cell.name
            );
            assert_eq!(
                resp["error"]["kind"], kind,
                "{}: expected error.kind={kind}, got {resp}",
                cell.name
            );
            let msg = resp["error"]["message"].as_str().unwrap_or("");
            assert!(
                msg.contains(message_needle),
                "{}: expected error.message containing `{message_needle}`, got {resp}",
                cell.name
            );
        }
    }
}

#[test]
fn jtbd_datalog_evidence_matrix() {
    let cells = matrix();
    assert_eq!(cells.len(), 6);

    let mut timings: Vec<(&'static str, u128, bool)> = Vec::with_capacity(cells.len());
    for cell in &cells {
        let start = Instant::now();
        let resp = call_json(&cell.request);
        let elapsed_us = start.elapsed().as_micros();

        check_cell(cell, &resp);
        timings.push((cell.name, elapsed_us, resp["ok"] == true));
    }

    for (name, elapsed_us, ok) in &timings {
        println!("jtbd_datalog_evidence_matrix cell={name} ok={ok} elapsed_us={elapsed_us}");
    }
    assert_eq!(timings.len(), cells.len());
}
