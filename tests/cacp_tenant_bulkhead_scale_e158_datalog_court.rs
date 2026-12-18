//! Court: Vertical-2 statutory gate — "tenant-bulkhead-scale" (lane
//! D4I-DEEP4, DoD -4), driven through the crate's real Datalog surfaces,
//! mirroring tests/cacp_aggregator_tenant_datalog_court.rs (sibling
//! Vertical-1 tenant family) and
//! tests/cacp_beneficiary_model_mu_mem_constant_source_court.rs (the
//! fixture-projection + mutant-control idiom).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs), the negation-capable evaluator.
//!   `"datalog_strata"` -> `op_datalog_strata` (same module).
//!
//! Gate law (Vertical-2 "tenant-bulkhead-scale"): at SCALE a fleet of
//! tenant bulkheads is lawful only while
//!   (B1) every scale-run record carries a tenant bulkhead scope,
//!   (B2) no scale-run record binds into a foreign tenant bulkhead on top
//!        of its home scope, and
//!   (B3) every scale-run admission is derived only from evidence inside
//!        its own tenant bulkhead.
//!
//! PROPOSED allocation note: 0xE158 is the next unallocated sense past the
//! sibling cacp band usage through 0xE157 (the [cacp_binding] section of
//! rules/graphlaw/refusal_registry.toml documents the PROPOSED space; the
//! registry row is co-tenant owned and was NOT edited by this lane;
//! proposed = true, pending operator ratification).
//!
//! Fixture projection (zero-trusted-disk RFC-L1BB-0000): the bulkhead
//! scopes, foreign bindings, and evidence edges are NOT hardcoded in the
//! court — they are PARSED from the fixture pair at test runtime by a small
//! subject-block scanner over the authored TTL grammar (no RDF library, no
//! date library). A text mutation (shim) on the VALID fixture must flip the
//! gate — a court that cannot flip is FAIL.
//!
//! Court-local refusal families (dispatch naming, per the cacp idiom):
//!
//!   Family B1 (0xE158): refuse_cacp_0xE158_bulkhead_unscoped(R) :-
//!     tenant_scale_record(R), not tenant_bulkhead_scoped(R).
//!   Family B2 (0xE158): refuse_cacp_0xE158_bulkhead_cross_tenant(R) :-
//!     tenant_scale_record(R), tenant_bulkhead_scoped(R),
//!     foreign_bulkhead_bound(R).
//!   Family B3 (0xE158): refuse_cacp_0xE158_bulkhead_evidence_outside(A) :-
//!     tenant_scale_admission(A), admission_evidence(A, E),
//!     not tenant_bulkhead_scoped(E).
//!
//! All negations target EDB-only predicates (the genesis/cacp idiom), so
//! the program stratifies above stratum 0. Transcription rewrites (strictly
//! 3-ary [s,p,o] atom form): unary p(X) -> [X, p, "yes"]; binary p(X,Y) ->
//! [X, p, Y]; NAF not p(X) -> negated atom over an EDB-only predicate.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surfaces ---------------------------------------------------------------

/// Transcription referent (authored by this lane).
const DL_FIXTURE: &str = include_str!("cacp_tenant_bulkhead_scale_e158.dl");

/// Fixture pair (authored by this lane).
const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_tenant_bulkhead_scale/cacp_tenant_bulkhead_scale_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_tenant_bulkhead_scale/cacp_tenant_bulkhead_scale_red_witness.ttl");

// ---- Refuse head constants -----------------------------------------------------------

const REFUSE_B1: &str = "refuse_cacp_0xE158_bulkhead_unscoped";
const REFUSE_B2: &str = "refuse_cacp_0xE158_bulkhead_cross_tenant";
const REFUSE_B3: &str = "refuse_cacp_0xE158_bulkhead_evidence_outside";

// ---- Fixture-text projection (parsed at test runtime) ---------------------------------

/// Split the fixture into per-subject blocks. Each block starts on a line
/// beginning with `<urn:oid:...>` and runs until the terminating ` .` line.
/// Splitting on line starts avoids cutting inside `prov:used <urn:oid:...>`.
fn subject_blocks(fixture: &str) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    let mut cur_subject: Option<String> = None;
    let mut cur_body = String::new();
    for line in fixture.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("<urn:oid:") {
            if let Some(close) = rest.find('>') {
                if let Some(subj) = cur_subject.take() {
                    blocks.push((subj, std::mem::take(&mut cur_body)));
                }
                cur_subject = Some(format!("urn:oid:{}", &rest[..close]));
                cur_body.push_str(&rest[close..]);
                cur_body.push('\n');
                if trimmed.ends_with(" .") {
                    if let Some(subj) = cur_subject.take() {
                        blocks.push((subj, std::mem::take(&mut cur_body)));
                    }
                }
                continue;
            }
        }
        if cur_subject.is_some() {
            cur_body.push_str(line);
            cur_body.push('\n');
            if line.trim_end().ends_with(" .") || line.trim() == "." {
                if let Some(subj) = cur_subject.take() {
                    blocks.push((subj, std::mem::take(&mut cur_body)));
                }
            }
        }
    }
    if let Some(subj) = cur_subject.take() {
        blocks.push((subj, cur_body));
    }
    blocks
}

/// Extract a quoted literal for `cacp:<pred>` inside a block, if present.
fn literal(block: &str, pred: &str) -> Option<String> {
    let marker = format!("cacp:{pred} \"");
    let start = block.find(&marker)?;
    let after = &block[start + marker.len()..];
    let end = after.find('"')?;
    Some(after[..end].to_string())
}

/// Extract the object IRI of `prov:used <...>` inside a block, if present.
fn prov_used(block: &str) -> Option<String> {
    let marker = "prov:used <";
    let start = block.find(marker)?;
    let after = &block[start + marker.len()..];
    let end = after.find('>')?;
    Some(after[..end].to_string())
}

/// Project the EDB facts of the bulkhead-scale program from fixture text.
/// Every scope/binding/evidence value is read from the fixture — the court
/// carries NO tenant constants.
fn projected_facts(fixture: &str) -> Vec<Vec<Value>> {
    let mut out: Vec<Vec<Value>> = Vec::new();
    for (subject, block) in subject_blocks(fixture) {
        match literal(&block, "recordKind").as_deref() {
            Some("tenant_scale_record") => {
                out.push(vec![
                    pos(&subject, "tenant_scale_record", "\"yes\""),
                    match literal(&block, "hasBulkheadScope") {
                        Some(_) => pos(&subject, "tenant_bulkhead_scoped", "\"yes\""),
                        None => pos(&subject, "bulkhead_scope_missing", "\"yes\""),
                    },
                    match literal(&block, "foreignBulkheadBinding") {
                        Some(_) => pos(&subject, "foreign_bulkhead_bound", "\"yes\""),
                        None => pos(&subject, "no_foreign_binding", "\"yes\""),
                    },
                ]);
            }
            Some("tenant_scale_admission") => {
                let fact = match prov_used(&block) {
                    Some(r) => pos(&subject, "admission_evidence", &r),
                    None => pos(&subject, "admission_evidence_missing", "\"yes\""),
                };
                out.push(vec![
                    pos(&subject, "tenant_scale_admission", "\"yes\""),
                    fact,
                ]);
            }
            _ => {}
        }
    }
    out
}

/// Distinct bulkhead scopes projected from a fixture (the scale census).
fn projected_scopes(fixture: &str) -> Vec<String> {
    let mut scopes = std::collections::BTreeSet::new();
    for (_, block) in subject_blocks(fixture) {
        if let Some(s) = literal(&block, "hasBulkheadScope") {
            scopes.insert(s);
        }
    }
    scopes.into_iter().collect()
}

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ---------------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The tenant-bulkhead-scale program (family order).
fn bulkhead_rules() -> Vec<Value> {
    let r = "?r";
    let a = "?a";
    let e = "?e";
    vec![
        // Family B1: refuse_cacp_0xE158_bulkhead_unscoped(R) :-
        //   tenant_scale_record(R), not tenant_bulkhead_scoped(R).
        rule(
            pos(r, REFUSE_B1, "\"fired\""),
            vec![
                pos(r, "tenant_scale_record", "\"yes\""),
                neg(r, "tenant_bulkhead_scoped", "\"yes\""),
            ],
        ),
        // Family B2: refuse_cacp_0xE158_bulkhead_cross_tenant(R) :-
        //   tenant_scale_record(R), tenant_bulkhead_scoped(R),
        //   foreign_bulkhead_bound(R).
        rule(
            pos(r, REFUSE_B2, "\"fired\""),
            vec![
                pos(r, "tenant_scale_record", "\"yes\""),
                pos(r, "tenant_bulkhead_scoped", "\"yes\""),
                pos(r, "foreign_bulkhead_bound", "\"yes\""),
            ],
        ),
        // Family B3: refuse_cacp_0xE158_bulkhead_evidence_outside(A) :-
        //   tenant_scale_admission(A), admission_evidence(A, E),
        //   not tenant_bulkhead_scoped(E).
        rule(
            pos(a, REFUSE_B3, "\"fired\""),
            vec![
                pos(a, "tenant_scale_admission", "\"yes\""),
                pos(a, "admission_evidence", e),
                neg(e, "tenant_bulkhead_scoped", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&bulkhead_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![pos("tenant_bulkhead_scoped", "is", "edb-only")]
}

// ---- Stratification -------------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_bulkhead_program() {
    let _ = edb_marker_facts();
    let r = call_json(&json!({"op": "datalog_strata", "rules": bulkhead_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_B1, REFUSE_B2, REFUSE_B3] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam -------------------------------------------------------------------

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
    derive_with_rules(bulkhead_rules(), facts)
}

fn fired_on(resp: &Value, refuse: &str, subject: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[0].as_str() == Some(subject) && f[1].as_str() == Some(refuse))
}

fn fired_any(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// With a body predicate neutered, the SAME injected facts must NOT fire —
/// proving each family's fire is carried by the transcribed body, not by
/// vacuous negation-as-failure.
fn neutered_silent(predicate: &str, facts: &[Vec<Value>]) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts.to_vec());
    !fired_any(&resp, REFUSE_B1) && !fired_any(&resp, REFUSE_B2) && !fired_any(&resp, REFUSE_B3)
}

// ---- Authored-surface checks -------------------------------------------------------------

#[test]
fn authored_surfaces_carry_the_e158_law() {
    for token in [
        "refuse_cacp_0xE158_bulkhead_unscoped",
        "refuse_cacp_0xE158_bulkhead_cross_tenant",
        "refuse_cacp_0xE158_bulkhead_evidence_outside",
        "D4I-DEEP4",
        "PROPOSED 0xE158",
    ] {
        assert!(
            DL_FIXTURE.contains(token),
            "the .dl referent must carry {token}"
        );
    }
    // Both fixtures parse to non-empty projections; digests are 86-char
    // unpadded Base64url ni:///sha-512; forms.
    assert!(!projected_facts(VALID_FIXTURE).is_empty());
    assert!(!projected_facts(RED_WITNESS).is_empty());
    for fixture in [VALID_FIXTURE, RED_WITNESS] {
        let mut count = 0;
        for (_, block) in subject_blocks(fixture) {
            if let Some(d) = literal(&block, "hasEvidenceDigest") {
                let payload = d
                    .strip_prefix("ni:///sha-512;")
                    .expect("digest must be an ni:///sha-512; form");
                assert_eq!(
                    payload.len(),
                    86,
                    "ni:///sha-512; payload must be 86-char unpadded Base64url, got {}",
                    payload.len()
                );
                count += 1;
                let _ = count;
            }
        }
        assert!(count >= 3, "fixture must carry >=3 digests, got {count}");
    }
}

// ---- Valid fixture: the bulkhead fleet at scale fires nothing ------------------------------

#[test]
fn valid_fleet_at_scale_fires_nothing() {
    let facts = projected_facts(VALID_FIXTURE);
    // Scale census: >= 3 distinct bulkhead scopes must be projected — the
    // scale leg distinguishing this gate from the single-aggregator family.
    let scopes = projected_scopes(VALID_FIXTURE);
    assert!(
        scopes.len() >= 3,
        "the valid fixture must carry a >=3-tenant bulkhead fleet, got {scopes:?}"
    );
    let resp = derive(facts);
    assert!(
        !fired_any(&resp, REFUSE_B1),
        "scoped fleet must not fire B1"
    );
    assert!(
        !fired_any(&resp, REFUSE_B2),
        "fleet without foreign bindings must not fire B2"
    );
    assert!(
        !fired_any(&resp, REFUSE_B3),
        "fleet with in-bulkhead evidence must not fire B3"
    );
}

// ---- Red witness: each poison leg fires exactly its own family ------------------------------

#[test]
fn red_witness_poisons_fire_their_own_families() {
    let facts = projected_facts(RED_WITNESS);
    let resp = derive(facts);

    // Poison (a): rec-P1 unscoped -> B1 fires; B2 does not (no foreign
    // binding on P1).
    let p1 = "urn:oid:1.3.6.1.4.1.99999.9.42-rec-P1";
    assert!(fired_on(&resp, REFUSE_B1, p1), "Poison (a) must fire B1");
    assert!(
        !fired_on(&resp, REFUSE_B2, p1),
        "unscoped record without foreign binding must not fire B2"
    );

    // Poison (b): rec-P2 home scope + foreign binding -> B2 fires; B1 does
    // not (P2 is scoped).
    let p2 = "urn:oid:1.3.6.1.4.1.99999.9.42-rec-P2";
    assert!(fired_on(&resp, REFUSE_B2, p2), "Poison (b) must fire B2");
    assert!(
        !fired_on(&resp, REFUSE_B1, p2),
        "scoped record must not fire B1"
    );

    // Poison (c): adm-P over out-of-bulkhead evidence rec-P3 -> B3 fires.
    let adm = "urn:oid:1.3.6.1.4.1.99999.9.42-adm-P";
    assert!(fired_on(&resp, REFUSE_B3, adm), "Poison (c) must fire B3");
    // And P3 itself (a bare record with no foreign binding) fires neither
    // B1-on-P3 misconception: P3's scope absence surfaces only through the
    // admission join (B3) — B1 on P3 also fires, correctly.
    let p3 = "urn:oid:1.3.6.1.4.1.99999.9.42-rec-P3";
    assert!(
        fired_on(&resp, REFUSE_B1, p3),
        "P3 is itself unscoped, so B1 fires on it too"
    );
}

// ---- Mutant controls -----------------------------------------------------------------------

#[test]
fn neutered_body_predicates_silence_the_families() {
    let red_facts = projected_facts(RED_WITNESS);
    let valid_facts = projected_facts(VALID_FIXTURE);

    // Positive join predicates: neutering each silences the family(ies) it carries.
    for (predicate, heads) in [
        ("tenant_scale_record", vec![REFUSE_B1, REFUSE_B2]),
        ("foreign_bulkhead_bound", vec![REFUSE_B2]),
        ("tenant_scale_admission", vec![REFUSE_B3]),
        ("admission_evidence", vec![REFUSE_B3]),
    ] {
        let resp = derive_with_rules(neutered_rules(predicate), red_facts.clone());
        for head in heads {
            assert!(
                !fired_any(&resp, head),
                "neutered {predicate} must silence {head}; derived: {resp}"
            );
        }
    }

    // tenant_bulkhead_scoped is positive in B2 (silences B2) and negated in
    // B1/B3 (flips B1 ON on the otherwise-clean valid fleet).
    let scoped_red = derive_with_rules(neutered_rules("tenant_bulkhead_scoped"), red_facts);
    assert!(
        !fired_any(&scoped_red, REFUSE_B2),
        "neutered tenant_bulkhead_scoped must silence B2: {scoped_red}"
    );
    let scoped_valid = derive_with_rules(neutered_rules("tenant_bulkhead_scoped"), valid_facts);
    assert!(
        fired_any(&scoped_valid, REFUSE_B1),
        "neutered tenant_bulkhead_scoped must flip B1 ON for the valid fleet: {scoped_valid}"
    );
}

// ---- Projection flip (shim court): removing a scope line flips the gate ----------------------

#[test]
fn scope_removal_shim_flips_the_projection() {
    // Shim: strip the cacp:hasBulkheadScope line from rec-1 of the VALID
    // fleet. The SAME program must then fire B1 on rec-1 — the gate flips
    // on the projection, not on a court constant (a court that cannot flip
    // is FAIL). Restore discipline: the unshimmed fleet must stay silent.
    let line = "cacp:hasBulkheadScope \"did:web:tenant-a\" ;";
    let shimmed = VALID_FIXTURE.replacen(line, "", 1);
    assert_ne!(shimmed, VALID_FIXTURE, "shim must actually mutate the text");
    let resp = derive(projected_facts(&shimmed));
    let rec1 = "urn:oid:1.3.6.1.4.1.99999.9.41-rec-1";
    assert!(
        fired_on(&resp, REFUSE_B1, rec1),
        "scope-removal shim must flip B1 on rec-1"
    );
    let clean = derive(projected_facts(VALID_FIXTURE));
    assert!(
        !fired_on(&clean, REFUSE_B1, rec1),
        "unshimmed fleet must keep rec-1 silent"
    );
}
