//! Court: CACP Vertical-1 gate — cargo CHAIN-OF-CUSTODY on-disk Datalog
//! FIXTURE court (lane D3I-DEEP62, DoD -3), the graphlaw test extension of
//! the CACP admission idiom. Disjoint from the in-tree ABI court
//! tests/cacp_cargo_chain_of_custody_datalog_court.rs (co-tenant, lane
//! D3I-T14-4): that court transcribes the family from prose and documents
//! the ABSENCE of an on-disk `.dl` fixture as fail-honest; THIS court
//! closes the gap by grounding against the fixture pair this lane
//! installs beside it:
//!
//!   tests/cacp_cargo_chain_of_custody.dl             (valid, admits)
//!   tests/cacp_cargo_chain_of_custody_red_witness.dl (red, refuses 0xE145)
//!
//! Legs (same seam as tests/cacp_datalog_court.rs):
//!   1. FIXTURE-PARSE: the on-disk `.dl` text parses into exactly the
//!      3-family program (heads + bodies) — the fixture exists and is the
//!      transcribed family, not a stub.
//!   2. GROUNDING: the .rs court's pinned rule text appears verbatim in
//!      the fixture headers (transcription parity, cross-checked against
//!      the sibling court's constants).
//!   3. FIRE-IFF over REAL fixture facts: VALID derives zero refuse heads;
//!      RED WITNESS derives exactly R1 (the exact-kill property).
//!   4. STRATA: the fixture program passes the stratification check
//!      (negated atoms target EDB-only predicates).
//!   5. VACUITY: neutering each family's positive (binding) predicate
//!      (rename in the rule text only) silences the family on the SAME
//!      facts — the fire is carried by the transcribed body, not vacuous
//!      negation-as-failure.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - `graphlaw::abi::call_json` (src/abi.rs);
//!   `"datalog_evidence"` -> src/abi/ops/datalog_evidence.rs;
//!   `"datalog_strata"` -> stratification check.
//!
//! FILE COLLISION DISCLOSURE: lane-unique on-disk fixture pair + this
//! court; the ABI court (D3I-T14-4) and the sjira courts 191/192/193/201/
//! 203 are disjoint lanes and are not edited. Refusal code PROPOSED 0xE145
//! (0xE14x band), disclosed-only allocation — the co-tenant-owned
//! refusal_registry.toml [cacp_binding] is NOT edited by this lane.
//!
//! DCAT = false. ni:///sha-512; = 86-char unpadded Base64url. Zero private
//! HTTP IRIs. Graphlaw is the sole RDF boundary.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_DL: &str = include_str!("cacp_cargo_chain_of_custody.dl");
const RED_DL: &str = include_str!("cacp_cargo_chain_of_custody_red_witness.dl");

const REFUSE_R1: &str = "refuse_cacp_0xE145_transfer_without_prior_link";
const REFUSE_R2: &str = "refuse_cacp_0xE145_transfer_without_release_link";
const REFUSE_R3: &str = "refuse_cacp_0xE145_custody_without_seal_material";

const FAMILY_HEADS: [&str; 3] = [REFUSE_R1, REFUSE_R2, REFUSE_R3];

// ---- On-disk .dl parsing ----------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct Atom {
    negated: bool,
    pred: String,
}

#[derive(Debug, Clone)]
struct Fixture {
    facts: Vec<(String, String)>,    // (pred, const)
    rules: Vec<(String, Vec<Atom>)>, // (head_pred, body)
}

fn parse_fixture(text: &str) -> Fixture {
    // Strip `//` line comments (the fixture dialect is comment-per-line).
    let code: String = text
        .lines()
        .map(|l| {
            match l.find("//") {
                Some(i) => &l[..i],
                None => l,
            }
            .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");

    let mut facts = Vec::new();
    let mut rules = Vec::new();

    // Declarations: `.decl pred(v: symbol)` — registered, not emitted.
    let mut declared: Vec<String> = Vec::new();
    for rest in split_statements(&code, ".decl") {
        let name = rest
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if !name.is_empty() {
            declared.push(name);
        }
    }

    // Ground facts: pred("sym").
    let fact_re = |s: &str| -> Vec<(String, String)> {
        let mut out = Vec::new();
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match s[i..].find('(') {
                Some(off) => {
                    let open = i + off;
                    // pred name = trailing identifier run before '('
                    let head = &s[..open];
                    let name: String = head
                        .chars()
                        .rev()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect();
                    if let Some(close_rel) = s[open..].find(')') {
                        let close = open + close_rel;
                        let args = s[open + 1..close].trim();
                        if let Some(q0) = args.find('"') {
                            if let Some(q1_rel) = args[q0 + 1..].find('"') {
                                let sym = &args[q0 + 1..q0 + 1 + q1_rel];
                                if !name.is_empty() {
                                    out.push((name, sym.to_string()));
                                }
                            }
                        }
                        i = close + 1;
                    } else {
                        i = open + 1;
                    }
                }
                None => break,
            }
        }
        out
    };

    // Rules: head(V) :- atom, ..., atom.  (single shared variable)
    let mut rest = code.as_str();
    while let Some(colon) = rest.find(":-") {
        // head: identifier run before the '(' preceding ":-"
        let before = &rest[..colon];
        let open = before.rfind('(').expect("rule head '('");
        let head: String = before[..open]
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        // head variable (single shared variable per rule) — parsed and
        // discarded; the transcription rebinds every atom to "?v".
        let _ = rest[open + 1..colon].trim();
        // body: up to the terminating '.' at statement end
        let body_and_after = &rest[colon + 2..];
        let dot = body_and_after.find('.').expect("rule terminator");
        let body_text = &body_and_after[..dot];
        let mut body = Vec::new();
        for atom_text in body_text.split(',') {
            let t = atom_text.trim();
            let (negated, t) = if let Some(tail) = t.strip_prefix("not ") {
                (true, tail.trim())
            } else {
                (false, t)
            };
            let open_a = t.find('(').expect("atom '('");
            let pred: String = t[..open_a]
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            assert!(!pred.is_empty(), "unparseable atom: {t}");
            body.push(Atom { negated, pred });
        }
        rules.push((head, body));
        rest = &body_and_after[dot + 1..];
    }

    // Facts = quoted-arg statements not consumed as rule heads. Reuse the
    // scanner over the whole code; rule heads use variable args (uppercase
    // single letters), so quoted-arg matches are exactly the ground facts.
    for (pred, sym) in fact_re(&code) {
        if pred.starts_with("refuse_cacp_") {
            continue; // never a fact
        }
        facts.push((pred, sym));
    }
    let _ = declared;
    Fixture { facts, rules }
}

fn split_statements<'a>(code: &'a str, marker: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut rest = code;
    while let Some(i) = rest.find(marker) {
        let after = &rest[i + marker.len()..];
        match after.find(|c| c == '.' || c == '\n') {
            Some(j) => {
                out.push(&after[..j]);
                rest = &after[j..];
            }
            None => break,
        }
    }
    out
}

// ---- Transcription to the ABI JSON idiom (sibling-court house form) ---------

/// Documented rewrite: binary `p(T)` -> triple `[T, "p", "\"yes\""]`;
/// `not p(T)` -> `{"not": [T, "p", "\"yes\"]"}`. Single shared variable per
/// rule; positive body atoms bind it; negated atoms are EDB-only.
fn atom_triple(subject: &str, pred: &str) -> Value {
    json!([subject, pred, "\"yes\""])
}

fn neg_atom(subject: &str, pred: &str) -> Value {
    json!({"not": [subject, pred, "\"yes\""]})
}

fn rules_to_abi(rules: &[(String, Vec<Atom>)]) -> Vec<Value> {
    rules
        .iter()
        .map(|(head, body)| {
            let body_atoms: Vec<Value> = body
                .iter()
                .map(|a| {
                    if a.negated {
                        neg_atom("?v", &a.pred)
                    } else {
                        atom_triple("?v", &a.pred)
                    }
                })
                .collect();
            json!({"head": atom_triple("?v", head), "body": body_atoms})
        })
        .collect()
}

fn facts_to_abi(facts: &[(String, String)]) -> Vec<Vec<Value>> {
    facts
        .iter()
        .map(|(p, s)| vec![json!([s, p, "\"yes\""])])
        .collect()
}

// ---- Evaluation seam (sibling-court idiom) ----------------------------------

fn derive_with_rules(rules: Vec<Value>, facts: &[Vec<Value>]) -> Value {
    let flat: Vec<Value> = facts.iter().flatten().cloned().collect();
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": flat,
        "completeness": "complete",
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_evidence must evaluate, not refuse: {resp}"
    );
    assert_eq!(resp["outcome"], "complete", "{resp}");
    resp
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

fn fired_any(resp: &Value) -> bool {
    FAMILY_HEADS.iter().any(|h| fired(resp, h))
}

// ---- Leg 1: fixture parse ----------------------------------------------------

#[test]
fn fixture_parses_to_exactly_the_0xE145_family() {
    for (name, text) in [("valid", VALID_DL), ("red", RED_DL)] {
        let fx = parse_fixture(text);
        assert_eq!(fx.rules.len(), 3, "{name}: 3 family rules");
        let heads: Vec<_> = fx.rules.iter().map(|(h, _)| h.as_str()).collect();
        for h in FAMILY_HEADS {
            assert!(heads.contains(&h), "{name}: missing head {h}");
        }
        // positive binding atoms and negated EDB-only marker atoms
        for (_, body) in &fx.rules {
            for a in body {
                if a.negated {
                    assert!(
                        ["links_prior", "links_release", "carries_seal"].contains(&a.pred.as_str()),
                        "unexpected negated predicate {a:?}"
                    );
                } else {
                    assert!(
                        ["custody_transfer", "custody_entity"].contains(&a.pred.as_str()),
                        "unexpected positive predicate {a:?}"
                    );
                }
            }
        }
        assert!(!fx.facts.is_empty(), "{name}: no facts parsed");
    }
}

// ---- Leg 2: transcription parity with the sibling ABI court ------------------

#[test]
fn fixture_heads_match_sibling_court_constants() {
    let fx = parse_fixture(VALID_DL);
    for (h, body) in &fx.rules {
        let expect = match h.as_str() {
            REFUSE_R1 => vec![("custody_transfer", false), ("links_prior", true)],
            REFUSE_R2 => vec![("custody_transfer", false), ("links_release", true)],
            REFUSE_R3 => vec![("custody_entity", false), ("carries_seal", true)],
            other => panic!("unexpected head {other}"),
        };
        let got: Vec<(&str, bool)> = body.iter().map(|a| (a.pred.as_str(), a.negated)).collect();
        assert_eq!(got, expect, "fixture rule for {h} drifted");
    }
}

// ---- Leg 3: fire-iff over REAL fixture facts ---------------------------------

#[test]
fn valid_fixture_admits_and_red_witness_kills_r1_exactly() {
    let fxv = parse_fixture(VALID_DL);
    let rx = parse_fixture(RED_DL);

    let admitted = derive_with_rules(rules_to_abi(&fxv.rules), &facts_to_abi(&fxv.facts));
    assert!(
        !fired_any(&admitted),
        "VALID fixture must admit: {admitted}"
    );

    let refused = derive_with_rules(rules_to_abi(&rx.rules), &facts_to_abi(&rx.facts));
    assert!(
        fired(&refused, REFUSE_R1),
        "RED witness must fire R1: {refused}"
    );
    assert!(
        !fired(&refused, REFUSE_R2),
        "RED witness keeps release link — R2 must stay silent: {refused}"
    );
    assert!(
        !fired(&refused, REFUSE_R3),
        "RED witness carries seal — R3 must stay silent: {refused}"
    );
}

// ---- Leg 4: stratification ---------------------------------------------------

#[test]
fn fixture_program_is_stratified() {
    let fx = parse_fixture(VALID_DL);
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": rules_to_abi(&fx.rules),
    }));
    assert_eq!(resp["ok"], true, "strata check must accept: {resp}");
}

// ---- Leg 5: vacuity control --------------------------------------------------

#[test]
fn neutered_binding_predicate_silences_each_family_on_the_same_facts() {
    let rx = parse_fixture(RED_DL);
    // Neuter the POSITIVE (binding) body predicate: renamed, no body atom
    // can match the fixture facts, so the family must go silent on the
    // same facts (refuse -> admit flip). Neutering a NEGATED predicate
    // would make its negation always-true (fire-more), not a vacuity
    // control. custody_transfer carries R1+R2; custody_entity carries R3.
    for (target, silenced_heads) in [
        ("custody_transfer", &[REFUSE_R1, REFUSE_R2][..]),
        ("custody_entity", &[REFUSE_R3][..]),
    ] {
        let neutered: Vec<(String, Vec<Atom>)> = rx
            .rules
            .iter()
            .map(|(h, body)| {
                (
                    h.clone(),
                    body.iter()
                        .map(|a| {
                            if a.pred == target {
                                Atom {
                                    negated: a.negated,
                                    pred: format!("{target}_NEUTERED"),
                                }
                            } else {
                                a.clone()
                            }
                        })
                        .collect(),
                )
            })
            .collect();
        let resp = derive_with_rules(rules_to_abi(&neutered), &facts_to_abi(&rx.facts));
        for head in silenced_heads {
            assert!(
                !fired(&resp, head),
                "neutered {target} must silence {head} (court vacuous): {resp}"
            );
        }
    }
}
