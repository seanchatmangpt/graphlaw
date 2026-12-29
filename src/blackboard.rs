//! Arrow Blackboard (`L1BB-3` / `GLAWARRW` v2) module.
//!
//! Provides a zero-dependency, fail-closed, deterministic columnar slab format
//! framed inside [`crate::egress::arrow::ArrowEgressHeader`] envelopes, a bounded
//! ring arena enforcing monotonic `(epoch, seq)` ordering, and atomic
//! filesystem exchange helpers built on [`crate::fs_atomic::atomic_write`].

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::fs;
use std::io::Read;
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

/// Maximum byte length allowed for a slab name or column name.
const MAX_NAME_LEN: usize = 1024;

/// Maximum persisted slab file size accepted by [`load_slab_from_path`] (64 MiB).
const MAX_SLAB_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Target-gated `O_NOFOLLOW` flag for `OpenOptionsExt::custom_flags` (no new deps).
#[cfg(unix)]
const O_NOFOLLOW: i32 = {
    #[cfg(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "tvos",
        target_os = "watchos",
        target_os = "visionos",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly",
    ))]
    {
        0x0100
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        any(
            target_arch = "arm",
            target_arch = "aarch64",
            target_arch = "powerpc",
            target_arch = "powerpc64",
            target_arch = "m68k",
        )
    ))]
    {
        0o100000
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "android"),
        not(any(
            target_arch = "arm",
            target_arch = "aarch64",
            target_arch = "powerpc",
            target_arch = "powerpc64",
            target_arch = "m68k",
        ))
    ))]
    {
        0o400000
    }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "tvos",
        target_os = "watchos",
        target_os = "visionos",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly",
        target_os = "linux",
        target_os = "android",
    )))]
    {
        0
    }
};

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
    /// Validates names, uniqueness, row-count, validity bitmap, and column offset invariants.
    pub fn validate(&self) -> Result<(), BlackboardError> {
        validate_name("slab name", &self.name)?;
        if self.validity.len() != self.row_count {
            return Err(BlackboardError::CorruptSlab(format!(
                "validity length {} does not match row_count {}",
                self.validity.len(),
                self.row_count
            )));
        }
        let mut seen = HashSet::with_capacity(self.columns.len());
        for (col_name, col) in &self.columns {
            validate_name("column name", col_name)?;
            if !seen.insert(col_name.as_str()) {
                return Err(BlackboardError::CorruptSlab(format!(
                    "duplicate column name: {col_name}"
                )));
            }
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
        if name_len > MAX_NAME_LEN {
            return Err(BlackboardError::CorruptSlab(format!(
                "slab name exceeds maximum length of {MAX_NAME_LEN} bytes: {name_len}"
            )));
        }
        let name_bytes = cursor.read_exact(name_len)?;
        let name = String::from_utf8(name_bytes.to_vec())
            .map_err(|_| BlackboardError::CorruptSlab("invalid UTF-8 slab name".to_string()))?;
        validate_name("slab name", &name)?;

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
            if col_name_len > MAX_NAME_LEN {
                return Err(BlackboardError::CorruptSlab(format!(
                    "column name exceeds maximum length of {MAX_NAME_LEN} bytes: {col_name_len}"
                )));
            }
            let col_name_bytes = cursor.read_exact(col_name_len)?;
            let col_name = String::from_utf8(col_name_bytes.to_vec()).map_err(|_| {
                BlackboardError::CorruptSlab("invalid UTF-8 column name".to_string())
            })?;
            validate_name("column name", &col_name)?;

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

        let slab = Self {
            epoch,
            seq,
            name,
            row_count,
            validity,
            columns,
        };
        slab.validate()?;
        Ok(slab)
    }

    /// Seals this slab inside a verified `GLAWARRW` v2 frame.
    pub fn seal_frame(&self, triples_digest: [u8; 32]) -> Result<Vec<u8>, BlackboardError> {
        if triples_digest == [0u8; 32] {
            return Err(BlackboardError::CorruptSlab(
                "triples_digest must not be all-zero".to_string(),
            ));
        }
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
        if header.triples_digest == [0u8; 32] {
            return Err(BlackboardError::CorruptSlab(
                "triples_digest must not be all-zero".to_string(),
            ));
        }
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
            slots: VecDeque::new(),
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
///
/// Rejects symlinks, non-regular files, and files exceeding [`MAX_SLAB_FILE_BYTES`].
pub fn load_slab_from_path(
    path: &Path,
) -> Result<(ArrowEgressHeader, BlackboardSlab), BlackboardError> {
    load_slab_from_path_with_cap(path, MAX_SLAB_FILE_BYTES)
}

fn load_slab_from_path_with_cap(
    path: &Path,
    max_bytes: u64,
) -> Result<(ArrowEgressHeader, BlackboardSlab), BlackboardError> {
    let lstat_meta = fs::symlink_metadata(path)?;
    if !lstat_meta.is_file() {
        let kind = if lstat_meta.file_type().is_symlink() {
            "symlink"
        } else {
            "non-regular file"
        };
        return Err(BlackboardError::Io(format!(
            "slab path {} is a {kind}, expected regular file",
            path.display()
        )));
    }
    if lstat_meta.len() > max_bytes {
        return Err(BlackboardError::Io(format!(
            "slab file {} exceeds maximum size of {max_bytes} bytes",
            path.display()
        )));
    }

    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(O_NOFOLLOW);
    }
    let file = opts.open(path)?;

    let file_meta = file.metadata()?;
    if !file_meta.is_file() {
        return Err(BlackboardError::Io(format!(
            "slab path {} is not a regular file",
            path.display()
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if lstat_meta.dev() != file_meta.dev() || lstat_meta.ino() != file_meta.ino() {
            return Err(BlackboardError::Io(format!(
                "slab path {} changed between metadata check and open",
                path.display()
            )));
        }
    }
    if file_meta.len() > max_bytes {
        return Err(BlackboardError::Io(format!(
            "slab file {} exceeds maximum size of {max_bytes} bytes",
            path.display()
        )));
    }

    let cap = usize::try_from(file_meta.len()).unwrap_or(0);
    let mut bytes = Vec::with_capacity(cap);
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if (bytes.len() as u64) > max_bytes {
        return Err(BlackboardError::Io(format!(
            "slab file {} exceeds maximum size of {max_bytes} bytes",
            path.display()
        )));
    }
    BlackboardSlab::open_frame(&bytes)
}

/// Lists all persisted `.glawarrw` slab files in `dir`, sorted by `(epoch, seq)`.
///
/// Only regular files (not symlinks or directories) matching the canonical
/// `slab-{epoch:016x}-{seq:016x}.glawarrw` lowercase hex naming scheme are returned.
pub fn list_slabs_in_dir(dir: &Path) -> Result<Vec<PathBuf>, BlackboardError> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if !file_type.is_file() {
            continue;
        }
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if is_canonical_slab_filename(name) {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn validate_name(kind: &str, name: &str) -> Result<(), BlackboardError> {
    if name.len() > MAX_NAME_LEN {
        return Err(BlackboardError::CorruptSlab(format!(
            "{kind} exceeds maximum length of {MAX_NAME_LEN} bytes: {}",
            name.len()
        )));
    }
    if name.contains('\0') {
        return Err(BlackboardError::CorruptSlab(format!(
            "{kind} contains NUL byte"
        )));
    }
    Ok(())
}

fn is_canonical_slab_filename(name: &str) -> bool {
    let Some(stem) = name
        .strip_prefix(SLAB_FILE_PREFIX)
        .and_then(|s| s.strip_suffix(SLAB_FILE_SUFFIX))
    else {
        return false;
    };
    let bytes = stem.as_bytes();
    if bytes.len() != 33 || bytes[16] != b'-' {
        return false;
    }
    bytes[..16]
        .iter()
        .chain(bytes[17..].iter())
        .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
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

    #[test]
    fn decode_payload_rejects_oom_counts_and_oversized_names() {
        let header = |name_len: u32, row_count: u64, validity_len: u32, col_count: u32| {
            let mut buf = Vec::new();
            buf.extend_from_slice(&SLAB_MAGIC);
            buf.extend_from_slice(&1u64.to_le_bytes()); // epoch
            buf.extend_from_slice(&0u64.to_le_bytes()); // seq
            buf.extend_from_slice(&name_len.to_le_bytes());
            if name_len <= MAX_NAME_LEN as u32 {
                buf.extend(std::iter::repeat_n(b'a', name_len as usize));
            }
            buf.extend_from_slice(&row_count.to_le_bytes());
            buf.extend_from_slice(&validity_len.to_le_bytes());
            buf.extend(std::iter::repeat_n(0u8, validity_len as usize));
            buf.extend_from_slice(&col_count.to_le_bytes());
            buf
        };

        // Huge col_count on tiny buffer.
        let bomb_cols = header(1, 0, 0, u32::MAX);
        assert!(matches!(
            BlackboardSlab::decode_payload(&bomb_cols),
            Err(BlackboardError::CorruptSlab(_))
        ));

        // Huge name_len on tiny buffer.
        let bomb_name = header(u32::MAX, 0, 0, 0);
        assert!(matches!(
            BlackboardSlab::decode_payload(&bomb_name),
            Err(BlackboardError::CorruptSlab(_))
        ));

        // Huge counts for U64, I64, and Bytes columns.
        for tag in [COL_TAG_U64, COL_TAG_I64, COL_TAG_BYTES] {
            let mut buf = header(1, 0, 0, 1);
            buf.extend_from_slice(&1u32.to_le_bytes()); // col_name_len
            buf.push(b'c');
            buf.push(tag);
            buf.extend_from_slice(&u32::MAX.to_le_bytes()); // count / offsets_count
            assert!(matches!(
                BlackboardSlab::decode_payload(&buf),
                Err(BlackboardError::CorruptSlab(_))
            ));
        }

        // Huge Bytes data_len.
        let mut bomb_data = header(1, 0, 0, 1);
        bomb_data.extend_from_slice(&1u32.to_le_bytes());
        bomb_data.push(b'c');
        bomb_data.push(COL_TAG_BYTES);
        bomb_data.extend_from_slice(&1u32.to_le_bytes()); // offsets_count = 1
        bomb_data.extend_from_slice(&0u32.to_le_bytes()); // offset[0] = 0
        bomb_data.extend_from_slice(&u32::MAX.to_le_bytes()); // data_len
        assert!(matches!(
            BlackboardSlab::decode_payload(&bomb_data),
            Err(BlackboardError::CorruptSlab(_))
        ));
    }

    #[test]
    fn validate_and_decode_reject_duplicate_column_names() {
        let mut slab = sample_slab(1, 0);
        slab.columns
            .push(("ids".to_string(), ColumnData::U64(vec![1, 2, 3])));
        assert!(matches!(
            slab.validate(),
            Err(BlackboardError::CorruptSlab(_))
        ));
        let payload = slab.encode_payload();
        assert!(matches!(
            BlackboardSlab::decode_payload(&payload),
            Err(BlackboardError::CorruptSlab(_))
        ));
    }

    #[test]
    fn validate_and_decode_reject_nul_and_oversized_names() {
        // Exact boundary (MAX_NAME_LEN) is allowed.
        let mut ok = sample_slab(1, 0);
        ok.name = "x".repeat(MAX_NAME_LEN);
        ok.columns[0].0 = "y".repeat(MAX_NAME_LEN);
        assert!(ok.validate().is_ok());

        // Slab name too long.
        let mut long_slab = sample_slab(1, 0);
        long_slab.name = "x".repeat(MAX_NAME_LEN + 1);
        assert!(matches!(
            long_slab.validate(),
            Err(BlackboardError::CorruptSlab(_))
        ));
        assert!(matches!(
            BlackboardSlab::decode_payload(&long_slab.encode_payload()),
            Err(BlackboardError::CorruptSlab(_))
        ));

        // Column name too long.
        let mut long_col = sample_slab(1, 0);
        long_col.columns[0].0 = "y".repeat(MAX_NAME_LEN + 1);
        assert!(matches!(
            long_col.validate(),
            Err(BlackboardError::CorruptSlab(_))
        ));
        assert!(matches!(
            BlackboardSlab::decode_payload(&long_col.encode_payload()),
            Err(BlackboardError::CorruptSlab(_))
        ));

        // NUL byte in slab name.
        let mut nul_slab = sample_slab(1, 0);
        nul_slab.name = "bad\0name".to_string();
        assert!(matches!(
            nul_slab.validate(),
            Err(BlackboardError::CorruptSlab(_))
        ));
        assert!(matches!(
            BlackboardSlab::decode_payload(&nul_slab.encode_payload()),
            Err(BlackboardError::CorruptSlab(_))
        ));

        // NUL byte in column name.
        let mut nul_col = sample_slab(1, 0);
        nul_col.columns[0].0 = "bad\0col".to_string();
        assert!(matches!(
            nul_col.validate(),
            Err(BlackboardError::CorruptSlab(_))
        ));
        assert!(matches!(
            BlackboardSlab::decode_payload(&nul_col.encode_payload()),
            Err(BlackboardError::CorruptSlab(_))
        ));
    }

    #[test]
    fn bytes_column_rejects_invalid_offsets() {
        let bad_cases = vec![
            // Empty offsets with empty data.
            (vec![], vec![]),
            // Non-zero starting offset.
            (vec![1, 1, 2, 2], b"ab".to_vec()),
            // Non-monotonic offsets.
            (vec![0, 3, 2, 3], b"abc".to_vec()),
            // Wrong offsets length (row_count is 3).
            (vec![0, 2, 3], b"abc".to_vec()),
            // Last offset != data.len().
            (vec![0, 1, 2, 4], b"abc".to_vec()),
        ];

        for (offsets, data) in bad_cases {
            let mut slab = sample_slab(1, 0);
            slab.columns[2].1 = ColumnData::Bytes { offsets, data };
            assert!(slab.validate().is_err());
            assert!(BlackboardSlab::decode_payload(&slab.encode_payload()).is_err());
        }
    }

    #[test]
    fn arena_new_with_huge_capacity_does_not_oom() {
        let mut arena = BlackboardArena::new(usize::MAX);
        assert_eq!(arena.max_slots(), usize::MAX);
        assert!(arena.is_empty());
        arena.publish_slab(sample_slab(1, 0)).expect("publish");
        assert_eq!(arena.len(), 1);
    }

    #[test]
    fn list_slabs_in_dir_ignores_non_regular_and_weird_names() {
        let dir = unique_test_dir("list-filter");
        let valid = publish_slab_to_dir(&dir, &sample_slab(1, 2), [0x10; 32]).expect("publish");

        // Weird filenames that match naive prefix/suffix checks.
        for bad in [
            "slab-.glawarrw",
            "slab-foo.glawarrw",
            "slab-123-456.glawarrw",
            "slab-0000000000000001-0000000000000002-extra.glawarrw",
            "slab-000000000000000A-0000000000000002.glawarrw",
            "slab-000000000000000g-0000000000000002.glawarrw",
        ] {
            fs::write(dir.join(bad), b"junk").expect("write bad file");
        }

        // Directory with a canonical slab filename.
        fs::create_dir(dir.join("slab-0000000000000001-0000000000000009.glawarrw"))
            .expect("mkdir bad dir");

        // Symlink pointing to the valid slab file (Unix).
        #[cfg(unix)]
        {
            let link = dir.join("slab-0000000000000001-0000000000000008.glawarrw");
            std::os::unix::fs::symlink(&valid, &link).expect("symlink");
        }

        let listed = list_slabs_in_dir(&dir).expect("list slabs");
        assert_eq!(listed, vec![valid]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn seal_and_open_frame_reject_all_zero_triples_digest() {
        let slab = sample_slab(4, 1);
        assert!(matches!(
            slab.seal_frame([0u8; 32]),
            Err(BlackboardError::CorruptSlab(_))
        ));

        let dir = unique_test_dir("zero-digest-publish");
        assert!(matches!(
            publish_slab_to_dir(&dir, &slab, [0u8; 32]),
            Err(BlackboardError::CorruptSlab(_))
        ));
        let _ = fs::remove_dir_all(&dir);

        // Craft an otherwise valid frame whose header carries an all-zero triples_digest.
        let payload = slab.encode_payload();
        let columnar_digest = crate::canon::sha512_32(&payload);
        let payload_byte_len = payload.len() as u64;
        let header = ArrowEgressHeader {
            magic: ArrowEgressHeader::MAGIC,
            schema_version: ArrowEgressHeader::SCHEMA_VERSION,
            flags: ArrowEgressHeader::FLAG_HAS_NULLS,
            batch_count: 1,
            payload_offset: ArrowEgressHeader::PAYLOAD_OFFSET,
            payload_byte_len,
            total_byte_len: payload_byte_len + ArrowEgressHeader::SIZE as u64 + FRAME_TRAILING_PAD,
            triples_digest: [0u8; 32],
            columnar_digest,
            reserved: [0u8; 24],
        };
        let zero_digest_frame = header.frame_bytes(&payload).expect("frame_bytes");
        assert!(matches!(
            BlackboardSlab::open_frame(&zero_digest_frame),
            Err(BlackboardError::CorruptSlab(_))
        ));
    }

    #[test]
    fn load_slab_from_path_rejects_symlinks_non_regular_files_and_oversized_files() {
        let dir = unique_test_dir("bounded-load");
        let valid = publish_slab_to_dir(&dir, &sample_slab(1, 0), [0x21; 32]).expect("publish");

        // Directory is not a regular file.
        assert!(matches!(
            load_slab_from_path(&dir),
            Err(BlackboardError::Io(_))
        ));

        // Symlink pointing to a valid slab must be rejected.
        #[cfg(unix)]
        {
            let link = dir.join("slab-symlink.glawarrw");
            std::os::unix::fs::symlink(&valid, &link).expect("symlink");
            assert!(matches!(
                load_slab_from_path(&link),
                Err(BlackboardError::Io(_))
            ));
        }

        // File exceeding MAX_SLAB_FILE_BYTES (sparse) must be rejected.
        let oversized = dir.join("slab-oversized.glawarrw");
        {
            let f = fs::File::create(&oversized).expect("create oversized");
            f.set_len(MAX_SLAB_FILE_BYTES + 1).expect("set_len");
        }
        assert!(matches!(
            load_slab_from_path(&oversized),
            Err(BlackboardError::Io(_))
        ));

        // Bounded read helper must also reject files above the configured cap.
        assert!(matches!(
            load_slab_from_path_with_cap(&valid, 64),
            Err(BlackboardError::Io(_))
        ));

        let _ = fs::remove_dir_all(&dir);
    }
}
