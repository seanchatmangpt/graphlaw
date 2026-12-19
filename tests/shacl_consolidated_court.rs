//! Consolidated SHACL guard & boundary courts.
//!
//! Merged from:
//! - `shacl_boundary_cliff_court.rs` (`mod boundary_cliff`)
//! - `shacl_depth_guard_court.rs` (`mod depth_guard`)
//! - `shacl_guard_budget_court.rs` (`mod guard_budget`)
//! - `shacl_guard_parse_parity_court.rs` (`mod guard_parse_parity`)
//! - `shacl_guard_refusal_shape_court.rs` (`mod guard_refusal_shape`)
//!
//! Note: `shacl_js_refusal_court.rs` remains standalone because it is pinned
//! by `scripts/host_dialect_gate.sh`.

mod common;

use graphlaw::dialect::Dialect;
use graphlaw::law::{LawError, LawState, Step};

const PREFIX: &str =
    "@prefix sh: <http://www.w3.org/ns/shacl#> .\n@prefix ex: <http://example.org/> .\n";

/// Empty law state (existing-court convention: empty N-Triples parses).
fn empty_state() -> LawState {
    LawState::parse(b"", Dialect::NTriples, None).expect("empty state parses")
}

/// Real validation path: `LawState::transition(Step::AdmitShacl { .. })`.
fn admit(state: &LawState, shapes: &str) -> Result<(), LawError> {
    state
        .transition(&Step::AdmitShacl { shapes_ttl: shapes })
        .map(|_| ())
}

mod boundary_cliff {
    //! Courts for the WP P07 hard physical SHACL caps
    //! ([`graphlaw::shacl_guard::check_shape_limits`]).
    //!
    //! Four caps — bytes, quads, degree, depth — each proved at the three
    //! guarded call sites:
    //!
    //! 1. **at-cap admits**: an input sitting exactly at (or one under) the cap
    //!    passes the boundary — the cap never over-refuses worst-case legal
    //!    input; the trusted canonical compile surface
    //!    (`ontologies/sql-ast.ttl` + `ggen/sql-dialect/statement_classes.ttl`,
    //!    66,182 bytes / 1,188 quads) still compiles.
    //! 2. **over-cap refuses typed** through all three sites:
    //!    `LawState::transition(Step::AdmitShacl)` (the `shacl_validation_*`
    //!    violation component), `graphlaw::abi::call_json(op=shacl)` (the
    //!    `ResourceLimit` envelope naming limit/observed/max), and
    //!    `graphlaw::sql_ast::validate_ast_shacl` (the MalformedAst refusal
    //!    naming the limit). The O(1) byte refusal is also ceiling-checked to
    //!    stay orders of magnitude under the engine cost it replaces.
    //! 3. **guard-removal flip**: the raw engine (no guard) ADMITS the same
    //!    over-cap input, so the typed refusal is attributable to the guard
    //!    alone — the flip the anti-vacuity law requires.
    //!
    //! Plus the two standing controls: the depth-17 wall stays a wall, and
    //! cyclic shapes stay cheap (admitted within the expansion budget). Real
    //! graphs, real transitions, real ABI envelopes — no mocks, no sleeps.

    use super::{PREFIX, admit, empty_state};
    use graphlaw::law::LawError;
    use graphlaw::purrdf;
    use graphlaw::shacl::engine::{parse_shapes, validate_dataset};
    use graphlaw::shacl_guard::{self, ShaclLimitExceeded};
    use serde_json::json;

    /// Acyclic `sh:node` chain of exactly `n` link edges.
    fn node_chain(n: usize) -> String {
        let mut ttl = String::from(PREFIX);
        for i in 0..n {
            ttl.push_str(&format!(
                "ex:s{i} a sh:NodeShape ; sh:targetNode ex:x ; sh:node ex:s{} .\n",
                i + 1
            ));
        }
        ttl.push_str(&format!("ex:s{n} a sh:NodeShape .\n"));
        ttl
    }

    /// One shape with `deg` `sh:property` blank-node children (a star). The
    /// property shapes carry only `sh:path` (vacuous: never violated), so the
    /// star is conforming against any dataset and can prove the at-cap ADMIT.
    fn degree_star(deg: usize) -> String {
        let mut ttl = String::from(PREFIX);
        ttl.push_str("ex:root a sh:NodeShape ; sh:targetNode ex:x");
        for i in 0..deg {
            ttl.push_str(&format!(" ; sh:property [ sh:path ex:p{i} ]"));
        }
        ttl.push_str(" .\n");
        ttl
    }

    /// Independent shallow shapes, exact-or-under `target` bytes (a line is
    /// pushed only if the result stays <= target). Property shapes carry
    /// `sh:minCount 0` (never violated), so the blob is SHACL-conforming against
    /// any dataset and can prove the at-cap ADMIT through sites that also run
    /// the real validator (the law boundary refuses non-conforming input as
    /// ordinary SHACL violations, which would mask the cap result).
    fn byte_blob(target: usize) -> String {
        let mut ttl = String::from(PREFIX);
        let mut i = 0usize;
        loop {
            let line = format!(
                "ex:s{i} a sh:NodeShape ; sh:targetNode ex:x{i} ; sh:property [ sh:path ex:p{i} ; sh:minCount 0 ] .\n"
            );
            if ttl.len() + line.len() > target {
                break;
            }
            ttl.push_str(&line);
            i += 1;
        }
        ttl
    }

    /// Pure `sh:node` cycle (a<->b) plus an independent conforming shape.
    fn cyclic_shapes() -> String {
        "@prefix sh: <http://www.w3.org/ns/shacl#> .\n\
         @prefix ex: <http://example.org/> .\n\
         ex:a a sh:NodeShape ; sh:node ex:b .\n\
         ex:b a sh:NodeShape ; sh:node ex:a .\n\
         ex:c a sh:NodeShape ; sh:targetNode ex:x ; sh:property [ sh:path ex:p ] .\n"
            .to_string()
    }

    /// The exact shipped bytes of the trusted canonical shapes surface.
    fn canonical_shapes() -> String {
        format!(
            "{}\n{}",
            crate::common::SQL_AST_TTL,
            include_str!("../ggen/sql-dialect/statement_classes.ttl")
        )
    }

    /// A minimal VALID AST document (the `compile_turtle` doctest document).
    const AST_DOC: &str = concat!(
        "@prefix sql: <http://graphlaw.org/sql#> .\n",
        "@prefix ex: <http://example.org/queries#> .\n",
        "ex:S a sql:SelectStatement ;\n",
        "    sql:statementIndex 1 ;\n",
        "    sql:fromTable [ sql:tableName \"t\" ] ;\n",
        "    sql:selectList ( [ sql:columnName \"c\" ] ) .\n",
    );

    /// The `shacl_validation_*` component text of a NotAdmitted refusal, if the
    /// error is exactly one such violation.
    fn limit_component(err: &LawError) -> Option<String> {
        match err {
            LawError::NotAdmitted {
                violations,
                results,
            } if *violations == 1 && results.len() == 1 => {
                // `component` is the typed limit name; the observed/max prose is in `message`.
                assert!(
                    results[0].component.starts_with("shacl_validation_"),
                    "component must be the typed limit name: {}",
                    results[0].component
                );
                Some(format!("{} {}", results[0].component, results[0].message))
            }
            _ => None,
        }
    }

    /// Real validation path two: the ABI `shacl` op envelope. Returns
    /// `(ok, error_json)` so callers can assert typed refusal shape.
    fn abi_shacl(shapes: &str) -> (bool, serde_json::Value) {
        let resp = graphlaw::abi::call_json(&json!({
            "op": "shacl",
            "data": {"text": "@prefix ex: <http://example.org/> .\nex:x a ex:T .\n", "dialect": "turtle"},
            "shapes": shapes,
        }));
        let ok = resp["ok"]
            .as_bool()
            .unwrap_or_else(|| panic!("response must carry boolean `ok`: {resp}"));
        (ok, resp["error"].clone())
    }

    /// Real validation path three: the sql-rdf compile boundary
    /// (`validate_ast_shacl` — the same guard `compile_turtle` rides).
    fn sql_shacl(shapes: &str) -> Result<(), graphlaw::sql_ast::AstError> {
        graphlaw::sql_ast::validate_ast_shacl(AST_DOC, shapes)
    }

    // ---------------------------------------------------------------- at-cap admits

    #[test]
    fn at_cap_inputs_admit_at_all_three_sites() {
        // bytes at cap-1 (130,982-byte independent blob): must admit everywhere.
        let blob = byte_blob(shacl_guard::MAX_SHACL_SHAPES_BYTES - 1);
        assert!(blob.len() <= shacl_guard::MAX_SHACL_SHAPES_BYTES);
        let state = empty_state();
        admit(&state, &blob).expect("bytes-at-cap blob must admit through the law boundary");
        sql_shacl(&blob).expect("bytes-at-cap blob must admit through the sql-rdf boundary");
        let (ok, err) = abi_shacl(&blob);
        assert!(
            ok,
            "bytes-at-cap blob must admit through the ABI boundary: {err:?}"
        );

        // degree exactly at cap: admits.
        let star = degree_star(shacl_guard::MAX_SHACL_DEGREE);
        admit(&state, &star).expect("degree-at-cap star must admit");

        // depth exactly at cap: admits.
        let chain = node_chain(shacl_guard::MAX_SHACL_VALIDATION_DEPTH);
        admit(&state, &chain).expect("depth-at-cap chain must admit");

        // quads well over half the cap via the bytes-at-cap blob (~6.5k quads):
        // admitted above; the ordering court below proves why the quads arm
        // cannot fire for Turtle input under the byte cap.
    }

    #[test]
    fn canonical_compile_surface_admits_under_the_caps() {
        // The trusted canonical surface rides through the guard on every
        // compile_turtle — the caps must never cap out the repo's own surface.
        let compiled = graphlaw::sql_ast::compile_turtle(AST_DOC)
            .expect("canonical surface must compile under the caps");
        assert!(compiled.verify_seal(), "compiled seal must verify");
        sql_shacl(&canonical_shapes()).expect("canonical shapes admit at the sql-rdf boundary");
    }

    /// An over-cap blob: the exact-or-under filler stops short of the target, so
    /// one shape line is appended at a time until the text is strictly over the
    /// byte cap.
    fn over_cap_blob() -> String {
        let mut over = byte_blob(shacl_guard::MAX_SHACL_SHAPES_BYTES + 512);
        let mut i = 10_000_000usize;
        while over.len() <= shacl_guard::MAX_SHACL_SHAPES_BYTES {
            over.push_str(&format!(
                "ex:s{i} a sh:NodeShape ; sh:targetNode ex:x{i} ; sh:property [ sh:path ex:p{i} ; sh:minCount 0 ] .\n"
            ));
            i += 1;
        }
        over
    }

    // ---------------------------------------------------------------- over-cap refuses typed

    #[test]
    fn over_cap_bytes_refuses_typed_at_all_three_sites() {
        let over = over_cap_blob();
        assert!(over.len() > shacl_guard::MAX_SHACL_SHAPES_BYTES);

        let state = empty_state();
        let err = admit(&state, &over).expect_err("over-cap bytes must refuse");
        let comp = limit_component(&err).expect("single typed violation");
        assert!(comp.contains("shacl_validation_bytes"), "component: {comp}");
        assert!(
            comp.contains(&format!(
                "observed {} > max {}",
                over.len(),
                shacl_guard::MAX_SHACL_SHAPES_BYTES
            )),
            "component: {comp}"
        );

        let (ok, err) = abi_shacl(&over);
        assert!(!ok, "over-cap bytes must refuse at the ABI boundary");
        assert_eq!(err["kind"], "ResourceLimit");
        assert_eq!(err["details"]["limit"], "shacl_validation_bytes");
        assert_eq!(
            err["details"]["max"],
            json!(shacl_guard::MAX_SHACL_SHAPES_BYTES)
        );

        let err = sql_shacl(&over).expect_err("over-cap bytes must refuse at the sql-rdf boundary");
        let msg = err.to_string();
        assert!(msg.contains("shacl_validation_bytes"), "message: {msg}");

        // The refusal is an O(1) byte check: ceiling-check it orders of
        // magnitude under the engine cost it replaces (measured: 375-917 ns;
        // the same input's engine leg costs milliseconds). Loose 100 ms ceiling
        // so the assert never flakes under lane load.
        let t0 = std::time::Instant::now();
        let _ = shacl_guard::check_shape_limits(&over);
        let elapsed = t0.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(100),
            "over-cap byte refusal took {elapsed:?}; O(1) check must stay microsecond-class"
        );
    }

    #[test]
    fn over_cap_degree_refuses_typed_at_all_three_sites() {
        let over = degree_star(shacl_guard::MAX_SHACL_DEGREE + 1);
        let state = empty_state();
        let err = admit(&state, &over).expect_err("over-cap degree must refuse");
        let comp = limit_component(&err).expect("single typed violation");
        assert!(
            comp.contains("shacl_validation_degree"),
            "component: {comp}"
        );
        assert!(
            comp.contains(&format!(
                "observed shape out-degree {} > max {}",
                shacl_guard::MAX_SHACL_DEGREE + 1,
                shacl_guard::MAX_SHACL_DEGREE
            )),
            "component: {comp}"
        );

        let (ok, err) = abi_shacl(&over);
        assert!(!ok);
        assert_eq!(err["kind"], "ResourceLimit");
        assert_eq!(err["details"]["limit"], "shacl_validation_degree");
        assert_eq!(
            err["details"]["observed"],
            json!(shacl_guard::MAX_SHACL_DEGREE + 1)
        );

        let err = sql_shacl(&over).expect_err("over-cap degree must refuse");
        let msg = err.to_string();
        assert!(msg.contains("shacl_validation_degree"), "message: {msg}");
    }

    #[test]
    fn over_cap_depth_refuses_typed_at_all_three_sites() {
        // THE 17 CONTROL: one edge past the depth cap is a typed wall at every
        // site, never a validation.
        let over = node_chain(shacl_guard::MAX_SHACL_VALIDATION_DEPTH + 1);
        let state = empty_state();
        let err = admit(&state, &over).expect_err("depth-17 control must refuse");
        let comp = limit_component(&err).expect("single typed violation");
        assert!(comp.contains("shacl_validation_depth"), "component: {comp}");

        let (ok, err) = abi_shacl(&over);
        assert!(!ok);
        assert_eq!(err["kind"], "ResourceLimit");
        assert_eq!(err["details"]["limit"], "shacl_validation_depth");
        assert_eq!(
            err["details"]["observed"],
            json!(shacl_guard::MAX_SHACL_VALIDATION_DEPTH + 1)
        );

        let err = sql_shacl(&over).expect_err("depth-17 control must refuse");
        let msg = err.to_string();
        assert!(
            msg.contains("SHACL nesting depth exceeded: observed 17, max 16"),
            "message: {msg}"
        );
    }

    #[test]
    fn quads_arm_is_typed_and_bytes_gate_dense_turtle_fail_closed() {
        // Typed-arm witness: the Quads variant carries its own limit name and
        // cap (defense-in-depth backstop).
        let q = ShaclLimitExceeded::Quads {
            observed: shacl_guard::MAX_SHACL_QUADS + 1,
        };
        assert_eq!(q.limit_name(), "shacl_validation_quads");
        assert_eq!(q.cap(), shacl_guard::MAX_SHACL_QUADS);
        assert!(q.to_string().contains("quads"));

        // Ordering witness: the densest legal Turtle (~19 bytes/quad: the
        // minimal `ex:a ex:b ex:c .` pattern) cannot reach the quads cap under
        // the byte cap — a 16,385-quad dense graph is ~300 KB, so the O(1)
        // byte check MUST fire first (fail-closed ordering: bytes -> quads).
        let mut dense = String::from(PREFIX);
        for i in 0..(shacl_guard::MAX_SHACL_QUADS + 1) {
            dense.push_str(&format!("ex:a{i} ex:b ex:c .\n"));
        }
        assert!(dense.len() > shacl_guard::MAX_SHACL_SHAPES_BYTES);
        let over = shacl_guard::check_shape_limits(&dense)
            .expect_err("dense over-quads Turtle must refuse");
        assert!(
            matches!(over, ShaclLimitExceeded::Bytes { .. }),
            "byte cap must gate dense Turtle before the quads arm, got {over}"
        );
    }

    // ---------------------------------------------------------------- guard-removal flip (anti-vacuity)

    #[test]
    fn guard_removal_flip_raw_engine_admits_over_cap_inputs() {
        // The SAME over-cap inputs that every guarded site just refused are
        // ADMITTED by the raw purrdf engine — the typed refusals are
        // attributable to the guard alone, not to the engine (anti-vacuity).
        let over_bytes = over_cap_blob();
        let data = purrdf::parse_dataset(
            "@prefix ex: <http://example.org/> .\nex:x a ex:T ; ex:p0 \"v\" .\n".as_bytes(),
            "text/turtle",
            None,
        )
        .expect("data parses");

        for (name, shapes) in [
            ("over-cap bytes", over_bytes),
            (
                "over-cap degree",
                degree_star(shacl_guard::MAX_SHACL_DEGREE + 1),
            ),
            (
                "over-cap depth (17 control)",
                node_chain(shacl_guard::MAX_SHACL_VALIDATION_DEPTH + 1),
            ),
        ] {
            // The flip: the guard refuses the exact input the engine accepts.
            assert!(
                shacl_guard::check_shape_limits(&shapes).is_err(),
                "{name}: guard must refuse this input"
            );
            let parsed = parse_shapes(&shapes, None).expect("raw engine parses the shapes");
            // Disjunct 1: the raw engine admits the over-cap input. Disjunct 2: it refuses with its
            // own typed physical stack/depth limit (stack-dependent, can fire before the guard's
            // logical cap would). Any other refusal is a defect.
            match validate_dataset(&data, &parsed) {
                Ok(report) => {
                    std::hint::black_box(report.conforms);
                }
                Err(purrdf::shapes::ShapesError::Processor(p)) => {
                    assert!(
                        matches!(
                            p,
                            purrdf::shapes::ProcessorFailure::ValidationStackMargin { .. }
                                | purrdf::shapes::ProcessorFailure::ValidationDepth { .. }
                        ),
                        "{name}: raw engine may refuse only with a typed validation stack/depth limit, got {p:?}"
                    );
                    assert_eq!(
                        graphlaw::dialect::Refusal::from_processor_failure(&p).kind,
                        graphlaw::dialect::RefusalKind::ResourceLimit,
                        "{name}: raw-engine refusal must map to ResourceLimit"
                    );
                }
                Err(e) => panic!("{name}: raw engine refused with a non-resource error: {e:?}"),
            }
        }
    }

    // ---------------------------------------------------------------- standing controls

    #[test]
    fn cyclic_shapes_stay_cheap_and_admitted() {
        // A pure sh:node cycle must NOT trip depth/degree/budget refusals: the
        // bounded DFS proves boundedness within the expansion budget (budget
        // exhaustion would BE a refusal, so an admit IS the cheapness witness).
        let shapes = cyclic_shapes();
        let state = empty_state();
        admit(&state, &shapes)
            .expect("cyclic shapes must admit (boundedness proven within budget)");
        let (ok, err) = abi_shacl(&shapes);
        assert!(ok, "cyclic shapes must admit at the ABI boundary: {err:?}");
    }
}

mod depth_guard {
    //! Courts for the bounded SHACL shape-nesting guard
    //! ([`graphlaw::shacl_guard`], restored `MAX_SHACL_VALIDATION_DEPTH`).
    //!
    //! Positive control: a shapes graph nesting shapes *deeper* than
    //! [`graphlaw::shacl_guard::MAX_SHACL_VALIDATION_DEPTH`] must surface as a
    //! typed `ResourceLimit` refusal naming the cap — never as a stack overflow
    //! (SIGABRT), and never as a successful validation. Negative control: a
    //! legitimate shallow shapes graph must still validate (the guard must not
    //! over-refuse). Real shapes graphs, real `LawState::transition` calls, real
    //! subprocess isolation — no mocks.

    use super::{PREFIX, admit, empty_state};
    use graphlaw::law::LawError;

    /// `n` shapes linked by `sh:node` (an acyclic chain: s0 -> s1 -> ... -> s(n-1)).
    fn node_chain(n: usize) -> String {
        let mut ttl = String::from(PREFIX);
        for i in 0..n {
            ttl.push_str(&format!(
                "ex:s{i} a sh:NodeShape ; sh:targetNode ex:x ; sh:property [ sh:path ex:p ] ; sh:node ex:s{} .\n",
                i + 1
            ));
        }
        ttl.push_str(&format!("ex:s{n} a sh:NodeShape .\n"));
        ttl
    }

    /// `n` shapes nested via `sh:property` chains (blank-node property shapes
    /// each carrying the next node shape via `sh:node`), `n` levels deep.
    fn property_chain(n: usize) -> String {
        // ex:s0 sh:property [ sh:path ; sh:node [ sh:path ; sh:node [ ... ] ] ]
        let mut ttl = String::from(PREFIX);
        ttl.push_str("ex:s0 a sh:NodeShape ; sh:targetNode ex:x ; sh:property [\n");
        for i in 1..n {
            ttl.push_str(&format!("  sh:path ex:p{i} ; sh:node [\n"));
        }
        ttl.push_str("  sh:path ex:ptop\n");
        for _ in 1..n {
            ttl.push_str("] ");
        }
        ttl.push_str("] .\n");
        ttl
    }

    fn depth_guard_refused(err: &LawError) -> bool {
        // The guard surfaces as a non-conforms SHACL violation naming the
        // exceeded cap: `component` is the typed limit name, `message` carries the
        // prose (consumer-facing contract: downstream reporters render
        // "SHACL validation failed ... constraint violated ... maximum safe
        // validation depth ...").
        match err {
            LawError::NotAdmitted {
                violations,
                results,
            } => {
                *violations == 1
                    && results.len() == 1
                    && results[0].component.contains("shacl_validation_depth")
                    && results[0].message.contains("maximum safe validation depth")
            }
            _ => false,
        }
    }

    #[test]
    fn depth_guard_refuses_deep_node_chain_with_typed_error() {
        // 200-link chain: well past the purrdf overflow threshold (~500) is not
        // needed to prove the guard — crossing the cap alone must refuse, and
        // 200 > 64 exercises the same code path without building a 1000-shape
        // graph. Deep past the cap, shallow under the panic threshold.
        let shapes = node_chain(graphlaw::shacl_guard::MAX_SHACL_VALIDATION_DEPTH + 100);
        let state = empty_state();
        let err = admit(&state, &shapes).expect_err("deep chain must be refused");
        assert!(
            depth_guard_refused(&err),
            "expected typed ResourceLimit refusal naming shacl_validation_depth, got: {err:?}"
        );
    }

    #[test]
    fn depth_guard_refuses_deep_property_chain_with_typed_error() {
        // cap + 24 = 40 nesting levels: past the guard cap, but under purrdf's
        // 128-level Turtle parser nesting limit — the refusal must come from the
        // depth guard, not the parser (the parser's own EngineRejected bound is
        // a separate, documented backstop).
        let shapes = property_chain(graphlaw::shacl_guard::MAX_SHACL_VALIDATION_DEPTH + 24);
        let state = empty_state();
        let err = admit(&state, &shapes).expect_err("deep property chain must be refused");
        assert!(
            depth_guard_refused(&err),
            "expected typed ResourceLimit refusal naming shacl_validation_depth, got: {err}"
        );
    }

    #[test]
    fn shallow_shacl_still_admits_guard_does_not_over_refuse() {
        // Negative control: a legitimate, shallow shapes graph must validate.
        let shapes = concat!(
            "@prefix sh: <http://www.w3.org/ns/shacl#> .\n",
            "@prefix ex: <http://example.org/> .\n",
            "ex:PersonShape a sh:NodeShape ; sh:targetClass ex:Person ;\n",
            "  sh:property [ sh:path ex:name ; sh:minCount 1 ] .\n",
        );
        let state = empty_state();
        admit(&state, shapes).expect("shallow shapes must admit");
    }

    #[test]
    fn chain_just_under_the_cap_still_admits() {
        // Chain of exactly the cap length must pass; cap + 1 must refuse.
        let under = node_chain(graphlaw::shacl_guard::MAX_SHACL_VALIDATION_DEPTH);
        let state = empty_state();
        admit(&state, &under).expect("chain at the cap must admit");

        let over = node_chain(graphlaw::shacl_guard::MAX_SHACL_VALIDATION_DEPTH + 1);
        let err = admit(&state, &over).expect_err("chain past the cap must refuse");
        assert!(depth_guard_refused(&err));
    }

    #[test]
    fn guard_is_safe_on_a_small_stack_thread() {
        // The guard's own recursion is bounded at cap + 2 frames; prove it on a
        // 1 MiB stack against a graph deep past the cap.
        // 1_024 links stays under MAX_SHACL_SHAPES_BYTES (~118 KiB), so the
        // byte cap cannot fire before the depth cap here (P07 unblock: the
        // chain was 4_096 links ≈ 463 KiB, which the new measured byte cap
        // refuses first — disclosed in the P07-shacl lane receipt).
        let shapes = node_chain(1_024);
        let handle = std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(move || {
                let state = empty_state();
                let err = admit(&state, &shapes).expect_err("deep chain must be refused");
                assert!(depth_guard_refused(&err));
            })
            .expect("spawn");
        handle.join().expect("guard must not overflow the stack");
    }

    #[test]
    fn cyclic_shapes_are_not_refused() {
        // purrdf tolerates shape revisits, so a pure cycle must NOT trip the
        // depth guard (only unbounded acyclic nesting is dangerous).
        let shapes = concat!(
            "@prefix sh: <http://www.w3.org/ns/shacl#> .\n",
            "@prefix ex: <http://example.org/> .\n",
            "ex:a a sh:NodeShape ; sh:node ex:b .\n",
            "ex:b a sh:NodeShape ; sh:node ex:a .\n",
            "ex:c a sh:NodeShape ; sh:targetNode ex:x ; sh:property [ sh:path ex:p ] .\n",
        );
        let state = empty_state();
        admit(&state, shapes).expect("cyclic shapes must not trip the depth guard");
    }
}

mod guard_budget {
    //! Court: expansion-budget exhaustion is its own typed limit
    //! (`shacl_validation_expansion_budget`), never a fabricated `Depth`, and the
    //! legacy `check_shape_depth` entry point cannot bypass the physical caps.
    //!
    //! Anti-vacuity: the budget graph has true depth 9 (< MAX), so a guard that
    //! reports `Depth` (the old fabrication) or admits fails this court; a
    //! `check_shape_depth` that is depth-only admits the oversize graph and fails.

    use super::{PREFIX, empty_state};
    use graphlaw::law::{LawError, Step};
    use graphlaw::shacl_guard::{self, ShaclLimitExceeded};

    /// Layered DAG: `layers` layers of `width` shapes, every shape linking to
    /// every shape of the next layer. Depth = layers-1 edges (<= MAX), paths =
    /// width^(layers-1) (>> expansion budget).
    fn layered_dag(layers: usize, width: usize) -> String {
        let mut ttl = String::from(PREFIX);
        for l in 0..layers - 1 {
            for j in 0..width {
                for k in 0..width {
                    ttl.push_str(&format!(
                        "ex:l{l}n{j} a sh:NodeShape ; sh:node ex:l{}n{k} .\n",
                        l + 1
                    ));
                }
            }
        }
        ttl
    }

    #[test]
    fn budget_exhaustion_is_typed_expansion_budget_not_depth() {
        let ttl = layered_dag(10, 4);
        assert!(ttl.len() < shacl_guard::MAX_SHACL_SHAPES_BYTES);
        let err = shacl_guard::check_shape_limits(&ttl).expect_err("budget must refuse");
        assert!(
            matches!(err, ShaclLimitExceeded::ExpansionBudget { .. }),
            "expected ExpansionBudget, got {err:?}"
        );
        assert_eq!(err.limit_name(), "shacl_validation_expansion_budget");
        assert_eq!(err.cap(), shacl_guard::EXPANSION_BUDGET as usize);
    }

    #[test]
    fn budget_exhaustion_renders_through_law_with_typed_component() {
        let ttl = layered_dag(10, 4);
        let state = empty_state();
        match state.transition(&Step::AdmitShacl { shapes_ttl: &ttl }) {
            Err(LawError::NotAdmitted { results, .. }) => {
                assert_eq!(results[0].component, "shacl_validation_expansion_budget");
            }
            other => panic!("expected NotAdmitted, got {:?}", other.map(|_| ())),
        }
    }

    #[test]
    fn shallow_layered_dag_under_budget_is_admitted() {
        // 4 layers x width 3 = 27 paths: well inside the budget.
        let ttl = layered_dag(4, 3);
        assert_eq!(shacl_guard::check_shape_limits(&ttl), Ok(()));
        let state = empty_state();
        let (_child, receipt) = state
            .transition(&Step::AdmitShacl { shapes_ttl: &ttl })
            .expect("shallow layered DAG must be admitted through LawState");
        assert_eq!(receipt.step, "admit:shacl");
    }

    #[test]
    fn check_shape_depth_cannot_bypass_byte_cap() {
        let big = format!(
            "{PREFIX}# {}\n",
            "x".repeat(shacl_guard::MAX_SHACL_SHAPES_BYTES)
        );
        let err = shacl_guard::check_shape_depth(&big).expect_err("byte cap must apply");
        assert!(matches!(err, ShaclLimitExceeded::Bytes { .. }), "{err:?}");
    }

    #[test]
    fn check_shape_depth_cannot_bypass_degree_cap() {
        let mut ttl = String::from(PREFIX);
        ttl.push_str("ex:root a sh:NodeShape");
        for i in 0..=shacl_guard::MAX_SHACL_DEGREE {
            ttl.push_str(&format!(" ; sh:node ex:c{i}"));
        }
        ttl.push_str(" .\n");
        let err = shacl_guard::check_shape_depth(&ttl).expect_err("degree cap must apply");
        assert!(matches!(err, ShaclLimitExceeded::Degree { .. }), "{err:?}");
    }
}

mod guard_parse_parity {
    //! Court: the guard parses with the engine's own parser, so a parse failure
    //! is never admitted and cannot hide cap violations.

    use super::{PREFIX, empty_state};
    use graphlaw::law::{LawError, Step};
    use graphlaw::shacl_guard::{self, ShaclLimitExceeded};

    #[test]
    fn guard_parse_failure_is_not_ok() {
        let bad = format!("{PREFIX}ex:a sh:node ex:b . this is not turtle");
        let err = shacl_guard::check_shape_limits(&bad).expect_err("unparseable must not be Ok");
        assert!(err.is_parse_failure(), "got {err:?}");
        assert!(purrdf::shapes::engine::parse_shapes(&bad, None).is_err());
    }

    #[test]
    fn malformed_shapes_are_refused_by_law() {
        let bad = format!("{PREFIX}ex:a sh:node ex:b . garbage garbage");
        let state = empty_state();
        let r = state.transition(&Step::AdmitShacl { shapes_ttl: &bad });
        assert!(r.is_err(), "malformed shapes must not be admitted");
        assert!(
            !matches!(r, Err(LawError::NotAdmitted { .. })),
            "must be the engine parse refusal"
        );
    }

    #[test]
    fn guard_and_engine_agree_on_parse_verdict() {
        let cases = [
            format!("{PREFIX}ex:a a sh:NodeShape ."),
            format!("{PREFIX}ex:a sh:node <rel> ."),
            "ex:a sh:node ex:b .".to_string(),
            format!("{PREFIX}ex:a sh:node"),
            "@base <http://e/> . <a> <http://www.w3.org/ns/shacl#node> <b> .".to_string(),
        ];
        for c in &cases {
            let guard_ok = shacl_guard::parse_shapes_for_guard(c, None).is_ok();
            let engine_parse_ok = !matches!(
                purrdf::shapes::engine::parse_shapes(c, None),
                Err(purrdf::shapes::ShapesError::Text(_))
                    | Err(purrdf::shapes::ShapesError::Invalid(_))
            );
            assert_eq!(guard_ok, engine_parse_ok, "parse differential on {c:?}");
        }
    }

    #[test]
    fn cap_violation_still_refused_when_parseable() {
        let mut ttl = String::from(PREFIX);
        for k in 0..(shacl_guard::MAX_SHACL_DEGREE + 1) {
            ttl.push_str(&format!("ex:root sh:node ex:c{k} .\n"));
        }
        let err = shacl_guard::check_shape_limits(&ttl).expect_err("degree");
        assert!(matches!(err, ShaclLimitExceeded::Degree { .. }), "{err:?}");
    }
}

mod guard_refusal_shape {
    //! SHACL guard refusals: `component` is the typed limit name, `message` the prose.

    use graphlaw::dialect::Dialect;
    use graphlaw::law::{LawError, LawState, Step};

    #[test]
    fn bytes_guard_puts_limit_name_in_component_and_prose_in_message() {
        let state = LawState::parse(
            b"@prefix : <https://e/> .\n:a :p :b .\n",
            Dialect::Turtle,
            None,
        )
        .expect("parses");
        let pad = "#".repeat(graphlaw::shacl_guard::MAX_SHACL_SHAPES_BYTES + 1);
        let shapes = format!("@prefix sh: <http://www.w3.org/ns/shacl#> .\n{pad}\n");
        match state.transition(&Step::AdmitShacl {
            shapes_ttl: &shapes,
        }) {
            Err(LawError::NotAdmitted {
                violations,
                results,
            }) => {
                assert_eq!(violations, 1);
                assert_eq!(results.len(), 1);
                assert_eq!(results[0].component, "shacl_validation_bytes");
                assert!(!results[0].message.is_empty());
                assert!(results[0].message.contains("shacl_validation_bytes"));
            }
            other => panic!("expected guard refusal, got {other:?}"),
        }
    }
}
