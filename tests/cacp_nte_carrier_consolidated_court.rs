//! Consolidated court: CACP NTE & carrier/broker datalog families.
//!
//! Merged from:
//! - `tests/cacp_nte_perload_rate_confirmation_datalog_court.rs`
//! - `tests/cacp_nte_rate_confirm_datalog_court.rs`
//! - `tests/cacp_nte_rate_confirmation_datalog_court.rs`
//! - `tests/cacp_carrier_shipper_broker_role_datalog_court.rs`
//! - `tests/cacp_carrier_shipper_broker_role_rank_integration_datalog_court.rs`
//! - `tests/cacp_double_broker_detection_datalog_court.rs`

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared ABI JSON rule/fact vocabulary & evaluation helpers ----------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn neutered_rules_for(rules: Vec<Value>, predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&rules).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

fn derive_with_rules<I: IntoIterator<Item = Vec<Value>>>(rules: Vec<Value>, facts: I) -> Value {
    let facts: Vec<Vec<Value>> = facts.into_iter().collect();
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": facts.concat(),
        "completeness": "complete",
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_evidence must evaluate, not refuse: {resp}"
    );
    assert_eq!(resp["outcome"], "complete", "{resp}");
    resp
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

mod nte_perload_rate_confirmation {
    //! Court: CACP NTE PER-LOAD RATE CONFIRMATION — the Vertical-1 gate
    //! datalog-rule aspect for the per-load (0xE142) family (lane D3I-DEEP38,
    //! DoD -3), mirroring the sibling idiom
    //! (tests/cacp_dispatch_export_ingestion_datalog_court.rs ->
    //! tests/cacp_datalog_court.rs -> tests/genesis_datalog_court.rs).
    //!
    //! Family (PROPOSED code 0xE142, disclosed in the lane-unique shape
    //! /Users/sac/sjira/rules/cacp/cacp_nte_perload_rate_confirmation.shacl.ttl
    //! NPR-01..04 and court 185; proposed = true, pending operator ratification
    //! — no ratified sense is renumbered):
    //!
    //!   Family PL-1 (0xE142): refuse_cacp_0xE142_plaintext_rate(A) :-
    //!     rate_confirmation(A), not ni_digest(A).
    //!   Family PL-2 (0xE142): refuse_cacp_0xE142_confirmation_without_load(A) :-
    //!     rate_confirmation(A), not perload_ref(A).
    //!   Family PL-3 (0xE142): refuse_cacp_0xE142_rate_not_derived(A) :-
    //!     rate_confirmation(A), not derived_from(A).
    //!   Family PL-4 (0xE142): refuse_cacp_0xE142_load_without_confirmation(L) :-
    //!     load_dispatch(L), not confirmed(L).

    use super::*;
    use std::fs;

    const REFUSE_PLAINTEXT: &str = "refuse_cacp_0xE142_plaintext_rate";
    const REFUSE_UNLINKED: &str = "refuse_cacp_0xE142_confirmation_without_load";
    const REFUSE_UNDERIVED: &str = "refuse_cacp_0xE142_rate_not_derived";
    const REFUSE_NO_COVERAGE: &str = "refuse_cacp_0xE142_load_without_confirmation";

    const SHAPE_PATH: &str =
        "/Users/sac/sjira/rules/cacp/cacp_nte_perload_rate_confirmation.shacl.ttl";
    const FIXTURE_VALID: &str =
        "/Users/sac/sjira/rules/cacp/fixtures/cacp_nte_perload_rate_confirmation_valid.ttl";
    const FIXTURE_RED: &str =
        "/Users/sac/sjira/rules/cacp/fixtures/cacp_nte_perload_rate_confirmation_red_witness.ttl";

    const BASIS_L77: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:nte-rate-basis-load-77\"";
    const LOAD_L77: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:load-dispatch-load-77\"";
    const CONF_L77: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:rate-confirmation-load-77\"";

    const CONF_R901: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:rate-conf-r901\"";
    const LOAD_R902: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:load-dispatch-r902\"";

    const DIGEST_BASIS_L77: &str =
        "fwiFngHYGQsU9QfUKVkNOB0rnproS3exVKM47CJIfvXwP68dr44yQm_CGxvZI-6M65UTHrneYlwXO7rGJ1wlFA";
    const DIGEST_LOAD_L77: &str =
        "rK_pJpfuWl57NDlsMU8Q7Th-31zgyuSrHQ8ITuQrVphbBZIZs6KjkB-O0bXo1HapJZcMEU6yisyYurXzmikVnw";
    const DIGEST_CONF_L77: &str =
        "_kUEWU9b5UCMxB_LIusOS3Kwf-ivXbHKkiPV5Pon_aEAliFesXkjZhpOlXB_V91bHVpehW2JffQ75gSwdY4tqw";

    fn read(p: &str) -> String {
        fs::read_to_string(p)
            .unwrap_or_else(|e| panic!("authored source must be readable: {p}: {e}"))
    }

    fn perload_rules() -> Vec<Value> {
        let a = "?a";
        let l = "?l";
        vec![
            rule(
                pos(a, REFUSE_PLAINTEXT, "\"fired\""),
                vec![
                    pos(a, "rate_confirmation", "\"yes\""),
                    neg(a, "ni_digest", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_UNLINKED, "\"fired\""),
                vec![
                    pos(a, "rate_confirmation", "\"yes\""),
                    neg(a, "perload_ref", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_UNDERIVED, "\"fired\""),
                vec![
                    pos(a, "rate_confirmation", "\"yes\""),
                    neg(a, "derived_from", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_NO_COVERAGE, "\"fired\""),
                vec![
                    pos(l, "load_dispatch", "\"yes\""),
                    neg(l, "confirmed", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(perload_rules(), predicate)
    }

    fn derive_with_rules(rules: Vec<Value>, facts: Vec<Value>) -> Value {
        super::derive_with_rules(rules, [facts])
    }

    #[test]
    fn leg0_shape_file_pins_the_perload_law() {
        let s = read(SHAPE_PATH);
        let msg_count = s.matches("sh:message").count();
        let code_count = s.matches("0xE142").count();
        assert!(
            code_count >= msg_count && code_count >= 4,
            "every sh:message must carry the 0xE142 code (messages={msg_count}, codes={code_count})"
        );
        for shape in [
            "<urn:oid:1.3.6.1.4.1.99999.4.20>",
            "<urn:oid:1.3.6.1.4.1.99999.4.21>",
            "<urn:oid:1.3.6.1.4.1.99999.4.22>",
            "<urn:oid:1.3.6.1.4.1.99999.4.23>",
        ] {
            assert!(s.contains(shape), "shape {shape} must be present");
        }
        assert!(
            s.contains(r#"sh:pattern "^ni:///sha-512;[A-Za-z0-9_-]{86}$""#),
            "NPR-02 ni pattern must be the 86-char unpadded Base64url form"
        );
        assert!(
            s.contains(r#"sh:in ("load-dispatch-record" "rate-confirmation")"#),
            "NPR-01 must enumerate exactly the 2 gating literals"
        );
        assert!(
            s.contains("dcterms:references") && s.contains("prov:wasDerivedFrom"),
            "NPR-03/NPR-04 paths must be pinned"
        );
        for banned in ["http://priv", "https://priv", "dcat:"] {
            assert!(
                !s.contains(banned),
                "private/DCAT vocabulary refused: {banned}"
            );
        }
    }

    #[test]
    fn leg0_fixtures_carry_the_documented_law_markers() {
        let v = read(FIXTURE_VALID);
        assert!(
            v.contains("load-dispatch-record"),
            "NPR-01 dispatch literal"
        );
        assert!(
            v.contains("rate-confirmation"),
            "NPR-01 confirmation literal"
        );
        assert!(
            v.contains(&format!("ni:///sha-512;{DIGEST_CONF_L77}")),
            "valid confirmation ni digest"
        );
        let count_non_comment = |text: &str, needle: &str| -> usize {
            text.lines()
                .filter(|l| !l.trim_start().starts_with('#'))
                .map(|l| l.matches(needle).count())
                .sum()
        };
        assert_eq!(
            count_non_comment(&v, "dcterms:references"),
            1,
            "exactly one per-load references edge (NPR-03)"
        );
        assert_eq!(
            count_non_comment(&v, "prov:wasDerivedFrom"),
            1,
            "exactly one derivation edge (NPR-04)"
        );
        assert!(
            v.contains("<urn:oid:1.3.6.1.4.1.99999.4.fix:load-dispatch-load-77>"),
            "the confirmed load record"
        );
        assert!(
            v.contains("<urn:oid:1.3.6.1.4.1.99999.4.fix:nte-rate-basis-load-77>"),
            "the NTE rate basis"
        );

        let r = read(FIXTURE_RED);
        assert!(
            r.contains("rate confirmed verbally, not-to-exceed"),
            "red witness plaintext payload present (R1)"
        );
        assert_eq!(
            count_non_comment(&r, "dcterms:references"),
            0,
            "red confirmation must be unlinked (R2)"
        );
        assert_eq!(
            count_non_comment(&r, "prov:wasDerivedFrom"),
            0,
            "red confirmation must be underived (R3)"
        );
        assert!(
            r.contains("<urn:oid:1.3.6.1.4.1.99999.4.fix:load-dispatch-r902>"),
            "red load record present with NO referencing confirmation (R4)"
        );
    }

    #[test]
    fn strata_check_succeeds_over_the_perload_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": perload_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [
            REFUSE_PLAINTEXT,
            REFUSE_UNLINKED,
            REFUSE_UNDERIVED,
            REFUSE_NO_COVERAGE,
        ] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    fn valid_fixture_facts() -> Vec<Value> {
        vec![
            pos(CONF_L77, "rate_confirmation", "\"yes\""),
            pos(LOAD_L77, "load_dispatch", "\"yes\""),
            pos(CONF_L77, "ni_digest", "\"yes\""),
            pos(LOAD_L77, "ni_digest", "\"yes\""),
            pos(CONF_L77, "perload_ref", "\"yes\""),
            pos(CONF_L77, "derived_from", "\"yes\""),
            pos(LOAD_L77, "confirmed", "\"yes\""),
            pos(CONF_L77, "derived_from_source", BASIS_L77),
            pos(CONF_L77, "references_load", LOAD_L77),
        ]
    }

    fn red_witness_facts() -> Vec<Value> {
        vec![
            pos(CONF_R901, "rate_confirmation", "\"yes\""),
            pos(LOAD_R902, "load_dispatch", "\"yes\""),
            pos(LOAD_R902, "ni_digest", "\"yes\""),
            pos(CONF_R901, "plaintext_payload", "\"yes\""),
        ]
    }

    #[test]
    fn valid_fixture_admits_on_all_families() {
        let resp = derive_with_rules(perload_rules(), valid_fixture_facts());
        for refuse in [
            REFUSE_PLAINTEXT,
            REFUSE_UNLINKED,
            REFUSE_UNDERIVED,
            REFUSE_NO_COVERAGE,
        ] {
            assert!(
                !fired(&resp, refuse),
                "valid fixture must NOT fire {refuse}: {resp}"
            );
        }
    }

    #[test]
    fn red_witness_refuses_on_all_families_and_mutants_go_silent() {
        let resp = derive_with_rules(perload_rules(), red_witness_facts());
        let load_bearing = |refuse: &str| match refuse {
            r if r == REFUSE_PLAINTEXT => "ni_digest",
            r if r == REFUSE_UNLINKED => "perload_ref",
            r if r == REFUSE_UNDERIVED => "derived_from",
            _ => "confirmed",
        };
        let applicability = |refuse: &str| match refuse {
            r if r == REFUSE_NO_COVERAGE => "load_dispatch",
            _ => "rate_confirmation",
        };
        for refuse in [
            REFUSE_PLAINTEXT,
            REFUSE_UNLINKED,
            REFUSE_UNDERIVED,
            REFUSE_NO_COVERAGE,
        ] {
            assert!(
                fired(&resp, refuse),
                "red witness must fire {refuse}: {resp}"
            );
            let silenced =
                derive_with_rules(neutered_rules(applicability(refuse)), red_witness_facts());
            assert!(
                !fired(&silenced, refuse),
                "neutering {} must silence {} (court that cannot flip is FAIL)",
                applicability(refuse),
                refuse
            );
            let flipped =
                derive_with_rules(neutered_rules(load_bearing(refuse)), valid_fixture_facts());
            assert!(
                fired(&flipped, refuse),
                "neutering negated {} on valid fixture must flip {} ON (non-vacuity)",
                load_bearing(refuse),
                refuse
            );
        }
    }

    #[test]
    fn pl1_fires_iff_the_rate_material_is_not_an_ni_digest() {
        let cured = derive_with_rules(
            perload_rules(),
            vec![
                pos(CONF_R901, "rate_confirmation", "\"yes\""),
                pos(CONF_R901, "ni_digest", "\"yes\""),
            ],
        );
        assert!(
            !fired(&cured, REFUSE_PLAINTEXT),
            "digest-cured confirmation must not fire PL-1"
        );

        let mut poisoned = valid_fixture_facts();
        poisoned.retain(|f| f != &pos(CONF_L77, "ni_digest", "\"yes\""));
        let resp = derive_with_rules(perload_rules(), poisoned);
        assert!(
            fired(&resp, REFUSE_PLAINTEXT),
            "valid confirmation stripped of its ni digest must fire PL-1 (0xE142 plaintext rate)"
        );
    }

    #[test]
    fn pl2_fires_iff_the_confirmation_lacks_its_load_reference() {
        let linked = derive_with_rules(
            perload_rules(),
            vec![
                pos(CONF_L77, "rate_confirmation", "\"yes\""),
                pos(CONF_L77, "ni_digest", "\"yes\""),
                pos(CONF_L77, "perload_ref", "\"yes\""),
                pos(CONF_L77, "derived_from", "\"yes\""),
                pos(CONF_L77, "references_load", LOAD_L77),
                pos(LOAD_L77, "load_dispatch", "\"yes\""),
                pos(LOAD_L77, "confirmed", "\"yes\""),
            ],
        );
        assert!(
            !fired(&linked, REFUSE_UNLINKED),
            "linked confirmation must not fire PL-2"
        );

        let mut unlinked = valid_fixture_facts();
        unlinked.retain(|f| f != &pos(CONF_L77, "perload_ref", "\"yes\""));
        let resp = derive_with_rules(perload_rules(), unlinked);
        assert!(
            fired(&resp, REFUSE_UNLINKED),
            "removing the per-load reference must fire PL-2 (0xE142 unlinked confirmation)"
        );
    }

    #[test]
    fn pl3_fires_iff_the_rate_is_not_derived_from_the_nte_basis() {
        let derived = derive_with_rules(
            perload_rules(),
            vec![
                pos(CONF_L77, "rate_confirmation", "\"yes\""),
                pos(CONF_L77, "ni_digest", "\"yes\""),
                pos(CONF_L77, "perload_ref", "\"yes\""),
                pos(CONF_L77, "derived_from", "\"yes\""),
                pos(CONF_L77, "derived_from_source", BASIS_L77),
                pos(LOAD_L77, "load_dispatch", "\"yes\""),
                pos(LOAD_L77, "confirmed", "\"yes\""),
            ],
        );
        assert!(
            !fired(&derived, REFUSE_UNDERIVED),
            "derived rate must not fire PL-3"
        );

        let mut underived = valid_fixture_facts();
        underived.retain(|f| f != &pos(CONF_L77, "derived_from", "\"yes\""));
        let resp = derive_with_rules(perload_rules(), underived);
        assert!(
            fired(&resp, REFUSE_UNDERIVED),
            "removing the derivation edge must fire PL-3 (0xE142 self-standing rate)"
        );
    }

    #[test]
    fn pl4_fires_iff_a_load_has_no_referencing_confirmation() {
        let covered = derive_with_rules(
            perload_rules(),
            vec![
                pos(LOAD_L77, "load_dispatch", "\"yes\""),
                pos(LOAD_L77, "confirmed", "\"yes\""),
            ],
        );
        assert!(
            !fired(&covered, REFUSE_NO_COVERAGE),
            "covered load must not fire PL-4"
        );

        let uncovered = derive_with_rules(
            perload_rules(),
            vec![pos(LOAD_R902, "load_dispatch", "\"yes\"")],
        );
        assert!(
            fired(&uncovered, REFUSE_NO_COVERAGE),
            "uncovered load must fire PL-4 (0xE142 actuation without per-load confirmation)"
        );
    }

    #[test]
    fn leg3_every_ni_digest_recomputes_from_its_documented_preimage() {
        const IV: [u64; 8] = [
            0x6a09e667f3bcc908,
            0xbb67ae8584caa73b,
            0x3c6ef372fe94f82b,
            0xa54ff53a5f1d36f1,
            0x510e527fade682d1,
            0x9b05688c2b3e6c1f,
            0x1f83d9abfb41bd6b,
            0x5be0cd19137e2179,
        ];
        const K: [u64; 80] = [
            0x428a2f98d728ae22,
            0x7137449123ef65cd,
            0xb5c0fbcfec4d3b2f,
            0xe9b5dba58189dbbc,
            0x3956c25bf348b538,
            0x59f111f1b605d019,
            0x923f82a4af194f9b,
            0xab1c5ed5da6d8118,
            0xd807aa98a3030242,
            0x12835b0145706fbe,
            0x243185be4ee4b28c,
            0x550c7dc3d5ffb4e2,
            0x72be5d74f27b896f,
            0x80deb1fe3b1696b1,
            0x9bdc06a725c71235,
            0xc19bf174cf692694,
            0xe49b69c19ef14ad2,
            0xefbe4786384f25e3,
            0x0fc19dc68b8cd5b5,
            0x240ca1cc77ac9c65,
            0x2de92c6f592b0275,
            0x4a7484aa6ea6e483,
            0x5cb0a9dcbd41fbd4,
            0x76f988da831153b5,
            0x983e5152ee66dfab,
            0xa831c66d2db43210,
            0xb00327c898fb213f,
            0xbf597fc7beef0ee4,
            0xc6e00bf33da88fc2,
            0xd5a79147930aa725,
            0x06ca6351e003826f,
            0x142929670a0e6e70,
            0x27b70a8546d22ffc,
            0x2e1b21385c26c926,
            0x4d2c6dfc5ac42aed,
            0x53380d139d95b3df,
            0x650a73548baf63de,
            0x766a0abb3c77b2a8,
            0x81c2c92e47edaee6,
            0x92722c851482353b,
            0xa2bfe8a14cf10364,
            0xa81a664bbc423001,
            0xc24b8b70d0f89791,
            0xc76c51a30654be30,
            0xd192e819d6ef5218,
            0xd69906245565a910,
            0xf40e35855771202a,
            0x106aa07032bbd1b8,
            0x19a4c116b8d2d0c8,
            0x1e376c085141ab53,
            0x2748774cdf8eeb99,
            0x34b0bcb5e19b48a8,
            0x391c0cb3c5c95a63,
            0x4ed8aa4ae3418acb,
            0x5b9cca4f7763e373,
            0x682e6ff3d6b2b8a3,
            0x748f82ee5defb2fc,
            0x78a5636f43172f60,
            0x84c87814a1f0ab72,
            0x8cc702081a6439ec,
            0x90befffa23631e28,
            0xa4506cebde82bde9,
            0xbef9a3f7b2c67915,
            0xc67178f2e372532b,
            0xca273eceea26619c,
            0xd186b8c721c0c207,
            0xeada7dd6cde0eb1e,
            0xf57d4f7fee6ed178,
            0x06f067aa72176fba,
            0x0a637dc5a2c898a6,
            0x113f9804bef90dae,
            0x1b710b35131c471b,
            0x28db77f523047d84,
            0x32caab7b40c72493,
            0x3c9ebe0a15c9bebc,
            0x431d67c49c100d4c,
            0x4cc5d4becb3e42b6,
            0x597f299cfc657e2a,
            0x5fcb6fab3ad6faec,
            0x6c44198c4a475817,
        ];

        fn rotr(x: u64, n: u32) -> u64 {
            x.rotate_right(n)
        }

        fn sha512(msg: &[u8]) -> [u8; 64] {
            let bit_len = (msg.len() as u128) * 8;
            let mut padded = msg.to_vec();
            padded.push(0x80);
            while padded.len() % 128 != 112 {
                padded.push(0);
            }
            padded.extend_from_slice(&bit_len.to_be_bytes());

            let mut h = IV;
            for chunk in padded.chunks(128) {
                let mut w = [0u64; 80];
                for (i, word) in chunk.chunks(8).enumerate() {
                    let mut buf = [0u8; 8];
                    buf.copy_from_slice(word);
                    w[i] = u64::from_be_bytes(buf);
                }
                for i in 16..80 {
                    let s0 = rotr(w[i - 15], 1) ^ rotr(w[i - 15], 8) ^ (w[i - 15] >> 7);
                    let s1 = rotr(w[i - 2], 19) ^ rotr(w[i - 2], 61) ^ (w[i - 2] >> 6);
                    w[i] = w[i - 16]
                        .wrapping_add(s0)
                        .wrapping_add(w[i - 7])
                        .wrapping_add(s1);
                }
                let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
                    (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
                for i in 0..80 {
                    let s1 = rotr(e, 14) ^ rotr(e, 18) ^ rotr(e, 41);
                    let ch = (e & f) ^ ((!e) & g);
                    let t1 = hh
                        .wrapping_add(s1)
                        .wrapping_add(ch)
                        .wrapping_add(K[i])
                        .wrapping_add(w[i]);
                    let s0 = rotr(a, 28) ^ rotr(a, 34) ^ rotr(a, 39);
                    let maj = (a & b) ^ (a & c) ^ (b & c);
                    let t2 = s0.wrapping_add(maj);
                    hh = g;
                    g = f;
                    f = e;
                    e = d.wrapping_add(t1);
                    d = c;
                    c = b;
                    b = a;
                    a = t1.wrapping_add(t2);
                }
                h[0] = h[0].wrapping_add(a);
                h[1] = h[1].wrapping_add(b);
                h[2] = h[2].wrapping_add(c);
                h[3] = h[3].wrapping_add(d);
                h[4] = h[4].wrapping_add(e);
                h[5] = h[5].wrapping_add(f);
                h[6] = h[6].wrapping_add(g);
                h[7] = h[7].wrapping_add(hh);
            }
            let mut out = [0u8; 64];
            for (i, word) in h.iter().enumerate() {
                out[i * 8..i * 8 + 8].copy_from_slice(&word.to_be_bytes());
            }
            out
        }

        fn b64url_unpadded(data: &[u8]) -> String {
            const CHARS: &[u8] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
            let mut out = String::new();
            for chunk in data.chunks(3) {
                let b0 = chunk[0] as u32;
                let b1 = *chunk.get(1).unwrap_or(&0) as u32;
                let b2 = *chunk.get(2).unwrap_or(&0) as u32;
                let n = (b0 << 16) | (b1 << 8) | b2;
                out.push(CHARS[(n >> 18) as usize & 63] as char);
                out.push(CHARS[(n >> 12) as usize & 63] as char);
                if chunk.len() > 1 {
                    out.push(CHARS[(n >> 6) as usize & 63] as char);
                }
                if chunk.len() > 2 {
                    out.push(CHARS[n as usize & 63] as char);
                }
            }
            out
        }

        for (preimage, expected) in [
            ("nte-rate-basis-load-77", DIGEST_BASIS_L77),
            ("load-dispatch-load-77", DIGEST_LOAD_L77),
            ("rate-confirmation-load-77", DIGEST_CONF_L77),
        ] {
            let digest = b64url_unpadded(&sha512(preimage.as_bytes()));
            assert_eq!(
                digest, expected,
                "ni digest for {preimage:?} must recompute byte-exact from its documented preimage"
            );
            assert_eq!(
                digest.len(),
                86,
                "unpadded Base64url sha-512 must be 86 chars"
            );
        }

        let v = read(FIXTURE_VALID);
        for expected in [DIGEST_BASIS_L77, DIGEST_LOAD_L77, DIGEST_CONF_L77] {
            assert!(
                v.contains(&format!("ni:///sha-512;{expected}")),
                "fixture must carry the recomputed digest {expected}"
            );
        }
    }

    #[test]
    fn leg3b_derivation_source_binding_is_pinned() {
        let facts = valid_fixture_facts();
        assert!(
            facts.contains(&pos(CONF_L77, "derived_from_source", BASIS_L77)),
            "the confirmation must derive from the NTE rate basis"
        );
        assert!(
            facts.contains(&pos(CONF_L77, "references_load", LOAD_L77)),
            "the confirmation must reference exactly its one load dispatch"
        );
        for f in &facts {
            let arr = f.as_array().expect("3-ary fact");
            assert_ne!(
                arr[0].as_str(),
                Some(BASIS_L77),
                "the NTE rate basis must not appear as a gated subject"
            );
        }
    }
}

mod nte_rate_confirm {
    //! Court: CACP NTE (Not-To-Exceed) PER-LOAD RATE CONFIRMATION family
    //! (PROPOSED code 0xE141, lane D3I-T6-1, DoD -3).

    use super::*;

    const REFUSE_N1: &str = "refuse_cacp_0xE141_confirm_without_load";
    const REFUSE_N2: &str = "refuse_cacp_0xE141_confirmation_not_per_load";
    const REFUSE_N3: &str = "refuse_cacp_0xE141_rate_not_derived_from_nte_cap";

    fn nte_rate_confirm_rules() -> Vec<Value> {
        let c = "?c";
        let d = "?d";
        vec![
            rule(
                pos(c, REFUSE_N1, "\"fired\""),
                vec![
                    pos(c, "rate_confirmation", "\"yes\""),
                    neg(c, "references_load", "\"yes\""),
                ],
            ),
            rule(
                pos(c, REFUSE_N2, "\"fired\""),
                vec![
                    pos(c, "rate_confirmation", "\"yes\""),
                    pos(d, "load", "\"yes\""),
                    neg(c, "per_load", d),
                ],
            ),
            rule(
                pos(c, REFUSE_N3, "\"fired\""),
                vec![
                    pos(c, "rate_confirmation", "\"yes\""),
                    pos(c, "references_load", d),
                    neg(c, "nte_cap_derived", d),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(nte_rate_confirm_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("references_load", "is", "edb-only"),
            pos("per_load", "is", "edb-only"),
            pos("nte_cap_derived", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(nte_rate_confirm_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_N1) && !fired(&resp, REFUSE_N2) && !fired(&resp, REFUSE_N3)
    }

    #[test]
    fn n1_fires_iff_confirmation_names_no_load() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("c1", "rate_confirmation", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_N1),
            "confirmation without a load must fire N1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("c1", "references_load", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_N1),
            "confirmation naming its load must NOT fire N1"
        );

        let fired_negative_only = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("c1", "references_load", "\"no\""),
            ],
        ]);
        assert!(
            fired(&fired_negative_only, REFUSE_N1),
            "a negative marker is not a positive one: N1 must still fire"
        );

        assert!(
            neutered_silent(
                "rate_confirmation",
                vec![vec![pos("c1", "rate_confirmation", "\"yes\"")]]
            ),
            "neutered rate_confirmation must silence N1..N3"
        );
    }

    #[test]
    fn n2_fires_iff_confirmation_is_not_per_load() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("d1", "load", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_N2),
            "blanket confirmation must fire N2: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("d1", "load", "\"yes\""),
                pos("c1", "per_load", "d1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_N2),
            "per-load confirmation must NOT fire N2"
        );

        let boundary = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("d1", "load", "\"yes\""),
                pos("d9", "load", "\"yes\""),
                pos("c1", "per_load", "d9"),
            ],
        ]);
        assert!(
            fired(&boundary, REFUSE_N2),
            "per_load to an unrelated load leaves (c1, d1) unconfirmed: N2 fires"
        );

        let neutered_load = derive_with_rules(
            neutered_rules("load"),
            vec![vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("d1", "load", "\"yes\""),
            ]],
        );
        assert!(
            !fired(&neutered_load, REFUSE_N2),
            "neutered load must silence N2: {neutered_load}"
        );
        let flipped_n2 = derive_with_rules(
            neutered_rules("per_load"),
            [
                edb_marker_facts(),
                vec![
                    pos("c1", "rate_confirmation", "\"yes\""),
                    pos("d1", "load", "\"yes\""),
                    pos("c1", "per_load", "d1"),
                ],
            ],
        );
        assert!(
            fired(&flipped_n2, REFUSE_N2),
            "neutered per_load on clean case must flip N2 ON: {flipped_n2}"
        );
    }

    #[test]
    fn n3_fires_iff_linked_confirmation_lacks_nte_cap_derivation() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("c1", "references_load", "d1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_N3),
            "linked confirmation without the NTE-cap derivation edge must fire N3: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("c1", "references_load", "d1"),
                pos("c1", "nte_cap_derived", "d1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_N3),
            "linked + NTE-cap-derived confirmation must NOT fire N3"
        );

        let unlinked = derive([
            edb_marker_facts(),
            vec![pos("c1", "rate_confirmation", "\"yes\"")],
        ]);
        assert!(
            !fired(&unlinked, REFUSE_N3),
            "unlinked confirmation must NOT fire N3 (it is N1/N2's case)"
        );

        let neutered_ref = derive_with_rules(
            neutered_rules("references_load"),
            vec![vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("c1", "references_load", "d1"),
            ]],
        );
        assert!(
            !fired(&neutered_ref, REFUSE_N3),
            "neutered references_load must silence N3: {neutered_ref}"
        );
        let flipped_n3 = derive_with_rules(
            neutered_rules("nte_cap_derived"),
            [
                edb_marker_facts(),
                vec![
                    pos("c1", "rate_confirmation", "\"yes\""),
                    pos("c1", "references_load", "d1"),
                    pos("c1", "nte_cap_derived", "d1"),
                ],
            ],
        );
        assert!(
            fired(&flipped_n3, REFUSE_N3),
            "neutered nte_cap_derived on clean case must flip N3 ON: {flipped_n3}"
        );
    }

    #[test]
    fn red_witness_facts_fire_the_families() {
        let resp = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "rate_confirmation", "\"yes\""),
                pos("d1", "load", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&resp, REFUSE_N1) && fired(&resp, REFUSE_N2) && !fired(&resp, REFUSE_N3),
            "the unlinked red-witness facts must fire N1 and N2 (N3 is the linked-case law): {resp}"
        );
    }

    #[test]
    fn program_is_stratified() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": nte_rate_confirm_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_N1, REFUSE_N2, REFUSE_N3] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(
            max >= 1,
            "N-family negation-carrying program needs strata above 0: {r}"
        );
    }
}

mod nte_rate_confirmation {
    //! Court: CACP per-load NTE RATE CONFIRMATION with RANK-INTEGRATION family
    //! (PROPOSED code 0xE141, lane D3I-T6-6).

    use super::*;

    const REFUSE_RC1: &str = "refuse_cacp_0xE141_confirmation_without_load";
    const REFUSE_RC2: &str = "refuse_cacp_0xE141_rate_not_derived";
    const REFUSE_RC3: &str = "refuse_cacp_0xE141_rate_outside_nte";

    fn rate_confirmation_rules() -> Vec<Value> {
        let a = "?a";
        let l = "?l";
        vec![
            rule(
                pos(a, REFUSE_RC1, "\"fired\""),
                vec![
                    pos(a, "confirmation", "\"yes\""),
                    pos(l, "load", "\"yes\""),
                    neg(a, "references", l),
                ],
            ),
            rule(
                pos(a, REFUSE_RC2, "\"fired\""),
                vec![
                    pos(a, "confirmation", "\"yes\""),
                    pos(a, "references", l),
                    neg(a, "derived_from", l),
                ],
            ),
            rule(
                pos(a, REFUSE_RC3, "\"fired\""),
                vec![
                    pos(a, "confirmation", "\"yes\""),
                    pos(a, "references", l),
                    neg(a, "within_nte", l),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(rate_confirmation_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("references", "is", "edb-only"),
            pos("derived_from", "is", "edb-only"),
            pos("within_nte", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(rate_confirmation_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_RC1) && !fired(&resp, REFUSE_RC2) && !fired(&resp, REFUSE_RC3)
    }

    #[test]
    fn rc1_fires_iff_no_references_fact_exists() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("l1", "load", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_RC1),
            "confirmation without a referenced load must fire RC-1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("l1", "load", "\"yes\""),
                pos("a1", "references", "l1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_RC1),
            "per-load scoped confirmation must NOT fire RC-1"
        );

        let unrelated = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("l1", "load", "\"yes\""),
                pos("a1", "references", "l9"),
            ],
        ]);
        assert!(
            fired(&unrelated, REFUSE_RC1),
            "an edge to an unrelated load must NOT satisfy the per-load scope law"
        );

        assert!(
            neutered_silent(
                "confirmation",
                vec![vec![
                    pos("a1", "confirmation", "\"yes\""),
                    pos("l1", "load", "\"yes\""),
                ]]
            ),
            "neutered confirmation must silence RC-1..RC-3"
        );
    }

    #[test]
    fn rc2_fires_iff_confirmation_is_linked_but_underived() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("a1", "references", "l1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_RC2),
            "a linked but underived rate claim must fire RC-2: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("a1", "references", "l1"),
                pos("a1", "derived_from", "l1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_RC2),
            "a derived rate claim must NOT fire RC-2"
        );

        let wrong_target = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("a1", "references", "l1"),
                pos("a1", "derived_from", "t9"),
            ],
        ]);
        assert!(
            fired(&wrong_target, REFUSE_RC2),
            "a derivation edge to an unrelated tender must fire RC-2"
        );

        assert!(
            neutered_silent(
                "references",
                vec![vec![
                    pos("a1", "confirmation", "\"yes\""),
                    pos("a1", "references", "l1"),
                ]]
            ),
            "neutered references must silence RC-1..RC-3"
        );
    }

    #[test]
    fn rc3_fires_iff_no_within_nte_fact_exists() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("a1", "references", "l1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_RC3),
            "a rate not proven within the NTE ceiling must fire RC-3: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("a1", "references", "l1"),
                pos("a1", "within_nte", "l1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_RC3),
            "a rate within the NTE ceiling must NOT fire RC-3"
        );

        let negative_only = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "confirmation", "\"yes\""),
                pos("a1", "references", "l1"),
                pos("a1", "within_nte", "\"no\""),
            ],
        ]);
        assert!(
            fired(&negative_only, REFUSE_RC3),
            "a negative within_nte marker is not a positive one: RC-3 must fire"
        );

        let neutered_clean = derive_with_rules(
            neutered_rules("within_nte"),
            [
                edb_marker_facts(),
                vec![
                    pos("a1", "confirmation", "\"yes\""),
                    pos("a1", "references", "l1"),
                    pos("a1", "within_nte", "l1"),
                ],
            ],
        );
        assert!(
            fired(&neutered_clean, REFUSE_RC3),
            "neutered within_nte must flip RC-3 ON even when within_nte(a1, l1) holds: {neutered_clean}"
        );
    }

    #[test]
    fn program_is_stratified() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": rate_confirmation_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must evaluate, not refuse: {resp}"
        );
    }
}

mod carrier_shipper_broker_role {
    //! Court: CACP CARRIER-SHIPPER-BROKER ROLE family
    //! (PROPOSED code 0xE143, lane D3I-T12-1, DoD -3).

    use super::*;

    const REFUSE_R1: &str = "refuse_cacp_0xE143_broker_without_carrier_link";
    const REFUSE_R2: &str = "refuse_cacp_0xE143_broker_without_shipper_link";
    const REFUSE_R3: &str = "refuse_cacp_0xE143_role_without_digest_material";

    fn role_rules() -> Vec<Value> {
        let b = "?b";
        let e = "?e";
        vec![
            rule(
                pos(b, REFUSE_R1, "\"fired\""),
                vec![
                    pos(b, "broker", "\"yes\""),
                    neg(b, "links_carrier", "\"yes\""),
                ],
            ),
            rule(
                pos(b, REFUSE_R2, "\"fired\""),
                vec![
                    pos(b, "broker", "\"yes\""),
                    neg(b, "links_shipper", "\"yes\""),
                ],
            ),
            rule(
                pos(e, REFUSE_R3, "\"fired\""),
                vec![
                    pos(e, "role_entity", "\"yes\""),
                    neg(e, "carries_digest", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(role_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("links_carrier", "is", "edb-only"),
            pos("links_shipper", "is", "edb-only"),
            pos("carries_digest", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(role_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_R1) && !fired(&resp, REFUSE_R2) && !fired(&resp, REFUSE_R3)
    }

    #[test]
    fn r1_fires_iff_broker_lacks_carrier_link() {
        let fired_case = derive([edb_marker_facts(), vec![pos("b1", "broker", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_R1),
            "broker without a carrier party must fire R1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "broker", "\"yes\""),
                pos("b1", "links_carrier", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R1),
            "broker naming its carrier party must NOT fire R1"
        );

        let wrong_party = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "broker", "\"yes\""),
                pos("b1", "links_shipper", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&wrong_party, REFUSE_R1),
            "a shipper party is not a carrier party: R1 must still fire"
        );

        assert!(
            neutered_silent("broker", vec![vec![pos("b1", "broker", "\"yes\"")]]),
            "neutered broker must silence R1..R3"
        );
    }

    #[test]
    fn r2_fires_iff_broker_lacks_shipper_link() {
        let fired_case = derive([edb_marker_facts(), vec![pos("b1", "broker", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_R2),
            "broker without a shipper party must fire R2: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "broker", "\"yes\""),
                pos("b1", "links_carrier", "\"yes\""),
                pos("b1", "links_shipper", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R2) && !fired(&clean, REFUSE_R1),
            "fully-linked broker must NOT fire R1 or R2"
        );

        let two_carriers = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "broker", "\"yes\""),
                pos("b1", "links_carrier", "\"yes\""),
                pos("b2", "broker", "\"yes\""),
                pos("b2", "links_carrier", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&two_carriers, REFUSE_R2),
            "carrier links alone never satisfy the shipper join: R2 fires"
        );

        let flipped = derive_with_rules(
            neutered_rules("links_shipper"),
            [
                edb_marker_facts(),
                vec![
                    pos("b1", "broker", "\"yes\""),
                    pos("b1", "links_carrier", "\"yes\""),
                    pos("b1", "links_shipper", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&flipped, REFUSE_R2),
            "neutered links_shipper must flip R2 ON on the clean case: {flipped}"
        );
    }

    #[test]
    fn r3_fires_iff_role_entity_lacks_digest_material() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("e1", "role_entity", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R3),
            "role entity without digest material must fire R3: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("e1", "role_entity", "\"yes\""),
                pos("e1", "carries_digest", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R3),
            "digest-backed role entity must NOT fire R3"
        );

        let negative_only = derive([
            edb_marker_facts(),
            vec![
                pos("e1", "role_entity", "\"yes\""),
                pos("e1", "carries_digest", "\"no\""),
            ],
        ]);
        assert!(
            fired(&negative_only, REFUSE_R3),
            "a negative marker is not a positive one: R3 must still fire"
        );

        assert!(
            neutered_silent(
                "role_entity",
                vec![vec![pos("e1", "role_entity", "\"yes\"")]]
            ),
            "neutered role_entity must silence R1..R3"
        );
    }

    #[test]
    fn stratification_is_lawful_for_the_role_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": role_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only role family: {resp}"
        );
    }
}

mod carrier_shipper_broker_role_rank_integration {
    //! Court: CACP CARRIER-SHIPPER-BROKER ROLE PENALTY-FREE RANK-INTEGRATION
    //! family (PROPOSED code 0xE145, lane D3I-T12-6, DoD -3).

    use super::*;

    const REFUSE_RSR1: &str = "refuse_cacp_0xE145_broker_rank_not_derived";
    const REFUSE_RSR2: &str = "refuse_cacp_0xE145_party_out_of_order";

    fn broker_rank_rules() -> Vec<Value> {
        let b = "?b";
        let b2 = "?b2";
        let p = "?p";
        vec![
            rule(
                pos(b, REFUSE_RSR1, "\"fired\""),
                vec![
                    pos(b, "broker", "\"yes\""),
                    pos(b, "broker_party_ref", p),
                    neg(b, "rank_join_conserved", p),
                ],
            ),
            rule(
                pos(p, REFUSE_RSR2, "\"fired\""),
                vec![
                    pos(p, "role_entity", "\"yes\""),
                    pos(b2, "broker", "\"yes\""),
                    neg(p, "party_precedes", b2),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(broker_rank_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("rank_join_conserved", "is", "edb-only"),
            pos("party_precedes", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(broker_rank_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_RSR1) && !fired(&resp, REFUSE_RSR2)
    }

    #[test]
    fn rsr1_fires_iff_broker_party_rank_join_not_conserved() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "broker", "\"yes\""),
                pos("b1", "broker_party_ref", "p1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_RSR1),
            "linked broker with an unconserved rank join must fire RSR1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "broker", "\"yes\""),
                pos("b1", "broker_party_ref", "p1"),
                pos("b1", "rank_join_conserved", "p1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_RSR1),
            "broker with a conserved rank join must NOT fire RSR1"
        );

        let partial = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "broker", "\"yes\""),
                pos("b1", "broker_party_ref", "p1"),
                pos("b1", "broker_party_ref", "p2"),
                pos("b1", "rank_join_conserved", "p1"),
            ],
        ]);
        assert!(
            fired(&partial, REFUSE_RSR1),
            "one conserved party leg never satisfies the other: RSR1 fires"
        );

        assert!(
            neutered_silent(
                "broker",
                vec![vec![
                    pos("b1", "broker", "\"yes\""),
                    pos("b1", "broker_party_ref", "p1"),
                ]]
            ),
            "neutered broker must silence RSR1..RSR2"
        );
    }

    #[test]
    fn rsr2_fires_iff_party_does_not_precede_broker() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("p1", "role_entity", "\"yes\""),
                pos("b1", "broker", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_RSR2),
            "party not preceding its joining broker must fire RSR2: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("p1", "role_entity", "\"yes\""),
                pos("b1", "broker", "\"yes\""),
                pos("p1", "party_precedes", "b1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_RSR2),
            "party declared before its broker must NOT fire RSR2"
        );

        let wrong_pair = derive([
            edb_marker_facts(),
            vec![
                pos("p1", "role_entity", "\"yes\""),
                pos("b1", "broker", "\"yes\""),
                pos("b2", "broker", "\"yes\""),
                pos("p1", "party_precedes", "b2"),
            ],
        ]);
        assert!(
            fired(&wrong_pair, REFUSE_RSR2),
            "precedence toward a different broker is not precedence toward b1: RSR2 fires"
        );

        assert!(
            neutered_silent(
                "role_entity",
                vec![vec![
                    pos("p1", "role_entity", "\"yes\""),
                    pos("b1", "broker", "\"yes\""),
                ]]
            ),
            "neutered role_entity must silence RSR1..RSR2"
        );
    }

    #[test]
    fn stratification_is_lawful_for_the_broker_rank_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": broker_rank_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only broker rank family: {resp}"
        );
    }
}

mod double_broker_detection {
    //! Court: CACP double-broker-detection datalog family
    //! (PROPOSED code 0xE14A, lane D3I-T15-2, DoD -3).

    use super::*;

    const REFUSE_0xE14A_JOIN: &str = "refuse_cacp_0xE14A_double_broker_join";
    const REFUSE_0xE14A_UNPAIRED: &str = "refuse_cacp_0xE14A_unpaired_role_claim";

    fn double_broker_rules() -> Vec<Value> {
        vec![
            rule(
                pos("?c1", REFUSE_0xE14A_JOIN, "\"fired\""),
                vec![
                    pos("?c1", "broker_role_claim", "\"yes\""),
                    pos("?c1", "references_shipper", "?s"),
                    pos("?c1", "references_carrier", "?r"),
                    pos("?p", "pair_shipper", "?s"),
                    pos("?p", "pair_carrier", "?r"),
                    pos("?p", "pair_claim", "?c2"),
                    pos("?c2", "claim_agent", "?a2"),
                    pos("?c1", "claim_agent", "?a1"),
                    neg("?a1", "equal", "?a2"),
                ],
            ),
            rule(
                pos("?c1", REFUSE_0xE14A_UNPAIRED, "\"fired\""),
                vec![
                    pos("?c1", "broker_role_claim", "\"yes\""),
                    neg("?c1", "paired", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(double_broker_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("equal", "is", "edb-only"),
            pos("paired", "is", "edb-only"),
        ]
    }

    #[test]
    fn strata_check_succeeds_over_the_double_broker_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": double_broker_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_0xE14A_JOIN, REFUSE_0xE14A_UNPAIRED] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(double_broker_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_0xE14A_JOIN) && !fired(&resp, REFUSE_0xE14A_UNPAIRED)
    }

    fn fired_join_facts() -> Vec<Value> {
        vec![
            pos("c1", "broker_role_claim", "\"yes\""),
            pos("c1", "references_shipper", "\"ship:s1\""),
            pos("c1", "references_carrier", "\"carr:r1\""),
            pos("c2", "broker_role_claim", "\"yes\""),
            pos("c2", "references_shipper", "\"ship:s1\""),
            pos("c2", "references_carrier", "\"carr:r1\""),
            pos("p1", "pair_shipper", "\"ship:s1\""),
            pos("p1", "pair_carrier", "\"carr:r1\""),
            pos("p1", "pair_claim", "c1"),
            pos("p1", "pair_claim", "c2"),
            pos("c1", "claim_agent", "\"broker:b1\""),
            pos("c2", "claim_agent", "\"broker:b2\""),
            pos("\"broker:b1\"", "equal", "\"broker:b1\""),
            pos("\"broker:b2\"", "equal", "\"broker:b2\""),
        ]
    }

    #[test]
    fn b1_fires_iff_two_distinct_brokers_claim_the_same_counterparty_pair() {
        let fired_case = derive([edb_marker_facts(), fired_join_facts()]);
        assert!(
            fired(&fired_case, REFUSE_0xE14A_JOIN),
            "two distinct brokers over one counterparty pair must fire B1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "broker_role_claim", "\"yes\""),
                pos("c1", "references_shipper", "\"ship:s1\""),
                pos("c1", "references_carrier", "\"carr:r1\""),
                pos("c2", "broker_role_claim", "\"yes\""),
                pos("c2", "references_shipper", "\"ship:s1\""),
                pos("c2", "references_carrier", "\"carr:r1\""),
                pos("p1", "pair_shipper", "\"ship:s1\""),
                pos("p1", "pair_carrier", "\"carr:r1\""),
                pos("p1", "pair_claim", "c1"),
                pos("p1", "pair_claim", "c2"),
                pos("c1", "claim_agent", "\"broker:b1\""),
                pos("c2", "claim_agent", "\"broker:b1\""),
                pos("\"broker:b1\"", "equal", "\"broker:b1\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE14A_JOIN),
            "a single broker over one counterparty pair must NOT fire B1"
        );

        let different_pair = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "broker_role_claim", "\"yes\""),
                pos("c1", "references_shipper", "\"ship:s1\""),
                pos("c1", "references_carrier", "\"carr:r1\""),
                pos("c2", "broker_role_claim", "\"yes\""),
                pos("c2", "references_shipper", "\"ship:s2\""),
                pos("c2", "references_carrier", "\"carr:r1\""),
                pos("p1", "pair_shipper", "\"ship:s1\""),
                pos("p1", "pair_carrier", "\"carr:r1\""),
                pos("p2", "pair_shipper", "\"ship:s2\""),
                pos("p2", "pair_carrier", "\"carr:r1\""),
                pos("p1", "pair_claim", "c1"),
                pos("p2", "pair_claim", "c2"),
                pos("c1", "claim_agent", "\"broker:b1\""),
                pos("c2", "claim_agent", "\"broker:b2\""),
                pos("\"broker:b1\"", "equal", "\"broker:b1\""),
                pos("\"broker:b2\"", "equal", "\"broker:b2\""),
            ],
        ]);
        assert!(
            !fired(&different_pair, REFUSE_0xE14A_JOIN),
            "distinct brokers over DIFFERENT counterparty pairs must NOT fire B1"
        );

        let neutered_b1 = derive_with_rules(
            neutered_rules("claim_agent"),
            [edb_marker_facts(), fired_join_facts()],
        );
        assert!(
            !fired(&neutered_b1, REFUSE_0xE14A_JOIN),
            "neutered claim_agent must silence B1"
        );
    }

    #[test]
    fn b2_fires_iff_a_role_claim_binds_to_no_pair() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("cx", "broker_role_claim", "\"yes\""),
                pos("cx", "claim_agent", "\"broker:b9\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE14A_UNPAIRED),
            "an unpaired broker-role-claim must fire B2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("cx", "broker_role_claim", "\"yes\""),
                pos("cx", "claim_agent", "\"broker:b9\""),
                pos("p9", "pair_claim", "\"cx\""),
                pos("cx", "paired", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE14A_UNPAIRED),
            "a paired broker-role-claim must NOT fire B2"
        );

        let non_claim = derive([
            edb_marker_facts(),
            vec![
                pos("s1", "shipper_record", "\"yes\""),
                pos("p1", "pair_shipper", "\"s1\""),
            ],
        ]);
        assert!(
            !fired(&non_claim, REFUSE_0xE14A_UNPAIRED) && !fired(&non_claim, REFUSE_0xE14A_JOIN),
            "non-claim payloads must NOT fire B2 or B1"
        );

        assert!(
            neutered_silent(
                "broker_role_claim",
                vec![
                    edb_marker_facts(),
                    vec![pos("cx", "broker_role_claim", "\"yes\"")]
                ]
            ),
            "neutered broker_role_claim must silence B2"
        );
    }
}
