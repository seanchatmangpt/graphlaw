//! Court: CACP NTE PER-LOAD RATE CONFIRMATION — the Vertical-1 gate
//! datalog-rule aspect for the per-load (0xE142) family (lane D3I-DEEP38,
//! DoD -3), mirroring the sibling idiom
//! (tests/cacp_dispatch_export_ingestion_datalog_court.rs ->
//! tests/cacp_datalog_court.rs -> tests/genesis_datalog_court.rs).
//!
//! Family (PROPOSED code 0xE142, disclosed in the lane-unique shape
//! /Users/sac/sjira/rules/cacp/cacp_nte_perload_rate_confirmation.shacl.ttl
//! NPR-01..04 and court 185; proposed = true, pending operator ratification
//! — no ratified sense is renumbered):
//!
//!   Family PL-1 (0xE142): refuse_cacp_0xE142_plaintext_rate(A) :-
//!     rate_confirmation(A), not ni_digest(A).
//!   Family PL-2 (0xE142): refuse_cacp_0xE142_confirmation_without_load(A) :-
//!     rate_confirmation(A), not perload_ref(A).
//!   Family PL-3 (0xE142): refuse_cacp_0xE142_rate_not_derived(A) :-
//!     rate_confirmation(A), not derived_from(A).
//!   Family PL-4 (0xE142): refuse_cacp_0xE142_load_without_confirmation(L) :-
//!     load_dispatch(L), not confirmed(L).
//!
//! Semantics (NTE = Not-To-Exceed): a per-load rate confirmation is lawful
//! to actuate only when (PL-1) its rate material is an ni:///sha-512; digest
//! — never plaintext (NPR-02); (PL-2) it REFERENCES exactly its one
//! confirmed load-dispatch-record — the per-load scope law (NPR-03);
//! (PL-3) the confirmed rate is DERIVED from the NTE rate basis through
//! exactly one prov:wasDerivedFrom edge — never asserted self-standing
//! (NPR-04); (PL-4) EVERY load-dispatch-record is covered by a referencing
//! rate-confirmation — transport actuation with no per-load confirmation is
//! refused (red-witness R4). PL-1..PL-4 are negation-as-failure over
//! EDB-only predicates (`ni_digest`, `perload_ref`, `derived_from`,
//! `confirmed` — no defining clauses), the genesis/cacp idiom; the
//! stratification check is exercised below.
//!
//! Pinned APIs (same seam as
//! tests/cacp_dispatch_export_ingestion_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Authored sources (fail-honest reads): the shape
//! rules/cacp/cacp_nte_perload_rate_confirmation.shacl.ttl and the fixture
//! pair rules/cacp/fixtures/cacp_nte_perload_rate_confirmation_{valid,
//! red_witness}.ttl are READ here (pinned in Leg 0); they are co-tenant
//! owned (lanes D3I-T6-4/D3I-T6-6) and never edited by this lane.
//!
//! Transcription note (same house rules as the sibling courts, forced by the
//! strictly 3-ary `[s, p, o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.
//! - fire-iff and neutered-predicate mutant controls carry the non-vacuity
//!   burden (a court that cannot flip is FAIL).
//!
//! FILE COLLISION DISCLOSURE: sibling lanes landed the 0xE13A
//! dispatch-export-ingestion family and the 0xE141
//! cacp_nte_rate_confirmation family in this directory; this court is the
//! lane-unique per-load NTE rate-confirmation family (0xE142), disjoint
//! content. The coordinator owns the authoritative `cargo test` run (lane is
//! build-prohibited).

use graphlaw::abi::call_json;
use serde_json::{Value, json};
use std::fs;

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_PLAINTEXT: &str = "refuse_cacp_0xE142_plaintext_rate";
const REFUSE_UNLINKED: &str = "refuse_cacp_0xE142_confirmation_without_load";
const REFUSE_UNDERIVED: &str = "refuse_cacp_0xE142_rate_not_derived";
const REFUSE_NO_COVERAGE: &str = "refuse_cacp_0xE142_load_without_confirmation";

// ---- Authored sources (fail-honest reads) ------------------------------------

const SHAPE_PATH: &str = "/Users/sac/sjira/rules/cacp/cacp_nte_perload_rate_confirmation.shacl.ttl";
const FIXTURE_VALID: &str =
    "/Users/sac/sjira/rules/cacp/fixtures/cacp_nte_perload_rate_confirmation_valid.ttl";
const FIXTURE_RED: &str =
    "/Users/sac/sjira/rules/cacp/fixtures/cacp_nte_perload_rate_confirmation_red_witness.ttl";

// Valid-fixture subject constants (1:1 with the TTL).
const BASIS_L77: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:nte-rate-basis-load-77\"";
const LOAD_L77: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:load-dispatch-load-77\"";
const CONF_L77: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:rate-confirmation-load-77\"";

// Red-witness subject constants (1:1 with the TTL).
const CONF_R901: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:rate-conf-r901\"";
const LOAD_R902: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:load-dispatch-r902\"";

// The 3 documented preimage->digest bindings (verified byte-exact in Leg 3).
const DIGEST_BASIS_L77: &str =
    "fwiFngHYGQsU9QfUKVkNOB0rnproS3exVKM47CJIfvXwP68dr44yQm_CGxvZI-6M65UTHrneYlwXO7rGJ1wlFA";
const DIGEST_LOAD_L77: &str =
    "rK_pJpfuWl57NDlsMU8Q7Th-31zgyuSrHQ8ITuQrVphbBZIZs6KjkB-O0bXo1HapJZcMEU6yisyYurXzmikVnw";
const DIGEST_CONF_L77: &str =
    "_kUEWU9b5UCMxB_LIusOS3Kwf-ivXbHKkiPV5Pon_aEAliFesXkjZhpOlXB_V91bHVpehW2JffQ75gSwdY4tqw";

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) -------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn read(p: &str) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("authored source must be readable: {p}: {e}"))
}

// ---- The per-load rate-confirmation program (transcribed rule text) -----------

/// The 4-family program. Negation in PL-1..PL-4 targets EDB-only predicates
/// (no defining clauses), so stratification is lawful.
fn perload_rules() -> Vec<Value> {
    let a = "?a";
    let l = "?l";
    vec![
        // Family PL-1 (NPR-02): refuse_plaintext(A) :- rate_confirmation(A),
        //   not ni_digest(A, "yes").
        rule(
            pos(a, REFUSE_PLAINTEXT, "\"fired\""),
            vec![
                pos(a, "rate_confirmation", "\"yes\""),
                neg(a, "ni_digest", "\"yes\""),
            ],
        ),
        // Family PL-2 (NPR-03): refuse_confirmation_without_load(A) :-
        //   rate_confirmation(A), not perload_ref(A, "yes").
        rule(
            pos(a, REFUSE_UNLINKED, "\"fired\""),
            vec![
                pos(a, "rate_confirmation", "\"yes\""),
                neg(a, "perload_ref", "\"yes\""),
            ],
        ),
        // Family PL-3 (NPR-04): refuse_rate_not_derived(A) :-
        //   rate_confirmation(A), not derived_from(A, "yes").
        rule(
            pos(a, REFUSE_UNDERIVED, "\"fired\""),
            vec![
                pos(a, "rate_confirmation", "\"yes\""),
                neg(a, "derived_from", "\"yes\""),
            ],
        ),
        // Family PL-4 (R4): refuse_load_without_confirmation(L) :-
        //   load_dispatch(L), not confirmed(L, "yes").
        rule(
            pos(l, REFUSE_NO_COVERAGE, "\"fired\""),
            vec![
                pos(l, "load_dispatch", "\"yes\""),
                neg(l, "confirmed", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&perload_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

// ---- Leg 0: authored-source pinning --------------------------------------------

/// Leg 0a: the shape file pins exactly NPR-01..04 with every sh:message
/// citing 0xE142, the ni pattern is 86-char unpadded Base64url, and the
/// dcterms:type grammar is exactly the 2-literal enumeration.
#[test]
fn leg0_shape_file_pins_the_perload_law() {
    let s = read(SHAPE_PATH);
    let msg_count = s.matches("sh:message").count();
    let code_count = s.matches("0xE142").count();
    assert!(
        code_count >= msg_count && code_count >= 4,
        "every sh:message must carry the 0xE142 code (messages={msg_count}, codes={code_count})"
    );
    for shape in [
        "<urn:oid:1.3.6.1.4.1.99999.4.20>",
        "<urn:oid:1.3.6.1.4.1.99999.4.21>",
        "<urn:oid:1.3.6.1.4.1.99999.4.22>",
        "<urn:oid:1.3.6.1.4.1.99999.4.23>",
    ] {
        assert!(s.contains(shape), "shape {shape} must be present");
    }
    assert!(
        s.contains(r#"sh:pattern "^ni:///sha-512;[A-Za-z0-9_-]{86}$""#),
        "NPR-02 ni pattern must be the 86-char unpadded Base64url form"
    );
    assert!(
        s.contains(r#"sh:in ("load-dispatch-record" "rate-confirmation")"#),
        "NPR-01 must enumerate exactly the 2 gating literals"
    );
    assert!(
        s.contains("dcterms:references") && s.contains("prov:wasDerivedFrom"),
        "NPR-03/NPR-04 paths must be pinned"
    );
    for banned in ["http://priv", "https://priv", "dcat:"] {
        assert!(
            !s.contains(banned),
            "private/DCAT vocabulary refused: {banned}"
        );
    }
}

/// Leg 0b: the valid fixture carries its law markers (typed records, ni
/// digests, the per-load references edge, the derivation edge); the red
/// witness carries the documented violations R1..R4.
#[test]
fn leg0_fixtures_carry_the_documented_law_markers() {
    let v = read(FIXTURE_VALID);
    assert!(
        v.contains("load-dispatch-record"),
        "NPR-01 dispatch literal"
    );
    assert!(
        v.contains("rate-confirmation"),
        "NPR-01 confirmation literal"
    );
    assert!(
        v.contains(&format!("ni:///sha-512;{DIGEST_CONF_L77}")),
        "valid confirmation ni digest"
    );
    let count_non_comment = |text: &str, needle: &str| -> usize {
        text.lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .map(|l| l.matches(needle).count())
            .sum()
    };
    assert_eq!(
        count_non_comment(&v, "dcterms:references"),
        1,
        "exactly one per-load references edge (NPR-03)"
    );
    assert_eq!(
        count_non_comment(&v, "prov:wasDerivedFrom"),
        1,
        "exactly one derivation edge (NPR-04)"
    );
    assert!(
        v.contains("<urn:oid:1.3.6.1.4.1.99999.4.fix:load-dispatch-load-77>"),
        "the confirmed load record"
    );
    assert!(
        v.contains("<urn:oid:1.3.6.1.4.1.99999.4.fix:nte-rate-basis-load-77>"),
        "the NTE rate basis"
    );

    let r = read(FIXTURE_RED);
    assert!(
        r.contains("rate confirmed verbally, not-to-exceed"),
        "red witness plaintext payload present (R1)"
    );
    assert_eq!(
        count_non_comment(&r, "dcterms:references"),
        0,
        "red confirmation must be unlinked (R2)"
    );
    assert_eq!(
        count_non_comment(&r, "prov:wasDerivedFrom"),
        0,
        "red confirmation must be underived (R3)"
    );
    assert!(
        r.contains("<urn:oid:1.3.6.1.4.1.99999.4.fix:load-dispatch-r902>"),
        "red load record present with NO referencing confirmation (R4)"
    );
}

// ---- Stratification ------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_perload_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": perload_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_PLAINTEXT,
        REFUSE_UNLINKED,
        REFUSE_UNDERIVED,
        REFUSE_NO_COVERAGE,
    ] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam -----------------------------------------------------------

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

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Facts transcribed 1:1 from the valid fixture. The NTE rate basis is the
/// derivation SOURCE (not a gated payload entity), so it carries no
/// gating-role facts; the confirmation carries its digest, its per-load
/// references edge, its derivation edge; the load record is confirmed.
fn valid_fixture_facts() -> Vec<Value> {
    vec![
        pos(CONF_L77, "rate_confirmation", "\"yes\""),
        pos(LOAD_L77, "load_dispatch", "\"yes\""),
        pos(CONF_L77, "ni_digest", "\"yes\""),
        pos(LOAD_L77, "ni_digest", "\"yes\""),
        pos(CONF_L77, "perload_ref", "\"yes\""),
        pos(CONF_L77, "derived_from", "\"yes\""),
        pos(LOAD_L77, "confirmed", "\"yes\""),
        // The derivation edge itself (source binding, 3-ary form):
        pos(CONF_L77, "derived_from_source", BASIS_L77),
        pos(CONF_L77, "references_load", LOAD_L77),
    ]
}

/// Facts transcribed 1:1 from the red witness. R1: the confirmation's
/// payload is PLAINTEXT -> NO ni_digest fact. R2: no dcterms:references ->
/// NO perload_ref fact. R3: no prov:wasDerivedFrom -> NO derived_from fact.
/// R4: the load record present has NO referencing confirmation -> NO
/// confirmed fact.
fn red_witness_facts() -> Vec<Value> {
    vec![
        pos(CONF_R901, "rate_confirmation", "\"yes\""),
        pos(LOAD_R902, "load_dispatch", "\"yes\""),
        pos(LOAD_R902, "ni_digest", "\"yes\""),
        pos(CONF_R901, "plaintext_payload", "\"yes\""),
    ]
}

// ---- Fixture-grounded legs ------------------------------------------------------

/// The valid fixture admits: zero refuse heads fire.
#[test]
fn valid_fixture_admits_on_all_families() {
    let resp = derive_with_rules(perload_rules(), valid_fixture_facts());
    for refuse in [
        REFUSE_PLAINTEXT,
        REFUSE_UNLINKED,
        REFUSE_UNDERIVED,
        REFUSE_NO_COVERAGE,
    ] {
        assert!(
            !fired(&resp, refuse),
            "valid fixture must NOT fire {refuse}: {resp}"
        );
        // Neutered program over the SAME facts must also not fire — the
        // clean verdict is not carried by an accidental match.
        let neutered = derive_with_rules(neutered_rules(refuse), valid_fixture_facts());
        assert!(
            !fired(&neutered, refuse),
            "neutered program silent over valid fixture"
        );
    }
}

/// The red witness refuses on all 4 families; each fire is carried by its
/// transcribed body (neutering the family's load-bearing predicate flips it
/// silent — a court that cannot flip is FAIL).
#[test]
fn red_witness_refuses_on_all_families_and_mutants_go_silent() {
    let resp = derive_with_rules(perload_rules(), red_witness_facts());
    let load_bearing = |refuse: &str| match refuse {
        r if r == REFUSE_PLAINTEXT => "ni_digest",
        r if r == REFUSE_UNLINKED => "perload_ref",
        r if r == REFUSE_UNDERIVED => "derived_from",
        _ => "confirmed",
    };
    let applicability = |refuse: &str| match refuse {
        r if r == REFUSE_NO_COVERAGE => "load_dispatch",
        _ => "rate_confirmation",
    };
    for refuse in [
        REFUSE_PLAINTEXT,
        REFUSE_UNLINKED,
        REFUSE_UNDERIVED,
        REFUSE_NO_COVERAGE,
    ] {
        assert!(
            fired(&resp, refuse),
            "red witness must fire {refuse}: {resp}"
        );
        let silenced =
            derive_with_rules(neutered_rules(applicability(refuse)), red_witness_facts());
        assert!(
            !fired(&silenced, refuse),
            "neutering {} must silence {} (court that cannot flip is FAIL)",
            applicability(refuse),
            refuse
        );
        let flipped =
            derive_with_rules(neutered_rules(load_bearing(refuse)), valid_fixture_facts());
        assert!(
            fired(&flipped, refuse),
            "neutering negated {} on valid fixture must flip {} ON (non-vacuity)",
            load_bearing(refuse),
            refuse
        );
    }
}

// ---- Per-family fire-iff boundaries --------------------------------------------

/// PL-1 boundary: curing the plaintext payload with an ni digest flips the
/// refusal silent; stripping the digest from the valid confirmation flips
/// it loud on the same facts.
#[test]
fn pl1_fires_iff_the_rate_material_is_not_an_ni_digest() {
    let cured = derive_with_rules(
        perload_rules(),
        vec![
            pos(CONF_R901, "rate_confirmation", "\"yes\""),
            pos(CONF_R901, "ni_digest", "\"yes\""),
        ],
    );
    assert!(
        !fired(&cured, REFUSE_PLAINTEXT),
        "digest-cured confirmation must not fire PL-1"
    );

    let mut poisoned = valid_fixture_facts();
    poisoned.retain(|f| f != &pos(CONF_L77, "ni_digest", "\"yes\""));
    let resp = derive_with_rules(perload_rules(), poisoned);
    assert!(
        fired(&resp, REFUSE_PLAINTEXT),
        "valid confirmation stripped of its ni digest must fire PL-1 (0xE142 plaintext rate)"
    );
}

/// PL-2 boundary: a LINKED confirmation must not fire the unlinked refusal;
/// removing the per-load references edge flips it loud on the same facts.
#[test]
fn pl2_fires_iff_the_confirmation_lacks_its_load_reference() {
    let linked = derive_with_rules(
        perload_rules(),
        vec![
            pos(CONF_L77, "rate_confirmation", "\"yes\""),
            pos(CONF_L77, "ni_digest", "\"yes\""),
            pos(CONF_L77, "perload_ref", "\"yes\""),
            pos(CONF_L77, "derived_from", "\"yes\""),
            pos(CONF_L77, "references_load", LOAD_L77),
            pos(LOAD_L77, "load_dispatch", "\"yes\""),
            pos(LOAD_L77, "confirmed", "\"yes\""),
        ],
    );
    assert!(
        !fired(&linked, REFUSE_UNLINKED),
        "linked confirmation must not fire PL-2"
    );

    let mut unlinked = valid_fixture_facts();
    unlinked.retain(|f| f != &pos(CONF_L77, "perload_ref", "\"yes\""));
    let resp = derive_with_rules(perload_rules(), unlinked);
    assert!(
        fired(&resp, REFUSE_UNLINKED),
        "removing the per-load reference must fire PL-2 (0xE142 unlinked confirmation)"
    );
}

/// PL-3 boundary: a derivation edge cures the underived refusal; removing
/// the edge flips it loud on the same facts.
#[test]
fn pl3_fires_iff_the_rate_is_not_derived_from_the_nte_basis() {
    let derived = derive_with_rules(
        perload_rules(),
        vec![
            pos(CONF_L77, "rate_confirmation", "\"yes\""),
            pos(CONF_L77, "ni_digest", "\"yes\""),
            pos(CONF_L77, "perload_ref", "\"yes\""),
            pos(CONF_L77, "derived_from", "\"yes\""),
            pos(CONF_L77, "derived_from_source", BASIS_L77),
            pos(LOAD_L77, "load_dispatch", "\"yes\""),
            pos(LOAD_L77, "confirmed", "\"yes\""),
        ],
    );
    assert!(
        !fired(&derived, REFUSE_UNDERIVED),
        "derived rate must not fire PL-3"
    );

    let mut underived = valid_fixture_facts();
    underived.retain(|f| f != &pos(CONF_L77, "derived_from", "\"yes\""));
    let resp = derive_with_rules(perload_rules(), underived);
    assert!(
        fired(&resp, REFUSE_UNDERIVED),
        "removing the derivation edge must fire PL-3 (0xE142 self-standing rate)"
    );
}

/// PL-4 boundary: covering a load with a referencing confirmation keeps the
/// coverage refusal silent; an uncovered load fires it (transport actuation
/// with no per-load rate confirmation).
#[test]
fn pl4_fires_iff_a_load_has_no_referencing_confirmation() {
    let covered = derive_with_rules(
        perload_rules(),
        vec![
            pos(LOAD_L77, "load_dispatch", "\"yes\""),
            pos(LOAD_L77, "confirmed", "\"yes\""),
        ],
    );
    assert!(
        !fired(&covered, REFUSE_NO_COVERAGE),
        "covered load must not fire PL-4"
    );

    let uncovered = derive_with_rules(
        perload_rules(),
        vec![pos(LOAD_R902, "load_dispatch", "\"yes\"")],
    );
    assert!(
        fired(&uncovered, REFUSE_NO_COVERAGE),
        "uncovered load must fire PL-4 (0xE142 actuation without per-load confirmation)"
    );
}

// ---- Leg 3: digest grounding ----------------------------------------------------

/// Every ni:///sha-512; literal in the valid fixture recomputes byte-exact
/// from its documented preimage ("nte-rate-basis-load-77" /
/// "load-dispatch-load-77" / "rate-confirmation-load-77"). Dependency-free
/// sha-512 (FIPS 180-4): message padding + 80-round compression over the
/// eight SHA-512 IV words, big-endian throughout; digest rendered as
/// 86-char unpadded Base64url.
#[test]
fn leg3_every_ni_digest_recomputes_from_its_documented_preimage() {
    // SHA-512 IV (FIPS 180-4 §5.3.3) and round constants K (§4.2.3).
    const IV: [u64; 8] = [
        0x6a09e667f3bcc908,
        0xbb67ae8584caa73b,
        0x3c6ef372fe94f82b,
        0xa54ff53a5f1d36f1,
        0x510e527fade682d1,
        0x9b05688c2b3e6c1f,
        0x1f83d9abfb41bd6b,
        0x5be0cd19137e2179,
    ];
    const K: [u64; 80] = [
        0x428a2f98d728ae22,
        0x7137449123ef65cd,
        0xb5c0fbcfec4d3b2f,
        0xe9b5dba58189dbbc,
        0x3956c25bf348b538,
        0x59f111f1b605d019,
        0x923f82a4af194f9b,
        0xab1c5ed5da6d8118,
        0xd807aa98a3030242,
        0x12835b0145706fbe,
        0x243185be4ee4b28c,
        0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f,
        0x80deb1fe3b1696b1,
        0x9bdc06a725c71235,
        0xc19bf174cf692694,
        0xe49b69c19ef14ad2,
        0xefbe4786384f25e3,
        0x0fc19dc68b8cd5b5,
        0x240ca1cc77ac9c65,
        0x2de92c6f592b0275,
        0x4a7484aa6ea6e483,
        0x5cb0a9dcbd41fbd4,
        0x76f988da831153b5,
        0x983e5152ee66dfab,
        0xa831c66d2db43210,
        0xb00327c898fb213f,
        0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2,
        0xd5a79147930aa725,
        0x06ca6351e003826f,
        0x142929670a0e6e70,
        0x27b70a8546d22ffc,
        0x2e1b21385c26c926,
        0x4d2c6dfc5ac42aed,
        0x53380d139d95b3df,
        0x650a73548baf63de,
        0x766a0abb3c77b2a8,
        0x81c2c92e47edaee6,
        0x92722c851482353b,
        0xa2bfe8a14cf10364,
        0xa81a664bbc423001,
        0xc24b8b70d0f89791,
        0xc76c51a30654be30,
        0xd192e819d6ef5218,
        0xd69906245565a910,
        0xf40e35855771202a,
        0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8,
        0x1e376c085141ab53,
        0x2748774cdf8eeb99,
        0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63,
        0x4ed8aa4ae3418acb,
        0x5b9cca4f7763e373,
        0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc,
        0x78a5636f43172f60,
        0x84c87814a1f0ab72,
        0x8cc702081a6439ec,
        0x90befffa23631e28,
        0xa4506cebde82bde9,
        0xbef9a3f7b2c67915,
        0xc67178f2e372532b,
        0xca273eceea26619c,
        0xd186b8c721c0c207,
        0xeada7dd6cde0eb1e,
        0xf57d4f7fee6ed178,
        0x06f067aa72176fba,
        0x0a637dc5a2c898a6,
        0x113f9804bef90dae,
        0x1b710b35131c471b,
        0x28db77f523047d84,
        0x32caab7b40c72493,
        0x3c9ebe0a15c9bebc,
        0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6,
        0x597f299cfc657e2a,
        0x5fcb6fab3ad6faec,
        0x6c44198c4a475817,
    ];

    fn rotr(x: u64, n: u32) -> u64 {
        x.rotate_right(n)
    }

    fn sha512(msg: &[u8]) -> [u8; 64] {
        let bit_len = (msg.len() as u128) * 8;
        let mut padded = msg.to_vec();
        padded.push(0x80);
        while padded.len() % 128 != 112 {
            padded.push(0);
        }
        padded.extend_from_slice(&bit_len.to_be_bytes());

        let mut h = IV;
        for chunk in padded.chunks(128) {
            let mut w = [0u64; 80];
            for (i, word) in chunk.chunks(8).enumerate() {
                let mut buf = [0u8; 8];
                buf.copy_from_slice(word);
                w[i] = u64::from_be_bytes(buf);
            }
            for i in 16..80 {
                let s0 = rotr(w[i - 15], 1) ^ rotr(w[i - 15], 8) ^ (w[i - 15] >> 7);
                let s1 = rotr(w[i - 2], 19) ^ rotr(w[i - 2], 61) ^ (w[i - 2] >> 6);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
                (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
            for i in 0..80 {
                let s1 = rotr(e, 14) ^ rotr(e, 18) ^ rotr(e, 41);
                let ch = (e & f) ^ ((!e) & g);
                let t1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = rotr(a, 28) ^ rotr(a, 34) ^ rotr(a, 39);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
            }
            h[0] = h[0].wrapping_add(a);
            h[1] = h[1].wrapping_add(b);
            h[2] = h[2].wrapping_add(c);
            h[3] = h[3].wrapping_add(d);
            h[4] = h[4].wrapping_add(e);
            h[5] = h[5].wrapping_add(f);
            h[6] = h[6].wrapping_add(g);
            h[7] = h[7].wrapping_add(hh);
        }
        let mut out = [0u8; 64];
        for (i, word) in h.iter().enumerate() {
            out[i * 8..i * 8 + 8].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn b64url_unpadded(data: &[u8]) -> String {
        const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in data.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = *chunk.get(1).unwrap_or(&0) as u32;
            let b2 = *chunk.get(2).unwrap_or(&0) as u32;
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(CHARS[(n >> 18) as usize & 63] as char);
            out.push(CHARS[(n >> 12) as usize & 63] as char);
            if chunk.len() > 1 {
                out.push(CHARS[(n >> 6) as usize & 63] as char);
            }
            if chunk.len() > 2 {
                out.push(CHARS[n as usize & 63] as char);
            }
        }
        out
    }

    for (preimage, expected) in [
        ("nte-rate-basis-load-77", DIGEST_BASIS_L77),
        ("load-dispatch-load-77", DIGEST_LOAD_L77),
        ("rate-confirmation-load-77", DIGEST_CONF_L77),
    ] {
        let digest = b64url_unpadded(&sha512(preimage.as_bytes()));
        assert_eq!(
            digest, expected,
            "ni digest for {preimage:?} must recompute byte-exact from its documented preimage"
        );
        assert_eq!(
            digest.len(),
            86,
            "unpadded Base64url sha-512 must be 86 chars"
        );
    }

    // The fixture text itself carries exactly these digests (grounding).
    let v = read(FIXTURE_VALID);
    for expected in [DIGEST_BASIS_L77, DIGEST_LOAD_L77, DIGEST_CONF_L77] {
        assert!(
            v.contains(&format!("ni:///sha-512;{expected}")),
            "fixture must carry the recomputed digest {expected}"
        );
    }
}

/// Leg 3b: the derivation-source binding is pinned — the confirmation's
/// derived_from_source edge terminates at the NTE rate basis subject, and
/// the basis is the derivation SOURCE, not a gated payload entity (it
/// carries no rate_confirmation/load_dispatch role fact).
#[test]
fn leg3b_derivation_source_binding_is_pinned() {
    let facts = valid_fixture_facts();
    assert!(
        facts.contains(&pos(CONF_L77, "derived_from_source", BASIS_L77)),
        "the confirmation must derive from the NTE rate basis"
    );
    assert!(
        facts.contains(&pos(CONF_L77, "references_load", LOAD_L77)),
        "the confirmation must reference exactly its one load dispatch"
    );
    for f in &facts {
        let arr = f.as_array().expect("3-ary fact");
        assert_ne!(
            arr[0].as_str(),
            Some(BASIS_L77.trim_matches('"')),
            "the NTE rate basis must not appear as a gated subject"
        );
    }
}
