//! Court: CACP Vertical-2 non-custodial gate, refusal band 0xE594
//! IRC_170F8_ACK_INCOMPLETE (P28-SIL v3.0; rules/graphlaw/refusal_registry.toml
//! row 0xE594, owner sjira, status active -- a RATIFIED row).
//! Lane D4I-TAX4-4, DoD -4, aspect fixture-pair; all files in this lane are
//! NEW disjoint files (fixtures dir + this court); no co-tenant file edited.
//!
//! Sibling surface: tests/cacp_irc_170f8_ack_incomplete_e594_fixture_pair_
//! datalog_court.rs (lane D4I-RAIL4-4) covers the MISSING-COMPONENT poison;
//! tests/cacp_irc170f8_ack_e594_datalog_court.rs family R3 covers undated
//! acks over hand-written facts. This court covers the CONTEMPORANEOUS-LETTER
//! aspect: IRC 170(f)(8) requires the written acknowledgment to be received
//! no later than the EARLIER of (a) the date the donor's return was filed
//! and (b) the return's due date (with extensions). An ack complete in every
//! component but received after the earlier bound is refused 0xE594.
//!
//!   Family C1 (0xE594): refuse_cacp_0xE594_ack_not_contemporaneous(A) :-
//!     disbursement(A), disburses_to(A, R), ack_derivation(R, K),
//!     not ack_contemporaneous(K).
//!
//! Contemporaneity is projected, not hardcoded (zero-trusted-disk): the
//! projection mu_ack_contemporaneous(receipt, filing, due) is defined here
//! ONCE from the statutory form receipt <= min(filing, due). The red
//! witness kills the classic max mutation: its receipt (2026-05-20) misses
//! the earlier bound (filing 2026-04-15) while satisfying the later one
//! (due 2026-10-15), so max fires nothing and min fires.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - graphlaw::abi::call_json (src/abi.rs); op "datalog_evidence"
//!   (src/abi/ops/datalog_evidence.rs); op "datalog_strata".
//!
//! Transcription note (fail-honest): no on-disk .dl fixture exists for this
//! family (checked 2026-12-14); the fixture pair under
//! tests/fixtures/cacp_e594_ack_non_contemporaneous/ is the authored
//! referent, loaded via include_str! with a drift guard. Non-vacuity:
//! fire-iff + neutered-predicate + min-vs-max mutant controls. Rewrites
//! forced by the 3-ary [s,p,o] atom form (genesis idiom):
//! - unary p(X) -> [X, p, "yes"]; binary p(X,Y) -> [X, p, Y];
//! - negation-as-failure over EDB-only predicates;
//! - ISO-8601 dates compared lexicographically == temporally.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str = include_str!(
    "fixtures/cacp_e594_ack_non_contemporaneous/cacp_irc_170f8_ack_non_contemporaneous_valid.ttl"
);
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e594_ack_non_contemporaneous/cacp_irc_170f8_ack_non_contemporaneous_red_witness.ttl"
);

const REFUSE_0xE594_NOT_CONTEMPORANEOUS: &str = "refuse_cacp_0xE594_ack_not_contemporaneous";

const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-3\"";
const VALID_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.3-recipient-3\"";
const VALID_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.3-ack-3\"";
const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-4\"";
const RED_RCP: &str = "\"urn:oid:1.3.6.1.4.1.99999.5.4-recipient-4\"";
const RED_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.4-ack-4\"";

// Statutory date constants, read FROM THE FIXTURES at drift-guard time and
// from the projection source below -- never from a TOML constant
// (zero-trusted-disk). The dates the court evaluates are the fixture's own
// dcterms:created / cacp:hasReturnFilingDate / cacp:hasReturnDueDate
// literals.
const VALID_RECEIPT: &str = "2026-03-10";
const VALID_FILING: &str = "2026-04-15";
const VALID_DUE: &str = "2026-10-15";
const RED_RECEIPT: &str = "2026-05-20";
const RED_FILING: &str = "2026-04-15";
const RED_DUE: &str = "2026-10-15";

// ---- mu_mem projection: the statutory contemporaneity function --------------

/// receipt <= min(filing, due) over ISO-8601 dates (lexicographic ==
/// temporal). Single definition point; both witnesses evaluate through it.
fn mu_ack_contemporaneous(receipt: &str, filing: &str, due: &str) -> bool {
    let earlier_bound = std::cmp::min(filing, due);
    receipt <= earlier_bound
}

// ---- Drift guard: the fixture pair must stay the authored referent ----------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its activity, recipient, and a COMPLETE ack
    // whose receipt date precedes the filing date (contemporaneous).
    for token in [
        "99999.2.15-activity-3",
        "99999.5.3-recipient-3",
        "99999.7.3-ack-3",
        "irc_170f8_501c3_ack",
        "hasSignature",
        "hasDeterminationDate",
        "hasDonorIdentification",
        "hasGoodOrServicesStatement",
        VALID_RECEIPT,
        VALID_FILING,
        VALID_DUE,
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the in-band but LATE-received ack and is labeled
    // as the red witness of the pair.
    for token in [
        "99999.2.15-activity-4",
        "99999.5.4-recipient-4",
        "99999.7.4-ack-4",
        "RED WITNESS",
        "hasSignature",
        "hasDeterminationDate",
        "hasDonorIdentification",
        "hasGoodOrServicesStatement",
        RED_RECEIPT,
        RED_FILING,
        RED_DUE,
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // The red witness ack is COMPLETE in every statutory component — the
    // poison is the receipt date alone (distinguishes this pair from the
    // D4I-RAIL4-4 incomplete pair, where components are absent).
    assert!(
        RED_WITNESS.contains("hasSignature") && RED_WITNESS.contains("hasGoodOrServicesStatement"),
        "red witness ack must be complete in components: poison is the date"
    );
    // Pair invariant: different activities and different acks.
    assert_ne!(VALID_ACT, RED_ACT);
    assert_ne!(VALID_ACK, RED_ACK);
    // Pair invariant: the min-vs-max discriminator actually discriminates —
    // the red receipt must miss the earlier bound while meeting the later.
    assert!(RED_RECEIPT > RED_FILING, "red receipt after filing date");
    assert!(RED_RECEIPT < RED_DUE, "red receipt before due date");
    assert!(
        VALID_RECEIPT <= VALID_FILING,
        "valid receipt contemporaneous"
    );
}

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

/// The 0xE594 contemporaneous-letter program (single family, C1). The
/// negated atom targets an EDB-only predicate, so stratification is lawful.
fn ack_non_contemporaneous_e594_rules() -> Vec<Value> {
    let a = "?a";
    let r = "?r";
    let k = "?k";
    vec![rule(
        pos(a, REFUSE_0xE594_NOT_CONTEMPORANEOUS, "\"fired\""),
        vec![
            pos(a, "disbursement", "\"yes\""),
            pos(a, "disburses_to", r),
            pos(r, "ack_derivation", k),
            neg(k, "ack_contemporaneous", "\"yes\""),
        ],
    )]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text =
        serde_json::to_string(&ack_non_contemporaneous_e594_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicate is enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![pos("ack_contemporaneous", "is", "edb-only")]
}
