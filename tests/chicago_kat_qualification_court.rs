//! Consolidated Chicago-pure court covering:
//! 1. BLAKE3 known-answer vectors + 1-bit flip inequality witness.
//! 2. Source mutant-marker scanner + synthetic anti-vacuity witness.
//! 3. Qualification algebra lattice, falsifier generation, profile inheritance,
//!    OCEL temporal ordering, and their negative refusal witnesses.

use std::fs;
use std::path::Path;

use purrdf_hash::hex::Lower;

// Official BLAKE3 vectors (commit f55849f89cd85083c1c9daa2c5de20766f309c00).
// Input for length `n` is bytes `i % 251`; digest is lowercase hex (32 bytes).
const KAT: [(usize, &str); 35] = [
    (
        0,
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
    ),
    (
        1,
        "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213",
    ),
    (
        2,
        "7b7015bb92cf0b318037702a6cdd81dee41224f734684c2c122cd6359cb1ee63",
    ),
    (
        3,
        "e1be4d7a8ab5560aa4199eea339849ba8e293d55ca0a81006726d184519e647f",
    ),
    (
        4,
        "f30f5ab28fe047904037f77b6da4fea1e27241c5d132638d8bedce9d40494f32",
    ),
    (
        5,
        "b40b44dfd97e7a84a996a91af8b85188c66c126940ba7aad2e7ae6b385402aa2",
    ),
    (
        6,
        "06c4e8ffb6872fad96f9aaca5eee1553eb62aed0ad7198cef42e87f6a616c844",
    ),
    (
        7,
        "3f8770f387faad08faa9d8414e9f449ac68e6ff0417f673f602a646a891419fe",
    ),
    (
        8,
        "2351207d04fc16ade43ccab08600939c7c1fa70a5c0aaca76063d04c3228eaeb",
    ),
    (
        63,
        "e9bc37a594daad83be9470df7f7b3798297c3d834ce80ba85d6e207627b7db7b",
    ),
    (
        64,
        "4eed7141ea4a5cd4b788606bd23f46e212af9cacebacdc7d1f4c6dc7f2511b98",
    ),
    (
        65,
        "de1e5fa0be70df6d2be8fffd0e99ceaa8eb6e8c93a63f2d8d1c30ecb6b263dee",
    ),
    (
        127,
        "d81293fda863f008c09e92fc382a81f5a0b4a1251cba1634016a0f86a6bd640d",
    ),
    (
        128,
        "f17e570564b26578c33bb7f44643f539624b05df1a76c81f30acd548c44b45ef",
    ),
    (
        129,
        "683aaae9f3c5ba37eaaf072aed0f9e30bac0865137bae68b1fde4ca2aebdcb12",
    ),
    (
        1023,
        "10108970eeda3eb932baac1428c7a2163b0e924c9a9e25b35bba72b28f70bd11",
    ),
    (
        1024,
        "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7",
    ),
    (
        1025,
        "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444",
    ),
    (
        2048,
        "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a",
    ),
    (
        2049,
        "5f4d72f40d7a5f82b15ca2b2e44b1de3c2ef86c426c95c1af0b6879522563030",
    ),
    (
        3072,
        "b98cb0ff3623be03326b373de6b9095218513e64f1ee2edd2525c7ad1e5cffd2",
    ),
    (
        3073,
        "7124b49501012f81cc7f11ca069ec9226cecb8a2c850cfe644e327d22d3e1cd3",
    ),
    (
        4096,
        "015094013f57a5277b59d8475c0501042c0b642e531b0a1c8f58d2163229e969",
    ),
    (
        4097,
        "9b4052b38f1c5fc8b1f9ff7ac7b27cd242487b3d890d15c96a1c25b8aa0fb995",
    ),
    (
        5120,
        "9cadc15fed8b5d854562b26a9536d9707cadeda9b143978f319ab34230535833",
    ),
    (
        5121,
        "628bd2cb2004694adaab7bbd778a25df25c47b9d4155a55f8fbd79f2fe154cff",
    ),
    (
        6144,
        "3e2e5b74e048f3add6d21faab3f83aa44d3b2278afb83b80b3c35164ebeca205",
    ),
    (
        6145,
        "f1323a8631446cc50536a9f705ee5cb619424d46887f3c376c695b70e0f0507f",
    ),
    (
        7168,
        "61da957ec2499a95d6b8023e2b0e604ec7f6b50e80a9678b89d2628e99ada77a",
    ),
    (
        7169,
        "a003fc7a51754a9b3c7fae0367ab3d782dccf28855a03d435f8cfe74605e7817",
    ),
    (
        8192,
        "aae792484c8efe4f19e2ca7d371d8c467ffb10748d8a5a1ae579948f718a2a63",
    ),
    (
        8193,
        "bab6c09cb8ce8cf459261398d2e7aef35700bf488116ceb94a36d0f5f1b7bc3b",
    ),
    (
        16384,
        "f875d6646de28985646f34ee13be9a576fd515f76b5b0a26bb324735041ddde4",
    ),
    (
        31744,
        "62b6960e1a44bcc1eb1a611a8d6235b6b4b78f32e7abc4fb4c6cdcce94895c47",
    ),
    (
        102400,
        "bc3e3d41a1146b069abffad3c0d44860cf664390afce4d9661f7902e7943e085",
    ),
];

fn kat_input(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

#[test]
fn blake3_kat_matches_official_vectors_and_flips_on_one_bit() {
    assert_eq!(KAT.len(), 35);
    for (len, expected) in KAT {
        assert_eq!(expected.len(), 64, "row len={len}: expected 64 hex chars");
        let mut data = kat_input(len);
        let digest = purrdf_hash::blake3::hash(&data);
        assert_eq!(
            format!("{}", Lower(digest.as_bytes())),
            expected,
            "purrdf_hash BLAKE3 mismatch at len={len}"
        );
        // Negative mutant witness: flipping 1 bit changes the digest.
        if len > 0 {
            data[len / 2] ^= 0x01;
            let mutated = purrdf_hash::blake3::hash(&data);
            assert_ne!(
                digest.as_bytes(),
                mutated.as_bytes(),
                "no flip at len={len}"
            );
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
                json!({"subject_digest": format!("blake3:{}", "a".repeat(64))}),
            ),
            (
                include_str!("../qualification/laws/collaborator_identity.json"),
                json!({"collaborator_digest": "urn:chicago:real-collaborator"}),
            ),
            (
                include_str!("../qualification/laws/replay_identity.json"),
                json!({"replay_digest": format!("blake3:{}", "b".repeat(64))}),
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
