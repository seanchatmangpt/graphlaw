//! Arrow Blackboard (`L1BB-3` / `GLAWARRW` v2) module.
//!
//! Provides a zero-dependency, fail-closed, deterministic columnar slab format
//! framed inside [`crate::egress::arrow::ArrowEgressHeader`] envelopes, a bounded
//! ring arena enforcing monotonic `(epoch, seq)` ordering, and atomic
//! filesystem exchange helpers built on [`crate::fs_atomic::atomic_write`].

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::collections::VecDeque;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::egress::arrow::{ArrowEgressHeader, ArrowEgressHeaderError};
use crate::fs_atomic::atomic_write;

/// Internal slab payload magic separating `L1BB-3` payloads from raw bytes.
const SLAB_MAGIC: [u8; 8] = *b"GLAWBB01";

/// Trailing padding appended after the payload in `GLAWARRW` v2 frames.
const FRAME_TRAILING_PAD: u64 = 64;

/// Filename prefix for persisted blackboard slabs.
const SLAB_FILE_PREFIX: &str = "slab-";

/// Filename suffix for persisted blackboard slabs.
const SLAB_FILE_SUFFIX: &str = ".glawarrw";

/// Column encoding tag for [`ColumnData::U64`].
const COL_TAG_U64: u8 = 1;

/// Column encoding tag for [`ColumnData::I64`].
const COL_TAG_I64: u8 = 2;

/// Column encoding tag for [`ColumnData::Bytes`].
const COL_TAG_BYTES: u8 = 3;

/// Typed errors returned by Arrow Blackboard operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlackboardError {
    /// Framing or verification error from [`ArrowEgressHeader`].
    Header(ArrowEgressHeaderError),
    /// A column violates structural invariants (row-count mismatch, bad offsets, or unknown tag).
    InvalidColumn,
    /// An index or offset is out of bounds.
    OutOfBounds,
    /// Operation cannot proceed because the arena has zero capacity.
    CapacityExceeded,
    /// Filesystem I/O failure.
    Io(String),
    /// Attempted to publish a slab whose `(epoch, seq)` did not strictly advance.
    EpochRegression,
    /// Slab payload decoding or validation failed.
    CorruptSlab(String),
}

impl fmt::Display for BlackboardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Header(err) => write!(f, "blackboard header error: {err:?}"),
            Self::InvalidColumn => write!(f, "invalid blackboard column"),
            Self::OutOfBounds => write!(f, "blackboard index out of bounds"),
            Self::CapacityExceeded => write!(f, "blackboard arena capacity exceeded"),
            Self::Io(msg) => write!(f, "blackboard I/O error: {msg}"),
            Self::EpochRegression => write!(f, "blackboard epoch/sequence regression"),
            Self::CorruptSlab(msg) => write!(f, "corrupt blackboard slab: {msg}"),
        }
    }
}

impl std::error::Error for BlackboardError {}

impl From<ArrowEgressHeaderError> for BlackboardError {
    fn from(err: ArrowEgressHeaderError) -> Self {
        Self::Header(err)
    }
}

impl From<std::io::Error> for BlackboardError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

/// LSB-first packed validity bitmap (`1` = valid, `0` = null).
///
/// Unused trailing bits in the final byte are always zeroed for canonical
/// wire representation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidityBitmap {
    bytes: Vec<u8>,
    len: usize,
}

impl ValidityBitmap {
    /// Creates a new validity bitmap of `len` bits, all initially valid (`true`).
    pub fn new(len: usize) -> Self {
        let byte_len = len.div_ceil(8);
        let mut bytes = vec![0xFFu8; byte_len];
        let rem = len & 7;
        if rem != 0
            && let Some(last) = bytes.last_mut()
        {
            *last = (1u8 << rem) - 1;
        }
        Self { bytes, len }
    }

    /// Returns the number of logical bits in the bitmap.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the bitmap has zero logical bits.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Sets the validity bit at index `i`.
    ///
    /// Returns [`BlackboardError::OutOfBounds`] if `i >= self.len()`.
    pub fn set(&mut self, i: usize, valid: bool) -> Result<(), BlackboardError> {
        if i >= self.len {
            return Err(BlackboardError::OutOfBounds);
        }
        let byte_idx = i >> 3;
        let mask = 1u8 << (i & 7);
        let slot = self
            .bytes
            .get_mut(byte_idx)
            .ok_or(BlackboardError::OutOfBounds)?;
        if valid {
            *slot |= mask;
        } else {
            *slot &= !mask;
        }
        Ok(())
    }

    /// Gets the validity bit at index `i`, or `None` if out of bounds.
    pub fn get(&self, i: usize) -> Option<bool> {
        if i >= self.len {
            return None;
        }
        let byte = *self.bytes.get(i >> 3)?;
        Some((byte & (1u8 << (i & 7))) != 0)
    }

    /// Returns the number of null (`0`) bits in `0..self.len()`.
    pub fn null_count(&self) -> usize {
        if self.len == 0 {
            return 0;
        }
        let set_bits: usize = self.bytes.iter().map(|b| b.count_ones() as usize).sum();
        self.len.saturating_sub(set_bits)
    }

    /// Returns the packed LSB-first bitmap bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Reconstructs a bitmap from packed LSB-first bytes and logical bit length.
    ///
    /// Refuses inputs whose byte length does not equal `len.div_ceil(8)` or that
    /// have non-zero unused trailing bits in the final byte.
    pub fn from_bytes(bytes: &[u8], len: usize) -> Result<Self, BlackboardError> {
        let expected_len = len.div_ceil(8);
        if bytes.len() != expected_len {
            return Err(BlackboardError::CorruptSlab(format!(
                "validity bitmap length mismatch: expected {expected_len}, got {}",
                bytes.len()
            )));
        }
        let rem = len & 7;
        if rem != 0
            && let Some(&last) = bytes.last()
        {
            let valid_mask = (1u8 << rem) - 1;
            if (last & !valid_mask) != 0 {
                return Err(BlackboardError::CorruptSlab(
                    "validity bitmap has non-zero trailing padding bits".to_string(),
                ));
            }
        }
        Ok(Self {
            bytes: bytes.to_vec(),
            len,
        })
    }
}

/// Typed columnar payload buffer inside a [`BlackboardSlab`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColumnData {
    /// Unsigned 64-bit integer values.
    U64(Vec<u64>),
    /// Signed 64-bit integer values.
    I64(Vec<i64>),
    /// Variable-length byte slices using Arrow-style `u32` offsets and contiguous data.
    Bytes {
        /// Monotonically non-decreasing offsets of length `row_count + 1`.
        /// Must start at `0` and end at `data.len() as u32`.
        offsets: Vec<u32>,
        /// Concatenated byte payloads for all rows.
        data: Vec<u8>,
    },
}

impl ColumnData {
    /// Validates column invariants and returns its row count.
    pub fn row_count(&self) -> Result<usize, BlackboardError> {
        match self {
            Self::U64(values) => Ok(values.len()),
            Self::I64(values) => Ok(values.len()),
            Self::Bytes { offsets, data } => {
                let first = *offsets.first().ok_or(BlackboardError::InvalidColumn)?;
                if first != 0 {
                    return Err(BlackboardError::InvalidColumn);
                }
                let data_len =
                    u32::try_from(data.len()).map_err(|_| BlackboardError::InvalidColumn)?;
                let mut prev = 0u32;
                for &off in &offsets[1..] {
                    if off < prev {
                        return Err(BlackboardError::InvalidColumn);
                    }
                    prev = off;
                }
                if prev != data_len {
                    return Err(BlackboardError::InvalidColumn);
                }
                Ok(offsets.len() - 1)
            }
        }
    }
}

/// Canonical columnar slab exchanged through the Arrow Blackboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlackboardSlab {
    /// Monotonic epoch number.
    pub epoch: u64,
    /// Monotonic sequence number within the epoch.
    pub seq: u64,
    /// Logical slab name.
    pub name: String,
    /// Number of rows shared across the validity bitmap and every column.
    pub row_count: usize,
    /// Row-level validity bitmap of length `row_count`.
    pub validity: ValidityBitmap,
    /// Named columns in canonical projection order.
    pub columns: Vec<(String, ColumnData)>,
}

impl BlackboardSlab {
    /// Validates row-count, validity bitmap, and column offset invariants.
    pub fn validate(&self) -> Result<(), BlackboardError> {
        if self.validity.len() != self.row_count {
            return Err(BlackboardError::CorruptSlab(format!(
                "validity length {} does not match row_count {}",
                self.validity.len(),
                self.row_count
            )));
        }
        for (_, col) in &self.columns {
            if col.row_count()? != self.row_count {
                return Err(BlackboardError::InvalidColumn);
            }
        }
        Ok(())
    }

    /// Deterministically encodes this slab into canonical little-endian payload bytes.
    pub fn encode_payload(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&SLAB_MAGIC);
        out.extend_from_slice(&self.epoch.to_le_bytes());
        out.extend_from_slice(&self.seq.to_le_bytes());

        let name_bytes = self.name.as_bytes();
        out.extend_from_slice(&(name_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(name_bytes);

        out.extend_from_slice(&(self.row_count as u64).to_le_bytes());

        let validity_bytes = self.validity.as_bytes();
        out.extend_from_slice(&(validity_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(validity_bytes);

        out.extend_from_slice(&(self.columns.len() as u32).to_le_bytes());
        for (col_name, col_data) in &self.columns {
            let col_name_bytes = col_name.as_bytes();
            out.extend_from_slice(&(col_name_bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(col_name_bytes);

            match col_data {
                ColumnData::U64(values) => {
                    out.push(COL_TAG_U64);
                    out.extend_from_slice(&(values.len() as u32).to_le_bytes());
                    for v in values {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                }
                ColumnData::I64(values) => {
                    out.push(COL_TAG_I64);
                    out.extend_from_slice(&(values.len() as u32).to_le_bytes());
                    for v in values {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                }
                ColumnData::Bytes { offsets, data } => {
                    out.push(COL_TAG_BYTES);
                    out.extend_from_slice(&(offsets.len() as u32).to_le_bytes());
                    for off in offsets {
                        out.extend_from_slice(&off.to_le_bytes());
                    }
                    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
                    out.extend_from_slice(data);
                }
            }
        }
        out
    }

    /// Decodes a canonical slab payload with strict bounds checks and zero panics.
    pub fn decode_payload(bytes: &[u8]) -> Result<Self, BlackboardError> {
        let mut cursor = Cursor::new(bytes);

        let magic = cursor.read_exact(SLAB_MAGIC.len())?;
        if magic != SLAB_MAGIC {
            return Err(BlackboardError::CorruptSlab("bad slab magic".to_string()));
        }

        let epoch = cursor.read_u64_le()?;
        let seq = cursor.read_u64_le()?;

        let name_len = cursor.read_u32_le()? as usize;
        let name_bytes = cursor.read_exact(name_len)?;
        let name = String::from_utf8(name_bytes.to_vec())
            .map_err(|_| BlackboardError::CorruptSlab("invalid UTF-8 slab name".to_string()))?;

        let row_count_u64 = cursor.read_u64_le()?;
        let row_count = usize::try_from(row_count_u64)
            .map_err(|_| BlackboardError::CorruptSlab("row_count overflow".to_string()))?;

        let validity_len = cursor.read_u32_le()? as usize;
        let validity_bytes = cursor.read_exact(validity_len)?;
        let validity = ValidityBitmap::from_bytes(validity_bytes, row_count)?;

        let col_count = cursor.read_u32_le()? as usize;
        // Each column occupies at least 5 bytes (u32 name length + u8 tag).
        if col_count > cursor.remaining() / 5 {
            return Err(BlackboardError::CorruptSlab(
                "column count exceeds remaining payload size".to_string(),
            ));
        }

        let mut columns = Vec::with_capacity(col_count);
        for _ in 0..col_count {
            let col_name_len = cursor.read_u32_le()? as usize;
            let col_name_bytes = cursor.read_exact(col_name_len)?;
            let col_name = String::from_utf8(col_name_bytes.to_vec()).map_err(|_| {
                BlackboardError::CorruptSlab("invalid UTF-8 column name".to_string())
            })?;

            let tag = cursor.read_u8()?;
            let col_data = match tag {
                COL_TAG_U64 => {
                    let count = cursor.read_u32_le()? as usize;
                    let byte_len = count.checked_mul(8).ok_or_else(|| {
                        BlackboardError::CorruptSlab("u64 column size overflow".to_string())
                    })?;
                    let raw = cursor.read_exact(byte_len)?;
                    let mut values = Vec::with_capacity(count);
                    for &chunk in raw.as_chunks::<8>().0 {
                        values.push(u64::from_le_bytes(chunk));
                    }
                    ColumnData::U64(values)
                }
                COL_TAG_I64 => {
                    let count = cursor.read_u32_le()? as usize;
                    let byte_len = count.checked_mul(8).ok_or_else(|| {
                        BlackboardError::CorruptSlab("i64 column size overflow".to_string())
                    })?;
                    let raw = cursor.read_exact(byte_len)?;
                    let mut values = Vec::with_capacity(count);
                    for &chunk in raw.as_chunks::<8>().0 {
                        values.push(i64::from_le_bytes(chunk));
                    }
                    ColumnData::I64(values)
                }
                COL_TAG_BYTES => {
                    let offsets_count = cursor.read_u32_le()? as usize;
                    let offsets_bytes_len = offsets_count.checked_mul(4).ok_or_else(|| {
                        BlackboardError::CorruptSlab("bytes offsets overflow".to_string())
                    })?;
                    let raw_offsets = cursor.read_exact(offsets_bytes_len)?;
                    let mut offsets = Vec::with_capacity(offsets_count);
                    for &chunk in raw_offsets.as_chunks::<4>().0 {
                        offsets.push(u32::from_le_bytes(chunk));
                    }
                    let data_len = cursor.read_u32_le()? as usize;
                    let data = cursor.read_exact(data_len)?.to_vec();
                    ColumnData::Bytes { offsets, data }
                }
                _ => return Err(BlackboardError::InvalidColumn),
            };

            if col_data.row_count()? != row_count {
                return Err(BlackboardError::InvalidColumn);
            }
            columns.push((col_name, col_data));
        }

        if cursor.remaining() != 0 {
            return Err(BlackboardError::CorruptSlab(format!(
                "trailing payload bytes: {}",
                cursor.remaining()
            )));
        }

        Ok(Self {
            epoch,
            seq,
            name,
            row_count,
            validity,
            columns,
        })
    }

    /// Seals this slab inside a verified `GLAWARRW` v2 frame.
    pub fn seal_frame(&self, triples_digest: [u8; 32]) -> Result<Vec<u8>, BlackboardError> {
        self.validate()?;
        let payload = self.encode_payload();
        let columnar_digest = crate::canon::sha512_32(&payload);
        let payload_byte_len = payload.len() as u64;
        let total_byte_len = payload_byte_len
            .checked_add(ArrowEgressHeader::SIZE as u64 + FRAME_TRAILING_PAD)
            .ok_or_else(|| BlackboardError::CorruptSlab("payload length overflow".to_string()))?;
        let flags = if self.validity.null_count() > 0 {
            ArrowEgressHeader::FLAG_HAS_NULLS
        } else {
            0
        };
        let header = ArrowEgressHeader {
            magic: ArrowEgressHeader::MAGIC,
            schema_version: ArrowEgressHeader::SCHEMA_VERSION,
            flags,
            batch_count: 1,
            payload_offset: ArrowEgressHeader::PAYLOAD_OFFSET,
            payload_byte_len,
            total_byte_len,
            triples_digest,
            columnar_digest,
            reserved: [0u8; 24],
        };
        Ok(header.frame_bytes(&payload)?)
    }

    /// Unframes, verifies, and decodes a `GLAWARRW` v2 frame back into header and slab.
    pub fn open_frame(frame: &[u8]) -> Result<(ArrowEgressHeader, Self), BlackboardError> {
        let (header, payload) = ArrowEgressHeader::unframe_and_verify(frame)?;
        let slab = Self::decode_payload(payload)?;
        Ok((header, slab))
    }
}

/// Bounded fixed-capacity ring arena enforcing strictly monotonic `(epoch, seq)`.
#[derive(Clone, Debug)]
pub struct BlackboardArena {
    max_slots: usize,
    slots: VecDeque<BlackboardSlab>,
}

impl BlackboardArena {
    /// Creates a new arena retaining at most `max_slots` slabs.
    pub fn new(max_slots: usize) -> Self {
        Self {
            max_slots,
            slots: VecDeque::with_capacity(max_slots),
        }
    }

    /// Returns the maximum number of slabs retained by this arena.
    pub fn max_slots(&self) -> usize {
        self.max_slots
    }

    /// Returns the current number of slabs stored in this arena.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Returns `true` if no slabs are currently stored.
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Publishes a slab into the ring buffer.
    ///
    /// Rejects zero-capacity arenas with [`BlackboardError::CapacityExceeded`]
    /// and non-increasing `(epoch, seq)` with [`BlackboardError::EpochRegression`].
    pub fn publish_slab(&mut self, slab: BlackboardSlab) -> Result<(), BlackboardError> {
        if self.max_slots == 0 {
            return Err(BlackboardError::CapacityExceeded);
        }
        slab.validate()?;
        if let Some(prev) = self.slots.back()
            && (slab.epoch, slab.seq) <= (prev.epoch, prev.seq)
        {
            return Err(BlackboardError::EpochRegression);
        }
        if self.slots.len() == self.max_slots {
            self.slots.pop_front();
        }
        self.slots.push_back(slab);
        Ok(())
    }

    /// Returns the most recently published slab, if any.
    pub fn latest(&self) -> Option<&BlackboardSlab> {
        self.slots.back()
    }

    /// Looks up a retained slab by exact `(epoch, seq)`.
    pub fn get_by_epoch_seq(&self, epoch: u64, seq: u64) -> Option<&BlackboardSlab> {
        self.slots.iter().find(|s| s.epoch == epoch && s.seq == seq)
    }
}

/// Seals `slab` and atomically persists it into `dir` as
/// `slab-{epoch:016x}-{seq:016x}.glawarrw`.
pub fn publish_slab_to_dir(
    dir: &Path,
    slab: &BlackboardSlab,
    triples_digest: [u8; 32],
) -> Result<PathBuf, BlackboardError> {
    fs::create_dir_all(dir)?;
    let frame = slab.seal_frame(triples_digest)?;
    let filename = format!(
        "{SLAB_FILE_PREFIX}{:016x}-{:016x}{SLAB_FILE_SUFFIX}",
        slab.epoch, slab.seq
    );
    let path = dir.join(filename);
    atomic_write(&path, &frame)?;
    Ok(path)
}

/// Reads and verifies a persisted slab frame from `path`.
pub fn load_slab_from_path(
    path: &Path,
) -> Result<(ArrowEgressHeader, BlackboardSlab), BlackboardError> {
    let bytes = fs::read(path)?;
    BlackboardSlab::open_frame(&bytes)
}

/// Lists all persisted `.glawarrw` slab files in `dir`, sorted by `(epoch, seq)`.
pub fn list_slabs_in_dir(dir: &Path) -> Result<Vec<PathBuf>, BlackboardError> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with(SLAB_FILE_PREFIX) && name.ends_with(SLAB_FILE_SUFFIX) {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn read_exact(&mut self, len: usize) -> Result<&'a [u8], BlackboardError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| BlackboardError::CorruptSlab("cursor overflow".to_string()))?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| BlackboardError::CorruptSlab("unexpected EOF".to_string()))?;
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, BlackboardError> {
        Ok(self.read_exact(1)?[0])
    }

    fn read_u32_le(&mut self) -> Result<u32, BlackboardError> {
        let arr: [u8; 4] = self
            .read_exact(4)?
            .try_into()
            .map_err(|_| BlackboardError::CorruptSlab("u32 decode error".to_string()))?;
        Ok(u32::from_le_bytes(arr))
    }

    fn read_u64_le(&mut self) -> Result<u64, BlackboardError> {
        let arr: [u8; 8] = self
            .read_exact(8)?
            .try_into()
            .map_err(|_| BlackboardError::CorruptSlab("u64 decode error".to_string()))?;
        Ok(u64::from_le_bytes(arr))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_test_dir(label: &str) -> PathBuf {
        let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "graphlaw-blackboard-{label}-{}-{seq}-{nanos}",
            std::process::id()
        ))
    }

    fn sample_slab(epoch: u64, seq: u64) -> BlackboardSlab {
        let mut validity = ValidityBitmap::new(3);
        validity.set(1, false).expect("set null bit");
        BlackboardSlab {
            epoch,
            seq,
            name: "sample".to_string(),
            row_count: 3,
            validity,
            columns: vec![
                ("ids".to_string(), ColumnData::U64(vec![10, 20, 30])),
                ("deltas".to_string(), ColumnData::I64(vec![-5, 0, 42])),
                (
                    "labels".to_string(),
                    ColumnData::Bytes {
                        offsets: vec![0, 2, 2, 7],
                        data: b"higraph".to_vec(),
                    },
                ),
            ],
        }
    }

    #[test]
    fn validity_bitmap_lsb_round_trip_and_bounds() {
        let mut bm = ValidityBitmap::new(10);
        assert_eq!(bm.len(), 10);
        assert_eq!(bm.null_count(), 0);
        assert_eq!(bm.as_bytes().len(), 2);
        // Trailing 6 unused bits in second byte must be zeroed.
        assert_eq!(bm.as_bytes()[1], 0b0000_0011);

        bm.set(0, false).expect("set bit 0");
        bm.set(9, false).expect("set bit 9");
        assert_eq!(bm.get(0), Some(false));
        assert_eq!(bm.get(1), Some(true));
        assert_eq!(bm.get(9), Some(false));
        assert_eq!(bm.get(10), None);
        assert_eq!(bm.null_count(), 2);
        assert_eq!(bm.set(10, true), Err(BlackboardError::OutOfBounds));

        let restored = ValidityBitmap::from_bytes(bm.as_bytes(), 10).expect("from_bytes");
        assert_eq!(restored, bm);

        // Non-zero trailing bit must be refused.
        let mut dirty = bm.as_bytes().to_vec();
        dirty[1] |= 0b1000_0000;
        assert!(matches!(
            ValidityBitmap::from_bytes(&dirty, 10),
            Err(BlackboardError::CorruptSlab(_))
        ));
    }

    #[test]
    fn slab_payload_and_frame_round_trip() {
        let slab = sample_slab(7, 3);
        let payload = slab.encode_payload();
        let decoded = BlackboardSlab::decode_payload(&payload).expect("decode payload");
        assert_eq!(decoded, slab);

        let triples_digest = [0xAB; 32];
        let frame = slab.seal_frame(triples_digest).expect("seal frame");
        let (header, opened) = BlackboardSlab::open_frame(&frame).expect("open frame");
        assert_eq!(opened, slab);
        assert_eq!(header.triples_digest, triples_digest);
        assert_eq!(header.flags, ArrowEgressHeader::FLAG_HAS_NULLS);
        assert_eq!(header.batch_count, 1);

        // Trailing garbage in payload must fail cleanly.
        let mut trailing = payload.clone();
        trailing.push(0);
        assert!(matches!(
            BlackboardSlab::decode_payload(&trailing),
            Err(BlackboardError::CorruptSlab(_))
        ));

        // Truncated payload must fail cleanly without panicking.
        assert!(matches!(
            BlackboardSlab::decode_payload(&payload[..5]),
            Err(BlackboardError::CorruptSlab(_))
        ));
    }

    #[test]
    fn frame_tamper_is_rejected() {
        let slab = sample_slab(1, 0);
        let mut frame = slab.seal_frame([0x11; 32]).expect("seal frame");
        // Flip a byte inside the payload region.
        let target = ArrowEgressHeader::SIZE + 2;
        frame[target] ^= 0xFF;
        assert!(matches!(
            BlackboardSlab::open_frame(&frame),
            Err(BlackboardError::Header(_))
        ));
    }

    #[test]
    fn arena_enforces_monotonic_epoch_seq_and_capacity() {
        let mut zero = BlackboardArena::new(0);
        assert_eq!(
            zero.publish_slab(sample_slab(1, 0)),
            Err(BlackboardError::CapacityExceeded)
        );

        let mut arena = BlackboardArena::new(2);
        assert!(arena.is_empty());

        arena.publish_slab(sample_slab(1, 0)).expect("publish 1,0");
        arena.publish_slab(sample_slab(1, 1)).expect("publish 1,1");
        assert_eq!(arena.len(), 2);

        // Equal or regressed (epoch, seq) rejected.
        assert_eq!(
            arena.publish_slab(sample_slab(1, 1)),
            Err(BlackboardError::EpochRegression)
        );
        assert_eq!(
            arena.publish_slab(sample_slab(0, 99)),
            Err(BlackboardError::EpochRegression)
        );

        // Advancing epoch evicts oldest slot (1, 0).
        arena.publish_slab(sample_slab(2, 0)).expect("publish 2,0");
        assert_eq!(arena.len(), 2);
        assert!(arena.get_by_epoch_seq(1, 0).is_none());
        assert!(arena.get_by_epoch_seq(1, 1).is_some());
        assert_eq!(arena.latest().map(|s| (s.epoch, s.seq)), Some((2, 0)));
    }

    #[test]
    fn dir_publish_list_and_load_round_trip() {
        let dir = unique_test_dir("exchange");
        let s1 = sample_slab(1, 2);
        let s2 = sample_slab(1, 5);
        let digest = [0x42; 32];

        let p2 = publish_slab_to_dir(&dir, &s2, digest).expect("publish s2");
        let p1 = publish_slab_to_dir(&dir, &s1, digest).expect("publish s1");

        assert!(
            p1.file_name().and_then(|n| n.to_str())
                == Some("slab-0000000000000001-0000000000000002.glawarrw")
        );
        assert!(
            p2.file_name().and_then(|n| n.to_str())
                == Some("slab-0000000000000001-0000000000000005.glawarrw")
        );

        let listed = list_slabs_in_dir(&dir).expect("list slabs");
        assert_eq!(listed, vec![p1.clone(), p2.clone()]);

        let (hdr, loaded) = load_slab_from_path(&p1).expect("load s1");
        assert_eq!(hdr.triples_digest, digest);
        assert_eq!(loaded, s1);

        let _ = fs::remove_dir_all(&dir);
    }
}
