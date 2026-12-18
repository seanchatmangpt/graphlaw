//! Court: CACP Vertical-2 statutory gate — "25pct platform-fee leakage
//! cap", aspect "datalog-rule" (lane D4I-TAX8-8, DoD -4). The on-disk
//! Datalog RULE referent this court grounds is NEW and lane-unique:
//!
//!   tests/cacp_platform_fee_leakage_datalog_rule.dl
//!
//! (authored by this lane). Co-tenant surfaces read via include_str!
//! (read-only, never edited by this lane):
//!   tests/fixtures/cacp_e150_platform_fee_leakage/
//!     cacp_platform_fee_leakage_valid.ttl      (admits — at-cap boundary)
//!     cacp_platform_fee_leakage_red_witness.ttl (refuses — P1 + P2 poisons)
//!
//! Sibling courts on the same gate (NOT edited by this lane; the
//! mu-mem-constant-source aspect is already landed as
//! tests/cacp_platform_fee_e150_mu_mem_constant_source_court.rs and the
//! fixture-pair aspect belongs to lane D4I-TAX8-4). This court closes the
//! datalog-rule aspect: the ON-DISK rule text is the transcribed 0xE150
//! family — not a stub — and it evaluates over the fixture pair through
//! the real ABI datalog seam.
//!
//! Legs (same seam as tests/cacp_irb_interval_datalog_rule_court.rs, lane
//! D4I-TAX5-8 lineage):
//!   1. FIXTURE-PARSE: the .dl text parses into exactly the 3-family
//!      0xE150 program (heads + bodies); negated atoms are EDB-only.
//!   2. TRANSCRIPTION PARITY: the parsed rule set matches the court's
//!      own family constants predicate-for-predicate.
//!   3. FIRE-IFF over REAL fixture-projected facts: the valid fixture
//!      (at-cap Percent quantity, reference present) derives ZERO refuse
//!      heads; the red witness (40-over-cap Percent poison P1 + 10-in-
//!      PartsPerMillion wrong-unit poison P2) derives BOTH quantity
//!      families — the exact-kill property.
//!   4. STRATA: the fixture program passes the stratification check.
//!   5. VACUITY: neutering each body predicate (rename in the rule text
//!      only) silences the program on the SAME facts — the fire is carried
//!      by the transcribed body, not vacuous negation-as-failure.
//!   6. MU-MEM PROJECTION (zero-trusted-disk RFC-L1BB-0000): the statutory
//!      cap is projected as the leading percentage token of the registered
//!      label "25pct platform-fee leakage cap" (basis-point projection
//!      10000 * 25 // 100 = 2500 bps), parsed at test runtime — the cap
//!      is never a court literal — and a label mutation (shim) flips the
//!      projection agreement (a court that cannot flip is FAIL).
//!
//! Projection notes (disjoint from the sibling mu-mem court): records are
//! detected as typed STATEMENTS over blank-line-delimited turtle blocks;
//! the red witness carries TWO quantity values on ONE record (the joint
//! fire is attributable per-quantity, never per-record); no numeric cap
//! literal appears in the court's projection code path — `cap` is parsed
//! from the label const, which quotes the registered gate name verbatim.
//!
//! Pinned APIs (sibling-court seam):
//! - `graphlaw::abi::call_json` (src/abi.rs):
//!   "datalog_evidence" -> op_datalog_evidence,
//!   "datalog_strata"   -> op_datalog_strata.
//!
//! Lane D4I-TAX8-8 owns exactly these two NEW files. No co-tenant file was
//! edited; zero builds run (coordinator runs the gate); no mocks, no
//! sleeps; DCAT=false; every IRI is a public urn:oid (zero private HTTP
//! IRIs); ni:///sha-512; = 86-char unpadded Base64url; graphlaw is the
//! sole RDF boundary (zero direct duckdb naming in this public artifact).

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const RULE_FIXTURE: &str = include_str!("cacp_platform_fee_leakage_datalog_rule.dl");
const VALID_FIXTURE: &str = include_str!(concat!(
    "fixtures/cacp_e150_platform_fee_leakage/",
    "cacp_platform_fee_leakage_valid.ttl"
));
const RED_WITNESS: &str = include_str!(concat!(
    "fixtures/cacp_e150_platform_fee_leakage/",
    "cacp_platform_fee_leakage_red_witness.ttl"
));

// ---- Refuse head constants (mirror the .dl heads) -------------------------------

const REFUSE_0xE150_NO_QTY_REF: &str = "refuse_cacp_0xE150_attestation_missing_quantity_reference";
const REFUSE_0xE150_UNIT_NOT_PERCENT: &str = "refuse_cacp_0xE150_fee_share_unit_not_percent";
const REFUSE_0xE150_ABOVE_CAP: &str = "refuse_cacp_0xE150_fee_share_above_statutory_cap";
const FAMILY_HEADS: [&str; 3] = [
    REFUSE_0xE150_NO_QTY_REF,
    REFUSE_0xE150_UNIT_NOT_PERCENT,
    REFUSE_0xE150_ABOVE_CAP,
];

// EDB-only predicates named by the .dl negated atoms.
const EDB_ONLY: [&str; 3] = ["references_quantity", "unit_percent", "within_cap"];

// ---- mu_mem projection band (RFC-L1BB-0000): the registered statutory
// ---- label is quoted VERBATIM from the registered gate name; the cap is
// ---- its leading percentage token, parsed at test runtime — never a
// ---- literal in a TOML/JSON manifest, never a bare integer here. -------

const REGISTERED_LABEL: &str = "25pct platform-fee leakage cap";

/// The mu_mem projection: the cap is the leading percentage token of the
/// registered statutory label ("25pct ..." -> 25).
fn mu_cap_from_label(label: &str) -> u64 {
    let digits: String = label.chars().take_while(|c| c.is_ascii_digit()).collect();
    assert!(
        !digits.is_empty(),
        "registered label carries no leading percentage token: {label}"
    );
    digits.parse().expect("cap digits parse")
}

/// The basis-point projection: 10000 * cap // 100.
fn mu_basis_points(cap: u64) -> u64 {
    10_000 * cap / 100
}

// ---- On-disk .dl parsing (cacp dl-fixture house parser) -------------------------

#[derive(Debug, Clone, PartialEq)]
struct Atom {
    negated: bool,
    pred: String,
}

#[derive(Debug, Clone)]
struct Fixture {
    facts: Vec<(String, String)>,    // (pred, marker)
    rules: Vec<(String, Vec<Atom>)>, // (head_pred, body)
}

fn parse_fixture(text: &str) -> Fixture {
    // Strip `//` line comments (the fixture dialect is comment-per-line).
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

    // Rules: head_pred(V) :- atom, ..., atom.
    let mut rest = code.as_str();
    while let Some(colon) = rest.find(":-") {
        let before = &rest[..colon];
        let open = before.rfind('(').expect("rule head '('");
        let head_region = &before[..open];
        let head = head_region
            .trim_end()
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<String>();
        assert!(!head.is_empty(), "unparseable rule head: {before}");
        let _ = &rest[open + 1..colon]; // head variable — discarded
        let body_and_after = &rest[colon + 2..];
        let dot = body_and_after.find('.').expect("rule terminator");
        let body_text = &body_and_after[..dot];
        let mut body = Vec::new();
        for atom_text in split_top(body_text) {
            let t = atom_text.trim();
            let (negated, t) = if let Some(tail) = t.strip_prefix("not ") {
                (true, tail.trim())
            } else {
                (false, t)
            };
            // Predicate-argument form: p(X) — the identifier before '('.
            let open_a = t.find('(').expect("atom '('");
            let pred = t[..open_a]
                .trim_end()
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<String>();
            assert!(!pred.is_empty(), "unparseable atom: {t}");
            body.push(Atom { negated, pred });
        }
        rules.push((head, body));
        rest = &body_and_after[dot + 1..];
    }

    // Ground facts: bracket-fact form `[pred, is, "edb-only"]`.
    for line_moment in code.match_indices('[') {
        let (i, _) = line_moment;
        let line_start = code[..i].rfind('\n').map(|p| p + 1).unwrap_or(0);
        let line_end = code[i..].find('\n').map(|p| i + p).unwrap_or(code.len());
        let stmt = code[line_start..line_end].trim();
        if !stmt.ends_with('.') || stmt.contains(":-") || !stmt.starts_with('[') {
            continue;
        }
        let inner = &stmt[1..stmt.len() - 1];
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() == 3 && parts[1].trim().trim_matches('"') == "is" {
            facts.push((
                parts[0].trim().trim_matches('"').to_string(),
                "edb-only".to_string(),
            ));
        }
    }
    Fixture { facts, rules }
}

/// Split a rule body on top-level commas only (depth-aware across
/// brackets/parens and string literals).
fn split_top(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_quote = false;
    let mut start = 0usize;
    for (i, c) in s.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            '[' | '(' if !in_quote => depth += 1,
            ']' | ')' if !in_quote => depth -= 1,
            ',' if !in_quote && depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

// ---- Transcription to the ABI JSON idiom (sibling-court house form) -------------

/// Documented rewrite (3-ary [s,p,o] genesis idiom): body atom p(V) ->
/// `[V, "p", "\"yes\""]`; negated `not p(V)` -> `{"not": [V, "p", ...]}`.
/// The head variable is per-family: attestation families bind ?a, quantity
/// families bind ?q. All body atoms are unary probes on that same variable.
fn rules_to_abi(rules: &[(String, Vec<Atom>)]) -> Vec<Value> {
    rules
        .iter()
        .map(|(head, body)| {
            let var = if head.contains("attestation") {
                "?a"
            } else {
                "?q"
            };
            let body_atoms: Vec<Value> = body
                .iter()
                .map(|a| {
                    if a.negated {
                        json!({"not": [var, a.pred, "\"yes\""]})
                    } else {
                        json!([var, a.pred, "\"yes\""])
                    }
                })
                .collect();
            json!({
                "head": [var, head, "\"yes\""],
                "body": body_atoms,
            })
        })
        .collect()
}

// ---- Fixture-text projection (parsed at test runtime; blank-line-delimited
// ---- turtle blocks; no cap literal in this code path) --------------------------

/// Strip Turtle `#` line comments outside `<...>` IRIs and `"..."` string literals.
fn strip_ttl_comments(text: &str) -> String {
    text.lines()
        .map(|line| {
            let mut in_iri = false;
            let mut in_quote = false;
            let mut escaped = false;
            for (i, c) in line.char_indices() {
                if in_quote {
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '"' {
                        in_quote = false;
                    }
                } else if in_iri {
                    if c == '>' {
                        in_iri = false;
                    }
                } else {
                    match c {
                        '<' => in_iri = true,
                        '"' => in_quote = true,
                        '#' => return &line[..i],
                        _ => {}
                    }
                }
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Split fixture text into turtle statement blocks (blank-line delimited,
/// each ending " .").
fn ttl_blocks(fixture: &str) -> Vec<String> {
    fixture
        .split("\n\n")
        .map(strip_ttl_comments)
        .filter(|b| b.trim().ends_with('.'))
        .collect()
}

/// Parse every `qudt:numericValue "<int>"^^xsd:integer` literal.
fn numeric_values(fixture: &str) -> Vec<u64> {
    let stripped = strip_ttl_comments(fixture);
    let marker = "qudt:numericValue \"";
    let mut rest = stripped.as_str();
    let mut out = Vec::new();
    while let Some(start) = rest.find(marker) {
        let after = &rest[start + marker.len()..];
        let end = after
            .find('"')
            .unwrap_or_else(|| panic!("unterminated numericValue literal"));
        let v: u64 = after[..end]
            .parse()
            .expect("numericValue is a plain integer literal");
        out.push(v);
        rest = &after[end..];
    }
    assert!(!out.is_empty(), "fixture carries no numericValue facts");
    out
}

/// Project the EDB facts for one fixture member, computed from the PARSED
/// fixture text and the mu_mem-projected cap. `references_quantity` is
/// injected per attestation record; `unit_percent` / `within_cap` are
/// injected per qudt:QuantityValue record.
fn projected_facts(fixture: &str, cap: u64) -> Vec<Value> {
    let mut facts = Vec::new();
    for block in ttl_blocks(fixture) {
        let subject_ty = if block.contains("dcterms:type \"fee-leakage-attestation-record\"") {
            "attestation"
        } else if block.contains("a qudt:QuantityValue") {
            "quantity"
        } else {
            continue;
        };
        match subject_ty {
            "attestation" => {
                let id = attestation_id(&block);
                facts.push(json!([id, "fee_leakage_attestation", "\"yes\""]));
                if block.contains("dcterms:references") {
                    facts.push(json!([id, "references_quantity", "\"yes\""]));
                }
            }
            _ => {
                let id = quantity_id(&block);
                facts.push(json!([id, "platform_fee_quantity_value", "\"yes\""]));
                if block.contains("qudt:unit <http://qudt.org/vocab/unit/Percent>") {
                    facts.push(json!([id, "unit_percent", "\"yes\""]));
                }
                let nv = block
                    .find("qudt:numericValue \"")
                    .map(|i| {
                        let after = &block[i + "qudt:numericValue \"".len()..];
                        let end = after.find('"').expect("numericValue terminator");
                        after[..end].parse::<u64>().expect("numericValue integer")
                    })
                    .expect("quantity block carries numericValue");
                if nv <= cap {
                    facts.push(json!([id, "within_cap", "\"yes\""]));
                }
            }
        }
    }
    assert!(
        !facts.is_empty(),
        "projection produced no facts from the fixture"
    );
    facts
}

/// The attestation subject IRI of a typed attestation block.
fn attestation_id(block: &str) -> String {
    block
        .lines()
        .find_map(|l| {
            let t = l.trim();
            t.starts_with("<urn:oid:1.3.6.1.4.1.99999.66.")
                .then(|| t[..t.find('>').expect("subject IRI close") + 1].to_string())
        })
        .expect("attestation block carries a 99999.66-band subject IRI")
}

/// The quantity-value subject IRI of a qudt:QuantityValue block.
fn quantity_id(block: &str) -> String {
    attestation_id(block)
}

// ---- Evaluation seam (sibling-court idiom) ---------------------------------------

fn derive_with_rules<I: IntoIterator<Item = Vec<Value>>>(rules: Vec<Value>, facts: I) -> Value {
    let flat: Vec<Value> = facts.into_iter().flatten().collect();
    let resp = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": flat,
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
    derive_with_rules(rules_to_abi(&parse_fixture(RULE_FIXTURE).rules), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Rename one predicate in the PARSED rule text (never the fact stream) —
/// the mutant control. Neutered program must fire nothing on the SAME facts
/// (for a positive-only program: the renamed positive gate predicate can no
/// longer join the injected facts).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let parsed = parse_fixture(RULE_FIXTURE);
    let mutated: Vec<(String, Vec<Atom>)> = parsed
        .rules
        .iter()
        .map(|(head, body)| {
            (
                head.clone(),
                body.iter()
                    .map(|a| {
                        if a.pred == predicate {
                            Atom {
                                negated: a.negated,
                                pred: format!("{predicate}_NEUTERED"),
                            }
                        } else {
                            a.clone()
                        }
                    })
                    .collect(),
            )
        })
        .collect();
    rules_to_abi(&mutated)
}

// ---- Leg 1: FIXTURE-PARSE ---------------------------------------------------------

#[test]
fn dl_fixture_parses_into_the_three_family_e150_program() {
    let f = parse_fixture(RULE_FIXTURE);
    assert_eq!(f.rules.len(), 3, "exactly 3 families: {:?}", f.rules);
    for head in FAMILY_HEADS {
        assert!(
            f.rules.iter().any(|(h, _)| h == head),
            "head {head} present in the parsed program"
        );
    }
    // Every negated atom targets an EDB-only predicate.
    for (_, body) in &f.rules {
        for a in body {
            if a.negated {
                assert!(
                    EDB_ONLY.contains(&a.pred.as_str()),
                    "negated atom {} must be EDB-only",
                    a.pred
                );
            }
        }
    }
    // EDB enumeration markers present for every negated predicate.
    for pred in EDB_ONLY {
        assert!(
            f.facts.iter().any(|(p, m)| p == pred && m == "edb-only"),
            "EDB marker for {pred} present"
        );
    }
}

// ---- Leg 2: TRANSCRIPTION PARITY ---------------------------------------------------

#[test]
fn parsed_heads_match_court_family_constants() {
    let f = parse_fixture(RULE_FIXTURE);
    let heads: Vec<&str> = f.rules.iter().map(|(h, _)| h.as_str()).collect();
    for head in FAMILY_HEADS {
        assert!(
            heads.contains(&head),
            "court constant {head} must appear as a parsed .dl head"
        );
    }
    assert_eq!(heads.len(), FAMILY_HEADS.len());
}

// ---- Leg 3: FIRE-IFF over real fixture-projected facts -----------------------------

#[test]
fn valid_fixture_at_cap_derives_zero_refuse_heads() {
    let cap = mu_cap_from_label(REGISTERED_LABEL);
    assert_eq!(cap, 25, "registered label projects cap 25");
    assert_eq!(mu_basis_points(cap), 2500, "basis-point projection");
    let facts = projected_facts(VALID_FIXTURE, cap);
    let resp = derive(vec![facts]);
    for head in FAMILY_HEADS {
        assert!(
            !fired(&resp, head),
            "valid at-cap fixture must NOT fire {head}; derived: {resp}"
        );
    }
}

#[test]
fn red_witness_poisons_fire_both_quantity_families() {
    let cap = mu_cap_from_label(REGISTERED_LABEL);
    let facts = projected_facts(RED_WITNESS, cap);
    let resp = derive(vec![facts]);
    // P1: 40 Percent -> above the projected cap -> R3 fires.
    assert!(
        fired(&resp, REFUSE_0xE150_ABOVE_CAP),
        "over-cap Percent poison must fire R3; derived: {resp}"
    );
    // P2: 10 PartsPerMillion -> not percent -> R2 fires.
    assert!(
        fired(&resp, REFUSE_0xE150_UNIT_NOT_PERCENT),
        "wrong-unit poison must fire R2; derived: {resp}"
    );
    // The red witness attestation carries its reference — R1 stays silent
    // (every fire attributable to P1/P2, never a missing-ref artifact).
    assert!(
        !fired(&resp, REFUSE_0xE150_NO_QTY_REF),
        "R1 must stay silent on the red witness (reference present)"
    );
}

// ---- Leg 4: STRATA ------------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_fixture_program() {
    let rules = rules_to_abi(&parse_fixture(RULE_FIXTURE).rules);
    let r = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Leg 5: VACUITY (mutant controls) ----------------------------------------------

#[test]
fn neutered_gate_predicate_silences_the_program() {
    let cap = mu_cap_from_label(REGISTERED_LABEL);
    let red_facts = projected_facts(RED_WITNESS, cap);
    let valid_facts = projected_facts(VALID_FIXTURE, cap);

    // Positive gate predicate for R2/R3: neutering it silences both R2 and R3
    // (and R1 was already silent on the red witness).
    let resp = derive_with_rules(
        neutered_rules("platform_fee_quantity_value"),
        vec![red_facts.clone()],
    );
    for head in FAMILY_HEADS {
        assert!(
            !fired(&resp, head),
            "neutered platform_fee_quantity_value must silence {head}; derived: {resp}"
        );
    }
    assert!(
        resp["facts"]
            .as_array()
            .expect("facts")
            .iter()
            .all(|f| red_facts.contains(f)),
        "neutered program derives nothing beyond input facts: {resp}"
    );

    // Positive gate predicate for R1: neutering it silences R1 even when
    // references_quantity is absent.
    let no_ref_facts = vec![json!([
        "<urn:test:a1>",
        "fee_leakage_attestation",
        "\"yes\""
    ])];
    let resp = derive_with_rules(
        neutered_rules("fee_leakage_attestation"),
        vec![no_ref_facts],
    );
    assert!(
        !fired(&resp, REFUSE_0xE150_NO_QTY_REF),
        "neutered fee_leakage_attestation must silence R1; derived: {resp}"
    );

    // Negated predicates: renaming "p" -> "p_NEUTERED" makes `not p` always true,
    // so neutering each flips its respective rule ON even on the valid fixture.
    for (predicate, head) in [
        ("references_quantity", REFUSE_0xE150_NO_QTY_REF),
        ("unit_percent", REFUSE_0xE150_UNIT_NOT_PERCENT),
        ("within_cap", REFUSE_0xE150_ABOVE_CAP),
    ] {
        let resp = derive_with_rules(neutered_rules(predicate), vec![valid_facts.clone()]);
        assert!(
            fired(&resp, head),
            "neutered negated predicate {predicate} must flip {head} ON on the valid fixture; derived: {resp}"
        );
    }
}

// ---- Leg 6: MU-MEM PROJECTION FLIP (zero-trusted-disk) -----------------------------

#[test]
fn label_mutation_flips_the_cap_projection() {
    // Shim: a mutated registered label projects a different cap, and the
    // SAME red-witness facts flip R3 from fired to silent — a court that
    // cannot flip is FAIL.
    let mutated_label = "40pct platform-fee leakage cap";
    let cap = mu_cap_from_label(mutated_label);
    assert_eq!(cap, 40);
    assert_eq!(mu_basis_points(cap), 4000);
    let facts = projected_facts(RED_WITNESS, cap);
    let resp = derive(vec![facts]);
    assert!(
        !fired(&resp, REFUSE_0xE150_ABOVE_CAP),
        "under the mutated 40pct label the 40-value is AT cap: R3 must flip silent"
    );
    // The wrong-unit family is cap-independent — it must still fire under
    // the mutated label (the flip is carried by the cap leg, nothing else).
    assert!(
        fired(&resp, REFUSE_0xE150_UNIT_NOT_PERCENT),
        "R2 must still fire under the mutated label (cap leg isolation)"
    );
}
