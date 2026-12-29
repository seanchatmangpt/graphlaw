//! Joe Armstrong-style JTBD cross-product benchmark court for 768-byte PCCF
//! frames, proof leases, and receipted quarantine gates.
//!
//! Covers all 9 frame/lease cells:
//! `{pccf_valid_768, pccf_retired_736, pccf_flipped_seal_bit,
//!   pccf_bad_engine_profile, pccf_bad_receipt_profile,
//!   pccf_bad_statutory_flags, pccf_inverted_timing_window,
//!   lease_match, lease_mismatch}`
//! crossed with quarantine admission outcomes `{admitted, shape_violation}`
//! (18 cells total), asserting exact typed refusals, clean passes, and
//! elapsed microseconds per cell via `std::time::Instant`.

use std::time::Instant;

use graphlaw::attest::lease_digest;
use graphlaw::dialect::Dialect;
use graphlaw::pccf::{
    ENGINE_1_COMMERCIAL, ENGINE_2_CHARITABLE_DIRECT, FLAG_CWA_170F8_VALID, FLAG_NON_DAF_VERIFIED,
    FLAG_PL119_21_APPLIED, FLAG_ZERO_CUSTODY, OFF_BOUNDS, OFF_CWA_ISSUED_EPOCH, OFF_ENGINE_PROFILE,
    OFF_FLOOR_HAIRCUT_CENTS, OFF_LADDER, OFF_MAGIC, OFF_ODRL_POLICY_HASH, OFF_OID_ARC_TAIL,
    OFF_ORIGINATED_CENTS, OFF_P28_SIL_LEASE_ID, OFF_RECEIPT_PROFILE, OFF_RETURN_CUTOFF_EPOCH,
    OFF_ROOT_SEAL, OFF_SETTLED_CENTS, OFF_STATUTORY_FLAGS, OFF_VERSION, PCCF_LADDER_LEN, PCCF_LEN,
    Pccf, PccfRefusal, RECEIPT_PROFILE_SHA512_PHASE0, RETIRED_PCCF_V1_LEN, parse_pccf,
    seal_pccf_v2, verify_pccf_v2,
};
use graphlaw::proof_lease::{ProofLeaseError, lease_digest_source, verify_leased_proof};
use graphlaw::quarantine::{RefusedKind, ShapesDialect, Verdict, admit};

const LEASE_SOURCE: &str = "\
@prefix : <http://example.org/> .
:Socrates a :Human .
";

const LEASE_PROOF: &str = "\
@prefix : <http://example.org/> .
@prefix pe: <https://eyereasoner.github.io/pe#> .

:Socrates a :Human .

{ :Socrates a :Human } pe:fact \"leased.n3\" .
";

const OTHER_SOURCE_BYTES: &[u8] = b"@prefix : <http://example.org/> .\n:Plato a :Man .\n";

const QUARANTINE_SHAPES_TTL: &str = "\
@prefix : <http://example.org/> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

:HumanShape a sh:NodeShape ;
    sh:targetClass :Human ;
    sh:property [
        sh:path :name ;
        sh:minCount 1 ;
        sh:datatype xsd:string ;
    ] .
";

const QUARANTINE_VALID_DATA_TTL: &str = "\
@prefix : <http://example.org/> .
:Socrates a :Human ;
    :name \"Socrates\" .
";

const QUARANTINE_VIOLATION_DATA_TTL: &str = "\
@prefix : <http://example.org/> .
:Socrates a :Human .
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GateCase {
    PccfValid768,
    PccfRetired736,
    PccfFlippedSealBit,
    PccfBadEngineProfile,
    PccfBadReceiptProfile,
    PccfBadStatutoryFlags,
    PccfInvertedTimingWindow,
    LeaseMatch,
    LeaseMismatch,
}

impl GateCase {
    const ALL: [Self; 9] = [
        Self::PccfValid768,
        Self::PccfRetired736,
        Self::PccfFlippedSealBit,
        Self::PccfBadEngineProfile,
        Self::PccfBadReceiptProfile,
        Self::PccfBadStatutoryFlags,
        Self::PccfInvertedTimingWindow,
        Self::LeaseMatch,
        Self::LeaseMismatch,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::PccfValid768 => "pccf_valid_768",
            Self::PccfRetired736 => "pccf_retired_736",
            Self::PccfFlippedSealBit => "pccf_flipped_seal_bit",
            Self::PccfBadEngineProfile => "pccf_bad_engine_profile",
            Self::PccfBadReceiptProfile => "pccf_bad_receipt_profile",
            Self::PccfBadStatutoryFlags => "pccf_bad_statutory_flags",
            Self::PccfInvertedTimingWindow => "pccf_inverted_timing_window",
            Self::LeaseMatch => "lease_match",
            Self::LeaseMismatch => "lease_mismatch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuarantineCase {
    Admitted,
    ShapeViolation,
}

impl QuarantineCase {
    const ALL: [Self; 2] = [Self::Admitted, Self::ShapeViolation];

    const fn label(self) -> &'static str {
        match self {
            Self::Admitted => "quarantine_admitted",
            Self::ShapeViolation => "quarantine_shape_violation",
        }
    }
}

fn build_valid_pccf() -> Pccf {
    let mut frame = Pccf::default();
    frame.raw[OFF_LADDER..OFF_LADDER + PCCF_LADDER_LEN].fill(0x11);
    frame.raw[OFF_ENGINE_PROFILE] = ENGINE_2_CHARITABLE_DIRECT;
    frame.raw[OFF_RECEIPT_PROFILE] = RECEIPT_PROFILE_SHA512_PHASE0;
    let flags =
        FLAG_PL119_21_APPLIED | FLAG_CWA_170F8_VALID | FLAG_NON_DAF_VERIFIED | FLAG_ZERO_CUSTODY;
    frame.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2].copy_from_slice(&flags.to_le_bytes());
    frame.raw[OFF_OID_ARC_TAIL..OFF_OID_ARC_TAIL + 16].fill(0x22);
    frame.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16]
        .copy_from_slice(&1_000_000_u128.to_le_bytes());
    frame.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
        .copy_from_slice(&900_000_u128.to_le_bytes());
    frame.raw[OFF_FLOOR_HAIRCUT_CENTS..OFF_FLOOR_HAIRCUT_CENTS + 8]
        .copy_from_slice(&100_000_u64.to_le_bytes());
    frame.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
        .copy_from_slice(&1_700_000_000_i64.to_le_bytes());
    frame.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
        .copy_from_slice(&1_700_086_400_i64.to_le_bytes());
    frame.raw[OFF_P28_SIL_LEASE_ID..OFF_P28_SIL_LEASE_ID + 16].fill(0x33);
    frame.raw[OFF_ODRL_POLICY_HASH..OFF_ODRL_POLICY_HASH + 32].fill(0x44);
    seal_pccf_v2(&mut frame);
    frame
}

fn verify_gate_case(case: GateCase) -> bool {
    match case {
        GateCase::PccfValid768 => {
            let frame = build_valid_pccf();
            let parsed = parse_pccf(&frame.raw).expect("valid 768B frame must parse");
            assert_eq!(parsed, frame);
            let verified = verify_pccf_v2(&frame.raw).expect("valid 768B frame must verify");
            assert_eq!(verified, frame);
            true
        }
        GateCase::PccfRetired736 => {
            let retired = [0u8; RETIRED_PCCF_V1_LEN];
            let parse_err = parse_pccf(&retired).expect_err("736B frame must refuse parse");
            assert_eq!(parse_err, PccfRefusal::BadLength { got: 736 });
            assert_eq!(parse_err.code(), "0xE112");
            let verify_err = verify_pccf_v2(&retired).expect_err("736B frame must refuse verify");
            assert_eq!(verify_err, PccfRefusal::BadLength { got: 736 });
            assert_eq!(verify_err.code(), "0xE112");
            false
        }
        GateCase::PccfFlippedSealBit => {
            let mut frame = build_valid_pccf();
            frame.raw[OFF_BOUNDS] ^= 0x01;
            let err = verify_pccf_v2(&frame.raw).expect_err("1-bit payload flip must refuse");
            assert_eq!(err, PccfRefusal::BadRootDigest);
            assert_eq!(err.code(), "0xE112");

            let mut seal_flipped = build_valid_pccf();
            seal_flipped.raw[OFF_ROOT_SEAL] ^= 0x01;
            let seal_err =
                verify_pccf_v2(&seal_flipped.raw).expect_err("1-bit seal flip must refuse");
            assert_eq!(seal_err, PccfRefusal::BadRootDigest);
            assert_eq!(seal_err.code(), "0xE112");
            false
        }
        GateCase::PccfBadEngineProfile => {
            let mut frame = build_valid_pccf();
            frame.raw[OFF_ENGINE_PROFILE] = 0x7F;
            seal_pccf_v2(&mut frame);
            let err = verify_pccf_v2(&frame.raw).expect_err("bad engine_profile must refuse");
            assert_eq!(err, PccfRefusal::BadEngineProfile { got: 0x7F });
            assert_eq!(err.code(), "0xE112");
            false
        }
        GateCase::PccfBadReceiptProfile => {
            let mut frame = build_valid_pccf();
            frame.raw[OFF_RECEIPT_PROFILE] = 0x04;
            seal_pccf_v2(&mut frame);
            let err = verify_pccf_v2(&frame.raw).expect_err("bad receipt_profile must refuse");
            assert_eq!(err, PccfRefusal::BadReceiptProfile { got: 0x04 });
            assert_eq!(err.code(), "0xE112");
            false
        }
        GateCase::PccfBadStatutoryFlags => {
            let bad_flags: u16 = 1 << 5;
            let mut frame = build_valid_pccf();
            frame.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2]
                .copy_from_slice(&bad_flags.to_le_bytes());
            seal_pccf_v2(&mut frame);
            let err = verify_pccf_v2(&frame.raw).expect_err("reserved statutory flag must refuse");
            assert_eq!(err, PccfRefusal::BadStatutoryFlags { got: bad_flags });
            assert_eq!(err.code(), "0xE112");
            false
        }
        GateCase::PccfInvertedTimingWindow => {
            let cwa_issued: i64 = 1_700_086_400;
            let return_cutoff: i64 = 1_700_086_399;
            let mut frame = build_valid_pccf();
            frame.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
                .copy_from_slice(&cwa_issued.to_le_bytes());
            frame.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
                .copy_from_slice(&return_cutoff.to_le_bytes());
            seal_pccf_v2(&mut frame);
            let err = verify_pccf_v2(&frame.raw).expect_err("inverted timing window must refuse");
            assert_eq!(
                err,
                PccfRefusal::BadTimingWindow {
                    cwa_issued,
                    return_cutoff,
                }
            );
            assert_eq!(err.code(), "0xE112");
            false
        }
        GateCase::LeaseMatch => {
            let digest = lease_digest_source(LEASE_SOURCE);
            let report = verify_leased_proof(&digest, LEASE_SOURCE, LEASE_PROOF, "leased.n3")
                .expect("matching lease must pass");
            assert!(report.valid(), "{:?}", report.failures);
            true
        }
        GateCase::LeaseMismatch => {
            let expected_source_digest = lease_digest_source(LEASE_SOURCE);
            let wrong_lease = lease_digest(OTHER_SOURCE_BYTES);
            let err = verify_leased_proof(&wrong_lease, LEASE_SOURCE, LEASE_PROOF, "leased.n3")
                .expect_err("mismatched lease must refuse before checking");
            assert_eq!(
                err,
                ProofLeaseError::LeaseDigestMismatch {
                    lease_digest: wrong_lease,
                    source_digest: expected_source_digest,
                }
            );
            false
        }
    }
}

fn verify_quarantine_case(case: QuarantineCase) -> (bool, Option<[u8; 32]>) {
    let data = match case {
        QuarantineCase::Admitted => QUARANTINE_VALID_DATA_TTL,
        QuarantineCase::ShapeViolation => QUARANTINE_VIOLATION_DATA_TTL,
    };
    let verdict = admit(
        data,
        Dialect::Turtle,
        QUARANTINE_SHAPES_TTL,
        &ShapesDialect::Shacl,
    );
    match (case, verdict) {
        (QuarantineCase::Admitted, Verdict::Admitted { receipt_sha512 }) => {
            assert_ne!(
                receipt_sha512, [0u8; 32],
                "admitted receipt must be non-zero"
            );
            (true, Some(receipt_sha512))
        }
        (QuarantineCase::ShapeViolation, Verdict::Refused { kind, details }) => {
            assert_eq!(kind, RefusedKind::ShapeViolation);
            assert!(!details.is_empty(), "refusal must carry details");
            (false, None)
        }
        (expected, got) => {
            panic!("unexpected quarantine verdict for {expected:?}: {got:?}");
        }
    }
}

struct CellTiming {
    gate: &'static str,
    quarantine: &'static str,
    gate_passed: bool,
    quarantine_passed: bool,
    elapsed_us: u128,
}

#[test]
fn jtbd_pccf_lease_quarantine_cross_product_matrix() {
    let mut results = Vec::with_capacity(GateCase::ALL.len() * QuarantineCase::ALL.len());
    let mut admitted_receipt: Option<[u8; 32]> = None;

    for gate in GateCase::ALL {
        for quarantine in QuarantineCase::ALL {
            let started = Instant::now();
            let gate_passed = verify_gate_case(gate);
            let (quarantine_passed, receipt) = verify_quarantine_case(quarantine);
            let elapsed_us = started.elapsed().as_micros();

            if let Some(digest) = receipt {
                // Assert deterministic `receipt_sha512` across all admitted cells.
                match admitted_receipt {
                    None => admitted_receipt = Some(digest),
                    Some(first) => assert_eq!(
                        digest, first,
                        "admitted receipt must be deterministic across cells"
                    ),
                }
            }

            let expected_gate_pass = matches!(gate, GateCase::PccfValid768 | GateCase::LeaseMatch);
            assert_eq!(
                gate_passed,
                expected_gate_pass,
                "unexpected gate outcome for {}",
                gate.label()
            );

            let expected_quarantine_pass = matches!(quarantine, QuarantineCase::Admitted);
            assert_eq!(
                quarantine_passed,
                expected_quarantine_pass,
                "unexpected quarantine outcome for {}",
                quarantine.label()
            );

            results.push(CellTiming {
                gate: gate.label(),
                quarantine: quarantine.label(),
                gate_passed,
                quarantine_passed,
                elapsed_us,
            });
        }
    }

    assert_eq!(
        results.len(),
        18,
        "matrix must execute all 9x2=18 cross-product cells"
    );

    println!("gate\tquarantine\tgate_ok\tquarantine_ok\telapsed_us");
    for row in &results {
        println!(
            "{}\t{}\t{}\t{}\t{}",
            row.gate, row.quarantine, row.gate_passed, row.quarantine_passed, row.elapsed_us
        );
    }
}

#[test]
fn pccf_every_byte_flip_and_length_fence_refuse() {
    let valid = build_valid_pccf();

    // Every single byte offset 0..768 flipped must fail with the exact refusal code.
    for offset in 0..PCCF_LEN {
        let mut flipped = valid.raw;
        flipped[offset] ^= 0x01;
        let err = verify_pccf_v2(&flipped)
            .unwrap_err_or_else(|| panic!("flip at byte {offset:#x} was silently accepted"));
        assert_eq!(
            err.code(),
            "0xE112",
            "wrong refusal code at byte {offset:#x}"
        );
        let expected = if (OFF_MAGIC..OFF_MAGIC + 8).contains(&offset) {
            PccfRefusal::BadMagic
        } else if (OFF_VERSION..OFF_VERSION + 2).contains(&offset) {
            let got = u16::from_le_bytes([flipped[OFF_VERSION], flipped[OFF_VERSION + 1]]);
            PccfRefusal::BadVersion { got }
        } else {
            PccfRefusal::BadRootDigest
        };
        assert_eq!(err, expected, "wrong refusal variant at byte {offset:#x}");
    }

    // Truncated (767B) and trailing-byte (769B) frames must fail both entry points identically.
    for bad_len in [0usize, 735, RETIRED_PCCF_V1_LEN, PCCF_LEN - 1, PCCF_LEN + 1] {
        let buf = vec![0u8; bad_len];
        assert_eq!(
            parse_pccf(&buf).expect_err("bad length must fail parse_pccf"),
            PccfRefusal::BadLength { got: bad_len }
        );
        assert_eq!(
            verify_pccf_v2(&buf).expect_err("bad length must fail verify_pccf_v2"),
            PccfRefusal::BadLength { got: bad_len }
        );
    }
}

trait UnwrapErrOrElse<E> {
    fn unwrap_err_or_else(self, f: impl FnOnce() -> E) -> E;
}

impl<T, E> UnwrapErrOrElse<E> for Result<T, E> {
    fn unwrap_err_or_else(self, f: impl FnOnce() -> E) -> E {
        match self {
            Ok(_) => f(),
            Err(e) => e,
        }
    }
}

#[test]
fn pccf_semantic_boundaries_and_overflow_safe_timing() {
    // Valid Engine 1 frame passes.
    let mut e1 = build_valid_pccf();
    e1.raw[OFF_ENGINE_PROFILE] = ENGINE_1_COMMERCIAL;
    seal_pccf_v2(&mut e1);
    let verified = verify_pccf_v2(&e1.raw).expect("valid Engine 1 frame must verify");
    assert_eq!(verified, e1);
    assert_eq!(verified.raw[OFF_ENGINE_PROFILE], ENGINE_1_COMMERCIAL);

    // Invalid engine_profile values when re-sealed.
    for bad_engine in [0x00u8, 0x03, 0xFF] {
        let mut f = build_valid_pccf();
        f.raw[OFF_ENGINE_PROFILE] = bad_engine;
        seal_pccf_v2(&mut f);
        assert_eq!(
            verify_pccf_v2(&f.raw).expect_err("bad engine profile must refuse"),
            PccfRefusal::BadEngineProfile { got: bad_engine }
        );
    }

    // Invalid receipt_profile values when re-sealed.
    for bad_receipt in [0x00u8, 0x04, 0xFF] {
        let mut f = build_valid_pccf();
        f.raw[OFF_RECEIPT_PROFILE] = bad_receipt;
        seal_pccf_v2(&mut f);
        assert_eq!(
            verify_pccf_v2(&f.raw).expect_err("bad receipt profile must refuse"),
            PccfRefusal::BadReceiptProfile { got: bad_receipt }
        );
    }

    // Every reserved statutory flag bit 5..=15 must refuse.
    for bit in 5..16 {
        let bad_flags: u16 = 1u16 << bit;
        let mut f = build_valid_pccf();
        f.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2]
            .copy_from_slice(&bad_flags.to_le_bytes());
        seal_pccf_v2(&mut f);
        assert_eq!(
            verify_pccf_v2(&f.raw).expect_err("reserved statutory flag must refuse"),
            PccfRefusal::BadStatutoryFlags { got: bad_flags }
        );
    }

    // Extreme i64::MAX / i64::MIN timing inversion must not overflow/underflow.
    let mut extreme = build_valid_pccf();
    extreme.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
        .copy_from_slice(&i64::MAX.to_le_bytes());
    extreme.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
        .copy_from_slice(&i64::MIN.to_le_bytes());
    seal_pccf_v2(&mut extreme);
    assert_eq!(
        verify_pccf_v2(&extreme.raw).expect_err("extreme inverted timing must refuse"),
        PccfRefusal::BadTimingWindow {
            cwa_issued: i64::MAX,
            return_cutoff: i64::MIN,
        }
    );

    // Equal timestamps (zero-duration window) are allowed by contract.
    let mut equal = build_valid_pccf();
    equal.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
        .copy_from_slice(&1_700_000_000_i64.to_le_bytes());
    equal.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
        .copy_from_slice(&1_700_000_000_i64.to_le_bytes());
    seal_pccf_v2(&mut equal);
    let verified = verify_pccf_v2(&equal.raw).expect("zero-duration timing window must verify");
    assert_eq!(verified, equal);
    assert_eq!(
        &verified.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8],
        &1_700_000_000_i64.to_le_bytes()
    );
    assert_eq!(
        &verified.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8],
        &1_700_000_000_i64.to_le_bytes()
    );
}

#[test]
fn proof_lease_canonical_hex_and_single_bit_sensitivity() {
    let valid_digest = lease_digest_source(LEASE_SOURCE);

    // Uppercase, whitespace-padded, truncated, extended, non-hex must all refuse.
    let bad_digests = [
        valid_digest.to_ascii_uppercase(),
        format!(" {valid_digest}"),
        format!("{valid_digest}\n"),
        valid_digest[..63].to_string(),
        format!("{valid_digest}0"),
        format!("{}g", &valid_digest[..63]),
    ];
    for bad in &bad_digests {
        let err = verify_leased_proof(bad, LEASE_SOURCE, LEASE_PROOF, "leased.n3")
            .expect_err("non-canonical lease digest must refuse");
        assert_eq!(
            err,
            ProofLeaseError::MalformedLeaseDigest { len: bad.len() }
        );
    }

    // Single-nibble flip in lease digest refuses with LeaseDigestMismatch.
    let mut flipped_bytes = valid_digest.clone().into_bytes();
    flipped_bytes[0] = if flipped_bytes[0] == b'0' { b'1' } else { b'0' };
    let flipped_digest = String::from_utf8(flipped_bytes).expect("ascii hex");
    assert_eq!(
        verify_leased_proof(&flipped_digest, LEASE_SOURCE, LEASE_PROOF, "leased.n3")
            .expect_err("single-nibble flip must refuse"),
        ProofLeaseError::LeaseDigestMismatch {
            lease_digest: flipped_digest,
            source_digest: valid_digest.clone(),
        }
    );

    // Single trailing newline change in source refuses with LeaseDigestMismatch.
    let mut tweaked_source = LEASE_SOURCE.to_string();
    tweaked_source.push('\n');
    let tweaked_digest = lease_digest_source(&tweaked_source);
    assert_eq!(
        verify_leased_proof(&valid_digest, &tweaked_source, LEASE_PROOF, "leased.n3")
            .expect_err("tweaked source must refuse"),
        ProofLeaseError::LeaseDigestMismatch {
            lease_digest: valid_digest,
            source_digest: tweaked_digest,
        }
    );
}

#[test]
fn quarantine_receipt_sensitivity_and_vacuity_bypasses() {
    let base = admit(
        QUARANTINE_VALID_DATA_TTL,
        Dialect::Turtle,
        QUARANTINE_SHAPES_TTL,
        &ShapesDialect::Shacl,
    );
    let Verdict::Admitted {
        receipt_sha512: base_receipt,
    } = base
    else {
        panic!("expected admitted base verdict, got {base:?}");
    };

    // Equivalent Turtle serialization (different whitespace/ordering) yields identical receipt.
    let equivalent_data = "\
@prefix : <http://example.org/> .
:Socrates :name \"Socrates\" .
:Socrates a :Human .
";
    let Verdict::Admitted {
        receipt_sha512: equiv_receipt,
    } = admit(
        equivalent_data,
        Dialect::Turtle,
        QUARANTINE_SHAPES_TTL,
        &ShapesDialect::Shacl,
    )
    else {
        panic!("expected admitted equivalent verdict");
    };
    assert_eq!(equiv_receipt, base_receipt);

    // Changed literal value changes receipt.
    let different_data = "\
@prefix : <http://example.org/> .
:Socrates a :Human ;
    :name \"Plato\" .
";
    let Verdict::Admitted {
        receipt_sha512: diff_data_receipt,
    } = admit(
        different_data,
        Dialect::Turtle,
        QUARANTINE_SHAPES_TTL,
        &ShapesDialect::Shacl,
    )
    else {
        panic!("expected admitted different-data verdict");
    };
    assert_ne!(diff_data_receipt, base_receipt);

    // Whitespace-padded sh:deactivated literal must still refuse as VacuousShapes.
    let deactivated_shapes = "\
@prefix : <http://example.org/> .
@prefix sh: <http://www.w3.org/ns/shacl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

:HumanShape a sh:NodeShape ;
    sh:deactivated \" true \" ;
    sh:targetClass :Human ;
    sh:property [
        sh:path :name ;
        sh:minCount 1 ;
        sh:datatype xsd:string ;
    ] .
";
    match admit(
        QUARANTINE_VALID_DATA_TTL,
        Dialect::Turtle,
        deactivated_shapes,
        &ShapesDialect::Shacl,
    ) {
        Verdict::Refused { kind, .. } => assert_eq!(kind, RefusedKind::VacuousShapes),
        other => {
            panic!("expected VacuousShapes for whitespace-padded sh:deactivated, got {other:?}")
        }
    }

    // Absent fixed node in ShExC shape map must refuse as VacuousShapes,
    // and comment-interleaved shape map must never be admitted.
    let shexc = "PREFIX : <http://example.org/>\n:S { :name . }";
    match admit(
        QUARANTINE_VALID_DATA_TTL,
        Dialect::Turtle,
        shexc,
        &ShapesDialect::ShExC {
            shape_map: "<http://example.org/Missing>@<http://example.org/S>".to_string(),
        },
    ) {
        Verdict::Refused { kind, .. } => assert_eq!(kind, RefusedKind::VacuousShapes),
        other => panic!("expected VacuousShapes for absent node, got {other:?}"),
    }
    let comment_map = "<http://example.org/Missing> # interleaved comment\n@<http://example.org/S>";
    match admit(
        QUARANTINE_VALID_DATA_TTL,
        Dialect::Turtle,
        shexc,
        &ShapesDialect::ShExC {
            shape_map: comment_map.to_string(),
        },
    ) {
        Verdict::Refused { kind, .. } => {
            assert!(
                matches!(
                    kind,
                    RefusedKind::VacuousShapes | RefusedKind::EngineRefused
                ),
                "unexpected refusal kind: {kind:?}"
            );
        }
        other => {
            panic!("expected refusal for comment-interleaved absent node, got {other:?}")
        }
    }
}
