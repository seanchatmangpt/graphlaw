//! Consolidated plan & hooks court (unpinned files from EC10).
//!
//! Pinned files retained separately:
//! - `tests/hooks_budget_boundaries_court.rs` (scripts/host_dialect_gate.sh)
//! - `tests/hooks_single_trigger_court.rs` (scripts/host_dialect_gate.sh)
//! - `tests/plan_negation.rs` (tests/no_mock_markers.rs)
//! - `tests/hooks_refuse_idempotency_court.rs` (tests/no_mock_markers.rs)

use graphlaw::dialect::Dialect;
use graphlaw::law::LawState;
use graphlaw::plan::{Action, Plan};

fn parse_nt(nt: &str) -> LawState {
    LawState::parse(nt.as_bytes(), Dialect::NTriples, None).unwrap()
}

mod plan_admission {
    //! Independent plan admission: a planner proposes, `Plan::admit` replays.
    //! Real states and real receipts throughout; no test doubles.

    use super::*;
    use graphlaw::law::{LawError, Step};

    const AT: &str = "<urn:p:at>";

    fn t(s: &str, o: &str) -> String {
        format!("<urn:p:{s}> {AT} <urn:p:{o}> .\n")
    }

    fn start() -> LawState {
        parse_nt(&t("robot", "a"))
    }

    fn mv(name: &str, from: &str, to: &str) -> Action {
        Action {
            name: name.into(),
            pre: t("robot", from),
            add: t("robot", to),
            del: t("robot", from),
            ..Default::default()
        }
    }

    fn plan() -> Plan {
        Plan {
            actions: vec![
                mv("a-b", "a", "b"),
                mv("b-c", "b", "c"),
                mv("c-d", "c", "d"),
            ],
            goal: t("robot", "d"),
            ..Default::default()
        }
    }

    #[test]
    fn valid_plan_reaches_goal_with_one_receipt_per_action() {
        let s = start();
        let a = plan().admit(&s).expect("plan is valid");
        assert_eq!(a.receipts.len(), 3);
        assert_eq!(a.receipts[0].parent, s.id());
        assert_eq!(a.receipts[2].child, a.state.id());
        for w in a.receipts.windows(2) {
            assert_eq!(w[0].child, w[1].parent, "receipts chain state to state");
        }
        let expect = parse_nt(&t("robot", "d"));
        assert_eq!(a.state.id(), expect.id());
    }

    #[test]
    fn replay_is_byte_identical() {
        let a = plan().admit(&start()).unwrap();
        let b = plan().admit(&start()).unwrap();
        assert_eq!(a.receipts, b.receipts);
        assert_eq!(a.state.id(), b.state.id());
    }

    #[test]
    fn falsifier_missing_precondition_in_middle_action_is_refused_at_that_step() {
        let mut p = plan();
        p.actions[1].pre = t("robot", "z"); // robot is never at z
        match p.admit(&start()) {
            Err(LawError::PlanRefused {
                index,
                action,
                missing,
                ..
            }) => {
                assert_eq!(index, 1);
                assert_eq!(action, "b-c");
                assert_eq!(missing.len(), 1);
                assert!(missing[0].contains("urn:p:z"));
            }
            other => panic!("expected PlanRefused at 1, got {other:?}"),
        }
    }

    #[test]
    fn unmet_goal_is_refused_after_the_last_action() {
        let mut p = plan();
        p.goal = t("robot", "elsewhere");
        match p.admit(&start()) {
            Err(LawError::PlanRefused { index, action, .. }) => {
                assert_eq!(index, 3);
                assert_eq!(action, "<goal>");
            }
            other => panic!("expected goal refusal, got {other:?}"),
        }
    }

    #[test]
    fn blank_node_atoms_are_refused_not_admitted() {
        let mut p = plan();
        p.actions[0].add = "_:x <urn:p:at> <urn:p:b> .\n".into();
        assert!(matches!(p.admit(&start()), Err(LawError::Refused(_))));
    }

    #[test]
    fn step_plan_transition_matches_admit() {
        let p = plan();
        let (child, r) = start().transition(&Step::Plan { plan: &p }).unwrap();
        assert_eq!(child.id(), p.admit(&start()).unwrap().state.id());
        assert_eq!(r.step, "admit:plan");
    }

    #[test]
    fn deleting_an_absent_triple_is_a_no_op() {
        let mut p = plan();
        p.actions[0].del.push_str(&t("ghost", "nowhere"));
        let admitted = p
            .admit(&start())
            .expect("deleting an absent triple is a no-op");
        let baseline = plan().admit(&start()).expect("baseline plan is valid");
        assert_eq!(admitted.state.id(), baseline.state.id());
        assert_eq!(admitted.receipts.len(), baseline.receipts.len());
    }
}

mod plan_builder {
    //! Typed builders: same plan and digest as hand-written N-Triples, and no
    //! injection through literals or IRIs.

    use super::*;
    use graphlaw::plan::{Triple, TripleError};

    const DOOR: &str = "<urn:d:door> <urn:p:is>";

    fn t(o: &str) -> Triple {
        Triple::iri("urn:d:door", "urn:p:is", o).unwrap()
    }

    fn start() -> LawState {
        parse_nt(&format!("{DOOR} <urn:v:closed> .\n"))
    }

    #[test]
    fn builder_matches_hand_written_plan_and_digest() {
        let built = Plan::builder()
            .action("open")
            .requires(t("urn:v:closed"))
            .adds(t("urn:v:open"))
            .deletes(t("urn:v:closed"))
            .action("lock")
            .requires(t("urn:v:open"))
            .adds(t("urn:v:locked"))
            .deletes(t("urn:v:open"))
            .goal(t("urn:v:locked"))
            .build()
            .unwrap();
        let by_hand = Plan {
            goal: format!("{DOOR} <urn:v:locked> ."),
            actions: vec![
                Action {
                    name: "open".into(),
                    pre: format!("{DOOR} <urn:v:closed> ."),
                    add: format!("{DOOR} <urn:v:open> ."),
                    del: format!("{DOOR} <urn:v:closed> ."),
                    ..Default::default()
                },
                Action {
                    name: "lock".into(),
                    pre: format!("{DOOR} <urn:v:open> ."),
                    add: format!("{DOOR} <urn:v:locked> ."),
                    del: format!("{DOOR} <urn:v:open> ."),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(built.digest(), by_hand.digest());
        assert_eq!(built.canonical_json(), by_hand.canonical_json());
        let a = built.admit(&start()).unwrap();
        let b = by_hand.admit(&start()).unwrap();
        assert_eq!(a.state.id(), b.state.id());
        assert_eq!(a.plan_digest, b.plan_digest);
    }

    #[test]
    fn multiple_triples_join_like_hand_written_lines() {
        let built = Plan::builder()
            .action("a")
            .requires(t("urn:v:1"))
            .requires(t("urn:v:2"))
            .build()
            .unwrap();
        assert_eq!(
            built.actions[0].pre,
            format!("{DOOR} <urn:v:1> .\n{DOOR} <urn:v:2> .")
        );
    }

    #[test]
    fn literal_with_quote_and_newline_round_trips() {
        let text = "say \"hi\"\nback\\slash\ttab";
        let lit = Triple::literal("urn:d:door", "urn:p:note", text).unwrap();
        let plan = Plan::builder()
            .action("note")
            .adds(lit.clone())
            .goal(lit)
            .build()
            .unwrap();
        let admitted = plan.admit(&start()).unwrap();
        // exactly the original triple plus the added one
        assert_eq!(admitted.state.quad_count(), 2);
    }

    #[test]
    fn injection_attempt_stays_one_literal() {
        let evil = "x\" . <urn:evil> <urn:p> <urn:o>";
        let lit = Triple::literal("urn:d:door", "urn:p:note", evil).unwrap();
        let plan = Plan::builder()
            .action("note")
            .adds(lit.clone())
            .goal(lit)
            .build()
            .unwrap();
        let admitted = plan.admit(&start()).unwrap();
        // one original triple + ONE literal triple; no extra `urn:evil` triple
        assert_eq!(admitted.state.quad_count(), 2);
        let nq = purrdf::serialize_dataset(
            admitted.state.dataset(),
            "application/n-quads",
            purrdf::SerializeGraph::Dataset,
        )
        .unwrap();
        let nq = String::from_utf8(nq).unwrap();
        assert!(
            !nq.lines().any(|l| l.starts_with("<urn:evil>")),
            "injected triple appeared: {nq}"
        );
    }

    #[test]
    fn hostile_iris_are_refused_with_a_typed_error() {
        for bad in [
            "urn:a>b",
            "urn:a<b",
            "urn:a b",
            "urn:a\nb",
            "urn:a\"b",
            "urn:a\\b",
            "",
            "urn:a\u{7f}",
        ] {
            match Triple::iri(bad, "urn:p", "urn:o") {
                Err(TripleError::InvalidIri { role, iri }) => {
                    assert_eq!(role, "subject");
                    assert_eq!(iri, bad);
                }
                other => panic!("{bad:?} not refused: {other:?}"),
            }
            assert!(Triple::iri("urn:s", bad, "urn:o").is_err());
            assert!(Triple::iri("urn:s", "urn:p", bad).is_err());
            assert!(Triple::literal(bad, "urn:p", "x").is_err());
        }
    }

    #[test]
    fn builder_misuse_is_refused() {
        let e = Plan::builder().requires(t("urn:v:x")).build().unwrap_err();
        assert!(matches!(e, TripleError::Builder(_)));
        let e = Plan::builder().action("  ").build().unwrap_err();
        assert!(matches!(e, TripleError::Builder(_)));
    }
}
