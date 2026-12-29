//! Consolidated parity & interop courts:
//! - `canon_parity`: `graphlaw::canon::try_canonicalize` (purrdf 5.x rdfc12 SHA-256)
//!   must emit byte-identical canonical N-Quads to pre-5.x purrdf (rev 2223f89).
//! - `sa2a_run14`: runs the real `sa2a-run14-verify` binary over the run14 corpus.
//! - `w3_c3_cpa`: W3_C3 Dual-Engine UHNW Rail & PL 119-21 / IRC 170(f)(8) integration court.

mod canon_parity {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    const FIXTURES: &[&str] = &[
        "bnode_shared",
        "reifier_annotation",
        "named_graph",
        "noncharacters",
    ];

    fn dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/canon_parity")
    }

    fn check(name: &str) {
        let d = dir();
        let src = std::fs::read(d.join(format!("{name}.trig")))
            .unwrap_or_else(|e| panic!("fixture {name}.trig unreadable: {e}"));
        let expected_path = d.join(format!("{name}.expected.nq"));
        let expected = std::fs::read_to_string(&expected_path).unwrap_or_else(|e| {
            panic!(
                "MISSING expected {}: {e}; run scripts/gen_canon_parity.sh",
                expected_path.display()
            )
        });
        assert!(!expected.is_empty(), "{name}.expected.nq is empty");
        let ds = purrdf::parse_dataset(&src, "application/trig", None)
            .unwrap_or_else(|e| panic!("{name}: parse failed: {e:?}"));
        let got = graphlaw::canon::try_canonicalize(&ds)
            .unwrap_or_else(|e| panic!("{name}: canonicalize failed: {e:?}"));
        assert_eq!(
            got.nquads, expected,
            "{name}: canonical N-Quads diverge from purrdf rev 2223f89"
        );
    }

    #[test]
    fn bnode_shared_parity() {
        check("bnode_shared");
    }

    #[test]
    fn reifier_annotation_parity() {
        check("reifier_annotation");
    }

    #[test]
    fn named_graph_parity() {
        check("named_graph");
    }

    #[test]
    fn noncharacters_parity() {
        check("noncharacters");
    }

    /// Non-vacuity: the canonical form is sensitive to a one-character mutation of the
    /// dataset, and blank-node relabelling is stable (isomorphic inputs, same output).
    #[test]
    fn canon_flips_under_literal_mutation_and_is_bnode_label_invariant() {
        let canon = |src: &str| {
            let ds = purrdf::parse_dataset(src.as_bytes(), "application/trig", None)
                .unwrap_or_else(|e| panic!("parse failed: {e:?}"));
            graphlaw::canon::try_canonicalize(&ds)
                .unwrap_or_else(|e| panic!("canonicalize failed: {e:?}"))
                .nquads
        };
        let base = canon("<http://e/s> <http://e/p> \"a\" .\n_:x <http://e/q> _:y .\n");
        let mutated = canon("<http://e/s> <http://e/p> \"b\" .\n_:x <http://e/q> _:y .\n");
        assert_ne!(base, mutated, "canon blind to literal mutation");
        let relabelled = canon("<http://e/s> <http://e/p> \"a\" .\n_:m <http://e/q> _:n .\n");
        assert_eq!(
            base, relabelled,
            "canon not invariant under bnode relabelling"
        );
        assert!(base.ends_with('\n') && !base.is_empty());
    }

    /// Parse PROVENANCE.toml (flat subset: top-level keys and `[fixture.<name>]` tables).
    fn provenance() -> (
        BTreeMap<String, String>,
        BTreeMap<String, BTreeMap<String, String>>,
    ) {
        let text = std::fs::read_to_string(dir().join("PROVENANCE.toml"))
            .unwrap_or_else(|e| panic!("PROVENANCE.toml unreadable: {e}"));
        let mut top = BTreeMap::new();
        let mut fixtures: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut cur: Option<String> = None;
        for line in text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            if let Some(h) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                let name = h
                    .strip_prefix("fixture.")
                    .unwrap_or_else(|| panic!("unexpected table [{h}]"));
                fixtures.entry(name.to_owned()).or_default();
                cur = Some(name.to_owned());
            } else if let Some((k, v)) = line.split_once('=') {
                let v = v.trim().trim_matches('"').to_owned();
                let k = k.trim().to_owned();
                match &cur {
                    Some(n) => {
                        fixtures.get_mut(n).expect("table").insert(k, v);
                    }
                    None => {
                        top.insert(k, v);
                    }
                }
            } else {
                panic!("unparseable PROVENANCE.toml line: {line}");
            }
        }
        (top, fixtures)
    }

    #[test]
    fn provenance_covers_every_fixture_and_pins_old_generator() {
        let (top, fixtures) = provenance();
        assert_eq!(
            top.get("generator_rev").map(String::as_str),
            Some("2223f89"),
            "regenerating expected files requires the OLD purrdf rev 2223f89 (pre-5.x); \
             regenerating with the current rev would make this court tautological"
        );
        assert_eq!(
            top.get("canon_profile").map(String::as_str),
            Some("rdfc12 Sha256 RDFC_V2_CORPUS_POLICY")
        );
        let mut have: Vec<&str> = fixtures.keys().map(String::as_str).collect();
        have.sort();
        let mut want: Vec<&str> = FIXTURES.to_vec();
        want.sort();
        assert_eq!(
            have, want,
            "PROVENANCE fixture tables out of sync with FIXTURES"
        );
        for name in FIXTURES {
            let entry = &fixtures[*name];
            for (key, file) in [
                ("trig_sha512_32", format!("{name}.trig")),
                ("expected_nq_sha512_32", format!("{name}.expected.nq")),
            ] {
                let recorded = entry
                    .get(key)
                    .unwrap_or_else(|| panic!("{name}: PROVENANCE missing key {key}"));
                assert_ne!(
                    recorded, "MISSING",
                    "{name}.{key} is MISSING; run scripts/gen_canon_parity.sh (needs purrdf rev 2223f89)"
                );
                let bytes = std::fs::read(dir().join(&file))
                    .unwrap_or_else(|e| panic!("{file} unreadable: {e}"));
                assert_eq!(
                    recorded,
                    &graphlaw::canon::sha512_hex32(&bytes),
                    "{file}: sha512_hex32 differs from PROVENANCE; regenerate only with rev 2223f89"
                );
            }
        }
    }

    #[test]
    fn fixture_list_matches_directory() {
        let mut on_disk: Vec<String> = std::fs::read_dir(dir())
            .expect("fixture dir")
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                e.file_name()
                    .to_str()
                    .and_then(|n| n.strip_suffix(".trig").map(str::to_owned))
            })
            .collect();
        on_disk.sort();
        let mut listed: Vec<String> = FIXTURES.iter().map(|s| s.to_string()).collect();
        listed.sort();
        assert_eq!(on_disk, listed, "FIXTURES out of sync with *.trig files");
    }
}

#[cfg(feature = "abi")]
mod sa2a_run14 {
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
    };

    use serde_json::Value;

    const BIN: &str = env!("CARGO_BIN_EXE_sa2a-run14-verify");

    fn corpus() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/sa2a/run14")
    }

    fn run(dir: &Path) -> (i32, Value) {
        let out = Command::new(BIN).arg(dir).output().expect("spawn runner");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "runner stdout not JSON ({e}): {}",
                String::from_utf8_lossy(&out.stdout)
            )
        });
        (out.status.code().expect("exit code"), v)
    }

    /// (file name, namespace label, disposition) by scanning fixture text.
    fn derive() -> Vec<(String, &'static str, &'static str)> {
        let mut files: Vec<_> = fs::read_dir(corpus())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "ttl"))
            .collect();
        files.sort();
        files
            .iter()
            .map(|p| {
                let t = fs::read_to_string(p).unwrap();
                let ns = if t.contains("<https://sa2a.dev/ontology#>") {
                    "v1"
                } else if t.contains("<https://chatmangpt.com/sa2a#>") {
                    "v2"
                } else {
                    panic!("{p:?}")
                };
                let d = if t.contains("sa2a:expected \"ADMIT\"")
                    || t.contains("sa2a:expectedDecision \"ADMIT\"")
                {
                    "ADMIT"
                } else if t.contains("sa2a:expected \"REFUSE\"")
                    || t.contains("sa2a:expectedDecision \"REFUSE\"")
                {
                    "REFUSE"
                } else {
                    panic!("{p:?} lacks disposition")
                };
                (p.file_name().unwrap().to_string_lossy().into_owned(), ns, d)
            })
            .collect()
    }

    fn copy_corpus(tag: &str) -> PathBuf {
        let dst = std::env::temp_dir().join(format!("sa2a_run14_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dst);
        fs::create_dir_all(&dst).unwrap();
        for e in fs::read_dir(corpus()).unwrap() {
            let p = e.unwrap().path();
            fs::copy(&p, dst.join(p.file_name().unwrap())).unwrap();
        }
        dst
    }

    fn codes(v: &Value) -> Vec<String> {
        v["failures"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["code"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn published_corpus_has_exactly_65_fixtures_with_expected_split() {
        let d = derive();
        assert_eq!(d.len(), 65);
        assert_eq!(d.iter().filter(|x| x.2 == "ADMIT").count(), 31);
        assert_eq!(d.iter().filter(|x| x.2 == "REFUSE").count(), 34);
        assert_eq!(d.iter().filter(|x| x.1 == "v1").count(), 14);
        assert_eq!(d.iter().filter(|x| x.1 == "v2").count(), 51);
    }

    #[test]
    fn runner_matches_every_fixture_verdict() {
        let (code, v) = run(&corpus());
        assert_eq!(code, 0, "runner failed: {v}");
        assert_eq!(v["ok"], true);
        assert_eq!(v["vectors"], 65);
        assert_eq!(v["admit"], 31);
        assert_eq!(v["refuse"], 34);
        assert_eq!(v["v1"], 14);
        assert_eq!(v["v2"], 51);
        assert_eq!(v["authority"], "NONE");
        let got: Vec<(String, String, String)> = v["fixtures"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                (
                    f["file"].as_str().unwrap().into(),
                    f["namespace"].as_str().unwrap().into(),
                    f["disposition"].as_str().unwrap().into(),
                )
            })
            .collect();
        let want: Vec<(String, String, String)> = derive()
            .into_iter()
            .map(|(a, b, c)| (a, b.into(), c.into()))
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn disposition_contradicting_filename_is_refused() {
        let dir = copy_corpus("flip");
        let f = dir.join("001_exact_subject_bound.ttl");
        let t = fs::read_to_string(&f)
            .unwrap()
            .replace("sa2a:expected \"ADMIT\"", "sa2a:expected \"REFUSE\"");
        fs::write(&f, t).unwrap();
        let (code, v) = run(&dir);
        assert_eq!(code, 1);
        assert_eq!(codes(&v), ["DISPOSITION_MISMATCH"]);
        assert_eq!(v["failures"][0]["file"], "001_exact_subject_bound.ttl");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn authority_escalation_is_refused() {
        let dir = copy_corpus("auth");
        let f = dir.join("043_authority_none.ttl");
        let t = fs::read_to_string(&f)
            .unwrap()
            .replace("sa2a:authority \"NONE\"", "sa2a:authority \"DO\"");
        fs::write(&f, t).unwrap();
        let (code, v) = run(&dir);
        assert_eq!(code, 1);
        assert_eq!(codes(&v), ["INVARIANT_VIOLATED"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn unknown_namespace_and_unparsable_fixture_are_typed_failures() {
        let dir = copy_corpus("ns");
        let f = dir.join("003_source_locator_bound.ttl");
        let t = fs::read_to_string(&f)
            .unwrap()
            .replace("https://sa2a.dev/ontology#", "https://example.org/other#");
        fs::write(&f, t).unwrap();
        fs::write(
            dir.join("004_source_locator_missing.ttl"),
            "@prefix broken <<< .",
        )
        .unwrap();
        let (code, v) = run(&dir);
        assert_eq!(code, 1);
        let mut c = codes(&v);
        c.sort();
        assert_eq!(c, ["PARSE_REFUSED", "UNKNOWN_NAMESPACE"]);
        assert_eq!(v["vectors"], 65);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn removed_fixture_changes_count_and_missing_dir_exits_2() {
        let dir = copy_corpus("rm");
        fs::remove_file(dir.join("060_manufacture_authoritative.ttl")).unwrap();
        let (code, v) = run(&dir);
        assert_eq!(code, 0);
        assert_eq!(v["vectors"], 64);
        assert_ne!(v["vectors"], 65);
        let _ = fs::remove_dir_all(dir);
        let (code, v) = run(Path::new("/nonexistent/run14"));
        assert_eq!(code, 2);
        assert_eq!(v["ok"], false);
    }
}

#[cfg(feature = "abi")]
mod w3_c3_cpa {
    use graphlaw::abi::call_json;
    use graphlaw::pccf::{
        ENGINE_2_CHARITABLE_DIRECT, FLAG_CWA_170F8_VALID, FLAG_NON_DAF_VERIFIED,
        FLAG_PL119_21_APPLIED, FLAG_ZERO_CUSTODY, OFF_ADMISSIBLE_DEDUCTION_CENTS,
        OFF_CARRYFORWARD_CENTS, OFF_CWA_ISSUED_EPOCH, OFF_ENGINE_PROFILE, OFF_FLOOR_HAIRCUT_CENTS,
        OFF_LADDER, OFF_ODRL_POLICY_HASH, OFF_OID_ARC_TAIL, OFF_ORIGINATED_CENTS,
        OFF_P28_SIL_LEASE_ID, OFF_PLATFORM_FEE_CENTS, OFF_RECEIPT_PROFILE, OFF_RETURN_CUTOFF_EPOCH,
        OFF_SETTLED_CENTS, OFF_STATUTORY_FLAGS, PCCF_LADDER_LEN, Pccf,
        RECEIPT_PROFILE_SHA512_PHASE0, seal_pccf_v2, verify_pccf_v2,
    };
    use serde_json::{Value, json};

    const BULKHEAD_SHAPES: &str =
        include_str!("../ontologies/c3_cpa/dual_engine_bulkheads.shacl.ttl");
    const N3_RULES: &str = include_str!("../ontologies/c3_cpa/pl119_21_cwa_rules.n3");
    const DL_PROGRAM: &str = include_str!("../ontologies/c3_cpa/pl119_21_cwa_court.dl");
    const SQL_ROLLUP: &str = include_str!("../ontologies/c3_cpa/pl119_21_ifr_rollup.sql");
    const QLEVER_EPOCH: &str = include_str!("../ontologies/c3_cpa/qlever_plane1_epoch_261215.ttl");

    const EPOCH_NI: &str = "ni:///sha-512;IQYWntn-DYIGmvl0-aUJoMvIt3oe4srtEP3uAPLdosZgQO6vOvRGO0W498s8_8JBIdsgxKlpolC-2eUIfxIT2A";
    const APPRAISAL_NI: &str = "ni:///sha-512;ABHRVHAGsDIRXlLthDIgtj-x5gBhIUgF5Ao78l_fNK8nO5dHAVCaorS41P0D9W_iVG0ZLckyJHuFBujTYmjJMg";

    const PFX: &str = r#"
@prefix rdf:     <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix prov:    <http://www.w3.org/ns/prov#> .
@prefix p-plan:  <http://purl.org/net/p-plan#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix earl:    <http://www.w3.org/ns/earl#> .
@prefix qudt:    <http://qudt.org/schema/qudt/> .
@prefix oslc_cm: <http://open-services.net/ns/cm#> .
"#;

    fn eval_shacl(body: &str) -> Value {
        call_json(&json!({
            "op": "shacl",
            "data": { "text": format!("{PFX}\n{body}"), "dialect": "turtle" },
            "shapes": BULKHEAD_SHAPES,
        }))
    }

    #[test]
    fn g_hex_0xe591_0xe597_disjointness_datalog_closure() {
        let rules = json!([
            {
                "head": ["?code", "urn:ghex:collision", "0xE812"],
                "body": [
                    ["?code", "urn:ghex:band", "?b1"],
                    ["?code", "urn:ghex:band", "?b2"],
                    {"not": ["?b1", "urn:ghex:eq", "?b2"]}
                ]
            },
            {
                "head": ["urn:ghex:root", "urn:ghex:hasCollision", "yes"],
                "body": [["?code", "urn:ghex:collision", "0xE812"]]
            },
            {
                "head": ["urn:ghex:root", "urn:ghex:disjoint", "clean"],
                "body": [
                    ["urn:ghex:root", "urn:ghex:kind", "registry"],
                    {"not": ["urn:ghex:root", "urn:ghex:hasCollision", "yes"]}
                ]
            }
        ]);
        let strata = call_json(&json!({"op": "datalog_strata", "rules": rules}));
        assert_eq!(
            strata["ok"], true,
            "G_HEX disjointness strata failed: {strata}"
        );

        let bands = [
            ("0xE541", "avec_e54x"),
            ("0xE547", "reserved_e54x"),
            ("0xE549", "vault_e54x"),
            ("0xE54B", "wip_e54x"),
            ("0xE550", "blackout_e550"),
            ("0xE591", "p28_sil_e59x"),
            ("0xE592", "p28_sil_e59x"),
            ("0xE593", "p28_sil_e59x"),
            ("0xE594", "p28_sil_e59x"),
            ("0xE595", "p28_sil_e59x"),
            ("0xE596", "p28_sil_e59x"),
            ("0xE597", "p28_sil_e59x"),
            ("0xE605", "planlaw_foreign"),
            ("0xE620", "sjira_core_hold"),
            ("0xE840", "ash_a2a_mcp"),
            ("0xE843", "ash_a2a_mcp"),
            ("0xE844", "ash_a2a_mcp"),
            ("0xE847", "ash_a2a_a2a"),
        ];
        let mut facts: Vec<Value> = vec![json!(["urn:ghex:root", "urn:ghex:kind", "registry"])];
        for (_, b) in &bands {
            facts.push(json!([b, "urn:ghex:eq", b]));
        }
        for (c, b) in &bands {
            facts.push(json!([c, "urn:ghex:band", b]));
        }

        // Positive: zero collisions -> urn:ghex:disjoint == clean
        let ok = call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": facts}));
        assert_eq!(ok["ok"], true, "{ok}");
        let ok_s = ok["facts"].to_string();
        assert!(
            ok_s.contains("urn:ghex:disjoint"),
            "expected clean disjoint verdict: {ok}"
        );
        assert!(
            !ok_s.contains("urn:ghex:collision"),
            "unexpected collision: {ok}"
        );

        // Red Witness: inject 0xE591 claimed by a second band -> MUST derive 0xE812 collision and suppress clean
        let mut poisoned = facts.clone();
        poisoned.push(json!(["0xE591", "urn:ghex:band", "sjira_core_hold"]));
        let bad = call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": poisoned}));
        assert_eq!(bad["ok"], true, "{bad}");
        let bad_s = bad["facts"].to_string();
        assert!(
            bad_s.contains("0xE812"),
            "collision mutant must derive 0xE812: {bad}"
        );
        assert!(
            !bad_s.contains("urn:ghex:disjoint"),
            "disjoint verdict must be withheld on collision: {bad}"
        );
    }

    #[test]
    fn shacl_dual_engine_bulkheads_green_and_all_8_red_witnesses() {
        assert!(!BULKHEAD_SHAPES.contains("http://www.w3.org/ns/dcat"));
        assert!(DL_PROGRAM.contains("admitted_c3_dossier"));
        assert!(SQL_ROLLUP.contains("top_bracket_2_37_flag"));
        assert!(QLEVER_EPOCH.contains("OPERATING_PUBLIC_CHARITY_501C3_NON_DAF"));

        let green = format!(
            r#"
<urn:oid:1.3.6.1.4.1.0.20.6.5001> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.100> ;
    prov:used <{EPOCH_NI}> ;
    dcterms:type "NON_SECURITY_COMMERCIAL_VALUE_SHARE" ;
    dcterms:description "OPERATING_MARGIN_RECOVERY" .

<urn:oid:1.3.6.1.4.1.0.20.6.5002> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .

<urn:oid:1.3.6.1.4.1.0.20.6.5003> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    dcterms:type "NONCASH_APPRECIATED_PROPERTY" ;
    qudt:numericValue 5000000 ;
    qudt:value 5000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "INTANGIBLE_RELIGIOUS_BENEFITS_ONLY" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.804> <{APPRAISAL_NI}> .
"#
        );
        let r_green = eval_shacl(&green);
        assert_eq!(r_green["ok"], true, "{r_green}");
        assert_eq!(
            r_green["conforms"], true,
            "green dual-engine payloads must conform: {r_green}"
        );

        let red_cases: [(&str, &str, String); 8] = [
            (
                "RW-DE-01",
                "0xE541",
                format!(
                    r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6001> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.100> ;
    prov:used <{EPOCH_NI}> ;
    dcterms:type "PRIVATE_PLACEMENT" ;
    dcterms:description "CONTINGENT_FEE" .
"#
                ),
            ),
            (
                "RW-DE-02",
                "0xE541",
                format!(
                    r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6002> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 1 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
                ),
            ),
            (
                "RW-DE-03",
                "0xE591",
                format!(
                    r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6003> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 199999500 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
                ),
            ),
            (
                "RW-DE-04",
                "0xE549",
                format!(
                    r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6004> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "POOLED_DAF_ACCOUNT" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
                ),
            ),
            (
                "RW-DE-05",
                "0xE547",
                format!(
                    r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6005> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.100>, <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
                ),
            ),
            (
                "RW-DE-06",
                "0xE812",
                format!(
                    r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6006> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1807747201 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
                ),
            ),
            (
                "RW-DE-07",
                "0xE812",
                format!(
                    r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6007> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    dcterms:type "NONCASH_APPRECIATED_PROPERTY" ;
    qudt:numericValue 5000000 ;
    qudt:value 5000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
                ),
            ),
            (
                "RW-DE-08",
                "0xE549",
                format!(
                    r#"
<urn:oid:1.3.6.1.4.1.0.20.6.6008> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    prov:used <{EPOCH_NI}> ;
    prov:generated <urn:oid:1.3.6.1.4.1.0.20.vault.raw_agi_node> ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.801> "NO_GOODS_OR_SERVICES" ;
    <urn:oid:1.3.6.1.4.1.0.20.6.802> 1797379200 ;
    <urn:oid:1.3.6.1.4.1.0.20.6.803> 1807747200 .
"#
                ),
            ),
        ];

        for (id, expected_hex, ttl) in red_cases {
            let r = eval_shacl(&ttl);
            assert_eq!(r["ok"], true, "{id} engine error: {r}");
            assert_eq!(r["conforms"], false, "{id} MUST fail SHACL: {r}");
            let s = r["results"].to_string();
            assert!(
                s.contains(expected_hex),
                "{id} expected {expected_hex} in results, got: {s}"
            );
        }
    }

    #[test]
    fn n3_pl119_21_four_statutory_paths_and_pccfv2_seal() {
        let instances = format!(
            r#"
<urn:oid:1.3.6.1.4.1.0.20.7.4.zoe_church_la>
    dcterms:type "OPERATING_PUBLIC_CHARITY_501C3_NON_DAF" .

# GW-C3-01: Individual Itemizer $20M AGI, $2M cash -> floor 10,000,000c, admissible 190,000,000c
<urn:oid:1.3.6.1.4.1.0.20.6.7001> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    dcterms:audience "INDIVIDUAL_ITEMIZER" ;
    dcterms:type "CASH_DIRECT_501C3" ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    qudt:numericValue 200000000 ;
    qudt:value 200000000 ;
    odrl:payAmount 0 ;
    qudt:standardUncertainty 2000000000 ;
    prov:generated <urn:oid:1.3.6.1.4.1.0.20.6.7001.cwa> .
<urn:oid:1.3.6.1.4.1.0.20.6.7001.cwa>
    dcterms:issued 1797379200 ;
    dcterms:valid 1807747200 ;
    dcterms:hasPart <urn:oid:1.3.6.1.4.1.0.20.6.7001.gos> .
<urn:oid:1.3.6.1.4.1.0.20.6.7001.gos>
    dcterms:type "NO_GOODS_OR_SERVICES" .

# GW-C3-02: C-Corp $50M taxable income, $3M cash -> floor 50,000,000c, admissible 250,000,000c
<urn:oid:1.3.6.1.4.1.0.20.6.7002> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    dcterms:audience "C_CORPORATION" ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    qudt:numericValue 300000000 ;
    qudt:value 300000000 ;
    odrl:payAmount 0 ;
    qudt:standardUncertainty 5000000000 .

# GW-C3-03: Age 70.5+ IRA QCD $111K -> floor 0, exclusion 11,100,000c
<urn:oid:1.3.6.1.4.1.0.20.6.7003> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    dcterms:audience "INDIVIDUAL_IRA_70_5_PLUS" ;
    dcterms:type "QCD_DIRECT_IRA_501C3" ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    qudt:numericValue 11100000 ;
    qudt:value 11100000 ;
    odrl:payAmount 0 ;
    prov:wasAssociatedWith <urn:oid:1.3.6.1.4.1.0.20.7.4.zoe_church_la> .

# GW-C3-04: Noncash $50K with Form 8283 qualified appraisal
<urn:oid:1.3.6.1.4.1.0.20.6.7004> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    dcterms:type "NONCASH_APPRECIATED_PROPERTY" ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    qudt:numericValue 5000000 ;
    qudt:value 5000000 ;
    odrl:payAmount 0 ;
    prov:used <urn:oid:1.3.6.1.4.1.0.20.6.7004.app> .
<urn:oid:1.3.6.1.4.1.0.20.6.7004.app>
    dcterms:type "FORM_8283_QUALIFIED_APPRAISAL" ;
    dcterms:identifier "{APPRAISAL_NI}" .

# GW-C3-04b: IRC 170(p) Non-Itemizer $2,000 MFJ cash direct to operating non-DAF 501(c)(3)
<urn:oid:1.3.6.1.4.1.0.20.6.7005> a p-plan:Activity ;
    odrl:hasPolicy <urn:oid:1.3.6.1.4.1.0.20.6.200> ;
    dcterms:audience "INDIVIDUAL_NON_ITEMIZER" ;
    dcterms:type "CASH_DIRECT_501C3" ;
    dcterms:coverage "MFJ" ;
    oslc_cm:status "DIRECT_PRINCIPAL_TO_501C3" ;
    qudt:numericValue 200000 ;
    qudt:value 200000 ;
    odrl:payAmount 0 ;
    prov:wasAssociatedWith <urn:oid:1.3.6.1.4.1.0.20.7.4.zoe_church_la> .
"#
        );
        let r = call_json(&json!({"op": "n3", "text": format!("{N3_RULES}\n{instances}")}));
        assert_eq!(r["ok"], true, "n3 failed: {r}");
        let derived = r["derived"]
            .as_str()
            .expect("n3 response missing derived string");
        for (needle, label) in [
            ("10000000", "GW-C3-01 floor 10,000,000c"),
            ("190000000", "GW-C3-01 admissible 190,000,000c"),
            ("50000000", "GW-C3-02 floor 50,000,000c"),
            ("250000000", "GW-C3-02 admissible 250,000,000c"),
            ("11100000", "GW-C3-03 QCD 11,100,000c"),
            ("urn:oid:1.3.6.1.4.1.0.20.6.408", "GW-C3-03 408(d)(8)"),
            ("urn:oid:1.3.6.1.4.1.0.20.6.11", "GW-C3-04 170(f)(11)"),
            ("200000", "GW-C3-04b 170(p) 200,000c"),
            ("urn:oid:1.3.6.1.4.1.0.20.6.170", "GW-C3-04b 170(p) OID"),
        ] {
            assert!(derived.contains(needle), "{label} missing: {derived}");
        }

        // Seal & verify reconciled 768-byte PccfV2 envelope for GW-C3-02
        let mut frame = Pccf::default();
        frame.raw[OFF_LADDER..OFF_LADDER + PCCF_LADDER_LEN].fill(0x11);
        frame.raw[OFF_ENGINE_PROFILE] = ENGINE_2_CHARITABLE_DIRECT;
        frame.raw[OFF_RECEIPT_PROFILE] = RECEIPT_PROFILE_SHA512_PHASE0;
        let flags = FLAG_PL119_21_APPLIED
            | FLAG_CWA_170F8_VALID
            | FLAG_NON_DAF_VERIFIED
            | FLAG_ZERO_CUSTODY;
        frame.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2]
            .copy_from_slice(&flags.to_le_bytes());
        frame.raw[OFF_OID_ARC_TAIL..OFF_OID_ARC_TAIL + 16].fill(0x22);
        frame.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16]
            .copy_from_slice(&300_000_000u128.to_le_bytes());
        frame.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
            .copy_from_slice(&0u128.to_le_bytes());
        frame.raw[OFF_PLATFORM_FEE_CENTS..OFF_PLATFORM_FEE_CENTS + 8]
            .copy_from_slice(&0u64.to_le_bytes());
        frame.raw[OFF_FLOOR_HAIRCUT_CENTS..OFF_FLOOR_HAIRCUT_CENTS + 8]
            .copy_from_slice(&50_000_000u64.to_le_bytes());
        frame.raw[OFF_ADMISSIBLE_DEDUCTION_CENTS..OFF_ADMISSIBLE_DEDUCTION_CENTS + 8]
            .copy_from_slice(&250_000_000u64.to_le_bytes());
        frame.raw[OFF_CARRYFORWARD_CENTS..OFF_CARRYFORWARD_CENTS + 8]
            .copy_from_slice(&0u64.to_le_bytes());
        frame.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
            .copy_from_slice(&1_797_379_200i64.to_le_bytes());
        frame.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
            .copy_from_slice(&1_807_747_200i64.to_le_bytes());
        frame.raw[OFF_P28_SIL_LEASE_ID..OFF_P28_SIL_LEASE_ID + 16].fill(0x33);
        frame.raw[OFF_ODRL_POLICY_HASH..OFF_ODRL_POLICY_HASH + 32].fill(0x44);
        seal_pccf_v2(&mut frame);
        let verified = verify_pccf_v2(&frame.raw).expect("valid GW-C3-02 PccfV2 frame must verify");
        assert_eq!(verified, frame);
        assert_eq!(
            u64::from_le_bytes(
                verified.raw[OFF_ADMISSIBLE_DEDUCTION_CENTS..OFF_ADMISSIBLE_DEDUCTION_CENTS + 8]
                    .try_into()
                    .expect("8-byte slice")
            ),
            250_000_000
        );
    }
}
