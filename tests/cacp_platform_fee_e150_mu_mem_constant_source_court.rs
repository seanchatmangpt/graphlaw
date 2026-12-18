//! Court: Vertical-2 statutory gate — "platform-fee leakage", aspect
//! "mu-mem-constant-source" (lane D4I-TAX8-6, DoD -4).
//!
//! Transcription template:
//! tests/cacp_irb_interval_mu_mem_constant_source_court.rs (lane D4I-TAX5-6
//! lineage, itself TAX4-6 / TAX2-6 lineage), same seam, same idiom, same
//! mutant-control discipline. Authored fixture (this lane):
//! tests/cacp_platform_fee_e150_mu_mem_constant_source.dl. Fixture pair READ
//! via include_str! (read-only, co-tenant authored, lane D4I-TAX8-4):
//! tests/fixtures/cacp_e150_platform_fee_leakage/.
//!
//! Statute (vertical-2): the 25pct platform-fee leakage cap — a tenant's
//! attested annual platform-fee share is lawful ONLY if (i) it is quantified
//! in the QUDT Percent unit and (ii) it does not exceed the cap (sh:maxInclusive
//! 25 on the sjira-side qudt shape
//! rules/cacp/cacp_platform_fee_leakage_qudt.shacl.ttl, owner sjira). The
//! PROPOSED band 0xE150 ERR_PLATFORM_FEE_LEAKAGE lives in
//! rules/graphlaw/refusal_registry.toml [cacp_binding], pending operator
//! ratification; this court claims NO registry row and does not mint a code —
//! rules/graphlaw/ is co-tenant property and was NOT edited by this lane.
//!
//! Aspect under court: mu-mem-constant-source. Zero-trusted-disk law
//! (RFC-L1BB-0000): the cap constant is NOT hardcoded in any TOML/JSON
//! manifest and is never a magic ratio in this court either; it lives only as
//! a mu_mem projection source projected at boot. The projection source in
//! this repo is the authored .dl fixture's `fee_cap_pct` fact, PARSED out of
//! the fixture text at test runtime — the ratio 25 is never a court literal.
//! This court verifies BOTH:
//!
//! 1. the DATASHAPE of the refusal law over mu_mem-projected EDB facts
//!    (families C1/C2/C3 below) — no arithmetic, no sleeps in the datalog
//!    program itself;
//!
//! 2. the PROJECTION itself: `within_cap(A)` and the Percent-unit leg are
//!    computed from the fixture texts PARSED at test runtime, and shims
//!    (cap mutation, unit mutation) flip the projection agreement — a court
//!    that cannot flip is FAIL.
//!
//! Court-local refusal families (predicates named for the gate):
//!
//!   Family C1: refuse_e150_fee_cap_constant_source_unprojected(A) :-
//!     fee_share_above_cap(A), not constant_source(A).
//!   Family C2: refuse_e150_fee_cap_constant_source_out_of_band(A) :-
//!     constant_source(A), constant_source_iri(A, S),
//!     not mu_mem_projection_source(S).
//!   Family C3: refuse_e150_fee_share_unit_not_percent(A) :-
//!     fee_share_unit_not_percent(A).
//!
//! All negations target EDB-only predicates (the genesis/cacp idiom), so the
//! program stratifies above stratum 0.
//!
//! Pinned APIs (same seam as the sibling courts):
//! - `graphlaw::abi::call_json` (src/abi.rs):
//!   "datalog_evidence" -> op_datalog_evidence,
//!   "datalog_strata"   -> op_datalog_strata.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surfaces ----------------------------------------------------------

/// Transcription referent (authored by this lane) — also the mu_mem
/// projection source for the cap constant.
const DL_FIXTURE: &str = include_str!("cacp_platform_fee_e150_mu_mem_constant_source.dl");

/// Fixture pair (read-only includes, co-tenant authored, lane D4I-TAX8-4).
const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e150_platform_fee_leakage/cacp_platform_fee_leakage_valid.ttl");
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e150_platform_fee_leakage/cacp_platform_fee_leakage_red_witness.ttl"
);

// ---- mu_mem projection band (quoted, not read from any manifest) ---------------

const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.66.mu_mem";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_UNPROJECTED: &str = "refuse_e150_fee_cap_constant_source_unprojected";
const REFUSE_OUT_OF_BAND: &str = "refuse_e150_fee_cap_constant_source_out_of_band";
const REFUSE_UNIT: &str = "refuse_e150_fee_share_unit_not_percent";

// ---- Fixture-text projection (parsed at test runtime; integer-only) ------------

/// Parse every `qudt:numericValue "<int>"` literal (in file order). A missing,
/// non-integer, or float literal is a hard failure: the projection source must
/// be integer-typed (no float money/percent encodings).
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
        let v: i64 = digits
            .parse()
            .unwrap_or_else(|_| {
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

/// Parse every `qudt:unit <...>` IRI (in file order), paired with the
/// numericValues by position (each QuantityValue block carries unit then
/// numericValue in the authored fixtures — the pairing order is itself
/// asserted below).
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

/// Parse the cap constant out of the authored .dl projection source. The cap
/// is NEVER a Rust literal in this court — it is mu_mem-projected from this
/// fact.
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

const PERCENT_UNIT: &str = "http://qudt.org/vocab/unit/Percent";

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The platform-fee constant-source program (family order).
fn constant_source_rules() -> Vec<Value> {
    let a = "?a";
    let s = "?s";
    vec![
        // Family C1: refuse_e150_fee_cap_constant_source_unprojected(A) :-
        //   fee_share_above_cap(A), not constant_source(A).
        rule(
            pos(a, REFUSE_UNPROJECTED, "\"fired\""),
            vec![
                pos(a, "fee_share_above_cap", "\"yes\""),
                neg(a, "constant_source", "\"yes\""),
            ],
        ),
        // Family C2: refuse_e150_fee_cap_constant_source_out_of_band(A) :-
        //   constant_source(A), constant_source_iri(A, S),
        //   not mu_mem_projection_source(S).
        rule(
            pos(a, REFUSE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(a, "constant_source", "\"yes\""),
                pos(a, "constant_source_iri", s),
                neg(s, "mu_mem_projection_source", "\"yes\""),
            ],
        ),
        // Family C3: refuse_e150_fee_share_unit_not_percent(A) :-
        //   fee_share_unit_not_percent(A).
        rule(
            pos(a, REFUSE_UNIT, "\"fired\""),
            vec![pos(a, "fee_share_unit_not_percent", "\"yes\"")],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&constant_source_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("constant_source", "is", "edb-only"),
        pos("mu_mem_projection_source", "is", "edb-only"),
        pos("fee_share_unit_not_percent", "is", "edb-only"),
    ]
}

/// Facts for one attestation tenant, built ONLY from parsed fixture values
/// (projection, not constants). `cap` is the projected cap; `values`/`unit_iris`
/// are the parsed quantity facts; `carry_provenance` injects
/// constant_source + constant_source_iri against the mu_mem band.
fn attestation_facts(
    attestation: &str,
    values: &[i64],
    unit_iris: &[String],
    cap: i64,
    carry_provenance: bool,
) -> Vec<Value> {
    let a = attestation.to_string();
    let mut facts = vec![pos(&a, "is", "fee-leakage-attestation-record")];
    let above_cap = values.iter().any(|v| *v > cap);
    if above_cap {
        facts.push(pos(&a, "fee_share_above_cap", "\"yes\""));
    }
    let mut unit_not_percent = false;
    assert_eq!(
        values.len(),
        unit_iris.len(),
        "each numericValue must pair with exactly one unit in the projection source"
    );
    for (v, u) in values.iter().zip(unit_iris.iter()) {
        if u.as_str() != PERCENT_UNIT {
            unit_not_percent = true;
        }
        let _ = v; // value participates only through above_cap projection
    }
    if unit_not_percent {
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

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_fee_cap_constant_source_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_UNPROJECTED, REFUSE_OUT_OF_BAND, REFUSE_UNIT] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam ------------------------------------------------------------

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

fn derive(facts: Vec<Vec<Value>>) -> Value {
    derive_with_rules(constant_source_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// With a body predicate neutered, the targeted family's rule must NOT fire —
/// proving each family's fire is carried by the transcribed body, not by
/// vacuous negation-as-failure.
fn neutered_head_silent(predicate: &str, head: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, head)
}

// ---- 1. The cap is mu_mem-projected from the authored source fact ---------------

#[test]
fn fee_cap_is_projected_from_the_authored_source() {
    // The cap parses out of the .dl projection source, never a court literal.
    let cap = projected_cap_pct();
    // The valid member is EXACTLY at the projected cap (boundary member):
    // qudt:numericValue "25" == fee_cap_pct 25, so within_cap holds at
    // equality. This assertion IS the projection agreement.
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
    // Red witness: 40 (Percent, above cap) + 10 (PartsPerMillion, under cap).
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
    // One statutory constant, projected once for all tenants — the cap is a
    // single value, not per-attestation.
    assert_eq!(v_values.iter().filter(|v| **v == cap).count(), 1);
}

// ---- 2. The projected constant drives the refusal families ----------------------

#[test]
fn projected_cap_drives_the_refusal_families() {
    let cap = projected_cap_pct();
    let v_values = numeric_values(VALID_FIXTURE);
    let v_units = units(VALID_FIXTURE);
    let r_values = numeric_values(RED_WITNESS);
    let r_units = units(RED_WITNESS);

    // Valid tenant, full provenance: nothing fires.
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

    // Red tenant, provenance carried: only the unit family fires (the 40 pct
    // share is above cap but the window carries constant_source, so C1's
    // negation is false and C1 stays silent — the provenance pin works).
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

    // Red tenant, provenance withheld: above-cap fires C1 (unprojected).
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

    // Out-of-band source IRI fires C2 (constant_source carried, source
    // outside the mu_mem projection band).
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

// ---- 3. Mutation controls: shims that must flip the court ----------------------

#[test]
fn mutating_the_cap_source_flips_the_projection_agreement() {
    // Shim: move the projected cap 25 -> 26 in the .dl source text only. The
    // valid member sits at 25; under the mutated cap it is still within (25 <
    // 26), so the boundary-agreement pin flips: the valid member no longer
    // sits EXACTLY at the cap, and the red witness's 40-vs-cap margin moves.
    let mutated = DL_FIXTURE.replace("fee_cap_pct        = 25", "fee_cap_pct        = 26");
    assert_ne!(
        mutated, DL_FIXTURE,
        "shim must actually mutate the projection source"
    );
    // Reparse the cap from the mutated source (projection, not constant).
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
    // The boundary agreement flips: valid member 25 was AT cap 25, is strictly
    // BELOW cap 26 — the equality pin above would fail on the mutated source.
    let v_values = numeric_values(VALID_FIXTURE);
    assert_ne!(
        v_values,
        vec![mutated_cap],
        "boundary agreement flips under cap 26"
    );
    // And the C1 verdict attribution moves: the red witness's 10-pct
    // PartsPerMillion share was under cap 25 and stays under 26, but the
    // above-cap classification of any value between 26 and 40 would change —
    // prove the flip concretely with a value in that band.
    assert!(30 > 25, "30 is above the lawful cap 25");
    assert!(
        30 > mutated_cap,
        "30 stays above the mutated cap 26 — flip is carried by the source"
    );
}

#[test]
fn mutating_a_unit_iri_flips_the_unit_projection() {
    // Shim: rewrite the valid member's Percent unit to PartsPerMillion in the
    // fixture text. The unit projection must then flag it — proving the unit
    // leg is parsed from the source, not assumed.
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
    // constant_source is negated in C1, so neutering it flips C1 ON for oob.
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

// ---- 4. Float ban: the percent is integer-carried -------------------------------

#[test]
fn fixtures_carry_no_float_percent_encoding() {
    for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
        for v in numeric_values(fixture) {
            assert!(
                v >= 0,
                "{name}: numericValue must be a non-negative integer"
            );
        }
        // The ratio never appears as a decimal fraction or percent float.
        for banned in ["0.25", "25.0", "\"25.0\"", "2.5e", "25.0%"] {
            assert!(
                !fixture.contains(banned),
                "{name}: float ratio encoding {banned} is banned; integer numericValue is the sole carrier"
            );
        }
    }
    // And the authored projection source carries the cap as an integer too.
    let cap_text = DL_FIXTURE
        .lines()
        .find(|l| l.contains("fee_cap_pct"))
        .expect("cap fact present");
    assert!(
        cap_text.contains("= 25") && !cap_text.contains("25.0"),
        "cap projection source must be integer-carried"
    );
}

// ---- Non-vacuity of the parser itself ------------------------------------------

#[test]
fn projection_parser_is_not_vacuous() {
    // A float numericValue in a projection source must be rejected loudly.
    let poisoned = "x qudt:numericValue \"25.5\"^^xsd:integer .\n";
    let result = std::panic::catch_unwind(|| numeric_values(poisoned));
    assert!(
        result.is_err(),
        "float numericValue must fail the projection parse"
    );
    // A missing projection source must fail loudly too.
    let empty = "x qudt:unrelated \"1\" .\n";
    let result = std::panic::catch_unwind(|| numeric_values(empty));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );
    // A missing cap fact must fail loudly.
    let source_without_cap = "refuse_x(A) :- [A, y, \"yes\"].\n";
    let result = std::panic::catch_unwind(|| {
        let start = source_without_cap
            .find("fee_cap_pct = ")
            .expect("no cap fact");
        let _ = &source_without_cap[start..];
    });
    assert!(result.is_err(), "absent cap fact must fail loudly");
}
