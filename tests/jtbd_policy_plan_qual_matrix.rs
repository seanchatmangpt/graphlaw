#![cfg(feature = "abi")]
//! Joe Armstrong-style JTBD cross-product benchmark court for policy admission,
//! qualification standing/temporal laws, and capacity admission.
//!
//! Every cell in the matrix exercises a real GraphLaw boundary, fails closed on
//! degenerate or adversarial inputs, admits cleanly on valid inputs, and records
//! its elapsed duration in microseconds via `std::time::Instant`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use graphlaw::abi::call_json;
use graphlaw::admission::capacity_court::{self, CapacityRefusal, CapacitySignal};
use graphlaw::policy::{Entry, Outcome, PolicyRefusalKind, Problem, admit, admit_parsed};
use graphlaw::qualification::{self, Observation, Standing};
use serde_json::{Value, json};

fn facts(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn base_problem() -> Problem {
    Problem {
        states: BTreeMap::from([
            ("s0".to_string(), facts(&["start"])),
            ("s1".to_string(), facts(&["done"])),
        ]),
        initial: vec!["s0".to_string()],
        goal_facts: facts(&["done"]),
        unsafe_states: BTreeSet::new(),
        transitions: BTreeSet::from([
            ("go".to_string(), "s0".to_string(), "s1".to_string()),
            ("retry".to_string(), "s0".to_string(), "s0".to_string()),
        ]),
    }
}

fn base_signal() -> CapacitySignal {
    CapacitySignal {
        mu_court_per_min: 12.5,
        cooldown_until_ms: 1_000,
        w_eff: 4,
    }
}

struct CellResult {
    name: &'static str,
    elapsed_us: u128,
}

fn run_cell(name: &'static str, body: impl FnOnce()) -> CellResult {
    let start = Instant::now();
    body();
    let elapsed_us = start.elapsed().as_micros();
    CellResult { name, elapsed_us }
}

fn cell_policy_valid() {
    let problem = base_problem();
    let policy = [Entry {
        state: "s0".to_string(),
        action: "go".to_string(),
        outcomes: vec![Outcome {
            state: "s1".to_string(),
            probability_ppm: 1_000_000,
        }],
    }];
    let admitted = admit_parsed(&problem, &policy).expect("valid policy must admit");
    assert_eq!(admitted.initial_states, vec!["s0".to_string()]);
    assert_eq!(admitted.reachable, vec!["s0".to_string(), "s1".to_string()]);
    assert_eq!(admitted.goal_states, vec!["s1".to_string()]);
    assert_eq!(admitted.entries, vec![("s0".to_string(), "go".to_string())]);
    assert!(admitted.to_ntriples().contains("STRONG_CYCLIC"));
}

fn cell_policy_zero_ppm_refused() {
    let mut problem = base_problem();
    problem
        .transitions
        .insert(("go".to_string(), "s0".to_string(), "s0".to_string()));
    let policy = [Entry {
        state: "s0".to_string(),
        action: "go".to_string(),
        // Total mass sums to 1_000_000 and both outcomes are real transitions
        // that reach the goal; only the zero-ppm outcome guard can refuse this.
        outcomes: vec![
            Outcome {
                state: "s1".to_string(),
                probability_ppm: 1_000_000,
            },
            Outcome {
                state: "s0".to_string(),
                probability_ppm: 0,
            },
        ],
    }];
    let err = admit_parsed(&problem, &policy).expect_err("zero ppm outcome must refuse");
    assert_eq!(err.kind, PolicyRefusalKind::BadMass);
    assert_eq!(err.state, "s0");
    assert_eq!(err.action, "go");
    assert!(
        err.message.contains("zero probability mass"),
        "unexpected refusal message: {}",
        err.message
    );
}

fn cell_policy_empty_goal_refused() {
    let mut problem = base_problem();
    problem.goal_facts.clear();
    let policy = [Entry {
        state: "s0".to_string(),
        action: "go".to_string(),
        outcomes: vec![Outcome {
            state: "s1".to_string(),
            probability_ppm: 1_000_000,
        }],
    }];
    let err = admit_parsed(&problem, &policy).expect_err("empty goal_facts must refuse");
    assert_eq!(err.kind, PolicyRefusalKind::Malformed);
    assert!(
        err.message.contains("no goal facts"),
        "unexpected refusal message: {}",
        err.message
    );
}

fn cell_policy_dup_state_refused() {
    let problem = base_problem();
    let policy = [
        Entry {
            state: "s0".to_string(),
            action: "go".to_string(),
            outcomes: vec![Outcome {
                state: "s1".to_string(),
                probability_ppm: 1_000_000,
            }],
        },
        Entry {
            state: "s0".to_string(),
            action: "retry".to_string(),
            outcomes: vec![Outcome {
                state: "s0".to_string(),
                probability_ppm: 1_000_000,
            }],
        },
    ];
    let err = admit_parsed(&problem, &policy).expect_err("duplicate policy state must refuse");
    assert_eq!(err.kind, PolicyRefusalKind::Malformed);
    assert_eq!(err.state, "s0");
    assert_eq!(err.action, "retry");
    assert!(
        err.message.contains("duplicate policy entry"),
        "unexpected refusal message: {}",
        err.message
    );
}

fn cell_op_policy_invalid_json_refused() {
    let req = json!({
        "op": "policy",
        "problem": {
            "states": [
                {"id": "s0", "facts": ["start"]},
                {"id": "s1", "facts": ["done"]}
            ],
            "initial_states": ["s0"],
            "goal": {"facts": ["done"]},
            "transitions": [{"action": "go", "from": "s0", "to": "s1"}]
        },
        "policy": "{not valid json"
    });
    let resp = call_json(&req);
    assert_eq!(
        resp.get("ok").and_then(Value::as_bool),
        Some(false),
        "invalid policy JSON string must fail closed: {resp}"
    );
    assert_eq!(
        resp.pointer("/error/kind").and_then(Value::as_str),
        Some("Unsupported"),
        "invalid policy JSON string must return typed Unsupported refusal: {resp}"
    );
    assert!(
        resp.pointer("/error/details").is_none(),
        "JSON parse failure must not emit PolicyRefused details: {resp}"
    );
    let msg = resp
        .pointer("/error/message")
        .and_then(Value::as_str)
        .expect("refusal response must include error.message");
    assert!(
        msg.contains("invalid `policy` JSON string"),
        "unexpected error message: {msg}"
    );
}

fn cell_qual_violation_without_attempt_refused() {
    let obs = Observation {
        attempt_observed: false,
        violation_observed: true,
        independent_observer: true,
        postconditions_satisfied: true,
        durable_evidence: true,
        crash_observed: false,
        crash_reconciled: false,
    };
    assert_eq!(qualification::evaluate(obs), Standing::Refused);
    assert_eq!(qualification::rung(obs), Standing::Refused);
}

fn cell_qual_double_lt_refused() {
    assert!(!qualification::temporal_rule_holds(
        &["a", "b", "c"],
        "a<b<c"
    ));
    // Include literal right-hand side after the first `<` so deleting
    // `after.contains('<')` flips these assertions from false to true.
    assert!(!qualification::temporal_rule_holds(&["a", "b<c"], "a<b<c"));
    assert!(!qualification::temporal_rule_holds(&["a", "b"], "a<<b"));
    assert!(!qualification::temporal_rule_holds(&["a", "<b"], "a<<b"));
}

fn cell_capacity_zero_width_refused() {
    let sig = base_signal();
    assert_eq!(
        capacity_court::admit(1_000, 0, Some(&sig)),
        Err(CapacityRefusal::ZeroWidthLimit)
    );
    let zero_limit = CapacitySignal { w_eff: 0, ..sig };
    assert_eq!(
        capacity_court::admit(1_000, 1, Some(&zero_limit)),
        Err(CapacityRefusal::ZeroWidthLimit)
    );
}

fn cell_capacity_valid_admitted() {
    let sig = base_signal();
    assert_eq!(capacity_court::admit(1_000, 4, Some(&sig)), Ok(4));
}

fn cell_policy_u64_overflow_refused() {
    let mut problem = base_problem();
    problem
        .transitions
        .insert(("go".to_string(), "s0".to_string(), "s0".to_string()));
    let policy = [Entry {
        state: "s0".to_string(),
        action: "go".to_string(),
        // Under wrapping u64 addition, u64::MAX + 1_000_001 == 1_000_000!
        outcomes: vec![
            Outcome {
                state: "s1".to_string(),
                probability_ppm: u64::MAX,
            },
            Outcome {
                state: "s0".to_string(),
                probability_ppm: 1_000_001,
            },
        ],
    }];
    let err = admit_parsed(&problem, &policy).expect_err("u64 overflow must refuse");
    assert_eq!(err.kind, PolicyRefusalKind::BadMass);
    assert!(
        err.message.contains("overflows u64"),
        "unexpected refusal message: {}",
        err.message
    );
}

fn cell_policy_duplicate_outcome_refused() {
    let problem = base_problem();
    let policy = [Entry {
        state: "s0".to_string(),
        action: "go".to_string(),
        outcomes: vec![
            Outcome {
                state: "s1".to_string(),
                probability_ppm: 500_000,
            },
            Outcome {
                state: "s1".to_string(),
                probability_ppm: 500_000,
            },
        ],
    }];
    let err = admit_parsed(&problem, &policy).expect_err("duplicate outcome must refuse");
    assert_eq!(err.kind, PolicyRefusalKind::Malformed);
    assert!(
        err.message.contains("duplicate outcome"),
        "unexpected refusal message: {}",
        err.message
    );
}

fn cell_policy_empty_outcomes_refused() {
    let problem = base_problem();
    let policy = [Entry {
        state: "s0".to_string(),
        action: "go".to_string(),
        outcomes: vec![],
    }];
    let err = admit_parsed(&problem, &policy).expect_err("empty outcomes must refuse");
    assert_eq!(err.kind, PolicyRefusalKind::BadMass);
}

fn cell_policy_undeclared_outcome_state_refused() {
    let mut problem = base_problem();
    problem
        .transitions
        .insert(("go".to_string(), "s0".to_string(), "ghost".to_string()));
    problem
        .transitions
        .insert(("escape".to_string(), "ghost".to_string(), "s1".to_string()));
    let policy = [
        Entry {
            state: "s0".to_string(),
            action: "go".to_string(),
            outcomes: vec![Outcome {
                state: "ghost".to_string(),
                probability_ppm: 1_000_000,
            }],
        },
        Entry {
            state: "ghost".to_string(),
            action: "escape".to_string(),
            outcomes: vec![Outcome {
                state: "s1".to_string(),
                probability_ppm: 1_000_000,
            }],
        },
    ];
    let err = admit_parsed(&problem, &policy).expect_err("undeclared outcome state must refuse");
    assert_eq!(err.kind, PolicyRefusalKind::Malformed);
    assert!(
        err.message.contains("not declared in problem.states"),
        "unexpected refusal message: {}",
        err.message
    );
}

fn cell_policy_duplicate_initial_state_refused() {
    let mut problem = base_problem();
    problem.initial = vec!["s0".to_string(), "s0".to_string()];
    let policy = [Entry {
        state: "s0".to_string(),
        action: "go".to_string(),
        outcomes: vec![Outcome {
            state: "s1".to_string(),
            probability_ppm: 1_000_000,
        }],
    }];
    let err = admit_parsed(&problem, &policy).expect_err("duplicate initial state must refuse");
    assert_eq!(err.kind, PolicyRefusalKind::Malformed);
    assert!(
        err.message.contains("duplicate initial state"),
        "unexpected refusal message: {}",
        err.message
    );
}

fn cell_policy_bad_ppm_json_types_refused() {
    let problem = json!({
        "states": [
            {"id": "s0", "facts": ["start"]},
            {"id": "s1", "facts": ["done"]}
        ],
        "initial_states": ["s0"],
        "goal": {"facts": ["done"]},
        "transitions": [{"action": "go", "from": "s0", "to": "s1"}]
    })
    .to_string();
    let bad_ppms = [
        "-1",
        "1000000.0",
        "0.5",
        "\"1000000\"",
        "true",
        "null",
        "18446744073709551616",
    ];
    for ppm in bad_ppms {
        let policy = format!(
            r#"[{{"state":"s0","action":"go","outcomes":[{{"state":"s1","probability_ppm":{ppm}}}]}}]"#
        );
        let err = admit(&problem, &policy)
            .unwrap_err_or_else(|| panic!("bad probability_ppm {ppm} must refuse"));
        assert_eq!(
            err.kind,
            PolicyRefusalKind::Malformed,
            "ppm={ppm} gave {err:?}"
        );
    }
}

trait UnwrapErrOrElse<E> {
    fn unwrap_err_or_else(self, f: impl FnOnce() -> E) -> E;
}

impl<T, E> UnwrapErrOrElse<E> for Result<T, E> {
    fn unwrap_err_or_else(self, f: impl FnOnce() -> E) -> E {
        match self {
            Err(e) => e,
            Ok(_) => f(),
        }
    }
}

fn cell_policy_non_object_problem_and_goal_refused() {
    let policy =
        r#"[{"state":"s0","action":"go","outcomes":[{"state":"s1","probability_ppm":1000000}]}]"#;
    for bad in ["[]", "\"problem\"", "null", "42"] {
        let err = admit(bad, policy).expect_err("non-object problem must refuse");
        assert_eq!(err.kind, PolicyRefusalKind::Malformed);
        assert!(
            err.message.contains("expected JSON object"),
            "bad={bad}: {}",
            err.message
        );
    }
    let bad_goal = r#"{"states":[{"id":"s0","facts":["start"]},{"id":"s1","facts":["done"]}],"initial_states":["s0"],"goal":["done"],"transitions":[{"action":"go","from":"s0","to":"s1"}]}"#;
    let err = admit(bad_goal, policy).expect_err("non-object goal must refuse");
    assert_eq!(err.kind, PolicyRefusalKind::Malformed);
    assert!(
        err.message.contains("`goal` must be a JSON object"),
        "msg={}",
        err.message
    );
}

fn cell_policy_unsafe_state_reachable_refused() {
    let mut problem = base_problem();
    problem.unsafe_states.insert("s1".to_string());
    let policy = [Entry {
        state: "s0".to_string(),
        action: "go".to_string(),
        outcomes: vec![Outcome {
            state: "s1".to_string(),
            probability_ppm: 1_000_000,
        }],
    }];
    let err = admit_parsed(&problem, &policy).expect_err("unsafe reachable state must refuse");
    assert_eq!(err.kind, PolicyRefusalKind::DeadEnd);
}

fn cell_policy_bad_mass_sum_refused() {
    let problem = base_problem();
    for bad in [999_999u64, 1_000_001u64] {
        let policy = [Entry {
            state: "s0".to_string(),
            action: "go".to_string(),
            outcomes: vec![Outcome {
                state: "s1".to_string(),
                probability_ppm: bad,
            }],
        }];
        let err = admit_parsed(&problem, &policy).expect_err("bad mass sum must refuse");
        assert_eq!(err.kind, PolicyRefusalKind::BadMass);
    }
}

#[test]
fn jtbd_policy_plan_qual_matrix() {
    let matrix: [(&'static str, fn()); 18] = [
        ("policy_valid", cell_policy_valid),
        ("policy_zero_ppm_refused", cell_policy_zero_ppm_refused),
        ("policy_empty_goal_refused", cell_policy_empty_goal_refused),
        ("policy_dup_state_refused", cell_policy_dup_state_refused),
        (
            "policy_u64_overflow_refused",
            cell_policy_u64_overflow_refused,
        ),
        (
            "policy_duplicate_outcome_refused",
            cell_policy_duplicate_outcome_refused,
        ),
        (
            "policy_empty_outcomes_refused",
            cell_policy_empty_outcomes_refused,
        ),
        (
            "policy_undeclared_outcome_state_refused",
            cell_policy_undeclared_outcome_state_refused,
        ),
        (
            "policy_duplicate_initial_state_refused",
            cell_policy_duplicate_initial_state_refused,
        ),
        (
            "policy_bad_ppm_json_types_refused",
            cell_policy_bad_ppm_json_types_refused,
        ),
        (
            "policy_non_object_problem_and_goal_refused",
            cell_policy_non_object_problem_and_goal_refused,
        ),
        (
            "policy_unsafe_state_reachable_refused",
            cell_policy_unsafe_state_reachable_refused,
        ),
        (
            "policy_bad_mass_sum_refused",
            cell_policy_bad_mass_sum_refused,
        ),
        (
            "op_policy_invalid_json_refused",
            cell_op_policy_invalid_json_refused,
        ),
        (
            "qual_violation_without_attempt_refused",
            cell_qual_violation_without_attempt_refused,
        ),
        ("qual_double_lt_refused", cell_qual_double_lt_refused),
        (
            "capacity_zero_width_refused",
            cell_capacity_zero_width_refused,
        ),
        ("capacity_valid_admitted", cell_capacity_valid_admitted),
    ];

    let results: Vec<CellResult> = matrix
        .into_iter()
        .map(|(name, f)| run_cell(name, f))
        .collect();

    assert_eq!(results.len(), 18);
    for r in &results {
        println!("jtbd_cell={} elapsed_us={}", r.name, r.elapsed_us);
    }
}
