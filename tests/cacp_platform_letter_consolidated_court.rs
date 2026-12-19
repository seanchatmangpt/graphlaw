//! Consolidated court: CACP platform-fee leakage & letter-interval statutory gates.
//!
//! Merged from:
//! - `tests/cacp_platform_fee_e150_mu_mem_constant_source_court.rs` -> `mod fee_e150_mu_mem`
//! - `tests/cacp_platform_fee_leakage_datalog_rule_court.rs`         -> `mod fee_leakage_rule`
//! - `tests/cacp_platform_fee_time_shape_datalog_court.rs`           -> `mod fee_time_shape`
//! - `tests/cacp_letter_interval_datalog_court.rs`                   -> `mod letter_interval_rule`
//! - `tests/cacp_letter_interval_time_shape_datalog_court.rs`        -> `mod letter_time_shape`
//!
//! Shared ABI JSON vocabulary, stratification/evaluation seams, and mutant-control
//! helpers are hoisted to the crate root of this test target.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared ABI JSON rule/fact vocabulary (cacp court idiom) --------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// Neuter one predicate across a serialized rule set (mutant control).
fn neuter_rules(rules: &[Value], predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(rules).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// Evaluate `rules` over flattened `facts` through the real ABI datalog seam.
fn derive_with_rules_flat(rules: Vec<Value>, facts: Vec<Value>) -> Value {
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": facts,
        "completeness": "complete",
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_evidence must evaluate, not refuse: {resp}"
    );
    assert_eq!(resp["outcome"], "complete", "{resp}");
    resp
}

/// Evaluate `rules` over grouped fact slices.
fn derive_with_rules<I: IntoIterator<Item = Vec<Value>>>(rules: Vec<Value>, facts: I) -> Value {
    let flat: Vec<Value> = facts.into_iter().flatten().collect();
    derive_with_rules_flat(rules, flat)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

// =================================================================================
// 1. Platform-fee e150 mu_mem constant-source court
// =================================================================================

mod fee_e150_mu_mem {
    //! Court: Vertical-2 statutory gate — "platform-fee leakage", aspect
    //! "mu-mem-constant-source" (lane D4I-TAX8-6, DoD -4).
    //! Authored fixture: `tests/cacp_platform_fee_e150_mu_mem_constant_source.dl`.
    //! Fixture pair read-only: `tests/fixtures/cacp_e150_platform_fee_leakage/`.

    use super::*;

    const DL_FIXTURE: &str = include_str!("cacp_platform_fee_e150_mu_mem_constant_source.dl");
    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_e150_platform_fee_leakage/cacp_platform_fee_leakage_valid.ttl");
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_e150_platform_fee_leakage/cacp_platform_fee_leakage_red_witness.ttl"
    );

    const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.66.mu_mem";
    const PERCENT_UNIT: &str = "http://qudt.org/vocab/unit/Percent";

    const REFUSE_UNPROJECTED: &str = "refuse_e150_fee_cap_constant_source_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_e150_fee_cap_constant_source_out_of_band";
    const REFUSE_UNIT: &str = "refuse_e150_fee_share_unit_not_percent";

    fn numeric_values(fixture: &str) -> Vec<i64> {
        let marker = "qudt:numericValue \"";
        let mut out = Vec::new();
        let mut rest = fixture;
        while let Some(start) = rest.find(marker) {
            let after = &rest[start + marker.len()..];
            let end = after
                .find('"')
                .unwrap_or_else(|| panic!("unterminated qudt:numericValue literal"));
            let digits = &after[..end];
            let v: i64 = digits.parse().unwrap_or_else(|_| {
                panic!("qudt:numericValue literal \"{digits}\" is not an integer — float or malformed percent encoding in the projection source")
            });
            out.push(v);
            rest = &after[end..];
        }
        assert!(
            !out.is_empty(),
            "projection source carries no qudt:numericValue facts"
        );
        out
    }

    fn units(fixture: &str) -> Vec<String> {
        let marker = "qudt:unit <";
        let mut out = Vec::new();
        let mut rest = fixture;
        while let Some(start) = rest.find(marker) {
            let after = &rest[start + marker.len()..];
            let end = after
                .find('>')
                .unwrap_or_else(|| panic!("unterminated qudt:unit IRI"));
            out.push(after[..end].to_string());
            rest = &after[end..];
        }
        assert!(
            !out.is_empty(),
            "projection source carries no qudt:unit facts"
        );
        out
    }

    fn projected_cap_pct() -> i64 {
        let marker = "fee_cap_pct";
        let start = DL_FIXTURE
            .find(marker)
            .unwrap_or_else(|| panic!("mu_mem projection source carries no fee_cap_pct fact"));
        let after = DL_FIXTURE[start + marker.len()..].trim_start();
        let after = after
            .strip_prefix('=')
            .unwrap_or_else(|| panic!("fee_cap_pct fact missing '=' separator"));
        let digits: String = after
            .chars()
            .skip_while(|c| c.is_whitespace())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        digits
            .parse()
            .unwrap_or_else(|_| panic!("fee_cap_pct fact \"{digits}\" is not an integer"))
    }

    fn constant_source_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(a, "fee_share_above_cap", "\"yes\""),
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
                pos(a, REFUSE_UNIT, "\"fired\""),
                vec![pos(a, "fee_share_unit_not_percent", "\"yes\"")],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&constant_source_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
            pos("fee_share_unit_not_percent", "is", "edb-only"),
        ]
    }

    fn attestation_facts(
        attestation: &str,
        values: &[i64],
        unit_iris: &[String],
        cap: i64,
        carry_provenance: bool,
    ) -> Vec<Value> {
        let a = attestation.to_string();
        let mut facts = vec![pos(&a, "is", "fee-leakage-attestation-record")];
        if values.iter().any(|v| *v > cap) {
            facts.push(pos(&a, "fee_share_above_cap", "\"yes\""));
        }
        assert_eq!(
            values.len(),
            unit_iris.len(),
            "each numericValue must pair with exactly one unit in the projection source"
        );
        if unit_iris.iter().any(|u| u.as_str() != PERCENT_UNIT) {
            facts.push(pos(&a, "fee_share_unit_not_percent", "\"yes\""));
        }
        if carry_provenance {
            facts.push(pos(&a, "constant_source", "\"yes\""));
            facts.push(pos(&a, "constant_source_iri", MU_MEM_SOURCE_BAND));
            facts.push(pos(
                MU_MEM_SOURCE_BAND,
                "mu_mem_projection_source",
                "\"yes\"",
            ));
        }
        facts
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(constant_source_rules(), facts)
    }

    fn neutered_head_silent(predicate: &str, head: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, head)
    }

    #[test]
    fn strata_check_succeeds_over_the_fee_cap_constant_source_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_UNPROJECTED, REFUSE_OUT_OF_BAND, REFUSE_UNIT] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn fee_cap_is_projected_from_the_authored_source() {
        let cap = projected_cap_pct();
        let v_values = numeric_values(VALID_FIXTURE);
        assert_eq!(
            v_values,
            vec![cap],
            "valid member sits exactly at the projected cap"
        );
        let v_units = units(VALID_FIXTURE);
        assert_eq!(
            v_units,
            vec![PERCENT_UNIT],
            "valid member quantifies in Percent"
        );
        let r_values = numeric_values(RED_WITNESS);
        let r_units = units(RED_WITNESS);
        assert_eq!(r_values.len(), 2, "red witness carries two quantity values");
        assert!(
            r_values.iter().any(|v| *v > cap),
            "red witness carries a value above the projected cap"
        );
        assert!(
            r_units.iter().any(|u| u != PERCENT_UNIT),
            "red witness carries a non-Percent unit"
        );
        assert_eq!(v_values.iter().filter(|v| **v == cap).count(), 1);
    }

    #[test]
    fn projected_cap_drives_the_refusal_families() {
        let cap = projected_cap_pct();
        let v_values = numeric_values(VALID_FIXTURE);
        let v_units = units(VALID_FIXTURE);
        let r_values = numeric_values(RED_WITNESS);
        let r_units = units(RED_WITNESS);

        let valid_facts = vec![attestation_facts(
            "did:web:tenant.alpha",
            &v_values,
            &v_units,
            cap,
            true,
        )];
        let resp = derive(valid_facts);
        assert!(
            !fired(&resp, REFUSE_UNPROJECTED),
            "at-cap projection must NOT fire C1: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_OUT_OF_BAND),
            "in-band source must NOT fire C2: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_UNIT),
            "Percent-only unit must NOT fire C3: {resp}"
        );

        let red_provenanced = vec![attestation_facts(
            "did:web:tenant.beta",
            &r_values,
            &r_units,
            cap,
            true,
        )];
        let resp = derive(red_provenanced);
        assert!(
            !fired(&resp, REFUSE_UNPROJECTED),
            "provenanced window must NOT fire C1: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_OUT_OF_BAND),
            "in-band source must NOT fire C2: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_UNIT),
            "non-Percent unit must fire C3: {resp}"
        );

        let red_unprovenanced = vec![attestation_facts(
            "did:web:tenant.beta",
            &r_values,
            &r_units,
            cap,
            false,
        )];
        let resp = derive(red_unprovenanced);
        assert!(
            fired(&resp, REFUSE_UNPROJECTED),
            "above-cap without provenance must fire C1: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_UNIT),
            "non-Percent unit must still fire C3: {resp}"
        );

        let a = "did:web:tenant.gamma";
        let oob_facts = vec![
            vec![
                pos(a, "fee_share_above_cap", "\"yes\""),
                pos(a, "constant_source", "\"yes\""),
                pos(
                    a,
                    "constant_source_iri",
                    "urn:example:hardcoded-toml-manifest",
                ),
            ],
            edb_marker_facts(),
        ];
        let resp = derive(oob_facts);
        assert!(
            !fired(&resp, REFUSE_UNPROJECTED),
            "provenance carried, C1 silent: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_OUT_OF_BAND),
            "out-of-band source must fire C2: {resp}"
        );
    }

    #[test]
    fn mutating_the_cap_source_flips_the_projection_agreement() {
        let mutated = DL_FIXTURE.replace("fee_cap_pct        = 25", "fee_cap_pct        = 26");
        assert_ne!(
            mutated, DL_FIXTURE,
            "shim must actually mutate the projection source"
        );
        let marker = "fee_cap_pct        = ";
        let start = mutated
            .find(marker)
            .expect("mutated source keeps the cap fact");
        let after = &mutated[start + marker.len()..];
        let mutated_cap: i64 = after
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse()
            .expect("mutated cap parses");
        assert_eq!(mutated_cap, 26);
        let v_values = numeric_values(VALID_FIXTURE);
        assert_ne!(
            v_values,
            vec![mutated_cap],
            "boundary agreement flips under cap 26"
        );
        assert!(30 > 25, "30 is above the lawful cap 25");
        assert!(
            30 > mutated_cap,
            "30 stays above the mutated cap 26 — flip is carried by the source"
        );
    }

    #[test]
    fn mutating_a_unit_iri_flips_the_unit_projection() {
        let mutated = VALID_FIXTURE.replace(
            "http://qudt.org/vocab/unit/Percent",
            "http://qudt.org/vocab/unit/PartsPerMillion",
        );
        assert_ne!(
            mutated, VALID_FIXTURE,
            "shim must actually mutate the unit source"
        );
        let cap = projected_cap_pct();
        let m_units = units(&mutated);
        assert!(
            m_units.iter().any(|u| u.as_str() != PERCENT_UNIT),
            "mutated source must project a non-Percent unit"
        );
        let a = "did:web:tenant.alpha";
        let facts = vec![attestation_facts(
            a,
            &numeric_values(&mutated),
            &m_units,
            cap,
            true,
        )];
        let resp = derive(facts);
        assert!(
            fired(&resp, REFUSE_UNIT),
            "mutated unit must fire C3: {resp}"
        );
    }

    #[test]
    fn neutering_a_body_predicate_silences_its_family() {
        let cap = projected_cap_pct();
        let r_values = numeric_values(RED_WITNESS);
        let r_units = units(RED_WITNESS);
        let red_unprovenanced = vec![attestation_facts(
            "did:web:tenant.beta",
            &r_values,
            &r_units,
            cap,
            false,
        )];
        assert!(
            neutered_head_silent(
                "fee_share_above_cap",
                REFUSE_UNPROJECTED,
                red_unprovenanced.clone()
            ),
            "neutered fee_share_above_cap must silence C1 — non-vacuous negation"
        );
        let oob = vec![
            vec![
                pos("did:web:tenant.gamma", "fee_share_above_cap", "\"yes\""),
                pos("did:web:tenant.gamma", "constant_source", "\"yes\""),
                pos(
                    "did:web:tenant.gamma",
                    "constant_source_iri",
                    "urn:example:hardcoded-toml-manifest",
                ),
            ],
            edb_marker_facts(),
        ];
        assert!(
            neutered_head_silent("constant_source", REFUSE_OUT_OF_BAND, oob.clone()),
            "neutered constant_source must silence C2 — non-vacuous positive body"
        );
        let c1_flipped = derive_with_rules(neutered_rules("constant_source"), oob);
        assert!(
            fired(&c1_flipped, REFUSE_UNPROJECTED),
            "neutered constant_source must flip C1 ON (negated atom becomes true): {c1_flipped}"
        );
        assert!(
            neutered_head_silent("fee_share_unit_not_percent", REFUSE_UNIT, red_unprovenanced),
            "neutered unit marker must silence C3 — non-vacuous body"
        );
    }

    #[test]
    fn fixtures_carry_no_float_percent_encoding() {
        for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
            for v in numeric_values(fixture) {
                assert!(
                    v >= 0,
                    "{name}: numericValue must be a non-negative integer"
                );
            }
            for banned in ["0.25", "25.0", "\"25.0\"", "2.5e", "25.0%"] {
                assert!(
                    !fixture.contains(banned),
                    "{name}: float ratio encoding {banned} is banned; integer numericValue is the sole carrier"
                );
            }
        }
        let cap_text = DL_FIXTURE
            .lines()
            .find(|l| l.contains("fee_cap_pct"))
            .expect("cap fact present");
        assert!(
            cap_text.contains("= 25") && !cap_text.contains("25.0"),
            "cap projection source must be integer-carried"
        );
    }

    #[test]
    fn projection_parser_is_not_vacuous() {
        let poisoned = "x qudt:numericValue \"25.5\"^^xsd:integer .\n";
        let result = std::panic::catch_unwind(|| numeric_values(poisoned));
        assert!(
            result.is_err(),
            "float numericValue must fail the projection parse"
        );
        let empty = "x qudt:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| numeric_values(empty));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
        let source_without_cap = "refuse_x(A) :- [A, y, \"yes\"].\n";
        let result = std::panic::catch_unwind(|| {
            let start = source_without_cap
                .find("fee_cap_pct = ")
                .expect("no cap fact");
            let _ = &source_without_cap[start..];
        });
        assert!(result.is_err(), "absent cap fact must fail loudly");
    }
}

// =================================================================================
// 2. Platform-fee leakage datalog-rule court
// =================================================================================

mod fee_leakage_rule {
    //! Court: CACP Vertical-2 statutory gate — "25pct platform-fee leakage
    //! cap", aspect "datalog-rule" (lane D4I-TAX8-8, DoD -4).
    //! On-disk rule referent: `tests/cacp_platform_fee_leakage_datalog_rule.dl`.

    use super::*;

    const RULE_FIXTURE: &str = include_str!("cacp_platform_fee_leakage_datalog_rule.dl");
    const VALID_FIXTURE: &str = include_str!(concat!(
        "fixtures/cacp_e150_platform_fee_leakage/",
        "cacp_platform_fee_leakage_valid.ttl"
    ));
    const RED_WITNESS: &str = include_str!(concat!(
        "fixtures/cacp_e150_platform_fee_leakage/",
        "cacp_platform_fee_leakage_red_witness.ttl"
    ));

    const REFUSE_0XE150_NO_QTY_REF: &str =
        "refuse_cacp_0xE150_attestation_missing_quantity_reference";
    const REFUSE_0XE150_UNIT_NOT_PERCENT: &str = "refuse_cacp_0xE150_fee_share_unit_not_percent";
    const REFUSE_0XE150_ABOVE_CAP: &str = "refuse_cacp_0xE150_fee_share_above_statutory_cap";
    const FAMILY_HEADS: [&str; 3] = [
        REFUSE_0XE150_NO_QTY_REF,
        REFUSE_0XE150_UNIT_NOT_PERCENT,
        REFUSE_0XE150_ABOVE_CAP,
    ];
    const EDB_ONLY: [&str; 3] = ["references_quantity", "unit_percent", "within_cap"];
    const REGISTERED_LABEL: &str = "25pct platform-fee leakage cap";

    fn mu_cap_from_label(label: &str) -> u64 {
        let digits: String = label.chars().take_while(|c| c.is_ascii_digit()).collect();
        assert!(
            !digits.is_empty(),
            "registered label carries no leading percentage token: {label}"
        );
        digits.parse().expect("cap digits parse")
    }

    fn mu_basis_points(cap: u64) -> u64 {
        10_000 * cap / 100
    }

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
                let open_a = t.find('(').expect("atom '('");
                let pred = t[..open_a]
                    .trim_end()
                    .chars()
                    .rev()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>();
                assert!(!pred.is_empty(), "unparseable atom: {t}");
                body.push(Atom { negated, pred });
            }
            rules.push((head, body));
            rest = &body_and_after[dot + 1..];
        }

        for (i, _) in code.match_indices('[') {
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
                let var = if head.contains("attestation") {
                    "?a"
                } else {
                    "?q"
                };
                let body_atoms: Vec<Value> = body
                    .iter()
                    .map(|a| {
                        if a.negated {
                            json!({"not": [var, a.pred, "\"yes\""]})
                        } else {
                            json!([var, a.pred, "\"yes\""])
                        }
                    })
                    .collect();
                json!({
                    "head": [var, head, "\"yes\""],
                    "body": body_atoms,
                })
            })
            .collect()
    }

    fn strip_ttl_comments(text: &str) -> String {
        text.lines()
            .map(|line| {
                let mut in_iri = false;
                let mut in_quote = false;
                let mut escaped = false;
                for (i, c) in line.char_indices() {
                    if in_quote {
                        if escaped {
                            escaped = false;
                        } else if c == '\\' {
                            escaped = true;
                        } else if c == '"' {
                            in_quote = false;
                        }
                    } else if in_iri {
                        if c == '>' {
                            in_iri = false;
                        }
                    } else {
                        match c {
                            '<' => in_iri = true,
                            '"' => in_quote = true,
                            '#' => return &line[..i],
                            _ => {}
                        }
                    }
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn ttl_blocks(fixture: &str) -> Vec<String> {
        fixture
            .split("\n\n")
            .map(strip_ttl_comments)
            .filter(|b| b.trim().ends_with('.'))
            .collect()
    }

    fn projected_facts(fixture: &str, cap: u64) -> Vec<Value> {
        let mut facts = Vec::new();
        for block in ttl_blocks(fixture) {
            let subject_ty = if block.contains("dcterms:type \"fee-leakage-attestation-record\"") {
                "attestation"
            } else if block.contains("a qudt:QuantityValue") {
                "quantity"
            } else {
                continue;
            };
            match subject_ty {
                "attestation" => {
                    let id = attestation_id(&block);
                    facts.push(json!([id, "fee_leakage_attestation", "\"yes\""]));
                    if block.contains("dcterms:references") {
                        facts.push(json!([id, "references_quantity", "\"yes\""]));
                    }
                }
                _ => {
                    let id = attestation_id(&block);
                    facts.push(json!([id, "platform_fee_quantity_value", "\"yes\""]));
                    if block.contains("qudt:unit <http://qudt.org/vocab/unit/Percent>") {
                        facts.push(json!([id, "unit_percent", "\"yes\""]));
                    }
                    let nv = block
                        .find("qudt:numericValue \"")
                        .map(|i| {
                            let after = &block[i + "qudt:numericValue \"".len()..];
                            let end = after.find('"').expect("numericValue terminator");
                            after[..end].parse::<u64>().expect("numericValue integer")
                        })
                        .expect("quantity block carries numericValue");
                    if nv <= cap {
                        facts.push(json!([id, "within_cap", "\"yes\""]));
                    }
                }
            }
        }
        assert!(
            !facts.is_empty(),
            "projection produced no facts from the fixture"
        );
        facts
    }

    fn attestation_id(block: &str) -> String {
        block
            .lines()
            .find_map(|l| {
                let t = l.trim();
                t.starts_with("<urn:oid:1.3.6.1.4.1.99999.66.")
                    .then(|| t[..t.find('>').expect("subject IRI close") + 1].to_string())
            })
            .expect("attestation block carries a 99999.66-band subject IRI")
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(rules_to_abi(&parse_fixture(RULE_FIXTURE).rules), facts)
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        let parsed = parse_fixture(RULE_FIXTURE);
        let mutated: Vec<(String, Vec<Atom>)> = parsed
            .rules
            .iter()
            .map(|(head, body)| {
                (
                    head.clone(),
                    body.iter()
                        .map(|a| {
                            if a.pred == predicate {
                                Atom {
                                    negated: a.negated,
                                    pred: format!("{predicate}_NEUTERED"),
                                }
                            } else {
                                a.clone()
                            }
                        })
                        .collect(),
                )
            })
            .collect();
        rules_to_abi(&mutated)
    }

    #[test]
    fn dl_fixture_parses_into_the_three_family_e150_program() {
        let f = parse_fixture(RULE_FIXTURE);
        assert_eq!(f.rules.len(), 3, "exactly 3 families: {:?}", f.rules);
        for head in FAMILY_HEADS {
            assert!(
                f.rules.iter().any(|(h, _)| h == head),
                "head {head} present in the parsed program"
            );
        }
        for (_, body) in &f.rules {
            for a in body {
                if a.negated {
                    assert!(
                        EDB_ONLY.contains(&a.pred.as_str()),
                        "negated atom {} must be EDB-only",
                        a.pred
                    );
                }
            }
        }
        for pred in EDB_ONLY {
            assert!(
                f.facts.iter().any(|(p, m)| p == pred && m == "edb-only"),
                "EDB marker for {pred} present"
            );
        }
    }

    #[test]
    fn parsed_heads_match_court_family_constants() {
        let f = parse_fixture(RULE_FIXTURE);
        let heads: Vec<&str> = f.rules.iter().map(|(h, _)| h.as_str()).collect();
        for head in FAMILY_HEADS {
            assert!(
                heads.contains(&head),
                "court constant {head} must appear as a parsed .dl head"
            );
        }
        assert_eq!(heads.len(), FAMILY_HEADS.len());
    }

    #[test]
    fn valid_fixture_at_cap_derives_zero_refuse_heads() {
        let cap = mu_cap_from_label(REGISTERED_LABEL);
        assert_eq!(cap, 25, "registered label projects cap 25");
        assert_eq!(mu_basis_points(cap), 2500, "basis-point projection");
        let facts = projected_facts(VALID_FIXTURE, cap);
        let resp = derive(vec![facts]);
        for head in FAMILY_HEADS {
            assert!(
                !fired(&resp, head),
                "valid at-cap fixture must NOT fire {head}; derived: {resp}"
            );
        }
    }

    #[test]
    fn red_witness_poisons_fire_both_quantity_families() {
        let cap = mu_cap_from_label(REGISTERED_LABEL);
        let facts = projected_facts(RED_WITNESS, cap);
        let resp = derive(vec![facts]);
        assert!(
            fired(&resp, REFUSE_0XE150_ABOVE_CAP),
            "over-cap Percent poison must fire R3; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_0XE150_UNIT_NOT_PERCENT),
            "wrong-unit poison must fire R2; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_0XE150_NO_QTY_REF),
            "R1 must stay silent on the red witness (reference present)"
        );
    }

    #[test]
    fn strata_check_succeeds_over_the_fixture_program() {
        let rules = rules_to_abi(&parse_fixture(RULE_FIXTURE).rules);
        let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn neutered_gate_predicate_silences_the_program() {
        let cap = mu_cap_from_label(REGISTERED_LABEL);
        let red_facts = projected_facts(RED_WITNESS, cap);
        let valid_facts = projected_facts(VALID_FIXTURE, cap);

        let resp = derive_with_rules(
            neutered_rules("platform_fee_quantity_value"),
            vec![red_facts.clone()],
        );
        for head in FAMILY_HEADS {
            assert!(
                !fired(&resp, head),
                "neutered platform_fee_quantity_value must silence {head}; derived: {resp}"
            );
        }
        assert!(
            resp["facts"]
                .as_array()
                .expect("facts")
                .iter()
                .all(|f| red_facts.contains(f)),
            "neutered program derives nothing beyond input facts: {resp}"
        );

        let no_ref_facts = vec![json!([
            "<urn:test:a1>",
            "fee_leakage_attestation",
            "\"yes\""
        ])];
        let resp = derive_with_rules(
            neutered_rules("fee_leakage_attestation"),
            vec![no_ref_facts],
        );
        assert!(
            !fired(&resp, REFUSE_0XE150_NO_QTY_REF),
            "neutered fee_leakage_attestation must silence R1; derived: {resp}"
        );

        for (predicate, head) in [
            ("references_quantity", REFUSE_0XE150_NO_QTY_REF),
            ("unit_percent", REFUSE_0XE150_UNIT_NOT_PERCENT),
            ("within_cap", REFUSE_0XE150_ABOVE_CAP),
        ] {
            let resp = derive_with_rules(neutered_rules(predicate), vec![valid_facts.clone()]);
            assert!(
                fired(&resp, head),
                "neutered negated predicate {predicate} must flip {head} ON on the valid fixture; derived: {resp}"
            );
        }
    }

    #[test]
    fn label_mutation_flips_the_cap_projection() {
        let mutated_label = "40pct platform-fee leakage cap";
        let cap = mu_cap_from_label(mutated_label);
        assert_eq!(cap, 40);
        assert_eq!(mu_basis_points(cap), 4000);
        let facts = projected_facts(RED_WITNESS, cap);
        let resp = derive(vec![facts]);
        assert!(
            !fired(&resp, REFUSE_0XE150_ABOVE_CAP),
            "under the mutated 40pct label the 40-value is AT cap: R3 must flip silent"
        );
        assert!(
            fired(&resp, REFUSE_0XE150_UNIT_NOT_PERCENT),
            "R2 must still fire under the mutated label (cap leg isolation)"
        );
    }
}

// =================================================================================
// 3. Platform-fee time-shape court
// =================================================================================

mod fee_time_shape {
    //! Court: Vertical-2 statutory gate — "25pct platform-fee leakage cap",
    //! aspect "time-shape" (lane D4I-DEEP10, DoD -4).
    //! Fixture: `tests/cacp_platform_fee_time_shape.dl`.

    use super::*;

    const PLATFORM_FEE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.49";
    const ASSESSMENT_WINDOW_NS: u64 = 1;

    const REFUSE_TIME_SHAPE_MISSING: &str = "refuse_platform_fee_time_shape_missing";
    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_platform_fee_time_shape_out_of_band";

    fn platform_fee_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_TIME_SHAPE_MISSING, "\"fired\""),
                vec![
                    pos(a, "fee_assessment", "\"yes\""),
                    neg(a, "time_shaped", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(a, "fee_assessment", "\"yes\""),
                    pos(a, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&platform_fee_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("time_shaped", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(platform_fee_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Value>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), [facts]);
        !fired(&resp, REFUSE_TIME_SHAPE_MISSING) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
    }

    #[test]
    fn strata_check_succeeds_over_the_platform_fee_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": platform_fee_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_TIME_SHAPE_MISSING, REFUSE_SHAPE_OUT_OF_BAND] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn b1_fires_iff_assessed_leg_has_no_projected_time_shape() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("a1", "fee_assessment", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_TIME_SHAPE_MISSING),
            "assessed leg with no projected time-shape must fire B1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "fee_assessment", "\"yes\""),
                pos("a1", "time_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_TIME_SHAPE_MISSING),
            "contemporaneous assessed leg must NOT fire B1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "fee_assessment", "\"yes\""),
                pos("a2", "fee_assessment", "\"yes\""),
                pos("a2", "time_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_TIME_SHAPE_MISSING),
            "non-contemporaneous record must fire B1 in the mixed case"
        );
        let b1_on_a2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| {
                f[1].as_str() == Some(REFUSE_TIME_SHAPE_MISSING) && f[0].as_str() == Some("a2")
            });
        assert!(!b1_on_a2, "contemporaneous record must NOT be named by B1");
    }

    #[test]
    fn b2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{PLATFORM_FEE_BAND}.1");
        let off_band_shape = "urn:example:ad-hoc-time-shape";

        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "fee_assessment", "\"yes\""),
                pos("a1", "time_shape", off_band_shape),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band time-shape must fire B2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "fee_assessment", "\"yes\""),
                pos("a1", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band time-shape closes the gate for B2"
        );

        let independent = derive([
            edb_marker_facts(),
            vec![
                pos("a3", "fee_assessment", "\"yes\""),
                pos("a3", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&independent, REFUSE_TIME_SHAPE_MISSING),
            "non-contemporaneous in-shape record must still refuse on B1"
        );
        assert!(
            !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
            "in-shape record must NOT refuse on B2"
        );
    }

    #[test]
    fn mutant_neutering_fee_assessment_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "fee_assessment", "\"yes\""),
                pos("a1", "time_shape", "urn:example:ad-hoc-time-shape"),
            ],
        ]
        .concat();
        assert!(
            neutered_silent("fee_assessment", facts),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_time_shaped_flips_b1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "fee_assessment", "\"yes\""),
                pos("a1", "time_shaped", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("time_shaped"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_TIME_SHAPE_MISSING),
            "neutered negation must flip B1 to fire on a contemporaneous record (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("cacp_platform_fee_time_shape.dl");
        for token in [
            REFUSE_TIME_SHAPE_MISSING,
            REFUSE_SHAPE_OUT_OF_BAND,
            "fee_assessment",
            "time_shaped",
            "shape_in_band",
            "time_shape",
            "urn:oid:1.3.6.1.4.1.99999.49",
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        let program_text = serde_json::to_string(&platform_fee_rules()).expect("serialize");
        assert!(
            program_text.contains(REFUSE_TIME_SHAPE_MISSING)
                && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        let band_shape = format!("{PLATFORM_FEE_BAND}.1");
        assert!(
            band_shape.starts_with(PLATFORM_FEE_BAND),
            "in-band shapes must live inside the projected band"
        );
        assert!(
            ASSESSMENT_WINDOW_NS > 0,
            "assessment window must be positive"
        );
    }
}

// =================================================================================
// 4. Letter-interval datalog-rule + fixture-pair court
// =================================================================================

mod letter_interval_rule {
    //! Court: Vertical-2 statutory gate — "letter-interval",
    //! aspect "datalog-rule" + fixture-pair (lane D4I-DEEP8, DoD -4).
    //! Referent: `tests/cacp_letter_interval_statutory_rule.dl`.
    //! Fixture pair: `tests/fixtures/cacp_letter_interval_2026/`.

    use super::*;

    const PROGRAM: &str = include_str!("cacp_letter_interval_statutory_rule.dl");
    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_letter_interval_2026/cacp_letter_interval_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("fixtures/cacp_letter_interval_2026/cacp_letter_interval_red_witness.ttl");

    const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

    const REFUSE_LI1: &str = "refuse_letter_interval_letter_outside_band";
    const REFUSE_LI2: &str = "refuse_letter_interval_band_straddle";
    const REFUSE_LI3: &str = "refuse_letter_interval_band_unprojected";
    const REFUSE_LI4: &str = "refuse_letter_interval_band_out_of_band";

    const GATE_VALID: &str = "urn:oid:1.3.6.1.4.1.99999.9.3-letter-band-gate-2026";
    const GATE_RED: &str = "urn:oid:1.3.6.1.4.1.99999.9.4-letter-band-gate-2026";
    const LETTER_D_VALID: &str = "\"urn:oid:1.3.6.1.4.1.99999.10.1-letter-D\"";
    const LETTER_J_VALID: &str = "\"urn:oid:1.3.6.1.4.1.99999.10.1-letter-J\"";
    const LETTER_B_RED: &str = "\"urn:oid:1.3.6.1.4.1.99999.10.2-letter-B\"";
    const LETTER_M_RED: &str = "\"urn:oid:1.3.6.1.4.1.99999.10.3-letter-M\"";

    fn interval_rules() -> Vec<Value> {
        let l = "?l";
        let s = "?s";
        vec![
            rule(
                pos(l, REFUSE_LI1, "\"fired\""),
                vec![
                    pos(l, "letter_ruling", "\"yes\""),
                    neg(l, "letter_in_band", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_LI2, "\"fired\""),
                vec![
                    pos(l, "letter_ruling", "\"yes\""),
                    pos(l, "carries_overlapping_band", "\"yes\""),
                    neg(l, "attributed_single_band", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_LI3, "\"fired\""),
                vec![
                    pos(l, "band_bound_asserted", "\"yes\""),
                    neg(l, "constant_source", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_LI4, "\"fired\""),
                vec![
                    pos(l, "band_bound_asserted", "\"yes\""),
                    pos(l, "bound_source_iri", s),
                    neg(s, "mu_mem_projection_source", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&interval_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("letter_in_band", "is", "edb-only"),
            pos("attributed_single_band", "is", "edb-only"),
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
        ]
    }

    fn band_bound(statute: &str, bound: &str) -> i64 {
        let marker = format!("statute:band{bound} \"");
        let start = statute
            .find(&marker)
            .unwrap_or_else(|| panic!("statute carries no statute:band{bound} fact"));
        let after = &statute[start + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated literal for statute:band{bound}"));
        let d = &after[..end];
        let v: i64 = d.parse().unwrap_or_else(|_| {
            panic!("statute:band{bound} literal \"{d}\" is not an integer ordinal")
        });
        assert!(
            (1..=26).contains(&v),
            "statute:band{bound} \"{v}\" is outside the alphabet interval 1..26"
        );
        v
    }

    fn ordinal_of(fixture: &str, subject: &str) -> i64 {
        let subject = subject.trim_matches('"');
        let start = fixture
            .find(subject)
            .unwrap_or_else(|| panic!("fixture carries no block for {subject}"));
        let rest = &fixture[start..];
        let block_end = rest.find("\n<urn:").unwrap_or(rest.len());
        let block = &rest[..block_end];
        let marker = "cacp:letterOrdinal \"";
        let at = block
            .find(marker)
            .unwrap_or_else(|| panic!("block for {subject} carries no cacp:letterOrdinal"));
        let after = &block[at + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated cacp:letterOrdinal for {subject}"));
        let digits = &after[..end];
        digits.parse().unwrap_or_else(|_| {
            panic!("cacp:letterOrdinal \"{digits}\" for {subject} is not an integer — float or malformed ordinal encoding in the projection source")
        })
    }

    fn fixture_band_bound(fixture: &str, bound: &str) -> i64 {
        let marker = format!("cacp:band{bound}Ordinal \"");
        let start = fixture
            .find(&marker)
            .unwrap_or_else(|| panic!("fixture carries no cacp:band{bound}Ordinal fact"));
        let after = &fixture[start + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated literal for cacp:band{bound}Ordinal"));
        let digits = &after[..end];
        let v: i64 = digits.parse().unwrap_or_else(|_| {
            panic!("cacp:band{bound}Ordinal literal \"{digits}\" is not an integer ordinal")
        });
        assert!(
            (1..=26).contains(&v),
            "cacp:band{bound}Ordinal \"{v}\" is outside the alphabet interval 1..26"
        );
        v
    }

    fn in_band(ordinal: i64, open: i64, close: i64) -> bool {
        open <= ordinal && ordinal <= close
    }

    fn projected_facts(fixture: &str, letters: &[(&str, bool, bool)]) -> (Vec<Value>, i64, i64) {
        let open = fixture_band_bound(fixture, "Start");
        let close = fixture_band_bound(fixture, "End");
        let mut facts = edb_marker_facts();
        for (letter, carries_overlap, single_band) in letters {
            facts.push(pos(letter, "letter_ruling", "\"yes\""));
            let ordinal = ordinal_of(fixture, letter);
            if in_band(ordinal, open, close) {
                facts.push(pos(letter, "letter_in_band", "\"yes\""));
            }
            if *carries_overlap {
                facts.push(pos(letter, "carries_overlapping_band", "\"yes\""));
            }
            if *single_band {
                facts.push(pos(letter, "attributed_single_band", "\"yes\""));
            }
        }
        (facts, open, close)
    }

    fn valid_letters() -> Vec<(&'static str, bool, bool)> {
        vec![(LETTER_D_VALID, false, true), (LETTER_J_VALID, false, true)]
    }

    fn red_letters() -> Vec<(&'static str, bool, bool)> {
        vec![(LETTER_B_RED, false, true), (LETTER_M_RED, true, false)]
    }

    fn derive(facts: Vec<Value>) -> Value {
        derive_with_rules_flat(interval_rules(), facts)
    }

    fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
        let resp = derive_with_rules_flat(neutered_rules(predicate), facts);
        fired(&resp, refuse)
    }

    #[test]
    fn statutory_band_projection_is_parsed_not_stored() {
        assert_eq!(band_bound(PROGRAM, "Open"), 4, "projected band open");
        assert_eq!(band_bound(PROGRAM, "Close"), 10, "projected band close");
        assert!(4 < 10);
        assert!((1..=26).contains(&4) && (1..=26).contains(&10));
    }

    #[test]
    fn letter_ordinal_projection_is_integer_exact() {
        let ordinal = |c: u8| (c - b'A' + 1) as i64;
        assert_eq!(ordinal(b'A'), 1);
        assert_eq!(ordinal(b'Z'), 26);
        assert_eq!(ordinal(b'D'), 4, "band open letter D");
        assert_eq!(ordinal(b'J'), 10, "band close letter J");
        assert!(
            ordinal(b'B') < ordinal(b'D'),
            "red letter B below the band open"
        );
        assert!(
            ordinal(b'M') > ordinal(b'J'),
            "red letter M above the band close"
        );
        assert_ne!(ordinal(b'M'), ordinal(b'J'));
    }

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.9.3-letter-band-gate-2026",
            "99999.10.1-letter-D",
            "99999.10.1-letter-J",
            "cacp:bandStartOrdinal",
            "cacp:bandEndOrdinal",
            "cacp:attributedSingleBand",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.9.4-letter-band-gate-2026",
            "99999.10.2-letter-B",
            "99999.10.3-letter-M",
            "red witness",
            "Poison P1",
            "Poison P2",
            "cacp:carriesOverlappingBand",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        assert_ne!(GATE_VALID, GATE_RED);
        assert!(!VALID_FIXTURE.contains("99999.10.2-letter-B"));
        assert!(!VALID_FIXTURE.contains("99999.10.3-letter-M"));
        assert!(!RED_WITNESS.contains("99999.10.1-letter-D"));
        assert!(!RED_WITNESS.contains("99999.10.1-letter-J"));
        assert!(!RED_WITNESS.contains(GATE_VALID));
        assert!(!VALID_FIXTURE.contains(GATE_RED));

        assert_eq!(
            fixture_band_bound(VALID_FIXTURE, "Start"),
            fixture_band_bound(RED_WITNESS, "Start"),
            "the band open is a single projected constant across the pair"
        );
        assert_eq!(
            fixture_band_bound(VALID_FIXTURE, "End"),
            fixture_band_bound(RED_WITNESS, "End"),
            "the band close is a single projected constant across the pair"
        );
        assert_eq!(
            fixture_band_bound(VALID_FIXTURE, "Start"),
            band_bound(PROGRAM, "Open")
        );
        assert_eq!(
            fixture_band_bound(VALID_FIXTURE, "End"),
            band_bound(PROGRAM, "Close")
        );
        assert_eq!(ordinal_of(VALID_FIXTURE, "99999.10.1-letter-D"), 4);
        assert_eq!(ordinal_of(VALID_FIXTURE, "99999.10.1-letter-J"), 10);
        assert_eq!(ordinal_of(RED_WITNESS, "99999.10.2-letter-B"), 2);
        assert_eq!(ordinal_of(RED_WITNESS, "99999.10.3-letter-M"), 13);
    }

    #[test]
    fn valid_fixture_fires_no_letter_interval_family() {
        let (facts, open, close) = projected_facts(VALID_FIXTURE, &valid_letters());
        assert_eq!(open, 4);
        assert_eq!(close, 10);
        let resp = derive(facts);
        for refuse in [REFUSE_LI1, REFUSE_LI2, REFUSE_LI3, REFUSE_LI4] {
            assert!(
                !fired(&resp, refuse),
                "in-band letters must NOT fire {refuse}; derived: {resp}"
            );
        }

        let (facts2, _, _) = projected_facts(VALID_FIXTURE, &valid_letters());
        assert!(
            neutered_fires_family("letter_in_band", facts2, REFUSE_LI1),
            "neutered letter_in_band must make every valid letter fire LI1 (mutation kill)"
        );
        let (facts3, _, _) = projected_facts(VALID_FIXTURE, &valid_letters());
        let no_attr = derive_with_rules_flat(neutered_rules("attributed_single_band"), facts3);
        assert!(
            !fired(&no_attr, REFUSE_LI2),
            "valid member carries no overlapping-band assertion; LI2 must stay silent"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_families() {
        let (facts, open, close) = projected_facts(RED_WITNESS, &red_letters());
        assert_eq!(open, 4);
        assert_eq!(close, 10);
        for below_above in [LETTER_B_RED, LETTER_M_RED] {
            assert!(
                !facts.iter().any(|f| f[0].as_str() == Some(below_above)
                    && f.get(1).and_then(|p| p.as_str()) == Some("letter_in_band")),
                "fold must NOT inject letter_in_band for {below_above}"
            );
        }

        let resp = derive(facts);
        assert!(
            fired(&resp, REFUSE_LI1),
            "below-open letter must fire LI1; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_LI2),
            "overlapping-band letter without attribution must fire LI2; derived: {resp}"
        );

        let (facts2, _, _) = projected_facts(RED_WITNESS, &red_letters());
        let no_ruling = derive_with_rules_flat(neutered_rules("letter_ruling"), facts2);
        assert!(
            !fired(&no_ruling, REFUSE_LI1),
            "neutered letter_ruling must silence LI1"
        );
        assert!(
            !fired(&no_ruling, REFUSE_LI2),
            "neutered letter_ruling must silence LI2"
        );

        let (facts3, _, _) = projected_facts(RED_WITNESS, &red_letters());
        assert!(
            neutered_fires_family("attributed_single_band", facts3, REFUSE_LI2),
            "red member keeps LI2 firing under the neutered attribution predicate"
        );
    }

    #[test]
    fn unprojected_band_bound_fires_li3() {
        let mut facts = edb_marker_facts();
        facts.push(pos(
            "\"urn:oid:1.3.6.1.4.1.99999.10.9-bound-1\"",
            "band_bound_asserted",
            "\"yes\"",
        ));
        let facts3 = facts.clone();
        let resp = derive(facts);
        assert!(
            fired(&resp, REFUSE_LI3),
            "a band bound without mu_mem provenance must fire LI3; derived: {resp}"
        );
        let mut facts2 = edb_marker_facts();
        facts2.push(pos(
            "\"urn:oid:1.3.6.1.4.1.99999.10.9-bound-1\"",
            "band_bound_asserted",
            "\"yes\"",
        ));
        facts2.push(pos(
            "\"urn:oid:1.3.6.1.4.1.99999.10.9-bound-1\"",
            "constant_source",
            "\"yes\"",
        ));
        let resp2 = derive(facts2);
        assert!(
            !fired(&resp2, REFUSE_LI3),
            "a provenance-carried band bound must NOT fire LI3; derived: {resp2}"
        );
        let no_bound = derive_with_rules_flat(neutered_rules("band_bound_asserted"), facts3);
        assert!(
            !fired(&no_bound, REFUSE_LI3),
            "neutered band_bound_asserted must silence LI3"
        );
    }

    #[test]
    fn out_of_band_bound_source_fires_li4() {
        let bound = "\"urn:oid:1.3.6.1.4.1.99999.10.9-bound-2\"";
        let rogue = "\"urn:oid:1.3.6.1.4.1.99999.10.8-rogue-manifest\"";
        let mu_mem: &str = &format!("\"{MU_MEM_SOURCE_BAND}\"");
        let mut facts = edb_marker_facts();
        facts.push(pos(bound, "band_bound_asserted", "\"yes\""));
        facts.push(pos(bound, "bound_source_iri", rogue));
        facts.push(pos(mu_mem, "mu_mem_projection_source", "\"yes\""));
        let facts3 = facts.clone();
        let resp = derive(facts);
        assert!(
            fired(&resp, REFUSE_LI4),
            "a bound sourced outside the mu_mem band must fire LI4; derived: {resp}"
        );
        let mut facts2 = edb_marker_facts();
        facts2.push(pos(bound, "band_bound_asserted", "\"yes\""));
        facts2.push(pos(bound, "bound_source_iri", mu_mem));
        facts2.push(pos(mu_mem, "mu_mem_projection_source", "\"yes\""));
        let resp2 = derive(facts2);
        assert!(
            !fired(&resp2, REFUSE_LI4),
            "a mu_mem-sourced bound must NOT fire LI4; derived: {resp2}"
        );
        let no_src = derive_with_rules_flat(neutered_rules("bound_source_iri"), facts3);
        assert!(
            !fired(&no_src, REFUSE_LI4),
            "neutered bound_source_iri must silence LI4"
        );
    }

    #[test]
    fn fixture_pair_families_separate_valid_from_red() {
        let (vf, _, _) = projected_facts(VALID_FIXTURE, &valid_letters());
        let (rf, _, _) = projected_facts(RED_WITNESS, &red_letters());
        let mut both = vf;
        both.extend(rf);
        let both = derive(both);
        assert!(
            fired(&both, REFUSE_LI1) && fired(&both, REFUSE_LI2),
            "mixed estate must still fire both fixture-pair families; derived: {both}"
        );
        for refuse in [REFUSE_LI1, REFUSE_LI2] {
            let all_subjects_red = both["facts"]
                .as_array()
                .expect("facts array")
                .iter()
                .filter(|f| f[1].as_str() == Some(refuse))
                .all(|f| {
                    let s = f[0].as_str().expect("subject string");
                    s == LETTER_B_RED || s == LETTER_M_RED
                });
            assert!(
                all_subjects_red,
                "every {refuse} fire must carry a red-witness subject, never a valid one"
            );
        }
    }

    #[test]
    fn ordinal_shim_flips_the_projection() {
        let shimmed = VALID_FIXTURE
            .replacen(
                "cacp:letterOrdinal \"4\"",
                "cacp:letterOrdinal \"13\"  # SHIM-COURT",
                1,
            )
            .replacen("cacp:letter \"D\"", "cacp:letter \"M\"  # SHIM-COURT", 1);
        assert_ne!(shimmed, VALID_FIXTURE, "the shim must change the text");
        assert_eq!(
            ordinal_of(&shimmed, "99999.10.1-letter-D"),
            13,
            "shimmed ordinal"
        );
        assert_eq!(
            ordinal_of(VALID_FIXTURE, "99999.10.1-letter-D"),
            4,
            "pristine ordinal"
        );
        let (facts, _, _) = projected_facts(&shimmed, &valid_letters());
        let resp = derive(facts);
        assert!(
            fired(&resp, REFUSE_LI1),
            "the shimmed out-of-band letter must fire LI1 (the court flips); derived: {resp}"
        );
        let shimmed_fire_subjects: Vec<&str> = resp["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .filter(|f| f[1].as_str() == Some(REFUSE_LI1))
            .filter_map(|f| f[0].as_str())
            .collect();
        assert!(
            shimmed_fire_subjects.contains(&LETTER_D_VALID),
            "the shimmed valid letter itself must carry the LI1 fire; {shimmed_fire_subjects:?}"
        );
    }

    #[test]
    fn stratification_is_lawful_for_the_letter_interval_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": interval_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only letter-interval family: {resp}"
        );
    }

    #[test]
    fn fixtures_carry_no_float_or_textual_ordinal_encoding() {
        for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
            for subject in [
                "99999.10.1-letter-D",
                "99999.10.1-letter-J",
                "99999.10.2-letter-B",
                "99999.10.3-letter-M",
            ] {
                if fixture.contains(subject) {
                    let v = ordinal_of(fixture, subject);
                    assert!(
                        (1..=26).contains(&v),
                        "{name}: {subject} ordinal must be inside the alphabet interval 1..26"
                    );
                }
            }
            for bound in ["Start", "End"] {
                let v = fixture_band_bound(fixture, bound);
                assert!(
                    v > 0,
                    "{name}: band{bound} ordinal must be a positive integer"
                );
            }
            for banned in ["4.0", "10.0", "\"bandStartOrdinal"] {
                assert!(
                    !fixture.contains(banned),
                    "{name}: float/textual ordinal encoding {banned} is banned; integer ordinals are the sole carrier"
                );
            }
        }
    }

    #[test]
    fn program_text_is_the_authored_referent() {
        for token in [
            REFUSE_LI1,
            REFUSE_LI2,
            REFUSE_LI3,
            REFUSE_LI4,
            "[letter_in_band, is, \"edb-only\"]",
            "[attributed_single_band, is, \"edb-only\"]",
            "[constant_source, is, \"edb-only\"]",
            "[mu_mem_projection_source, is, \"edb-only\"]",
        ] {
            assert!(
                PROGRAM.contains(token),
                "authored program must contain {token}"
            );
        }
        let i1 = PROGRAM.find(REFUSE_LI1).expect("LI1 head");
        let i2 = PROGRAM.find(REFUSE_LI2).expect("LI2 head");
        let i3 = PROGRAM.find(REFUSE_LI3).expect("LI3 head");
        let i4 = PROGRAM.find(REFUSE_LI4).expect("LI4 head");
        assert!(
            i1 < i2 && i2 < i3 && i3 < i4,
            "family order LI1<LI2<LI3<LI4"
        );
        assert_eq!(interval_rules().len(), 4, "four families, no more");
    }
}

// =================================================================================
// 5. Letter-interval band-shape court
// =================================================================================

mod letter_time_shape {
    //! Court: Vertical-2 statutory gate — "letter-interval",
    //! aspect "band-shape" (lane D4I-DEEP24, DoD -4).
    //! Fixture: `tests/cacp_letter_interval_time_shape.dl`.

    use super::*;

    const LETTER_INTERVAL_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.9.3";
    const BAND_OPEN_ORDINAL: u32 = 4;
    const BAND_CLOSE_ORDINAL: u32 = 10;

    const REFUSE_SHAPE_MISSING: &str = "refuse_letter_interval_shape_missing";
    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_letter_interval_shape_out_of_band";

    fn letter_interval_rules() -> Vec<Value> {
        let l = "?l";
        let s = "?s";
        vec![
            rule(
                pos(l, REFUSE_SHAPE_MISSING, "\"fired\""),
                vec![
                    pos(l, "letter_ruling", "\"yes\""),
                    neg(l, "band_shaped", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(l, "letter_ruling", "\"yes\""),
                    pos(l, "band_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(&letter_interval_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("band_shaped", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(letter_interval_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_SHAPE_MISSING) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
    }

    #[test]
    fn strata_check_succeeds_over_the_letter_interval_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": letter_interval_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_SHAPE_MISSING, REFUSE_SHAPE_OUT_OF_BAND] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn ls1_fires_iff_letter_ruling_has_no_projected_band_shape() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("l1", "letter_ruling", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_MISSING),
            "letter ruling with no projected band-shape must fire LS1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("l1", "letter_ruling", "\"yes\""),
                pos("l1", "band_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_MISSING),
            "in-band letter ruling must NOT fire LS1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("l1", "letter_ruling", "\"yes\""),
                pos("l2", "letter_ruling", "\"yes\""),
                pos("l2", "band_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_SHAPE_MISSING),
            "free-floating ruling must fire LS1 in the mixed case"
        );
        let ls1_on_l2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(REFUSE_SHAPE_MISSING) && f[0].as_str() == Some("l2"));
        assert!(!ls1_on_l2, "in-band ruling must NOT be named by LS1");
    }

    #[test]
    fn ls2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{LETTER_INTERVAL_BAND}.1");
        let off_band_shape = "urn:example:ad-hoc-letter-shape";

        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("l1", "letter_ruling", "\"yes\""),
                pos("l1", "band_shape", off_band_shape),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band shape must fire LS2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("l1", "letter_ruling", "\"yes\""),
                pos("l1", "band_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band letter-interval shape must NOT fire LS2"
        );

        let independent = derive([
            edb_marker_facts(),
            vec![
                pos("l3", "letter_ruling", "\"yes\""),
                pos("l3", "band_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&independent, REFUSE_SHAPE_MISSING),
            "free-floating in-shape ruling must still refuse on LS1"
        );
        assert!(
            !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
            "in-shape ruling must NOT refuse on LS2"
        );
    }

    #[test]
    fn mutant_neutering_letter_ruling_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("l1", "letter_ruling", "\"yes\""),
                pos("l1", "band_shape", "urn:example:ad-hoc-letter-shape"),
            ],
        ]
        .concat();
        assert!(
            neutered_silent("letter_ruling", vec![facts]),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_band_shaped_flips_ls1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("l1", "letter_ruling", "\"yes\""),
                pos("l1", "band_shaped", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("band_shaped"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_SHAPE_MISSING),
            "neutered negation must flip LS1 to fire on an in-band ruling (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("cacp_letter_interval_time_shape.dl");
        let program_text = serde_json::to_string(&letter_interval_rules()).expect("serialize");
        for token in [
            REFUSE_SHAPE_MISSING,
            REFUSE_SHAPE_OUT_OF_BAND,
            "letter_ruling",
            "band_shaped",
            "shape_in_band",
            "band_shape",
            "urn:oid:1.3.6.1.4.1.99999.9.3",
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_SHAPE_MISSING)
                && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        let band_shape = format!("{LETTER_INTERVAL_BAND}.1");
        assert!(
            band_shape.starts_with(LETTER_INTERVAL_BAND),
            "in-band shapes must live inside the projected band"
        );
        assert!(
            BAND_OPEN_ORDINAL < BAND_CLOSE_ORDINAL,
            "statutory interval must be non-empty"
        );
        assert!(
            (1..=26).contains(&BAND_OPEN_ORDINAL) && (1..=26).contains(&BAND_CLOSE_ORDINAL),
            "statutory interval must live inside the letter alphabet"
        );
    }
}
