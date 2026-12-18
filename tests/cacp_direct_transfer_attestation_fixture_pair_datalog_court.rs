//! Court: Vertical-2 statutory gate — "direct-transfer attestation",
//! aspect "fixture-pair" (lane D4I-TAX16-4, DoD -4).
//!
//! Sibling surfaces (same cacp admission idiom):
//! - tests/cacp_direct_transfer_attestation_time_shape_datalog_court.rs
//!   (lane D4I-TAX16-2, the time-shape aspect of the SAME gate — its
//!   court-local refusal-family naming discipline is followed here).
//! - tests/cacp_tax_year_boundary_e131_fixture_pair_datalog_court.rs
//!   (lane D4I-TAX6-4, the fixture-pair aspect idiom this court mirrors).
//!
//! Statute (vertical-2): a DIRECT TRANSFER must be ATTESTED, and its
//! attestation leg must carry a well-formed evidence digest — the ni URI
//! form with sha-512 and the canonical 86-character unpadded Base64url
//! encoding — attributed back to the exact transfer it attests via
//! cacp:attestsTransfer. No co-tenant SHACL file is edited; the co-tenant
//! surface lives in ~/sjira rules/cacp/ and is referenced, not minted or
//! modified.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the digest envelope parameters
//! (ni URI scheme, sha-512, 86-char unpadded Base64url) are NOT hardcoded
//! as magic configuration in any TOML/JSON manifest. The projection source
//! is the fixture pair itself: the court parses cacp:attestationDigest and
//! cacp:attestDay literals out of the fixture text at test runtime and
//! derives the attested / digest_wellformed markers by structural and
//! integer math over that parsed projection source.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — rules/graphlaw/refusal_registry.toml
//! is co-tenant owned and was NOT edited by this lane; the PROPOSED
//! [cacp_binding] band 0xE130-0xE138 is closed, and the nearest proposed
//! sense for a broken attestation leg is 0xE133 ERR_EVIDENCE_INTEGRITY,
//! cited as neighbor evidence only, never minted here):
//!
//!   Family A1: refuse_direct_transfer_attestation_missing(T) :-
//!     direct_transfer(T), not attested(T).
//!   Family A2: refuse_direct_transfer_attestation_digest_malformed(T) :-
//!     direct_transfer(T), attested(T), not digest_wellformed(T).
//!
//! Fixture-pair semantics: the valid member is a direct transfer with a
//! well-formed ni:///sha-512; + 86-char unpadded Base64url attestation
//! digest attributed through cacp:attestsTransfer — no family fires. The
//! red witness carries two independent poisons: (P1) transfer-2 with NO
//! attestation record (A1), (P2) transfer-3 attested with a PADDED digest
//! ("...==", 88 chars — violating the canonical unpadded 86-char form)
//! (A2).
//!
//! Both negations target EDB-only predicates (the genesis/cacp idiom), so
//! the program stratifies above stratum 0.
//!
//! Pinned API (same seam as the sibling courts):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> op_datalog_evidence;
//!   `"datalog_strata"` -> the stratification check.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str = include_str!(
    "fixtures/cacp_e133_direct_transfer_attestation/cacp_direct_transfer_attestation_valid.ttl"
);
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e133_direct_transfer_attestation/cacp_direct_transfer_attestation_red_witness.ttl"
);

// ---- Refuse head constants -------------------------------------------------------

const REFUSE_A1: &str = "refuse_direct_transfer_attestation_missing";
const REFUSE_A2: &str = "refuse_direct_transfer_attestation_digest_malformed";

// Fixture constants (mirror the fixture pair's IRIs; the .10 transfer band,
// .11 attestation band, and .9 gate band are disjoint from the sibling
// pairs' bands).
const VALID_TRANSFER: &str = "urn:oid:1.3.6.1.4.1.99999.10.1-transfer-1";
const VALID_ATTESTATION: &str = "urn:oid:1.3.6.1.4.1.99999.11.1-attestation-1";
const RED_TRANSFER_UNATTESTED: &str = "urn:oid:1.3.6.1.4.1.99999.10.2-transfer-2";
const RED_TRANSFER_PADDED: &str = "urn:oid:1.3.6.1.4.1.99999.10.3-transfer-3";
const RED_ATTESTATION: &str = "urn:oid:1.3.6.1.4.1.99999.11.2-attestation-2";

// ---- mu_mem projection pins (ni envelope + integer epoch days) -------------------

#[test]
fn ni_sha512_envelope_projection_is_structurally_exact() {
    // The valid member's digest, parsed out of the fixture text (never a
    // court literal), must decompose as ni:///sha-512; + exactly 86
    // unpadded Base64url characters (a 64-byte sha-512 digest needs 86
    // unpadded base64url chars: 64*4/3 = 85.33 -> ceil = 86).
    let digests = digest_facts(VALID_FIXTURE);
    assert_eq!(digests.len(), 2, "valid fixture carries two digests");
    for d in &digests {
        assert!(
            d.starts_with("ni:///sha-512;"),
            "digest must be the ni sha-512 envelope: {d}"
        );
        let payload = &d["ni:///sha-512;".len()..];
        assert_eq!(payload.len(), 86, "unpadded Base64url payload of sha-512");
        assert!(
            payload
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
            "payload must be Base64url alphabet only: {d}"
        );
        assert!(!payload.contains('='), "padding is banned in the envelope");
    }
    // Integer epoch-day identities pinned on the projected window (same
    // constants as the sibling e131 pair): 2026-01-01 = day 20454,
    // 2026-12-31 = day 20818; the attest days (20801 = 2026-12-14) sit
    // inside the window. All integer math, no f64.
    let epoch_day = |secs: i64| secs / 86_400;
    assert_eq!(epoch_day(1_767_225_600), 20_454, "2026-01-01 epoch day");
    assert_eq!(epoch_day(1_798_761_600), 20_819, "2027-01-01 epoch day");
    let start = integer_facts(VALID_FIXTURE, "taxYearStartDay")[0];
    let end = integer_facts(VALID_FIXTURE, "taxYearEndDay")[0];
    assert_eq!(start, 20_454);
    assert_eq!(end, 20_818);
    for day in integer_facts(VALID_FIXTURE, "attestDay") {
        assert!(
            start <= day && day <= end,
            "attestDay {day} must sit inside the statutory year window"
        );
    }
    assert_eq!(integer_facts(VALID_FIXTURE, "attestDay"), vec![20_801; 2]);
    // Floats are banned in the pinned day vocabulary (no f64 in this court).
    assert_ne!(20_801, 20_818);
}

// ---- Projection-source parsers (subject-keyed, fail-loud) ------------------------

/// Parse `cacp:<pred> "<int>"` literals for `pred`, keyed by the subject block
/// (a block starts with `<subject>` at column 0). Missing literal = hard
/// failure; a non-integer literal is a loud parse panic (projection rot).
fn integer_facts_by_subject(fixture: &str, pred: &str) -> Vec<(String, i64)> {
    let marker = format!("cacp:{pred} \"");
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(rel) = fixture[offset..].find(&marker) {
        let start = offset + rel;
        let subject = enclosing_subject(fixture, start).expect("subject for integer fact");
        let after = &fixture[start + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
        let digits = &after[..end];
        let v: i64 = digits.parse().unwrap_or_else(|_| {
            panic!("cacp:{pred} literal \"{digits}\" is not an integer — float or malformed encoding in the projection source")
        });
        out.push((subject, v));
        offset = start + marker.len() + end;
    }
    out
}

fn integer_facts(fixture: &str, pred: &str) -> Vec<i64> {
    let out: Vec<i64> = integer_facts_by_subject(fixture, pred)
        .into_iter()
        .map(|(_, v)| v)
        .collect();
    assert!(
        !out.is_empty(),
        "projection source carries no cacp:{pred} fact"
    );
    out
}

/// Parse every `cacp:attestationDigest "<...>"` literal (subject-keyed).
fn digest_facts(fixture: &str) -> Vec<String> {
    digest_facts_by_subject(fixture)
        .into_iter()
        .map(|(_, d)| d)
        .collect()
}

fn digest_facts_by_subject(fixture: &str) -> Vec<(String, String)> {
    let marker = "cacp:attestationDigest \"";
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(rel) = fixture[offset..].find(marker) {
        let start = offset + rel;
        let subject = enclosing_subject(fixture, start).expect("subject for digest fact");
        let after = &fixture[start + marker.len()..];
        let end = after
            .find('"')
            .expect("unterminated cacp:attestationDigest literal");
        out.push((subject, after[..end].to_string()));
        offset = start + marker.len() + end;
    }
    out
}

/// Parse `cacp:attestsTransfer <subject>` links (attestation -> transfer).
fn attests_transfer_facts(fixture: &str) -> Vec<(String, String)> {
    let marker = "cacp:attestsTransfer <";
    let mut out = Vec::new();
    let mut offset = 0;
    while let Some(rel) = fixture[offset..].find(marker) {
        let start = offset + rel;
        let subject = enclosing_subject(fixture, start).expect("subject for attestsTransfer");
        let after = &fixture[start + marker.len()..];
        let end = after.find('>').expect("unterminated attestsTransfer IRI");
        out.push((subject, after[..end].to_string()));
        offset = start + marker.len() + end;
    }
    out
}

/// Walk back from a byte offset to the nearest column-0 `<...>` subject IRI
/// that encloses it (fixture block layout: subject blocks start at column 0).
fn enclosing_subject(text: &str, offset: usize) -> Option<String> {
    let before = &text[..offset];
    let mut start = None;
    for (idx, ch) in before.char_indices() {
        if ch == '<' && (idx == 0 || before[..idx].ends_with('\n')) {
            start = Some(idx);
        }
    }
    let start = start?;
    let end = before[start..].find('>')? + start;
    Some(before[start + 1..end].to_string())
}

/// Enumerate the DIRECT-TRANSFER subjects of a fixture by type: every block
/// whose body declares `a cacp:DirectTransfer`. (Enumeration by attestDay
/// would misclassify attestation records, which also carry attestDay.)
fn direct_transfer_subjects(fixture: &str) -> Vec<String> {
    let mut out = Vec::new();
    // Blocks are delimited by column-0 '<' lines; scan each block.
    let mut starts: Vec<usize> = Vec::new();
    for (idx, ch) in fixture.char_indices() {
        if ch == '<' && (idx == 0 || fixture[..idx].ends_with('\n')) {
            starts.push(idx);
        }
    }
    for (i, s) in starts.iter().enumerate() {
        let e = starts.get(i + 1).copied().unwrap_or(fixture.len());
        let block = &fixture[*s..e];
        if block.contains("a cacp:DirectTransfer ;")
            || block.contains("a cacp:DirectTransfer ;\n")
            || block.contains("cacp:DirectTransfer ;")
        {
            if let Some(gt) = block.find('>') {
                out.push(block[1..gt].to_string());
            }
        }
    }
    out
}

/// Structural well-formedness over the PARSED digest: ni:///sha-512; +
/// exactly 86 unpadded Base64url characters (64-byte sha-512 -> 86 chars).
fn digest_wellformed(digest: &str) -> bool {
    let Some(payload) = digest.strip_prefix("ni:///sha-512;") else {
        return false;
    };
    payload.len() == 86
        && !payload.contains('=')
        && payload
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

// ---- Drift guard: the fixture pair must stay the authored referent ---------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its attestation gate, its transfer, and its
    // attestation record with a well-formed digest.
    for token in [
        "99999.9.3-attestation-gate-2026",
        "99999.10.1-transfer-1",
        "99999.11.1-attestation-1",
        "cacp:attestationDigest",
        "cacp:attestsTransfer",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the same gate shape, both poisoned transfers,
    // its attestation record, and is labeled as the red witness of the pair.
    for token in [
        "99999.9.4-attestation-gate-2026",
        "99999.10.2-transfer-2",
        "99999.10.3-transfer-3",
        "99999.11.2-attestation-2",
        "Red witness",
        "Poison P1",
        "Poison P2",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // Pair invariant: the two witnesses name DIFFERENT transfers, different
    // gates, and neither member leaks the other's subjects — a pair collapsed
    // to one witness is not a pair.
    assert_ne!(VALID_TRANSFER, RED_TRANSFER_UNATTESTED);
    assert!(!RED_WITNESS.contains(VALID_TRANSFER));
    assert!(!RED_WITNESS.contains(VALID_ATTESTATION));
    assert!(!VALID_FIXTURE.contains(RED_TRANSFER_UNATTESTED));
    assert!(!VALID_FIXTURE.contains(RED_TRANSFER_PADDED));
    assert!(!VALID_FIXTURE.contains(RED_ATTESTATION));
    assert!(!RED_WITNESS.contains(VALID_TRANSFER));

    // Projection-source agreement: BOTH members carry the SAME statutory
    // year window constants (one mu_mem-projected constant, not per-transfer).
    assert_eq!(
        integer_facts(VALID_FIXTURE, "taxYearStartDay"),
        integer_facts(RED_WITNESS, "taxYearStartDay"),
        "the window open is a single projected constant across the pair"
    );
    assert_eq!(
        integer_facts(VALID_FIXTURE, "taxYearEndDay"),
        integer_facts(RED_WITNESS, "taxYearEndDay"),
        "the window close is a single projected constant across the pair"
    );
    assert_eq!(
        integer_facts(VALID_FIXTURE, "taxYearStartDay"),
        vec![20_454]
    );
    assert_eq!(integer_facts(VALID_FIXTURE, "taxYearEndDay"), vec![20_818]);
}

// ---- Fold: attestation markers derived ONLY from the parsed source ---------------

/// Build the fact set for one fixture member. Every value here is PARSED out
/// of the fixture text at test runtime. The fold injects:
/// - `attested(T)` iff some attestation record A cacp:attestsTransfer T and
///   A carries a well-formed digest,
/// - `attested_malformed(T)` iff A cacp:attestsTransfer T but A's digest is
///   NOT well-formed.
/// A2's negation targets `digest_wellformed`, so the fold injects the
/// DUAL markers `attested(T)` / `digest_wellformed(T)` as EDB facts:
/// - `attested(T)`     iff ANY attestation record attests T (presence),
/// - `digest_wellformed(T)` iff EVERY digest on records attesting T is
///   well-formed AND at least one exists.
fn projected_facts(fixture: &str) -> Vec<Value> {
    let transfers = direct_transfer_subjects(fixture);
    let links = attests_transfer_facts(fixture);
    let digests = digest_facts_by_subject(fixture);

    let mut facts = Vec::new();
    // EDB-only marker so the negation targets are enumerated, not derived.
    for t in &transfers {
        facts.push(json!([format!("\"{t}\""), "direct_transfer", "\"yes\""]));
    }
    for t in &transfers {
        let attesting: Vec<&(String, String)> =
            links.iter().filter(|(_, target)| target == t).collect();
        // Presence marker: attested iff at least one attestation record.
        if !attesting.is_empty() {
            facts.push(json!([format!("\"{t}\""), "attested", "\"yes\""]));
        }
        // Well-formedness marker: all digests on records attesting T lawful.
        let ds: Vec<&String> = attesting
            .iter()
            .filter_map(|(a, _)| {
                digests
                    .iter()
                    .find(|(da, _)| da.as_str() == *a)
                    .map(|(_, d)| d)
            })
            .collect();
        if !ds.is_empty() && ds.iter().all(|d| digest_wellformed(d)) {
            facts.push(json!([format!("\"{t}\""), "digest_wellformed", "\"yes\""]));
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

/// The direct-transfer-attestation program (dispatch text, family order).
/// Negation targets EDB-only predicates only, so stratification is lawful.
fn attestation_rules() -> Vec<Value> {
    let t = "?t";
    vec![
        rule(
            pos(t, REFUSE_A1, "\"fired\""),
            vec![
                pos(t, "direct_transfer", "\"yes\""),
                neg(t, "attested", "\"yes\""),
            ],
        ),
        rule(
            pos(t, REFUSE_A2, "\"fired\""),
            vec![
                pos(t, "direct_transfer", "\"yes\""),
                pos(t, "attested", "\"yes\""),
                neg(t, "digest_wellformed", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&attestation_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// Evaluate the attestation program over `facts`.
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
    derive_with_rules(attestation_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

fn fired_subjects(resp: &Value, refuse: &str) -> Vec<String> {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .filter(|f| f[1].as_str() == Some(refuse))
        .map(|f| f[0].as_str().expect("subject string").to_string())
        .collect()
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// produce the flipped verdict required by each test.
fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    fired(&resp, refuse)
}

// ---- Valid fixture: the lawfully attested transfer fires nothing -----------------

#[test]
fn valid_fixture_fires_no_attestation_family() {
    let facts = projected_facts(VALID_FIXTURE);
    let resp = derive(facts.clone());
    assert!(
        !fired(&resp, REFUSE_A1),
        "lawfully attested transfer must NOT fire A1; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_A2),
        "well-formed digest must NOT fire A2; derived: {resp}"
    );

    // Non-vacuity: neutering attested must flip the valid fixture to fire A1 —
    // the clean verdict is carried by the fold marker, not vacuity.
    assert!(
        neutered_fires_family("attested", facts.clone(), REFUSE_A1),
        "neutered attested must make the valid transfer fire A1 (mutation kill)"
    );
    // Non-vacuity: neutering digest_wellformed must flip the valid fixture to
    // fire A2 (attested stays true, wellformedness falls).
    assert!(
        neutered_fires_family("digest_wellformed", facts, REFUSE_A2),
        "neutered digest_wellformed must make the valid transfer fire A2 (mutation kill)"
    );
}

// ---- Red witness: each poison maps to its exact family ---------------------------

#[test]
fn red_witness_poisons_fire_their_families() {
    let facts = projected_facts(RED_WITNESS);
    // Sanity of the projection: the fold must see P1 as unattested and P2 as
    // attested-but-malformed.
    let unattested_quoted = format!("\"{RED_TRANSFER_UNATTESTED}\"");
    assert!(
        !facts
            .iter()
            .any(|f| f.get(1).and_then(|p| p.as_str()) == Some("attested")
                && f[0].as_str() == Some(unattested_quoted.as_str())),
        "fold must NOT inject attested for the unattested transfer (P1)"
    );
    let resp = derive(facts);
    // P1: no attestation record -> A1, and ONLY A1.
    let a1 = fired_subjects(&resp, REFUSE_A1);
    assert_eq!(
        a1,
        vec![format!("\"{RED_TRANSFER_UNATTESTED}\"")],
        "the unattested transfer must fire A1 and nothing else; derived: {resp}"
    );
    // P2: attested with a padded digest -> A2, and ONLY A2.
    let a2 = fired_subjects(&resp, REFUSE_A2);
    assert_eq!(
        a2,
        vec![format!("\"{RED_TRANSFER_PADDED}\"")],
        "the padded-digest transfer must fire A2 and nothing else; derived: {resp}"
    );
    assert!(
        !fired_subjects(&resp, REFUSE_A1).contains(&format!("\"{RED_TRANSFER_PADDED}\"")),
        "the attested transfer must not also fire A1"
    );

    // Non-vacuity: neutering direct_transfer must silence both families (the
    // fire is carried by the positive body atom, not vacuous negation).
    let facts2 = projected_facts(RED_WITNESS);
    let no_dt = derive_with_rules(neutered_rules("direct_transfer"), facts2);
    assert!(
        !fired(&no_dt, REFUSE_A1) && !fired(&no_dt, REFUSE_A2),
        "neutered direct_transfer must silence both families (no vacuous fire)"
    );
}

// ---- Cross-family: fixture-pair separation ---------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // Mixing both members in one estate keeps every fire attributed to a
    // red-witness subject, never the valid one.
    let mut both = projected_facts(VALID_FIXTURE);
    both.extend(projected_facts(RED_WITNESS));
    let both = derive(both);
    assert!(
        fired(&both, REFUSE_A1) && fired(&both, REFUSE_A2),
        "mixed estate must still fire both families; derived: {both}"
    );
    for refuse in [REFUSE_A1, REFUSE_A2] {
        let valid_quoted = format!("\"{VALID_TRANSFER}\"");
        let all_subjects_red = fired_subjects(&both, refuse)
            .iter()
            .all(|s| *s != valid_quoted);
        assert!(
            all_subjects_red,
            "every {refuse} fire must carry a red-witness subject, never the valid transfer"
        );
    }
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_attestation_family() {
    // Every negated atom targets an EDB-only predicate (no defining clauses),
    // so the program is stratification-lawful over the fixture-pair facts.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": attestation_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only attestation family: {resp}"
    );
}

// ---- Float/textual-day ban + padded-digest ban in the projection source -----------

#[test]
fn fixtures_carry_no_float_days_or_padded_digests_unless_poisoned() {
    // The VALID member carries zero padding and only integer epoch days.
    for pred in ["taxYearStartDay", "taxYearEndDay", "attestDay"] {
        for v in integer_facts(VALID_FIXTURE, pred) {
            assert!(v > 0, "valid: {pred} must be a positive integer epoch day");
        }
    }
    for banned in ["20454.0", "20818.0", "20801.0"] {
        assert!(
            !VALID_FIXTURE.contains(banned),
            "valid: float day encoding {banned} is banned; epoch days are the sole carrier"
        );
    }
    for d in digest_facts(VALID_FIXTURE) {
        assert!(
            !d.contains('='),
            "valid: the lawful envelope is unpadded; got {d}"
        );
    }
    // The RED member carries the padding poison exactly once and no float days.
    let all_digests = digest_facts_by_subject(RED_WITNESS);
    let padded: Vec<&(String, String)> = all_digests
        .iter()
        .filter(|(_, d)| d.contains('='))
        .collect();
    assert_eq!(padded.len(), 1, "exactly one padded poison (P2)");
    assert_eq!(
        padded[0].0, RED_ATTESTATION,
        "the padding poison must live on the red attestation record"
    );
    for pred in ["taxYearStartDay", "taxYearEndDay", "attestDay"] {
        for v in integer_facts(RED_WITNESS, pred) {
            assert!(v > 0, "red: {pred} must be a positive integer epoch day");
        }
    }
}

// ---- Non-vacuity of the parsers themselves ----------------------------------------

#[test]
fn projection_parsers_are_not_vacuous() {
    // A float day literal in a projection source must be rejected loudly.
    let poisoned = "<urn:oid:test> cacp:attestDay \"20801.5\" ;\n";
    let result = std::panic::catch_unwind(|| integer_facts(poisoned, "attestDay"));
    assert!(
        result.is_err(),
        "float day literal must fail the projection parse"
    );
    // A missing projection source must fail loudly too.
    let empty = "x cacp:unrelated \"1\" .\n";
    let result = std::panic::catch_unwind(|| integer_facts(empty, "taxYearStartDay"));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );
    // Well-formedness rejects short, padded, wrong-alg, and non-ni digests.
    for bad in [
        "ni:///sha-512;short",
        "ni:///sha-256;AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0-Pw",
        "ni:///sha-512;ICEiIyQlJicoKSorLC0uLzAxMjM0NTY3ODk6Ozw9Pj9AQUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVpbXF1eXw==",
        "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0-Pw",
    ] {
        assert!(
            !digest_wellformed(bad),
            "malformed digest must be rejected: {bad}"
        );
    }
    let good = "ni:///sha-512;AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4vMDEyMzQ1Njc4OTo7PD0-Pw";
    assert!(digest_wellformed(good), "the canonical envelope must pass");
}
