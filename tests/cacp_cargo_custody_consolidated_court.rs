//! Consolidated CACP cargo chain-of-custody Datalog courts.
//!
//! Merges five unpinned court files with shared ABI JSON rule/fact helpers:
//! - `conservation`: `cacp_cargo_chain_of_custody_conservation_datalog_court.rs` (0xE133 CC1..CC3)
//! - `base`: `cacp_cargo_chain_of_custody_datalog_court.rs` (0xE145 R1..R3)
//! - `dl_fixture`: `cacp_cargo_chain_of_custody_dl_fixture_court.rs` (on-disk `.dl` fixture pair)
//! - `seal_continuity`: `cacp_cargo_chain_of_custody_seal_continuity_datalog_court.rs` (0xE145 R4..R5)
//! - `rank_integration`: `cacp_custody_chain_rank_integration_datalog_court.rs` (0xE148 CR1..CR2)
//!
//! Pinned APIs: `graphlaw::abi::call_json` (`"datalog_evidence"`, `"datalog_strata"`).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Shared ABI JSON rule/fact vocabulary -----------------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

fn neutered_rules_for(rules: Vec<Value>, predicate: &str) -> Vec<Value> {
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

// ============================================================================
// Module: conservation (0xE133 CC1..CC3)
// ============================================================================

mod conservation {
    use super::*;

    const REFUSE_0xE133_LINKAGE: &str = "refuse_cacp_0xE133_custody_linkage_missing";
    const REFUSE_0xE133_RECEIVED_LEG: &str = "refuse_cacp_0xE133_received_leg_missing";
    const REFUSE_0xE133_JOIN_BREAK: &str = "refuse_cacp_0xE133_join_break";

    const CUST_PRE: &str = "ni:///sha-512;10yw3vBXYzPKfpMo3APyLeUIDqv-sa_APmlmuAgtXUYL0Riwch5KD8NrXnx4LkPInpcMgqlNFd96MpDKweqQ6Q";
    const CUST_MID: &str = "ni:///sha-512;L4ui30m7vlq7B-mS1s5PL91myUmlePPJ2pXZBEKp8J2tBcucYIXfVpucj9sFQ-3_qK66GLtGxrHyhEJiYIqX1g";
    const CUST_POST: &str = "ni:///sha-512;sCq2XkEM8_KsmkNvWelsAIbFj9ICf31qHRUNHuLuELxQeZWor9gc-fK7r41rjnB1EtqOEA9rvbOwBPlkd2YFig";
    const FOREIGN: &str = "ni:///sha-512;Qx-AcSsuupj0Mlg8rQx_RvEkmb5tZE9hlCBT9XrybCOVgzoUebsBodXFyIlOGqzOh64RMhmIXI9dgSSt-r7_Pw";

    fn custody_rules() -> Vec<Value> {
        let h = "?h";
        let r = "?r";
        let p = "?p";
        vec![
            rule(
                pos(h, REFUSE_0xE133_LINKAGE, "\"fired\""),
                vec![
                    pos(h, "custody_handoff", "\"yes\""),
                    neg(h, "has_custody_record", "\"yes\""),
                ],
            ),
            rule(
                pos(h, REFUSE_0xE133_RECEIVED_LEG, "\"fired\""),
                vec![
                    pos(h, "custody_handoff", "\"yes\""),
                    pos(h, "custody_record_ref", r),
                    neg(r, "custody_received", "\"yes\""),
                ],
            ),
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

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(custody_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("has_custody_record", "is", "edb-only"),
            pos("custody_record_ref", "is", "edb-only"),
            pos("custody_received", "is", "edb-only"),
            pos("received_post", "is", "edb-only"),
            pos("handoff_pre", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(custody_rules(), facts)
    }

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

    #[test]
    fn strata_check_succeeds_over_the_custody_program() {
        let r = call_json(&json!({"op": "datalog_strata", "rules": custody_rules()}));
        assert_eq!(r["ok"], true, "stratification must succeed: {r}");
        let strata = r["strata"].as_object().expect("strata map");
        let has_key =
            |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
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

    #[test]
    fn cc1_fires_iff_no_custody_record_linkage_exists() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("h1", "custody_handoff", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_0xE133_LINKAGE),
            "a handoff with no conservation-record linkage must fire 0xE133; derived: {fired_case}"
        );

        let clean = derive([edb_marker_facts(), conserved_facts()]);
        assert!(
            !fired(&clean, REFUSE_0xE133_LINKAGE),
            "a linked handoff must NOT fire CC1: {clean}"
        );

        let resp = derive_with_rules(
            neutered_rules("has_custody_record"),
            [edb_marker_facts(), conserved_facts()],
        );
        assert!(
            fired(&resp, REFUSE_0xE133_LINKAGE),
            "neutered has_custody_record must flip CC1 ON on the linked case: {resp}"
        );
    }

    #[test]
    fn cc2_fires_iff_linked_record_lacks_the_received_leg() {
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

        let clean = derive([edb_marker_facts(), conserved_facts()]);
        assert!(
            !fired(&clean, REFUSE_0xE133_RECEIVED_LEG),
            "a fully-legged record must NOT fire CC2: {clean}"
        );

        let resp = derive_with_rules(
            neutered_rules("custody_received"),
            [edb_marker_facts(), conserved_facts()],
        );
        assert!(
            fired(&resp, REFUSE_0xE133_RECEIVED_LEG),
            "neutered custody_received must fire CC2 on the clean case (flip): {resp}"
        );
    }

    #[test]
    fn cc3_fires_iff_handoff_pre_differs_from_received_post() {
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

        let clean = derive([edb_marker_facts(), conserved_facts()]);
        assert!(
            !fired(&clean, REFUSE_0xE133_JOIN_BREAK),
            "the conserved join must NOT fire CC3: {clean}"
        );

        let resp = derive_with_rules(
            neutered_rules("received_post"),
            [edb_marker_facts(), conserved_facts()],
        );
        assert!(
            fired(&resp, REFUSE_0xE133_JOIN_BREAK),
            "neutered received_post must fire CC3 on the clean case (flip): {resp}"
        );
    }

    #[test]
    fn join_break_is_independent_of_the_linkage_family() {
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
}

// ============================================================================
// Module: base (0xE145 R1..R3)
// ============================================================================

mod base {
    use super::*;

    const REFUSE_R1: &str = "refuse_cacp_0xE145_transfer_without_prior_link";
    const REFUSE_R2: &str = "refuse_cacp_0xE145_transfer_without_release_link";
    const REFUSE_R3: &str = "refuse_cacp_0xE145_custody_without_seal_material";

    fn custody_rules() -> Vec<Value> {
        let t = "?t";
        let e = "?e";
        vec![
            rule(
                pos(t, REFUSE_R1, "\"fired\""),
                vec![
                    pos(t, "custody_transfer", "\"yes\""),
                    neg(t, "links_prior", "\"yes\""),
                ],
            ),
            rule(
                pos(t, REFUSE_R2, "\"fired\""),
                vec![
                    pos(t, "custody_transfer", "\"yes\""),
                    neg(t, "links_release", "\"yes\""),
                ],
            ),
            rule(
                pos(e, REFUSE_R3, "\"fired\""),
                vec![
                    pos(e, "custody_entity", "\"yes\""),
                    neg(e, "carries_seal", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(custody_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("links_prior", "is", "edb-only"),
            pos("links_release", "is", "edb-only"),
            pos("carries_seal", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(custody_rules(), facts)
    }

    fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        !fired(&resp, REFUSE_R1) && !fired(&resp, REFUSE_R2) && !fired(&resp, REFUSE_R3)
    }

    #[test]
    fn r1_fires_iff_transfer_lacks_prior_link() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("t1", "custody_transfer", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R1),
            "custody-transfer without a prior custody event must fire R1; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "links_prior", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R1),
            "chained custody-transfer must NOT fire R1; derived: {clean}"
        );

        let neutered_fires = derive_with_rules(
            neutered_rules("links_prior"),
            [
                edb_marker_facts(),
                vec![
                    pos("t1", "custody_transfer", "\"yes\""),
                    pos("t1", "links_prior", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&neutered_fires, REFUSE_R1),
            "neutered links_prior must make the chained transfer fire R1 (mutation kill)"
        );
        assert!(
            neutered_silent(
                "custody_transfer",
                vec![
                    vec![pos("t1", "links_prior", "\"yes\"")],
                    vec![pos("t1", "links_release", "\"yes\"")],
                ],
            ),
            "neutered custody_transfer body atom must silence the family (no vacuous fire)"
        );
    }

    #[test]
    fn r2_fires_iff_transfer_lacks_release_link() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("t2", "custody_transfer", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R2),
            "custody-transfer without a release receipt must fire R2; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("t2", "custody_transfer", "\"yes\""),
                pos("t2", "links_prior", "\"yes\""),
                pos("t2", "links_release", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R2) && !fired(&clean, REFUSE_R1),
            "fully chained custody-transfer must NOT fire R1 or R2; derived: {clean}"
        );

        let prior_only = derive([
            edb_marker_facts(),
            vec![
                pos("t3", "custody_transfer", "\"yes\""),
                pos("t3", "links_prior", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&prior_only, REFUSE_R2) && !fired(&prior_only, REFUSE_R1),
            "prior-only transfer must fire R2 exactly; derived: {prior_only}"
        );

        let release_only = derive([
            edb_marker_facts(),
            vec![
                pos("t4", "custody_transfer", "\"yes\""),
                pos("t4", "links_release", "\"yes\""),
            ],
        ]);
        assert!(
            fired(&release_only, REFUSE_R1) && !fired(&release_only, REFUSE_R2),
            "release-only transfer must fire R1 exactly; derived: {release_only}"
        );

        let neutered_fires = derive_with_rules(
            neutered_rules("links_release"),
            [
                edb_marker_facts(),
                vec![
                    pos("t2", "custody_transfer", "\"yes\""),
                    pos("t2", "links_release", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&neutered_fires, REFUSE_R2),
            "neutered links_release must make the release-linked transfer fire R2 (mutation kill)"
        );
    }

    #[test]
    fn r3_fires_iff_custody_entity_lacks_seal_material() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("e1", "custody_entity", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R3),
            "custody payload without seal material must fire R3; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("e1", "custody_entity", "\"yes\""),
                pos("e1", "carries_seal", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R3),
            "sealed custody payload must NOT fire R3; derived: {clean}"
        );

        let neutered_fires = derive_with_rules(
            neutered_rules("carries_seal"),
            [
                edb_marker_facts(),
                vec![
                    pos("e1", "custody_entity", "\"yes\""),
                    pos("e1", "carries_seal", "\"yes\""),
                ],
            ],
        );
        assert!(
            fired(&neutered_fires, REFUSE_R3),
            "neutered carries_seal must make the sealed payload fire R3 (mutation kill)"
        );
    }

    #[test]
    fn stratification_is_lawful_for_the_custody_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": custody_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only custody family: {resp}"
        );
    }
}

// ============================================================================
// Module: dl_fixture (on-disk .dl fixture pair for 0xE145)
// ============================================================================

mod dl_fixture {
    use super::*;

    const VALID_DL: &str = include_str!("cacp_cargo_chain_of_custody.dl");
    const RED_DL: &str = include_str!("cacp_cargo_chain_of_custody_red_witness.dl");

    const REFUSE_R1: &str = "refuse_cacp_0xE145_transfer_without_prior_link";
    const REFUSE_R2: &str = "refuse_cacp_0xE145_transfer_without_release_link";
    const REFUSE_R3: &str = "refuse_cacp_0xE145_custody_without_seal_material";

    const FAMILY_HEADS: [&str; 3] = [REFUSE_R1, REFUSE_R2, REFUSE_R3];

    #[derive(Debug, Clone, PartialEq)]
    struct Atom {
        negated: bool,
        pred: String,
    }

    #[derive(Debug, Clone)]
    struct Fixture {
        facts: Vec<(String, String)>,
        rules: Vec<(String, Vec<Atom>)>,
    }

    fn parse_fixture(text: &str) -> Fixture {
        let code: String = text
            .lines()
            .map(|l| match l.find("//") {
                Some(i) => &l[..i],
                None => l,
            })
            .collect::<Vec<_>>()
            .join("\n");

        let mut facts = Vec::new();
        let mut rules = Vec::new();

        let mut declared: Vec<String> = Vec::new();
        for rest in split_statements(&code, ".decl") {
            let name = rest
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !name.is_empty() {
                declared.push(name);
            }
        }

        let fact_re = |s: &str| -> Vec<(String, String)> {
            let mut out = Vec::new();
            let bytes = s.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                match s[i..].find('(') {
                    Some(off) => {
                        let open = i + off;
                        let head = &s[..open];
                        let name: String = head
                            .chars()
                            .rev()
                            .take_while(|c| c.is_alphanumeric() || *c == '_')
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect();
                        if let Some(close_rel) = s[open..].find(')') {
                            let close = open + close_rel;
                            let args = s[open + 1..close].trim();
                            if let Some(q0) = args.find('"') {
                                if let Some(q1_rel) = args[q0 + 1..].find('"') {
                                    let sym = &args[q0 + 1..q0 + 1 + q1_rel];
                                    if !name.is_empty() {
                                        out.push((name, sym.to_string()));
                                    }
                                }
                            }
                            i = close + 1;
                        } else {
                            i = open + 1;
                        }
                    }
                    None => break,
                }
            }
            out
        };

        let mut rest = code.as_str();
        while let Some(colon) = rest.find(":-") {
            let before = &rest[..colon];
            let open = before.rfind('(').expect("rule head '('");
            let head: String = before[..open]
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let _ = rest[open + 1..colon].trim();
            let body_and_after = &rest[colon + 2..];
            let dot = body_and_after.find('.').expect("rule terminator");
            let body_text = &body_and_after[..dot];
            let mut body = Vec::new();
            for atom_text in body_text.split(',') {
                let t = atom_text.trim();
                let (negated, t) = if let Some(tail) = t.strip_prefix("not ") {
                    (true, tail.trim())
                } else {
                    (false, t)
                };
                let open_a = t.find('(').expect("atom '('");
                let pred: String = t[..open_a]
                    .chars()
                    .rev()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                assert!(!pred.is_empty(), "unparseable atom: {t}");
                body.push(Atom { negated, pred });
            }
            rules.push((head, body));
            rest = &body_and_after[dot + 1..];
        }

        for (pred, sym) in fact_re(&code) {
            if pred.starts_with("refuse_cacp_") {
                continue;
            }
            facts.push((pred, sym));
        }
        let _ = declared;
        Fixture { facts, rules }
    }

    fn split_statements<'a>(code: &'a str, marker: &str) -> Vec<&'a str> {
        let mut out = Vec::new();
        let mut rest = code;
        while let Some(i) = rest.find(marker) {
            let after = &rest[i + marker.len()..];
            match after.find(|c| c == '.' || c == '\n') {
                Some(j) => {
                    out.push(&after[..j]);
                    rest = &after[j..];
                }
                None => break,
            }
        }
        out
    }

    fn rules_to_abi(rules: &[(String, Vec<Atom>)]) -> Vec<Value> {
        rules
            .iter()
            .map(|(head, body)| {
                let body_atoms: Vec<Value> = body
                    .iter()
                    .map(|a| {
                        if a.negated {
                            neg("?v", &a.pred, "\"yes\"")
                        } else {
                            pos("?v", &a.pred, "\"yes\"")
                        }
                    })
                    .collect();
                rule(pos("?v", head, "\"yes\""), body_atoms)
            })
            .collect()
    }

    fn facts_to_abi(facts: &[(String, String)]) -> Vec<Vec<Value>> {
        facts
            .iter()
            .map(|(p, s)| vec![pos(s, p, "\"yes\"")])
            .collect()
    }

    fn fired_any(resp: &Value) -> bool {
        FAMILY_HEADS.iter().any(|h| fired(resp, h))
    }

    #[test]
    fn fixture_parses_to_exactly_the_0xE145_family() {
        for (name, text) in [("valid", VALID_DL), ("red", RED_DL)] {
            let fx = parse_fixture(text);
            assert_eq!(fx.rules.len(), 3, "{name}: 3 family rules");
            let heads: Vec<_> = fx.rules.iter().map(|(h, _)| h.as_str()).collect();
            for h in FAMILY_HEADS {
                assert!(heads.contains(&h), "{name}: missing head {h}");
            }
            for (_, body) in &fx.rules {
                for a in body {
                    if a.negated {
                        assert!(
                            ["links_prior", "links_release", "carries_seal"]
                                .contains(&a.pred.as_str()),
                            "unexpected negated predicate {a:?}"
                        );
                    } else {
                        assert!(
                            ["custody_transfer", "custody_entity"].contains(&a.pred.as_str()),
                            "unexpected positive predicate {a:?}"
                        );
                    }
                }
            }
            assert!(!fx.facts.is_empty(), "{name}: no facts parsed");
        }
    }

    #[test]
    fn fixture_heads_match_sibling_court_constants() {
        let fx = parse_fixture(VALID_DL);
        for (h, body) in &fx.rules {
            let expect = match h.as_str() {
                REFUSE_R1 => vec![("custody_transfer", false), ("links_prior", true)],
                REFUSE_R2 => vec![("custody_transfer", false), ("links_release", true)],
                REFUSE_R3 => vec![("custody_entity", false), ("carries_seal", true)],
                other => panic!("unexpected head {other}"),
            };
            let got: Vec<(&str, bool)> =
                body.iter().map(|a| (a.pred.as_str(), a.negated)).collect();
            assert_eq!(got, expect, "fixture rule for {h} drifted");
        }
    }

    #[test]
    fn valid_fixture_admits_and_red_witness_kills_r1_exactly() {
        let fxv = parse_fixture(VALID_DL);
        let rx = parse_fixture(RED_DL);

        let admitted = derive_with_rules(rules_to_abi(&fxv.rules), facts_to_abi(&fxv.facts));
        assert!(
            !fired_any(&admitted),
            "VALID fixture must admit: {admitted}"
        );

        let refused = derive_with_rules(rules_to_abi(&rx.rules), facts_to_abi(&rx.facts));
        assert!(
            fired(&refused, REFUSE_R1),
            "RED witness must fire R1: {refused}"
        );
        assert!(
            !fired(&refused, REFUSE_R2),
            "RED witness keeps release link — R2 must stay silent: {refused}"
        );
        assert!(
            !fired(&refused, REFUSE_R3),
            "RED witness carries seal — R3 must stay silent: {refused}"
        );
    }

    #[test]
    fn fixture_program_is_stratified() {
        let fx = parse_fixture(VALID_DL);
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": rules_to_abi(&fx.rules),
        }));
        assert_eq!(resp["ok"], true, "strata check must accept: {resp}");
    }

    #[test]
    fn neutered_binding_predicate_silences_each_family_on_the_same_facts() {
        let rx = parse_fixture(RED_DL);
        for (target, silenced_heads) in [
            ("custody_transfer", &[REFUSE_R1, REFUSE_R2][..]),
            ("custody_entity", &[REFUSE_R3][..]),
        ] {
            let neutered: Vec<(String, Vec<Atom>)> = rx
                .rules
                .iter()
                .map(|(h, body)| {
                    (
                        h.clone(),
                        body.iter()
                            .map(|a| {
                                if a.pred == target {
                                    Atom {
                                        negated: a.negated,
                                        pred: format!("{target}_NEUTERED"),
                                    }
                                } else {
                                    a.clone()
                                }
                            })
                            .collect(),
                    )
                })
                .collect();
            let resp = derive_with_rules(rules_to_abi(&neutered), facts_to_abi(&rx.facts));
            for head in silenced_heads {
                assert!(
                    !fired(&resp, head),
                    "neutered {target} must silence {head} (court vacuous): {resp}"
                );
            }
        }
    }
}

// ============================================================================
// Module: seal_continuity (0xE145 R4..R5)
// ============================================================================

mod seal_continuity {
    use super::*;

    const REFUSE_R4: &str = "refuse_cacp_0xE145_transfer_prior_not_origin";
    const REFUSE_R5: &str = "refuse_cacp_0xE145_transfer_release_not_receipt";

    fn continuity_rules() -> Vec<Value> {
        let t = "?t";
        vec![
            rule(
                pos(t, REFUSE_R4, "\"fired\""),
                vec![
                    pos(t, "custody_transfer", "\"yes\""),
                    neg(t, "prior_is_origin", "\"yes\""),
                ],
            ),
            rule(
                pos(t, REFUSE_R5, "\"fired\""),
                vec![
                    pos(t, "custody_transfer", "\"yes\""),
                    neg(t, "release_is_receipt", "\"yes\""),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(continuity_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("prior_is_origin", "is", "edb-only"),
            pos("release_is_receipt", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(continuity_rules(), facts)
    }

    fn neutered_fires(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
        let resp = derive_with_rules(neutered_rules(predicate), facts);
        fired(&resp, REFUSE_R4) || fired(&resp, REFUSE_R5)
    }

    #[test]
    fn r4_fires_iff_transfer_prior_is_not_an_origin() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("t1", "custody_transfer", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R4),
            "custody-transfer without a typed-origin prior must fire R4; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "prior_is_origin", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R4),
            "typed-origin-chained custody-transfer must NOT fire R4; derived: {clean}"
        );

        assert!(
            neutered_fires(
                "prior_is_origin",
                vec![
                    vec![pos("t1", "custody_transfer", "\"yes\"")],
                    vec![pos("t1", "prior_is_origin", "\"yes\"")],
                ]
            ),
            "neutered prior_is_origin must make the typed-chained transfer fire R4 (mutation kill)"
        );

        let type_only = derive([
            edb_marker_facts(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "prior_is_origin", "\"yes\""),
                pos("t1", "release_is_receipt", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&type_only, REFUSE_R4) && !fired(&type_only, REFUSE_R5),
            "fully typed transfer must not fire R4 or R5; derived: {type_only}"
        );
    }

    #[test]
    fn r5_fires_iff_transfer_release_is_not_a_receipt() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![pos("t2", "custody_transfer", "\"yes\"")],
        ]);
        assert!(
            fired(&fired_case, REFUSE_R5),
            "custody-transfer without a typed-release end must fire R5; derived: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("t2", "custody_transfer", "\"yes\""),
                pos("t2", "release_is_receipt", "\"yes\""),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_R5),
            "typed-release-chained custody-transfer must NOT fire R5; derived: {clean}"
        );

        assert!(
            neutered_fires(
                "release_is_receipt",
                vec![
                    vec![pos("t2", "custody_transfer", "\"yes\"")],
                    vec![pos("t2", "release_is_receipt", "\"yes\"")],
                ]
            ),
            "neutered release_is_receipt must make the typed-chained transfer fire R5 (mutation kill)"
        );
    }

    #[test]
    fn stratification_is_lawful_for_the_seal_continuity_family() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": continuity_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must accept the EDB-only seal-continuity family: {resp}"
        );
    }
}

// ============================================================================
// Module: rank_integration (0xE148 CR1..CR2)
// ============================================================================

mod rank_integration {
    use super::*;

    const REFUSE_CR1: &str = "refuse_cacp_0xE148_custody_rank_not_conserved";
    const REFUSE_CR2: &str = "refuse_cacp_0xE148_custody_release_out_of_order";

    fn custody_rank_rules() -> Vec<Value> {
        let t = "?t";
        let p = "?p";
        let r = "?r";
        vec![
            rule(
                pos(t, REFUSE_CR1, "\"fired\""),
                vec![
                    pos(t, "custody_transfer", "\"yes\""),
                    pos(t, "custody_prior_ref", p),
                    neg(t, "custody_join_conserved", p),
                ],
            ),
            rule(
                pos(t, REFUSE_CR2, "\"fired\""),
                vec![
                    pos(t, "custody_transfer", "\"yes\""),
                    pos(t, "custody_release_ref", r),
                    neg(t, "release_after_transfer", r),
                ],
            ),
        ]
    }

    fn neutered_rules(predicate: &str) -> Vec<Value> {
        neutered_rules_for(custody_rank_rules(), predicate)
    }

    fn edb_marker_facts() -> Vec<Value> {
        vec![
            pos("custody_transfer", "is", "edb-only"),
            pos("custody_prior_ref", "is", "edb-only"),
            pos("custody_join_conserved", "is", "edb-only"),
            pos("custody_release_ref", "is", "edb-only"),
            pos("release_after_transfer", "is", "edb-only"),
        ]
    }

    fn edb_marker_facts_for_cr2() -> Vec<Value> {
        vec![
            pos("custody_transfer", "is", "edb-only"),
            pos("custody_release_ref", "is", "edb-only"),
            pos("release_after_transfer", "is", "edb-only"),
        ]
    }

    fn derive<I: IntoIterator<Item = Vec<Value>>>(facts: I) -> Value {
        derive_with_rules(custody_rank_rules(), facts)
    }

    #[test]
    fn cr1_fires_iff_transfer_lacks_conserved_prior_join() {
        let fired_case = derive([
            edb_marker_facts(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "custody_prior_ref", "p1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_CR1),
            "custody transfer without a conserved prior-event join must fire CR1: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "custody_prior_ref", "p1"),
                pos("t1", "custody_join_conserved", "p1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_CR1),
            "custody transfer with a conserved prior-event join must NOT fire CR1"
        );

        let boundary = derive([
            edb_marker_facts(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "custody_prior_ref", "p1"),
                pos("t1", "custody_join_conserved", "p9"),
            ],
        ]);
        assert!(
            fired(&boundary, REFUSE_CR1),
            "conserved-join edge to an unrelated prior event leaves (t1, p1) unconserved: CR1 fires"
        );

        let flipped = derive_with_rules(
            neutered_rules("custody_join_conserved"),
            [
                edb_marker_facts(),
                vec![
                    pos("t1", "custody_transfer", "\"yes\""),
                    pos("t1", "custody_prior_ref", "p1"),
                    pos("t1", "custody_join_conserved", "p1"),
                ],
            ],
        );
        assert!(
            fired(&flipped, REFUSE_CR1),
            "neutered custody_join_conserved must flip CR1 ON on the clean case: {flipped}"
        );

        let not_transfer = derive([
            edb_marker_facts(),
            vec![
                pos("o1", "custody_origin", "\"yes\""),
                pos("o1", "custody_prior_ref", "p1"),
            ],
        ]);
        assert!(
            !fired(&not_transfer, REFUSE_CR1),
            "non-transfer custody event must NOT fire CR1 (0xE145 base-shape ground)"
        );
    }

    #[test]
    fn cr2_fires_iff_release_does_not_follow_the_transfer() {
        let fired_case = derive([
            edb_marker_facts_for_cr2(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "custody_release_ref", "r1"),
            ],
        ]);
        assert!(
            fired(&fired_case, REFUSE_CR2),
            "transfer whose release receipt is not ordered after it must fire CR2: {fired_case}"
        );

        let clean = derive([
            edb_marker_facts_for_cr2(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "custody_release_ref", "r1"),
                pos("t1", "release_after_transfer", "r1"),
            ],
        ]);
        assert!(
            !fired(&clean, REFUSE_CR2),
            "transfer ordered before its release receipt must NOT fire CR2"
        );

        let boundary = derive([
            edb_marker_facts_for_cr2(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "custody_release_ref", "r1"),
                pos("t1", "custody_release_ref", "r9"),
                pos("t1", "release_after_transfer", "r9"),
            ],
        ]);
        assert!(
            fired(&boundary, REFUSE_CR2),
            "order edge to an unrelated receipt leaves (t1, r1) unordered: CR2 fires"
        );

        let flipped = derive_with_rules(
            neutered_rules("release_after_transfer"),
            [
                edb_marker_facts_for_cr2(),
                vec![
                    pos("t1", "custody_transfer", "\"yes\""),
                    pos("t1", "custody_release_ref", "r1"),
                    pos("t1", "release_after_transfer", "r1"),
                ],
            ],
        );
        assert!(
            fired(&flipped, REFUSE_CR2),
            "neutered release_after_transfer must flip CR2 ON on the clean case: {flipped}"
        );

        let not_transferred = derive([
            edb_marker_facts_for_cr2(),
            vec![pos("r1", "custody_release", "\"yes\"")],
        ]);
        assert!(
            !fired(&not_transferred, REFUSE_CR2),
            "release receipt with no referencing transfer must NOT fire CR2 (base-shape ground)"
        );
    }

    #[test]
    fn red_witness_facts_fire_the_families() {
        let resp = derive([
            [edb_marker_facts(), edb_marker_facts_for_cr2()].concat(),
            vec![
                pos("t1", "custody_transfer", "\"yes\""),
                pos("t1", "custody_prior_ref", "p1"),
                pos("t1", "custody_release_ref", "r1"),
            ],
        ]);
        assert!(
            fired(&resp, REFUSE_CR1) && fired(&resp, REFUSE_CR2),
            "the red-witness facts must fire CR1 and CR2: {resp}"
        );
    }

    #[test]
    fn program_stratifies_above_stratum_zero() {
        let resp = call_json(&json!({
            "op": "datalog_strata",
            "rules": custody_rank_rules(),
        }));
        assert_eq!(
            resp["ok"], true,
            "datalog_strata must evaluate, not refuse: {resp}"
        );
        assert_ne!(
            resp["stratifiable"], false,
            "custody rank-integration program must be stratifiable: {resp}"
        );
    }
}
