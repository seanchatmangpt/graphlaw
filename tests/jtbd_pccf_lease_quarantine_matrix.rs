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
    ENGINE_2_CHARITABLE_DIRECT, FLAG_CWA_170F8_VALID, FLAG_NON_DAF_VERIFIED, FLAG_PL119_21_APPLIED,
    FLAG_ZERO_CUSTODY, OFF_BOUNDS, OFF_CWA_ISSUED_EPOCH, OFF_ENGINE_PROFILE, OFF_RECEIPT_PROFILE,
    OFF_RETURN_CUTOFF_EPOCH, OFF_ROOT_SEAL, OFF_STATUTORY_FLAGS, Pccf, PccfRefusal,
    RECEIPT_PROFILE_SHA512_PHASE0, RETIRED_PCCF_V1_LEN, parse_pccf, seal_pccf_v2, verify_pccf_v2,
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
    frame.raw[OFF_ENGINE_PROFILE] = ENGINE_2_CHARITABLE_DIRECT;
    frame.raw[OFF_RECEIPT_PROFILE] = RECEIPT_PROFILE_SHA512_PHASE0;
    let flags =
        FLAG_PL119_21_APPLIED | FLAG_CWA_170F8_VALID | FLAG_NON_DAF_VERIFIED | FLAG_ZERO_CUSTODY;
    frame.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2].copy_from_slice(&flags.to_le_bytes());
    frame.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
        .copy_from_slice(&1_700_000_000_i64.to_le_bytes());
    frame.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
        .copy_from_slice(&1_700_086_400_i64.to_le_bytes());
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
        (QuarantineCase::Admitted, Verdict::Admitted { receipt_blake3 }) => {
            assert_ne!(
                receipt_blake3, [0u8; 32],
                "admitted receipt must be non-zero"
            );
            (true, Some(receipt_blake3))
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
                // Assert deterministic receipt across all admitted cells.
                // Note: src/quarantine/mod.rs currently computes `receipt_blake3`
                // using truncated SHA-512 rather than BLAKE3.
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
