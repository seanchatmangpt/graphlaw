//! CNSA 2.0 (`0x0014`) / EU-NATO-HYBRID (`0x0015`) profile isolation court.
//!
//! Verifies compile/admission profile gates (`graphlaw::crypto_profile`),
//! `PccfV2` 768-byte SHA-512 wire profile seals (`graphlaw::pccf`), and
//! fail-closed `0xE401` / `0xE820` / `0xE824` Red Witness refusals across
//! `graphlaw::attest` and `graphlaw::abi::call_json`.
#![cfg(feature = "abi")]

use graphlaw::attest::{
    self, AttestError, Attestation, ERR_CRYPTO_DOWNGRADE_0XE401, SigningKey, TrustedKeys,
    check_attest_algorithm, sign_bytes, verify_bytes,
};
use graphlaw::crypto_profile::{
    CryptoProfile, OID_CNSA2_NSS, OID_EU_NATO_HYBRID, PROFILE_CNSA2_NSS, PROFILE_EU_NATO_HYBRID,
    REFUSAL_CRYPTO_DOWNGRADE_0XE401, REFUSAL_DISALLOWED_HASH_0XE820, REFUSAL_PROFILE_DISJOINT_0XE824,
    check_primitive, check_profiles_disjoint,
};
use graphlaw::law::{Ceiling, Lease};
use graphlaw::pccf::{
    ENGINE_2_CHARITABLE_DIRECT, FLAG_CWA_170F8_VALID, FLAG_PL119_21_APPLIED, OFF_BOUNDS,
    OFF_CWA_ISSUED_EPOCH, OFF_ENGINE_PROFILE, OFF_FLOOR_HAIRCUT_CENTS, OFF_LADDER,
    OFF_ODRL_POLICY_HASH, OFF_OID_ARC_TAIL, OFF_ORIGINATED_CENTS, OFF_P28_SIL_LEASE_ID,
    OFF_RECEIPT_PROFILE, OFF_RETURN_CUTOFF_EPOCH, OFF_SETTLED_CENTS, OFF_STATUTORY_FLAGS,
    PCCF_LADDER_LEN, Pccf, PccfRefusal, RECEIPT_PROFILE_PQC2_CNSA2_NSS,
    RECEIPT_PROFILE_PQC2_EU_NATO_HYBRID, RECEIPT_PROFILE_SHA512_PHASE0,
    check_profiles_disjoint as pccf_check_profiles_disjoint, receipt_profile_u8_to_wire_u16,
    seal_pccf_v2, verify_pccf_v2_nss,
};
use serde_json::json;

#[test]
fn profile_0x0014_admits_cnsa2_nss_primitives() {
    assert_eq!(CryptoProfile::Cnsa2Nss.id(), 0x0014);
    assert_eq!(CryptoProfile::Cnsa2Nss.oid(), OID_CNSA2_NSS);

    let allowed = [
        "SHA-512",
        "SHA-384",
        "AES-256-GCM",
        "AES-256-GMAC",
        "HKDF-SHA-512",
        "ML-KEM-1024",
        "ML-DSA-87",
        "LMS-VERIFY",
        "XMSS-VERIFY",
        "HMAC-SHA-512",
        "SHA-512-CHAIN-PHASE0",
    ];
    for prim in allowed {
        assert_eq!(
            check_primitive(PROFILE_CNSA2_NSS, prim),
            Ok(()),
            "0x0014 must admit {prim}"
        );
    }
}

#[test]
fn red_witness_0x0014_refuses_classical_and_hybrid_with_0xe401() {
    let refused_0xe401 = [
        "Ed25519",
        "ed25519",
        "EdDSA",
        "ECDSA",
        "ECDH",
        "RSA",
        "SHA-256",
        "SLH-DSA",
        "SLH-DSA-SHA2-256s",
        "ML-DSA-65",
        "ML-KEM-768",
        "HSS",
        "XMSS-MT",
        "UNKNOWN-ALG",
        "",
    ];
    for prim in refused_0xe401 {
        let err = check_primitive(PROFILE_CNSA2_NSS, prim)
            .expect_err(&format!("0x0014 must refuse `{prim}`"));
        assert_eq!(
            err.code, REFUSAL_CRYPTO_DOWNGRADE_0XE401,
            "expected 0xE401 for `{prim}`, got {err:?}"
        );
    }
}

#[test]
fn red_witness_disallowed_hashes_refuse_0xe820_under_both_profiles() {
    let disallowed_0xe820 = ["BLAKE2b", "BLAKE2s", "MD5", "SHA-1", "SHA1", "LMS-SIGN"];
    for profile in [PROFILE_CNSA2_NSS, PROFILE_EU_NATO_HYBRID] {
        for prim in disallowed_0xe820 {
            let err = check_primitive(profile, prim)
                .expect_err(&format!("0x{profile:04X} must refuse `{prim}`"));
            assert_eq!(
                err.code, REFUSAL_DISALLOWED_HASH_0XE820,
                "expected 0xE820 for `{prim}` under 0x{profile:04X}, got {err:?}"
            );
        }
    }
    let unknown = check_primitive(0x0099, "SHA-512").unwrap_err();
    assert_eq!(unknown.code, REFUSAL_DISALLOWED_HASH_0XE820);
}

#[test]
fn profile_0x0015_permits_slh_dsa_and_mldsa87_and_refuses_downgrades() {
    assert_eq!(CryptoProfile::EuNatoHybrid.id(), 0x0015);
    assert_eq!(CryptoProfile::EuNatoHybrid.oid(), OID_EU_NATO_HYBRID);

    for prim in [
        "SLH-DSA",
        "SLH-DSA-SHA2-256s",
        "SLH-DSA-SHA2-256f",
        "ML-DSA-87",
        "ML-KEM-1024",
        "FrodoKEM-1344",
        "ECDH-P384",
        "BrainpoolP384r1",
        "HQC-256",
        "SHA-512",
        "AES-256-GCM",
        "HKDF-SHA-512",
        "LMS-VERIFY",
        "XMSS-VERIFY",
    ] {
        assert_eq!(
            check_primitive(PROFILE_EU_NATO_HYBRID, prim),
            Ok(()),
            "0x0015 must permit {prim}"
        );
    }

    for prim in ["Ed25519", "RSA", "SHA-256", "ML-DSA-65", "ML-KEM-768", "HSS", "XMSS-MT"] {
        let err = check_primitive(PROFILE_EU_NATO_HYBRID, prim).unwrap_err();
        assert_eq!(err.code, REFUSAL_CRYPTO_DOWNGRADE_0XE401);
    }
}

#[test]
fn red_witness_profiles_disjoint_refuses_0xe824() {
    assert_eq!(check_profiles_disjoint(0x0014, 0x0014), Ok(()));
    assert_eq!(check_profiles_disjoint(0x0015, 0x0015), Ok(()));

    let e1 = check_profiles_disjoint(0x0014, 0x0015).unwrap_err();
    assert_eq!(e1.code, REFUSAL_PROFILE_DISJOINT_0XE824);
    let e2 = check_profiles_disjoint(0x0015, 0x0014).unwrap_err();
    assert_eq!(e2.code, REFUSAL_PROFILE_DISJOINT_0XE824);

    assert_eq!(pccf_check_profiles_disjoint(0x0014, 0x0015), Err("0xE824"));
    assert_eq!(
        check_profiles_disjoint(0x0014, 0x0042).unwrap_err().code,
        REFUSAL_DISALLOWED_HASH_0XE820
    );
}

#[test]
fn red_witness_classical_ed25519_attestation_refused_0xe401() {
    assert!(matches!(
        check_attest_algorithm("ed25519"),
        Err(AttestError::ProfileRefused0xE401(_))
    ));
    assert_eq!(ERR_CRYPTO_DOWNGRADE_0XE401, "0xE401");

    let key = SigningKey::from_seed([7; 32]);
    let mut trusted = TrustedKeys::new();
    trusted.insert(key.verifying_key());
    let att = sign_bytes(&key, b"payload");
    assert_eq!(verify_bytes(b"payload", &att, &trusted), Ok(()));

    let ed_json = format!(
        "{{\"alg\":\"ed25519\",\"key_id\":\"{}\",\"payload_sha512\":\"{}\",\"signature\":\"{}\"}}",
        att.key_id, att.payload_sha512, att.signature
    );
    assert!(matches!(
        Attestation::from_json(&ed_json),
        Err(AttestError::ProfileRefused0xE401(_))
    ));

    let ed_key_id = Attestation {
        key_id: format!("ed25519:{}", "aa".repeat(64)),
        ..att
    };
    assert!(matches!(
        verify_bytes(b"payload", &ed_key_id, &trusted),
        Err(AttestError::ProfileRefused0xE401(_))
    ));

    // ABI op=law refuses `signed_lease.attestation.alg = "ed25519"` with 0xE401.
    let signed = attest::sign_lease(
        &key,
        Lease {
            id: "L-cnsa".into(),
            holder: "agent".into(),
            ceiling: Ceiling::Construct,
            scope: vec!["derive:rdfs".into()],
            expires_unix: 4_000_000_000,
            issued_unix: 0,
        },
    );
    let resp = graphlaw::abi::call_json(&json!({
        "op": "law",
        "data": {"text": "<urn:a> <urn:p> <urn:b> .\n", "dialect": "ntriples"},
        "signed_lease": {
            "lease": {
                "id": "L-cnsa",
                "holder": "agent",
                "ceiling": "construct",
                "scope": ["derive:rdfs"],
                "expires_unix": 4_000_000_000u64,
                "issued_unix": 0u64
            },
            "attestation": {
                "alg": "ed25519",
                "key_id": signed.attestation.key_id,
                "payload_sha512": signed.attestation.payload_sha512,
                "signature": signed.attestation.signature
            }
        },
        "trusted_keys": [key.verifying_key().to_hex()],
        "steps": [{"step": "rdfs"}]
    }));
    assert_eq!(resp["ok"], json!(false), "{resp}");
    assert_eq!(resp["error"]["details"]["code"], json!("0xE401"), "{resp}");

    // Paired positive control: the exact same valid signed lease passes op=law with ML-DSA-87.
    let ok_resp = graphlaw::abi::call_json(&json!({
        "op": "law",
        "data": {"text": "<urn:a> <urn:p> <urn:b> .\n", "dialect": "ntriples"},
        "signed_lease": {
            "lease": {
                "id": "L-cnsa",
                "holder": "agent",
                "ceiling": "construct",
                "scope": ["derive:rdfs"],
                "expires_unix": 4_000_000_000u64,
                "issued_unix": 0u64
            },
            "attestation": {
                "alg": "ML-DSA-87",
                "key_id": signed.attestation.key_id,
                "payload_sha512": signed.attestation.payload_sha512,
                "signature": signed.attestation.signature
            }
        },
        "trusted_keys": [key.verifying_key().to_hex()],
        "steps": [{"step": "rdfs"}]
    }));
    assert_eq!(ok_resp["ok"], json!(true), "{ok_resp}");

    // ABI op=law refuses `require-signed-receipt` with `"alg": "ed25519"` with 0xE401.
    let step_resp = graphlaw::abi::call_json(&json!({
        "op": "law",
        "data": {"text": "<urn:a> <urn:p> <urn:b> .\n", "dialect": "ntriples"},
        "steps": [{
            "step": "require-signed-receipt",
            "step_name": "derive:rdfs",
            "alg": "ed25519",
            "trusted_keys": [key.verifying_key().to_hex()]
        }]
    }));
    assert_eq!(step_resp["ok"], json!(false), "{step_resp}");
    assert_eq!(
        step_resp["error"]["details"]["code"],
        json!("0xE401"),
        "{step_resp}"
    );
}

#[test]
fn red_witness_invalid_and_punctuated_algorithm_tokens_refused_0xe401() {
    let invalid_tokens = [
        "sha-512!",
        "sha\u{200b}512",
        "\u{200b}sha-512",
        "sha-512\u{200b}",
        "ml-dsa-87\n",
        "\tml-dsa-87",
        "ml-dsa-87\r\n",
        "aes-256-gcm\0",
        "SHA-512;ed25519",
    ];
    for profile in [PROFILE_CNSA2_NSS, PROFILE_EU_NATO_HYBRID] {
        for tok in invalid_tokens {
            let err = check_primitive(profile, tok)
                .expect_err(&format!("0x{profile:04X} must refuse {tok:?}"));
            assert_eq!(
                err.code, REFUSAL_CRYPTO_DOWNGRADE_0XE401,
                "expected 0xE401 for {tok:?} under 0x{profile:04X}, got {err:?}"
            );
        }
    }

    for tok in ["sha-512!", "sha\u{200b}512", "ml-dsa-87\n"] {
        assert!(
            matches!(
                check_attest_algorithm(tok),
                Err(AttestError::ProfileRefused0xE401(_))
            ),
            "check_attest_algorithm must refuse {tok:?} with 0xE401"
        );
    }

    let key = SigningKey::from_seed([7; 32]);
    let signed = attest::sign_lease(
        &key,
        Lease {
            id: "L-punct".into(),
            holder: "agent".into(),
            ceiling: Ceiling::Construct,
            scope: vec!["derive:rdfs".into()],
            expires_unix: 4_000_000_000,
            issued_unix: 0,
        },
    );
    let resp = graphlaw::abi::call_json(&json!({
        "op": "law",
        "data": {"text": "<urn:a> <urn:p> <urn:b> .\n", "dialect": "ntriples"},
        "signed_lease": {
            "lease": {
                "id": "L-punct",
                "holder": "agent",
                "ceiling": "construct",
                "scope": ["derive:rdfs"],
                "expires_unix": 4_000_000_000u64,
                "issued_unix": 0u64
            },
            "attestation": {
                "alg": "sha-512!",
                "key_id": signed.attestation.key_id,
                "payload_sha512": signed.attestation.payload_sha512,
                "signature": signed.attestation.signature
            }
        },
        "trusted_keys": [key.verifying_key().to_hex()],
        "steps": [{"step": "rdfs"}]
    }));
    assert_eq!(resp["ok"], json!(false), "{resp}");
    assert_eq!(resp["error"]["details"]["code"], json!("0xE401"), "{resp}");
}

#[test]
fn pccf_v2_768b_sha512_seal_and_nss_profile_isolation() {
    let build_frame = |receipt_profile: u8| {
        let mut f = Pccf::default();
        f.raw[OFF_LADDER..OFF_LADDER + PCCF_LADDER_LEN].fill(0x11);
        f.raw[OFF_ENGINE_PROFILE] = ENGINE_2_CHARITABLE_DIRECT;
        f.raw[OFF_RECEIPT_PROFILE] = receipt_profile;
        let flags = FLAG_PL119_21_APPLIED | FLAG_CWA_170F8_VALID;
        f.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2].copy_from_slice(&flags.to_le_bytes());
        f.raw[OFF_OID_ARC_TAIL..OFF_OID_ARC_TAIL + 16].fill(0x22);
        f.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16]
            .copy_from_slice(&500_000u128.to_le_bytes());
        f.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
            .copy_from_slice(&450_000u128.to_le_bytes());
        f.raw[OFF_FLOOR_HAIRCUT_CENTS..OFF_FLOOR_HAIRCUT_CENTS + 8]
            .copy_from_slice(&50_000u64.to_le_bytes());
        f.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
            .copy_from_slice(&1_700_000_000i64.to_le_bytes());
        f.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
            .copy_from_slice(&1_700_086_400i64.to_le_bytes());
        f.raw[OFF_P28_SIL_LEASE_ID..OFF_P28_SIL_LEASE_ID + 16].fill(0x33);
        f.raw[OFF_ODRL_POLICY_HASH..OFF_ODRL_POLICY_HASH + 32].fill(0x44);
        seal_pccf_v2(&mut f);
        f
    };

    let nss_frame = build_frame(RECEIPT_PROFILE_PQC2_CNSA2_NSS);
    assert!(verify_pccf_v2_nss(&nss_frame.raw).is_ok());
    assert_eq!(
        receipt_profile_u8_to_wire_u16(nss_frame.raw[OFF_RECEIPT_PROFILE]),
        Ok(0x0014)
    );

    let hybrid_frame = build_frame(RECEIPT_PROFILE_PQC2_EU_NATO_HYBRID);
    assert!(verify_pccf_v2_nss(&hybrid_frame.raw).is_ok());
    assert_eq!(
        receipt_profile_u8_to_wire_u16(hybrid_frame.raw[OFF_RECEIPT_PROFILE]),
        Ok(0x0015)
    );

    // 1-bit flip fails closed with 0xE607.
    let mut tampered = nss_frame.raw;
    tampered[OFF_BOUNDS] ^= 0x01;
    let err = verify_pccf_v2_nss(&tampered).unwrap_err();
    assert_eq!(err, PccfRefusal::BadRootDigest);
    assert_eq!(err.registry_code(), "0xE607");

    // Phase-0 frame refused on NSS wire admission with 0xE820.
    let phase0 = build_frame(RECEIPT_PROFILE_SHA512_PHASE0);
    let err = verify_pccf_v2_nss(&phase0.raw).unwrap_err();
    assert_eq!(err, PccfRefusal::DisallowedNssProfile);
    assert_eq!(err.registry_code(), "0xE820");
}
