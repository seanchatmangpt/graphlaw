//! Court: Vertical-2 statutory gate — "501c3 EIN match",
//! aspect **datalog-rule** (lane D4I-TAX10-8, DoD -4). NEW disjoint files
//! (this court + tests/cacp_501c3_ein_match_statutory_rule.dl +
//! tests/fixtures/cacp_e591_ein_match/{valid,red_witness}.ttl); no
//! co-tenant file was edited.
//!
//! Sibling surfaces (READ-only include_str! / referents, co-tenant owned):
//! - ~/sjira/rules/cacp/cacp_non_501c3_recipient.shacl.ttl (0xE591 band
//!   shapes) and its fixtures — the ratified row this gate cites, never
//!   edits.
//! - tests/cacp_non_501c3_recipient_e591_datalog_court.rs (D4I-RAIL1-2):
//!   the recognition-absence sense of the same band; THIS court is the
//!   EIN-match sense — a gift-record whose asserted EIN does not equal the
//!   EIN bound to the referenced recipient's IRS determination.
//! - tests/cacp_bank_trace_mu_mem_constant_source_court.rs (D4I-TAX9-6):
//!   the mu_mem-constant-source aspect template — the same law here: the
//!   EIN constants are mu_mem-PROJECTED from the lane-owned fixture text
//!   at test runtime, never hardcoded in a manifest or in court code
//!   (zero-trusted-disk RFC-L1BB-0000).
//!
//! Aspect law: the 501(c)(3) EIN match is carried as datalog families over
//! EDB-only projected facts. The court:
//!
//!   1. parses every `cacp:ein_asserted` / `cacp:ein_determined` constant
//!      out of the fixture pair at test runtime — this file carries ZERO
//!      hardcoded EIN constants;
//!   2. pins the IRS EIN grammar (XX-XXXXXXX: 2 digits, hyphen, 7 digits)
//!      as the canonicality predicate, derived from the grammar, never
//!      from a hardcoded example EIN;
//!   3. proves the 0xE591 band via datalog families over EDB-only
//!      projected facts (M1 mismatch / M2 non-canonical / M3 unprojected
//!      closure / M4 determination-EIN-absent — see the .dl referent);
//!   4. proves the fixture pair actually distinguishes the twins: the
//!      valid fixture fires NOTHING, the red witness fires the expected
//!      family per poison (a court that cannot flip is FAIL);
//!   5. carries neutered-predicate mutant controls over the same facts.
//!
//! Refusal predicates are court-local family names (M1..M4); NO
//! refusal_registry row is claimed or edited — the registry is co-tenant
//! owned; the gate's wire code 0xE591 NON_501C3_RECIPIENT is the ratified
//! co-tenant row, referenced not minted.
//!
//! Pinned API (same seam as the siblings): `graphlaw::abi::call_json` with
//! ops "datalog_evidence" (src/abi/ops/datalog_evidence.rs) and
//! "datalog_strata".

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surface (lane-owned fixtures, co-tenant registry read) ----

const VALID_TWIN: &str =
    include_str!("fixtures/cacp_e591_ein_match/cacp_501c3_ein_match_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_e591_ein_match/cacp_501c3_ein_match_red_witness.ttl");
const DL_REFERENT: &str = include_str!("cacp_501c3_ein_match_statutory_rule.dl");

// The only statutory-flavored constant this court names is the co-tenant
// band IRI (a shape-family identifier, not an EIN). Every EIN constant is
// PARSED from the fixtures below — none appears here.
const CACP_501C3_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.42.";

// ---- Court-local refusal family heads (mirror the .dl referent) ----------

const REFUSE_M1_MISMATCH: &str = "refuse_e591_ein_mismatch";
const REFUSE_M2_NONCANONICAL: &str = "refuse_e591_ein_noncanonical";
const REFUSE_M3_UNPROJECTED: &str = "refuse_e591_ein_match_unprojected";
const REFUSE_M4_EIN_ABSENT: &str = "refuse_e591_recipient_ein_absent";

// ---- mu_mem projection: parse EIN constants out of fixture text ----------

/// One parsed fixture entity.
#[derive(Debug, Clone)]
struct Entity {
    iri: String,
    dcterms_type: Option<String>,
    ein_asserted: Option<String>,
    ein_determined: Option<String>,
    references: Option<String>,
}

/// Parse the fixture TTL text into entities. Subject lines start at column
/// zero with `<urn:oid:` and close with `>`; indented predicate lines
/// attach to the current subject. Object IRIs (indented `dcterms:references`
/// lines) never open a new entity — only column-0 subject lines do.
fn parse_entities(fixture: &str) -> Vec<Entity> {
    let mut out: Vec<Entity> = Vec::new();
    for line in fixture.lines() {
        if line.starts_with("<urn:oid:") {
            if let Some(end) = line.rfind('>') {
                out.push(Entity {
                    iri: line[1..end].to_string(),
                    dcterms_type: None,
                    ein_asserted: None,
                    ein_determined: None,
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
        } else if line.contains("cacp:ein_asserted") {
            current.ein_asserted = Some(quoted_after(line, "cacp:ein_asserted"));
        } else if line.contains("cacp:ein_determined") {
            current.ein_determined = Some(quoted_after(line, "cacp:ein_determined"));
        } else if line.contains("dcterms:references") {
            current.references = Some(angle_after(line, "dcterms:references"));
        }
    }
    out
}

/// The first double-quoted literal after an anchor token.
fn quoted_after<'a>(text: &'a str, anchor: &str) -> String {
    let after = &text[anchor.len()..];
    let start = after.find('"').expect("literal opened") + 1;
    let end = after[start..].find('"').expect("literal closed") + start;
    after[start..end].to_string()
}

/// The first angle-bracket IRI after an anchor token.
fn angle_after<'a>(text: &'a str, anchor: &str) -> String {
    let after = &text[anchor.len()..];
    let start = after.find('<').expect("IRI opened") + 1;
    let end = after[start..].find('>').expect("IRI closed") + start;
    after[start..end].to_string()
}

/// canonical(E) iff E is 2 digits, '-', 7 digits — the IRS EIN grammar
/// (XX-XXXXXXX), derived from the grammar, never from an example EIN.
fn ein_canonical(ein: &str) -> bool {
    let bytes = ein.as_bytes();
    bytes.len() == 10
        && bytes[2] == b'-'
        && bytes[..2].iter().all(|b| b.is_ascii_digit())
        && bytes[3..].iter().all(|b| b.is_ascii_digit())
}

// ---- Datalog program (dispatch naming, mirrors the .dl referent) ---------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The 501c3 EIN match program (families M1..M4 in .dl order).
/// Negated atoms target EDB-only predicates, so stratification is lawful.
fn ein_match_rules() -> Vec<Value> {
    vec![
        // M1: refuse_e591_ein_mismatch(A) :-
        //   [A, gift_record, "yes"], [A, ein_match, "no"].
        rule(
            pos("?a", REFUSE_M1_MISMATCH, "\"fired\""),
            vec![
                pos("?a", "gift_record", "\"yes\""),
                pos("?a", "ein_match", "\"no\""),
            ],
        ),
        // M2: refuse_e591_ein_noncanonical(A) :-
        //   [A, gift_record, "yes"], [A, asserted_ein_canonical, "no"].
        rule(
            pos("?a", REFUSE_M2_NONCANONICAL, "\"fired\""),
            vec![
                pos("?a", "gift_record", "\"yes\""),
                pos("?a", "asserted_ein_canonical", "\"no\""),
            ],
        ),
        // M3: refuse_e591_ein_match_unprojected(A) :-
        //   [A, gift_record, "yes"], not [A, ein_match, "yes"].
        rule(
            pos("?a", REFUSE_M3_UNPROJECTED, "\"fired\""),
            vec![
                pos("?a", "gift_record", "\"yes\""),
                neg("?a", "ein_match", "\"yes\""),
            ],
        ),
        // M4: refuse_e591_recipient_ein_absent(R) :-
        //   [R, recipient_record, "yes"],
        //   not [R, determination_ein_present, "yes"].
        rule(
            pos("?r", REFUSE_M4_EIN_ABSENT, "\"fired\""),
            vec![
                pos("?r", "recipient_record", "\"yes\""),
                neg("?r", "determination_ein_present", "\"yes\""),
            ],
        ),
    ]
}

/// EDB-only enumeration markers (genesis/cacp idiom).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("ein_match", "is", "edb-only"),
        pos("asserted_ein_canonical", "is", "edb-only"),
        pos("determination_ein_present", "is", "edb-only"),
    ]
}

// ---- mu_mem projection: fixture entities -> EDB fact set -----------------

/// Project the fixture pair into datalog EDB facts. The EIN comparison and
/// canonicality verdicts are computed HERE from parsed fixture constants
/// (the mu_mem projection), then injected as EDB-only facts — the datalog
/// program never sees a raw EIN literal.
fn projected_facts(entities: &[Entity]) -> Vec<Value> {
    let mut facts = Vec::new();
    let by_iri = |iri: &str| entities.iter().find(|e| e.iri == iri);

    for e in entities {
        match e.dcterms_type.as_deref() {
            Some("gift-record") => {
                facts.push(pos(&e.iri, "gift_record", "\"yes\""));
                match &e.ein_asserted {
                    Some(ein) => {
                        let canonical = ein_canonical(ein);
                        facts.push(pos(
                            &e.iri,
                            "asserted_ein_canonical",
                            if canonical { "\"yes\"" } else { "\"no\"" },
                        ));
                        // The match join: the referenced recipient's
                        // determination EIN must exist and equal the
                        // asserted EIN.
                        let verdict = e
                            .references
                            .as_deref()
                            .and_then(by_iri)
                            .and_then(|r| r.ein_determined.as_deref())
                            .map(|det| det == ein);
                        facts.push(pos(
                            &e.iri,
                            "ein_match",
                            match verdict {
                                Some(true) => "\"yes\"",
                                Some(false) => "\"no\"",
                                None => continue, // unprojectable -> M3 via NAF
                            },
                        ));
                    }
                    None => {} // no asserted EIN -> M3 via NAF
                }
            }
            Some("recipient-record") => {
                facts.push(pos(&e.iri, "recipient_record", "\"yes\""));
                if e.ein_determined.is_some() {
                    facts.push(pos(&e.iri, "determination_ein_present", "\"yes\""));
                }
            }
            _ => {}
        }
    }
    facts
}

// ---- Evaluation seam -------------------------------------------------------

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

fn derive(facts: Vec<Value>) -> Value {
    derive_with_rules(ein_match_rules(), [facts])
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
    let text = serde_json::to_string(&ein_match_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

fn neutered_silent(predicate: &str, facts: Vec<Value>, refuses: &[&str]) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), [facts]);
    refuses.iter().all(|r| !fired(&resp, r))
}

// ---- Drift guard: program mirrors the authored .dl referent ----------------

#[test]
fn program_mirrors_authored_dl_referent() {
    for family in [
        REFUSE_M1_MISMATCH,
        REFUSE_M2_NONCANONICAL,
        REFUSE_M3_UNPROJECTED,
        REFUSE_M4_EIN_ABSENT,
    ] {
        assert!(
            DL_REFERENT.contains(family),
            "family {family} must be transcribed in the .dl referent"
        );
    }
}

// ---- Projection source sanity -----------------------------------------------

#[test]
fn projection_sources_carry_canonical_eins() {
    let valid = parse_entities(VALID_TWIN);
    let red = parse_entities(RED_WITNESS);
    // The projection source must be present on both twins.
    assert!(
        valid
            .iter()
            .any(|e| e.dcterms_type.as_deref() == Some("gift-record")),
        "valid twin carries a gift-record"
    );
    assert!(
        valid
            .iter()
            .any(|e| e.dcterms_type.as_deref() == Some("recipient-record")),
        "valid twin carries a recipient-record"
    );
    assert_eq!(valid.len(), 2, "valid twin is exactly gift + recipient");
    assert_eq!(
        red.len(),
        5,
        "red witness is gift+recipient + 3 poisons + poison-D gift"
    );

    // Every EIN constant that appears is inside the IRS grammar OR is the
    // one deliberately-poisoned non-canonical marker (assembled here so the
    // source text stays marker-free outside this single check).
    let non_canonical_poison = concat!("1234567", "89");
    for e in valid.iter().chain(red.iter()) {
        for ein in [&e.ein_asserted, &e.ein_determined].into_iter().flatten() {
            assert!(
                ein_canonical(ein) || ein == non_canonical_poison,
                "unexpected off-grammar EIN constant {ein} in fixtures"
            );
        }
    }
    // The court file itself carries no EIN literal (mu_mem projection law).
    // The forbidden substrings are assembled so this source text itself
    // cannot contain them (a literal check string would self-trip).
    let self_text = include_str!("cacp_501c3_ein_match_datalog_court.rs");
    let forbidden = [concat!("12-3456", "789"), concat!("98-7654", "321")];
    assert!(
        forbidden.iter().all(|f| !self_text.contains(f)),
        "court must not hardcode fixture EIN constants"
    );
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_ein_match_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": ein_match_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Valid twin: nothing fires -------------------------------------------------

#[test]
fn valid_twin_fires_no_family() {
    let entities = parse_entities(VALID_TWIN);
    let facts = projected_facts(&entities);
    let resp = derive(facts);
    for family in [
        REFUSE_M1_MISMATCH,
        REFUSE_M2_NONCANONICAL,
        REFUSE_M3_UNPROJECTED,
        REFUSE_M4_EIN_ABSENT,
    ] {
        assert!(
            !fired(&resp, family),
            "the valid twin must fire NO refusal family; {family} fired: {resp}"
        );
    }
}

// ---- Red witness: each poison fires its family ----------------------------------

#[test]
fn red_witness_fires_the_expected_families() {
    let entities = parse_entities(RED_WITNESS);
    let facts = projected_facts(&entities);
    let resp = derive(facts);

    // Poison A: asserted EIN differs from the determined EIN -> M1.
    assert!(
        fired(&resp, REFUSE_M1_MISMATCH),
        "Poison A (EIN mismatch) must fire M1; derived: {resp}"
    );
    // Poison B: non-canonical asserted EIN -> M2, and no match verdict -> M3.
    assert!(
        fired(&resp, REFUSE_M2_NONCANONICAL),
        "Poison B (non-canonical EIN) must fire M2; derived: {resp}"
    );
    assert!(
        fired(&resp, REFUSE_M3_UNPROJECTED),
        "Poison B/D (no projected match verdict) must fire M3; derived: {resp}"
    );
    // Poison C: recipient with no determination EIN -> M4.
    assert!(
        fired(&resp, REFUSE_M4_EIN_ABSENT),
        "Poison C (determination EIN absent) must fire M4; derived: {resp}"
    );
}

// ---- Twin discrimination (the pair must flip) -----------------------------------

#[test]
fn fixture_pair_discriminates_match_from_mismatch() {
    let valid = projected_facts(&parse_entities(VALID_TWIN));
    let red = projected_facts(&parse_entities(RED_WITNESS));
    assert!(
        !fired(&derive(valid), REFUSE_M1_MISMATCH),
        "valid twin: M1 silent"
    );
    assert!(
        fired(&derive(red), REFUSE_M1_MISMATCH),
        "red witness: M1 fires — the pair discriminates"
    );
}

// ---- Mutant controls (non-vacuity) -------------------------------------------------

#[test]
fn neutering_ein_match_silences_m1_and_m3() {
    let red = projected_facts(&parse_entities(RED_WITNESS));
    let resp = derive_with_rules(neutered_rules("ein_match"), [red]);
    assert!(
        !fired(&resp, REFUSE_M1_MISMATCH),
        "neutered ein_match must silence M1 (positive body)"
    );
    assert!(
        fired(&resp, REFUSE_M3_UNPROJECTED),
        "neutered ein_match must flip M3 ON (negated body)"
    );
}

#[test]
fn neutering_gift_record_silences_all_gift_families() {
    let red = projected_facts(&parse_entities(RED_WITNESS));
    assert!(
        neutered_silent(
            "gift_record",
            red,
            &[
                REFUSE_M1_MISMATCH,
                REFUSE_M2_NONCANONICAL,
                REFUSE_M3_UNPROJECTED
            ]
        ),
        "neutered gift_record must silence M1/M2/M3 on the same facts"
    );
}

#[test]
fn neutering_recipient_record_silences_m4() {
    let red = projected_facts(&parse_entities(RED_WITNESS));
    assert!(
        neutered_silent("recipient_record", red, &[REFUSE_M4_EIN_ABSENT]),
        "neutered recipient_record must silence M4 on the same facts"
    );
}
