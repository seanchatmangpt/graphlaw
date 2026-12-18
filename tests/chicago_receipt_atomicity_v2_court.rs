//! Chicago court for `ReceiptStore` atomicity/temp-sweep/tamper refusals and
//! `receipt_fold` v1/v2 SHA-512[..32] golden vectors (ADR-CANONARROW §3.1).
//!
//! Every pinned digest below is `SHA-512[..32]` (first 256 bits) over the exact
//! byte concatenations specified by the folds.

use std::path::PathBuf;
use std::sync::{
    Arc, Barrier,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use graphlaw::attest::receipt_fold::{
    GLAW_RECEIPT_V2, canon_arrow_empty_v1, receipt_v1, receipt_v2,
};
use graphlaw::attest::{SigningKey, TrustedKeys, sign_receipt};
use graphlaw::dialect::Dialect;
use graphlaw::law::{LawState, Receipt, Step};
use graphlaw::receipt_store::{ReceiptStore, StoreError};

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "graphlaw-chicago-receipt-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn sample_receipt() -> Receipt {
    let st = LawState::parse(
        b"<urn:a:C> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <urn:a:D> .\n\
          <urn:a:x> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:a:C> .\n",
        Dialect::NTriples,
        None,
    )
    .unwrap();
    let (_, receipt) = st.transition(&Step::EntailRdfs).unwrap();
    receipt
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn d32(s: &str) -> [u8; 32] {
    assert_eq!(s.len(), 64, "vector literal must be 64 hex chars");
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("valid hex");
    }
    out
}

fn flip_bit(mut d: [u8; 32], idx: usize, mask: u8) -> [u8; 32] {
    d[idx] ^= mask;
    d
}

// --- Pinned SHA-512[..32] vectors (computed independently via hashlib.sha512) ---

const H_QUERY: &str = "f7411044927982c92686e8fc0499ac7efabc7d4b607f82353384e0d64e9f23e1";
const H_PRE: &str = "d8885fb41a804df90ee2761dccdef76c3aee061c5247016283263832a734e0e8";
const H_POST: &str = "7e244af689068705068948d3366e116b3bdeb16658fe82282687078a631da510";
const H_TRIPLES: &str = "af3c10f04a1ddd91675b2b48700c30229f3aac5940cf50dea2fd906068eb06e3";
const H_COLUMNAR: &str = "8053b8b8a16a4dd41578a43e50ebce461419dcf7ee302d033da2b7a1ba1588c1";
const EPOCH: u64 = 7;

const V1_GOLDEN: &str = "72e52ccc06dffddd81657941a42d216527bd33bd09440d1c33366136ac874516";
const V2_GOLDEN: &str = "606729a7831537d3deb2e6748fe2346647863512610739fbf3abca32d603c820";
const EMPTY_GOLDEN: &str = "da4dee21e0ba638571a21e8e06e418628eb9a57b4aca552c343362584103d7ea";

const SETTLED_V1_INPUTS: [(&str, &str); 2] = [
    (
        "7b54b66836c1fbdd13d2441d9e1434dc62ca677fb68f5fe66a464baadecdbd00",
        "fab848c9b657a853ee37c09cbfdd149d0b3807b191dde9b623ccd95281dd1870",
    ),
    (
        "e45bf5817ddf94aa2f7a407071f0eedc6beb98f768b4cd33d1176d44d1563a45",
        "b5b8c725507b5b13158e020d96fe4cfbf6d774e09161e2b599b8f35ae31f16e3",
    ),
];
const SETTLED_V1_GOLDEN: &str = "7cc2ce61c9ce2138ce8a27e1751911f69fe11d24f11760696d9fa074064da715";

fn v1_inputs() -> ([u8; 32], [u8; 32], [u8; 32], [u8; 32]) {
    (d32(H_QUERY), d32(H_PRE), d32(H_POST), d32(H_TRIPLES))
}

// --- ReceiptStore atomicity, temp-sweep, and tamper/conflict courts ---------

#[test]
fn concurrent_put_signed_never_exposes_json_without_sig_and_sweeps_orphans() {
    let dir = scratch("sig");
    let store = Arc::new(ReceiptStore::open(&dir).unwrap());
    let receipt = sample_receipt();
    let key = SigningKey::from_seed([3; 32]);
    let att = sign_receipt(&key, &receipt);
    const N: usize = 16;
    let subject = "subj-1";
    let barrier = Arc::new(Barrier::new(N + 1));
    let done = Arc::new(AtomicBool::new(false));
    let sd = dir.join(subject);

    let mut hs = Vec::new();
    for _ in 0..N {
        let (store, receipt, att, barrier) =
            (store.clone(), receipt.clone(), att.clone(), barrier.clone());
        hs.push(std::thread::spawn(move || {
            barrier.wait();
            for _ in 0..20 {
                store.put_signed(&receipt, subject, &att).unwrap();
            }
        }));
    }
    let watcher = {
        let (done, barrier, sd) = (done.clone(), barrier.clone(), sd.clone());
        std::thread::spawn(move || {
            barrier.wait();
            let mut violations = 0usize;
            while !done.load(Ordering::SeqCst) {
                if let Ok(rd) = std::fs::read_dir(&sd) {
                    for n in rd
                        .filter_map(|e| e.ok())
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                    {
                        if let Some(d) = n.strip_suffix(".json")
                            && !sd.join(format!("{d}.sig")).exists()
                        {
                            violations += 1;
                        }
                    }
                }
            }
            violations
        })
    };
    for h in hs {
        h.join().unwrap();
    }
    done.store(true, Ordering::SeqCst);
    assert_eq!(watcher.join().unwrap(), 0, ".json observed without .sig");

    let mut trusted = TrustedKeys::new();
    trusted.insert(key.verifying_key());
    assert_eq!(store.verify_attested(subject, &trusted).unwrap().len(), 1);
    let leftovers: Vec<_> = std::fs::read_dir(&sd)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(".tmp-"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "temp files left behind: {leftovers:?}"
    );

    // Orphan temp-file sweep removes stale `.tmp-*` entries and leaves receipts intact.
    let orphan = sd.join(".tmp-orphan-json-dead-0");
    std::fs::write(&orphan, b"partial").unwrap();
    assert_eq!(store.sweep_orphans(Duration::ZERO).unwrap(), 1);
    assert!(!orphan.exists());
    assert_eq!(store.verify_attested(subject, &trusted).unwrap().len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn put_signed_refuses_conflicting_attestation_and_bit_flipped_files() {
    let dir = scratch("tamper");
    let store = ReceiptStore::open(&dir).unwrap();
    let receipt = sample_receipt();
    let key1 = SigningKey::from_seed([3; 32]);
    let key2 = SigningKey::from_seed([9; 32]);
    let att1 = sign_receipt(&key1, &receipt);
    let att2 = sign_receipt(&key2, &receipt);
    let subject = "subj-tamper";

    let digest = store.put_signed(&receipt, subject, &att1).unwrap();
    let mut trusted = TrustedKeys::new();
    trusted.insert(key1.verifying_key());
    trusted.insert(key2.verifying_key());

    // Conflicting re-record for the same digest must be refused without overwriting.
    let conflict = store.put_signed(&receipt, subject, &att2);
    assert!(
        matches!(conflict, Err(StoreError::SignatureConflict { .. })),
        "expected SignatureConflict, got {conflict:?}"
    );
    assert_eq!(store.verify_attested(subject, &trusted).unwrap().len(), 1);

    // 1-bit flip in `.json` must fail content-address verification.
    let sd = dir.join(subject);
    let json_path = sd.join(format!("{digest}.json"));
    let orig_json = std::fs::read(&json_path).unwrap();
    let mut bad_json = orig_json.clone();
    bad_json[1] ^= 0x01;
    std::fs::write(&json_path, &bad_json).unwrap();
    let err = store.verify_attested(subject, &trusted);
    assert!(
        matches!(err, Err(StoreError::DigestMismatch { .. })),
        "expected DigestMismatch on 1-bit json flip, got {err:?}"
    );
    std::fs::write(&json_path, &orig_json).unwrap();

    // 1-bit flip in `.sig` must fail attestation verification.
    let sig_path = sd.join(format!("{digest}.sig"));
    let orig_sig = std::fs::read(&sig_path).unwrap();
    let mut bad_sig = orig_sig.clone();
    let idx = bad_sig.len() - 4;
    bad_sig[idx] ^= 0x01;
    std::fs::write(&sig_path, &bad_sig).unwrap();
    let err = store.verify_attested(subject, &trusted);
    assert!(
        matches!(err, Err(StoreError::Attestation { .. })),
        "expected Attestation refusal on 1-bit sig flip, got {err:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// --- receipt_fold v1/v2 SHA-512[..32] golden & tamper courts ----------------

#[test]
fn receipt_v1_fold_pins_settled_and_release_sha512_vectors() {
    let sq = d32(SETTLED_V1_INPUTS[0].0);
    let spre = d32(SETTLED_V1_INPUTS[0].1);
    let spost = d32(SETTLED_V1_INPUTS[1].0);
    let st = d32(SETTLED_V1_INPUTS[1].1);
    assert_eq!(
        hex(&receipt_v1(&sq, &spre, &spost, &st, 7)),
        SETTLED_V1_GOLDEN,
        "receipt_v1 does not reproduce the settled SHA-512[..32] pin"
    );

    let (q, pre, post, t) = v1_inputs();
    let a = receipt_v1(&q, &pre, &post, &t, EPOCH);
    let b = receipt_v1(&q, &pre, &post, &t, EPOCH);
    assert_eq!(a, b, "v1 fold must be deterministic");
    assert_eq!(hex(&a), V1_GOLDEN, "receipt_v1 drifted from V1_GOLDEN");

    // 1-bit flip and epoch mutants must diverge.
    assert_ne!(receipt_v1(&flip_bit(q, 0, 1), &pre, &post, &t, EPOCH), a);
    assert_ne!(
        receipt_v1(&q, &pre, &post, &flip_bit(t, 31, 0x80), EPOCH),
        a
    );
    assert_ne!(receipt_v1(&q, &pre, &post, &t, EPOCH + 1), a);
}

#[test]
fn receipt_v2_domain_separation_and_sha512_golden_vector() {
    assert_eq!(GLAW_RECEIPT_V2.len(), 15);
    assert_eq!(GLAW_RECEIPT_V2, b"GLAW_RECEIPT_V2");

    let (q, pre, post, t) = v1_inputs();
    let col = d32(H_COLUMNAR);
    let v1 = receipt_v1(&q, &pre, &post, &t, EPOCH);
    let v2 = receipt_v2(&q, &pre, &post, &t, &col, EPOCH);
    assert_ne!(v1, v2, "domain separation failed on pinned inputs");
    assert_eq!(hex(&v2), V2_GOLDEN, "receipt_v2 drifted from V2_GOLDEN");

    // 1-bit flip on H_columnar must change v2.
    assert_ne!(
        receipt_v2(&q, &pre, &post, &t, &flip_bit(col, 0, 1), EPOCH),
        v2
    );

    type WitnessSet = (u64, [u8; 32], [u8; 32], [u8; 32], [u8; 32], [u8; 32]);
    let sets: [WitnessSet; 5] = [
        (0, q, pre, post, t, col),
        (u64::MAX, t, post, pre, q, col),
        (42, [7u8; 32], [9u8; 32], [1u8; 32], [3u8; 32], [5u8; 32]),
        (1, [0u8; 32], [0u8; 32], [0u8; 32], [0u8; 32], [0u8; 32]),
        (9, col, t, q, pre, canon_arrow_empty_v1()),
    ];
    for (i, (epoch, q, pre, post, t, c)) in sets.iter().enumerate() {
        let rv1 = receipt_v1(q, pre, post, t, *epoch);
        let rv2 = receipt_v2(q, pre, post, t, c, *epoch);
        assert_ne!(rv1, rv2, "v2 collided with v1 on permutation set {i}");
        assert_ne!(rv2, receipt_v1(q, pre, post, c, *epoch));
    }
}

#[test]
fn canon_arrow_empty_v1_matches_pinned_sha512_digest() {
    let got = canon_arrow_empty_v1();
    assert_eq!(
        hex(&got),
        EMPTY_GOLDEN,
        "CANON_ARROW_EMPTY_V1 drifted from SHA-512(b\"CANON_ARROW_EMPTY_V1\")[..32]"
    );
    assert_eq!(got, canon_arrow_empty_v1());
    assert_ne!(got, [0u8; 32]);

    let (q, pre, post, t) = v1_inputs();
    let v2_empty = receipt_v2(&q, &pre, &post, &t, &got, EPOCH);
    assert_ne!(v2_empty, receipt_v1(&q, &pre, &post, &t, EPOCH));
}
