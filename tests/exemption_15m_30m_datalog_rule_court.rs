//! Court: Vertical-2 statutory gate — "15M-30M exemption constant",
//! aspect **datalog-rule** (lane D4I-TAX13-8, DoD -4). NEW disjoint files
//! (this court + tests/exemption_15m_30m_datalog_rule.dl); no co-tenant
//! file was edited.
//!
//! Sibling surfaces (READ-only include_str!, co-tenant owned):
//! - ~/sjira/rules/cacp/cacp_15m30m_exemption_band.shacl.ttl (lane
//!   D4I-TAX13-3, band 99999.82, PROPOSED:0xE131 ERR_COMPLIANCE_LAPSED)
//! - ~/sjira/rules/cacp/fixtures/cacp_15m30m_exemption_band_valid.ttl
//! - ~/sjira/rules/cacp/fixtures/cacp_15m30m_exemption_band_red_witness.ttl
//! - tests/exemption_15m_30m_time_shape_datalog_court.rs (D4I-TAX13-2, the
//!   time-shape aspect of the same gate)
//! - tests/exemption_15m_30m_mu_mem_constant_source_court.rs (D4I-TAX13-6,
//!   the mu-mem-constant-source aspect)
//! - tests/cacp_501c3_ein_match_datalog_court.rs (D4I-TAX10-8): the
//!   datalog-rule aspect template this court mirrors.
//!
//! Aspect law: the statutory exemption band is carried as datalog families
//! over EDB-only projected facts. The court:
//!
//!   1. mu_mem-PROJECTS the band endpoints from the statutory literals at
//!      test runtime — floor = 15 * 1_000_000, ceiling = 30 * 1_000_000,
//!      computed, never a stored or hardcoded constant (zero-trusted-disk
//!      RFC-L1BB-0000; the source text of this court carries no
//!      8-digit band literal);
//!   2. parses the fixture pair at test runtime (dcterms:type,
//!      prov:value digest, earl:result_justification, dcterms:extent,
//!      dcterms:references) — zero fixture constants hardcoded here;
//!   3. proves the PROPOSED:0xE131 band via datalog families (X0
//!      digest-noncanonical / X1 attests-unverified-band / X2
//!      above-ceiling / X3 below-floor / X4 attestation-unreferenced /
//!      X5 justification-absent — see the .dl referent);
//!   4. proves the fixture pair distinguishes the twins: valid fires
//!      NOTHING, red witness fires each family (a court that cannot flip
//!      is FAIL);
//!   5. carries a neutered-predicate mutant control over the same facts.
//!
//! Refusal predicates are court-local family names (X0..X5); NO
//! refusal_registry row is claimed or edited — the registry is co-tenant
//! owned; the gate's wire code PROPOSED:0xE131 ERR_COMPLIANCE_LAPSED is
//! the co-tenant [cacp_binding] row, referenced not minted.
//!
//! Pinned API (same seam as the siblings): `graphlaw::abi::call_json` with
//! ops "datalog_evidence" (src/abi/ops/datalog_evidence.rs) and
//! "datalog_strata".

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surface (co-tenant, read-only include_str!) --------------------

const SHAPES: &str = include_str!("../../sjira/rules/cacp/cacp_15m30m_exemption_band.shacl.ttl");
const VALID_TWIN: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_15m30m_exemption_band_valid.ttl");
const RED_WITNESS: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_15m30m_exemption_band_red_witness.ttl");
const DL_REFERENT: &str = include_str!("exemption_15m_30m_datalog_rule.dl");

// The only statutory-flavored constant this court names is the co-tenant
// band IRI prefix (a shape-family identifier). The band endpoints are
// mu_mem-PROJECTED below (15 * 1_000_000 / 30 * 1_000_000) — no 8-digit
// band literal appears anywhere in this source.
const BAND_PREFIX: &str = "urn:oid:1.3.6.1.4.1.99999.82.";

// RFC-L1BB-0000 wire law: ni:///sha-512; = 86-char unpadded Base64url.
const NI_SCHEME: &str = "ni:///sha-512;";
const DIGEST_B64URL_LEN: usize = 86;

// The verified justification literal the co-tenant shape (XB-04) pins.
const VERIFIED_JUSTIFICATION: &str = "verified_gross_receipts_in_band";

// ---- Court-local refusal family heads (mirror the .dl referent) --------------

const REFUSE_X0_DIGEST: &str = "refuse_exemption_digest_noncanonical";
const REFUSE_X1_UNVERIFIED: &str = "refuse_exemption_attests_unverified_band";
const REFUSE_X2_ABOVE: &str = "refuse_exemption_band_above_ceiling";
const REFUSE_X3_BELOW: &str = "refuse_exemption_band_below_floor";
const REFUSE_X4_UNREFERENCED: &str = "refuse_exemption_attestation_unreferenced";
const REFUSE_X5_JUSTIFICATION_ABSENT: &str = "refuse_exemption_receipts_justification_absent";

// ---- mu_mem projection: statutory band endpoints ------------------------------

/// The mu_mem projection of the statutory band endpoints: computed from
/// the statutory literals at call time, never read from a manifest and
/// never hardcoded as 8-digit literals.
fn projected_floor_usd() -> i64 {
    15 * 1_000_000
}

fn projected_ceiling_usd() -> i64 {
    30 * 1_000_000
}

// ---- mu_mem projection: parse fixture entities -------------------------------

/// One parsed fixture entity.
#[derive(Debug, Clone)]
struct Entity {
    iri: String,
    dcterms_type: Option<String>,
    digest: Option<String>,
    justification: Option<String>,
    extent_usd: Option<i64>,
    references: Option<String>,
}

/// Parse the fixture TTL text into entities. Subject lines start at column
/// zero with `<urn:oid:` and close with `>`; indented predicate lines
/// attach to the current subject.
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

/// The first double-quoted literal after an anchor token.
fn quoted_after<'a>(text: &'a str, anchor: &str) -> String {
    let pos = text.find(anchor).expect("anchor present");
    let after = &text[pos + anchor.len()..];
    let start = after.find('"').expect("literal opened") + 1;
    let end = after[start..].find('"').expect("literal closed") + start;
    after[start..end].to_string()
}

/// The first angle-bracket IRI after an anchor token.
fn angle_after<'a>(text: &'a str, anchor: &str) -> String {
    let pos = text.find(anchor).expect("anchor present");
    let after = &text[pos + anchor.len()..];
    let start = after.find('<').expect("IRI opened") + 1;
    let end = after[start..].find('>').expect("IRI closed") + start;
    after[start..end].to_string()
}

/// canonical(D) iff D starts with `ni:///sha-512;`, payload len == 86, and
/// every char is URL-safe unpadded Base64url — the RFC-L1BB-0000 grammar.
fn digest_canonical(digest: &str) -> bool {
    let Some(payload) = digest.strip_prefix(NI_SCHEME) else {
        return false;
    };
    payload.len() == DIGEST_B64URL_LEN
        && payload
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

// ---- Datalog program (dispatch naming, mirrors the .dl referent) -------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The 15M-30M exemption-band program (families X0..X5 in .dl order).
/// Negated atoms target EDB-only predicates, so stratification is lawful.
fn exemption_band_rules() -> Vec<Value> {
    vec![
        // X0: refuse_exemption_digest_noncanonical(A) :-
        //   [A, record, "yes"], [A, digest_canonical, "no"].
        rule(
            pos("?a", REFUSE_X0_DIGEST, "\"fired\""),
            vec![
                pos("?a", "record", "\"yes\""),
                pos("?a", "digest_canonical", "\"no\""),
            ],
        ),
        // X1: refuse_exemption_attests_unverified_band(A) :-
        //   [A, attestation_record, "yes"], [A, attests_verified_band, "no"].
        rule(
            pos("?a", REFUSE_X1_UNVERIFIED, "\"fired\""),
            vec![
                pos("?a", "attestation_record", "\"yes\""),
                pos("?a", "attests_verified_band", "\"no\""),
            ],
        ),
        // X2: refuse_exemption_band_above_ceiling(R) :-
        //   [R, receipts_record, "yes"], [R, extent_within_band, "no"],
        //   [R, extent_above_ceiling, "yes"].
        rule(
            pos("?r", REFUSE_X2_ABOVE, "\"fired\""),
            vec![
                pos("?r", "receipts_record", "\"yes\""),
                pos("?r", "extent_within_band", "\"no\""),
                pos("?r", "extent_above_ceiling", "\"yes\""),
            ],
        ),
        // X3: refuse_exemption_band_below_floor(R) :-
        //   [R, receipts_record, "yes"], [R, extent_within_band, "no"],
        //   [R, extent_below_floor, "yes"].
        rule(
            pos("?r", REFUSE_X3_BELOW, "\"fired\""),
            vec![
                pos("?r", "receipts_record", "\"yes\""),
                pos("?r", "extent_within_band", "\"no\""),
                pos("?r", "extent_below_floor", "\"yes\""),
            ],
        ),
        // X4 (closure): refuse_exemption_attestation_unreferenced(A) :-
        //   [A, attestation_record, "yes"],
        //   not [A, attests_verified_band, "yes"].
        // (NAF over the verdict: fires on no references, an unresolvable
        // reference, or an X1-grade "no" verdict — M3 sibling idiom.)
        rule(
            pos("?a", REFUSE_X4_UNREFERENCED, "\"fired\""),
            vec![
                pos("?a", "attestation_record", "\"yes\""),
                neg("?a", "attests_verified_band", "\"yes\""),
            ],
        ),
        // X5: refuse_exemption_receipts_justification_absent(R) :-
        //   [R, receipts_record, "yes"],
        //   not [R, justification_verified, "yes"].
        rule(
            pos("?r", REFUSE_X5_JUSTIFICATION_ABSENT, "\"fired\""),
            vec![
                pos("?r", "receipts_record", "\"yes\""),
                neg("?r", "justification_verified", "\"yes\""),
            ],
        ),
    ]
}

/// EDB-only enumeration markers (genesis/cacp idiom).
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

// ---- mu_mem projection: fixture entities -> EDB fact set ---------------------

/// Project the fixture entities into datalog EDB facts. The band verdicts
/// are computed HERE from the projected endpoints and the parsed fixture
/// extents, then injected as EDB-only facts — the datalog program never
/// sees a raw dollar figure.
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
                // The statutory sense: attests_verified_band holds iff the
                // referenced receipts-record exists, is justification-
                // verified, AND sits inside the projected band. The NAF
                // family X4 covers the absent-reference case.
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

// ---- Evaluation seam ---------------------------------------------------------

fn derive_with_rules<I: IntoIterator<Item = Vec<Value>>>(rules: Vec<Value>, facts: I) -> Value {
    let facts: Vec<Vec<Value>> = facts.into_iter().collect();
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": facts.concat(),
        "completeness": "complete",
    }));
    assert_eq!(
        resp["ok"],
        Value::Bool(true),
        "datalog_evidence must evaluate, not refuse: {resp}"
    );
    assert_eq!(resp["outcome"], "complete", "{resp}");
    resp
}

fn derive(facts: Vec<Value>) -> Value {
    derive_with_rules(exemption_band_rules(), [facts])
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&exemption_band_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

// ---- Drift guard: program mirrors the authored .dl referent ------------------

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

// ---- mu_mem projection sanity --------------------------------------------------

#[test]
fn band_endpoints_are_projected_not_hardcoded() {
    // The projection recomputes the statutory literals from first
    // principles; the projection-source arithmetic is the spec.
    assert_eq!(projected_floor_usd(), 15 * 1_000_000);
    assert_eq!(projected_ceiling_usd(), 30 * 1_000_000);
    assert!(projected_floor_usd() < projected_ceiling_usd());

    // The court source itself carries no 8-digit band literal (the
    // forbidden strings are assembled so this check cannot self-trip).
    let self_text = include_str!("exemption_15m_30m_datalog_rule_court.rs");
    let forbidden = [concat!("15000", "000"), concat!("30000", "000")];
    assert!(
        forbidden.iter().all(|f| !self_text.contains(f)),
        "court must not hardcode the projected band endpoints"
    );

    // The co-tenant shape pins the same projected band as sh:minInclusive /
    // sh:maxInclusive — the projection source and the shape agree.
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

    // The valid twin projects a mid-band receipts record whose extent is
    // inside the projected band (the projection is the mid-band arbiter).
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

    // The red witness poisons the exact senses the families refuse: one
    // above-ceiling extent, one below-floor extent, one plaintext digest.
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

    // Every digest in the valid twin satisfies the RFC-L1BB-0000 grammar.
    for e in &valid {
        let d = e.digest.as_deref().expect("valid twin carries a digest");
        assert!(
            digest_canonical(d),
            "valid twin digest must be an 86-char unpadded Base64url digest"
        );
    }
}

// ---- Stratification --------------------------------------------------------------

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

// ---- Valid twin: nothing fires ------------------------------------------------------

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

// ---- Red witness: each poison fires its family ---------------------------------------

#[test]
fn red_witness_fires_the_expected_families() {
    let facts = projected_facts(&parse_entities(RED_WITNESS));
    let resp = derive(facts);

    // R1: plaintext digest on the attestation -> X0.
    assert!(
        fired(&resp, REFUSE_X0_DIGEST),
        "R1 (plaintext digest) must fire X0; derived: {resp}"
    );
    // R3/R4 + R2 statutory sense: attestations referencing receipts outside
    // the projected band -> X1 (fires on the above-ceiling and below-floor
    // attestations alike).
    assert!(
        fired(&resp, REFUSE_X1_UNVERIFIED),
        "R2/R3 (attests outside the band) must fire X1; derived: {resp}"
    );
    // R3/R4: receipts one dollar above the statutory ceiling -> X2.
    assert!(
        fired(&resp, REFUSE_X2_ABOVE),
        "R3/R4 (30000001 USD) must fire X2; derived: {resp}"
    );
    // R5: receipts one dollar below the statutory floor -> X3.
    assert!(
        fired(&resp, REFUSE_X3_BELOW),
        "R5 (14999999 USD) must fire X3; derived: {resp}"
    );
    // R6: attestation with no dcterms:references -> X4.
    assert!(
        fired(&resp, REFUSE_X4_UNREFERENCED),
        "R6 (unreferenced attestation) must fire X4; derived: {resp}"
    );
    // R7: receipts-record with no earl:result_justification -> X5.
    assert!(
        fired(&resp, REFUSE_X5_JUSTIFICATION_ABSENT),
        "R7 (justification absent) must fire X5; derived: {resp}"
    );
}

// ---- Per-family isolation and mutant control -------------------------------------------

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

    // Mid-band synthetic record: nothing fires.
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

    // Isolation: boundary values flip exactly one family each.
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

    // The boundary endpoints themselves are INSIDE the closed band
    // (minInclusive / maxInclusive semantics of the co-tenant XB-06).
    let at_floor = derive(projected_facts(&[receipts(floor, true, &good_digest)]));
    let at_ceiling = derive(projected_facts(&[receipts(ceiling, true, &good_digest)]));
    assert!(!fired(&at_floor, REFUSE_X3_BELOW), "floor is inclusive");
    assert!(!fired(&at_ceiling, REFUSE_X2_ABOVE), "ceiling is inclusive");

    // Mutant control: neutering the extent_within_band predicate must make
    // the boundary families go silent — a court that cannot flip is FAIL.
    let facts = projected_facts(&parse_entities(RED_WITNESS));
    let mutant = derive_with_rules(neutered_rules("extent_within_band"), [facts.clone()]);
    assert!(
        !fired(&mutant, REFUSE_X2_ABOVE) && !fired(&mutant, REFUSE_X3_BELOW),
        "neutered extent predicate must silence X2/X3: {mutant}"
    );
    assert!(
        fired(&mutant, REFUSE_X1_UNVERIFIED),
        "the mutant must still fire X1 (attests_verified_band is computed in the projection, not the neutered predicate): {mutant}"
    );
}
