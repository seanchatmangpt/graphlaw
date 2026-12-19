//! Consolidated CACP trust & tax-year statutory datalog courts.
//!
//! Merged from:
//! - `cacp_trust_formula_clause_misfire_e131_fixture_pair_datalog_court.rs` (`formula_clause_e131`)
//! - `cacp_trust_formula_clause_misfire_mu_mem_constant_source_court.rs` (`formula_clause_mu_mem`)
//! - `cacp_trust_taxonomy_e137_fixture_pair_datalog_court.rs` (`trust_taxonomy_e137`)
//! - `cacp_tax_year_2026_boundary_datalog_court.rs` (`tax_year_2026_boundary`)
//! - `cacp_tax_year_boundary_e131_fixture_pair_datalog_court.rs` (`tax_year_boundary_e131`)
//!
//! Shared ABI seam: `graphlaw::abi::call_json` (`"datalog_evidence"`, `"datalog_strata"`).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared ABI JSON rule/fact vocabulary & evaluation seam --------------------

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

/// Neuter one predicate across `rules` (mutant control: rename the predicate
/// everywhere so no atom can match the injected facts).
fn neutered_rules_for(rules: &[Value], predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(rules).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// Evaluate `rules` over `facts`; return derived facts response.
fn derive_with_rules<I: IntoIterator<Item = Vec<Value>>>(rules: Vec<Value>, facts: I) -> Value {
    let facts: Vec<Vec<Value>> = facts.into_iter().collect();
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": facts.concat(),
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

fn fires_on(resp: &Value, refuse: &str, subject: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse) && f[0].as_str() == Some(subject))
}

// ================================================================================
// 1. Trust formula-clause misfire (0xE131 fixture pair, lane D4I-TAX12-4)
// ================================================================================

mod formula_clause_e131 {
    use super::*;

    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_e131_trust_formula_clause/cacp_trust_formula_clause_valid.ttl");
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_e131_trust_formula_clause/cacp_trust_formula_clause_red_witness.ttl"
    );

    const REFUSE_R1: &str = "refuse_cacp_0xE131_trust_formula_clause_misfire";
    const REFUSE_R2: &str = "refuse_cacp_0xE131_trust_payout_orphan";
    const REFUSE_R3: &str = "refuse_cacp_0xE131_trust_payout_not_statutory_pct";

    const VALID_TRUST: &str = "\"urn:oid:1.3.6.1.4.1.99999.9.1-trust-crt-1\"";
    const VALID_PAYOUT: &str = "\"urn:oid:1.3.6.1.4.1.99999.11.1-payout-1\"";
    const RED_TRUST: &str = "\"urn:oid:1.3.6.1.4.1.99999.9.2-trust-crt-2\"";
    const RED_PAYOUT_2: &str = "\"urn:oid:1.3.6.1.4.1.99999.11.2-payout-2\"";
    const RED_PAYOUT_3: &str = "\"urn:oid:1.3.6.1.4.1.99999.11.3-payout-3\"";

    const VALID_CORPUS_CENTS: i64 = 200_000;
    const VALID_FORMULA_BP: i64 = 500;
    const VALID_FORMULA_REQUIRED: i64 = 10_000;
    const VALID_FORMULA_PAID: i64 = 10_000;
    const RED_CORPUS_CENTS: i64 = 200_000;
    const RED_FORMULA_BP: i64 = 500;
    const RED_FORMULA_REQUIRED: i64 = 10_000;
    const RED_FORMULA_PAID: i64 = 2_000;

    #[test]
    fn statutory_formula_projection_is_integer_exact() {
        let required = |corpus: i64, bp: i64| corpus * bp / 10_000;
        assert_eq!(
            required(VALID_CORPUS_CENTS, VALID_FORMULA_BP),
            VALID_FORMULA_REQUIRED,
            "5 pct of 200000 must project to 10000 cents (integer)"
        );
        assert_eq!(
            required(RED_CORPUS_CENTS, RED_FORMULA_BP),
            RED_FORMULA_REQUIRED,
            "5 pct of 200000 must project to 10000 cents (integer)"
        );
        assert_ne!(RED_FORMULA_PAID, RED_FORMULA_REQUIRED);
        assert!(VALID_FORMULA_PAID >= VALID_FORMULA_REQUIRED);
    }

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.9.1-trust-crt-1",
            "99999.11.1-payout-1",
            "cacp:formulaClauseSatisfied",
            "cacp:attributedToTrust",
            "cacp:computedByFormula",
            "cacp:statutoryPercentage",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.9.2-trust-crt-2",
            "99999.11.2-payout-2",
            "99999.11.3-payout-3",
            "red witness",
            "Poison P1",
            "Poison P2",
            "Poison P3",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        assert_ne!(VALID_TRUST, RED_TRUST);
        assert!(!RED_WITNESS.contains("99999.11.1-payout-1"));
        assert!(!VALID_FIXTURE.contains("99999.11.2-payout-2"));
        assert!(!VALID_FIXTURE.contains("99999.11.3-payout-3"));
    }

    fn formula_rules() -> Vec<Value> {
        let t = "?t";
        let l = "?l";
        vec![
            rule(
                pos(t, REFUSE_R1, "\"fired\""),
                vec![
                    pos(t, "formula_clause_trust", "\"yes\""),
                    neg(t, "formula_clause_satisfied", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_R2, "\"fired\""),
                vec![
                    pos(l, "payout_line", "\"yes\""),
                    neg(l, "attributed_to_trust", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_R3, "\"fired\""),
                vec![
                    pos(l, "payout_line", "\"yes\""),
                    pos(l, "payout_computed", "\"yes\""),
                    neg(l, "statutory_percentage", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(&formula_rules(), predicate)
    }

    #[allow(dead_code)]
    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("formula_clause_satisfied", "is", "edb-only"),
            pos("attributed_to_trust", "is", "edb-only"),
            pos("statutory_percentage", "is", "edb-only"),
        ]
    }

    fn valid_fixture_facts() -> Vec<Value> {
        vec![
            pos(VALID_TRUST, "formula_clause_trust", "\"yes\""),
            pos(VALID_TRUST, "formula_clause_satisfied", "\"yes\""),
            pos(VALID_PAYOUT, "payout_line", "\"yes\""),
            pos(VALID_PAYOUT, "attributed_to_trust", "\"yes\""),
            pos(VALID_PAYOUT, "payout_computed", "\"yes\""),
            pos(VALID_PAYOUT, "statutory_percentage", "\"yes\""),
        ]
    }

    fn red_witness_facts() -> Vec<Value> {
        vec![
            pos(RED_TRUST, "formula_clause_trust", "\"yes\""),
            pos(RED_PAYOUT_2, "payout_line", "\"yes\""),
            pos(RED_PAYOUT_2, "attributed_to_trust", "\"yes\""),
            pos(RED_PAYOUT_2, "payout_computed", "\"yes\""),
            pos(RED_PAYOUT_3, "payout_line", "\"yes\""),
            pos(RED_PAYOUT_3, "payout_computed", "\"yes\""),
            pos(RED_PAYOUT_3, "statutory_percentage", "\"yes\""),
        ]
    }

    fn derive(facts: Vec<Value>) -> Value {
        derive_with_rules(formula_rules(), [facts])
    }

    fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), [facts]);
        fired(&resp, refuse)
    }

    #[test]
    fn valid_fixture_fires_no_formula_clause_family() {
        let resp = derive(valid_fixture_facts());
        assert!(
            !fired(&resp, REFUSE_R1),
            "satisfied-clause trust must NOT fire R1; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R2),
            "attributed valid payout must NOT fire R2; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R3),
            "statutory-percentage valid payout must NOT fire R3; derived: {resp}"
        );

        assert!(
            neutered_fires_family("formula_clause_satisfied", valid_fixture_facts(), REFUSE_R1),
            "neutered formula_clause_satisfied must make the valid trust fire R1 (mutation kill)"
        );
        assert!(
            neutered_fires_family("statutory_percentage", valid_fixture_facts(), REFUSE_R3),
            "neutered statutory_percentage must make the valid payout fire R3 (mutation kill)"
        );
        assert!(
            neutered_fires_family("attributed_to_trust", valid_fixture_facts(), REFUSE_R2),
            "neutered attributed_to_trust must make the valid payout fire R2 (mutation kill)"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_families() {
        let resp = derive(red_witness_facts());
        assert!(
            fired(&resp, REFUSE_R1),
            "misfiring trust must fire R1; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R3),
            "non-statutory-percentage payout must fire R3; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R2),
            "orphan payout must fire R2; derived: {resp}"
        );

        let silent = derive_with_rules(neutered_rules("payout_computed"), [red_witness_facts()]);
        assert!(
            !fired(&silent, REFUSE_R3),
            "neutered payout_computed must silence R3 (no vacuous fire)"
        );
        let no_lines = derive_with_rules(neutered_rules("payout_line"), [red_witness_facts()]);
        assert!(
            !fired(&no_lines, REFUSE_R2) && !fired(&no_lines, REFUSE_R3),
            "neutered payout_line must silence R2 and R3 (no vacuous fire)"
        );
    }

    #[test]
    fn fixture_pair_families_separate_valid_from_red() {
        let both = derive_with_rules(
            formula_rules(),
            [valid_fixture_facts(), red_witness_facts()],
        );
        assert!(
            fired(&both, REFUSE_R1) && fired(&both, REFUSE_R2) && fired(&both, REFUSE_R3),
            "mixed estate must still fire all three families; derived: {both}"
        );
        for refuse in [REFUSE_R1, REFUSE_R2, REFUSE_R3] {
            let all_subjects_red = both["facts"]
                .as_array()
                .expect("facts array")
                .iter()
                .filter(|f| f[1].as_str() == Some(refuse))
                .all(|f| {
                    let s = f[0].as_str().expect("subject string");
                    s == RED_TRUST || s == RED_PAYOUT_2 || s == RED_PAYOUT_3
                });
            assert!(
                all_subjects_red,
                "every {refuse} fire must carry a red-witness subject, never a valid one"
            );
        }
    }

    #[test]
    fn stratification_is_lawful_for_the_formula_clause_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": formula_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only formula-clause family: {resp}"
        );
    }
}

// ================================================================================
// 2. Trust formula-clause misfire (mu_mem constant source, lane D4I-TAX12-6)
// ================================================================================

mod formula_clause_mu_mem {
    use super::*;

    const DL_FIXTURE: &str =
        include_str!("cacp_trust_formula_clause_misfire_mu_mem_constant_source.dl");

    const VALID_FIXTURE: &str = r#"@prefix cacp: <https://example.org/cacp#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
trust:crut1 a cacp:CharitableRemainderAnnuityTrust ;
    dcterms:created "2026-01-15" ;
    cacp:hasMeasurementDate "2026-01-15" ;
    cacp:hasSection7520Rate "0.052" ;
    cacp:hasAnnuityAmount "48000" ;
    cacp:hasCorpus "1000000" .
"#;

    const RED_WITNESS: &str = r#"@prefix cacp: <https://example.org/cacp#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
trust:crut2 a cacp:CharitableRemainderAnnuityTrust ;
    dcterms:created "2026-01-15" ;
    cacp:hasMeasurementDate "2026-01-15" ;
    cacp:hasSection7520Rate "0.012" ;
    cacp:hasAnnuityAmount "48000" ;
    cacp:hasCorpus "1000000" .
"#;

    const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

    const REFUSE_UNPROJECTED: &str = "refuse_formula_clause_constant_source_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_formula_clause_constant_source_out_of_band";

    fn literal_fact(fixture: &str, pred: &str) -> String {
        let marker = format!("cacp:{pred} \"");
        let start = fixture
            .find(&marker)
            .unwrap_or_else(|| panic!("projection source carries no cacp:{pred} fact"));
        let after = &fixture[start + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
        after[..end].to_string()
    }

    fn projected_rate(fixture: &str) -> f64 {
        let rate: f64 = literal_fact(fixture, "hasSection7520Rate")
            .parse()
            .expect("section 7520 rate literal must be a finite decimal");
        assert!(
            (0.0..=1.0).contains(&rate),
            "section 7520 rate {rate} outside [0,1] — malformed projection source"
        );
        rate
    }

    fn projected_annuity(fixture: &str) -> f64 {
        let amount: f64 = literal_fact(fixture, "hasAnnuityAmount")
            .parse()
            .expect("annuity amount literal must be a finite decimal");
        assert!(
            amount >= 0.0,
            "negative annuity amount — malformed projection source"
        );
        amount
    }

    fn projected_corpus(fixture: &str) -> f64 {
        let corpus: f64 = literal_fact(fixture, "hasCorpus")
            .parse()
            .expect("corpus literal must be a finite decimal");
        assert!(
            corpus > 0.0,
            "non-positive corpus — malformed projection source"
        );
        corpus
    }

    fn projected_remainder(fixture: &str) -> f64 {
        let corpus = projected_corpus(fixture);
        let annuity = projected_annuity(fixture);
        let rate = projected_rate(fixture);
        corpus - annuity / rate * (1.0 - 1.0 / (1.0 + rate).powi(20))
    }

    fn formula_clause_misfires(fixture: &str) -> bool {
        projected_remainder(fixture) <= 0.0
    }

    fn constant_source_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(a, "formula_clause_misfire", "\"yes\""),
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
        neutered_rules_for(&constant_source_rules(), predicate)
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
    fn misfire_is_projected_from_fixture_constants() {
        assert!(
            !formula_clause_misfires(VALID_FIXTURE),
            "valid fixture must NOT misfire"
        );
        assert!(
            !formula_clause_misfires(RED_WITNESS),
            "low rate alone must not fire the misfire gate"
        );
    }

    #[test]
    fn c1_fires_iff_misfire_refusal_lacks_constant_provenance() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![pos("t1", "formula_clause_misfire", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "C1 must fire on an unprojected misfire refusal: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("t2", "formula_clause_misfire", "\"yes\""),
                pos("t2", "constant_source", "\"yes\""),
                pos("t2", "constant_source_iri", MU_MEM_SOURCE_BAND),
                pos(MU_MEM_SOURCE_BAND, "mu_mem_projection_source", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "projected constants must NOT fire C1: {clean}"
        );
        assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");

        assert!(
            neutered_silent(
                "formula_clause_misfire",
                vec![vec![pos("t1", "formula_clause_misfire", "\"yes\"")]]
            ),
            "neutering formula_clause_misfire must silence C1"
        );
    }

    #[test]
    fn c2_fires_iff_claimed_source_iri_is_out_of_band() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("u1", "constant_source", "\"yes\""),
                pos(
                    "u1",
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
                pos("u2", "constant_source", "\"yes\""),
                pos("u2", "constant_source_iri", "urn:oid:1.3.6.1.2.mu_mem"),
                pos(
                    "urn:oid:1.3.6.1.2.mu_mem",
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
                vec![vec![pos("u1", "constant_source", "\"yes\"")]]
            ),
            "neutering constant_source_iri must silence C2 (join body removed)"
        );
    }

    #[test]
    fn mutating_a_fixture_constant_flips_the_projection() {
        let mutated = RED_WITNESS.replace(
            "cacp:hasAnnuityAmount \"48000\"",
            "cacp:hasAnnuityAmount \"90000\"",
        );
        assert_ne!(
            mutated, RED_WITNESS,
            "shim must actually mutate the source text"
        );
        assert!(
            formula_clause_misfires(&mutated),
            "annuity 90,000 at rate 0.012 must project a non-positive remainder -> misfire"
        );

        let healed = VALID_FIXTURE.replace(
            "cacp:hasAnnuityAmount \"48000\"",
            "cacp:hasAnnuityAmount \"0\"",
        );
        assert!(
            projected_remainder(&healed) > 0.0,
            "zero annuity must heal to a positive remainder"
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
        for banned in ["0.052", "0.012", "48000", "1000000", "\"2026-"] {
            assert!(
                !DL_FIXTURE.contains(banned),
                "the .dl referent must not hardcode the formula constant {banned}"
            );
        }
        let ccorp = include_str!("ccorp_floor_mu_mem_constant_source.dl");
        assert!(
            !ccorp.contains("\"2026-"),
            "sibling .dl referent must stay constant-free"
        );
    }

    #[test]
    fn constant_projection_parser_is_not_vacuous() {
        let poisoned = "x cacp:hasSection7520Rate \"not-a-rate\" .\n";
        let result = std::panic::catch_unwind(|| projected_rate(poisoned));
        assert!(
            result.is_err(),
            "malformed rate literal must fail the projection parse"
        );
        let empty = "x cacp:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| projected_rate(empty));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
        let oob = "x cacp:hasSection7520Rate \"1.5\" .\n";
        let result = std::panic::catch_unwind(|| projected_rate(oob));
        assert!(
            result.is_err(),
            "rate 1.5 outside [0,1] must fail the projection parse"
        );
        let pv = 48000.0 / 0.052 * (1.0 - 1.0 / 1.052f64.powi(20));
        assert!(projected_remainder(VALID_FIXTURE) > 0.0);
        assert!((projected_remainder(VALID_FIXTURE) - (1_000_000.0 - pv)).abs() < 1e-6);
        assert!(projected_rate(VALID_FIXTURE) == 0.052);
        let _ = MU_MEM_SOURCE_BAND;
    }
}

// ================================================================================
// 3. Trust taxonomy (0xE137 fixture pair, lane D4I-DEEP12)
// ================================================================================

mod trust_taxonomy_e137 {
    use super::*;

    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_e137_trust_taxonomy/cacp_trust_taxonomy_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("fixtures/cacp_e137_trust_taxonomy/cacp_trust_taxonomy_red_witness.ttl");

    const REFUSE_R1: &str = "refuse_cacp_0xE137_trust_taxonomy_class_unrecognized";
    const REFUSE_R2: &str = "refuse_cacp_0xE137_trust_taxonomy_attestation_stale";
    const REFUSE_R3: &str = "refuse_cacp_0xE137_trust_taxonomy_tier_exceeds_ceiling";

    const VALID_TRUSTEE: &str = "\"urn:oid:1.3.6.1.4.1.99999.12.1-trustee-1\"";
    #[allow(dead_code)]
    const VALID_CLASS_C2: &str = "\"urn:oid:1.3.6.1.4.1.99999.13.1-class-c2\"";
    #[allow(dead_code)]
    const VALID_ATTESTATION: &str = "\"urn:oid:1.3.6.1.4.1.99999.14.1-attestation-1\"";
    const RED_TRUSTEE: &str = "\"urn:oid:1.3.6.1.4.1.99999.12.2-trustee-2\"";
    #[allow(dead_code)]
    const RED_CLASS_C1: &str = "\"urn:oid:1.3.6.1.4.1.99999.13.2-class-c1\"";
    #[allow(dead_code)]
    const RED_ATTESTATION: &str = "\"urn:oid:1.3.6.1.4.1.99999.14.2-attestation-2\"";

    const VALID_ASSERTED_TIER: i64 = 2;
    const VALID_CEILING_TIER: i64 = 2;
    const VALID_ATTEST_EPOCH: i64 = 7;
    const VALID_CURRENT_EPOCH: i64 = 7;
    const RED_ASSERTED_TIER: i64 = 3;
    const RED_CEILING_TIER: i64 = 2;
    const RED_ATTEST_EPOCH: i64 = 5;
    const RED_CURRENT_EPOCH: i64 = 7;

    #[test]
    fn taxonomy_projection_is_integer_exact() {
        let attestation_current = |attest: i64, current: i64| attest >= current;
        let within_ceiling = |asserted: i64, ceiling: i64| asserted <= ceiling;
        assert!(attestation_current(VALID_ATTEST_EPOCH, VALID_CURRENT_EPOCH));
        assert!(!attestation_current(RED_ATTEST_EPOCH, RED_CURRENT_EPOCH));
        assert!(within_ceiling(VALID_ASSERTED_TIER, VALID_CEILING_TIER));
        assert!(!within_ceiling(RED_ASSERTED_TIER, RED_CEILING_TIER));
        assert_ne!(RED_ASSERTED_TIER, RED_CEILING_TIER);
        assert_ne!(RED_ATTEST_EPOCH, RED_CURRENT_EPOCH);
    }

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.12.1-trustee-1",
            "99999.13.1-class-c2",
            "99999.14.1-attestation-1",
            "cacp:assertedTier",
            "cacp:anchoredTaxonomyClass",
            "cacp:taxonomyAttestationEpoch",
            "cacp:TaxonomyClass",
            "cacp:TaxonomyAttestation",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.12.2-trustee-2",
            "99999.13.2-class-c1",
            "99999.14.2-attestation-2",
            "Poison P1",
            "Poison P2",
            "Poison P3",
            "red witness",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        assert_ne!(VALID_TRUSTEE, RED_TRUSTEE);
        assert!(!RED_WITNESS.contains("99999.12.1-trustee-1"));
        assert!(!VALID_FIXTURE.contains("99999.12.2-trustee-2"));
    }

    fn taxonomy_rules() -> Vec<Value> {
        let t = "?t";
        vec![
            rule(
                pos(t, REFUSE_R1, "\"fired\""),
                vec![
                    pos(t, "tier_assertion", "\"yes\""),
                    neg(t, "class_recognized", "\"yes\""),
                ],
            ),
            rule(
                pos(t, REFUSE_R2, "\"fired\""),
                vec![
                    pos(t, "tier_assertion", "\"yes\""),
                    neg(t, "attestation_current", "\"yes\""),
                ],
            ),
            rule(
                pos(t, REFUSE_R3, "\"fired\""),
                vec![
                    pos(t, "tier_assertion", "\"yes\""),
                    pos(t, "class_recognized", "\"yes\""),
                    neg(t, "tier_within_ceiling", "\"yes\""),
                ],
            ),
        ]
    }

    #[allow(dead_code)]
    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("class_recognized", "is", "edb-only"),
            pos("attestation_current", "is", "edb-only"),
            pos("tier_within_ceiling", "is", "edb-only"),
        ]
    }

    fn valid_fixture_facts() -> Vec<Value> {
        vec![
            pos(VALID_TRUSTEE, "tier_assertion", "\"yes\""),
            pos(VALID_TRUSTEE, "class_recognized", "\"yes\""),
            pos(VALID_TRUSTEE, "attestation_current", "\"yes\""),
            pos(VALID_TRUSTEE, "tier_within_ceiling", "\"yes\""),
        ]
    }

    fn red_witness_facts() -> Vec<Value> {
        vec![
            pos(RED_TRUSTEE, "tier_assertion", "\"yes\""),
            pos(RED_TRUSTEE, "class_recognized", "\"yes\""),
        ]
    }

    fn derive(facts: Vec<Value>) -> Value {
        derive_with_rules(taxonomy_rules(), [facts])
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(&taxonomy_rules(), predicate)
    }

    fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), [facts]);
        fired(&resp, refuse)
    }

    #[test]
    fn valid_fixture_fires_no_taxonomy_family() {
        let resp = derive(valid_fixture_facts());
        assert!(
            !fired(&resp, REFUSE_R1),
            "recognized-class trustee must NOT fire R1; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R2),
            "current-attestation trustee must NOT fire R2; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R3),
            "within-ceiling trustee must NOT fire R3; derived: {resp}"
        );

        assert!(
            neutered_fires_family("class_recognized", valid_fixture_facts(), REFUSE_R1),
            "neutered class_recognized must make the valid trustee fire R1 (mutation kill)"
        );
        assert!(
            neutered_fires_family("attestation_current", valid_fixture_facts(), REFUSE_R2),
            "neutered attestation_current must make the valid trustee fire R2 (mutation kill)"
        );
        assert!(
            neutered_fires_family("tier_within_ceiling", valid_fixture_facts(), REFUSE_R3),
            "neutered tier_within_ceiling must make the valid trustee fire R3 (mutation kill)"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_families() {
        let resp = derive(red_witness_facts());
        assert!(
            !fired(&resp, REFUSE_R1),
            "recognized-class trustee must NOT fire R1 (mutually exclusive with R3); derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R2),
            "stale-attestation trustee must fire R2; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R3),
            "tier-escalating trustee must fire R3; derived: {resp}"
        );

        let unrecognized = derive(vec![pos(RED_TRUSTEE, "tier_assertion", "\"yes\"")]);
        assert!(
            fired(&unrecognized, REFUSE_R1),
            "unrecognized-class trustee must fire R1; derived: {unrecognized}"
        );
        assert!(
            fired(&unrecognized, REFUSE_R2),
            "unrecognized-class stale trustee must fire R2; derived: {unrecognized}"
        );
        assert!(
            !fired(&unrecognized, REFUSE_R3),
            "unrecognized-class trustee must NOT fire R3; derived: {unrecognized}"
        );

        let silent = derive_with_rules(neutered_rules("class_recognized"), [red_witness_facts()]);
        assert!(
            !fired(&silent, REFUSE_R3),
            "neutered class_recognized must silence R3 (no vacuous fire)"
        );
        let no_assertions =
            derive_with_rules(neutered_rules("tier_assertion"), [red_witness_facts()]);
        assert!(
            !fired(&no_assertions, REFUSE_R1)
                && !fired(&no_assertions, REFUSE_R2)
                && !fired(&no_assertions, REFUSE_R3),
            "neutered tier_assertion must silence R1, R2 and R3 (no vacuous fire)"
        );
    }

    #[test]
    fn fixture_pair_families_separate_valid_from_red() {
        let both = derive_with_rules(
            taxonomy_rules(),
            [valid_fixture_facts(), red_witness_facts()],
        );
        assert!(
            fired(&both, REFUSE_R2) && fired(&both, REFUSE_R3),
            "mixed estate must still fire R2 and R3; derived: {both}"
        );
        for refuse in [REFUSE_R2, REFUSE_R3] {
            let all_subjects_red = both["facts"]
                .as_array()
                .expect("facts array")
                .iter()
                .filter(|f| f[1].as_str() == Some(refuse))
                .all(|f| f[0].as_str().expect("subject string") == RED_TRUSTEE);
            assert!(
                all_subjects_red,
                "every {refuse} fire must carry the red trustee as subject, never the valid one"
            );
        }

        let both_unrec = derive_with_rules(
            taxonomy_rules(),
            [
                valid_fixture_facts(),
                vec![pos(RED_TRUSTEE, "tier_assertion", "\"yes\"")],
            ],
        );
        assert!(
            fired(&both_unrec, REFUSE_R1) && fired(&both_unrec, REFUSE_R2),
            "mixed estate with unrecognized red trustee must fire R1 and R2; derived: {both_unrec}"
        );
        for refuse in [REFUSE_R1, REFUSE_R2] {
            let all_subjects_red = both_unrec["facts"]
                .as_array()
                .expect("facts array")
                .iter()
                .filter(|f| f[1].as_str() == Some(refuse))
                .all(|f| f[0].as_str().expect("subject string") == RED_TRUSTEE);
            assert!(
                all_subjects_red,
                "every {refuse} fire must carry the red trustee as subject, never the valid one"
            );
        }
    }

    #[test]
    fn stratification_is_lawful_for_the_taxonomy_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": taxonomy_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only taxonomy family: {resp}"
        );
    }
}

// ================================================================================
// 4. 2026 tax-year boundary (datalog-rule, lane D4I-TAX6-8)
// ================================================================================

mod tax_year_2026_boundary {
    use super::*;

    const PROGRAM: &str = include_str!("cacp_tax_year_2026_boundary_statutory_rule.dl");
    const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";
    #[allow(dead_code)]
    const WINDOW_OPEN: &str = "2026-01-01";
    #[allow(dead_code)]
    const WINDOW_CLOSE: &str = "2026-12-31";

    const REFUSE_OUT_OF_WINDOW: &str = "refuse_tax_year_2026_event_out_of_window";
    const REFUSE_STRADDLE: &str = "refuse_tax_year_2026_boundary_straddle";
    const REFUSE_UNPROJECTED: &str = "refuse_tax_year_2026_bound_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_tax_year_2026_bound_out_of_band";

    fn boundary_rules() -> Vec<Value> {
        let e = "?e";
        let s = "?s";
        vec![
            rule(
                pos(e, REFUSE_OUT_OF_WINDOW, "\"fired\""),
                vec![
                    pos(e, "tax_year_event", "\"yes\""),
                    neg(e, "in_tax_year_window", "\"yes\""),
                ],
            ),
            rule(
                pos(e, REFUSE_STRADDLE, "\"fired\""),
                vec![
                    pos(e, "tax_year_event", "\"yes\""),
                    pos(e, "carries_over_boundary", "\"yes\""),
                    neg(e, "attributed_single_year", "\"yes\""),
                ],
            ),
            rule(
                pos(e, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(e, "window_bound_asserted", "\"yes\""),
                    neg(e, "constant_source", "\"yes\""),
                ],
            ),
            rule(
                pos(e, REFUSE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(e, "window_bound_asserted", "\"yes\""),
                    pos(e, "bound_source_iri", s),
                    neg(s, "mu_mem_projection_source", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(&boundary_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("in_tax_year_window", "is", "edb-only"),
            pos("attributed_single_year", "is", "edb-only"),
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
        ]
    }

    fn window_bound(statute: &str, bound: &str) -> String {
        let marker = format!("statute:window{bound} \"");
        let start = statute
            .find(&marker)
            .unwrap_or_else(|| panic!("statute carries no statute:window{bound} fact"));
        let after = &statute[start + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated literal for statute:window{bound}"));
        let d = &after[..end];
        assert!(
            d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
            "statute:window{bound} literal \"{d}\" is not an ISO YYYY-MM-DD date"
        );
        d.to_string()
    }

    fn in_window(created: &str, open: &str, close: &str) -> bool {
        created >= open && created <= close
    }

    #[test]
    fn statutory_window_projection_is_parsed_not_stored() {
        assert_eq!(
            window_bound(PROGRAM, "Open"),
            "2026-01-01",
            "projected window open"
        );
        assert_eq!(
            window_bound(PROGRAM, "Close"),
            "2026-12-31",
            "projected window close"
        );
        assert!(in_window("2026-01-01", "2026-01-01", "2026-12-31"));
        assert!(in_window("2026-12-31", "2026-01-01", "2026-12-31"));
        assert!(!in_window("2025-12-31", "2026-01-01", "2026-12-31"));
        assert!(!in_window("2027-01-01", "2026-01-01", "2026-12-31"));
    }

    #[test]
    fn mutating_the_statute_date_flips_the_projection() {
        let statute =
            "x statute:windowOpen \"2026-01-01\" .\nx statute:windowClose \"2026-12-31\" .\n";
        let open = window_bound(statute, "Open");
        let close = window_bound(statute, "Close");
        assert!(in_window("2026-06-15", &open, &close));
        let mutated = statute.replace(
            "statute:windowClose \"2026-12-31\"",
            "statute:windowClose \"2026-06-01\"",
        );
        assert_ne!(
            mutated, statute,
            "shim must actually mutate the source text"
        );
        let m_close = window_bound(&mutated, "Close");
        assert!(
            !in_window("2026-06-15", &open, &m_close),
            "event 2026-06-15 must flip out of the window once the close moves to 2026-06-01"
        );
    }

    #[test]
    fn program_matches_authored_datalog_rule_fixture() {
        for token in [
            REFUSE_OUT_OF_WINDOW,
            REFUSE_STRADDLE,
            REFUSE_UNPROJECTED,
            REFUSE_OUT_OF_BAND,
            "tax_year_event",
            "in_tax_year_window",
            "carries_over_boundary",
            "attributed_single_year",
            "window_bound_asserted",
            "constant_source",
            "bound_source_iri",
            "mu_mem_projection_source",
            "RFC-L1BB-0000",
            "edb-only",
        ] {
            assert!(
                PROGRAM.contains(token),
                "authored datalog-rule fixture must carry token {token}"
            );
        }
        let program_text = serde_json::to_string(&boundary_rules()).expect("serialize");
        for refuse in [
            REFUSE_OUT_OF_WINDOW,
            REFUSE_STRADDLE,
            REFUSE_UNPROJECTED,
            REFUSE_OUT_OF_BAND,
        ] {
            assert!(
                program_text.contains(refuse),
                "program must carry refuse head {refuse}"
            );
        }
        for line in PROGRAM.lines() {
            if line.trim_start().starts_with("//") || line.trim().starts_with('[') {
                continue;
            }
            assert!(
                !line.contains("2026-01-01") && !line.contains("2026-12-31"),
                "rule body must not hardcode the statutory window: {line}"
            );
        }
    }

    #[test]
    fn strata_check_succeeds_over_the_boundary_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": boundary_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [
            REFUSE_OUT_OF_WINDOW,
            REFUSE_STRADDLE,
            REFUSE_UNPROJECTED,
            REFUSE_OUT_OF_BAND,
        ] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(
            max >= 1,
            "negation-carrying program needs strata above 0: {r}"
        );
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(boundary_rules(), facts)
    }

    #[test]
    fn w1_fires_iff_event_outside_the_window() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("e1", "tax_year_event", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_WINDOW),
            "event without the in-window marker must fire W1; derived: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_STRADDLE), "{fired_case}");

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("e1", "tax_year_event", "\"yes\""),
                pos("e1", "in_tax_year_window", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_OUT_OF_WINDOW),
            "in-window event must NOT fire W1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("e1", "tax_year_event", "\"yes\""),
                pos("e2", "tax_year_event", "\"yes\""),
                pos("e2", "in_tax_year_window", "\"yes\""),
            ],
        ]);
        assert!(
            fires_on(&mixed, REFUSE_OUT_OF_WINDOW, "e1"),
            "out-of-window event named"
        );
        assert!(
            !fires_on(&mixed, REFUSE_OUT_OF_WINDOW, "e2"),
            "in-window event must NOT be named by W1"
        );

        let facts = [
            edb_marker_facts(),
            vec![pos("e1", "tax_year_event", "\"yes\"")],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("tax_year_event"), vec![facts]);
        assert!(
            !fired(&resp, REFUSE_OUT_OF_WINDOW),
            "neutered join predicate must silence W1 (no vacuous fire)"
        );
    }

    #[test]
    fn w2_fires_iff_straddle_lacks_single_year_attribution() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("e1", "tax_year_event", "\"yes\""),
                pos("e1", "carries_over_boundary", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_STRADDLE),
            "straddling event without the single-year marker must fire W2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("e1", "tax_year_event", "\"yes\""),
                pos("e1", "carries_over_boundary", "\"yes\""),
                pos("e1", "attributed_single_year", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_STRADDLE),
            "ledger-attributed straddle must NOT fire W2"
        );

        let not_straddling = derive([
            edb_marker_facts(),
            vec![pos("e1", "tax_year_event", "\"yes\"")],
        ]);
        assert!(
            !fired(&not_straddling, REFUSE_STRADDLE),
            "W2 must not fire without the carries_over_boundary assertion"
        );

        let facts = [
            edb_marker_facts(),
            vec![
                pos("e1", "tax_year_event", "\"yes\""),
                pos("e1", "carries_over_boundary", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("carries_over_boundary"), vec![facts]);
        assert!(
            !fired(&resp, REFUSE_STRADDLE),
            "neutered straddle must silence W2"
        );
    }

    #[test]
    fn w3_fires_iff_bound_constants_were_hardcoded() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("w1", "window_bound_asserted", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "hardcoded window bound must fire W3 (RFC-L1BB-0000 0xE901 class); derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("w1", "window_bound_asserted", "\"yes\""),
                pos("w1", "constant_source", "\"yes\""),
                pos("w1", "bound_source_iri", MU_MEM_SOURCE_BAND),
                pos(MU_MEM_SOURCE_BAND, "mu_mem_projection_source", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "projected bound must NOT fire W3: {clean}"
        );
        assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");

        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("w1", "window_bound_asserted", "\"yes\""),
                pos("w1", "constant_source", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("constant_source"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_UNPROJECTED),
            "neutered negation must flip W3 to fire on a clean bound (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn w4_fires_iff_bound_source_outside_mu_mem_band() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("w2", "window_bound_asserted", "\"yes\""),
                pos("w2", "constant_source", "\"yes\""),
                pos(
                    "w2",
                    "bound_source_iri",
                    "\"urn:example:hardcoded-manifest\"",
                ),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_BAND),
            "out-of-band constant source must fire W4: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("w2", "window_bound_asserted", "\"yes\""),
                pos("w2", "constant_source", "\"yes\""),
                pos("w2", "bound_source_iri", "urn:oid:1.3.6.1.2.mu_mem"),
                pos(
                    "urn:oid:1.3.6.1.2.mu_mem",
                    "mu_mem_projection_source",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_OUT_OF_BAND),
            "in-band source must NOT fire W4: {clean}"
        );

        let facts = [
            edb_marker_facts(),
            vec![
                pos("w2", "window_bound_asserted", "\"yes\""),
                pos("w2", "constant_source", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("bound_source_iri"), vec![facts]);
        assert!(
            !fired(&resp, REFUSE_OUT_OF_BAND),
            "neutered join must silence W4"
        );
    }

    #[test]
    fn families_are_independent() {
        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("e1", "tax_year_event", "\"yes\""),
                pos("e1", "in_tax_year_window", "\"yes\""),
                pos("e2", "tax_year_event", "\"yes\""),
                pos("e2", "in_tax_year_window", "\"yes\""),
                pos("e2", "carries_over_boundary", "\"yes\""),
                pos("e2", "attributed_single_year", "\"yes\""),
                pos("w1", "window_bound_asserted", "\"yes\""),
                pos("w1", "constant_source", "\"yes\""),
                pos("w1", "bound_source_iri", MU_MEM_SOURCE_BAND),
                pos(MU_MEM_SOURCE_BAND, "mu_mem_projection_source", "\"yes\""),
            ],
        ]);
        for refuse in [
            REFUSE_OUT_OF_WINDOW,
            REFUSE_STRADDLE,
            REFUSE_UNPROJECTED,
            REFUSE_OUT_OF_BAND,
        ] {
            assert!(
                !fired(&clean, refuse),
                "{refuse} must be silent on the fully clean estate"
            );
        }

        let poisoned = derive([
            edb_marker_facts(),
            vec![
                pos("e1", "tax_year_event", "\"yes\""),
                pos("e1", "carries_over_boundary", "\"yes\""),
                pos("w1", "window_bound_asserted", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&poisoned, REFUSE_OUT_OF_WINDOW),
            "W1 on the poisoned estate"
        );
        assert!(
            fired(&poisoned, REFUSE_STRADDLE),
            "W2 on the poisoned estate"
        );
        assert!(
            fired(&poisoned, REFUSE_UNPROJECTED),
            "W3 on the poisoned estate"
        );
    }

    #[test]
    fn window_projection_parser_is_not_vacuous() {
        let poisoned = "x statute:windowClose \"not-a-date\" .\n";
        let result = std::panic::catch_unwind(|| window_bound(poisoned, "Close"));
        assert!(
            result.is_err(),
            "malformed date literal must fail the projection parse"
        );
        let empty = "x statute:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| window_bound(empty, "Close"));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
    }
}

// ================================================================================
// 5. 2026 tax-year boundary (0xE131 fixture pair, lane D4I-TAX6-4)
// ================================================================================

mod tax_year_boundary_e131 {
    use super::*;

    const VALID_FIXTURE: &str = include_str!(
        "fixtures/cacp_e131_tax_year_boundary_2026/cacp_tax_year_boundary_2026_valid.ttl"
    );
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_e131_tax_year_boundary_2026/cacp_tax_year_boundary_2026_red_witness.ttl"
    );

    const REFUSE_R1: &str = "refuse_cacp_0xE131_tax_year_filing_outside_window";
    const REFUSE_R2: &str = "refuse_cacp_0xE131_tax_year_line_outside_window";

    const VALID_FILER: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.3-filer-taxyear-1\"";
    const VALID_LINE: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.4-line-4\"";
    const RED_FILER: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.4-filer-taxyear-2\"";
    const RED_LINE: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.5-line-5\"";

    #[test]
    fn tax_year_window_projection_is_integer_exact() {
        let epoch_day = |secs: i64| secs / 86_400;
        assert_eq!(epoch_day(1_767_225_600), 20_454, "2026-01-01 epoch day");
        assert_eq!(epoch_day(1_798_761_600), 20_819, "2027-01-01 epoch day");
        assert_eq!(
            epoch_day(1_798_761_600) - 1,
            20_818,
            "2026-12-31 epoch day (2026 has 365 days)"
        );
        assert!(20_454 < 20_818);
        assert!(20_820 > 20_818, "red filingDay after the 2026 close");
        assert!(20_370 < 20_454, "red lineDay before the 2026 open");
        assert_ne!(20_820, 20_818);
    }

    fn integer_facts(fixture: &str, pred: &str) -> Vec<i64> {
        let marker = format!("cacp:{pred} \"");
        let mut out = Vec::new();
        let mut rest = fixture;
        while let Some(start) = rest.find(&marker) {
            let after = &rest[start + marker.len()..];
            let end = after
                .find('"')
                .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
            let digits = &after[..end];
            let v: i64 = digits.parse().unwrap_or_else(|_| {
                panic!("cacp:{pred} literal \"{digits}\" is not an integer — float or malformed day encoding in the projection source")
            });
            out.push(v);
            rest = &after[end..];
        }
        assert!(
            !out.is_empty(),
            "projection source carries no cacp:{pred} facts"
        );
        out
    }

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.9.1-boundary-gate-2026",
            "99999.7.3-filer-taxyear-1",
            "99999.8.4-line-4",
            "cacp:taxYearStartDay",
            "cacp:taxYearEndDay",
            "cacp:attributedToFiler",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.9.2-boundary-gate-2026",
            "99999.7.4-filer-taxyear-2",
            "99999.8.5-line-5",
            "Red witness",
            "Poison P1",
            "Poison P2",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        assert_ne!(VALID_FILER, RED_FILER);
        assert!(!RED_WITNESS.contains("99999.8.4-line-4"));
        assert!(!VALID_FIXTURE.contains("99999.8.5-line-5"));
        assert!(!VALID_FIXTURE.contains("99999.7.4-filer-taxyear-2"));
        assert!(!RED_WITNESS.contains("99999.7.3-filer-taxyear-1"));

        assert_eq!(
            integer_facts(VALID_FIXTURE, "taxYearStartDay"),
            integer_facts(RED_WITNESS, "taxYearStartDay"),
            "the window open is a single projected constant across the pair"
        );
        assert_eq!(
            integer_facts(VALID_FIXTURE, "taxYearEndDay"),
            integer_facts(RED_WITNESS, "taxYearEndDay"),
            "the window close is a single projected constant across the pair"
        );
        assert_eq!(
            integer_facts(VALID_FIXTURE, "taxYearStartDay"),
            vec![20_454]
        );
        assert_eq!(integer_facts(VALID_FIXTURE, "taxYearEndDay"), vec![20_818]);
    }

    fn projected_facts(fixture: &str, filer: &str, line: &str) -> (Vec<Value>, i64, i64, i64) {
        let start = integer_facts(fixture, "taxYearStartDay")[0];
        let end = integer_facts(fixture, "taxYearEndDay")[0];
        let filing_day = integer_facts(fixture, "filingDay")[0];
        let line_day = integer_facts(fixture, "lineDay")[0];

        let mut facts = vec![
            json!([format!("{filer}"), "tax_year_filing", "\"yes\""]),
            json!([format!("{line}"), "tax_filing_line", "\"yes\""]),
        ];
        if start <= filing_day && filing_day <= end {
            facts.push(json!([filer, "in_window", "\"yes\""]));
        }
        if start <= line_day && line_day <= end {
            facts.push(json!([line, "line_in_window", "\"yes\""]));
        }
        (facts, start, end, filing_day.min(line_day))
    }

    fn boundary_rules() -> Vec<Value> {
        let f = "?f";
        let l = "?l";
        vec![
            rule(
                pos(f, REFUSE_R1, "\"fired\""),
                vec![
                    pos(f, "tax_year_filing", "\"yes\""),
                    neg(f, "in_window", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_R2, "\"fired\""),
                vec![
                    pos(l, "tax_filing_line", "\"yes\""),
                    neg(l, "line_in_window", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(&boundary_rules(), predicate)
    }

    fn derive(facts: Vec<Value>) -> Value {
        derive_with_rules(boundary_rules(), [facts])
    }

    fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), [facts]);
        fired(&resp, refuse)
    }

    #[test]
    fn valid_fixture_fires_no_e131_family() {
        let (facts, start, end, _) = projected_facts(VALID_FIXTURE, VALID_FILER, VALID_LINE);
        assert!(
            start <= 20_600 && 20_600 <= end,
            "valid filing day in window"
        );
        let resp = derive(facts);
        assert!(
            !fired(&resp, REFUSE_R1),
            "in-window filer must NOT fire R1; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R2),
            "in-window line must NOT fire R2; derived: {resp}"
        );

        let (facts2, _, _, _) = projected_facts(VALID_FIXTURE, VALID_FILER, VALID_LINE);
        assert!(
            neutered_fires_family("in_window", facts2, REFUSE_R1),
            "neutered in_window must make the valid filer fire R1 (mutation kill)"
        );
        let (facts3, _, _, _) = projected_facts(VALID_FIXTURE, VALID_FILER, VALID_LINE);
        assert!(
            neutered_fires_family("line_in_window", facts3, REFUSE_R2),
            "neutered line_in_window must make the valid line fire R2 (mutation kill)"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_families() {
        let (facts, start, end, _) = projected_facts(RED_WITNESS, RED_FILER, RED_LINE);
        assert_eq!(start, 20_454);
        assert_eq!(end, 20_818);
        assert!(
            !facts
                .iter()
                .any(|f| f.get(1).and_then(|p| p.as_str()) == Some("in_window")),
            "fold must NOT inject in_window for the after-close filer (P1)"
        );
        assert!(
            !facts
                .iter()
                .any(|f| f.get(1).and_then(|p| p.as_str()) == Some("line_in_window")),
            "fold must NOT inject line_in_window for the prior-year line (P2)"
        );

        let resp = derive(facts);
        assert!(
            fired(&resp, REFUSE_R1),
            "after-close filer must fire R1; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R2),
            "prior-year line must fire R2; derived: {resp}"
        );

        let (facts2, _, _, _) = projected_facts(RED_WITNESS, RED_FILER, RED_LINE);
        let no_filing = derive_with_rules(neutered_rules("tax_year_filing"), [facts2]);
        assert!(
            !fired(&no_filing, REFUSE_R1),
            "neutered tax_year_filing must silence R1 (no vacuous fire)"
        );
        let (facts3, _, _, _) = projected_facts(RED_WITNESS, RED_FILER, RED_LINE);
        let no_line = derive_with_rules(neutered_rules("tax_filing_line"), [facts3]);
        assert!(
            !fired(&no_line, REFUSE_R2),
            "neutered tax_filing_line must silence R2 (no vacuous fire)"
        );
    }

    #[test]
    fn fixture_pair_families_separate_valid_from_red() {
        let (vf, _, _, _) = projected_facts(VALID_FIXTURE, VALID_FILER, VALID_LINE);
        let (rf, _, _, _) = projected_facts(RED_WITNESS, RED_FILER, RED_LINE);
        let mut both = vf.clone();
        both.extend(rf.clone());
        let both = derive(both);
        assert!(
            fired(&both, REFUSE_R1) && fired(&both, REFUSE_R2),
            "mixed estate must still fire both families; derived: {both}"
        );
        for refuse in [REFUSE_R1, REFUSE_R2] {
            let all_subjects_red = both["facts"]
                .as_array()
                .expect("facts array")
                .iter()
                .filter(|f| f[1].as_str() == Some(refuse))
                .all(|f| {
                    let s = f[0].as_str().expect("subject string");
                    s == RED_FILER || s == RED_LINE
                });
            assert!(
                all_subjects_red,
                "every {refuse} fire must carry a red-witness subject, never a valid one"
            );
        }
    }

    #[test]
    fn stratification_is_lawful_for_the_tax_year_boundary_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": boundary_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only boundary family: {resp}"
        );
    }

    #[test]
    fn fixtures_carry_no_float_or_textual_day_encoding() {
        for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
            for pred in ["taxYearStartDay", "taxYearEndDay", "filingDay", "lineDay"] {
                for v in integer_facts(fixture, pred) {
                    assert!(v > 0, "{name}: {pred} must be a positive integer epoch day");
                }
            }
            for banned in ["20454.0", "20818.0", "\"2026-01-01\"", "\"2026-12-31\""] {
                assert!(
                    !fixture.contains(banned),
                    "{name}: float/textual day encoding {banned} is banned; epoch days are the sole carrier"
                );
            }
        }
    }

    #[test]
    fn integer_fact_parser_is_not_vacuous() {
        let poisoned = "x cacp:filingDay \"20600.5\" ;\n";
        let result = std::panic::catch_unwind(|| integer_facts(poisoned, "filingDay"));
        assert!(
            result.is_err(),
            "float day literal must fail the projection parse"
        );
        let empty = "x cacp:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| integer_facts(empty, "taxYearStartDay"));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
    }
}
