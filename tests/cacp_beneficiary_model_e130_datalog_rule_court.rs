//! Court: CACP Vertical-2 statutory gate "beneficiary model",
//! aspect datalog-rule (lane D4I-TAX14-8, DoD -4; refusal band 0xE130
//! ERR_ALIGNMENT_VIOLATION, PROPOSED — pending operator ratification; this
//! court is falsifier evidence for ratification, it does not ratify and
//! does NOT edit the co-tenant-owned rules/graphlaw/refusal_registry.toml).
//! All files in this lane are NEW disjoint files (this court + the on-disk
//! `.dl` referent); no co-tenant file was edited.
//!
//! Sibling surface (same cacp admission idiom):
//! - tests/beneficiary_model_time_shape_datalog_court.rs (lane D4I-TAX14-2,
//!   the time-shape aspect; READ-ONLY here),
//! - tests/cacp_beneficiary_model_mu_mem_constant_source_court.rs (lane
//!   D4I-TAX14-6, the mu-mem-constant-source aspect; READ-ONLY here),
//! - tests/cacp_daf_sponsorship_e130_datalog_rule_court.rs (lane
//!   D4I-TAX11-8, the datalog-rule template this court transcribes).
//!
//! The fixture pair (tests/fixtures/cacp_beneficiary_model/, lane
//! D4I-TAX14-6, READ via include_str! with drift guards) is the
//! authored-surface referent; rules/cacp/ is co-tenant property this lane
//! must not touch.
//!
//! Families (datalog-rule transcription of the cacp admission idiom over
//! the 0xE130 band):
//!
//!   A (0xE130): refuse_cacp_0xE130_beneficiary_model_year_outside(G) :-
//!     beneficiary_model_distribution(G), not within_year(G).
//!   B (0xE130): refuse_cacp_0xE130_beneficiary_model_identification_missing(G) :-
//!     beneficiary_model_distribution(G), not beneficiary_identified(G).
//!
//! Fixture-pair semantics (from the pair's own poison ledger): the valid
//! member is one 2026 beneficiary-model distribution identified "present"
//! with the distribution instant inside [2026-01-01, 2026-12-31] — no
//! family fires. The red witness carries two poisons; this datalog-rule
//! family adjudicates both: poison (a) (beneficiary identification never
//! stated, subject ...8.31-distribution-31, Family B) and poison (b) the
//! boundary-kill year miss (created 2027-02-11 AFTER the 2026-12-31 year
//! end bound, subject ...8.31-distribution-31, Family A). Poison (b) is
//! the boundary kill shape: a projection using `created >= start` alone
//! fires nothing; the full within-year projection fires (a court that
//! cannot flip is FAIL). The two poisons co-locate on one subject; the
//! families stay disjoint by projecting each leg independently.
//!
//! mu_mem projection (zero-trusted-disk RFC-L1BB-0000): the year verdict,
//! the identification verdict, and every date constant are NOT court
//! literals and live in no TOML/JSON manifest — the fold parses them out
//! of each fixture member's cacp:hasTaxYearStart / cacp:hasTaxYearEnd /
//! dcterms:created / cacp:hasBeneficiaryIdentification facts at test
//! runtime and injects within_year / beneficiary_identified EDB markers
//! ONLY when the projected comparison holds (guarded by the red-witness
//! controls, which never inject the missing markers).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> src/abi/ops/datalog_evidence.rs;
//!   `"datalog_strata"` -> the stratification check.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_beneficiary_model/cacp_beneficiary_model_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_beneficiary_model/cacp_beneficiary_model_red_witness.ttl");

/// On-disk datalog-rule referent (authored by this lane).
const DL_RULE: &str = include_str!("cacp_beneficiary_model_e130_datalog_rule.dl");

// ---- Refuse head constants -------------------------------------------------------

const REFUSE_A: &str = "refuse_cacp_0xE130_beneficiary_model_year_outside";
const REFUSE_B: &str = "refuse_cacp_0xE130_beneficiary_model_identification_missing";

// Fixture-pair subjects (band 99999.8 distribution entities).
const VALID_SUBJECT: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.30-distribution-30\"";
const RED_SUBJECT: &str = "\"urn:oid:1.3.6.1.4.1.99999.8.31-distribution-31\"";

// ---- Fixture TTL projection parser ------------------------------------------------

/// Parse every `<urn:oid:...> a prov:Entity ; ... .` block out of the
/// fixture TTL text. Pure textual projection — no RDF library in the court
/// seam; the fixture pair's shape (one subject block per line-group,
/// `;`-chained predicates, `.` terminator) is the pinned contract.
fn entity_blocks(fixture: &str) -> Vec<(String, String)> {
    let stripped: String = fixture
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let mut out = Vec::new();
    for block in stripped.split(".\n") {
        let block = block.trim();
        let Some(rest) = block.strip_prefix('<') else {
            continue;
        };
        let Some(close) = rest.find('>') else {
            continue;
        };
        let iri = rest[..close].to_string();
        if !iri.starts_with("urn:oid:1.3.6.1.4.1.99999.8.") {
            continue;
        }
        out.push((iri, rest[close + 1..].to_string()));
    }
    assert!(
        !out.is_empty(),
        "projection source carries no band-99999.8 distribution entities"
    );
    out
}

/// Grab a `pred "literal"` fact out of one subject block.
fn grab_literal(body: &str, pred: &str) -> Option<String> {
    let marker = format!("{pred} \"");
    let i = body.find(&marker)?;
    let after = &body[i + marker.len()..];
    let end = after.find('"')?;
    Some(after[..end].to_string())
}

/// The mu_mem date fold: compare ISO `YYYY-MM-DD` instants lexicographically
/// — both sides are projected from the fixture text at test runtime; the
/// court carries no date literal. A malformed instant is a hard failure —
/// the projection source must be ISO-typed (no free-form dates).
fn iso_date(text: &str) -> String {
    let t = text.trim();
    assert!(
        t.len() == 10 && t.as_bytes()[4] == b'-' && t.as_bytes()[7] == b'-',
        "instant \"{t}\" is not ISO YYYY-MM-DD — malformed date in the projection source"
    );
    assert!(
        t.bytes().all(|b| b.is_ascii_digit() || b == b'-'),
        "instant \"{t}\" carries non-ISO bytes"
    );
    t.to_string()
}

/// Build the projected fact set for one fixture member: one beneficiary-model
/// distribution per entity with fold-injected within_year /
/// beneficiary_identified EDB markers injected ONLY when the projected
/// comparison holds. Every date here is PARSED from the fixture text at
/// test runtime — never a court literal.
fn projected_facts(fixture: &str) -> Vec<Value> {
    let mut facts = Vec::new();
    for (iri, body) in entity_blocks(fixture) {
        let kind = grab_literal(&body, "cacp:distributionKind").unwrap_or_default();
        if kind != "beneficiary_model_distribution" {
            continue;
        }
        let s = format!("\"{iri}\"");
        facts.push(json!([s, "beneficiary_model_distribution", "\"yes\""]));
        // Identification leg (fold-injected EDB marker).
        let ident = grab_literal(&body, "cacp:hasBeneficiaryIdentification");
        if ident.as_deref() == Some("present") {
            facts.push(json!([s, "beneficiary_identified", "\"yes\""]));
        }
        // Year-within leg (fold-injected EDB marker, fail-closed): all three
        // instants must project; a missing bound proves NO within_year —
        // the fold refuses to attest a window it cannot resolve.
        let (Some(created), Some(start), Some(end)) = (
            grab_literal(&body, "dcterms:created"),
            grab_literal(&body, "cacp:hasTaxYearStart"),
            grab_literal(&body, "cacp:hasTaxYearEnd"),
        ) else {
            continue;
        };
        let (created, start, end) = (iso_date(&created), iso_date(&start), iso_date(&end));
        if start <= created && created <= end {
            facts.push(json!([s, "within_year", "\"yes\""]));
        }
    }
    facts
}

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ----------------------------

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

/// The beneficiary-model datalog-rule program (dispatch text, family order)
/// — negation targets EDB-only fold-injected markers only, so
/// stratification is lawful.
fn beneficiary_rules() -> Vec<Value> {
    let g = "?g";
    vec![
        // Family A: the distribution instant falls outside the taxable year
        // (the statutory year-within leg, 4967).
        rule(
            pos(g, REFUSE_A, "\"fired\""),
            vec![
                pos(g, "beneficiary_model_distribution", "\"yes\""),
                neg(g, "within_year", "\"yes\""),
            ],
        ),
        // Family B: the beneficiary is never identified (the
        // beneficiary-model leg, 4966/4967).
        rule(
            pos(g, REFUSE_B, "\"fired\""),
            vec![
                pos(g, "beneficiary_model_distribution", "\"yes\""),
                neg(g, "beneficiary_identified", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one marker predicate across the program (mutant control: rename a
/// negation target so the negated atom can never be satisfied, flipping the
/// verdict on the SAME facts — a court that cannot flip is FAIL).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&beneficiary_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// Evaluate the beneficiary-model program over `facts`.
fn derive_with_rules(rules: Vec<Value>, facts: Vec<Value>) -> Value {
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

fn derive(facts: Vec<Value>) -> Value {
    derive_with_rules(beneficiary_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

fn fired_on(resp: &Value, refuse: &str, subject: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[0].as_str() == Some(subject) && f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a marker neutered, the SAME injected facts must produce
/// the flipped verdict — proving each family's silence/fire is carried by
/// the fold marker, not by vacuous negation-as-failure.
fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    fired(&resp, refuse)
}

// ---- Drift guard: the fixture pair and the .dl referent stay authored -------------

#[test]
fn fixture_pair_and_dl_referent_are_the_authored_surfaces() {
    // Valid member: the identified in-year distribution.
    for token in [
        "99999.8.30-distribution-30",
        "beneficiary_model_distribution",
        "hasBeneficiaryIdentification",
        "D4I-TAX14-6",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // Red witness: the poison ledger this family adjudicates.
    for token in [
        "99999.8.31-distribution-31",
        "MISSING",
        "2027-02-11",
        "Red witness",
        "D4I-TAX14-6",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // Pair invariant: the valid subject never appears in the red witness.
    assert!(
        !RED_WITNESS.contains("99999.8.30-distribution-30"),
        "pair collapse guard"
    );

    // The .dl referent specs the projection source, never a stored constant.
    assert!(
        DL_RULE.contains("mu_mem"),
        ".dl must spec the mu_mem projection"
    );
    assert!(
        DL_RULE.contains("RFC-L1BB-0000"),
        ".dl must cite zero-trusted-disk law"
    );
    assert!(DL_RULE.contains(REFUSE_A), ".dl must carry Family A");
    assert!(DL_RULE.contains(REFUSE_B), ".dl must carry Family B");
    // No concrete date constant in the referent: instants come from the
    // fixtures' literal facts at runtime (mu_mem, not a manifest).
    for banned in ["2026", "2027", "2026-04-21", "2027-02-11"] {
        assert!(
            !DL_RULE.contains(banned),
            ".dl referent must not hardcode the date constant {banned}"
        );
    }
}

// ---- Projection parser non-vacuity -------------------------------------------------

#[test]
fn projection_parser_is_not_vacuous() {
    // ISO instants project; malformed ones fail loudly.
    assert_eq!(iso_date("2026-04-21"), "2026-04-21");
    for poisoned in ["2026-4-21", "2026/04/21", "20260421", "not-a-date"] {
        let result = std::panic::catch_unwind(|| iso_date(poisoned));
        assert!(
            result.is_err(),
            "malformed instant \"{poisoned}\" must fail the projection parse"
        );
    }
    // An absent band-99999.8 entity set must fail loudly.
    let result = std::panic::catch_unwind(|| entity_blocks("# no entities here.\n"));
    assert!(
        result.is_err(),
        "empty projection source must fail the parse"
    );
    // Fold: the boundary kill shape — created AFTER the year end must
    // project NO within_year even though created >= start holds.
    let body = "cacp:distributionKind \"beneficiary_model_distribution\" ;\n    \
        dcterms:created \"2027-02-11\" ;\n    \
        cacp:hasTaxYearStart \"2026-01-01\" ;\n    \
        cacp:hasTaxYearEnd \"2026-12-31\" .\n";
    let fixture =
        "<urn:oid:1.3.6.1.4.1.99999.8.99-boundary-kill> a prov:Entity ;\n".to_string() + body;
    let facts = projected_facts(&fixture);
    assert!(
        !facts.iter().any(|f| f[1].as_str() == Some("within_year")),
        "boundary kill (created after year end) must project no within_year; facts: {facts:?}"
    );
}

// ---- Valid fixture: the identified in-year distribution fires nothing --------------

#[test]
fn valid_fixture_fires_no_beneficiary_family() {
    let facts = projected_facts(VALID_FIXTURE);
    // The fold injected both markers for the single valid distribution.
    let s = VALID_SUBJECT;
    for marker in ["within_year", "beneficiary_identified"] {
        assert!(
            facts
                .iter()
                .any(|f| f[0].as_str() == Some(s) && f[1].as_str() == Some(marker)),
            "fold must inject {marker} for the valid distribution; facts: {facts:?}"
        );
    }
    let resp = derive(facts);
    for refuse in [REFUSE_A, REFUSE_B] {
        assert!(
            !fired(&resp, refuse),
            "the identified in-year distribution must NOT fire {refuse}; derived: {resp}"
        );
    }

    // Non-vacuity: neutering each marker flips the valid distribution to
    // fire the corresponding family on the SAME facts (mutation kill).
    for (marker, refuse) in [
        ("within_year", REFUSE_A),
        ("beneficiary_identified", REFUSE_B),
    ] {
        let facts2 = projected_facts(VALID_FIXTURE);
        assert!(
            neutered_fires_family(marker, facts2, refuse),
            "neutered {marker} must flip the valid distribution to fire {refuse} (mutation kill)"
        );
    }
}

// ---- Red witness: each poison maps to its exact family -----------------------------

#[test]
fn red_witness_poisons_fire_their_families() {
    let facts = projected_facts(RED_WITNESS);
    // Fold sanity: the poison distribution carries NONE of its family markers.
    let has_marker = |s: &str, m: &str| {
        facts
            .iter()
            .any(|f| f[0].as_str() == Some(s) && f[1].as_str() == Some(m))
    };
    // Poison (a): cacp:hasBeneficiaryIdentification absent -> no
    // beneficiary_identified.
    assert!(
        !has_marker(RED_SUBJECT, "beneficiary_identified"),
        "poison (a) must project no beneficiary_identified"
    );
    // Poison (b): created 2027-02-11 after the year end -> no within_year.
    assert!(
        !has_marker(RED_SUBJECT, "within_year"),
        "poison (b) must project no within_year (2027-02-11 > 2026-12-31 is the statutory year miss)"
    );

    let resp = derive(facts);
    // Both families fire on the red subject.
    assert!(
        fired_on(&resp, REFUSE_B, RED_SUBJECT),
        "poison (a) missing identification must fire Family B; derived: {resp}"
    );
    assert!(
        fired_on(&resp, REFUSE_A, RED_SUBJECT),
        "poison (b) year miss must fire Family A; derived: {resp}"
    );

    // Non-vacuity: neutering the positive body atom silences the whole
    // family on the SAME facts (the fire is carried by the transcription,
    // not vacuous negation).
    let facts2 = projected_facts(RED_WITNESS);
    let no_body = derive_with_rules(neutered_rules("beneficiary_model_distribution"), facts2);
    for refuse in [REFUSE_A, REFUSE_B] {
        assert!(
            !fired(&no_body, refuse),
            "neutered beneficiary_model_distribution must silence {refuse} (no vacuous fire)"
        );
    }
}

// ---- Cross-family: fixture-pair separation -----------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // Mixed estate: every fire is attributed to the red-witness subject,
    // never to the valid distribution.
    let mut facts = projected_facts(VALID_FIXTURE);
    facts.extend(projected_facts(RED_WITNESS));
    let resp = derive(facts);
    for refuse in [REFUSE_A, REFUSE_B] {
        assert!(
            fired(&resp, refuse),
            "mixed estate must fire {refuse}; derived: {resp}"
        );
        let all_subjects_red = resp["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .filter(|f| f[1].as_str() == Some(refuse))
            .all(|f| f[0].as_str() != Some(VALID_SUBJECT));
        assert!(
            all_subjects_red,
            "every {refuse} fire must carry a red-witness subject, never the valid distribution"
        );
    }
    // The valid subject fires nothing in the mixed estate.
    for refuse in [REFUSE_A, REFUSE_B] {
        assert!(
            !fired_on(&resp, refuse, VALID_SUBJECT),
            "the valid distribution must stay silent in the mixed estate"
        );
    }
}

// ---- Stratification -----------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_beneficiary_datalog_rule_family() {
    // Every negated atom targets an EDB-only fold-injected marker (no
    // defining clauses), so the program is stratification-lawful.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": beneficiary_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only beneficiary-model family: {resp}"
    );
}

// ---- ISO-only date encoding in the projection source --------------------------------

#[test]
fn fixtures_carry_only_iso_date_encoding() {
    for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
        // Every projected instant in the pair is a bare ISO YYYY-MM-DD
        // literal (no datetime, no epoch encoding).
        for pred in [
            "dcterms:created",
            "cacp:hasTaxYearStart",
            "cacp:hasTaxYearEnd",
        ] {
            let mut i = 0;
            let marker = format!("{pred} \"");
            while let Some(off) = fixture[i..].find(&marker) {
                let start = i + off + marker.len();
                let after = &fixture[start..];
                let end = after.find('"').expect("unterminated instant literal");
                let text = &after[..end];
                assert!(
                    text.len() == 10 && text.as_bytes()[4] == b'-' && text.as_bytes()[7] == b'-',
                    "{name}: {pred} instant \"{text}\" must be ISO YYYY-MM-DD"
                );
                i = start;
            }
        }
    }
}
