//! Consolidated court for unpinned `evidence_*` and `ccorp_*` integration tests.
//!
//! Merged from:
//! - `tests/evidence_ring_concurrency_court.rs`
//! - `tests/evidence_ring_recovery_court.rs`
//! - `tests/ccorp_floor_mu_mem_constant_source_court.rs`
//! - `tests/ccorp_floor_time_shape_datalog_court.rs`
//!
//! Pinned files kept untouched:
//! - `tests/duckdb_statement_kinds.rs` (Cargo.toml, count_gate.sh, include_str! in sql_rdf_conformance.rs)
//! - `tests/duckdb_wasm_policy_court.rs` (Cargo.toml)

// ============================================================================
// Evidentiary ring courts (native-only, feature `evidentiary-ring`)
// ============================================================================

#[cfg(all(feature = "evidentiary-ring", not(target_arch = "wasm32")))]
mod evidence_helpers {
    use graphlaw::evidence_ring::RingDescriptor;

    pub fn desc(i: u64) -> RingDescriptor {
        let mut h = [0u8; 32];
        h[..8].copy_from_slice(&i.to_be_bytes());
        RingDescriptor::new(h, i, 1, 0, 1_000)
    }
}

/// Evidentiary-ring concurrent-producer court (native-only, feature
/// `evidentiary-ring`). N real threads x M pushes into one real ring with a
/// real drainer and NDJSON ledger; readback through `verify` plus a direct
/// strictly-increasing-seq scan of the ledger bytes. No mocks, no sleeps.
///
/// Anti-vacuity: in `EvidenceRing::push` (src/evidence_ring.rs) move
/// `let seq = self.seq_counter.fetch_add(1, ..) + 1;` back ABOVE
/// `self.producer.lock()`. Threads can then enqueue seq k+1 before k; the
/// drainer sees a regression/gap and `verify` returns SequenceGap (or drop
/// lines appear), so this court fails. N*M < RING_CAPACITY so a correct
/// build can never legitimately drop.
#[cfg(all(feature = "evidentiary-ring", not(target_arch = "wasm32")))]
mod evidence_ring_concurrency {
    use super::evidence_helpers::desc;
    use graphlaw::evidence_ring::{EvidenceRing, FixedClock, PushOutcome, RING_CAPACITY, verify};
    use std::sync::Arc;

    const THREADS: u64 = 8;
    const PER_THREAD: u64 = 400;

    #[test]
    fn concurrent_pushes_keep_chain_and_sequence_intact() {
        assert!(((THREADS * PER_THREAD) as usize) < RING_CAPACITY);
        let dir =
            std::env::temp_dir().join(format!("graphlaw-ring-concurrency-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("court dir");
        let ring = EvidenceRing::init_with_clock(&dir, Arc::new(FixedClock(42))).expect("init");

        let barrier = Arc::new(std::sync::Barrier::new(THREADS as usize));
        let handles: Vec<_> = (0..THREADS)
            .map(|t| {
                let ring = Arc::clone(&ring);
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    barrier.wait();
                    for i in 0..PER_THREAD {
                        let o = ring.push(desc(t * PER_THREAD + i + 1));
                        assert!(
                            matches!(o, PushOutcome::Buffered),
                            "no drops expected: {o:?}"
                        );
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().expect("producer thread");
        }
        ring.close();

        let total = THREADS * PER_THREAD;
        assert_eq!(
            verify(&dir).expect("concurrent ledger verifies"),
            (total as usize, 0, 0),
            "every push is one evidence line, zero drop lines"
        );
        let text = std::fs::read_to_string(dir.join("evidence.ndjson")).expect("ledger");
        let mut expect = 1u64;
        for line in text.lines() {
            let rest = line.strip_prefix("{\"seq\":").expect("seq-first line");
            let n: u64 = rest
                .split(',')
                .next()
                .and_then(|s| s.parse().ok())
                .expect("numeric seq");
            assert_eq!(n, expect, "strictly increasing, gapless seq");
            expect += 1;
        }
        assert_eq!(expect - 1, total);
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(not(all(feature = "evidentiary-ring", not(target_arch = "wasm32"))))]
#[test]
fn concurrency_court_loud_skip() {
    eprintln!("SKIP: evidence_ring_concurrency_court needs feature evidentiary-ring on native");
}

/// Evidentiary-ring startup-recovery courts (native-only, feature
/// `evidentiary-ring`). Chicago: real drainer thread, real NDJSON ledger on
/// disk, real bytes torn/forked by hand, readback through `verify`. No mocks,
/// no sleeps. Gated like `evidentiary_ring_court.rs`; the always-compiled
/// companion at the bottom is the loud skip.
#[cfg(all(feature = "evidentiary-ring", not(target_arch = "wasm32")))]
mod evidence_ring_recovery {
    use super::evidence_helpers::desc;
    use graphlaw::evidence_ring::{EvidenceRing, FixedClock, RING_CAPACITY, RingError, verify};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    fn tmp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "graphlaw-ring-recovery-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("create court dir");
        d
    }

    /// Session that writes `n` evidence lines, then closes gracefully.
    fn seed_ledger(dir: &Path, n: u64) -> Vec<u8> {
        let ring = EvidenceRing::init_with_clock(dir, Arc::new(FixedClock(42))).expect("init");
        for i in 1..=n {
            ring.push(desc(i));
        }
        ring.close();
        std::fs::read(dir.join("evidence.ndjson")).expect("ledger bytes")
    }

    fn last_line(bytes: &[u8]) -> &[u8] {
        let body = &bytes[..bytes.len() - 1];
        let start = body.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        &bytes[start..]
    }

    #[test]
    fn torn_tail_recovers_to_last_valid_record() {
        let dir = tmp_dir("torn");
        let good = seed_ledger(&dir, 5);
        assert_eq!(verify(&dir).expect("seed verifies").0, 5);
        // Torn append: half of a real line, no terminating newline.
        let tail = last_line(&good);
        let mut torn = good.clone();
        torn.extend_from_slice(&tail[..tail.len() / 2]);
        std::fs::write(dir.join("evidence.ndjson"), &torn).expect("tear");
        assert!(
            matches!(verify(&dir), Err(RingError::Malformed { line: 6 })),
            "verify never accepts a torn tail"
        );
        let ring = EvidenceRing::init_with_clock(&dir, Arc::new(FixedClock(42)))
            .expect("torn tail is recoverable, not fatal");
        // Truncation happens inside init, before the drainer can write.
        assert_eq!(
            std::fs::read(ring.ledger_path()).expect("read"),
            good,
            "torn bytes truncated back to the last valid terminated record"
        );
        ring.close();
        assert_eq!(verify(&dir).expect("recovered ledger verifies"), (5, 0, 0));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn push_after_torn_tail_recovery_continues_chain_and_survives_restart() {
        let dir = tmp_dir("torn-push");
        let good = seed_ledger(&dir, 5);
        let tail = last_line(&good);
        let mut torn = good.clone();
        torn.extend_from_slice(&tail[..tail.len() / 2]);
        std::fs::write(dir.join("evidence.ndjson"), &torn).expect("tear");
        let ring = EvidenceRing::init_with_clock(&dir, Arc::new(FixedClock(42)))
            .expect("torn tail recoverable");
        for i in 6..=8 {
            ring.push(desc(i));
        }
        ring.close();
        assert_eq!(
            verify(&dir).expect("chain continues past recovery, no SequenceGap"),
            (8, 0, 0)
        );
        let ring2 = EvidenceRing::init_with_clock(&dir, Arc::new(FixedClock(42)))
            .expect("second restart init succeeds");
        ring2.push(desc(9));
        ring2.close();
        assert_eq!(verify(&dir).expect("verify after 2nd restart").0, 9);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn clean_restart_push_continues_sequence() {
        let dir = tmp_dir("clean-restart-push");
        seed_ledger(&dir, 4);
        let ring = EvidenceRing::init_with_clock(&dir, Arc::new(FixedClock(42))).expect("init");
        ring.push(desc(5));
        ring.close();
        assert_eq!(verify(&dir).expect("verify"), (5, 0, 0));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn forked_tail_refuses_and_leaves_bytes_untouched() {
        let dir = tmp_dir("fork");
        let good = seed_ledger(&dir, 5);
        // Fork: a complete, well-formed, newline-terminated record whose parent
        // is not the chain head (line 2 replayed at the tail).
        let second = good.split(|b| *b == b'\n').nth(1).expect("line 2").to_vec();
        let mut forked = good.clone();
        forked.extend_from_slice(&second);
        forked.push(b'\n');
        std::fs::write(dir.join("evidence.ndjson"), &forked).expect("fork");
        let err = EvidenceRing::init_with_clock(&dir, Arc::new(FixedClock(42)))
            .err()
            .expect("forked tail must refuse");
        assert!(matches!(err, RingError::BrokenChain { .. }), "{err}");
        assert_eq!(
            std::fs::read(dir.join("evidence.ndjson")).expect("read"),
            forked,
            "refusal never rewrites the ledger"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn corrupt_terminated_tail_refuses_never_genesis() {
        let dir = tmp_dir("corrupt");
        let good = seed_ledger(&dir, 3);
        let mut garbage = good.clone();
        garbage.extend_from_slice(b"not a record\n");
        std::fs::write(dir.join("evidence.ndjson"), &garbage).expect("garbage");
        let err = EvidenceRing::init_with_clock(&dir, Arc::new(FixedClock(42)))
            .err()
            .expect("garbage terminated line must refuse");
        assert!(matches!(err, RingError::Malformed { line: 4 }), "{err}");

        // Hash-invalid (tampered body) terminated final record also refuses.
        let text = String::from_utf8(good).expect("utf8");
        let tampered = text.replacen("\"rows_emitted\":3", "\"rows_emitted\":4", 1);
        assert_ne!(text, tampered);
        std::fs::write(dir.join("evidence.ndjson"), &tampered).expect("tamper");
        let err = EvidenceRing::init_with_clock(&dir, Arc::new(FixedClock(42)))
            .err()
            .expect("tampered tail must refuse");
        assert!(matches!(err, RingError::BrokenChain { .. }), "{err}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn injected_clock_makes_drop_lines_replay_deterministic() {
        let run = |tag: &str| -> Vec<u8> {
            let dir = tmp_dir(tag);
            let ring = EvidenceRing::init_with_clock(&dir, Arc::new(FixedClock(7))).expect("init");
            ring.set_drainer_paused(true);
            for i in 1..=(RING_CAPACITY as u64 + 10) {
                ring.push(desc(i));
            }
            ring.set_drainer_paused(false);
            ring.close();
            let bytes = std::fs::read(ring.ledger_path()).expect("read");
            let (_, dropped_lines, dropped_total) = verify(&dir).expect("verifies");
            assert_eq!((dropped_lines, dropped_total), (1, 10));
            std::fs::remove_dir_all(&dir).ok();
            bytes
        };
        let a = run("replay-a");
        let b = run("replay-b");
        assert_eq!(
            a, b,
            "same inputs + injected clock => byte-identical ledger"
        );
        assert!(
            String::from_utf8(a)
                .expect("utf8")
                .contains("\"refused_at_ms\":7"),
            "drop line carries the injected clock, not wall time"
        );
    }
}

#[cfg(not(all(feature = "evidentiary-ring", not(target_arch = "wasm32"))))]
#[test]
fn evidence_ring_recovery_gate_loud_skip_notice() {
    eprintln!(
        "SKIP [evidence-ring-recovery-courts] reason: feature 'evidentiary-ring' disabled in this build; run: cargo test --features evidentiary-ring --test evidence_ring_recovery_court"
    );
}

// ============================================================================
// C-corp 1pct floor courts (shared helpers + mu_mem constant-source + time-shape)
// ============================================================================

mod ccorp_helpers {
    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    pub const FLOOR_RATIO_NUMERATOR: u64 = 1;
    pub const FLOOR_RATIO_DENOMINATOR: u64 = 100; // "1pct C-corp floor"
    pub const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5";
    pub const REFUSE_TIME_UNMET: &str = "refuse_ccorp_floor_1pct_time_unmet";

    pub fn rule(head: Value, body: Vec<Value>) -> Value {
        json!({"head": head, "body": body})
    }

    pub fn pos(s: &str, p: &str, o: &str) -> Value {
        json!([s, p, o])
    }

    pub fn neg(s: &str, p: &str, o: &str) -> Value {
        json!({"not": [s, p, o]})
    }

    pub fn neuter_rules(rules: &[Value], predicate: &str) -> Vec<Value> {
        let mutant_marker = format!("{predicate}_NEUTERED");
        let text = serde_json::to_string(rules).expect("rules serialize");
        let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
        serde_json::from_str(&neutered).expect("neutered rules deserialize")
    }

    pub fn derive_with_rules<I: IntoIterator<Item = Vec<Value>>>(
        rules: Vec<Value>,
        facts: I,
    ) -> Value {
        let facts: Vec<Vec<Value>> = facts.into_iter().collect();
        let resp = call_json(&json!({
            "op": "datalog_evidence",
            "rules": rules,
            "facts": facts.concat(),
            "completeness": "complete",
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_evidence must evaluate, not refuse: {resp}"
        );
        assert_eq!(resp["outcome"], "complete", "{resp}");
        resp
    }

    pub fn fired(resp: &Value, refuse: &str) -> bool {
        resp["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(refuse))
    }
}

/// Court: Vertical-2 statutory gate — "1pct C-corp floor",
/// aspect "mu-mem-constant-source" (lane D4I-TAX2-6, DoD -4).
mod ccorp_mu_mem_constant_source {
    use super::ccorp_helpers::{
        FLOOR_RATIO_DENOMINATOR, FLOOR_RATIO_NUMERATOR, REFUSE_TIME_UNMET, RESERVED_SHAPE_BAND,
        derive_with_rules, fired, neg, neuter_rules, pos, rule,
    };
    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";
    const REFUSE_UNPROJECTED: &str = "refuse_ccorp_constant_source_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_ccorp_constant_source_out_of_band";

    /// The 1pct C-corp constant-source program (family order).
    fn constant_source_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            // Family C1: refuse_ccorp_constant_source_unprojected(A) :-
            //   refuse_ccorp_floor_1pct_time_unmet(A), not constant_source(A).
            rule(
                pos(a, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(a, REFUSE_TIME_UNMET, "\"yes\""),
                    neg(a, "constant_source", "\"yes\""),
                ],
            ),
            // Family C2: refuse_ccorp_constant_source_out_of_band(A) :-
            //   constant_source(A), constant_source_iri(A, S),
            //   not mu_mem_projection_source(S).
            rule(
                pos(a, REFUSE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(a, "constant_source", "\"yes\""),
                    pos(a, "constant_source_iri", s),
                    neg(s, "mu_mem_projection_source", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&constant_source_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
        ]
    }

    #[test]
    fn strata_check_succeeds_over_the_constant_source_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_UNPROJECTED, REFUSE_OUT_OF_BAND] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(constant_source_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_UNPROJECTED) && !fired(&resp, REFUSE_OUT_OF_BAND)
    }

    #[test]
    fn c1_fires_iff_floor_refusal_lacks_constant_provenance() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![pos("a1", REFUSE_TIME_UNMET, "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "floor refusal without mu_mem constant provenance must fire C1; derived: {}",
            fired_case
        );

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a1", REFUSE_TIME_UNMET, "\"yes\""),
                pos("a1", "constant_source", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "floor refusal with mu_mem-projected constants must NOT fire C1"
        );

        let mixed = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a1", REFUSE_TIME_UNMET, "\"yes\""),
                pos("a2", REFUSE_TIME_UNMET, "\"yes\""),
                pos("a2", "constant_source", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_UNPROJECTED),
            "unprojected actor must fire C1 in the mixed case"
        );
        let c1_on_a2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(REFUSE_UNPROJECTED) && f[0].as_str() == Some("a2"));
        assert!(
            !c1_on_a2,
            "actor with mu_mem provenance must NOT be named by C1"
        );
    }

    #[test]
    fn c2_fires_iff_constant_source_iri_out_of_band() {
        let in_band = format!("{MU_MEM_SOURCE_BAND}.window-2026-12-14");
        let off_band = "file://etc/floor-constants.toml";

        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a1", "constant_source", "\"yes\""),
                pos("a1", "constant_source_iri", &off_band),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_BAND),
            "file:// constant source must fire C2; derived: {}",
            fired_case
        );

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a1", "constant_source", "\"yes\""),
                pos("a1", "constant_source_iri", &in_band),
                pos(&in_band, "mu_mem_projection_source", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_OUT_OF_BAND),
            "mu_mem-band source IRI must NOT fire C2"
        );

        let independent = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a3", REFUSE_TIME_UNMET, "\"yes\""),
                pos("a3", "constant_source", "\"yes\""),
                pos("a3", "constant_source_iri", &in_band),
                pos(&in_band, "mu_mem_projection_source", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&independent, REFUSE_UNPROJECTED),
            "provenance present -> C1 silent"
        );
        assert!(
            !fired(&independent, REFUSE_OUT_OF_BAND),
            "in-band source -> C2 silent"
        );
    }

    #[test]
    fn mutant_neutering_floor_refusal_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("a1", REFUSE_TIME_UNMET, "\"yes\""),
                pos(
                    "a1",
                    "constant_source_iri",
                    "file://etc/floor-constants.toml",
                ),
            ],
        ]
        .concat();
        assert!(
            neutered_silent(REFUSE_TIME_UNMET, vec![facts]),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_constant_source_flips_c1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("a1", REFUSE_TIME_UNMET, "\"yes\""),
                pos("a1", "constant_source", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("constant_source"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_UNPROJECTED),
            "neutered negation must flip C1 to fire on a provenance-clean window (fire-iff broken) — proving the real gate discriminates"
        );
    }

    fn manifest_surfaces() -> Vec<std::path::PathBuf> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        ["rules", "manifests", "courts"]
            .iter()
            .map(|d| root.join(d))
            .collect()
    }

    fn is_manifest(path: &std::path::Path) -> bool {
        matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("toml") | Some("json")
        )
    }

    fn collect_manifests(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_manifests(&path, out);
            } else if is_manifest(&path) {
                out.push(path);
            }
        }
    }

    #[test]
    fn no_hardcoded_ccorp_floor_constants_in_on_disk_manifests() {
        let mut manifests = Vec::new();
        for dir in manifest_surfaces() {
            collect_manifests(&dir, &mut manifests);
        }
        assert!(
            !manifests.is_empty(),
            "manifest surface must be non-empty for the scan to be non-vacuous (found none under rules/manifests/courts)"
        );
        for path in &manifests {
            let text = std::fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            for needle in [
                "0.01",
                "1pct C-corp",
                "1pct c-corp",
                "ccorp_floor",
                "c_corp_floor",
                "urn:oid:1.3.6.1.4.1.99999.5",
            ] {
                assert!(
                    !text.contains(needle),
                    "zero-trusted-disk violation: {needle} hardcoded in {} — constants must live only in the mu_mem projection source",
                    path.display()
                );
            }
        }
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("ccorp_floor_mu_mem_constant_source.dl");
        let program_text = serde_json::to_string(&constant_source_rules()).expect("serialize");
        for token in [
            REFUSE_TIME_UNMET,
            REFUSE_UNPROJECTED,
            REFUSE_OUT_OF_BAND,
            "constant_source",
            "constant_source_iri",
            "mu_mem_projection_source",
            RESERVED_SHAPE_BAND,
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_UNPROJECTED) && program_text.contains(REFUSE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        assert_eq!(
            FLOOR_RATIO_NUMERATOR as f64 / FLOOR_RATIO_DENOMINATOR as f64,
            0.01,
            "floor ratio must be exactly the statutory 1pct"
        );
    }
}

/// Court: Vertical-2 statutory gate — "1pct C-corp floor",
/// aspect "time-shape" (lane D4I-TAX2-2, DoD -4).
mod ccorp_time_shape_datalog {
    use super::ccorp_helpers::{
        FLOOR_RATIO_DENOMINATOR, FLOOR_RATIO_NUMERATOR, REFUSE_TIME_UNMET, RESERVED_SHAPE_BAND,
        derive_with_rules, fired, neg, neuter_rules, pos, rule,
    };
    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_ccorp_floor_1pct_shape_out_of_band";

    /// The 1pct-floor time-shape program (family order).
    fn floor_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            // Family T1: refuse_ccorp_floor_1pct_time_unmet(A) :-
            //   agent_window(A), not floor_band_met(A).
            rule(
                pos(a, REFUSE_TIME_UNMET, "\"fired\""),
                vec![
                    pos(a, "agent_window", "\"yes\""),
                    neg(a, "floor_band_met", "\"yes\""),
                ],
            ),
            // Family T2: refuse_ccorp_floor_1pct_shape_out_of_band(A) :-
            //   agent_window(A), time_shape(A, S), not shape_in_band(S).
            rule(
                pos(a, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(a, "agent_window", "\"yes\""),
                    pos(a, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&floor_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("floor_band_met", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
        ]
    }

    #[test]
    fn strata_check_succeeds_over_the_floor_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": floor_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_TIME_UNMET, REFUSE_SHAPE_OUT_OF_BAND] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(floor_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_TIME_UNMET) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
    }

    #[test]
    fn t1_fires_iff_floor_band_not_met() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("a1", "agent_window", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_TIME_UNMET),
            "window below the 1pct C-corp floor must fire T1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a1", "floor_band_met", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_TIME_UNMET),
            "window at or above the floor must NOT fire T1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a2", "agent_window", "\"yes\""),
                pos("a2", "floor_band_met", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_TIME_UNMET),
            "breaching actor must fire T1 in the mixed case"
        );
        let t1_on_a2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(REFUSE_TIME_UNMET) && f[0].as_str() == Some("a2"));
        assert!(!t1_on_a2, "actor meeting the floor must NOT be named by T1");
    }

    #[test]
    fn t2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{RESERVED_SHAPE_BAND}.window");
        let off_band_shape = "urn:example:ad-hoc-shape";

        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a1", "time_shape", &off_band_shape),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band time-shape must fire T2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a1", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band time-shape must NOT fire T2"
        );

        let independent = derive([
            edb_marker_facts(),
            vec![
                pos("a3", "agent_window", "\"yes\""),
                pos("a3", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&independent, REFUSE_TIME_UNMET),
            "under-floor actor in-shape must still refuse on T1"
        );
        assert!(
            !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
            "in-shape actor must NOT refuse on T2"
        );
    }

    #[test]
    fn mutant_neutering_agent_window_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a1", "time_shape", "urn:example:ad-hoc-shape"),
            ],
        ]
        .concat();
        assert!(
            neutered_silent("agent_window", vec![facts]),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_floor_band_met_flips_t1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a1", "floor_band_met", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("floor_band_met"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_TIME_UNMET),
            "neutered negation must flip T1 to fire on a clean window (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("ccorp_floor_time_shape.dl");
        let program_text = serde_json::to_string(&floor_rules()).expect("serialize");
        for token in [
            REFUSE_TIME_UNMET,
            REFUSE_SHAPE_OUT_OF_BAND,
            "agent_window",
            "floor_band_met",
            "shape_in_band",
            "time_shape",
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_TIME_UNMET)
                && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        assert_eq!(
            FLOOR_RATIO_NUMERATOR as f64 / FLOOR_RATIO_DENOMINATOR as f64,
            0.01,
            "floor ratio must be exactly the statutory 1pct"
        );
    }
}
