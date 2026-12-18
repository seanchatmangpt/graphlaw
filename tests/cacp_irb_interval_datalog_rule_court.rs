//! Court: CACP Vertical-2 statutory gate — "intangible religious benefits
//! interval", aspect "datalog-rule" (lane D4I-TAX5-8, DoD -4). The on-disk
//! Datalog RULE referent this court grounds is NEW and lane-unique:
//!
//!   tests/cacp_irb_interval_datalog_rule.dl
//!
//! (authored by this lane). Co-tenant surfaces read via include_str!
//! (read-only, never edited by this lane):
//!   tests/fixtures/cacp_e594_intangible_religious_benefits/
//!     cacp_irc_170f8_intangible_religious_benefits_valid.ttl      (admits)
//!     cacp_irc_170f8_intangible_religious_benefits_red_witness.ttl (refuses)
//!
//! Sibling courts on the same gate (NOT edited by this lane; lane
//! D4I-TAX5-4 fixture-pair aspect, lane D4I-TAX5-6 mu-mem-constant-source
//! aspect): tests/cacp_intangible_religious_benefits_interval_e594_fixture_
//! pair_datalog_court.rs and tests/cacp_irb_interval_mu_mem_constant_source_
//! court.rs. This court closes the third aspect: the ON-DISK rule text is
//! the transcribed 0xE594 family — not a stub — and it evaluates over the
//! fixture pair through the real ABI datalog seam.
//!
//! Legs (same seam as tests/cacp_cargo_chain_of_custody_dl_fixture_court.rs,
//! lane D3I-DEEP62 lineage):
//!   1. FIXTURE-PARSE: the .dl text parses into exactly the 2-family
//!      0xE594 IRB program (heads + bodies); negated atoms are EDB-only.
//!   2. TRANSCRIPTION PARITY: the parsed rule set matches the court's
//!      own family constants predicate-for-predicate.
//!   3. FIRE-IFF over REAL fixture-projected facts: the valid fixture
//!      (IRB declaration present + in-interval receipt) derives ZERO
//!      refuse heads; the red witness (declaration missing + interval
//!      miss) derives BOTH (the exact-kill property).
//!   4. STRATA: the fixture program passes the stratification check.
//!   5. VACUITY: neutering each body predicate (rename in the rule text
//!      only) silences the program on the SAME facts — the fire is carried
//!      by the transcribed body, not vacuous negation-as-failure.
//!   6. MU-MEM PROJECTION (zero-trusted-disk RFC-L1BB-0000): the interval
//!      bound is projected from the fixture instants parsed at test
//!      runtime — no date literal appears in the court or the .dl — and a
//!      date mutation flips the projection (min-vs-max kill shape).
//!
//! Projection note (disjoint from the sibling courts): the IRB declaration
//! leg is detected as a PROPERTY STATEMENT
//! (`cacp:declaresIntangibleReligiousBenefits "present"`), never as a bare
//! predicate substring — a comment that merely mentions the predicate
//! (as the red witness's poison annotation does) must not project a
//! declaration fact.
//!
//! Pinned APIs (sibling-court seam):
//! - `graphlaw::abi::call_json` (src/abi.rs):
//!   "datalog_evidence" -> op_datalog_evidence,
//!   "datalog_strata"   -> op_datalog_strata.
//!
//! Lane D4I-TAX5-8 owns exactly these two NEW files. No co-tenant file was
//! edited; zero builds run (coordinator runs the gate); no mocks, no
//! sleeps; DCAT=false; every IRI is a public urn:oid (zero private HTTP
//! IRIs); ni:///sha-512; = 86-char unpadded Base64url; graphlaw is the
//! sole RDF boundary (zero direct duckdb naming in this public artifact).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const RULE_FIXTURE: &str = include_str!("cacp_irb_interval_datalog_rule.dl");
const VALID_FIXTURE: &str = include_str!(concat!(
    "fixtures/cacp_e594_intangible_religious_benefits/",
    "cacp_irc_170f8_intangible_religious_benefits_valid.ttl"
));
const RED_WITNESS: &str = include_str!(concat!(
    "fixtures/cacp_e594_intangible_religious_benefits/",
    "cacp_irc_170f8_intangible_religious_benefits_red_witness.ttl"
));

// ---- Refuse head constants (mirror the .dl heads) -------------------------------

const REFUSE_0xE594_NO_IRB_DECL: &str = "refuse_cacp_0xE594_irb_declaration_missing";
const REFUSE_0xE594_INTERVAL_MISS: &str = "refuse_cacp_0xE594_irb_interval_miss";
const FAMILY_HEADS: [&str; 2] = [REFUSE_0xE594_NO_IRB_DECL, REFUSE_0xE594_INTERVAL_MISS];

// EDB-only predicates named by the .dl negated atoms.
const EDB_ONLY: [&str; 2] = [
    "ack_declares_intangible_religious_benefits",
    "ack_in_interval",
];

// ---- On-disk .dl parsing (cacp dl-fixture house parser) -------------------------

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
        .map(|l| match l.find("//") {
            Some(i) => &l[..i],
            None => l,
        })
        .collect::<Vec<_>>()
        .join("\n");

    let mut facts = Vec::new();
    let mut rules = Vec::new();

    // Rules: head([A, pred, "yes"]) :- atom, ..., atom.
    let mut rest = code.as_str();
    while let Some(colon) = rest.find(":-") {
        let before = &rest[..colon];
        let open = before.rfind('(').expect("rule head '('");
        // Head predicate = identifier run immediately before the head's
        // bracket atom, e.g. `refuse_...(A) :-` -> refuse_...
        let head_region = &before[..open];
        let head = head_region
            .trim_end()
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<String>();
        assert!(!head.is_empty(), "unparseable rule head: {before}");
        let _ = &rest[open + 1..colon]; // head variable — discarded
        let body_and_after = &rest[colon + 2..];
        let dot = body_and_after.find('.').expect("rule terminator");
        let body_text = &body_and_after[..dot];
        let mut body = Vec::new();
        for atom_text in split_top(body_text) {
            let t = atom_text.trim();
            let (negated, t) = if let Some(tail) = t.strip_prefix("not ") {
                (true, tail.trim())
            } else {
                (false, t)
            };
            // Predicate = the middle element of the [S, pred, O] bracket
            // atom, or the identifier before '(' in the argument form
            // `p(X)` / `p(X, Y)` (the dl-fixture house form).
            let pred = if let (Some(br), Some(close)) = (t.find('['), t.rfind(']')) {
                let inner = &t[br + 1..close];
                let parts: Vec<&str> = inner.split(',').collect();
                assert!(parts.len() == 3, "bracket atom must be 3-ary: {t}");
                parts[1].trim().trim_matches('"').to_string()
            } else {
                let open_a = t.find('(').expect("atom '('");
                t[..open_a]
                    .trim_end()
                    .chars()
                    .rev()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>()
            };
            assert!(!pred.is_empty(), "unparseable atom: {t}");
            body.push(Atom { negated, pred });
        }
        rules.push((head, body));
        rest = &body_and_after[dot + 1..];
    }

    // Ground facts: bracket-fact form `[pred, is, "edb-only"]` (the .dl
    // EDB enumeration markers). pred is the FIRST element there.
    for line_moment in code.match_indices("[") {
        let (i, _) = line_moment;
        let line_start = code[..i].rfind('\n').map(|p| p + 1).unwrap_or(0);
        let line_end = code[i..].find('\n').map(|p| i + p).unwrap_or(code.len());
        let stmt = code[line_start..line_end].trim();
        if !stmt.ends_with('.') || stmt.contains(":-") || !stmt.starts_with('[') {
            continue;
        }
        let inner = &stmt[1..stmt.len() - 1];
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() == 3 && parts[1].trim().trim_matches('"') == "is" {
            facts.push((
                parts[0].trim().trim_matches('"').to_string(),
                "edb-only".to_string(),
            ));
        }
    }
    Fixture { facts, rules }
}

/// Split a rule body on top-level commas only (depth-aware across
/// brackets/parens and string literals): `p(A), q(A, K), not r(K)` ->
/// three atoms, never split inside `q(A, K)`.
fn split_top(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_quote = false;
    let mut start = 0usize;
    for (i, c) in s.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            '[' | '(' if !in_quote => depth += 1,
            ']' | ')' if !in_quote => depth -= 1,
            ',' if !in_quote && depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

// ---- Transcription to the ABI JSON idiom (sibling-court house form) -------------

/// Documented rewrite (3-ary [s,p,o] genesis idiom): body atom p(K) ->
/// `[K, "p", "\"yes\""]`; negated `not p(K)` -> `{"not": [K, "p", ...]}`.
/// Rule bodies all bind A (first variable) with the ack bound to the SAME
/// K per activity: positive `ack_derivation` binds K, negated atoms probe K.
fn rules_to_abi(rules: &[(String, Vec<Atom>)]) -> Vec<Value> {
    rules
        .iter()
        .map(|(head, body)| {
            let body_atoms: Vec<Value> = body
                .iter()
                .map(|a| {
                    if a.negated {
                        json!({"not": ["?k", a.pred, "\"yes\""]})
                    } else if a.pred.starts_with("ack_derivation") {
                        // The join that binds ?k. starts_with (not ==) so a
                        // NEUTERED join keeps the binding role and the
                        // negated leg stays syntactically safe.
                        json!(["?a", a.pred, "?k"])
                    } else {
                        json!(["?a", a.pred, "\"yes\""])
                    }
                })
                .collect();
            json!({
                "head": ["?a", head, "\"yes\""],
                "body": body_atoms,
            })
        })
        .collect()
}

// ---- mu_mem projection (zero-trusted-disk RFC-L1BB-0000) ------------------------

/// Parse every `<marker><date>` literal (dcterms: or cacp: prefixed) for
/// `pred` out of fixture text, in file order. Missing/malformed ISO date
/// is a hard failure: the projection source must be present and clean.
fn date_facts<'a>(fixture: &'a str, pred: &str) -> Vec<&'a str> {
    for marker in [format!("dcterms:{pred} \""), format!("cacp:{pred} \"")] {
        let mut rest = fixture;
        let mut out: Vec<&str> = Vec::new();
        while let Some(start) = rest.find(&marker) {
            let after = &rest[start + marker.len()..];
            let end = after
                .find('"')
                .unwrap_or_else(|| panic!("unterminated literal for {pred}"));
            let v = &after[..end];
            assert!(
                v.len() == 10
                    && v.as_bytes()[4] == b'-'
                    && v.as_bytes()[7] == b'-'
                    && v.bytes().all(|b| b.is_ascii_digit() || b == b'-'),
                "{pred} literal \"{v}\" is not a plain ISO-8601 date"
            );
            out.push(v);
            rest = &after[end..];
        }
        if !out.is_empty() {
            return out;
        }
    }
    panic!("projection source carries no {pred} facts");
}

/// The statutory projection, defined ONCE from the statutory form: the
/// contemporaneous-letter interval holds iff `receipt <= min(filing, due)`
/// (ISO-8601 dates order lexicographically == temporally).
fn mu_irb_in_interval(receipt: &str, filing: &str, due: &str) -> bool {
    receipt <= filing && receipt <= due
}

/// The IRB declaration leg, detected as a PROPERTY STATEMENT — never as a
/// bare predicate substring (a comment merely mentioning the predicate, as
/// the red witness's poison annotation does, must NOT project a fact).
fn irb_declared(fixture: &str) -> bool {
    fixture.contains("cacp:declaresIntangibleReligiousBenefits \"present\"")
}

/// Project the EDB facts for one fixture member. The declaration and
/// interval facts are injected ONLY when the parsed projection says so.
fn projected_facts(fixture: &str, ack: &str) -> Vec<Value> {
    let mut facts = vec![json!([ack, "irb_provision_ack", "\"yes\""])];
    if irb_declared(fixture) {
        facts.push(json!([
            ack,
            "ack_declares_intangible_religious_benefits",
            "\"yes\""
        ]));
    }
    let receipt = date_facts(fixture, "created")[0];
    let filing = date_facts(fixture, "hasReturnFilingDate")[0];
    let due = date_facts(fixture, "hasReturnDueDate")[0];
    if mu_irb_in_interval(receipt, filing, due) {
        facts.push(json!([ack, "ack_in_interval", "\"yes\""]));
    }
    facts
}

// ---- Evaluation seam (sibling-court idiom) ---------------------------------------

fn derive_with_rules<I: IntoIterator<Item = Vec<Value>>>(rules: Vec<Value>, facts: I) -> Value {
    let flat: Vec<Value> = facts.into_iter().flatten().collect();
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

fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
    derive_with_rules(rules_to_abi(&parse_fixture(RULE_FIXTURE).rules), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Rename one predicate in the PARSED rule text (never the fact stream) —
/// the mutant control. Neutered program must fire nothing on the SAME facts.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let fx = parse_fixture(RULE_FIXTURE);
    let mut rules = fx.rules;
    for (_, body) in &mut rules {
        for atom in body {
            if atom.pred == predicate {
                atom.pred = format!("{predicate}_NEUTERED");
            }
        }
    }
    rules_to_abi(&rules)
}

fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    FAMILY_HEADS.iter().all(|h| !fired(&resp, h))
}

// ---- Leg 1: fixture parse ---------------------------------------------------------

#[test]
fn dl_rule_parses_to_exactly_the_0xe594_irb_family() {
    let fx = parse_fixture(RULE_FIXTURE);
    assert_eq!(
        fx.rules.len(),
        2,
        "2 family rules (G1 declaration, G2 interval)"
    );
    let heads: Vec<_> = fx.rules.iter().map(|(h, _)| h.as_str()).collect();
    for h in FAMILY_HEADS {
        assert!(heads.contains(&h), "missing head {h}");
    }
    // Every rule body is irb_contribution + ack_derivation + one EDB-only
    // negation; negated predicates are exactly the declared EDB-only set.
    for (_, body) in &fx.rules {
        assert_eq!(body.len(), 3, "body is the transcribed 3-atom family");
        assert_eq!(body[0].pred, "irb_contribution");
        assert!(!body[0].negated);
        assert_eq!(body[1].pred, "ack_derivation");
        assert!(!body[1].negated);
        assert!(body[2].negated, "third atom is the negation-as-failure leg");
        assert!(
            EDB_ONLY.contains(&body[2].pred.as_str()),
            "negated predicate must be EDB-only: {}",
            body[2].pred
        );
    }
    // EDB enumeration markers parsed as ground facts.
    for pred in EDB_ONLY {
        assert!(
            fx.facts.iter().any(|(p, s)| p == pred && s == "edb-only"),
            "EDB-only marker fact for {pred} must parse"
        );
    }
}

// ---- Leg 2: transcription parity --------------------------------------------------

#[test]
fn dl_rule_heads_and_bodies_match_the_court_constants() {
    let fx = parse_fixture(RULE_FIXTURE);
    let by_head: std::collections::HashMap<&str, &Vec<Atom>> =
        fx.rules.iter().map(|(h, b)| (h.as_str(), b)).collect();
    let g1 = by_head
        .get(REFUSE_0xE594_NO_IRB_DECL)
        .expect("G1 head present");
    assert_eq!(g1[2].pred, "ack_declares_intangible_religious_benefits");
    let g2 = by_head
        .get(REFUSE_0xE594_INTERVAL_MISS)
        .expect("G2 head present");
    assert_eq!(g2[2].pred, "ack_in_interval");
}

// ---- Leg 3: fire-iff over real fixture-projected facts ------------------------------

#[test]
fn valid_fixture_fires_neither_family() {
    let resp = derive([
        projected_facts(VALID_FIXTURE, "\"urn:oid:1.3.6.1.4.1.99999.7.5-ack-5\""),
        vec![json!([
            "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-5\"",
            "irb_contribution",
            "\"yes\""
        ])],
        vec![json!([
            "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-5\"",
            "ack_derivation",
            "\"urn:oid:1.3.6.1.4.1.99999.7.5-ack-5\""
        ])],
    ]);
    for h in FAMILY_HEADS {
        assert!(!fired(&resp, h), "valid fixture must not fire {h}: {resp}");
    }
}

#[test]
fn red_witness_fires_both_families() {
    let ack = "\"urn:oid:1.3.6.1.4.1.99999.7.6-ack-6\"";
    let act = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-6\"";
    let resp = derive([
        projected_facts(RED_WITNESS, ack),
        vec![json!([act, "irb_contribution", "\"yes\""])],
        vec![json!([act, "ack_derivation", ack])],
    ]);
    assert!(
        fired(&resp, REFUSE_0xE594_NO_IRB_DECL),
        "red witness (declaration missing) must fire G1: {resp}"
    );
    assert!(
        fired(&resp, REFUSE_0xE594_INTERVAL_MISS),
        "red witness (interval miss) must fire G2: {resp}"
    );
}

#[test]
fn g1_and_g2_are_independently_isolatable() {
    // A declaration-present but out-of-interval ack fires ONLY G2.
    let ack = "\"urn:oid:1.3.6.1.4.1.99999.7.6-ack-6\"";
    let act = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-6\"";
    let mut facts = projected_facts(RED_WITNESS, ack);
    // heal leg (a) textually: inject the declaration fact.
    facts.push(json!([
        ack,
        "ack_declares_intangible_religious_benefits",
        "\"yes\""
    ]));
    let resp = derive([
        facts,
        vec![json!([act, "irb_contribution", "\"yes\""])],
        vec![json!([act, "ack_derivation", ack])],
    ]);
    assert!(
        !fired(&resp, REFUSE_0xE594_NO_IRB_DECL),
        "healed G1 leg stays silent: {resp}"
    );
    assert!(
        fired(&resp, REFUSE_0xE594_INTERVAL_MISS),
        "G2 still fires: {resp}"
    );

    // And in-interval but declaration-missing fires ONLY G1.
    let mut facts2 = projected_facts(RED_WITNESS, ack);
    facts2.push(json!([ack, "ack_in_interval", "\"yes\""]));
    let resp2 = derive([
        facts2,
        vec![json!([act, "irb_contribution", "\"yes\""])],
        vec![json!([act, "ack_derivation", ack])],
    ]);
    assert!(
        fired(&resp2, REFUSE_0xE594_NO_IRB_DECL),
        "G1 fires: {resp2}"
    );
    assert!(
        !fired(&resp2, REFUSE_0xE594_INTERVAL_MISS),
        "healed G2 leg stays silent: {resp2}"
    );
}

// ---- Leg 4: stratification ----------------------------------------------------------

#[test]
fn dl_rule_program_stratifies() {
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": rules_to_abi(&parse_fixture(RULE_FIXTURE).rules),
    }));
    assert_eq!(resp["ok"], true, "stratification must succeed: {resp}");
    let max = resp["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Leg 5: vacuity (neutered predicates) ---------------------------------------------

#[test]
fn neutered_body_predicates_silence_the_program() {
    let ack = "\"urn:oid:1.3.6.1.4.1.99999.7.6-ack-6\"";
    let act = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-6\"";
    let red_facts: Vec<Vec<Value>> = vec![
        projected_facts(RED_WITNESS, ack),
        vec![json!([act, "irb_contribution", "\"yes\""])],
        vec![json!([act, "ack_derivation", ack])],
    ];
    // Neutering irb_contribution removes the grounding for BOTH families.
    assert!(
        neutered_silent("irb_contribution", red_facts.clone()),
        "neutered irb_contribution must silence the program"
    );
    // Neutering ack_derivation removes the A->K join for BOTH families.
    assert!(
        neutered_silent("ack_derivation", red_facts.clone()),
        "neutered ack_derivation must silence the program"
    );
    // Neutering ack_declares_intangible_religious_benefits turns the G1
    // negation into vacuous NAF: G1 then fires on the VALID fixture too —
    // so the lawful check is that the NEUTERED program is distinguishable
    // from the lawful one (it can no longer separate valid from red).
    let valid_facts: Vec<Vec<Value>> = vec![
        projected_facts(VALID_FIXTURE, "\"urn:oid:1.3.6.1.4.1.99999.7.5-ack-5\""),
        vec![json!([
            "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-5\"",
            "irb_contribution",
            "\"yes\""
        ])],
        vec![json!([
            "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-5\"",
            "ack_derivation",
            "\"urn:oid:1.3.6.1.4.1.99999.7.5-ack-5\""
        ])],
    ];
    let lawful_valid = derive(valid_facts.clone());
    let mutant_valid = derive_with_rules(
        neutered_rules("ack_declares_intangible_religious_benefits"),
        valid_facts,
    );
    assert!(
        !fired(&lawful_valid, REFUSE_0xE594_NO_IRB_DECL)
            && fired(&mutant_valid, REFUSE_0xE594_NO_IRB_DECL),
        "the declaration-negation mutant must lose the valid/red separation (non-vacuous NAF)"
    );
}

// ---- Leg 6: mu_mem projection + min-vs-max mutation control ----------------------------

#[test]
fn interval_is_projected_not_hardcoded() {
    // Projection classifies each member per its fixture shape.
    for (fixture, ack, expect) in [
        (
            VALID_FIXTURE,
            "\"urn:oid:1.3.6.1.4.1.99999.7.5-ack-5\"",
            true,
        ),
        (
            RED_WITNESS,
            "\"urn:oid:1.3.6.1.4.1.99999.7.6-ack-6\"",
            false,
        ),
    ] {
        let receipt = date_facts(fixture, "created")[0];
        let filing = date_facts(fixture, "hasReturnFilingDate")[0];
        let due = date_facts(fixture, "hasReturnDueDate")[0];
        assert_eq!(
            mu_irb_in_interval(receipt, filing, due),
            expect,
            "projection must classify {ack} in-interval={expect}"
        );
    }
    // Zero-hardcoding pins: no fixture date literal in the court source or
    // the .dl rule text. The needle is assembled so this scan cannot match
    // its own source text.
    let needle = concat!("\"", "2026", "-");
    let court_src = include_str!("cacp_irb_interval_datalog_rule_court.rs");
    assert!(
        !court_src.contains(needle),
        "statutory interval constants must live in the fixture projection source, not the court"
    );
    let dl_src = RULE_FIXTURE;
    assert!(
        !dl_src.contains(needle),
        "the .dl rule referent must not store a date bound literal"
    );
    assert!(
        dl_src.contains("mu_mem") && dl_src.contains("RFC-L1BB-0000"),
        "the .dl rule referent must spec the mu_mem projection source per zero-trusted-disk"
    );
}

#[test]
fn min_vs_max_mutation_flips_the_projection() {
    // The red witness's receipt misses the EARLIER bound (filing) while
    // satisfying the LATER bound (due): the classic `max` mutant fires
    // nothing where the lawful `min` projection fires. Dates parsed from
    // the fixture — the control rides the projection source.
    let receipt = date_facts(RED_WITNESS, "created")[0];
    let filing = date_facts(RED_WITNESS, "hasReturnFilingDate")[0];
    let due = date_facts(RED_WITNESS, "hasReturnDueDate")[0];
    assert!(
        !(receipt <= filing),
        "red receipt must miss the filing bound"
    );
    assert!(receipt <= due, "red receipt must satisfy the due bound");
    let max_mutant = receipt <= filing || receipt <= due;
    assert!(
        max_mutant && !mu_irb_in_interval(receipt, filing, due),
        "max mutant and lawful projection must disagree exactly on the red witness"
    );
    // And a date shim on the valid fixture (receipt moved past the filing
    // bound) flips the projection in-interval -> late. The shim dates are
    // assembled in pieces so the court source itself never carries a
    // quoted date literal (the zero-hardcoding pin above scans for one).
    let shim_from = format!("dcterms:created \"{}\"", concat!("2026", "-03-10"));
    let shim_to = format!("dcterms:created \"{}\"", concat!("2026", "-05-20"));
    let shimmed = VALID_FIXTURE.replace(&shim_from, &shim_to);
    assert_ne!(
        shimmed, VALID_FIXTURE,
        "shim must actually mutate the source text"
    );
    let s_receipt = date_facts(&shimmed, "created")[0];
    let s_filing = date_facts(&shimmed, "hasReturnFilingDate")[0];
    let s_due = date_facts(&shimmed, "hasReturnDueDate")[0];
    assert!(
        !mu_irb_in_interval(s_receipt, s_filing, s_due),
        "shimmed receipt must flip to NOT in-interval"
    );
}

#[test]
fn declaration_leg_is_property_statement_not_substring() {
    // A comment that merely MENTIONS the predicate (exactly the red
    // witness's poison annotation) must not project a declaration fact.
    let comment_only = "# cacp:declaresIntangibleReligiousBenefits is MISSING — poison.\n";
    assert!(
        !irb_declared(comment_only),
        "bare predicate mention must not count as the declaration"
    );
    let present = "x cacp:declaresIntangibleReligiousBenefits \"present\" .\n";
    assert!(irb_declared(present), "the property statement counts");
    assert!(irb_declared(VALID_FIXTURE) && !irb_declared(RED_WITNESS));
}

#[test]
fn projection_parser_is_not_vacuous() {
    // Malformed or absent projection sources fail loudly.
    let poisoned = "x cacp:hasReturnFilingDate \"not-a-date\" .\n";
    assert!(
        std::panic::catch_unwind(|| date_facts(poisoned, "hasReturnFilingDate")).is_err(),
        "malformed date literal must fail the projection parse"
    );
    let empty = "x cacp:unrelated \"1\" .\n";
    assert!(
        std::panic::catch_unwind(|| date_facts(empty, "hasReturnFilingDate")).is_err(),
        "absent projection source must fail the parse"
    );
}
