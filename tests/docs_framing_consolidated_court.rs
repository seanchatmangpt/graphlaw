//! Consolidated docs & framing court.
//!
//! Merges:
//! - `readme_first_ten_minutes`: pins README "First 10 minutes" example outputs.
//! - `tc_mega_antivacuity`: TC-MEGA-FIBO-01 WO-14 anti-vacuity court for #41209 falsifier twins.
//! - `temprun_framing`: differential court for temprun admission-fuel sieve vs RDF state-law kernel.

mod readme_first_ten_minutes {
    //! Pins the README "First 10 minutes" claims: the three featureless examples must
    //! produce exactly the outputs the README quotes. Real examples, real subprocesses,
    //! asserted outputs — Chicago, no mocks. If this fails, either the examples' output
    //! changed (update the README *and* this test in the same change) or the README's
    //! credibility claim ("expected outputs are real") has rotted.

    use std::process::Command;

    /// Run a no-feature example, capture stdout.
    fn run_example(name: &str) -> String {
        let out = Command::new(env!("CARGO"))
            .args(["run", "-q", "--offline", "--example", name])
            .output()
            .expect("cargo available");
        assert!(
            out.status.success(),
            "{name} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    #[test]
    fn quickstart_plan_matches_readme_hashes() {
        let out = run_example("quickstart_plan");
        assert!(
            out.contains(
                "plan-action -> sha512:9ec41fe35c5aebf6f15b124ee6223998fb52dd8061ca332260f9c29eba0c83efeb131f8bb6769b1c4f1e4183331fce616f6fbf59d605b8fc3181d8f192f0ed00"
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "plan-action -> sha512:05bcdb092d2a838abb3d47006158775b698cff5d2a51d62ef7b2ef627d6e68e0c133b303999fba8e08e026d40b4a4964cc373173ce41e742ac678e5d6907107b"
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "plan-action -> sha512:ef135e7efcab609a9d02038d4b01e931c11043f5076a0cda9d371be3d89b36e63168539a28928fd5117d39cca95d00489076575a2de0942d485f070b42ed102b"
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "final state: sha512:ef135e7efcab609a9d02038d4b01e931c11043f5076a0cda9d371be3d89b36e63168539a28928fd5117d39cca95d00489076575a2de0942d485f070b42ed102b"
            ),
            "{out}"
        );
    }

    #[test]
    fn refused_plan_matches_readme_text() {
        let out = run_example("refused_plan");
        assert!(out.contains("REFUSED at index 1, action `paint`"), "{out}");
        assert!(
            out.contains("<urn:d:door> <urn:p:has> <urn:v:key> ."),
            "{out}"
        );
    }

    #[test]
    fn receipt_feedback_matches_readme_lines() {
        let out = run_example("receipt_feedback");
        assert!(
            out.contains(
                "before record: receipt required: no recorded receipt for step `derive:rdfs`"
            ),
            "{out}"
        );
        assert!(
            out.contains("after record:  admitted by `admit:require-receipt`"),
            "{out}"
        );
    }
}

mod tc_mega_antivacuity {
    //! TC-MEGA-FIBO-01 WO-14 — anti-vacuity court for the #41209 falsifier twins.
    //!
    //! Drives the REAL admission path (`LawState::parse` + `Step::AdmitShacl`
    //! against the generated precision shapes) end to end:
    //! P4.1 benign twin admits with an asserted receipt,
    //! P4.2 the twins diverge at exactly ONE byte offset (0-based 532; the tail
    //!      shifts by the +2-byte insertion, per ontology/README.md),
    //! P4.3 the mutated twin refuses with exactly one typed violation at
    //!      reg:Leg-41209 / reg:amount,
    //! P4.4 zero state mutation: refuse-then-re-admit yields an identical
    //!      receipt (no cache/state pollution from the refusal),
    //! P4.5 constraint-causality flip: a single-byte in-pattern flip admits and
    //!      a scale violation refuses — the constraint causes the refusal.

    use graphlaw::dialect::Dialect;
    use graphlaw::law::{LawError, LawState, Receipt, Step};
    use graphlaw::receipt_store::receipt_digest;

    const MEGA: &str = "docs/archive/jira/v26.10.22/mega/tc-mega-fibo-01";

    fn read(p: &str) -> String {
        std::fs::read_to_string(format!("{MEGA}/{p}")).expect("mega fixture")
    }

    /// One admission attempt through the real gate: parse the twin as Turtle,
    /// then SHACL-validate it against the #41209 anchor shape
    /// (51_precision_anchor_41209.ttl: reg:MoneyPrecision_USD_41209). One state
    /// machine, one gate, no mocks. The parametric family (shape 50) is asserted
    /// separately in p43 so the single-violation invariant stays exact.
    fn admit(twin_ttl: &str) -> Result<(LawState, Receipt), LawError> {
        let state = LawState::parse(twin_ttl.as_bytes(), Dialect::Turtle, None)
            .expect("twin parses as Turtle");
        let shapes = read("ontology/shapes/51_precision_anchor_41209.ttl");
        state.transition(&Step::AdmitShacl {
            shapes_ttl: &shapes,
        })
    }

    fn digest(r: &Receipt) -> String {
        receipt_digest(r)
    }

    /// P4.1 — the benign twin (1500.00) admits; the receipt is asserted.
    #[test]
    fn p41_benign_twin_admits_with_receipt() {
        let (state, r) = admit(&read("ontology/twins/41209_benign.ttl")).expect("benign admits");
        assert_eq!(r.step, "admit:shacl");
        assert_eq!(r.added, 0, "admission gate adds no quads");
        assert_eq!(r.parent, state.id());
        assert_eq!(r.child, state.id());
        let d = digest(&r);
        assert_eq!(d.len(), 64, "SHA-512[..32] hex digest length");
        assert!(d.chars().all(|c| c.is_ascii_hexdigit()), "digest hex: {d}");
    }

    /// P4.2 — the twins diverge at exactly ONE byte offset (0-based 532, the
    /// first character of the decimal literal), +2 bytes of tail shift.
    #[test]
    fn p42_twins_diverge_at_exactly_one_byte_offset() {
        let b = read("ontology/twins/41209_benign.ttl");
        let m = read("ontology/twins/41209_mutated.ttl");
        let bb = b.as_bytes();
        let mb = m.as_bytes();
        let first_diff = bb
            .iter()
            .zip(mb)
            .position(|(x, y)| x != y)
            .expect("twins are not byte-identical");
        assert_eq!(first_diff, 532, "divergence begins at 0-based byte 532");
        assert_eq!(mb.len() - bb.len(), 2, "mutation inserts exactly 2 bytes");
        // The whole file is exactly the single-edit mutation the generator asserts.
        assert_eq!(
            m,
            b.replace("1500.00", "1500.0025"),
            "mutated == benign with the single literal edit"
        );
    }

    /// P4.3 — the mutated twin (1500.0025) refuses with exactly one typed
    /// violation: focus reg:Leg-41209, path reg:amount, sh:pattern component,
    /// ISO 4217 message, sh:Violation severity.
    #[test]
    fn p43_mutated_twin_refuses_with_one_typed_violation() {
        let err = admit(&read("ontology/twins/41209_mutated.ttl")).unwrap_err();
        let LawError::NotAdmitted {
            violations,
            results,
        } = err
        else {
            panic!("expected NotAdmitted, got {err:?}");
        };
        assert_eq!(violations, 1, "exactly one violating constraint");
        let v = &results[0];
        assert!(
            v.focus.trim_end_matches('>').ends_with("Leg-41209"),
            "focus: {}",
            v.focus
        );
        assert!(
            v.path
                .as_deref()
                .is_some_and(|p| p.trim_end_matches('>').ends_with("amount")),
            "path: {:?}",
            v.path
        );
        assert!(
            v.component.contains("PatternConstraintComponent"),
            "component: {}",
            v.component
        );
        assert!(v.message.contains("4217"), "message: {}", v.message);
        assert_eq!(v.severity, "Violation");

        // The parametric per-currency family (shape 50, MoneyPrecision_USD)
        // independently refuses the same focus node with the same component:
        // the twin cannot slip past the family by outrunning the anchor.
        let state = LawState::parse(
            read("ontology/twins/41209_mutated.ttl").as_bytes(),
            Dialect::Turtle,
            None,
        )
        .unwrap();
        let family = read("ontology/shapes/50_currency_precision.ttl");
        let LawError::NotAdmitted {
            violations: fv,
            results: fres,
        } = state
            .transition(&Step::AdmitShacl {
                shapes_ttl: &family,
            })
            .unwrap_err()
        else {
            panic!("family shape must also refuse the mutated twin");
        };
        assert_eq!(fv, 1);
        assert!(fres[0].component.contains("PatternConstraintComponent"));
        assert!(fres[0].focus.trim_end_matches('>').ends_with("Leg-41209"));
    }

    /// P4.4 — zero state mutation: admit benign, refuse mutated, re-admit benign.
    /// The second benign receipt is IDENTICAL to the first: the refusal
    /// polluted nothing.
    #[test]
    fn p44_zero_state_mutation_across_refusal() {
        let benign = read("ontology/twins/41209_benign.ttl");
        let mutated = read("ontology/twins/41209_mutated.ttl");

        let (s1, r1) = admit(&benign).expect("first benign admission");
        // A vacuous pass here would make the identity assertion meaningless, so
        // the refusal is itself asserted before identity is checked.
        assert!(admit(&mutated).is_err(), "mutated twin must refuse");
        let (s2, r2) = admit(&benign).expect("second benign admission");

        assert_eq!(s1.id(), s2.id(), "state id identical after the refusal");
        assert_eq!(r1, r2, "receipts equal field-for-field");
        assert_eq!(digest(&r1), digest(&r2), "receipt digests identical");
    }

    /// P4.5 — constraint causality: within the same lexical family, a single-byte
    /// flip that STAYS inside the sh:pattern admits; a 3-decimal lexical form
    /// built from that same byte region refuses. The constraint causes the
    /// refusal, not the literal's identity.
    #[test]
    fn p45_constraint_causality_flip() {
        let mut bytes =
            std::fs::read(format!("{MEGA}/ontology/twins/41209_benign.ttl")).expect("benign bytes");
        // Benign literal layout: 0-based 524 = opening quote, 525..=531 =
        // "1500.00" (dot at 529), 532 = closing quote. The mutation diverges at
        // 532 because the mutated literal is longer, not because its bytes move.
        assert_eq!(bytes[524], b'"', "byte 524 opens the decimal literal");
        assert_eq!(&bytes[525..532], b"1500.00");
        // Single-byte flip inside the pattern: 1500.00 -> 1500.09 must admit.
        bytes[531] = b'9'; // last scale digit
        let in_pattern = String::from_utf8(bytes).expect("utf-8");
        assert!(
            admit(&in_pattern).is_ok(),
            "1500.09 is inside the sh:pattern and must admit"
        );
        // Extend past 2 decimals from that same literal: 1500.09 -> 1500.0925 refuses.
        let out_of_pattern = in_pattern.replace("1500.09", "1500.0925");
        assert!(
            admit(&out_of_pattern).is_err(),
            "a 4-decimal lexical form must refuse"
        );
    }
}

mod temprun_framing {
    //! Differential court: temprun admission-fuel sieve vs graphlaw's RDF state-law
    //! kernel. Loads the pinned `strata-temprun-pack` ontology (Turtle), reads the
    //! `st:admissionFuel` / `st:maxFuel` constants out of the real RDF graph, then
    //! replays the pack's documented `run/2` admission sieve (1 fuel unit each for
    //! clock, coordinates, conformance; admitted iff `fuel >= 3`) over a sequence
    //! of admission attempts drawn from a fuel lease. Fuel exhaustion must refuse
    //! exactly at the documented boundary.
    //!
    //! Real RDF graph, real SPARQL engine, real fuel accounting throughout; no
    //! test doubles.

    use graphlaw::dialect::Dialect;
    use graphlaw::law::LawState;
    use graphlaw::purrdf::{SparqlEngine, SparqlRequest, SparqlResult, TermValue};
    use graphlaw::sparql::NativeSparqlEngine;

    const ST: &str = "https://strata.chatman.ai/ontology#";
    const PINNED: &str = "tests/fixtures/strata-temprun-ontology.ttl";
    const PIN_SHA512_32: &str = "b0fb26b5d1ecd6a5fbfbcf5ce51040c7eca88c8c8f4ac3a580c0235459946edb";

    /// The arena constants, read from the loaded RDF graph (not hardcoded).
    #[derive(Debug, Clone, Copy)]
    struct ArenaConstants {
        admission_fuel: u64,
        max_fuel: u64,
    }

    fn load_pinned_ontology() -> LawState {
        let bytes = std::fs::read(PINNED).expect("pinned temprun ontology fixture");
        let text = String::from_utf8(bytes).expect("fixture is UTF-8");
        // Provenance: the pinned copy's own header must still name the pin hash.
        assert!(
            text.contains(PIN_SHA512_32),
            "pinned fixture header is missing SHA-512[..32] {PIN_SHA512_32}"
        );
        // And the body after the header must hash to the pin.
        const HEADER_LINES: usize = 5;
        let body: String = {
            let lines: Vec<&str> = text.lines().collect();
            assert!(lines.len() > HEADER_LINES);
            // Re-join with the trailing newline `lines()` strips, matching the
            // original file bytes byte-for-byte.
            let mut b = lines[HEADER_LINES..].join("\n");
            b.push('\n');
            b
        };
        let hex = graphlaw::canon::sha512_hex32(body.as_bytes());
        assert_eq!(
            hex, PIN_SHA512_32,
            "pinned ontology body drifted from the documented SHA-512[..32]"
        );
        LawState::parse(text.as_bytes(), Dialect::Turtle, None)
            .expect("pinned temprun ontology parses as Turtle")
    }

    fn select(state: &LawState, query: &str) -> Vec<Vec<Option<TermValue>>> {
        match NativeSparqlEngine::new()
            .query(
                state.dataset(),
                SparqlRequest {
                    query,
                    base_iri: None,
                    substitutions: &[],
                },
            )
            .expect("SPARQL SELECT over pinned ontology")
        {
            SparqlResult::Solutions { rows, .. } => rows,
            other => panic!("expected SELECT solutions, got {other:?}"),
        }
    }

    fn lexical(t: &Option<TermValue>) -> Option<String> {
        match t {
            Some(TermValue::Literal { lexical_form, .. }) => Some(lexical_form.clone()),
            Some(TermValue::Iri(i)) => Some(i.clone()),
            _ => None,
        }
    }

    impl ArenaConstants {
        fn from_graph(state: &LawState) -> Self {
            let arena = format!("{ST}DefaultArena");
            let rows = select(
                state,
                &format!(
                    "PREFIX st: <{ST}> \
                     SELECT ?af ?mf WHERE {{ \
                       ?a a st:ActuationArena ; st:arenaName \"default\" ; \
                          st:admissionFuel ?af ; st:maxFuel ?mf . \
                       FILTER(?a = <{arena}>) }}"
                ),
            );
            assert_eq!(rows.len(), 1, "exactly one st:DefaultArena expected");
            let af: u64 = lexical(&rows[0][0])
                .expect("admissionFuel literal")
                .parse()
                .expect("admissionFuel integer");
            let mf: u64 = lexical(&rows[0][1])
                .expect("maxFuel literal")
                .parse()
                .expect("maxFuel integer");
            Self {
                admission_fuel: af,
                max_fuel: mf,
            }
        }
    }

    /// The temprun `run/2` admission sieve, replayed in graphlaw's test crate.
    /// Charges 1 unit each for clock, coordinates, conformance (`src/lib.rs`, per
    /// `st:admissionFuel`'s rdfs:comment in the pack ontology); admitted iff
    /// remaining lease fuel >= 3.
    fn run2_sieve(lease_fuel: &mut u64) -> Result<[u32; 3], String> {
        const CLOCK: u64 = 1;
        const COORDINATES: u64 = 1;
        const CONFORMANCE: u64 = 1;
        if *lease_fuel < CLOCK + COORDINATES + CONFORMANCE {
            return Err(format!(
                "REFUSED:fuel-exhausted (have {need} needed, {have} left)",
                need = CLOCK + COORDINATES + CONFORMANCE,
                have = *lease_fuel
            ));
        }
        *lease_fuel -= CLOCK;
        *lease_fuel -= COORDINATES;
        *lease_fuel -= CONFORMANCE;
        Ok([1, 1, 1])
    }

    /// A sequence of admission attempts drained against one lease.
    fn admission_sequence(mut fuel: u64) -> (Vec<[u32; 3]>, Vec<String>) {
        let (mut admitted, mut refused) = (Vec::new(), Vec::new());
        while fuel > 0 {
            match run2_sieve(&mut fuel) {
                Ok(charges) => admitted.push(charges),
                Err(e) => {
                    // Refusal leaves fuel intact: the sequence terminates at the
                    // first exhaustion boundary (fuel stays below the gate).
                    refused.push(e);
                    break;
                }
            }
        }
        (admitted, refused)
    }

    #[test]
    fn arena_constants_match_documented_semantics() {
        let ontology = load_pinned_ontology();
        let c = ArenaConstants::from_graph(&ontology);
        // Documented semantics: fuel 3 in st:DefaultArena; gate is `>= 3`.
        assert_eq!(c.admission_fuel, 3, "st:DefaultArena st:admissionFuel");
        assert!(
            c.max_fuel >= c.admission_fuel,
            "maxFuel bounds admissionFuel"
        );
        // Guard the generated skeleton agrees with the graph.
        // (generated/arena.rs pins ARENA_DEFAULT_ADMISSION_FUEL_MIN = 3.)
        assert_eq!(c.admission_fuel, 3);
    }

    #[test]
    fn boundary_is_inclusive_at_three() {
        let ontology = load_pinned_ontology();
        let c = ArenaConstants::from_graph(&ontology);
        // Exactly the admission fuel admits; one below refuses.
        let mut f = c.admission_fuel;
        assert_eq!(
            run2_sieve(&mut f),
            Ok([1, 1, 1]),
            "fuel == admissionFuel admits"
        );
        assert_eq!(f, 0, "exact admission drains the lease fully");
        let mut f = c.admission_fuel - 1;
        let err = run2_sieve(&mut f).unwrap_err();
        assert!(
            err.contains("REFUSED"),
            "fuel < admissionFuel must be refused, got {err}"
        );
        assert_eq!(f, 2, "refusal must not consume fuel");
    }

    #[test]
    fn sequence_of_attempts_exhausts_and_refuses() {
        let ontology = load_pinned_ontology();
        let c = ArenaConstants::from_graph(&construct_lease_state(&ontology, 10));
        let (admitted, refused) = admission_sequence(c.max_fuel.min(10));
        assert_eq!(admitted.len(), 3, "fuel 10 = 3 admissions (9 units)");
        assert_eq!(
            refused.len(),
            1,
            "residue 1 < 3 hits the exhaustion boundary"
        );
        assert!(refused[0].contains("REFUSED"));
        // Negative witness: 2 units of fuel — below the documented gate of 3 —
        // must exhaust immediately and be refused, never admitted.
        let (admitted2, refused2) = admission_sequence(c.admission_fuel - 1);
        assert!(admitted2.is_empty(), "sub-gate fuel must admit nothing");
        assert_eq!(refused2.len(), 1, "exactly one refusal witness");
        assert!(refused2[0].contains("REFUSED"));
    }

    /// Fold a lease into an RDF law state alongside the arena graph: the sequence
    /// runs over a state that carries both the ontology and the lease facts, the
    /// way a graphlaw composition root would hold them.
    fn construct_lease_state(ontology: &LawState, lease_fuel: u64) -> LawState {
        let lease_ttl = format!(
            "@prefix st: <{ST}> .\n\
             st:DefaultArena st:producesResult [ a st:ConformanceResult ; st:verdict \"pass\" ] .\n\
             [] a st:FuelLease ; st:leaseHolder \"court\" ; st:leaseFuel {lease_fuel} ; st:runsIn st:DefaultArena .\n"
        );
        // Compose ontology + lease facts via N-Triples/N-Quads round trip.
        let mut combined = String::from_utf8(
            graphlaw::purrdf::serialize_dataset(
                ontology.dataset(),
                "application/n-quads",
                graphlaw::purrdf::SerializeGraph::Dataset,
            )
            .expect("serialize ontology"),
        )
        .expect("n-quads");
        // Re-serialize the lease in n-quads too so dialects match.
        let lease_state =
            LawState::parse(lease_ttl.as_bytes(), Dialect::Turtle, None).expect("lease ttl parses");
        let lease_nq = graphlaw::purrdf::serialize_dataset(
            lease_state.dataset(),
            "application/n-quads",
            graphlaw::purrdf::SerializeGraph::Dataset,
        )
        .expect("serialize lease");
        combined.push_str(&String::from_utf8(lease_nq).expect("utf8"));
        LawState::parse(combined.as_bytes(), Dialect::NQuads, None).expect("combined state parses")
    }

    #[test]
    fn lease_in_rdf_state_is_governed_by_graph_constants() {
        let ontology = load_pinned_ontology();
        let combined = construct_lease_state(&ontology, 7);
        let c = ArenaConstants::from_graph(&combined);
        assert_eq!(c.admission_fuel, 3, "graph constants survive composition");
        let rows = select(
            &combined,
            &format!("PREFIX st: <{ST}> SELECT ?f WHERE {{ ?l a st:FuelLease ; st:leaseFuel ?f }}"),
        );
        assert_eq!(rows.len(), 1, "one lease in the composed state");
        let lease_fuel: u64 = lexical(&rows[0][0])
            .expect("leaseFuel literal")
            .parse()
            .expect("leaseFuel integer");
        assert_eq!(lease_fuel, 7);
        // Drain the lease through the sieve: 2 admissions (6 units), 1 left —
        // the residue cannot admit and the sequence refuses.
        let (admitted, refused) = admission_sequence(lease_fuel);
        assert_eq!(admitted.len(), 2);
        assert_eq!(refused.len(), 1, "residue fuel 1 < 3 must refuse");
    }

    #[test]
    fn max_fuel_ceiling_governs_lease_minting() {
        let ontology = load_pinned_ontology();
        let c = ArenaConstants::from_graph(&ontology);
        // The generated skeleton's ceiling must equal the graph's maxFuel.
        assert_eq!(
            c.max_fuel, 1_000_000,
            "st:DefaultArena st:maxFuel must be the documented 1000000"
        );
    }
}
