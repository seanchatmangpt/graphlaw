//! Court: CACP Vertical-2 statutory gate "DAF sponsorship model",
//! aspect datalog-rule (lane D4I-TAX11-8, DoD -4; refusal band 0xE130
//! ERR_ALIGNMENT_VIOLATION, PROPOSED — pending operator ratification; this
//! court is falsifier evidence for ratification, it does not ratify and
//! does NOT edit the co-tenant-owned rules/graphlaw/refusal_registry.toml).
//! All files in this lane are NEW disjoint files (this court + the on-disk
//! `.dl` referent); no co-tenant file was edited.
//!
//! Sibling surface (same cacp admission idiom):
//! - tests/cacp_daf_sponsorship_mu_mem_constant_source_court.rs (lane
//!   D4I-TAX11-6, the mu-mem-constant-source aspect; READ-ONLY here),
//! - tests/cacp_tax_year_boundary_e131_fixture_pair_datalog_court.rs
//!   (lane D4I-TAX6-4, the fixture-pair fold idiom this court transcribes),
//! - tests/cacp_cargo_chain_of_custody_dl_fixture_court.rs (the on-disk
//!   `.dl` grounding idiom).
//!
//! The fixture pair (tests/fixtures/cacp_e130_daf_sponsorship/, lane
//! D4I-TAX11-4, READ via include_str! with drift guards) is the
//! authored-surface referent; rules/cacp/ is co-tenant property this lane
//! must not touch.
//!
//! Families (datalog-rule transcription of the cacp admission idiom over
//! the 0xE130 band):
//!
//!   A (0xE130): refuse_cacp_0xE130_daf_sponsorship_year_misaligned(S) :-
//!     daf_sponsorship_record(S), not year_aligned(S).
//!   B (0xE130): refuse_cacp_0xE130_daf_sponsorship_plan_year_unit_not_yr(S) :-
//!     daf_sponsorship_record(S), not plan_year_unit_yr(S).
//!   C (0xE130): refuse_cacp_0xE130_daf_sponsorship_state_digest_missing(S) :-
//!     daf_sponsorship_record(S), not digest_ok(S).
//!
//! Fixture-pair semantics (from the pair's own poison ledger): the valid
//! member is one 2026 sponsorship record over a 2026-effective fund with a
//! Yr unit and an ni:///sha-512; digest — no family fires. The red witness
//! carries six standalone poisons; this datalog-rule family adjudicates the
//! three the datalog seam owns: P1 (prov:value plaintext, Family C on
//! subject ...67.200), P2 (plan year 2026 BEFORE the referenced fund's
//! effective year 2027, Family A on subject ...67.201 — the statutory
//! alignment leg), P3 (plan year quantified in MO months, Family B on
//! subject ...67.202). P4 (the off-band 99999.66.999 dcterms:references
//! escape, subject ...67.203) ADDITIONALLY trips Family A fail-closed: the
//! fold cannot resolve the reference to an in-pair fund-effective record,
//! so no year_aligned marker is injected and the datalog seam refuses to
//! attest alignment it cannot resolve (the band escape itself remains
//! co-tenant SHACL surface). P5 (type enum) and P6 (foreign tenant)
//! belong to the co-tenant SHACL surface and are pinned here only as
//! textual drift guards, not adjudicated.
//!
//! mu_mem projection (zero-trusted-disk RFC-L1BB-0000): the year constants,
//! unit verdicts, and digest verdicts are NOT court literals and live in no
//! TOML/JSON manifest — the fold parses them out of each fixture member's
//! qudt:numericValue / qudt:unit / prov:value facts at test runtime and
//! injects year_aligned / plan_year_unit_yr / digest_ok EDB markers ONLY
//! when the projected comparison holds (guarded by the red-witness
//! controls, which never inject the missing markers).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> src/abi/ops/datalog_evidence.rs;
//!   `"datalog_strata"` -> the stratification check.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_e130_daf_sponsorship/cacp_daf_sponsorship_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_e130_daf_sponsorship/cacp_daf_sponsorship_red_witness.ttl");

/// On-disk datalog-rule referent (authored by this lane).
const DL_RULE: &str = include_str!("cacp_daf_sponsorship_e130_datalog_rule.dl");

// ---- Refuse head constants -------------------------------------------------------

const REFUSE_A: &str = "refuse_cacp_0xE130_daf_sponsorship_year_misaligned";
const REFUSE_B: &str = "refuse_cacp_0xE130_daf_sponsorship_plan_year_unit_not_yr";
const REFUSE_C: &str = "refuse_cacp_0xE130_daf_sponsorship_state_digest_missing";

// Red-witness poison subjects adjudicated by this seam (band 99999.67).
const POISON_P1_SUBJECT: &str = "\"urn:oid:1.3.6.1.4.1.99999.67.200\"";
const POISON_P2_SUBJECT: &str = "\"urn:oid:1.3.6.1.4.1.99999.67.201\"";
const POISON_P3_SUBJECT: &str = "\"urn:oid:1.3.6.1.4.1.99999.67.202\"";
const VALID_SUBJECT: &str = "\"urn:oid:1.3.6.1.4.1.99999.67.100\"";

// ---- Fixture TTL projection parser ------------------------------------------------

/// One projected entity from the fixture text.
#[derive(Debug, Clone)]
struct Entity {
    iri: String,                   // IRI without angle brackets
    entity_type: String,           // dcterms:type literal
    references: Option<String>,    // dcterms:references IRI (no brackets)
    quantity: Option<String>,      // qudt:hasQuantityValue IRI (no brackets)
    value_literal: Option<String>, // prov:value literal
}

/// Parse every `<iri> a prov:Entity ; ... .` block out of the fixture TTL
/// text. Pure textual projection — no RDF library in the court seam; the
/// fixture pair's shape (one subject block per line-group, `;`-chained
/// predicates, `.` terminator) is the pinned contract.
fn parse_entities(fixture: &str) -> Vec<Entity> {
    let mut out = Vec::new();
    for block in fixture.split(".\n") {
        let block = block.trim();
        let Some(rest) = block.strip_prefix('<') else {
            continue;
        };
        let Some(close) = rest.find('>') else {
            continue;
        };
        let iri = rest[..close].to_string();
        if !iri.starts_with("urn:oid:1.3.6.1.4.1.99999.") {
            continue;
        }
        let body = &rest[close + 1..];
        let grab_literal = |pred: &str| -> Option<String> {
            let marker = format!("{pred} \"");
            let i = body.find(&marker)?;
            let after = &body[i + marker.len()..];
            let end = after.find('"')?;
            Some(after[..end].to_string())
        };
        let grab_iri = |pred: &str| -> Option<String> {
            let marker = format!("{pred} <");
            let i = body.find(&marker)?;
            let after = &body[i + marker.len()..];
            let end = after.find('>')?;
            Some(after[..end].to_string())
        };
        out.push(Entity {
            entity_type: grab_literal("dcterms:type").unwrap_or_default(),
            references: grab_iri("dcterms:references"),
            quantity: grab_iri("qudt:hasQuantityValue"),
            value_literal: grab_literal("prov:value"),
            iri,
        });
    }
    assert!(
        !out.is_empty(),
        "projection source carries no band-99999.67 entities"
    );
    out
}

/// Parse a qudt quantity node: (unit IRI, numericValue integer). A missing
/// or non-integer numericValue is a hard failure — the projection source
/// must be integer-typed (no float in the pinned year vocabulary).
fn parse_quantity(fixture: &str, iri: &str) -> (String, i64) {
    let needle = format!("<{}>", iri);
    let block = fixture
        .split(".\n")
        .map(str::trim)
        .find(|b| b.starts_with(&needle))
        .unwrap_or_else(|| panic!("quantity node <{iri}> absent from projection source"));
    let unit_marker = "qudt:unit <";
    let unit = block
        .find(unit_marker)
        .map(|i| {
            let after = &block[i + unit_marker.len()..];
            let end = after.find('>').expect("unterminated qudt:unit IRI");
            after[..end].to_string()
        })
        .unwrap_or_default();
    let num_marker = "qudt:numericValue ";
    let ni = block.find(num_marker).expect("qudt:numericValue absent");
    let after = &block[ni + num_marker.len()..];
    let end = after.find(['\n', ';']).unwrap_or(after.len());
    let mut text = after[..end].trim();
    if let Some(stripped) = text.strip_suffix('.') {
        text = stripped;
    }
    let text = text.trim();
    assert!(
        !text.is_empty(),
        "unterminated numericValue in projection source"
    );
    let year: i64 = text.parse().unwrap_or_else(|_| {
        panic!("qudt:numericValue \"{text}\" is not an integer — float or malformed year encoding in the projection source")
    });
    (unit, year)
}

/// The mu_mem fold: the ni:///sha-512; digest verdict. Lawful digest =
/// `ni:///sha-512;` prefix + exactly 86 unpadded Base64url chars.
fn digest_ok(literal: &str) -> bool {
    let Some(digest) = literal.strip_prefix("ni:///sha-512;") else {
        return false;
    };
    digest.len() == 86
        && digest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Build the projected fact set for one fixture member: one sponsorship
/// record per `daf-sponsorship-record` entity, with fold-injected
/// year_aligned / plan_year_unit_yr / digest_ok EDB markers injected ONLY
/// when the projected comparison holds. Every number here is PARSED from
/// the fixture text at test runtime — never a court literal.
fn projected_facts(fixture: &str) -> Vec<Value> {
    let entities = parse_entities(fixture);
    let mut facts = Vec::new();
    for e in &entities {
        if e.entity_type != "daf-sponsorship-record" {
            continue;
        }
        let s = format!("\"{}\"", e.iri);
        facts.push(json!([s, "daf_sponsorship_record", "\"yes\""]));
        // Identification legs (fold-injected EDB markers).
        match &e.value_literal {
            Some(v) if digest_ok(v) => facts.push(json!([s, "digest_ok", "\"yes\""])),
            _ => {}
        }
        let Some(qnode) = &e.quantity else {
            continue;
        };
        let (unit, year) = parse_quantity(fixture, qnode);
        if unit.ends_with("/unit/Yr") {
            facts.push(json!([s, "plan_year_unit_yr", "\"yes\""]));
        }
        // Relational alignment leg: needs the referenced fund's year.
        // Fail-closed (RFC fail-closed idiom): an absent reference or a
        // reference that resolves to no in-pair fund-effective record
        // (P4's off-band 99999.66.999 escape) proves NO alignment — no
        // year_aligned marker is injected, so Family A refuses. The band/
        // enum escape itself belongs to the co-tenant SHACL surface; the
        // datalog seam only refuses to attest alignment it cannot resolve.
        let Some(fund_iri) = &e.references else {
            continue;
        };
        let Some(fund) = entities.iter().find(|x| &x.iri == fund_iri) else {
            continue;
        };
        if fund.entity_type != "daf-fund-effective-record" {
            continue;
        }
        let fq = fund
            .quantity
            .as_ref()
            .unwrap_or_else(|| panic!("fund <{}> carries no quantity", fund.iri));
        let (_, fund_year) = parse_quantity(fixture, fq);
        // 4967 alignment: plan year at or after the fund's effective year.
        if year >= fund_year {
            facts.push(json!([s, "year_aligned", "\"yes\""]));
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

/// The DAF sponsorship datalog-rule program (dispatch text, family order) —
/// negation targets EDB-only fold-injected markers only, so stratification
/// is lawful.
fn daf_rules() -> Vec<Value> {
    let s = "?s";
    vec![
        // Family A: year misaligned (the statutory alignment leg).
        rule(
            pos(s, REFUSE_A, "\"fired\""),
            vec![
                pos(s, "daf_sponsorship_record", "\"yes\""),
                neg(s, "year_aligned", "\"yes\""),
            ],
        ),
        // Family B: plan-year quantity not in the Yr unit.
        rule(
            pos(s, REFUSE_B, "\"fired\""),
            vec![
                pos(s, "daf_sponsorship_record", "\"yes\""),
                neg(s, "plan_year_unit_yr", "\"yes\""),
            ],
        ),
        // Family C: state digest missing / malformed.
        rule(
            pos(s, REFUSE_C, "\"fired\""),
            vec![
                pos(s, "daf_sponsorship_record", "\"yes\""),
                neg(s, "digest_ok", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one marker predicate across the program (mutant control: rename a
/// negation target so the negated atom can never be satisfied, flipping the
/// verdict on the SAME facts — a court that cannot flip is FAIL).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&daf_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// Evaluate the DAF program over `facts`; return the derived-fact response.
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
    derive_with_rules(daf_rules(), facts)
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
    // Valid member: the single aligned sponsorship record.
    for token in [
        "99999.67.100",
        "daf-sponsorship-record",
        "daf-fund-effective-record",
        "Positive fixture",
        "D4I-TAX11-4",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // Red witness: the poison ledger this family adjudicates P1/P2/P3 of.
    for token in [
        "99999.67.200",
        "99999.67.201",
        "99999.67.202",
        "Poison A (P1)",
        "Poison B (P2",
        "Poison C (P3)",
        "red witness",
        "D4I-TAX11-4",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // Pair invariant: the valid subject never appears in the red witness.
    assert!(!RED_WITNESS.contains("99999.67.100"), "pair collapse guard");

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
    assert!(DL_RULE.contains(REFUSE_C), ".dl must carry Family C");
    // No concrete year constant in the referent: years come from the
    // fixtures' numericValue facts at runtime (mu_mem, not a manifest).
    for banned in ["2026", "2027", "24312"] {
        assert!(
            !DL_RULE.contains(banned),
            ".dl referent must not hardcode the year/quantity constant {banned}"
        );
    }
}

// ---- Projection parser non-vacuity -------------------------------------------------

#[test]
fn projection_parser_is_not_vacuous() {
    // The digest verdict is exact: 86-char unpadded Base64url after the
    // ni:///sha-512; prefix (task constraint ni law).
    let good = "ni:///sha-512;RrzEZjywgAcx-Iw0kfRuomt3CflUQKs0-oekRJt15AhDP3mEKIgtG6d-kt0u5H-CrMEb_AYkSNcWB2EmyEgqHA";
    assert_eq!(good.len(), 100, "ni IRI = 14-char scheme + 86-char digest");
    assert!(digest_ok(good));
    assert!(
        !digest_ok("plaintext-state-material-not-a-digest"),
        "P1 shape must fail"
    );
    assert!(
        !digest_ok("ni:///sha-512;tooshort"),
        "a truncated digest must fail the 86-char leg"
    );
    assert!(
        !digest_ok("ni:///sha-512;!!!!...."),
        "non-Base64url digest bytes must fail the charset leg"
    );
    // A float year in a projection source must fail loudly.
    let poisoned = "<urn:oid:1.3.6.1.4.1.99999.67.900>\n  qudt:numericValue 2026.5 .\n";
    let result =
        std::panic::catch_unwind(|| parse_quantity(poisoned, "urn:oid:1.3.6.1.4.1.99999.67.900"));
    assert!(
        result.is_err(),
        "float year literal must fail the projection parse"
    );
    // An absent quantity node must fail loudly too.
    let result = std::panic::catch_unwind(|| {
        parse_quantity(VALID_FIXTURE, "urn:oid:1.3.6.1.4.1.99999.67.absent")
    });
    assert!(result.is_err(), "absent quantity node must fail the parse");
}

// ---- Valid fixture: the aligned record fires nothing -------------------------------

#[test]
fn valid_fixture_fires_no_daf_family() {
    let facts = projected_facts(VALID_FIXTURE);
    // The fold injected all three markers for the single valid record.
    let s = VALID_SUBJECT;
    for marker in ["year_aligned", "plan_year_unit_yr", "digest_ok"] {
        assert!(
            facts
                .iter()
                .any(|f| f[0].as_str() == Some(s) && f[1].as_str() == Some(marker)),
            "fold must inject {marker} for the valid record; facts: {facts:?}"
        );
    }
    let resp = derive(facts);
    for refuse in [REFUSE_A, REFUSE_B, REFUSE_C] {
        assert!(
            !fired(&resp, refuse),
            "the aligned valid record must NOT fire {refuse}; derived: {resp}"
        );
    }

    // Non-vacuity: neutering each marker flips the valid record to fire the
    // corresponding family on the SAME facts (mutation kill).
    for (marker, refuse) in [
        ("year_aligned", REFUSE_A),
        ("plan_year_unit_yr", REFUSE_B),
        ("digest_ok", REFUSE_C),
    ] {
        let facts2 = projected_facts(VALID_FIXTURE);
        assert!(
            neutered_fires_family(marker, facts2, refuse),
            "neutered {marker} must flip the valid record to fire {refuse} (mutation kill)"
        );
    }
}

// ---- Red witness: each datalog-owned poison maps to its exact family ---------------

#[test]
fn red_witness_poisons_fire_their_families() {
    let facts = projected_facts(RED_WITNESS);
    // Fold sanity: the poison records carry NONE of their family markers.
    let has_marker = |s: &str, m: &str| {
        facts
            .iter()
            .any(|f| f[0].as_str() == Some(s) && f[1].as_str() == Some(m))
    };
    // P1 (...67.200): plaintext prov:value -> no digest_ok.
    assert!(
        !has_marker(POISON_P1_SUBJECT, "digest_ok"),
        "P1 must project no digest_ok"
    );
    // P2 (...67.201): plan year before the fund's effective year -> no year_aligned.
    assert!(
        !has_marker(POISON_P2_SUBJECT, "year_aligned"),
        "P2 must project no year_aligned (2026 < 2027 is the statutory misalignment)"
    );
    // P3 (...67.202): MO unit -> no plan_year_unit_yr.
    assert!(
        !has_marker(POISON_P3_SUBJECT, "plan_year_unit_yr"),
        "P3 must project no plan_year_unit_yr (MO is not Yr)"
    );

    let resp = derive(facts);
    // Exact-kill attribution: each poison fires ONLY its own family.
    assert!(
        fired_on(&resp, REFUSE_C, POISON_P1_SUBJECT),
        "P1 plaintext prov:value must fire Family C; derived: {resp}"
    );
    assert!(
        fired_on(&resp, REFUSE_A, POISON_P2_SUBJECT),
        "P2 year misalignment must fire Family A; derived: {resp}"
    );
    assert!(
        fired_on(&resp, REFUSE_B, POISON_P3_SUBJECT),
        "P3 MO-unit plan year must fire Family B; derived: {resp}"
    );

    // Non-vacuity: neutering the positive body atom silences the whole
    // family on the SAME facts (the fire is carried by the transcription,
    // not vacuous negation).
    let facts2 = projected_facts(RED_WITNESS);
    let no_body = derive_with_rules(neutered_rules("daf_sponsorship_record"), facts2);
    for refuse in [REFUSE_A, REFUSE_B, REFUSE_C] {
        assert!(
            !fired(&no_body, refuse),
            "neutered daf_sponsorship_record must silence {refuse} (no vacuous fire)"
        );
    }
}

// ---- Cross-family: fixture-pair separation -----------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // Mixed estate: every fire is attributed to a red-witness subject,
    // never to the valid record.
    let mut facts = projected_facts(VALID_FIXTURE);
    facts.extend(projected_facts(RED_WITNESS));
    let resp = derive(facts);
    for refuse in [REFUSE_A, REFUSE_B, REFUSE_C] {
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
            "every {refuse} fire must carry a red-witness subject, never the valid record"
        );
    }
    // Family disjointness on the red witness: P2 (year-misaligned but
    // otherwise well-formed) must NOT fire B or C; P3 (MO unit) must NOT
    // fire A or C; P1 (plaintext digest) must NOT fire A or B.
    let facts = projected_facts(RED_WITNESS);
    let resp = derive(facts);
    assert!(!fired_on(&resp, REFUSE_B, POISON_P2_SUBJECT), "{resp}");
    assert!(!fired_on(&resp, REFUSE_C, POISON_P2_SUBJECT), "{resp}");
    assert!(!fired_on(&resp, REFUSE_A, POISON_P3_SUBJECT), "{resp}");
    assert!(!fired_on(&resp, REFUSE_C, POISON_P3_SUBJECT), "{resp}");
    assert!(!fired_on(&resp, REFUSE_A, POISON_P1_SUBJECT), "{resp}");
    assert!(!fired_on(&resp, REFUSE_B, POISON_P1_SUBJECT), "{resp}");
}

// ---- Stratification -----------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_daf_datalog_rule_family() {
    // Every negated atom targets an EDB-only fold-injected marker (no
    // defining clauses), so the program is stratification-lawful.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": daf_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only DAF family: {resp}"
    );
}

// ---- Integer/float ban in the projection source -------------------------------------

#[test]
fn fixtures_carry_no_float_year_encoding() {
    for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
        // Every qudt:numericValue literal in the pair is a bare integer
        // (no decimal point, no float encoding).
        let rest = fixture;
        let mut i = 0;
        while let Some(off) = rest[i..].find("qudt:numericValue ") {
            let start = i + off + "qudt:numericValue ".len();
            let after = &rest[start..];
            let end = after.find(['\n', ';']).unwrap_or(after.len());
            let mut text = after[..end].trim();
            if let Some(stripped) = text.strip_suffix('.') {
                text = stripped;
            }
            let text = text.trim();
            assert!(
                !text.contains('.') && text.parse::<i64>().is_ok(),
                "{name}: numericValue \"{text}\" must be a bare integer year"
            );
            i = start;
        }
    }
}
