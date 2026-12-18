//! W161 hostile-input court: forged ledger bytes and over-deep RDF-star terms
//! must yield typed errors, never hangs, huge allocations, or panics.

use graphlaw::hooks::{canonical_term, firing_marker, try_canonical_term};
use graphlaw::query_ledger::{Descriptor, GENESIS, LedgerError, QueryLedger};
use purrdf::TermValue;
use std::path::PathBuf;

fn fresh_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("w161-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Write `body` as a digest-named batch file (so the digest check passes and
/// the parser is reached) and try to open the ledger over it. Returns the
/// typed error (if any) and the digest naming the file.
fn open_over(tag: &str, body: &[u8]) -> (Result<(), LedgerError>, String) {
    let dir = fresh_dir(tag);
    let digest = graphlaw::canon::sha512_hex32(body);
    std::fs::write(dir.join(format!("{digest}.json")), body).unwrap();
    let r = QueryLedger::open(&dir).map(drop);
    let _ = std::fs::remove_dir_all(&dir);
    (r, digest)
}

/// Assert the refusal is `Malformed` for exactly the batch file `<digest>.json`.
fn assert_malformed_batch(r: Result<(), LedgerError>, digest: &str, what: &str) {
    match r {
        Err(LedgerError::Malformed { file }) => {
            assert_eq!(file, format!("{digest}.json"), "{what}: wrong file");
        }
        other => panic!("{what}: expected Malformed, got {other:?}"),
    }
}

/// One canonical record with caller-chosen numeric fields.
fn record(rows: &str, flags: &str) -> String {
    format!(
        "{{\"h_query\":\"{}\",\"rows_emitted\":{rows},\"flags\":{flags},\"ts_unix_ms\":1,\"epoch\":0}}",
        "ab".repeat(32)
    )
}

fn batch_body(count: &str, rec: &str) -> String {
    format!("{{\"parent\":\"{GENESIS}\",\"first_seq\":0,\"count\":{count},\"records\":[{rec}]}}")
}

#[test]
fn unterminated_parent_quote_is_typed_error() {
    for (tag, body) in [
        ("noquote", &b"{\"parent\":\""[..]),
        ("noquote2", &b"{\"parent\":\"abcdef"[..]),
    ] {
        let (r, digest) = open_over(tag, body);
        assert_malformed_batch(r, &digest, tag);
    }
}

#[test]
fn forged_counts_are_refused_without_allocation() {
    let rec = record("1", "0");
    // Positive control: the identical body with the honest count parses
    // (open succeeds), so in the forged cases ONLY the count can refuse.
    let (ok, _) = open_over("count-control", batch_body("1", &rec).as_bytes());
    assert_eq!(
        ok.map_err(|e| format!("{e:?}")),
        Ok(()),
        "control: honest count must open"
    );
    // 2 exceeds what the remaining bytes can hold; the others exceed u32 or
    // the buffer by orders of magnitude.
    for count in ["2", "4294967295", "4294967296", "18446744073709551615"] {
        let body = batch_body(count, &rec);
        let (r, digest) = open_over(&format!("count{count}"), body.as_bytes());
        assert_malformed_batch(r, &digest, &format!("count {count}"));
    }
}

#[test]
fn overflowing_record_fields_are_malformed_not_wrapped() {
    let control = batch_body("1", &record("4294967295", "255"));
    let (ok, _) = open_over("fields-control", control.as_bytes());
    assert_eq!(
        ok.map_err(|e| format!("{e:?}")),
        Ok(()),
        "control: max in-range fields open"
    );
    for (tag, rec) in [
        ("rows-wrap", record("4294967296", "0")),
        ("rows-huge", record("18446744073709551615", "0")),
        ("flags-wrap", record("1", "256")),
        ("flags-huge", record("1", "18446744073709551615")),
    ] {
        let body = batch_body("1", &rec);
        let (r, digest) = open_over(tag, body.as_bytes());
        assert_malformed_batch(r, &digest, tag);
    }
}

fn desc(rows: u32, epoch: u64) -> Descriptor {
    Descriptor {
        h_query: [7u8; 32],
        rows_emitted: rows,
        flags: 1,
        ts_unix_ms: 100,
        epoch,
    }
}

#[test]
fn valid_batch_opens_and_chain_verifies() {
    let dir = fresh_dir("valid");
    {
        let mut l = QueryLedger::open(&dir).expect("fresh open");
        l.record_batch(&[desc(5, 1), desc(6, 1)]).expect("record");
    }
    let l = QueryLedger::open(&dir).expect("reopen over a valid batch");
    let st = l.verify().expect("verify");
    assert_eq!(st.batches, 1);
    assert_eq!(st.next_seq, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unterminated_agg_batch_quote_does_not_hang() {
    let dir = fresh_dir("agg");
    let mut l = QueryLedger::open(&dir).expect("open");
    l.record_batch(&[desc(5, 1)]).expect("record");
    let head = l.chain_state().head;
    // Positive control: the genuine sidecar aggregates.
    let agg = l.aggregate(0, 1_000).expect("control aggregate");
    assert_eq!(agg.rows_emitted_sum.get(&1), Some(&5));
    assert_eq!(agg.batches, 1);
    // Corrupt the sidecar so parse_agg (reached via aggregate's fold) sees an
    // unterminated `"batch"` quote; it must return the typed error, not spin.
    let agg_path = dir.join(format!("{head}.agg"));
    for body in [&b"{\"batch\":\""[..], &b"{\"batch\":\"abcdef"[..]] {
        std::fs::write(&agg_path, body).unwrap();
        match l.aggregate(0, 1_000) {
            Err(LedgerError::Malformed { file }) => assert_eq!(file, format!("{head}.agg")),
            other => panic!("expected Malformed for {head}.agg, got {other:?}"),
        }
    }
    drop(l);
    let _ = std::fs::remove_dir_all(&dir);
}

fn nested_from(leaf: &str, depth: usize) -> TermValue {
    let mut t = TermValue::Iri(leaf.into());
    for _ in 0..depth {
        t = TermValue::Triple {
            s: Box::new(t).into(),
            p: Box::new(TermValue::Iri("http://example.org/p".into())).into(),
            o: Box::new(TermValue::Iri("http://example.org/o".into())).into(),
        };
    }
    t
}

fn nested(depth: usize) -> TermValue {
    nested_from("http://example.org/x", depth)
}

#[test]
fn deep_rdf_star_term_is_typed_error() {
    // Boundary: exactly 128 nested triples admit, 129 refuse.
    let at_128 = try_canonical_term(&nested(128));
    let at_129 = try_canonical_term(&nested(129));
    let at_200 = try_canonical_term(&nested(200));
    let at_100 = try_canonical_term(&nested(100));
    let at_128 = at_128.expect("128 nested triples must admit");
    assert!(at_128.contains("http://example.org/x"), "{at_128}");
    assert!(at_129.is_err(), "129 nested triples must refuse");
    assert!(at_200.is_err(), "200 nested triples must refuse");
    let at_100 = at_100.expect("100 nested triples must admit");
    assert!(at_100.contains("http://example.org/x"), "{at_100}");
    // The infallible wrapper terminates and agrees with the typed path when shallow.
    assert_eq!(
        canonical_term(&nested(3)),
        try_canonical_term(&nested(3)).unwrap()
    );
    assert_eq!(canonical_term(&nested(128)), at_128);
}

#[test]
fn over_depth_markers_do_not_collide() {
    let a = canonical_term(&nested_from("http://example.org/a", 200));
    let b = canonical_term(&nested_from("http://example.org/b", 200));
    let a_deeper = canonical_term(&nested_from("http://example.org/a", 201));
    assert!(a.starts_with("!DEPTH"), "{a}");
    assert!(!a.starts_with('T'), "partial buffer must not leak: {a}");
    assert_ne!(a, b, "distinct leaves");
    assert_ne!(a, a_deeper, "distinct depths");
    assert_eq!(
        a,
        canonical_term(&nested_from("http://example.org/a", 200)),
        "deterministic"
    );
    // Distinct over-deep bound terms give distinct firing markers.
    let m = |leaf: &str| firing_marker("urn:h", &[("x".to_string(), nested_from(leaf, 200))]);
    assert_ne!(m("http://example.org/a"), m("http://example.org/b"));
    assert_eq!(m("http://example.org/a"), m("http://example.org/a"));
}
