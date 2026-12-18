//! Court: Vertical-2 statutory gate "custodian ingestion", aspect
//! fixture-pair (lane D4I-TAX15-4, DoD -4). All files in this lane are NEW
//! disjoint files (fixtures dir + this court); no co-tenant file was edited.
//!
//! Sibling surfaces (same cacp admission idiom): the time-shape aspect lives
//! in tests/cacp_custodian_ingestion_time_shape.dl (lane D4I-TAX15-2) and its
//! court tests/cacp_custodian_ingestion_time_shape_datalog_court.rs (co-tenant
//! lane property; not consumed here). Here the fixture pair lives
//! graphlaw-side under tests/fixtures/cacp_custodian_ingestion/ because
//! ~/sjira rules/cacp/ is co-tenant property this lane must not touch, and
//! this court consumes the fixture pair as facts through the datalog seam
//! (same idiom as tests/cacp_bank_trace_sha512_e595_fixture_pair_datalog_court.rs,
//! lane D4I-TAX9-4, and tests/cacp_integer_cent_conservation_e593_fixture_pair_datalog_court.rs).
//!
//! Family (datalog transcription of the custodian-ingestion gate clauses;
//! refusal codes 0xE10F HARDWARE_CUSTODY_REQUIRED and 0xE592
//! CUSTODY_OR_POOLING_PROHIBITED are REFERENCED, not minted — no
//! refusal_registry row is claimed by this lane):
//!
//!   R1: refuse_custodian_ingestion_time_shape_missing(L) :-
//!     custodian_ingestion_record(L), not contemporaneous(L).
//!   R2: refuse_custodian_ingestion_time_shape_out_of_band(L) :-
//!     custodian_ingestion_record(L), time_shape(L, S),
//!     not shape_in_band(S).
//!   R3: refuse_custodian_ingestion_unanchored_ingested_leg(L) :-
//!     custodian_ingestion_record(L), not join_marked(L).
//!
//! Fixture-pair semantics: the valid fixture's ingested leg is
//! contemporaneous with its custody pre-state anchor (|gap| = 1e9 ns <= the
//! projected ingestion_window_ns), time-shaped by an IRI inside the
//! co-tenant sjira ingest-quarantine band urn:oid:1.3.6.1.4.1.99999.1.*, and
//! join-marked to the anchor it ingests — no family fires. The red witness
//! carries three independent poisons: (P1) non-contemporaneous ingest with
//! no contemporaneous marker (R1), (P2) out-of-band shape IRI (R2), (P3)
//! ingested leg with no join marker (R3).
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs).
//!
//! mu_mem projection source (zero-trusted-disk RFC-L1BB-0000): the
//! ingestion_window_ns numeric bound is projected by the host (spec'd, not
//! hardcoded — see the sibling time-shape fixture .dl). Digest constants are
//! the 86-char unpadded Base64url sha-512 strings projected from the
//! include_str!'d fixture bytes (minted once with `openssl dgst -sha512
//! -binary | base64 | tr '+/' '-_' | tr -d '='` over the exact UTF-8 payload
//! bytes named in the fixture headers); they are NEVER stored in a TOML/JSON
//! manifest. The court pins them via the drift guard against the fixture
//! text, not against any flat-file store.
//!
//! Transcription note (fail-honest): the rule text above is the
//! transcription source; the fixture pair under tests/fixtures/ is the
//! authored referent loaded via include_str! with a drift guard. The
//! fire-iff + neutered-predicate mutant controls carry the non-vacuity
//! burden. Documented rewrites (semantics-preserving, forced by the strictly
//! 3-ary `[s, p, o]` atom form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - the contemporaneity arithmetic lives in the host projection, not in the
//!   datalog program, which sees only projected EDB facts (marker
//!   `contemporaneous` is injected only where the fixture's projected gap
//!   lands inside the window; the red-witness control never injects it).
//! - the in-band test lives in the host projection (marker `shape_in_band`
//!   injected only for shape IRIs under urn:oid:1.3.6.1.4.1.99999.1.*).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_custodian_ingestion/cacp_custodian_ingestion_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_custodian_ingestion/cacp_custodian_ingestion_red_witness.ttl");

// ---- Refuse head constants (referenced families, no registry row minted) ----

const REFUSE_R1: &str = "refuse_custodian_ingestion_time_shape_missing";
const REFUSE_R2: &str = "refuse_custodian_ingestion_time_shape_out_of_band";
const REFUSE_R3: &str = "refuse_custodian_ingestion_unanchored_ingested_leg";

// Fixture constants (mirror the fixture pair's IRIs; band .1.*, gate
// namespace .47.* — .46.* is the 0xE595 sibling's, .1.* short forms are the
// co-tenant sjira ingest-quarantine shape band).
const VALID_ANCHOR: &str = "\"urn:oid:1.3.6.1.4.1.99999.47.1-anchor-1\"";
const VALID_INGESTED: &str = "\"urn:oid:1.3.6.1.4.1.99999.47.2-ingested-1\"";
const VALID_SHAPE: &str = "\"urn:oid:1.3.6.1.4.1.99999.1.1-shape-2\"";
const RED_ANCHOR: &str = "\"urn:oid:1.3.6.1.4.1.99999.47.1-anchor-2\"";
const RED_INGESTED: &str = "\"urn:oid:1.3.6.1.4.1.99999.47.2-ingested-2\"";
const RED_SHAPE_OUT: &str = "\"urn:oid:1.3.6.1.4.1.99999.200.1-shape-x\"";

// Canonical digests (86-char unpadded Base64url sha-512, mu_mem-projected
// from the fixture payloads — see the module header).
const CI_ANCHOR_A: &str = "ni:///sha-512;hzmZUFAudic-JxXUOJ5nR-DT4TTcCR8SkyUEtSPS1NiFJM5XPFg9SvqdNTnPuVeTR4lg1xqkUCnsUdaN8ohG2A";
const CI_ANCHOR_B: &str = "ni:///sha-512;hd_ybwDc3ur7zSk-5Sn9EwdFvyNRKpK7q1qjjd7BACYPRWIxE41mo4rxqgmAGJyJylSbRHB5fK_-wuyYLTsIYw";

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture uses the `oid:` prefix for urn:oid:1.3.6.1.4.1.99999.
    // and names its anchor/ingested/shape subjects, carries the
    // contemporaneity + join + in-band shape, and the canonical digest
    // un-padded.
    assert!(
        VALID_FIXTURE.contains("@prefix oid:  <urn:oid:1.3.6.1.4.1.99999.> ."),
        "valid fixture must bind oid: to urn:oid:1.3.6.1.4.1.99999."
    );
    for token in [
        "oid:47.1-anchor-1",
        "oid:47.2-ingested-1",
        "oid:1.1-shape-2",
        "cacp:contemporaneousWith",
        "cacp:joinMarkedTo",
        "cacp:timeShape",
        CI_ANCHOR_A,
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must carry {token}"
        );
    }
    // Pair invariant: neither padded form appears in the valid fixture.
    assert!(!VALID_FIXTURE.contains(&format!("{CI_ANCHOR_A}==")));

    // The red witness carries all three poisons and is labeled as the red
    // witness of the pair.
    assert!(
        RED_WITNESS.contains("@prefix oid:  <urn:oid:1.3.6.1.4.1.99999.> ."),
        "red witness must bind oid: to urn:oid:1.3.6.1.4.1.99999."
    );
    for token in [
        "oid:47.1-anchor-2",
        "oid:47.2-ingested-2",
        "oid:200.1-shape-x",
        "Red witness",
        "Poison P1",
        "Poison P2",
        "Poison P3",
        CI_ANCHOR_B,
    ] {
        assert!(
            RED_WITNESS.contains(token),
            "red witness must carry {token}"
        );
    }
    // Pair invariant: the two witnesses name DIFFERENT subjects — a pair
    // collapsed to one witness is not a pair.
    assert_ne!(VALID_INGESTED, RED_INGESTED);
    assert!(!VALID_FIXTURE.contains("ingested-2"));
    assert!(!RED_WITNESS.contains("ingested-1"));
    // Pair invariant: no padded digest form appears in either member.
    assert!(!RED_WITNESS.contains(&format!("{CI_ANCHOR_B}==")));
}

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

/// The custodian-ingestion program (dispatch text, family order). Every
/// negated atom targets an EDB-only predicate (`contemporaneous`,
/// `shape_in_band`, `join_marked` — no defining clauses), so stratification
/// is lawful. Binary `time_shape(L, S)` is transcribed as
/// `[L, time_shape, S]` (genesis 3-ary rewrite).
fn custodian_ingestion_rules() -> Vec<Value> {
    let l = "?l";
    let s = "?s";
    vec![
        rule(
            pos(l, REFUSE_R1, "\"fired\""),
            vec![
                pos(l, "custodian_ingestion_record", "\"yes\""),
                neg(l, "contemporaneous", "\"yes\""),
            ],
        ),
        rule(
            pos(l, REFUSE_R2, "\"fired\""),
            vec![
                pos(l, "custodian_ingestion_record", "\"yes\""),
                pos(l, "time_shape", s),
                neg(s, "shape_in_band", "\"yes\""),
            ],
        ),
        rule(
            pos(l, REFUSE_R3, "\"fired\""),
            vec![
                pos(l, "custodian_ingestion_record", "\"yes\""),
                neg(l, "join_marked", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&custodian_ingestion_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived.
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("contemporaneous", "is", "edb-only"),
        pos("shape_in_band", "is", "edb-only"),
        pos("join_marked", "is", "edb-only"),
    ]
}

/// Facts transcribed from the VALID fixture: the ingested leg is
/// contemporaneous (gap 1e9 ns <= projected window), its shape IRI is in
/// band, and it IS join-marked to the anchor it ingests.
fn valid_fixture_facts() -> Vec<Value> {
    vec![
        pos(VALID_INGESTED, "custodian_ingestion_record", "\"yes\""),
        pos(VALID_INGESTED, "contemporaneous", "\"yes\""),
        pos(VALID_INGESTED, "time_shape", VALID_SHAPE),
        pos(VALID_SHAPE, "shape_in_band", "\"yes\""),
        pos(VALID_INGESTED, "join_marked", "\"yes\""),
        pos(VALID_ANCHOR, "custody_anchor", "\"yes\""),
    ]
}

/// Facts transcribed from the RED witness (poisons P1 + P2 + P3): no
/// contemporaneous marker (gap 9e12 ns >> projected window), the shape IRI
/// is out of band (no shape_in_band marker), and no join marker exists.
fn red_witness_facts() -> Vec<Value> {
    vec![
        pos(RED_INGESTED, "custodian_ingestion_record", "\"yes\""),
        // no contemporaneous(RED_INGESTED) — P1 poison (R1)
        pos(RED_INGESTED, "time_shape", RED_SHAPE_OUT),
        // no shape_in_band(RED_SHAPE_OUT) — P2 poison (R2)
        // no join_marked(RED_INGESTED) — P3 poison (R3)
        pos(RED_ANCHOR, "custody_anchor", "\"yes\""),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the custodian-ingestion program over `facts`; return derived facts.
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
    derive_with_rules(custodian_ingestion_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// produce the flipped verdict required by each test — proving each family's
/// fire is carried by the transcribed body, not by vacuous negation-as-failure.
fn neutered_fires_family(predicate: &str, facts: Vec<Vec<Value>>, refuse: &str) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    fired(&resp, refuse)
}

// ---- Valid fixture: the lawful pair member fires nothing --------------------

#[test]
fn valid_fixture_fires_no_custodian_ingestion_family() {
    let resp = derive([edb_marker_facts(), valid_fixture_facts()]);
    assert!(
        !fired(&resp, REFUSE_R1),
        "contemporaneous ingested leg must NOT fire R1; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R2),
        "in-band shape must NOT fire R2; derived: {resp}"
    );
    assert!(
        !fired(&resp, REFUSE_R3),
        "join-marked ingested leg must NOT fire R3; derived: {resp}"
    );

    // Non-vacuity: neutering the contemporaneous marker must flip the valid
    // leg to fire R1 — the clean verdict is carried by the marker, not
    // vacuity.
    assert!(
        neutered_fires_family(
            "contemporaneous",
            vec![edb_marker_facts(), valid_fixture_facts()],
            REFUSE_R1,
        ),
        "neutered contemporaneous must make the valid leg fire R1 (mutation kill)"
    );
    // Non-vacuity: neutering shape_in_band must flip R2.
    assert!(
        neutered_fires_family(
            "shape_in_band",
            vec![edb_marker_facts(), valid_fixture_facts()],
            REFUSE_R2,
        ),
        "neutered shape_in_band must make the in-band leg fire R2 (mutation kill)"
    );
    // Non-vacuity: neutering join_marked must flip R3.
    assert!(
        neutered_fires_family(
            "join_marked",
            vec![edb_marker_facts(), valid_fixture_facts()],
            REFUSE_R3,
        ),
        "neutered join_marked must make the join-marked leg fire R3 (mutation kill)"
    );
}

// ---- Red witness: each poison maps to its exact family -------------------------

#[test]
fn red_witness_poisons_fire_their_families() {
    let resp = derive([edb_marker_facts(), red_witness_facts()]);
    // P1: non-contemporaneous ingest -> R1.
    assert!(
        fired(&resp, REFUSE_R1),
        "non-contemporaneous poison must fire R1; derived: {resp}"
    );
    // P2: out-of-band shape IRI -> R2.
    assert!(
        fired(&resp, REFUSE_R2),
        "out-of-band shape poison must fire R2; derived: {resp}"
    );
    // P3: unanchored ingested leg -> R3.
    assert!(
        fired(&resp, REFUSE_R3),
        "unanchored ingested leg must fire R3; derived: {resp}"
    );

    // Non-vacuity: neutering custodian_ingestion_record must silence every
    // family (each fire is carried by the record body atom, not vacuous
    // negation). Note: the neuter renames the predicate in BOTH the record
    // body atom and the negated-marker bodies is NOT needed — the record
    // predicate appears only as a positive body atom.
    let no_record = derive_with_rules(
        neutered_rules("custodian_ingestion_record"),
        [edb_marker_facts(), red_witness_facts()],
    );
    assert!(
        !fired(&no_record, REFUSE_R1)
            && !fired(&no_record, REFUSE_R2)
            && !fired(&no_record, REFUSE_R3),
        "neutered custodian_ingestion_record must silence all three families (no vacuous fire)"
    );
}

// ---- Cross-family: fixture-pair separation -------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // The pair invariant, evaluated as facts: the valid member is silent
    // under the whole family; the red member fires all three; and mixing
    // both members in one estate keeps every fire attributed to a red
    // subject — the valid ingested leg never appears in a refuse head.
    let both = derive([
        edb_marker_facts(),
        valid_fixture_facts(),
        red_witness_facts(),
    ]);
    assert!(
        fired(&both, REFUSE_R1) && fired(&both, REFUSE_R2) && fired(&both, REFUSE_R3),
        "mixed estate must still fire all three families; derived: {both}"
    );
    for refuse in [REFUSE_R1, REFUSE_R2, REFUSE_R3] {
        let all_subjects_red = both["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .filter(|f| f[1].as_str() == Some(refuse))
            .all(|f| f[0].as_str() == Some(RED_INGESTED));
        assert!(
            all_subjects_red,
            "every {refuse} fire in the mixed estate must name the RED ingested leg only"
        );
    }
    // The valid leg never fires any family even mixed with the red estate.
    let any_valid_fire = both["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| {
            f[0].as_str() == Some(VALID_INGESTED)
                && f[1].as_str().is_some_and(|p| p.starts_with("refuse_"))
        });
    assert!(
        !any_valid_fire,
        "valid ingested leg must never appear in a refuse head"
    );
}

// ---- Digest drift guard ---------------------------------------------------------

/// The two canonical content anchors in the fixtures must equal the
/// mu_mem-projected constants exactly (86-char unpadded Base64url sha-512;
/// ni:///sha-512 form; no padding `=` may ever appear).
#[test]
fn fixture_digests_match_projected_constants() {
    assert!(VALID_FIXTURE.contains(CI_ANCHOR_A));
    assert!(RED_WITNESS.contains(CI_ANCHOR_B));
    for d in [CI_ANCHOR_A, CI_ANCHOR_B] {
        assert!(d.starts_with("ni:///sha-512;"));
        let b64 = d.strip_prefix("ni:///sha-512;").expect("prefix");
        assert_eq!(b64.len(), 86, "unpadded sha-512 base64url is 86 chars");
        assert!(!b64.contains('='));
        assert!(!b64.contains('+'));
        assert!(!b64.contains('/'));
    }
    // The fixture payload text quoted in each fixture is exactly the payload
    // whose sha-512 the constant mints (byte-exact: the trailing newline is
    // stored in the TTL as the two-char escape `\n`).
    let payload_a = "custodian-ingestion artifact payload A (lane D4I-TAX15-4, valid member): custody anchor urn:oid:1.3.6.1.4.1.99999.47.5-anchor-1 ingests this artifact contemporaneously within the projected window.\\n";
    let payload_b = "custodian-ingestion artifact payload B (lane D4I-TAX15-4, red member): custody anchor urn:oid:1.3.6.1.4.1.99999.47.5-anchor-2 ingests this artifact outside the projected contemporaneity window and without a lawful join.\\n";
    assert!(
        VALID_FIXTURE.contains(payload_a),
        "valid fixture must quote payload A verbatim"
    );
    assert!(
        RED_WITNESS.contains(payload_b),
        "red witness must quote payload B verbatim"
    );
}
