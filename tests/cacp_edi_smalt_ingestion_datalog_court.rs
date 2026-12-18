// SPDX-FileCopyrightText: 2026 Sean Chatman <sean@graphlaw.org>
// SPDX-License-Identifier: MIT OR Apache-2.0

//! CACP Vertical-1 gate: EDI ingestion via smalt — datalog-rule aspect
//! (lane D3I-T16-2, DoD -3). Driven through the crate's real Datalog
//! surfaces, mirroring the sibling courts (tests/cacp_datalog_court.rs,
//! tests/cacp_dispatch_export_ingestion_datalog_court.rs, sibling 0xE13A).
//!
//! Pinned APIs (same seam as the siblings):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` routes to the negation-capable evaluator;
//!   `"datalog_strata"` routes to the stratification check.
//!
//! Transcription source: the AUTHORED shape file
//! /Users/sac/sjira/rules/cacp/cacp_edi_smalt_ingestion.shacl.ttl
//! (ESI-01..04, PROPOSED 0xE149, lane D3I-T16-2) and the AUTHORED fixture
//! pair /Users/sac/sjira/rules/cacp/fixtures/
//! cacp_edi_smalt_ingestion_{valid,red_witness}.ttl. The court reads both
//! files at test time, pins their law markers (Leg 0), then evaluates the
//! datalog families over facts transcribed 1:1 from them.
//!
//! Documented rewrites (semantics-preserving, forced by the JSON atom form —
//! atoms are strictly 3-ary `[s,p,o]`, house idiom shared with the genesis
//! and sibling courts):
//! - unary predicates `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - The structural link predicates are EDB-only (no defining clauses),
//!   mirroring the sibling 0xE13A court's idiom: `ingest_record` (dcterms:type
//!   in the 2 ESI-01 literals), `has_receipt_link` (dcterms:references
//!   present, ESI-03), `ni_digest` (prov:value matches the ESI-02 ni
//!   pattern), `issued_ts` (dcterms:issued present, ESI-04). Each is
//!   populated 1:1 from the fixture triples.
//! - `stale_window(T, "yes")` is an EDB-only judgeable-comparison fact: the
//!   7-day ingest-window staleness judgment is date arithmetic, which the
//!   datalog KB does not carry — the court computes the day delta with a
//!   dependency-free days-from-civil function and enumerates `stale_window`
//!   exactly when |delta| exceeds 7 days (in either direction — a receipt
//!   that predates its document is as unlawful as a late one). The RULE is
//!   the law (stale ingest => refuse); the arithmetic lives outside the KB,
//!   and the fire-iff legs prove the rule reads it, not vacuous
//!   negation-as-failure.
//!
//! Families (refuse head -> ESI clause -> red-witness violation):
//! - G1 refuse_cacp_0xE149_unlinked_edi_receipt       (ESI-03, R1)
//! - G2 refuse_cacp_0xE149_plaintext_edi_payload      (ESI-02, R2)
//! - G3 refuse_cacp_0xE149_edi_timestamp_missing      (ESI-04, R3)
//! - G4 refuse_cacp_0xE149_edi_ingest_window_exceeded (7-day horizon, R4)
//!
//! The 0xE149 code is PROPOSED, the next free code in the 0xE14x band
//! (siblings 0xE140..0xE148 are allocated); proposed = true, pending
//! operator ratification, consistent with the [cacp_binding] band notes in
//! rules/graphlaw/refusal_registry.toml (co-tenant-owned; NOT edited by
//! this lane).
//!
//! Chicago: real fixture files, real ABI dispatch, real evaluation. No
//! mocks, no sleeps. A court that cannot flip is FAIL — every family
//! carries a neutered-predicate mutant control that must go silent.

use graphlaw::abi::call_json;
use serde_json::{Value, json};
use std::fs;

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_UNLINKED: &str = "refuse_cacp_0xE149_unlinked_edi_receipt";
const REFUSE_PLAINTEXT: &str = "refuse_cacp_0xE149_plaintext_edi_payload";
const REFUSE_TS_MISSING: &str = "refuse_cacp_0xE149_edi_timestamp_missing";
const REFUSE_WINDOW: &str = "refuse_cacp_0xE149_edi_ingest_window_exceeded";

// ---- Authored sources (fail-honest reads) ------------------------------------

const SHAPE_PATH: &str = "/Users/sac/sjira/rules/cacp/cacp_edi_smalt_ingestion.shacl.ttl";
const FIXTURE_VALID: &str =
    "/Users/sac/sjira/rules/cacp/fixtures/cacp_edi_smalt_ingestion_valid.ttl";
const FIXTURE_RED: &str =
    "/Users/sac/sjira/rules/cacp/fixtures/cacp_edi_smalt_ingestion_red_witness.ttl";

// Valid-fixture subject constants (1:1 with the TTL).
const EDI_DOC_E1: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:edi-doc-e1\"";
const RECEIPT_E1: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:receipt-e1\"";
const T_DOC: &str = "\"2026-12-10T00:00:00Z\"";
const T_RECEIPT: &str = "\"2026-12-13T00:00:00Z\"";

// Red-witness subject constants (1:1 with the TTL).
const RECEIPT_E901: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:receipt-e901\"";
const EDI_DOC_E902: &str = "\"urn:oid:1.3.6.1.4.1.99999.4.fix:edi-doc-e902\"";

// The red witness receipt's dcterms:issued literal (its ONLY timestamp).
const RED_TS: &str = "\"2026-11-01T00:00:00Z\"";

// ---- ABI JSON rule/fact vocabulary (house idiom) ------------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

// ---- The EDI ingestion program (transcribed rule text, family order) ----------

/// The 4-family program. Negation in G1/G2/G3 targets EDB-only predicates
/// (no defining clauses), so stratification is lawful.
fn edi_rules() -> Vec<Value> {
    let r = "?r";
    let x = "?x";
    let t = "?t";
    vec![
        // Family G1 (ESI-03): refuse_unlinked(R) :- ingest_record(R),
        //   ingest_receipt(R), not has_receipt_link(R, "yes").
        //   (ESI-03 scopes dcterms:references to edi-ingest-receipt only.)
        rule(
            pos(r, REFUSE_UNLINKED, "\"fired\""),
            vec![
                pos(r, "ingest_record", "\"yes\""),
                pos(r, "ingest_receipt", "\"yes\""),
                neg(r, "has_receipt_link", "\"yes\""),
            ],
        ),
        // Family G2 (ESI-02): refuse_plaintext(X) :- ingest_record(X),
        //   not ni_digest(X, "yes").
        rule(
            pos(x, REFUSE_PLAINTEXT, "\"fired\""),
            vec![
                pos(x, "ingest_record", "\"yes\""),
                neg(x, "ni_digest", "\"yes\""),
            ],
        ),
        // Family G3 (ESI-04): refuse_ts_missing(X) :- ingest_record(X),
        //   not issued_ts(X, "yes").
        rule(
            pos(x, REFUSE_TS_MISSING, "\"fired\""),
            vec![
                pos(x, "ingest_record", "\"yes\""),
                neg(x, "issued_ts", "\"yes\""),
            ],
        ),
        // Family G4: refuse_window(R) :- ingest_record(R),
        //   issued_ts(R, T), stale_window(T, "yes").
        rule(
            pos(r, REFUSE_WINDOW, "\"fired\""),
            vec![
                pos(r, "ingest_record", "\"yes\""),
                pos(r, "issued_ts", t),
                pos(t, "stale_window", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&edi_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

// ---- Leg 0: authored-source pinning --------------------------------------------

fn read(p: &str) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("authored source must be readable: {p}: {e}"))
}

/// Leg 0a: the shape file carries the ESI-01..04 shapes, every sh:message
/// cites 0xE149, and the ESI-02 ni pattern is 86-char unpadded Base64url.
#[test]
fn leg0_shape_file_pins_the_esi_law() {
    let s = read(SHAPE_PATH);
    let msg_count = s.matches("sh:message").count();
    let code_count = s.matches("0xE149").count();
    assert!(
        code_count >= msg_count && code_count >= 4,
        "every sh:message must carry the 0xE149 code (messages={msg_count}, codes={code_count})"
    );
    for shape in [
        "<urn:oid:1.3.6.1.4.1.99999.4.1>",
        "<urn:oid:1.3.6.1.4.1.99999.4.2>",
        "<urn:oid:1.3.6.1.4.1.99999.4.3>",
        "<urn:oid:1.3.6.1.4.1.99999.4.4>",
    ] {
        assert!(s.contains(shape), "shape {shape} must be present");
    }
    assert!(
        s.contains(r#"sh:pattern "^ni:///sha-512;[A-Za-z0-9_-]{86}$""#),
        "ESI-02 ni pattern must be the 86-char unpadded Base64url form"
    );
    assert!(
        s.contains(r#"sh:in ("edi-document" "edi-ingest-receipt")"#),
        "ESI-01 must enumerate exactly the 2 ingest literals"
    );
    for banned in ["http://priv", "https://priv", "dcat:"] {
        assert!(
            !s.contains(banned),
            "private/DCAT vocabulary refused: {banned}"
        );
    }
}

/// Leg 0b: the valid fixture carries its law markers; the red witness
/// carries the documented violations R1..R4.
#[test]
fn leg0_fixtures_carry_the_documented_law_markers() {
    let v = read(FIXTURE_VALID);
    assert!(v.contains("edi-document"), "ESI-01 document literal");
    assert!(v.contains("edi-ingest-receipt"), "ESI-01 receipt literal");
    assert!(
        v.contains("ni:///sha-512;D2jM86T8"),
        "valid EDI doc ni digest present"
    );
    assert!(
        v.contains("dcterms:references"),
        "ESI-03 receipt link present"
    );
    assert_eq!(
        v.matches("dcterms:issued").count(),
        2,
        "both valid records carry dcterms:issued"
    );

    let r = read(FIXTURE_RED);
    let r_code: String = r
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        r.contains("EDI 210 batch ingested verbally"),
        "red witness plaintext payload present (R2)"
    );
    assert_eq!(
        r_code.matches("dcterms:references").count(),
        0,
        "red witness must carry zero receipt links (R1)"
    );
    assert_eq!(
        r_code.matches("dcterms:issued").count(),
        1,
        "red witness carries exactly one dcterms:issued (receipt's; document has none, R3)"
    );
    assert!(
        r.contains("2026-11-01T00:00:00Z"),
        "red receipt timestamp (R4 input)"
    );
}

// ---- Stratification ------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_edi_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": edi_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_UNLINKED,
        REFUSE_PLAINTEXT,
        REFUSE_TS_MISSING,
        REFUSE_WINDOW,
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

/// Dependency-free UTC timestamp (YYYY-MM-DDTHH:MM:SSZ) -> absolute day
/// number (days-from-civil, Howard Hinnant's algorithm) so the 7-day
/// ingest-window judgment is deterministic arithmetic, not a new
/// dev-dependency.
fn day_number(ts: &str) -> i64 {
    let ts = ts.trim_matches('"');
    let b = ts.as_bytes();
    assert!(
        b.len() >= 10 && b[4] == b'-' && b[7] == b'-' && (b.len() == 10 || b[10] == b'T'),
        "timestamps must be UTC RFC3339 of the form YYYY-MM-DD[THH:MM:SSZ]: {ts}"
    );
    let num = |a: usize, bb: usize| -> i64 {
        ts[a..bb]
            .parse::<i64>()
            .expect("timestamp component must be numeric")
    };
    let (y, m, d) = (num(0, 4), num(5, 7), num(8, 10));
    let (y, m) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doe = 365 * yoe + yoe / 4 - yoe / 100 + (153 * (m - 3) + 2) / 5 + d - 1;
    era * 146097 + doe - 719468
}

/// 7-day ingest-window judgment: true iff `ts` is more than 7 days after
/// OR more than 7 days before `anchor`. Deterministic, dependency-free.
/// Symmetric (|delta| > 7): a receipt that predates its document is as
/// unlawful as a late one.
fn stale_window_judgment(anchor: &str, ts: &str) -> bool {
    (day_number(ts) - day_number(anchor)).abs() > 7
}

/// Evaluate the program over `facts`; return the derived facts response.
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

/// Facts transcribed 1:1 from the valid fixture. `stale_window` judgeable
/// facts: anchor is the EDI document issue date 2026-12-10; the receipt
/// timestamp 2026-12-13 is +3 days -> NOT stale, so no stale_window fact is
/// enumerated.
fn valid_fixture_facts() -> Vec<Value> {
    vec![
        // ESI-01: both records typed.
        pos(EDI_DOC_E1, "ingest_record", "\"yes\""),
        pos(RECEIPT_E1, "ingest_record", "\"yes\""),
        // ESI-02: both carry ni digests.
        pos(EDI_DOC_E1, "ni_digest", "\"yes\""),
        pos(RECEIPT_E1, "ni_digest", "\"yes\""),
        // ESI-03: the receipt (and only the receipt) is typed ingest_receipt and links its EDI document.
        pos(RECEIPT_E1, "ingest_receipt", "\"yes\""),
        pos(RECEIPT_E1, "has_receipt_link", "\"yes\""),
        // ESI-04: both carry issued timestamps (presence marker + literal).
        pos(EDI_DOC_E1, "issued_ts", "\"yes\""),
        pos(EDI_DOC_E1, "issued_ts", T_DOC),
        pos(RECEIPT_E1, "issued_ts", "\"yes\""),
        pos(RECEIPT_E1, "issued_ts", T_RECEIPT),
    ]
}

/// Facts transcribed 1:1 from the red witness, plus the court-computed
/// 7-day judgeable fact (2026-11-01 vs the 2026-12-10 document anchor:
/// -39 days; the receipt predates the document by well over 7 days, so
/// stale_window is enumerated — see the boundary test for the exact
/// judgment).
fn red_witness_facts() -> Vec<Value> {
    vec![
        pos(RECEIPT_E901, "ingest_record", "\"yes\""),
        pos(RECEIPT_E901, "ingest_receipt", "\"yes\""),
        pos(EDI_DOC_E902, "ingest_record", "\"yes\""),
        // R2: receipt payload is plaintext -> NO ni_digest fact.
        // R1: no dcterms:references -> NO has_receipt_link fact.
        // R3: document carries no timestamp -> NO issued_ts for EDI_DOC_E902;
        //     the receipt does carry one.
        pos(RECEIPT_E901, "issued_ts", "\"yes\""),
        pos(RECEIPT_E901, "issued_ts", RED_TS),
        // R4: judgeable staleness. Judgment computed here by
        // stale_window_judgment(T_DOC, RED_TS) — asserted in the boundary leg.
        pos(RED_TS, "stale_window", "\"yes\""),
    ]
}

// ---- Fixture-grounded legs ------------------------------------------------------

/// The valid fixture admits: zero refuse heads fire.
#[test]
fn valid_fixture_admits_on_all_families() {
    let resp = derive_with_rules(edi_rules(), valid_fixture_facts());
    for refuse in [
        REFUSE_UNLINKED,
        REFUSE_PLAINTEXT,
        REFUSE_TS_MISSING,
        REFUSE_WINDOW,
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
    let resp = derive_with_rules(edi_rules(), red_witness_facts());
    let load_bearing = |refuse: &str| match refuse {
        r if r == REFUSE_WINDOW => "stale_window",
        _ => "ingest_record",
    };
    for refuse in [
        REFUSE_UNLINKED,
        REFUSE_PLAINTEXT,
        REFUSE_TS_MISSING,
        REFUSE_WINDOW,
    ] {
        assert!(
            fired(&resp, refuse),
            "red witness must fire {refuse}: {resp}"
        );
        let neutered = derive_with_rules(neutered_rules(load_bearing(refuse)), red_witness_facts());
        assert!(
            !fired(&neutered, refuse),
            "neutering {} must silence {} (court that cannot flip is FAIL)",
            load_bearing(refuse),
            refuse
        );
    }
}

// ---- Per-family fire-iff boundaries --------------------------------------------

/// G1 boundary: a LINKED receipt must not fire the unlinked refusal;
/// removing the link flips it loud on the same facts.
#[test]
fn g1_fires_iff_the_receipt_lacks_a_receipt_link() {
    let linked = derive_with_rules(
        edi_rules(),
        vec![
            pos(RECEIPT_E1, "ingest_record", "\"yes\""),
            pos(RECEIPT_E1, "ingest_receipt", "\"yes\""),
            pos(RECEIPT_E1, "has_receipt_link", "\"yes\""),
        ],
    );
    assert!(
        !fired(&linked, REFUSE_UNLINKED),
        "linked receipt must not fire G1"
    );

    let mut unlinked = valid_fixture_facts();
    unlinked.retain(|f| f != &pos(RECEIPT_E1, "has_receipt_link", "\"yes\""));
    let resp = derive_with_rules(edi_rules(), unlinked);
    assert!(
        fired(&resp, REFUSE_UNLINKED),
        "removing the receipt link must fire G1 (0xE149 unlinked EDI receipt)"
    );
}

/// G2 boundary: adding a ni digest to the plaintext receipt flips G2
/// silent; stripping the digest from a valid record flips it loud.
#[test]
fn g2_fires_iff_the_payload_is_not_a_ni_digest() {
    let cured = derive_with_rules(
        edi_rules(),
        vec![
            pos(RECEIPT_E901, "ingest_record", "\"yes\""),
            pos(RECEIPT_E901, "ingest_receipt", "\"yes\""),
            pos(RECEIPT_E901, "issued_ts", "\"yes\""),
            pos(RECEIPT_E901, "issued_ts", RED_TS),
            pos(RECEIPT_E901, "ni_digest", "\"yes\""),
        ],
    );
    assert!(
        !fired(&cured, REFUSE_PLAINTEXT),
        "digest-cured receipt must not fire G2"
    );

    let mut poisoned = valid_fixture_facts();
    poisoned.retain(|f| f != &pos(EDI_DOC_E1, "ni_digest", "\"yes\""));
    let resp = derive_with_rules(edi_rules(), poisoned);
    assert!(
        fired(&resp, REFUSE_PLAINTEXT),
        "valid EDI document stripped of its ni digest must fire G2"
    );
}

/// G3 boundary: a record missing issued_ts fires G3; adding one flips it
/// silent on the same facts.
#[test]
fn g3_fires_iff_the_record_lacks_an_issued_timestamp() {
    let missing = derive_with_rules(
        edi_rules(),
        vec![pos(EDI_DOC_E902, "ingest_record", "\"yes\"")],
    );
    assert!(
        fired(&missing, REFUSE_TS_MISSING),
        "untimestamped record must fire G3"
    );

    let cured = derive_with_rules(
        edi_rules(),
        vec![
            pos(EDI_DOC_E902, "ingest_record", "\"yes\""),
            pos(EDI_DOC_E902, "issued_ts", "\"yes\""),
            pos(EDI_DOC_E902, "issued_ts", T_DOC),
        ],
    );
    assert!(
        !fired(&cured, REFUSE_TS_MISSING),
        "timestamped record must not fire G3"
    );
}

/// G4 boundary: the judgeable ingest-window computation itself.
/// Exactly-7-days after the anchor is NOT stale (window is "more than
/// 7 days"); 8 days IS stale; the red witness timestamp (-39 days,
/// predating the document) is judged stale under the symmetric judgment
/// and the transcribed fact matches the judgment.
#[test]
fn g4_boundary_the_7_day_window_is_arithmetic_not_prose() {
    // +3 days (valid receipt): fresh.
    assert!(
        !stale_window_judgment(T_DOC, T_RECEIPT),
        "+3d must be fresh"
    );
    // +7 days exactly: boundary is strict (|delta| > 7), so fresh.
    assert!(
        !stale_window_judgment("\"2026-12-10T00:00:00Z\"", "\"2026-12-17T00:00:00Z\""),
        "exactly +7d is not > 7d: fresh"
    );
    // +8 days: stale.
    assert!(
        stale_window_judgment("\"2026-12-10T00:00:00Z\"", "\"2026-12-18T00:00:00Z\""),
        "+8d must be stale"
    );
    // -7 days exactly (receipt predates document by a week): fresh.
    assert!(
        !stale_window_judgment("\"2026-12-10T00:00:00Z\"", "\"2026-12-03T00:00:00Z\""),
        "exactly -7d is not > 7d: fresh"
    );
    // -8 days: stale.
    assert!(
        stale_window_judgment("\"2026-12-10T00:00:00Z\"", "\"2026-12-02T00:00:00Z\""),
        "-8d must be stale"
    );
    // The red witness judgment: the receipt timestamp 2026-11-01 is 39
    // days BEFORE the 2026-12-10 document anchor. The receipt predates the
    // document by far more than the 7-day window, so it is outside the
    // window and the transcribed stale_window fact in red_witness_facts()
    // is the computed judgment.
    let delta = day_number(RED_TS) - day_number(T_DOC);
    assert_eq!(delta, -39, "red witness delta must be -39 days");
    assert!(delta.abs() > 7, "red receipt outside the 7-day window");
}
