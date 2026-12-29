//! Consolidated court for unpinned `insa_*` and `lease_*` test files (R16).
//!
//! Merged from:
//! - `tests/insa_chain_differential.rs` -> `mod insa_chain_differential`
//! - `tests/insa_law_order.rs` -> `mod insa_law_order`
//! - `tests/lease_admission_court.rs` -> `mod lease_admission_court`
//! - `tests/lease_authorization_differential.rs` -> `mod lease_authorization_differential`
//!
//! Pinned `p28_*` files kept untouched:
//! - `tests/p28_determinism_court.rs` (pinned in `Cargo.toml`)
//! - `tests/p28_hot_path_bench.rs` (pinned in `Cargo.toml` and `tests/no_mock_markers.rs`)

mod insa_chain_differential {
    //! Differential chain court (lane L79, L76 rank-1 construction).
    //!
    //! The SAME (pn, ocel) entry stream verified under BOTH engines' fold:
    //! 1. insa's fold (`insa-proof/src/sync.rs::step`, ported byte-for-byte)
    //! 2. graphlaw's fold (`src/receipt_chain`): 131-byte frame + SHA-512 fold.
    //!
    //! Divergence honesty: the two recipes differ — heads must differ; court
    //! asserts shared properties (determinism and truncation monotonicity).

    use graphlaw::receipt_chain::frame::DenialPolarity;
    use graphlaw::receipt_chain::{Andon, ReceiptMeta, build_admission_frame, chain_from_frame};
    use sha2::{Digest, Sha512};

    const FIXTURE: [(u64, u64); 4] = [
        (0x0001_0000_0000_0001, 0x0A00_0000_0000_0001),
        (0x0002_0000_0000_0002, 0x0B00_0000_0000_0002),
        (0x0003_0000_0000_0003, 0x0C00_0000_0000_0003),
        (0x0004_0000_0000_0004, 0x0D00_0000_0000_0004),
    ];

    /// Cross-repo KAT head captured from strata `logchain::chain_head`.
    const INSA_KAT_HEAD_HEX: &str =
        "3f542324c34b8cac1034454421fcc19239ee5896b6278d4d6befbfee3df83c7d";

    /// graphlaw head over the same fixture via build_admission_frame + chain_from_frame (ABI v2 64-byte SHA-512).
    const GRAPHLAW_HEAD_HEX: &str =
        "a20a45de8feba1223d484738b314d79d81ee2cae60cd47c6d09a57d646d30333d13ce8a0d99021fae43fe617a3e139edf4b3a35b42cf14ddc9722747057e6917";

    const GENESIS: [u8; 32] = [0u8; 32];
    const GRAPHLAW_GENESIS: [u8; 64] = [0u8; 64];

    fn kat() -> [u8; 32] {
        let mut h = [0u8; 32];
        for (i, b) in INSA_KAT_HEAD_HEX
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .take(32)
        {
            h[i] = u8::from_str_radix(std::str::from_utf8(b).unwrap(), 16).unwrap();
        }
        h
    }

    fn hex(h: &[u8]) -> String {
        h.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[inline]
    fn ocel_top_byte(w: u64) -> u8 {
        ((w >> 56) & 0xFF) as u8
    }

    #[inline]
    fn insa_step(h: [u8; 32], pn: u64, ocel: u64) -> [u8; 32] {
        let mut hasher = Sha512::new();
        hasher.update(&h);
        hasher.update(&pn.to_be_bytes());
        hasher.update(&ocel.to_be_bytes());
        hasher.update(&u64::from(ocel_top_byte(ocel)).to_be_bytes());
        let digest = hasher.finalize();
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest[..32]);
        out
    }

    fn insa_fold(entries: &[(u64, u64)]) -> [u8; 32] {
        let mut h = GENESIS;
        for &(pn, ocel) in entries {
            h = insa_step(h, pn, ocel);
        }
        h
    }

    fn graphlaw_fold(entries: &[(u64, u64)]) -> [u8; 64] {
        let mut chain = GRAPHLAW_GENESIS;
        for (i, &(pn, ocel)) in entries.iter().enumerate() {
            let payload_hash = graphlaw::canon::sha512_bytes(&{
                let mut b = Vec::with_capacity(16);
                b.extend_from_slice(&pn.to_be_bytes());
                b.extend_from_slice(&ocel.to_be_bytes());
                b
            });
            let meta = ReceiptMeta {
                instruction_id: pn,
                activity_idx: i as u16,
                node_kind: 0,
                ts_ns: None,
                denial: DenialPolarity::ADMITTED,
                andon: Andon::Green,
                object_ids: Vec::new(),
                obligation_count: 0,
            };
            let frame = build_admission_frame(&payload_hash, &chain, &meta, ocel);
            chain = chain_from_frame(&chain, &frame);
        }
        chain
    }

    #[test]
    fn insa_port_reproduces_the_kat_head() {
        assert_eq!(
            hex(&insa_fold(&FIXTURE)),
            INSA_KAT_HEAD_HEX,
            "in-test port of insa's 3-input step drifted from the cross-repo KAT"
        );
    }

    #[test]
    fn both_folds_are_deterministic() {
        let insa_a = insa_fold(&FIXTURE);
        let insa_b = insa_fold(&FIXTURE);
        assert_eq!(insa_a, insa_b, "insa fold non-deterministic");
        assert_eq!(hex(&insa_a), INSA_KAT_HEAD_HEX);

        let g_a = graphlaw_fold(&FIXTURE);
        let g_b = graphlaw_fold(&FIXTURE);
        assert_eq!(g_a, g_b, "graphlaw fold non-deterministic");
        assert_eq!(
            hex(&g_a),
            GRAPHLAW_HEAD_HEX,
            "graphlaw head drifted from pin"
        );
    }

    #[test]
    fn truncation_monotone_both_engines() {
        let short = &FIXTURE[..3];
        let insa_full = insa_fold(&FIXTURE);
        let insa_short = insa_fold(short);
        assert_ne!(insa_short, insa_full, "insa: truncation not detected");
        assert_ne!(hex(&insa_short), INSA_KAT_HEAD_HEX);

        let g_full = graphlaw_fold(&FIXTURE);
        let g_short = graphlaw_fold(short);
        assert_ne!(g_short, g_full, "graphlaw: truncation not detected");
        assert_ne!(hex(&g_short), GRAPHLAW_HEAD_HEX);

        assert_eq!(insa_fold(&FIXTURE), insa_full);
        assert_eq!(graphlaw_fold(&FIXTURE), g_full);
    }

    #[test]
    fn heads_differ_across_engines() {
        let insa_head = insa_fold(&FIXTURE);
        let g_head = graphlaw_fold(&FIXTURE);
        assert_ne!(
            hex(&insa_head),
            hex(&g_head),
            "engines unexpectedly converged — different recipes must not produce \
             the same head over the same entries; investigate before trusting"
        );
        assert_eq!(hex(&insa_head), INSA_KAT_HEAD_HEX);
        assert_eq!(hex(&g_head), GRAPHLAW_HEAD_HEX);
        eprintln!("insa head     = {INSA_KAT_HEAD_HEX}");
        eprintln!("graphlaw head = {}", hex(&g_head));
    }

    #[test]
    fn kat_parses_exactly_32_bytes() {
        let k = kat();
        assert_eq!(hex(&k), INSA_KAT_HEAD_HEX);
        assert_ne!(k, [0u8; 32]);
    }
}

mod insa_law_order {
    //! insa vow-order law checked by graphlaw's LawState/N3 surface
    //! (lane L117, L76 rank-2 consumer side).

    use graphlaw::dialect::Dialect;
    use graphlaw::law::{LawState, Step};
    use graphlaw::rdf::{SparqlEngine, SparqlRequest, SparqlResult};
    use graphlaw::sparql::NativeSparqlEngine;
    use graphlaw::tier::validate_n3_rules;

    const ONTOLOGY_SHA512_32: &str =
        "0cd8241cdb5f052f247cc2696084bd4c3cd6d84548146ccbc9574be1cb07991b";

    const LAWFUL_EDGES: [&str; 8] = [
        "tx-source-pattern",
        "tx-pattern-field",
        "tx-field-motion",
        "tx-motion-receiver",
        "tx-receiver-fruit",
        "tx-fruit-receipt",
        "tx-receipt-rest",
        "tx-rest-seal",
    ];

    const LINK_RULES: &str = "\
@prefix insa: <urn:insa-law:> .\
{ ?a insa:next ?b . ?a insa:edge ?ta . ?ta insa:toState ?m . \
?b insa:edge ?tb . ?tb insa:fromState ?m . } => { ?a insa:linkOk insa:true . } .";

    const VIOLATION_QUERY: &str = "\
SELECT ?a ?b WHERE { \
?b <urn:insa-law:next> ?a . \
?b <urn:insa-law:edge> ?tb . ?tb <urn:insa-law:toState> ?m . \
?a <urn:insa-law:edge> ?ta . ?ta <urn:insa-law:fromState> ?m2 . \
FILTER(?m != ?m2) }";

    fn ontology_path() -> String {
        std::env::var("INSA_LAW_PACK_ONTOLOGY").unwrap_or_else(|_| {
            std::env::var("INSA_LAW_PACK")
                .map(|p| format!("{p}/ontology.ttl"))
                .unwrap_or_else(|_| {
                    format!(
                        "{}/ggen-marketplace/packs/insa-law-pack/ontology.ttl",
                        std::env::var("HOME").expect("HOME set")
                    )
                })
        })
    }

    fn ontology_bytes() -> Vec<u8> {
        let path = ontology_path();
        std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
    }

    fn require_ontology() -> bool {
        let path = ontology_path();
        if std::path::Path::new(&path).is_file() {
            return true;
        }
        eprintln!(
            "BLOCKED: insa-law-pack ontology absent at {path} \
             (set INSA_LAW_PACK_ONTOLOGY to override); courts skipped"
        );
        false
    }

    fn pinned_ontology() -> LawState {
        let bytes = ontology_bytes();
        let got = graphlaw::canon::sha512_hex32(&bytes);
        assert_eq!(
            got, ONTOLOGY_SHA512_32,
            "insa-law-pack ontology.ttl drifted from the pinned SHA-512[..32]"
        );
        LawState::parse(&bytes, Dialect::Turtle, None).expect("ontology parses as Turtle")
    }

    fn rows(state: &LawState, query: &str) -> Vec<String> {
        match NativeSparqlEngine::new()
            .query(
                state.dataset(),
                SparqlRequest {
                    query,
                    base_iri: None,
                    substitutions: &[],
                },
            )
            .expect("SPARQL executes")
        {
            SparqlResult::Solutions { rows, .. } => rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|t| format!("{t:?}"))
                        .collect::<Vec<_>>()
                        .join("|")
                })
                .collect(),
            o => panic!("expected solutions, got {o:?}"),
        }
    }

    fn iri(field: &str) -> &str {
        match field.find("Iri(\"") {
            Some(a) => {
                let a = a + 5;
                let b = field[a..].find('"').expect("Iri closes") + a;
                &field[a..b]
            }
            None => field,
        }
    }

    fn scalar(state: &LawState, query: &str) -> usize {
        rows(state, query).len()
    }

    fn trace_turtle(edges: [&str; 8]) -> String {
        let mut s = String::from("@prefix insa: <urn:insa-law:> .\n");
        for (i, e) in edges.iter().enumerate() {
            let n = i + 1;
            if n < 8 {
                s.push_str(&format!(
                    "insa:step{n} insa:edge insa:{e} ; insa:next insa:step{} .\n",
                    n + 1
                ));
            } else {
                s.push_str(&format!("insa:step{n} insa:edge insa:{e} .\n"));
            }
        }
        s
    }

    fn combined(edges: [&str; 8]) -> LawState {
        let mut bytes = ontology_bytes();
        bytes.extend_from_slice(trace_turtle(edges).as_bytes());
        LawState::parse(&bytes, Dialect::Turtle, None).expect("combined graph parses")
    }

    fn derive_link_ok(state: &LawState) -> LawState {
        let ruleset = validate_n3_rules(LINK_RULES.as_bytes(), None).expect("LINK_RULES validate");
        match state.transition(&Step::DeriveN3 {
            rules: LINK_RULES,
            ruleset: &ruleset,
        }) {
            Ok((child, _receipt)) => child,
            Err(e) => panic!("DeriveN3 refused: {e}"),
        }
    }

    fn state_stem(i: usize) -> &'static str {
        [
            "source", "pattern", "field", "motion", "receiver", "fruit", "receipt", "rest",
        ][i]
    }

    #[test]
    fn ontology_matches_pinned_sha512_32() {
        if !require_ontology() {
            return;
        }
        let _ = pinned_ontology();
    }

    #[test]
    fn exactly_8_transitions_form_the_linear_chain() {
        if !require_ontology() {
            return;
        }
        let ont = pinned_ontology();
        let n = scalar(
            &ont,
            "SELECT ?tx WHERE { ?tx a <urn:insa-law:VowTransition> }",
        );
        assert_eq!(n, 8, "expected exactly 8 VowTransition individuals");

        let got = rows(
            &ont,
            "SELECT ?tx ?ord ?from ?to WHERE { \
             ?tx a <urn:insa-law:VowTransition> ; \
             <urn:insa-law:ordinal> ?ord ; \
             <urn:insa-law:fromState> ?from ; \
             <urn:insa-law:toState> ?to . }",
        );
        assert_eq!(got.len(), 8);

        let mut by_edge: Vec<(String, String, String, String)> = Vec::new();
        for r in &got {
            let cols: Vec<&str> = r.split('|').collect();
            assert_eq!(cols.len(), 4, "row shape: {r}");
            by_edge.push((
                iri(cols[0]).to_string(),
                iri(cols[1]).to_string(),
                iri(cols[2]).to_string(),
                iri(cols[3]).to_string(),
            ));
        }
        by_edge.sort_by(|a, b| a.1.cmp(&b.1));

        for (i, (edge, _ord, from, to)) in by_edge.iter().enumerate() {
            assert!(
                edge.ends_with(LAWFUL_EDGES[i]),
                "ordinal {} is {edge}, expected {}",
                i + 1,
                LAWFUL_EDGES[i]
            );
            assert!(
                from.ends_with(&format!("state-{}", state_stem(i))),
                "edge {} fromState {from}",
                LAWFUL_EDGES[i]
            );
            let want_to = if i == 7 {
                "state-rest".to_string()
            } else {
                format!("state-{}", state_stem(i + 1))
            };
            assert!(
                to.ends_with(&want_to),
                "edge {} toState {to}, expected {want_to}",
                LAWFUL_EDGES[i]
            );
        }
    }

    #[test]
    fn chain_length_declaration_matches_reality() {
        if !require_ontology() {
            return;
        }
        let ont = pinned_ontology();
        let got = rows(
            &ont,
            "SELECT ?n WHERE { <urn:insa-law:pack> <urn:insa-law:chainLength> ?n }",
        );
        assert_eq!(got.len(), 1, "one chainLength declaration");
        assert!(
            got[0].contains('8'),
            "chainLength literal should be 8, got {}",
            got[0]
        );
    }

    #[test]
    fn lawful_trace_passes_n3_and_sparql_legs() {
        if !require_ontology() {
            return;
        }
        let state = combined(LAWFUL_EDGES);
        let derived = derive_link_ok(&state);
        let ok_count = scalar(&derived, "SELECT ?a WHERE { ?a <urn:insa-law:linkOk> ?o }");
        assert_eq!(ok_count, 7, "all 7 adjacent pairs lawful");

        let violations = rows(&state, VIOLATION_QUERY);
        assert!(
            violations.is_empty(),
            "lawful trace must have no violations, got {violations:?}"
        );
    }

    #[test]
    fn transposed_pair_is_flagged_by_both_legs() {
        if !require_ontology() {
            return;
        }
        let mut edges = LAWFUL_EDGES;
        edges.swap(3, 4);
        let state = combined(edges);

        let derived = derive_link_ok(&state);
        let ok_count = scalar(&derived, "SELECT ?a WHERE { ?a <urn:insa-law:linkOk> ?o }");
        assert_eq!(
            ok_count, 4,
            "swapping adjacent edges 4,5 breaks 3 adjacencies"
        );

        let violations = rows(&state, VIOLATION_QUERY);
        assert_eq!(
            violations.len(),
            3,
            "three adjacent pairs violate the chain: {violations:?}"
        );
        let mut broken: Vec<String> = violations
            .iter()
            .map(|v| {
                let cols: Vec<&str> = v.split('|').collect();
                format!(
                    "{}->{}",
                    iri(cols[0]).rsplit(':').next().unwrap(),
                    iri(cols[1]).rsplit(':').next().unwrap()
                )
            })
            .collect();
        broken.sort();
        assert_eq!(
            broken,
            vec![
                "step4->step3".to_string(),
                "step5->step4".to_string(),
                "step6->step5".to_string(),
            ]
        );
    }

    #[test]
    fn reversed_trace_is_flagged() {
        if !require_ontology() {
            return;
        }
        let mut edges = LAWFUL_EDGES;
        edges.reverse();
        let state = combined(edges);
        let violations = rows(&state, VIOLATION_QUERY);
        assert!(
            violations.len() >= 6,
            "reversal breaks most adjacencies, got {}",
            violations.len()
        );
    }
}

mod lease_admission_court {
    //! Lease admission court: Phi_lease => Valid before dispatch.

    use graphlaw::attest::{SigningKey, sign_lease};
    use graphlaw::law::{Ceiling, Lease};
    use serde_json::{Value, json};

    const NOW_FAR: u64 = 4_000_000_000_000;

    fn call(v: Value) -> Value {
        graphlaw::abi::call_json(&v)
    }

    fn data() -> Value {
        json!({"text": "<urn:a:C> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <urn:a:D> .\n<urn:a:x> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:a:C> .\n", "dialect": "ntriples"})
    }

    fn plan_step() -> Value {
        let pre = "<urn:a:x> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:a:C> .";
        let add = "<urn:a:x> <urn:a:p> <urn:a:y> .";
        json!({"step": "plan", "plan": {"actions": [
            {"name": "a1", "pre": pre, "add": add, "del": ""}], "goal": add}})
    }

    fn lease_json(ceiling: &str, scope: &[&str], expires: u64, issued: u64) -> Value {
        json!({"id": "L1", "holder": "h", "ceiling": ceiling, "scope": scope,
               "expires_unix": expires, "issued_unix": issued})
    }

    fn signed(l: &Value, key: &SigningKey) -> Value {
        let parsed = Lease {
            id: "L1".into(),
            holder: "h".into(),
            ceiling: Ceiling::parse(l["ceiling"].as_str().unwrap()).unwrap(),
            scope: l["scope"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap().to_string())
                .collect(),
            expires_unix: l["expires_unix"].as_u64().unwrap(),
            issued_unix: l["issued_unix"].as_u64().unwrap(),
        };
        let s = sign_lease(key, parsed);
        json!({"lease": l, "attestation": {"key_id": s.attestation.key_id,
               "payload_sha512": s.attestation.payload_sha512,
               "signature": s.attestation.signature}})
    }

    fn signed_req(l: &Value, signer: &SigningKey, trusted: &SigningKey, steps: Value) -> Value {
        json!({"op": "law", "data": data(), "signed_lease": signed(l, signer),
               "trusted_keys": [trusted.verifying_key().to_hex()], "steps": steps})
    }

    fn unverified_req(l: Value, steps: Value) -> Value {
        json!({"op": "law", "data": data(), "lease": l, "unverified_lease": true,
               "now_unix": 1000, "steps": steps})
    }

    fn refused(r: &Value) -> (String, String, String) {
        assert_eq!(r["ok"], false, "expected refusal: {r}");
        assert!(
            r.get("receipts").is_none() && r.get("states").is_none(),
            "{r}"
        );
        let d = &r["error"]["details"];
        let s = |k: &str| match &d[k] {
            Value::String(v) => v.clone(),
            Value::Null => String::new(),
            other => panic!("refusal details.{k} must be a string or absent, got {other}: {r}"),
        };
        (s("code"), s("reason"), s("step"))
    }

    fn key() -> SigningKey {
        SigningKey::from_seed([5; 32])
    }

    #[test]
    fn untrusted_key_refused_before_any_step() {
        let l = lease_json("construct", &["derive:rdfs"], NOW_FAR, 0);
        let req = signed_req(
            &l,
            &key(),
            &SigningKey::from_seed([6; 32]),
            json!([{"step": "rdfs"}]),
        );
        let (code, reason, _) = refused(&call(req));
        assert_eq!(
            (code.as_str(), reason.as_str()),
            ("LeaseRefused", "untrusted_key")
        );
    }

    #[test]
    fn tampered_lease_refused_bad_signature() {
        let k = key();
        let l = lease_json("observe", &["derive:rdfs"], NOW_FAR, 0);
        let mut req = signed_req(&l, &k, &k, json!([{"step": "rdfs"}]));
        req["signed_lease"]["lease"]["ceiling"] = json!("construct");
        let (code, reason, _) = refused(&call(req));
        assert_eq!(
            (code.as_str(), reason.as_str()),
            ("LeaseRefused", "bad_signature")
        );
    }

    #[test]
    fn expired_lease_refused_even_when_steps_are_in_scope() {
        let k = key();
        let l = lease_json("construct", &["derive:rdfs"], 1, 0);
        let (code, reason, _) = refused(&call(signed_req(&l, &k, &k, json!([{"step": "rdfs"}]))));
        assert_eq!(
            (code.as_str(), reason.as_str()),
            ("LeaseRefused", "expired")
        );
        let l = lease_json("construct", &["derive:rdfs"], 1000, 0);
        let (_, reason, _) = refused(&call(unverified_req(l, json!([{"step": "rdfs"}]))));
        assert_eq!(reason, "expired");
    }

    #[test]
    fn later_bad_step_refuses_whole_request_up_front() {
        let k = key();
        let l = lease_json("construct", &["derive:rdfs"], NOW_FAR, 0);
        let steps = json!([{"step": "rdfs"}, {"step": "n3", "rules": "{ } => { } ."}]);
        let (code, reason, step) = refused(&call(signed_req(&l, &k, &k, steps)));
        assert_eq!(
            (code.as_str(), reason.as_str(), step.as_str()),
            ("LeaseRefused", "out_of_scope", "derive:n3")
        );
    }

    #[test]
    fn under_ceiling_lease_refused_before_any_step() {
        let k = key();
        let l = lease_json("observe", &["admit:shacl", "derive:rdfs"], NOW_FAR, 0);
        let steps = json!([{"step": "shacl", "shapes": ""}, {"step": "rdfs"}]);
        let (_, reason, step) = refused(&call(signed_req(&l, &k, &k, steps)));
        assert_eq!((reason.as_str(), step.as_str()), ("ceiling", "derive:rdfs"));
    }

    #[test]
    fn plan_honors_presented_lease() {
        let k = key();
        let ok = call(signed_req(
            &lease_json("select", &["admit:plan"], NOW_FAR, 0),
            &k,
            &k,
            json!([plan_step()]),
        ));
        assert_eq!(ok["ok"], true, "{ok}");
        assert_eq!(ok["receipts"][0]["lease_id"], "L1");
        let (_, reason, step) = refused(&call(signed_req(
            &lease_json("observe", &["admit:plan"], NOW_FAR, 0),
            &k,
            &k,
            json!([plan_step()]),
        )));
        assert_eq!((reason.as_str(), step.as_str()), ("ceiling", "admit:plan"));
        let (_, reason, _) = refused(&call(signed_req(
            &lease_json("select", &["derive:rdfs"], NOW_FAR, 0),
            &k,
            &k,
            json!([plan_step()]),
        )));
        assert_eq!(reason, "out_of_scope");
        let (_, reason, _) = refused(&call(signed_req(
            &lease_json("select", &["admit:plan"], 1, 0),
            &k,
            &k,
            json!([plan_step()]),
        )));
        assert_eq!(reason, "expired");
    }

    #[test]
    fn record_receipts_honors_presented_lease_without_scope_row() {
        let k = key();
        let steps = json!([plan_step(), {"step": "record-receipts"}]);
        let ok = call(signed_req(
            &lease_json("select", &["admit:plan"], NOW_FAR, 0),
            &k,
            &k,
            steps,
        ));
        assert_eq!(ok["ok"], true, "{ok}");
        let (_, reason, step) = refused(&call(signed_req(
            &lease_json("observe", &[], 1, 0),
            &k,
            &k,
            json!([{"step": "record-receipts"}]),
        )));
        assert_eq!(
            (reason.as_str(), step.as_str()),
            ("expired", "admit:record-receipts")
        );
        let (_, reason, _) = refused(&call(signed_req(
            &lease_json("observe", &[], NOW_FAR, 0),
            &k,
            &SigningKey::from_seed([6; 32]),
            json!([{"step": "record-receipts"}]),
        )));
        assert_eq!(reason, "untrusted_key");
    }

    #[test]
    fn lease_policy_required_refuses_leaseless_before_any_step() {
        let steps = json!([{"step": "rdfs"}]);
        let ok = call(json!({"op": "law", "data": data(), "steps": steps}));
        assert_eq!(ok["ok"], true, "{ok}");
        let r = call(json!({"op": "law", "data": data(), "steps": steps,
                            "lease_policy": "required"}));
        let (code, _, _) = refused(&r);
        assert_eq!(code, "LeaseRequired");
        let r = call(json!({"op": "law", "data": data(), "steps": steps,
                            "lease_policy": "none-allowed"}));
        assert_eq!(r["ok"], true, "{r}");
        let r = call(json!({"op": "law", "data": data(), "steps": steps,
                            "lease_policy": "whatever"}));
        assert_eq!(r["ok"], false, "{r}");
        let k = key();
        let mut req = signed_req(
            &lease_json("construct", &["derive:rdfs"], NOW_FAR, 0),
            &k,
            &k,
            steps,
        );
        req["lease_policy"] = json!("required");
        let r = call(req);
        assert_eq!(r["ok"], true, "{r}");
    }
}

mod lease_authorization_differential {
    //! Differential court over the kernel's lease-authorization law surface
    //! (composition C14 seed, lane L-wave-C14).

    use graphlaw::attest::{SigningKey, TrustedKeys, sign_lease};
    use graphlaw::dialect::Dialect;
    use graphlaw::law::{Ceiling, FixedClock, LawState, Lease, Step};
    use graphlaw::registry::{LAW_STEPS, LEASE_CEILINGS};

    const CORPUS_SEED: u64 = 0xC14_5EED_0001;
    const CORPUS_LEN: usize = 420;

    struct XorShift(u64);

    impl XorShift {
        fn next_u64(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545F4914F6CDD1D)
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next_u64() % n
        }
        fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
            &xs[self.below(xs.len() as u64) as usize]
        }
    }

    const STEP_NAMES: [&str; 8] = [
        "admit:shacl",
        "derive:n3",
        "derive:hooks",
        "admit:plan",
        "admit:require-receipt",
        "admit:require-signed-receipt",
        "derive:rdfs",
        "derive:owl-rl",
    ];

    const CEILING_NAMES: [&str; 3] = ["observe", "select", "construct"];
    const BOUNDARY_NOWS: [u64; 6] = [0, 999, 1_000, 1_001, 1_500, u64::MAX];

    #[derive(Debug, Clone)]
    struct Case {
        id: usize,
        lease_id: String,
        holder: String,
        ceiling: &'static str,
        scope: Vec<&'static str>,
        expires_unix: u64,
        signed: Option<SignedCase>,
        step: &'static str,
        required: &'static str,
        now_unix: u64,
    }

    #[derive(Debug, Clone, Copy)]
    struct SignedCase {
        issued_unix: u64,
        max_skew_secs: u64,
        trusted: bool,
    }

    fn leak(s: &str) -> &'static str {
        Box::leak(s.to_string().into_boxed_str())
    }

    fn gen_corpus() -> Vec<Case> {
        let mut rng = XorShift(CORPUS_SEED);
        let mut cases = Vec::new();

        let mk = |id: usize,
                  lease_id: &str,
                  ceiling: &str,
                  scope: &[&str],
                  expires: u64,
                  step: &str,
                  required: &str,
                  now: u64| Case {
            id,
            lease_id: lease_id.into(),
            holder: "court".into(),
            ceiling: leak(ceiling),
            scope: scope.iter().map(|s| leak(s)).collect(),
            expires_unix: expires,
            signed: None,
            step: leak(step),
            required: leak(required),
            now_unix: now,
        };
        for args in [
            (
                0,
                "b0",
                "construct",
                &["derive:rdfs"][..],
                1_000,
                "derive:rdfs",
                "construct",
                999,
            ),
            (
                1,
                "b1",
                "construct",
                &["derive:rdfs"],
                1_000,
                "derive:rdfs",
                "construct",
                1_000,
            ),
            (
                2,
                "b2",
                "construct",
                &["derive:rdfs"],
                1_000,
                "derive:rdfs",
                "construct",
                1_001,
            ),
            (
                3,
                "b3",
                "observe",
                &[],
                1_000,
                "derive:rdfs",
                "observe",
                500,
            ),
            (
                4,
                "b4",
                "select",
                &["admit:plan"],
                1_000,
                "admit:plan",
                "select",
                500,
            ),
            (
                5,
                "b5",
                "observe",
                &["admit:plan"],
                1_000,
                "admit:plan",
                "select",
                500,
            ),
            (
                6,
                "b6",
                "select",
                &["admit:plan"],
                1_000,
                "admit:plan",
                "construct",
                500,
            ),
            (
                7,
                "b7",
                "construct",
                &["derive:rdfs"],
                0,
                "derive:rdfs",
                "observe",
                0,
            ),
            (
                8,
                "b8",
                "construct",
                &["derive:rdfs"],
                1_000,
                "derive:nonexistent",
                "construct",
                500,
            ),
            (
                9,
                "b9",
                "observe",
                &["admit:shacl", "admit:plan"],
                1_000,
                "admit:shacl",
                "observe",
                500,
            ),
            (
                10,
                "b10",
                "select",
                &["admit:plan"],
                u64::MAX,
                "admit:plan",
                "select",
                u64::MAX,
            ),
        ] {
            cases.push(mk(
                args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7,
            ));
        }

        while cases.len() < 260 {
            let id = cases.len();
            let scope: Vec<&'static str> = STEP_NAMES
                .iter()
                .copied()
                .filter(|_| rng.below(2) == 0)
                .collect();
            cases.push(Case {
                id,
                lease_id: format!("lease-{id}"),
                holder: format!("agent-{}", rng.below(4)),
                ceiling: rng.pick(&CEILING_NAMES),
                scope,
                expires_unix: *rng.pick(&BOUNDARY_NOWS),
                signed: None,
                step: if rng.below(8) == 0 {
                    "derive:nonexistent"
                } else {
                    rng.pick(&STEP_NAMES)
                },
                required: rng.pick(&CEILING_NAMES),
                now_unix: *rng.pick(&BOUNDARY_NOWS),
            });
        }

        let mut id = cases.len();
        for &trusted in &[true, false] {
            for &(issued, skew, now) in &[
                (1_000u64, 60u64, 1_000u64),
                (1_060, 60, 1_000),
                (1_061, 60, 1_000),
                (2_000, 60, 1_000),
                (500, 60, 1_000),
            ] {
                cases.push(Case {
                    id,
                    lease_id: format!("signed-{id}"),
                    holder: "issuer".into(),
                    ceiling: "construct",
                    scope: vec!["derive:rdfs"],
                    expires_unix: 1_500,
                    signed: Some(SignedCase {
                        issued_unix: issued,
                        max_skew_secs: skew,
                        trusted,
                    }),
                    step: "derive:rdfs",
                    required: "construct",
                    now_unix: now,
                });
                id += 1;
            }
        }

        while cases.len() < CORPUS_LEN {
            let id = cases.len();
            let scope: Vec<&'static str> = STEP_NAMES
                .iter()
                .copied()
                .filter(|_| rng.below(2) == 0)
                .collect();
            cases.push(Case {
                id,
                lease_id: format!("signed-{id}"),
                holder: format!("agent-{}", rng.below(4)),
                ceiling: rng.pick(&CEILING_NAMES),
                scope,
                expires_unix: *rng.pick(&BOUNDARY_NOWS),
                signed: Some(SignedCase {
                    issued_unix: *rng.pick(&BOUNDARY_NOWS),
                    max_skew_secs: [0, 60, 600][rng.below(3) as usize],
                    trusted: rng.below(4) != 0,
                }),
                step: rng.pick(&STEP_NAMES),
                required: rng.pick(&CEILING_NAMES),
                now_unix: *rng.pick(&BOUNDARY_NOWS),
            });
        }

        cases
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Verdict {
        Ok,
        Refused(&'static str),
    }

    struct Reference {
        sabotage_case: Option<usize>,
    }

    impl Reference {
        fn evaluate(&self, c: &Case) -> Verdict {
            if self.sabotage_case == Some(c.id) {
                return Verdict::Refused("ceiling");
            }
            if let Some(s) = &c.signed {
                if !s.trusted {
                    return Verdict::Refused("untrusted_key");
                }
                if s.issued_unix > s.max_skew_secs.saturating_add(c.now_unix) {
                    return Verdict::Refused("clock_skew");
                }
            }
            if c.now_unix >= c.expires_unix {
                return Verdict::Refused("expired");
            }
            if !c.scope.contains(&c.step) {
                return Verdict::Refused("out_of_scope");
            }
            if rank(c.required) > rank(c.ceiling) {
                return Verdict::Refused("ceiling");
            }
            Verdict::Ok
        }
    }

    fn rank(ceiling: &str) -> u8 {
        match ceiling {
            "observe" => 0,
            "select" => 1,
            "construct" => 2,
            other => panic!("reference model: unknown ceiling `{other}`"),
        }
    }

    fn kernel_verdict(c: &Case) -> Verdict {
        let lease = Lease {
            id: c.lease_id.clone(),
            holder: c.holder.clone(),
            ceiling: Ceiling::parse(c.ceiling).expect("corpus ceilings are registry names"),
            scope: c.scope.iter().map(|s| (*s).to_string()).collect(),
            expires_unix: c.expires_unix,
            issued_unix: c.signed.map_or(0, |s| s.issued_unix),
        };
        let map_res = |res: Result<(), graphlaw::law::LawError>| {
            res.map_or_else(
                |e| match e {
                    graphlaw::law::LawError::LeaseRefused { reason, .. } => {
                        Verdict::Refused(reason.as_str())
                    }
                    other => panic!("unexpected kernel error {other:?} on case {}", c.id),
                },
                |()| Verdict::Ok,
            )
        };
        match &c.signed {
            None => {
                map_res(lease.authorize(c.step, Ceiling::parse(c.required).unwrap(), c.now_unix))
            }
            Some(s) => {
                let key = SigningKey::from_seed([7; 32]);
                let mut trusted = TrustedKeys::new();
                if s.trusted {
                    trusted.insert(key.verifying_key());
                }
                let signed = sign_lease(&key, lease);
                let clock = FixedClock(c.now_unix);
                map_res(signed.authorize(
                    c.step,
                    Ceiling::parse(c.required).unwrap(),
                    &trusted,
                    &clock,
                    s.max_skew_secs,
                ))
            }
        }
    }

    fn run_corpus(reference: &Reference) -> Vec<String> {
        let mut divergences = Vec::new();
        for c in &gen_corpus() {
            let want = reference.evaluate(c);
            let got = kernel_verdict(c);
            if want != got {
                divergences.push(format!(
                    "lease_authorization_divergence[case {}]: \
                     lease_id={} holder={} ceiling={} scope={:?} expires_unix={} \
                     signed={:?} step={} required={} now_unix={} \
                     -- reference says {:?}, kernel says {:?}",
                    c.id,
                    c.lease_id,
                    c.holder,
                    c.ceiling,
                    c.scope,
                    c.expires_unix,
                    c.signed,
                    c.step,
                    c.required,
                    c.now_unix,
                    want,
                    got
                ));
            }
        }
        divergences
    }

    #[test]
    fn lease_authorization_kernel_matches_reference_over_corpus() {
        let divergences = run_corpus(&Reference {
            sabotage_case: None,
        });
        assert!(
            divergences.is_empty(),
            "kernel lease authorization diverged from the reference evaluator in {} of {CORPUS_LEN} \
             cases (fail-closed):\n{}",
            divergences.len(),
            divergences.join("\n")
        );
    }

    #[test]
    fn sabotage_twin_flipping_one_reference_verdict_fails_the_court() {
        const SABOTAGED: usize = 137;
        let divergences = run_corpus(&Reference {
            sabotage_case: Some(SABOTAGED),
        });
        assert_eq!(
            divergences.len(),
            1,
            "sabotage twin must produce exactly one divergence, got: {divergences:?}"
        );
        assert!(
            divergences[0].contains(&format!("case {SABOTAGED}")),
            "divergence must name the sabotaged case: {}",
            divergences[0]
        );
        assert!(
            divergences[0].starts_with("lease_authorization_divergence"),
            "divergence must carry the typed divergence prefix: {}",
            divergences[0]
        );
    }

    #[test]
    fn ceiling_order_and_parse_name_inverse_agree_with_reference_ranking() {
        for name in LEASE_CEILINGS {
            let c = Ceiling::parse(name)
                .unwrap_or_else(|| panic!("registry ceiling {name} unparsable"));
            assert_eq!(
                c.name(),
                *name,
                "Ceiling::name/parse not inverse for {name}"
            );
        }
        assert!(
            Ceiling::parse("teleport").is_none(),
            "unknown ceiling must not parse"
        );
        for a in LEASE_CEILINGS {
            for b in LEASE_CEILINGS {
                let (ca, cb) = (Ceiling::parse(a).unwrap(), Ceiling::parse(b).unwrap());
                assert_eq!(
                    ca < cb,
                    rank(a) < rank(b),
                    "kernel ceiling order disagrees with reference ranking on {a} vs {b}"
                );
                assert_eq!(
                    ca == cb,
                    a == b,
                    "kernel ceiling equality disagrees with reference on {a} vs {b}"
                );
                assert_eq!(
                    ca > cb,
                    rank(a) > rank(b),
                    "kernel ceiling order disagrees with reference ranking on {a} vs {b}"
                );
            }
        }
    }

    #[test]
    fn registry_law_steps_agree_with_kernel_step_names_and_ceilings() {
        use graphlaw::hooks::HookPack;

        let empty_state =
            LawState::parse(b"", Dialect::NTriples, None).expect("empty N-Triples state parses");
        let empty_pack = Box::leak(Box::new(
            HookPack::load(&empty_state).expect("empty pack loads"),
        ));
        let empty_plan = Box::leak(Box::new(
            graphlaw::plan::Plan::builder()
                .action("a")
                .build()
                .expect("empty plan builds"),
        ));
        let no_trusted = Box::leak(Box::new(TrustedKeys::new()));
        let empty_ruleset = Box::leak(Box::new(
            graphlaw::tier::validate_n3_rules(b"", None).expect("empty rules"),
        ));

        let kernel_steps: [(&str, &Step<'static>); 9] = [
            ("shacl", &Step::AdmitShacl { shapes_ttl: "" }),
            (
                "n3",
                &Step::DeriveN3 {
                    rules: "",
                    ruleset: empty_ruleset,
                },
            ),
            ("rdfs", &Step::EntailRdfs),
            ("owl-rl", &Step::EntailOwlRl),
            ("sql", &Step::AdmitSql),
            ("hooks", &Step::Hooks { pack: empty_pack }),
            ("plan", &Step::Plan { plan: empty_plan }),
            ("require-receipt", &Step::RequireReceipt { step: "x" }),
            (
                "require-signed-receipt",
                &Step::RequireSignedReceipt {
                    step: "x",
                    trusted: &*no_trusted,
                },
            ),
        ];
        let expected: Vec<String> = LAW_STEPS
            .iter()
            .filter(|r| r.ceiling.is_some())
            .map(|r| prefix_join(r.name))
            .collect();
        let actual: Vec<&str> = kernel_steps.iter().map(|(_, s)| (*s).name()).collect();
        assert_eq!(
            actual, expected,
            "kernel Step names and registry law-step rows disagree"
        );

        for (reg_name, reg_ceiling) in LAW_STEPS
            .iter()
            .filter(|r| r.ceiling.is_some())
            .map(|r| (r.name, r.ceiling.unwrap()))
        {
            let step = kernel_steps
                .iter()
                .find(|(_, s)| (*s).name() == prefix_join(reg_name))
                .map(|(_, s)| *s)
                .unwrap_or_else(|| {
                    panic!("registry law step `{reg_name}` has no kernel Step variant")
                });
            assert_eq!(
                step.required_ceiling().name(),
                reg_ceiling,
                "ceiling mismatch for registry step `{reg_name}`"
            );
        }
        assert!(
            LAW_STEPS
                .iter()
                .any(|r| r.name == "record-receipts" && r.ceiling.is_none()),
            "registry must carry the ceiling-less `record-receipts` row"
        );
    }

    fn prefix_join(reg_name: &str) -> String {
        let prefix = if reg_name == "shacl"
            || reg_name == "sql"
            || reg_name.starts_with("require")
            || reg_name == "plan"
        {
            "admit:"
        } else {
            "derive:"
        };
        format!("{prefix}{reg_name}")
    }
}
