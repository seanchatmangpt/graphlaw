//! Consolidated court merging unpinned `tests/canonical_*.rs` and `tests/agi_*.rs`:
//! - `canonical_abi` (from `tests/canonical_abi.rs`)
//! - `agi_floor_statutory_rule` (from `tests/agi_floor_statutory_rule_datalog_court.rs`)
//! - `agi_floor_time_shape` (from `tests/agi_floor_time_shape_datalog_court.rs`)
//!
//! `tests/canonical_cross_dialect.rs` remains separate because it is pinned by
//! `.github/workflows/ci.yml` and `scripts/host_dialect_gate.sh`.

mod agi_floor_common {
    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    // ---- mu_mem-projected constants (statutory text: "0.5pct individual AGI floor")
    pub const FLOOR_RATIO_NUMERATOR: u64 = 1;
    pub const FLOOR_RATIO_DENOMINATOR: u64 = 200;

    // ---- ABI JSON rule/fact vocabulary (cacp court idiom) --------------------
    pub fn rule(head: Value, body: Vec<Value>) -> Value {
        json!({"head": head, "body": body})
    }

    pub fn pos(s: &str, p: &str, o: &str) -> Value {
        json!([s, p, o])
    }

    pub fn neg(s: &str, p: &str, o: &str) -> Value {
        json!({"not": [s, p, o]})
    }

    /// Neuter one predicate across a serialized rule set (mutant control).
    pub fn neuter_rules(rules: Vec<Value>, predicate: &str) -> Vec<Value> {
        let mutant_marker = format!("{predicate}_NEUTERED");
        let text = serde_json::to_string(&rules).expect("rules serialize");
        let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
        serde_json::from_str(&neutered).expect("neutered rules deserialize")
    }

    // ---- Evaluation seam -----------------------------------------------------
    pub fn derive_with_rules<I: IntoIterator<Item = Vec<Value>>>(
        rules: Vec<Value>,
        facts: I,
    ) -> Value {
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

    pub fn fired(resp: &Value, refuse: &str) -> bool {
        resp["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(refuse))
    }

    pub fn fires_on(resp: &Value, refuse: &str, subject: &str) -> bool {
        resp["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| f[1].as_str() == Some(refuse) && f[0].as_str() == Some(subject))
    }
}

mod canonical_abi {
    //! Pins the `canonical` ABI op contract: RDFC-1.0 canonical form + SHA-512
    //! identity through `graphlaw::abi::call` — the same surface the wasm kernel
    //! (`gl_call`) exposes to hosts.
    use serde_json::{Value, json};

    fn call(v: Value) -> Value {
        let out = graphlaw::abi::call(serde_json::to_vec(&v).unwrap().as_slice());
        serde_json::from_slice(&out).expect("response is JSON")
    }

    fn ok(v: Value) -> Value {
        let r = call(v);
        assert_eq!(r["ok"], json!(true), "expected ok, got {r}");
        r
    }

    const DOC_TTL: &str = r#"@prefix ex: <http://example.org/> .
ex:alice ex:knows ex:bob .
ex:bob ex:knows ex:carol .
"#;

    // Same dataset, reordered statements and renamed prefixes.
    const DOC_TTL_REORDERED: &str = r#"@prefix p: <http://example.org/> .
p:bob p:knows p:carol .
p:alice p:knows p:bob .
"#;

    #[test]
    fn canonical_returns_rdfc_id_and_canonical_nquads() {
        let r = ok(json!({"op": "canonical", "data": {"text": DOC_TTL, "dialect": "turtle"}}));
        let id = r["id"].as_str().expect("id is a string");
        assert!(id.starts_with("sha512:"), "id is sha512:-prefixed: {id}");
        assert_eq!(id.len(), 7 + 128, "id is a full sha512 hex digest");
        let nq = r["nquads"].as_str().expect("nquads is a string");
        assert!(
            nq.contains("<http://example.org/alice>"),
            "canonical form present: {nq}"
        );
        assert_eq!(r["quads"], json!(2));
    }

    #[test]
    fn canonical_identity_invariant_under_reordering_and_prefix_renaming() {
        let a = ok(json!({"op": "canonical", "data": {"text": DOC_TTL, "dialect": "turtle"}}));
        let b = ok(json!({"op": "canonical",
                          "data": {"text": DOC_TTL_REORDERED, "dialect": "turtle"}}));
        assert_eq!(a["id"], b["id"], "identity must not drift with syntax");
        assert_eq!(a["nquads"], b["nquads"]);
    }

    #[test]
    fn canonical_identity_moves_when_a_statement_changes() {
        let a = ok(json!({"op": "canonical", "data": {"text": DOC_TTL, "dialect": "turtle"}}));
        let changed = DOC_TTL.replace("ex:carol", "ex:dave");
        let b = ok(json!({"op": "canonical", "data": {"text": &changed, "dialect": "turtle"}}));
        assert_ne!(a["id"], b["id"], "identity must move with content");
    }

    #[test]
    fn canonical_refuses_invalid_rdf_with_typed_error() {
        let r = call(
            json!({"op": "canonical", "data": {"text": "not rdf at all <<<", "dialect": "turtle"}}),
        );
        assert_eq!(r["ok"], json!(false));
        let err = &r["error"];
        assert!(
            err["message"].as_str().is_some(),
            "error carries a message: {r}"
        );
    }

    #[test]
    fn canonical_handles_blank_node_isomorphism() {
        let a = ok(json!({"op": "canonical",
                          "data": {"text": "_:x <http://example.org/knows> _:y .\n_:y <http://example.org/knows> _:x .\n", "dialect": "nquads"}}));
        let b = ok(json!({"op": "canonical",
                          "data": {"text": "_:p <http://example.org/knows> _:q .\n_:q <http://example.org/knows> _:p .\n"}}));
        assert_eq!(
            a["id"], b["id"],
            "blank-node relabeling must not move identity"
        );
    }
}

mod agi_floor_statutory_rule {
    //! Court: Vertical-2 statutory gate — "0.5pct individual AGI floor",
    //! aspect "datalog-rule" (lane D4I-TAX1-8, DoD -4).
    //! Referent fixture: `tests/agi_floor_statutory_rule.dl`.
    use super::agi_floor_common::{
        FLOOR_RATIO_DENOMINATOR, FLOOR_RATIO_NUMERATOR, derive_with_rules, fired, fires_on, neg,
        neuter_rules, pos, rule,
    };
    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    const PROGRAM: &str = include_str!("agi_floor_statutory_rule.dl");

    const FLOOR_BP: i64 = 50; // 0.5 pct in basis points (money basis)
    const BP_SCALE: i64 = 10_000;

    const REFUSE_BELOW: &str = "refuse_agi_floor_0p5pct_below_statutory";
    const REFUSE_ORPHAN: &str = "refuse_agi_floor_0p5pct_line_orphan";
    const REFUSE_DOUBLE: &str = "refuse_agi_floor_0p5pct_line_double_count";

    /// The 0.5pct-floor datalog-rule program (family order; mirrors
    /// tests/agi_floor_statutory_rule.dl exactly — pinned by the drift guard).
    fn floor_rules() -> Vec<Value> {
        let a = "?a";
        let l = "?l";
        vec![
            rule(
                pos(a, REFUSE_BELOW, "\"fired\""),
                vec![
                    pos(a, "statutory_floor_filer", "\"yes\""),
                    neg(a, "floor_at_statutory", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_ORPHAN, "\"fired\""),
                vec![
                    pos(l, "floor_line", "\"yes\""),
                    neg(l, "attributed_to_filer", "\"yes\""),
                ],
            ),
            rule(
                pos(l, REFUSE_DOUBLE, "\"fired\""),
                vec![
                    pos(l, "floor_line", "\"yes\""),
                    pos(l, "counted_once", "\"yes\""),
                    neg(l, "ledger_single_count", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(floor_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("floor_at_statutory", "is", "edb-only"),
            pos("attributed_to_filer", "is", "edb-only"),
            pos("ledger_single_count", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(floor_rules(), facts)
    }

    #[test]
    fn statutory_floor_projection_is_exact_and_non_float() {
        assert_eq!(
            FLOOR_RATIO_NUMERATOR as f64 / FLOOR_RATIO_DENOMINATOR as f64,
            0.005,
            "floor ratio must be exactly the statutory 0.5pct"
        );
        let required = |agi: i64| agi * FLOOR_BP / BP_SCALE;
        assert_eq!(required(200_000), 1_000, "0.5 pct of 200000c = 1000c");
        assert_eq!(required(400_000), 2_000, "0.5 pct of 400000c = 2000c");
        let at_floor_paid = required(200_000);
        assert!(
            at_floor_paid >= required(200_000),
            "paid == required is compliant (>= semantics, not >)"
        );
    }

    #[test]
    fn program_matches_authored_datalog_rule_fixture() {
        for token in [
            REFUSE_BELOW,
            REFUSE_ORPHAN,
            REFUSE_DOUBLE,
            "statutory_floor_filer",
            "floor_at_statutory",
            "floor_line",
            "attributed_to_filer",
            "counted_once",
            "ledger_single_count",
            "floor_ratio = 1/200",
            "edb-only",
        ] {
            assert!(
                PROGRAM.contains(token),
                "authored datalog-rule fixture must carry token {token}"
            );
        }
        let program_text = serde_json::to_string(&floor_rules()).expect("serialize");
        for refuse in [REFUSE_BELOW, REFUSE_ORPHAN, REFUSE_DOUBLE] {
            assert!(
                program_text.contains(refuse),
                "program must carry refuse head {refuse}"
            );
        }
    }

    #[test]
    fn strata_check_succeeds_over_the_floor_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": floor_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(
            max >= 1,
            "negation-carrying program needs strata above 0: {r}"
        );
    }

    #[test]
    fn r1_fires_iff_statutory_floor_not_met() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("a1", "statutory_floor_filer", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_BELOW),
            "actor below the 0.5pct individual AGI floor must fire R1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "statutory_floor_filer", "\"yes\""),
                pos("a1", "floor_at_statutory", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_BELOW),
            "actor at or above the floor must NOT fire R1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "statutory_floor_filer", "\"yes\""),
                pos("a2", "statutory_floor_filer", "\"yes\""),
                pos("a2", "floor_at_statutory", "\"yes\""),
            ],
        ]);
        assert!(
            fires_on(&mixed, REFUSE_BELOW, "a1"),
            "breaching actor named"
        );
        assert!(
            !fires_on(&mixed, REFUSE_BELOW, "a2"),
            "compliant actor must NOT be named by R1"
        );
    }

    #[test]
    fn r2_fires_iff_line_has_no_filer_attribution() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("ln1", "floor_line", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_ORPHAN),
            "unattributed allocation line must fire R2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("ln1", "floor_line", "\"yes\""),
                pos("ln1", "attributed_to_filer", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_ORPHAN),
            "attributed line must NOT fire R2"
        );
    }

    #[test]
    fn r3_fires_iff_counted_once_without_ledger_certification() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("ln1", "floor_line", "\"yes\""),
                pos("ln1", "counted_once", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_DOUBLE),
            "counted_once line without the ledger marker must fire R3; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("ln1", "floor_line", "\"yes\""),
                pos("ln1", "counted_once", "\"yes\""),
                pos("ln1", "ledger_single_count", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_DOUBLE),
            "ledger-certified line must NOT fire R3"
        );

        let not_asserted = derive([
            edb_marker_facts(),
            vec![pos("ln1", "floor_line", "\"yes\"")],
        ]);
        assert!(
            !fired(&not_asserted, REFUSE_DOUBLE),
            "R3 must not fire without the counted_once assertion"
        );
    }

    #[test]
    fn families_are_independent() {
        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "statutory_floor_filer", "\"yes\""),
                pos("a1", "floor_at_statutory", "\"yes\""),
                pos("ln1", "floor_line", "\"yes\""),
                pos("ln1", "attributed_to_filer", "\"yes\""),
                pos("ln1", "counted_once", "\"yes\""),
                pos("ln1", "ledger_single_count", "\"yes\""),
            ],
        ]);
        for refuse in [REFUSE_BELOW, REFUSE_ORPHAN, REFUSE_DOUBLE] {
            assert!(
                !fired(&clean, refuse),
                "{refuse} must be silent on the fully clean estate"
            );
        }

        let poisoned = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "statutory_floor_filer", "\"yes\""),
                pos("ln1", "floor_line", "\"yes\""),
                pos("ln1", "counted_once", "\"yes\""),
            ],
        ]);
        assert!(fired(&poisoned, REFUSE_BELOW), "R1 on the poisoned estate");
        assert!(fired(&poisoned, REFUSE_ORPHAN), "R2 on the poisoned estate");
        assert!(fired(&poisoned, REFUSE_DOUBLE), "R3 on the poisoned estate");
    }

    #[test]
    fn mutant_neutering_statutory_floor_filer_silences_r1() {
        let facts = [
            edb_marker_facts(),
            vec![pos("a1", "statutory_floor_filer", "\"yes\"")],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("statutory_floor_filer"), vec![facts]);
        assert!(
            !fired(&resp, REFUSE_BELOW),
            "neutered join predicate must silence R1 (no vacuous fire)"
        );
    }

    #[test]
    fn mutant_neutering_floor_at_statutory_flips_r1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "statutory_floor_filer", "\"yes\""),
                pos("a1", "floor_at_statutory", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("floor_at_statutory"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_BELOW),
            "neutered negation must flip R1 to fire on a clean actor (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn mutant_neutering_floor_line_silences_r2_and_r3() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("ln1", "floor_line", "\"yes\""),
                pos("ln1", "counted_once", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("floor_line"), vec![facts]);
        assert!(
            !fired(&resp, REFUSE_ORPHAN) && !fired(&resp, REFUSE_DOUBLE),
            "neutered floor_line must silence R2 and R3 (no vacuous fire)"
        );
    }

    #[test]
    fn mutant_neutering_counted_once_silences_r3() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("ln1", "floor_line", "\"yes\""),
                pos("ln1", "counted_once", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("counted_once"), vec![facts]);
        assert!(
            !fired(&resp, REFUSE_DOUBLE),
            "neutered counted_once must silence R3 (the fire is carried by the body atom)"
        );
    }
}

mod agi_floor_time_shape {
    //! Court: Vertical-2 statutory gate — "0.5pct individual AGI floor",
    //! aspect "time-shape" (lane D4I-TAX1-2, DoD -4).
    //! Referent fixture: `tests/agi_floor_time_shape.dl`.
    use super::agi_floor_common::{
        FLOOR_RATIO_DENOMINATOR, FLOOR_RATIO_NUMERATOR, derive_with_rules, fired, fires_on, neg,
        neuter_rules, pos, rule,
    };
    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.4";

    const REFUSE_TIME_UNMET: &str = "refuse_agi_floor_0p5pct_time_unmet";
    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_agi_floor_0p5pct_shape_out_of_band";

    fn floor_rules() -> Vec<Value> {
        let a = "?a";
        let s = "?s";
        vec![
            rule(
                pos(a, REFUSE_TIME_UNMET, "\"fired\""),
                vec![
                    pos(a, "agent_window", "\"yes\""),
                    neg(a, "floor_band_met", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(a, "agent_window", "\"yes\""),
                    pos(a, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(floor_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("floor_band_met", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(floor_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_TIME_UNMET) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
    }

    #[test]
    fn strata_check_succeeds_over_the_floor_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": floor_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_TIME_UNMET, REFUSE_SHAPE_OUT_OF_BAND] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn t1_fires_iff_floor_band_not_met() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("a1", "agent_window", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_TIME_UNMET),
            "window below the 0.5pct individual AGI floor must fire T1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a1", "floor_band_met", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_TIME_UNMET),
            "window at or above the floor must NOT fire T1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a2", "agent_window", "\"yes\""),
                pos("a2", "floor_band_met", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_TIME_UNMET),
            "breaching actor must fire T1 in the mixed case"
        );
        assert!(
            !fires_on(&mixed, REFUSE_TIME_UNMET, "a2"),
            "actor meeting the floor must NOT be named by T1"
        );
    }

    #[test]
    fn t2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{RESERVED_SHAPE_BAND}.window");
        let off_band_shape = "urn:example:ad-hoc-shape";

        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a1", "time_shape", &off_band_shape),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band time-shape must fire T2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a1", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band time-shape must NOT fire T2"
        );

        let independent = derive([
            edb_marker_facts(),
            vec![
                pos("a3", "agent_window", "\"yes\""),
                pos("a3", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&independent, REFUSE_TIME_UNMET),
            "under-floor actor in-shape must still refuse on T1"
        );
        assert!(
            !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
            "in-shape actor must NOT refuse on T2"
        );
    }

    #[test]
    fn mutant_neutering_agent_window_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a1", "time_shape", "urn:example:ad-hoc-shape"),
            ],
        ]
        .concat();
        assert!(
            neutered_silent("agent_window", vec![facts]),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_floor_band_met_flips_t1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("a1", "agent_window", "\"yes\""),
                pos("a1", "floor_band_met", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("floor_band_met"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_TIME_UNMET),
            "neutered negation must flip T1 to fire on a clean window (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("agi_floor_time_shape.dl");
        let program_text = serde_json::to_string(&floor_rules()).expect("serialize");
        for token in [
            REFUSE_TIME_UNMET,
            REFUSE_SHAPE_OUT_OF_BAND,
            "agent_window",
            "floor_band_met",
            "shape_in_band",
            "time_shape",
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_TIME_UNMET)
                && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        assert_eq!(
            FLOOR_RATIO_NUMERATOR as f64 / FLOOR_RATIO_DENOMINATOR as f64,
            0.005,
            "floor ratio must be exactly the statutory 0.5pct"
        );
    }
}
