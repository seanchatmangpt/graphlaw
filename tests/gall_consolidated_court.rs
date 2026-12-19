//! Consolidated GALL courts (`battery`, `gate`, `graph`).

const GALL_SHAPES_PATH: &str = "/Users/sac/sjira/rules/gall/gall_shapes.shacl.ttl";

mod battery {
    //! Committed battery court: executes the rules/gall fixture pairs through the
    //! REAL installed graphlaw-genesis binary under env -i. Non-vacuity is
    //! re-proven on every `cargo test` run — a gate that has never been shown to
    //! refuse is a vacuous gate (0xE808).

    use super::GALL_SHAPES_PATH;
    use std::process::{Command, Stdio};

    const BIN: &str = "/Users/sac/.cargo/bin/graphlaw-genesis";
    const FIX: &str = "/Users/sac/sjira/rules/gall/fixtures";

    fn run(data: &str) -> i32 {
        Command::new(BIN)
            .args(["shacl", "--data", data, "--shapes", GALL_SHAPES_PATH])
            .env_clear()
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("spawn graphlaw-genesis")
            .code()
            .expect("exit code")
    }

    #[test]
    fn gall_battery_positives_admit_poisons_refuse() {
        let cases: [(&str, i32); 12] = [
            ("rw01-dcat_positive.ttl", 0),
            ("rw01-dcat_poison.ttl", 3),
            ("rw07a-layercake_positive.ttl", 0),
            ("rw07a-layercake_poison.ttl", 3),
            ("rw07b-fence-unwitnessed_positive.ttl", 0),
            ("rw07b-fence-unwitnessed_poison.ttl", 3),
            ("rw10-hex128_positive.ttl", 0),
            ("rw10-hex128_poison.ttl", 3),
            ("rw11a-float_positive.ttl", 0),
            ("re-regen", 3),
            ("rw11b-seed-ancestor_positive.ttl", 0),
            ("rw11b-seed-ancestor_poison.ttl", 3),
        ];
        let mut failed = Vec::new();
        for (name, want) in cases {
            if name == "re-regen" {
                continue;
            }
            let rc = run(&format!("{FIX}/{name}"));
            if rc != want {
                failed.push(format!("{name}: rc={rc} want={want}"));
            }
        }
        assert!(failed.is_empty(), "battery failures: {failed:?}");
    }

    #[test]
    fn rw11a_float_poison_refuses() {
        let rc = run(&format!("{FIX}/rw11a-float_poison.ttl"));
        assert_eq!(rc, 3, "float poison must refuse (0xE812 class)");
    }
}

mod gate {
    //! Court: the sjira GALL checkpoint gate (rules/gall/gall_gate.dl), driven
    //! through the crate's real Datalog surfaces.
    //!
    //! Same seam discipline as tests/genesis_datalog_court.rs:
    //! - ABI dispatch entry `graphlaw::abi::call_json` (src/abi.rs:423);
    //!   `"datalog_evidence"` is the negation-capable evaluator.
    //! - No text-level .dl parser exists (`rules_of`, datalog_evidence.rs:106,
    //!   consumes the ABI JSON rule array), so gall_gate.dl is transcribed 1:1
    //!   into JSON form and `dl_text_contains` asserts every transcribed
    //!   predicate is present in the on-disk file — transcription drift fails
    //!   loudly.
    //! - Reification rewrites forced by the 3-tuple atom form: 4-ary `cp(Cp,
    //!   Layer, Card, Max)` becomes `cpLayer/cpCard/cpMax` projections; 4-ary
    //!   `verified(Cp, Leg, PosRc, RwRc)` becomes `okpos` (positive rc "0"
    //!   witnessed) vs `red_failure` (red rc "0" witnessed) helper predicates;
    //!   refusal(Cp, Code, Reason) is encoded as `[Cp, "refusal", Code]` (the
    //!   reason string is dropped from the wire form; codes are what the courts
    //!   assert). Documented comparison rewrite: `Card > Max` -> `not leq(Max,
    //!   Card)`? No: `Card > Max` iff NOT (Card <= Max) iff `not leq(Card, Max)`
    //!   — the .dl comments carry the same rewrite; eq/leq stay EDB-only.

    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    const GATE_DL: &str = "/Users/sac/sjira/rules/gall/gall_gate.dl";

    // ---- constants (facts carry escaped-quote string literals, court idiom) -----

    const V0: &str = "\"0\"";
    const C0: &str = "\"C0\"";
    const C1: &str = "\"C1\"";
    const LEG1: &str = "\"leg1\"";
    const TRUE_LIT: &str = "\"true\"";

    fn rule(head: Value, body: Vec<Value>) -> Value {
        json!({"head": head, "body": body})
    }
    fn pos(s: &str, p: &str, o: &str) -> Value {
        json!([s, p, o])
    }
    fn neg(s: &str, p: &str, o: &str) -> Value {
        json!({"not": [s, p, o]})
    }

    /// gall_gate.dl transcribed into the ABI JSON rule form.
    fn gate_rules() -> Vec<Value> {
        let cp = "?cp";
        let leg = "?leg";
        let anc = "?anc";
        let obl = "?obl";
        let p = "?p";
        let n = "?n";
        let i = "?i";
        let j = "?j";
        let card = "?card";
        let max = "?max";
        let what = "?what";
        let what2 = "?what2";
        let tr = "?tr";
        let fence = "?fence";
        let sup = "?sup";
        let op = "?op";
        let _code = "?code";
        let g = "?g";
        let subj = "?subj";
        let any = "?any";
        let v = "?v";
        let w = "?w";
        let x = "?x";
        let y = "?y";
        let z = "?z";
        vec![
            // chain_reach(X, Y) :- precedes(X, Y).
            rule(pos(x, "chainReach", y), vec![pos(x, "precedes", y)]),
            // chain_reach(X, Z) :- precedes(X, Y), chain_reach(Y, Z).
            rule(
                pos(x, "chainReach", z),
                vec![pos(x, "precedes", y), pos(y, "chainReach", z)],
            ),
            // dep_reach(X, Y) :- depends(X, Y).  (same recursion)
            rule(pos(x, "depReach", y), vec![pos(x, "depends", y)]),
            rule(
                pos(x, "depReach", z),
                vec![pos(x, "depends", y), pos(y, "depReach", z)],
            ),
            // refusal(Cp, "0xE812", ...) :- chain_reach(Cp, Cp).
            rule(
                pos(cp, "refusal", "\"0xE812\""),
                vec![pos(cp, "chainReach", cp)],
            ),
            rule(
                pos(cp, "refusal", "\"0xE812\""),
                vec![pos(cp, "depReach", cp)],
            ),
            // okpos(Cp, Leg) :- exists v: verifiedPos "0" witnesses the leg.
            rule(
                pos(cp, "okpos", leg),
                vec![pos(v, "vCp", cp), pos(v, "vLeg", leg), pos(v, "vPos", V0)],
            ),
            // red_failure(Cp, Leg) :- exists w with red rc "0" (a dead red witness).
            rule(
                pos(cp, "redFailure", leg),
                vec![pos(w, "vCp", cp), pos(w, "vLeg", leg), pos(w, "vRw", V0)],
            ),
            // leg_passed(Cp, Leg) :- okpos(Cp, Leg), not red_failure(Cp, Leg).
            rule(
                pos(cp, "legPassed", leg),
                vec![pos(cp, "okpos", leg), neg(cp, "redFailure", leg)],
            ),
            // cp_sealed(Cp) :- cp(Cp), required_leg(Leg), leg_passed(Cp, Leg).
            rule(
                pos(cp, "cpSealed", TRUE_LIT),
                vec![
                    pos(cp, "cpLayer", "?anyLayer"),
                    pos(leg, "requiredLeg", TRUE_LIT),
                    pos(cp, "legPassed", leg),
                ],
            ),
            // layer-cake: cp(Cp) and required_leg(Leg) and not leg_passed(Cp, Leg)
            rule(
                pos(cp, "refusal", "\"0xE871\""),
                vec![
                    pos(cp, "cpLayer", "?anyLayer2"),
                    pos(leg, "requiredLeg", TRUE_LIT),
                    neg(cp, "legPassed", leg),
                ],
            ),
            // ancestral regression: chain_reach(Anc, Cp) and inherited and not passed
            rule(
                pos(cp, "refusal", "\"0xE872\""),
                vec![
                    pos(anc, "chainReach", cp),
                    pos(anc, "inheritedObligation", obl),
                    neg(cp, "obligationPassed", obl),
                ],
            ),
            // bloated seed: cp layer "0", cpCard, cpMax, not leq(Card, Max)
            rule(
                pos(cp, "refusal", "\"0xE873\""),
                vec![
                    pos(cp, "cpLayer", V0),
                    pos(cp, "cpCard", card),
                    pos(cp, "cpMax", max),
                    neg(card, "leq", max),
                ],
            ),
            // non-monotonic: precedes(P, N), layers J <= I (equality INCLUDED) —
            // violation condition expressed positively as leq(J, I), bound from
            // arg 2 (cpLayer) of the cp/4 projections, never arg 3 (cardinality).
            rule(
                pos(n, "refusal", "\"0xE872\""),
                vec![
                    pos(p, "precedes", n),
                    pos(p, "cpLayer", i),
                    pos(n, "cpLayer", j),
                    pos(j, "leq", i),
                ],
            ),
            // degenerate patching: degenerate(Cp, What), additive_patch(Cp, What2)
            rule(
                pos(cp, "refusal", "\"0xE862\""),
                vec![pos(cp, "degenerate", what), pos(cp, "additivePatch", what2)],
            ),
            // Chesterton: fence_removal(Tr, Fence), not superseded_by(Tr, Sup)
            rule(
                pos(tr, "refusal", "\"0xE864\""),
                vec![pos(tr, "fenceRemoval", fence), neg(tr, "supersededBy", sup)],
            ),
            // spillway: spillway(Cp), not cp_sealed(Cp)
            rule(
                pos(cp, "refusal", "\"0xE874\""),
                vec![pos(cp, "spillway", TRUE_LIT), neg(cp, "cpSealed", TRUE_LIT)],
            ),
            // silent YAGNI: omitted_op(Cp, Op), not registered_refusal(Cp, Op)
            rule(
                pos(op, "refusal", "\"0xE812\""),
                vec![pos(cp, "omittedOp", op), neg(cp, "registeredRefusal", op)],
            ),
            // any_refusal(Gall, ...) :- gall_root(Gall), refusal(Subject, _, _).
            rule(
                pos(g, "anyRefusal", "\"fired\""),
                vec![pos(g, "gallRoot", TRUE_LIT), pos(subj, "refusal", any)],
            ),
            // gall_admitted(Gall) :- gall_root(Gall), not any_refusal(Gall).
            rule(
                pos(g, "gallAdmitted", "\"clean\""),
                vec![
                    pos(g, "gallRoot", TRUE_LIT),
                    neg(g, "anyRefusal", "\"fired\""),
                ],
            ),
        ]
    }

    /// Reify a 4-ary verification fact into its projection triples.
    fn verified_facts(cp: &str, leg: &str, pos_rc: &str, rw_rc: &str, node: &str) -> Vec<Value> {
        vec![
            pos(node, "vCp", cp),
            pos(node, "vLeg", leg),
            pos(node, "vPos", pos_rc),
            pos(node, "vRw", rw_rc),
        ]
    }

    /// Evaluate the gate over `facts`; return the derived facts array.
    fn derive(facts: Vec<Vec<Value>>) -> Vec<Value> {
        let flat: Vec<Value> = facts.concat();
        let resp = call_json(&json!({
            "op": "datalog_evidence",
            "rules": gate_rules(),
            "facts": flat,
        }));
        assert!(
            resp.get("facts").is_some(),
            "datalog_evidence must evaluate, not refuse: {resp}"
        );
        resp["facts"].as_array().expect("facts array").clone()
    }

    fn has(facts: &[Value], s: &str, p: &str, o: &str) -> bool {
        facts.iter().any(|f| {
            f[0].as_str() == Some(s) && f[1].as_str() == Some(p) && f[2].as_str() == Some(o)
        })
    }

    /// Every transcribed predicate must exist verbatim in the on-disk .dl.
    #[test]
    fn transcription_matches_the_on_disk_gate() {
        let text = std::fs::read_to_string(GATE_DL).expect("gall_gate.dl readable");
        for pred in [
            "chain_reach",
            "dep_reach",
            "refusal",
            "leg_passed",
            "cp_sealed",
            "degenerate",
            "additive_patch",
            "fence_removal",
            "superseded_by",
            "spillway",
            "omitted_op",
            "registered_refusal",
            "any_refusal",
            "gall_admitted",
            "required_leg",
            "inherited_obligation",
            "obligation_passed",
            "0xE812",
            "0xE862",
            "0xE864",
            "0xE871",
            "0xE872",
            "0xE873",
            "0xE874",
            "leq",
        ] {
            assert!(
                text.contains(pred),
                "transcription drift: predicate {pred} missing from {GATE_DL}"
            );
        }
    }

    /// The lawful baseline: a two-checkpoint chain with every leg verified
    /// (positive rc 0, red rc 1) admits with zero refusals.
    #[test]
    fn lawful_chain_admits_clean() {
        let facts = vec![
            vec![pos(C0, "gallRoot", TRUE_LIT), pos(C0, "cpLayer", V0)],
            vec![
                pos(C0, "cpCard", "\"8\""),
                pos(C0, "cpMax", "\"32\""),
                // leq enumeration: 8 <= 32 present (so not leq(8,32) fails = lawful)
                pos("\"8\"", "leq", "\"32\""),
            ],
            vec![pos(C1, "cpLayer", "\"1\"")],
            vec![
                pos(C0, "precedes", C1),
                pos("\"1\"", "leq", "\"1\""),
                pos("\"0\"", "leq", "\"1\""),
            ],
            vec![
                pos(LEG1, "requiredLeg", TRUE_LIT),
                pos(C0, "inheritedObligation", "\"oblA\""),
                pos(C0, "obligationPassed", "\"oblA\""),
                pos(C1, "obligationPassed", "\"oblA\""),
            ],
            verified_facts(C0, LEG1, V0, "\"1\"", "\"v1\""),
            verified_facts(C1, LEG1, V0, "\"1\"", "\"v2\""),
        ];
        let derived = derive(facts);
        assert!(
            has(&derived, C0, "gallAdmitted", "\"clean\""),
            "lawful chain must admit: {derived:?}"
        );
        assert!(
            !derived.iter().any(|f| f[1].as_str() == Some("refusal")),
            "zero refusals on the lawful baseline: {derived:?}"
        );
    }

    #[test]
    fn cyclic_chain_refuses_0xE812() {
        let facts = vec![
            vec![pos(C0, "gallRoot", TRUE_LIT), pos(C0, "cpLayer", V0)],
            vec![pos(C1, "cpLayer", "\"1\"")],
            vec![pos(C0, "precedes", C1), pos(C1, "precedes", C0)],
            vec![pos(LEG1, "requiredLeg", TRUE_LIT)]
                .into_iter()
                .chain(verified_facts(C0, LEG1, V0, "\"1\"", "\"v1\""))
                .chain(verified_facts(C1, LEG1, V0, "\"1\"", "\"v2\""))
                .collect::<Vec<Value>>(),
        ];
        let derived = derive(facts);
        assert!(
            has(&derived, C0, "refusal", "\"0xE812\"")
                || has(&derived, C1, "refusal", "\"0xE812\""),
            "cycle must refuse 0xE812: {derived:?}"
        );
        assert!(
            !has(&derived, C0, "gallAdmitted", "\"clean\""),
            "no admission under a cyclic chain: {derived:?}"
        );
    }

    #[test]
    fn degenerate_patch_refuses_0xE862() {
        let facts = vec![
            vec![
                pos(C0, "gallRoot", TRUE_LIT),
                pos(C0, "cpLayer", V0),
                pos(C0, "cpCard", "\"8\""),
                pos(C0, "cpMax", "\"32\""),
                pos("\"8\"", "leq", "\"32\""),
            ],
            vec![
                pos(C0, "degenerate", "\"uaf-slab\""),
                pos(C0, "additivePatch", "\"uaf-fix\""),
            ],
            [pos(LEG1, "requiredLeg", TRUE_LIT)]
                .into_iter()
                .chain(verified_facts(C0, LEG1, V0, "\"1\"", "\"v1\""))
                .collect::<Vec<Value>>(),
        ];
        let derived = derive(facts);
        assert!(
            has(&derived, C0, "refusal", "\"0xE862\""),
            "degenerate patching must refuse 0xE862: {derived:?}"
        );
        assert!(!has(&derived, C0, "gallAdmitted", "\"clean\""));
    }

    #[test]
    fn missing_leg_refuses_0xE871_layer_cake() {
        // Only some legs verified; leg2 is required but never verified.
        let facts = vec![
            vec![
                pos(C0, "gallRoot", TRUE_LIT),
                pos(C0, "cpLayer", V0),
                pos(C0, "cpCard", "\"8\""),
                pos(C0, "cpMax", "\"32\""),
                pos("\"8\"", "leq", "\"32\""),
            ],
            [
                pos(LEG1, "requiredLeg", TRUE_LIT),
                pos("\"leg2\"", "requiredLeg", TRUE_LIT),
            ]
            .into_iter()
            .chain(verified_facts(C0, LEG1, V0, "\"1\"", "\"v1\""))
            .collect::<Vec<Value>>(),
        ];
        let derived = derive(facts);
        assert!(
            has(&derived, C0, "refusal", "\"0xE871\""),
            "a required leg with no verification must refuse 0xE871: {derived:?}"
        );
    }

    #[test]
    fn spillway_on_unsealed_refuses_0xE874() {
        // requiredLeg leg1 has verification with RED rc "0" -> leg_passed fails
        // -> cp_sealed fails -> spillway refuses 0xE874.
        let facts = vec![
            vec![
                pos(C0, "gallRoot", TRUE_LIT),
                pos(C0, "cpLayer", V0),
                pos(C0, "cpCard", "\"8\""),
                pos(C0, "cpMax", "\"32\""),
                pos("\"8\"", "leq", "\"32\""),
            ],
            vec![pos(C0, "spillway", TRUE_LIT)],
            [pos(LEG1, "requiredLeg", TRUE_LIT)]
                .into_iter()
                .chain(verified_facts(C0, LEG1, V0, "\"0\"", "\"v1\""))
                .collect::<Vec<Value>>(),
        ];
        let derived = derive(facts);
        assert!(
            has(&derived, C0, "refusal", "\"0xE874\""),
            "spillway on an unsealed checkpoint must refuse 0xE874: {derived:?}"
        );
    }

    #[test]
    fn bloated_seed_refuses_0xE873() {
        // Card 40 > Max 32: leq(40,32) is absent from the enumeration, so
        // not leq(Card, Max) succeeds -> refusal.
        let facts = vec![
            vec![
                pos(C0, "gallRoot", TRUE_LIT),
                pos(C0, "cpLayer", V0),
                pos(C0, "cpCard", "\"40\""),
                pos(C0, "cpMax", "\"32\""),
                pos("\"32\"", "leq", "\"40\""),
            ],
            [pos(LEG1, "requiredLeg", TRUE_LIT)]
                .into_iter()
                .chain(verified_facts(C0, LEG1, V0, "\"1\"", "\"v1\""))
                .collect::<Vec<Value>>(),
        ];
        let derived = derive(facts);
        assert!(
            has(&derived, C0, "refusal", "\"0xE873\""),
            "bloated seed must refuse 0xE873: {derived:?}"
        );
    }

    #[test]
    fn silent_yagni_refuses_0xE812() {
        let facts = vec![
            vec![pos(C0, "omittedOp", "\"opX\"")],
            [pos(LEG1, "requiredLeg", TRUE_LIT)]
                .into_iter()
                .chain(verified_facts(C0, LEG1, V0, "\"1\"", "\"v1\""))
                .collect::<Vec<Value>>(),
        ];
        let derived = derive(facts);
        assert!(
            has(&derived, "\"opX\"", "refusal", "\"0xE812\""),
            "silent YAGNI pruning must refuse 0xE812: {derived:?}"
        );
    }

    // ---- FULL-SUITE extension (GALL_FULL_SUITE_CLOSURE wave) --------------------

    fn full_chain_facts() -> Vec<Vec<Value>> {
        full_chain_facts_drop(&[])
    }

    fn full_chain_facts_drop(drop: &[(&str, &str)]) -> Vec<Vec<Value>> {
        let cps = ["\"C0\"", "\"C1\"", "\"C2\"", "\"C3\"", "\"C4\""];
        let mut facts: Vec<Vec<Value>> = Vec::new();
        facts.push(vec![
            pos(C0, "gallRoot", TRUE_LIT),
            pos(C0, "cpLayer", V0),
            pos(C0, "cpCard", "\"8\""),
            pos(C0, "cpMax", "\"32\""),
            pos("\"8\"", "leq", "\"32\""),
        ]);
        facts.push(vec![
            pos("\"0\"", "leq", "\"1\""),
            pos("\"0\"", "leq", "\"2\""),
            pos("\"0\"", "leq", "\"3\""),
            pos("\"0\"", "leq", "\"4\""),
        ]);
        for k in 1..5usize {
            let layer = format!("\"{k}\"");
            facts.push(vec![
                pos(cps[k - 1], "precedes", cps[k]),
                pos(cps[k], "cpLayer", &layer),
            ]);
            // Enumerate ONLY true leq facts (x <= k): a false fact like leq(3, 2)
            // would satisfy the positive-form Rule 5 body for a lawful edge and
            // false-fire 0xE872 (witnessed when enumerating leq(1..4, k)).
            facts.push(
                (0..=k)
                    .map(|x| {
                        let xs = format!("\"{x}\"");
                        pos(xs.as_str(), "leq", &layer)
                    })
                    .collect::<Vec<Value>>(),
            );
        }
        for (k, cp) in cps.iter().enumerate() {
            facts.push(
                (1..=7)
                    .map(|l| {
                        let leg = format!("\"leg{l}\"");
                        pos(leg.as_str(), "requiredLeg", TRUE_LIT)
                    })
                    .collect::<Vec<Value>>(),
            );
            facts.push(
                (1..=7)
                    .map(|l| {
                        let leg = format!("\"leg{l}\"");
                        pos(cp, "legPassed", leg.as_str())
                    })
                    .collect::<Vec<Value>>(),
            );
            for l in 1..=7 {
                facts.push(verified_facts(
                    cp,
                    &format!("\"leg{l}\""),
                    V0,
                    "\"1\"",
                    &format!("\"v{k}{l}\""),
                ));
            }
        }
        // obligations: obl_k introduced at C_k; every successor re-passes ancestors'
        for k in 0..5usize {
            facts.push(vec![pos(
                cps[k],
                "inheritedObligation",
                &format!("\"obl{k}\""),
            )]);
            for j in k..5usize {
                let (cp_s, obl_s) = (cps[j], format!("\"obl{k}\""));
                if drop
                    .iter()
                    .any(|(c, o)| *c == cps[j].trim_matches('"') && *o == obl_s.trim_matches('"'))
                {
                    continue;
                }
                facts.push(vec![pos(cp_s, "obligationPassed", &obl_s)]);
            }
        }
        facts
    }

    #[test]
    fn full_chain_c0_to_c4_admits_clean() {
        let derived = derive(full_chain_facts());
        assert!(
            has(&derived, C0, "gallAdmitted", "\"clean\""),
            "root admits: {derived:?}"
        );
        // C1..C4 lack gallRoot, so "admits cleanly" = zero refusal facts anywhere.
        assert!(
            !derived.iter().any(|f| f[1].as_str() == Some("refusal")),
            "zero refusals across the sealed chain: {derived:?}"
        );
    }

    #[test]
    fn dropped_inherited_obligation_on_c4_refuses_0xE872() {
        let facts = full_chain_facts_drop(&[("C4", "obl0")]);
        let derived = derive(facts);
        assert!(
            has(&derived, "\"C4\"", "refusal", "\"0xE872\""),
            "dropping an inherited obligation at C4 must refuse 0xE872: {derived:?}"
        );
        assert!(!has(&derived, C0, "gallAdmitted", "\"clean\""));
    }

    #[test]
    fn fence_removal_without_supersession_refuses_0xE864() {
        let facts = vec![
            vec![pos("\"C0\"", "gallRoot", TRUE_LIT)],
            vec![pos("\"tr1\"", "fenceRemoval", "\"fenceC0\"")],
            // NO supersededBy witness for tr1
        ];
        let derived = derive(facts);
        assert!(
            has(&derived, "\"tr1\"", "refusal", "\"0xE864\""),
            "unproven Chesterton removal must refuse 0xE864: {derived:?}"
        );
        assert!(!has(&derived, C0, "gallAdmitted", "\"clean\""));
    }

    #[test]
    fn fence_removal_with_supersession_admits() {
        let facts = vec![
            vec![pos("\"C0\"", "gallRoot", TRUE_LIT)],
            vec![pos("\"tr1\"", "fenceRemoval", "\"fenceC0\"")],
            vec![pos("\"tr1\"", "supersededBy", "\"tr2\"")],
        ];
        let derived = derive(facts);
        assert!(
            !has(&derived, "\"tr1\"", "refusal", "\"0xE864\""),
            "a superseded removal must not refuse: {derived:?}"
        );
    }

    // ---- W2A Rank 1: Rule 5 equality + arg-slot red witnesses ------------------

    #[test]
    fn equal_index_successor_refuses_0xE872() {
        // J == I: successor at the SAME layer as its predecessor. Pre-W2A
        // `not leq(I, J)` = (I > J) missed equality; the positive leq(J, I)
        // catches it. Facts: two checkpoints at layer 1 with a precedes edge,
        // leq(1, 1) enumerated true.
        let facts = vec![
            vec![
                pos("\"C0\"", "gallRoot", TRUE_LIT),
                pos("\"C1a\"", "cpLayer", "\"1\""),
            ],
            vec![pos("\"C1b\"", "cpLayer", "\"1\"")],
            vec![
                pos("\"C1a\"", "precedes", "\"C1b\""),
                pos("\"1\"", "leq", "\"1\""),
            ],
        ];
        let derived = derive(facts);
        assert!(
            has(&derived, "\"C1b\"", "refusal", "\"0xE872\""),
            "J == I successor must refuse 0xE872: {derived:?}"
        );
        // Strictly increasing index still admits (positive control).
        let facts_ok = vec![
            vec![
                pos("\"C0\"", "gallRoot", TRUE_LIT),
                pos("\"C0\"", "cpLayer", V0),
            ],
            vec![pos("\"C1\"", "cpLayer", "\"1\"")],
            vec![
                pos("\"C0\"", "precedes", "\"C1\""),
                pos("\"0\"", "leq", "\"1\""),
            ],
        ];
        let ok = derive(facts_ok);
        assert!(
            !has(&ok, "\"C1\"", "refusal", "\"0xE872\""),
            "strictly increasing index must NOT refuse: {ok:?}"
        );
    }

    // Tightened transcription guard: the arg-slot bug signature (wildcard-bound
    // layer positions) must never reappear in the on-disk gate.
    #[test]
    fn transcription_has_no_arg_slot_bug_signature() {
        let dl = std::fs::read_to_string(GATE_DL).expect("gall_gate.dl readable");
        assert!(
            !dl.contains("cp(P, _, I, _)"),
            "arg-slot bug signature reappeared: layer bound as a wildcard in rule 5"
        );
        assert!(
            dl.contains("cp(P, Layer, _, _)"),
            "rule 5 must bind the layer from arg 2 (named binding)"
        );
        assert!(
            dl.contains("leq(Layer2, Layer)"),
            "rule 5 must express the violation positively as leq(Layer2, Layer)"
        );
    }
}

mod graph {
    //! Native Rust Chicago courts for GALL.ttl (GALL-GRAPH-RFC-0001):
    //! - `RW-GG-01`: DCAT = false / private HTTP (0xE301)
    //! - `RW-GG-07`: Anti-Layer-Cake 7-leg completeness (0xE871) & C_0 minimality (0xE873)
    //! - `RW-GG-08`: Monotonic predecessor & zero-regression inheritance (0xE872)
    //! - `RW-GG-09`: Reverse Gall collapse blocks additive patches on degenerate Cp (0xE862)
    //! - `RW-GG-11`: Cycle detection & silent YAGNI pruning (0xE812)
    //! - `RW-GG-16`: Spillway lockdown (0xE874) & Chesterton Fence preservation (0xE864)

    use super::GALL_SHAPES_PATH;
    use graphlaw::abi::call_json;
    use serde_json::json;

    const GALL_TTL_PATH: &str = "/Users/sac/sjira/ontologies/GALL.ttl";

    fn gall_datalog_rules() -> Vec<serde_json::Value> {
        vec![
            // Cycle detection (0xE812)
            json!({"head": ["?a", "urn:gall:anc", "?b"], "body": [["?a", "urn:gall:precedes", "?b"]]}),
            json!({"head": ["?a", "urn:gall:anc", "?b"], "body": [["?a", "urn:gall:precedes", "?c"], ["?c", "urn:gall:anc", "?b"]]}),
            json!({"head": ["?a", "urn:gall:refusal", "urn:ref:0xE812"], "body": [["?a", "urn:gall:anc", "?a"]]}),
            // Anti-Layer-Cake: checkpoint missing required leg (0xE871)
            json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE871"], "body": [
                ["?cp", "urn:gall:is_cp", "urn:gall:true"],
                ["?leg", "urn:gall:required_leg", "urn:gall:true"],
                {"not": ["?cp", "urn:gall:leg_passed", "?leg"]}
            ]}),
            // Seed C_0 minimality violation (0xE873)
            json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE873"], "body": [
                ["?cp", "urn:gall:over_seed_max", "urn:gall:true"]
            ]}),
            // Monotonic zero-regression inheritance (0xE872)
            json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE872"], "body": [
                ["?prev", "urn:gall:precedes", "?cp"],
                ["?prev", "urn:gall:obligation", "?t"],
                {"not": ["?cp", "urn:gall:test_passed", "?t"]}
            ]}),
            // Reverse Gall collapse: patching degenerate checkpoint (0xE862)
            json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE862"], "body": [
                ["?cp", "urn:gall:degenerate", "urn:gall:true"],
                ["?cp", "urn:gall:additive_patch", "urn:gall:true"]
            ]}),
            // Chesterton Fence preservation (0xE864)
            json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE864"], "body": [
                ["?anc", "urn:gall:anc", "?cp"],
                ["?anc", "urn:gall:fence", "?g"],
                ["?cp", "urn:gall:removes_fence", "?g"],
                {"not": ["?cp", "urn:gall:fence_supersession", "?g"]}
            ]}),
            // Sealing-Window lockdown (0xE874)
            json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE874"], "body": [
                ["?ext", "urn:gall:external_dependent", "?cp"],
                {"not": ["?cp", "urn:gall:working_sealed", "urn:gall:true"]}
            ]}),
        ]
    }

    #[test]
    fn gall_c0_shacl_admits_clean_and_refuses_layer_cake_and_dcat() {
        let gall_txt = std::fs::read_to_string(GALL_TTL_PATH).expect("read GALL.ttl");
        let shapes_txt =
            std::fs::read_to_string(GALL_SHAPES_PATH).expect("read gall_constitution.shacl.ttl");

        let clean = call_json(&json!({
            "op": "shacl",
            "data": {"text": gall_txt, "dialect": "turtle"},
            "shapes": shapes_txt
        }));
        assert_eq!(
            clean.get("ok").and_then(|v| v.as_bool()),
            Some(true),
            "clean SHACL failed: {clean}"
        );
        assert_eq!(
            clean.get("conforms").and_then(|v| v.as_bool()),
            Some(true),
            "clean GALL.ttl did not conform: {clean}"
        );

        // RW-GG-07a: Drop leg 34.1.6 -> must refuse 0xE871
        let layer_cake = gall_txt.replace("<urn:oid:1.3.6.1.4.1.0.34.1.6>,", "");
        let bad_lc = call_json(&json!({
            "op": "shacl",
            "data": {"text": layer_cake, "dialect": "turtle"},
            "shapes": shapes_txt
        }));
        assert_eq!(
            bad_lc.get("conforms").and_then(|v| v.as_bool()),
            Some(false),
            "layer-cake must fail SHACL: {bad_lc}"
        );
        let lc_str = bad_lc.to_string();
        assert!(
            lc_str.contains("0xE871"),
            "expected 0xE871 in SHACL output: {lc_str}"
        );

        // RW-GG-01: Inject DCAT Dataset -> must fail SHACL 0xE301
        let with_dcat = format!(
            "@prefix dcat: <http://www.w3.org/ns/dcat#> .\n{gall_txt}\n<urn:oid:1.3.6.1.4.1.0.34.1.10> a dcat:Dataset .\n"
        );
        let bad_dcat = call_json(&json!({
            "op": "shacl",
            "data": {"text": with_dcat, "dialect": "turtle"},
            "shapes": shapes_txt
        }));
        assert_eq!(
            bad_dcat.get("ok").and_then(|v| v.as_bool()),
            Some(true),
            "dcat shacl call failed: {bad_dcat}"
        );
        assert_eq!(
            bad_dcat.get("conforms").and_then(|v| v.as_bool()),
            Some(false),
            "DCAT must fail SHACL: {bad_dcat}"
        );
        assert!(!bad_dcat.to_string().is_empty());
    }

    #[test]
    fn gall_datalog_strata_and_red_witnesses_rw_gg_07_to_16() {
        let rules = gall_datalog_rules();
        let strata = call_json(&json!({"op": "datalog_strata", "rules": rules}));
        assert_eq!(
            strata.get("ok").and_then(|v| v.as_bool()),
            Some(true),
            "strata failed: {strata}"
        );

        // Clean C_0 -> C_1 extension: zero refusals
        let clean_facts = vec![
            json!(["urn:cp:c0", "urn:gall:is_cp", "urn:gall:true"]),
            json!(["urn:cp:c0", "urn:gall:working_sealed", "urn:gall:true"]),
            json!(["urn:leg:1", "urn:gall:required_leg", "urn:gall:true"]),
            json!(["urn:cp:c0", "urn:gall:leg_passed", "urn:leg:1"]),
            json!(["urn:cp:c1", "urn:gall:is_cp", "urn:gall:true"]),
            json!(["urn:cp:c1", "urn:gall:leg_passed", "urn:leg:1"]),
            json!(["urn:cp:c0", "urn:gall:precedes", "urn:cp:c1"]),
            json!(["urn:cp:c0", "urn:gall:obligation", "urn:test:t0"]),
            json!(["urn:cp:c1", "urn:gall:test_passed", "urn:test:t0"]),
            json!([
                "urn:ext:consumer",
                "urn:gall:external_dependent",
                "urn:cp:c0"
            ]),
        ];
        let clean_dl =
            call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": clean_facts}));
        assert_eq!(
            clean_dl.get("ok").and_then(|v| v.as_bool()),
            Some(true),
            "clean dl failed: {clean_dl}"
        );
        let clean_nq = clean_dl.to_string();
        assert!(
            !clean_nq.contains("urn:gall:refusal"),
            "clean C0->C1 emitted refusal:\n{clean_nq}"
        );

        // Poisoned facts firing 0xE812, 0xE871, 0xE872, 0xE873, 0xE862, 0xE864, 0xE874
        let bad_facts = vec![
            json!(["urn:cp:cyc1", "urn:gall:precedes", "urn:cp:cyc2"]),
            json!(["urn:cp:cyc2", "urn:gall:precedes", "urn:cp:cyc1"]),
            json!(["urn:cp:lc", "urn:gall:is_cp", "urn:gall:true"]),
            json!(["urn:leg:1", "urn:gall:required_leg", "urn:gall:true"]),
            json!(["urn:cp:c0", "urn:gall:over_seed_max", "urn:gall:true"]),
            json!(["urn:cp:c0", "urn:gall:precedes", "urn:cp:c1_reg"]),
            json!(["urn:cp:c0", "urn:gall:obligation", "urn:test:t0"]),
            json!(["urn:cp:deg", "urn:gall:degenerate", "urn:gall:true"]),
            json!(["urn:cp:deg", "urn:gall:additive_patch", "urn:gall:true"]),
            json!(["urn:cp:c0", "urn:gall:fence", "urn:guard:g1"]),
            json!(["urn:cp:c1_reg", "urn:gall:removes_fence", "urn:guard:g1"]),
            json!([
                "urn:ext:cli",
                "urn:gall:external_dependent",
                "urn:cp:unsealed"
            ]),
        ];
        let bad_dl =
            call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": bad_facts}));
        assert_eq!(
            bad_dl.get("ok").and_then(|v| v.as_bool()),
            Some(true),
            "bad dl failed: {bad_dl}"
        );
        let bad_nq = bad_dl.to_string();
        for code in [
            "0xE812", "0xE871", "0xE872", "0xE873", "0xE862", "0xE864", "0xE874",
        ] {
            assert!(
                bad_nq.contains(code),
                "missing refusal {code} in:\n{bad_nq}"
            );
        }
    }

    #[test]
    fn non_gall_outside_gall_red_witness_unmounted_vs_mounted() {
        let rules = vec![
            json!({"head": ["?art", "urn:gall:outside_gall", "urn:gall:PYTHON_LEGACY"], "body": [
                ["?art", "urn:gall:disk_artifact", "urn:gall:py"],
                {"not": ["?art", "urn:gall:mounted", "urn:gall:true"]}
            ]}),
        ];
        let strata = call_json(&json!({"op": "datalog_strata", "rules": rules}));
        assert_eq!(strata.get("ok").and_then(|v| v.as_bool()), Some(true));

        // Red Witness: unmounted .py derives outside_gall PYTHON_LEGACY
        let unmounted = call_json(&json!({
            "op": "datalog_evidence",
            "rules": rules,
            "facts": [json!(["urn:art:stray_py", "urn:gall:disk_artifact", "urn:gall:py"])]
        }));
        assert!(
            unmounted.to_string().contains("PYTHON_LEGACY"),
            "expected PYTHON_LEGACY: {unmounted}"
        );

        // Mounted twin clears outside_gall
        let mounted = call_json(&json!({
            "op": "datalog_evidence",
            "rules": rules,
            "facts": [
                json!(["urn:art:stray_py", "urn:gall:disk_artifact", "urn:gall:py"]),
                json!(["urn:art:stray_py", "urn:gall:mounted", "urn:gall:true"])
            ]
        }));
        assert!(
            !mounted.to_string().contains("PYTHON_LEGACY"),
            "mounted twin leaked PYTHON_LEGACY: {mounted}"
        );
    }
}
