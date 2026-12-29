//! Consolidated Receipt Chain & Escaped-Literal Courts.
//! Merges:
//! - `receipt_chain_causal_order_court.rs` (`mod causal_order`)
//! - `receipt_chain_store_crash_court.rs` (`mod store_crash`)
//! - `receipt_chain_validator_test.rs` (`mod validator`)
//! - `receipt_epoch_migration_port_test.rs` (`mod epoch_migration_port`)
//! - `receipt_escaped_literal_court.rs` (`mod escaped_literal`)

#![allow(clippy::unwrap_used, clippy::expect_used)]

use graphlaw::receipt_chain::{Andon, RECEIPT_RECORD_VERSION, ReceiptRecord, epoch::SCHEMA_V1};

fn make_chained_record(
    i: u64,
    ts_ns: u64,
    payload_hash_hex: String,
    prev: [u8; 64],
) -> (ReceiptRecord, [u8; 64]) {
    let mut record = ReceiptRecord {
        version: RECEIPT_RECORD_VERSION,
        instruction_id: i,
        activity_idx: 0,
        activity: None,
        node_kind: 0,
        ts_ns,
        duration_ms: None,
        origin: None,
        payload_hash_hex,
        prev_chain_hash_hex: hex::encode(prev),
        chain_hash_hex: String::new(),
        andon: Andon::Green,
        obligation_count: 0,
        object_ids: vec![format!("law:instr{i}")],
        signature_hex: None,
        schema: SCHEMA_V1.to_string(),
        v2: None,
        chain_rule: None,
    };
    let h = record.recompute_chain_hash().expect("recompute");
    record.chain_hash_hex = hex::encode(h);
    (record, h)
}

fn scratch_dir(prefix: &str, tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("{prefix}-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Causal-order court (R4b): ordering is carried by `instruction_id` and
/// `prev_chain_hash_hex` linkage; `ts_ns` is observational with a bounded
/// skew allowance (`validator::MAX_TS_SKEW_NS`).
mod causal_order {
    use super::make_chained_record;
    use graphlaw::receipt_chain::ReceiptRecord;
    use graphlaw::receipt_chain::validator::{
        CheckOutcome, FixedClock, MAX_TS_SKEW_NS, ReceiptValidator, Verdict,
    };

    const BASE_TS: u64 = 1_000_000_000;

    fn chain_with_ts(ts: &[u64]) -> Vec<ReceiptRecord> {
        let mut records = Vec::new();
        let mut prev = [0u8; 64];
        for (idx, t) in ts.iter().enumerate() {
            let i = idx as u64 + 1;
            let (record, h) = make_chained_record(i, *t, format!("{i:02x}").repeat(64), prev);
            prev = h;
            records.push(record);
        }
        records
    }

    fn validate(records: &[ReceiptRecord]) -> Verdict {
        ReceiptValidator::validate(records, &FixedClock(u64::MAX))
    }

    fn monotonic_outcome(v: &Verdict) -> &CheckOutcome {
        &v.stages
            .iter()
            .find(|s| s.stage == "monotonic")
            .expect("monotonic stage present")
            .outcome
    }

    /// (a) Correct linkage, ts_ns skewed 1 ms backwards: verifies OK.
    #[test]
    fn one_ms_backward_skew_with_valid_linkage_verifies() {
        let records = chain_with_ts(&[
            BASE_TS,
            BASE_TS + 10_000_000,
            BASE_TS + 10_000_000 - 1_000_000,
        ]);
        let v = validate(&records);
        assert!(v.ok, "verdict: {v:?}");
    }

    /// (a') Even a large backward ts jump passes while linkage is intact.
    #[test]
    fn large_backward_ts_with_valid_linkage_verifies() {
        let records = chain_with_ts(&[BASE_TS + 500_000_000, BASE_TS]);
        let v = validate(&records);
        assert!(v.ok, "verdict: {v:?}");
    }

    /// (b) Broken prev_chain_hash fails regardless of timestamps.
    #[test]
    fn broken_linkage_fails_with_any_timestamps() {
        for ts in [
            [BASE_TS, BASE_TS + 1, BASE_TS + 2],
            [BASE_TS, BASE_TS - 1_000_000 + 5, BASE_TS],
            [BASE_TS + 900_000_000, BASE_TS, BASE_TS],
        ] {
            let mut records = chain_with_ts(&ts);
            records[1].prev_chain_hash_hex = "ab".repeat(64);
            let v = validate(&records);
            assert!(!v.ok, "broken linkage must fail for ts {ts:?}: {v:?}");
        }
    }

    /// (c) Reordered chain with consistent (ascending) timestamps but broken
    /// linkage fails.
    #[test]
    fn reordered_chain_with_consistent_timestamps_fails() {
        let mut records = chain_with_ts(&[BASE_TS, BASE_TS + 1_000, BASE_TS + 2_000]);
        records.swap(1, 2);
        // Re-stamp timestamps ascending so ts order looks consistent after swap.
        for (i, r) in records.iter_mut().enumerate() {
            r.ts_ns = BASE_TS + (i as u64) * 1_000;
        }
        let v = validate(&records);
        assert!(!v.ok, "reordered chain must fail: {v:?}");
    }

    /// (d) Future-ts boundary under a real FixedClock: a ts exactly at
    /// `now + MAX_TS_SKEW_NS` admits; one ns beyond refuses in the `monotonic` stage.
    #[test]
    fn future_ts_within_skew_admits_and_beyond_skew_refuses() {
        let now = BASE_TS;
        let clock = FixedClock(now);

        let within = chain_with_ts(&[now - 10, now + MAX_TS_SKEW_NS]);
        let v = ReceiptValidator::validate(&within, &clock);
        assert!(v.ok, "within skew must admit: {v:?}");
        assert!(monotonic_outcome(&v).is_pass(), "{v:?}");

        let beyond = chain_with_ts(&[now - 10, now + MAX_TS_SKEW_NS + 1]);
        let v = ReceiptValidator::validate(&beyond, &clock);
        assert!(!v.ok, "beyond skew must refuse: {v:?}");
        assert!(
            matches!(monotonic_outcome(&v), CheckOutcome::Fail(m) if m.contains("record 1") && m.contains("future")),
            "{v:?}"
        );
    }

    /// (e) A backward ts step beyond skew with broken linkage is still refused
    /// (by `chain_linkage`), and the `monotonic` stage does not judge ts regression.
    #[test]
    fn broken_linkage_with_large_ts_regression_is_refused_by_linkage_stage() {
        let mut records = chain_with_ts(&[BASE_TS + 500_000_000, BASE_TS]);
        records[1].prev_chain_hash_hex = "ab".repeat(64);
        let v = ReceiptValidator::validate(&records, &FixedClock(u64::MAX));
        assert!(!v.ok, "{v:?}");
        assert!(monotonic_outcome(&v).is_pass(), "{v:?}");
        let linkage = v
            .stages
            .iter()
            .find(|s| s.stage == "chain_linkage")
            .unwrap();
        assert!(!linkage.outcome.is_pass(), "{v:?}");
    }
}

/// Crash/concurrency courts for `receipt_chain::store::ReceiptStore`.
/// Real temp dirs, real files, real threads — no doubles.
mod store_crash {
    use super::{make_chained_record, scratch_dir};
    use graphlaw::receipt_chain::ReceiptRecord;
    use graphlaw::receipt_chain::store::ReceiptStore;
    use std::io::Write as _;
    use std::sync::{Arc, Barrier};

    fn chained(i: u64, prev: [u8; 64]) -> ReceiptRecord {
        make_chained_record(i, i * 1000, format!("{:02x}", i % 256).repeat(64), prev).0
    }

    fn scratch(tag: &str) -> std::path::PathBuf {
        scratch_dir("graphlaw-rcs-crash", tag)
    }

    #[test]
    fn torn_tail_is_truncated_and_chain_continues() {
        let dir = scratch("torn");
        let store = ReceiptStore::open(&dir).unwrap();
        store.append_with(|p| Ok(chained(1, p))).unwrap();
        store.append_with(|p| Ok(chained(2, p))).unwrap();
        // Simulate a crash mid-append: partial JSON, no newline.
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(store.path())
            .unwrap();
        f.write_all(b"{\"version\":1,\"instruction_id\":3,\"activ")
            .unwrap();
        drop(f);
        // Law change (R2): readers tolerate the unterminated crash fragment that
        // append_with would repair; only mid-file corruption is refused on load.
        assert_eq!(
            store.load_all().unwrap().len(),
            2,
            "torn tail ignored, not fatal"
        );
        assert_eq!(
            store.last_chain_hash().unwrap(),
            hex::decode(&store.load_all().unwrap()[1].chain_hash_hex).unwrap()[..]
        );

        store.append_with(|p| Ok(chained(3, p))).unwrap();
        let all = store.load_all().unwrap();
        assert_eq!(all.len(), 3);
        for w in all.windows(2) {
            assert_eq!(w[1].prev_chain_hash_hex, w[0].chain_hash_hex);
        }
        assert!(std::fs::read(store.path()).unwrap().ends_with(b"\n"));
    }

    #[test]
    fn complete_record_missing_newline_is_kept() {
        let dir = scratch("nonl");
        let store = ReceiptStore::open(&dir).unwrap();
        let r1 = chained(1, [0; 64]);
        std::fs::write(store.path(), serde_json::to_string(&r1).unwrap()).unwrap();
        store.append_with(|p| Ok(chained(2, p))).unwrap();
        let all = store.load_all().unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0], r1);
        assert_eq!(all[1].prev_chain_hash_hex, r1.chain_hash_hex);
    }

    #[test]
    fn mid_file_corruption_is_refused_not_repaired() {
        let dir = scratch("corrupt");
        let store = ReceiptStore::open(&dir).unwrap();
        store.append_with(|p| Ok(chained(1, p))).unwrap();
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(store.path())
            .unwrap();
        f.write_all(b"garbage line\n").unwrap();
        drop(f);
        let before = std::fs::read(store.path()).unwrap();
        let err = store.append_with(|p| Ok(chained(2, p))).unwrap_err();
        assert!(format!("{err:?}").contains("RECEIPT-STORE-CORRUPT"));
        assert_eq!(
            std::fs::read(store.path()).unwrap(),
            before,
            "ledger untouched"
        );
    }

    #[test]
    fn concurrent_appenders_serialize_without_fork() {
        const THREADS: u64 = 8;
        const PER: u64 = 10;
        let dir = scratch("race");
        let barrier = Arc::new(Barrier::new(THREADS as usize));
        let mut hs = Vec::new();
        for t in 0..THREADS {
            let (dir, barrier) = (dir.clone(), barrier.clone());
            hs.push(std::thread::spawn(move || {
                // Separate store handle (separate open file description) per thread.
                let store = ReceiptStore::open(&dir).unwrap();
                barrier.wait();
                for i in 0..PER {
                    store
                        .append_with(|p| Ok(chained(t * PER + i + 1, p)))
                        .unwrap();
                }
            }));
        }
        for h in hs {
            h.join().unwrap();
        }
        let all = ReceiptStore::open(&dir).unwrap().load_all().unwrap();
        assert_eq!(all.len() as u64, THREADS * PER);
        assert_eq!(all[0].prev_chain_hash_hex, hex::encode([0u8; 64]));
        for w in all.windows(2) {
            assert_eq!(
                w[1].prev_chain_hash_hex, w[0].chain_hash_hex,
                "chain forked"
            );
        }
    }

    #[test]
    fn load_all_refuses_mid_file_corruption() {
        let dir = scratch("load-corrupt");
        let store = ReceiptStore::open(&dir).unwrap();
        store.append_with(|p| Ok(chained(1, p))).unwrap();
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(store.path())
            .unwrap();
        f.write_all(b"garbage line\n").unwrap();
        drop(f);
        assert!(store.load_all().is_err());
        assert!(store.last_chain_hash().is_err());
    }

    #[test]
    fn load_all_includes_complete_record_missing_newline() {
        let dir = scratch("load-nonl");
        let store = ReceiptStore::open(&dir).unwrap();
        let r1 = chained(1, [0; 64]);
        std::fs::write(store.path(), serde_json::to_string(&r1).unwrap()).unwrap();
        assert_eq!(store.load_all().unwrap(), vec![r1]);
    }

    #[test]
    fn readers_never_observe_torn_state_under_concurrent_appends() {
        let dir = scratch("readers");
        let writer_dir = dir.clone();
        let writer = std::thread::spawn(move || {
            let store = ReceiptStore::open(&writer_dir).unwrap();
            for i in 1..=40u64 {
                store.append_with(|p| Ok(chained(i, p))).unwrap();
            }
        });
        let store = ReceiptStore::open(&dir).unwrap();
        // Bounded by the writer finishing, not by time.
        while !writer.is_finished() {
            let all = store.load_all().expect("reader must never fail mid-append");
            for w in all.windows(2) {
                assert_eq!(w[1].prev_chain_hash_hex, w[0].chain_hash_hex);
            }
        }
        writer.join().unwrap();
        assert_eq!(store.load_all().unwrap().len(), 40);
    }

    #[test]
    fn first_append_creates_ledger_under_lock_without_fork() {
        // Many threads race the very first append; creation is decided under the
        // lock so exactly one genesis exists and the chain is linear.
        let dir = scratch("create-race");
        let barrier = Arc::new(Barrier::new(6));
        let hs: Vec<_> = (0..6u64)
            .map(|t| {
                let (dir, barrier) = (dir.clone(), barrier.clone());
                std::thread::spawn(move || {
                    let store = ReceiptStore::open(&dir).unwrap();
                    barrier.wait();
                    store.append_with(|p| Ok(chained(t + 1, p))).unwrap();
                })
            })
            .collect();
        for h in hs {
            h.join().unwrap();
        }
        let all = ReceiptStore::open(&dir).unwrap().load_all().unwrap();
        assert_eq!(all.len(), 6);
        assert_eq!(all[0].prev_chain_hash_hex, hex::encode([0u8; 64]));
        for w in all.windows(2) {
            assert_eq!(w[1].prev_chain_hash_hex, w[0].chain_hash_hex);
        }
    }
}

/// Chicago-TDD tests for the ported graphlaw-core validator + JSONL store
/// (`graphlaw::receipt_chain::{validator, store}`). Real filesystem (temp
/// dirs), real chain hashes — no doubles.
mod validator {
    use super::{make_chained_record, scratch_dir};
    use graphlaw::receipt_chain::store::{GENESIS_CHAIN_HASH, ReceiptStore};
    use graphlaw::receipt_chain::validator::{CheckOutcome, FixedClock, ReceiptValidator};
    use graphlaw::receipt_chain::{RECEIPT_RECORD_VERSION, ReceiptRecord};

    fn chained_records(n: u64) -> Vec<ReceiptRecord> {
        let mut records = Vec::new();
        let mut prev = [0u8; 64];
        for i in 1..=n {
            let (record, h) = make_chained_record(i, i * 1000, format!("{i:02x}").repeat(64), prev);
            prev = h;
            records.push(record);
        }
        records
    }

    fn temp_store_dir(tag: &str) -> std::path::PathBuf {
        scratch_dir("graphlaw-rcv", tag)
    }

    /// Round-trip: write 3 lawfully chained records, read them back, verify every
    /// stage passes and the recomputed chain holds.
    #[test]
    fn round_trip_write_load_verify_chain() {
        let dir = temp_store_dir("roundtrip");
        let store = ReceiptStore::open(&dir).expect("open");
        let records = chained_records(3);
        for r in &records {
            store.append(r).expect("append");
        }

        let loaded = store.load_all().expect("load_all");
        assert_eq!(loaded.len(), 3);
        assert_eq!(loaded, records, "byte-level wire round trip");

        let verdict = ReceiptValidator::validate(&loaded, &FixedClock(u64::MAX));
        assert!(verdict.ok, "verdict: {verdict:?}");
        assert_eq!(verdict.records_checked, 3);
        for stage in &verdict.stages {
            assert!(
                stage.outcome.is_pass() || matches!(stage.outcome, CheckOutcome::Skip(_)),
                "stage {} did not pass: {:?}",
                stage.stage,
                stage.outcome
            );
        }
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A version-2 record is refused by the schema stage with the exact graphlaw
    /// error text (error-naming parity).
    #[test]
    fn version_2_record_refused_with_graphlaw_error_text() {
        let mut records = chained_records(1);
        records[0].version = 2;
        let verdict = ReceiptValidator::validate(&records, &FixedClock(u64::MAX));
        assert!(!verdict.ok);
        let stage = verdict
            .stages
            .iter()
            .find(|s| s.stage == "schema")
            .expect("schema stage present");
        let expected =
            format!("record 0: unsupported schema version 2 (expected {RECEIPT_RECORD_VERSION})");
        match &stage.outcome {
            CheckOutcome::Fail(msg) => assert_eq!(*msg, expected, "error text parity"),
            other => panic!("expected schema Fail, got {other:?}"),
        }
    }

    /// Flipping one hex character of the middle record's payload hash fails
    /// `chain_recompute` with the tamper message.
    #[test]
    fn tampered_middle_record_fails_verification() {
        let mut records = chained_records(3);
        let c = records[1]
            .payload_hash_hex
            .chars()
            .next()
            .expect("nonempty");
        let replacement = if c == 'a' { 'b' } else { 'a' };
        records[1]
            .payload_hash_hex
            .replace_range(0..1, &replacement.to_string());

        let verdict = ReceiptValidator::validate(&records, &FixedClock(u64::MAX));
        assert!(!verdict.ok);
        let stage = verdict
            .stages
            .iter()
            .find(|s| s.stage == "chain_recompute")
            .expect("chain_recompute stage present");
        match &stage.outcome {
            CheckOutcome::Fail(msg) => assert!(
                msg.contains(
                    "recomputed chain hash does not match stored chain_hash_hex (tamper detected)"
                ),
                "unexpected message: {msg}"
            ),
            other => panic!("expected chain_recompute Fail, got {other:?}"),
        }
    }

    /// Loading an empty (nonexistent-ledger) store is Ok-empty and yields the
    /// genesis chain hash.
    #[test]
    fn empty_store_load_is_ok_empty() {
        let dir = temp_store_dir("empty");
        let store = ReceiptStore::open(&dir).expect("open");
        assert_eq!(
            store.load_all().expect("load_all"),
            Vec::<ReceiptRecord>::new()
        );
        assert_eq!(
            store.last_chain_hash().expect("genesis"),
            GENESIS_CHAIN_HASH
        );
        assert!(
            !store.path().exists(),
            "ledger not created before first append"
        );
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}

/// Chicago-TDD tests for the M_1_to_2 migration-epoch port: the v1-legacy
/// strict reader (`ReceiptRecordV1Legacy`, 14 fields, `deny_unknown_fields`),
/// the `MigrationReceipt` (`MigrationReceipt::new` pins
/// `CeilingLevel::LegacyObserved`), and the frozen wire constant
/// `MIGRATION_LAW_1_TO_2` (`"M_1_to_2"`). Real serde over real JSON, real
/// chain-hash recomputation — no doubles.
mod epoch_migration_port {
    use graphlaw::receipt_chain::{
        Andon, RECEIPT_RECORD_VERSION, ReceiptRecord,
        epoch::{
            CeilingLevel, MIGRATION_LAW_1_TO_2, MigrationReceipt, ReceiptRecordV1Legacy, SCHEMA_V1,
            SCHEMA_V2, read_receipt_epoch,
        },
    };

    /// A lawful v1 wire-shape record (exactly the 14 pre-epoch keys — no
    /// `schema`, no `v2`), chained-hash-consistent: `chain_hash_hex` is the real
    /// recomputation of the ported `ReceiptRecord` over the shared fields, so
    /// both readers must agree on it.
    fn v1_wire_json() -> (String, ReceiptRecord) {
        let mut record = ReceiptRecord {
            version: RECEIPT_RECORD_VERSION,
            instruction_id: 7,
            activity_idx: 3,
            activity: Some("ggen.sync".to_string()),
            node_kind: 2,
            ts_ns: 1_728_470_400_000_000_000,
            duration_ms: Some(42),
            origin: None,
            payload_hash_hex: "ab".repeat(64),
            prev_chain_hash_hex: "cd".repeat(64),
            chain_hash_hex: String::new(),
            andon: Andon::Green,
            obligation_count: 5,
            object_ids: vec!["law:instr7".to_string()],
            signature_hex: None,
            schema: SCHEMA_V1.to_string(),
            v2: None,
            chain_rule: None,
        };
        let chain_hash = record.recompute_chain_hash().expect("recompute");
        record.chain_hash_hex = hex::encode(chain_hash);

        let mut json = serde_json::to_value(&record).expect("serialize");
        if let serde_json::Value::Object(ref mut map) = json {
            // Strip the post-epoch keys so the fixture models the true
            // pre-epoch (v1-only) wire shape the legacy reader would see.
            map.remove("schema");
            map.remove("chain_rule");
        }
        let wire = serde_json::to_string_pretty(&json).expect("serialize wire");
        (wire, record)
    }

    /// Round-trip: the v1-legacy wire shape deserializes into
    /// `ReceiptRecordV1Legacy` with all 14 fields intact and reserializes to the
    /// same JSON (field order aside, value-equal).
    #[test]
    fn v1_legacy_round_trip_preserves_all_14_fields() {
        let (wire, record) = v1_wire_json();
        let legacy: ReceiptRecordV1Legacy = serde_json::from_str(&wire).expect("parse legacy");
        assert_eq!(legacy.version, RECEIPT_RECORD_VERSION);
        assert_eq!(legacy.instruction_id, record.instruction_id);
        assert_eq!(legacy.activity_idx, record.activity_idx);
        assert_eq!(legacy.activity, record.activity);
        assert_eq!(legacy.node_kind, record.node_kind);
        assert_eq!(legacy.ts_ns, record.ts_ns);
        assert_eq!(legacy.duration_ms, record.duration_ms);
        assert_eq!(legacy.payload_hash_hex, record.payload_hash_hex);
        assert_eq!(legacy.prev_chain_hash_hex, record.prev_chain_hash_hex);
        assert_eq!(legacy.chain_hash_hex, record.chain_hash_hex);
        assert_eq!(legacy.andon, record.andon);
        assert_eq!(legacy.obligation_count, record.obligation_count);
        assert_eq!(legacy.object_ids, record.object_ids);
        assert_eq!(legacy.signature_hex, record.signature_hex);

        let round: ReceiptRecordV1Legacy =
            serde_json::from_str(&serde_json::to_string(&legacy).expect("serialize"))
                .expect("parse");
        assert_eq!(round, legacy);
    }

    /// The old reader refuses a v2 receipt: `schema`/`v2` are unknown keys to
    /// `deny_unknown_fields`, so a genuine v2 JSON must fail to parse. This is
    /// the concrete half of "old code refuses new receipts".
    #[test]
    fn v1_legacy_reader_refuses_v2_wire_shape() {
        let (wire, _) = v1_wire_json();
        let mut wire_val: serde_json::Value = serde_json::from_str(&wire).expect("value");
        // Upgrade the fixture to a v2 wire shape: declare the schema and hang a
        // minimal (well-formed) v2 payload off it.
        let obj = wire_val.as_object_mut().expect("object");
        obj.insert(
            "schema".to_string(),
            serde_json::Value::String(SCHEMA_V2.to_string()),
        );
        obj.insert(
            "v2".to_string(),
            serde_json::json!({
                "admission": {"Recorded": []},
                "standing_ceiling": "Green",
                "equivalence": {
                    "source": "Unknown", "compiled_binary": "Unknown", "docs": "Unknown",
                    "tests": "Unknown", "receipts": "Unknown", "evidence": "Unknown",
                    "gates": "Unknown", "config": "Unknown"
                },
                "obligation_count": "Unknown",
                "andon": "Green",
                "promotion_eligible": true
            }),
        );
        let v2_wire = serde_json::to_string(&wire_val).expect("serialize");

        let err = serde_json::from_str::<ReceiptRecordV1Legacy>(&v2_wire)
            .expect_err("legacy reader must refuse v2");
        let msg = err.to_string();
        assert!(
            msg.contains("schema") || msg.contains("v2"),
            "refusal must name the unknown key, got: {msg}"
        );

        // The same JSON through the current reader: accepted, epoch reads as
        // the v2 payload (not legacy-bounded).
        let record: ReceiptRecord = serde_json::from_str(&v2_wire)
            .unwrap_or_else(|e| panic!("current reader accepts failed: {e}; wire={v2_wire}"));
        assert_eq!(record.schema, SCHEMA_V2);
        assert!(record.v2.is_some());
    }

    /// Differential: a v1 receipt verifies identically through the ported
    /// types. The same v1 wire JSON parses into BOTH the legacy reader and the
    /// current `ReceiptRecord`; all shared fields agree, the current reader's
    /// recomputed chain hash matches the wire's `chain_hash_hex` (so the legacy
    /// hash is still the lawful hash), and `read_receipt_epoch` reports the
    /// legacy-bounded epoch view.
    #[test]
    fn v1_receipt_verifies_identically_through_both_readers() {
        let (wire, record) = v1_wire_json();

        let legacy: ReceiptRecordV1Legacy = serde_json::from_str(&wire).expect("legacy parse");
        let current: ReceiptRecord = serde_json::from_str(&wire).expect("current parse");

        // Every shared field agrees across the two readers.
        assert_eq!(legacy.version, current.version);
        assert_eq!(legacy.instruction_id, current.instruction_id);
        assert_eq!(legacy.activity_idx, current.activity_idx);
        assert_eq!(legacy.activity, current.activity);
        assert_eq!(legacy.node_kind, current.node_kind);
        assert_eq!(legacy.ts_ns, current.ts_ns);
        assert_eq!(legacy.duration_ms, current.duration_ms);
        assert_eq!(legacy.payload_hash_hex, current.payload_hash_hex);
        assert_eq!(legacy.prev_chain_hash_hex, current.prev_chain_hash_hex);
        assert_eq!(legacy.chain_hash_hex, current.chain_hash_hex);
        assert_eq!(legacy.andon, current.andon);
        assert_eq!(legacy.obligation_count, current.obligation_count);
        assert_eq!(legacy.object_ids, current.object_ids);
        assert_eq!(legacy.signature_hex, current.signature_hex);

        // The wire's stored hash is the lawful recomputation over the shared
        // fields — i.e. the v1-legacy record verifies identically today.
        let recomputed = current.recompute_chain_hash().expect("recompute");
        assert_eq!(hex::encode(recomputed), legacy.chain_hash_hex);
        assert_eq!(hex::encode(recomputed), record.chain_hash_hex);

        // Epoch view of the v1 record: legacy-bounded, not a real v2 payload.
        let epoch_view = read_receipt_epoch(&current).expect("epoch read");
        assert_eq!(epoch_view.standing_ceiling, CeilingLevel::LegacyObserved);
    }

    /// `MigrationReceipt::new` pins the migration identity, both schema ends,
    /// the carry-forward/unknown inventories, and — with no constructor
    /// argument for it — the `LegacyObserved` ceiling. Wire round-trip preserves
    /// all of it.
    #[test]
    fn migration_receipt_new_pins_legacy_observed_ceiling_and_round_trips() {
        assert_eq!(MIGRATION_LAW_1_TO_2, "M_1_to_2");
        let receipt = MigrationReceipt::new("aa".repeat(64), "bb".repeat(64));
        assert_eq!(receipt.migration_law, "M_1_to_2");
        assert_eq!(receipt.from_schema, SCHEMA_V1);
        assert_eq!(receipt.to_schema, SCHEMA_V2);
        assert_eq!(receipt.final_v1_chain_hash_hex, "aa".repeat(64));
        assert_eq!(receipt.first_v2_chain_hash_hex, "bb".repeat(64));
        assert_eq!(
            receipt.carries_forward,
            vec![
                "chain_hash_lineage".to_string(),
                "object_ids".to_string(),
                "instruction_id_sequence".to_string(),
            ]
        );
        assert_eq!(
            receipt.becomes_unknown,
            vec![
                "admission".to_string(),
                "equivalence".to_string(),
                "obligation_count".to_string(),
            ]
        );
        assert_eq!(receipt.resulting_ceiling, CeilingLevel::LegacyObserved);

        // Wire round-trip, byte-equal through serde.
        let wire = serde_json::to_string(&receipt).expect("serialize");
        let parsed: MigrationReceipt = serde_json::from_str(&wire).expect("parse");
        assert_eq!(parsed, receipt);
        assert_eq!(
            serde_json::to_value(&parsed).expect("serialize"),
            serde_json::to_value(&receipt).expect("serialize")
        );
    }
}

/// Receipt fields with escaped literal content (quote, backslash, newline,
/// unicode) round-trip exactly through `record_signed` / `require_signed`.
mod escaped_literal {
    use graphlaw::BackendAuthority;
    use graphlaw::attest::{SigningKey, TrustedKeys, sign_receipt};
    use graphlaw::dialect::Dialect;
    use graphlaw::law::{LawError, LawState, Receipt, ReceiptReason, Step};
    use graphlaw::receipt;

    fn base() -> LawState {
        LawState::parse(
            b"<urn:a:C> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <urn:a:D> .\n\
              <urn:a:x> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:a:C> .\n",
            Dialect::NTriples,
            None,
        )
        .unwrap()
    }

    fn nasty(r: Receipt, s: &str) -> Receipt {
        Receipt {
            authority: BackendAuthority {
                authority: "auth\"q\" \\\\ \nline2\r\nline3",
                revision: "rev\\\"1\\end\u{e9}\u{4e2d}\u{1f600}",
                ..r.authority
            },
            lease_id: Some(format!(
                "lease\\\"{s}\\end\nline2\r\nline3 \"q\" \\\\ \u{e9}\u{4e2d}\u{1f600}"
            )),
            plan_sha512: Some(format!("sha512:{}", "ab".repeat(64))),
            subject_sha512: Some(format!("sha512:{}", "cd".repeat(64))),
            ..r
        }
    }

    #[test]
    fn escaped_literals_round_trip_signed() {
        let (_, r) = base().transition(&Step::EntailRdfs).unwrap();
        let r = nasty(r, "a");
        let key = SigningKey::from_seed([9; 32]);
        let att = sign_receipt(&key, &r);
        let mut trusted = TrustedKeys::new();
        trusted.insert(key.verifying_key());
        let st = receipt::record_signed(&base(), &r, &att).unwrap();
        receipt::require_signed(&st, r.step, &trusted).unwrap();
        receipt::require(&st, r.step).unwrap();
    }

    #[test]
    fn edited_escaped_field_is_refused() {
        let (_, r) = base().transition(&Step::EntailRdfs).unwrap();
        let signed = nasty(r.clone(), "a");
        let key = SigningKey::from_seed([9; 32]);
        let att = sign_receipt(&key, &signed);
        let mut trusted = TrustedKeys::new();
        trusted.insert(key.verifying_key());
        // Recorded with a different escaped field than was signed.
        let tampered = nasty(r, "b");
        let st = receipt::record_signed(&base(), &tampered, &att).unwrap();
        match receipt::require_signed(&st, tampered.step, &trusted) {
            Err(LawError::ReceiptRefused { reason, .. }) => {
                assert_eq!(reason, ReceiptReason::BadSignature)
            }
            other => panic!("expected BadSignature, got {other:?}"),
        }
    }
}
