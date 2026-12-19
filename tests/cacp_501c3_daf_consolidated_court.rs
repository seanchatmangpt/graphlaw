//! Consolidated court: CACP non-501(c)(3), 501(c)(3) EIN match, DAF sponsorship,
//! and beneficiary model courts (merged from 8 standalone court files).
//!
//! Modules:
//! - `ein_match`              (from cacp_501c3_ein_match_datalog_court.rs)
//! - `non_501c3_e591`         (from cacp_non_501c3_recipient_e591_datalog_court.rs)
//! - `non_501c3_fixture_pair` (from cacp_non_501c3_recipient_e591_fixture_pair_datalog_court.rs)
//! - `non_501c3_probe`        (from cacp_non_501c3_recipient_e591_probe_court.rs)
//! - `beneficiary_e130`       (from cacp_beneficiary_model_e130_datalog_rule_court.rs)
//! - `beneficiary_mu_mem`     (from cacp_beneficiary_model_mu_mem_constant_source_court.rs)
//! - `daf_e130`               (from cacp_daf_sponsorship_e130_datalog_rule_court.rs)
//! - `daf_mu_mem`             (from cacp_daf_sponsorship_mu_mem_constant_source_court.rs)

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn neuter_rules(rules: Vec<Value>, predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&rules).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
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

fn fired_on(resp: &Value, refuse: &str, subject: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[0].as_str() == Some(subject) && f[1].as_str() == Some(refuse))
}

fn date_fact(fixture: &str, pred: &str) -> String {
    let marker = format!("cacp:{pred} \"");
    let start = fixture
        .find(&marker)
        .unwrap_or_else(|| panic!("projection source carries no cacp:{pred} fact"));
    let after = &fixture[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
    let d = &after[..end];
    assert!(
        d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
        "cacp:{pred} literal \"{d}\" is not an ISO YYYY-MM-DD date — malformed projection source"
    );
    d.to_string()
}

fn created_fact(fixture: &str) -> String {
    let marker = "dcterms:created \"";
    let start = fixture
        .find(marker)
        .unwrap_or_else(|| panic!("projection source carries no dcterms:created fact"));
    let after = &fixture[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated dcterms:created literal"));
    let d = &after[..end];
    assert!(
        d.len() == 10 && d.as_bytes()[4] == b'-' && d.as_bytes()[7] == b'-',
        "dcterms:created literal \"{d}\" is not an ISO YYYY-MM-DD date"
    );
    d.to_string()
}

fn projected_year_bounds(fixture: &str) -> (String, String) {
    (
        date_fact(fixture, "hasTaxYearStart"),
        date_fact(fixture, "hasTaxYearEnd"),
    )
}

fn instant_in_year(created: &str, start: &str, end: &str) -> bool {
    created >= start && created <= end
}

fn assert_stratified(rules: Vec<Value>, refuses: &[&str]) {
    let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in refuses {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

mod ein_match {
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

    use super::*;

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

    fn derive(facts: Vec<Value>) -> Value {
        derive_with_rules(ein_match_rules(), [facts])
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(ein_match_rules(), predicate)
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
        let self_text = include_str!("cacp_501c3_daf_consolidated_court.rs");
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
}

mod non_501c3_e591 {
    //! Court: CACP non-501(c)(3)-recipient datalog family — the Vertical-2
    //! non-custodial gate, datalog-rule aspect (lane D4I-RAIL1-2, DoD -4),
    //! sibling to the double-broker family
    //! (tests/cacp_double_broker_detection_datalog_court.rs, 0xE14A) under the
    //! same cacp admission idiom.
    //!
    //! Family code 0xE591 NON_501C3_RECIPIENT — a RATIFIED registry row
    //! (~/sjira/rules/graphlaw/refusal_registry.toml lines 583-588: owner sjira,
    //! status "active", spec "P28-SIL v3.0", band 0xE591-0xE597 Sovereign
    //! Stewardship CPA Verifier Refusals; ruling "operator ruling D-i ratified
    //! 2026-12-13"). Unlike the sibling's PROPOSED 0xE14A, this band is active —
    //! no PROPOSED disclosure is required and none is made. This lane authored
    //! NEW files only; the registry (co-tenant owned) was NOT edited.
    //!
    //! Family text (dispatch naming):
    //!
    //!   Family R1 (0xE591): refuse_cacp_0xE591_non_501c3_recipient(D) :-
    //!     disbursement(D), recipient(D, R),
    //!     not recognized_501c3(R, "yes").
    //!   Family R2 (0xE591): refuse_cacp_0xE591_unrecognized_recipient(R) :-
    //!     recipient_claim(R),
    //!     not irs_determination(R, "yes").
    //!
    //! Vertical-2 non-custodial semantics: the stewardship program NEVER holds
    //! funds — every disbursement must bind to a recipient whose 501(c)(3)
    //! recognition is an EDB fact (asserted, not derived). R1 carries the gate:
    //! a disbursement whose recipient lacks the EDB recognition fact fires the
    //! refusal. R2 carries the closure law at the recipient-claim layer: a
    //! recipient claim with no IRS determination fact behind it fires, so the
    //! recognition set cannot be quietly gapped. Both families stratify above
    //! stratum 0 (negation over EDB-only predicates).
    //!
    //! Pinned APIs (same seam as the sibling courts):
    //! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
    //!   `"datalog_evidence"` -> `op_datalog_evidence`
    //!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
    //!   `op_datalog_strata` (same module), the stratification check.
    //!
    //! Transcription referents (fail-honest): the rule text above is the
    //! transcription source; this lane authored no fixture .ttl in /Users/sac/
    //! sjira (owned surface is graphlaw tests/ only). The fire-iff + clean +
    //! neutered-predicate mutant controls carry the non-vacuity burden.
    //! Documented rewrites (same house rules as the sibling courts, forced by
    //! the strictly 3-ary `[s,p,o]` atom form):
    //! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
    //! - negation-as-failure atoms target EDB-only predicates
    //!   (`recognized_501c3`, `irs_determination`, `recipient_of` have no
    //!   defining clauses) — the genesis/cacp stratification idiom.
    //! - recipient-set membership is tested by NAF over the EDB recognition
    //!   enumeration, not by a derived predicate.

    use super::*;

    // ---- Refuse head constants (dispatch naming) ---------------------------------

    const REFUSE_0xE591_DISBURSEMENT: &str = "refuse_cacp_0xE591_non_501c3_recipient";
    const REFUSE_0xE591_RECIPIENT: &str = "refuse_cacp_0xE591_unrecognized_recipient";

    /// The non-501(c)(3)-recipient program (dispatch text, family order).
    /// Negated atoms target EDB-only predicates, so stratification is lawful.
    fn non_501c3_rules() -> Vec<Value> {
        vec![
            // Family R1 (0xE591): refuse_cacp_0xE591_non_501c3_recipient(D) :-
            //   disbursement(D), recipient(D, R),
            //   not recognized_501c3(R, "yes").
            rule(
                pos("?d", REFUSE_0xE591_DISBURSEMENT, "\"fired\""),
                vec![
                    pos("?d", "disbursement", "\"yes\""),
                    pos("?d", "recipient", "?r"),
                    neg("?r", "recognized_501c3", "\"yes\""),
                ],
            ),
            // Family R2 (0xE591): refuse_cacp_0xE591_unrecognized_recipient(R) :-
            //   recipient_claim(R), not irs_determination(R, "yes").
            rule(
                pos("?r", REFUSE_0xE591_RECIPIENT, "\"fired\""),
                vec![
                    pos("?r", "recipient_claim", "\"yes\""),
                    neg("?r", "irs_determination", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(non_501c3_rules(), predicate)
    }

    /// EDB-only marker facts so the negated predicates are enumerated, not
    /// derived (mirrors edb_marker_facts() in the sibling double-broker court).
    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("recognized_501c3", "is", "edb-only"),
            pos("irs_determination", "is", "edb-only"),
        ]
    }

    // ---- Stratification -----------------------------------------------------------

    #[test]
    fn strata_check_succeeds_over_the_non_501c3_program() {
        assert_stratified(
            non_501c3_rules(),
            &[REFUSE_0xE591_DISBURSEMENT, REFUSE_0xE591_RECIPIENT],
        );
    }

    // ---- Evaluation seam ------------------------------------------------------------

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(non_501c3_rules(), facts)
    }

    /// With a body predicate neutered, the SAME injected facts must NOT fire —
    /// proving each family's fire is carried by the transcribed body, not by
    /// vacuous negation-as-failure.
    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_0xE591_DISBURSEMENT) && !fired(&resp, REFUSE_0xE591_RECIPIENT)
    }

    // ---- Family R1: 0xE591 disbursement gate -----------------------------------------

    /// Facts for the FIRED case: disbursement d1 to recipient org:x which carries
    /// NO recognized_501c3 EDB fact.
    fn fired_disbursement_facts() -> Vec<Value> {
        vec![
            pos("d1", "disbursement", "\"yes\""),
            pos("d1", "recipient", "\"org:x\""),
        ]
    }

    #[test]
    fn r1_fires_iff_a_disbursement_binds_an_unrecognized_recipient() {
        // Fired case: d1 -> org:x, no recognition fact -> NAF fires.
        let fired_case = derive([edb_marker_facts(), fired_disbursement_facts()]);
        assert!(
            fired(&fired_case, REFUSE_0xE591_DISBURSEMENT),
            "a disbursement to a recipient with no recognized_501c3 fact must fire R1; derived: {}",
            fired_case
        );

        // Clean: the recipient carries the EDB recognition fact -> R1 must NOT
        // fire (the gate is per-recipient, not a universal disbursement ban).
        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "disbursement", "\"yes\""),
                pos("d1", "recipient", "\"org:x\""),
                pos("\"org:x\"", "recognized_501c3", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE591_DISBURSEMENT),
            "a disbursement to a recognized 501(c)(3) recipient must NOT fire R1"
        );

        // JOIN leg: recognition is bound PER RECIPIENT — a recognized org:y does
        // not launder an unrecognized org:x (no shared-variable join across
        // recipients).
        let wrong_recipient = derive([
            edb_marker_facts(),
            vec![
                pos("d1", "disbursement", "\"yes\""),
                pos("d1", "recipient", "\"org:x\""),
                pos("\"org:y\"", "recognized_501c3", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&wrong_recipient, REFUSE_0xE591_DISBURSEMENT),
            "d1 -> org:x with only org:y recognized must still fire R1"
        );

        // Non-disbursement payloads never fire (the enum gate is the join's
        // first leg, not a universal ban).
        let non_disbursement = derive([
            edb_marker_facts(),
            vec![
                pos("\"org:x\"", "recognized_501c3", "\"yes\""),
                pos("g1", "grant_intent", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&non_disbursement, REFUSE_0xE591_DISBURSEMENT)
                && !fired(&non_disbursement, REFUSE_0xE591_RECIPIENT),
            "non-disbursement payloads must NOT fire R1 or R2"
        );

        // Mutant control: neutered `recipient` must silence R1 even with the
        // refusing facts present (the negation is NOT vacuous).
        assert!(
            neutered_silent(
                "recipient",
                vec![edb_marker_facts(), fired_disbursement_facts()]
            ),
            "neutered recipient predicate must silence R1"
        );
    }

    // ---- Family R2: 0xE591 recipient-claim closure ------------------------------------

    #[test]
    fn r2_fires_iff_a_recipient_claim_has_no_irs_determination() {
        // Fired: a recipient claim with no irs_determination fact anywhere ->
        // NAF over the EDB-only enumeration fires.
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("\"org:z\"", "recipient_claim", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE591_RECIPIENT),
            "a recipient claim with no IRS determination fact must fire R2; derived: {}",
            fired_case
        );

        // Clean: the claim carries its IRS determination -> R2 must NOT fire.
        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("\"org:z\"", "recipient_claim", "\"yes\""),
                pos("\"org:z\"", "irs_determination", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE591_RECIPIENT),
            "a recipient claim backed by an IRS determination must NOT fire R2"
        );

        // Per-claim closure: org:w's determination does not cover org:z.
        let other_claim = derive([
            edb_marker_facts(),
            vec![
                pos("\"org:z\"", "recipient_claim", "\"yes\""),
                pos("\"org:w\"", "irs_determination", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&other_claim, REFUSE_0xE591_RECIPIENT),
            "another recipient's IRS determination must NOT satisfy org:z's closure"
        );

        // Mutant control: neutered `irs_determination` makes the negation
        // vacuously true everywhere — so neutering must be expressed at the
        // OTHER body predicate to prove R2's fire is carried by the join. Here:
        // neutered `recipient_claim` must silence R2 on the same facts.
        assert!(
            neutered_silent(
                "recipient_claim",
                vec![
                    edb_marker_facts(),
                    vec![pos("\"org:z\"", "recipient_claim", "\"yes\"")]
                ]
            ),
            "neutered recipient_claim must silence R2"
        );
    }
}

mod non_501c3_fixture_pair {
    //! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE591
    //! NON_501C3_RECIPIENT (P28-SIL v3.0; rules/graphlaw/refusal_registry.toml
    //! row 0xE591, owner sjira, status active — a RATIFIED row, unlike the
    //! PROPOSED 0xE13x cacp_binding band used by the sibling courts).
    //! Lane D4I-RAIL1-4, DoD -4, aspect fixture-pair; all files in this lane are
    //! NEW disjoint files (fixtures dir + this court); no co-tenant file was
    //! edited.
    //!
    //! Sibling surface (same cacp admission idiom): the fixture-pair aspect in
    //! ~/sjira rules/cacp/*_red_witness.ttl / *_valid.ttl pairs feeding datalog
    //! fixture courts; here the pair lives graphlaw-side under
    //! tests/fixtures/cacp_e591_non_501c3/ because rules/cacp/ is co-tenant
    //! property this lane must not touch.
    //!
    //! Family (0xE591 NON_501C3_RECIPIENT): a disbursement Activity whose
    //! recipient does not carry an admitted 501(c)(3) acknowledgment receipt in
    //! the reserved band urn:oid:1.3.6.1.4.1.99999.7.* is refused.
    //!
    //!   Family D1 (0xE591): refuse_cacp_0xE591_non_501c3_recipient(A) :-
    //!     disbursement(A), disburses_to(A, R), not recipient_501c3_admitted(R).
    //!   Family D2 (0xE591): refuse_cacp_0xE591_ack_out_of_band(A) :-
    //!     disbursement(A), disburses_to(A, R), ack_derivation(R, K),
    //!     not ack_in_band(K).
    //!
    //! D1 is negation-as-failure over the EDB-only recipient_501c3_admitted; D2
    //! separates the poison shape where an ack derivation exists but lands out of
    //! band — the red witness's exact shape — so the pair distinguishes "no ack
    //! at all" from "ack out of band".
    //!
    //! Pinned APIs (same seam as tests/cacp_datalog_court.rs,
    //! tests/genesis_datalog_court.rs,
    //! tests/cacp_subcontract_before_dispatch_e138_datalog_court.rs):
    //! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
    //!   `"datalog_evidence"` -> `op_datalog_evidence`
    //!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
    //!   `op_datalog_strata`, the stratification check.
    //!
    //! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
    //! the 0xE591 family (checked 2026-12-14); the rule text above is the
    //! transcription source, and the fixture pair under
    //! tests/fixtures/cacp_e591_non_501c3/ is the authored-surface referent this
    //! court loads via include_str! with a drift guard. The fire-iff +
    //! neutered-predicate mutant controls carry the non-vacuity burden.
    //! Documented rewrites (semantics-preserving, forced by the strictly 3-ary
    //! `[s,p,o]` atom form, genesis idiom):
    //! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
    //! - negation-as-failure over EDB-only predicates (no defining clauses).
    //! - band membership is folded into the fact vocabulary: `ack_in_band(K)`
    //!   facts are injected ONLY for band-7 ack IRIs (guarded by the red-witness
    //!   control, which never injects it for the band-9 ack).

    use super::*;

    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_e591_non_501c3/cacp_non_501c3_recipient_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("fixtures/cacp_e591_non_501c3/cacp_non_501c3_recipient_red_witness.ttl");

    // ---- Refuse head constants -----------------------------------------------------

    const REFUSE_0xE591_NO_ACK: &str = "refuse_cacp_0xE591_non_501c3_recipient";
    const REFUSE_0xE591_OUT_OF_BAND: &str = "refuse_cacp_0xE591_ack_out_of_band";

    // Fixture constants (mirror the fixture pair's IRIs).
    const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-1\"";
    const VALID_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.1-recipient-1\"";
    const VALID_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.1-ack-1\"";
    const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-2\"";
    const RED_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.2-recipient-2\"";
    const RED_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.9.9-ack-9\"";

    // ---- Drift guard: the fixture pair must stay the authored referent -------------

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        // The valid fixture names its activity, recipient, and in-band ack.
        for token in [
            "99999.2.15-activity-1",
            "99999.5.1-recipient-1",
            "99999.7.1-ack-1",
            "irc_170f8_501c3_ack",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        // The red witness names the out-of-band (band 9) ack poison and is
        // labeled as the red witness of the pair.
        for token in [
            "99999.2.15-activity-2",
            "99999.5.2-recipient-2",
            "99999.9.9-ack-9",
            "Red witness",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        // Pair invariant: the two witnesses name DIFFERENT activities and
        // DIFFERENT acks — a pair collapsed to one witness is not a pair.
        assert_ne!(VALID_ACT, RED_ACT);
        assert_ne!(VALID_ACK, RED_ACK);
    }

    /// The 0xE591 program (dispatch naming, family order). Negated atoms target
    /// EDB-only predicates, so stratification is lawful.
    fn non_501c3_e591_rules() -> Vec<Value> {
        let a = "?a";
        let r = "?r";
        let k = "?k";
        vec![
            // Family D1 (0xE591): refuse_cacp_0xE591_non_501c3_recipient(A) :-
            //   disbursement(A), disburses_to(A, R), not recipient_501c3_admitted(R).
            rule(
                pos(a, REFUSE_0xE591_NO_ACK, "\"fired\""),
                vec![
                    pos(a, "disbursement", "\"yes\""),
                    pos(a, "disburses_to", r),
                    neg(r, "recipient_501c3_admitted", "\"yes\""),
                ],
            ),
            // Family D2 (0xE591): refuse_cacp_0xE591_ack_out_of_band(A) :-
            //   disbursement(A), disburses_to(A, R), ack_derivation(R, K),
            //   not ack_in_band(K).
            rule(
                pos(a, REFUSE_0xE591_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(a, "disbursement", "\"yes\""),
                    pos(a, "disburses_to", r),
                    pos(r, "ack_derivation", k),
                    neg(k, "ack_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(non_501c3_e591_rules(), predicate)
    }

    /// EDB-only marker facts so the negated predicates are enumerated, not
    /// derived (mirrors edb_marker_facts() in the sibling courts).
    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("recipient_501c3_admitted", "is", "edb-only"),
            pos("ack_in_band", "is", "edb-only"),
        ]
    }

    // ---- Stratification -------------------------------------------------------------

    #[test]
    fn strata_check_succeeds_over_the_e591_program() {
        assert_stratified(
            non_501c3_e591_rules(),
            &[REFUSE_0xE591_NO_ACK, REFUSE_0xE591_OUT_OF_BAND],
        );
    }

    // ---- Evaluation seam ---------------------------------------------------------------

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(non_501c3_e591_rules(), facts)
    }

    /// With a body predicate neutered, the SAME injected facts must NOT fire —
    /// proving each family's fire is carried by the transcribed body, not by
    /// vacuous negation-as-failure.
    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_0xE591_NO_ACK) && !fired(&resp, REFUSE_0xE591_OUT_OF_BAND)
    }

    // ---- Family D1: no admitted 501c3 ack at all -----------------------------------------

    #[test]
    fn d1_fires_iff_recipient_has_no_admitted_501c3_ack() {
        // Fired: a disbursement whose recipient carries no admitted-ack fact ->
        // NAF over recipient_501c3_admitted fires.
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos(VALID_ACT, "disbursement", "\"yes\""),
                pos(VALID_ACT, "disburses_to", VALID_RCP),
                // no recipient_501c3_admitted(VALID_RCP) fact -> D1 fires
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE591_NO_ACK),
            "recipient without an admitted 501c3 ack must fire D1; derived: {}",
            fired_case
        );

        // Clean: the admitted-ack fact exists -> D1 must NOT fire.
        let clean = derive([
            edb_marker_facts(),
            vec![
                pos(VALID_ACT, "disbursement", "\"yes\""),
                pos(VALID_ACT, "disburses_to", VALID_RCP),
                pos(VALID_RCP, "recipient_501c3_admitted", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE591_NO_ACK),
            "admitted recipient must NOT fire D1"
        );

        // Mutant control: neutered body predicate must silence D1.
        assert!(
            neutered_silent(
                "disbursement",
                vec![vec![
                    pos(VALID_ACT, "disbursement", "\"yes\""),
                    pos(VALID_ACT, "disburses_to", VALID_RCP),
                ]],
            ),
            "neutered disbursement must silence D1"
        );
    }

    // ---- Family D2: ack derivation exists but out of band ---------------------------------

    #[test]
    fn d2_fires_iff_ack_is_outside_band_7() {
        // Fired: the red witness shape — ack derivation exists, ack is band 9,
        // the band EDB enumerates only band-7 acks, so `not ack_in_band` fires.
        // NOTE: `ack_in_band` facts are injected ONLY for band-7 ack IRIs (the
        // band fold); the band-9 ack never carries one.
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
                // no ack_in_band(RED_ACK) — band-9 ack, band fold withholds it
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE591_OUT_OF_BAND),
            "out-of-band ack must fire D2; derived: {}",
            fired_case
        );

        // Clean: an in-band (band 7) ack derivation -> D2 must NOT fire.
        let clean = derive([
            edb_marker_facts(),
            vec![
                pos(VALID_ACT, "disbursement", "\"yes\""),
                pos(VALID_ACT, "disburses_to", VALID_RCP),
                pos(VALID_RCP, "ack_derivation", VALID_ACK),
                pos(VALID_ACK, "ack_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_0xE591_OUT_OF_BAND),
            "in-band ack must NOT fire D2"
        );

        // Mutant controls: neutering `ack_derivation` silences D2 (targeted head
        // only; D1 may fire because recipient_501c3_admitted is absent). Neutering
        // the negated predicate `ack_in_band` on the clean case flips D2 ON.
        let neutered_ack_deriv = derive_with_rules(
            neutered_rules("ack_derivation"),
            vec![vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
            ]],
        );
        assert!(
            !fired(&neutered_ack_deriv, REFUSE_0xE591_OUT_OF_BAND),
            "neutered ack_derivation must silence D2: {neutered_ack_deriv}"
        );
        let flipped_d2 = derive_with_rules(
            neutered_rules("ack_in_band"),
            [
                edb_marker_facts(),
                vec![
                    pos(VALID_ACT, "disbursement", "\"yes\""),
                    pos(VALID_ACT, "disburses_to", VALID_RCP),
                    pos(VALID_RCP, "ack_derivation", VALID_ACK),
                    pos(VALID_ACK, "ack_in_band", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&flipped_d2, REFUSE_0xE591_OUT_OF_BAND),
            "neutered ack_in_band on clean case must flip D2 ON: {flipped_d2}"
        );
    }

    // ---- Cross-family: fixture-pair poisons -------------------------------------------------

    #[test]
    fn fixture_pair_poisons_map_to_the_e591_families() {
        // Valid fixture (band-7 ack admitted): neither family fires.
        let lawful = derive([
            edb_marker_facts(),
            vec![
                pos(VALID_ACT, "disbursement", "\"yes\""),
                pos(VALID_ACT, "disburses_to", VALID_RCP),
                pos(VALID_RCP, "recipient_501c3_admitted", "\"yes\""),
                pos(VALID_RCP, "ack_derivation", VALID_ACK),
                pos(VALID_ACK, "ack_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&lawful, REFUSE_0xE591_NO_ACK) && !fired(&lawful, REFUSE_0xE591_OUT_OF_BAND),
            "valid fixture must fire neither family"
        );

        // Red witness (band-9 ack): both families fire — D2 (derivation out of
        // band) and D1 (no recipient_501c3_admitted fact exists for the band-9
        // recipient; the band fold never injects one).
        let red = derive([
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "disbursement", "\"yes\""),
                pos(RED_ACT, "disburses_to", RED_RCP),
                pos(RED_RCP, "ack_derivation", RED_ACK),
            ],
        ]);
        assert!(
            fired(&red, REFUSE_0xE591_OUT_OF_BAND),
            "red witness must fire D2"
        );
        assert!(
            fired(&red, REFUSE_0xE591_NO_ACK),
            "red witness must also fire D1 (no admitted fact for the band-9 recipient)"
        );
    }
}

mod non_501c3_probe {
    //! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE591
    //! NON_501C3_RECIPIENT (P28-SIL v3.0; rules/graphlaw/refusal_registry.toml
    //! row 0xE591, owner sjira, status "active", spec "P28-SIL v3.0" — a
    //! RATIFIED row; no PROPOSED disclosure needed). Lane D4I-RAIL1-6, DoD -4,
    //! aspect "probe". NEW disjoint file; no co-tenant file was edited.
    //!
    //! Sibling surface: tests/cacp_non_501c3_recipient_e591_datalog_court.rs
    //! (datalog-rule aspect, D4I-RAIL1-2) and
    //! tests/cacp_non_501c3_recipient_e591_fixture_pair_datalog_court.rs
    //! (fixture-pair aspect, D4I-RAIL1-4). This court is the third disjoint
    //! aspect: it PROBES the real co-tenant authored surface —
    //! ~/sjira/rules/cacp/cacp_non_501c3_recipient.shacl.ttl + its VALID twin —
    //! through the crate's real ABI seams (parse + shacl + datalog_evidence),
    //! same `"shacl"` op seam pinned by tests/cacp_rw_court.rs /
    //! tests/genesis_shacl_court.rs.
    //!
    //! Probe law (fail-honest, disclosed here):
    //! 1. The co-tenant shape and its VALID twin are include_str!'d DIRECTLY
    //!    from ~/sjira (read-only cross-repo reference; the path resolves
    //!    ../.. from tests/). A drift guard pins the band IRI, the digest
    //!    constants, and the refusal code, so shape edits flip this court.
    //! 2. The co-tenant RED WITNESS
    //!    (~/sjira/rules/cacp/fixtures/cacp_non_501c3_recipient_red_witness.ttl)
    //!    is COMMENTS-ONLY on disk as of 2026-12-14 (pre-existing co-tenant
    //!    gap, NOT edited by this lane). The poison legs are therefore carried
    //!    INLINE below, transcribed from the red witness's own header (Poisons
    //!    A/B/D; Poison C is the structural presence sense the shape header
    //!    explicitly delegates to the structural evaluator — probed here via
    //!    the datalog NAF seam, same idiom as the sibling courts).
    //! 3. Mutant controls: neutering the shape's N3-02 / N3-04 patterns must
    //!    ADMIT the corresponding poison — a probe that cannot flip is FAIL.
    //!
    //! Documented rewrites: inline poison payloads use the valid twin's lawful
    //! digests as base so each poison isolates its targeted shape; datalog
    //! atoms are the strictly 3-ary [s,p,o] genesis form (unary p(X) ->
    //! [X, p, "yes"]), negation-as-failure over EDB-only predicates.

    use super::*;

    // ---- Authored surface (co-tenant, read-only include_str!) --------------------

    const SHAPES: &str = include_str!("../../sjira/rules/cacp/cacp_non_501c3_recipient.shacl.ttl");
    const VALID_TWIN: &str =
        include_str!("../../sjira/rules/cacp/fixtures/cacp_non_501c3_recipient_valid.ttl");

    const GIFT_DIGEST: &str =
        "PhH9W2hlfDCwgPn1q1JsNheg4A4XofW1WSYcVpoVQVCGhGwHz7b6nDX0XLBxHGszUNhSTzRu7KUMDboPvhKYiw";
    const RECIPIENT_DIGEST: &str =
        "2SQ0ZorY6PdZeUiAoTImMhsh8ZhE3js7lwxcgP2rMnE2t9qupccDa9ZbfvkTwBlhjI7kIJk3aMjg7hIu17dGwA";

    const PREFIXES: &str = "@prefix prov: <http://www.w3.org/ns/prov#> .\n\
    @prefix dcterms: <http://purl.org/dc/terms/> .\n\
    @prefix earl: <http://www.w3.org/ns/earl#> .\n";

    // ---- Helpers ------------------------------------------------------------------

    fn shacl_call(data_text: &str, shapes_text: &str) -> Value {
        call_json(&json!({
            "op": "shacl",
            "data": {"text": data_text, "dialect": "turtle"},
            "shapes": shapes_text,
        }))
    }

    fn violations(resp: &Value) -> Vec<String> {
        resp["results"]
            .as_array()
            .expect("results array")
            .iter()
            .map(|r| serde_json::to_string(r).expect("result serializes"))
            .collect()
    }

    fn assert_conforms(resp: &Value, label: &str) {
        assert_eq!(
            resp["ok"],
            Value::Bool(true),
            "{label}: shacl op must run, not refuse: {resp}"
        );
        assert_eq!(
            resp["conforms"],
            Value::Bool(true),
            "{label}: MUST conform; violations: {:?}",
            violations(resp)
        );
    }

    fn assert_violates_with(resp: &Value, label: &str, needle: &str) {
        assert_eq!(
            resp["ok"],
            Value::Bool(true),
            "{label}: shacl op must run, not refuse: {resp}"
        );
        assert_eq!(
            resp["conforms"],
            Value::Bool(false),
            "{label}: MUST fail closed; got conforming output: {resp}"
        );
        let vs = violations(resp);
        assert!(
            !vs.is_empty(),
            "{label}: at least one violation must be reported"
        );
        let rendered = vs.join("\n");
        assert!(
            rendered.contains("0xE591"),
            "{label}: violations must carry the refusal code 0xE591; got: {rendered}"
        );
        assert!(
            rendered.contains(needle),
            "{label}: violations must mention {needle}; got: {rendered}"
        );
    }

    /// Neuter one pattern in the shape text (mutant control).
    fn neutered_shape(from: &str, to: &str) -> String {
        SHAPES
            .replace(from, to)
            .replace("0xE591", "0xE591_NEUTERED")
    }

    // ---- Drift guard ---------------------------------------------------------------

    #[test]
    fn authored_surface_is_the_referent() {
        for token in [
            "urn:oid:1.3.6.1.4.1.99999.42.1",
            "urn:oid:1.3.6.1.4.1.99999.42.5",
            "0xE591",
            "verified_501c3_active",
            "did:web:tenant",
        ] {
            assert!(
                SHAPES.contains(token),
                "co-tenant shape must carry {token} — the surface moved; re-pin this probe"
            );
        }
        for token in [
            "99999.42.10",
            "99999.42.11",
            GIFT_DIGEST,
            RECIPIENT_DIGEST,
            "verified_501c3_active",
        ] {
            assert!(
                VALID_TWIN.contains(token),
                "valid twin must carry {token} — the fixture moved; re-pin this probe"
            );
        }
    }

    // ---- Probe 1: the real shape parses through the real ABI ------------------------

    #[test]
    fn probe_shape_and_twin_parse_as_turtle() {
        for (label, text) in [("shape", SHAPES), ("valid twin", VALID_TWIN)] {
            let r = call_json(&json!({"op": "parse", "dialect": "turtle", "text": text}));
            assert_eq!(
                r["ok"],
                Value::Bool(true),
                "{label}: authored surface must parse through the real ABI: {r}"
            );
            let quads = r["quads"].as_u64().unwrap_or(0);
            assert!(quads >= 1, "{label}: parsed ok but 0 quads: {r}");
        }
    }

    // ---- Probe 2 (positive leg): the real twin conforms under the real shape --------

    #[test]
    fn probe_valid_twin_conforms_under_real_shape() {
        let r = shacl_call(VALID_TWIN, SHAPES);
        assert_conforms(&r, "valid twin / real shape");
        assert!(
            violations(&r).is_empty(),
            "conforming twin must report 0 violations: {:?}",
            violations(&r)
        );
    }

    // ---- Probe 3 (poison legs, inline transcriptions of the red witness) ------------

    /// Lawful base record pair; each poison swaps exactly one value.
    fn base_pair(gift_value: &str, gift_ref: &str, justification: &str) -> String {
        format!(
            "{PREFIXES}\n\
    <urn:oid:1.3.6.1.4.1.99999.42.10> a prov:Entity ;\n\
        dcterms:type \"gift-record\" ;\n\
        prov:wasAttributedTo <did:web:tenant.sjira.cacp> ;\n\
        prov:value \"ni:///sha-512;{gift_value}\" ;\n\
        dcterms:references <{gift_ref}> .\n\n\
    <urn:oid:1.3.6.1.4.1.99999.42.11> a prov:Entity ;\n\
        dcterms:type \"recipient-record\" ;\n\
        prov:wasAttributedTo <did:web:tenant.sjira.cacp> ;\n\
        prov:value \"ni:///sha-512;{RECIPIENT_DIGEST}\" ;\n\
        earl:result_justification \"{justification}\" .\n"
        )
    }

    #[test]
    fn poison_a_plaintext_state_material_is_refused() {
        let payload = base_pair(
            GIFT_DIGEST,
            "urn:oid:1.3.6.1.4.1.99999.42.11",
            "verified_501c3_active",
        )
        .replace(
            &format!("ni:///sha-512;{GIFT_DIGEST}"),
            "plaintext-gift-state-material-not-a-digest",
        );
        let r = shacl_call(&payload, SHAPES);
        assert_violates_with(&r, "Poison A", "prov:value");

        // Mutant control: neutering the N3-02 pattern must ADMIT Poison A —
        // the probe flips, so the refusal is carried by the shape, not vacuous.
        let neutered = neutered_shape("^ni:///sha-512;[A-Za-z0-9_-]{86}$", ".*");
        let rn = shacl_call(&payload, &neutered);
        assert_conforms(&rn, "Poison A / neutered N3-02 shape");
    }

    #[test]
    fn poison_b_revoked_501c3_is_refused() {
        let payload = base_pair(
            GIFT_DIGEST,
            "urn:oid:1.3.6.1.4.1.99999.42.11",
            "irs_501c3_revoked",
        );
        let r = shacl_call(&payload, SHAPES);
        assert_violates_with(&r, "Poison B", "earl:result_justification");

        // Mutant control: neutering the N3-04 pattern must ADMIT Poison B.
        let neutered = neutered_shape("^verified_501c3_active$", ".*");
        let rn = shacl_call(&payload, &neutered);
        assert_conforms(&rn, "Poison B / neutered N3-04 shape");
    }

    #[test]
    fn poison_d_off_band_recipient_link_is_refused() {
        let payload = base_pair(
            GIFT_DIGEST,
            "urn:oid:1.3.6.1.4.1.99999.9.9",
            "verified_501c3_active",
        );
        let r = shacl_call(&payload, SHAPES);
        assert_violates_with(&r, "Poison D", "dcterms:references");
    }

    // ---- Probe 4: Poison C (presence sense) via the datalog NAF seam ----------------
    // The shape header explicitly delegates the presence sense (a recipient-record
    // MUST carry the attestation) to the structural evaluator — sh:targetSubjectsOf
    // cannot express it in pyshacl. Probe it here through datalog_evidence, same
    // idiom as the sibling datalog courts.

    const REFUSE_0xE591_UNATTESTED: &str = "refuse_cacp_0xE591_unattested_recipient";

    fn presence_rules() -> Vec<Value> {
        vec![json!({
            "head": pos("?r", REFUSE_0xE591_UNATTESTED, "\"fired\""),
            "body": vec![
                pos("?r", "recipient_record", "\"yes\""),
                neg("?r", "attested_501c3", "\"yes\""),
            ],
        })]
    }

    fn derive(facts: Vec<Value>) -> Value {
        let resp = call_json(&json!({
            "op": "datalog_evidence",
            "rules": presence_rules(),
            "facts": facts,
            "completeness": "complete",
        }));
        assert_eq!(
            resp["ok"],
            Value::Bool(true),
            "datalog_evidence must evaluate, not refuse: {resp}"
        );
        resp
    }

    fn fired_unattested(resp: &Value) -> bool {
        fired(resp, REFUSE_0xE591_UNATTESTED)
    }

    #[test]
    fn poison_c_unattested_recipient_fires_the_presence_refusal() {
        // Poison C: a recipient_record with NO attested_501c3 fact -> NAF fires.
        let fired_case = derive(vec![
            pos("attested_501c3", "is", "edb-only"),
            pos("r1", "recipient_record", "\"yes\""),
        ]);
        assert!(
            fired_unattested(&fired_case),
            "unattested recipient must fire: {fired_case}"
        );

        // Clean: the attestation is an EDB fact -> must NOT fire.
        let clean = derive(vec![
            pos("attested_501c3", "is", "edb-only"),
            pos("r1", "recipient_record", "\"yes\""),
            pos("r1", "attested_501c3", "\"yes\""),
        ]);
        assert!(
            !fired_unattested(&clean),
            "attested recipient must NOT fire: {clean}"
        );

        // Stratification leg: the negation-carrying program must stratify.
        let s = call_json(&json!({"op": "datalog_strata", "rules": presence_rules()}));
        assert_eq!(
            s["ok"],
            Value::Bool(true),
            "stratification must succeed: {s}"
        );
        let max = s["max_stratum"].as_i64().unwrap_or(0);
        assert!(
            max >= 1,
            "negation-carrying program needs strata above 0: {s}"
        );

        // Mutant control: neutered body predicate must silence the refusal.
        let neutered_text = serde_json::to_string(&presence_rules()).expect("rules serialize");
        let neutered: Vec<Value> = serde_json::from_str(
            &neutered_text.replace("recipient_record", "recipient_record_NEUTERED"),
        )
        .expect("neutered rules deserialize");
        let rn = call_json(&json!({
            "op": "datalog_evidence",
            "rules": neutered,
            "facts": vec![
                pos("attested_501c3", "is", "edb-only"),
                pos("r1", "recipient_record", "\"yes\""),
            ],
            "completeness": "complete",
        }));
        assert_eq!(
            rn["ok"],
            Value::Bool(true),
            "neutered program must evaluate: {rn}"
        );
        assert!(
            !rn["facts"]
                .as_array()
                .expect("facts array")
                .iter()
                .any(|f| f[1].as_str() == Some(REFUSE_0xE591_UNATTESTED)),
            "neutered program must not fire the refusal: {rn}"
        );
    }
}

mod beneficiary_e130 {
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

    use super::*;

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

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(beneficiary_rules(), predicate)
    }

    fn derive_flat(rules: Vec<Value>, facts: Vec<Value>) -> Value {
        derive_with_rules(rules, [facts])
    }

    fn derive(facts: Vec<Value>) -> Value {
        derive_flat(beneficiary_rules(), facts)
    }

    /// Non-vacuity: with a marker neutered, the SAME injected facts must produce
    /// the flipped verdict — proving each family's silence/fire is carried by
    /// the fold marker, not by vacuous negation-as-failure.
    fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
        let resp = derive_flat(neutered_rules(predicate), facts);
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
        let no_body = derive_flat(neutered_rules("beneficiary_model_distribution"), facts2);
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
                        text.len() == 10
                            && text.as_bytes()[4] == b'-'
                            && text.as_bytes()[7] == b'-',
                        "{name}: {pred} instant \"{text}\" must be ISO YYYY-MM-DD"
                    );
                    i = start;
                }
            }
        }
    }
}

mod beneficiary_mu_mem {
    //! Court: Vertical-2 statutory gate — "beneficiary model", aspect
    //! "mu-mem-constant-source" (lane D4I-TAX14-6, DoD -4).
    //!
    //! Transcription template:
    //! tests/cacp_daf_sponsorship_mu_mem_constant_source_court.rs
    //! (lane D4I-TAX11-6 lineage, itself TAX5-6/TAX4-6/TAX2-6 lineage), same
    //! seam, same idiom, same mutant-control discipline. Fixture (authored by
    //! this lane): tests/cacp_beneficiary_model_mu_mem_constant_source.dl.
    //! Fixture pair READ via include_str! (read-only, authored by this lane):
    //! tests/fixtures/cacp_beneficiary_model/.
    //!
    //! Statute (vertical-2): IRC 26 U.S.C. 4966/4967 — a distribution from DAF
    //! assets must (i) fall within the taxable year (4967 tax-year leg) and (ii)
    //! identify the beneficiary on whose behalf the distribution is made (the
    //! beneficiary-model leg). No refusal_registry row is claimed: the registry
    //! at rules/graphlaw/refusal_registry.toml is co-tenant owned and was NOT
    //! edited by this lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is
    //! closed and this court deliberately does not mint a code inside or
    //! adjacent to it.
    //!
    //! Aspect under court: mu-mem-constant-source. Zero-trusted-disk law
    //! (RFC-L1BB-0000): the tax-year bounds are NOT hardcoded in any TOML/JSON
    //! manifest; they live only as a mu_mem projection source, projected at boot
    //! from the fixture's dcterms:created / cacp:hasTaxYearStart /
    //! cacp:hasTaxYearEnd instants. This court verifies BOTH:
    //!
    //! 1. the DATASHAPE of the refusal law over mu_mem-projected EDB facts
    //!    (families B1/B2/B3 below) — no arithmetic, no sleeps in the datalog
    //!    program itself;
    //!
    //! 2. the PROJECTION itself: `distribution_in_year(G)` and the beneficiary
    //!    identification leg are computed from the fixture text PARSED at test
    //!    runtime — the bounds are never court literals — and a date mutation
    //!    (shim) flips the projection agreement (a court that cannot flip is
    //!    FAIL).
    //!
    //! Court-local refusal families (predicates named for the gate; NO
    //! refusal_registry row is claimed):
    //!
    //!   Family B1: refuse_beneficiary_constant_source_unprojected(G) :-
    //!     tax_year_miss(G), not constant_source(G).
    //!   Family B2: refuse_beneficiary_constant_source_out_of_band(G) :-
    //!     constant_source(G), constant_source_iri(G, S),
    //!     not mu_mem_projection_source(S).
    //!   Family B3: refuse_beneficiary_identification_missing(G) :-
    //!     beneficiary_model_invoked(G), not has_beneficiary_id(G).
    //!
    //! All negations target EDB-only predicates (the genesis/cacp idiom), so
    //! the program stratifies above stratum 0.
    //!
    //! Transcription rewrites (strictly 3-ary [s,p,o] atom form):
    //! - unary p(X)      -> [X, p, "yes"]
    //! - binary p(X,Y)   -> [X, p, Y]
    //! - NAF not p(X)    -> negated atom over an EDB-only predicate.
    //!
    //! Pinned APIs (same seam as the sibling courts):
    //! - `graphlaw::abi::call_json` (src/abi.rs):
    //!   "datalog_evidence" -> op_datalog_evidence,
    //!   "datalog_strata"   -> op_datalog_strata.

    use super::*;

    // ---- Authored surfaces ----------------------------------------------------------

    /// Transcription referent (authored by this lane).
    const DL_FIXTURE: &str = include_str!("cacp_beneficiary_model_mu_mem_constant_source.dl");

    /// Fixture pair (read-only includes, authored by this lane).
    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_beneficiary_model/cacp_beneficiary_model_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("fixtures/cacp_beneficiary_model/cacp_beneficiary_model_red_witness.ttl");

    // ---- mu_mem projection band (quoted, not read from any manifest — these
    // ---- consts ARE the projection source per RFC-L1BB-0000) ------------------------

    // ---- Refuse head constants ------------------------------------------------------

    const REFUSE_UNPROJECTED: &str = "refuse_beneficiary_constant_source_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_beneficiary_constant_source_out_of_band";
    const REFUSE_BENEFICIARY_MISSING: &str = "refuse_beneficiary_identification_missing";

    // ---- Fixture-text projection (parsed at test runtime; ISO dates compare
    // ---- lexically — no date library, no float, no stored constant) ---------------

    fn distribution_in_year(created: &str, start: &str, end: &str) -> bool {
        instant_in_year(created, start, end)
    }

    /// The beneficiary-model leg: the distribution must carry
    /// `cacp:hasBeneficiaryIdentification` to account under the 4966/4967
    /// beneficiary sense.
    fn beneficiary_identified(fixture: &str) -> bool {
        fixture
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .any(|line| line.contains("cacp:hasBeneficiaryIdentification"))
    }

    /// The beneficiary-model constant-source program (family order).
    fn constant_source_rules() -> Vec<Value> {
        let g = "?g";
        let s = "?s";
        vec![
            // Family B1: refuse_beneficiary_constant_source_unprojected(G) :-
            //   tax_year_miss(G), not constant_source(G).
            rule(
                pos(g, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(g, "tax_year_miss", "\"yes\""),
                    neg(g, "constant_source", "\"yes\""),
                ],
            ),
            // Family B2: refuse_beneficiary_constant_source_out_of_band(G) :-
            //   constant_source(G), constant_source_iri(G, S),
            //   not mu_mem_projection_source(S).
            rule(
                pos(g, REFUSE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(g, "constant_source", "\"yes\""),
                    pos(g, "constant_source_iri", s),
                    neg(s, "mu_mem_projection_source", "\"yes\""),
                ],
            ),
            // Family B3: refuse_beneficiary_identification_missing(G) :-
            //   beneficiary_model_invoked(G), not has_beneficiary_id(G).
            rule(
                pos(g, REFUSE_BENEFICIARY_MISSING, "\"fired\""),
                vec![
                    pos(g, "beneficiary_model_invoked", "\"yes\""),
                    neg(g, "has_beneficiary_id", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(constant_source_rules(), predicate)
    }

    /// EDB-only marker facts so the negated predicates are enumerated, not
    /// derived (mirrors edb_marker_facts() in the sibling courts).
    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
            pos("has_beneficiary_id", "is", "edb-only"),
        ]
    }

    // ---- Stratification -----------------------------------------------------------

    #[test]
    fn strata_check_succeeds_over_the_beneficiary_constant_source_program() {
        assert_stratified(
            constant_source_rules(),
            &[
                REFUSE_UNPROJECTED,
                REFUSE_OUT_OF_BAND,
                REFUSE_BENEFICIARY_MISSING,
            ],
        );
    }

    // ---- Evaluation seam ------------------------------------------------------------

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(constant_source_rules(), facts)
    }

    /// With a body predicate neutered, the SAME injected facts must NOT fire —
    /// proving each family's fire is carried by the transcribed body, not by
    /// vacuous negation-as-failure.
    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_UNPROJECTED)
            && !fired(&resp, REFUSE_OUT_OF_BAND)
            && !fired(&resp, REFUSE_BENEFICIARY_MISSING)
    }

    // ---- 1. The tax-year bounds are mu_mem-projected from the fixture instants -----

    #[test]
    fn beneficiary_tax_year_is_projected_from_fixture_instants() {
        // Valid member: distribution 2026-04-21 lies within
        // [2026-01-01, 2026-12-31] -> in-year.
        let (v_start, v_end) = projected_year_bounds(VALID_FIXTURE);
        let v_created = created_fact(VALID_FIXTURE);
        assert_eq!(v_start, "2026-01-01", "projected start bound");
        assert_eq!(v_end, "2026-12-31", "projected end bound");
        assert!(
            distribution_in_year(&v_created, &v_start, &v_end),
            "valid fixture: distribution {v_created} within [{v_start}, {v_end}] -> in-year"
        );
        // And the valid member carries the beneficiary identification leg.
        assert!(
            beneficiary_identified(VALID_FIXTURE),
            "valid fixture must carry cacp:hasBeneficiaryIdentification"
        );

        // Red witness: distribution 2027-02-11 is AFTER the year end bound
        // 2026-12-31 while inside a start-only mutant's verdict -> boundary kill
        // shape.
        let (r_start, r_end) = projected_year_bounds(RED_WITNESS);
        let r_created = created_fact(RED_WITNESS);
        assert!(
            !distribution_in_year(&r_created, &r_start, &r_end),
            "red witness: distribution {r_created} > end bound {r_end} -> NOT in-year (boundary kill shape)"
        );
        // And the red witness misses the beneficiary identification leg.
        assert!(
            !beneficiary_identified(RED_WITNESS),
            "red witness must miss cacp:hasBeneficiaryIdentification"
        );
    }

    // ---- 2. Family B1: tax-year refusal without mu_mem provenance ------------------

    #[test]
    fn b1_fires_iff_tax_year_refusal_lacks_constant_provenance() {
        // Fired case: a tax-year-miss refusal whose window carries no
        // constant_source fact -> the bounds were hardcoded -> B1 fires.
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("g1", "tax_year_miss", "\"yes\""),
                // no constant_source("g1","yes") -> bounds were hardcoded
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "B1 must fire on an unprojected tax-year refusal: {fired_case}"
        );
        // The sibling families must stay silent (disjoint grounds).
        assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");
        assert!(
            !fired(&fired_case, REFUSE_BENEFICIARY_MISSING),
            "{fired_case}"
        );

        // Clean case: same tax-year-miss distribution, but the window's constants
        // came from the mu_mem projection -> no refusal.
        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("g2", "tax_year_miss", "\"yes\""),
                pos("g2", "constant_source", "\"yes\""),
                pos(
                    "g2",
                    "constant_source_iri",
                    &format!("\"{MU_MEM_SOURCE_BAND}\""),
                ),
                pos(
                    &format!("\"{MU_MEM_SOURCE_BAND}\""),
                    "mu_mem_projection_source",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "projected bounds must NOT fire B1: {clean}"
        );
        assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");
        assert!(!fired(&clean, REFUSE_BENEFICIARY_MISSING), "{clean}");

        // Mutant control: neutering tax_year_miss silences the family on the
        // SAME fired-case facts (non-vacuous negation-as-failure).
        assert!(
            neutered_silent(
                "tax_year_miss",
                vec![vec![pos("g1", "tax_year_miss", "\"yes\"")],]
            ),
            "neutering tax_year_miss must silence B1"
        );
    }

    // ---- 3. Family B2: claimed provenance outside the mu_mem band ------------------

    #[test]
    fn b2_fires_iff_claimed_source_iri_is_out_of_band() {
        // Fired case: constants claim mu_mem provenance but the source IRI is
        // outside the mu_mem projection band (an ad hoc on-disk manifest IRI).
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("h1", "constant_source", "\"yes\""),
                pos(
                    "h1",
                    "constant_source_iri",
                    "\"urn:oid:1.3.6.1.4.1.99999.9.manifest\"",
                ),
                // the out-of-band IRI carries no mu_mem_projection_source marker
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_BAND),
            "B2 must fire on an out-of-band constant source: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
        assert!(
            !fired(&fired_case, REFUSE_BENEFICIARY_MISSING),
            "{fired_case}"
        );

        // Clean case: the source IRI IS the mu_mem projection band -> silent.
        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("h2", "constant_source", "\"yes\""),
                pos("h2", "constant_source_iri", "\"urn:oid:1.3.6.1.2.mu_mem\""),
                pos(
                    "\"urn:oid:1.3.6.1.2.mu_mem\"",
                    "mu_mem_projection_source",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_OUT_OF_BAND),
            "in-band source must NOT fire B2: {clean}"
        );
        assert!(!fired(&clean, REFUSE_UNPROJECTED), "{clean}");
        assert!(!fired(&clean, REFUSE_BENEFICIARY_MISSING), "{clean}");

        // Mutant control for the join body (see the sibling court for the
        // negated-leg rationale): neutering constant_source_iri removes the join
        // and must silence B2.
        assert!(
            neutered_silent(
                "constant_source_iri",
                vec![vec![pos("h1", "constant_source", "\"yes\"")],]
            ),
            "neutering constant_source_iri must silence B2 (join body removed)"
        );
    }

    // ---- 4. Family B3: the beneficiary identification leg ---------------------------

    #[test]
    fn b3_fires_iff_beneficiary_model_invoked_without_beneficiary_identification() {
        // Fired case: a beneficiary-model account invoking the 4966/4967 sense
        // (the red witness's poison leg (a)) without beneficiary identification
        // -> B3 fires.
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("k1", "beneficiary_model_invoked", "\"yes\""),
                // no has_beneficiary_id -> the beneficiary is unidentified
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_BENEFICIARY_MISSING),
            "B3 must fire when beneficiary identification is missing: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
        assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");

        // Clean case: the valid fixture's shape — beneficiary identified -> no
        // B3, even alongside an in-year projection.
        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("k2", "beneficiary_model_invoked", "\"yes\""),
                pos("k2", "has_beneficiary_id", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_BENEFICIARY_MISSING),
            "identified beneficiary must NOT fire B3: {clean}"
        );

        // Fixture-grounded: the red witness's poison leg (a) projects to a B3
        // firing fact; the valid fixture projects to none.
        assert!(
            !beneficiary_identified(RED_WITNESS),
            "red witness grounds the B3 fired case (beneficiary identification missing)"
        );
        assert!(
            beneficiary_identified(VALID_FIXTURE),
            "valid fixture grounds the B3 clean case (beneficiary identified)"
        );

        // Mutant control: neutering beneficiary_model_invoked silences the family.
        assert!(
            neutered_silent(
                "beneficiary_model_invoked",
                vec![vec![pos("k1", "beneficiary_model_invoked", "\"yes\"")],]
            ),
            "neutering beneficiary_model_invoked must silence B3"
        );
    }

    // ---- 5. Mutation control: a moved date constant flips the projection ----------

    #[test]
    fn mutating_a_fixture_date_flips_the_projection() {
        // Shim: move the valid fixture's distribution instant past the year end
        // bound. The projection from the mutated text must flip in-year -> miss,
        // proving the projection agreement is carried by the source instants,
        // not vacuously true.
        let mutated = VALID_FIXTURE.replace(
            "dcterms:created \"2026-04-21\"",
            "dcterms:created \"2027-02-11\"",
        );
        assert_ne!(
            mutated, VALID_FIXTURE,
            "shim must actually mutate the source text"
        );
        let created = created_fact(&mutated);
        let (start, end) = projected_year_bounds(&mutated);
        assert!(
            !distribution_in_year(&created, &start, &end),
            "mutated distribution 2027-02-11 must flip to NOT in-year against bounds [{start}, {end}]"
        );

        // And the mirrored shim on the red witness: move its distribution instant
        // back into the year -> the tax-year leg heals (leg (b) only; leg (a),
        // the missing beneficiary identification, is textual and cannot heal by a
        // date move).
        let healed = RED_WITNESS.replace(
            "dcterms:created \"2027-02-11\"",
            "dcterms:created \"2026-04-21\"",
        );
        let h_created = created_fact(&healed);
        let (h_start, h_end) = projected_year_bounds(&healed);
        assert!(
            distribution_in_year(&h_created, &h_start, &h_end),
            "healed red witness distribution must be in-year against bounds [{h_start}, {h_end}]"
        );
        assert!(
            !beneficiary_identified(&healed),
            "healing the tax-year leg must NOT heal the missing beneficiary identification (leg (a) is textual)"
        );
    }

    // ---- 6. On-disk surface: the .dl referent carries no hardcoded bound ----------

    #[test]
    fn dl_referent_specs_the_projection_source_not_a_stored_bound() {
        // The .dl fixture must NAME the mu_mem projection (RFC-L1BB-0000) and
        // must NOT store a concrete date bound literal.
        assert!(
            DL_FIXTURE.contains("mu_mem"),
            "the .dl referent must spec the mu_mem projection source"
        );
        assert!(
            DL_FIXTURE.contains("RFC-L1BB-0000"),
            "the .dl referent must cite zero-trusted-disk law"
        );
        for banned in ["\"2026-", "\"2027-", "0.5", "1pct", "50 bp"] {
            assert!(
                !DL_FIXTURE.contains(banned),
                "the .dl referent must not hardcode the year bound {banned}"
            );
        }
        // And the sibling mu_mem referents in tests/ must not drift either:
        // no concrete date literal in the daf or ccorp referents.
        let daf = include_str!("cacp_daf_sponsorship_mu_mem_constant_source.dl");
        assert!(
            !daf.contains("\"2026-"),
            "sibling .dl referent must stay constant-free"
        );
        let ccorp = include_str!("ccorp_floor_mu_mem_constant_source.dl");
        assert!(
            !ccorp.contains("\"2026-"),
            "sibling .dl referent must stay constant-free"
        );
    }

    // ---- Non-vacuity of the parser itself ------------------------------------------

    #[test]
    fn date_projection_parser_is_not_vacuous() {
        // A non-ISO literal in a projection source must fail loudly.
        let poisoned = "x cacp:hasTaxYearStart \"not-a-date\" .\n";
        let result = std::panic::catch_unwind(|| date_fact(poisoned, "hasTaxYearStart"));
        assert!(
            result.is_err(),
            "malformed date literal must fail the projection parse"
        );
        // A missing projection source must fail loudly too.
        let empty = "x cacp:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| date_fact(empty, "hasTaxYearStart"));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
        // Bound projection: the within-year check uses BOTH bounds — a
        // start-only mutant fires nothing on the red witness's shape.
        assert!(distribution_in_year(
            "2026-04-21",
            "2026-01-01",
            "2026-12-31"
        ));
        assert!(distribution_in_year(
            "2026-01-01",
            "2026-01-01",
            "2026-12-31"
        ));
        assert!(distribution_in_year(
            "2026-12-31",
            "2026-01-01",
            "2026-12-31"
        ));
        assert!(!distribution_in_year(
            "2027-02-11",
            "2026-01-01",
            "2026-12-31"
        ));
        assert!(!distribution_in_year(
            "2025-12-31",
            "2026-01-01",
            "2026-12-31"
        ));
        // Beneficiary projection: identification presence is a textual leg,
        // distinct from the tax-year leg.
        let with_beneficiary = "x cacp:hasBeneficiaryIdentification \"present\" .\n";
        assert!(beneficiary_identified(with_beneficiary));
        assert!(!beneficiary_identified(
            "x cacp:hasSignature \"present\" .\n"
        ));
    }
}

mod daf_e130 {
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

    use super::*;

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

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(daf_rules(), predicate)
    }

    fn derive_flat(rules: Vec<Value>, facts: Vec<Value>) -> Value {
        derive_with_rules(rules, [facts])
    }

    fn derive(facts: Vec<Value>) -> Value {
        derive_flat(daf_rules(), facts)
    }

    /// Non-vacuity: with a marker neutered, the SAME injected facts must produce
    /// the flipped verdict — proving each family's silence/fire is carried by
    /// the fold marker, not by vacuous negation-as-failure.
    fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
        let resp = derive_flat(neutered_rules(predicate), facts);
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
        let result = std::panic::catch_unwind(|| {
            parse_quantity(poisoned, "urn:oid:1.3.6.1.4.1.99999.67.900")
        });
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
        let no_body = derive_flat(neutered_rules("daf_sponsorship_record"), facts2);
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
}

mod daf_mu_mem {
    //! Court: Vertical-2 statutory gate — "DAF sponsorship model", aspect
    //! "mu-mem-constant-source" (lane D4I-TAX11-6, DoD -4).
    //!
    //! Transcription template:
    //! tests/cacp_irb_interval_mu_mem_constant_source_court.rs
    //! (lane D4I-TAX5-6 lineage, itself TAX4-6/TAX2-6 lineage), same seam, same
    //! idiom, same mutant-control discipline. Fixture (authored by this lane):
    //! tests/cacp_daf_sponsorship_mu_mem_constant_source.dl. Fixture pair READ
    //! via include_str! (read-only, authored by this lane):
    //! tests/fixtures/cacp_daf_sponsorship/.
    //!
    //! Statute (vertical-2): IRC 26 U.S.C. 4966/4967 donor-advised fund
    //! sponsorship — a grant from DAF assets must (i) fall within the taxable
    //! year (4967 tax-year leg) and (ii) identify the sponsoring organization
    //! (the sponsorship-model leg). No refusal_registry row is claimed: the
    //! registry at rules/graphlaw/refusal_registry.toml is co-tenant owned and
    //! was NOT edited by this lane; the PROPOSED [cacp_binding] band
    //! 0xE130-0xE138 is closed and this court deliberately does not mint a code
    //! inside or adjacent to it.
    //!
    //! Aspect under court: mu-mem-constant-source. Zero-trusted-disk law
    //! (RFC-L1BB-0000): the tax-year bounds are NOT hardcoded in any TOML/JSON
    //! manifest; they live only as a mu_mem projection source, projected at boot
    //! from the fixture's dcterms:created / cacp:hasTaxYearStart /
    //! cacp:hasTaxYearEnd instants. This court verifies BOTH:
    //!
    //! 1. the DATASHAPE of the refusal law over mu_mem-projected EDB facts
    //!    (families C1/C2/C3 below) — no arithmetic, no sleeps in the datalog
    //!    program itself;
    //!
    //! 2. the PROJECTION itself: `grant_in_year(G)` and the sponsor
    //!    identification leg are computed from the fixture text PARSED at test
    //!    runtime — the bounds are never court literals — and a date mutation
    //!    (shim) flips the projection agreement (a court that cannot flip is
    //!    FAIL).
    //!
    //! Court-local refusal families (predicates named for the gate; NO
    //! refusal_registry row is claimed):
    //!
    //!   Family C1: refuse_daf_constant_source_unprojected(G) :-
    //!     tax_year_miss(G), not constant_source(G).
    //!   Family C2: refuse_daf_constant_source_out_of_band(G) :-
    //!     constant_source(G), constant_source_iri(G, S),
    //!     not mu_mem_projection_source(S).
    //!   Family C3: refuse_daf_sponsor_identification_missing(G) :-
    //!     daf_sponsorship_invoked(G), not has_sponsor_id(G).
    //!
    //! All negations target EDB-only predicates (the genesis/cacp idiom), so
    //! the program stratifies above stratum 0.
    //!
    //! Transcription rewrites (strictly 3-ary [s,p,o] atom form):
    //! - unary p(X)      -> [X, p, "yes"]
    //! - binary p(X,Y)   -> [X, p, Y]
    //! - NAF not p(X)    -> negated atom over an EDB-only predicate.
    //!
    //! Pinned APIs (same seam as the sibling courts):
    //! - `graphlaw::abi::call_json` (src/abi.rs):
    //!   "datalog_evidence" -> op_datalog_evidence,
    //!   "datalog_strata"   -> op_datalog_strata.

    use super::*;

    // ---- Authored surfaces ----------------------------------------------------------

    /// Transcription referent (authored by this lane).
    const DL_FIXTURE: &str = include_str!("cacp_daf_sponsorship_mu_mem_constant_source.dl");

    /// Fixture pair (read-only includes, authored by this lane).
    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_daf_sponsorship/cacp_daf_sponsorship_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("fixtures/cacp_daf_sponsorship/cacp_daf_sponsorship_red_witness.ttl");

    // ---- mu_mem projection band (quoted, not read from any manifest — these
    // ---- consts ARE the projection source per RFC-L1BB-0000) ------------------------

    // ---- Refuse head constants ------------------------------------------------------

    const REFUSE_UNPROJECTED: &str = "refuse_daf_constant_source_unprojected";
    const REFUSE_OUT_OF_BAND: &str = "refuse_daf_constant_source_out_of_band";
    const REFUSE_SPONSOR_MISSING: &str = "refuse_daf_sponsor_identification_missing";

    // ---- Fixture-text projection (parsed at test runtime; ISO dates compare
    // ---- lexically — no date library, no float, no stored constant) ---------------

    fn grant_in_year(created: &str, start: &str, end: &str) -> bool {
        instant_in_year(created, start, end)
    }

    /// The sponsorship-model leg: the grant must carry
    /// `cacp:hasSponsorIdentification` to account under the 4966/4967
    /// sponsorship sense.
    fn sponsor_identified(fixture: &str) -> bool {
        fixture
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .any(|line| line.contains("cacp:hasSponsorIdentification"))
    }

    /// The DAF sponsorship constant-source program (family order).
    fn constant_source_rules() -> Vec<Value> {
        let g = "?g";
        let s = "?s";
        vec![
            // Family C1: refuse_daf_constant_source_unprojected(G) :-
            //   tax_year_miss(G), not constant_source(G).
            rule(
                pos(g, REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos(g, "tax_year_miss", "\"yes\""),
                    neg(g, "constant_source", "\"yes\""),
                ],
            ),
            // Family C2: refuse_daf_constant_source_out_of_band(G) :-
            //   constant_source(G), constant_source_iri(G, S),
            //   not mu_mem_projection_source(S).
            rule(
                pos(g, REFUSE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(g, "constant_source", "\"yes\""),
                    pos(g, "constant_source_iri", s),
                    neg(s, "mu_mem_projection_source", "\"yes\""),
                ],
            ),
            // Family C3: refuse_daf_sponsor_identification_missing(G) :-
            //   daf_sponsorship_invoked(G), not has_sponsor_id(G).
            rule(
                pos(g, REFUSE_SPONSOR_MISSING, "\"fired\""),
                vec![
                    pos(g, "daf_sponsorship_invoked", "\"yes\""),
                    neg(g, "has_sponsor_id", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neuter_rules(constant_source_rules(), predicate)
    }

    /// EDB-only marker facts so the negated predicates are enumerated, not
    /// derived (mirrors edb_marker_facts() in the sibling courts).
    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("constant_source", "is", "edb-only"),
            pos("mu_mem_projection_source", "is", "edb-only"),
            pos("has_sponsor_id", "is", "edb-only"),
        ]
    }

    // ---- Stratification -----------------------------------------------------------

    #[test]
    fn strata_check_succeeds_over_the_daf_constant_source_program() {
        assert_stratified(
            constant_source_rules(),
            &[
                REFUSE_UNPROJECTED,
                REFUSE_OUT_OF_BAND,
                REFUSE_SPONSOR_MISSING,
            ],
        );
    }

    // ---- Evaluation seam ------------------------------------------------------------

    fn derive(facts: Vec<Vec<Value>>) -> Value {
        derive_with_rules(constant_source_rules(), facts)
    }

    /// With a body predicate neutered, the SAME injected facts must NOT fire —
    /// proving each family's fire is carried by the transcribed body, not by
    /// vacuous negation-as-failure.
    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_UNPROJECTED)
            && !fired(&resp, REFUSE_OUT_OF_BAND)
            && !fired(&resp, REFUSE_SPONSOR_MISSING)
    }

    // ---- 1. The tax-year bounds are mu_mem-projected from the fixture instants -----

    #[test]
    fn daf_tax_year_is_projected_from_fixture_instants() {
        // Valid member: grant 2026-03-10 lies within [2026-01-01, 2026-12-31]
        // -> in-year.
        let (v_start, v_end) = projected_year_bounds(VALID_FIXTURE);
        let v_created = created_fact(VALID_FIXTURE);
        assert_eq!(v_start, "2026-01-01", "projected start bound");
        assert_eq!(v_end, "2026-12-31", "projected end bound");
        assert!(
            grant_in_year(&v_created, &v_start, &v_end),
            "valid fixture: grant {v_created} within [{v_start}, {v_end}] -> in-year"
        );
        // And the valid member carries the sponsor identification leg.
        assert!(
            sponsor_identified(VALID_FIXTURE),
            "valid fixture must carry cacp:hasSponsorIdentification"
        );

        // Red witness: grant 2027-01-05 is AFTER the year end bound 2026-12-31
        // while inside a start-only mutant's verdict -> boundary kill shape.
        let (r_start, r_end) = projected_year_bounds(RED_WITNESS);
        let r_created = created_fact(RED_WITNESS);
        assert!(
            !grant_in_year(&r_created, &r_start, &r_end),
            "red witness: grant {r_created} > end bound {r_end} -> NOT in-year (boundary kill shape)"
        );
        // And the red witness misses the sponsor identification leg.
        assert!(
            !sponsor_identified(RED_WITNESS),
            "red witness must miss cacp:hasSponsorIdentification"
        );
    }

    // ---- 2. Family C1: tax-year refusal without mu_mem provenance ------------------

    #[test]
    fn c1_fires_iff_tax_year_refusal_lacks_constant_provenance() {
        // Fired case: a tax-year-miss refusal whose window carries no
        // constant_source fact -> the bounds were hardcoded -> C1 fires.
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("g1", "tax_year_miss", "\"yes\""),
                // no constant_source("g1","yes") -> bounds were hardcoded
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_UNPROJECTED),
            "C1 must fire on an unprojected tax-year refusal: {fired_case}"
        );
        // The sibling families must stay silent (disjoint grounds).
        assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");
        assert!(!fired(&fired_case, REFUSE_SPONSOR_MISSING), "{fired_case}");

        // Clean case: same tax-year-miss grant, but the window's constants came
        // from the mu_mem projection -> no refusal.
        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("g2", "tax_year_miss", "\"yes\""),
                pos("g2", "constant_source", "\"yes\""),
                pos(
                    "g2",
                    "constant_source_iri",
                    &format!("\"{MU_MEM_SOURCE_BAND}\""),
                ),
                pos(
                    &format!("\"{MU_MEM_SOURCE_BAND}\""),
                    "mu_mem_projection_source",
                    "\"yes\"",
                ),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_UNPROJECTED),
            "projected bounds must NOT fire C1: {clean}"
        );
        assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");
        assert!(!fired(&clean, REFUSE_SPONSOR_MISSING), "{clean}");

        // Mutant control: neutering tax_year_miss silences the family on the
        // SAME fired-case facts (non-vacuous negation-as-failure).
        assert!(
            neutered_silent(
                "tax_year_miss",
                vec![vec![pos("g1", "tax_year_miss", "\"yes\"")],]
            ),
            "neutering tax_year_miss must silence C1"
        );
    }

    // ---- 3. Family C2: claimed provenance outside the mu_mem band ------------------

    #[test]
    fn c2_fires_iff_claimed_source_iri_is_out_of_band() {
        // Fired case: constants claim mu_mem provenance but the source IRI is
        // outside the mu_mem projection band (an ad hoc on-disk manifest IRI).
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("h1", "constant_source", "\"yes\""),
                pos(
                    "h1",
                    "constant_source_iri",
                    "\"urn:oid:1.3.6.1.4.1.99999.9.manifest\"",
                ),
                // the out-of-band IRI carries no mu_mem_projection_source marker
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_OUT_OF_BAND),
            "C2 must fire on an out-of-band constant source: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
        assert!(!fired(&fired_case, REFUSE_SPONSOR_MISSING), "{fired_case}");

        // Clean case: the source IRI IS the mu_mem projection band -> silent.
        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("h2", "constant_source", "\"yes\""),
                pos("h2", "constant_source_iri", "\"urn:oid:1.3.6.1.2.mu_mem\""),
                pos(
                    "\"urn:oid:1.3.6.1.2.mu_mem\"",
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
        assert!(!fired(&clean, REFUSE_SPONSOR_MISSING), "{clean}");

        // Mutant control for the join body (see the sibling court for the
        // negated-leg rationale): neutering constant_source_iri removes the join
        // and must silence C2.
        assert!(
            neutered_silent(
                "constant_source_iri",
                vec![vec![pos("h1", "constant_source", "\"yes\"")],]
            ),
            "neutering constant_source_iri must silence C2 (join body removed)"
        );
    }

    // ---- 4. Family C3: the sponsor identification leg -------------------------------

    #[test]
    fn c3_fires_iff_sponsorship_invoked_without_sponsor_identification() {
        // Fired case: a DAF sponsorship account invoking the 4966/4967 sense
        // (the red witness's poison leg (a)) without sponsor identification
        // -> C3 fires.
        let fired_case = derive(vec![
            edb_marker_facts(),
            vec![
                pos("k1", "daf_sponsorship_invoked", "\"yes\""),
                // no has_sponsor_id -> the sponsor is unidentified
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SPONSOR_MISSING),
            "C3 must fire when sponsor identification is missing: {fired_case}"
        );
        assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
        assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");

        // Clean case: the valid fixture's shape — sponsor identified -> no C3,
        // even alongside an in-year projection.
        let clean = derive(vec![
            edb_marker_facts(),
            vec![
                pos("k2", "daf_sponsorship_invoked", "\"yes\""),
                pos("k2", "has_sponsor_id", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SPONSOR_MISSING),
            "identified sponsor must NOT fire C3: {clean}"
        );

        // Fixture-grounded: the red witness's poison leg (a) projects to a C3
        // firing fact; the valid fixture projects to none.
        assert!(
            !sponsor_identified(RED_WITNESS),
            "red witness grounds the C3 fired case (sponsor identification missing)"
        );
        assert!(
            sponsor_identified(VALID_FIXTURE),
            "valid fixture grounds the C3 clean case (sponsor identified)"
        );

        // Mutant control: neutering daf_sponsorship_invoked silences the family.
        assert!(
            neutered_silent(
                "daf_sponsorship_invoked",
                vec![vec![pos("k1", "daf_sponsorship_invoked", "\"yes\"")],]
            ),
            "neutering daf_sponsorship_invoked must silence C3"
        );
    }

    // ---- 5. Mutation control: a moved date constant flips the projection ----------

    #[test]
    fn mutating_a_fixture_date_flips_the_projection() {
        // Shim: move the valid fixture's grant instant past the year end bound.
        // The projection from the mutated text must flip in-year -> miss,
        // proving the projection agreement is carried by the source instants,
        // not vacuously true.
        let mutated = VALID_FIXTURE.replace(
            "dcterms:created \"2026-03-10\"",
            "dcterms:created \"2027-01-05\"",
        );
        assert_ne!(
            mutated, VALID_FIXTURE,
            "shim must actually mutate the source text"
        );
        let created = created_fact(&mutated);
        let (start, end) = projected_year_bounds(&mutated);
        assert!(
            !grant_in_year(&created, &start, &end),
            "mutated grant 2027-01-05 must flip to NOT in-year against bounds [{start}, {end}]"
        );

        // And the mirrored shim on the red witness: move its grant instant back
        // into the year -> the tax-year leg heals (leg (b) only; leg (a), the
        // missing sponsor identification, is textual and cannot heal by a date
        // move).
        let healed = RED_WITNESS.replace(
            "dcterms:created \"2027-01-05\"",
            "dcterms:created \"2026-03-10\"",
        );
        let h_created = created_fact(&healed);
        let (h_start, h_end) = projected_year_bounds(&healed);
        assert!(
            grant_in_year(&h_created, &h_start, &h_end),
            "healed red witness grant must be in-year against bounds [{h_start}, {h_end}]"
        );
        assert!(
            !sponsor_identified(&healed),
            "healing the tax-year leg must NOT heal the missing sponsor identification (leg (a) is textual)"
        );
    }

    // ---- 6. On-disk surface: the .dl referent carries no hardcoded bound ----------

    #[test]
    fn dl_referent_specs_the_projection_source_not_a_stored_bound() {
        // The .dl fixture must NAME the mu_mem projection (RFC-L1BB-0000) and
        // must NOT store a concrete date bound literal.
        assert!(
            DL_FIXTURE.contains("mu_mem"),
            "the .dl referent must spec the mu_mem projection source"
        );
        assert!(
            DL_FIXTURE.contains("RFC-L1BB-0000"),
            "the .dl referent must cite zero-trusted-disk law"
        );
        for banned in ["\"2026-", "\"2027-", "0.5", "1pct", "50 bp"] {
            assert!(
                !DL_FIXTURE.contains(banned),
                "the .dl referent must not hardcode the year bound {banned}"
            );
        }
        // And the sibling mu_mem referents in tests/ must not drift either:
        // no concrete date literal in the irb or ccorp referents.
        let irb = include_str!("cacp_irb_interval_mu_mem_constant_source.dl");
        assert!(
            !irb.contains("\"2026-"),
            "sibling .dl referent must stay constant-free"
        );
        let ccorp = include_str!("ccorp_floor_mu_mem_constant_source.dl");
        assert!(
            !ccorp.contains("\"2026-"),
            "sibling .dl referent must stay constant-free"
        );
    }

    // ---- Non-vacuity of the parser itself ------------------------------------------

    #[test]
    fn date_projection_parser_is_not_vacuous() {
        // A non-ISO literal in a projection source must fail loudly.
        let poisoned = "x cacp:hasTaxYearStart \"not-a-date\" .\n";
        let result = std::panic::catch_unwind(|| date_fact(poisoned, "hasTaxYearStart"));
        assert!(
            result.is_err(),
            "malformed date literal must fail the projection parse"
        );
        // A missing projection source must fail loudly too.
        let empty = "x cacp:unrelated \"1\" .\n";
        let result = std::panic::catch_unwind(|| date_fact(empty, "hasTaxYearStart"));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );
        // Bound projection: the within-year check uses BOTH bounds — a
        // start-only mutant fires nothing on the red witness's shape.
        assert!(grant_in_year("2026-03-10", "2026-01-01", "2026-12-31"));
        assert!(grant_in_year("2026-01-01", "2026-01-01", "2026-12-31"));
        assert!(grant_in_year("2026-12-31", "2026-01-01", "2026-12-31"));
        assert!(!grant_in_year("2027-01-05", "2026-01-01", "2026-12-31"));
        assert!(!grant_in_year("2025-12-31", "2026-01-01", "2026-12-31"));
        // Sponsor projection: identification presence is a textual leg, distinct
        // from the tax-year leg.
        let with_sponsor = "x cacp:hasSponsorIdentification \"present\" .\n";
        assert!(sponsor_identified(with_sponsor));
        assert!(!sponsor_identified("x cacp:hasSignature \"present\" .\n"));
    }
}
