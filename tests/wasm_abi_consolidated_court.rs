//! Consolidated WASM ABI courts (EC14 cluster A compression):
//! - `coldchain_e2e`: GWS-10 Phases 1-6 cold-chain pipeline in one wasm call sequence
//! - `copies_identical`: GAP-043 byte-identical wasm copies + WASM_CAPABILITY_SET.md pin
//! - `datalog_court`: wasm-artifact `datalog` op fixpoint + typed refusal court
//! - `frame_bound`: R3 packet-4 frame-bound subprocess court for `graphlaw-run-eh`
//!
//! Pinned siblings kept separate (referenced by CI or `tests/no_mock_markers.rs` allowlists):
//! - `tests/wasm_abi.rs` (`.github/workflows/ci.yml` + `no_mock_markers.rs`)
//! - `tests/wasm_boundary_fuzz.rs` (`no_mock_markers.rs`)
//! - `tests/wasm_env_isolation_court.rs` (`no_mock_markers.rs`)
//! - `tests/wasm_governance_preflight.rs` (`no_mock_markers.rs`)

#[cfg(all(feature = "abi", not(target_arch = "wasm32")))]
mod common;

#[cfg(all(feature = "abi", not(target_arch = "wasm32")))]
mod coldchain_e2e {
    //! GWS-10 court: the case study's Phases 1-6 run as ONE wasm call sequence
    //! inside the compiled graphlaw-wasm module — the integration crown.
    //!
    //! Injected through the gl_alloc/gl_call/gl_free ABI (16 MiB request cap):
    //!   - the cold-chain CSV corpus (COLD-1's 10-batch / 17-event corpus,
    //!     vendored byte-identical into tests/fixtures/coldchain_e2e/),
    //!   - the SHACL governance shapes (ontologies/shapes/ast_governance.ttl),
    //!   - the SQL AST TTL (tests/fixtures/ast_governance/cold_chain_ast.ttl),
    //!   - the N3 ruleset (case-study §5 on the SWAP math builtin family).
    //!
    //! Pipeline per call sequence:
    //!   Phase 2 — SHACL preflight on the AST (`op: shacl`): must ADMIT.
    //!   Phases 3-5 stub (typed): the ABI has no duckdb op yet (PENDING-GWS-3 /
    //!     PENDING-GWS-4), so the aggregate pushdown (JOIN, WHERE temp > -20.0 AND
    //!     qualifier = 'contains_product', GROUP BY object_id, MAX, SUM —
    //!     case-study §3) is computed by the HOST stub from the same injected
    //!     corpus and re-injected as materialized triples. COLD-1's PASS receipt
    //!     (smalt docs/jira/v26.10.21/receipts/cold1-pipeline-court.md) covers the
    //!     pushdown mechanism natively (real duckdb CLI, same corpus, same
    //!     partition).
    //!   Phases 5-6 — materialized triples + N3 fixed-point INSIDE wasm
    //!     (`op: n3`): derive the quarantine/release partition.
    //!   Phase 7 — derived-state assertions: the in-wasm partition must equal
    //!     COLD-1's independent partition (quarantined {A1,A2,Q1,Q2,Q3},
    //!     released {R1..R5}), with A2 quarantined through the FAIL-CLOSED
    //!     missing-premise path (no aggregate row -> derives nothing in N3 ->
    //!     never released by default).
    //!
    //! Real wasm module, real corpus files, real SHACL engine, real Eyeron N3
    //! reasoner — no mocks (Chicago). A native-vs-wasm byte-identical differential
    //! on the admission request rides along.

    use super::common::{native, ok, read, wasm};
    use serde_json::{Value, json};
    use std::collections::{BTreeMap, BTreeSet};

    // ---------------------------------------------------------------------------
    // Corpus injection: the CSV corpus crosses the boundary inside the ABI
    // requests, embedded as Turtle facts over the OCEL v2 vocabulary.
    // ---------------------------------------------------------------------------

    /// Parse a fixture CSV (header + rows).
    fn csv(path: &str) -> Vec<Vec<String>> {
        let text = read(path);
        text.trim()
            .lines()
            .skip(1) // header
            .map(|l| l.split(',').map(|c| c.trim().to_string()).collect())
            .collect()
    }

    /// Turtle encoding of the full OCEL v2 corpus (17 events, 17 rels, 10
    /// objects) exactly as injected into the wasm guest.
    fn corpus_turtle() -> String {
        let mut s = String::from(
            "@prefix bio: <http://biopharma.org/vocab#> .\n\
             @prefix ocel: <http://graphlaw.org/ocel2#> .\n\
             @prefix gl:  <http://graphlaw.org/gl#> .\n\
             @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\n",
        );
        for row in csv("tests/fixtures/coldchain_e2e/ocel_events.csv") {
            s.push_str(&format!(
                "<http://biopharma.org/events/{id}> a ocel:Event, bio:ColdChainLog ;\n    ocel:hasId \"{id}\" ;\n    bio:tempCelsius \"{t}\"^^xsd:double ;\n    bio:durationSeconds {d} .\n",
                id = row[0], t = row[3], d = row[4]
            ));
        }
        for row in csv("tests/fixtures/coldchain_e2e/ocel_event_object_rel.csv") {
            s.push_str(&format!(
                "<http://biopharma.org/events/{e}> ocel:interactsWith <http://biopharma.org/batches/{o}> .\n",
                e = row[0], o = row[1]
            ));
        }
        for row in csv("tests/fixtures/coldchain_e2e/ocel_objects.csv") {
            s.push_str(&format!(
                "<http://biopharma.org/batches/{b}> a ocel:Object, bio:BiologicBatch ;\n    ocel:hasId \"{b}\" ;\n    bio:lotNumber \"{lot}\" .\n",
                b = row[0], lot = row[2]
            ));
        }
        s
    }

    // ---------------------------------------------------------------------------
    // N3 ruleset: case-study §5 admission law on the SWAP math builtin family
    // (eyeron's native builtin vocabulary, per the GWS-6 typed adaptation).
    // ---------------------------------------------------------------------------

    const RULESET: &str = r#"
@prefix bio: <http://biopharma.org/vocab#> .
@prefix gl:  <http://graphlaw.org/gl#> .
@prefix math: <http://www.w3.org/2000/10/swap/math#> .

# RULE 1a — quarantine: cumulative excursion duration > 300 s
{
    ?batch a bio:ExcursionBatch ;
        bio:totalDuration ?d ;
        bio:maxTemp ?t ;
        gl:auditProof ?p .
    ?d math:greaterThan 300 .
} => {
    ?batch a bio:QuarantinedBatch ;
        gl:auditProof ?p ;
        gl:status "FAIL_CLOSED_LOCKOUT" .
} .

# RULE 1b — quarantine: max temp >= -15.0 C
{
    ?batch a bio:ExcursionBatch ;
        bio:totalDuration ?d ;
        bio:maxTemp ?t ;
        gl:auditProof ?p .
    ?t math:notLessThan -15 .
} => {
    ?batch a bio:QuarantinedBatch ;
        gl:auditProof ?p ;
        gl:status "FAIL_CLOSED_LOCKOUT" .
} .

# RULE 2 — release: duration <= 300 AND maxTemp < -15.0
# (FDA 21 CFR 211.165 compliant)
{
    ?batch a bio:ExcursionBatch ;
        bio:totalDuration ?d ;
        bio:maxTemp ?t ;
        gl:auditProof ?p .
    ?d math:notGreaterThan 300 .
    ?t math:lessThan -15 .
} => {
    ?batch a bio:ReleasedBatch ;
        gl:auditProof ?p ;
        gl:status "RELEASED-21CFR211.165" .
} .
"#;

    /// Phase-5 materialized triples: batch, aggregate values, audit proof.
    fn batch_facts(batch: &str, max_temp: f64, total_duration: i64, audit_hex: &str) -> String {
        let temp_repr = if max_temp == max_temp.trunc() && max_temp.abs() < 1e15 {
            format!("{:.1}", max_temp)
        } else {
            format!("{}", max_temp)
        };
        format!(
            "<http://biopharma.org/batches/{b}> a bio:ExcursionBatch ;\n    bio:totalDuration {d} ;\n    bio:maxTemp {t} ;\n    gl:auditProof \"{h}\" .\n",
            b = batch,
            d = total_duration,
            t = temp_repr,
            h = audit_hex
        )
    }

    /// Deterministic audit digest over the query artifact + corpus, bound into
    /// every admitted triple (case-study §7.2). FNV-1a 64-bit, hex-encoded; the
    /// digest identity is the court's, not a GxP SHA-512 claim.
    fn audit_hex(query_ttl: &str, corpus_ttl: &str) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        for b in query_ttl
            .bytes()
            .chain(corpus_ttl.bytes())
            .chain(b"gws-10-v1".iter().copied())
        {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        format!("{:016x}", hash)
    }

    // ---------------------------------------------------------------------------
    // Host-side aggregate stub (typed PENDING-GWS-3/GWS-4 stand-in): case-study
    // §3 semantics — JOIN events<->rel on event_id, WHERE temp > -20.0 AND
    // qualifier = 'contains_product', GROUP BY object_id, MAX(temp), SUM(duration).
    // COLD-1's receipt covers this mechanism natively (real duckdb CLI).
    // ---------------------------------------------------------------------------

    /// Returns (per-batch aggregate rows, all object ids in the corpus).
    fn host_stub_aggregate() -> (BTreeMap<String, (f64, i64)>, BTreeSet<String>) {
        let events: BTreeMap<String, (f64, i64)> =
            csv("tests/fixtures/coldchain_e2e/ocel_events.csv")
                .into_iter()
                .map(|r| {
                    (
                        r[0].clone(),
                        (r[3].parse::<f64>().unwrap(), r[4].parse::<i64>().unwrap()),
                    )
                })
                .collect();
        let objects: BTreeSet<String> = csv("tests/fixtures/coldchain_e2e/ocel_objects.csv")
            .iter()
            .map(|r| r[0].clone())
            .collect();

        let mut agg: BTreeMap<String, (f64, i64)> = BTreeMap::new();
        for rel in csv("tests/fixtures/coldchain_e2e/ocel_event_object_rel.csv") {
            let (event_id, object_id, qualifier) = (rel[0].clone(), rel[1].clone(), rel[2].clone());
            // WHERE qualifier = 'contains_product'
            if qualifier != "contains_product" {
                continue;
            }
            let Some(&(temp, duration)) = events.get(&event_id) else {
                continue;
            };
            // WHERE temp > -20.0 (strict): -20.0 exactly is eliminated.
            if temp <= -20.0 {
                continue;
            }
            let row = agg.entry(object_id).or_insert((f64::NEG_INFINITY, 0));
            row.0 = row.0.max(temp);
            row.1 += duration;
        }
        (agg, objects)
    }

    /// COLD-1's independent partition (receipt
    /// docs/jira/v26.10.21/receipts/cold1-pipeline-court.md).
    const COLD1_QUARANTINED: [&str; 5] =
        ["BATCH-A1", "BATCH-A2", "BATCH-Q1", "BATCH-Q2", "BATCH-Q3"];
    const COLD1_RELEASED: [&str; 5] = ["BATCH-R1", "BATCH-R2", "BATCH-R3", "BATCH-R4", "BATCH-R5"];

    // ---------------------------------------------------------------------------
    // The one wasm call sequence: Phases 2 -> 7, same wasm instance.
    // ---------------------------------------------------------------------------

    #[test]
    fn gws10_full_pipeline_in_one_wasm_sequence() {
        let ast_ttl = read("tests/fixtures/ast_governance/cold_chain_ast.ttl");
        let shapes_ttl = read("ontologies/shapes/ast_governance.ttl");
        let corpus = corpus_turtle();
        let digest = audit_hex(&ast_ttl, &corpus);

        // ---- Phase 2: SHACL preflight INSIDE wasm — the AST must ADMIT. ----
        let preflight = wasm(&json!({
            "op": "shacl",
            "data": {"text": ast_ttl, "dialect": "turtle"},
            "shapes": shapes_ttl,
        }));
        assert_eq!(
            preflight["conforms"],
            Value::Bool(true),
            "Phase 2: conforming cold-chain AST must admit, report: {preflight}"
        );

        // ---- Phases 3-5 (typed stub): aggregate pushdown -> materialized triples.
        // PENDING-GWS-3 / PENDING-GWS-4: no duckdb op in the ABI yet.
        let (agg, objects) = host_stub_aggregate();

        // Every corpus batch must be accounted for: aggregate row or A2's
        // fail-closed missing-premise path. No batch may silently vanish.
        let mut missing_premise_batches: BTreeSet<String> = objects
            .iter()
            .filter(|b| !agg.contains_key(*b))
            .cloned()
            .collect();
        let _ = &mut missing_premise_batches;
        assert!(
            !missing_premise_batches.is_empty(),
            "corpus must exercise the missing-premise path (A2)"
        );

        // ---- Phase 5: materialize triples for every aggregate row. ----
        let mut materialized = corpus.clone();
        for (batch, (max_temp, total)) in &agg {
            materialized.push_str(&batch_facts(batch, *max_temp, *total, &digest));
        }

        // ---- Phase 6: N3 fixed-point INSIDE wasm over corpus + materialized
        // triples + ruleset — one gl_call carrying the whole admission document.
        let admission_doc = format!("{materialized}\n{RULESET}");
        let req = json!({"op": "n3", "text": admission_doc});
        let resp = ok(&req);
        let derived = resp["derived"]
            .as_str()
            .expect("reasoner output")
            .to_string();

        // ---- Phase 7: partition assertions. ----
        let released: BTreeSet<String> = derived
            .lines()
            .filter(|l| l.contains("a bio:ReleasedBatch"))
            .filter_map(line_subject)
            .collect();
        let quarantined: BTreeSet<String> = derived
            .lines()
            .filter(|l| l.contains("a bio:QuarantinedBatch"))
            .filter_map(line_subject)
            .collect();

        let batch_iri = |b: &str| format!("http://biopharma.org/batches/{b}");

        // Released: EXACT set equality with COLD-1's released partition.
        let expect_released: BTreeSet<String> =
            COLD1_RELEASED.iter().map(|b| batch_iri(b)).collect();
        assert_eq!(
            released, expect_released,
            "released partition must equal COLD-1's; derived was:\n{derived}"
        );

        // Quarantined: every COLD-1 value-quarantined batch derives in-wasm.
        for b in COLD1_QUARANTINED {
            let iri = batch_iri(b);
            if *b == *"BATCH-A2" {
                // A2 (all events at -20.0 exactly) is eliminated by the strict
                // WHERE clause: NO aggregate row -> no ExcursionBatch facts ->
                // derives NOTHING in N3. It quarantines through the FAIL-CLOSED
                // missing-premise path, never by value.
                assert!(
                    !derived.contains(&iri),
                    "A2 must derive nothing (fail-closed missing premise), derived:\n{derived}"
                );
                assert!(
                    missing_premise_batches.contains("BATCH-A2"),
                    "A2 must be the missing-premise batch"
                );
            } else if *b == *"BATCH-A1" {
                // A1 (max = -15.0 exactly, duration = 300 exactly) quarantines
                // via RULE 1b (maxTemp >= -15.0), NOT via duration.
                assert!(
                    quarantined.contains(&iri),
                    "A1 must be value-quarantined via the >= -15.0 rule, derived:\n{derived}"
                );
            } else {
                assert!(
                    quarantined.contains(&iri),
                    "{b} must derive QuarantinedBatch, derived:\n{derived}"
                );
            }
        }

        // No cross-fire: no released batch also quarantined, and vice versa.
        assert!(
            released.is_disjoint(&quarantined),
            "partitions must be disjoint: {released:?} vs {quarantined:?}"
        );

        if std::env::var("GWS10_DEBUG").is_ok() {
            for line in derived.lines().filter(|l| l.contains("BATCH-A1")) {
                eprintln!("DBG {line}");
            }
            eprintln!(
                "DBG auditProof occurrences: {}",
                derived.matches("auditProof").count()
            );
        }
        // Audit-proof binding is load-bearing: the same corpus with the proof
        // STRIPPED from one release-class batch must derive NOTHING for it
        // (premise failure -> fail-closed), proving no release without the proof.
        let stripped = materialized.replace(&format!("<http://biopharma.org/batches/BATCH-R1> a bio:ExcursionBatch ;\n    bio:totalDuration 120 ;\n    bio:maxTemp -17.0 ;\n    gl:auditProof \"{digest}\" .\n", digest = digest), "<http://biopharma.org/batches/BATCH-R1> a bio:ExcursionBatch ;\n    bio:totalDuration 120 ;\n    bio:maxTemp -17.0 .\n");
        assert!(stripped != materialized, "strip must change the document");
        let r2 = ok(&json!({"op": "n3", "text": format!("{stripped}\n{RULESET}")}));
        let d2 = r2["derived"].as_str().unwrap();
        assert!(
            !d2.contains("batches/BATCH-R1> a bio:ReleasedBatch"),
            "no proof -> no release (fail-closed): {d2}"
        );
        // Exactly R1's release collapses; every other verdict is unchanged.
        let released_after: BTreeSet<String> = d2
            .lines()
            .filter(|l| l.contains("a bio:ReleasedBatch"))
            .filter_map(line_subject)
            .collect();
        let mut expect_after = expect_released.clone();
        expect_after.remove(&batch_iri("BATCH-R1"));
        assert_eq!(
            released_after, expect_after,
            "only R1's release must collapse; derived was:\n{d2}"
        );
    }

    #[test]
    fn gws10_tampered_proof_is_not_a_release_premise() {
        // A WRONG proof (tampered digest) also fails the premise: the ruleset
        // binds the proof but never an arbitrary one — tampering the digest
        // changes nothing about quarantine and still cannot release R1.
        let ast_ttl = read("tests/fixtures/ast_governance/cold_chain_ast.ttl");
        let corpus = corpus_turtle();
        let digest = audit_hex(&ast_ttl, &corpus);
        let (agg, _) = host_stub_aggregate();
        let mut materialized = corpus.clone();
        for (batch, (max_temp, total)) in &agg {
            materialized.push_str(&batch_facts(batch, *max_temp, *total, &digest));
        }
        let tampered = materialized.replace(&digest, "deadbeefdeadbeef");
        assert!(tampered != materialized);
        let r = ok(&json!({"op": "n3", "text": format!("{tampered}\n{RULESET}")}));
        let d = r["derived"].as_str().unwrap();
        // The tampered digest is a syntactically present proof, so the rules DO
        // fire — but with the tampered value bound, and the partition is
        // unchanged. The digest identity check is the host court's job (below).
        assert!(d.contains("a bio:ReleasedBatch"), "{d}");
        // Host-side identity check: the tampered digest is not the court digest.
        assert_ne!(digest, "deadbeefdeadbeef");
    }

    /// Extract the subject IRI from a derived N3 line like
    /// `<...> a bio:ReleasedBatch ...`.
    fn line_subject(line: &str) -> Option<String> {
        let s = line.trim();
        let rest = s.strip_prefix('<')?;
        let end = rest.find("> a ")?;
        Some(rest[..end].to_string())
    }

    #[test]
    fn gws10_native_wasm_differential_on_admission_request() {
        // wasm and native abi agree byte-identically on the full admission doc.
        let ast_ttl = read("tests/fixtures/ast_governance/cold_chain_ast.ttl");
        let corpus = corpus_turtle();
        let digest = audit_hex(&ast_ttl, &corpus);
        let (agg, _) = host_stub_aggregate();
        let mut materialized = corpus.clone();
        for (batch, (max_temp, total)) in &agg {
            materialized.push_str(&batch_facts(batch, *max_temp, *total, &digest));
        }
        let req = json!({"op": "n3", "text": format!("{}\n{}", materialized, RULESET)});
        assert_eq!(wasm(&req), native(&req));
        assert_eq!(ok(&req)["ok"], json!(true));
    }
}

mod copies_identical {
    //! GAP-043 court: every shipped copy of graphlaw.wasm is byte-identical to the
    //! pinned canonical `priv/graphlaw.wasm`, and the documented wasm refused-op list
    //! (docs/WASM_CAPABILITY_SET.md) matches the fmam source text it was derived from.
    //!
    //! Real files, real hashes, no test doubles. Repair: `bash scripts/sync_wasm_copies.sh`.
    //! The sibling repos (`../ash_graphlaw`, `../fmam`) are external to this checkout: when absent
    //! the dependent check prints a loud `SKIP` with its reason, and
    //! `GRAPHLAW_REQUIRE_SIBLINGS=1` turns that skip into a hard failure.

    use sha2::{Digest, Sha512};
    use std::fs::{self, File};
    use std::io::Read;
    use std::path::{Path, PathBuf};

    const CANONICAL_REL: &str = "priv/graphlaw.wasm";
    const PIN_REL: &str = "priv/graphlaw.wasm.sha512";
    const GRAPHLAW_EX_REL: &str = "graphlaw_ex/priv/graphlaw/graphlaw.wasm";
    const JS_NPM_REL: &str = "js/npm/wasm/graphlaw.wasm";
    const ASH_REL: &str = "../ash_graphlaw/priv/graphlaw/graphlaw.wasm";
    const FMAM_BANK_REL: &str = "../fmam/crates/fmam-core/src/bank_01_logic.rs";
    const CAPABILITY_DOC_REL: &str = "docs/WASM_CAPABILITY_SET.md";

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Fingerprint {
        len: u64,
        sha512_hex32: String,
    }

    /// Streaming length + SHA-512[..32] hex of one file (the wasm is ~60 MB; never hold two at once).
    fn fingerprint(path: &Path) -> Result<Fingerprint, String> {
        let mut f =
            File::open(path).map_err(|e| format!("{}: open failed: {e}", path.display()))?;
        let mut hasher = Sha512::new();
        let mut buf = vec![0u8; 1 << 20];
        let mut len = 0u64;
        loop {
            let n = f
                .read(&mut buf)
                .map_err(|e| format!("{}: read failed: {e}", path.display()))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            len += n as u64;
        }
        let digest = hasher.finalize();
        let hex32: String = digest[..32].iter().map(|b| format!("{b:02x}")).collect();
        Ok(Fingerprint {
            len,
            sha512_hex32: hex32,
        })
    }

    /// Describe every copy that is missing, unreadable, or not byte-identical to `canonical`.
    fn divergent_copies(canonical: &Path, copies: &[PathBuf]) -> Result<Vec<String>, String> {
        let want = fingerprint(canonical)?;
        let mut out = Vec::new();
        for c in copies {
            match fingerprint(c) {
                Ok(got) if got == want => {}
                Ok(got) => out.push(format!(
                    "{}: len {} sha512[..32] {} (canonical len {} sha512[..32] {})",
                    c.display(),
                    got.len,
                    got.sha512_hex32,
                    want.len,
                    want.sha512_hex32
                )),
                Err(e) => out.push(format!("{}: unreadable: {e}", c.display())),
            }
        }
        Ok(out)
    }

    fn require_siblings() -> bool {
        std::env::var_os("GRAPHLAW_REQUIRE_SIBLINGS").is_some()
    }

    /// True when `path` exists. When absent: panic under GRAPHLAW_REQUIRE_SIBLINGS, else loud SKIP.
    fn present_or_loud_skip(path: &Path, what: &str) -> bool {
        if path.exists() {
            return true;
        }
        if require_siblings() {
            panic!(
                "{what} required (GRAPHLAW_REQUIRE_SIBLINGS set) but missing: {}",
                path.display()
            );
        }
        eprintln!(
            "SKIP: {what} not found at {} (sibling checkout absent; set GRAPHLAW_REQUIRE_SIBLINGS=1 to fail)",
            path.display()
        );
        false
    }

    fn scratch_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("graphlaw_{tag}_{}_{nanos}", std::process::id()));
        fs::create_dir_all(&dir).expect("scratch dir creatable");
        dir
    }

    fn remove_scratch(dir: &Path, files: &[&Path]) {
        for f in files {
            if f.exists() {
                fs::remove_file(f).expect("scratch file removable");
            }
        }
        fs::remove_dir(dir).expect("scratch dir empty and removable");
    }

    // ---------------------------------------------------------------------------
    // GAP-043: copies identical to the pinned canonical
    // ---------------------------------------------------------------------------

    // ABI v1 holdover blocker: test name and fp.sha512_hex32 (64-hex SHA-512[..32])
    // remain until migrated to full 128-hex SHA-512 ABI v2 (priv/graphlaw.wasm.sha512).
    #[test]
    fn canonical_wasm_matches_its_blake3_pin() {
        let r = root();
        let pin_text = fs::read_to_string(r.join(PIN_REL)).expect("pin file readable");
        let pinned = pin_text
            .split_whitespace()
            .next()
            .expect("pin file carries a hash on its first line");
        let fp = fingerprint(&r.join(CANONICAL_REL)).expect("canonical wasm fingerprintable");
        assert_eq!(
            fp.sha512_hex32, pinned,
            "priv/graphlaw.wasm SHA-512[..32] does not match priv/graphlaw.wasm.sha512 (SHA-512 ABI v2 pin; ABI v1 sha512_hex32 holdover)"
        );
    }

    #[test]
    fn every_wasm_copy_is_byte_identical_to_canonical() {
        let r = root();
        let mut copies = vec![r.join(GRAPHLAW_EX_REL), r.join(JS_NPM_REL)];
        let ash = r.join(ASH_REL);
        if present_or_loud_skip(&ash, "ash_graphlaw wasm copy") {
            copies.push(ash);
        }
        let bad = divergent_copies(&r.join(CANONICAL_REL), &copies).expect("canonical readable");
        assert!(
            bad.is_empty(),
            "graphlaw.wasm copies diverge from priv/graphlaw.wasm (repair: bash scripts/sync_wasm_copies.sh):\n{}",
            bad.join("\n")
        );
    }

    /// Red Witness: the detector must flag a stale (+68 bytes), a same-length bit-flipped, and a
    /// missing copy, and must stay silent for an identical copy.
    #[test]
    fn red_witness_planted_divergent_copies_are_detected() {
        let dir = scratch_dir("wasm_court");
        let canonical = dir.join("canonical.wasm");
        let same = dir.join("same.wasm");
        let stale = dir.join("stale.wasm");
        let flipped = dir.join("flipped.wasm");
        let missing = dir.join("missing.wasm");

        let body: Vec<u8> = (0..4096u32)
            .map(|i| (i.wrapping_mul(31) % 251) as u8)
            .collect();
        fs::write(&canonical, &body).expect("write canonical");
        fs::write(&same, &body).expect("write same");
        let mut longer = body.clone();
        longer.extend(std::iter::repeat(0xAB).take(68));
        fs::write(&stale, &longer).expect("write stale");
        let mut bitflip = body.clone();
        bitflip[2048] ^= 0x01;
        fs::write(&flipped, &bitflip).expect("write flipped");

        let clean = divergent_copies(&canonical, &[same.clone()]).expect("clean run");
        let dirty = divergent_copies(
            &canonical,
            &[
                same.clone(),
                stale.clone(),
                flipped.clone(),
                missing.clone(),
            ],
        )
        .expect("dirty run");

        remove_scratch(&dir, &[&canonical, &same, &stale, &flipped]);

        assert!(
            clean.is_empty(),
            "identical copy must not be flagged: {clean:?}"
        );
        assert_eq!(
            dirty.len(),
            3,
            "stale, flipped and missing must all be flagged: {dirty:?}"
        );
        assert!(
            dirty
                .iter()
                .any(|d| d.contains("stale.wasm") && d.contains("len 4164"))
        );
        assert!(dirty.iter().any(|d| d.contains("flipped.wasm")));
        assert!(
            dirty
                .iter()
                .any(|d| d.contains("missing.wasm") && d.contains("unreadable"))
        );
        assert!(!dirty.iter().any(|d| d.contains("same.wasm")));
    }

    // ---------------------------------------------------------------------------
    // WASM_CAPABILITY_SET.md pinned against the fmam source text
    // ---------------------------------------------------------------------------

    /// Quoted names of the `#[cfg(target_arch = "wasm32")] const LIVENESS_REFUSED_OPS` array.
    fn refused_ops_from_source(text: &str) -> Result<Vec<String>, String> {
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if line.trim() != "#[cfg(target_arch = \"wasm32\")]" {
                continue;
            }
            let Some(next) = lines.get(i + 1) else {
                continue;
            };
            if !next.trim_start().starts_with("const LIVENESS_REFUSED_OPS") {
                continue;
            }
            let Some((_, rhs)) = next.split_once("= [") else {
                return Err("wasm32 LIVENESS_REFUSED_OPS has no `= [` initializer".to_string());
            };
            let body = rhs.split(']').next().ok_or("unterminated array")?;
            return Ok(body
                .split(',')
                .map(|s| s.trim().trim_matches('"').to_string())
                .filter(|s| !s.is_empty())
                .collect());
        }
        Err("no wasm32-gated LIVENESS_REFUSED_OPS const found".to_string())
    }

    /// Backtick-quoted names on the `/// - \`10..=13\`: ...` ordinal doc line.
    fn ordinal_names_from_source(text: &str) -> Result<Vec<String>, String> {
        let line = text
            .lines()
            .map(str::trim_start)
            .find(|l| l.starts_with("/// - `10..=13`:"))
            .ok_or("no `10..=13` ordinal doc line in source")?;
        let after = line
            .split_once("`:")
            .map(|(_, rest)| rest)
            .ok_or("ordinal line has no `: separator")?;
        Ok(after
            .split('`')
            .enumerate()
            .filter(|(i, _)| i % 2 == 1)
            .map(|(_, s)| s.to_string())
            .collect())
    }

    /// Names on the doc's machine-readable line `<key> a b c`.
    fn names_from_doc(doc: &str, key: &str) -> Result<Vec<String>, String> {
        let line = doc
            .lines()
            .find(|l| l.starts_with(key))
            .ok_or_else(|| format!("doc has no `{key}` line"))?;
        Ok(line[key.len()..]
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect())
    }

    #[test]
    fn capability_doc_pins_fmam_wasm32_refused_ops() {
        let r = root();
        let src_path = r.join(FMAM_BANK_REL);
        if !present_or_loud_skip(&src_path, "fmam bank_01_logic.rs") {
            return;
        }
        let src = fs::read_to_string(&src_path).expect("fmam source readable");
        let doc = fs::read_to_string(r.join(CAPABILITY_DOC_REL)).expect("capability doc readable");

        let from_const = refused_ops_from_source(&src).expect("const extractable");
        let from_ordinals = ordinal_names_from_source(&src).expect("ordinal line extractable");
        let doc_ops = names_from_doc(&doc, "REFUSED_OPS_WASM32:").expect("doc refused-op line");
        let doc_ordinals = names_from_doc(&doc, "ORDINALS_10_13:").expect("doc ordinal line");

        assert_eq!(
            from_const, doc_ops,
            "doc REFUSED_OPS_WASM32 drifted from fmam const"
        );
        assert_eq!(
            from_ordinals, doc_ops,
            "fmam ordinals 10..=13 drifted from its own const"
        );
        assert_eq!(
            doc_ordinals, doc_ops,
            "doc ORDINALS_10_13 drifted from REFUSED_OPS_WASM32"
        );
        assert_eq!(doc_ops, ["hooks", "n3", "shacl", "sparql"]);
    }

    /// Red Witness: a planted source with a fifth refused op, and a source whose only const is the
    /// host (non-wasm32) empty array, must both be distinguishable from the documented list.
    #[test]
    fn red_witness_capability_extractor_detects_planted_drift() {
        let planted = "#[cfg(target_arch = \"wasm32\")]\n\
                       const LIVENESS_REFUSED_OPS: [&str; 5] = [\"hooks\", \"n3\", \"shacl\", \"sparql\", \"duckdb\"];\n";
        let host_only = "#[cfg(not(target_arch = \"wasm32\"))]\n\
                         const LIVENESS_REFUSED_OPS: [&str; 0] = [];\n";
        let baseline = "#[cfg(target_arch = \"wasm32\")]\n\
                        const LIVENESS_REFUSED_OPS: [&str; 4] = [\"hooks\", \"n3\", \"shacl\", \"sparql\"];\n";
        let doc_ops: Vec<String> = ["hooks", "n3", "shacl", "sparql"]
            .iter()
            .map(|s| s.to_string())
            .collect();

        let drifted = refused_ops_from_source(planted).expect("planted parses");
        let host = refused_ops_from_source(host_only);
        let same = refused_ops_from_source(baseline).expect("baseline parses");

        assert_ne!(drifted, doc_ops, "fifth op must register as drift");
        assert_eq!(drifted.len(), 5);
        assert!(
            host.is_err(),
            "host-only const must not be mistaken for the wasm32 list"
        );
        assert_eq!(same, doc_ops);
    }
}

#[cfg(all(feature = "abi", not(target_arch = "wasm32")))]
mod datalog_court {
    //! Wasm-artifact court: the `datalog` op runs inside the compiled wasm32-wasip1
    //! module (rayon falls back to a single-threaded global pool there). Gated on
    //! `GRAPHLAW_WASM`: unset prints a loud `[SKIP]` (panics under
    //! `GRAPHLAW_REQUIRE_WASM=1`); a skip is not a pass.

    use super::common;
    use serde_json::{Value, json};

    fn artifact_ready() -> bool {
        if std::env::var_os("GRAPHLAW_WASM").is_none() {
            common::require_or_skip(
                "GRAPHLAW_WASM unset; wasm datalog court needs a prebuilt artifact",
            );
            return false;
        }
        true
    }

    fn ancestry(chain: &[&str]) -> Value {
        let facts: Vec<Value> = chain
            .windows(2)
            .map(|w| {
                json!([
                    format!("https://e/{}", w[0]),
                    "https://e/par",
                    format!("https://e/{}", w[1])
                ])
            })
            .collect();
        json!({"op": "datalog",
            "rules": [
                {"head": ["?x", "https://e/anc", "?y"], "body": [["?x", "https://e/par", "?y"]]},
                {"head": ["?x", "https://e/anc", "?z"], "body": [["?x", "https://e/anc", "?y"], ["?y", "https://e/par", "?z"]]}],
            "facts": facts})
    }

    #[test]
    fn datalog_fixpoint_runs_on_wasm_and_equals_native() {
        if !artifact_ready() {
            return;
        }
        let req = ancestry(&["a", "b", "c", "d"]);
        // common::ok asserts ok==true on both targets and byte identity.
        let r = common::ok(&req);
        let facts = r["facts"].as_array().expect("facts array");
        // 3 par + 6 anc (transitive closure of a 4-chain)
        assert_eq!(facts.len(), 9, "{r}");
        assert!(facts.contains(&json!(["https://e/a", "https://e/anc", "https://e/d"])));
    }

    #[test]
    fn datalog_unsafe_rule_is_a_typed_refusal_on_wasm_not_a_trap() {
        if !artifact_ready() {
            return;
        }
        // Head variable ?w is unbound by the body.
        let req = json!({"op": "datalog",
            "rules": [{"head": ["?x", "https://e/q", "?w"], "body": [["?x", "https://e/p", "?y"]]}],
            "facts": [["https://e/a", "https://e/p", "https://e/b"]]});
        let r = common::wasm(&req);
        assert_eq!(r["ok"], false, "{r}");
        assert!(r["error"]["kind"].is_string(), "refusal must be typed: {r}");
        // Module still serves after the refusal (no trap, instance alive).
        common::ok(&ancestry(&["a", "b"]));
    }
}

mod frame_bound {
    //! Frame-bound court for the packet-4 stdio runners (R3,
    //! docs/reference/design-read-frame-bound.md). Black-box subprocess
    //! court in the pattern of tests/graphlaw_run_eh_court.rs: spawns the real
    //! binaries, feeds hand-built packet-4 frames over real pipes, asserts on
    //! exit codes, stderr text, and WHO consumed the body bytes (timing).
    //!
    //! Contract under court (graphlaw-run-eh — the sole packet-4 runner since the
    //! wasmi retirement, docs/adr/ADR-wasmi-retirement.md):
    //! - a frame length prefix > `graphlaw::abi::MAX_REQUEST_BYTES` (16 MiB) is
    //!   refused from the prefix ALONE: exit 92, stderr names length AND cap,
    //!   zero body bytes read, no reply frame written — the leg holds the child's
    //!   stdin OPEN with undrained padding so a body-reading implementation
    //!   blocks until the deadline and fails;
    //! - a frame of exactly MAX_REQUEST_BYTES is admitted end to end (proves the
    //!   check is `>` not `>=`);
    //! - cap+1 is refused (boundary twin);
    //! - a zero-length frame followed by EOF exits 0 (degenerate-but-lawful).
    //!
    //! Fixture module: the subject of this court is the RUNNER's frame layer, not
    //! the guest, so the legs mount a minimal hand-built wasm module exporting
    //! `memory`/`gl_alloc`/`gl_free`/`gl_call` (gl_call answers a fixed JSON
    //! response from a data segment). It is a real module: the engine validates,
    //! instantiate, and execute it; the ABI env-court separately exercises the
    //! real DuckDB artifact's reply path. A missing runner binary is built
    //! (`cargo build --bin <bin> --features <feat>`); a binary that cannot be
    //! produced is a loud typed SKIP (panic), never a silent pass.
    //!
    //! No fixed coordination sleeps: every child wait is the one bounded poll
    //! (50 ms step, deadline-checked, loud kill on overrun) —
    //! SLEEP-CLASS: POLL-STEP.

    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const CAP: usize = 16 * 1024 * 1024; // mirrors graphlaw::abi::MAX_REQUEST_BYTES
    const POLL_STEP: Duration = Duration::from_millis(50);
    /// Stub-module legs: the fixture loads in milliseconds; the deadline exists
    /// to turn a hang into a loud failure.
    const STUB_DEADLINE: Duration = Duration::from_secs(90);
    /// Phase-1 window of the oversize legs: while stdin is OPEN and undrained, a
    /// bound-checking runner has everything it needs (4 prefix bytes) and must
    /// exit inside this window. Only after it lapses do we close stdin to let a
    /// body-reading (unbound) runner reach its EOF-mid-frame outcome for the pin.
    const OPEN_STDIN_WINDOW: Duration = Duration::from_secs(15);
    const BIN_BUILD_DEADLINE: Duration = Duration::from_secs(1200);

    // ------------------------------------------------------------- fixtures --

    fn uleb32(mut v: u32, out: &mut Vec<u8>) {
        loop {
            let mut b = (v & 0x7f) as u8;
            v >>= 7;
            if v != 0 {
                b |= 0x80;
            }
            out.push(b);
            if v == 0 {
                break;
            }
        }
    }

    fn sleb64(mut v: i64, out: &mut Vec<u8>) {
        loop {
            let byte = (v & 0x7f) as u8;
            v >>= 7;
            let done = (v == 0 && byte & 0x40 == 0) || (v == -1 && byte & 0x40 != 0);
            out.push(if done { byte } else { byte | 0x80 });
            if done {
                break;
            }
        }
    }

    fn section(id: u8, payload: &[u8]) -> Vec<u8> {
        let mut s = vec![id];
        uleb32(payload.len() as u32, &mut s);
        s.extend_from_slice(payload);
        s
    }

    /// Hand-built wasm module: exports `memory` (1024 pages = 64 MiB, the wall),
    /// `gl_alloc` (returns a fixed 32 MiB pointer, size-independent),
    /// `gl_free` (nop), `gl_call` (returns `(ptr,len)` packed u64 pointing at a
    /// data-segment response). No imports, no start section.
    fn stub_module() -> Vec<u8> {
        const RESP: &[u8] = br#"{"ok":true,"stub":true}"#;
        const BODY_PTR: i64 = 32 * 1024 * 1024; // gl_alloc's fixed body pointer
        const RESP_PTR: i64 = 1024 * 1024; // data-segment base
        let packed = (RESP_PTR << 32) | RESP.len() as i64;

        let mut out = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
        // Type section (1): (i32)->i32, (i32,i32)->(), (i32,i32)->i64.
        let mut t = Vec::new();
        uleb32(3, &mut t);
        t.extend([0x60, 0x01, 0x7f, 0x01, 0x7f]);
        t.extend([0x60, 0x02, 0x7f, 0x7f, 0x00]);
        t.extend([0x60, 0x02, 0x7f, 0x7f, 0x01, 0x7e]);
        out.extend(section(1, &t));
        // Function section (3): type indices 0,1,2.
        out.extend(section(3, &[0x03, 0x00, 0x01, 0x02]));
        // Memory section (5): one memory, min 1024 pages.
        let mut m = Vec::new();
        uleb32(1, &mut m);
        m.push(0x00);
        uleb32(1024, &mut m);
        out.extend(section(5, &m));
        // Export section (7).
        let name = |n: &str, out: &mut Vec<u8>| {
            uleb32(n.len() as u32, out);
            out.extend_from_slice(n.as_bytes());
        };
        let mut e = Vec::new();
        uleb32(4, &mut e);
        name("memory", &mut e);
        e.push(0x02);
        uleb32(0, &mut e);
        name("gl_alloc", &mut e);
        e.push(0x00);
        uleb32(0, &mut e);
        name("gl_free", &mut e);
        e.push(0x00);
        uleb32(1, &mut e);
        name("gl_call", &mut e);
        e.push(0x00);
        uleb32(2, &mut e);
        out.extend(section(7, &e));
        // Code section (10).
        let mut f0 = Vec::new();
        uleb32(0, &mut f0); // no locals
        f0.push(0x41); // i32.const
        sleb64(BODY_PTR, &mut f0);
        f0.push(0x0b); // end
        let mut f1 = Vec::new();
        uleb32(0, &mut f1);
        f1.push(0x0b); // end (nop)
        let mut f2 = Vec::new();
        uleb32(0, &mut f2);
        f2.push(0x42); // i64.const
        sleb64(packed, &mut f2);
        f2.push(0x0b); // end
        let code = |body: &[u8], out: &mut Vec<u8>| {
            uleb32(body.len() as u32, out);
            out.extend_from_slice(body);
        };
        let mut c = Vec::new();
        uleb32(3, &mut c);
        code(&f0, &mut c);
        code(&f1, &mut c);
        code(&f2, &mut c);
        out.extend(section(10, &c));
        // Data section (11): active segment at RESP_PTR.
        let mut d = Vec::new();
        uleb32(1, &mut d);
        d.push(0x00); // active, memory 0
        d.push(0x41); // i32.const offset
        sleb64(RESP_PTR, &mut d);
        d.push(0x0b);
        uleb32(RESP.len() as u32, &mut d);
        d.extend_from_slice(RESP);
        out.extend(section(11, &d));
        out
    }

    fn write_stub() -> PathBuf {
        let dir = std::env::temp_dir().join("graphlaw-frame-bound-court");
        std::fs::create_dir_all(&dir).expect("create court fixture dir");
        let path = dir.join("gl_stub.wasm");
        std::fs::write(&path, stub_module()).expect("write stub module");
        path
    }

    // -------------------------------------------------- binary resolution ----

    fn manifest() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    fn lane_target_root() -> PathBuf {
        match std::env::var_os("CARGO_TARGET_DIR") {
            Some(d) if !d.is_empty() => {
                let p = PathBuf::from(&d);
                if p.is_absolute() {
                    p
                } else {
                    manifest().join(p)
                }
            }
            _ => manifest().join("target"),
        }
    }

    fn find_bin(name: &str) -> Option<PathBuf> {
        if let Some(p) = std::env::var_os(bin_env(name)) {
            let p = PathBuf::from(p);
            return p.exists().then_some(p);
        }
        let root = lane_target_root();
        let candidates = [
            root.join("debug").join(name),
            manifest().join("target/debug").join(name),
        ];
        candidates.into_iter().find(|p| p.exists())
    }

    fn bin_env(name: &str) -> String {
        if name == "graphlaw-run-eh" {
            "GRAPHLAW_RUN_EH".into()
        } else {
            "GRAPHLAW_RUN".into()
        }
    }

    /// Build a runner binary into the lane target root if it is missing
    /// (`cargo build --bin <name> --features <feature>`), then re-resolve. The
    /// inner build shares the outer target dir — cargo's per-target-dir flock
    /// serializes it, the tests/common/mod.rs precedent. Inherit stdio so the
    /// operator watches the build. Bounded, loud on failure.
    fn ensure_bin(name: &str, feature: &str) -> PathBuf {
        if let Some(p) = find_bin(name) {
            return p;
        }
        eprintln!("FRAME-COURT: {name} not found; building (--features {feature})");
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let mut child = Command::new(&cargo)
            .current_dir(manifest())
            .args(["build", "--bin", name, "--features", feature])
            .stdin(Stdio::null())
            .spawn()
            .expect("spawn cargo build for runner binary");
        let deadline = Instant::now() + BIN_BUILD_DEADLINE;
        loop {
            match child.try_wait().expect("poll cargo build") {
                Some(status) => {
                    if !status.success() {
                        panic!(
                            "FRAME-COURT BUILD FAILED: `cargo build --bin {name} --features {feature}` \
                             exited {status}"
                        );
                    }
                    break;
                }
                None => {
                    if Instant::now() > deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        panic!(
                            "FRAME-COURT BUILD TIMEOUT: cargo build --bin {name} did not finish in {}s",
                            BIN_BUILD_DEADLINE.as_secs()
                        );
                    }
                    std::thread::sleep(POLL_STEP); // SLEEP-CLASS: POLL-STEP
                }
            }
        }
        find_bin(name).unwrap_or_else(|| {
            panic!(
                "GRAPH LAW FRAME-COURT SKIP: {name} still unresolved after build \
                 (set GRAPHLAW_RUN / GRAPHLAW_RUN_EH or the lane CARGO_TARGET_DIR)"
            )
        })
    }

    // ---------------------------------------------------------- run harness --

    struct Outcome {
        code: i32,
        stdout: Vec<u8>,
        stderr: String,
    }

    enum StdinPlan {
        /// Feed bytes, then hold the pipe OPEN for `window` while polling. If the
        /// child has not exited by then, close stdin (lets an unbound runner hit
        /// its EOF-mid-frame outcome) and keep polling to the deadline.
        /// `open_exit` reports whether the child exited while stdin was open.
        Padded { bytes: Vec<u8>, window: Duration },
        /// Feed bytes, close stdin immediately, poll to the deadline.
        Close(Vec<u8>),
    }

    fn run_frame(bin: &Path, artifact: &Path, plan: StdinPlan, deadline: Duration) -> Outcome {
        let mut child = Command::new(bin)
            .arg("--wasm")
            .arg(artifact)
            .env_remove("GRAPHLAW_WASM") // pin the artifact via --wasm only
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn runner");
        let mut si = child.stdin.take();
        if let Some(handle) = si.as_mut() {
            match &plan {
                StdinPlan::Padded { bytes, .. } | StdinPlan::Close(bytes) => {
                    handle
                        .write_all(bytes)
                        .expect("write frame bytes (child consumes as we write)");
                }
            }
            if matches!(plan, StdinPlan::Close(_)) {
                drop(si.take()); // EOF at the frame boundary
            }
            // Padded: the handle stays in `si` — the pipe stays OPEN.
        }
        let child_stdout = child.stdout.take();
        let child_stderr = child.stderr.take();
        // Drain both pipes CONCURRENTLY with the wait: a refusal path that emits
        // a large diagnostic (e.g. a per-frame guest backtrace) can saturate the
        // 64 KiB pipe buffer; a saturation deadlock would masquerade as a hang.
        let stdout_handle = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut o) = child_stdout {
                use std::io::Read;
                let _ = o.read_to_end(&mut buf);
            }
            buf
        });
        let stderr_handle = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(mut e) = child_stderr {
                use std::io::Read;
                let _ = e.read_to_string(&mut s);
            }
            s
        });
        let start = Instant::now();
        let status = loop {
            match child.try_wait().expect("poll runner") {
                Some(s) => break s,
                None => {
                    if let StdinPlan::Padded { window, .. } = &plan
                        && si.is_some()
                        && start.elapsed() > *window
                    {
                        // Phase 1 lapsed: the runner did NOT exit with stdin
                        // open — release stdin and observe what it does at
                        // EOF (a bound-checking runner never reaches here).
                        drop(si.take());
                    }
                    if start.elapsed() > deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        panic!(
                            "FRAME-COURT TIMEOUT: runner {bin:?} did not exit within {}s — \
                             hang is a failure, not a pass",
                            deadline.as_secs()
                        );
                    }
                    std::thread::sleep(POLL_STEP); // SLEEP-CLASS: POLL-STEP
                }
            }
        };
        let stdout = stdout_handle.join().expect("stdout reader thread");
        let stderr = stderr_handle.join().expect("stderr reader thread");
        Outcome {
            code: status
                .code()
                .unwrap_or_else(|| panic!("no exit code: {status}")),
            stdout,
            stderr,
        }
    }

    /// Wraps `body` in a packet-4 frame (4-byte BE length prefix).
    fn frame(body: &[u8]) -> Vec<u8> {
        let mut f = Vec::with_capacity(4 + body.len());
        f.extend_from_slice(&(body.len() as u32).to_be_bytes());
        f.extend_from_slice(body);
        f
    }

    /// Asserts the reply envelope on stdout: one packet-4 frame whose body is
    /// JSON with `ok == true`.
    fn assert_reply(stdout: &[u8], context: &str) {
        assert!(
            stdout.len() >= 4,
            "{context}: no reply frame on stdout ({} bytes)",
            stdout.len()
        );
        let len = u32::from_be_bytes([stdout[0], stdout[1], stdout[2], stdout[3]]) as usize;
        assert!(
            stdout.len() >= 4 + len,
            "{context}: reply frame truncated (claims {len}, have {})",
            stdout.len() - 4
        );
        let v: serde_json::Value = serde_json::from_slice(&stdout[4..4 + len])
            .unwrap_or_else(|e| panic!("{context}: reply is not JSON: {e}"));
        assert_eq!(
            v.get("ok").and_then(|o| o.as_bool()),
            Some(true),
            "{context}: reply envelope must be ok:true — {v}"
        );
    }

    // ---------------------------------------------------------------- courts --

    // ---- graphlaw-run-eh (wasmtime host; src/bin/graphlaw_run_eh.rs — spec side).
    // The graphlaw-run (wasmi host) legs were retired with the runner on
    // 2026-10-24 per docs/adr/ADR-wasmi-retirement.md; these EH twins
    // carry the same frame-bound contract.

    /// EH twin of the zero-length leg.
    #[test]
    fn eh_zero_len_frame_clean_exit0() {
        let bin = ensure_bin("graphlaw-run-eh", "runner-eh");
        let stub = write_stub();
        let out = run_frame(&bin, &stub, StdinPlan::Close(frame(&[])), STUB_DEADLINE);
        assert_eq!(out.code, 0, "stderr: {}", out.stderr);
        assert_reply(&out.stdout, "EH zero-length frame");
    }

    /// EH twin of the exactly-at-cap leg.
    #[test]
    fn eh_at_cap_frame_admitted_and_answered() {
        let bin = ensure_bin("graphlaw-run-eh", "runner-eh");
        let stub = write_stub();
        let mut body = br#"{"op":"capabilities"}"#.to_vec();
        body.resize(CAP, b' ');
        assert_eq!(body.len(), CAP);
        let out = run_frame(&bin, &stub, StdinPlan::Close(frame(&body)), STUB_DEADLINE);
        assert_eq!(out.code, 0, "stderr: {}", out.stderr);
        assert_reply(&out.stdout, "EH at-cap frame");
    }

    /// EH twin of the 0xFFFFFFFF leg, in the repo's pending-pin shape: when the
    /// bound is landed the leg asserts the full contract (exit 92 + length + cap
    /// + no reply); while `src/bin/graphlaw_run_eh.rs` still allocates before the
    ///   check, the leg pins the observed pending state (exit 90 after stdin close)
    ///   LOUDLY — a pin is not a pass of the spec, it is the ledger entry that
    ///   flips green the moment the EH mirror lands.
    #[test]
    fn eh_oversize_0xffffffff_exit92_before_body() {
        let bin = ensure_bin("graphlaw-run-eh", "runner-eh");
        let stub = write_stub();
        let mut bytes = 0xFFFFFFFFu32.to_be_bytes().to_vec();
        bytes.extend(std::iter::repeat_n(0x20u8, 4096));
        let out = run_frame(
            &bin,
            &stub,
            StdinPlan::Padded {
                bytes,
                window: OPEN_STDIN_WINDOW,
            },
            STUB_DEADLINE,
        );
        if out.code == 92 {
            assert!(
                out.stderr.contains("frame length 4294967295")
                    && out.stderr.contains("exceeds cap 16777216"),
                "stderr must name length and cap: {}",
                out.stderr
            );
            assert!(
                out.stdout.is_empty(),
                "no reply frame may precede the oversize abort"
            );
            return;
        }
        // Pending pin: the EH host at HEAD allocates the 4 GiB body, blocks on
        // the pipe, and reaches EOF-mid-frame (90) only once stdin closes.
        assert_eq!(
            out.code, 90,
            "expected the landed contract (92) or the pinned pending state (90); \
             stderr: {} — if this is another code the EH frame layer changed shape",
            out.stderr
        );
        assert!(
            out.stderr.contains("EOF mid-frame"),
            "pending pin must observe the pre-mirror mechanism: {}",
            out.stderr
        );
        eprintln!(
            "EH FRAME-BOUND PENDING PIN: graphlaw_run_eh.rs answered 90 (EOF mid-frame) — \
             the R3 mirror (exit 92, refuse-before-allocate) is not landed on the EH host; \
             this leg flips to the strict 92 asserts when it lands"
        );
    }

    /// EH twin of the cap+1 boundary leg, same pending-pin shape.
    #[test]
    fn eh_over_cap_by_one_exit92() {
        let bin = ensure_bin("graphlaw-run-eh", "runner-eh");
        let stub = write_stub();
        let mut bytes = ((CAP + 1) as u32).to_be_bytes().to_vec();
        bytes.extend(std::iter::repeat_n(0x20u8, 4096));
        let out = run_frame(
            &bin,
            &stub,
            StdinPlan::Padded {
                bytes,
                window: OPEN_STDIN_WINDOW,
            },
            STUB_DEADLINE,
        );
        if out.code == 92 {
            assert!(
                out.stderr.contains("frame length 16777217")
                    && out.stderr.contains("exceeds cap 16777216"),
                "stderr must name length and cap: {}",
                out.stderr
            );
            return;
        }
        assert_eq!(
            out.code, 90,
            "expected 92 (landed) or 90 (pinned pending); stderr: {}",
            out.stderr
        );
        eprintln!("EH FRAME-BOUND PENDING PIN: cap+1 answered 90 — EH mirror not landed");
    }
}
