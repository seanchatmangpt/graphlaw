//! PCCf surface court: 64-byte aligned 768-byte `PccfV2` leaf, zero fake admission stub,
//! and fail-closed `0xE112` rejection of retired 736-byte drafts and 1-bit tampers.

use graphlaw::pccf::{
    ENGINE_2_CHARITABLE_DIRECT, FLAG_CWA_170F8_VALID, FLAG_NON_DAF_VERIFIED, FLAG_PL119_21_APPLIED,
    FLAG_ZERO_CUSTODY, OFF_ADMISSIBLE_DEDUCTION_CENTS, OFF_CWA_ISSUED_EPOCH, OFF_ENGINE_PROFILE,
    OFF_FLOOR_HAIRCUT_CENTS, OFF_ORIGINATED_CENTS, OFF_PLATFORM_FEE_CENTS, OFF_RECEIPT_PROFILE,
    OFF_RETURN_CUTOFF_EPOCH, OFF_SETTLED_CENTS, OFF_STATUTORY_FLAGS, PCCF_CACHE_LINE, PCCF_LEN,
    Pccf, PccfRefusal, RECEIPT_PROFILE_SHA512_PHASE0, RETIRED_PCCF_V1_LEN, parse_pccf,
    seal_pccf_v2, verify_pccf_v2,
};

const SRC: &str = include_str!("../src/pccf.rs");

#[test]
fn source_has_no_admit_stub() {
    assert!(!SRC.contains("pub fn admit_"), "admit stub resurfaced");
    assert!(
        !SRC.contains("NotImplemented("),
        "NotImplemented refusal resurfaced"
    );
    assert!(!SRC.contains("FAKE-ALIVE"), "FAKE-ALIVE marker resurfaced");
}

#[test]
fn parse_exact_768_is_ok_and_64b_aligned() {
    assert_eq!(core::mem::size_of::<Pccf>(), 768);
    assert_eq!(core::mem::align_of::<Pccf>(), PCCF_CACHE_LINE);
    let parsed = parse_pccf(&[0u8; PCCF_LEN]).expect("exact 768-byte buffer must parse");
    assert_eq!(parsed.raw.len(), PCCF_LEN);
    assert_eq!(parsed, Pccf::default());
}

#[test]
fn retired_736_byte_layout_refuses_0xe112() {
    let err = parse_pccf(&[0u8; RETIRED_PCCF_V1_LEN]).unwrap_err();
    assert_eq!(err, PccfRefusal::BadLength { got: 736 });
    assert_eq!(err.code(), "0xE112");
}

#[test]
fn parse_ten_bytes_refuses_bad_length() {
    let err = parse_pccf(&[0u8; 10]).unwrap_err();
    assert_eq!(err, PccfRefusal::BadLength { got: 10 });
    assert_eq!(err.code(), "0xE112");
}

#[test]
fn seal_and_verify_12_cache_line_pccf_v2_c3_envelope_and_1bit_tamper() {
    let mut frame = Pccf::default();
    frame.raw[OFF_ENGINE_PROFILE] = ENGINE_2_CHARITABLE_DIRECT;
    frame.raw[OFF_RECEIPT_PROFILE] = RECEIPT_PROFILE_SHA512_PHASE0;
    let flags =
        FLAG_PL119_21_APPLIED | FLAG_CWA_170F8_VALID | FLAG_NON_DAF_VERIFIED | FLAG_ZERO_CUSTODY;
    frame.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2].copy_from_slice(&flags.to_le_bytes());
    // Worked GW-C3-01 example: $2,000,000 cash -> $100,000 floor, $1,900,000 admissible, $0 fee
    frame.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16]
        .copy_from_slice(&200_000_000u128.to_le_bytes());
    frame.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
        .copy_from_slice(&200_000_000u128.to_le_bytes());
    frame.raw[OFF_PLATFORM_FEE_CENTS..OFF_PLATFORM_FEE_CENTS + 8]
        .copy_from_slice(&0u64.to_le_bytes());
    frame.raw[OFF_FLOOR_HAIRCUT_CENTS..OFF_FLOOR_HAIRCUT_CENTS + 8]
        .copy_from_slice(&10_000_000u64.to_le_bytes());
    frame.raw[OFF_ADMISSIBLE_DEDUCTION_CENTS..OFF_ADMISSIBLE_DEDUCTION_CENTS + 8]
        .copy_from_slice(&190_000_000u64.to_le_bytes());
    frame.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
        .copy_from_slice(&1_797_379_200i64.to_le_bytes());
    frame.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
        .copy_from_slice(&1_807_747_200i64.to_le_bytes());

    seal_pccf_v2(&mut frame);
    let verified = verify_pccf_v2(&frame.raw).expect("valid 768B PccfV2 must verify");
    assert_eq!(verified, frame);

    let mut tampered = frame.raw;
    tampered[0x140] ^= 0x01; // 1-bit flip in Rung 5 (PL 119-21 witness)
    let err = verify_pccf_v2(&tampered).unwrap_err();
    assert_eq!(err, PccfRefusal::BadRootDigest);
    assert_eq!(err.code(), "0xE112");
}

#[test]
fn red_witness_736_gate() {
    let err = parse_pccf(&[0u8; RETIRED_PCCF_V1_LEN]).unwrap_err();
    assert_eq!(err.code(), "0xE112");
    if std::env::var_os("PCCF_RED_WITNESS_736").is_some() {
        eprintln!(
            "{}: retired 736-byte PCCf layout rejected ({err:?})",
            err.code()
        );
        std::process::exit(3);
    }
}
