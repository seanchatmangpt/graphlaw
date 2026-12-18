//! Court: CACP cargo chain-of-custody conservation family — the Vertical-1
//! gate datalog-rule aspect (lane D3I-T14-5, aspect "conservation-check"),
//! mirroring tests/cacp_lien_waiver_conservation_datalog_court.rs (which
//! mirrors tests/cacp_coi_datalog_court.rs, which mirrors
//! tests/genesis_datalog_court.rs).
//!
//! Family (reuses PROPOSED code 0xE133 ERR_EVIDENCE_INTEGRITY, [cacp_binding]
//! band 0xE130-0xE138 in rules/graphlaw/refusal_registry.toml; proposed =
//! true, pending operator ratification — NO new code minted, sibling rows
//! 0xE130..0xE138 NOT renumbered; the registry file itself is co-tenant
//! owned and was NOT edited by this lane):
//!
//!   Family CC1 (0xE133): refuse_cacp_0xE133_custody_linkage_missing(H) :-
//!     custody_handoff(H), not has_custody_record(H, "yes").
//!   Family CC2 (0xE133): refuse_cacp_0xE133_received_leg_missing(H) :-
//!     custody_handoff(H), custody_record_ref(H, R), not custody_received(R, "yes").
//!   Family CC3 (0xE133): refuse_cacp_0xE133_join_break(H) :-
//!     custody_handoff(H), custody_record_ref(H, R), handoff_pre(H, P),
//!     not received_post(R, P).
//!
//! Semantics: a cargo custody handoff is lawful to actuate only when the
//! custody evidence chain is CONSERVED onto it — (CC1) a conservation record
//! linkage exists, (CC2) the linked record carries the CUSTODY-RECEIVED leg,
//! (CC3) the handoff member's pre-state digest equals the received member's
//! post-state digest (the conserved received->handoff join).
//!
//! Pinned APIs (same seam as tests/cacp_lien_waiver_conservation_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`;
//!   `"datalog_strata"` -> `op_datalog_strata`, the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the custody conservation family (checked 2026-12-14); the rule text above
//! is the transcription source and the fire-iff + neutered-predicate mutant
//! controls carry the non-vacuity burden. Documented rewrites (strictly
//! 3-ary `[s,p,o]` atom form — see `triple()` in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure `not custody_received(R, "yes")` stays as a negated
//!   atom over an EDB-only predicate (no defining clauses).
//! - the 4-ary join atom `not received_post(R, P)` flattens to the negated
//!   atom `[R, received_post, P]` over the EDB-only predicate `received_post`
//!   — the court enumerates exactly one received_post fact, so equality
//!   checking is exact (join break fires iff the enumerated digest differs).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_0xE133_LINKAGE: &str = "refuse_cacp_0xE133_custody_linkage_missing";
const REFUSE_0xE133_RECEIVED_LEG: &str = "refuse_cacp_0xE133_received_leg_missing";
const REFUSE_0xE133_JOIN_BREAK: &str = "refuse_cacp_0xE133_join_break";

// ---- Fixture digests (same literals as the rules/cacp fixture pair) -----------

const CUST_PRE: &str = "ni:///sha-512;10yw3vBXYzPKfpMo3APyLeUIDqv-sa_APmlmuAgtXUYL0Riwch5KD8NrXnx4LkPInpcMgqlNFd96MpDKweqQ6Q";
const CUST_MID: &str = "ni:///sha-512;L4ui30m7vlq7B-mS1s5PL91myUmlePPJ2pXZBEKp8J2tBcucYIXfVpucj9sFQ-3_qK66GLtGxrHyhEJiYIqX1g";
const CUST_POST: &str = "ni:///sha-512;sCq2XkEM8_KsmkNvWelsAIbFj9ICf31qHRUNHuLuELxQeZWor9gc-fK7r41rjnB1EtqOEA9rvbOwBPlkd2YFig";
const FOREIGN: &str = "ni:///sha-512;Qx-AcSsuupj0Mlg8rQx_RvEkmb5tZE9hlCBT9XrybCOVgzoUebsBodXFyIlOGqzOh64RMhmIXI9dgSSt-r7_Pw";

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

/// `p` = positive atom `[s,p,o]`; `n` = negated atom.
fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The custody conservation program (dispatch text, family order). The
/// negated atoms in CC2/CC3 target EDB-only predicates (`custody_received`,
/// `received_post` — no defining clauses), so stratification is lawful.
fn custody_rules() -> Vec<Value> {
    let h = "?h";
    let r = "?r";
    let p = "?p";
    vec![
        // Family CC1 (0xE133): refuse_cacp_0xE133_custody_linkage_missing(H) :-
        //   custody_handoff(H), not has_custody_record(H, "yes").
        rule(
            pos(h, REFUSE_0xE133_LINKAGE, "\"fired\""),
            vec![
                pos(h, "custody_handoff", "\"yes\""),
                neg(h, "has_custody_record", "\"yes\""),
            ],
        ),
        // Family CC2 (0xE133): refuse_cacp_0xE133_received_leg_missing(H) :-
        //   custody_handoff(H), custody_record_ref(H, R),
        //   not custody_received(R, "yes").
        rule(
            pos(h, REFUSE_0xE133_RECEIVED_LEG, "\"fired\""),
            vec![
                pos(h, "custody_handoff", "\"yes\""),
                pos(h, "custody_record_ref", r),
                neg(r, "custody_received", "\"yes\""),
            ],
        ),
        // Family CC3 (0xE133): refuse_cacp_0xE133_join_break(H) :-
        //   custody_handoff(H), custody_record_ref(H, R), handoff_pre(H, P),
        //   not received_post(R, P).
        rule(
            pos(h, REFUSE_0xE133_JOIN_BREAK, "\"fired\""),
            vec![
                pos(h, "custody_handoff", "\"yes\""),
                pos(h, "custody_record_ref", r),
                pos(h, "handoff_pre", p),
                neg(r, "received_post", p),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&custody_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the comparison predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the lien-waiver court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("has_custody_record", "is", "edb-only"),
        pos("custody_record_ref", "is", "edb-only"),
        pos("custody_received", "is", "edb-only"),
        pos("received_post", "is", "edb-only"),
        pos("handoff_pre", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_custody_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": custody_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_0xE133_LINKAGE,
        REFUSE_0xE133_RECEIVED_LEG,
        REFUSE_0xE133_JOIN_BREAK,
    ] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(
        max >= 1,
        "CC2/CC3 negation-carrying program needs strata above 0"
    );
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the custody program over `facts`; return the derived facts
/// response.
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

fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
    derive_with_rules(custody_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// The fully conserved EDB: handoff h1 linked to record r1, r1 carries the
/// received leg, r1's received_post is exactly the digest the handoff's
/// handoff_pre names — the conserved received->handoff join.
fn conserved_facts() -> Vec<Value> {
    vec![
        pos("h1", "custody_handoff", "\"yes\""),
        pos("h1", "has_custody_record", "\"yes\""),
        pos("h1", "custody_record_ref", "\"r1\""),
        pos("h1", "handoff_pre", CUST_MID),
        pos("\"r1\"", "custody_received", "\"yes\""),
        pos("\"r1\"", "received_post", CUST_MID),
    ]
}

// ---- Family CC1: missing conservation-record linkage ---------------------------

#[test]
fn cc1_fires_iff_no_custody_record_linkage_exists() {
    // Fired case: handoff with NO has_custody_record fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("h1", "custody_handoff", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE133_LINKAGE),
        "a handoff with no conservation-record linkage must fire 0xE133; derived: {fired_case}"
    );

    // Boundary: linkage present -> CC1 must NOT fire.
    let clean = derive([edb_marker_facts(), conserved_facts()]);
    assert!(
        !fired(&clean, REFUSE_0xE133_LINKAGE),
        "a linked handoff must NOT fire CC1: {clean}"
    );

    // Non-vacuity: neutering the negated predicate `has_custody_record`
    // renames it to `has_custody_record_NEUTERED`, making
    // `not has_custody_record_NEUTERED` always true — so CC1 FLIPS ON on the
    // linked case (mutation kill).
    let resp = derive_with_rules(
        neutered_rules("has_custody_record"),
        [edb_marker_facts(), conserved_facts()],
    );
    assert!(
        fired(&resp, REFUSE_0xE133_LINKAGE),
        "neutered has_custody_record must flip CC1 ON on the linked case: {resp}"
    );
}

// ---- Family CC2: record without the CUSTODY-RECEIVED leg -----------------------

#[test]
fn cc2_fires_iff_linked_record_lacks_the_received_leg() {
    // Fired case: record r1 linked but never marked custody_received.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("h1", "custody_handoff", "\"yes\""),
            pos("h1", "custody_record_ref", "\"r1\""),
            pos("\"r1\"", "received_post", CUST_MID),
            pos("h1", "handoff_pre", CUST_MID),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE133_RECEIVED_LEG),
        "a linked record without the received leg must fire 0xE133; derived: {fired_case}"
    );

    // Boundary: custody_received present -> CC2 must NOT fire.
    let clean = derive([edb_marker_facts(), conserved_facts()]);
    assert!(
        !fired(&clean, REFUSE_0xE133_RECEIVED_LEG),
        "a fully-legged record must NOT fire CC2: {clean}"
    );

    // Non-vacuity: neutering custody_received must make the clean case FIRE
    // (the leg is unreadable, so conservation is unprovable) — flip.
    let resp = derive_with_rules(
        neutered_rules("custody_received"),
        [edb_marker_facts(), conserved_facts()],
    );
    assert!(
        fired(&resp, REFUSE_0xE133_RECEIVED_LEG),
        "neutered custody_received must fire CC2 on the clean case (flip): {resp}"
    );
}

// ---- Family CC3: broken received->handoff join ---------------------------------

#[test]
fn cc3_fires_iff_handoff_pre_differs_from_received_post() {
    // Fired case: handoff's pre-state leg names a FOREIGN digest, the record's
    // received_post enumerates only CUST_MID -> negation succeeds -> break.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("h1", "custody_handoff", "\"yes\""),
            pos("h1", "custody_record_ref", "\"r1\""),
            pos("h1", "handoff_pre", FOREIGN),
            pos("\"r1\"", "custody_received", "\"yes\""),
            pos("\"r1\"", "received_post", CUST_MID),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE133_JOIN_BREAK),
        "a handoff whose pre-state leg differs from the received post-state must fire 0xE133; derived: {fired_case}"
    );

    // Boundary: handoff_pre == received_post (CUST_MID) -> CC3 must NOT fire.
    let clean = derive([edb_marker_facts(), conserved_facts()]);
    assert!(
        !fired(&clean, REFUSE_0xE133_JOIN_BREAK),
        "the conserved join must NOT fire CC3: {clean}"
    );

    // Non-vacuity: neutering received_post must make the clean case FIRE
    // (the join is unreadable, so conservation is unprovable) — flip.
    let resp = derive_with_rules(
        neutered_rules("received_post"),
        [edb_marker_facts(), conserved_facts()],
    );
    assert!(
        fired(&resp, REFUSE_0xE133_JOIN_BREAK),
        "neutered received_post must fire CC3 on the clean case (flip): {resp}"
    );
}

// ---- Cross-family: an unlegged handoff refuses via CC2 only --------------------

#[test]
fn join_break_is_independent_of_the_linkage_family() {
    // A record with the received leg but a broken join fires CC3, NOT CC1:
    // the linkage itself exists.
    let resp = derive([
        edb_marker_facts(),
        vec![
            pos("h1", "custody_handoff", "\"yes\""),
            pos("h1", "has_custody_record", "\"yes\""),
            pos("h1", "custody_record_ref", "\"r1\""),
            pos("h1", "handoff_pre", FOREIGN),
            pos("\"r1\"", "custody_received", "\"yes\""),
            pos("\"r1\"", "received_post", CUST_MID),
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_0xE133_JOIN_BREAK),
        "a broken-join handoff must fire CC3: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_0xE133_LINKAGE),
        "CC1 must stay silent when the linkage itself exists: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_0xE133_RECEIVED_LEG),
        "CC2 must stay silent when the received leg exists: {resp}"
    );
}

// ---- Fixture-echo guard: the fixture digests must be well-formed ---------------

#[test]
fn fixture_digests_are_canonical_ni_sha512_form() {
    for d in [CUST_PRE, CUST_MID, CUST_POST, FOREIGN] {
        let body = d
            .strip_prefix("ni:///sha-512;")
            .unwrap_or_else(|| panic!("digest must carry the ni:///sha-512; prefix: {d}"));
        assert_eq!(body.len(), 86, "86-char unpadded Base64url body: {d}");
        assert!(
            body.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
            "Base64url alphabet only: {d}"
        );
    }
}
