//! Consolidated Chicago-pure court covering:
//! 1. SHA-512 known-answer vectors + 1-bit flip inequality witness.
//! 2. Source mutant-marker scanner + synthetic anti-vacuity witness.
//! 3. Qualification algebra lattice, falsifier generation, profile inheritance,
//!    OCEL temporal ordering, and their negative refusal witnesses.

use std::fs;
use std::path::Path;

// Official SHA-512 (FIPS 180-4) vectors over deterministic byte sequence `i % 251`.
// Input for length `n` is bytes `i % 251`; digest is lowercase hex (64 bytes / 128 hex).
const KAT: [(usize, &str); 35] = [
    (
        0,
        "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e",
    ),
    (
        1,
        "b8244d028981d693af7b456af8efa4cad63d282e19ff14942c246e50d9351d22704a802a71c3580b6370de4ceb293c324a8423342557d4e5c38438f0e36910ee",
    ),
    (
        2,
        "80536c6170dd8626dc081af148d39ec2fd5d090cc578a76647e7903fd34bd02e4333ece57b0e24ff116f43429b6ff541834bd40ef0c8d3563acef5ed0fd254b8",
    ),
    (
        3,
        "8081da5f9c1e3d0e1aa16f604d5e5064543cff5d7bace2bb312252461e151b3fe0f034ea8dc1dacff3361a892d625fbe1b614cda265f87a473c24b0fa1d91dfd",
    ),
    (
        4,
        "4ec54b09e2b209ddb9a678522bb451740c513f488cb27a0883630718571745141920036aebdb78c0b4cd783a4a6eecc937a40c6104e427512d709a634b412f60",
    ),
    (
        5,
        "b7b70a0b14d7fa213c6ccd3cbffc8bb8f8e11a85f1113b0eb26a00208f2b9b3a1dd4aaf39962861e16ab062274342a1ce1f9dba3654f36fc338245589f296c28",
    ),
    (
        6,
        "2f3831bccc94cf061bcfa5f8c23c1429d26e3bc6b76edad93d9025cb91c903af6cf9c935dc37193c04c2c66e7d9de17c358284418218afea2160147aaa912f4c",
    ),
    (
        7,
        "b7c0b47f42f7202bf7d28d6834bee365fc01ce3f0c8c8df24b4d940406c2e9c230ba88854e946ebcd786c18c748969fdf012362b7c96400604b6058950feaad4",
    ),
    (
        8,
        "8a414c5860cf1be7bc8531442f69a65ef2ecf0b7cad9994bcb407097eb74ccb92e93aabd24bde60331123b4d900684ca7be6027099d4946bf537f4d6c6df3d82",
    ),
    (
        63,
        "9dc9c5598e55dc42955695320839788e353f1d7f6ba74df74c80a8a52f463c0697f57f68835d1418f4ce9b6530cd79bd0f4c6f7e13c93feb1218c0b65c2c0561",
    ),
    (
        64,
        "ee4320ebaf3fdb4f2c832b137200c08e235e0fa7bbd0eb1740c7063ba8a0d151da77e003398e1714a955d475b05e3e950b639503b452ec185de4229bc4873949",
    ),
    (
        65,
        "02856cef735f9acec6b9e33f0fbc8f9804d2aa54187f382b8ae842e5d3696c07459aad2a5aed25ea5e117eb1c7ba35da6a7a8adce9e6afe3ad79e9fa42d5bba8",
    ),
    (
        127,
        "eab89674feaa34e27aebeeff3c0a4d70070bb872d5e9f186cf1dbbdee517b6e35724d629ff025a5b07185e911ada7e3c8acf830aa0e4f71777bd2d44f504f7f0",
    ),
    (
        128,
        "1dffd5e3adb71d45d2245939665521ae001a317a03720a45732ba1900ca3b8351fc5c9b4ca513eba6f80bc7b1d1fdad4abd13491cb824d61b08d8c0e1561b3f7",
    ),
    (
        129,
        "1d9da57fbbdab09afb3506ab2d223d06109d65c1c8ad197f50138f714bc4c3f2fe5787922639c680acad1c651f955990425954ce2cba0c5cc83f2667d878eb0f",
    ),
    (
        1023,
        "c260dc7074f5d12c5226aecfdb8e3f9b6457b14d980aa0d28b2082d78377ee8c33d65466d9f369cfb347e86d806ab5a9488dd93b63252341106f3604d8e96879",
    ),
    (
        1024,
        "9af3eed7e9dd11428bb922c6830c32065154532303781f8ea4f20792d616703884d564ebfd2bfa65faed8fc8fd91d9e1d3f12897fbb1e2247632db70ce30573e",
    ),
    (
        1025,
        "1f0cb287c12671e2f498170ff2762886686ceb88b7d63f944708d3060752376ff38e4a88ab7ceb0bb437083e7f1d051049b8d94356e72e4d59adcc102f585ac0",
    ),
    (
        2048,
        "586dec844d81eca239c38078af4e1531b7490aff64b7bc8939c7613b7332653eb142638f5e53c7fa755315bc25dbe97979deb832e586e9c7c5dd9cfb318b8940",
    ),
    (
        2049,
        "c86261239b9dbf452f0b5ba56fd312c5f3eced55cfa7057e522a378fa5a707fbababd9c7c559160dd5b64a9826cf2db5e09a99fcdb8f411c8ae2f26f9bee8395",
    ),
    (
        3072,
        "1e287e9aac34fe5a7471d2c0de64d49e9587c8818825f411ad076a18fd898ca72940b9b5e906c0df2c2a003eedf31ade6355175aa98cbc678c1a9f33ba7a008a",
    ),
    (
        3073,
        "22c0842940ca4deab80afea00b266e0954657e23dd7088701290c37cb52229487f51606d4c91f816a06ddd7e31e4e2d2c8f438313d9a1ca60f978881eaefceb6",
    ),
    (
        4096,
        "3b5e033c335c4a168b9b370c752db690ede9cc918abb9a2d18736536c83908ddd4be0bef9018c9fc2b4700befa1d91bf12cee544e0c06cdcea822bf2ebdf36a2",
    ),
    (
        4097,
        "792d06a3e2418827f6059cd78dbb16d07bf86bfd3f542e326dac9fe5ed9e5037cdd2ac00be625add28e0e2408aa6118671e9e57872c6b78a327b1692be444078",
    ),
    (
        5120,
        "054c48a4cbe912b341f3e45ad5e73961b7cc67f2b1f4d47999958bec47d040cf3dadece423278c8f666a008fac7a53a4e7661b19a531dd6b88d2bf7ae9aa4ecb",
    ),
    (
        5121,
        "b85a273680ac5038ab5056dd2c02691a22e853f96be5ea945ef9e332a9edd73b2d7812d739762027f535206d4e9124da914bda458ff65093396302f47da06f96",
    ),
    (
        6144,
        "b5db874932e5b8561da0e1462ceb9cc5e1e504c913d594f768cf770e8978d23a067cdd8cb533f06f27945188543ac24866916f0d8a3da66ef1f72e0d6c10479c",
    ),
    (
        6145,
        "d3b6961f70dd3695323f2de0b2253cf299dcaea6ef6e6e30d762ab2ec422eb0667c82ac571fb719a5b437466181723c6617c9335a38cef566913ed07a8bf1026",
    ),
    (
        7168,
        "a1b4ecca2194e67ddbce9c45ce8cc5e7fbc88484992a2211d2925a810ebf6f80049635d8d4da71e56fa05e83143e602dde1d4530d4486f15c0f1d354d988d597",
    ),
    (
        7169,
        "985ff6149b9f49a72e2b577609646ce8d3b58ddd6ee0db4715258a30b9c7141459d77dc9c7c207a3709fed1613d8131838943ed69e3e2c255a06c58c189b8104",
    ),
    (
        8192,
        "80b7e9a1fceebc4d2552a21ef78c0bc39008b9454f6f647f06ac2767de3a0225dcfd517f71604cfc5a6dfc2eba5106da66c26eaef3141249cc699a085f600e81",
    ),
    (
        8193,
        "825d72249c6adeff4ab01490f1dcf174bb1872bafe8deae51bb9f7ead43be084cd690306fe2b20fa7b791bf32efe814b8b06667df2eb6235ff2c1bbbfb9a0e4a",
    ),
    (
        16384,
        "7b44b9db91a7c2fc297ed21471c4aa8524f16a56e7bdc0edaed54016c685976016b1d9820d398fa993296665ca192eef09b636c7616da3192708a1b40f2e1272",
    ),
    (
        31744,
        "884bcc1b61bcce54830265ad44e240e6f742a30d473775a39c92c4e5c95032f9ec1a7eff516567b7846fae9ddc8f6a2828e1f763ac630f1bbfe631ed87e6428a",
    ),
    (
        102400,
        "2acda2d1386c8cd9ef01c797cfd154b073e7ea26e4c5741e9f2aee089dc8106cb887526d5bbb04920c2b742b2dab945e2a8db4cd31f58ac945aec9df89b1f18d",
    ),
];

fn kat_input(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

#[test]
fn sha512_kat_matches_official_vectors_and_flips_on_one_bit() {
    assert_eq!(KAT.len(), 35);
    for (len, expected) in KAT {
        assert_eq!(expected.len(), 128, "row len={len}: expected 128 hex chars");
        let mut data = kat_input(len);
        let digest = graphlaw::canon::sha512_hex(&data);
        assert_eq!(digest, expected, "graphlaw SHA-512 mismatch at len={len}");
        // Negative mutant witness: flipping 1 bit changes the digest.
        if len > 0 {
            data[len / 2] ^= 0x01;
            let mutated = graphlaw::canon::sha512_hex(&data);
            assert_ne!(digest, mutated, "no flip at len={len}");
        }
    }
}

fn walk_mutant_markers(dir: &Path, hits: &mut Vec<String>) {
    let marker = concat!("changed by ", "cargo-mutants");
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if path.is_dir() {
            if !matches!(name.as_str(), "target" | "vendor" | "mutants.out" | ".git")
                && !name.starts_with("target-")
            {
                walk_mutant_markers(&path, hits);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            for (n, line) in text.lines().enumerate() {
                if line.contains(marker) {
                    hits.push(format!("{}:{}", path.display(), n + 1));
                }
            }
        }
    }
}

#[test]
fn no_mutant_markers_in_source_with_anti_vacuity_witness() {
    // Positive invariant: real tracked source carries no leaked mutant edits.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut hits = Vec::new();
    for d in ["src", "tests", "wasm", "crates"] {
        walk_mutant_markers(&root.join(d), &mut hits);
    }
    assert!(hits.is_empty(), "leaked mutant edits:\n{}", hits.join("\n"));

    // Negative mutant witness: prove the scanner actually catches a marker.
    let tmp = std::env::temp_dir().join(format!("graphlaw_mutant_witness_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let clean = tmp.join("clean.rs");
    let poisoned = tmp.join("poisoned.rs");
    fs::write(&clean, "pub fn ok() -> bool { true }\n").unwrap();
    fs::write(
        &poisoned,
        concat!(
            "pub fn bad() -> bool {\n    true // ",
            "changed by ",
            "cargo-mutants\n}\n"
        ),
    )
    .unwrap();
    let mut witness_hits = Vec::new();
    walk_mutant_markers(&tmp, &mut witness_hits);
    let _ = fs::remove_dir_all(&tmp);
    assert_eq!(witness_hits.len(), 1, "expected exactly 1 witness hit");
    assert!(
        witness_hits[0].ends_with("poisoned.rs:2"),
        "got {:?}",
        witness_hits
    );
}

#[cfg(feature = "abi")]
mod qualification {
    use std::collections::BTreeSet;

    use graphlaw::qualification::{
        Observation, Standing, compose_courts, evaluate, generate_falsifier, rung,
        temporal_rule_holds,
    };
    use serde_json::{Value, json};

    fn parsed(text: &str) -> Value {
        serde_json::from_str(text).expect("fixture is valid JSON")
    }

    fn full_obs() -> Observation {
        Observation {
            attempt_observed: true,
            violation_observed: false,
            independent_observer: true,
            postconditions_satisfied: true,
            durable_evidence: true,
            crash_observed: false,
            crash_reconciled: false,
        }
    }

    #[test]
    fn standing_lattice_enforces_anti_vacuity_observer_and_crash_guards() {
        assert_eq!(evaluate(full_obs()), Standing::Qualified);
        assert_eq!(rung(full_obs()), Standing::Qualified);

        let no_attempt = Observation {
            attempt_observed: false,
            ..full_obs()
        };
        assert_eq!(evaluate(no_attempt), Standing::Unknown);
        assert_eq!(rung(no_attempt), Standing::Observed);
        assert_eq!(
            rung(Observation {
                independent_observer: false,
                ..no_attempt
            }),
            Standing::Unqualified
        );

        let no_observer = Observation {
            independent_observer: false,
            ..full_obs()
        };
        assert_eq!(evaluate(no_observer), Standing::Unknown);
        assert_eq!(rung(no_observer), Standing::Attacked);

        let transient = Observation {
            durable_evidence: false,
            ..full_obs()
        };
        assert_eq!(evaluate(transient), Standing::Unknown);
        assert_eq!(rung(transient), Standing::Attacked);

        let crash_unreconciled = Observation {
            crash_observed: true,
            ..full_obs()
        };
        assert_eq!(evaluate(crash_unreconciled), Standing::Unknown);
        assert_eq!(rung(crash_unreconciled), Standing::Unknown);
        assert_eq!(
            evaluate(Observation {
                crash_reconciled: true,
                ..crash_unreconciled
            }),
            Standing::Qualified
        );

        let violated = Observation {
            violation_observed: true,
            postconditions_satisfied: false,
            ..full_obs()
        };
        assert_eq!(evaluate(violated), Standing::Refused);
        assert_eq!(rung(violated), Standing::Refused);
    }

    #[test]
    fn semantic_laws_generate_falsifiers_and_refuse_invalid_specs() {
        let cases = [
            (
                include_str!("../qualification/laws/exact_subject.json"),
                json!({"subject_digest": format!("sha512:{}", "a".repeat(128))}),
            ),
            (
                include_str!("../qualification/laws/collaborator_identity.json"),
                json!({"collaborator_digest": "urn:chicago:real-collaborator"}),
            ),
            (
                include_str!("../qualification/laws/replay_identity.json"),
                json!({"replay_digest": format!("sha512:{}", "b".repeat(128))}),
            ),
            (
                include_str!("../qualification/laws/attempt_presence.json"),
                json!({"attempt_observed": true}),
            ),
            (
                include_str!("../qualification/laws/temporal_order.json"),
                json!({"event_order": ["prepare", "actuate"]}),
            ),
            (
                include_str!("../qualification/laws/authority_ceiling.json"),
                json!({"authority": "NONE"}),
            ),
            (
                include_str!("../qualification/laws/observer_independence.json"),
                json!({"observer_independent": true}),
            ),
            (
                include_str!("../qualification/laws/crash_reconciliation.json"),
                json!({"reconciled": true}),
            ),
            (
                include_str!("../qualification/laws/bounded_autonomy.json"),
                json!({"autonomy_limit": 8, "autonomy_steps": 8}),
            ),
        ];

        for (law_text, seed) in cases {
            let law = parsed(law_text);
            let attack = generate_falsifier(&law, &seed).expect("supported law mutation");
            assert_eq!(attack["authority"], "NONE");
            assert_eq!(attack["consequence"], "EVIDENCE_ONLY");
            assert_eq!(attack["law"], law["law"]);
            assert_eq!(attack["expected"], law["falsifier"]["expect"]);
            assert_ne!(attack["candidate"], seed);
        }

        // Negative mutant refusals on malformed law / seed transitions.
        let bad_mutation = json!({
            "law": "x", "dimension": "d",
            "falsifier": {"mutation": "no_such_mutation", "expect": "REFUSED"}
        });
        assert!(generate_falsifier(&bad_mutation, &json!({})).is_err());
        let temporal = parsed(include_str!("../qualification/laws/temporal_order.json"));
        assert!(generate_falsifier(&temporal, &json!({"event_order": ["only_one"]})).is_err());
        let autonomy = parsed(include_str!("../qualification/laws/bounded_autonomy.json"));
        assert!(generate_falsifier(&autonomy, &json!({"autonomy_limit": u64::MAX})).is_err());
    }

    #[test]
    fn profile_composition_is_monotone_and_refuses_dropped_parent() {
        let universal = parsed(include_str!("../qualification/profiles/universal.json"));
        let fibo = parsed(include_str!(
            "../qualification/profiles/fibo_high_value_finance.json"
        ));
        let effective = compose_courts(&universal, &fibo).expect("valid inheritance");

        for court in universal["courts"].as_array().expect("universal courts") {
            assert!(effective.contains(court.as_str().expect("court id")));
        }
        for finance_court in [
            "transaction_identity",
            "amount_currency_integrity",
            "counterparty_identity",
            "authorization_ceiling",
            "settlement_reconciliation",
        ] {
            assert!(effective.contains(finance_court));
        }

        let fixtures = [
            include_str!("../qualification/courts/exact_subject.json"),
            include_str!("../qualification/courts/real_collaborator.json"),
            include_str!("../qualification/courts/anti_vacuity.json"),
            include_str!("../qualification/courts/independent_observer.json"),
            include_str!("../qualification/courts/temporal_order.json"),
            include_str!("../qualification/courts/identity_mutation.json"),
            include_str!("../qualification/courts/differential.json"),
            include_str!("../qualification/courts/bounded_autonomy.json"),
            include_str!("../qualification/courts/crash_reconcile.json"),
            include_str!("../qualification/courts/replay.json"),
        ];
        let names: BTreeSet<_> = fixtures
            .into_iter()
            .map(parsed)
            .map(|f| f["court"].as_str().expect("court").to_owned())
            .collect();
        for court in universal["courts"].as_array().expect("universal courts") {
            assert!(names.contains(court.as_str().expect("court id")));
        }

        // Negative mutant: child that omits required parent is refused.
        let detached_child = json!({"profile": "rogue", "inherits": [], "courts": ["x"]});
        assert!(compose_courts(&universal, &detached_child).is_err());
    }

    #[test]
    fn ocel_temporal_rules_and_witnesses_refuse_violations() {
        let ocel = parsed(include_str!(
            "../qualification/ocel/chicago_ocel_profile.json"
        ));
        let events = [
            "attempt_started",
            "mutation_applied",
            "observer_sampled",
            "attempt_completed",
        ];
        for rule in ocel["ordering"].as_array().expect("ordering rules") {
            assert!(temporal_rule_holds(&events, rule.as_str().expect("rule")));
        }

        // Negative mutants: swapped order, unmatched extra after, unfired rule, degenerate rule.
        let swapped = [
            "attempt_started",
            "observer_sampled",
            "mutation_applied",
            "attempt_completed",
        ];
        assert!(!temporal_rule_holds(
            &swapped,
            "mutation_applied<observer_sampled"
        ));
        let extra_after = [
            "attempt_started",
            "mutation_applied",
            "observer_sampled",
            "observer_sampled",
        ];
        assert!(!temporal_rule_holds(
            &extra_after,
            "mutation_applied<observer_sampled"
        ));
        assert!(!temporal_rule_holds(
            &["attempt_started"],
            "attempt_started<attempt_completed"
        ));
        assert!(!temporal_rule_holds(&["p", "p"], "p<p"));

        let witnesses = parsed(include_str!(
            "../qualification/examples/ecosystem_witnesses.json"
        ));
        assert_eq!(witnesses["authority"], "NONE");
        assert_eq!(witnesses["consequence"], "EVIDENCE_ONLY");
        for witness in witnesses["witnesses"].as_array().expect("witnesses") {
            assert_eq!(witness["sha"].as_str().expect("sha").len(), 40);
            assert!(!witness["repo"].as_str().expect("repo").is_empty());
            assert!(!witness["role"].as_str().expect("role").is_empty());
        }
    }
}
