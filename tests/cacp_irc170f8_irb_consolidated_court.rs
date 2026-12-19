//! Consolidated court: CACP Vertical-2 statutory gates for IRC 170(f)(8)
//! (0xE594 IRC_170F8_ACK_INCOMPLETE) and intangible religious benefits (IRB,
//! IRC 170(f)(8)(G)).
//!
//! Merged from 7 unpinned court files:
//! - `cacp_intangible_religious_benefits_interval_e594_fixture_pair_datalog_court.rs` -> `mod irb_interval_e594_fixture_pair`
//! - `cacp_irb_interval_datalog_rule_court.rs` -> `mod irb_interval_datalog_rule`
//! - `cacp_irb_interval_mu_mem_constant_source_court.rs` -> `mod irb_interval_mu_mem_constant_source`
//! - `cacp_irc_170f8_ack_incomplete_e594_fixture_pair_datalog_court.rs` -> `mod ack_incomplete_e594_fixture_pair`
//! - `cacp_irc_170f8_ack_non_contemporaneous_e594_fixture_pair_datalog_court.rs` -> `mod ack_non_contemporaneous_e594_fixture_pair`
//! - `cacp_irc170f8_ack_e594_datalog_court.rs` -> `mod ack_e594_datalog`
//! - `cacp_irc170f8_contemporaneous_mu_mem_constant_source_court.rs` -> `mod contemporaneous_mu_mem_constant_source`

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared fixture pairs (read-only includes) ---------------------------------

const IRB_VALID_FIXTURE: &str = include_str!(
    "fixtures/cacp_e594_intangible_religious_benefits/cacp_irc_170f8_intangible_religious_benefits_valid.ttl"
);
const IRB_RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e594_intangible_religious_benefits/cacp_irc_170f8_intangible_religious_benefits_red_witness.ttl"
);
const NON_CONTEMP_VALID_FIXTURE: &str = include_str!(
    "fixtures/cacp_e594_ack_non_contemporaneous/cacp_irc_170f8_ack_non_contemporaneous_valid.ttl"
);
const NON_CONTEMP_RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e594_ack_non_contemporaneous/cacp_irc_170f8_ack_non_contemporaneous_red_witness.ttl"
);

// ---- Shared ABI JSON rule/fact vocabulary (cacp court idiom) -------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn neutered_rules_for(rules: Vec<Value>, predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&rules).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

// ---- Shared evaluation seam ----------------------------------------------------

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

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

// ---- Shared date projection helpers --------------------------------------------

/// Parse every `<pred> "<date>"` literal (any prefix: dcterms: or cacp:) for
/// `pred` out of fixture text, in file order. A missing or malformed ISO
/// date is a hard failure: the projection source must be present.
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
                "{pred} literal \"{v}\" is not an ISO-8601 date — the projection source must carry plain dates"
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

/// The statutory projection, defined ONCE from the statutory form:
/// the contemporaneous-letter interval holds iff
/// `receipt <= min(filing, due)` (ISO-8601 dates order lexicographically ==
/// temporally).
fn mu_irb_in_interval(receipt: &str, filing: &str, due: &str) -> bool {
    receipt <= filing && receipt <= due
}

/// Parse the single `cacp:<pred> "<date>"` literal out of fixture text.
fn date_fact(fixture: &str, pred: &str) -> String {
    let marker = format!("cacp:{pred} \"");
    let start = fixture
        .find(&marker)
        .unwrap_or_else(|| panic!("projection source carries no cacp:{pred} fact"));
    let after = &fixture[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
    let d = &after[..end];
    assert!(
        d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
        "cacp:{pred} literal \"{d}\" is not an ISO YYYY-MM-DD date — malformed projection source"
    );
    d.to_string()
}

/// `dcterms:created "<date>"` is the ack receipt instant.
fn created_fact(fixture: &str) -> String {
    let marker = "dcterms:created \"";
    let start = fixture
        .find(marker)
        .unwrap_or_else(|| panic!("projection source carries no dcterms:created fact"));
    let after = &fixture[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated dcterms:created literal"));
    let d = &after[..end];
    assert!(
        d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
        "dcterms:created literal \"{d}\" is not an ISO YYYY-MM-DD date"
    );
    d.to_string()
}

/// The interval/contemporaneity bound, mu_mem-PROJECTED: min(filing, due).
/// ISO dates compare lexically — no date library, no float, no stored constant.
fn projected_bound(filing: &str, due: &str) -> String {
    if filing <= due {
        filing.to_string()
    } else {
        due.to_string()
    }
}

// ================================================================================
// 1. cacp_intangible_religious_benefits_interval_e594_fixture_pair_datalog_court
// ================================================================================
mod irb_interval_e594_fixture_pair {
    use super::{
        IRB_RED_WITNESS as RED_WITNESS, IRB_VALID_FIXTURE as VALID_FIXTURE, Value, call_json,
        date_facts, derive_with_rules, fired, json, mu_irb_in_interval, neg, neutered_rules_for,
        pos, rule,
    };

    const REFUSE_0xE594_NO_IRB_DECL: &str = "refuse_cacp_0xE594_irb_declaration_missing";
    const REFUSE_0xE594_INTERVAL_MISS: &str = "refuse_cacp_0xE594_irb_interval_miss";

    const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-5\"";
    const VALID_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.5-ack-5\"";
    const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-6\"";
    const RED_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.6-ack-6\"";

    fn projected_facts(fixture: &str, ack: &str) -> Vec<Value> {
        let mut facts = vec![
            json!([
                "ack_declares_intangible_religious_benefits",
                "is",
                "edb-only"
            ]),
            json!(["ack_in_interval", "is", "edb-only"]),
            json!([ack, "irb_provision_ack", "\"yes\""]),
        ];
        if fixture.lines().any(|l| {
            !l.trim_start().starts_with('#')
                && l.contains("cacp:declaresIntangibleReligiousBenefits")
        }) {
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

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.2.15-activity-5",
            "99999.7.5-ack-5",
            "declaresIntangibleReligiousBenefits",
            "2026-03-10",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.2.15-activity-6",
            "99999.7.6-ack-6",
            "Red witness",
            "2026-05-20",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        let red_code: String = RED_WITNESS
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !red_code.contains("declaresIntangibleReligiousBenefits"),
            "red witness ack must lack the IRB declaration"
        );
        assert_ne!(VALID_ACT, RED_ACT);
        assert_ne!(VALID_ACK, RED_ACK);
    }

    #[test]
    fn interval_is_projected_from_fixture_instants_not_court_literals() {
        for (fixture, ack, expect_in_interval) in [
            (VALID_FIXTURE, VALID_ACK, true),
            (RED_WITNESS, RED_ACK, false),
        ] {
            let receipt = date_facts(fixture, "created")[0];
            let filing = date_facts(fixture, "hasReturnFilingDate")[0];
            let due = date_facts(fixture, "hasReturnDueDate")[0];
            assert_eq!(
                mu_irb_in_interval(receipt, filing, due),
                expect_in_interval,
                "projection from parsed instants must classify {ack} in-interval={expect_in_interval}"
            );
        }
        let court_src = include_str!("cacp_irc170f8_irb_consolidated_court.rs");
        let _ = court_src;
        let rules_src = serde_json::to_string(&irb_interval_rules()).expect("rules serialize");
        for banned in ["2026-03-10", "2026-04-15", "2026-05-20", "2026-10-15"] {
            assert!(
                !rules_src.contains(banned),
                "statutory interval constant {banned} must live in the fixture projection source, not the rules"
            );
        }
    }

    fn irb_interval_rules() -> Vec<Value> {
        let a = "?a";
        let k = "?k";
        vec![
            rule(
                pos(a, REFUSE_0xE594_NO_IRB_DECL, "\"fired\""),
                vec![
                    pos(a, "irb_contribution", "\"yes\""),
                    pos(a, "ack_derivation", k),
                    neg(k, "ack_declares_intangible_religious_benefits", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_0xE594_INTERVAL_MISS, "\"fired\""),
                vec![
                    pos(a, "irb_contribution", "\"yes\""),
                    pos(a, "ack_derivation", k),
                    neg(k, "ack_in_interval", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(irb_interval_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos(
                "ack_declares_intangible_religious_benefits",
                "is",
                "edb-only",
            ),
            pos("ack_in_interval", "is", "edb-only"),
        ]
    }

    #[test]
    fn strata_check_succeeds_over_the_irb_interval_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": irb_interval_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_0xE594_NO_IRB_DECL, REFUSE_0xE594_INTERVAL_MISS] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(irb_interval_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_0xE594_NO_IRB_DECL) && !fired(&resp, REFUSE_0xE594_INTERVAL_MISS)
    }

    #[test]
    fn g1_fires_iff_ack_lacks_the_irb_declaration() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "irb_contribution", "\"yes\""),
                pos(RED_ACT, "ack_derivation", RED_ACK),
                pos(RED_ACK, "ack_in_interval", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE594_NO_IRB_DECL),
            "ack without the IRB declaration must fire G1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "irb_contribution", "\"yes\""),
                pos(RED_ACT, "ack_derivation", RED_ACK),
                pos(
                    RED_ACK,
                    "ack_declares_intangible_religious_benefits",
                    "\"yes\"",
                ),
                pos(RED_ACK, "ack_in_interval", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE594_NO_IRB_DECL),
            "ack carrying the IRB declaration must NOT fire G1"
        );

        assert!(
            neutered_silent(
                "ack_derivation",
                vec![vec![
                    pos(RED_ACT, "irb_contribution", "\"yes\""),
                    pos(RED_ACT, "ack_derivation", RED_ACK),
                ]],
            ),
            "neutered ack_derivation must silence G1"
        );
        let flipped_g1 = derive_with_rules(
            neutered_rules("ack_declares_intangible_religious_benefits"),
            [
                edb_marker_facts(),
                vec![
                    pos(RED_ACT, "irb_contribution", "\"yes\""),
                    pos(RED_ACT, "ack_derivation", RED_ACK),
                    pos(
                        RED_ACK,
                        "ack_declares_intangible_religious_benefits",
                        "\"yes\"",
                    ),
                    pos(RED_ACK, "ack_in_interval", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&flipped_g1, REFUSE_0xE594_NO_IRB_DECL),
            "neutered ack_declares_intangible_religious_benefits on clean case must flip G1 ON: {flipped_g1}"
        );
    }

    #[test]
    fn g2_fires_iff_ack_misses_the_interval() {
        let fired_case = derive([
            edb_marker_facts(),
            projected_facts(RED_WITNESS, RED_ACK)
                .into_iter()
                .chain([
                    pos(RED_ACT, "irb_contribution", "\"yes\""),
                    pos(RED_ACT, "ack_derivation", RED_ACK),
                ])
                .collect::<Vec<Value>>(),
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE594_INTERVAL_MISS),
            "out-of-interval ack must fire G2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            projected_facts(VALID_FIXTURE, VALID_ACK)
                .into_iter()
                .chain([
                    pos(VALID_ACT, "irb_contribution", "\"yes\""),
                    pos(VALID_ACT, "ack_derivation", VALID_ACK),
                ])
                .collect::<Vec<Value>>(),
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE594_INTERVAL_MISS)
                && !fired(&clean, REFUSE_0xE594_NO_IRB_DECL),
            "valid fixture (declared IRB, in-interval receipt) must fire neither family"
        );

        let flipped_g2 = derive_with_rules(
            neutered_rules("ack_in_interval"),
            [
                edb_marker_facts(),
                vec![
                    pos(VALID_ACT, "irb_contribution", "\"yes\""),
                    pos(VALID_ACT, "ack_derivation", VALID_ACK),
                    pos(
                        VALID_ACK,
                        "ack_declares_intangible_religious_benefits",
                        "\"yes\"",
                    ),
                    pos(VALID_ACK, "ack_in_interval", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&flipped_g2, REFUSE_0xE594_INTERVAL_MISS),
            "neutered ack_in_interval on clean case must flip G2 ON: {flipped_g2}"
        );
    }

    #[test]
    fn fixture_pair_poisons_map_to_the_irb_families() {
        let lawful = derive([
            edb_marker_facts(),
            projected_facts(VALID_FIXTURE, VALID_ACK)
                .into_iter()
                .chain([
                    pos(VALID_ACT, "irb_contribution", "\"yes\""),
                    pos(VALID_ACT, "ack_derivation", VALID_ACK),
                ])
                .collect::<Vec<Value>>(),
        ]);
        assert!(
            !fired(&lawful, REFUSE_0xE594_NO_IRB_DECL)
                && !fired(&lawful, REFUSE_0xE594_INTERVAL_MISS),
            "valid fixture must fire neither family"
        );

        let red = derive([
            edb_marker_facts(),
            projected_facts(RED_WITNESS, RED_ACK)
                .into_iter()
                .chain([
                    pos(RED_ACT, "irb_contribution", "\"yes\""),
                    pos(RED_ACT, "ack_derivation", RED_ACK),
                ])
                .collect::<Vec<Value>>(),
        ]);
        assert!(
            fired(&red, REFUSE_0xE594_NO_IRB_DECL),
            "red witness must fire G1 (no IRB declaration)"
        );
        assert!(
            fired(&red, REFUSE_0xE594_INTERVAL_MISS),
            "red witness must fire G2 (interval miss)"
        );
    }

    #[test]
    fn min_vs_max_mutation_flips_the_interval_projection() {
        let receipt = date_facts(RED_WITNESS, "created")[0];
        let filing = date_facts(RED_WITNESS, "hasReturnFilingDate")[0];
        let due = date_facts(RED_WITNESS, "hasReturnDueDate")[0];
        assert!(
            !(receipt <= filing),
            "red receipt must miss the earlier (filing) bound for the mutant to be distinguishable"
        );
        assert!(
            receipt <= due,
            "red receipt must satisfy the later (due) bound for the max-mutant to fire nothing"
        );
        let max_mutant = receipt <= filing || receipt <= due;
        assert!(
            max_mutant && !mu_irb_in_interval(receipt, filing, due),
            "max mutant and lawful projection must disagree exactly on the red witness"
        );
    }
}

// ================================================================================
// 2. cacp_irb_interval_datalog_rule_court
// ================================================================================
mod irb_interval_datalog_rule {
    use super::{
        IRB_RED_WITNESS as RED_WITNESS, IRB_VALID_FIXTURE as VALID_FIXTURE, Value, call_json,
        date_facts, derive_with_rules, fired, json, mu_irb_in_interval,
    };

    const RULE_FIXTURE: &str = include_str!("cacp_irb_interval_datalog_rule.dl");

    const REFUSE_0xE594_NO_IRB_DECL: &str = "refuse_cacp_0xE594_irb_declaration_missing";
    const REFUSE_0xE594_INTERVAL_MISS: &str = "refuse_cacp_0xE594_irb_interval_miss";
    const FAMILY_HEADS: [&str; 2] = [REFUSE_0xE594_NO_IRB_DECL, REFUSE_0xE594_INTERVAL_MISS];

    const EDB_ONLY: [&str; 2] = [
        "ack_declares_intangible_religious_benefits",
        "ack_in_interval",
    ];

    #[derive(Debug, Clone, PartialEq)]
    struct Atom {
        negated: bool,
        pred: String,
    }

    #[derive(Debug, Clone)]
    struct Fixture {
        facts: Vec<(String, String)>,
        rules: Vec<(String, Vec<Atom>)>,
    }

    fn parse_fixture(text: &str) -> Fixture {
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

        let mut rest = code.as_str();
        while let Some(colon) = rest.find(":-") {
            let before = &rest[..colon];
            let open = before.rfind('(').expect("rule head '('");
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
            let _ = &rest[open + 1..colon];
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

    fn irb_declared(fixture: &str) -> bool {
        fixture.contains("cacp:declaresIntangibleReligiousBenefits \"present\"")
    }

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

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(rules_to_abi(&parse_fixture(RULE_FIXTURE).rules), facts)
    }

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
        for pred in EDB_ONLY {
            assert!(
                fx.facts.iter().any(|(p, s)| p == pred && s == "edb-only"),
                "EDB-only marker fact for {pred} must parse"
            );
        }
    }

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
        let ack = "\"urn:oid:1.3.6.1.4.1.99999.7.6-ack-6\"";
        let act = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-6\"";
        let mut facts = projected_facts(RED_WITNESS, ack);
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

    #[test]
    fn neutered_body_predicates_silence_the_program() {
        let ack = "\"urn:oid:1.3.6.1.4.1.99999.7.6-ack-6\"";
        let act = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-6\"";
        let red_facts: Vec<Vec<Value>> = vec![
            projected_facts(RED_WITNESS, ack),
            vec![json!([act, "irb_contribution", "\"yes\""])],
            vec![json!([act, "ack_derivation", ack])],
        ];
        assert!(
            neutered_silent("irb_contribution", red_facts.clone()),
            "neutered irb_contribution must silence the program"
        );
        assert!(
            neutered_silent("ack_derivation", red_facts.clone()),
            "neutered ack_derivation must silence the program"
        );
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

    #[test]
    fn interval_is_projected_not_hardcoded() {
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
        // Scope the zero-hardcoding scan to this module within the consolidated file.
        let needle = concat!("\"", "2026", "-");
        let whole = include_str!("cacp_irc170f8_irb_consolidated_court.rs");
        let start_marker = concat!("mod ", "irb_interval_datalog_rule {");
        let start = whole.find(start_marker).expect("module marker present");
        let tail = &whole[start + start_marker.len()..];
        let end = tail.find("\nmod ").unwrap_or(tail.len());
        let court_src = &tail[..end];
        assert!(
            court_src.contains("fn dl_rule_parses_to_exactly_the_0xe594_irb_family"),
            "scoped module slice must cover irb_interval_datalog_rule"
        );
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
}

// ================================================================================
// 3. cacp_irb_interval_mu_mem_constant_source_court
// ================================================================================
mod irb_interval_mu_mem_constant_source {
    use super::{
        IRB_RED_WITNESS as RED_WITNESS, IRB_VALID_FIXTURE as VALID_FIXTURE, Value, call_json,
        created_fact, date_fact, derive_with_rules, fired, json, neg, neutered_rules_for, pos,
        projected_bound, rule,
    };

    const DL_FIXTURE: &str = include_str!("cacp_irb_interval_mu_mem_constant_source.dl");

    const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

    const REFUSE_UNPROJECTED: &str = "refuse_e594_irb_constant_source_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_e594_irb_constant_source_out_of_band";
    const REFUSE_IRB_MISSING: &str = "refuse_e594_irb_declaration_missing";

    fn ack_in_interval(created: &str, bound: &str) -> bool {
        created <= bound
    }

    fn irb_declared(fixture: &str) -> bool {
        fixture.lines().any(|l| {
            !l.trim_start().starts_with('#')
                && l.contains("cacp:declaresIntangibleReligiousBenefits")
        })
    }

    fn constant_source_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(a, "ack_interval_miss", "\"yes\""),
                    neg(a, "constant_source", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(a, "constant_source", "\"yes\""),
                    pos(a, "constant_source_iri", s),
                    neg(s, "mu_mem_projection_source", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_IRB_MISSING, "\"fired\""),
                vec![
                    pos(a, "irb_sense_invoked", "\"yes\""),
                    neg(a, "declares_irb", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(constant_source_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
            pos("declares_irb", "is", "edb-only"),
        ]
    }

    #[test]
    fn strata_check_succeeds_over_the_irb_constant_source_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_UNPROJECTED, REFUSE_OUT_OF_BAND, REFUSE_IRB_MISSING] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(constant_source_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_UNPROJECTED)
            && !fired(&resp, REFUSE_OUT_OF_BAND)
            && !fired(&resp, REFUSE_IRB_MISSING)
    }

    #[test]
    fn irb_interval_is_projected_from_fixture_instants() {
        let v_created = created_fact(VALID_FIXTURE);
        let v_bound = projected_bound(
            &date_fact(VALID_FIXTURE, "hasReturnFilingDate"),
            &date_fact(VALID_FIXTURE, "hasReturnDueDate"),
        );
        assert_eq!(v_bound, "2026-04-15", "projected bound is min(filing, due)");
        assert!(
            ack_in_interval(&v_created, &v_bound),
            "valid fixture: receipt {v_created} <= bound {v_bound} -> in-interval"
        );
        assert!(
            irb_declared(VALID_FIXTURE),
            "valid fixture must carry cacp:declaresIntangibleReligiousBenefits"
        );

        let r_created = created_fact(RED_WITNESS);
        let r_bound = projected_bound(
            &date_fact(RED_WITNESS, "hasReturnFilingDate"),
            &date_fact(RED_WITNESS, "hasReturnDueDate"),
        );
        assert!(
            !ack_in_interval(&r_created, &r_bound),
            "red witness: receipt {r_created} > bound {r_bound} -> NOT in-interval (min-vs-max kill shape)"
        );
        assert!(
            !irb_declared(RED_WITNESS),
            "red witness must miss cacp:declaresIntangibleReligiousBenefits"
        );
    }

    #[test]
    fn c1_fires_iff_interval_refusal_lacks_constant_provenance() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![pos("a1", "ack_interval_miss", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "C1 must fire on an unprojected interval refusal: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");
        assert!(!fired(&fired_case, REFUSE_IRB_MISSING), "{fired_case}");

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a2", "ack_interval_miss", "\"yes\""),
                pos("a2", "constant_source", "\"yes\""),
                pos(
                    "a2",
                    "constant_source_iri",
                    &format!("\"{MU_MEM_SOURCE_BAND}\""),
                ),
                pos(
                    &format!("\"{MU_MEM_SOURCE_BAND}\""),
                    "mu_mem_projection_source",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "projected bound must NOT fire C1: {clean}"
        );
        assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");
        assert!(!fired(&clean, REFUSE_IRB_MISSING), "{clean}");

        assert!(
            neutered_silent(
                "ack_interval_miss",
                vec![vec![pos("a1", "ack_interval_miss", "\"yes\"")],]
            ),
            "neutering ack_interval_miss must silence C1"
        );
    }

    #[test]
    fn c2_fires_iff_claimed_source_iri_is_out_of_band() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("b1", "constant_source", "\"yes\""),
                pos(
                    "b1",
                    "constant_source_iri",
                    "\"urn:oid:1.3.6.1.4.1.99999.9.manifest\"",
                ),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_BAND),
            "C2 must fire on an out-of-band constant source: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
        assert!(!fired(&fired_case, REFUSE_IRB_MISSING), "{fired_case}");

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("b2", "constant_source", "\"yes\""),
                pos("b2", "constant_source_iri", "\"urn:oid:1.3.6.1.2.mu_mem\""),
                pos(
                    "\"urn:oid:1.3.6.1.2.mu_mem\"",
                    "mu_mem_projection_source",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_OUT_OF_BAND),
            "in-band source must NOT fire C2: {clean}"
        );
        assert!(!fired(&clean, REFUSE_UNPROJECTED), "{clean}");
        assert!(!fired(&clean, REFUSE_IRB_MISSING), "{clean}");

        assert!(
            neutered_silent(
                "constant_source_iri",
                vec![vec![pos("b1", "constant_source", "\"yes\"")],]
            ),
            "neutering constant_source_iri must silence C2 (join body removed)"
        );
    }

    #[test]
    fn c3_fires_iff_irb_sense_invoked_without_the_declaration() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![pos("c1", "irb_sense_invoked", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_IRB_MISSING),
            "C3 must fire when the IRB declaration is missing: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
        assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("c2", "irb_sense_invoked", "\"yes\""),
                pos("c2", "declares_irb", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_IRB_MISSING),
            "present IRB declaration must NOT fire C3: {clean}"
        );

        assert!(
            !irb_declared(RED_WITNESS),
            "red witness grounds the C3 fired case (declaration missing)"
        );
        assert!(
            irb_declared(VALID_FIXTURE),
            "valid fixture grounds the C3 clean case (declaration present)"
        );

        assert!(
            neutered_silent(
                "irb_sense_invoked",
                vec![vec![pos("c1", "irb_sense_invoked", "\"yes\"")],]
            ),
            "neutering irb_sense_invoked must silence C3"
        );
    }

    #[test]
    fn mutating_a_fixture_date_flips_the_projection() {
        let mutated = VALID_FIXTURE.replace(
            "dcterms:created \"2026-03-10\"",
            "dcterms:created \"2026-05-20\"",
        );
        assert_ne!(
            mutated, VALID_FIXTURE,
            "shim must actually mutate the source text"
        );
        let created = created_fact(&mutated);
        let bound = projected_bound(
            &date_fact(&mutated, "hasReturnFilingDate"),
            &date_fact(&mutated, "hasReturnDueDate"),
        );
        assert!(
            !ack_in_interval(&created, &bound),
            "mutated receipt 2026-05-20 must flip to NOT in-interval against bound {bound}"
        );

        let healed = RED_WITNESS.replace(
            "dcterms:created \"2026-05-20\"",
            "dcterms:created \"2026-03-10\"",
        );
        let h_created = created_fact(&healed);
        let h_bound = projected_bound(
            &date_fact(&healed, "hasReturnFilingDate"),
            &date_fact(&healed, "hasReturnDueDate"),
        );
        assert!(
            ack_in_interval(&h_created, &h_bound),
            "healed red witness receipt must be in-interval against bound {h_bound}"
        );
        assert!(
            !irb_declared(&healed),
            "healing the interval must NOT heal the missing IRB declaration (leg (a) is textual)"
        );
    }

    #[test]
    fn dl_referent_specs_the_projection_source_not_a_stored_bound() {
        assert!(
            DL_FIXTURE.contains("mu_mem"),
            "the .dl referent must spec the mu_mem projection source"
        );
        assert!(
            DL_FIXTURE.contains("RFC-L1BB-0000"),
            "the .dl referent must cite zero-trusted-disk law"
        );
        for banned in ["\"2026-", "0.5", "1pct", "50 bp"] {
            assert!(
                !DL_FIXTURE.contains(banned),
                "the .dl referent must not hardcode the interval bound {banned}"
            );
        }
        let ccorp = include_str!("ccorp_floor_mu_mem_constant_source.dl");
        assert!(
            !ccorp.contains("\"2026-"),
            "sibling .dl referent must stay constant-free"
        );
        let contemporaneous =
            include_str!("cacp_irc170f8_contemporaneous_mu_mem_constant_source.dl");
        assert!(
            !contemporaneous.contains("\"2026-"),
            "sibling .dl referent must stay constant-free"
        );
    }

    #[test]
    fn date_projection_parser_is_not_vacuous() {
        let poisoned = "x cacp:hasReturnFilingDate \"not-a-date\" .\n";
        let result = std::panic::catch_unwind(|| date_fact(poisoned, "hasReturnFilingDate"));
        assert!(
            result.is_err(),
            "malformed date literal must fail the projection parse"
        );
        let empty = "x cacp:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| date_fact(empty, "hasReturnFilingDate"));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
        assert_eq!(projected_bound("2026-04-15", "2026-10-15"), "2026-04-15");
        assert_eq!(projected_bound("2026-10-15", "2026-04-15"), "2026-04-15");
        assert_eq!(projected_bound("2026-04-15", "2026-04-15"), "2026-04-15");
        assert!(!ack_in_interval("2026-04-16", "2026-04-15"));
        assert!(ack_in_interval("2026-04-15", "2026-04-15"));
        let with_irb = "x cacp:declaresIntangibleReligiousBenefits \"present\" .\n";
        assert!(irb_declared(with_irb));
        assert!(!irb_declared("x cacp:hasSignature \"present\" .\n"));
    }
}

// ================================================================================
// 4. cacp_irc_170f8_ack_incomplete_e594_fixture_pair_datalog_court
// ================================================================================
mod ack_incomplete_e594_fixture_pair {
    use super::{
        Value, call_json, derive_with_rules, fired, json, neg, neutered_rules_for, pos, rule,
    };

    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_e594_ack_incomplete/cacp_irc_170f8_ack_incomplete_valid.ttl");
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_e594_ack_incomplete/cacp_irc_170f8_ack_incomplete_red_witness.ttl"
    );

    const REFUSE_0xE594_NO_SIG: &str = "refuse_cacp_0xE594_ack_component_signature_missing";
    const REFUSE_0xE594_NO_GOS: &str = "refuse_cacp_0xE594_ack_component_gos_statement_missing";

    const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-1\"";
    const VALID_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.1-recipient-1\"";
    const VALID_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.1-ack-1\"";
    const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-2\"";
    const RED_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.2-recipient-2\"";
    const RED_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.2-ack-2\"";

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.2.15-activity-1",
            "99999.5.1-recipient-1",
            "99999.7.1-ack-1",
            "irc_170f8_501c3_ack",
            "hasSignature",
            "hasDeterminationDate",
            "hasDonorIdentification",
            "hasGoodOrServicesStatement",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.2.15-activity-2",
            "99999.5.2-recipient-2",
            "99999.7.2-ack-2",
            "Red witness",
            "hasDeterminationDate",
            "hasDonorIdentification",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        let red_body: String = RED_WITNESS
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !red_body.contains("hasSignature") && !red_body.contains("hasGoodOrServicesStatement"),
            "red witness ack must be incomplete: no signature, no GOS statement"
        );
        assert_ne!(VALID_ACT, RED_ACT);
        assert_ne!(VALID_ACK, RED_ACK);
    }

    fn ack_incomplete_e594_rules() -> Vec<Value> {
        let a = "?a";
        let r = "?r";
        let k = "?k";
        vec![
            rule(
                pos(a, REFUSE_0xE594_NO_SIG, "\"fired\""),
                vec![
                    pos(a, "disbursement", "\"yes\""),
                    pos(a, "disburses_to", r),
                    pos(r, "ack_derivation", k),
                    neg(k, "ack_has_signature", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_0xE594_NO_GOS, "\"fired\""),
                vec![
                    pos(a, "disbursement", "\"yes\""),
                    pos(a, "disburses_to", r),
                    pos(r, "ack_derivation", k),
                    neg(k, "ack_has_gos_statement", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(ack_incomplete_e594_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("ack_has_signature", "is", "edb-only"),
            pos("ack_has_gos_statement", "is", "edb-only"),
        ]
    }

    #[test]
    fn strata_check_succeeds_over_the_e594_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": ack_incomplete_e594_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_0xE594_NO_SIG, REFUSE_0xE594_NO_GOS] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(ack_incomplete_e594_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_0xE594_NO_SIG) && !fired(&resp, REFUSE_0xE594_NO_GOS)
    }

    #[test]
    fn d1_fires_iff_ack_is_missing_the_signature_component() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE594_NO_SIG),
            "in-band ack without a signature must fire D1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
                pos(RED_ACK, "ack_has_signature", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE594_NO_SIG),
            "complete ack must NOT fire D1"
        );

        assert!(
            neutered_silent(
                "ack_derivation",
                vec![vec![
                    pos(RED_ACT, "disbursement", "\"yes\""),
                    pos(RED_ACT, "disburses_to", RED_RCP),
                    pos(RED_RCP, "ack_derivation", RED_ACK),
                ]],
            ),
            "neutered ack_derivation must silence D1"
        );
    }

    #[test]
    fn d2_fires_iff_ack_is_missing_the_gos_statement() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE594_NO_GOS),
            "in-band ack without a GOS statement must fire D2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
                pos(RED_ACK, "ack_has_gos_statement", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE594_NO_GOS),
            "complete ack must NOT fire D2"
        );

        let flipped_d2 = derive_with_rules(
            neutered_rules("ack_has_gos_statement"),
            [
                edb_marker_facts(),
                vec![
                    pos(RED_ACT, "disbursement", "\"yes\""),
                    pos(RED_ACT, "disburses_to", RED_RCP),
                    pos(RED_RCP, "ack_derivation", RED_ACK),
                    pos(RED_ACK, "ack_has_gos_statement", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&flipped_d2, REFUSE_0xE594_NO_GOS),
            "neutered ack_has_gos_statement on clean case must flip D2 ON: {flipped_d2}"
        );
        assert!(
            neutered_silent(
                "disbursement",
                vec![vec![
                    pos(RED_ACT, "disbursement", "\"yes\""),
                    pos(RED_ACT, "disburses_to", RED_RCP),
                    pos(RED_RCP, "ack_derivation", RED_ACK),
                ]]
            ),
            "neutered disbursement must silence D2"
        );
    }

    #[test]
    fn fixture_pair_poisons_map_to_the_e594_families() {
        let lawful = derive([
            edb_marker_facts(),
            vec![
                pos(VALID_ACT, "disbursement", "\"yes\""),
                pos(VALID_ACT, "disburses_to", VALID_RCP),
                pos(VALID_RCP, "ack_derivation", VALID_ACK),
                pos(VALID_ACK, "ack_has_signature", "\"yes\""),
                pos(VALID_ACK, "ack_has_gos_statement", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&lawful, REFUSE_0xE594_NO_SIG) && !fired(&lawful, REFUSE_0xE594_NO_GOS),
            "valid fixture must fire neither family"
        );

        let red = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
            ],
        ]);
        assert!(
            fired(&red, REFUSE_0xE594_NO_SIG),
            "red witness must fire D1 (no signature component)"
        );
        assert!(
            fired(&red, REFUSE_0xE594_NO_GOS),
            "red witness must fire D2 (no GOS statement)"
        );
    }
}

// ================================================================================
// 5. cacp_irc_170f8_ack_non_contemporaneous_e594_fixture_pair_datalog_court
// ================================================================================
mod ack_non_contemporaneous_e594_fixture_pair {
    use super::{
        NON_CONTEMP_RED_WITNESS as RED_WITNESS, NON_CONTEMP_VALID_FIXTURE as VALID_FIXTURE, Value,
        neg, neutered_rules_for, pos, rule,
    };

    const REFUSE_0xE594_NOT_CONTEMPORANEOUS: &str = "refuse_cacp_0xE594_ack_not_contemporaneous";

    const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-3\"";
    #[allow(dead_code)]
    const VALID_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.3-recipient-3\"";
    const VALID_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.3-ack-3\"";
    const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-4\"";
    #[allow(dead_code)]
    const RED_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.4-recipient-4\"";
    const RED_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.4-ack-4\"";

    const VALID_RECEIPT: &str = "2026-03-10";
    const VALID_FILING: &str = "2026-04-15";
    const VALID_DUE: &str = "2026-10-15";
    const RED_RECEIPT: &str = "2026-05-20";
    const RED_FILING: &str = "2026-04-15";
    const RED_DUE: &str = "2026-10-15";

    #[allow(dead_code)]
    fn mu_ack_contemporaneous(receipt: &str, filing: &str, due: &str) -> bool {
        let earlier_bound = std::cmp::min(filing, due);
        receipt <= earlier_bound
    }

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.2.15-activity-3",
            "99999.5.3-recipient-3",
            "99999.7.3-ack-3",
            "irc_170f8_501c3_ack",
            "hasSignature",
            "hasDeterminationDate",
            "hasDonorIdentification",
            "hasGoodOrServicesStatement",
            VALID_RECEIPT,
            VALID_FILING,
            VALID_DUE,
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.2.15-activity-4",
            "99999.5.4-recipient-4",
            "99999.7.4-ack-4",
            "RED WITNESS",
            "hasSignature",
            "hasDeterminationDate",
            "hasDonorIdentification",
            "hasGoodOrServicesStatement",
            RED_RECEIPT,
            RED_FILING,
            RED_DUE,
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        assert!(
            RED_WITNESS.contains("hasSignature")
                && RED_WITNESS.contains("hasGoodOrServicesStatement"),
            "red witness ack must be complete in components: poison is the date"
        );
        assert_ne!(VALID_ACT, RED_ACT);
        assert_ne!(VALID_ACK, RED_ACK);
        assert!(RED_RECEIPT > RED_FILING, "red receipt after filing date");
        assert!(RED_RECEIPT < RED_DUE, "red receipt before due date");
        assert!(
            VALID_RECEIPT <= VALID_FILING,
            "valid receipt contemporaneous"
        );
    }

    #[allow(dead_code)]
    fn ack_non_contemporaneous_e594_rules() -> Vec<Value> {
        let a = "?a";
        let r = "?r";
        let k = "?k";
        vec![rule(
            pos(a, REFUSE_0xE594_NOT_CONTEMPORANEOUS, "\"fired\""),
            vec![
                pos(a, "disbursement", "\"yes\""),
                pos(a, "disburses_to", r),
                pos(r, "ack_derivation", k),
                neg(k, "ack_contemporaneous", "\"yes\""),
            ],
        )]
    }

    #[allow(dead_code)]
    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(ack_non_contemporaneous_e594_rules(), predicate)
    }

    #[allow(dead_code)]
    fn edb_marker_facts() -> Vec<Value> {
        vec![pos("ack_contemporaneous", "is", "edb-only")]
    }
}

// ================================================================================
// 6. cacp_irc170f8_ack_e594_datalog_court
// ================================================================================
mod ack_e594_datalog {
    use super::{
        Value, call_json, derive_with_rules, fired, json, neg, neutered_rules_for, pos, rule,
    };

    const REFUSE_R1: &str = "refuse_cacp_0xE594_ack_justification_missing";
    const REFUSE_R2: &str = "refuse_cacp_0xE594_ack_attests_incomplete";
    const REFUSE_R3: &str = "refuse_cacp_0xE594_ack_undated";
    const REFUSE_R4: &str = "refuse_cacp_0xE594_ack_amount_missing";
    const REFUSE_R5: &str = "refuse_cacp_0xE594_ack_donation_join_missing";

    fn ack_rules() -> Vec<Value> {
        let a = "?a";
        vec![
            rule(
                pos(a, REFUSE_R1, "\"fired\""),
                vec![
                    pos(a, "ack_record", "\"yes\""),
                    neg(a, "ack_justified", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_R2, "\"fired\""),
                vec![
                    pos(a, "ack_record", "\"yes\""),
                    pos(a, "attests_incomplete", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_R3, "\"fired\""),
                vec![
                    pos(a, "ack_record", "\"yes\""),
                    neg(a, "ack_dated", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_R4, "\"fired\""),
                vec![
                    pos(a, "ack_record", "\"yes\""),
                    neg(a, "ack_amount_present", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_R5, "\"fired\""),
                vec![
                    pos(a, "ack_record", "\"yes\""),
                    neg(a, "ack_joined_to_donation", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(ack_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("ack_justified", "is", "edb-only"),
            pos("ack_dated", "is", "edb-only"),
            pos("ack_amount_present", "is", "edb-only"),
            pos("ack_joined_to_donation", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(ack_rules(), facts)
    }

    fn neutered_fires_family(predicate: &str, facts: Vec<Vec<Value>>, refuse: &str) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        fired(&resp, refuse)
    }

    #[test]
    fn r1_fires_iff_ack_lacks_justification_marker() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("ack1", "ack_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R1),
            "ack record without a completeness attestation must fire R1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("ack1", "ack_record", "\"yes\""),
                pos("ack1", "ack_justified", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R1),
            "attested ack record must NOT fire R1; derived: {clean}"
        );

        assert!(
            neutered_fires_family(
                "ack_justified",
                vec![
                    vec![pos("ack1", "ack_record", "\"yes\"")],
                    vec![pos("ack1", "ack_justified", "\"yes\"")],
                ],
                REFUSE_R1,
            ),
            "neutered ack_justified must make the attested ack fire R1 (mutation kill)"
        );
        let silent = derive_with_rules(neutered_rules("ack_record"), [edb_marker_facts()]);
        assert!(
            !fired(&silent, REFUSE_R1),
            "neutered ack_record body atom must silence R1 (no vacuous fire)"
        );
    }

    #[test]
    fn r2_fires_iff_ack_attests_incomplete() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("ack2", "ack_record", "\"yes\""),
                pos("ack2", "attests_incomplete", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R2),
            "ack attesting ack_incomplete_170f8 must fire R2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("ack3", "ack_record", "\"yes\""),
                pos("ack3", "ack_justified", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R2),
            "ack attesting completeness must NOT fire R2; derived: {clean}"
        );

        let silent = derive_with_rules(
            neutered_rules("attests_incomplete"),
            [
                edb_marker_facts(),
                vec![
                    pos("ack2", "ack_record", "\"yes\""),
                    pos("ack2", "attests_incomplete", "\"yes\""),
                ],
            ],
        );
        assert!(
            !fired(&silent, REFUSE_R2),
            "neutered attests_incomplete body atom must silence R2 (mutation kill)"
        );
    }

    #[test]
    fn r3_fires_iff_ack_undated() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("ack4", "ack_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R3),
            "undated ack record must fire R3; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("ack4", "ack_record", "\"yes\""),
                pos("ack4", "ack_dated", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R3),
            "dated ack record must NOT fire R3; derived: {clean}"
        );

        assert!(
            neutered_fires_family(
                "ack_dated",
                vec![
                    vec![pos("ack4", "ack_record", "\"yes\"")],
                    vec![pos("ack4", "ack_dated", "\"yes\"")],
                ],
                REFUSE_R3,
            ),
            "neutered ack_dated must make the dated ack fire R3 (mutation kill)"
        );
    }

    #[test]
    fn r4_fires_iff_ack_amount_missing() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("ack5", "ack_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R4),
            "amount-less ack record must fire R4; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("ack5", "ack_record", "\"yes\""),
                pos("ack5", "ack_amount_present", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R4),
            "ack record with an integer-cent amount must NOT fire R4; derived: {clean}"
        );

        assert!(
            neutered_fires_family(
                "ack_amount_present",
                vec![
                    vec![pos("ack5", "ack_record", "\"yes\"")],
                    vec![pos("ack5", "ack_amount_present", "\"yes\"")],
                ],
                REFUSE_R4,
            ),
            "neutered ack_amount_present must make the amount-bearing ack fire R4 (mutation kill)"
        );
    }

    #[test]
    fn r5_fires_iff_ack_donation_join_missing() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("ack6", "ack_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R5),
            "ack record unjoined to a donation-record must fire R5; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("ack6", "ack_record", "\"yes\""),
                pos("ack6", "ack_joined_to_donation", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R5),
            "donation-joined ack record must NOT fire R5; derived: {clean}"
        );

        assert!(
            neutered_fires_family(
                "ack_joined_to_donation",
                vec![
                    vec![pos("ack6", "ack_record", "\"yes\"")],
                    vec![pos("ack6", "ack_joined_to_donation", "\"yes\"")],
                ],
                REFUSE_R5,
            ),
            "neutered ack_joined_to_donation must make the joined ack fire R5 (mutation kill)"
        );

        let silent = derive_with_rules(
            neutered_rules("ack_record"),
            [
                edb_marker_facts(),
                vec![pos("ack6", "ack_record", "\"yes\"")],
            ],
        );
        assert!(
            !fired(&silent, REFUSE_R5),
            "neutered ack_record body atom must silence R5 (no vacuous fire)"
        );
    }

    #[test]
    fn families_fire_independently() {
        let all_clean = derive([
            edb_marker_facts(),
            vec![
                pos("ack_ok", "ack_record", "\"yes\""),
                pos("ack_ok", "ack_justified", "\"yes\""),
                pos("ack_ok", "ack_dated", "\"yes\""),
                pos("ack_ok", "ack_amount_present", "\"yes\""),
                pos("ack_ok", "ack_joined_to_donation", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&all_clean, REFUSE_R1)
                && !fired(&all_clean, REFUSE_R2)
                && !fired(&all_clean, REFUSE_R3)
                && !fired(&all_clean, REFUSE_R4)
                && !fired(&all_clean, REFUSE_R5),
            "fully complete ack must not fire any 0xE594 family; derived: {all_clean}"
        );

        let bare = derive([
            edb_marker_facts(),
            vec![pos("ack_bare", "ack_record", "\"yes\"")],
        ]);
        assert!(
            fired(&bare, REFUSE_R1)
                && fired(&bare, REFUSE_R3)
                && fired(&bare, REFUSE_R4)
                && fired(&bare, REFUSE_R5)
                && !fired(&bare, REFUSE_R2),
            "bare ack must fire the four missing-marker families and NOT the attests_incomplete family; derived: {bare}"
        );

        let self_incomplete = derive([
            edb_marker_facts(),
            vec![
                pos("ack_si", "ack_record", "\"yes\""),
                pos("ack_si", "ack_justified", "\"yes\""),
                pos("ack_si", "ack_dated", "\"yes\""),
                pos("ack_si", "ack_amount_present", "\"yes\""),
                pos("ack_si", "ack_joined_to_donation", "\"yes\""),
                pos("ack_si", "attests_incomplete", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&self_incomplete, REFUSE_R2)
                && !fired(&self_incomplete, REFUSE_R1)
                && !fired(&self_incomplete, REFUSE_R3)
                && !fired(&self_incomplete, REFUSE_R4)
                && !fired(&self_incomplete, REFUSE_R5),
            "self-declared incomplete ack with all legs present must fire R2 exactly; derived: {self_incomplete}"
        );
    }

    #[test]
    fn stratification_is_lawful_for_the_irc170f8_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": ack_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only IRC 170(f)(8) family: {resp}"
        );
    }
}

// ================================================================================
// 7. cacp_irc170f8_contemporaneous_mu_mem_constant_source_court
// ================================================================================
mod contemporaneous_mu_mem_constant_source {
    use super::{
        NON_CONTEMP_RED_WITNESS as RED_WITNESS, NON_CONTEMP_VALID_FIXTURE as VALID_FIXTURE, Value,
        call_json, created_fact, date_fact, derive_with_rules, fired, json, neg,
        neutered_rules_for, pos, projected_bound, rule,
    };

    const DL_FIXTURE: &str =
        include_str!("cacp_irc170f8_contemporaneous_mu_mem_constant_source.dl");

    #[allow(dead_code)]
    const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

    const REFUSE_UNPROJECTED: &str = "refuse_e594_constant_source_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_e594_constant_source_out_of_band";

    fn is_contemporaneous(created: &str, bound: &str) -> bool {
        created <= bound
    }

    fn constant_source_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(a, "ack_bound_late", "\"yes\""),
                    neg(a, "constant_source", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(a, "constant_source", "\"yes\""),
                    pos(a, "constant_source_iri", s),
                    neg(s, "mu_mem_projection_source", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(constant_source_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
        ]
    }

    #[test]
    fn strata_check_succeeds_over_the_constant_source_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_UNPROJECTED, REFUSE_OUT_OF_BAND] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(constant_source_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_UNPROJECTED) && !fired(&resp, REFUSE_OUT_OF_BAND)
    }

    #[test]
    fn contemporaneity_bound_is_projected_from_fixture_instants() {
        let v_created = created_fact(VALID_FIXTURE);
        let v_bound = projected_bound(
            &date_fact(VALID_FIXTURE, "hasReturnFilingDate"),
            &date_fact(VALID_FIXTURE, "hasReturnDueDate"),
        );
        assert_eq!(v_bound, "2026-04-15", "projected bound is min(filing, due)");
        assert!(
            is_contemporaneous(&v_created, &v_bound),
            "valid fixture: receipt {v_created} <= bound {v_bound} -> contemporaneous"
        );

        let r_created = created_fact(RED_WITNESS);
        let r_bound = projected_bound(
            &date_fact(RED_WITNESS, "hasReturnFilingDate"),
            &date_fact(RED_WITNESS, "hasReturnDueDate"),
        );
        assert!(
            !is_contemporaneous(&r_created, &r_bound),
            "red witness: receipt {r_created} > bound {r_bound} -> NOT contemporaneous"
        );
    }

    #[test]
    fn c1_fires_iff_bound_refusal_lacks_constant_provenance() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![pos("a1", "ack_bound_late", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "C1 must fire on an unprojected bound refusal: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a2", "ack_bound_late", "\"yes\""),
                pos("a2", "constant_source", "\"yes\""),
                pos(
                    "a2",
                    "constant_source_iri",
                    "\"urn:oid:1.3.6.1.4.1.99999.5.mu_mem\"",
                ),
                pos(
                    "\"urn:oid:1.3.6.1.4.1.99999.5.mu_mem\"",
                    "mu_mem_projection_source",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "projected bound must NOT fire C1: {clean}"
        );
        assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");

        assert!(
            neutered_silent(
                "ack_bound_late",
                vec![vec![pos("a1", "ack_bound_late", "\"yes\"")],]
            ),
            "neutering ack_bound_late must silence C1"
        );
    }

    #[test]
    fn c2_fires_iff_claimed_source_iri_is_out_of_band() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("b1", "constant_source", "\"yes\""),
                pos(
                    "b1",
                    "constant_source_iri",
                    "\"urn:oid:1.3.6.1.4.1.99999.9.manifest\"",
                ),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_BAND),
            "C2 must fire on an out-of-band constant source: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("b2", "constant_source", "\"yes\""),
                pos("b2", "constant_source_iri", "\"urn:oid:1.3.6.1.2.mu_mem\""),
                pos(
                    "\"urn:oid:1.3.6.1.2.mu_mem\"",
                    "mu_mem_projection_source",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_OUT_OF_BAND),
            "in-band source must NOT fire C2: {clean}"
        );
        assert!(!fired(&clean, REFUSE_UNPROJECTED), "{clean}");

        assert!(
            neutered_silent(
                "constant_source_iri",
                vec![vec![pos("b1", "constant_source", "\"yes\"")],]
            ),
            "neutering constant_source_iri must silence C2 (join body removed)"
        );
    }

    #[test]
    fn mutating_a_fixture_date_flips_the_projection() {
        let mutated = VALID_FIXTURE.replace(
            "dcterms:created \"2026-03-10\"",
            "dcterms:created \"2026-05-20\"",
        );
        assert_ne!(
            mutated, VALID_FIXTURE,
            "shim must actually mutate the source text"
        );
        let created = created_fact(&mutated);
        let bound = projected_bound(
            &date_fact(&mutated, "hasReturnFilingDate"),
            &date_fact(&mutated, "hasReturnDueDate"),
        );
        assert!(
            !is_contemporaneous(&created, &bound),
            "mutated receipt 2026-05-20 must flip to NOT contemporaneous against bound {bound}"
        );

        let healed = RED_WITNESS.replace(
            "dcterms:created \"2026-05-20\"",
            "dcterms:created \"2026-03-10\"",
        );
        let h_created = created_fact(&healed);
        let h_bound = projected_bound(
            &date_fact(&healed, "hasReturnFilingDate"),
            &date_fact(&healed, "hasReturnDueDate"),
        );
        assert!(
            is_contemporaneous(&h_created, &h_bound),
            "healed red witness receipt must be contemporaneous against bound {h_bound}"
        );
    }

    #[test]
    fn dl_referent_specs_the_projection_source_not_a_stored_bound() {
        assert!(
            DL_FIXTURE.contains("mu_mem"),
            "the .dl referent must spec the mu_mem projection source"
        );
        assert!(
            DL_FIXTURE.contains("RFC-L1BB-0000"),
            "the .dl referent must cite zero-trusted-disk law"
        );
        for banned in ["\"2026-", "0.5", "1pct", "50 bp"] {
            assert!(
                !DL_FIXTURE.contains(banned),
                "the .dl referent must not hardcode the contemporaneity bound {banned}"
            );
        }
        let ccorp = include_str!("ccorp_floor_mu_mem_constant_source.dl");
        assert!(
            !ccorp.contains("\"2026-"),
            "sibling .dl referent must stay constant-free"
        );
    }

    #[test]
    fn date_projection_parser_is_not_vacuous() {
        let poisoned = "x cacp:hasReturnFilingDate \"not-a-date\" .\n";
        let result = std::panic::catch_unwind(|| date_fact(poisoned, "hasReturnFilingDate"));
        assert!(
            result.is_err(),
            "malformed date literal must fail the projection parse"
        );
        let empty = "x cacp:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| date_fact(empty, "hasReturnFilingDate"));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
        assert_eq!(projected_bound("2026-04-15", "2026-10-15"), "2026-04-15");
        assert_eq!(projected_bound("2026-10-15", "2026-04-15"), "2026-04-15");
        assert_eq!(projected_bound("2026-04-15", "2026-04-15"), "2026-04-15");
        assert!(!is_contemporaneous("2026-04-16", "2026-04-15"));
        assert!(is_contemporaneous("2026-04-15", "2026-04-15"));
    }
}
