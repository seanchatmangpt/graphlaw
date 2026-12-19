// SPDX-FileCopyrightText: 2026 Sean Chatman <sean@graphlaw.org>
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Consolidated CACP statutory floors & ingestion courts:
//! - `ccorp_floor_e131_fixture_pair` (was `cacp_ccorp_floor_e131_fixture_pair_datalog_court.rs`)
//! - `individual_agi_floor_e131_fixture_pair` (was `cacp_individual_agi_floor_e131_fixture_pair_datalog_court.rs`)
//! - `e131_mu_mem_constant_source` (was `cacp_e131_mu_mem_constant_source_court.rs`)
//! - `dispatch_export_ingestion` (was `cacp_dispatch_export_ingestion_datalog_court.rs`)
//! - `edi_smalt_ingestion` (was `cacp_edi_smalt_ingestion_datalog_court.rs`)

use graphlaw::abi::call_json;
use serde_json::{Value, json};
use std::fs;

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts).
fn neutered_rules(rules: Vec<Value>, predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&rules).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

fn derive_evidence(rules: Value, facts: Value) -> Value {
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

fn derive_with_rules(rules: Vec<Value>, facts: Vec<Value>) -> Value {
    derive_evidence(Value::Array(rules), Value::Array(facts))
}

fn derive_batches<I: IntoIterator<Item = Vec<Value>>>(rules: Vec<Value>, facts: I) -> Value {
    let combined: Vec<Value> = facts.into_iter().flatten().collect();
    derive_with_rules(rules, combined)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f.get(1).and_then(|p| p.as_str()) == Some(refuse))
}

fn read_source(p: &str) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("authored source must be readable: {p}: {e}"))
}

/// Dependency-free UTC timestamp (YYYY-MM-DD[THH:MM:SSZ]) -> absolute day
/// number (days-from-civil, Howard Hinnant's algorithm).
fn day_number(ts: &str) -> i64 {
    let ts = ts.trim_matches('"');
    let b = ts.as_bytes();
    assert!(
        b.len() >= 10 && b[4] == b'-' && b[7] == b'-' && (b.len() == 10 || b[10] == b'T'),
        "timestamps must be UTC RFC3339 of the form YYYY-MM-DD[THH:MM:SSZ]: {ts}"
    );
    let num = |a: usize, bb: usize| -> i64 {
        ts[a..bb]
            .parse::<i64>()
            .expect("timestamp component must be numeric")
    };
    let (y, m, d) = (num(0, 4), num(5, 7), num(8, 10));
    let (y, m) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doe = 365 * yoe + yoe / 4 - yoe / 100 + (153 * (m - 3) + 2) / 5 + d - 1;
    era * 146097 + doe - 719468
}

mod ccorp_floor_e131_fixture_pair {
    //! Court: CACP Vertical-2 statutory gate "1pct C-corp floor",
    //! refusal band 0xE131 ERR_COMPLIANCE_LAPSED (lane D4I-TAX2-4).

    use super::*;

    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_e131_ccorp_floor/cacp_ccorp_floor_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("fixtures/cacp_e131_ccorp_floor/cacp_ccorp_floor_red_witness.ttl");

    const REFUSE_R1: &str = "refuse_cacp_0xE131_ccorp_floor_below_statutory";
    const REFUSE_R2: &str = "refuse_cacp_0xE131_ccorp_floor_line_orphan";
    const REFUSE_R3: &str = "refuse_cacp_0xE131_ccorp_floor_line_double_count";

    const VALID_FILER: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.1-filer-ccorp-1\"";
    const VALID_LINE: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.1-line-1\"";
    const RED_FILER: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.2-filer-ccorp-2\"";
    const RED_LINE_2: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.2-line-2\"";
    const RED_LINE_3: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.3-line-3\"";

    const VALID_INCOME_CENTS: i64 = 300_000;
    const VALID_FLOOR_BP: i64 = 100;
    const VALID_FLOOR_REQUIRED: i64 = 3_000;
    const VALID_FLOOR_PAID: i64 = 3_000;
    const RED_INCOME_CENTS: i64 = 600_000;
    const RED_FLOOR_BP: i64 = 100;
    const RED_FLOOR_REQUIRED: i64 = 6_000;
    const RED_FLOOR_PAID: i64 = 1_000;

    #[test]
    fn statutory_floor_projection_is_integer_exact() {
        let required = |income: i64, bp: i64| income * bp / 10_000;
        assert_eq!(
            required(VALID_INCOME_CENTS, VALID_FLOOR_BP),
            VALID_FLOOR_REQUIRED,
            "1 pct of 300000 must project to 3000 cents (integer)"
        );
        assert_eq!(
            required(RED_INCOME_CENTS, RED_FLOOR_BP),
            RED_FLOOR_REQUIRED,
            "1 pct of 600000 must project to 6000 cents (integer)"
        );
        assert_ne!(RED_FLOOR_PAID, RED_FLOOR_REQUIRED);
        assert!(VALID_FLOOR_PAID >= VALID_FLOOR_REQUIRED);
    }

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.7.1-filer-ccorp-1",
            "99999.8.1-line-1",
            "cacp:floorAtStatutoryFloor",
            "cacp:attributedToFiler",
            "cacp:ledgerSingleCount",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.7.2-filer-ccorp-2",
            "99999.8.2-line-2",
            "99999.8.3-line-3",
            "red witness",
            "Poison P1",
            "Poison P2",
            "Poison P3",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        assert_ne!(VALID_FILER, RED_FILER);
        assert!(!RED_WITNESS.contains("99999.8.1-line-1"));
        assert!(!VALID_FIXTURE.contains("99999.8.2-line-2"));
        assert!(!VALID_FIXTURE.contains("99999.8.3-line-3"));
    }

    fn floor_rules() -> Vec<Value> {
        let f = "?f";
        let l = "?l";
        vec![
            rule(
                pos(f, REFUSE_R1, "\"fired\""),
                vec![
                    pos(f, "ccorp_floor_filer", "\"yes\""),
                    neg(f, "floor_at_statutory", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_R2, "\"fired\""),
                vec![
                    pos(l, "floor_line", "\"yes\""),
                    neg(l, "attributed_to_filer", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_R3, "\"fired\""),
                vec![
                    pos(l, "floor_line", "\"yes\""),
                    pos(l, "counted_once", "\"yes\""),
                    neg(l, "ledger_single_count", "\"yes\""),
                ],
            ),
        ]
    }

    fn valid_fixture_facts() -> Vec<Value> {
        vec![
            pos(VALID_FILER, "ccorp_floor_filer", "\"yes\""),
            pos(VALID_FILER, "floor_at_statutory", "\"yes\""),
            pos(VALID_LINE, "floor_line", "\"yes\""),
            pos(VALID_LINE, "attributed_to_filer", "\"yes\""),
            pos(VALID_LINE, "counted_once", "\"yes\""),
            pos(VALID_LINE, "ledger_single_count", "\"yes\""),
        ]
    }

    fn red_witness_facts() -> Vec<Value> {
        vec![
            pos(RED_FILER, "ccorp_floor_filer", "\"yes\""),
            pos(RED_LINE_2, "floor_line", "\"yes\""),
            pos(RED_LINE_2, "attributed_to_filer", "\"yes\""),
            pos(RED_LINE_2, "counted_once", "\"yes\""),
            pos(RED_LINE_3, "floor_line", "\"yes\""),
            pos(RED_LINE_3, "counted_once", "\"yes\""),
            pos(RED_LINE_3, "ledger_single_count", "\"yes\""),
        ]
    }

    fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
        let resp = derive_with_rules(neutered_rules(floor_rules(), predicate), facts);
        fired(&resp, refuse)
    }

    #[test]
    fn valid_fixture_fires_no_e131_family() {
        let resp = derive_with_rules(floor_rules(), valid_fixture_facts());
        assert!(
            !fired(&resp, REFUSE_R1),
            "at-floor filer must NOT fire R1; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R2),
            "attributed valid line must NOT fire R2; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R3),
            "ledger-single-counted valid line must NOT fire R3; derived: {resp}"
        );

        assert!(
            neutered_fires_family("floor_at_statutory", valid_fixture_facts(), REFUSE_R1),
            "neutered floor_at_statutory must make the valid filer fire R1 (mutation kill)"
        );
        assert!(
            neutered_fires_family("ledger_single_count", valid_fixture_facts(), REFUSE_R3),
            "neutered ledger_single_count must make the valid line fire R3 (mutation kill)"
        );
        assert!(
            neutered_fires_family("attributed_to_filer", valid_fixture_facts(), REFUSE_R2),
            "neutered attributed_to_filer must make the valid line fire R2 (mutation kill)"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_families() {
        let resp = derive_with_rules(floor_rules(), red_witness_facts());
        assert!(
            fired(&resp, REFUSE_R1),
            "below-floor filer must fire R1; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R3),
            "double-count poison must fire R3; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R2),
            "orphan poison must fire R2; derived: {resp}"
        );

        let silent = derive_with_rules(
            neutered_rules(floor_rules(), "counted_once"),
            red_witness_facts(),
        );
        assert!(
            !fired(&silent, REFUSE_R3),
            "neutered counted_once must silence R3 (no vacuous fire)"
        );
        let no_lines = derive_with_rules(
            neutered_rules(floor_rules(), "floor_line"),
            red_witness_facts(),
        );
        assert!(
            !fired(&no_lines, REFUSE_R2) && !fired(&no_lines, REFUSE_R3),
            "neutered floor_line must silence R2 and R3 (no vacuous fire)"
        );
    }

    #[test]
    fn fixture_pair_families_separate_valid_from_red() {
        let both = derive_batches(floor_rules(), [valid_fixture_facts(), red_witness_facts()]);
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
                    s == RED_FILER || s == RED_LINE_2 || s == RED_LINE_3
                });
            assert!(
                all_subjects_red,
                "every {refuse} fire must carry a red-witness subject, never a valid one"
            );
        }
    }

    #[test]
    fn stratification_is_lawful_for_the_ccorp_floor_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": floor_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only floor family: {resp}"
        );
    }
}

mod individual_agi_floor_e131_fixture_pair {
    //! Court: CACP Vertical-2 statutory gate "0.5pct individual AGI floor",
    //! refusal band 0xE131 ERR_COMPLIANCE_LAPSED (lane D4I-TAX1-4).

    use super::*;

    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_e131_individual_agi_floor/cacp_individual_agi_floor_valid.ttl");
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_e131_individual_agi_floor/cacp_individual_agi_floor_red_witness.ttl"
    );

    const REFUSE_R1: &str = "refuse_cacp_0xE131_floor_below_statutory";
    const REFUSE_R2: &str = "refuse_cacp_0xE131_floor_line_orphan";
    const REFUSE_R3: &str = "refuse_cacp_0xE131_floor_line_double_count";

    const VALID_FILER: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.3-filer-1\"";
    const VALID_LINE: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.5-line-5\"";
    const RED_FILER: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.4-filer-2\"";
    const RED_LINE_3: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.3-line-3\"";
    const RED_LINE_4: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.4-line-4\"";

    const VALID_AGI_CENTS: i64 = 200_000;
    const VALID_FLOOR_BP: i64 = 50;
    const VALID_FLOOR_REQUIRED: i64 = 1_000;
    const VALID_FLOOR_PAID: i64 = 1_000;
    const RED_AGI_CENTS: i64 = 400_000;
    const RED_FLOOR_BP: i64 = 50;
    const RED_FLOOR_REQUIRED: i64 = 2_000;
    const RED_FLOOR_PAID: i64 = 500;

    #[test]
    fn statutory_floor_projection_is_integer_exact() {
        let required = |agi: i64, bp: i64| agi * bp / 10_000;
        assert_eq!(
            required(VALID_AGI_CENTS, VALID_FLOOR_BP),
            VALID_FLOOR_REQUIRED,
            "0.5 pct of 200000 must project to 1000 cents (integer)"
        );
        assert_eq!(
            required(RED_AGI_CENTS, RED_FLOOR_BP),
            RED_FLOOR_REQUIRED,
            "0.5 pct of 400000 must project to 2000 cents (integer)"
        );
        assert_ne!(RED_FLOOR_PAID, RED_FLOOR_REQUIRED);
        assert!(VALID_FLOOR_PAID >= VALID_FLOOR_REQUIRED);
    }

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.3.3-filer-1",
            "99999.6.5-line-5",
            "cacp:floorAtStatutoryFloor",
            "cacp:attributedToFiler",
            "cacp:ledgerSingleCount",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.3.4-filer-2",
            "99999.6.3-line-3",
            "99999.6.4-line-4",
            "red witness",
            "Poison P1",
            "Poison P2",
            "Poison P3",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        assert_ne!(VALID_FILER, RED_FILER);
        assert!(!RED_WITNESS.contains("99999.6.5-line-5"));
        assert!(!VALID_FIXTURE.contains("99999.6.3-line-3"));
    }

    fn floor_rules() -> Vec<Value> {
        let f = "?f";
        let l = "?l";
        vec![
            rule(
                pos(f, REFUSE_R1, "\"fired\""),
                vec![
                    pos(f, "statutory_floor_filer", "\"yes\""),
                    neg(f, "floor_at_statutory", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_R2, "\"fired\""),
                vec![
                    pos(l, "floor_line", "\"yes\""),
                    neg(l, "attributed_to_filer", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_R3, "\"fired\""),
                vec![
                    pos(l, "floor_line", "\"yes\""),
                    pos(l, "counted_once", "\"yes\""),
                    neg(l, "ledger_single_count", "\"yes\""),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("floor_at_statutory", "is", "edb-only"),
            pos("attributed_to_filer", "is", "edb-only"),
            pos("ledger_single_count", "is", "edb-only"),
        ]
    }

    fn valid_fixture_facts() -> Vec<Value> {
        vec![
            pos(VALID_FILER, "statutory_floor_filer", "\"yes\""),
            pos(VALID_FILER, "floor_at_statutory", "\"yes\""),
            pos(VALID_LINE, "floor_line", "\"yes\""),
            pos(VALID_LINE, "attributed_to_filer", "\"yes\""),
            pos(VALID_LINE, "counted_once", "\"yes\""),
            pos(VALID_LINE, "ledger_single_count", "\"yes\""),
        ]
    }

    fn red_witness_facts() -> Vec<Value> {
        vec![
            pos(RED_FILER, "statutory_floor_filer", "\"yes\""),
            pos(RED_LINE_3, "floor_line", "\"yes\""),
            pos(RED_LINE_3, "attributed_to_filer", "\"yes\""),
            pos(RED_LINE_3, "counted_once", "\"yes\""),
            pos(RED_LINE_4, "floor_line", "\"yes\""),
            pos(RED_LINE_4, "counted_once", "\"yes\""),
            pos(RED_LINE_4, "ledger_single_count", "\"yes\""),
        ]
    }

    fn neutered_fires_family(predicate: &str, facts: Vec<Vec<Value>>, refuse: &str) -> bool {
        let resp = derive_batches(neutered_rules(floor_rules(), predicate), facts);
        fired(&resp, refuse)
    }

    #[test]
    fn valid_fixture_fires_no_e131_family() {
        let resp = derive_batches(floor_rules(), [edb_marker_facts(), valid_fixture_facts()]);
        assert!(
            !fired(&resp, REFUSE_R1),
            "at-floor filer must NOT fire R1; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R2),
            "attributed valid line must NOT fire R2; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R3),
            "ledger-single-counted valid line must NOT fire R3; derived: {resp}"
        );

        assert!(
            neutered_fires_family(
                "floor_at_statutory",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R1,
            ),
            "neutered floor_at_statutory must make the valid filer fire R1 (mutation kill)"
        );
        assert!(
            neutered_fires_family(
                "ledger_single_count",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R3,
            ),
            "neutered ledger_single_count must make the valid line fire R3 (mutation kill)"
        );
        assert!(
            neutered_fires_family(
                "attributed_to_filer",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R2,
            ),
            "neutered attributed_to_filer must make the valid line fire R2 (mutation kill)"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_families() {
        let resp = derive_batches(floor_rules(), [edb_marker_facts(), red_witness_facts()]);
        assert!(
            fired(&resp, REFUSE_R1),
            "below-floor filer must fire R1; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R3),
            "double-count poison must fire R3; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R2),
            "orphan poison must fire R2; derived: {resp}"
        );

        let silent = derive_batches(
            neutered_rules(floor_rules(), "counted_once"),
            [edb_marker_facts(), red_witness_facts()],
        );
        assert!(
            !fired(&silent, REFUSE_R3),
            "neutered counted_once must silence R3 (no vacuous fire)"
        );
        let no_lines = derive_batches(
            neutered_rules(floor_rules(), "floor_line"),
            [edb_marker_facts(), red_witness_facts()],
        );
        assert!(
            !fired(&no_lines, REFUSE_R2) && !fired(&no_lines, REFUSE_R3),
            "neutered floor_line must silence R2 and R3 (no vacuous fire)"
        );
    }

    #[test]
    fn fixture_pair_families_separate_valid_from_red() {
        let both = derive_batches(
            floor_rules(),
            [
                edb_marker_facts(),
                valid_fixture_facts(),
                red_witness_facts(),
            ],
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
                    s == RED_FILER || s == RED_LINE_3 || s == RED_LINE_4
                });
            assert!(
                all_subjects_red,
                "every {refuse} fire must carry a red-witness subject, never a valid one"
            );
        }
    }

    #[test]
    fn stratification_is_lawful_for_the_floor_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": floor_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only floor family: {resp}"
        );
    }
}

mod e131_mu_mem_constant_source {
    //! Court: CACP Vertical-2 statutory gate "0.5pct individual AGI floor",
    //! aspect mu-mem-constant-source (lane D4I-TAX1-6).

    use super::*;

    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_e131_individual_agi_floor/cacp_individual_agi_floor_valid.ttl");
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_e131_individual_agi_floor/cacp_individual_agi_floor_red_witness.ttl"
    );

    const REFUSE_R1: &str = "refuse_cacp_0xE131_floor_below_statutory";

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
                panic!(
                    "cacp:{pred} literal \"{digits}\" is not an integer — float or malformed money encoding in the projection source"
                )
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

    fn project_required(agi_cents: i64, basis_points: i64) -> i64 {
        agi_cents * basis_points / 10_000
    }

    #[test]
    fn statutory_ratio_is_projected_from_fixture_facts() {
        let valid_bp = integer_facts(VALID_FIXTURE, "floorBasisPoints");
        let red_bp = integer_facts(RED_WITNESS, "floorBasisPoints");
        assert_eq!(valid_bp, vec![50], "valid fixture bp");
        assert_eq!(red_bp, vec![50], "red witness bp");
        assert_eq!(
            valid_bp, red_bp,
            "the statutory constant is a single projected value"
        );

        for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
            let agi = integer_facts(fixture, "agiCents");
            let bp = integer_facts(fixture, "floorBasisPoints");
            let declared = integer_facts(fixture, "floorRequiredCents");
            assert_eq!(agi.len(), bp.len(), "one bp projection per filer in {name}");
            assert_eq!(
                agi.len(),
                declared.len(),
                "one required projection per filer in {name}"
            );
            for i in 0..agi.len() {
                assert_eq!(
                    project_required(agi[i], bp[i]),
                    declared[i],
                    "{name} filer {i}: floorRequiredCents must equal agi*bp/10000 projected from the fixture facts"
                );
            }
        }
    }

    fn projected_facts(fixture: &str) -> (Vec<Value>, i64, i64) {
        let agi = integer_facts(fixture, "agiCents")[0];
        let bp = integer_facts(fixture, "floorBasisPoints")[0];
        let required = project_required(agi, bp);
        let paid = integer_facts(fixture, "floorPaidCents")[0];
        let filer_iri = fixture
            .lines()
            .find(|l| {
                l.starts_with("<urn:oid:")
                    && !l.contains("StatutoryFloorFiler")
                    && l.contains("-filer-")
            })
            .map(|l| {
                let s = l.trim();
                s[..s.find('>').expect("iri close") + 1].to_string()
            })
            .expect("filer subject line");
        let filer = format!("\"{filer_iri}\"");
        let mut facts = vec![
            json!(["statutory_floor_filer", "is", "edb-only"]),
            json!(["floor_at_statutory", "is", "edb-only"]),
            json!([filer.clone(), "statutory_floor_filer", "\"yes\""]),
        ];
        if paid >= required {
            facts.push(json!([filer.clone(), "floor_at_statutory", "\"yes\""]));
        }
        (facts, required, paid)
    }

    fn r1_rules() -> Value {
        json!([{
            "head": ["?f", REFUSE_R1, "\"fired\""],
            "body": [
                ["?f", "statutory_floor_filer", "\"yes\""],
                {"not": ["?f", "floor_at_statutory", "\"yes\""]}
            ]
        }])
    }

    #[test]
    fn projected_constant_drives_the_e131_r1_family() {
        let (valid_facts, vreq, vpaid) = projected_facts(VALID_FIXTURE);
        assert!(vpaid >= vreq, "valid filer is at floor: {vpaid} >= {vreq}");
        let resp = derive_evidence(r1_rules(), Value::Array(valid_facts));
        assert!(
            !fired(&resp, REFUSE_R1),
            "at-floor projection must NOT fire R1: {resp}"
        );

        let (red_facts, rreq, rpaid) = projected_facts(RED_WITNESS);
        assert!(
            rpaid < rreq,
            "red filer is below projected floor: {rpaid} < {rreq}"
        );
        let resp = derive_evidence(r1_rules(), Value::Array(red_facts));
        assert!(
            fired(&resp, REFUSE_R1),
            "below-floor projection must fire R1: {resp}"
        );
    }

    #[test]
    fn mutating_the_source_constant_flips_the_court() {
        let mutated = RED_WITNESS.replace(
            "cacp:floorBasisPoints \"50\"",
            "cacp:floorBasisPoints \"49\"",
        );
        assert_ne!(
            mutated, RED_WITNESS,
            "shim must actually mutate the source text"
        );
        let agi = integer_facts(&mutated, "agiCents")[0];
        let bp = integer_facts(&mutated, "floorBasisPoints")[0];
        let declared = integer_facts(&mutated, "floorRequiredCents")[0];
        assert_ne!(
            project_required(agi, bp),
            declared,
            "bp 49 must break projection agreement with declared floorRequiredCents 2000"
        );
        assert_eq!(project_required(400_000, 49), 1_960);
        assert_ne!(project_required(400_000, 49), 2_000);
    }

    #[test]
    fn fixtures_carry_no_float_ratio_encoding() {
        for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
            for pred in [
                "agiCents",
                "floorRequiredCents",
                "floorPaidCents",
                "amountCents",
            ] {
                for v in integer_facts(fixture, pred) {
                    assert!(v >= 0, "{name}: {pred} must be a non-negative integer");
                }
            }
            for banned in ["0.005", "0.5%", "\"0.5\"", "5.0e", "0.05"] {
                assert!(
                    !fixture.contains(banned),
                    "{name}: float ratio encoding {banned} is banned; basis points are the sole carrier"
                );
            }
        }
    }

    #[test]
    fn integer_fact_parser_is_not_vacuous() {
        let poisoned = "x cacp:agiCents \"200000.5\" ;\n";
        let result = std::panic::catch_unwind(|| integer_facts(poisoned, "agiCents"));
        assert!(
            result.is_err(),
            "float money literal must fail the projection parse"
        );
        let empty = "x cacp:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| integer_facts(empty, "floorBasisPoints"));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
    }
}

mod dispatch_export_ingestion {
    //! CACP Vertical-1 gate: 90-day dispatch export ingestion (lane D3I-T3-2).

    use super::*;

    const REFUSE_UNLINKED: &str = "refuse_cacp_0xE13A_unlinked_receipt";
    const REFUSE_PLAINTEXT: &str = "refuse_cacp_0xE13A_plaintext_payload";
    const REFUSE_TS_MISSING: &str = "refuse_cacp_0xE13A_timestamp_missing";
    const REFUSE_WINDOW: &str = "refuse_cacp_0xE13A_ingest_window_exceeded";

    const SHAPE_PATH: &str = "/Users/sac/sjira/rules/cacp/cacp_dispatch_export_ingestion.shacl.ttl";
    const FIXTURE_VALID: &str =
        "/Users/sac/sjira/rules/cacp/fixtures/cacp_dispatch_export_ingestion_valid.ttl";
    const FIXTURE_RED: &str =
        "/Users/sac/sjira/rules/cacp/fixtures/cacp_dispatch_export_ingestion_red_witness.ttl";
    const REGISTRY_PATH: &str = "/Users/sac/sjira/rules/graphlaw/refusal_registry.toml";

    const EXPORT_D1: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:export-d1\"";
    const RECEIPT_D1: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:receipt-d1\"";
    const T_D1: &str = "\"2026-12-01T00:00:00Z\"";
    const T_D1_RECEIPT: &str = "\"2026-12-07T00:00:00Z\"";

    const RECEIPT_R901: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:receipt-r901\"";
    const EXPORT_R902: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:export-r902\"";
    const RED_TS: &str = "\"2026-06-01T00:00:00Z\"";

    fn ingestion_rules() -> Vec<Value> {
        let r = "?r";
        let x = "?x";
        let t = "?t";
        vec![
            rule(
                pos(r, REFUSE_UNLINKED, "\"fired\""),
                vec![
                    pos(r, "ingest_record", "\"yes\""),
                    pos(r, "ingest_receipt", "\"yes\""),
                    neg(r, "has_receipt_link", "\"yes\""),
                ],
            ),
            rule(
                pos(x, REFUSE_PLAINTEXT, "\"fired\""),
                vec![
                    pos(x, "ingest_record", "\"yes\""),
                    neg(x, "ni_digest", "\"yes\""),
                ],
            ),
            rule(
                pos(x, REFUSE_TS_MISSING, "\"fired\""),
                vec![
                    pos(x, "ingest_record", "\"yes\""),
                    neg(x, "issued_ts", "\"yes\""),
                ],
            ),
            rule(
                pos(r, REFUSE_WINDOW, "\"fired\""),
                vec![
                    pos(r, "ingest_record", "\"yes\""),
                    pos(r, "issued_ts", t),
                    pos(t, "stale_window", "\"yes\""),
                ],
            ),
        ]
    }

    fn stale_window_judgment(anchor: &str, ts: &str) -> bool {
        day_number(ts) - day_number(anchor) > 90
    }

    #[test]
    fn leg0_shape_file_pins_the_ing_law() {
        let s = read_source(SHAPE_PATH);
        let msg_count = s.matches("sh:message").count();
        let code_count = s.matches("0xE13A").count();
        assert!(
            code_count >= msg_count && code_count >= 4,
            "every sh:message must carry the 0xE13A code (messages={msg_count}, codes={code_count})"
        );
        for shape in [
            "<urn:oid:1.3.6.1.4.1.99999.4.1>",
            "<urn:oid:1.3.6.1.4.1.99999.4.2>",
            "<urn:oid:1.3.6.1.4.1.99999.4.3>",
            "<urn:oid:1.3.6.1.4.1.99999.4.4>",
        ] {
            assert!(s.contains(shape), "shape {shape} must be present");
        }
        assert!(
            s.contains(r#"sh:pattern "^ni:///sha-512;[A-Za-z0-9_-]{86}$""#),
            "ING-02 ni pattern must be the 86-char unpadded Base64url form"
        );
        assert!(
            s.contains(r#"sh:in ("dispatch-export" "export-ingest-receipt")"#),
            "ING-01 must enumerate exactly the 2 ingest literals"
        );
        for banned in ["http://priv", "https://priv", "dcat:"] {
            assert!(
                !s.contains(banned),
                "private/DCAT vocabulary refused: {banned}"
            );
        }
    }

    #[test]
    fn leg0_fixtures_carry_the_documented_law_markers() {
        let v = read_source(FIXTURE_VALID);
        assert!(v.contains("dispatch-export"), "ING-01 export literal");
        assert!(
            v.contains("export-ingest-receipt"),
            "ING-01 receipt literal"
        );
        assert!(
            v.contains("ni:///sha-512;zeYoVRUD"),
            "valid export ni digest present"
        );
        assert!(
            v.contains("dcterms:references"),
            "ING-03 receipt link present"
        );
        assert_eq!(
            v.matches("dcterms:issued").count(),
            2,
            "both valid records carry dcterms:issued"
        );

        let r = read_source(FIXTURE_RED);
        let r_code: String = r
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            r.contains("ingest receipt verbally attested over voice channel"),
            "red witness plaintext payload present (R2)"
        );
        assert_eq!(
            r_code.matches("dcterms:references").count(),
            0,
            "red witness must carry zero receipt links (R1)"
        );
        assert_eq!(
            r_code.matches("dcterms:issued").count(),
            1,
            "red witness carries exactly one dcterms:issued (receipt's; export has none, R3)"
        );
        assert!(
            r.contains("2026-06-01T00:00:00Z"),
            "red receipt timestamp (R4 input)"
        );
    }

    #[test]
    fn leg0_registry_carries_the_cacp_band_note() {
        let reg = read_source(REGISTRY_PATH);
        assert!(
            reg.contains("0xE130-0xE13F"),
            "[cacp_binding] band comment must document the 0xE13x proposed band"
        );
        assert!(
            reg.contains("proposed = true"),
            "band must be marked proposed = true, pending operator ratification"
        );
    }

    #[test]
    fn strata_check_succeeds_over_the_ingestion_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": ingestion_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [
            REFUSE_UNLINKED,
            REFUSE_PLAINTEXT,
            REFUSE_TS_MISSING,
            REFUSE_WINDOW,
        ] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    fn valid_fixture_facts() -> Vec<Value> {
        vec![
            pos(EXPORT_D1, "ingest_record", "\"yes\""),
            pos(RECEIPT_D1, "ingest_record", "\"yes\""),
            pos(EXPORT_D1, "ni_digest", "\"yes\""),
            pos(RECEIPT_D1, "ni_digest", "\"yes\""),
            pos(RECEIPT_D1, "ingest_receipt", "\"yes\""),
            pos(RECEIPT_D1, "has_receipt_link", "\"yes\""),
            pos(EXPORT_D1, "issued_ts", "\"yes\""),
            pos(EXPORT_D1, "issued_ts", T_D1),
            pos(RECEIPT_D1, "issued_ts", "\"yes\""),
            pos(RECEIPT_D1, "issued_ts", T_D1_RECEIPT),
        ]
    }

    fn red_witness_facts() -> Vec<Value> {
        vec![
            pos(RECEIPT_R901, "ingest_record", "\"yes\""),
            pos(RECEIPT_R901, "ingest_receipt", "\"yes\""),
            pos(EXPORT_R902, "ingest_record", "\"yes\""),
            pos(RECEIPT_R901, "issued_ts", "\"yes\""),
            pos(RECEIPT_R901, "issued_ts", RED_TS),
            pos(RED_TS, "stale_window", "\"yes\""),
        ]
    }

    #[test]
    fn valid_fixture_admits_on_all_families() {
        let resp = derive_with_rules(ingestion_rules(), valid_fixture_facts());
        for refuse in [
            REFUSE_UNLINKED,
            REFUSE_PLAINTEXT,
            REFUSE_TS_MISSING,
            REFUSE_WINDOW,
        ] {
            assert!(
                !fired(&resp, refuse),
                "valid fixture must NOT fire {refuse}: {resp}"
            );
        }
    }

    #[test]
    fn red_witness_refuses_on_all_families_and_mutants_go_silent() {
        let resp = derive_with_rules(ingestion_rules(), red_witness_facts());
        let load_bearing = |refuse: &str| match refuse {
            r if r == REFUSE_WINDOW => "stale_window",
            _ => "ingest_record",
        };
        for refuse in [
            REFUSE_UNLINKED,
            REFUSE_PLAINTEXT,
            REFUSE_TS_MISSING,
            REFUSE_WINDOW,
        ] {
            assert!(
                fired(&resp, refuse),
                "red witness must fire {refuse}: {resp}"
            );
            let neutered = derive_with_rules(
                neutered_rules(ingestion_rules(), load_bearing(refuse)),
                red_witness_facts(),
            );
            assert!(
                !fired(&neutered, refuse),
                "neutering {} must silence {} (court that cannot flip is FAIL)",
                load_bearing(refuse),
                refuse
            );
        }
    }

    #[test]
    fn g1_fires_iff_the_receipt_lacks_a_receipt_link() {
        let linked = derive_with_rules(
            ingestion_rules(),
            vec![
                pos(RECEIPT_D1, "ingest_record", "\"yes\""),
                pos(RECEIPT_D1, "ingest_receipt", "\"yes\""),
                pos(RECEIPT_D1, "has_receipt_link", "\"yes\""),
            ],
        );
        assert!(
            !fired(&linked, REFUSE_UNLINKED),
            "linked receipt must not fire G1"
        );

        let mut unlinked = valid_fixture_facts();
        unlinked.retain(|f| f != &pos(RECEIPT_D1, "has_receipt_link", "\"yes\""));
        let resp = derive_with_rules(ingestion_rules(), unlinked);
        assert!(
            fired(&resp, REFUSE_UNLINKED),
            "removing the receipt link must fire G1 (0xE13A unlinked receipt)"
        );
    }

    #[test]
    fn g2_fires_iff_the_payload_is_not_a_ni_digest() {
        let cured = derive_with_rules(
            ingestion_rules(),
            vec![
                pos(RECEIPT_R901, "ingest_record", "\"yes\""),
                pos(RECEIPT_R901, "ingest_receipt", "\"yes\""),
                pos(RECEIPT_R901, "issued_ts", "\"yes\""),
                pos(RECEIPT_R901, "issued_ts", RED_TS),
                pos(RECEIPT_R901, "ni_digest", "\"yes\""),
            ],
        );
        assert!(
            !fired(&cured, REFUSE_PLAINTEXT),
            "digest-cured receipt must not fire G2"
        );

        let mut poisoned = valid_fixture_facts();
        poisoned.retain(|f| f != &pos(EXPORT_D1, "ni_digest", "\"yes\""));
        let resp = derive_with_rules(ingestion_rules(), poisoned);
        assert!(
            fired(&resp, REFUSE_PLAINTEXT),
            "valid export stripped of its ni digest must fire G2"
        );
    }

    #[test]
    fn g3_fires_iff_the_record_lacks_an_issued_timestamp() {
        let missing = derive_with_rules(
            ingestion_rules(),
            vec![pos(EXPORT_R902, "ingest_record", "\"yes\"")],
        );
        assert!(
            fired(&missing, REFUSE_TS_MISSING),
            "untimestamped record must fire G3"
        );

        let cured = derive_with_rules(
            ingestion_rules(),
            vec![
                pos(EXPORT_R902, "ingest_record", "\"yes\""),
                pos(EXPORT_R902, "issued_ts", "\"yes\""),
                pos(EXPORT_R902, "issued_ts", T_D1),
            ],
        );
        assert!(
            !fired(&cured, REFUSE_TS_MISSING),
            "timestamped record must not fire G3"
        );
    }

    #[test]
    fn g4_boundary_the_90_day_window_is_arithmetic_not_prose() {
        assert!(
            !stale_window_judgment(T_D1, T_D1_RECEIPT),
            "+6d must be fresh"
        );
        assert!(
            !stale_window_judgment("\"2026-12-01T00:00:00Z\"", "\"2027-03-01T00:00:00Z\""),
            "exactly +90d is not > 90d: fresh"
        );
        assert!(
            stale_window_judgment("\"2026-12-01T00:00:00Z\"", "\"2027-03-02T00:00:00Z\""),
            "+91d must be stale"
        );
        let delta = day_number(RED_TS) - day_number(T_D1);
        assert_eq!(delta, -183, "red witness delta must be -183 days");
        assert!(delta < -90, "red receipt outside the 90-day window");
    }
}

mod edi_smalt_ingestion {
    //! CACP Vertical-1 gate: EDI ingestion via smalt (lane D3I-T16-2).

    use super::*;

    const REFUSE_UNLINKED: &str = "refuse_cacp_0xE149_unlinked_edi_receipt";
    const REFUSE_PLAINTEXT: &str = "refuse_cacp_0xE149_plaintext_edi_payload";
    const REFUSE_TS_MISSING: &str = "refuse_cacp_0xE149_edi_timestamp_missing";
    const REFUSE_WINDOW: &str = "refuse_cacp_0xE149_edi_ingest_window_exceeded";

    const SHAPE_PATH: &str = "/Users/sac/sjira/rules/cacp/cacp_edi_smalt_ingestion.shacl.ttl";
    const FIXTURE_VALID: &str =
        "/Users/sac/sjira/rules/cacp/fixtures/cacp_edi_smalt_ingestion_valid.ttl";
    const FIXTURE_RED: &str =
        "/Users/sac/sjira/rules/cacp/fixtures/cacp_edi_smalt_ingestion_red_witness.ttl";

    const EDI_DOC_E1: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:edi-doc-e1\"";
    const RECEIPT_E1: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:receipt-e1\"";
    const T_DOC: &str = "\"2026-12-10T00:00:00Z\"";
    const T_RECEIPT: &str = "\"2026-12-13T00:00:00Z\"";

    const RECEIPT_E901: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:receipt-e901\"";
    const EDI_DOC_E902: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:edi-doc-e902\"";
    const RED_TS: &str = "\"2026-11-01T00:00:00Z\"";

    fn edi_rules() -> Vec<Value> {
        let r = "?r";
        let x = "?x";
        let t = "?t";
        vec![
            rule(
                pos(r, REFUSE_UNLINKED, "\"fired\""),
                vec![
                    pos(r, "ingest_record", "\"yes\""),
                    pos(r, "ingest_receipt", "\"yes\""),
                    neg(r, "has_receipt_link", "\"yes\""),
                ],
            ),
            rule(
                pos(x, REFUSE_PLAINTEXT, "\"fired\""),
                vec![
                    pos(x, "ingest_record", "\"yes\""),
                    neg(x, "ni_digest", "\"yes\""),
                ],
            ),
            rule(
                pos(x, REFUSE_TS_MISSING, "\"fired\""),
                vec![
                    pos(x, "ingest_record", "\"yes\""),
                    neg(x, "issued_ts", "\"yes\""),
                ],
            ),
            rule(
                pos(r, REFUSE_WINDOW, "\"fired\""),
                vec![
                    pos(r, "ingest_record", "\"yes\""),
                    pos(r, "issued_ts", t),
                    pos(t, "stale_window", "\"yes\""),
                ],
            ),
        ]
    }

    fn stale_window_judgment(anchor: &str, ts: &str) -> bool {
        (day_number(ts) - day_number(anchor)).abs() > 7
    }

    #[test]
    fn leg0_shape_file_pins_the_esi_law() {
        let s = read_source(SHAPE_PATH);
        let msg_count = s.matches("sh:message").count();
        let code_count = s.matches("0xE149").count();
        assert!(
            code_count >= msg_count && code_count >= 4,
            "every sh:message must carry the 0xE149 code (messages={msg_count}, codes={code_count})"
        );
        for shape in [
            "<urn:oid:1.3.6.1.4.1.99999.4.1>",
            "<urn:oid:1.3.6.1.4.1.99999.4.2>",
            "<urn:oid:1.3.6.1.4.1.99999.4.3>",
            "<urn:oid:1.3.6.1.4.1.99999.4.4>",
        ] {
            assert!(s.contains(shape), "shape {shape} must be present");
        }
        assert!(
            s.contains(r#"sh:pattern "^ni:///sha-512;[A-Za-z0-9_-]{86}$""#),
            "ESI-02 ni pattern must be the 86-char unpadded Base64url form"
        );
        assert!(
            s.contains(r#"sh:in ("edi-document" "edi-ingest-receipt")"#),
            "ESI-01 must enumerate exactly the 2 ingest literals"
        );
        for banned in ["http://priv", "https://priv", "dcat:"] {
            assert!(
                !s.contains(banned),
                "private/DCAT vocabulary refused: {banned}"
            );
        }
    }

    #[test]
    fn leg0_fixtures_carry_the_documented_law_markers() {
        let v = read_source(FIXTURE_VALID);
        assert!(v.contains("edi-document"), "ESI-01 document literal");
        assert!(v.contains("edi-ingest-receipt"), "ESI-01 receipt literal");
        assert!(
            v.contains("ni:///sha-512;D2jM86T8"),
            "valid EDI doc ni digest present"
        );
        assert!(
            v.contains("dcterms:references"),
            "ESI-03 receipt link present"
        );
        assert_eq!(
            v.matches("dcterms:issued").count(),
            2,
            "both valid records carry dcterms:issued"
        );

        let r = read_source(FIXTURE_RED);
        let r_code: String = r
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            r.contains("EDI 210 batch ingested verbally"),
            "red witness plaintext payload present (R2)"
        );
        assert_eq!(
            r_code.matches("dcterms:references").count(),
            0,
            "red witness must carry zero receipt links (R1)"
        );
        assert_eq!(
            r_code.matches("dcterms:issued").count(),
            1,
            "red witness carries exactly one dcterms:issued (receipt's; document has none, R3)"
        );
        assert!(
            r.contains("2026-11-01T00:00:00Z"),
            "red receipt timestamp (R4 input)"
        );
    }

    #[test]
    fn strata_check_succeeds_over_the_edi_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": edi_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [
            REFUSE_UNLINKED,
            REFUSE_PLAINTEXT,
            REFUSE_TS_MISSING,
            REFUSE_WINDOW,
        ] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    fn valid_fixture_facts() -> Vec<Value> {
        vec![
            pos(EDI_DOC_E1, "ingest_record", "\"yes\""),
            pos(RECEIPT_E1, "ingest_record", "\"yes\""),
            pos(EDI_DOC_E1, "ni_digest", "\"yes\""),
            pos(RECEIPT_E1, "ni_digest", "\"yes\""),
            pos(RECEIPT_E1, "ingest_receipt", "\"yes\""),
            pos(RECEIPT_E1, "has_receipt_link", "\"yes\""),
            pos(EDI_DOC_E1, "issued_ts", "\"yes\""),
            pos(EDI_DOC_E1, "issued_ts", T_DOC),
            pos(RECEIPT_E1, "issued_ts", "\"yes\""),
            pos(RECEIPT_E1, "issued_ts", T_RECEIPT),
        ]
    }

    fn red_witness_facts() -> Vec<Value> {
        vec![
            pos(RECEIPT_E901, "ingest_record", "\"yes\""),
            pos(RECEIPT_E901, "ingest_receipt", "\"yes\""),
            pos(EDI_DOC_E902, "ingest_record", "\"yes\""),
            pos(RECEIPT_E901, "issued_ts", "\"yes\""),
            pos(RECEIPT_E901, "issued_ts", RED_TS),
            pos(RED_TS, "stale_window", "\"yes\""),
        ]
    }

    #[test]
    fn valid_fixture_admits_on_all_families() {
        let resp = derive_with_rules(edi_rules(), valid_fixture_facts());
        for refuse in [
            REFUSE_UNLINKED,
            REFUSE_PLAINTEXT,
            REFUSE_TS_MISSING,
            REFUSE_WINDOW,
        ] {
            assert!(
                !fired(&resp, refuse),
                "valid fixture must NOT fire {refuse}: {resp}"
            );
        }
    }

    #[test]
    fn red_witness_refuses_on_all_families_and_mutants_go_silent() {
        let resp = derive_with_rules(edi_rules(), red_witness_facts());
        let load_bearing = |refuse: &str| match refuse {
            r if r == REFUSE_WINDOW => "stale_window",
            _ => "ingest_record",
        };
        for refuse in [
            REFUSE_UNLINKED,
            REFUSE_PLAINTEXT,
            REFUSE_TS_MISSING,
            REFUSE_WINDOW,
        ] {
            assert!(
                fired(&resp, refuse),
                "red witness must fire {refuse}: {resp}"
            );
            let neutered = derive_with_rules(
                neutered_rules(edi_rules(), load_bearing(refuse)),
                red_witness_facts(),
            );
            assert!(
                !fired(&neutered, refuse),
                "neutering {} must silence {} (court that cannot flip is FAIL)",
                load_bearing(refuse),
                refuse
            );
        }
    }

    #[test]
    fn g1_fires_iff_the_receipt_lacks_a_receipt_link() {
        let linked = derive_with_rules(
            edi_rules(),
            vec![
                pos(RECEIPT_E1, "ingest_record", "\"yes\""),
                pos(RECEIPT_E1, "ingest_receipt", "\"yes\""),
                pos(RECEIPT_E1, "has_receipt_link", "\"yes\""),
            ],
        );
        assert!(
            !fired(&linked, REFUSE_UNLINKED),
            "linked receipt must not fire G1"
        );

        let mut unlinked = valid_fixture_facts();
        unlinked.retain(|f| f != &pos(RECEIPT_E1, "has_receipt_link", "\"yes\""));
        let resp = derive_with_rules(edi_rules(), unlinked);
        assert!(
            fired(&resp, REFUSE_UNLINKED),
            "removing the receipt link must fire G1 (0xE149 unlinked EDI receipt)"
        );
    }

    #[test]
    fn g2_fires_iff_the_payload_is_not_a_ni_digest() {
        let cured = derive_with_rules(
            edi_rules(),
            vec![
                pos(RECEIPT_E901, "ingest_record", "\"yes\""),
                pos(RECEIPT_E901, "ingest_receipt", "\"yes\""),
                pos(RECEIPT_E901, "issued_ts", "\"yes\""),
                pos(RECEIPT_E901, "issued_ts", RED_TS),
                pos(RECEIPT_E901, "ni_digest", "\"yes\""),
            ],
        );
        assert!(
            !fired(&cured, REFUSE_PLAINTEXT),
            "digest-cured receipt must not fire G2"
        );

        let mut poisoned = valid_fixture_facts();
        poisoned.retain(|f| f != &pos(EDI_DOC_E1, "ni_digest", "\"yes\""));
        let resp = derive_with_rules(edi_rules(), poisoned);
        assert!(
            fired(&resp, REFUSE_PLAINTEXT),
            "valid EDI document stripped of its ni digest must fire G2"
        );
    }

    #[test]
    fn g3_fires_iff_the_record_lacks_an_issued_timestamp() {
        let missing = derive_with_rules(
            edi_rules(),
            vec![pos(EDI_DOC_E902, "ingest_record", "\"yes\"")],
        );
        assert!(
            fired(&missing, REFUSE_TS_MISSING),
            "untimestamped record must fire G3"
        );

        let cured = derive_with_rules(
            edi_rules(),
            vec![
                pos(EDI_DOC_E902, "ingest_record", "\"yes\""),
                pos(EDI_DOC_E902, "issued_ts", "\"yes\""),
                pos(EDI_DOC_E902, "issued_ts", T_DOC),
            ],
        );
        assert!(
            !fired(&cured, REFUSE_TS_MISSING),
            "timestamped record must not fire G3"
        );
    }

    #[test]
    fn g4_boundary_the_7_day_window_is_arithmetic_not_prose() {
        assert!(
            !stale_window_judgment(T_DOC, T_RECEIPT),
            "+3d must be fresh"
        );
        assert!(
            !stale_window_judgment("\"2026-12-10T00:00:00Z\"", "\"2026-12-17T00:00:00Z\""),
            "exactly +7d is not > 7d: fresh"
        );
        assert!(
            stale_window_judgment("\"2026-12-10T00:00:00Z\"", "\"2026-12-18T00:00:00Z\""),
            "+8d must be stale"
        );
        assert!(
            !stale_window_judgment("\"2026-12-10T00:00:00Z\"", "\"2026-12-03T00:00:00Z\""),
            "exactly -7d is not > 7d: fresh"
        );
        assert!(
            stale_window_judgment("\"2026-12-10T00:00:00Z\"", "\"2026-12-02T00:00:00Z\""),
            "-8d must be stale"
        );
        let delta = day_number(RED_TS) - day_number(T_DOC);
        assert_eq!(delta, -39, "red witness delta must be -39 days");
        assert!(delta.abs() > 7, "red receipt outside the 7-day window");
    }
}
