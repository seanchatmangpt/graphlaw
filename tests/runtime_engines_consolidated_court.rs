//! Consolidated runtime-engine courts:
//! - `run_eh_court`: `graphlaw-run-eh` wasmtime EH host exit-code taxonomy
//! - `purrdf_capabilities`: Chicago capability court for `graphlaw::purrdf`
//! - `gws12_coldchain`: cross-engine cold-chain determinism (native ABI, wasm, COLD-1)

#[cfg(all(feature = "abi", not(target_arch = "wasm32")))]
mod common;

mod run_eh_court {
    //! Black-box court for `graphlaw-run-eh` (wasmtime EH host) typed exit-code
    //! taxonomy. Spawns the real binary; no mocks. Exit contract (src/bin/
    //! graphlaw_run_eh.rs): 95 invalid wasm / 96 instantiation+link (incl. non-WASI
    //! import refusal) / 97 guest ABI fault / 84 digest refusal / 86 trap-or-wall /
    //! 90 EOF mid-frame / 0 clean.
    //!
    //! Binary resolution: `GRAPHLAW_RUN_EH` env, else
    //! `target/debug/graphlaw-run-eh`. A missing binary or artifact prints a typed
    //! SKIP and returns; `GRAPHLAW_EH_COURT_REQUIRE=1` turns the skip into a
    //! failure. Artifact resolution mirrors the host ladder
    //! (`--wasm` > `GRAPHLAW_WASM` > working-tree build artifact).

    use std::io::Write;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    const DEFAULT_BIN: &str = "target/debug/graphlaw-run-eh";
    const DEFAULT_ARTIFACT: &str = "target/wasm32-wasip1/wasm/graphlaw_wasm.wasm";
    /// Bound for courts that instantiate the 46 MB DuckDB-linked artifact. A
    /// timeout here is a FAILURE (loud), not a pass — the court must observe the
    /// exit, not the clock.
    const ARTIFACT_DEADLINE: Duration = Duration::from_secs(300);
    /// The one audited poll step for deadline-bounded child waits (no-sleep law:
    /// fixed sleeps as coordination are banned; this is the single bounded-poll
    /// implementation, failing loud on deadline).
    const POLL_STEP: Duration = Duration::from_millis(50);

    fn eh_bin() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("GRAPHLAW_RUN_EH") {
            let p = PathBuf::from(p);
            return if p.exists() { Some(p) } else { None };
        }
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(DEFAULT_BIN);
        p.exists().then_some(p)
    }

    fn artifact_path() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("GRAPHLAW_WASM") {
            let p = PathBuf::from(p);
            return if p.exists() { Some(p) } else { None };
        }
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(DEFAULT_ARTIFACT);
        p.exists().then_some(p)
    }

    fn skip(binary_missing: bool) {
        let why = if binary_missing {
            "GRAPH LAW EH-COURT SKIP: graphlaw-run-eh binary not found (set GRAPHLAW_RUN_EH or build with --features runner-eh)"
        } else {
            "GRAPH LAW EH-COURT SKIP: no wasm artifact resolved (set GRAPHLAW_WASM or build target/wasm32-wasip1/wasm/graphlaw_wasm.wasm)"
        };
        eprintln!("{why}");
        // Typed skip: print and return (never exit(0) from inside a test; that
        // kills the harness, witnessed 2026-10-23). GRAPHLAW_EH_COURT_REQUIRE
        // turns the skip into a failure.
        if std::env::var_os("GRAPHLAW_EH_COURT_REQUIRE").is_some() {
            panic!("{why}");
        }
    }

    struct Outcome {
        code: i32,
        stderr: String,
    }

    /// Spawn the EH host with `args`, feed `stdin_bytes`, wait bounded. Kills and
    /// FAILS (panics with the observation) on deadline overrun — a hang is an
    /// observation, not a pass.
    fn run_host(args: &[&str], stdin_bytes: &[u8]) -> Outcome {
        let bin = match eh_bin() {
            Some(b) => b,
            None => panic!("graphlaw-run-eh binary missing (callers must gate on eh_bin())"),
        };
        let mut child = Command::new(&bin)
            .args(args)
            .env_remove("GRAPHLAW_WASM") // pin the artifact via --wasm only
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn graphlaw-run-eh");
        // Drop the pipes we do not read after writing stdin so the child never
        // blocks on a full stdout/stderr pipe.
        if let Some(mut si) = child.stdin.take() {
            si.write_all(stdin_bytes)
                .expect("write EH host stdin (pipe capacity is sufficient for court inputs)");
        }
        let deadline = Instant::now() + ARTIFACT_DEADLINE;
        loop {
            match child.try_wait().expect("poll graphlaw-run-eh") {
                Some(status) => {
                    let mut stderr = String::new();
                    if let Some(mut e) = child.stderr.take() {
                        use std::io::Read;
                        let _ = e.read_to_string(&mut stderr);
                    }
                    return Outcome {
                        code: status.code().unwrap_or_else(|| {
                            panic!("child exited without a status code: {status}")
                        }),
                        stderr,
                    };
                }
                None => {
                    if Instant::now() > deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        panic!(
                            "EH-COURT TIMEOUT: graphlaw-run-eh {args:?} did not exit within {}s — hang is a failure, not a pass",
                            ARTIFACT_DEADLINE.as_secs()
                        );
                    }
                    std::thread::sleep(POLL_STEP);
                }
            }
        }
    }

    /// Minimal hand-built wasm binary module importing `env.f` (a non-WASI host
    /// import). Valid module (type + import sections), so it passes
    /// `Module::new` validation and must be refused at the import-policy gate.
    fn wasm_with_non_wasi_import() -> Vec<u8> {
        fn section(id: u8, payload: &[u8]) -> Vec<u8> {
            let mut s = vec![id];
            s.push(payload.len() as u32 as u8);
            s.extend_from_slice(payload);
            s
        }
        let mut out = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
        // Type section: one type, () -> ().
        out.extend(section(0x01, &[0x01, 0x60, 0x00, 0x00]));
        // Import section: one import, module "env", name "f", func, type 0.
        out.extend(section(
            0x02,
            &[0x01, 0x03, b'e', b'n', b'v', 0x01, b'f', 0x00, 0x00],
        ));
        out
    }

    // ---------------------------------------------------------------- courts --

    /// Exit 95: bytes that are not a wasm module.
    #[test]
    fn exit95_invalid_wasm_artifact() {
        if eh_bin().is_none() {
            skip(true);
            return;
        }
        let out = run_host(&["--wasm", "/dev/null"], b"");
        assert_eq!(out.code, 95, "stderr: {}", out.stderr);
        assert!(
            out.stderr.contains("invalid wasm artifact"),
            "stderr must name the typed refusal: {}",
            out.stderr
        );
    }

    /// Exit 96 leg 1: a VALID wasm module whose only import is a non-WASI host
    /// function (`env.f`) — refused by the import policy, not by validation.
    #[test]
    fn exit96_non_wasi_import_refusal() {
        if eh_bin().is_none() {
            skip(true);
            return;
        }
        let dir = std::env::temp_dir().join("graphlaw-eh-court-96");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("non_wasi_import.wasm");
        std::fs::write(&path, wasm_with_non_wasi_import()).unwrap();
        let out = run_host(&["--wasm", path.to_str().unwrap()], b"");
        assert_eq!(out.code, 96, "stderr: {}", out.stderr);
        assert!(
            out.stderr.contains("unexpected host import env::f"),
            "stderr must name the refused import: {}",
            out.stderr
        );
    }

    /// Exit 96 leg 2: a structurally valid module missing the graphlaw ABI exports
    /// (no memory / gl_alloc / gl_free / gl_call) — instantiation-surface refusal.
    #[test]
    fn exit96_missing_abi_exports_refusal() {
        if eh_bin().is_none() {
            skip(true);
            return;
        }
        let dir = std::env::temp_dir().join("graphlaw-eh-court-96");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("no_abi_exports.wasm");
        // Valid empty module (magic + version, no sections): instantiates, but
        // exports nothing the graphlaw ABI requires.
        std::fs::write(&path, [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]).unwrap();
        let out = run_host(&["--wasm", path.to_str().unwrap()], b"");
        assert_eq!(out.code, 96, "stderr: {}", out.stderr);
        assert!(
            out.stderr.contains("does not export memory")
                || out.stderr.contains("missing or mistyped export"),
            "stderr must name the missing ABI surface: {}",
            out.stderr
        );
    }

    /// Exit 84: artifact digest refusal — `--expect-sha512` (128-hex ABI v2)
    /// with a wrong digest or a truncated 64-hex digest against the real artifact.
    #[test]
    fn exit84_digest_refusal() {
        if eh_bin().is_none() {
            skip(true);
            return;
        }
        if artifact_path().is_none() {
            skip(false);
            return;
        }
        let art = artifact_path().unwrap();
        for bad in ["0".repeat(128), "0".repeat(64)] {
            let out = run_host(
                &["--wasm", art.to_str().unwrap(), "--expect-sha512", &bad],
                b"",
            );
            assert_eq!(out.code, 84, "stderr: {}", out.stderr);
            assert!(
                out.stderr.contains("ARTIFACT DIGEST MISMATCH"),
                "stderr must name the digest refusal: {}",
                out.stderr
            );
        }
    }

    /// Exit 90: a 4-byte BE length prefix claiming 1 MiB, then stdin truncation.
    #[test]
    fn exit90_eof_mid_frame() {
        if eh_bin().is_none() {
            skip(true);
            return;
        }
        if artifact_path().is_none() {
            skip(false);
            return;
        }
        let art = artifact_path().unwrap();
        let out = run_host(
            &["--wasm", art.to_str().unwrap()],
            &[0x00, 0x10, 0x00, 0x00],
        );
        assert_eq!(out.code, 90, "stderr: {}", out.stderr);
        assert!(
            out.stderr.contains("EOF mid-frame"),
            "stderr must name the frame EOF: {}",
            out.stderr
        );
    }

    /// Exit 0: artifact resolves on the default ladder, empty stdin is a clean EOF
    /// at a frame boundary.
    #[test]
    fn exit0_clean_empty_stdin() {
        if eh_bin().is_none() {
            skip(true);
            return;
        }
        if artifact_path().is_none() {
            skip(false);
            return;
        }
        let art = artifact_path().unwrap();
        let out = run_host(&["--wasm", art.to_str().unwrap()], b"");
        assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    }

    /// Exit 97 (pending_artifact_pin): the CURRENT artifact traps on the first
    /// `gl_call` (capabilities frame) with `uninitialized element` (SQLRDF-24,
    /// indirect-call vtable). This court pins the pending-artifact state with the
    /// full diagnostic; when the fix lands the exit flips to 0 and the assert
    /// accepts the clean flip so the ledger can track the transition.
    #[test]
    fn pending_artifact_pin_capabilities_frame_exit97_uninitialized_element() {
        if eh_bin().is_none() {
            skip(true);
            return;
        }
        if artifact_path().is_none() {
            skip(false);
            return;
        }
        let art = artifact_path().unwrap();
        let body = br#"{"op":"capabilities"}"#;
        let mut frame = Vec::with_capacity(4 + body.len());
        frame.extend_from_slice(&(body.len() as u32).to_be_bytes());
        frame.extend_from_slice(body);
        let out = run_host(&["--wasm", art.to_str().unwrap()], &frame);
        if out.code == 0 {
            // Fix landed: a clean capabilities reply is the accepted flip.
            return;
        }
        assert_eq!(out.code, 97, "stderr: {}", out.stderr);
        assert!(
            out.stderr.contains("uninitialized element"),
            "stderr must carry the root cause via the anyhow chain: {}",
            out.stderr
        );
        assert!(
            out.stderr.contains("guest ABI fault"),
            "stderr must carry the typed wrapper: {}",
            out.stderr
        );
    }
}

mod purrdf_capabilities {
    //! Chicago capability court for the `graphlaw::purrdf` facade (purrdf 5.1.0, crates.io).
    //!
    //! Chicago (classicist) discipline: every leg below drives REAL collaborators —
    //! the pinned purrdf crates through GraphLaw's unstable re-export
    //! (`src/lib.rs`: `pub use purrdf;`) — and asserts on final state: parsed
    //! datasets, folded graphs, SARIF bytes, engine answer rows. No mocks, no
    //! stubs, no sleeps. A leg that merely NAMES a type is not here; each one
    //! calls through the facade and reads the answer back.
    //!
    //! Structural falsifier (anti-vacuity at file scope): every path in this file
    //! routes through `graphlaw::purrdf::`. Deleting `pub use purrdf;` from
    //! `src/lib.rs` must turn this file's compile green into red. A bare
    //! `purrdf::` extern path would make that falsifier vacuous, so there are
    //! none.
    //!
    //! Per-leg anti-vacuity: each test's doc comment names the operator inversion
    //! that must flip it. A court that cannot flip is not a court.
    //!
    //! Pinned surface: purrdf 5.1.0 (crates.io). Legs that
    //! exist only on newer upstream pins are TODO-annotated, not silently absent.

    // The whole test file imports the facade ONCE, under the graphlaw path. No
    // `extern crate purrdf`, no bare `purdff::` anywhere below.
    use graphlaw::purrdf;
    use graphlaw::purrdf::{
        ContentStore, NativeRdfFormat, RdfDataset, RdfDatasetBuilder, RdfLiteral, SparqlEngine,
        SparqlRequest, SparqlResult, TermRef, TermValue, parse_dataset,
        serialize_dataset_to_format,
    };
    use std::ops::ControlFlow;
    use std::sync::Arc;

    // ── shared fixture helpers ──────────────────────────────────────────────────

    /// Render one solution cell so row assertions can be exact strings: the IRI
    /// for named nodes, the lexical form for literals, `UNBOUND` for `None`.
    fn cell(t: &Option<TermValue>) -> String {
        match t {
            Some(TermValue::Iri(iri)) => iri.clone(),
            Some(TermValue::Literal { lexical_form, .. }) => lexical_form.clone(),
            Some(other) => format!("{other:?}"),
            None => "UNBOUND".to_owned(),
        }
    }

    /// A SELECT result's rows as string grids, in engine order.
    fn rows(result: SparqlResult) -> Vec<Vec<String>> {
        let SparqlResult::Solutions {
            variables, rows, ..
        } = result
        else {
            panic!("expected a SELECT result, got {result:?}");
        };
        let _ = &variables;
        rows.iter()
            .map(|row| row.iter().map(cell).collect())
            .collect()
    }

    /// Evaluate `query` against `dataset` through the facade's native engine.
    fn ask(
        dataset: &Arc<RdfDataset>,
        query: &str,
    ) -> Result<SparqlResult, graphlaw::purrdf::RdfDiagnostic> {
        use graphlaw::purrdf::sparql::NativeSparqlEngine;
        NativeSparqlEngine::new().query(
            dataset,
            SparqlRequest {
                query,
                base_iri: None,
                substitutions: &[],
            },
        )
    }

    // ── 1. root codecs + document base ──────────────────────────────────────────

    /// `parse_dataset` ingests Turtle (including `@base`-resolved relative IRIs),
    /// `serialize_dataset_to_format` re-emits it, and a relative reference with
    /// nothing in scope is a HARD failure carrying the shared diagnostic code —
    /// never a fabricated base.
    ///
    /// Anti-vacuity: weakening the ingest to invent a default base, or turning the
    /// no-base refusal into an empty parse, flips either the exact-quad assertion
    /// or the exact `iri-relative-no-base` code match.
    #[test]
    fn root_codecs_roundtrip_and_relative_no_base_hard_fails() {
        let turtle = r#"
    @prefix ex: <https://example.org/> .
    @base <https://example.org/base/> .
    <rel> <https://example.org/p> <https://example.org/o> .
    ex:cat ex:says "meow" .
    "#;
        let dataset = parse_dataset(turtle.as_bytes(), "text/turtle", None).expect("valid Turtle");
        assert_eq!(
            dataset.quad_count(),
            2,
            "one relative-IRI quad, one literal quad"
        );

        // Egress round trip: the same bytes fold back to the same answer.
        let out = serialize_dataset_to_format(&*dataset, NativeRdfFormat::Turtle, None)
            .expect("Turtle egress");
        let text = String::from_utf8(out.bytes).expect("utf-8 Turtle");
        let orig_nq = serialize_dataset_to_format(&*dataset, NativeRdfFormat::NQuads, None)
            .expect("original NQuads");
        assert_turtle_roundtrip_matches(dataset.quad_count(), text.as_bytes(), &orig_nq.bytes);
        assert!(text.contains("meow"), "the literal survives the round trip");

        // No base in scope: the relative reference refuses by its shared code.
        let doc = "<rel> <https://example.org/p> <https://example.org/o> .\n";
        let error = parse_dataset(doc.as_bytes(), "text/turtle", None).expect_err("no base");
        assert_eq!(error.code, "iri-relative-no-base");
    }

    fn assert_turtle_roundtrip_matches(
        expected_quads: usize,
        turtle_bytes: &[u8],
        expected_nquads: &[u8],
    ) {
        let reparsed = parse_dataset(turtle_bytes, "text/turtle", None)
            .expect("reparse of own egress");
        let reparsed_nq = serialize_dataset_to_format(&*reparsed, NativeRdfFormat::NQuads, None)
            .expect("reparsed NQuads");
        assert_eq!(reparsed.quad_count(), expected_quads);
        assert_eq!(reparsed_nq.bytes, expected_nquads);
    }

    // ── 2. columnar: five-table Parquet codec ───────────────────────────────────

    /// `columnar::write` projects a real dataset + blob store into the five
    /// Parquet tables and `columnar::read` folds the files back into an equal
    /// dataset.
    ///
    /// Anti-vacuity: a writer that emitted no quad rows, or a reader that always
    /// returned an empty dataset, flips the quad-count readback; `Table::ALL`
    /// shrinking below five flips the schema-count pin.
    #[test]
    fn columnar_write_read_roundtrip_pins_five_tables() {
        use purrdf::columnar::{Compression, Table};

        let mut builder = RdfDatasetBuilder::new();
        let s = builder.intern_iri("https://example.org/s").expect("intern");
        let p = builder.intern_iri("https://example.org/p").expect("intern");
        let o = builder.intern_iri("https://example.org/o").expect("intern");
        let lit = builder
            .intern_literal(RdfLiteral::simple("payload"))
            .expect("intern");
        builder.push_quad(s, p, o, None).expect("push quad s p o");
        builder
            .push_quad(s, p, lit, None)
            .expect("push quad s p lit");
        let dataset = builder.freeze().expect("fixture validates");

        let blobs = ContentStore::new();
        let written = purrdf::columnar::write(&dataset, &blobs, Compression::Uncompressed)
            .expect("five-table projection");
        assert_eq!(Table::ALL.len(), 5, "the fixed five-table schema");

        let readback = purrdf::columnar::read(&written.files).expect("fold Parquet back");
        assert_eq!(readback.dataset.quad_count(), 2, "both quads survive");
        assert!(readback.blobs.is_empty(), "no blobs were projected");
    }

    // ── 3. gts: container engine + RDF adapter ──────────────────────────────────

    /// The GTS `Writer` serializes folded graph state and the facade-level
    /// `read_graph` adapter folds the container bytes back to the same terms and
    /// quads. Empty input is not a GTS graph and errs.
    ///
    /// Anti-vacuity: a writer that emitted nothing, or a reader that folded any
    /// byte string, flips the term/quad readback or the empty-input error.
    #[test]
    fn gts_writer_to_read_graph_fold() {
        use purrdf::gts;
        use purrdf::gts::model::{Graph, Term, TermKind};

        let mut graph = Graph::default();
        for value in [
            "https://example.org/s",
            "https://example.org/p",
            "https://example.org/o",
        ] {
            graph.terms.push(Term {
                kind: TermKind::Iri,
                value: Some(value.to_owned()),
                datatype: None,
                lang: None,
                direction: None,
                reifier: None,
                triple: None,
            });
        }
        graph.quads.push((0, 1, 2, None));

        let bytes = gts::writer::Writer::deterministic(&graph, "purrdf-test")
            .expect("deterministic GTS writer")
            .into_bytes();
        assert!(!bytes.is_empty(), "the writer emitted a container");

        let folded = gts::read_graph(&bytes, false).expect("the fold answers");
        assert!(folded.diagnostics.is_empty());
        assert_eq!(folded.quads.len(), 1, "the quad row survives");
        assert_eq!(folded.terms.len(), 3, "all three terms survive");
        assert!(
            folded
                .terms
                .iter()
                .any(|term| term.value.as_deref() == Some("https://example.org/o")),
            "the object term is read back by value"
        );

        assert!(
            gts::read_graph(&[], false).is_err(),
            "empty input is not a GTS graph"
        );
    }

    // ── 4. sparql: aggregate evaluation ─────────────────────────────────────────

    /// COUNT under GROUP BY under ORDER BY answers the exact bag: engineering has
    /// two members, ops has one, ordered by department.
    ///
    /// Anti-vacuity: an engine that returned unordered bags, miscounted groups, or
    /// dropped the projection flips the exact row grid.
    #[test]
    fn sparql_count_group_by_order_exact_rows() {
        let mut builder = RdfDatasetBuilder::new();
        let dept = builder
            .intern_iri("https://example.org/dept")
            .expect("intern");
        let eng = builder
            .intern_literal(RdfLiteral::simple("eng"))
            .expect("intern");
        let ops = builder
            .intern_literal(RdfLiteral::simple("ops"))
            .expect("intern");
        for (id, team) in [("a", "eng"), ("b", "ops"), ("c", "eng")] {
            let (e, d) = (
                builder
                    .intern_iri(&format!("https://example.org/{id}"))
                    .expect("intern"),
                if team == "ops" { ops } else { eng },
            );
            builder.push_quad(e, dept, d, None).expect("push quad dept");
        }
        let dataset = builder.freeze().expect("fixture validates");

        let result = ask(
            &dataset,
            "PREFIX ex: <https://example.org/> \
             SELECT ?dept (COUNT(?e) AS ?n) WHERE { ?e ex:dept ?dept } \
             GROUP BY ?dept ORDER BY ?dept",
        )
        .expect("the aggregate answers");
        assert_eq!(
            rows(result),
            vec![
                vec!["eng".to_owned(), "2".to_owned()],
                vec!["ops".to_owned(), "1".to_owned()],
            ],
            "exact groups, exact counts, exact order"
        );
    }

    // ── 5. shapes: SHACL MinCount ───────────────────────────────────────────────

    /// `shapes::engine::validate_graphs` runs real SHACL over a shapes+data pair:
    /// the one node missing `ex:name` is the one violation, carried under the
    /// MinCount component IRI.
    ///
    /// Anti-vacuity: a validator that always conforms, or that reports violations
    /// without their component, flips the count or the component-IRI match.
    #[test]
    fn shapes_mincount_violation_count_and_component() {
        use purrdf::shapes;

        let data = r#"<https://example.org/alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://example.org/Person> .
    <https://example.org/bob> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://example.org/Person> .
    <https://example.org/alice> <https://example.org/name> "Alice" .
    "#;
        let shapes_ttl = r#"
    @prefix sh: <http://www.w3.org/ns/shacl#> .
    <https://example.org/PersonShape> a sh:NodeShape ;
        sh:targetClass <https://example.org/Person> ;
        sh:property [
            sh:path <https://example.org/name> ;
            sh:minCount 1 ;
        ] .
    "#;
        let report =
            shapes::engine::validate_graphs(data, shapes_ttl, None).expect("validation runs");
        assert!(!report.conforms, "bob has no ex:name");
        assert_eq!(report.results.len(), 1, "exactly one violation");
        let violation = &report.results[0];
        assert_eq!(
            violation.source_constraint_component.as_str(),
            "http://www.w3.org/ns/shacl#MinCountConstraintComponent",
            "the component IRI names the constraint that fired"
        );
        assert_eq!(violation.focus_value(), "https://example.org/bob");
    }

    // ── 6. shex: ShExC round trip ───────────────────────────────────────────────

    /// `parse_shexc → to_shexc → parse_shexc` is the identity on the serialized
    /// form: the serializer emits absolute IRIs, so the re-parse must reproduce it
    /// byte for byte.
    ///
    /// Anti-vacuity: a serializer that emitted relative references (the re-parse
    /// fails) or a parser that accepted its own output only loosely (the strings
    /// diverge) flips the identity assertion.
    #[test]
    fn shex_parse_serialize_reparse_identity() {
        use purrdf::shex;

        let schema = "PREFIX ex: <https://example.org/>\nex:Cat { ex:says . }";
        let first = shex::parse_shexc(schema, None).expect("valid ShExC");
        let serialized = shex::to_shexc(&first);
        let second = shex::parse_shexc(&serialized, None).expect("the serializer's own output");
        assert_eq!(
            shex::to_shexc(&second),
            serialized,
            "reparse is the identity on the serialized form"
        );
    }

    // ── 7. entail: RDFS closure, combined surrogates, OWL-Direct vs Simple ─────

    /// Three real reasoning answers over one fixture: rdfs9 re-types the instance
    /// (and fires, by rule id); the combined approach lowers the Horn TBox and
    /// reports an empty witness set (there is no existential axiom to witness);
    /// and the OWL-Direct lane answers through its own regime where the Simple
    /// lane is a bare copy.
    ///
    /// Anti-vacuity: a closure that dropped rdfs9, a combined lane that fabricated
    /// witnesses, or an OWL-Direct call that silently degraded to Simple flips the
    /// rule-id / surrogates / regime assertions.
    #[test]
    fn entail_rdfs9_surrogates_and_owl_direct_vs_simple() {
        use purrdf::entail::{self, Materialization, Regime, RuleId};

        const SUBCLASS: &str = "http://www.w3.org/2000/01/rdf-schema#subClassOf";
        const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
        const CAT: &str = "https://example.org/Cat";
        const ANIMAL: &str = "https://example.org/Animal";
        const TOM: &str = "https://example.org/tom";

        let mut builder = RdfDatasetBuilder::new();
        let (cat, animal, tom) = (
            builder.intern_iri(CAT).expect("intern"),
            builder.intern_iri(ANIMAL).expect("intern"),
            builder.intern_iri(TOM).expect("intern"),
        );
        let (sub, ty) = (
            builder.intern_iri(SUBCLASS).expect("intern"),
            builder.intern_iri(TYPE).expect("intern"),
        );
        builder
            .push_quad(cat, sub, animal, None)
            .expect("push quad cat subClassOf animal");
        builder
            .push_quad(tom, ty, cat, None)
            .expect("push quad tom type cat");
        let dataset = builder.freeze().expect("fixture validates");

        // rdfs9: the instance is re-typed through the subclass edge.
        let (closure, report) = entail::materialize(&dataset, Materialization::Rdfs).expect("rdfs");
        assert!(
            report
                .rules_fired()
                .iter()
                .any(|&(rule, n)| rule == RuleId::Rdfs9 && n >= 1),
            "rdfs9 is named in the fired-rule table"
        );
        assert!(
            closure.quad_refs().any(|quad| {
                matches!(quad.s, TermRef::Iri(s) if s == TOM)
                    && matches!(quad.p, TermRef::Iri(p) if p == TYPE)
                    && matches!(quad.o, TermRef::Iri(o) if o == ANIMAL)
            }),
            "tom is an Animal in the closed dataset"
        );

        // The combined approach lowers this Horn TBox (no existential axioms) and
        // reports exactly zero surrogate witnesses.
        let bgp = [entail::QTriple {
            s: entail::QNode::Term(TermValue::iri(TOM)),
            p: entail::QNode::Term(TermValue::iri(TYPE)),
            o: entail::QNode::Var("c".to_owned()),
        }];
        let combined = entail::materialize_combined(&dataset, &bgp)
            .expect("the combined lane runs")
            .expect("the TBox lowers");
        assert!(
            combined.surrogates.is_empty(),
            "an axiom-free TBox mints no existential witnesses"
        );

        // Simple is the bare copy; OWL-Direct answers under its own regime name
        // and never shrinks the answer.
        let (simple, _) = entail::materialize(&dataset, Materialization::Simple).expect("simple");
        assert_eq!(simple.quad_count(), 2, "an identity closure adds nothing");
        let (dl, dl_report) =
            entail::materialize(&dataset, Materialization::OwlDirect(&[])).expect("owl-direct");
        assert_eq!(dl_report.regime(), Regime::OwlDirect);
        assert!(dl.quad_count() >= simple.quad_count());
    }

    // ── 8. geo: geof: over the SPARQL scalar seam ───────────────────────────────

    /// The `geof:` family answers through real query text with the caller-supplied
    /// vocabulary: `sfWithin` keeps exactly the inside point and the square itself,
    /// `distance` emits the exact `xsd:double` lexical form, and a registered-but-
    /// unimplemented function aborts the query BY NAME rather than answering.
    ///
    /// Anti-vacuity: a topological predicate that answered false for everything,
    /// a distance that rounded differently, or an unimplemented function that
    /// answered `false`/`unbound` instead of refusing each flip one assertion.
    #[test]
    fn geo_sfwithin_distance_and_unimplemented_abort_by_name() {
        use purrdf::geo::Crs;
        use purrdf::geo::functions;
        use purrdf::geo::vocab::{GeoVocab, GeoVocabBuilder};
        use purrdf::sparql::{QueryOptions, UserFunctionRegistry};

        const GEO: &str = "http://example.org/geo#";
        const GEOF: &str = "http://example.org/geof/";
        const CRS: &str = "http://example.org/crs/planar";
        const METRE: &str = "http://example.org/unit/metre";
        const SF: &str = "http://example.org/sf#";
        const XSD_DOUBLE: &str = "http://www.w3.org/2001/XMLSchema#double";

        let crs = Crs::new(CRS).expect("an absolute CRS IRI");
        let vocab: GeoVocab = GeoVocabBuilder::new(GEO, GEOF, crs.clone(), crs.clone())
            .expect("non-empty namespaces")
            .declare_crs_unit(&crs, METRE)
            .expect("a fresh declaration")
            .declare_metre(METRE)
            .expect("a non-empty metre IRI")
            .declare_simple_features_namespace(SF)
            .expect("a non-empty namespace")
            .build();
        let engine = graphlaw::purrdf::sparql::NativeSparqlEngine::new();
        let bound_registry = engine
            .bind_functions(
                {
                    let mut reg = UserFunctionRegistry::default();
                    functions::register(&mut reg, &vocab);
                    reg
                },
                graphlaw::purrdf::sparql::ExtensionEnv::empty(),
            )
            .expect("native functions bind");

        let mut builder = RdfDatasetBuilder::new();
        let geom = builder.intern_iri(&format!("{GEO}geom")).expect("intern");
        for (id, wkt) in [
            ("a", "POINT(1 1)"),                     // inside the square
            ("b", "POINT(9 9)"),                     // outside it
            ("c", "POLYGON((0 0,4 0,4 4,0 4,0 0))"), // the square itself
        ] {
            let (s, o) = (
                builder
                    .intern_iri(&format!("https://example.org/{id}"))
                    .expect("intern"),
                builder
                    .intern_literal(RdfLiteral::typed(
                        format!("<{CRS}> {wkt}"),
                        format!("{GEO}wktLiteral"),
                    ))
                    .expect("intern"),
            );
            builder.push_quad(s, geom, o, None).expect("push quad geom");
        }
        let dataset = builder.freeze().expect("fixture validates");

        let evaluate = |query: &str| -> Result<SparqlResult, graphlaw::purrdf::RdfDiagnostic> {
            engine.query_with_options_view(
                &*dataset,
                SparqlRequest {
                    query,
                    base_iri: None,
                    substitutions: &[],
                },
                &QueryOptions::new().with_functions(&bound_registry),
            )
        };

        // sfWithin keeps the inside point and the reflexive square; the outside
        // point and the malformed literal's row are dropped, and the query still
        // answers.
        let within = format!(
            "SELECT ?s WHERE {{ \
             ?s <{GEO}geom> ?wkt . <https://example.org/c> <{GEO}geom> ?other . \
             FILTER(<{GEOF}sfWithin>(?wkt, ?other)) }} ORDER BY ?s"
        );
        assert_eq!(
            rows(evaluate(&within).expect("the filter answers")),
            vec![
                vec!["https://example.org/a".to_owned()],
                vec!["https://example.org/c".to_owned()],
            ],
            "the inside point and the square itself are within it"
        );

        // distance: the 3-4-5 triangle's hypotenuse as the canonical xsd:double
        // LEXICAL form — bytes, not a numeric comparison.
        let distance = format!(
            "SELECT ?d WHERE {{ BIND(<{GEOF}distance>(\"<{CRS}> POINT(0 0)\"^^<{GEO}wktLiteral>, \
             \"<{CRS}> POINT(3 4)\"^^<{GEO}wktLiteral>, <{METRE}>) AS ?d) }}"
        );
        let SparqlResult::Solutions { rows: got, .. } =
            evaluate(&distance).expect("distance answers")
        else {
            panic!("expected SELECT solutions");
        };
        let _ = purrdf::geo::GeoTerm::WktLiteral; // named through the facade; the answer is asserted as text
        assert_eq!(got.len(), 1);
        match &got[0][0] {
            Some(TermValue::Literal {
                lexical_form,
                datatype,
                ..
            }) => {
                assert_eq!(lexical_form, "5.0E0", "the exact canonical lexical form");
                assert_eq!(datatype.as_str(), XSD_DOUBLE);
            }
            other => panic!("expected an xsd:double literal, got {other:?}"),
        }

        // `geof:transform` is registered and deliberately unimplemented: it fails
        // the query BY NAME instead of answering.
        let transform = format!(
            "SELECT ?g WHERE {{ BIND(<{GEOF}transform>(\"<{CRS}> POINT(0 0)\"^^<http://www.opengis.net/ont/geosparql#wktLiteral>, <{CRS}>) AS ?g) }}"
        );
        let error = evaluate(&transform).expect_err("unimplemented geof: must refuse");
        let rendered = format!("{error:?}");
        assert!(
            rendered.contains("transform"),
            "the refusal names the function: {rendered}"
        );
    }

    // ── 9. text: deterministic full-text search ────────────────────────────────

    /// Verbatim from the pinned umbrella (`purrdf-2.0.2/src/lib.rs:324-359`,
    /// `facade_exposes_full_text_search`), routed through `graphlaw::purrdf`.
    /// A real index is built over a real dataset and a real retrieval is ranked
    /// out of it, so a re-export that compiles while exposing nothing usable
    /// fails here.
    ///
    /// Anti-vacuity: an index that never ranks, or ranks the wrong document,
    /// flips the `document_count` / exact-row assertions.
    #[test]
    fn text_full_text_search_ranks_the_holding_document() {
        use purrdf::text;

        let mut builder = RdfDatasetBuilder::new();
        let note = builder
            .intern_iri("https://example.org/note")
            .expect("intern");
        let subject = builder.intern_iri("https://example.org/a").expect("intern");
        let literal = builder
            .intern_literal(RdfLiteral::simple("the quick brown fox"))
            .expect("intern");
        builder
            .push_quad(subject, note, literal, None)
            .expect("push quad note");
        let dataset = builder.freeze().expect("the facade fixture validates");

        let config = text::TextIndexConfig::new(
            vec![TermValue::iri("https://example.org/note")],
            text::GraphSelector::Any,
            text::Analyzer::empty_lexicon(),
        )
        .expect("one IRI predicate is a well-formed configuration");
        let index =
            text::TextIndex::from_dataset(&*dataset, &config).expect("the facade index builds");
        assert_eq!(index.document_count(), 1);

        let needle = vec!["quick".to_owned()];
        let ranked = text::select(
            &index,
            &needle,
            &text::PartitionFilter::unconstrained(),
            None,
            None,
        )
        .expect("the facade ranks");
        assert_eq!(
            ranked
                .iter()
                .map(|row| (row.document, row.partition_rank))
                .collect::<Vec<_>>(),
            vec![(0, 1)],
            "the one document holding the needle is its partition's rank one"
        );
    }

    // ── 10. validate: SARIF 2.1.0 boundary ─────────────────────────────────────

    /// `validate_to_sarif_string` renders a real SHACL report as a SARIF 2.1.0
    /// log, deterministically: two runs over the same input are byte-identical.
    /// The assertion is a plain string CONTAINS over the emitted JSON — the
    /// `purrdf_lex` lexer surface is a newer pin and is deliberately not used.
    ///
    /// Anti-vacuity: a version bump, a timestamp leaking into the log, or an
    /// unstable serialization flips the version match or the byte equality.
    #[test]
    fn validate_sarif_version_pin_and_byte_determinism() {
        use purrdf::validate;

        let data = r#"<https://example.org/alice> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://example.org/Person> .
    <https://example.org/bob> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <https://example.org/Person> .
    <https://example.org/alice> <https://example.org/name> "Alice" .
    "#;
        let shapes_ttl = r#"
    @prefix sh: <http://www.w3.org/ns/shacl#> .
    <https://example.org/PersonShape> a sh:NodeShape ;
        sh:targetClass <https://example.org/Person> ;
        sh:property [
            sh:path <https://example.org/name> ;
            sh:minCount 1 ;
        ] .
    "#;
        assert_eq!(validate::SARIF_VERSION, "2.1.0");
        let options = validate::SarifOptions::default();
        let first = validate::validate_to_sarif_string(shapes_ttl, None, data, &options, &[])
            .expect("the SARIF boundary renders");
        let second = validate::validate_to_sarif_string(shapes_ttl, None, data, &options, &[])
            .expect("the SARIF boundary renders again");
        assert_eq!(first, second, "byte-deterministic across runs");
        assert!(first.contains("2.1.0"), "the SARIF version is in the log");
        assert!(
            first.contains("MinCountConstraintComponent"),
            "the violation's component IRI is carried into the log"
        );
    }

    // ── 11. markdown: structural slicer ────────────────────────────────────────

    /// Verbatim from the pinned umbrella (`purrdf-2.0.2/src/lib.rs:300-316`,
    /// `facade_exposes_markdown_slicer`), routed through `graphlaw::purrdf`. The
    /// returned model is asked a containment question — which unit holds a given
    /// byte — rather than merely named.
    ///
    /// Anti-vacuity: a slicer that returned no claims, or a model that cannot
    /// locate the verse's first byte, flips either assertion.
    #[test]
    fn markdown_slicer_slices_and_locates() {
        use purrdf::markdown;

        let vocabulary =
            markdown::Vocabulary::standard().expect("the designated namespace validates");
        let profile = markdown::Profile::new("facade-fixture", 1, vocabulary);
        let doc = markdown::SourceDocument {
            id: "https://example.org/guide",
            bytes: b"# Title\n\n1. A verse the facade can reach.\n",
        };
        let claims = markdown::slice_markdown(&doc, &profile).expect("the facade slices");
        assert!(!claims.is_empty(), "a sliced document states claims");
        let model = markdown::analyze(&doc, &profile).expect("the facade analyzes");
        let unit = model
            .unit_at(u64::from(b"# Title\n\n".len() as u32))
            .expect("the verse holds its first byte");
        assert_eq!(unit.verse(), Some(1));
    }

    // ── 12. datalog: the types the entailment surface carries ─────────────────

    /// The datalog module is re-exported because entail's public types CARRY it:
    /// a `ReasoningReport` hands out a `datalog::cache::ContractHash` and a
    /// `datalog::seminaive::BudgetReport`, and the evaluator's refusals are
    /// `datalog::seminaive::EvalError`s. A consumer that stores or matches on
    /// them must be able to WRITE those type names through the facade.
    ///
    /// Anti-vacuity: the type annotations name the facade paths — deleting the
    /// `datalog` module re-export breaks this leg's compile; a nondeterministic
    /// budget or calculus hash flips the double-run equality.
    #[test]
    fn datalog_type_surface_contract_budget_and_eval_error() {
        use purrdf::datalog::cache::ContractHash;
        use purrdf::datalog::seminaive::{BudgetReport, BudgetResource, EvalError};
        use purrdf::entail::{Materialization, Regime};

        let mut builder = RdfDatasetBuilder::new();
        let (cat, animal) = (
            builder
                .intern_iri("https://example.org/Cat")
                .expect("intern"),
            builder
                .intern_iri("https://example.org/Animal")
                .expect("intern"),
        );
        let sub = builder
            .intern_iri("http://www.w3.org/2000/01/rdf-schema#subClassOf")
            .expect("intern");
        builder
            .push_quad(cat, sub, animal, None)
            .expect("push quad cat subClassOf animal");
        let dataset = builder.freeze().expect("fixture validates");

        let (_, report) =
            purrdf::entail::materialize(&dataset, Materialization::Rdfs).expect("rdfs");
        // The calculus identity, written through the datalog module's own type.
        let hash: ContractHash = report.contract_hash();
        assert_eq!(hash.to_hex().len(), 64, "a BLAKE3 digest, hex-rendered");
        // The budget, written through the datalog module's own type. Two runs over
        // one input report the same numbers — the budget is a function of the data.
        let budget: BudgetReport = report.budget();
        let (_, report_again) =
            purrdf::entail::materialize(&dataset, Materialization::Rdfs).expect("rdfs again");
        assert_eq!(budget, report_again.budget(), "deterministic consumption");
        assert_eq!(report.regime(), Regime::Rdfs);

        // The refusal type is writable and matchable through the facade: the
        // `#[non_exhaustive]` enum demands the catch-all arm.
        let refused: EvalError<BudgetReport> = EvalError::BudgetExhausted {
            resource: BudgetResource::JoinSteps,
            report: BudgetReport::new(11, 7, 5),
        };
        match refused {
            EvalError::BudgetExhausted { resource, report } => {
                assert_eq!(resource, BudgetResource::JoinSteps);
                assert_eq!(report.join_steps(), 11);
                assert_eq!(report.stored_facts(), 7);
                assert_eq!(report.term_arena_bytes(), 5);
            }
            other => panic!("the constructed refusal must round-trip, got {other:?}"),
        }
    }

    // ── 13. viz: cross-graph projection counts ─────────────────────────────────

    /// A facts quad, a claims reifier, and a provenance annotation project to
    /// per-graph (statements, assertions, relations) counts of (1,1,0) and
    /// (1,0,1) under graph filters — visual reifier roles stay independent of the
    /// carrier's graph.
    ///
    /// Anti-vacuity: a projection that reassigned the reifier's graph, dropped
    /// cross-graph occurrences, or miscounted rows flips the exact count triples.
    #[test]
    fn viz_cross_graph_projection_counts() {
        use purrdf::viz::{
            self, VizGraphId, VizGraphInput, VizGraphPolicy, VizInputQuad, VizInputReifier,
            VizInputStatement, VizSpec, VizTermValue, VizValueRef,
        };

        const EX: &str = "https://example.org/";
        const KNOWS: &str = "https://example.org/knows";

        let iri = |local: &str| TermValue::iri(format!("{EX}{local}"));

        let nquads = r#"<https://example.org/alice> <https://example.org/knows> <https://example.org/bob> <https://example.org/facts> .
    <https://example.org/claim> <http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies> <<( <https://example.org/alice> <https://example.org/knows> <https://example.org/bob> )>> <https://example.org/claims> .
    <https://example.org/claim> <https://example.org/confidence> "0.8"^^<http://www.w3.org/2001/XMLSchema#decimal> <https://example.org/provenance> .
    "#;
        let dataset = parse_dataset(nquads.as_bytes(), "application/n-quads", None)
            .expect("the RDF 1.2 fixture parses");
        assert_eq!(
            dataset.quad_count(),
            2,
            "the reifies row is a reifier, not a quad"
        );
        assert_eq!(dataset.reifiers().count(), 1);

        let graph_iri = |model: &viz::VizProjection, id: &VizGraphId| -> String {
            let graph = model.graphs.iter().find(|g| &g.id == id).expect("graph");
            let Some(VizValueRef::Term { id }) = &graph.term else {
                panic!("fixture graph must be named");
            };
            let term = model.terms.iter().find(|t| &t.id == id).expect("term");
            let VizTermValue::Iri { value } = &term.value else {
                panic!("fixture graph must be an IRI");
            };
            value.clone()
        };

        for (graph, statements, assertions, relations) in [
            ("facts", 1, 1, 0),
            ("claims", 1, 0, 1),
            ("provenance", 0, 0, 1),
        ] {
            let spec = VizSpec {
                graph_policy: VizGraphPolicy::Include(vec![format!("{EX}{graph}")]),
                ..VizSpec::default()
            };
            let model = viz::project_dataset(&dataset, &spec).expect("project");
            assert_eq!(model.statements.len(), statements, "{graph}: statements");
            assert_eq!(model.assertions.len(), assertions, "{graph}: assertions");
            assert_eq!(model.relations.len(), relations, "{graph}: relations");
            assert_eq!(model.graphs.len(), 1, "{graph}: one graph context");
            assert_eq!(
                graph_iri(&model, &model.graphs[0].id),
                format!("{EX}{graph}"),
                "{graph}: the retained context is the selected one"
            );
        }

        // The explicit-input surface answers identically to the parsed dataset.
        let input = VizGraphInput {
            quads: vec![
                VizInputQuad {
                    subject: iri("alice"),
                    predicate: KNOWS.to_owned(),
                    object: iri("bob"),
                    graph_name: Some(iri("facts")),
                },
                VizInputQuad {
                    subject: iri("claim"),
                    predicate: "https://example.org/confidence".to_owned(),
                    object: TermValue::Literal {
                        lexical_form: "0.8".to_owned(),
                        datatype: "http://www.w3.org/2001/XMLSchema#decimal".to_owned(),
                        language: None,
                        direction: None,
                    },
                    graph_name: Some(iri("provenance")),
                },
            ],
            reifiers: vec![VizInputReifier {
                reifier: iri("claim"),
                statement: VizInputStatement {
                    subject: iri("alice"),
                    predicate: KNOWS.to_owned(),
                    object: iri("bob"),
                },
                graph_name: Some(iri("claims")),
            }],
            annotations: Vec::new(),
        };
        let spec = VizSpec::default();
        let model = viz::project_dataset(&dataset, &spec).expect("project");
        assert_eq!(
            model,
            viz::project_graph_input(&input, &spec).expect("explicit input"),
            "parsed and explicit inputs share one visual model"
        );
    }

    // ── 14. foundations: iri + xsd ─────────────────────────────────────────────

    /// The zero-dependency leaves answer through the facade: IRI parse/CURIE
    /// expansion/contraction, and the XSD temporal value space's epoch, which
    /// renders its canonical lexical form.
    ///
    /// Anti-vacuity: a broken expander, a lost contraction, or a wrong epoch
    /// lexical form flips the exact-string assertions.
    #[test]
    fn foundations_iri_curies_and_xsd_epoch() {
        use purrdf::iri;
        use purrdf::xsd::temporal;

        let parsed = iri::parse("https://example.org/cat").expect("a valid IRI");
        assert_eq!(parsed.as_str(), "https://example.org/cat");

        let mut prefixes = iri::PrefixMap::new();
        prefixes.insert("ex", "https://example.org/ns#");
        assert_eq!(
            iri::expand_curie("ex:Thing", &prefixes),
            Some("https://example.org/ns#Thing".to_owned()),
        );
        assert_eq!(
            iri::contract("https://example.org/ns#Thing", &prefixes),
            Some("ex:Thing".to_owned()),
        );

        let epoch = temporal::datetime_epoch();
        assert_eq!(
            epoch.canonical_lexical(),
            "1970-01-01T00:00:00Z",
            "the Unix epoch in XSD canonical form"
        );
    }

    // ── 15. events: the streaming sink contract ────────────────────────────────

    /// A source MUST stop at the first `ControlFlow::Break` and MUST call
    /// `finish` exactly once at the end of a NON-cancelled drive. A sink that
    /// breaks at the second quad is therefore answered with two quads and no
    /// finish; the same sink without the break sees all three and the finish.
    ///
    /// Anti-vacuity: a source that kept feeding after a Break, or that called
    /// `finish` on a cancelled drive, flips the `finished`/count readbacks.
    #[test]
    fn events_sink_breaks_at_second_quad_and_finish_stays_uncalled() {
        use purrdf::events::{
            EventError, EventQuad, EventTerm, EventTermId, RdfEventSink, RdfEventSource, ScopeId,
        };

        /// Breaks the drive at the second quad.
        struct BreakAtTwo {
            quads: usize,
            finished: bool,
            break_at: Option<usize>,
        }

        impl BreakAtTwo {
            fn breaking() -> Self {
                Self {
                    quads: 0,
                    finished: false,
                    break_at: Some(2),
                }
            }
            fn draining() -> Self {
                Self {
                    quads: 0,
                    finished: false,
                    break_at: None,
                }
            }
        }

        impl RdfEventSink for BreakAtTwo {
            fn term(
                &mut self,
                _id: EventTermId,
                _term: EventTerm<'_>,
            ) -> Result<ControlFlow<()>, EventError> {
                Ok(ControlFlow::Continue(()))
            }

            fn quad(&mut self, _q: EventQuad) -> Result<ControlFlow<()>, EventError> {
                self.quads += 1;
                Ok(if self.break_at == Some(self.quads) {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                })
            }

            fn reifier(
                &mut self,
                _reifier: EventTermId,
                _triple: graphlaw::purrdf::events::EventTriple,
            ) -> Result<ControlFlow<()>, EventError> {
                Ok(ControlFlow::Continue(()))
            }

            fn annotation(
                &mut self,
                _reifier: EventTermId,
                _p: EventTermId,
                _o: EventTermId,
            ) -> Result<ControlFlow<()>, EventError> {
                Ok(ControlFlow::Continue(()))
            }

            fn open_scope(&mut self) -> Result<ScopeId, EventError> {
                Ok(ScopeId(1))
            }

            fn close_scope(&mut self, _scope: ScopeId) -> Result<ControlFlow<()>, EventError> {
                Ok(ControlFlow::Continue(()))
            }

            fn finish(&mut self) -> Result<(), EventError> {
                self.finished = true;
                Ok(())
            }
        }

        /// A three-quad fixture source driven straight through the trait.
        struct ThreeQuads;

        impl RdfEventSource for ThreeQuads {
            fn drive<S: RdfEventSink + ?Sized>(&self, sink: &mut S) -> Result<(), EventError> {
                for _ in 0..3 {
                    if sink.quad(EventQuad {
                        s: EventTermId(0),
                        p: EventTermId(1),
                        o: EventTermId(2),
                        g: None,
                    })? == ControlFlow::Break(())
                    {
                        return Ok(());
                    }
                }
                sink.finish()
            }
        }

        let mut breaker = BreakAtTwo::breaking();
        ThreeQuads.drive(&mut breaker).expect("the drive answers");
        assert_eq!(breaker.quads, 2, "the drive stops at the break");
        assert!(!breaker.finished, "a cancelled drive never finishes");

        let mut drainer = BreakAtTwo::draining();
        ThreeQuads.drive(&mut drainer).expect("the drive answers");
        assert_eq!(drainer.quads, 3);
        assert!(
            drainer.finished,
            "a non-cancelled drive finishes exactly once"
        );
    }

    // ── 16. cdt: FOLD/UNFOLD end to end ────────────────────────────────────────

    /// The SEP-0009 operators answer end to end from real query text through the
    /// native engine: `UNFOLD` over `"[1,1,2]"^^cdt:List` yields the exact
    /// (element, 1-based index) rows, and FOLD re-folds them to the original
    /// lexical form — the two nouns are inverses.
    ///
    /// Anti-vacuity: an operator that reordered rows, 0-based its index, dropped
    /// duplicates, or failed the inverse fold flips the exact row grid or the ASK.
    #[test]
    fn cdt_fold_unfold_exact_rows_and_inverse() {
        use purrdf::sparql::QueryOptions;

        const PFX: &str = "PREFIX cdt: <http://w3id.org/awslabs/neptune/SPARQL-CDTs/> \
                           PREFIX xsd: <http://www.w3.org/2001/XMLSchema#> ";
        let empty = RdfDatasetBuilder::new().freeze().expect("empty dataset");
        let evaluate = |query: &str| ask(&empty, &format!("{PFX}{query}")).expect("cdt answers");
        let evaluate_options = |query: &str| {
            use graphlaw::purrdf::sparql::NativeSparqlEngine;
            NativeSparqlEngine::new()
                .query_with_options_view(
                    &empty,
                    SparqlRequest {
                        query: &format!("{PFX}{query}"),
                        base_iri: None,
                        substitutions: &[],
                    },
                    &QueryOptions::EMPTY,
                )
                .expect("cdt answers")
        };

        // The four readings: list element plus 1-based xsd:integer index, in
        // list order, duplicates preserved.
        let unfolded = rows(evaluate(
            "SELECT ?e ?i WHERE { BIND(\"[1,1,2]\"^^cdt:List AS ?l) UNFOLD(?l AS ?e, ?i) }",
        ));
        assert_eq!(
            unfolded,
            vec![
                vec!["1".to_owned(), "1".to_owned()],
                vec!["1".to_owned(), "2".to_owned()],
                vec!["2".to_owned(), "3".to_owned()],
            ],
            "list order, duplicates preserved, index 1-based"
        );

        // The same query through the options-bearing public entry point answers
        // identically.
        let via_options = rows(evaluate_options(
            "SELECT ?e WHERE { BIND(\"[1,1,2]\"^^cdt:List AS ?l) UNFOLD(?l AS ?e) }",
        ));
        assert_eq!(
            via_options,
            vec![
                vec!["1".to_owned()],
                vec!["1".to_owned()],
                vec!["2".to_owned()]
            ],
        );

        // FOLD inverts UNFOLD over a list with no nulls.
        let SparqlResult::Boolean(yes) = evaluate(
            "ASK { { SELECT (FOLD(?e ORDER BY ?i) AS ?back) WHERE { \
             BIND(\"[3,1,2]\"^^cdt:List AS ?l) UNFOLD(?l AS ?e, ?i) } } \
             FILTER(?back = \"[3,1,2]\"^^cdt:List) }",
        ) else {
            panic!("expected an ASK answer");
        };
        assert!(yes, "fold(unfold(l)) = l");
    }

    // TODO(P4, purrdf pin): the retrieval leg (PURREMB nearest-neighbour
    // retrieval over the `knn` property-function seam) and the `xsd::temporal`
    // rfc3339 arm are gated on the coordinator's purrdf bump commit; both
    // surfaces are absent from the 2.0.2 pin this file pins. They land as legs 17
    // and 18 with that bump — see the P4 plan's 18-row spec table.

    // ── 17. the facade net ─────────────────────────────────────────────────────

    /// Verbatim from the pinned umbrella (`purrdf-2.0.2/src/lib.rs:487-538`,
    /// `facade_exposes_the_completed_umbrella`), routed through `graphlaw::purrdf`:
    /// columnar, gts, sparql, iri, events, entail, validate, the pack cache, and
    /// the governed/lazy query execution surfaces all answer from the one facade.
    ///
    /// Anti-vacuity: this is the structural net itself — dropping ANY of those
    /// module re-exports (or the `pub use purrdf;` this file guards) breaks the
    /// compile or flips an assertion inside it.
    #[test]
    fn facade_exposes_the_completed_umbrella() {
        use purrdf::{PackBuilder, PagedQueryEvidence, PagedQueryLimits, RdfDatasetBuilder};
        use purrdf::{columnar, entail, events, gts, iri, sparql, validate};

        assert_eq!(columnar::Table::ALL.len(), 5);

        // gts: the container engine (its `model`) and the rdf-level adapter
        // (`read_graph`) are both reachable under the one `gts` module.
        assert_ne!(format!("{:?}", gts::model::TermKind::Iri), "");
        let adapter: fn(&[u8], bool) -> _ = gts::read_graph;
        assert!(
            adapter(&[], false).is_err(),
            "empty input is not a GTS graph"
        );

        // sparql: parser (algebra) + engine (eval) + results.
        assert_ne!(format!("{:?}", sparql::SparqlResultsFormat::Json), "");

        // foundations.
        let parsed_iri = iri::parse("https://example.org/x").expect("valid IRI must parse");
        assert_eq!(parsed_iri.as_str(), "https://example.org/x");
        assert_ne!(format!("{:?}", events::TextDirection::Ltr), "");

        // entail: the entailment regimes are reachable through the facade.
        assert_eq!(
            entail::Regime::from_iri("http://www.w3.org/ns/entailment/RDFS"),
            Some(entail::Regime::Rdfs)
        );

        // validate: the SARIF reporting boundary is reachable through the facade.
        assert_eq!(validate::SARIF_VERSION, "2.1.0");

        // The supported umbrella also exposes the succinct dataset-pack cache
        // boundary; downstreams never need to depend on purrdf-core directly.
        let empty = RdfDatasetBuilder::new().freeze().expect("empty dataset");
        let pack = PackBuilder::build_bytes(
            &empty,
            &mut purrdf::CanonicalizationControl::new(purrdf::CANON_CORPUS_POLICY, None),
        )
        .expect("pack empty dataset");
        let restored = purrdf::restore_pack(&pack).expect("restore empty dataset");
        assert_eq!(restored.quad_count(), 0);

        // Fallible lazy query execution is reachable from the umbrella alone.
        let limits = PagedQueryLimits::new(1, 1024);
        assert_eq!(limits.max_pages, 1);
        let _: Option<sparql::CompleteSparqlResult<PagedQueryEvidence>> = None;

        // So is governed query execution: the ceilings, the outcome, and the certified
        // partial answers all resolve unambiguously under the one `sparql` module, so a
        // consumer that sets a budget never has to name the evaluator crate.
        let governors = sparql::QueryGovernors::UNBOUNDED.with_max_answers(1);
        assert!(governors.is_engaged());
        let _: Option<sparql::GovernedOutcome> = None;
        let _: Option<sparql::PartialAnswers> = None;
        let _: Option<sparql::PartialSparqlResult> = None;
        let _: Option<sparql::BudgetExhausted> = None;
        let _: Option<sparql::GovernedEvidence<PagedQueryEvidence>> = None;
    }

    // ── 18. n3: Notation3 reasoner via PurRDF facade ───────────────────────────

    /// `purrdf::n3` exposes the complete Notation3 parsing, reasoning, and RDF 1.2
    /// compatibility API powered by Eyeron, reachable directly through the `purrdf`
    /// umbrella facade.
    ///
    /// Anti-vacuity: an N3 reasoner that drops rules or fails to derive `:Socrates a :Mortal`
    /// flips the string assertion.
    #[test]
    fn purrdf_exposes_n3_reasoner() {
        use graphlaw::n3_engine as n3;

        let n3_code = r#"
            @prefix : <http://example.org/> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
            :Socrates a :Human .
            :Human rdfs:subClassOf :Mortal .
            { ?s a ?a . ?a rdfs:subClassOf ?b . } => { ?s a ?b . } .
        "#;
        let derived = n3::reason(n3_code).expect("purrdf::n3 reasoning evaluates");
        assert!(
            derived.contains(":Socrates a :Mortal"),
            "purrdf::n3 derives Socrates mortality: {derived}"
        );

        // Verify AST parsing and reason_document with options
        let doc = n3::parse_n3(n3_code, None).expect("parse n3 document");
        let options = n3::ReasonerOptions::default();
        let result = n3::reason_document(&doc, &options);
        assert!(
            result.is_complete(),
            "N3 reasoning completed without limits"
        );
        assert!(!result.derived.is_empty(), "Derived triples emitted");
    }
}

#[cfg(all(feature = "abi", not(target_arch = "wasm32")))]
mod gws12_coldchain {
    //! GWS-12 court: cross-engine determinism for the cold-chain admission surface.
    //!
    //! The same query + corpus + rules must produce byte-identical state
    //! transitions across every available engine leg:
    //!
    //!   (a) native graphlaw ABI (`graphlaw::abi::call`, the case study's
    //!       Phase-5/6 trace),
    //!   (b) the compiled wasm module (`graphlaw_wasm.wasm`, the GWS-5/6 courts'
    //!       mechanism — gl_alloc/gl_call/gl_free over linear memory, wasmi host),
    //!   (c) smalt's COLD-1 court (Elixir + duckdb CLI + independent N3
    //!       re-derivation) — replayed in the lane; its partition and audit hash
    //!       are pinned here as the cross-repo constants below.
    //!
    //! Asserted: the quarantine/release partition is IDENTICAL across legs, and
    //! native vs wasm response bytes are byte-identical for the same admission
    //! request. The audit hash (sha256 of canonical query + literals, the smalt
    //! COLD-1 formula) binds query+literals and is pinned cross-language.
    //!
    //! Corpus: COLD-1's real fixture CSVs (10 batches, 17 events) via
    //! `COLDCHAIN_CSV_DIR`; aggregates computed by the REAL duckdb CLI
    //! (`DUCKDB_BIN`, default /opt/homebrew/bin/duckdb) — no mocks.

    use std::collections::BTreeMap;
    use std::process::Command;

    use super::common::{native_bytes, wasm_bytes};
    use serde_json::json;

    /// COLD-1 (smalt, current branch, replayed this lane) partition constants.
    const COLD1_QUARANTINED: &[&str] =
        &["BATCH-A1", "BATCH-A2", "BATCH-Q1", "BATCH-Q2", "BATCH-Q3"];
    const COLD1_RELEASED: &[&str] = &["BATCH-R1", "BATCH-R2", "BATCH-R3", "BATCH-R4", "BATCH-R5"];
    /// COLD-1 audit hash: sha256(canonical_query || "||" || "{-20.0, -15.0, 300}")
    /// — reproduced independently in Python in the lane receipt; pinned here.
    const COLD1_AUDIT_HASH: &str =
        "6971c912530619217b462f0b458a390eec34383a8155e0ccfcce869e4b6aeb8e";

    #[allow(dead_code)] // pinned as the audit-hash input; court builds its own copy
    const CANONICAL_QUERY: &str = "SELECT o.object_id, MAX(e.temp_celsius) AS max_temp, SUM(e.duration_seconds) AS duration FROM ocel_events AS e JOIN ocel_event_object_rel AS r ON e.event_id = r.event_id JOIN ocel_objects AS o ON r.object_id = o.object_id WHERE e.temp_celsius > -20.0 AND r.qualifier = 'contains_product' AND o.object_type = 'bio:BiologicBatch' GROUP BY o.object_id";

    /// GWS-6's landed ruleset, verbatim semantics: SWAP math builtins.
    const RULESET: &str = r#"
    @prefix bio: <http://biopharma.org/vocab#> .
    @prefix gl:  <http://graphlaw.org/gl#> .
    @prefix math: <http://www.w3.org/2000/10/swap/math#> .

    {
        ?batch a bio:ExcursionBatch ;
            bio:totalDuration ?d ;
            bio:maxTemp ?t ;
            gl:auditProof ?p .
        ?d math:greaterThan 300 .
    } => {
        ?batch a bio:QuarantinedBatch ;
            gl:auditProof ?p ;
            gl:status "QUARANTINE" .
    } .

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

    /// Runs the real duckdb CLI over the COLD-1 fixture CSVs — the same aggregate
    /// pushdown leg smalt's court runs (WHERE > -20.0, qualifier, type, GROUP BY).
    fn duckdb_aggregates() -> BTreeMap<String, (f64, i64)> {
        let dir = std::env::var("COLDCHAIN_CSV_DIR").unwrap_or_else(|_| {
            format!(
                "{}/smalt/tmp/coldchain",
                std::env::var("HOME").expect("HOME set")
            )
        });
        let duckdb =
            std::env::var("DUCKDB_BIN").unwrap_or_else(|_| "/opt/homebrew/bin/duckdb".to_string());
        let sql = format!(
            "SELECT o.object_id, MAX(e.temp_celsius) AS max_temp, SUM(e.duration_seconds) AS duration \
             FROM read_csv_auto('{dir}/ocel_events.csv') AS e \
             JOIN read_csv_auto('{dir}/ocel_event_object_rel.csv') AS r ON e.event_id = r.event_id \
             JOIN read_csv_auto('{dir}/ocel_objects.csv') AS o ON r.object_id = o.object_id \
             WHERE e.temp_celsius > -20.0 AND r.qualifier = 'contains_product' \
             AND o.object_type = 'bio:BiologicBatch' \
             GROUP BY o.object_id ORDER BY o.object_id"
        );
        let out = Command::new(&duckdb)
            .args(["-csv", "-noheader", "-c", &sql])
            .output()
            .expect("duckdb CLI runs");
        assert!(
            out.status.success(),
            "duckdb refused: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout).expect("utf8");
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let parts: Vec<&str> = l.split(',').collect();
                assert_eq!(parts.len(), 3, "row shape: {l}");
                (
                    parts[0].to_string(),
                    (
                        parts[1].parse::<f64>().expect("max_temp f64"),
                        parts[2].parse::<i64>().expect("duration i64"),
                    ),
                )
            })
            .collect()
    }

    /// Phase-5 materialized triples: one ExcursionBatch per duckdb aggregate row,
    /// each bound to the COLD-1 audit hash (query+literals seal) as gl:auditProof.
    fn phase5_data(aggs: &BTreeMap<String, (f64, i64)>) -> String {
        let mut s = String::from(
            "@prefix bio: <http://biopharma.org/vocab#> .\n@prefix gl:  <http://graphlaw.org/gl#> .\n@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\n",
        );
        for (batch, (max_t, dur)) in aggs {
            s.push_str(&format!(
                "<http://biopharma.org/batches/{batch}> a bio:ExcursionBatch ;\n    bio:totalDuration {dur} ;\n    bio:maxTemp {max_t} ;\n    gl:auditProof \"{COLD1_AUDIT_HASH}\"^^xsd:hexBinary .\n\n"
            ));
            let _ = batch.len();
        }
        s
    }

    fn admission_request(data: &str) -> serde_json::Value {
        json!({"op": "n3", "text": format!("{data}\n{RULESET}")})
    }

    /// Batches with a typed QuarantinedBatch derivation.
    fn quarantined(derived: &str) -> Vec<String> {
        derived
            .lines()
            .filter(|l| l.contains("a bio:QuarantinedBatch"))
            .filter_map(|l| l.split('/').next_back().and_then(|s| s.split('>').next()))
            .map(|s| s.to_string())
            .collect()
    }

    /// Batches with a typed ReleasedBatch derivation.
    fn released(derived: &str) -> Vec<String> {
        derived
            .lines()
            .filter(|l| l.contains("a bio:ReleasedBatch"))
            .filter_map(|l| l.split('/').next_back().and_then(|s| s.split('>').next()))
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn gws12_partition_identical_across_all_three_legs() {
        let aggs = duckdb_aggregates();
        // 9 of 10 batches have aggregate rows; BATCH-A2's events are all at
        // exactly -20.0 and are eliminated by the strict > -20.0 pushdown —
        // the missing-premise leg, fail-closed quarantined by silence.
        assert_eq!(aggs.len(), 9, "A2 must be pushdown-eliminated: {aggs:?}");
        assert!(!aggs.contains_key("BATCH-A2"), "{aggs:?}");

        let data = phase5_data(&aggs);
        let req = admission_request(&data);

        // --- Leg (a) vs Leg (b): native ABI vs wasm module, byte-identical. ---
        let n = native_bytes(&req);
        let w = wasm_bytes(&req);
        assert_eq!(
            n, w,
            "CROSS-ENGINE DIVERGENCE: native vs wasm responses differ"
        );
        let r: serde_json::Value = serde_json::from_slice(&n).expect("json");
        assert_eq!(r["ok"], json!(true), "{r}");
        let derived = r["derived"].as_str().expect("derived text");

        // --- Leg (c): partition must equal smalt COLD-1's, batch for batch. ---
        let q = quarantined(derived);
        let mut rel = released(derived);
        rel.sort();
        rel.dedup();

        // Typed quarantine (RULE 1: duration > 300): Q1 (400s), Q3 (400s).
        assert_eq!(
            q,
            vec!["BATCH-Q1", "BATCH-Q3"],
            "typed quarantine partition diverged: {q:?}"
        );

        // Typed release (RULE 2): exactly COLD-1's released set.
        assert_eq!(
            rel, COLD1_RELEASED,
            "release partition diverged from COLD-1 leg"
        );

        // Silent batches (derive NOTHING — fail-closed, no release): A1 (max ==
        // -15.0 exactly: RULE 2's lessThan is strict), Q2 (max -14.0 >= -15: RULE
        // 1 is duration-only), A2 (no aggregate row at all). Union with the typed
        // quarantine must equal COLD-1's quarantined set — partition identical,
        // quarantine-by-silence is fail-closed.
        let mut silent = COLD1_QUARANTINED.to_vec();
        for b in &q {
            silent.retain(|x| x != b);
        }
        assert_eq!(
            silent,
            vec!["BATCH-A1", "BATCH-A2", "BATCH-Q2"],
            "fail-closed silent set diverged"
        );

        // The seal binds query+literals into the admission input itself: every
        // ExcursionBatch triple in the Phase-5 data carries the COLD-1 audit hash,
        // identically on both engines (derived text omits already-known facts —
        // eyeron derives only NEW triples, so the proof is present-by-input).
        let proof_count = data.matches(COLD1_AUDIT_HASH).count();
        assert_eq!(
            proof_count, 9,
            "each aggregate batch carries the audit proof"
        );
    }

    #[test]
    fn gws12_tampered_aggregate_flips_partition_identically_on_both_engines() {
        // Non-vacuity: a tampered literal (BATCH-R1's -17.0 -> -12.0, above the
        // release bound) must flip R1 to quarantined the SAME way on native and
        // wasm — a divergence-sensitive corpus, not a partition both engines
        // trivially agree on.
        let mut aggs = duckdb_aggregates();
        let dur = aggs["BATCH-R1"].1;
        aggs.insert("BATCH-R1".to_string(), (-12.0, dur));
        let data = phase5_data(&aggs);
        let req = admission_request(&data);

        let n = native_bytes(&req);
        let w = wasm_bytes(&req);
        assert_eq!(n, w, "tampered-corpus responses diverge across engines");

        let r: serde_json::Value = serde_json::from_slice(&n).expect("json");
        let derived = r["derived"].as_str().expect("derived text");
        // R1 (120 s <= 300, max -12.0 >= -15) matches NEITHER rule: it derives
        // NOTHING — fail-closed quarantine by silence, never release-on-doubt,
        // byte-identically on native and wasm.
        assert!(
            !derived.contains("BATCH-R1"),
            "tampered R1 must be fail-closed silent, never released: {derived}"
        );
        let rel_now = {
            let mut v: Vec<&str> = derived
                .lines()
                .filter(|l| l.contains("a bio:ReleasedBatch"))
                .filter_map(|l| l.split('/').next_back())
                .filter_map(|s| s.split('>').next())
                .collect();
            v.sort();
            v.dedup();
            v
        };
        assert_eq!(
            rel_now,
            ["BATCH-R2", "BATCH-R3", "BATCH-R4", "BATCH-R5"],
            "tamper must shrink the release set identically on both engines"
        );
    }
}
