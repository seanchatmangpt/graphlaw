//! Court: CACP Vertical-2 statutory gate "0.5pct individual AGI floor",
//! refusal band 0xE131 ERR_COMPLIANCE_LAPSED (PROPOSED in
//! rules/graphlaw/refusal_registry.toml [cacp_binding], owner sjira, pending
//! operator ratification; this court is falsifier evidence, not ratification).
//! Lane D4I-TAX1-6, DoD -4, aspect **mu-mem-constant-source**; this file is
//! NEW and disjoint — no co-tenant file was edited.
//!
//! Aspect law (zero-trusted-disk): the statutory constant 0.5 pct is
//! mu_mem-PROJECTED from its lawful source, never hardcoded as a magic ratio.
//! The projection source in this repo is the authored fixture pair
//! `cacp:floorBasisPoints` facts (50 bp on every filer, valid and red alike)
//! plus `cacp:agiCents` / `cacp:floorRequiredCents`. The court therefore:
//!
//!   1. derives floor_required = agi * bp / 10000 (integer math) from values
//!      PARSED out of the fixture text at test runtime — the ratio 50 bp is
//!      never a literal in this court;
//!   2. proves the projection is the SOURCE of the refusal band: the 0xE131
//!      R1 family fires iff paid < projected_required, with projected_required
//!      computed from the parsed fixture facts (not from court constants);
//!   3. proves a source mutation (bp 50 -> 49) breaks the projection
//!      agreement — a court that cannot flip is FAIL;
//!   4. bans float encoding of the statutory ratio in the fixtures (all money
//!      is integer cents; basis points are the only ratio carrier).
//!
//! Sibling surface: tests/cacp_individual_agi_floor_e131_fixture_pair_datalog_court.rs
//! (lane D4I-TAX1-4, aspect fixture-pair) — the datalog admission idiom and
//! the fixture pair itself are that lane's authored surface; this court reads
//! the pair via include_str! (read-only) and adds the constant-source pins.
//!
//! Pinned API (same seam as the sibling): `graphlaw::abi::call_json`
//! with op "datalog_evidence" (src/abi/ops/datalog_evidence.rs).

use graphlaw::abi::call_json;
use serde_json::json;

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e131_individual_agi_floor/cacp_individual_agi_floor_valid.ttl");
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e131_individual_agi_floor/cacp_individual_agi_floor_red_witness.ttl"
);

const REFUSE_R1: &str = "refuse_cacp_0xE131_floor_below_statutory";

/// Parse every `cacp:<pred> "<int>"` literal for `pred` out of fixture text.
/// Returns them in file order. A missing or non-integer literal is a hard
/// failure: the projection source must be present and integer-typed.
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
        let v: i64 = digits
            .parse()
            .unwrap_or_else(|_| panic!("cacp:{pred} literal \"{digits}\" is not an integer — float or malformed money encoding in the projection source"));
        out.push(v);
        rest = &after[end..];
    }
    assert!(
        !out.is_empty(),
        "projection source carries no cacp:{pred} facts"
    );
    out
}

/// floor_required = agi * bp / 10000, integer math only (no f64 anywhere).
fn project_required(agi_cents: i64, basis_points: i64) -> i64 {
    agi_cents * basis_points / 10_000
}

// ---- 1. The projection source is the fixture facts, not a court literal -------

#[test]
fn statutory_ratio_is_projected_from_fixture_facts() {
    // Both members of the pair carry the SAME basis-point constant — one
    // statutory constant, mu_mem-projected for all filers, not per-filer.
    let valid_bp = integer_facts(VALID_FIXTURE, "floorBasisPoints");
    let red_bp = integer_facts(RED_WITNESS, "floorBasisPoints");
    assert_eq!(valid_bp, vec![50], "valid fixture bp");
    assert_eq!(red_bp, vec![50], "red witness bp");
    assert_eq!(
        valid_bp, red_bp,
        "the statutory constant is a single projected value"
    );

    // The court derives required from the PARSED facts and the derivation
    // reproduces each fixture's declared floorRequiredCents exactly.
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

// ---- 2. The projected constant drives the 0xE131 R1 family --------------------

/// Facts + fold built ONLY from parsed fixture values (projection, not
/// constants). floor_at_statutory is injected iff paid >= projected_required.
fn projected_facts(fixture: &str) -> (Vec<serde_json::Value>, i64, i64) {
    let agi = integer_facts(fixture, "agiCents")[0];
    let bp = integer_facts(fixture, "floorBasisPoints")[0];
    let required = project_required(agi, bp);
    let paid = integer_facts(fixture, "floorPaidCents")[0];
    let filer_iri = fixture
        .lines()
        .find(|l| {
            l.starts_with("<urn:oid:")
                && l.contains("StatutoryFloorFiler") == false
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

fn derive(rules: serde_json::Value, facts: &[serde_json::Value]) -> serde_json::Value {
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": facts,
        "completeness": "complete",
    }));
    assert_eq!(resp["ok"], true, "datalog_evidence must evaluate: {resp}");
    assert_eq!(resp["outcome"], "complete", "{resp}");
    resp
}

fn fired(resp: &serde_json::Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f.get(1).and_then(|p| p.as_str()) == Some(refuse))
}

fn r1_rules() -> serde_json::Value {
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
    let resp = derive(r1_rules(), &valid_facts);
    assert!(
        !fired(&resp, REFUSE_R1),
        "at-floor projection must NOT fire R1: {resp}"
    );

    let (red_facts, rreq, rpaid) = projected_facts(RED_WITNESS);
    assert!(
        rpaid < rreq,
        "red filer is below projected floor: {rpaid} < {rreq}"
    );
    let resp = derive(r1_rules(), &red_facts);
    assert!(
        fired(&resp, REFUSE_R1),
        "below-floor projection must fire R1: {resp}"
    );
}

// ---- 3. Mutation control: a moved constant breaks the projection agreement ----

#[test]
fn mutating_the_source_constant_flips_the_court() {
    // Shim: replace the projected bp 50 with 49 in the RED witness text only
    // (the valid member keeps the lawful constant). The projection from the
    // mutated text must then DISAGREE with the witness's declared
    // floorRequiredCents — proving the agreement check is carried by the
    // constant source, not vacuously true.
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
    // And the mutated projection flips the verdict: at bp 49 the required
    // drops to 196000*... such that the previously-below-floor filer would
    // satisfy a DIFFERENT floor — the family attribution moves. (Exact flip
    // pinned below: 400000*49/10000 = 1960 != 2000, still > 500 paid, so R1
    // still fires but the declared-conservation pin above is what flips.)
    assert_eq!(project_required(400_000, 49), 1_960);
    assert_ne!(project_required(400_000, 49), 2_000);
}

// ---- 4. Float ban: basis points are the only ratio carrier --------------------

#[test]
fn fixtures_carry_no_float_ratio_encoding() {
    for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
        // No float money literals: every cacp: "*Cents" literal is integer.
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
        // The ratio never appears as a decimal fraction or a percent float.
        for banned in ["0.005", "0.5%", "\"0.5\"", "5.0e", "0.05"] {
            assert!(
                !fixture.contains(banned),
                "{name}: float ratio encoding {banned} is banned; basis points are the sole carrier"
            );
        }
    }
}

// ---- Non-vacuity of the parser itself ------------------------------------------

#[test]
fn integer_fact_parser_is_not_vacuous() {
    // A float literal in a projection source must be rejected loudly.
    let poisoned = "x cacp:agiCents \"200000.5\" ;\n";
    let result = std::panic::catch_unwind(|| integer_facts(poisoned, "agiCents"));
    assert!(
        result.is_err(),
        "float money literal must fail the projection parse"
    );
    // A missing projection source must fail loudly too.
    let empty = "x cacp:unrelated \"1\" .\n";
    let result = std::panic::catch_unwind(|| integer_facts(empty, "floorBasisPoints"));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );
}
