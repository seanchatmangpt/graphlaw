//! Consolidated N3 proof, isolation, limit-census, and quantifier courts.
//!
//! Combines six sibling integration test binaries:
//! - `hypothesis_isolation` (formerly `n3_hypothesis_isolation_court.rs`, feature `abi`)
//! - `limit_census` (formerly `n3_limit_census_court.rs`, feature `abi`)
//! - `proof_lease` (formerly `n3_proof_lease_court.rs`)
//! - `proof_pipeline` (formerly `n3_proof_pipeline_court.rs`)
//! - `quantifier` (formerly `n3_quantifier_court.rs`, feature `abi`)
//! - `transition_isolation` (formerly `n3_transition_isolation_court.rs`)

#[cfg(feature = "abi")]
mod abi_shared {
    use std::collections::BTreeSet;

    use graphlaw::abi::call;
    use graphlaw::n3_engine as n3;
    use serde_json::Value;

    pub(crate) fn run(req: Value) -> Value {
        serde_json::from_slice(&call(req.to_string().as_bytes()))
            .expect("GraphLaw ABI returns JSON")
    }

    pub(crate) fn ok(req: Value) -> Value {
        let out = run(req.clone());
        assert_eq!(out["ok"], true, "request {req} was refused: {out}");
        out
    }

    pub(crate) fn canonical_line(t: &n3::Triple) -> String {
        format!(
            "{} {} {}",
            t.s.canonical_form(),
            t.p.canonical_form(),
            t.o.canonical_form()
        )
    }

    pub(crate) fn canonical_lines(text: &str) -> BTreeSet<String> {
        let doc = n3::parse_n3(text, None).expect("derived text re-parses as N3");
        doc.facts.iter().map(canonical_line).collect()
    }

    pub(crate) fn iri(value: &str) -> String {
        n3::Term::iri(value).canonical_form()
    }
}

#[cfg(feature = "abi")]
mod hypothesis_isolation {
    //! N3 hypothesis quarantine court (WP P15, pillar 3 isolation).
    //!
    //! All rungs hit the real engines (`reason_n3_bounded`, `LawState`,
    //! `PreparedReasoner`, the ABI `call`) — no test doubles, no sleeps.

    use std::collections::BTreeSet;

    use crate::abi_shared::{canonical_line, canonical_lines, iri, ok};
    use graphlaw::law::{LawState, Step, reason_n3_bounded};
    use graphlaw::n3_engine as n3;
    use graphlaw::n3_engine::{PreparedReasoner, ReasonerOptions};
    use graphlaw::tier::validate_n3_rules;
    use serde_json::json;

    const NS: &str = "http://example.org/iso/";
    const LOG_IMPLIES: &str = "http://www.w3.org/2000/10/swap/log#implies";

    fn asserting_pack() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @prefix log: <http://www.w3.org/2000/10/swap/log#> .\n\
             {{ {{\n\
             \x20 :alice :knows :bob .\n\
             \x20 {{ :alice :knows ?x }} => {{ ?x :knownBy :alice }} .\n\
             }} log:conclusion {{\n\
             \x20 :alice :knows :bob .\n\
             \x20 {{ :alice :knows ?x }} => {{ ?x :knownBy :alice }} .\n\
             \x20 :bob :knownBy :alice .\n\
             }} }} => {{ :bob :witnessedBy :alice }} .\n"
        )
    }

    fn contradicting_pack() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @prefix log: <http://www.w3.org/2000/10/swap/log#> .\n\
             {{ {{\n\
             \x20 :alice :knows :carol .\n\
             \x20 {{ :carol :hates ?x }} => {{ ?x :avoidedBy :alice }} .\n\
             }} log:conclusion {{\n\
             \x20 :alice :knows :carol .\n\
             \x20 {{ :carol :hates ?x }} => {{ ?x :avoidedBy :alice }} .\n\
             \x20 :carol :avoidedBy :alice .\n\
             }} }} => {{ :carol :witnessedBy :alice }} .\n"
        )
    }

    fn evaluate_pack() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @prefix log: <http://www.w3.org/2000/10/swap/log#> .\n\
             :bob :refutedBy :mallory .\n\
             {{ {{\n\
             \x20   :alice :knows :bob .\n\
             \x20   {{ :alice :knows ?x }} => {{ ?x :knownBy :alice }} .\n\
             \x20 }} log:conclusion ?f }} => {{ :court :captured ?f }} .\n"
        )
    }

    fn regex_pack() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @prefix string: <http://www.w3.org/2000/10/swap/string#> .\n\
             :ticket :code \"ISO-77\" .\n\
             {{ :ticket :code ?c . ?c string:matches \"^ISO-[0-9]+$\" }} => {{ :ticket :validatedBy :regexArm }} .\n"
        )
    }

    fn prepared_program() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @prefix log: <http://www.w3.org/2000/10/swap/log#> .\n\
             {{ :court :hears :a .\n\
             \x20 {{\n\
             \x20   :alice :knows :bob .\n\
             \x20   {{ :alice :knows ?x }} => {{ ?x :knownBy :alice }} .\n\
             \x20 }} log:conclusion {{\n\
             \x20   :alice :knows :bob .\n\
             \x20   {{ :alice :knows ?x }} => {{ ?x :knownBy :alice }} .\n\
             \x20   :bob :knownBy :alice .\n\
             \x20 }}\n\
             }} => {{ :bob :witnessedBy :alice }} .\n\
             {{ :court :hears :b .\n\
             \x20 {{\n\
             \x20   :alice :knows :carol .\n\
             \x20   {{ :carol :hates ?x }} => {{ ?x :avoidedBy :alice }} .\n\
             \x20 }} log:conclusion {{\n\
             \x20   :alice :knows :carol .\n\
             \x20   {{ :carol :hates ?x }} => {{ ?x :avoidedBy :alice }} .\n\
             \x20   :carol :avoidedBy :alice .\n\
             \x20 }}\n\
             }} => {{ :carol :witnessedBy :alice }} .\n"
        )
    }

    fn batch_a_text() -> String {
        format!("@prefix : <{NS}> .\n:court :hears :a .\n")
    }

    fn batch_b_text() -> String {
        format!("@prefix : <{NS}> .\n:court :hears :b .\n")
    }

    fn data_join_rules() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @prefix log: <http://www.w3.org/2000/10/swap/log#> .\n\
             {{ :court :hears :a .\n\
             \x20 {{\n\
             \x20   :alice :knows :bob .\n\
             \x20   {{ :alice :knows ?x }} => {{ ?x :knownBy :alice }} .\n\
             \x20 }} log:conclusion {{\n\
             \x20   :alice :knows :bob .\n\
             \x20   {{ :alice :knows ?x }} => {{ ?x :knownBy :alice }} .\n\
             \x20   :bob :knownBy :alice .\n\
             \x20 }}\n\
             }} => {{ :bob :witnessedBy :alice }} .\n"
        )
    }

    fn plain_forward_rules() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             :alice :knows :bob .\n\
             {{ :alice :knows ?x }} => {{ ?x :knownBy :alice }} .\n"
        )
    }

    fn data_join_state_text() -> String {
        format!("@prefix : <{NS}> .\n:court :hears :a .\n")
    }

    fn triples_set(triples: &[n3::Triple]) -> BTreeSet<String> {
        triples.iter().map(canonical_line).collect()
    }

    fn term_line(s: &str, p: &str, o: &str) -> String {
        format!("{s} {p} {o}")
    }

    fn finding_line() -> String {
        term_line(
            &iri(&format!("{NS}bob")),
            &iri(&format!("{NS}witnessedBy")),
            &iri(&format!("{NS}alice")),
        )
    }

    fn baseline_snapshot() -> (BTreeSet<String>, String) {
        let text = reason_n3_bounded(&asserting_pack()).expect("asserting pack derives");
        let set = canonical_lines(&text);
        (set, text)
    }

    #[test]
    fn leg1_baseline_snapshot_is_canonical_and_stable() {
        let (set1, text1) = baseline_snapshot();
        let (set2, text2) = baseline_snapshot();

        assert_eq!(set1, set2, "canonical baseline is stable across reruns");
        assert_eq!(
            text1, text2,
            "baseline derived text is byte-identical across reruns"
        );
        assert_eq!(
            set1,
            [finding_line()].into_iter().collect::<BTreeSet<String>>(),
            "baseline derived set is exactly the assert-route finding, got {set1:?}"
        );

        let out1 = ok(json!({"op": "n3", "text": asserting_pack()}));
        let out2 = ok(json!({"op": "n3", "text": asserting_pack()}));
        assert_eq!(out1["derived"], out2["derived"], "ABI baseline is stable");
        let wire_text = out1["derived"].as_str().expect("ABI derived text");
        assert_eq!(
            canonical_lines(wire_text),
            set1,
            "ABI derived set matches the pre-engine baseline"
        );
    }

    #[test]
    fn leg2_assert_route_quarantines_hypothesis_internals() {
        let (set, text) = baseline_snapshot();

        assert!(
            set.contains(&finding_line()),
            "finding must land, got {set:?}"
        );
        assert!(
            !text.contains("knows"),
            "hypothesis internals (knows/knownBy family) must appear nowhere in the \
             outer derived text, got: {text}"
        );

        let (set_rerun, text_rerun) = baseline_snapshot();
        assert_eq!(set_rerun, set, "rerun derived set is identical");
        assert_eq!(text_rerun, text, "rerun derived text is byte-identical");
    }

    #[test]
    fn leg2_evaluate_route_captures_input_plus_finding_never_contradiction() {
        let text1 = reason_n3_bounded(&evaluate_pack()).expect("evaluate route derives");
        let set1 = canonical_lines(&text1);

        assert_eq!(set1.len(), 1, "only the capture derives, got {set1:?}");
        let capture = set1.iter().next().expect("capture line");
        assert!(
            capture.contains(&iri(&format!("{NS}captured"))),
            "the derived triple is the capture, got {capture}"
        );

        let text2 = reason_n3_bounded(&evaluate_pack()).expect("evaluate route re-derives");
        assert_eq!(text2, text1, "evaluate route is byte-identical on rerun");

        let doc = n3::parse_n3(&text1, None).expect("derived text re-parses");
        let captured = doc
            .facts
            .iter()
            .find(|t| matches!(&t.p, n3::Term::Iri(p) if p.as_str() == format!("{NS}captured")))
            .expect("capture triple present in derived text");
        let n3::Term::Formula(closure) = &captured.o else {
            panic!(
                "captured object must be the quoted closure formula, got {:?}",
                captured.o
            );
        };

        let value = triples_set(&closure.triples);
        assert_eq!(
            closure.triples.len(),
            3,
            "captured value = hypothesis input (fact + rule) + finding, got {value:?}"
        );
        assert!(
            value.contains(&term_line(
                &iri(&format!("{NS}alice")),
                &iri(&format!("{NS}knows")),
                &iri(&format!("{NS}bob")),
            )),
            "captured value carries the hypothesis input fact, got {value:?}"
        );
        assert!(
            value.contains(&term_line(
                &iri(&format!("{NS}bob")),
                &iri(&format!("{NS}knownBy")),
                &iri(&format!("{NS}alice")),
            )),
            "captured value carries the hypothesis finding, got {value:?}"
        );
        assert!(
            closure
                .triples
                .iter()
                .any(|t| { matches!(&t.p, n3::Term::Iri(p) if p.as_str() == LOG_IMPLIES) }),
            "captured value carries the hypothesis's internal rule (log:implies), got {value:?}"
        );

        assert!(
            !value.iter().any(|line| line.contains("refutedBy")),
            "the outer refutation must stay outside the hypothesis closure, got {value:?}"
        );
        assert!(
            !value
                .iter()
                .any(|line| line.contains("court") || line.contains("captured")),
            "outer capture machinery stays outside the hypothesis closure, got {value:?}"
        );
    }

    #[test]
    fn leg3_contradicting_hypothesis_answers_ok_with_empty_derived() {
        let derived = reason_n3_bounded(&contradicting_pack())
            .expect("a contradicted hypothesis is a successful run, not an error");
        assert!(
            derived.trim().is_empty(),
            "contradicted hypothesis must derive nothing, got: {derived:?}"
        );
        assert_eq!(
            canonical_lines(&derived),
            BTreeSet::new(),
            "contradicted hypothesis fabricates no facts"
        );

        let out = ok(json!({"op": "n3", "text": contradicting_pack()}));
        assert!(
            out["derived"]
                .as_str()
                .expect("derived text")
                .trim()
                .is_empty(),
            "ABI contradicted hypothesis derives nothing, got {out}"
        );
    }

    #[test]
    fn leg4_prepared_reasoner_order_flip_is_batch_pure() {
        let prepared = PreparedReasoner::new(
            n3::parse_n3(&prepared_program(), None).expect("prepared program parses"),
        );
        let batch_a = n3::parse_n3(&batch_a_text(), None).expect("batch a parses");
        let batch_b = n3::parse_n3(&batch_b_text(), None).expect("batch b parses");
        let options = ReasonerOptions::default();

        let ab_a = prepared.reason(&batch_a, &options);
        let ab_b = prepared.reason(&batch_b, &options);
        assert!(
            ab_a.is_complete() && ab_b.is_complete(),
            "both runs complete"
        );
        let set_a_in_ab = triples_set(&ab_a.derived);
        let set_b_in_ab = triples_set(&ab_b.derived);

        let ba_b = prepared.reason(&batch_b, &options);
        let ba_a = prepared.reason(&batch_a, &options);
        assert!(
            ba_a.is_complete() && ba_b.is_complete(),
            "both runs complete"
        );
        let set_a_in_ba = triples_set(&ba_a.derived);
        let set_b_in_ba = triples_set(&ba_b.derived);

        assert_eq!(
            set_a_in_ab, set_a_in_ba,
            "batch A's derived set is identical in both orders"
        );
        assert_eq!(
            set_b_in_ab, set_b_in_ba,
            "batch B's derived set is identical in both orders"
        );
        assert_eq!(
            set_a_in_ab,
            [finding_line()].into_iter().collect::<BTreeSet<String>>(),
            "batch A derives exactly the assert-route finding, got {set_a_in_ab:?}"
        );
        assert!(
            set_b_in_ab.is_empty(),
            "batch B derives nothing (quarantined), got {set_b_in_ab:?}"
        );
        assert!(
            set_a_in_ab.is_disjoint(&set_b_in_ab),
            "zero cross-batch residue, got A={set_a_in_ab:?} B={set_b_in_ab:?}"
        );
    }

    #[test]
    fn leg5_regex_pollution_midcourt_rebaseline_is_byte_identical() {
        let (baseline_set, baseline_text) = baseline_snapshot();

        let regex_text =
            reason_n3_bounded(&regex_pack()).expect("regex pack derives through string:matches");
        assert!(
            regex_text.contains("validatedBy"),
            "string:matches premise genuinely fired, got: {regex_text}"
        );

        let (rebase_set, rebase_text) = baseline_snapshot();
        assert_eq!(
            rebase_text, baseline_text,
            "re-baseline derived text is byte-identical after REGEX_CACHE population"
        );
        assert_eq!(
            rebase_set, baseline_set,
            "re-baseline derived set is identical"
        );

        let first = ok(json!({"op": "n3", "text": asserting_pack()}));
        let polluted = ok(json!({"op": "n3", "text": regex_pack()}));
        let second = ok(json!({"op": "n3", "text": asserting_pack()}));
        assert!(
            polluted["derived"]
                .as_str()
                .expect("derived text")
                .contains("validatedBy"),
            "regex pack fires on the wire too, got {polluted}"
        );
        assert_eq!(
            second["derived"], first["derived"],
            "ABI re-baseline is byte-identical after the regex pollutant"
        );
    }

    #[test]
    fn leg6_derive_n3_asserting_pack_adds_exactly_the_finding() {
        let rules = asserting_pack();
        let ruleset =
            validate_n3_rules(rules.as_bytes(), None).expect("asserting pack admits as N3");
        let state = LawState::parse(b"", graphlaw::dialect::Dialect::Turtle, None)
            .expect("empty state admits");

        let (child, receipt) = state
            .transition(&Step::DeriveN3 {
                rules: &rules,
                ruleset: &ruleset,
            })
            .expect("asserting pack derives at the law step");

        assert_eq!(
            receipt.added, 1,
            "exactly the finding is written, got {receipt:?}"
        );
        assert_eq!(child.quad_count(), 1, "child state = parent (0) + finding");
        assert_ne!(receipt.child, receipt.parent, "the write is real");
    }

    #[test]
    fn leg6_derive_n3_contradicting_pack_is_the_quarantine_twin() {
        let rules = contradicting_pack();
        let ruleset =
            validate_n3_rules(rules.as_bytes(), None).expect("contradicting pack admits as N3");
        let state = LawState::parse(b"", graphlaw::dialect::Dialect::Turtle, None)
            .expect("empty state admits");

        let (child, receipt) = state
            .transition(&Step::DeriveN3 {
                rules: &rules,
                ruleset: &ruleset,
            })
            .expect("contradicting pack is Ok at the law step, never an error");

        assert_eq!(
            receipt.added, 0,
            "quarantine twin writes nothing, got {receipt:?}"
        );
        assert_eq!(
            child.quad_count(),
            0,
            "child state carries only the empty parent"
        );
        assert_eq!(
            receipt.child, receipt.parent,
            "a quarantined derivation leaves the state identity untouched"
        );
    }

    #[test]
    fn leg6_derive_n3_data_join_sub_twin() {
        let rules = data_join_rules();
        let ruleset =
            validate_n3_rules(rules.as_bytes(), None).expect("data-join rules admit as N3");
        let state = LawState::parse(
            data_join_state_text().as_bytes(),
            graphlaw::dialect::Dialect::Turtle,
            None,
        )
        .expect("gate fact admits");

        assert_eq!(state.quad_count(), 1, "state carries exactly the gate fact");

        let (child, receipt) = state
            .transition(&Step::DeriveN3 {
                rules: &rules,
                ruleset: &ruleset,
            })
            .expect("data-join derives at the law step");

        assert_eq!(
            receipt.added, 1,
            "exactly the joined finding is written, got {receipt:?}"
        );
        assert_eq!(child.quad_count(), 2, "child = gate fact + finding");
    }

    #[test]
    fn leg7_abi_order_flip_is_byte_identical_per_request() {
        let a1 = ok(json!({"op": "n3", "text": asserting_pack()}));
        let b1 = ok(json!({"op": "n3", "text": contradicting_pack()}));
        let b2 = ok(json!({"op": "n3", "text": contradicting_pack()}));
        let a2 = ok(json!({"op": "n3", "text": asserting_pack()}));

        assert_eq!(a1["ok"], true);
        assert_eq!(
            b1["ok"], true,
            "contradicting pack is never an error, got {b1}"
        );
        assert_eq!(
            a1["derived"], a2["derived"],
            "asserting request is byte-identical across the order flip"
        );
        assert_eq!(
            b1["derived"], b2["derived"],
            "contradicting request is byte-identical across the order flip"
        );
        assert!(
            b1["derived"]
                .as_str()
                .expect("derived text")
                .trim()
                .is_empty(),
            "contradicting request derives nothing, got {b1}"
        );
        assert_eq!(
            canonical_lines(a1["derived"].as_str().expect("derived text")),
            [finding_line()].into_iter().collect::<BTreeSet<String>>(),
        );
    }

    #[test]
    fn leg8_negative_twin_plain_forward_rule_writes() {
        let rules = plain_forward_rules();
        let ruleset = validate_n3_rules(rules.as_bytes(), None).expect("plain rules admit as N3");
        let state = LawState::parse(b"", graphlaw::dialect::Dialect::Turtle, None)
            .expect("empty state admits");

        let (child, receipt) = state
            .transition(&Step::DeriveN3 {
                rules: &rules,
                ruleset: &ruleset,
            })
            .expect("plain forward rule derives");

        assert_eq!(
            receipt.added, 1,
            "the plain rule writes one fact, got {receipt:?}"
        );
        assert_ne!(
            receipt.child, receipt.parent,
            "the plain rule moves the state identity — the quarantine assertions \
             above (added == 0, child == parent) can detect a real write"
        );
        assert_eq!(
            child.quad_count(),
            1,
            "child state carries the derived fact"
        );
    }
}

#[cfg(feature = "abi")]
mod limit_census {
    //! N3 limit census court (WP P02, Chicago: real registry, real runs, no doubles).

    use graphlaw::law::ReasonerLimitCensus;
    use graphlaw::law::{
        N3_MAX_BACKWARD_DEPTH, N3_MAX_BACKWARD_SOLUTIONS_PER_GOAL, N3_MAX_DERIVED_FACTS,
        N3_MAX_ITERATIONS, N3_MAX_MATCH_STEPS, N3_MAX_TERM_BYTES, N3_MAX_TERM_DEPTH,
        N3_MAX_TOTAL_BYTES, N3_MAX_TOTAL_STEPS,
    };
    use graphlaw::n3::{ReasonerLimit, ReasonerOptions, ReasonerResult};
    use serde_json::{Value, json};

    const NAMES: [&str; 8] = [
        "n3_iterations",
        "n3_match_steps",
        "n3_backward_depth",
        "n3_backward_solutions_per_goal",
        "n3_term_bytes",
        "n3_term_depth",
        "n3_total_bytes",
        "n3_derived_facts",
    ];

    fn law_table() -> [(ReasonerLimit, &'static str, usize); 8] {
        [
            (
                ReasonerLimit::Iterations,
                "n3_iterations",
                N3_MAX_ITERATIONS,
            ),
            (
                ReasonerLimit::MatchSteps,
                "n3_match_steps",
                N3_MAX_MATCH_STEPS,
            ),
            (
                ReasonerLimit::BackwardDepth,
                "n3_backward_depth",
                N3_MAX_BACKWARD_DEPTH,
            ),
            (
                ReasonerLimit::BackwardSolutionsPerGoal,
                "n3_backward_solutions_per_goal",
                N3_MAX_BACKWARD_SOLUTIONS_PER_GOAL,
            ),
            (ReasonerLimit::TermSize, "n3_term_bytes", N3_MAX_TERM_BYTES),
            (ReasonerLimit::TermDepth, "n3_term_depth", N3_MAX_TERM_DEPTH),
            (
                ReasonerLimit::ClosureSize,
                "n3_total_bytes",
                N3_MAX_TOTAL_BYTES,
            ),
            (
                ReasonerLimit::ClosureFacts,
                "n3_derived_facts",
                N3_MAX_DERIVED_FACTS,
            ),
        ]
    }

    fn law_options() -> ReasonerOptions {
        ReasonerOptions {
            include_explicit: false,
            max_iterations: N3_MAX_ITERATIONS,
            max_term_bytes: N3_MAX_TERM_BYTES,
            max_total_bytes: N3_MAX_TOTAL_BYTES,
            max_closure_facts: N3_MAX_DERIVED_FACTS,
            max_match_steps: N3_MAX_MATCH_STEPS,
            max_total_steps: N3_MAX_TOTAL_STEPS,
            max_backward_depth: N3_MAX_BACKWARD_DEPTH,
            max_backward_solutions_per_goal: N3_MAX_BACKWARD_SOLUTIONS_PER_GOAL,
            ..ReasonerOptions::default()
        }
    }

    fn tuned(tweak: impl FnOnce(&mut ReasonerOptions)) -> ReasonerOptions {
        let mut options = ReasonerOptions {
            max_iterations: usize::MAX / 4,
            max_match_steps: usize::MAX / 4,
            max_backward_depth: usize::MAX / 4,
            max_backward_solutions_per_goal: usize::MAX / 4,
            max_term_bytes: usize::MAX / 4,
            max_total_bytes: usize::MAX / 4,
            max_closure_facts: usize::MAX / 4,
            max_total_steps: usize::MAX / 4,
            trace: false,
            proof: false,
            include_explicit: false,
        };
        tweak(&mut options);
        options
    }

    fn run(text: &str, options: &ReasonerOptions) -> ReasonerResult {
        let doc = graphlaw::n3::parse_n3(text, None).expect("court fixture parses");
        graphlaw::n3::reason_document(&doc, options)
    }

    fn result_reaching(limits: Vec<ReasonerLimit>) -> ReasonerResult {
        ReasonerResult {
            status: graphlaw::n3::CompletionStatus::Complete,
            limits_reached: limits,
            errors: Vec::new(),
            statistics: graphlaw::n3::ReasonerStatistics::default(),
            explicit: Vec::new(),
            explicit_sources: Default::default(),
            derived: Vec::new(),
            closure: Vec::new(),
            proofs: Vec::new(),
            rules: Vec::new(),
            fuse: None,
        }
    }

    #[test]
    fn census_is_eight_distinct_wildcard_free_arms() {
        assert_eq!(ReasonerLimit::ALL.len(), 8, "the census has 8 arms");
        let names: Vec<_> = ReasonerLimit::ALL
            .iter()
            .map(|l| l.graphlaw_name())
            .collect();
        assert_eq!(names, NAMES, "census order and machine names drifted");
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 8, "machine names must be unique: {names:?}");
        for name in &names {
            assert!(name.starts_with("n3_"), "machine name {name} off-family");
        }
        let as_set: std::collections::BTreeSet<ReasonerLimit> = ReasonerLimit::ALL.into();
        let ordered: Vec<_> = as_set.iter().copied().collect();
        assert_eq!(
            ordered,
            ReasonerLimit::ALL.to_vec(),
            "`ALL` must be in enum declaration order (the BTreeSet's order)"
        );
    }

    #[test]
    fn display_labels_are_eight_distinct_and_paired_with_names() {
        let mut labels = std::collections::BTreeSet::new();
        for (limit, name) in ReasonerLimit::ALL.iter().zip(NAMES) {
            let label = limit.to_string();
            assert!(!label.is_empty(), "{name} has an empty Display label");
            labels.insert(label);
        }
        assert_eq!(labels.len(), 8, "Display labels must be distinct");
    }

    #[test]
    fn every_census_row_answers_the_law_table_const_under_law_options() {
        let options = law_options();
        let result = result_reaching(Vec::new());
        for (limit, name, max) in law_table() {
            let (row_name, _observed, row_max) = limit.graphlaw_row(&result, &options);
            assert_eq!(row_name, name, "census arm {name:?} drifted");
            assert_eq!(
                row_max, max,
                "census arm {name:?} stopped answering its law-table const"
            );
        }
        let default = ReasonerOptions::default();
        assert_eq!(default.max_backward_depth, N3_MAX_BACKWARD_DEPTH);
        assert_eq!(
            default.max_backward_solutions_per_goal,
            N3_MAX_BACKWARD_SOLUTIONS_PER_GOAL
        );
        assert_eq!(
            default.max_total_steps,
            ReasonerOptions::default().max_total_steps
        );
    }

    #[test]
    fn census_names_set_equal_with_registry_limit_meta() {
        let doc = graphlaw::registry::registry_value();
        let meta = doc
            .get("limit_meta")
            .and_then(Value::as_object)
            .expect("registry document has a `limit_meta` object");

        let mut registry_names: std::collections::BTreeSet<&str> =
            std::collections::BTreeSet::new();
        for (key, entry) in meta {
            let scope = entry
                .get("scope")
                .unwrap_or_else(|| panic!("limit_meta[{key}] missing `scope`"))
                .as_str()
                .unwrap_or_else(|| panic!("limit_meta[{key}].scope must be a string"));
            if scope == "n3" {
                assert!(
                    key.starts_with("n3_max_"),
                    "n3-scope limit {key} off-family"
                );
                let refusal = entry
                    .get("refusal_name")
                    .unwrap_or_else(|| panic!("n3-scope limit {key} carries no refusal_name"))
                    .as_str()
                    .unwrap_or_else(|| panic!("limit_meta[{key}].refusal_name must be a string"));
                registry_names.insert(refusal);
            }
        }
        let census_names: std::collections::BTreeSet<_> = ReasonerLimit::ALL
            .iter()
            .map(|l| l.graphlaw_name())
            .collect();
        assert_eq!(
            registry_names, census_names,
            "registry refusal names and the census arms are not set-equal"
        );
        assert_eq!(registry_names.len(), 8);

        let per_search = &meta["n3_max_match_steps"];
        let run_wide = &meta["n3_max_total_steps"];
        assert_eq!(
            per_search["refusal_name"].as_str(),
            run_wide["refusal_name"].as_str(),
            "both step ceilings must answer the same machine name"
        );
        assert_eq!(per_search["refusal_name"].as_str(), Some("n3_match_steps"));
        let limits = doc.get("limits").and_then(Value::as_object).unwrap();
        assert_eq!(limits["n3_max_match_steps"], json!(N3_MAX_MATCH_STEPS));
        assert_eq!(limits["n3_max_total_steps"], json!(N3_MAX_TOTAL_STEPS));
        assert_eq!(
            limits["n3_max_backward_depth"],
            json!(N3_MAX_BACKWARD_DEPTH)
        );
        assert_eq!(
            limits["n3_max_backward_solutions_per_goal"],
            json!(N3_MAX_BACKWARD_SOLUTIONS_PER_GOAL)
        );
        assert_eq!(limits["n3_max_term_depth"], json!(N3_MAX_TERM_DEPTH));
    }

    #[test]
    fn census_order_beats_insertion_order_in_the_dispatch_find() {
        let result = result_reaching(vec![
            ReasonerLimit::TermDepth,
            ReasonerLimit::BackwardDepth,
            ReasonerLimit::Iterations,
        ]);
        let picked = ReasonerLimit::ALL
            .iter()
            .find(|limit| result.limits_reached.contains(limit))
            .copied();
        assert_eq!(
            picked,
            Some(ReasonerLimit::Iterations),
            "dispatch must answer the census-first arm, not the first-recorded"
        );
        let (name, observed, max) = picked.unwrap().graphlaw_row(&result, &law_options());
        assert_eq!(name, "n3_iterations");
        assert_eq!(observed, 0);
        assert_eq!(max, N3_MAX_ITERATIONS);
    }

    #[test]
    fn a_real_multi_limit_run_names_the_census_first_limit() {
        let depth = N3_MAX_BACKWARD_DEPTH + 2;
        let mut rules = String::new();
        for k in 1..=depth {
            rules.push_str(&format!("{{ ?x :d{k} ?y }} <= {{ ?x :d{} ?y }} .\n", k - 1));
        }
        let leaves: String = (0..N3_MAX_BACKWARD_SOLUTIONS_PER_GOAL + 4)
            .map(|i| format!(":a :p :leaf{i} .\n"))
            .collect();
        let text = format!(
            "@prefix : <urn:c:> .\n:a :d0 :b .\n{rules}{leaves}\
             {{ ?x :sol ?y }} <= {{ ?x :p ?y }} .\n\
             {{ :a :d{depth} :b }} => {{ :a :done :b }} .\n\
             {{ :a :sol ?y }} => {{ :a :got ?y }} .\n"
        );
        let result = run(&text, &law_options());
        let reached: std::collections::BTreeSet<_> =
            result.limits_reached.iter().copied().collect();
        assert!(
            reached.contains(&ReasonerLimit::BackwardDepth),
            "the deep chain must cut, got {reached:?}"
        );
        assert!(
            reached.contains(&ReasonerLimit::BackwardSolutionsPerGoal),
            "the wide goal must truncate, got {reached:?}"
        );
        let picked = ReasonerLimit::ALL
            .iter()
            .find(|limit| reached.contains(limit))
            .copied()
            .expect("a limit-firing run names at least one arm");
        let (name, observed, max) = picked.graphlaw_row(&result, &law_options());
        assert_eq!(picked, ReasonerLimit::BackwardDepth, "census order wins");
        assert_eq!(name, "n3_backward_depth");
        assert_eq!(
            observed,
            max + 1,
            "unrecorded depth: the documented at-cap sentinel (max + 1)"
        );
    }

    #[test]
    fn row_pins_iterations_on_real_runs() {
        let text = "@prefix : <urn:r:> .\n:a :s :b .\n{ ?x :s ?y } => { ?y :s _:n } .\n";
        for cap in [8usize, 64] {
            let options = tuned(|o| o.max_iterations = cap);
            let r = run(text, &options);
            assert!(
                r.limits_reached.contains(&ReasonerLimit::Iterations),
                "{r:?}"
            );
            let (name, observed, max) = ReasonerLimit::Iterations.graphlaw_row(&r, &options);
            assert_eq!((name, observed, max), ("n3_iterations", cap, cap));
        }
    }

    #[test]
    fn row_pins_match_steps_run_wide_on_real_runs() {
        let facts: String = (0..40).map(|i| format!(":n{i} :p :m{i} .\n")).collect();
        let text =
            format!("@prefix : <urn:r:> .\n{facts}{{ ?a :p ?x . ?b :p ?x }} => {{ ?a :q ?b }} .\n");
        let mut cap = 1usize;
        loop {
            let options = tuned(|o| o.max_total_steps = cap);
            let r = run(&text, &options);
            if r.limits_reached.contains(&ReasonerLimit::MatchSteps) {
                let (name, observed, max) = ReasonerLimit::MatchSteps.graphlaw_row(&r, &options);
                assert_eq!(name, "n3_match_steps");
                assert_eq!(max, cap, "a run-wide breach reports the run-wide ceiling");
                assert!(
                    observed >= max,
                    "the recorded counter reflects real work at or past the run-wide ceiling"
                );
                return;
            }
            cap *= 2;
            assert!(cap <= 1 << 24, "fixture drifted: no run-wide breach found");
        }
    }

    #[test]
    fn row_pins_match_steps_per_search_on_real_runs() {
        let facts: String = (0..120).map(|i| format!(":n{i} :p :m .\n")).collect();
        let text = format!(
            "@prefix : <urn:r:> .\n{facts}\
             {{ ?a :p ?x . ?b :p ?x }} => {{ ?a :p ?x }} .\n\
             {{ ?u ?w ?v }} <= {{ ?u :s ?v }} .\n"
        );
        let mut cap = 64usize;
        loop {
            let options = tuned(|o| o.max_match_steps = cap);
            let r = run(&text, &options);
            if r.limits_reached.contains(&ReasonerLimit::MatchSteps) {
                let (name, observed, max) = ReasonerLimit::MatchSteps.graphlaw_row(&r, &options);
                assert_eq!(name, "n3_match_steps");
                assert_eq!(
                    max, cap,
                    "a per-search breach must report the per-search ceiling, got {max}"
                );
                assert!(
                    observed < 4 * cap,
                    "per-search breach records the search that cut, not a runaway sum: {observed}"
                );
                return;
            }
            cap *= 2;
            assert!(
                cap <= 1 << 20,
                "fixture drifted: no per-search breach found"
            );
        }
    }

    #[test]
    fn row_pins_backward_depth_on_real_runs() {
        let depth = 6usize;
        let mut rules = String::new();
        for k in 1..=depth {
            rules.push_str(&format!("{{ ?x :p{k} ?y }} <= {{ ?x :p{} ?y }} .\n", k - 1));
        }
        let text = format!(
            "@prefix : <urn:r:> .\n:a :p0 :b .\n{rules}{{ :a :p{depth} :b }} => {{ :a :done :b }} .\n"
        );
        for cap in [3usize, depth] {
            let options = tuned(|o| o.max_backward_depth = cap);
            let r = run(&text, &options);
            if cap < depth {
                assert!(
                    r.limits_reached.contains(&ReasonerLimit::BackwardDepth),
                    "{cap}"
                );
                let (name, observed, max) = ReasonerLimit::BackwardDepth.graphlaw_row(&r, &options);
                assert_eq!(
                    (name, observed, max),
                    ("n3_backward_depth", cap + 1, cap),
                    "depth cuts carry the at-cap sentinel (the fork records no depth counter)"
                );
            } else {
                assert!(
                    !r.limits_reached.contains(&ReasonerLimit::BackwardDepth),
                    "cap == depth must prove without cutting"
                );
            }
        }
    }

    #[test]
    fn row_pins_backward_solutions_on_real_runs() {
        let solutions = 12usize;
        let leaves: String = (0..solutions)
            .map(|i| format!(":a :p :leaf{i} .\n"))
            .collect();
        let text = format!(
            "@prefix : <urn:r:> .\n{leaves}{{ ?x :sol ?y }} <= {{ ?x :p ?y }} .\n\
             {{ ?x :sol ?y }} => {{ ?x :got ?y }} .\n"
        );
        for (cap, should_fire) in [(4usize, true), (solutions, true), (solutions + 1, false)] {
            let options = tuned(|o| o.max_backward_solutions_per_goal = cap);
            let r = run(&text, &options);
            assert_eq!(
                r.limits_reached
                    .contains(&ReasonerLimit::BackwardSolutionsPerGoal),
                should_fire,
                "cap {cap}"
            );
            if should_fire {
                let (name, observed, max) =
                    ReasonerLimit::BackwardSolutionsPerGoal.graphlaw_row(&r, &options);
                assert_eq!(name, "n3_backward_solutions_per_goal");
                assert_eq!(
                    observed,
                    max + 1,
                    "unrecorded solutions: the documented at-cap sentinel (max + 1)"
                );
            }
        }
    }

    #[test]
    fn row_pins_term_depth_on_real_runs() {
        let links = N3_MAX_TERM_DEPTH + 2;
        let mut wrap = String::new();
        for k in 0..links {
            wrap.push_str(&format!(
                "{{ ?x :w{k} ?y }} => {{ ?x :w{} (?y) }} .\n",
                k + 1
            ));
        }
        let text = format!(
            "@prefix : <urn:r:> .\n:a :w0 :nil .\n{wrap}{{ :a :w{links} ?y }} => {{ :a :done ?y }} .\n"
        );
        let options = law_options();
        let r = run(&text, &options);
        assert!(
            r.limits_reached.contains(&ReasonerLimit::TermDepth),
            "{:?}",
            r.limits_reached
        );
        let (name, observed, max) = ReasonerLimit::TermDepth.graphlaw_row(&r, &options);
        assert_eq!(name, "n3_term_depth");
        assert_eq!(max, N3_MAX_TERM_DEPTH);
        assert_eq!(
            observed,
            N3_MAX_TERM_DEPTH + 1,
            "the first rejected nesting is exactly one past the ceiling"
        );
    }

    #[test]
    fn row_pins_term_size_on_real_runs() {
        let links = 20usize;
        let mut dbl = String::new();
        for k in 0..links {
            dbl.push_str(&format!(
                "{{ :a :d{k} ?x . (?x ?x) string:concatenation ?y }} => {{ :a :d{} ?y }} .\n",
                k + 1
            ));
        }
        let text = format!(
            "@prefix : <urn:r:> .\n\
             @prefix string: <http://www.w3.org/2000/10/swap/string#> .\n\
             :a :d0 \"yy\" .\n{dbl}"
        );
        let options = law_options();
        let r = run(&text, &options);
        assert!(
            r.limits_reached.contains(&ReasonerLimit::TermSize),
            "{:?}",
            r.limits_reached
        );
        let (name, observed, max) = ReasonerLimit::TermSize.graphlaw_row(&r, &options);
        assert_eq!(name, "n3_term_bytes");
        assert_eq!(max, N3_MAX_TERM_BYTES);
        assert_eq!(
            observed,
            N3_MAX_TERM_BYTES + 1,
            "documented at-cap sentinel"
        );
    }
}

mod proof_lease {
    //! Proof-lease court (WP P01): `verify_leased_proof` binds `check_proof`
    //! to a caller lease digest — the SHA-512 of the exact source bytes.

    use graphlaw::attest::{SigningKey, TrustedKeys, lease_digest, sign_bytes, verify_bytes};
    use graphlaw::n3::{
        CompletionStatus, ReasonerOptions, parse_n3_with_source, proof_to_n3, reason_document,
    };
    use graphlaw::proof_lease::{ProofLeaseError, verify_leased_proof};

    const LABEL: &str = "n3_proof_lease_court.n3";

    const ORIGINAL_SOURCE: &str = "\
@prefix : <http://example.org/lease-court/> .

:tweety :is :chick .
:chick :is :bird .
:bird :is :animal .
{ ?s :is ?m . ?m :is ?a . } => { ?s :is ?a . } .
";

    const TAMPERED_SOURCE: &str = "\
@prefix : <http://example.org/lease-court/> .

:tweety :is :chick .
:chick :is :finch .
:bird :is :animal .
{ ?s :is ?m . ?m :is ?a . } => { ?s :is ?a . } .
";

    fn emitted_proof(source: &str) -> String {
        let document = parse_n3_with_source(source, None, Some(LABEL)).expect("fixture parses");
        let options = ReasonerOptions {
            proof: true,
            ..ReasonerOptions::default()
        };
        let result = reason_document(&document, &options);
        assert_eq!(
            result.status,
            CompletionStatus::Complete,
            "fixture run must reach the fixpoint; limits={:?} errors={:?}",
            result.limits_reached,
            result.errors
        );
        proof_to_n3(&document.prefixes, &result)
    }

    #[test]
    fn honest_proof_checks_under_the_lease_covering_its_own_source() {
        let proof = emitted_proof(ORIGINAL_SOURCE);
        let lease = lease_digest(ORIGINAL_SOURCE.as_bytes());
        let report = verify_leased_proof(&lease, ORIGINAL_SOURCE, &proof, LABEL)
            .expect("the lease covers these exact bytes");
        assert!(
            report.valid(),
            "an honest proof must check under its own lease: {:?}",
            report.failures
        );
        assert!(
            report.verified >= 3,
            "two facts + one rule application must verify; report: {report:?}"
        );
        assert!(
            report.obligations.is_empty(),
            "the digest round-trip must leave no obligations; report: {report:?}"
        );
        assert!(
            proof.contains("pe:sourceDigest"),
            "the writer must anchor fact steps with pe:sourceDigest"
        );
    }

    #[test]
    fn cross_source_replay_is_refused_by_the_lease_before_the_checker_runs() {
        let tampered_proof = emitted_proof(TAMPERED_SOURCE);
        let own_lease = lease_digest(TAMPERED_SOURCE.as_bytes());
        let self_check = verify_leased_proof(&own_lease, TAMPERED_SOURCE, &tampered_proof, LABEL)
            .expect("the tampered pair is internally honest under its own lease");
        assert!(
            self_check.valid(),
            "the twin leg must pass for the flip to mean anything: {:?}",
            self_check.failures
        );

        let original_lease = lease_digest(ORIGINAL_SOURCE.as_bytes());
        let outcome = verify_leased_proof(&original_lease, TAMPERED_SOURCE, &tampered_proof, LABEL);
        match outcome {
            Err(ProofLeaseError::LeaseDigestMismatch {
                lease_digest,
                source_digest,
            }) => {
                assert_eq!(lease_digest, original_lease);
                assert_eq!(source_digest, own_lease);
                assert_ne!(lease_digest, source_digest, "the fixtures must differ");
            }
            other => panic!("expected a lease digest mismatch, got {other:?}"),
        }
    }

    #[test]
    fn tampered_proof_under_the_correct_lease_still_dies_in_the_checker() {
        let proof = emitted_proof(ORIGINAL_SOURCE);
        let tampered = proof
            .lines()
            .map(|line| {
                if line.trim_start().starts_with(":tweety :is :bird") {
                    line.replacen(":tweety", ":daffy", 1)
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert_ne!(proof, tampered, "the tamper must change the proof text");
        assert_eq!(
            proof.lines().count() - tampered.lines().count(),
            0,
            "the tamper must not add or drop lines"
        );

        let lease = lease_digest(ORIGINAL_SOURCE.as_bytes());
        let report = verify_leased_proof(&lease, ORIGINAL_SOURCE, &tampered, LABEL)
            .expect("the lease covers these bytes, so the checker runs");
        assert!(
            !report.valid(),
            "a tampered claim must die in the checker; report: {report:?}"
        );
        assert!(
            report
                .failures
                .iter()
                .any(|failure| failure.condition == "C4"),
            "the tampered claim must fail C4; report: {report:?}"
        );
    }

    #[test]
    fn the_lease_digest_is_third_party_attestable() {
        let lease = lease_digest(ORIGINAL_SOURCE.as_bytes());
        let key = SigningKey::from_seed([11; 32]);
        let mut trusted = TrustedKeys::new();
        trusted.insert(key.verifying_key());
        let attestation = sign_bytes(&key, lease.as_bytes());
        assert_eq!(
            verify_bytes(lease.as_bytes(), &attestation, &trusted),
            Ok(())
        );
        assert!(verify_bytes(b"other-bytes", &attestation, &trusted).is_err());
    }
}

mod proof_pipeline {
    //! N3 proof-pipeline court (audit F13).

    use graphlaw::n3::proof_check_n3::check_proof;
    use graphlaw::n3::{
        CompletionStatus, Document, Graph, ReasonerOptions, Term, parse_n3, parse_n3_with_source,
        proof_to_n3, reason_document,
    };

    const LABEL: &str = "n3_proof_pipeline_court.n3";

    const CHAIN_SOURCE: &str = "\
@prefix : <http://example.org/proof-court/> .

:tweety :is :chick .
:chick :is :bird .
:bird :is :animal .
{ ?s :is ?m . ?m :is ?a . } => { ?s :is ?a . } .
";

    const NS: &str = "http://example.org/proof-court/";
    const SKOLEM_NS: &str = "https://eyereasoner.github.io/.well-known/genid/";

    const SKOLEM_SOURCE: &str = "\
@prefix : <http://example.org/proof-court/> .
@prefix log: <http://www.w3.org/2000/10/swap/log#> .

:t :trigger true .
:a :holds { :u :p _:q } .
{ :t :trigger true . :a :holds ?F . ?F log:skolem ?S } => { :t :out ?S } .
";

    const CLAIM: &str = ":tweety :is :animal";
    const CLAIM_TAMPERED: &str = ":daffy :is :animal";

    fn chain_document() -> Document {
        parse_n3_with_source(CHAIN_SOURCE, None, Some(LABEL)).expect("chain fixture parses")
    }

    fn emitted_proof(document: &Document) -> String {
        let options = ReasonerOptions {
            proof: true,
            ..ReasonerOptions::default()
        };
        let result = reason_document(document, &options);
        assert_eq!(
            result.status,
            CompletionStatus::Complete,
            "fixture run must reach the fixpoint; got {:?} limits={:?} errors={:?}",
            result.status,
            result.limits_reached,
            result.errors
        );
        proof_to_n3(&document.prefixes, &result)
    }

    fn iri_of(term: &Term) -> Option<&str> {
        match term {
            Term::Iri(iri) => Some(iri.as_str()),
            _ => None,
        }
    }

    fn derived_transitive(derived: &[graphlaw::n3::Triple]) -> bool {
        derived.iter().any(|t| {
            iri_of(&t.s) == Some("http://example.org/proof-court/tweety")
                && iri_of(&t.p) == Some("http://example.org/proof-court/is")
                && iri_of(&t.o) == Some("http://example.org/proof-court/animal")
        })
    }

    fn replace_claim_line(proof: &str) -> (String, usize) {
        let mut out = Vec::new();
        let mut hits = 0;
        for line in proof.lines() {
            let trimmed = line.trim_start();
            if !trimmed.starts_with(CLAIM) || trimmed.starts_with(CLAIM_TAMPERED) {
                out.push(line.to_string());
                continue;
            }
            hits += 1;
            out.push(line.replacen(CLAIM, CLAIM_TAMPERED, 1));
        }
        (out.join("\n") + "\n", hits)
    }

    #[test]
    fn claim_line_is_emitted_as_written() {
        let document = chain_document();
        let proof = emitted_proof(&document);
        let claim_line = proof
            .lines()
            .find(|line| line.trim_start().starts_with(CLAIM))
            .unwrap_or_else(|| {
                panic!("proof must emit the claim line {CLAIM:?}; proof was:\n{proof}")
            });
        assert_eq!(
            claim_line.trim(),
            format!("{CLAIM} ."),
            "claim line rendering drifted; proof was:\n{proof}"
        );
    }

    #[test]
    fn proof_pipeline_roundtrip_multi_step_chain() {
        let document = chain_document();
        let options = ReasonerOptions {
            proof: true,
            ..ReasonerOptions::default()
        };
        let result = reason_document(&document, &options);
        assert_eq!(result.status, CompletionStatus::Complete);
        assert!(
            derived_transitive(&result.derived),
            "the fixture must need multi-step chaining; derived: {:?}",
            result.derived
        );

        let proof = proof_to_n3(&document.prefixes, &result);
        assert!(!proof.is_empty(), "proof:true must emit proof text");

        let proof_document = parse_n3(&proof, None).expect("emitted proof is well-formed N3");
        assert!(
            !proof_document.facts.is_empty(),
            "the proof document must carry claims as facts"
        );

        let report =
            check_proof(CHAIN_SOURCE, &proof, LABEL).expect("the checker reads its own emission");
        assert!(
            report.valid(),
            "a clean generated proof must check: {:?}",
            report.failures
        );
        assert!(
            report.verified >= 5,
            "expected >= 5 verified steps (3 given + 2 chained firings), got {} of {} steps; {:?}",
            report.verified,
            report.steps,
            report.failures
        );
    }

    #[test]
    fn tampered_conclusion_is_rejected_with_concrete_failure() {
        let document = chain_document();
        let proof = emitted_proof(&document);

        let (tampered, hits) = replace_claim_line(&proof);
        assert_eq!(hits, 1, "the tamper must rewrite exactly the claim line");
        assert_ne!(proof, tampered, "the tamper must change the text");

        parse_n3(&tampered, None).expect("tampered proof stays well-formed N3");

        let report =
            check_proof(CHAIN_SOURCE, &tampered, LABEL).expect("checker reads tampered text");
        assert!(
            !report.valid(),
            "the checker must reject a tampered conclusion; verdict: {}",
            report.verdict()
        );

        let coverage = report
            .failures
            .iter()
            .find(|failure| failure.condition == "C4")
            .expect("tampering a claim must fail coverage (C4)");
        assert!(
            coverage.conclusion.contains("daffy"),
            "the C4 failure must name the tampered conclusion, got: {:?}",
            coverage.conclusion
        );
        assert!(
            coverage.detail.contains("no step concludes"),
            "the C4 detail must say no step concludes the tampered claim, got: {:?}",
            coverage.detail
        );
    }

    #[test]
    fn tamper_flips_the_positive_leg() {
        let document = chain_document();
        let proof = emitted_proof(&document);

        let clean = check_proof(CHAIN_SOURCE, &proof, LABEL).expect("checker reads clean text");
        assert!(clean.valid(), "clean leg must hold: {:?}", clean.failures);

        let (tampered, hits) = replace_claim_line(&proof);
        assert_eq!(hits, 1);
        let tampered_report =
            check_proof(CHAIN_SOURCE, &tampered, LABEL).expect("checker reads tampered text");

        let positive_leg_on_tampered = tampered_report.valid() && tampered_report.verified >= 5;
        assert!(
            !positive_leg_on_tampered,
            "the positive leg held under the tamper (valid={}, verified={}): the tamper court is vacuous; failures: {:?}",
            tampered_report.valid(),
            tampered_report.verified,
            tampered_report.failures
        );
        assert!(
            tampered_report.verified <= clean.verified,
            "the tamper must not increase the verified count (clean={}, tampered={})",
            clean.verified,
            tampered_report.verified
        );
    }

    fn formula_twins() -> (Graph, Graph) {
        let triples = || {
            vec![graphlaw::n3::Triple::new(
                Term::iri(format!("{NS}u")),
                Term::iri(format!("{NS}p")),
                Term::blank("q"),
            )]
        };
        let existential = Graph {
            universals: Default::default(),
            existentials: ["q".into()].into(),
            triples: triples(),
        };
        let outer_bound = Graph {
            universals: Default::default(),
            existentials: Default::default(),
            triples: triples(),
        };
        (existential, outer_bound)
    }

    fn structurally_twins(existential: &Graph, outer_bound: &Graph) -> bool {
        existential.triples == outer_bound.triples
            && existential.universals == outer_bound.universals
            && existential.existentials != outer_bound.existentials
    }

    fn carried_formula(document: &Document) -> Graph {
        let mut formulas = document.facts.iter().filter_map(|fact| match &fact.o {
            Term::Formula(graph) => Some(graph.clone()),
            _ => None,
        });
        let formula = formulas
            .next()
            .expect("the fixture carries the formula as data");
        assert!(
            formulas.next().is_none(),
            "the fixture carries exactly one formula"
        );
        formula
    }

    fn skolem_document_with(twin: &Graph) -> Document {
        let mut document = parse_n3(SKOLEM_SOURCE, None).expect("skolem fixture parses");
        let mut swapped = 0;
        for fact in &mut document.facts {
            if matches!(fact.o, Term::Formula(_)) {
                fact.o = Term::Formula(twin.clone());
                swapped += 1;
            }
        }
        assert_eq!(swapped, 1, "fixture must carry exactly one formula fact");
        document
    }

    fn skolem_for(document: &Document) -> String {
        let options = ReasonerOptions::default();
        let result = reason_document(document, &options);
        assert_eq!(result.status, CompletionStatus::Complete);
        let mut bound = Vec::new();
        for triple in &result.derived {
            if iri_of(&triple.p) == Some("http://example.org/proof-court/out")
                && iri_of(&triple.s) == Some("http://example.org/proof-court/t")
            {
                match &triple.o {
                    Term::Iri(iri) => bound.push(iri.as_str().to_string()),
                    other => panic!(":out object must be the skolem IRI, got {other:?}"),
                }
            }
        }
        assert_eq!(
            bound.len(),
            1,
            "exactly one skolem binding expected, got {bound:?}"
        );
        bound.pop().expect("exactly one")
    }

    #[test]
    fn formulas_differing_only_in_existentials_get_distinct_skolems() {
        let (existential, outer_bound) = formula_twins();

        assert!(
            structurally_twins(&existential, &outer_bound),
            "the twins must differ only in the existential binder set"
        );
        assert_ne!(
            Term::Formula(existential.clone()).canonical_form(),
            Term::Formula(outer_bound.clone()).canonical_form(),
            "the existential binder set is part of a formula's identity"
        );

        let parsed = parse_n3(SKOLEM_SOURCE, None).expect("skolem fixture parses");
        let carried = carried_formula(&parsed);
        assert_eq!(
            carried, existential,
            "the parser must bind the blank in the formula's own existential set"
        );

        let document = skolem_document_with(&existential);
        let in_formula = skolem_for(&document);
        let document = skolem_document_with(&outer_bound);
        let outer = skolem_for(&document);

        assert!(
            in_formula.starts_with(SKOLEM_NS) && outer.starts_with(SKOLEM_NS),
            "both bindings must be skolem IRIs, got {in_formula:?} / {outer:?}"
        );
        assert_ne!(
            in_formula, outer,
            "the two formulas must not collide on one skolem IRI"
        );

        let pattern_var_twin = Graph {
            universals: Default::default(),
            existentials: Default::default(),
            triples: vec![graphlaw::n3::Triple::new(
                Term::iri(format!("{NS}u")),
                Term::iri(format!("{NS}p")),
                Term::var("_:q"),
            )],
        };
        assert_ne!(
            Term::Formula(outer_bound.clone()).canonical_form(),
            Term::Formula(pattern_var_twin.clone()).canonical_form(),
        );
        let document = skolem_document_with(&pattern_var_twin);
        let pattern_var = skolem_for(&document);
        assert_ne!(
            outer, pattern_var,
            "the stored blank must reach the skolem hash as a blank, not as a pattern variable"
        );

        let document = skolem_document_with(&existential);
        let again = skolem_for(&document);
        assert_eq!(in_formula, again, "skolem IRIs must be stable per formula");
    }
}

#[cfg(feature = "abi")]
mod quantifier {
    //! N3 quantifier execution court (closes audit F15 / C10).

    use std::collections::BTreeSet;

    use crate::abi_shared::{canonical_lines, iri, ok, run};
    use graphlaw::dialect::{Dialect, RefusalKind};
    use graphlaw::law::{LawState, N3Error, Step, reason_n3_bounded};
    use graphlaw::n3_engine as n3;
    use graphlaw::tier::validate_n3_rules;
    use serde_json::json;

    const NS: &str = "http://example.org/q/";
    const GENID: &str = "https://eyereasoner.github.io/.well-known/genid/";

    fn universal_program() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @forAll :u .\n\
             :alice :knows :bob .\n\
             :alice :knows :carol .\n\
             {{ :alice :knows :u }} => {{ :u :knownBy :alice }} .\n"
        )
    }

    fn universal_program_no_data() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @forAll :u .\n\
             {{ :alice :knows :u }} => {{ :u :knownBy :alice }} .\n"
        )
    }

    fn existential_program() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @forSome :w .\n\
             {{ ?p a :Person }} => {{ ?p :hasWitness :w }} .\n\
             :alice a :Person .\n\
             :carol a :Person .\n"
        )
    }

    fn existential_scoped_premise_program() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             {{ @forSome :w . ?p a :Person }} => {{ ?p :hasWitness :w }} .\n\
             :alice a :Person .\n\
             :carol a :Person .\n"
        )
    }

    fn skolem_program() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @prefix log: <http://www.w3.org/2000/10/swap/log#> .\n\
             @forSome :e .\n\
             {{ {{ :alice :accused :e }} log:skolem ?s }} => {{ :e :skolemIs ?s }} .\n\
             :alice :accused :e .\n"
        )
    }

    fn skolem_two_formula_program() -> String {
        format!(
            "@prefix : <{NS}> .\n\
             @prefix log: <http://www.w3.org/2000/10/swap/log#> .\n\
             @forSome :e1, :e2 .\n\
             {{ {{ :alice :accused :e1 }} log:skolem ?s1 }} => {{ :e1 :skolemIs ?s1 }} .\n\
             {{ {{ :alice :accused :e2 }} log:skolem ?s2 }} => {{ :e2 :skolemIs ?s2 }} .\n\
             :alice :accused :e1, :e2 .\n"
        )
    }

    fn quantifier_rules_document() -> String {
        universal_program()
    }

    fn derived_set(text: &str) -> BTreeSet<String> {
        match reason_n3_bounded(text) {
            Ok(derived) => canonical_lines(&derived),
            Err(e) => panic!("quantifier program must derive, got {e:?}"),
        }
    }

    fn derived_from_abi(text: &str) -> BTreeSet<String> {
        let out = ok(json!({"op": "n3", "text": text}));
        let derived = out["derived"].as_str().expect("N3 result text");
        canonical_lines(derived)
    }

    fn assert_refused_with(text: &str, phrase: &str) {
        match reason_n3_bounded(text) {
            Err(N3Error::Refused(refusal)) => {
                assert_eq!(refusal.kind, RefusalKind::EngineRejected, "got {refusal:?}");
                assert_eq!(refusal.dialect, Some(Dialect::N3), "got {refusal:?}");
                assert_eq!(
                    refusal.engine,
                    Some(Dialect::N3.engine()),
                    "got {refusal:?}"
                );
                let message = refusal.message.as_str();
                assert!(
                    message.contains(phrase),
                    "refusal message must carry the typed phrase `{phrase}`, got: {message}"
                );
            }
            Err(other) => panic!("expected N3Error::Refused, got {other:?}"),
            Ok(derived) => panic!("misuse must refuse, got silent derivation: {derived:?}"),
        }
    }

    fn blank(value: &str) -> String {
        n3::Term::blank(value).canonical_form()
    }

    #[test]
    fn forall_universals_drive_a_real_derivation() {
        let expected: BTreeSet<String> = [
            format!(
                "{} {} {}",
                iri(&format!("{NS}bob")),
                iri(&format!("{NS}knownBy")),
                iri(&format!("{NS}alice"))
            ),
            format!(
                "{} {} {}",
                iri(&format!("{NS}carol")),
                iri(&format!("{NS}knownBy")),
                iri(&format!("{NS}alice"))
            ),
        ]
        .into_iter()
        .collect();

        assert_eq!(derived_set(&universal_program()), expected);
        assert_eq!(derived_from_abi(&universal_program()), expected);
    }

    #[test]
    fn forsome_existentials_bind_through_a_rule() {
        let expected: BTreeSet<String> = [
            format!(
                "{} {} {}",
                iri(&format!("{NS}alice")),
                iri(&format!("{NS}hasWitness")),
                blank("__q1")
            ),
            format!(
                "{} {} {}",
                iri(&format!("{NS}carol")),
                iri(&format!("{NS}hasWitness")),
                blank("__q1")
            ),
        ]
        .into_iter()
        .collect();

        assert_eq!(derived_set(&existential_program()), expected);
        assert_eq!(derived_from_abi(&existential_program()), expected);
    }

    #[test]
    fn skolemization_of_existentials_is_visible_in_output() {
        let expected: BTreeSet<String> = [format!(
            "{} {} {}",
            blank("__q1"),
            iri(&format!("{NS}skolemIs")),
            iri(&format!("{GENID}7274e90ced1e4a2a"))
        )]
        .into_iter()
        .collect();

        assert_eq!(derived_set(&skolem_program()), expected);

        let first = ok(json!({"op": "n3", "text": skolem_program()}));
        let second = ok(json!({"op": "n3", "text": skolem_program()}));
        assert_eq!(
            first["derived"], second["derived"],
            "skolem derivation must be byte-identical across runs"
        );
        assert!(
            first["derived"]
                .as_str()
                .expect("derived text")
                .contains(GENID),
            "skolem namespace must be visible in the derived output"
        );
    }

    fn object_iri(line: &str) -> String {
        let object = line.split(' ').nth(2).expect("canonical `s p o` shape");
        let inner = object
            .strip_prefix('<')
            .and_then(|rest| rest.strip_suffix('>'))
            .expect("object is an IRI term");
        inner.replace("\\:", ":")
    }

    #[test]
    fn distinct_existentials_skolemize_to_distinct_iris() {
        let set = derived_set(&skolem_two_formula_program());
        assert_eq!(set.len(), 2, "two formulas, two derivations, got {set:?}");

        let q1 = format!("{} ", blank("__q1"));
        let q2 = format!("{} ", blank("__q2"));
        let q1_line = set.iter().find(|l| l.starts_with(&q1)).expect("__q1 bound");
        let q2_line = set.iter().find(|l| l.starts_with(&q2)).expect("__q2 bound");

        let genid = |line: &str| -> String {
            let iri_text = object_iri(line);
            let tail = iri_text
                .strip_prefix(GENID)
                .unwrap_or_else(|| panic!("skolem IRI carries the genid namespace, got {line}"))
                .to_string();
            assert_eq!(
                tail.len(),
                16,
                "skolem tail is the 16-hex term hash, got {line}"
            );
            tail
        };
        assert_ne!(
            genid(q1_line),
            genid(q2_line),
            "distinct existentials must skolemize to distinct IRIs, got {set:?}"
        );
    }

    #[test]
    fn forall_flip_empty_universe_derives_nothing() {
        let derived = reason_n3_bounded(&universal_program_no_data())
            .expect("the empty universe is a successful run, not an error");
        assert!(
            derived.trim().is_empty(),
            "an empty universe must derive nothing, got: {derived:?}"
        );
        assert_eq!(derived_set(&universal_program_no_data()), BTreeSet::new());

        let out = ok(json!({"op": "n3", "text": universal_program_no_data()}));
        assert!(
            out["derived"]
                .as_str()
                .expect("derived text")
                .trim()
                .is_empty(),
            "ABI empty universe derives nothing, got {out}"
        );
    }

    #[test]
    fn forsome_scope_flip_premise_scope_does_not_bind_the_conclusion() {
        let expected: BTreeSet<String> = [
            format!(
                "{} {} {}",
                iri(&format!("{NS}alice")),
                iri(&format!("{NS}hasWitness")),
                iri(&format!("{NS}w"))
            ),
            format!(
                "{} {} {}",
                iri(&format!("{NS}carol")),
                iri(&format!("{NS}hasWitness")),
                iri(&format!("{NS}w"))
            ),
        ]
        .into_iter()
        .collect();
        let set = derived_set(&existential_scoped_premise_program());
        assert_eq!(
            set, expected,
            "conclusion :w is ground when the existential is premise-scoped"
        );
        assert!(
            !set.iter().any(|line| line.contains("__q")),
            "no quantifier-minted blank may reach the conclusion, got {set:?}"
        );
    }

    #[test]
    fn quantifier_misuse_refuses_typed() {
        let misuses: &[(&str, &str, &str)] = &[
            (
                "quantifier after the first triple of its graph",
                "@prefix : <http://example.org/q/> .\n:s :p :o .\n@forAll :x .\n",
                "quantifiers must precede the first triple of their graph",
            ),
            (
                "quantifier with a non-IRI operand",
                "@prefix : <http://example.org/q/> .\n@forAll 5 .\n",
                "quantifier requires an IRI or prefixed name",
            ),
            (
                "empty quantifier list (@forAll)",
                "@prefix : <http://example.org/q/> .\n@forAll .\n",
                "quantifier requires an IRI or prefixed name",
            ),
            (
                "empty quantifier list (@forSome)",
                "@prefix : <http://example.org/q/> .\n@forSome .\n",
                "quantifier requires an IRI or prefixed name",
            ),
            (
                "the same IRI quantified twice",
                "@prefix : <http://example.org/q/> .\n@forAll :x .\n@forAll :x .\n",
                "IRI is already quantified in this graph",
            ),
        ];
        for (label, text, phrase) in misuses {
            assert_refused_with(text, phrase);
            let out = run(json!({"op": "n3", "text": text}));
            assert_eq!(out["ok"], false, "{label} must refuse, got {out}");
            assert_eq!(out["error"]["kind"], "EngineRejected", "{label}: {out}");
            assert_eq!(out["error"]["dialect"], "N3", "{label}: {out}");
            assert_eq!(out["error"]["engine"], "PurRdf", "{label}: {out}");
            let message = out["error"]["message"].as_str().expect("refusal message");
            assert!(
                message.contains(*phrase),
                "{label}: message must carry `{phrase}`, got: {message}"
            );
        }
    }

    #[test]
    fn forall_after_forsome_admits_at_the_pinned_parser() {
        let text = "@prefix : <http://example.org/q/> .\n@forSome :e .\n@forAll :u .\n\
                    {:s :p :o} => {:s :q :o} .\n:s :p :o .\n";
        let expected: BTreeSet<String> = [format!(
            "{} {} {}",
            iri(&format!("{NS}s")),
            iri(&format!("{NS}q")),
            iri(&format!("{NS}o"))
        )]
        .into_iter()
        .collect();
        assert_eq!(derived_set(text), expected);
    }

    #[test]
    fn derive_n3_admits_quantifier_rules_on_an_empty_data_universe() {
        let rules = quantifier_rules_document();
        let ruleset =
            validate_n3_rules(rules.as_bytes(), None).expect("quantifier rules admit as N3");
        let state = LawState::parse(b"", Dialect::Turtle, None).expect("empty state admits");

        let (_next, receipt) = state
            .transition(&Step::DeriveN3 {
                rules: &rules,
                ruleset: &ruleset,
            })
            .expect("quantifier derivation admits at the law step");
        assert_eq!(
            receipt.added, 2,
            "both universal instantiations land in the new state"
        );
    }

    #[test]
    fn derive_n3_refuses_quantifier_rules_over_a_non_empty_data_universe() {
        let rules = quantifier_rules_document();
        let ruleset =
            validate_n3_rules(rules.as_bytes(), None).expect("quantifier rules admit as N3");
        let data = format!("@prefix : <{NS}> .\n:alice :knows :bob .\n");
        let state = LawState::parse(data.as_bytes(), Dialect::Turtle, None).expect("data admits");

        match state.transition(&Step::DeriveN3 {
            rules: &rules,
            ruleset: &ruleset,
        }) {
            Err(graphlaw::law::LawError::Refused(refusal)) => {
                assert_eq!(refusal.kind, RefusalKind::EngineRejected, "got {refusal:?}");
                assert_eq!(refusal.dialect, Some(Dialect::N3), "got {refusal:?}");
                assert!(
                    refusal
                        .message
                        .contains("quantifiers must precede the first triple of their graph"),
                    "merge-order violation carries the quantifier refusal, got: {refusal:?}"
                );
            }
            Err(other) => panic!("expected LawError::Refused, got {other:?}"),
            Ok(_) => {
                panic!("quantifier rules over a non-empty state must refuse the DeriveN3 step")
            }
        }
    }

    #[test]
    fn derive_n3_wraps_a_quantifier_admission_refusal_as_tier_mismatch() {
        let bad = "@prefix : <http://example.org/q/> .\n:s :p :o .\n@forAll :x .\n".to_string();
        assert!(
            validate_n3_rules(bad.as_bytes(), None).is_err(),
            "quantifier-after-triple must refuse at N3 admission"
        );
        let ruleset = validate_n3_rules(b"@prefix : <http://example.org/q/> .\n", None)
            .expect("a bare-prefix document admits");
        assert_eq!(
            ruleset.rule_count(),
            0,
            "same rule count as the misusing text"
        );
        let state = LawState::parse(b"", Dialect::Turtle, None).expect("empty state admits");

        match state.transition(&Step::DeriveN3 {
            rules: &bad,
            ruleset: &ruleset,
        }) {
            Err(graphlaw::law::LawError::Refused(refusal)) => {
                assert_eq!(refusal.kind, RefusalKind::TierMismatch, "got {refusal:?}");
                let message = refusal.message.as_str();
                assert!(
                    message.contains("DeriveN3 rules failed N3 admission")
                        && message
                            .contains("quantifiers must precede the first triple of their graph"),
                    "wrap names the admission failure and the phrase, got: {message}"
                );
            }
            Err(other) => panic!("expected LawError::Refused(TierMismatch), got {other:?}"),
            Ok(_) => panic!("an admission-failing rules text must refuse the DeriveN3 step"),
        }
    }
}

mod transition_isolation {
    //! Lane P16-transition — LawState transition isolation court (WP P16).

    use graphlaw::dialect::{Dialect, Refusal, RefusalKind};
    use graphlaw::law::{LawError, LawState, N3_MAX_ITERATIONS, Receipt, Step, reason_n3_bounded};
    use graphlaw::tier::validate_n3_rules;

    const GOOD_RULES: &str = "@prefix : <urn:n:> .\n{ ?x :s ?y } => { ?y :t ?x } .\n";

    fn good_ruleset() -> graphlaw::tier::RuleSet {
        validate_n3_rules(GOOD_RULES.as_bytes(), None).expect("good rules validate")
    }

    fn nquads_of(state: &LawState) -> String {
        let bytes = purrdf::serialize_dataset(
            state.dataset().as_ref(),
            "application/n-quads",
            purrdf::SerializeGraph::Dataset,
        )
        .expect("dataset serializes to n-quads");
        String::from_utf8(bytes).expect("n-quads is utf8")
    }

    struct Snapshot {
        id: String,
        nquads: String,
        quads: usize,
    }

    fn snapshot(state: &LawState) -> Snapshot {
        Snapshot {
            id: state.id().to_string(),
            nquads: nquads_of(state),
            quads: state.quad_count(),
        }
    }

    fn assert_untouched(parent: &LawState, before: &Snapshot, context: &str) {
        assert_eq!(parent.id(), before.id, "{context}: id changed");
        assert_eq!(
            parent.quad_count(),
            before.quads,
            "{context}: quad count changed"
        );
        assert_eq!(
            nquads_of(parent),
            before.nquads,
            "{context}: serialized N-Quads not byte-identical"
        );
    }

    fn blank_labels(nquads: &str) -> std::collections::BTreeSet<String> {
        nquads
            .split_whitespace()
            .filter(|t| t.starts_with("_:"))
            .map(str::to_string)
            .collect()
    }

    fn assert_relabeled(label: &str) {
        let Some((written, suffix)) = label.rsplit_once('_') else {
            panic!("probe: blank `{label}` carries no re-label suffix");
        };
        assert!(
            !written.is_empty() && suffix.len() == 16,
            "probe: `{label}` must be `<written>_<16 hex>`, got written=`{written}` suffix=`{suffix}`"
        );
        assert!(
            suffix.bytes().all(|b| b.is_ascii_hexdigit()),
            "probe: re-label suffix must be hex: {label}"
        );
    }

    fn expect_refused(outcome: Result<(LawState, Receipt), LawError>, context: &str) -> Refusal {
        match outcome {
            Err(LawError::Refused(r)) => r,
            other => panic!("{context}: expected typed refusal, got {other:?}"),
        }
    }

    #[test]
    fn leg1a_parse_fail_rules_refuse_tier_mismatch_parent_byte_identical() {
        let parent = LawState::parse(
            b"<urn:n:a> <urn:n:s> <urn:n:b> .\n",
            Dialect::NTriples,
            None,
        )
        .expect("parent parses");
        let before = snapshot(&parent);
        let bad_rules = "{ ?x :s ?y } => { ?y :t ?x } .\n";
        let refusal = expect_refused(
            parent.transition(&Step::DeriveN3 {
                rules: bad_rules,
                ruleset: &good_ruleset(),
            }),
            "leg1a",
        );
        assert_eq!(refusal.kind, RefusalKind::TierMismatch, "{refusal:?}");
        assert_eq!(refusal.dialect, Some(Dialect::N3));
        assert!(
            refusal
                .message
                .as_str()
                .contains("DeriveN3 rules failed N3 admission"),
            "leg1a: message must name the admission failure: {}",
            refusal.message.as_str()
        );
        assert_untouched(&parent, &before, "leg1a");
    }

    #[test]
    fn leg1b_ruleset_count_disagreement_refuses_parent_byte_identical() {
        let parent = LawState::parse(
            b"<urn:n:a> <urn:n:s> <urn:n:b> .\n",
            Dialect::NTriples,
            None,
        )
        .expect("parent parses");
        let before = snapshot(&parent);
        let empty_ruleset = validate_n3_rules(b"", None).expect("empty rules validate");
        assert_eq!(empty_ruleset.rule_count(), 0);
        let refusal = expect_refused(
            parent.transition(&Step::DeriveN3 {
                rules: GOOD_RULES,
                ruleset: &empty_ruleset,
            }),
            "leg1b",
        );
        assert_eq!(refusal.kind, RefusalKind::TierMismatch, "{refusal:?}");
        let msg = refusal.message.as_str();
        assert!(
            msg.contains("does not match the rules text") && msg.contains('0') && msg.contains('1'),
            "leg1b: message must name both counts: {msg}"
        );
        assert_untouched(&parent, &before, "leg1b");
    }

    #[test]
    fn leg1c_named_graph_state_refuses_unsupported_parent_byte_identical() {
        let parent = LawState::parse(
            b"<urn:n:s> <urn:n:p> <urn:n:o> <urn:n:g> .\n",
            Dialect::NQuads,
            None,
        )
        .expect("named-graph parent parses");
        assert_eq!(parent.quad_count(), 1);
        let before = snapshot(&parent);
        let refusal = expect_refused(
            parent.transition(&Step::DeriveN3 {
                rules: GOOD_RULES,
                ruleset: &good_ruleset(),
            }),
            "leg1c",
        );
        assert_eq!(refusal.kind, RefusalKind::Unsupported, "{refusal:?}");
        assert_eq!(refusal.dialect, Some(Dialect::N3));
        assert!(
            refusal
                .message
                .as_str()
                .contains("N3 derivation needs a default-graph-only state"),
            "leg1c: message must name the default-graph-only constraint: {}",
            refusal.message.as_str()
        );
        assert_untouched(&parent, &before, "leg1c");
    }

    #[test]
    fn leg2_budget_limit_refusal_isolates_parent_keeps_it_usable() {
        let parent = LawState::parse(b"@prefix : <urn:n:> .\n:a :s :b .\n", Dialect::Turtle, None)
            .expect("parent parses");
        let before = snapshot(&parent);
        let rules = "@prefix : <urn:n:> .\n{ ?x :s ?y } => { ?y :s _:n } .\n";
        let ruleset = validate_n3_rules(rules.as_bytes(), None).expect("divergent rules validate");
        let refusal = expect_refused(
            parent.transition(&Step::DeriveN3 {
                rules,
                ruleset: &ruleset,
            }),
            "leg2",
        );
        assert_eq!(refusal.kind, RefusalKind::ResourceLimit, "{refusal:?}");
        let msg = refusal.message.as_str();
        assert!(
            msg.contains("n3_iterations"),
            "leg2: message must name the hit limit: {msg}"
        );
        assert!(
            msg.contains(&N3_MAX_ITERATIONS.to_string()),
            "leg2: message must carry the configured max {N3_MAX_ITERATIONS}: {msg}"
        );
        assert_untouched(&parent, &before, "leg2");
        let (forked, _) = parent
            .transition(&Step::DeriveN3 {
                rules: GOOD_RULES,
                ruleset: &good_ruleset(),
            })
            .expect("post-refusal good derivation");
        let reparsed = LawState::parse(before.nquads.as_bytes(), Dialect::NQuads, None)
            .expect("reparse parent");
        let (fresh, _) = reparsed
            .transition(&Step::DeriveN3 {
                rules: GOOD_RULES,
                ruleset: &good_ruleset(),
            })
            .expect("fresh-parse good derivation");
        assert_eq!(
            forked.id(),
            fresh.id(),
            "leg2: post-refusal fork must equal fresh replay"
        );
    }

    #[test]
    fn leg3_blank_collision_refusal_reachable_and_isolated() {
        let parent_blank_text = "@prefix : <urn:n:> .\n_:h :s :o .\n:o :stop :yes .\n";
        let probe_parent = LawState::parse(parent_blank_text.as_bytes(), Dialect::Turtle, None)
            .expect("probe parent parses");
        let base = nquads_of(&probe_parent);
        assert_eq!(
            blank_labels(&base),
            ["_:h".to_string()].into_iter().collect(),
            "probe: parent serialization writes the parsed blank label verbatim"
        );
        let echo_rules = "@prefix : <urn:n:> .\n{ ?x :s ?y . ?y :stop :yes } => { ?x :u _:h } .\n";
        let derived =
            reason_n3_bounded(&format!("{base}\n{echo_rules}")).expect("probe derivation");
        let derived_labels = blank_labels(&purrdf_serialized(&derived));
        assert!(
            derived_labels.contains("_:h"),
            "probe: premise-bound parent blank must survive verbatim, got {derived_labels:?}"
        );
        let head_fresh: Vec<&String> = derived_labels.iter().filter(|l| *l != "_:h").collect();
        assert!(
            !head_fresh.is_empty(),
            "probe: the head blank must appear re-labeled, got {derived_labels:?}"
        );
        for label in head_fresh {
            assert_relabeled(label);
        }
        let again =
            reason_n3_bounded(&format!("{base}\n{echo_rules}")).expect("probe re-derivation");
        assert_eq!(derived, again, "probe: re-labeling must be deterministic");

        let before = snapshot(&probe_parent);
        let ruleset = validate_n3_rules(echo_rules.as_bytes(), None).expect("echo rules validate");
        let refusal = expect_refused(
            probe_parent.transition(&Step::DeriveN3 {
                rules: echo_rules,
                ruleset: &ruleset,
            }),
            "leg3",
        );
        assert_eq!(refusal.kind, RefusalKind::Unsupported, "{refusal:?}");
        assert!(
            refusal
                .message
                .as_str()
                .contains("blank-node labels collide between the state and derived triples"),
            "leg3: message must name the collision: {}",
            refusal.message.as_str()
        );
        assert_untouched(&probe_parent, &before, "leg3");

        let clean_text = "@prefix : <urn:n:> .\n:a :s :o .\n:o :stop :yes .\n";
        let clean = LawState::parse(clean_text.as_bytes(), Dialect::Turtle, None).expect("clean");
        let (child, r) = clean
            .transition(&Step::DeriveN3 {
                rules: echo_rules,
                ruleset: &ruleset,
            })
            .expect("blank-free parent must derive");
        assert_eq!(r.added, 1, "exactly one head-blank fact derived");
        let parent_labels = blank_labels(&nquads_of(&clean));
        let child_labels = blank_labels(&nquads_of(&child));
        assert_eq!(parent_labels.len(), 0, "clean parent is blank-free");
        assert_eq!(
            child_labels.intersection(&parent_labels).count(),
            0,
            "derived labels must not collide with the parent's label set"
        );
        for label in &child_labels {
            assert_relabeled(label);
        }
        let (child_again, _) = clean
            .transition(&Step::DeriveN3 {
                rules: echo_rules,
                ruleset: &ruleset,
            })
            .expect("replay");
        assert_eq!(
            child.id(),
            child_again.id(),
            "blank-bearing child id deterministic"
        );
    }

    fn purrdf_serialized(derived_turtle: &str) -> String {
        let ds = purrdf::parse_dataset(derived_turtle.as_bytes(), "text/turtle", None)
            .expect("derived turtle parses");
        String::from_utf8(
            purrdf::serialize_dataset(
                ds.as_ref(),
                "application/n-quads",
                purrdf::SerializeGraph::Dataset,
            )
            .expect("derived n-quads"),
        )
        .expect("utf8")
    }

    #[test]
    fn leg4_unknown_capability_refusal_isolated_zero_residue() {
        let parent = LawState::parse(
            b"<urn:n:a> <urn:n:s> <urn:n:b> .\n",
            Dialect::NTriples,
            None,
        )
        .expect("parent parses");
        let before = snapshot(&parent);
        let refusal = expect_refused(
            parent.transition(&Step::TestCapabilityProbe("court-p16-unknown-capability")),
            "leg4",
        );
        assert_eq!(refusal.kind, RefusalKind::Unsupported, "{refusal:?}");
        let msg = refusal.message.as_str();
        assert!(
            msg.contains("[UNKNOWN-STEP-CAPABILITY]"),
            "leg4: stable marker missing: {msg}"
        );
        assert!(
            msg.contains("court-p16-unknown-capability"),
            "leg4: message must name the capability: {msg}"
        );
        assert_untouched(&parent, &before, "leg4");

        let step = Step::DeriveN3 {
            rules: GOOD_RULES,
            ruleset: &good_ruleset(),
        };
        let (forked, r_forked) = parent.transition(&step).expect("fork after refusal");
        let fresh_parent =
            LawState::parse(before.nquads.as_bytes(), Dialect::NQuads, None).expect("reparse");
        let (fresh, r_fresh) = fresh_parent.transition(&step).expect("fresh fork");
        assert_eq!(
            forked.id(),
            fresh.id(),
            "leg4: refused-then-fork id must equal fresh"
        );
        assert_eq!(
            r_forked, r_fresh,
            "leg4: refused-then-fork receipt must equal fresh"
        );
    }

    #[test]
    fn leg5_fork_exactness_and_receipt_fields() {
        let parent = LawState::parse(
            b"@prefix : <urn:n:> .\n:a :s :b .\n:b :s :c .\n",
            Dialect::Turtle,
            None,
        )
        .expect("parent parses");
        let base = nquads_of(&parent);

        let derived =
            reason_n3_bounded(&format!("{base}\n{GOOD_RULES}")).expect("public derivation");
        let derived_nq = purrdf_serialized(&derived);
        let expected = LawState::parse(
            format!("{base}{derived_nq}").as_bytes(),
            Dialect::NQuads,
            None,
        )
        .expect("expected union parses");

        let (child, r) = parent
            .transition(&Step::DeriveN3 {
                rules: GOOD_RULES,
                ruleset: &good_ruleset(),
            })
            .expect("fork succeeds");

        assert_eq!(
            child.id(),
            expected.id(),
            "child id must equal the independent union id"
        );
        let child_nq = nquads_of(&child);
        let expected_nq = nquads_of(&expected);
        let child_lines: std::collections::BTreeSet<&str> = child_nq.lines().collect();
        let expected_lines: std::collections::BTreeSet<&str> = expected_nq.lines().collect();
        assert_eq!(
            child_lines, expected_lines,
            "child quads must equal the union"
        );
        assert_eq!(child.quad_count(), expected.quad_count());
        assert_eq!(r.added, expected.quad_count() - parent.quad_count());

        assert_eq!(r.parent, parent.id());
        assert_eq!(r.child, child.id());
        assert_eq!(r.step, "derive:n3");
        assert_eq!(r.authority.capability, "Notation3");
        assert_eq!(r.authority.authority, "purrdf::n3");
        assert_eq!(r.lease_id, None);
        assert_eq!(r.plan_sha512, None);
        assert_eq!(r.subject_sha512, None);
    }

    #[test]
    fn leg6_replay_determinism_refused_then_fork_equals_fork_alone() {
        let order_a = b"@prefix : <urn:n:> .\n:a :s :b .\n:b :s :c .\n";
        let order_b = b"@prefix : <urn:n:> .\n\n:b   :s :c .\n:a :s :b .\n";
        let pa = LawState::parse(order_a, Dialect::Turtle, None).expect("parse a");
        let pb = LawState::parse(order_b, Dialect::Turtle, None).expect("parse b");
        assert_eq!(pa.id(), pb.id(), "order noise must not change the id");

        let step = Step::DeriveN3 {
            rules: GOOD_RULES,
            ruleset: &good_ruleset(),
        };
        let (ca, ra) = pa.transition(&step).expect("fork a");
        let (cb, rb) = pb.transition(&step).expect("fork b");
        assert_eq!(ca.id(), cb.id(), "order noise must not change the child id");
        assert_eq!(ra, rb, "order noise must not change the receipt");

        let bad_rules = "{ ?x :s ?y } => ";
        let empty_ruleset = validate_n3_rules(b"", None).expect("empty rules validate");
        let before = snapshot(&pa);
        expect_refused(
            pa.transition(&Step::DeriveN3 {
                rules: bad_rules,
                ruleset: &empty_ruleset,
            }),
            "leg6 refusal",
        );
        assert_untouched(&pa, &before, "leg6 after refusal");
        let (c_after, r_after) = pa.transition(&step).expect("fork after refusal");
        assert_eq!(
            c_after.id(),
            ca.id(),
            "refused-then-fork must equal fork alone"
        );
        assert_eq!(
            r_after, ra,
            "refused-then-fork receipt must equal fork alone"
        );
    }

    fn audit(root_id: &str, receipts: &[Receipt]) -> Result<String, String> {
        let mut current = root_id.to_string();
        for (i, r) in receipts.iter().enumerate() {
            if r.parent != current {
                return Err(format!(
                    "receipt {i} (step `{}`) breaks the chain: parent `{}` != expected `{}`",
                    r.step, r.parent, current
                ));
            }
            current = r.child.clone();
        }
        Ok(current)
    }

    #[test]
    fn leg7_receipt_chain_offline_auditor_reconstructs_ids() {
        let root = LawState::parse(b"@prefix : <urn:n:> .\n:a :s :b .\n", Dialect::Turtle, None)
            .expect("root parses");

        let rules_a = "@prefix : <urn:n:> .\n{ ?x :s ?y } => { ?y :t ?x } .\n";
        let ruleset_a = validate_n3_rules(rules_a.as_bytes(), None).expect("rules A validate");
        let rules_b = "@prefix : <urn:n:> .\n{ ?x :s ?y } => { ?y a :Linked } .\n";
        let ruleset_b = validate_n3_rules(rules_b.as_bytes(), None).expect("rules B validate");
        let shapes = "@prefix sh: <http://www.w3.org/ns/shacl#> .\n\
                      @prefix : <urn:n:> .\n\
                      :LinkedShape a sh:NodeShape ;\n\
                          sh:targetClass :Linked ;\n\
                          sh:property [ sh:path :t ; sh:minCount 1 ] .\n";

        let (s1, r1) = root
            .transition(&Step::DeriveN3 {
                rules: rules_a,
                ruleset: &ruleset_a,
            })
            .expect("step 1");
        assert!(r1.added >= 1, "step 1 must add the inverse fact");
        let (s2, r2) = s1
            .transition(&Step::DeriveN3 {
                rules: rules_b,
                ruleset: &ruleset_b,
            })
            .expect("step 2");
        assert!(r2.added >= 1, "step 2 must add the type fact");
        let (s3, r3) = s2
            .transition(&Step::AdmitShacl { shapes_ttl: shapes })
            .expect("step 3 conforms");
        assert_eq!(r3.added, 0, "admission gates never change the state");
        assert_eq!(s3.id(), s2.id());
        let (s4, r4) = s3.transition(&Step::EntailRdfs).expect("step 4");
        assert!(r4.added >= 1, "RDFS closure must add facts");
        let (s5, r5) = s4.transition(&Step::EntailOwlRl).expect("step 5");

        let receipts = [r1.clone(), r2.clone(), r3.clone(), r4.clone(), r5.clone()];
        assert_eq!(receipts.len(), 5);

        let final_id = audit(root.id(), &receipts).expect("chain must audit clean");
        assert_eq!(
            final_id,
            s5.id(),
            "auditor final id must equal the terminal child"
        );
        for k in 1..=receipts.len() {
            let prefix = audit(root.id(), &receipts[..k]).expect("prefix must audit clean");
            let expected = [s1.id(), s2.id(), s3.id(), s4.id(), s5.id()][k - 1];
            assert_eq!(
                prefix, expected,
                "auditor prefix {k} must equal the k-th child id"
            );
        }

        let mut tampered = receipts.clone();
        tampered[2].parent = "blake3:deadbeef".to_string();
        assert!(
            audit(root.id(), &tampered).is_err(),
            "a broken chain must refuse to audit"
        );
        assert!(
            final_id.starts_with("blake3:"),
            "the auditor reconstructs ids, not content: {final_id}"
        );
    }
}
