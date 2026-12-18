//! Court: Vertical-2 statutory gate — "bank-rail trace digest",
//! aspect **mu-mem-constant-source** (lane D4I-TAX9-6, DoD -4). NEW
//! disjoint files (this court + tests/cacp_bank_trace_mu_mem_constant_source.dl);
//! no co-tenant file was edited.
//!
//! Sibling surfaces (READ-only include_str!, co-tenant owned):
//! - ~/sjira/rules/cacp/cacp_bank_trace_sha512.shacl.ttl (lane D4I-RAIL5-1)
//! - ~/sjira/rules/cacp/fixtures/cacp_bank_trace_sha512_valid.ttl
//! - ~/sjira/rules/cacp/fixtures/cacp_bank_trace_sha512_red_witness.ttl
//! - tests/cacp_bank_trace_sha512_e595_probe_court.rs (lane D4I-RAIL5-6,
//!   aspect probe — NOTE: that sibling hardcodes the fixture digests as
//!   Rust consts BT_PRE/BT_DECL/BT_OTHER; THIS court is the aspect that
//!   pins the opposite law for the same gate: the digest constants must be
//!   mu_mem-PROJECTED from the fixture text at court load, never hardcoded).
//! - tests/cacp_bank_trace_time_shape_datalog_court.rs (D4I-TAX9-2, the
//!   time-shape aspect of the same gate; its .dl is the transcription
//!   template for this lane's .dl referent).
//! - tests/cacp_e131_mu_mem_constant_source_court.rs (D4I-TAX1-6) is the
//!   aspect's court template (derive-from-parsed-fixture-facts idiom).
//!
//! Aspect law (zero-trusted-disk RFC-L1BB-0000): the sha-512 digest
//! constants of the bank-rail trace digest gate are mu_mem-PROJECTED from
//! their lawful source — the co-tenant fixture text — never hardcoded as
//! magic literals in a manifest or in court code. The court therefore:
//!
//!   1. parses every `ni:///sha-512;<digest>` constant out of the fixture
//!      text at test runtime — this file carries ZERO hardcoded digest
//!      constants;
//!   2. pins the canonical grammar (RFC-L1BB-0000: ni:///sha-512; = 86-char
//!      unpadded Base64url) DERIVED from the parsed constants: length 86,
//!      alphabet [A-Za-z0-9_-], no padding — never a hardcoded regex over
//!      unknown bytes;
//!   3. proves the projection is the SOURCE of the 0xE595 refusal band via
//!      datalog families over EDB-only projected facts (C1 unprojected /
//!      C2 padded / C3 non-URL-safe alphabet — see the .dl referent);
//!   4. proves a source mutation (append Base64 padding "==") breaks the
//!      projection agreement — a court that cannot flip is FAIL;
//!   5. bans padded / non-URL-safe / hex digest encodings in the fixtures.
//!
//! Refusal predicates are court-local (family names only; NO
//! refusal_registry row is claimed or edited — the registry is co-tenant
//! owned; the gate's wire code 0xE595 BANK_TRACE_SHA512_MISMATCH is the
//! co-tenant SHACL surface's ratified row, referenced not minted).
//!
//! Pinned API (same seam as the siblings): `graphlaw::abi::call_json` with
//! ops "datalog_evidence" (src/abi/ops/datalog_evidence.rs) and
//! "datalog_strata".

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surface (co-tenant, read-only include_str!) --------------------

const SHAPES: &str = include_str!("../../sjira/rules/cacp/cacp_bank_trace_sha512.shacl.ttl");
const VALID_TWIN: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_bank_trace_sha512_valid.ttl");
const RED_WITNESS: &str =
    include_str!("../../sjira/rules/cacp/fixtures/cacp_bank_trace_sha512_red_witness.ttl");

// The ONLY statutory-flavored constant this court names is the co-tenant
// shape band IRI (a shape-family identifier, not a digest). Every sha-512
// digest constant is PARSED from the fixtures below — none appears here.
const BANK_TRACE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.46";

// RFC-L1BB-0000 wire law: ni:///sha-512; = 86-char unpadded Base64url.
const NI_SCHEME: &str = "ni:///sha-512;";
const DIGEST_B64URL_LEN: usize = 86;

// ---- Court-local refusal family heads (mirrors the .dl referent) --------------

const REFUSE_UNPROJECTED: &str = "refuse_e595_digest_constant_source_unprojected";
const REFUSE_PADDED: &str = "refuse_e595_digest_constant_source_padded";
const REFUSE_NON_URL: &str = "refuse_e595_digest_constant_source_non_url_alphabet";

// ---- mu_mem projection: parse digest constants out of fixture text ------------

/// Parse every `ni:///sha-512;<digest>` constant out of fixture text, in
/// file order, as full NI IRIs (may return empty for non-fixture scans).
fn scan_digests(fixture: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = fixture;
    while let Some(idx) = rest.find(NI_SCHEME) {
        let after = &rest[idx + NI_SCHEME.len()..];
        let end = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            .unwrap_or(after.len());
        let digest = &after[..end];
        if digest.is_empty() {
            rest = after;
            continue;
        }
        out.push(format!("{NI_SCHEME}{digest}"));
        rest = &after[end..];
    }
    out
}

/// Parse every `ni:///sha-512;<digest>` constant out of fixture text, in
/// file order, as full NI IRIs. Zero matches is a hard failure: the
/// projection source must be present.
fn projected_digests(fixture: &str) -> Vec<String> {
    let out = scan_digests(fixture);
    assert!(
        !out.is_empty(),
        "projection source carries no ni:///sha-512; constants"
    );
    out
}

/// The projected digest body (the Base64url part after the scheme).
fn digest_body(ni: &str) -> &str {
    ni.strip_prefix(NI_SCHEME)
        .expect("projected digest carries the ni:///sha-512; scheme")
}

/// canonical(D) iff len == 86, alphabet [A-Za-z0-9_-], unpadded — derived
/// from the RFC-L1BB-0000 wire law, never from a hardcoded example digest.
fn digest_canonical(ni: &str) -> bool {
    let body = digest_body(ni);
    body.len() == DIGEST_B64URL_LEN
        && body
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// url_safe_alphabet(D) iff every character is URL-safe Base64url (no
/// '+', no '/', no '=' padding).
fn digest_url_safe(ni: &str) -> bool {
    digest_body(ni)
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

// ---- Datalog seam (cacp court idiom: strictly 3-ary [s,p,o] atoms) ------------

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// Families C1 + C2 + C3 over EDB-only projected facts (see the .dl
/// referent for the authored transcription).
fn constant_source_rules() -> Vec<Value> {
    vec![
        // C1: refuse_unprojected(A) :- trace_digest_declared(A),
        //                                not constant_source(A).
        json!({
            "head": pos("?a", REFUSE_UNPROJECTED, "\"fired\""),
            "body": vec![
                pos("?a", "trace_digest_declared", "\"yes\""),
                neg("?a", "constant_source", "\"yes\""),
            ],
        }),
        // C2: refuse_padded(A) :- trace_digest_declared(A),
        //                         digest_canonical(A, "no").
        json!({
            "head": pos("?a", REFUSE_PADDED, "\"fired\""),
            "body": vec![
                pos("?a", "trace_digest_declared", "\"yes\""),
                pos("?a", "digest_canonical", "\"no\""),
            ],
        }),
        // C3: refuse_non_url(A) :- trace_digest_declared(A),
        //                          digest_url_safe_alphabet(A, "no").
        json!({
            "head": pos("?a", REFUSE_NON_URL, "\"fired\""),
            "body": vec![
                pos("?a", "trace_digest_declared", "\"yes\""),
                pos("?a", "digest_url_safe_alphabet", "\"no\""),
            ],
        }),
    ]
}

/// EDB-only marker facts so the negated predicate is enumerated, not
/// derived (genesis/cacp idiom).
fn edb_marker_facts() -> Vec<Value> {
    vec![pos("constant_source", "is", "edb-only")]
}

fn derive(rules: &[Value], facts: Vec<Value>) -> Value {
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": facts,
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

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// The projected EDB facts for one record carrying digest `ni` with
/// mu_mem provenance flag `projected`.
fn record_facts(ni: &str, projected: bool) -> Vec<Value> {
    let mut facts = vec![
        edb_marker_facts(),
        vec![
            pos("rec", "trace_digest_declared", "\"yes\""),
            pos(
                "rec",
                "digest_canonical",
                if digest_canonical(ni) {
                    "\"yes\""
                } else {
                    "\"no\""
                },
            ),
            pos(
                "rec",
                "digest_url_safe_alphabet",
                if digest_url_safe(ni) {
                    "\"yes\""
                } else {
                    "\"no\""
                },
            ),
        ],
    ]
    .concat();
    if projected {
        facts.push(pos("rec", "constant_source", "\"yes\""));
    }
    facts
}

// ---- 1. The projection source is the fixture text, not a court literal --------

#[test]
fn digest_constants_are_projected_from_fixture_facts() {
    // The valid twin projects THREE distinct sha-512 constants (BT-01
    // anchor, BT-03 declared, BT-04 verified-join) — the gate's constants
    // are individually projected, not one shared blob.
    let valid = projected_digests(VALID_TWIN);
    assert!(
        valid.len() >= 3,
        "valid twin must project >= 3 sha-512 constants; got {}",
        valid.len()
    );
    let unique: std::collections::BTreeSet<&String> = valid.iter().collect();
    assert!(
        unique.len() >= 3,
        "the projected constants must be distinct (anchor != declared != join)"
    );

    // The red witness projects at least the anchor and a foreign digest.
    let red = projected_digests(RED_WITNESS);
    assert!(
        red.len() >= 2,
        "red witness must project >= 2 sha-512 constants; got {}",
        red.len()
    );

    // Cross-conservation: the anchor digest projected from the valid twin
    // also appears in the red witness (the red witness reuses the real
    // anchor; POISON C mutated it, POISON A/B target other legs).
    assert!(
        red.iter().any(|d| valid.contains(d)),
        "red witness and valid twin must share at least one projected constant (the real anchor)"
    );

    // Every projected constant from BOTH fixtures satisfies the canonical
    // grammar derived from the RFC-L1BB-0000 wire law.
    for ni in valid.iter().chain(red.iter()) {
        assert!(
            digest_canonical(ni),
            "projected constant {ni} must be an 86-char unpadded Base64url digest"
        );
        assert!(
            digest_url_safe(ni),
            "projected constant {ni} must use the URL-safe Base64url alphabet"
        );
    }

    // The co-tenant shape itself carries the SAME grammar as a pinned
    // sh:pattern — the projection source and the shape agree.
    assert!(
        SHAPES.contains(&format!(
            "ni:///sha-512;[A-Za-z0-9_-]{{{DIGEST_B64URL_LEN}}}"
        )),
        "co-tenant shape must pin the same 86-char Base64url grammar the projection enforces"
    );
    assert!(
        SHAPES.contains("0xE595") && SHAPES.contains("BANK_TRACE_SHA512_MISMATCH"),
        "co-tenant shape must carry the ratified 0xE595 BANK_TRACE_SHA512_MISMATCH row this gate reads"
    );
    assert!(
        SHAPES.contains(BANK_TRACE_BAND),
        "co-tenant shape must live in the projected band {BANK_TRACE_BAND}"
    );
}

// ---- 2. The projected constant drives the 0xE595 constant-source families ------

#[test]
fn projected_constant_drives_the_constant_source_families() {
    let rules = constant_source_rules();
    let s = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(
        s["ok"],
        Value::Bool(true),
        "stratification must succeed over the constant-source program: {s}"
    );
    assert!(
        s["max_stratum"].as_i64().unwrap_or(0) >= 1,
        "negation-carrying program needs strata above 0: {s}"
    );

    // Clean: a record with mu_mem constant_source provenance and a
    // canonical projected digest fires NOTHING.
    let lawful_digest = projected_digests(VALID_TWIN)[0].clone();
    let clean = derive(&rules, record_facts(&lawful_digest, true));
    for refuse in [REFUSE_UNPROJECTED, REFUSE_PADDED, REFUSE_NON_URL] {
        assert!(
            !fired(&clean, refuse),
            "projected canonical digest must NOT fire {refuse}: {clean}"
        );
    }

    // C1 fired: same record, NO constant_source provenance — the refusal
    // would rest on a hardcoded constant (RFC-L1BB-0000 0xE901 class).
    let unprojected = derive(&rules, record_facts(&lawful_digest, false));
    assert!(
        fired(&unprojected, REFUSE_UNPROJECTED),
        "unprojected digest constant must fire C1: {unprojected}"
    );
    assert!(
        !fired(&unprojected, REFUSE_PADDED) && !fired(&unprojected, REFUSE_NON_URL),
        "C1 must fire alone on a canonical but unprojected digest: {unprojected}"
    );
}

// ---- 3. Mutation control: a moved constant breaks the projection agreement ------

#[test]
fn mutating_the_source_constant_flips_the_court() {
    let rules = constant_source_rules();
    let lawful_digest = projected_digests(VALID_TWIN)[0].clone();

    // Shim: append Base64 padding to the PROJECTED digest (the exact
    // altered-grammar sha-512 mismatch the co-tenant shape's BT-03
    // refuses). The projection must classify it non-canonical and C2 must
    // fire — a court that cannot flip is FAIL.
    let padded = format!("{lawful_digest}==");
    assert!(
        !digest_canonical(&padded),
        "padded digest must fail the canonical projection"
    );
    assert!(
        !digest_url_safe(&padded),
        "padded digest must fail the URL-safe alphabet projection"
    );
    let padded_resp = derive(&rules, record_facts(&padded, true));
    assert!(
        fired(&padded_resp, REFUSE_PADDED),
        "padded projected digest must fire C2: {padded_resp}"
    );

    // Non-URL-safe alphabet control: '+' and '/' (standard Base64) fail the
    // URL-safe projection while keeping the length — isolates C3.
    let body = digest_body(&lawful_digest).to_string();
    let mut swapped: Vec<char> = body.chars().collect();
    swapped[0] = '+';
    swapped[1] = '/';
    let non_url = format!("{NI_SCHEME}{}", swapped.iter().collect::<String>());
    assert_eq!(
        digest_body(&non_url).len(),
        DIGEST_B64URL_LEN,
        "non-URL-safe control must keep the canonical length"
    );
    assert!(
        !digest_url_safe(&non_url),
        "standard-Base64 alphabet must fail the URL-safe projection"
    );
    let non_url_resp = derive(&rules, record_facts(&non_url, true));
    assert!(
        fired(&non_url_resp, REFUSE_NON_URL),
        "non-URL-safe projected digest must fire C3: {non_url_resp}"
    );
    assert!(
        fired(&non_url_resp, REFUSE_PADDED),
        "non-URL-safe digest also fails digest_canonical (which requires URL-safe alphabet), so C2 fires too: {non_url_resp}"
    );

    // Length control: truncating the projected body by one character must
    // fail the canonical projection (the grammar is derived, not a
    // prefix-match).
    let short = format!("{NI_SCHEME}{}", &body[..body.len() - 1]);
    assert!(
        !digest_canonical(&short),
        "85-char body must fail canonical"
    );
    // And extending by one character must fail too.
    let long = format!("{NI_SCHEME}{body}x");
    assert!(!digest_canonical(&long), "87-char body must fail canonical");
}

// ---- 4. Non-vacuity of the projection parser itself -----------------------------

#[test]
fn projection_parser_is_not_vacuous() {
    // A fixture with NO ni:///sha-512; constant must fail the projection
    // loudly (absent source is a hard failure).
    let empty = "x ex:unrelated \"no digests here\" .\n";
    let result = std::panic::catch_unwind(|| projected_digests(empty));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );

    // The parser must actually FIND constants: a synthetic constant parses
    // whole, and a padded variant of it parses as the URL-safe run only
    // (padding '=' terminates the capture) — the parser and the classifier
    // are independently observable.
    // Synthetic constant built programmatically — the zero-hardcoded-digest
    // law applies to this court's source too (pinned by
    // program_matches_authored_fixture), so even the test fixture digest is
    // never a literal.
    let body_a = "A".repeat(DIGEST_B64URL_LEN);
    let synthetic = format!("x ex:d \"{NI_SCHEME}{body_a}\" .\n");
    let parsed = projected_digests(&synthetic);
    assert_eq!(
        parsed.len(),
        1,
        "parser must capture the synthetic constant exactly once"
    );
    assert!(
        digest_canonical(&parsed[0]),
        "synthetic 86-char body must classify canonical"
    );
    let padded_synthetic = synthetic.replace(&parsed[0], &format!("{}==", &parsed[0]));
    let parsed_padded = projected_digests(&padded_synthetic);
    assert_eq!(
        parsed_padded[0], parsed[0],
        "parser must capture the unpadded run, excluding the '=' padding"
    );
    assert!(
        !digest_url_safe(&format!("{}==", parsed[0])),
        "the padded form must fail the URL-safe classification"
    );
}

// ---- 5. Program identity vs the authored .dl referent ---------------------------

#[test]
fn program_matches_authored_fixture() {
    let referent = include_str!("cacp_bank_trace_mu_mem_constant_source.dl");
    for token in [
        REFUSE_UNPROJECTED,
        REFUSE_PADDED,
        REFUSE_NON_URL,
        "trace_digest_declared",
        "constant_source",
        "digest_canonical",
        "digest_url_safe_alphabet",
        "ni:///sha-512;",
        "0xE595",
        "BANK_TRACE_SHA512_MISMATCH",
        BANK_TRACE_BAND,
        "RFC-L1BB-0000",
        "mu_mem",
    ] {
        assert!(
            referent.contains(token),
            "authored .dl referent must carry token {token}"
        );
    }
    let program_text = serde_json::to_string(&constant_source_rules()).expect("serialize");
    assert!(
        program_text.contains(REFUSE_UNPROJECTED)
            && program_text.contains(REFUSE_PADDED)
            && program_text.contains(REFUSE_NON_URL),
        "datalog program must carry all three court-local refuse heads"
    );
    // Zero-hardcoded-digest law: this court's own source (this file) must
    // not embed any full ni:///sha-512; literal outside the parser's scheme
    // prefix — the constants are projected, not transcribed.
    let self_source = include_str!("cacp_bank_trace_mu_mem_constant_source_court.rs");
    let full_digests = scan_digests(self_source)
        .into_iter()
        .filter(|d| d.len() > NI_SCHEME.len() + 16)
        .count();
    assert_eq!(
        full_digests, 0,
        "this court must not hardcode any sha-512 digest constant — aspect mu-mem-constant-source"
    );
}
