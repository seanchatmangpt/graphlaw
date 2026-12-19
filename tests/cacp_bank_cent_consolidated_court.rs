//! Consolidated CACP bank-rail trace digest (0xE595) & integer cent
//! conservation (0xE593) courts.
//!
//! Merged from:
//! - `tests/cacp_bank_trace_mu_mem_constant_source_court.rs`
//! - `tests/cacp_bank_trace_sha512_e595_datalog_court.rs`
//! - `tests/cacp_bank_trace_sha512_e595_fixture_pair_datalog_court.rs`
//! - `tests/cacp_bank_trace_time_shape_datalog_court.rs`
//! - `tests/cacp_integer_cent_conservation_e593_datalog_court.rs`
//! - `tests/cacp_integer_cent_conservation_e593_fixture_pair_datalog_court.rs`
//!
//! Pinned APIs: `graphlaw::abi::call_json` with ops `"datalog_evidence"` and
//! `"datalog_strata"`.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared ABI JSON rule/fact vocabulary & evaluation seam -------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn neutered_rules_from(rules: &[Value], predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(rules).expect("rules serialize");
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

fn neutered_fires_family(
    rules: &[Value],
    predicate: &str,
    facts: Vec<Vec<Value>>,
    refuse: &str,
) -> bool {
    let resp = derive_with_rules(neutered_rules_from(rules, predicate), facts);
    fired(&resp, refuse)
}

// ---- 1. bank_trace_mu_mem_constant_source (D4I-TAX9-6) -----------------------

mod bank_trace_mu_mem_constant_source {
    use super::*;

    const SHAPES: &str = include_str!("../../sjira/rules/cacp/cacp_bank_trace_sha512.shacl.ttl");
    const VALID_TWIN: &str =
        include_str!("../../sjira/rules/cacp/fixtures/cacp_bank_trace_sha512_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("../../sjira/rules/cacp/fixtures/cacp_bank_trace_sha512_red_witness.ttl");

    const BANK_TRACE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.46";
    const NI_SCHEME: &str = "ni:///sha-512;";
    const DIGEST_B64URL_LEN: usize = 86;

    const REFUSE_UNPROJECTED: &str = "refuse_e595_digest_constant_source_unprojected";
    const REFUSE_PADDED: &str = "refuse_e595_digest_constant_source_padded";
    const REFUSE_NON_URL: &str = "refuse_e595_digest_constant_source_non_url_alphabet";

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

    fn projected_digests(fixture: &str) -> Vec<String> {
        let out = scan_digests(fixture);
        assert!(
            !out.is_empty(),
            "projection source carries no ni:///sha-512; constants"
        );
        out
    }

    fn digest_body(ni: &str) -> &str {
        ni.strip_prefix(NI_SCHEME)
            .expect("projected digest carries the ni:///sha-512; scheme")
    }

    fn digest_canonical(ni: &str) -> bool {
        let body = digest_body(ni);
        body.len() == DIGEST_B64URL_LEN
            && body
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }

    fn digest_url_safe(ni: &str) -> bool {
        digest_body(ni)
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }

    fn constant_source_rules() -> Vec<Value> {
        vec![
            rule(
                pos("?a", REFUSE_UNPROJECTED, "\"fired\""),
                vec![
                    pos("?a", "trace_digest_declared", "\"yes\""),
                    neg("?a", "constant_source", "\"yes\""),
                ],
            ),
            rule(
                pos("?a", REFUSE_PADDED, "\"fired\""),
                vec![
                    pos("?a", "trace_digest_declared", "\"yes\""),
                    pos("?a", "digest_canonical", "\"no\""),
                ],
            ),
            rule(
                pos("?a", REFUSE_NON_URL, "\"fired\""),
                vec![
                    pos("?a", "trace_digest_declared", "\"yes\""),
                    pos("?a", "digest_url_safe_alphabet", "\"no\""),
                ],
            ),
        ]
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![pos("constant_source", "is", "edb-only")]
    }

    fn derive(rules: &[Value], facts: Vec<Value>) -> Value {
        derive_with_rules(rules.to_vec(), [facts])
    }

    fn record_facts(ni: &str, projected: bool) -> Vec<Value> {
        let mut facts = [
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

    #[test]
    fn digest_constants_are_projected_from_fixture_facts() {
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

        let red = projected_digests(RED_WITNESS);
        assert!(
            red.len() >= 2,
            "red witness must project >= 2 sha-512 constants; got {}",
            red.len()
        );
        assert!(
            red.iter().any(|d| valid.contains(d)),
            "red witness and valid twin must share at least one projected constant (the real anchor)"
        );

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

        let lawful_digest = projected_digests(VALID_TWIN)[0].clone();
        let clean = derive(&rules, record_facts(&lawful_digest, true));
        for refuse in [REFUSE_UNPROJECTED, REFUSE_PADDED, REFUSE_NON_URL] {
            assert!(
                !fired(&clean, refuse),
                "projected canonical digest must NOT fire {refuse}: {clean}"
            );
        }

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

    #[test]
    fn mutating_the_source_constant_flips_the_court() {
        let rules = constant_source_rules();
        let lawful_digest = projected_digests(VALID_TWIN)[0].clone();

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

        let short = format!("{NI_SCHEME}{}", &body[..body.len() - 1]);
        assert!(
            !digest_canonical(&short),
            "85-char body must fail canonical"
        );
        let long = format!("{NI_SCHEME}{body}x");
        assert!(!digest_canonical(&long), "87-char body must fail canonical");
    }

    #[test]
    fn projection_parser_is_not_vacuous() {
        let empty = "x ex:unrelated \"no digests here\" .\n";
        let result = std::panic::catch_unwind(|| projected_digests(empty));
        assert!(
            result.is_err(),
            "absent projection source must fail the parse"
        );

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
        // Zero-hardcoded-digest law scoped to this module's source inside the
        // consolidated court file.
        let file_source = include_str!("cacp_bank_cent_consolidated_court.rs");
        let start = file_source
            .find("mod bank_trace_mu_mem_constant_source {")
            .expect("module start marker");
        let end = file_source[start..]
            .find("// ---- 2. bank_trace_sha512_e595_datalog")
            .expect("module end marker");
        let self_source = &file_source[start..start + end];
        let full_digests = scan_digests(self_source)
            .into_iter()
            .filter(|d| d.len() > NI_SCHEME.len() + 16)
            .count();
        assert_eq!(
            full_digests, 0,
            "this court must not hardcode any sha-512 digest constant — aspect mu-mem-constant-source"
        );
    }
}

// ---- 2. bank_trace_sha512_e595_datalog (D4I-TAX9-8) --------------------------

mod bank_trace_sha512_e595_datalog {
    use super::*;

    const REFUSE_R1: &str = "refuse_cacp_0xE595_trace_digest_mismatch";
    const REFUSE_R2: &str = "refuse_cacp_0xE595_anchor_digest_non_canonical";
    const REFUSE_R3: &str = "refuse_cacp_0xE595_verified_leg_unanchored";

    fn trace_digest_rules() -> Vec<Value> {
        let v = "?v";
        let a = "?a";
        vec![
            rule(
                pos(v, REFUSE_R1, "\"fired\""),
                vec![
                    pos(v, "verification_record", "\"yes\""),
                    neg(v, "digest_consistent", "\"yes\""),
                ],
            ),
            rule(
                pos(a, REFUSE_R2, "\"fired\""),
                vec![
                    pos(a, "bank_trace_anchor", "\"yes\""),
                    neg(a, "anchor_digest_canonical", "\"yes\""),
                ],
            ),
            rule(
                pos(v, REFUSE_R3, "\"fired\""),
                vec![
                    pos(v, "verification_record", "\"yes\""),
                    pos(v, "verified_leg_declared", "\"yes\""),
                    neg(v, "verified_leg_anchored", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_from(&trace_digest_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("digest_consistent", "is", "edb-only"),
            pos("anchor_digest_canonical", "is", "edb-only"),
            pos("verified_leg_anchored", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(trace_digest_rules(), facts)
    }

    #[test]
    fn r1_fires_iff_verification_record_lacks_digest_consistency() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("v1", "verification_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R1),
            "verification record without a digest_consistent marker must fire R1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "verification_record", "\"yes\""),
                pos("v1", "digest_consistent", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R1),
            "digest-consistent verification record must NOT fire R1; derived: {clean}"
        );

        let rules = trace_digest_rules();
        assert!(
            neutered_fires_family(
                &rules,
                "digest_consistent",
                vec![
                    vec![pos("v1", "verification_record", "\"yes\"")],
                    vec![pos("v1", "digest_consistent", "\"yes\"")],
                ],
                REFUSE_R1,
            ),
            "neutered digest_consistent must make the consistent record fire R1 (mutation kill)"
        );
        let silent = derive_with_rules(neutered_rules("verification_record"), [edb_marker_facts()]);
        assert!(
            !fired(&silent, REFUSE_R1),
            "neutered verification_record body atom must silence R1 (no vacuous fire)"
        );
    }

    #[test]
    fn r2_fires_iff_anchor_lacks_canonical_digest_projection() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("a1", "bank_trace_anchor", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R2),
            "bank-trace anchor without a canonical-digest projection must fire R2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("a1", "bank_trace_anchor", "\"yes\""),
                pos("a1", "anchor_digest_canonical", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R2),
            "canonical-anchored bank-trace anchor must NOT fire R2; derived: {clean}"
        );

        let rules = trace_digest_rules();
        assert!(
            neutered_fires_family(
                &rules,
                "anchor_digest_canonical",
                vec![
                    vec![pos("a1", "bank_trace_anchor", "\"yes\"")],
                    vec![pos("a1", "anchor_digest_canonical", "\"yes\"")],
                ],
                REFUSE_R2,
            ),
            "neutered anchor_digest_canonical must make the canonical anchor fire R2 (mutation kill)"
        );
    }

    #[test]
    fn r3_fires_iff_declared_verified_leg_is_unanchored() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("v2", "verification_record", "\"yes\""),
                pos("v2", "verified_leg_declared", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R3),
            "declared verified leg without an anchored join must fire R3; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("v2", "verification_record", "\"yes\""),
                pos("v2", "verified_leg_declared", "\"yes\""),
                pos("v2", "verified_leg_anchored", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R3),
            "anchored verified leg must NOT fire R3; derived: {clean}"
        );

        let not_declared = derive([
            edb_marker_facts(),
            vec![pos("v3", "verification_record", "\"yes\"")],
        ]);
        assert!(
            !fired(&not_declared, REFUSE_R3),
            "record without verified_leg_declared must not fire R3; derived: {not_declared}"
        );

        let rules = trace_digest_rules();
        assert!(
            neutered_fires_family(
                &rules,
                "verified_leg_anchored",
                vec![
                    vec![pos("v2", "verification_record", "\"yes\"")],
                    vec![pos("v2", "verified_leg_declared", "\"yes\"")],
                    vec![pos("v2", "verified_leg_anchored", "\"yes\"")],
                ],
                REFUSE_R3,
            ),
            "neutered verified_leg_anchored must make the declared leg fire R3 (mutation kill)"
        );

        let silent = derive_with_rules(
            neutered_rules("verified_leg_declared"),
            [
                edb_marker_facts(),
                vec![
                    pos("v2", "verification_record", "\"yes\""),
                    pos("v2", "verified_leg_declared", "\"yes\""),
                ],
            ],
        );
        assert!(
            !fired(&silent, REFUSE_R3),
            "neutered verified_leg_declared body atom must silence R3 (no vacuous fire)"
        );
    }

    #[test]
    fn families_fire_independently() {
        let all_clean = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "verification_record", "\"yes\""),
                pos("v1", "digest_consistent", "\"yes\""),
                pos("a1", "bank_trace_anchor", "\"yes\""),
                pos("a1", "anchor_digest_canonical", "\"yes\""),
                pos("v1", "verified_leg_declared", "\"yes\""),
                pos("v1", "verified_leg_anchored", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&all_clean, REFUSE_R1)
                && !fired(&all_clean, REFUSE_R2)
                && !fired(&all_clean, REFUSE_R3),
            "fully clean estate must not fire any 0xE595 family; derived: {all_clean}"
        );

        let record_only = derive([
            edb_marker_facts(),
            vec![pos("v9", "verification_record", "\"yes\"")],
        ]);
        assert!(
            fired(&record_only, REFUSE_R1)
                && !fired(&record_only, REFUSE_R2)
                && !fired(&record_only, REFUSE_R3),
            "record-only violation must fire R1 exactly; derived: {record_only}"
        );
    }

    #[test]
    fn stratification_is_lawful_for_the_trace_digest_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": trace_digest_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only trace-digest family: {resp}"
        );
    }
}

// ---- 3. bank_trace_sha512_e595_fixture_pair (D4I-TAX9-4) ---------------------

mod bank_trace_sha512_e595_fixture_pair {
    use super::*;

    const VALID_FIXTURE: &str =
        include_str!("fixtures/cacp_e595_bank_trace_sha512/cacp_bank_trace_sha512_valid.ttl");
    const RED_WITNESS: &str =
        include_str!("fixtures/cacp_e595_bank_trace_sha512/cacp_bank_trace_sha512_red_witness.ttl");

    const REFUSE_R1: &str = "refuse_cacp_0xE595_anchor_grammar";
    const REFUSE_R2: &str = "refuse_cacp_0xE595_declared_digest_grammar";
    const REFUSE_R3: &str = "refuse_cacp_0xE595_verified_over_foreign_artifact";

    const VALID_BUNDLE: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.1-bundle-1\"";
    const VALID_DECLARED: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.2-declared-1\"";
    const VALID_ARTIFACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.3-artifact-1\"";
    const VALID_VERIFIED: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.4-verified-1\"";
    const RED_BUNDLE: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.1-bundle-2\"";
    const RED_DECLARED: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.2-declared-2\"";
    const RED_ARTIFACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.3-artifact-2\"";
    const RED_FOREIGN: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.5-foreign-2\"";
    const RED_VERIFIED: &str = "\"urn:oid:1.3.6.1.4.1.99999.46.4-verified-2\"";

    const BT_PRE: &str = "ni:///sha-512;bpu3X6xirkriionsnOMQP4IxhOXYLm405xT29mtcLa9T7qOG7e9vG0I3YQet26QTUekxhKwnVkRS4FBY86zNiA";
    const BT_DECL: &str = "ni:///sha-512;t5QI0dgp794THOxCkKd888KK0uobMZr94xilnqZBWo9ls0g8V3Gp0bwRBB3ltKiSx0CwQaemwOxKLiicP1OElg";

    fn bank_trace_rules() -> Vec<Value> {
        let b = "?b";
        let d = "?d";
        let v = "?v";
        vec![
            rule(
                pos(b, REFUSE_R1, "\"fired\""),
                vec![
                    pos(b, "bank_trace_bundle", "\"yes\""),
                    neg(b, "canonical_anchor", "\"yes\""),
                ],
            ),
            rule(
                pos(d, REFUSE_R2, "\"fired\""),
                vec![
                    pos(d, "trace_declared", "\"yes\""),
                    neg(d, "canonical_declared_digest", "\"yes\""),
                ],
            ),
            rule(
                pos(v, REFUSE_R3, "\"fired\""),
                vec![
                    pos(v, "trace_verified_leg", "\"yes\""),
                    neg(v, "verified_over_declared_join", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_from(&bank_trace_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("canonical_anchor", "is", "edb-only"),
            pos("canonical_declared_digest", "is", "edb-only"),
            pos("verified_over_declared_join", "is", "edb-only"),
        ]
    }

    fn valid_fixture_facts() -> Vec<Value> {
        vec![
            pos(VALID_BUNDLE, "bank_trace_bundle", "\"yes\""),
            pos(VALID_BUNDLE, "canonical_anchor", "\"yes\""),
            pos(VALID_DECLARED, "trace_declared", "\"yes\""),
            pos(VALID_DECLARED, "canonical_declared_digest", "\"yes\""),
            pos(VALID_ARTIFACT, "bank_trace_artifact", "\"yes\""),
            pos(VALID_VERIFIED, "trace_verified_leg", "\"yes\""),
            pos(VALID_VERIFIED, "verified_over_declared_join", "\"yes\""),
        ]
    }

    fn red_witness_facts() -> Vec<Value> {
        vec![
            pos(RED_BUNDLE, "bank_trace_bundle", "\"yes\""),
            pos(RED_DECLARED, "trace_declared", "\"yes\""),
            pos(RED_ARTIFACT, "bank_trace_artifact", "\"yes\""),
            pos(RED_FOREIGN, "bank_trace_artifact", "\"yes\""),
            pos(RED_VERIFIED, "trace_verified_leg", "\"yes\""),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(bank_trace_rules(), facts)
    }

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.46.1-bundle-1",
            "99999.46.2-declared-1",
            "99999.46.3-artifact-1",
            "99999.46.4-verified-1",
            BT_PRE,
            BT_DECL,
            "cacp:joinMarkedTo",
            "cacp:TraceDeclared",
            "cacp:TraceVerified",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must carry {token}"
            );
        }
        assert!(!VALID_FIXTURE.contains(&format!("{BT_PRE}==")));
        assert!(!VALID_FIXTURE.contains(&format!("{BT_DECL}==")));

        for token in [
            "99999.46.1-bundle-2",
            "99999.46.2-declared-2",
            "99999.46.5-foreign-2",
            "99999.46.4-verified-2",
            "Red witness",
            "Poison P1",
            "Poison P2",
            "Poison P3",
            &format!("{BT_PRE}=="),
            &format!("{BT_DECL}=="),
        ] {
            assert!(
                RED_WITNESS.contains(token),
                "red witness must carry {token}"
            );
        }
        assert_ne!(VALID_BUNDLE, RED_BUNDLE);
        assert!(!VALID_FIXTURE.contains("bundle-2"));
        assert!(!RED_WITNESS.contains("bundle-1"));
    }

    #[test]
    fn valid_fixture_fires_no_e595_family() {
        let resp = derive([edb_marker_facts(), valid_fixture_facts()]);
        assert!(
            !fired(&resp, REFUSE_R1),
            "canonical-anchor bundle must NOT fire R1; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R2),
            "canonical declared digest must NOT fire R2; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R3),
            "join-marked verified leg must NOT fire R3; derived: {resp}"
        );

        let rules = bank_trace_rules();
        assert!(
            neutered_fires_family(
                &rules,
                "canonical_anchor",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R1,
            ),
            "neutered canonical_anchor must make the valid bundle fire R1 (mutation kill)"
        );
        assert!(
            neutered_fires_family(
                &rules,
                "canonical_declared_digest",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R2,
            ),
            "neutered canonical_declared_digest must make the declared leg fire R2 (mutation kill)"
        );
        assert!(
            neutered_fires_family(
                &rules,
                "verified_over_declared_join",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R3,
            ),
            "neutered verified_over_declared_join must make the verified leg fire R3 (mutation kill)"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_families() {
        let resp = derive([edb_marker_facts(), red_witness_facts()]);
        assert!(
            fired(&resp, REFUSE_R1),
            "padded anchor poison must fire R1; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R2),
            "padded declared digest poison must fire R2; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R3),
            "foreign-artifact verified leg must fire R3; derived: {resp}"
        );

        let no_bundle = derive_with_rules(
            neutered_rules("bank_trace_bundle"),
            [edb_marker_facts(), red_witness_facts()],
        );
        assert!(
            !fired(&no_bundle, REFUSE_R1),
            "neutered bank_trace_bundle must silence R1 (no vacuous fire)"
        );
        let no_leg = derive_with_rules(
            neutered_rules("trace_verified_leg"),
            [edb_marker_facts(), red_witness_facts()],
        );
        assert!(
            !fired(&no_leg, REFUSE_R3),
            "neutered trace_verified_leg must silence R3 (no vacuous fire)"
        );
        let no_declared = derive_with_rules(
            neutered_rules("trace_declared"),
            [edb_marker_facts(), red_witness_facts()],
        );
        assert!(
            !fired(&no_declared, REFUSE_R2),
            "neutered trace_declared must silence R2 (no vacuous fire)"
        );
    }

    #[test]
    fn fixture_pair_families_separate_valid_from_red() {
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
                .all(|f| {
                    let s = f[0].as_str().expect("subject string");
                    s == RED_BUNDLE || s == RED_DECLARED || s == RED_VERIFIED
                });
            assert!(
                all_subjects_red,
                "every {refuse} fire must carry a red-witness subject, never a valid one"
            );
        }
    }

    #[test]
    fn stratification_is_lawful_for_the_bank_trace_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": bank_trace_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only bank-trace family: {resp}"
        );
    }
}

// ---- 4. bank_trace_time_shape (D4I-TAX9-2) -----------------------------------

mod bank_trace_time_shape {
    use super::*;

    const BANK_TRACE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.46";
    const VERIFICATION_WINDOW_NS: u64 = 1;

    const REFUSE_TIME_SHAPE_MISSING: &str = "refuse_bank_trace_time_shape_missing";
    const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_bank_trace_time_shape_out_of_band";

    fn bank_trace_rules() -> Vec<Value> {
        let v = "?v";
        let s = "?s";
        vec![
            rule(
                pos(v, REFUSE_TIME_SHAPE_MISSING, "\"fired\""),
                vec![
                    pos(v, "verification_record", "\"yes\""),
                    neg(v, "time_shaped", "\"yes\""),
                ],
            ),
            rule(
                pos(v, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
                vec![
                    pos(v, "verification_record", "\"yes\""),
                    pos(v, "time_shape", s),
                    neg(s, "shape_in_band", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_from(&bank_trace_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("time_shaped", "is", "edb-only"),
            pos("shape_in_band", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(bank_trace_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_TIME_SHAPE_MISSING) && !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND)
    }

    #[test]
    fn strata_check_succeeds_over_the_bank_trace_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": bank_trace_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
        for refuse in [REFUSE_TIME_SHAPE_MISSING, REFUSE_SHAPE_OUT_OF_BAND] {
            assert!(
                has_key(refuse),
                "refuse predicate {refuse} must be stratified"
            );
        }
        let max = r["max_stratum"].as_i64().expect("max_stratum");
        assert!(max >= 1, "negation-carrying program needs strata above 0");
    }

    #[test]
    fn b1_fires_iff_verified_leg_has_no_projected_time_shape() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("v1", "verification_record", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_TIME_SHAPE_MISSING),
            "verified leg with no projected time-shape must fire B1; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "verification_record", "\"yes\""),
                pos("v1", "time_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_TIME_SHAPE_MISSING),
            "contemporaneous verified leg must NOT fire B1"
        );

        let mixed = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "verification_record", "\"yes\""),
                pos("v2", "verification_record", "\"yes\""),
                pos("v2", "time_shaped", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&mixed, REFUSE_TIME_SHAPE_MISSING),
            "non-contemporaneous record must fire B1 in the mixed case"
        );
        let b1_on_v2 = mixed["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .any(|f| {
                f[1].as_str() == Some(REFUSE_TIME_SHAPE_MISSING) && f[0].as_str() == Some("v2")
            });
        assert!(!b1_on_v2, "contemporaneous record must NOT be named by B1");
    }

    #[test]
    fn b2_fires_iff_projected_shape_out_of_band() {
        let band_shape = format!("{BANK_TRACE_BAND}.1");
        let off_band_shape = "urn:example:ad-hoc-time-shape";

        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "verification_record", "\"yes\""),
                pos("v1", "time_shape", off_band_shape),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
            "out-of-band time-shape must fire B2; derived: {}",
            fired_case
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("v1", "verification_record", "\"yes\""),
                pos("v1", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
            "in-band time-shape must NOT fire B2"
        );

        let independent = derive([
            edb_marker_facts(),
            vec![
                pos("v3", "verification_record", "\"yes\""),
                pos("v3", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&independent, REFUSE_TIME_SHAPE_MISSING),
            "non-contemporaneous in-shape record must still refuse on B1"
        );
        assert!(
            !fired(&independent, REFUSE_SHAPE_OUT_OF_BAND),
            "in-shape record must NOT refuse on B2"
        );
    }

    #[test]
    fn mutant_neutering_verification_record_silences_both_families() {
        let facts = [
            edb_marker_facts(),
            vec![
                pos("v1", "verification_record", "\"yes\""),
                pos("v1", "time_shape", "urn:example:ad-hoc-time-shape"),
            ],
        ]
        .concat();
        assert!(
            neutered_silent("verification_record", vec![facts]),
            "neutering the join predicate must silence both families"
        );
    }

    #[test]
    fn mutant_neutering_time_shaped_flips_b1_to_vacuous_fire() {
        let clean_facts = [
            edb_marker_facts(),
            vec![
                pos("v1", "verification_record", "\"yes\""),
                pos("v1", "time_shaped", "\"yes\""),
            ],
        ]
        .concat();
        let resp = derive_with_rules(neutered_rules("time_shaped"), vec![clean_facts]);
        assert!(
            fired(&resp, REFUSE_TIME_SHAPE_MISSING),
            "neutered negation must flip B1 to fire on a contemporaneous record (fire-iff broken) — proving the real gate discriminates"
        );
    }

    #[test]
    fn program_matches_authored_fixture() {
        let fixture = include_str!("cacp_bank_trace_time_shape.dl");
        let program_text = serde_json::to_string(&bank_trace_rules()).expect("serialize");
        for token in [
            REFUSE_TIME_SHAPE_MISSING,
            REFUSE_SHAPE_OUT_OF_BAND,
            "verification_record",
            "time_shaped",
            "shape_in_band",
            "time_shape",
            "urn:oid:1.3.6.1.4.1.99999.46",
        ] {
            assert!(
                fixture.contains(token),
                "authored fixture must carry token {token}"
            );
        }
        assert!(
            program_text.contains(REFUSE_TIME_SHAPE_MISSING)
                && program_text.contains(REFUSE_SHAPE_OUT_OF_BAND),
            "program must carry both refuse heads"
        );
        let band_shape = format!("{BANK_TRACE_BAND}.1");
        assert!(
            band_shape.starts_with(BANK_TRACE_BAND),
            "in-band shapes must live inside the projected band"
        );
        assert!(
            VERIFICATION_WINDOW_NS > 0,
            "verification window must be positive"
        );
    }
}

// ---- 5. integer_cent_conservation_e593_datalog (D4I-RAIL3-2) -----------------

mod integer_cent_conservation_e593_datalog {
    use super::*;

    const REFUSE_R1: &str = "refuse_cacp_0xE593_parent_total_mismatch";
    const REFUSE_R2: &str = "refuse_cacp_0xE593_child_orphan";
    const REFUSE_R3: &str = "refuse_cacp_0xE593_child_double_count";

    fn conservation_rules() -> Vec<Value> {
        let t = "?t";
        let c = "?c";
        vec![
            rule(
                pos(t, REFUSE_R1, "\"fired\""),
                vec![
                    pos(t, "settlement_batch", "\"yes\""),
                    neg(t, "conserved", "\"yes\""),
                ],
            ),
            rule(
                pos(c, REFUSE_R2, "\"fired\""),
                vec![
                    pos(c, "child_line", "\"yes\""),
                    neg(c, "attributed_to_batch", "\"yes\""),
                ],
            ),
            rule(
                pos(c, REFUSE_R3, "\"fired\""),
                vec![
                    pos(c, "child_line", "\"yes\""),
                    pos(c, "counted_once", "\"yes\""),
                    neg(c, "ledger_single_count", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_from(&conservation_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("conserved", "is", "edb-only"),
            pos("attributed_to_batch", "is", "edb-only"),
            pos("ledger_single_count", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(conservation_rules(), facts)
    }

    #[test]
    fn r1_fires_iff_batch_lacks_conservation_marker() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("b1", "settlement_batch", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R1),
            "settlement batch without a conserved marker must fire R1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "settlement_batch", "\"yes\""),
                pos("b1", "conserved", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R1),
            "conserved settlement batch must NOT fire R1; derived: {clean}"
        );

        let rules = conservation_rules();
        assert!(
            neutered_fires_family(
                &rules,
                "conserved",
                vec![
                    vec![pos("b1", "settlement_batch", "\"yes\"")],
                    vec![pos("b1", "conserved", "\"yes\"")],
                ],
                REFUSE_R1,
            ),
            "neutered conserved must make the conserved batch fire R1 (mutation kill)"
        );
        let silent = derive_with_rules(neutered_rules("settlement_batch"), [edb_marker_facts()]);
        assert!(
            !fired(&silent, REFUSE_R1),
            "neutered settlement_batch body atom must silence R1 (no vacuous fire)"
        );
    }

    #[test]
    fn r2_fires_iff_child_line_unattributed() {
        let fired_case = derive([edb_marker_facts(), vec![pos("c1", "child_line", "\"yes\"")]]);
        assert!(
            fired(&fired_case, REFUSE_R2),
            "unattributed child line must fire R2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("c1", "child_line", "\"yes\""),
                pos("c1", "attributed_to_batch", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R2),
            "attributed child line must NOT fire R2; derived: {clean}"
        );

        let rules = conservation_rules();
        assert!(
            neutered_fires_family(
                &rules,
                "attributed_to_batch",
                vec![
                    vec![pos("c1", "child_line", "\"yes\"")],
                    vec![pos("c1", "attributed_to_batch", "\"yes\"")],
                ],
                REFUSE_R2,
            ),
            "neutered attributed_to_batch must make the attributed line fire R2 (mutation kill)"
        );
    }

    #[test]
    fn r3_fires_iff_counted_once_line_lacks_ledger_marker() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("c2", "child_line", "\"yes\""),
                pos("c2", "counted_once", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R3),
            "counted_once line without a ledger single-count marker must fire R3; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("c2", "child_line", "\"yes\""),
                pos("c2", "counted_once", "\"yes\""),
                pos("c2", "ledger_single_count", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R3),
            "ledger-single-counted line must NOT fire R3; derived: {clean}"
        );

        let not_counted = derive([edb_marker_facts(), vec![pos("c3", "child_line", "\"yes\"")]]);
        assert!(
            !fired(&not_counted, REFUSE_R3),
            "line without counted_once must not fire R3; derived: {not_counted}"
        );

        let rules = conservation_rules();
        assert!(
            neutered_fires_family(
                &rules,
                "ledger_single_count",
                vec![
                    vec![pos("c2", "child_line", "\"yes\"")],
                    vec![pos("c2", "counted_once", "\"yes\"")],
                    vec![pos("c2", "ledger_single_count", "\"yes\"")],
                ],
                REFUSE_R3,
            ),
            "neutered ledger_single_count must make the counted line fire R3 (mutation kill)"
        );

        let silent = derive_with_rules(
            neutered_rules("counted_once"),
            [
                edb_marker_facts(),
                vec![
                    pos("c2", "child_line", "\"yes\""),
                    pos("c2", "counted_once", "\"yes\""),
                ],
            ],
        );
        assert!(
            !fired(&silent, REFUSE_R3),
            "neutered counted_once body atom must silence R3 (no vacuous fire)"
        );
    }

    #[test]
    fn families_fire_independently() {
        let all_clean = derive([
            edb_marker_facts(),
            vec![
                pos("b1", "settlement_batch", "\"yes\""),
                pos("b1", "conserved", "\"yes\""),
                pos("c1", "child_line", "\"yes\""),
                pos("c1", "attributed_to_batch", "\"yes\""),
                pos("c1", "counted_once", "\"yes\""),
                pos("c1", "ledger_single_count", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&all_clean, REFUSE_R1)
                && !fired(&all_clean, REFUSE_R2)
                && !fired(&all_clean, REFUSE_R3),
            "fully clean estate must not fire any 0xE593 family; derived: {all_clean}"
        );

        let batch_only = derive([
            edb_marker_facts(),
            vec![pos("b9", "settlement_batch", "\"yes\"")],
        ]);
        assert!(
            fired(&batch_only, REFUSE_R1)
                && !fired(&batch_only, REFUSE_R2)
                && !fired(&batch_only, REFUSE_R3),
            "batch-only violation must fire R1 exactly; derived: {batch_only}"
        );
    }

    #[test]
    fn stratification_is_lawful_for_the_conservation_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": conservation_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only conservation family: {resp}"
        );
    }
}

// ---- 6. integer_cent_conservation_e593_fixture_pair (D4I-RAIL3-4) ------------

mod integer_cent_conservation_e593_fixture_pair {
    use super::*;

    const VALID_FIXTURE: &str = include_str!(
        "fixtures/cacp_e593_integer_cent_conservation/cacp_integer_cent_conservation_valid.ttl"
    );
    const RED_WITNESS: &str = include_str!(
        "fixtures/cacp_e593_integer_cent_conservation/cacp_integer_cent_conservation_red_witness.ttl"
    );

    const REFUSE_R1: &str = "refuse_cacp_0xE593_parent_total_mismatch";
    const REFUSE_R2: &str = "refuse_cacp_0xE593_child_orphan";
    const REFUSE_R3: &str = "refuse_cacp_0xE593_child_double_count";

    const VALID_BATCH: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.1-batch-1\"";
    const VALID_LINE_1: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.1-line-1\"";
    const VALID_LINE_2: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.2-line-2\"";
    const RED_BATCH: &str = "\"urn:oid:1.3.6.1.4.1.99999.3.2-batch-2\"";
    const RED_LINE_3: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.3-line-3\"";
    const RED_LINE_4: &str = "\"urn:oid:1.3.6.1.4.1.99999.6.4-line-4\"";

    fn conservation_rules() -> Vec<Value> {
        let t = "?t";
        let c = "?c";
        vec![
            rule(
                pos(t, REFUSE_R1, "\"fired\""),
                vec![
                    pos(t, "settlement_batch", "\"yes\""),
                    neg(t, "conserved", "\"yes\""),
                ],
            ),
            rule(
                pos(c, "has_batch_attribution", "\"yes\""),
                vec![
                    pos(c, "child_line", "\"yes\""),
                    pos(c, "attributed_to_batch", "?b"),
                ],
            ),
            rule(
                pos(c, REFUSE_R2, "\"fired\""),
                vec![
                    pos(c, "child_line", "\"yes\""),
                    neg(c, "has_batch_attribution", "\"yes\""),
                ],
            ),
            rule(
                pos(c, REFUSE_R3, "\"fired\""),
                vec![
                    pos(c, "child_line", "\"yes\""),
                    pos(c, "counted_once", "\"yes\""),
                    neg(c, "ledger_single_count", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_from(&conservation_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("conserved", "is", "edb-only"),
            pos("attributed_to_batch", "is", "edb-only"),
            pos("ledger_single_count", "is", "edb-only"),
        ]
    }

    fn valid_fixture_facts() -> Vec<Value> {
        vec![
            pos(VALID_BATCH, "settlement_batch", "\"yes\""),
            pos(VALID_BATCH, "conserved", "\"yes\""),
            pos(VALID_LINE_1, "child_line", "\"yes\""),
            pos(VALID_LINE_1, "attributed_to_batch", VALID_BATCH),
            pos(VALID_LINE_1, "counted_once", "\"yes\""),
            pos(VALID_LINE_1, "ledger_single_count", "\"yes\""),
            pos(VALID_LINE_2, "child_line", "\"yes\""),
            pos(VALID_LINE_2, "attributed_to_batch", VALID_BATCH),
            pos(VALID_LINE_2, "counted_once", "\"yes\""),
            pos(VALID_LINE_2, "ledger_single_count", "\"yes\""),
        ]
    }

    fn red_witness_facts() -> Vec<Value> {
        vec![
            pos(RED_BATCH, "settlement_batch", "\"yes\""),
            pos(RED_LINE_3, "child_line", "\"yes\""),
            pos(RED_LINE_3, "attributed_to_batch", RED_BATCH),
            pos(RED_LINE_3, "counted_once", "\"yes\""),
            pos(RED_LINE_4, "child_line", "\"yes\""),
            pos(RED_LINE_4, "counted_once", "\"yes\""),
            pos(RED_LINE_4, "ledger_single_count", "\"yes\""),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(conservation_rules(), facts)
    }

    #[test]
    fn fixture_pair_is_the_authored_referent() {
        for token in [
            "99999.3.1-batch-1",
            "99999.6.1-line-1",
            "99999.6.2-line-2",
            "cacp:ledgerSingleCount",
            "cacp:attributedToBatch",
        ] {
            assert!(
                VALID_FIXTURE.contains(token),
                "valid fixture must name {token}"
            );
        }
        for token in [
            "99999.3.2-batch-2",
            "99999.6.3-line-3",
            "99999.6.4-line-4",
            "Red witness",
            "Poison P1",
            "Poison P2",
        ] {
            assert!(RED_WITNESS.contains(token), "red witness must name {token}");
        }
        assert_ne!(VALID_BATCH, RED_BATCH);
        assert!(!RED_WITNESS.contains("99999.6.1-line-1"));
        assert!(!VALID_FIXTURE.contains("99999.6.3-line-3"));
    }

    #[test]
    fn valid_fixture_fires_no_e593_family() {
        let resp = derive([edb_marker_facts(), valid_fixture_facts()]);
        assert!(
            !fired(&resp, REFUSE_R1),
            "conserved batch must NOT fire R1; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R2),
            "attributed valid lines must NOT fire R2; derived: {resp}"
        );
        assert!(
            !fired(&resp, REFUSE_R3),
            "ledger-single-counted valid lines must NOT fire R3; derived: {resp}"
        );

        let rules = conservation_rules();
        assert!(
            neutered_fires_family(
                &rules,
                "conserved",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R1,
            ),
            "neutered conserved must make the valid batch fire R1 (mutation kill)"
        );
        assert!(
            neutered_fires_family(
                &rules,
                "ledger_single_count",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R3,
            ),
            "neutered ledger_single_count must make the valid lines fire R3 (mutation kill)"
        );
        assert!(
            neutered_fires_family(
                &rules,
                "attributed_to_batch",
                vec![edb_marker_facts(), valid_fixture_facts()],
                REFUSE_R2,
            ),
            "neutered attributed_to_batch must make the valid lines fire R2 (mutation kill)"
        );
    }

    #[test]
    fn red_witness_poisons_fire_their_families() {
        let resp = derive([edb_marker_facts(), red_witness_facts()]);
        assert!(
            fired(&resp, REFUSE_R3),
            "double-count poison must fire R3; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R2),
            "orphan poison must fire R2; derived: {resp}"
        );
        assert!(
            fired(&resp, REFUSE_R1),
            "unconserved batch must fire R1; derived: {resp}"
        );

        let silent = derive_with_rules(
            neutered_rules("counted_once"),
            [edb_marker_facts(), red_witness_facts()],
        );
        assert!(
            !fired(&silent, REFUSE_R3),
            "neutered counted_once must silence R3 (no vacuous fire)"
        );
        let no_lines = derive_with_rules(
            neutered_rules("child_line"),
            [edb_marker_facts(), red_witness_facts()],
        );
        assert!(
            !fired(&no_lines, REFUSE_R2) && !fired(&no_lines, REFUSE_R3),
            "neutered child_line must silence R2 and R3 (no vacuous fire)"
        );
    }

    #[test]
    fn fixture_pair_families_separate_valid_from_red() {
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
                .all(|f| {
                    let s = f[0].as_str().expect("subject string");
                    s == RED_BATCH || s == RED_LINE_3 || s == RED_LINE_4
                });
            assert!(
                all_subjects_red,
                "every {refuse} fire must carry a red-witness subject, never a valid one"
            );
        }
    }

    #[test]
    fn stratification_is_lawful_for_the_conservation_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": conservation_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only conservation family: {resp}"
        );
    }
}
