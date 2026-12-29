//! Reconciled 768-byte `PccfV2` wire-frame leaf (12 x 64-byte cache lines).
//!
//! Standing: `parse_pccf` length fence (`PCCF_LEN` = 768) and `verify_pccf_v2`
//! SHA-512 root seal check are real; retired 736-byte drafts are rejected.
//! `PccfRefusal::registry_code` reports the canonical `sjira` refusal code
//! `0xE607` (`ERR_PCCFV2_768B_CONSERVATION_MISMATCH`), while `PccfRefusal::code`
//! retains legacy compatibility code `0xE112`. This module is a pure wire-frame
//! leaf (not a [`crate::law::Step`]).
//!
//! # Cache-Line Layout (`0x000..0x300`, 64-byte aligned)
//! - Lines 0..=7 (`0x000..0x200`, 512 B): 8-rung `SHA-512` proof ladder (`8 x 64 B`).
//! - Line 8      (`0x200..0x240`,  64 B): Header & Envelope Identity (`magic = "PCCFV2\0\0"`,
//!   `version = 2`, `engine_profile`, `receipt_profile`, `refusal_code`, `statutory_flags`,
//!   `oid_arc_tail`, `calver_epoch_ordinal`, `cron_tzdb_pin_prefix`).
//! - Line 9      (`0x240..0x280`,  64 B): Integer-Cent Range & Statutory Bounds
//!   (`originated_cents`, `settled_cents`, `platform_fee_cents`, `floor_haircut_cents`,
//!   `admissible_deduction_cents`, `carryforward_cents`).
//! - Line 10     (`0x280..0x2C0`,  64 B): Deontic Lease & Timing Binding
//!   (`cwa_issued_epoch_sec`, `return_cutoff_epoch_sec`, `p28_sil_lease_id`, `odrl_policy_oid_hash`).
//! - Line 11     (`0x2C0..0x300`,  64 B): `envelope_sha512_root` (`SHA-512(raw[0x000..0x2C0])`).

use sha2::{Digest, Sha512};

/// Cache-line width in bytes (64-byte Arrow / AOD2 alignment).
pub const PCCF_CACHE_LINE: usize = 64;
/// Exact reconciled `PccfV2` hot-path frame length (`12 x 64 B = 768 B`).
pub const PCCF_LEN: usize = 768;
/// 8-rung `SHA-512` causal proof ladder span (`8 x 64 B = 512 B`).
pub const PCCF_LADDER_LEN: usize = 512;
/// Header + range + deontic + seal bindings span (`4 x 64 B = 256 B`).
pub const PCCF_BINDINGS_LEN: usize = 256;
/// Retired draft frame length — explicitly rejected (`0xE607`; legacy `code()` = `0xE112`).
pub const RETIRED_PCCF_V1_LEN: usize = 736;

/// Byte offset of Lines 0..=7 (8-rung SHA-512 proof ladder).
pub const OFF_LADDER: usize = 0x000;
/// Byte offset of Line 8 (Header & Envelope Identity).
pub const OFF_HEADER: usize = 0x200;
/// Byte offset of Line 9 (Integer-Cent Range & Statutory Bounds).
pub const OFF_BOUNDS: usize = 0x240;
/// Byte offset of Line 10 (Deontic Lease & Timing Binding).
pub const OFF_DEONTIC: usize = 0x280;
/// Byte offset of Line 11 (Chatman Conservation Seal SHA-512 root).
pub const OFF_ROOT_SEAL: usize = 0x2C0;

/// Line 8 offset of `magic` (`"PCCFV2\0\0"`, 8 B).
pub const OFF_MAGIC: usize = 0x200;
/// Line 8 offset of `version` (`u16` LE, 2 B).
pub const OFF_VERSION: usize = 0x208;
/// Line 8 offset of `engine_profile` (`u8`, 1 B).
pub const OFF_ENGINE_PROFILE: usize = 0x20A;
/// Line 8 offset of `receipt_profile` (`u8`, 1 B).
pub const OFF_RECEIPT_PROFILE: usize = 0x20B;
/// Line 8 offset of `refusal_code` (`u16` LE, 2 B).
pub const OFF_REFUSAL_CODE: usize = 0x20C;
/// Line 8 offset of `statutory_flags` (`u16` LE, 2 B).
pub const OFF_STATUTORY_FLAGS: usize = 0x20E;
/// Line 8 offset of `oid_arc_tail` (`[u8; 16]`, 16 B).
pub const OFF_OID_ARC_TAIL: usize = 0x210;
/// Line 8 offset of `calver_epoch_ordinal` (`u64` LE, 8 B).
pub const OFF_CALVER_ORDINAL: usize = 0x220;
/// Line 8 offset of `cron_tzdb_pin_prefix` (`[u8; 24]`, 24 B).
pub const OFF_CRON_TZDB_PREFIX: usize = 0x228;

/// Line 9 offset of `originated_cents` (`u128` LE, 16 B).
pub const OFF_ORIGINATED_CENTS: usize = 0x240;
/// Line 9 offset of `settled_cents` (`u128` LE, 16 B).
pub const OFF_SETTLED_CENTS: usize = 0x250;
/// Line 9 offset of `platform_fee_cents` (`u64` LE, 8 B).
pub const OFF_PLATFORM_FEE_CENTS: usize = 0x260;
/// Line 9 offset of `floor_haircut_cents` (`u64` LE, 8 B).
pub const OFF_FLOOR_HAIRCUT_CENTS: usize = 0x268;
/// Line 9 offset of `admissible_deduction_cents` (`u64` LE, 8 B).
pub const OFF_ADMISSIBLE_DEDUCTION_CENTS: usize = 0x270;
/// Line 9 offset of `carryforward_cents` (`u64` LE, 8 B).
pub const OFF_CARRYFORWARD_CENTS: usize = 0x278;

/// Line 10 offset of `cwa_issued_epoch_sec` (`i64` LE, 8 B).
pub const OFF_CWA_ISSUED_EPOCH: usize = 0x280;
/// Line 10 offset of `return_cutoff_epoch_sec` (`i64` LE, 8 B).
pub const OFF_RETURN_CUTOFF_EPOCH: usize = 0x288;
/// Line 10 offset of `p28_sil_lease_id` (`u128` LE, 16 B).
pub const OFF_P28_SIL_LEASE_ID: usize = 0x290;
/// Line 10 offset of `odrl_policy_oid_hash` (`[u8; 32]`, 32 B).
pub const OFF_ODRL_POLICY_HASH: usize = 0x2A0;

/// Canonical `PccfV2` header magic (`"PCCFV2\0\0"`).
pub const PCCF_V2_MAGIC: [u8; 8] = *b"PCCFV2\0\0";
/// Canonical `PccfV2` wire version.
pub const PCCF_V2_VERSION: u16 = 2;

/// Engine 1 commercial value/revenue-share profile identifier.
pub const ENGINE_1_COMMERCIAL: u8 = 0x01;
/// Engine 2 zero-toll charitable direct-giving profile identifier.
pub const ENGINE_2_CHARITABLE_DIRECT: u8 = 0x02;

/// Honest Phase-0 receipt profile identifier (`SHA-512-CHAIN-PHASE0`).
pub const RECEIPT_PROFILE_SHA512_PHASE0: u8 = 0x01;
/// Hardware-custodied `CNSA2-NSS` `PQC2` receipt profile identifier.
pub const RECEIPT_PROFILE_PQC2_CNSA2_NSS: u8 = 0x02;
/// Hardware-custodied `EU-NATO-HYBRID` `PQC2` receipt profile identifier.
pub const RECEIPT_PROFILE_PQC2_EU_NATO_HYBRID: u8 = 0x03;

/// Map a 1-byte `PccfV2` receipt profile tag to its canonical 16-bit wire profile ID.
///
/// `0x01` (`SHA-512-CHAIN-PHASE0`) is NOT an NSS wire profile and fails closed with `"0xE820"`.
pub fn receipt_profile_u8_to_wire_u16(tag: u8) -> Result<u16, &'static str> {
    match tag {
        RECEIPT_PROFILE_PQC2_CNSA2_NSS => Ok(0x0014),
        RECEIPT_PROFILE_PQC2_EU_NATO_HYBRID => Ok(0x0015),
        RECEIPT_PROFILE_SHA512_PHASE0 => Err("0xE820"),
        _ => Err("0xE820"),
    }
}

/// Map a canonical 16-bit wire profile ID to its 1-byte `PccfV2` receipt profile tag.
pub fn wire_u16_to_receipt_profile_u8(profile_id: u16) -> Result<u8, &'static str> {
    match profile_id {
        0x0014 => Ok(RECEIPT_PROFILE_PQC2_CNSA2_NSS),
        0x0015 => Ok(RECEIPT_PROFILE_PQC2_EU_NATO_HYBRID),
        _ => Err("0xE820"),
    }
}

/// Enforce profile mutual exclusion between two 16-bit wire profile IDs.
///
/// Returns `Err("0xE820")` if either profile ID is unknown, and `Err("0xE824")` if
/// mutually exclusive profiles (`0x0014` and `0x0015`) are mixed.
pub fn check_profiles_disjoint(a: u16, b: u16) -> Result<(), &'static str> {
    let tag_a = wire_u16_to_receipt_profile_u8(a)?;
    let tag_b = wire_u16_to_receipt_profile_u8(b)?;
    if tag_a != tag_b {
        return Err("0xE824");
    }
    Ok(())
}

/// Statutory flag bit: `PL 119-21` floor/ceiling rule applied.
pub const FLAG_PL119_21_APPLIED: u16 = 1 << 0;
/// Statutory flag bit: `IRC 170(f)(8)` contemporaneous written acknowledgment verified.
pub const FLAG_CWA_170F8_VALID: u16 = 1 << 1;
/// Statutory flag bit: operating non-DAF 501(c)(3) status verified via QLever epoch.
pub const FLAG_NON_DAF_VERIFIED: u16 = 1 << 2;
/// Statutory flag bit: zero intermediary custody (`DIRECT_PRINCIPAL_TO_501C3`).
pub const FLAG_ZERO_CUSTODY: u16 = 1 << 3;
/// Statutory flag bit: `IRC 170(f)(11)` Form 8283 qualified appraisal required and pinned.
pub const FLAG_FORM8283_REQUIRED: u16 = 1 << 4;

const _: () = assert!(PCCF_LADDER_LEN + PCCF_BINDINGS_LEN == PCCF_LEN);
const _: () = assert!(PCCF_LEN == 12 * PCCF_CACHE_LINE);
const _: () = assert!(OFF_ROOT_SEAL + 64 == PCCF_LEN);
const _: () = assert!(core::mem::size_of::<Pccf>() == PCCF_LEN);
const _: () = assert!(core::mem::align_of::<Pccf>() == PCCF_CACHE_LINE);

/// Parsed 64-byte aligned 768-byte `PccfV2` frame.
#[repr(C, align(64))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pccf {
    /// Exact 768 wire bytes (`12 x 64-byte` cache lines).
    pub raw: [u8; PCCF_LEN],
}

impl Default for Pccf {
    fn default() -> Self {
        Self {
            raw: [0u8; PCCF_LEN],
        }
    }
}

/// Append-only typed refusal codes for `PccfV2` parsing and verification
/// (registry code `0xE607`, or `0xE820` for [`Self::DisallowedNssProfile`];
/// legacy `code()` = `0xE112`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PccfRefusal {
    /// Frame length != [`PCCF_LEN`] (includes retired 736-byte drafts).
    BadLength {
        /// Observed length.
        got: usize,
    },
    /// Header magic (`0x200..0x208`) != `PCCFV2\0\0`.
    BadMagic,
    /// Header version (`0x208..0x20A`) != `2`.
    BadVersion {
        /// Observed version.
        got: u16,
    },
    /// Header `engine_profile` (`0x20A`) not in `{0x01, 0x02}`.
    BadEngineProfile {
        /// Observed engine profile.
        got: u8,
    },
    /// Header `receipt_profile` (`0x20B`) not in `0x01..=0x03`.
    BadReceiptProfile {
        /// Observed receipt profile.
        got: u8,
    },
    /// Reserved bits `5..=15` set in `statutory_flags` (`0x20E..0x210`).
    BadStatutoryFlags {
        /// Observed statutory flags.
        got: u16,
    },
    /// Deontic timing window inverted (`return_cutoff_epoch_sec < cwa_issued_epoch_sec`).
    BadTimingWindow {
        /// Observed `cwa_issued_epoch_sec`.
        cwa_issued: i64,
        /// Observed `return_cutoff_epoch_sec`.
        return_cutoff: i64,
    },
    /// Line 11 `SHA-512` envelope root digest mismatch (1-bit tamper detected).
    BadRootDigest,
    /// Line 9 integer-cent conservation violation (`originated_cents == 0`,
    /// `u128` overflow, or component sum != `originated_cents`).
    ConservationMismatch,
    /// Required non-zero envelope field (`envelope_sha512_root`, 8-rung ladder,
    /// `oid_arc_tail`, `p28_sil_lease_id`, or `odrl_policy_oid_hash`) is all-zero.
    ZeroField,
    /// Receipt profile is disallowed on NSS wire paths (e.g. `0x01` Phase-0).
    DisallowedNssProfile,
}

impl PccfRefusal {
    /// Legacy compatibility refusal code (`"0xE112"`).
    ///
    /// Preserved for existing callers and tests asserting `err.code() == "0xE112"`.
    /// In `sjira` `rules/graphlaw/refusal_registry.toml`, `0xE112` is owned by
    /// `ERR_PROOF_ENVELOPE_INVALID` (`RFC-ACRD-0001 §9.1`, with the `cbom_export.py`
    /// `PccfV2` sense previously re-homed to `0xE821`). Prefer [`Self::registry_code`]
    /// (`"0xE607"` / `"0xE820"`) for new `PccfV2` integrations.
    pub const fn code(&self) -> &'static str {
        "0xE112"
    }

    /// Canonical `sjira` refusal registry code (`"0xE607"` =
    /// `ERR_PCCFV2_768B_CONSERVATION_MISMATCH`, spec `S086`; `"0xE820"` for
    /// [`Self::DisallowedNssProfile`]).
    pub const fn registry_code(&self) -> &'static str {
        match self {
            Self::DisallowedNssProfile => "0xE820",
            Self::BadLength { .. }
            | Self::BadMagic
            | Self::BadVersion { .. }
            | Self::BadEngineProfile { .. }
            | Self::BadReceiptProfile { .. }
            | Self::BadStatutoryFlags { .. }
            | Self::BadTimingWindow { .. }
            | Self::BadRootDigest
            | Self::ConservationMismatch
            | Self::ZeroField => "0xE607",
        }
    }
}

/// Structural length fence (`768` bytes exact; rejects retired `736`-byte layout).
pub fn parse_pccf(bytes: &[u8]) -> Result<Pccf, PccfRefusal> {
    if bytes.len() != PCCF_LEN {
        return Err(PccfRefusal::BadLength { got: bytes.len() });
    }
    let mut raw = [0u8; PCCF_LEN];
    raw.copy_from_slice(bytes);
    Ok(Pccf { raw })
}

/// Stamp `PCCFV2\0\0`, version `2` LE, and Line 11 `SHA-512(raw[0x000..0x2C0])`.
pub fn seal_pccf_v2(frame: &mut Pccf) {
    frame.raw[OFF_MAGIC..OFF_MAGIC + 8].copy_from_slice(&PCCF_V2_MAGIC);
    frame.raw[OFF_VERSION..OFF_VERSION + 2].copy_from_slice(&PCCF_V2_VERSION.to_le_bytes());
    let digest = Sha512::digest(&frame.raw[..OFF_ROOT_SEAL]);
    frame.raw[OFF_ROOT_SEAL..PCCF_LEN].copy_from_slice(&digest);
}

fn is_all_zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|&b| b == 0)
}

fn read_u64_le(raw: &[u8; PCCF_LEN], off: usize) -> u64 {
    let mut buf = [0u8; 8];
    buf.copy_from_slice(&raw[off..off + 8]);
    u64::from_le_bytes(buf)
}

fn read_i64_le(raw: &[u8; PCCF_LEN], off: usize) -> i64 {
    let mut buf = [0u8; 8];
    buf.copy_from_slice(&raw[off..off + 8]);
    i64::from_le_bytes(buf)
}

fn read_u128_le(raw: &[u8; PCCF_LEN], off: usize) -> u128 {
    let mut buf = [0u8; 16];
    buf.copy_from_slice(&raw[off..off + 16]);
    u128::from_le_bytes(buf)
}

/// Verify a 768-byte `PccfV2` frame's structure, required non-zero bindings,
/// Line 9 monetary conservation, and `SHA-512` root seal
/// (constant-time digest compare; refusal `0xE607`, legacy `code()` = `0xE112`).
pub fn verify_pccf_v2(bytes: &[u8]) -> Result<Pccf, PccfRefusal> {
    let frame = parse_pccf(bytes)?;
    if frame.raw[OFF_MAGIC..OFF_MAGIC + 8] != PCCF_V2_MAGIC {
        return Err(PccfRefusal::BadMagic);
    }
    let version = u16::from_le_bytes([frame.raw[OFF_VERSION], frame.raw[OFF_VERSION + 1]]);
    if version != PCCF_V2_VERSION {
        return Err(PccfRefusal::BadVersion { got: version });
    }
    if is_all_zero(&frame.raw[OFF_ROOT_SEAL..PCCF_LEN]) {
        return Err(PccfRefusal::ZeroField);
    }
    let expected = Sha512::digest(&frame.raw[..OFF_ROOT_SEAL]);
    if !crate::canon::ct_eq_bytes(&frame.raw[OFF_ROOT_SEAL..PCCF_LEN], &expected) {
        return Err(PccfRefusal::BadRootDigest);
    }
    if is_all_zero(&frame.raw[OFF_LADDER..OFF_LADDER + PCCF_LADDER_LEN])
        || is_all_zero(&frame.raw[OFF_OID_ARC_TAIL..OFF_OID_ARC_TAIL + 16])
        || is_all_zero(&frame.raw[OFF_P28_SIL_LEASE_ID..OFF_P28_SIL_LEASE_ID + 16])
        || is_all_zero(&frame.raw[OFF_ODRL_POLICY_HASH..OFF_ODRL_POLICY_HASH + 32])
    {
        return Err(PccfRefusal::ZeroField);
    }
    let engine_profile = frame.raw[OFF_ENGINE_PROFILE];
    if !matches!(
        engine_profile,
        ENGINE_1_COMMERCIAL | ENGINE_2_CHARITABLE_DIRECT
    ) {
        return Err(PccfRefusal::BadEngineProfile {
            got: engine_profile,
        });
    }
    let receipt_profile = frame.raw[OFF_RECEIPT_PROFILE];
    if !matches!(
        receipt_profile,
        RECEIPT_PROFILE_SHA512_PHASE0..=RECEIPT_PROFILE_PQC2_EU_NATO_HYBRID
    ) {
        return Err(PccfRefusal::BadReceiptProfile {
            got: receipt_profile,
        });
    }
    let statutory_flags = u16::from_le_bytes([
        frame.raw[OFF_STATUTORY_FLAGS],
        frame.raw[OFF_STATUTORY_FLAGS + 1],
    ]);
    const DEFINED_FLAGS_MASK: u16 = FLAG_PL119_21_APPLIED
        | FLAG_CWA_170F8_VALID
        | FLAG_NON_DAF_VERIFIED
        | FLAG_ZERO_CUSTODY
        | FLAG_FORM8283_REQUIRED;
    if (statutory_flags & !DEFINED_FLAGS_MASK) != 0 {
        return Err(PccfRefusal::BadStatutoryFlags {
            got: statutory_flags,
        });
    }
    let originated = read_u128_le(&frame.raw, OFF_ORIGINATED_CENTS);
    let settled = read_u128_le(&frame.raw, OFF_SETTLED_CENTS);
    let platform_fee = u128::from(read_u64_le(&frame.raw, OFF_PLATFORM_FEE_CENTS));
    let floor_haircut = u128::from(read_u64_le(&frame.raw, OFF_FLOOR_HAIRCUT_CENTS));
    let admissible_deduction = u128::from(read_u64_le(&frame.raw, OFF_ADMISSIBLE_DEDUCTION_CENTS));
    let carryforward = u128::from(read_u64_le(&frame.raw, OFF_CARRYFORWARD_CENTS));
    if originated == 0 {
        return Err(PccfRefusal::ConservationMismatch);
    }
    let total_out = settled
        .checked_add(platform_fee)
        .and_then(|s| s.checked_add(floor_haircut))
        .and_then(|s| s.checked_add(admissible_deduction))
        .and_then(|s| s.checked_add(carryforward))
        .ok_or(PccfRefusal::ConservationMismatch)?;
    if total_out != originated {
        return Err(PccfRefusal::ConservationMismatch);
    }
    let cwa_issued = read_i64_le(&frame.raw, OFF_CWA_ISSUED_EPOCH);
    let return_cutoff = read_i64_le(&frame.raw, OFF_RETURN_CUTOFF_EPOCH);
    if return_cutoff < cwa_issued {
        return Err(PccfRefusal::BadTimingWindow {
            cwa_issued,
            return_cutoff,
        });
    }
    Ok(frame)
}

/// Verify a 768-byte `PccfV2` frame for NSS wire admission.
///
/// Calls [`verify_pccf_v2`] and additionally enforces that `receipt_profile` (`0x20B`)
/// maps to an NSS wire profile via [`receipt_profile_u8_to_wire_u16`], rejecting
/// `RECEIPT_PROFILE_SHA512_PHASE0` (`0x01`) with [`PccfRefusal::DisallowedNssProfile`]
/// (`"0xE820"`).
pub fn verify_pccf_v2_nss(bytes: &[u8]) -> Result<Pccf, PccfRefusal> {
    let frame = verify_pccf_v2(bytes)?;
    receipt_profile_u8_to_wire_u16(frame.raw[OFF_RECEIPT_PROFILE])
        .map_err(|_| PccfRefusal::DisallowedNssProfile)?;
    Ok(frame)
}

#[cfg(test)]
mod courts {
    use super::*;

    fn sample_valid_pccf(receipt_profile: u8) -> Pccf {
        let mut f = Pccf::default();
        f.raw[OFF_LADDER..OFF_LADDER + PCCF_LADDER_LEN].fill(0x11);
        f.raw[OFF_ENGINE_PROFILE] = ENGINE_2_CHARITABLE_DIRECT;
        f.raw[OFF_RECEIPT_PROFILE] = receipt_profile;
        let flags = FLAG_PL119_21_APPLIED | FLAG_CWA_170F8_VALID;
        f.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2].copy_from_slice(&flags.to_le_bytes());
        f.raw[OFF_OID_ARC_TAIL..OFF_OID_ARC_TAIL + 16].fill(0x22);
        f.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16]
            .copy_from_slice(&1_000_000u128.to_le_bytes());
        f.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
            .copy_from_slice(&900_000u128.to_le_bytes());
        f.raw[OFF_FLOOR_HAIRCUT_CENTS..OFF_FLOOR_HAIRCUT_CENTS + 8]
            .copy_from_slice(&100_000u64.to_le_bytes());
        f.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
            .copy_from_slice(&1_700_000_000i64.to_le_bytes());
        f.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
            .copy_from_slice(&1_700_086_400i64.to_le_bytes());
        f.raw[OFF_P28_SIL_LEASE_ID..OFF_P28_SIL_LEASE_ID + 16].fill(0x33);
        f.raw[OFF_ODRL_POLICY_HASH..OFF_ODRL_POLICY_HASH + 32].fill(0x44);
        seal_pccf_v2(&mut f);
        f
    }

    #[test]
    fn parse_exact_768() {
        let frame = [0u8; PCCF_LEN];
        assert!(parse_pccf(&frame).is_ok());
    }

    #[test]
    fn parse_retired_736_refuses_0xe112() {
        let err = parse_pccf(&[0u8; RETIRED_PCCF_V1_LEN]).unwrap_err();
        assert_eq!(err, PccfRefusal::BadLength { got: 736 });
        assert_eq!(err.code(), "0xE112");
    }

    #[test]
    fn seal_and_verify_768_rejects_1bit_flip() {
        let f = sample_valid_pccf(RECEIPT_PROFILE_SHA512_PHASE0);
        assert!(verify_pccf_v2(&f.raw).is_ok());
        let mut flipped = f.raw;
        flipped[OFF_BOUNDS] ^= 0x01;
        assert_eq!(
            verify_pccf_v2(&flipped).unwrap_err(),
            PccfRefusal::BadRootDigest
        );
    }

    #[test]
    fn registry_code_maps_to_0xe607_and_preserves_legacy_0xe112() {
        let variants = [
            PccfRefusal::BadLength {
                got: RETIRED_PCCF_V1_LEN,
            },
            PccfRefusal::BadMagic,
            PccfRefusal::BadVersion { got: 1 },
            PccfRefusal::BadEngineProfile { got: 0x00 },
            PccfRefusal::BadReceiptProfile { got: 0x04 },
            PccfRefusal::BadStatutoryFlags { got: 1 << 5 },
            PccfRefusal::BadTimingWindow {
                cwa_issued: 10,
                return_cutoff: 9,
            },
            PccfRefusal::BadRootDigest,
            PccfRefusal::ConservationMismatch,
            PccfRefusal::ZeroField,
        ];
        for err in variants {
            assert_eq!(err.registry_code(), "0xE607");
            assert_eq!(err.code(), "0xE112");
        }
        assert_eq!(PccfRefusal::DisallowedNssProfile.registry_code(), "0xE820");
        const CODE: &str = PccfRefusal::BadRootDigest.registry_code();
        assert_eq!(CODE, "0xE607");
    }

    #[test]
    fn all_zero_768_and_zero_required_fields_are_rejected() {
        let zero_frame = [0u8; PCCF_LEN];
        let err = verify_pccf_v2(&zero_frame).unwrap_err();
        assert_eq!(err, PccfRefusal::BadMagic);
        assert_eq!(err.registry_code(), "0xE607");
        assert_eq!(verify_pccf_v2_nss(&zero_frame).unwrap_err(), err);

        // Zeroed envelope_sha512_root with valid magic/version
        let mut zero_root = sample_valid_pccf(RECEIPT_PROFILE_PQC2_CNSA2_NSS);
        zero_root.raw[OFF_ROOT_SEAL..PCCF_LEN].fill(0);
        let err = verify_pccf_v2(&zero_root.raw).unwrap_err();
        assert_eq!(err, PccfRefusal::ZeroField);
        assert_eq!(err.registry_code(), "0xE607");

        // Zeroed ladder, oid_arc_tail, p28_sil_lease_id, odrl_policy_oid_hash
        for (start, end) in [
            (OFF_LADDER, OFF_LADDER + PCCF_LADDER_LEN),
            (OFF_OID_ARC_TAIL, OFF_OID_ARC_TAIL + 16),
            (OFF_P28_SIL_LEASE_ID, OFF_P28_SIL_LEASE_ID + 16),
            (OFF_ODRL_POLICY_HASH, OFF_ODRL_POLICY_HASH + 32),
        ] {
            let mut f = sample_valid_pccf(RECEIPT_PROFILE_PQC2_CNSA2_NSS);
            f.raw[start..end].fill(0);
            seal_pccf_v2(&mut f);
            let err = verify_pccf_v2(&f.raw).unwrap_err();
            assert_eq!(err, PccfRefusal::ZeroField, "range {start:#x}..{end:#x}");
            assert_eq!(err.registry_code(), "0xE607");
        }
    }

    #[test]
    fn line9_conservation_and_overflow_checks() {
        // settled_cents > originated_cents -> 0xE607 ConservationMismatch
        let mut over = sample_valid_pccf(RECEIPT_PROFILE_PQC2_CNSA2_NSS);
        over.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
            .copy_from_slice(&1_000_001u128.to_le_bytes());
        seal_pccf_v2(&mut over);
        let err = verify_pccf_v2(&over.raw).unwrap_err();
        assert_eq!(err, PccfRefusal::ConservationMismatch);
        assert_eq!(err.registry_code(), "0xE607");

        // originated_cents == 0 -> 0xE607 ConservationMismatch
        let mut zero_orig = sample_valid_pccf(RECEIPT_PROFILE_PQC2_CNSA2_NSS);
        zero_orig.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16].fill(0);
        zero_orig.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16].fill(0);
        zero_orig.raw[OFF_FLOOR_HAIRCUT_CENTS..OFF_FLOOR_HAIRCUT_CENTS + 8].fill(0);
        seal_pccf_v2(&mut zero_orig);
        let err = verify_pccf_v2(&zero_orig.raw).unwrap_err();
        assert_eq!(err, PccfRefusal::ConservationMismatch);
        assert_eq!(err.registry_code(), "0xE607");

        // u128 overflow in component sum -> 0xE607 ConservationMismatch
        let mut overflow = sample_valid_pccf(RECEIPT_PROFILE_PQC2_CNSA2_NSS);
        overflow.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16]
            .copy_from_slice(&u128::MAX.to_le_bytes());
        overflow.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
            .copy_from_slice(&u128::MAX.to_le_bytes());
        overflow.raw[OFF_PLATFORM_FEE_CENTS..OFF_PLATFORM_FEE_CENTS + 8]
            .copy_from_slice(&1u64.to_le_bytes());
        seal_pccf_v2(&mut overflow);
        let err = verify_pccf_v2(&overflow.raw).unwrap_err();
        assert_eq!(err, PccfRefusal::ConservationMismatch);
        assert_eq!(err.registry_code(), "0xE607");
    }

    #[test]
    fn verify_pccf_v2_nss_enforces_profile_and_accepts_0x02() {
        let phase0 = sample_valid_pccf(RECEIPT_PROFILE_SHA512_PHASE0);
        assert!(verify_pccf_v2(&phase0.raw).is_ok());
        let err = verify_pccf_v2_nss(&phase0.raw).unwrap_err();
        assert_eq!(err, PccfRefusal::DisallowedNssProfile);
        assert_eq!(err.registry_code(), "0xE820");

        let nss_02 = sample_valid_pccf(RECEIPT_PROFILE_PQC2_CNSA2_NSS);
        let verified = verify_pccf_v2_nss(&nss_02.raw).expect("valid NSS 0x02 frame must pass");
        assert_eq!(verified, nss_02);
    }

    #[test]
    fn profile_tag_wire_codec_roundtrip_and_refusals() {
        assert_eq!(receipt_profile_u8_to_wire_u16(0x02), Ok(0x0014));
        assert_eq!(receipt_profile_u8_to_wire_u16(0x03), Ok(0x0015));
        assert_eq!(wire_u16_to_receipt_profile_u8(0x0014), Ok(0x02));
        assert_eq!(wire_u16_to_receipt_profile_u8(0x0015), Ok(0x03));

        // Round-trip
        for tag in [0x02u8, 0x03u8] {
            let wire = receipt_profile_u8_to_wire_u16(tag).unwrap();
            assert_eq!(wire_u16_to_receipt_profile_u8(wire), Ok(tag));
        }

        // PHASE0 is NOT an NSS wire profile
        assert_eq!(receipt_profile_u8_to_wire_u16(0x01), Err("0xE820"));
        // Unknown tags / profile IDs
        assert_eq!(receipt_profile_u8_to_wire_u16(0x00), Err("0xE820"));
        assert_eq!(receipt_profile_u8_to_wire_u16(0x04), Err("0xE820"));
        assert_eq!(wire_u16_to_receipt_profile_u8(0x0000), Err("0xE820"));
        assert_eq!(wire_u16_to_receipt_profile_u8(0x0016), Err("0xE820"));

        // Disjointness check
        assert_eq!(check_profiles_disjoint(0x0014, 0x0014), Ok(()));
        assert_eq!(check_profiles_disjoint(0x0015, 0x0015), Ok(()));
        assert_eq!(check_profiles_disjoint(0x0014, 0x0015), Err("0xE824"));
        assert_eq!(check_profiles_disjoint(0x0015, 0x0014), Err("0xE824"));
        assert_eq!(check_profiles_disjoint(0x0014, 0x0099), Err("0xE820"));
        assert_eq!(check_profiles_disjoint(0x0099, 0x0015), Err("0xE820"));
    }
}
