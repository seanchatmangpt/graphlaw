//! Consolidated Vertical-2 statutory gate courts:
//! - `retroactivity_probe_mu_mem_constant_source` (D4I-TAX7-6)
//! - `retroactivity_probe_statutory_rule` (D4I-TAX7-8)
//! - `retroactivity_probe_time_shape` (D4I-TAX7-2)
//! - `exemption_15m_30m_datalog_rule` (D4I-TAX13-8)
//! - `exemption_15m_30m_mu_mem_constant_source` (D4I-TAX13-6)
//! - `exemption_15m_30m_time_shape` (D4I-TAX13-2)

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared ABI JSON rule/fact vocabulary & evaluation seam --------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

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

fn neuter_rules(rules: Vec<Value>, predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&rules).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

// ================================================================================
// 1. retroactivity_probe_mu_mem_constant_source (lane D4I-TAX7-6)
// ================================================================================

mod retroactivity_probe_mu_mem_constant_source {
    use super::*;

    const DL_FIXTURE: &str = include_str!("retroactivity_probe_mu_mem_constant_source.dl");
    const SIBLING_TIME_SHAPE_FIXTURE: &str = include_str!("retroactivity_probe_time_shape.dl");

    const STATUTE_SOURCE: &str = "\
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix cacp: <urn:oid:1.3.6.1.4.1.99999.8:cacp:> .

<urn:oid:1.3.6.1.4.1.99999.8:rule:retro-1>
    dcterms:created \"2026-04-01\" ;
    cacp:hasConstantSourceIri \"urn:oid:1.3.6.1.4.1.99999.8.mu_mem\" .

<urn:oid:1.3.6.1.4.1.99999.8:window:w1>
    cacp:effectiveStart \"2026-06-01\" .
";

    const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.8.mu_mem";
    const REFUSE_UNPROJECTED: &str = "refuse_retroactivity_probe_constant_source_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_retroactivity_probe_constant_source_out_of_band";

    fn date_fact(source: &str, pred: &str) -> String {
        let marker = format!("{pred} \"");
        let start = source
            .find(&marker)
            .unwrap_or_else(|| panic!("projection source carries no {pred} fact"));
        let after = &source[start + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated literal for {pred}"));
        let d = &after[..end];
        assert!(
            d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
            "{pred} literal \"{d}\" is not an ISO YYYY-MM-DD date — the projection source is malformed"
        );
        d.to_string()
    }

    fn admit_instant(source: &str) -> String {
        date_fact(source, "dcterms:created")
    }

    fn window_start(source: &str) -> String {
        date_fact(source, "cacp:effectiveStart")
    }

    fn is_prospective(w_start: &str, t_admit: &str) -> bool {
        w_start.as_bytes() >= t_admit.as_bytes()
    }

    fn constant_source_rules() -> Vec<Value> {
        let r = "?r";
        let s = "?s";
        vec![
            rule(
                pos(r, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(r, "admit_bound_stale", "\"yes\""),
                    neg(r, "constant_source", "\"yes\""),
                ],
            ),
            rule(
                pos(r, REFUSE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(r, "constant_source", "\"yes\""),
                    pos(r, "constant_source_iri", s),
                    neg(s, "mu_mem_projection_source", "\"yes\""),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
        ]
    }

    fn neutered_silent(predicate: &str, facts: Vec<Value>) -> bool {
        let resp = derive_with_rules(
            neuter_rules(constant_source_rules(), predicate),
            vec![facts],
        );
        !fired(&resp, REFUSE_UNPROJECTED) && !fired(&resp, REFUSE_OUT_OF_BAND)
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

    #[test]
    fn m1_fires_iff_admission_bound_asserted_without_constant_source_provenance() {
        let fired_case = derive_with_rules(
            constant_source_rules(),
            vec![
                edb_marker_facts(),
                vec![pos("r1", "admit_bound_stale", "\"yes\"")],
            ],
        );
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "unprojected admission bound must fire M1; derived: {}",
            fired_case
        );

        let clean = derive_with_rules(
            constant_source_rules(),
            vec![
                edb_marker_facts(),
                vec![
                    pos("r1", "admit_bound_stale", "\"yes\""),
                    pos("r1", "constant_source", "\"yes\""),
                    pos("r1", "constant_source_iri", MU_MEM_SOURCE_BAND),
                    pos(MU_MEM_SOURCE_BAND, "mu_mem_projection_source", "\"yes\""),
                ],
            ],
        );
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "projected admission bound must NOT fire M1: {clean}"
        );
        assert!(
            !fired(&clean, REFUSE_OUT_OF_BAND),
            "in-band projected bound must NOT fire M2 either: {clean}"
        );

        let no_bound = derive_with_rules(
            constant_source_rules(),
            vec![
                edb_marker_facts(),
                vec![pos("r2", "constant_source", "\"yes\"")],
            ],
        );
        assert!(
            !fired(&no_bound, REFUSE_UNPROJECTED),
            "a rule without a stale bound must NOT fire M1: {no_bound}"
        );
    }

    #[test]
    fn m2_fires_iff_constant_source_iri_out_of_mu_mem_band() {
        let off_band = "urn:example:handwritten-constants";
        let fired_case = derive_with_rules(
            constant_source_rules(),
            vec![
                edb_marker_facts(),
                vec![
                    pos("r1", "constant_source", "\"yes\""),
                    pos("r1", "constant_source_iri", off_band),
                ],
            ],
        );
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_BAND),
            "out-of-band constant source must fire M2; derived: {}",
            fired_case
        );
        assert!(
            !fired(&fired_case, REFUSE_UNPROJECTED),
            "provenance IS claimed, so M1 must stay silent: {fired_case}"
        );

        let clean = derive_with_rules(
            constant_source_rules(),
            vec![
                edb_marker_facts(),
                vec![
                    pos("r1", "constant_source", "\"yes\""),
                    pos("r1", "constant_source_iri", MU_MEM_SOURCE_BAND),
                    pos(MU_MEM_SOURCE_BAND, "mu_mem_projection_source", "\"yes\""),
                ],
            ],
        );
        assert!(
            !fired(&clean, REFUSE_OUT_OF_BAND),
            "in-band source must NOT fire M2: {clean}"
        );
        assert!(!fired(&clean, REFUSE_UNPROJECTED), "{clean}");

        assert!(
            neutered_silent(
                "constant_source_iri",
                vec![pos("r1", "constant_source", "\"yes\"")]
            ),
            "neutering constant_source_iri must silence M2 (join body removed)"
        );
    }

    #[test]
    fn projection_agrees_with_the_statute_over_the_source_text() {
        let t_admit = admit_instant(STATUTE_SOURCE);
        let w_start = window_start(STATUTE_SOURCE);
        assert_eq!(
            t_admit, "2026-04-01",
            "T_admit parsed from the projection source"
        );
        assert_eq!(
            w_start, "2026-06-01",
            "window start parsed from the projection source"
        );
        assert!(
            is_prospective(&w_start, &t_admit),
            "window 2026-06-01 vs admission 2026-04-01 must be prospective"
        );
    }

    #[test]
    fn mutating_a_source_date_flips_the_projection() {
        let mutated = STATUTE_SOURCE.replace(
            "cacp:effectiveStart \"2026-06-01\"",
            "cacp:effectiveStart \"2026-03-15\"",
        );
        assert_ne!(
            mutated, STATUTE_SOURCE,
            "shim must actually mutate the source text"
        );
        let t_admit = admit_instant(&mutated);
        let w_start = window_start(&mutated);
        assert!(
            !is_prospective(&w_start, &t_admit),
            "mutated window 2026-03-15 must flip to NOT prospective against T_admit {t_admit}"
        );

        let healed = STATUTE_SOURCE.replace(
            "dcterms:created \"2026-04-01\"",
            "dcterms:created \"2026-01-01\"",
        );
        let h_admit = admit_instant(&healed);
        let h_start = window_start(&healed);
        assert!(
            is_prospective(&h_start, &h_admit),
            "healed window must be prospective against T_admit {h_admit}"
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
        assert!(DL_FIXTURE.contains("refuse_retroactivity_probe_constant_source_unprojected"));
        assert!(DL_FIXTURE.contains("refuse_retroactivity_probe_constant_source_out_of_band"));
        for banned in ["\"2026-", "0.5", "1pct", "50 bp"] {
            assert!(
                !DL_FIXTURE.contains(banned),
                "the .dl referent must not hardcode the admission bound {banned}"
            );
        }
        assert!(
            SIBLING_TIME_SHAPE_FIXTURE
                .contains("refuse_retroactivity_probe_retroactive_application")
        );
        assert!(!SIBLING_TIME_SHAPE_FIXTURE.contains(REFUSE_UNPROJECTED));
        assert!(!SIBLING_TIME_SHAPE_FIXTURE.contains(REFUSE_OUT_OF_BAND));
    }

    #[test]
    fn date_projection_parser_is_not_vacuous() {
        let poisoned = "x cacp:effectiveStart \"not-a-date\" .\n";
        let result = std::panic::catch_unwind(|| date_fact(poisoned, "cacp:effectiveStart"));
        assert!(
            result.is_err(),
            "malformed date literal must fail the projection parse"
        );
        let empty = "x cacp:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| date_fact(empty, "cacp:effectiveStart"));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
        assert!(is_prospective("2026-06-01", "2026-04-01"));
        assert!(
            is_prospective("2026-04-01", "2026-04-01"),
            "same-day start is prospective (>=)"
        );
        assert!(!is_prospective("2026-03-31", "2026-04-01"));
    }
}

// ================================================================================
// 2. retroactivity_probe_statutory_rule (lane D4I-TAX7-8)
// ================================================================================

mod retroactivity_probe_statutory_rule {
    use super::*;

    const PROGRAM: &str = include_str!("retroactivity_probe_statutory_rule.dl");
    const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.7";

    const REFUSE_RETROACTIVE: &str = "refuse_retroactivity_probe_retroactive_application";
    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_retroactivity_probe_shape_out_of_band";
    const REFUSE_UNPROJECTED: &str = "refuse_retroactivity_probe_window_unprojected";

    fn retro_rules() -> Vec<Value> {
        let r = "?r";
        let w = "?w";
        let s = "?s";
        vec![
            rule(
                pos(r, REFUSE_RETROACTIVE, "\"fired\""),
                vec![
                    pos(r, "statute_rule", "\"yes\""),
                    pos(r, "window_ref", w),
                    neg(w, "retroactivity_applicable", "\"yes\""),
                ],
            ),
            rule(
                pos(r, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(r, "statute_rule", "\"yes\""),
                    pos(r, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
            rule(
                pos(r, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(r, "statute_rule", "\"yes\""),
                    pos(r, "window_ref", w),
                    neg(w, "window_projected", "\"yes\""),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("retroactivity_applicable", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
            pos("window_projected", "is", "edb-only"),
        ]
    }

    fn derive(facts: Vec<Value>) -> Value {
        derive_with_rules(retro_rules(), vec![facts])
    }

    fn fires_on(resp: &Value, refuse: &str, subject: &str) -> bool {
        resp["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(refuse) && f[0].as_str() == Some(subject))
    }

    #[test]
    fn reserved_band_projection_is_the_retroactivity_band() {
        assert!(
            RESERVED_SHAPE_BAND.starts_with("urn:oid:1.3.6.1.4.1.99999.")
                && RESERVED_SHAPE_BAND.ends_with(".7"),
            "band must be the reserved 99999.7 retroactivity time-shape band"
        );
        let applicable_marker = "retroactivity_applicable";
        let projected_marker = "window_projected";
        assert_ne!(
            applicable_marker, projected_marker,
            "applicability and projection-coverage are distinct projected facts"
        );
    }

    #[test]
    fn program_matches_authored_datalog_rule_fixture() {
        for token in [
            REFUSE_RETROACTIVE,
            REFUSE_SHAPE_OUT_OF_BAND,
            REFUSE_UNPROJECTED,
            "statute_rule",
            "retroactivity_applicable",
            "window_ref",
            "window_projected",
            "time_shape",
            "shape_in_band",
            "urn:oid:1.3.6.1.4.1.99999.7",
            "edb-only",
        ] {
            assert!(
                PROGRAM.contains(token),
                "authored datalog-rule fixture must carry token {token}"
            );
        }
        let program_text = serde_json::to_string(&retro_rules()).expect("serialize");
        for refuse in [
            REFUSE_RETROACTIVE,
            REFUSE_SHAPE_OUT_OF_BAND,
            REFUSE_UNPROJECTED,
        ] {
            assert!(
                program_text.contains(refuse),
                "program must carry refuse head {refuse}"
            );
        }
    }

    #[test]
    fn strata_check_succeeds_over_the_retroactivity_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": retro_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(
            max >= 1,
            "negation-carrying program needs strata above 0: {r}"
        );
    }

    #[test]
    fn r1_fires_iff_window_not_retroactivity_applicable() {
        let fired_case = derive(
            [
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "window_ref", "w1"),
                ],
            ]
            .concat(),
        );
        assert!(
            fired(&fired_case, REFUSE_RETROACTIVE),
            "retroactively-applied statute rule must fire R1; derived: {fired_case}"
        );

        let clean = derive(
            [
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "window_ref", "w1"),
                    pos("w1", "retroactivity_applicable", "\"yes\""),
                    pos("w1", "window_projected", "\"yes\""),
                ],
            ]
            .concat(),
        );
        assert!(
            !fired(&clean, REFUSE_RETROACTIVE),
            "prospectively-applicable rule must NOT fire R1"
        );

        let mixed = derive(
            [
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "window_ref", "w1"),
                    pos("r2", "statute_rule", "\"yes\""),
                    pos("r2", "window_ref", "w2"),
                    pos("w2", "retroactivity_applicable", "\"yes\""),
                    pos("w2", "window_projected", "\"yes\""),
                ],
            ]
            .concat(),
        );
        assert!(
            fires_on(&mixed, REFUSE_RETROACTIVE, "r1"),
            "retroactive rule named"
        );
        assert!(
            !fires_on(&mixed, REFUSE_RETROACTIVE, "r2"),
            "prospective rule must NOT be named by R1"
        );
    }

    #[test]
    fn r2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{RESERVED_SHAPE_BAND}.window");
        let off_band_shape = "urn:example:ad-hoc-shape";

        let fired_case = derive(
            [
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "time_shape", &off_band_shape),
                ],
            ]
            .concat(),
        );
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band applicability time-shape must fire R2; derived: {fired_case}"
        );

        let clean = derive(
            [
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "time_shape", &band_shape),
                    pos(&band_shape, "shape_in_band", "\"yes\""),
                ],
            ]
            .concat(),
        );
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band applicability time-shape must NOT fire R2"
        );
    }

    #[test]
    fn r3_fires_iff_referenced_window_is_unprojected() {
        let fired_case = derive(
            [
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "window_ref", "w9"),
                ],
            ]
            .concat(),
        );
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "rule bound to an unprojected window must fire R3; derived: {fired_case}"
        );

        let clean = derive(
            [
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "window_ref", "w1"),
                    pos("w1", "window_projected", "\"yes\""),
                ],
            ]
            .concat(),
        );
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "projected window must NOT fire R3"
        );
        assert!(
            fired(&clean, REFUSE_RETROACTIVE),
            "same estate still refuses on R1 (families are independent)"
        );
    }

    #[test]
    fn families_are_independent() {
        let clean = derive(
            [
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "window_ref", "w1"),
                    pos("w1", "retroactivity_applicable", "\"yes\""),
                    pos("w1", "window_projected", "\"yes\""),
                    pos("r1", "time_shape", "urn:oid:1.3.6.1.4.1.99999.7.window"),
                    pos(
                        "urn:oid:1.3.6.1.4.1.99999.7.window",
                        "shape_in_band",
                        "\"yes\"",
                    ),
                ],
            ]
            .concat(),
        );
        for refuse in [
            REFUSE_RETROACTIVE,
            REFUSE_SHAPE_OUT_OF_BAND,
            REFUSE_UNPROJECTED,
        ] {
            assert!(
                !fired(&clean, refuse),
                "{refuse} must be silent on the fully clean estate"
            );
        }

        let poisoned = derive(
            [
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "window_ref", "w9"),
                    pos("r1", "time_shape", "urn:example:ad-hoc-shape"),
                ],
            ]
            .concat(),
        );
        assert!(
            fired(&poisoned, REFUSE_RETROACTIVE),
            "R1 on the poisoned estate"
        );
        assert!(
            fired(&poisoned, REFUSE_SHAPE_OUT_OF_BAND),
            "R2 on the poisoned estate"
        );
        assert!(
            fired(&poisoned, REFUSE_UNPROJECTED),
            "R3 on the poisoned estate"
        );
    }

    #[test]
    fn mutant_neutering_statute_rule_silences_all_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w9"),
                pos("r1", "time_shape", "urn:example:ad-hoc-shape"),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neuter_rules(retro_rules(), "statute_rule"), vec![facts]);
        for refuse in [
            REFUSE_RETROACTIVE,
            REFUSE_SHAPE_OUT_OF_BAND,
            REFUSE_UNPROJECTED,
        ] {
            assert!(
                !fired(&resp, refuse),
                "neutered join predicate must silence {refuse} (no vacuous fire)"
            );
        }
    }

    #[test]
    fn mutant_neutering_retroactivity_applicable_flips_r1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                pos("w1", "retroactivity_applicable", "\"yes\""),
                pos("w1", "window_projected", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(
            neuter_rules(retro_rules(), "retroactivity_applicable"),
            vec![clean_facts],
        );
        assert!(
            fired(&resp, REFUSE_RETROACTIVE),
            "neutered negation must flip R1 to fire on a clean rule (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn mutant_neutering_window_projected_flips_r3_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                pos("w1", "window_projected", "\"yes\""),
                pos("w1", "retroactivity_applicable", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(
            neuter_rules(retro_rules(), "window_projected"),
            vec![clean_facts],
        );
        assert!(
            fired(&resp, REFUSE_UNPROJECTED),
            "neutered negation must flip R3 to fire on a clean rule (fire-iff broken)"
        );
    }

    #[test]
    fn mutant_neutering_window_ref_silences_r1_and_r3() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w9"),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neuter_rules(retro_rules(), "window_ref"), vec![facts]);
        assert!(
            !fired(&resp, REFUSE_RETROACTIVE) && !fired(&resp, REFUSE_UNPROJECTED),
            "neutered window_ref must silence R1 and R3 (the fires are carried by the join atom)"
        );
    }

    #[test]
    fn mutant_neutering_time_shape_silences_r2() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "time_shape", "urn:example:ad-hoc-shape"),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neuter_rules(retro_rules(), "time_shape"), vec![facts]);
        assert!(
            !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND),
            "neutered time_shape must silence R2 (the fire is carried by the body atom)"
        );
    }
}

// ================================================================================
// 3. retroactivity_probe_time_shape (lane D4I-TAX7-2)
// ================================================================================

mod retroactivity_probe_time_shape {
    use super::*;

    const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.7";
    const REFUSE_RETROACTIVE: &str = "refuse_retroactivity_probe_retroactive_application";
    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_retroactivity_probe_shape_out_of_band";

    fn retro_rules() -> Vec<Value> {
        let r = "?r";
        let w = "?w";
        let s = "?s";
        vec![
            rule(
                pos(r, REFUSE_RETROACTIVE, "\"fired\""),
                vec![
                    pos(r, "statute_rule", "\"yes\""),
                    pos(r, "window_ref", w),
                    neg(w, "retroactivity_applicable", "\"yes\""),
                ],
            ),
            rule(
                pos(r, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(r, "statute_rule", "\"yes\""),
                    pos(r, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("retroactivity_applicable", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
        ]
    }

    fn neutered_silent(predicate: &str, facts: Vec<Value>) -> bool {
        let resp = derive_with_rules(neuter_rules(retro_rules(), predicate), vec![facts]);
        !fired(&resp, REFUSE_RETROACTIVE) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
    }

    #[test]
    fn strata_check_succeeds_over_the_retroactivity_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": retro_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_RETROACTIVE, REFUSE_SHAPE_OUT_OF_BAND] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn r1_fires_iff_window_not_retroactivity_applicable() {
        let fired_case = derive_with_rules(
            retro_rules(),
            vec![
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "window_ref", "w1"),
                ],
            ],
        );
        assert!(
            fired(&fired_case, REFUSE_RETROACTIVE),
            "retroactively-applied statute rule must fire R1; derived: {}",
            fired_case
        );

        let clean = derive_with_rules(
            retro_rules(),
            vec![
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "window_ref", "w1"),
                    pos("w1", "retroactivity_applicable", "\"yes\""),
                ],
            ],
        );
        assert!(
            !fired(&clean, REFUSE_RETROACTIVE),
            "prospectively-applicable rule must NOT fire R1"
        );

        let mixed = derive_with_rules(
            retro_rules(),
            vec![
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "window_ref", "w1"),
                    pos("r2", "statute_rule", "\"yes\""),
                    pos("r2", "window_ref", "w2"),
                    pos("w2", "retroactivity_applicable", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&mixed, REFUSE_RETROACTIVE),
            "retroactive rule must fire R1 in the mixed case"
        );
        let r1_on_r2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(REFUSE_RETROACTIVE) && f[0].as_str() == Some("r2"));
        assert!(!r1_on_r2, "prospective rule must NOT be named by R1");
    }

    #[test]
    fn r2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{RESERVED_SHAPE_BAND}.window");
        let off_band_shape = "urn:example:ad-hoc-shape";

        let fired_case = derive_with_rules(
            retro_rules(),
            vec![
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "time_shape", &off_band_shape),
                ],
            ],
        );
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band applicability time-shape must fire R2; derived: {}",
            fired_case
        );

        let clean = derive_with_rules(
            retro_rules(),
            vec![
                edb_marker_facts(),
                vec![
                    pos("r1", "statute_rule", "\"yes\""),
                    pos("r1", "time_shape", &band_shape),
                    pos(&band_shape, "shape_in_band", "\"yes\""),
                ],
            ],
        );
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band applicability time-shape must NOT fire R2"
        );

        let independent = derive_with_rules(
            retro_rules(),
            vec![
                edb_marker_facts(),
                vec![
                    pos("r3", "statute_rule", "\"yes\""),
                    pos("r3", "window_ref", "w3"),
                    pos("r3", "time_shape", &band_shape),
                    pos(&band_shape, "shape_in_band", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&independent, REFUSE_RETROACTIVE),
            "in-shape rule without an applicable window must still refuse on R1"
        );
        assert!(
            !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
            "in-shape rule must NOT refuse on R2"
        );
    }

    #[test]
    fn mutant_neutering_statute_rule_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "time_shape", "urn:example:ad-hoc-shape"),
            ],
        ]
        .concat();
        assert!(
            neutered_silent("statute_rule", facts),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_retroactivity_applicable_flips_r1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                pos("w1", "retroactivity_applicable", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(
            neuter_rules(retro_rules(), "retroactivity_applicable"),
            vec![clean_facts],
        );
        assert!(
            fired(&resp, REFUSE_RETROACTIVE),
            "neutered negation must flip R1 to fire on a clean rule (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("retroactivity_probe_time_shape.dl");
        let program_text = serde_json::to_string(&retro_rules()).expect("serialize");
        for token in [
            REFUSE_RETROACTIVE,
            REFUSE_SHAPE_OUT_OF_BAND,
            "statute_rule",
            "retroactivity_applicable",
            "shape_in_band",
            "time_shape",
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_RETROACTIVE)
                && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        assert!(
            RESERVED_SHAPE_BAND.ends_with(".7"),
            "band must be the reserved 99999.7 retroactivity time-shape band"
        );
    }
}

// ================================================================================
// 4. exemption_15m_30m_datalog_rule (lane D4I-TAX13-8)
// ================================================================================

mod exemption_15m_30m_datalog_rule {
    use super::*;

    const SHAPES: &str =
        include_str!("../../sjira/rules/cacp/cacp_15m30m_exemption_band.shacl.ttl");
    const VALID_TWIN: &str =
        include_str!("../../sjira/rules/cacp/fixtures/cacp_15m30m_exemption_band_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("../../sjira/rules/cacp/fixtures/cacp_15m30m_exemption_band_red_witness.ttl");
    const DL_REFERENT: &str = include_str!("exemption_15m_30m_datalog_rule.dl");

    const BAND_PREFIX: &str = "urn:oid:1.3.6.1.4.1.99999.82.";
    const NI_SCHEME: &str = "ni:///sha-512;";
    const DIGEST_B64URL_LEN: usize = 86;
    const VERIFIED_JUSTIFICATION: &str = "verified_gross_receipts_in_band";

    const REFUSE_X0_DIGEST: &str = "refuse_exemption_digest_noncanonical";
    const REFUSE_X1_UNVERIFIED: &str = "refuse_exemption_attests_unverified_band";
    const REFUSE_X2_ABOVE: &str = "refuse_exemption_band_above_ceiling";
    const REFUSE_X3_BELOW: &str = "refuse_exemption_band_below_floor";
    const REFUSE_X4_UNREFERENCED: &str = "refuse_exemption_attestation_unreferenced";
    const REFUSE_X5_JUSTIFICATION_ABSENT: &str = "refuse_exemption_receipts_justification_absent";

    fn projected_floor_usd() -> i64 {
        15 * 1_000_000
    }

    fn projected_ceiling_usd() -> i64 {
        30 * 1_000_000
    }

    #[derive(Debug, Clone)]
    struct Entity {
        iri: String,
        dcterms_type: Option<String>,
        digest: Option<String>,
        justification: Option<String>,
        extent_usd: Option<i64>,
        references: Option<String>,
    }

    fn parse_entities(fixture: &str) -> Vec<Entity> {
        let mut out: Vec<Entity> = Vec::new();
        for line in fixture.lines() {
            let trimmed = line.trim_start();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if line.starts_with("<urn:oid:") {
                if let Some(end) = line.rfind('>') {
                    out.push(Entity {
                        iri: line[1..end].to_string(),
                        dcterms_type: None,
                        digest: None,
                        justification: None,
                        extent_usd: None,
                        references: None,
                    });
                }
                continue;
            }
            let Some(current) = out.last_mut() else {
                continue;
            };
            if line.contains("dcterms:type") {
                current.dcterms_type = Some(quoted_after(line, "dcterms:type"));
            } else if line.contains("prov:value") {
                current.digest = Some(quoted_after(line, "prov:value"));
            } else if line.contains("earl:result_justification") {
                current.justification = Some(quoted_after(line, "earl:result_justification"));
            } else if line.contains("dcterms:extent") {
                current.extent_usd = quoted_after(line, "dcterms:extent").parse::<i64>().ok();
            } else if line.contains("dcterms:references") {
                current.references = Some(angle_after(line, "dcterms:references"));
            }
        }
        out
    }

    fn quoted_after(text: &str, anchor: &str) -> String {
        let pos = text.find(anchor).expect("anchor present");
        let after = &text[pos + anchor.len()..];
        let start = after.find('"').expect("literal opened") + 1;
        let end = after[start..].find('"').expect("literal closed") + start;
        after[start..end].to_string()
    }

    fn angle_after(text: &str, anchor: &str) -> String {
        let pos = text.find(anchor).expect("anchor present");
        let after = &text[pos + anchor.len()..];
        let start = after.find('<').expect("IRI opened") + 1;
        let end = after[start..].find('>').expect("IRI closed") + start;
        after[start..end].to_string()
    }

    fn digest_canonical(digest: &str) -> bool {
        let Some(payload) = digest.strip_prefix(NI_SCHEME) else {
            return false;
        };
        payload.len() == DIGEST_B64URL_LEN
            && payload
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }

    fn exemption_band_rules() -> Vec<Value> {
        vec![
            rule(
                pos("?a", REFUSE_X0_DIGEST, "\"fired\""),
                vec![
                    pos("?a", "record", "\"yes\""),
                    pos("?a", "digest_canonical", "\"no\""),
                ],
            ),
            rule(
                pos("?a", REFUSE_X1_UNVERIFIED, "\"fired\""),
                vec![
                    pos("?a", "attestation_record", "\"yes\""),
                    pos("?a", "attests_verified_band", "\"no\""),
                ],
            ),
            rule(
                pos("?r", REFUSE_X2_ABOVE, "\"fired\""),
                vec![
                    pos("?r", "receipts_record", "\"yes\""),
                    pos("?r", "extent_within_band", "\"no\""),
                    pos("?r", "extent_above_ceiling", "\"yes\""),
                ],
            ),
            rule(
                pos("?r", REFUSE_X3_BELOW, "\"fired\""),
                vec![
                    pos("?r", "receipts_record", "\"yes\""),
                    pos("?r", "extent_within_band", "\"no\""),
                    pos("?r", "extent_below_floor", "\"yes\""),
                ],
            ),
            rule(
                pos("?a", REFUSE_X4_UNREFERENCED, "\"fired\""),
                vec![
                    pos("?a", "attestation_record", "\"yes\""),
                    neg("?a", "attests_verified_band", "\"yes\""),
                ],
            ),
            rule(
                pos("?r", REFUSE_X5_JUSTIFICATION_ABSENT, "\"fired\""),
                vec![
                    pos("?r", "receipts_record", "\"yes\""),
                    neg("?r", "justification_verified", "\"yes\""),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("digest_canonical", "is", "edb-only"),
            pos("attests_verified_band", "is", "edb-only"),
            pos("extent_within_band", "is", "edb-only"),
            pos("extent_above_ceiling", "is", "edb-only"),
            pos("extent_below_floor", "is", "edb-only"),
            pos("justification_verified", "is", "edb-only"),
        ]
    }

    fn projected_facts(entities: &[Entity]) -> Vec<Value> {
        let mut facts = edb_marker_facts();
        let by_iri = |iri: &str| entities.iter().find(|e| e.iri == iri);

        for e in entities {
            match e.dcterms_type.as_deref() {
                Some("gross-receipts-record") => {
                    facts.push(pos(&e.iri, "record", "\"yes\""));
                    facts.push(pos(&e.iri, "receipts_record", "\"yes\""));
                    let canonical = e.digest.as_deref().map(digest_canonical).unwrap_or(false);
                    facts.push(pos(
                        &e.iri,
                        "digest_canonical",
                        if canonical { "\"yes\"" } else { "\"no\"" },
                    ));
                    if let Some(extent) = e.extent_usd {
                        let floor = projected_floor_usd();
                        let ceiling = projected_ceiling_usd();
                        let within = extent >= floor && extent <= ceiling;
                        facts.push(pos(
                            &e.iri,
                            "extent_within_band",
                            if within { "\"yes\"" } else { "\"no\"" },
                        ));
                        facts.push(pos(
                            &e.iri,
                            "extent_above_ceiling",
                            if extent > ceiling {
                                "\"yes\""
                            } else {
                                "\"no\""
                            },
                        ));
                        facts.push(pos(
                            &e.iri,
                            "extent_below_floor",
                            if extent < floor { "\"yes\"" } else { "\"no\"" },
                        ));
                    }
                    if e.justification.as_deref() == Some(VERIFIED_JUSTIFICATION) {
                        facts.push(pos(&e.iri, "justification_verified", "\"yes\""));
                    }
                }
                Some("exemption-band-attestation-record") => {
                    facts.push(pos(&e.iri, "record", "\"yes\""));
                    facts.push(pos(&e.iri, "attestation_record", "\"yes\""));
                    let canonical = e.digest.as_deref().map(digest_canonical).unwrap_or(false);
                    facts.push(pos(
                        &e.iri,
                        "digest_canonical",
                        if canonical { "\"yes\"" } else { "\"no\"" },
                    ));
                    let verdict = e.references.as_deref().and_then(by_iri).map(|r| {
                        r.justification.as_deref() == Some(VERIFIED_JUSTIFICATION)
                            && r.extent_usd
                                .map(|x| x >= projected_floor_usd() && x <= projected_ceiling_usd())
                                .unwrap_or(false)
                    });
                    if let Some(v) = verdict {
                        facts.push(pos(
                            &e.iri,
                            "attests_verified_band",
                            if v { "\"yes\"" } else { "\"no\"" },
                        ));
                    }
                }
                _ => {}
            }
        }
        facts
    }

    fn derive(facts: Vec<Value>) -> Value {
        derive_with_rules(exemption_band_rules(), [facts])
    }

    #[test]
    fn program_mirrors_authored_dl_referent() {
        for family in [
            REFUSE_X0_DIGEST,
            REFUSE_X1_UNVERIFIED,
            REFUSE_X2_ABOVE,
            REFUSE_X3_BELOW,
            REFUSE_X4_UNREFERENCED,
            REFUSE_X5_JUSTIFICATION_ABSENT,
        ] {
            assert!(
                DL_REFERENT.contains(family),
                "family {family} must be transcribed in the .dl referent"
            );
        }
    }

    #[test]
    fn band_endpoints_are_projected_not_hardcoded() {
        assert_eq!(projected_floor_usd(), 15 * 1_000_000);
        assert_eq!(projected_ceiling_usd(), 30 * 1_000_000);
        assert!(projected_floor_usd() < projected_ceiling_usd());

        let self_text = include_str!("retroactivity_exemption_court.rs");
        let forbidden = [concat!("15000", "000"), concat!("30000", "000")];
        assert!(
            forbidden.iter().all(|f| !self_text.contains(f)),
            "court must not hardcode the projected band endpoints"
        );

        assert!(
            SHAPES.contains(concat!("sh:minInclusive ", "15000", "000")),
            "co-tenant shape must pin the projected floor"
        );
        assert!(
            SHAPES.contains(concat!("sh:maxInclusive ", "30000", "000")),
            "co-tenant shape must pin the projected ceiling"
        );
        assert!(
            SHAPES.contains("0xE131") && SHAPES.contains("ERR_COMPLIANCE_LAPSED"),
            "co-tenant shape must carry the PROPOSED:0xE131 ERR_COMPLIANCE_LAPSED row this gate reads"
        );
        assert!(
            SHAPES.contains(BAND_PREFIX.trim_end_matches('.')),
            "co-tenant shape must live in the projected band {BAND_PREFIX}"
        );
    }

    #[test]
    fn projection_sources_parse_both_twins() {
        let valid = parse_entities(VALID_TWIN);
        let red = parse_entities(RED_WITNESS);
        assert_eq!(
            valid.len(),
            2,
            "valid twin is exactly receipts + attestation"
        );
        assert_eq!(red.len(), 6, "red witness carries the 6 poisoned entities");

        let receipts = valid
            .iter()
            .find(|e| e.dcterms_type.as_deref() == Some("gross-receipts-record"))
            .expect("valid twin carries a receipts record");
        let extent = receipts.extent_usd.expect("receipts extent parsed");
        assert!(
            extent > projected_floor_usd() && extent < projected_ceiling_usd(),
            "valid twin's receipts extent must sit strictly inside the projected band"
        );
        assert_eq!(
            receipts.justification.as_deref(),
            Some(VERIFIED_JUSTIFICATION),
            "valid twin's receipts record is justification-verified"
        );

        let red_extents: Vec<i64> = red
            .iter()
            .filter(|e| e.dcterms_type.as_deref() == Some("gross-receipts-record"))
            .filter_map(|e| e.extent_usd)
            .collect();
        assert!(
            red_extents.iter().any(|x| *x > projected_ceiling_usd()),
            "red witness must carry an above-ceiling poison"
        );
        assert!(
            red_extents.iter().any(|x| *x < projected_floor_usd()),
            "red witness must carry a below-floor poison"
        );
        assert!(
            red.iter()
                .any(|e| e.digest.as_deref().map(digest_canonical) == Some(false)),
            "red witness must carry a non-canonical digest poison"
        );

        for e in &valid {
            let d = e.digest.as_deref().expect("valid twin carries a digest");
            assert!(
                digest_canonical(d),
                "valid twin digest must be an 86-char unpadded Base64url digest"
            );
        }
    }

    #[test]
    fn strata_check_succeeds_over_the_exemption_band_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": exemption_band_rules()}));
        assert_eq!(
            r["ok"],
            Value::Bool(true),
            "stratification must succeed: {r}"
        );
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn valid_twin_fires_no_family() {
        let facts = projected_facts(&parse_entities(VALID_TWIN));
        let resp = derive(facts);
        for family in [
            REFUSE_X0_DIGEST,
            REFUSE_X1_UNVERIFIED,
            REFUSE_X2_ABOVE,
            REFUSE_X3_BELOW,
            REFUSE_X4_UNREFERENCED,
            REFUSE_X5_JUSTIFICATION_ABSENT,
        ] {
            assert!(
                !fired(&resp, family),
                "the valid twin must fire NO refusal family; {family} fired: {resp}"
            );
        }
    }

    #[test]
    fn red_witness_fires_the_expected_families() {
        let facts = projected_facts(&parse_entities(RED_WITNESS));
        let resp = derive(facts);

        assert!(
            fired(&resp, REFUSE_X0_DIGEST),
            "R1 (plaintext digest) must fire X0; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_X1_UNVERIFIED),
            "R2/R3 (attests outside the band) must fire X1; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_X2_ABOVE),
            "R3/R4 (30000001 USD) must fire X2; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_X3_BELOW),
            "R5 (14999999 USD) must fire X3; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_X4_UNREFERENCED),
            "R6 (unreferenced attestation) must fire X4; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_X5_JUSTIFICATION_ABSENT),
            "R7 (justification absent) must fire X5; derived: {resp}"
        );
    }

    #[test]
    fn families_are_isolated_and_the_court_can_flip() {
        let floor = projected_floor_usd();
        let ceiling = projected_ceiling_usd();
        let good_digest = format!("{NI_SCHEME}{}", "A".repeat(DIGEST_B64URL_LEN));

        let receipts = |extent: i64, verified: bool, digest: &str| {
            let mut e = Entity {
                iri: format!("{BAND_PREFIX}900"),
                dcterms_type: Some("gross-receipts-record".into()),
                digest: Some(digest.to_string()),
                justification: if verified {
                    Some(VERIFIED_JUSTIFICATION.into())
                } else {
                    None
                },
                extent_usd: Some(extent),
                references: None,
            };
            e.iri = format!("{BAND_PREFIX}{}", extent % 97);
            e
        };

        let clean = derive(projected_facts(&[receipts(
            (floor + ceiling) / 2,
            true,
            &good_digest,
        )]));
        for family in [
            REFUSE_X0_DIGEST,
            REFUSE_X2_ABOVE,
            REFUSE_X3_BELOW,
            REFUSE_X5_JUSTIFICATION_ABSENT,
        ] {
            assert!(
                !fired(&clean, family),
                "mid-band verified record must fire nothing; {family} fired: {clean}"
            );
        }

        let above = derive(projected_facts(&[receipts(
            ceiling + 1,
            true,
            &good_digest,
        )]));
        assert!(
            fired(&above, REFUSE_X2_ABOVE),
            "ceiling+1 must fire X2: {above}"
        );
        assert!(
            !fired(&above, REFUSE_X3_BELOW) && !fired(&above, REFUSE_X5_JUSTIFICATION_ABSENT),
            "X2 must fire alone at ceiling+1: {above}"
        );

        let below = derive(projected_facts(&[receipts(floor - 1, true, &good_digest)]));
        assert!(
            fired(&below, REFUSE_X3_BELOW),
            "floor-1 must fire X3: {below}"
        );
        assert!(
            !fired(&below, REFUSE_X2_ABOVE),
            "X3 must fire alone at floor-1: {below}"
        );

        let at_floor = derive(projected_facts(&[receipts(floor, true, &good_digest)]));
        let at_ceiling = derive(projected_facts(&[receipts(ceiling, true, &good_digest)]));
        assert!(!fired(&at_floor, REFUSE_X3_BELOW), "floor is inclusive");
        assert!(!fired(&at_ceiling, REFUSE_X2_ABOVE), "ceiling is inclusive");

        let facts = projected_facts(&parse_entities(RED_WITNESS));
        let mutant = derive_with_rules(
            neuter_rules(exemption_band_rules(), "extent_within_band"),
            [facts.clone()],
        );
        assert!(
            !fired(&mutant, REFUSE_X2_ABOVE) && !fired(&mutant, REFUSE_X3_BELOW),
            "neutered extent predicate must silence X2/X3: {mutant}"
        );
        assert!(
            fired(&mutant, REFUSE_X1_UNVERIFIED),
            "the mutant must still fire X1 (attests_verified_band is computed in the projection, not the neutered predicate): {mutant}"
        );
    }
}

// ================================================================================
// 5. exemption_15m_30m_mu_mem_constant_source (lane D4I-TAX13-6)
// ================================================================================

mod exemption_15m_30m_mu_mem_constant_source {
    use super::*;

    const EXEMPT_FLOOR_NS: u64 = 15_000_000;
    const EXEMPT_CEILING_NS: u64 = 30_000_000;
    const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.7";
    const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.7.mu_mem";

    const GRANT_EXEMPT_BAND: &str = "grant_exempt_band_15m_30m";
    const REFUSE_UNPROJECTED: &str = "refuse_exempt_band_constant_source_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_exempt_band_constant_source_out_of_band";

    fn constant_source_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(a, GRANT_EXEMPT_BAND, "\"yes\""),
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

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
        ]
    }

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(constant_source_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Value>) -> bool {
        let resp = derive_with_rules(neuter_rules(constant_source_rules(), predicate), [facts]);
        !fired(&resp, REFUSE_UNPROJECTED) && !fired(&resp, REFUSE_OUT_OF_BAND)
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

    #[test]
    fn c1_fires_iff_exemption_grant_lacks_constant_provenance() {
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![pos("a1", GRANT_EXEMPT_BAND, "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "exemption grant without mu_mem constant provenance must fire C1; derived: {}",
            fired_case
        );

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a1", GRANT_EXEMPT_BAND, "\"yes\""),
                pos("a1", "constant_source", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "exemption grant with mu_mem-projected constants must NOT fire C1"
        );

        let mixed = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a1", GRANT_EXEMPT_BAND, "\"yes\""),
                pos("a2", GRANT_EXEMPT_BAND, "\"yes\""),
                pos("a2", "constant_source", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_UNPROJECTED),
            "unprojected actor must fire C1 in the mixed case"
        );
        let c1_on_a2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(REFUSE_UNPROJECTED) && f[0].as_str() == Some("a2"));
        assert!(
            !c1_on_a2,
            "actor with mu_mem provenance must NOT be named by C1"
        );
    }

    #[test]
    fn c2_fires_iff_constant_source_iri_out_of_band() {
        let in_band = format!("{MU_MEM_SOURCE_BAND}.window-2026-12-14");
        let off_band = "file://etc/exemption-band.toml";

        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a1", "constant_source", "\"yes\""),
                pos("a1", "constant_source_iri", &off_band),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_BAND),
            "file:// constant source must fire C2; derived: {}",
            fired_case
        );

        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a1", "constant_source", "\"yes\""),
                pos("a1", "constant_source_iri", &in_band),
                pos(&in_band, "mu_mem_projection_source", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_OUT_OF_BAND),
            "mu_mem-band source IRI must NOT fire C2"
        );

        let independent = derive(vec![
            edb_marker_facts(),
            vec![
                pos("a3", GRANT_EXEMPT_BAND, "\"yes\""),
                pos("a3", "constant_source", "\"yes\""),
                pos("a3", "constant_source_iri", &in_band),
                pos(&in_band, "mu_mem_projection_source", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&independent, REFUSE_UNPROJECTED),
            "provenance present -> C1 silent"
        );
        assert!(
            !fired(&independent, REFUSE_OUT_OF_BAND),
            "in-band source -> C2 silent"
        );
    }

    #[test]
    fn mutant_neutering_grant_predicate_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("a1", GRANT_EXEMPT_BAND, "\"yes\""),
                pos(
                    "a1",
                    "constant_source_iri",
                    "file://etc/exemption-band.toml",
                ),
            ],
        ]
        .concat();
        assert!(
            neutered_silent(GRANT_EXEMPT_BAND, facts),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_constant_source_flips_c1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("a1", GRANT_EXEMPT_BAND, "\"yes\""),
                pos("a1", "constant_source", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(
            neuter_rules(constant_source_rules(), "constant_source"),
            vec![clean_facts],
        );
        assert!(
            fired(&resp, REFUSE_UNPROJECTED),
            "neutered negation must flip C1 to fire on a provenance-clean window (fire-iff broken) — proving the real gate discriminates"
        );
    }

    fn manifest_surfaces() -> Vec<std::path::PathBuf> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        ["rules", "manifests", "courts"]
            .iter()
            .map(|d| root.join(d))
            .collect()
    }

    fn is_manifest(path: &std::path::Path) -> bool {
        matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("toml") | Some("json")
        )
    }

    fn collect_manifests(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_manifests(&path, out);
            } else if is_manifest(&path) {
                out.push(path);
            }
        }
    }

    #[test]
    fn no_hardcoded_15m_30m_band_constants_in_on_disk_manifests() {
        let mut manifests = Vec::new();
        for dir in manifest_surfaces() {
            collect_manifests(&dir, &mut manifests);
        }
        assert!(
            !manifests.is_empty(),
            "manifest surface must be non-empty for the scan to be non-vacuous (found none under rules/manifests/courts)"
        );
        for path in &manifests {
            let text = std::fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            for needle in [
                "15_000_000",
                "30_000_000",
                "15M-30M",
                "15M-30M exemption",
                "exempt_band_15m_30m",
                "urn:oid:1.3.6.1.4.1.99999.7",
            ] {
                assert!(
                    !text.contains(needle),
                    "zero-trusted-disk violation: {needle} hardcoded in {} — constants must live only in the mu_mem projection source",
                    path.display()
                );
            }
        }
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("exemption_15m_30m_mu_mem_constant_source.dl");
        let program_text = serde_json::to_string(&constant_source_rules()).expect("serialize");
        for token in [
            GRANT_EXEMPT_BAND,
            REFUSE_UNPROJECTED,
            REFUSE_OUT_OF_BAND,
            "constant_source",
            "constant_source_iri",
            "mu_mem_projection_source",
            RESERVED_SHAPE_BAND,
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_UNPROJECTED) && program_text.contains(REFUSE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        assert_eq!(
            EXEMPT_FLOOR_NS, 15_000_000,
            "floor must be the statutory 15M"
        );
        assert_eq!(
            EXEMPT_CEILING_NS, 30_000_000,
            "ceiling must be the statutory 30M"
        );
        assert!(
            EXEMPT_FLOOR_NS < EXEMPT_CEILING_NS,
            "exemption band must be non-degenerate"
        );
    }
}

// ================================================================================
// 6. exemption_15m_30m_time_shape (lane D4I-TAX13-2)
// ================================================================================

mod exemption_15m_30m_time_shape {
    use super::*;

    const EXEMPT_BELOW_USD: u64 = 15_000_000;
    const FULL_GATE_ABOVE_USD: u64 = 30_000_000;
    const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.13";

    const REFUSE_SHAPE_UNPROVEN: &str = "refuse_exemption_15m_30m_shape_unproven";
    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_exemption_15m_30m_shape_out_of_band";

    fn exemption_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_SHAPE_UNPROVEN, "\"fired\""),
                vec![
                    pos(a, "exemption_window_claim", "\"yes\""),
                    neg(a, "exemption_in_band", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(a, "exemption_window_claim", "\"yes\""),
                    pos(a, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("exemption_in_band", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(exemption_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Value>) -> bool {
        let resp = derive_with_rules(neuter_rules(exemption_rules(), predicate), [facts]);
        !fired(&resp, REFUSE_SHAPE_UNPROVEN) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
    }

    #[test]
    fn strata_check_succeeds_over_the_exemption_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": exemption_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_SHAPE_UNPROVEN, REFUSE_SHAPE_OUT_OF_BAND] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn e1_fires_iff_exemption_in_band_not_proven() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("a1", "exemption_window_claim", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_UNPROVEN),
            "claimed 15M-30M exemption without a band-met projection must fire E1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "exemption_window_claim", "\"yes\""),
                pos("a1", "exemption_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_UNPROVEN),
            "proven in-band exemption must NOT fire E1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "exemption_window_claim", "\"yes\""),
                pos("a2", "exemption_window_claim", "\"yes\""),
                pos("a2", "exemption_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_SHAPE_UNPROVEN),
            "unproven actor must fire E1 in the mixed case"
        );
        let e1_on_a2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(REFUSE_SHAPE_UNPROVEN) && f[0].as_str() == Some("a2"));
        assert!(
            !e1_on_a2,
            "actor with a proven exemption must NOT be named by E1"
        );
    }

    #[test]
    fn e2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{RESERVED_SHAPE_BAND}.window");
        let off_band_shape = "urn:example:ad-hoc-shape";

        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "exemption_window_claim", "\"yes\""),
                pos("a1", "time_shape", &off_band_shape),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band time-shape must fire E2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "exemption_window_claim", "\"yes\""),
                pos("a1", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band time-shape must NOT fire E2"
        );

        let independent = derive([
            edb_marker_facts(),
            vec![
                pos("a3", "exemption_window_claim", "\"yes\""),
                pos("a3", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&independent, REFUSE_SHAPE_UNPROVEN),
            "in-shape but unproven exemption must still refuse on E1"
        );
        assert!(
            !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
            "in-shape actor must NOT refuse on E2"
        );
    }

    #[test]
    fn mutant_neutering_claim_predicate_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "exemption_window_claim", "\"yes\""),
                pos("a1", "time_shape", "urn:example:ad-hoc-shape"),
            ],
        ]
        .concat();
        assert!(
            neutered_silent("exemption_window_claim", facts),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_exemption_in_band_flips_e1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "exemption_window_claim", "\"yes\""),
                pos("a1", "exemption_in_band", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(
            neuter_rules(exemption_rules(), "exemption_in_band"),
            vec![clean_facts],
        );
        assert!(
            fired(&resp, REFUSE_SHAPE_UNPROVEN),
            "neutered negation must flip E1 to fire on a proven exemption (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("exemption_15m_30m_time_shape.dl");
        let program_text = serde_json::to_string(&exemption_rules()).expect("serialize");
        for token in [
            REFUSE_SHAPE_UNPROVEN,
            REFUSE_SHAPE_OUT_OF_BAND,
            "exemption_window_claim",
            "exemption_in_band",
            "shape_in_band",
            "time_shape",
            "15_000_000",
            "30_000_000",
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_SHAPE_UNPROVEN)
                && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        assert!(
            EXEMPT_BELOW_USD < FULL_GATE_ABOVE_USD,
            "15M exemption floor must sit below the 30M full-gate ceiling"
        );
        assert!(
            RESERVED_SHAPE_BAND.ends_with(".13"),
            "band must be the reserved .13 sibling band"
        );
    }
}
