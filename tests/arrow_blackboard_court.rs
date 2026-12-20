//! Chicago outer-boundary court for the Arrow Blackboard (`graphlaw::blackboard`)
//! and CanonArrow egress framing (`graphlaw::egress::arrow::ArrowEgressHeader`).

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use graphlaw::blackboard::{
    BlackboardArena, BlackboardError, BlackboardSlab, ColumnData, ValidityBitmap,
    list_slabs_in_dir, load_slab_from_path, publish_slab_to_dir,
};
use graphlaw::canon::sha512_32;
use graphlaw::egress::arrow::{ArrowEgressHeader, ArrowEgressHeaderError};

static TEMP_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let seq = TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "graphlaw-arrow-bb-court-{label}-{}-{seq}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn sample_slab(epoch: u64, seq: u64) -> BlackboardSlab {
    // 10 rows exercises multi-byte LSB validity bitmaps with unused trailing bits.
    let mut validity = ValidityBitmap::new(10);
    validity.set(0, false).expect("mark row 0 null");
    validity.set(4, false).expect("mark row 4 null");
    validity.set(9, false).expect("mark row 9 null");

    let u64_vals = (0u64..10).map(|i| 1000 + i * 7).collect();
    let i64_vals = (-5i64..5).map(|i| i * 11).collect();

    let mut offsets = Vec::with_capacity(11);
    let mut data = Vec::new();
    offsets.push(0u32);
    for i in 0..10 {
        if i == 4 {
            // Empty slice for a null row.
        } else {
            data.extend_from_slice(format!("row-{i}").as_bytes());
        }
        offsets.push(u32::try_from(data.len()).expect("data len fits u32"));
    }

    BlackboardSlab {
        epoch,
        seq,
        name: format!("court-slab-{epoch}-{seq}"),
        row_count: 10,
        validity,
        columns: vec![
            ("ids".to_string(), ColumnData::U64(u64_vals)),
            ("deltas".to_string(), ColumnData::I64(i64_vals)),
            ("labels".to_string(), ColumnData::Bytes { offsets, data }),
        ],
    }
}

fn dense_slab(epoch: u64, seq: u64) -> BlackboardSlab {
    let validity = ValidityBitmap::new(2);
    BlackboardSlab {
        epoch,
        seq,
        name: "dense".to_string(),
        row_count: 2,
        validity,
        columns: vec![
            ("k".to_string(), ColumnData::U64(vec![1, 2])),
            ("v".to_string(), ColumnData::I64(vec![-1, 1])),
            (
                "s".to_string(),
                ColumnData::Bytes {
                    offsets: vec![0, 1, 3],
                    data: b"abc".to_vec(),
                },
            ),
        ],
    }
}

#[test]
fn slab_with_all_column_types_and_validity_round_trips_through_frame() {
    let slab = sample_slab(3, 17);
    let triples_digest = [0xA5u8; 32];
    let payload = slab.encode_payload();
    let expected_columnar_digest = sha512_32(&payload);

    let frame = slab.seal_frame(triples_digest).expect("seal_frame");
    assert_eq!(
        frame.len(),
        ArrowEgressHeader::SIZE + payload.len() + ArrowEgressHeader::TRAILING_PAD
    );
    assert!(
        frame[frame.len() - ArrowEgressHeader::TRAILING_PAD..]
            .iter()
            .all(|&b| b == 0)
    );

    let (header, opened) = BlackboardSlab::open_frame(&frame).expect("open_frame");
    assert_eq!(opened, slab);
    assert_eq!(header.magic, ArrowEgressHeader::MAGIC);
    assert_eq!(header.schema_version, ArrowEgressHeader::SCHEMA_VERSION);
    assert_eq!(header.flags, ArrowEgressHeader::FLAG_HAS_NULLS);
    assert_eq!(header.batch_count, 1);
    assert_eq!(header.payload_offset, ArrowEgressHeader::PAYLOAD_OFFSET);
    assert_eq!(header.payload_byte_len, payload.len() as u64);
    assert_eq!(header.total_byte_len, frame.len() as u64);
    assert_eq!(header.triples_digest, triples_digest);
    assert_eq!(header.columnar_digest, expected_columnar_digest);
    assert_eq!(header.reserved, [0u8; 24]);

    // Cross-check ArrowEgressHeader::frame_bytes / unframe_and_verify directly.
    let direct_frame = header.frame_bytes(&payload).expect("direct frame_bytes");
    assert_eq!(direct_frame, frame);
    let (direct_header, direct_payload) =
        ArrowEgressHeader::unframe_and_verify(&direct_frame).expect("direct unframe_and_verify");
    assert_eq!(direct_header, header);
    assert_eq!(direct_payload, payload.as_slice());

    // All-valid slab clears FLAG_HAS_NULLS.
    let dense = dense_slab(4, 0);
    let dense_frame = dense.seal_frame([0x12u8; 32]).expect("seal dense");
    let (dense_hdr, dense_opened) = BlackboardSlab::open_frame(&dense_frame).expect("open dense");
    assert_eq!(dense_opened, dense);
    assert_eq!(dense_hdr.flags, 0);
}

#[test]
fn one_bit_flips_in_magic_reserved_payload_and_pad_fail_closed() {
    let slab = sample_slab(1, 0);
    let frame = slab.seal_frame([0x7Eu8; 32]).expect("seal_frame");
    let payload_start = ArrowEgressHeader::SIZE;
    let payload_end = frame.len() - ArrowEgressHeader::TRAILING_PAD;

    // 1-bit flip in every byte of header magic (0..8).
    for idx in 0..8 {
        let mut tampered = frame.clone();
        tampered[idx] ^= 0x01;
        assert_eq!(
            ArrowEgressHeader::unframe_and_verify(&tampered),
            Err(ArrowEgressHeaderError::BadMagic),
            "magic flip at byte {idx} must fail"
        );
        assert_eq!(
            BlackboardSlab::open_frame(&tampered),
            Err(BlackboardError::Header(ArrowEgressHeaderError::BadMagic)),
            "open_frame magic flip at byte {idx} must fail"
        );
    }

    // 1-bit flip in every byte of reserved region (100..128).
    for idx in 100..ArrowEgressHeader::SIZE {
        let mut tampered = frame.clone();
        tampered[idx] ^= 0x01;
        assert_eq!(
            ArrowEgressHeader::unframe_and_verify(&tampered),
            Err(ArrowEgressHeaderError::ReservedNotZero),
            "reserved flip at byte {idx} must fail"
        );
        assert_eq!(
            BlackboardSlab::open_frame(&tampered),
            Err(BlackboardError::Header(
                ArrowEgressHeaderError::ReservedNotZero
            )),
            "open_frame reserved flip at byte {idx} must fail"
        );
    }

    // 1-bit flip in payload (start, middle, end).
    for idx in [
        payload_start,
        (payload_start + payload_end) / 2,
        payload_end - 1,
    ] {
        let mut tampered = frame.clone();
        tampered[idx] ^= 0x01;
        assert_eq!(
            ArrowEgressHeader::unframe_and_verify(&tampered),
            Err(ArrowEgressHeaderError::DigestMismatch),
            "payload flip at byte {idx} must fail"
        );
        assert_eq!(
            BlackboardSlab::open_frame(&tampered),
            Err(BlackboardError::Header(
                ArrowEgressHeaderError::DigestMismatch
            )),
            "open_frame payload flip at byte {idx} must fail"
        );
    }

    // 1-bit flip in every byte of trailing 64B pad.
    for idx in payload_end..frame.len() {
        let mut tampered = frame.clone();
        tampered[idx] ^= 0x01;
        assert_eq!(
            ArrowEgressHeader::unframe_and_verify(&tampered),
            Err(ArrowEgressHeaderError::TrailingPadNotZero),
            "trailing pad flip at byte {idx} must fail"
        );
        assert_eq!(
            BlackboardSlab::open_frame(&tampered),
            Err(BlackboardError::Header(
                ArrowEgressHeaderError::TrailingPadNotZero
            )),
            "open_frame trailing pad flip at byte {idx} must fail"
        );
    }
}

#[test]
fn truncated_frames_and_invalid_validity_bitmaps_fail_closed() {
    let slab = sample_slab(2, 1);
    let frame = slab.seal_frame([0x33u8; 32]).expect("seal_frame");

    assert_eq!(
        ArrowEgressHeader::unframe_and_verify(&frame[..ArrowEgressHeader::SIZE]),
        Err(ArrowEgressHeaderError::BadLength)
    );
    assert!(matches!(
        BlackboardSlab::open_frame(&frame[..frame.len() - 1]),
        Err(BlackboardError::Header(
            ArrowEgressHeaderError::BadTotalLen { .. }
        ))
    ));

    // Validity bitmap trailing padding bits must be zero.
    let mut bm = ValidityBitmap::new(10);
    assert_eq!(bm.null_count(), 0);
    bm.set(9, false).expect("set bit 9");
    assert_eq!(bm.get(9), Some(false));
    assert_eq!(bm.set(10, true), Err(BlackboardError::OutOfBounds));
    assert_eq!(bm.get(10), None);
    let mut dirty = bm.as_bytes().to_vec();
    dirty[1] |= 0b0000_0100;
    assert!(matches!(
        ValidityBitmap::from_bytes(&dirty, 10),
        Err(BlackboardError::CorruptSlab(_))
    ));
}

#[test]
fn arena_enforces_monotonic_epoch_seq_and_bounded_capacity() {
    let mut zero = BlackboardArena::new(0);
    assert_eq!(zero.max_slots(), 0);
    assert_eq!(
        zero.publish_slab(sample_slab(1, 0)),
        Err(BlackboardError::CapacityExceeded)
    );

    let mut arena = BlackboardArena::new(3);
    assert_eq!(arena.max_slots(), 3);
    assert!(arena.is_empty());
    assert!(arena.latest().is_none());

    arena
        .publish_slab(sample_slab(1, 1))
        .expect("publish (1,1)");
    arena
        .publish_slab(sample_slab(1, 2))
        .expect("publish (1,2)");
    arena
        .publish_slab(sample_slab(2, 0))
        .expect("publish (2,0)");
    assert_eq!(arena.len(), 3);

    // Equal (epoch, seq), lower seq in same epoch, and lower epoch all regress.
    assert_eq!(
        arena.publish_slab(sample_slab(2, 0)),
        Err(BlackboardError::EpochRegression)
    );
    assert_eq!(
        arena.publish_slab(sample_slab(1, 99)),
        Err(BlackboardError::EpochRegression)
    );
    assert_eq!(
        arena.publish_slab(sample_slab(0, u64::MAX)),
        Err(BlackboardError::EpochRegression)
    );

    // Advancing evicts oldest slot (1, 1) and keeps latest 3.
    arena
        .publish_slab(sample_slab(2, 5))
        .expect("publish (2,5)");
    assert_eq!(arena.len(), 3);
    assert!(arena.get_by_epoch_seq(1, 1).is_none());
    assert!(arena.get_by_epoch_seq(1, 2).is_some());
    assert!(arena.get_by_epoch_seq(2, 0).is_some());
    assert!(arena.get_by_epoch_seq(2, 5).is_some());
    assert_eq!(arena.latest().map(|s| (s.epoch, s.seq)), Some((2, 5)));

    // Invalid slab (mismatched Bytes offsets) is refused.
    let bad_slab = BlackboardSlab {
        epoch: 3,
        seq: 0,
        name: "bad".to_string(),
        row_count: 2,
        validity: ValidityBitmap::new(2),
        columns: vec![(
            "bytes".to_string(),
            ColumnData::Bytes {
                offsets: vec![0, 3, 2],
                data: b"abc".to_vec(),
            },
        )],
    };
    assert_eq!(
        arena.publish_slab(bad_slab),
        Err(BlackboardError::InvalidColumn)
    );
}

#[test]
fn filesystem_exchange_round_trips_and_refuses_corrupt_slabs() {
    let dir = TempDirGuard::new("fs-exchange");
    let digest_a = [0x11u8; 32];
    let digest_b = [0x22u8; 32];
    let digest_c = [0x33u8; 32];

    let s_a = sample_slab(1, 2);
    let s_b = sample_slab(1, 5);
    let s_c = dense_slab(2, 0);

    // Publish out of order to verify list_slabs_in_dir sorts by (epoch, seq).
    let p_c = publish_slab_to_dir(&dir.path, &s_c, digest_c).expect("publish s_c");
    let p_b = publish_slab_to_dir(&dir.path, &s_b, digest_b).expect("publish s_b");
    let p_a = publish_slab_to_dir(&dir.path, &s_a, digest_a).expect("publish s_a");

    // Non-slab files in the same directory must be ignored.
    fs::write(dir.path.join("notes.txt"), b"ignore me").expect("write stray file");

    let listed = list_slabs_in_dir(&dir.path).expect("list_slabs_in_dir");
    assert_eq!(listed, vec![p_a.clone(), p_b.clone(), p_c.clone()]);

    for (path, expected_slab, expected_digest) in [
        (&p_a, &s_a, digest_a),
        (&p_b, &s_b, digest_b),
        (&p_c, &s_c, digest_c),
    ] {
        let (hdr, loaded) = load_slab_from_path(path).expect("load_slab_from_path");
        assert_eq!(loaded, *expected_slab);
        assert_eq!(hdr.triples_digest, expected_digest);
        assert_eq!(
            hdr.columnar_digest,
            sha512_32(&expected_slab.encode_payload())
        );
    }

    // Truncated slab file is refused.
    let valid_bytes = fs::read(&p_a).expect("read valid slab");
    let trunc_path = dir.path.join("slab-truncated.glawarrw");
    fs::write(&trunc_path, &valid_bytes[..valid_bytes.len() - 10]).expect("write truncated");
    assert!(load_slab_from_path(&trunc_path).is_err());

    // 1-bit corrupted slab file (payload) is refused.
    let mut flipped = valid_bytes.clone();
    flipped[ArrowEgressHeader::SIZE + 3] ^= 0x01;
    let corrupt_path = dir.path.join("slab-corrupt.glawarrw");
    fs::write(&corrupt_path, &flipped).expect("write corrupt");
    assert_eq!(
        load_slab_from_path(&corrupt_path),
        Err(BlackboardError::Header(
            ArrowEgressHeaderError::DigestMismatch
        ))
    );

    // Validly framed header wrapping a corrupt slab payload is refused at decode.
    let mut bad_payload = s_a.encode_payload();
    bad_payload[0] ^= 0x01; // corrupt SLAB_MAGIC
    let bad_hdr = ArrowEgressHeader {
        magic: ArrowEgressHeader::MAGIC,
        schema_version: ArrowEgressHeader::SCHEMA_VERSION,
        flags: ArrowEgressHeader::FLAG_HAS_NULLS,
        batch_count: 1,
        payload_offset: ArrowEgressHeader::PAYLOAD_OFFSET,
        payload_byte_len: bad_payload.len() as u64,
        total_byte_len: (ArrowEgressHeader::SIZE
            + bad_payload.len()
            + ArrowEgressHeader::TRAILING_PAD) as u64,
        triples_digest: digest_a,
        columnar_digest: sha512_32(&bad_payload),
        reserved: [0u8; 24],
    };
    let bad_frame = bad_hdr
        .frame_bytes(&bad_payload)
        .expect("frame bad payload");
    let bad_payload_path = dir.path.join("slab-bad-magic.glawarrw");
    fs::write(&bad_payload_path, &bad_frame).expect("write bad payload frame");
    assert!(matches!(
        load_slab_from_path(&bad_payload_path),
        Err(BlackboardError::CorruptSlab(_))
    ));
}

#[test]
fn rust_sealed_slab_verifies_in_python_verifier_and_tamper_refuses() {
    let dir = TempDirGuard::new("py-verifier");
    let script =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scripts/verify_arrow_blackboard_header.py");

    let slab = sample_slab(7, 42);
    let triples_digest = [0x5Au8; 32];
    let frame = slab.seal_frame(triples_digest).expect("seal_frame");
    let (header, _) = BlackboardSlab::open_frame(&frame).expect("open_frame");
    let expected_hex: String = header
        .columnar_digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();

    let slab_path = dir.path.join("sealed.glawarrw");
    fs::write(&slab_path, &frame).expect("write sealed slab");

    let ok_out = Command::new("python3")
        .arg(&script)
        .arg("--file")
        .arg(&slab_path)
        .output()
        .expect("run python3 verifier on valid slab");
    let ok_stdout = String::from_utf8_lossy(&ok_out.stdout);
    let ok_stderr = String::from_utf8_lossy(&ok_out.stderr);
    assert_eq!(
        ok_out.status.code(),
        Some(0),
        "expected exit 0 from python verifier; stdout={ok_stdout} stderr={ok_stderr}"
    );
    let needle = format!("\"columnar_digest_hex\": \"{expected_hex}\"");
    assert!(
        ok_stdout.contains(&needle),
        "expected JSON stdout to contain {needle}; got {ok_stdout}"
    );

    // Flip 1 bit in the payload and verify Python refuses with non-zero exit.
    let mut tampered = frame;
    tampered[ArrowEgressHeader::SIZE + 1] ^= 0x01;
    fs::write(&slab_path, &tampered).expect("write tampered slab");

    let bad_out = Command::new("python3")
        .arg(&script)
        .arg("--file")
        .arg(&slab_path)
        .output()
        .expect("run python3 verifier on tampered slab");
    assert!(
        !bad_out.status.success(),
        "expected non-zero exit from python verifier on tampered payload; stdout={} stderr={}",
        String::from_utf8_lossy(&bad_out.stdout),
        String::from_utf8_lossy(&bad_out.stderr)
    );
}
