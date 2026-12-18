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
    facts
        .iter()
        .any(|f| f[0].as_str() == Some(s) && f[1].as_str() == Some(p) && f[2].as_str() == Some(o))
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
        has(&derived, C0, "refusal", "\"0xE812\"") || has(&derived, C1, "refusal", "\"0xE812\""),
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
    let dl = std::fs::read_to_string("/Users/sac/sjira/rules/gall/gall_gate.dl")
        .expect("gall_gate.dl readable");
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
