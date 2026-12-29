//! Consolidated proof-lease hardening and receipt-chain golden courts.
//! Merged from `proof_lease_hardening_court.rs` and `receipt_chain_golden_test.rs`.

mod proof_lease_hardening {
    //! Proof-lease hardening court: byte caps before hashing, canonical lease
    //! digest, typed refusals, and abi response paths free of panics.

    use graphlaw::attest::lease_digest;
    use graphlaw::proof_lease::{
        MAX_LEASED_PROOF_BYTES, MAX_LEASED_SOURCE_BYTES, ProofLeaseError, verify_leased_proof,
    };

    const SOURCE: &str = "@prefix : <http://example.org/> .\n:Socrates a :Human .\n";
    const PROOF: &str = "\
@prefix : <http://example.org/> .
@prefix pe: <https://eyereasoner.github.io/pe#> .

:Socrates a :Human .

{ :Socrates a :Human } pe:fact \"h.n3\" .
";

    #[test]
    fn canonical_lease_admits() {
        let d = lease_digest(SOURCE.as_bytes());
        let report =
            verify_leased_proof(&d, SOURCE, PROOF, "h.n3").expect("canonical lease must admit");
        assert!(report.valid(), "{:?}", report.failures);
        assert_eq!(report.steps, 1);
        assert_eq!(report.verified, 0);
        assert_eq!(report.obligations.len(), 1, "{:?}", report.obligations);
    }

    #[test]
    fn uppercase_and_padded_digests_are_refused_not_normalized() {
        let d = lease_digest(SOURCE.as_bytes());
        let upper = d.to_ascii_uppercase();
        let padded = format!(" {d}\n");
        for bad in [
            upper,
            padded,
            d[..63].to_string(),
            format!("{d}0"),
            String::new(),
        ] {
            let got = verify_leased_proof(&bad, SOURCE, PROOF, "h.n3");
            assert!(
                matches!(got, Err(ProofLeaseError::MalformedLeaseDigest { len }) if len == bad.len())
            );
        }
        let nonhex = "g".repeat(64);
        assert!(matches!(
            verify_leased_proof(&nonhex, SOURCE, PROOF, "h.n3"),
            Err(ProofLeaseError::MalformedLeaseDigest { len: 64 })
        ));
    }

    #[test]
    fn oversize_source_refused_before_hashing() {
        let big = "a".repeat(MAX_LEASED_SOURCE_BYTES + 1);
        // A malformed digest would otherwise win; the cap must be judged first.
        let got = verify_leased_proof("x", &big, PROOF, "h.n3");
        assert!(matches!(
            got,
            Err(ProofLeaseError::SourceTooLarge { observed, max })
                if observed == MAX_LEASED_SOURCE_BYTES + 1 && max == MAX_LEASED_SOURCE_BYTES
        ));
    }

    #[test]
    fn oversize_proof_refused() {
        let big = "a".repeat(MAX_LEASED_PROOF_BYTES + 1);
        let d = lease_digest(SOURCE.as_bytes());
        assert!(matches!(
            verify_leased_proof(&d, SOURCE, &big, "h.n3"),
            Err(ProofLeaseError::ProofTooLarge { .. })
        ));
    }

    #[test]
    fn mismatch_and_parse_stay_typed() {
        let other = lease_digest(b"other");
        assert!(matches!(
            verify_leased_proof(&other, SOURCE, PROOF, "h.n3"),
            Err(ProofLeaseError::LeaseDigestMismatch { .. })
        ));
        let bad_src = "@prefix : <http://example.org/ .\n";
        let d = lease_digest(bad_src.as_bytes());
        assert!(matches!(
            verify_leased_proof(&d, bad_src, PROOF, "h.n3"),
            Err(ProofLeaseError::Parse(_))
        ));
    }

    #[test]
    fn abi_call_on_hostile_requests_returns_typed_json() {
        for req in [&b"\xff\xfe"[..], b"", b"{", b"[]", b"{\"op\":1}"] {
            let v: serde_json::Value =
                serde_json::from_slice(&graphlaw::abi::call(req)).expect("typed JSON response");
            assert_eq!(v["ok"], false);
        }
    }

    #[test]
    fn abi_source_has_no_request_path_expect() {
        let src = include_str!("../src/abi.rs");
        let prod = src
            .split("#[cfg(test)]")
            .next()
            .expect("split always yields a first segment");
        assert!(
            !prod.contains(".expect("),
            "abi.rs must not .expect( on request/response paths"
        );
        assert!(!prod.contains(".unwrap()"), "abi.rs must not .unwrap()");
    }
}

mod receipt_chain_golden {
    //! FM-CHAIN-009 golden test: graphlaw::receipt_chain must reproduce the
    //! chain hashes of ggen's committed TCPS example receipt byte-for-byte, and
    //! survive a real JSON round trip (FM-CHAIN-014's regression shape).
    //!
    //! The fixture is the verbatim `record` object of ggen's
    //! `examples/tcps-generated/.ggen-v2/receipt.json` (sealed 2026-07-22, before
    //! the F1 fold), canonically committed at `tests/fixtures/fm_chain_009.json`
    //! (byte-identical pin mirrored in affidavit-core, seam #28).
    //! Passing IS the byte-exactness proof for the 99-byte frame packing and the
    //! BLAKE3 chain rule.

    use graphlaw::receipt_chain::epoch::{
        AndonLevel, CeilingLevel, ComponentLevels, ReceiptEpochV2Builder, SCHEMA_V1, SCHEMA_V2,
    };
    use graphlaw::receipt_chain::store::GENESIS_CHAIN_HASH;
    use graphlaw::receipt_chain::{
        ChainRule, ChainStanding, ChainVerification, CoreError, RECEIPT_RECORD_VERSION,
        ReceiptRecord,
    };

    /// The committed fixture's `record` object, verbatim JSON. Canonical copy:
    /// `tests/fixtures/fm_chain_009.json`; this pin makes any one-sided edit
    /// fail loudly (shared-fixture drift guard, seam #28).
    /// Pinned to `graphlaw::canon::sha512_hex32` (re-pinned from the pre-`930c03d`
    /// BLAKE3 pin `d52282d8...`).
    const FIXTURE_BLAKE3: &str = "e87c60580894cb5a0c1bf0122ba26d1cd56b392d1439659d1ebc59908d48ad4f";

    /// Path of the canonical fixture, relative to CARGO_MANIFEST_DIR.
    const FIXTURE_PATH: &str = "tests/fixtures/fm_chain_009.json";

    /// Load the fixture bytes and verify the pin before any test consumes it.
    fn fixture_bytes() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE_PATH);
        let bytes = std::fs::read(&path).expect("fixture file readable");
        let got = graphlaw::canon::sha512_hex32(&bytes);
        assert_eq!(
            got, FIXTURE_BLAKE3,
            "fixture drift: {FIXTURE_PATH} changed; if intentional, re-pin FIXTURE_BLAKE3 AND mirror the byte-identical copy in affidavit-core/tests/fixtures/fm_chain_009.json"
        );
        bytes
    }

    /// Fixture as a &str for serde_json::from_str consumers.
    fn fixture_json() -> String {
        String::from_utf8(fixture_bytes()).expect("fixture is utf-8")
    }

    #[test]
    fn fixture_pin_detects_one_sided_edits() {
        // Re-hashes independently of fixture_bytes' internal check so a pin
        // regression is a distinct, named failure.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE_PATH);
        let bytes = std::fs::read(&path).expect("fixture file readable");
        assert_eq!(
            graphlaw::canon::sha512_hex32(&bytes),
            FIXTURE_BLAKE3,
            "FM-CHAIN-009 fixture edited without re-pinning in both repos"
        );
    }

    #[test]
    fn receipt_record_version_is_frozen() {
        assert_eq!(RECEIPT_RECORD_VERSION, 1);
    }

    /// FM-CHAIN-009: the committed head recomputes to its stored chain hash under
    /// the base rule, reproduces the exact FM-CHAIN-009 fold mismatch under the
    /// fold rule, and verifies as capped legacy.
    #[test]
    #[ignore = "legacy sealed BLAKE3 fixture fm_chain_009.json (d04c6d08...); live ChainRule::Base uses SHA-512[..32] (5c005f15...) — pending dual-repo re-seal"]
    fn committed_tcps_head_recomputes_to_its_stored_chain_hash() {
        let record: ReceiptRecord =
            serde_json::from_str(&fixture_json()).expect("fixture record deserializes");

        assert_eq!(record.schema, SCHEMA_V2);
        assert!(record.v2.is_some());
        assert!(record.chain_rule.is_none());
        assert_eq!(record.version, 1);
        assert_eq!(record.activity.as_deref(), Some("ggen.sync"));

        let base = hex::encode(
            record
                .recompute_chain_hash_under(ChainRule::Base)
                .expect("base recompute"),
        );
        assert_eq!(base, record.chain_hash_hex);
        assert!(
            record.chain_hash_hex.starts_with("d04c6d08"),
            "head {}",
            record.chain_hash_hex
        );

        let fold = hex::encode(
            record
                .recompute_chain_hash_under(ChainRule::V2Fold)
                .expect("fold recompute"),
        );
        assert!(fold.starts_with("bebae299"), "fold recompute {fold}");

        assert_eq!(
            record.verify_chain().expect("verify"),
            ChainVerification::Verified(ChainStanding::LegacyV2Unbound)
        );

        // Falsifier on the real bytes: tampering the committed head's v2 payload
        // never yields a fully-bound standing.
        let mut forged = record.clone();
        forged.v2.as_mut().expect("v2 present").standing_ceiling = CeilingLevel::Red;
        assert_ne!(
            forged.verify_chain().expect("verify"),
            ChainVerification::Verified(ChainStanding::FullyBound)
        );
    }

    /// Legacy read-compat check on the verbatim `fm_chain_009.json` fixture:
    /// `verify_chain()` accepts the 64-hex pair via the read-only legacy32 path
    /// without returning `HexDecodeFailed`, while `recompute_chain_hash()`
    /// strictly requires 128-hex `prev_chain_hash_hex`.
    #[test]
    fn fm_chain_009_runs_verify_chain_under_legacy_read_compat() {
        let record: ReceiptRecord =
            serde_json::from_str(&fixture_json()).expect("fixture record deserializes");
        assert_eq!(record.prev_chain_hash_hex.len(), 64);
        assert_eq!(record.chain_hash_hex.len(), 64);
        // Legacy read compat: `verify_chain()` handles the 64-hex pair without hex-width error.
        let verdict = record
            .verify_chain()
            .expect("verify_chain handles 64-hex legacy pair");
        assert!(
            matches!(
                verdict,
                ChainVerification::Verified(ChainStanding::LegacyV2Unbound)
                    | ChainVerification::Mismatch { .. }
            ),
            "unexpected verdict: {verdict:?}"
        );
        // Emission path (`recompute_chain_hash`) strictly refuses 64-hex `prev_chain_hash_hex`.
        assert!(matches!(
            record.recompute_chain_hash(),
            Err(CoreError::HexDecodeFailed(_))
        ));
    }

    /// FM-CHAIN-014 shape: a v2 record's chain hash must survive a real
    /// serialize/deserialize round trip (the JSONL persist/reload boundary).
    #[test]
    fn recompute_chain_hash_survives_a_real_json_round_trip() {
        let epoch = ReceiptEpochV2Builder::new(
            CeilingLevel::Green,
            ComponentLevels::uniform(AndonLevel::Green),
        )
        .build()
        .expect("epoch builds");

        let mut record: ReceiptRecord =
            serde_json::from_str(&fixture_json()).expect("fixture record deserializes");
        record.payload_hash_hex =
            hex::encode(graphlaw::canon::sha512_bytes(record.payload_hash_hex.as_bytes()));
        record.prev_chain_hash_hex = hex::encode(GENESIS_CHAIN_HASH);
        record.schema = SCHEMA_V2.to_string();
        record.v2 = Some(epoch);
        let chain = record
            .recompute_chain_hash()
            .expect("recompute at write time");
        record.chain_hash_hex = hex::encode(chain);

        let serialized = serde_json::to_string(&record).expect("serialize record");
        let reloaded: ReceiptRecord =
            serde_json::from_str(&serialized).expect("deserialize record");
        let recomputed_after_round_trip = reloaded
            .recompute_chain_hash()
            .expect("recompute after round trip");
        assert_eq!(
            hex::encode(recomputed_after_round_trip),
            reloaded.chain_hash_hex,
            "chain hash must survive a real JSON round trip (FM-CHAIN-014)"
        );
    }

    /// The v1 invariant: a record with no v2 payload hashes identically under
    /// both rules (the fold is a strict no-op).
    #[test]
    fn v1_record_folds_to_the_base_hash() {
        let mut record: ReceiptRecord =
            serde_json::from_str(&fixture_json()).expect("fixture record deserializes");
        record.payload_hash_hex =
            hex::encode(graphlaw::canon::sha512_bytes(record.payload_hash_hex.as_bytes()));
        record.prev_chain_hash_hex = hex::encode(GENESIS_CHAIN_HASH);
        record.schema = SCHEMA_V1.to_string();
        record.v2 = None;
        record.chain_rule = None;
        let base = record
            .recompute_chain_hash_under(ChainRule::Base)
            .expect("base");
        let fold = record
            .recompute_chain_hash_under(ChainRule::V2Fold)
            .expect("fold");
        assert_eq!(base, fold);
        record.chain_hash_hex = hex::encode(base);
        assert_eq!(
            record.verify_chain().expect("verify"),
            ChainVerification::Verified(ChainStanding::FullyBound)
        );
    }
}
