//! Consolidated Chicago-pure court for the cold-path query ledger (`graphlaw::query_ledger`).
//! Covers persistence, canonical content-addressed format, Drop flush, chain verification,
//! gap markers, saturation, sidecar tamper-evidence (F1-F8), and crash recovery/quarantine.
//! Every test operates on real files in a real temp directory — no mocks, no sleeps.

use graphlaw::query_ledger::{
    Aggregate, BatchAgg, Descriptor, GENESIS, LedgerError, QueryLedger, content_digest, fold_batch,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("chicago-ql-court-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn desc(epoch: u64, rows: u32, ts: u64) -> Descriptor {
    Descriptor {
        h_query: [9u8; 32],
        rows_emitted: rows,
        flags: 0,
        ts_unix_ms: ts,
        epoch,
    }
}

fn names(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    v.sort();
    v
}

fn digests_of(d: &Path) -> Vec<String> {
    names(d)
        .into_iter()
        .filter_map(|n| {
            n.strip_suffix(".json")
                .filter(|s| s.len() == 64)
                .map(str::to_string)
        })
        .collect()
}

fn write_batch_file(dir: &Path, body: &str) -> String {
    let digest = content_digest(body.as_bytes());
    std::fs::write(dir.join(format!("{digest}.json")), body).unwrap();
    digest
}

fn three_batch_chain(name: &str) -> (Tmp, Vec<String>) {
    let tmp = Tmp::new(name);
    let mut parent = GENESIS.to_string();
    let mut digests = Vec::new();
    for i in 0..3u64 {
        let body = format!(
            "{{\"parent\":\"{parent}\",\"first_seq\":{},\"count\":2,\"records\":[{{\"h_query\":\"{}\",\"rows_emitted\":10,\"flags\":0,\"ts_unix_ms\":1000,\"epoch\":1}},{{\"h_query\":\"{}\",\"rows_emitted\":20,\"flags\":0,\"ts_unix_ms\":2000,\"epoch\":2}}]}}",
            i * 2,
            "aa".repeat(32),
            "bb".repeat(32),
        );
        let digest = write_batch_file(tmp.path(), &body);
        std::fs::write(
            tmp.path().join(format!("{digest}.agg")),
            format!("{{\"batch\":\"{digest}\",\"rows_emitted_sum\":{{\"1\":10,\"2\":20}},\"saturated\":false}}"),
        )
        .unwrap();
        parent = digest.clone();
        digests.push(digest);
    }
    std::fs::write(
        tmp.path().join("chain.json"),
        format!(
            "{{\"head\":\"{}\",\"tail\":\"{}\",\"batches\":3,\"next_seq\":6}}",
            digests[2], digests[0]
        ),
    )
    .unwrap();
    (tmp, digests)
}

fn encode_agg(a: &BatchAgg) -> String {
    let entries: Vec<String> = a
        .rows_emitted_sum
        .iter()
        .map(|(e, v)| format!("\"{e}\":{v}"))
        .collect();
    format!(
        "{{\"batch\":\"{}\",\"rows_emitted_sum\":{{{}}},\"saturated\":{}}}",
        a.batch,
        entries.join(","),
        a.saturated
    )
}

fn parse_records(body: &[u8]) -> Vec<Descriptor> {
    std::str::from_utf8(body)
        .unwrap()
        .split("{\"h_query\":\"")
        .skip(1)
        .map(|r| {
            let nums: Vec<u64> = r
                .split("\":")
                .skip(1)
                .filter_map(|p| p.split([',', '}']).next().unwrap().parse().ok())
                .collect();
            let mut h_query = [0u8; 32];
            for (i, b) in h_query.iter_mut().enumerate() {
                *b = u8::from_str_radix(&r[i * 2..i * 2 + 2], 16).unwrap();
            }
            Descriptor {
                h_query,
                rows_emitted: nums[0] as u32,
                flags: nums[1] as u8,
                ts_unix_ms: nums[2],
                epoch: nums[3],
            }
        })
        .collect()
}

/// F7 + format: canonical content-addressed batch files, genesis parent, Drop flush,
/// exact period/full aggregation, .agg sidecar matches re-fold, and tail tamper triggers AggMismatch.
#[test]
fn persistence_format_drop_flush_and_spot_refold() {
    let d = Tmp::new("format-refold");
    {
        let mut ledger = QueryLedger::open(d.path()).unwrap();
        ledger
            .record_batch(&[desc(1, 10, 1_000), desc(2, 20, 2_000)])
            .unwrap();
        ledger.push(desc(1, 5, 3_000)).unwrap();
        assert_eq!(ledger.chain_state().batches, 1);
    } // Drop flushes buffered descriptor
    let ledger = QueryLedger::open(d.path()).unwrap();
    let st = ledger.verify().unwrap();
    assert_eq!((st.batches, st.next_seq), (2, 3));
    assert_eq!(st.aggs.len(), 2);

    for digest in digests_of(d.path()) {
        let bytes = std::fs::read(d.path().join(format!("{digest}.json"))).unwrap();
        assert_eq!(content_digest(&bytes), digest);
        let text = std::str::from_utf8(&bytes).unwrap();
        assert!(
            !text.contains(' '),
            "canonical JSON must contain no whitespace"
        );
        if text.contains(&format!("\"parent\":\"{GENESIS}\"")) {
            assert!(text.contains("\"first_seq\":0"));
        }
        let agg_bytes = std::fs::read(d.path().join(format!("{digest}.agg"))).unwrap();
        assert_eq!(Some(&content_digest(&agg_bytes)), st.aggs.get(&digest));
        let refold = fold_batch(&digest, &parse_records(&bytes));
        assert_eq!(
            std::str::from_utf8(&agg_bytes).unwrap().trim(),
            encode_agg(&refold)
        );
    }

    let mut want = BTreeMap::new();
    want.insert(1, 10);
    want.insert(2, 20);
    assert_eq!(
        ledger.aggregate(0, 2_500).unwrap(),
        Aggregate {
            rows_emitted_sum: want,
            saturated: false,
            complete: true,
            batches: 1
        }
    );
    let full = ledger.aggregate(0, u64::MAX).unwrap();
    assert_eq!(
        (
            full.rows_emitted_sum[&1],
            full.rows_emitted_sum[&2],
            full.batches,
            full.complete
        ),
        (15, 20, 2, true)
    );

    // Negative mutant: tamper tail sidecar -> spot-re-fold refuses with AggMismatch.
    let tail = st.tail;
    std::fs::write(
        d.path().join(format!("{tail}.agg")),
        format!("{{\"batch\":\"{tail}\",\"rows_emitted_sum\":{{\"1\":999}},\"saturated\":false}}"),
    )
    .unwrap();
    match ledger.aggregate(0, u64::MAX).unwrap_err() {
        LedgerError::AggMismatch { batch } => assert_eq!(batch, tail),
        other => panic!("expected AggMismatch, got {other:?}"),
    }
}

/// F1 + F8: byte flip in batch JSON and tamper in head .agg sidecar are both refused as DigestMismatch.
#[test]
fn tampered_batch_and_head_agg_sidecar_refused() {
    // F1: flipped byte in middle batch breaks content address.
    let (d1, digests) = three_batch_chain("f1");
    let l1 = QueryLedger::open(d1.path()).unwrap();
    let p = d1.path().join(format!("{}.json", digests[1]));
    let mut bytes = std::fs::read(&p).unwrap();
    let idx = bytes.iter().position(|b| *b == b'1').unwrap();
    bytes[idx] = b'2';
    std::fs::write(&p, &bytes).unwrap();
    match l1.verify().unwrap_err() {
        LedgerError::DigestMismatch {
            expected, actual, ..
        } => {
            assert_eq!(expected, digests[1]);
            assert_ne!(actual, expected);
            assert_eq!(actual.len(), 64);
        }
        other => panic!("expected DigestMismatch, got {other:?}"),
    }

    // F8: tampered newest (head) sidecar is caught by chain index on verify() and open().
    let d2 = Tmp::new("f8");
    {
        let mut l2 = QueryLedger::open(d2.path()).unwrap();
        l2.record_batch(&[desc(1, 10, 1_000), desc(2, 20, 2_000)])
            .unwrap();
        l2.record_batch(&[desc(1, 5, 3_000), desc(1, 5, 4_000)])
            .unwrap();
    }
    let l2 = QueryLedger::open(d2.path()).unwrap();
    let st = l2.verify().unwrap();
    let head = st.head;
    let agg_path = d2.path().join(format!("{head}.agg"));
    let mut agg_bytes = std::fs::read(&agg_path).unwrap();
    let idx = agg_bytes.iter().position(|b| *b == b'1').unwrap();
    agg_bytes[idx] = b'9';
    std::fs::write(&agg_path, &agg_bytes).unwrap();
    match l2.verify().unwrap_err() {
        LedgerError::DigestMismatch {
            file,
            expected,
            actual,
            ..
        } => {
            assert_eq!(file, format!("{head}.agg"));
            assert_eq!(Some(&expected), st.aggs.get(&head));
            assert_ne!(actual, expected);
        }
        other => panic!("expected DigestMismatch, got {other:?}"),
    }
    assert_eq!(l2.aggregate(0, u64::MAX).unwrap().batches, 2); // spot-re-fold covers tail only
    match QueryLedger::open(d2.path()) {
        Err(LedgerError::DigestMismatch { file, .. }) => assert_eq!(file, format!("{head}.agg")),
        Err(other) => panic!("expected DigestMismatch on open, got {other:?}"),
        Ok(_) => panic!("expected DigestMismatch on open, got Ok"),
    }
}

/// F2 + F3 + F4: deleted middle batch, forked chain, and double genesis are all refused.
#[test]
fn chain_topology_mutants_missing_fork_and_double_genesis() {
    // F2: missing middle batch -> BrokenChain + incomplete aggregate.
    let (d2, dig2) = three_batch_chain("f2");
    let l2 = QueryLedger::open(d2.path()).unwrap();
    std::fs::remove_file(d2.path().join(format!("{}.json", dig2[1]))).unwrap();
    std::fs::remove_file(d2.path().join(format!("{}.agg", dig2[1]))).unwrap();
    match l2.verify().unwrap_err() {
        LedgerError::BrokenChain { detail } => assert!(detail.contains(&dig2[2])),
        other => panic!("expected BrokenChain, got {other:?}"),
    }
    let agg = l2.aggregate(0, u64::MAX).unwrap();
    assert!(!agg.complete && agg.batches == 2);

    // F3: two batches claiming one parent -> Fork.
    let (d3, dig3) = three_batch_chain("f3");
    let l3 = QueryLedger::open(d3.path()).unwrap();
    write_batch_file(
        d3.path(),
        &format!(
            "{{\"parent\":\"{}\",\"first_seq\":99,\"count\":1,\"records\":[{{\"h_query\":\"{}\",\"rows_emitted\":1,\"flags\":0,\"ts_unix_ms\":1,\"epoch\":9}}]}}",
            dig3[1],
            "cc".repeat(32)
        ),
    );
    match l3.verify().unwrap_err() {
        LedgerError::Fork { parent } => assert_eq!(parent, dig3[1]),
        other => panic!("expected Fork, got {other:?}"),
    }

    // F4: second genesis batch -> DoubleGenesis.
    let (d4, _) = three_batch_chain("f4");
    let l4 = QueryLedger::open(d4.path()).unwrap();
    write_batch_file(
        d4.path(),
        &format!("{{\"parent\":\"{GENESIS}\",\"first_seq\":100,\"count\":0,\"records\":[]}}"),
    );
    match l4.verify().unwrap_err() {
        LedgerError::DoubleGenesis { digest } => {
            assert_ne!(digest, GENESIS);
            assert!(d4.path().join(format!("{digest}.json")).exists());
        }
        other => panic!("expected DoubleGenesis, got {other:?}"),
    }
}

/// F5 + F6: producer ahead persists exact gap marker (idempotent reopen), and u64::MAX saturates.
#[test]
fn gap_markers_and_overflow_saturation() {
    let d = Tmp::new("f5");
    {
        let mut ledger = QueryLedger::open(d.path()).unwrap();
        let batch: Vec<Descriptor> = (0..5).map(|i| desc(1, 7, 1_000 + i)).collect();
        ledger.record_batch(&batch).unwrap();
        assert_eq!(ledger.chain_state().next_seq, 5);
    }
    let ledger = QueryLedger::open_with_producer(d.path(), 8).unwrap();
    assert_eq!(ledger.gaps().unwrap(), vec![(5, 7)]);
    assert!(!ledger.aggregate(0, u64::MAX).unwrap().complete);
    assert_eq!(
        QueryLedger::open_with_producer(d.path(), 8)
            .unwrap()
            .gaps()
            .unwrap()
            .len(),
        1
    );

    let (d6, digests) = three_batch_chain("f6");
    let l6 = QueryLedger::open(d6.path()).unwrap();
    std::fs::write(
        d6.path().join(format!("{}.agg", digests[2])),
        format!(
            "{{\"batch\":\"{}\",\"rows_emitted_sum\":{{\"1\":{}}},\"saturated\":true}}",
            digests[2],
            u64::MAX
        ),
    )
    .unwrap();
    let agg = l6.aggregate(0, u64::MAX).unwrap();
    assert!(agg.saturated);
    assert_eq!(agg.rows_emitted_sum[&1], u64::MAX);
}

/// Crash recovery: orphan batch files before chain.json commit are quarantined (never deleted),
/// recovered ledger accepts new batches, genesis crash recovers, and stray chain.tmp is harmless.
#[test]
fn crash_recovery_quarantine_and_continuation() {
    // Crash after batch-2 files, chain.json still at batch 1.
    let d = Tmp::new("crash-recover");
    let (chain1, head1) = {
        let mut l = QueryLedger::open(d.path()).unwrap();
        l.record_batch(&[desc(1, 7, 100), desc(1, 7, 101)]).unwrap();
        let c1 = std::fs::read(d.path().join("chain.json")).unwrap();
        let h1 = l.chain_state().head;
        l.record_batch(&[desc(2, 7, 200)]).unwrap();
        (c1, h1)
    };
    std::fs::write(d.path().join("chain.json"), chain1).unwrap();
    let before = names(d.path());

    {
        let mut l = QueryLedger::open(d.path()).expect("reopen must not brick");
        let st = l.chain_state();
        assert_eq!((st.head, st.batches, st.next_seq), (head1, 1, 2));
        l.verify().expect("verifies after recovery");
        let q = names(&d.path().join("quarantine"));
        assert_eq!(q.len(), 2, "orphan .json and .agg quarantined: {q:?}");
        let after = names(d.path());
        for n in before {
            assert!(after.contains(&n) || q.contains(&n), "{n} was deleted");
        }
        l.record_batch(&[desc(3, 7, 300)]).unwrap();
    }
    let st = QueryLedger::open(d.path()).unwrap().verify().unwrap();
    assert_eq!((st.batches, st.next_seq), (2, 3));

    // Crash on first flush without chain.json.
    let d_first = Tmp::new("crash-first");
    {
        let mut l = QueryLedger::open(d_first.path()).unwrap();
        l.record_batch(&[desc(1, 7, 1)]).unwrap();
    }
    std::fs::remove_file(d_first.path().join("chain.json")).unwrap();
    let l_first = QueryLedger::open(d_first.path()).expect("genesis crash recovers");
    assert_eq!(l_first.chain_state().batches, 0);
    assert_eq!(names(&d_first.path().join("quarantine")).len(), 2);

    // Clean ledger with stray chain.tmp: no quarantine created.
    let d_clean = Tmp::new("crash-clean");
    {
        let mut l = QueryLedger::open(d_clean.path()).unwrap();
        l.record_batch(&[desc(1, 7, 1)]).unwrap();
    }
    std::fs::write(d_clean.path().join("chain.tmp"), b"torn").unwrap();
    QueryLedger::open(d_clean.path()).unwrap().verify().unwrap();
    assert!(!d_clean.path().join("quarantine").exists());
}
