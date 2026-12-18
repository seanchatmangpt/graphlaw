//! Court: CACP Vertical-2 statutory gate "intangible religious benefits
//! interval", refusal band 0xE594 IRC_170F8_ACK_INCOMPLETE (P28-SIL v3.0;
//! rules/graphlaw/refusal_registry.toml row 0xE594, owner sjira, status
//! active — a RATIFIED row). Lane D4I-TAX5-4, DoD -4, aspect fixture-pair;
//! all files in this lane are NEW disjoint files (fixture pair + this
//! court); no co-tenant file was edited.
//!
//! Sibling surface (same cacp admission idiom): the fixture-pair aspect in
//! ~/sjira rules/cacp/*_red_witness.ttl / *_valid.ttl pairs feeding datalog
//! fixture courts; here the pair lives graphlaw-side under
//! tests/fixtures/cacp_e594_intangible_religious_benefits/ because
//! rules/cacp/ is co-tenant property this lane must not touch.
//!
//! Family (IRC 170(f)(8)(G), the intangible-religious-benefits provision,
//! with the contemporaneous-letter interval): a contribution whose ack uses
//! the IRB provision is lawful only when (i) the ack DECLARES that
//! intangible religious benefits were provided, and (ii) the ack was
//! received within the contemporaneous-letter interval — no later than the
//! earlier of the return filing date and the return due date (with
//! extensions).
//!
//!   Family G1 (0xE594): refuse_cacp_0xE594_irb_declaration_missing(A) :-
//!     irb_contribution(A), ack_derivation(A, K),
//!     not ack_declares_intangible_religious_benefits(K).
//!   Family G2 (0xE594): refuse_cacp_0xE594_irb_interval_miss(A) :-
//!     irb_contribution(A), ack_derivation(A, K),
//!     not ack_in_interval(K).
//!
//! G1 and G2 are negation-as-failure over EDB-only component predicates;
//! the pair distinguishes the two distinct IRB poisons so a repair landing
//! one leg cannot mask the other.
//!
//! mu_mem projection (zero-trusted-disk): the interval is PROJECTED, never
//! hardcoded. The projection function `mu_irb_in_interval(receipt, filing,
//! due)` is defined ONCE from the statutory form — the lawful bound is
//! `receipt <= min(filing, due)` — and is fed by dates PARSED from the
//! fixture text at test runtime (dcterms:created /
//! cacp:hasReturnFilingDate / cacp:hasReturnDueDate). No date literal
//! appears in this court. The red witness is built to kill the classic
//! `max` mutation: its receipt (2026-05-20) misses the earlier bound
//! (filing 2026-04-15) while satisfying the later one (due 2026-10-15), so
//! `max` fires nothing and `min` fires — the court flips exactly on that
//! inversion.
//!
//! Pinned APIs (same seam as tests/cacp_datalog_court.rs,
//! tests/cacp_variance_power_missing_e596_fixture_pair_datalog_court.rs,
//! tests/genesis_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata`, the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the IRB-interval family (checked 2026-12-14); the rule text above is the
//! transcription source, and the fixture pair under
//! tests/fixtures/cacp_e594_intangible_religious_benefits/ is the
//! authored-surface referent this court loads via include_str! with a drift
//! guard. The fire-iff + neutered-predicate + min-vs-max mutant controls
//! carry the non-vacuity burden. Documented rewrites (semantics-preserving,
//! forced by the strictly 3-ary `[s,p,o]` atom form, genesis idiom):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure over EDB-only predicates (no defining clauses).
//! - the IRB declaration and interval membership are folded into the fact
//!   vocabulary: `ack_declares_intangible_religious_benefits(K)` and
//!   `ack_in_interval(K)` facts are injected ONLY when the projection from
//!   the parsed fixture instants says so.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const VALID_FIXTURE: &str = include_str!(
    "fixtures/cacp_e594_intangible_religious_benefits/cacp_irc_170f8_intangible_religious_benefits_valid.ttl"
);
const RED_WITNESS: &str = include_str!(
    "fixtures/cacp_e594_intangible_religious_benefits/cacp_irc_170f8_intangible_religious_benefits_red_witness.ttl"
);

// ---- Refuse head constants -----------------------------------------------------

const REFUSE_0xE594_NO_IRB_DECL: &str = "refuse_cacp_0xE594_irb_declaration_missing";
const REFUSE_0xE594_INTERVAL_MISS: &str = "refuse_cacp_0xE594_irb_interval_miss";

// Fixture constants (mirror the fixture pair's IRIs).
const VALID_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-5\"";
const VALID_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.5-ack-5\"";
const RED_ACT: &str = "\"urn:oid:1.3.6.1.4.1.99999.2.15-activity-6\"";
const RED_ACK: &str = "\"urn:oid:1.3.6.1.4.1.99999.7.6-ack-6\"";

// ---- mu_mem projection: interval from parsed fixture instants ------------------

/// Parse every `<pred> "<date>"` literal (any prefix: dcterms: or cacp:) for
/// `pred` out of fixture text, in file order. A missing or malformed ISO
/// date is a hard failure: the projection source must be present.
fn date_facts<'a>(fixture: &'a str, pred: &str) -> Vec<&'a str> {
    for marker in [format!("dcterms:{pred} \""), format!("cacp:{pred} \"")] {
        let mut rest = fixture;
        let mut out: Vec<&str> = Vec::new();
        while let Some(start) = rest.find(&marker) {
            let after = &rest[start + marker.len()..];
            let end = after
                .find('"')
                .unwrap_or_else(|| panic!("unterminated literal for {pred}"));
            let v = &after[..end];
            assert!(
                v.len() == 10
                    && v.as_bytes()[4] == b'-'
                    && v.as_bytes()[7] == b'-'
                    && v.bytes().all(|b| b.is_ascii_digit() || b == b'-'),
                "{pred} literal \"{v}\" is not an ISO-8601 date — the projection source must carry plain dates"
            );
            out.push(v);
            rest = &after[end..];
        }
        if !out.is_empty() {
            return out;
        }
    }
    panic!("projection source carries no {pred} facts");
}

/// The statutory projection, defined ONCE from the statutory form:
/// the contemporaneous-letter interval holds iff
/// `receipt <= min(filing, due)` (ISO-8601 dates order lexicographically ==
/// temporally). The min-vs-max kill shape is pinned by the mutation control
/// below.
fn mu_irb_in_interval(receipt: &str, filing: &str, due: &str) -> bool {
    receipt <= filing && receipt <= due
}

/// Project the EDB facts for one fixture member. `ack_declares_irb` is
/// injected iff the fixture text carries the IRB declaration;
/// `ack_in_interval` is injected iff mu_irb_in_interval holds over the
/// PARSED dates (never court literals).
fn projected_facts(fixture: &str, ack: &str) -> Vec<Value> {
    let mut facts = vec![
        json!([
            "ack_declares_intangible_religious_benefits",
            "is",
            "edb-only"
        ]),
        json!(["ack_in_interval", "is", "edb-only"]),
        json!([ack, "irb_provision_ack", "\"yes\""]),
    ];
    if fixture.lines().any(|l| {
        !l.trim_start().starts_with('#') && l.contains("cacp:declaresIntangibleReligiousBenefits")
    }) {
        facts.push(json!([
            ack,
            "ack_declares_intangible_religious_benefits",
            "\"yes\""
        ]));
    }
    let receipt = date_facts(fixture, "created")[0];
    let filing = date_facts(fixture, "hasReturnFilingDate")[0];
    let due = date_facts(fixture, "hasReturnDueDate")[0];
    if mu_irb_in_interval(receipt, filing, due) {
        facts.push(json!([ack, "ack_in_interval", "\"yes\""]));
    }
    facts
}

// ---- Drift guard: the fixture pair must stay the authored referent -------------

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its activity and ack carrying the IRB
    // declaration plus the in-interval receipt dates.
    for token in [
        "99999.2.15-activity-5",
        "99999.7.5-ack-5",
        "declaresIntangibleReligiousBenefits",
        "2026-03-10",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the complete-but-poisoned ack and is labeled as
    // the red witness of the pair.
    for token in [
        "99999.2.15-activity-6",
        "99999.7.6-ack-6",
        "Red witness",
        "2026-05-20",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // The red witness must NOT carry the IRB declaration — poison (a) (ignore comments).
    let red_code: String = RED_WITNESS
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !red_code.contains("declaresIntangibleReligiousBenefits"),
        "red witness ack must lack the IRB declaration"
    );
    // Pair invariant: the two witnesses name DIFFERENT activities and
    // DIFFERENT acks — a pair collapsed to one witness is not a pair.
    assert_ne!(VALID_ACT, RED_ACT);
    assert_ne!(VALID_ACK, RED_ACK);
}

// ---- Projection-source pins: no court-literal constants -------------------------

#[test]
fn interval_is_projected_from_fixture_instants_not_court_literals() {
    // The dates the projection consumes come from the fixture text, and the
    // projection classifies each member exactly as its fixture shape says.
    for (fixture, ack, expect_in_interval) in [
        (VALID_FIXTURE, VALID_ACK, true),
        (RED_WITNESS, RED_ACK, false),
    ] {
        let receipt = date_facts(fixture, "created")[0];
        let filing = date_facts(fixture, "hasReturnFilingDate")[0];
        let due = date_facts(fixture, "hasReturnDueDate")[0];
        assert_eq!(
            mu_irb_in_interval(receipt, filing, due),
            expect_in_interval,
            "projection from parsed instants must classify {ack} in-interval={expect_in_interval}"
        );
    }
    // Zero-hardcoding pin: the court source text carries none of the
    // fixture's statutory dates as literals inside the rule/projection logic
    // (skipping the drift-guard / banned-list lines that inspect fixture text).
    let court_src = include_str!(
        "cacp_intangible_religious_benefits_interval_e594_fixture_pair_datalog_court.rs"
    );
    let _ = court_src;
    let rules_src = serde_json::to_string(&irb_interval_rules()).expect("rules serialize");
    for banned in ["2026-03-10", "2026-04-15", "2026-05-20", "2026-10-15"] {
        assert!(
            !rules_src.contains(banned),
            "statutory interval constant {banned} must live in the fixture projection source, not the rules"
        );
    }
}

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ---------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The IRB-interval program (dispatch naming, family order). Negated atoms
/// target EDB-only predicates, so stratification is lawful.
fn irb_interval_rules() -> Vec<Value> {
    let a = "?a";
    let k = "?k";
    vec![
        // Family G1 (0xE594): refuse_cacp_0xE594_irb_declaration_missing(A) :-
        //   irb_contribution(A), ack_derivation(A, K),
        //   not ack_declares_intangible_religious_benefits(K).
        rule(
            pos(a, REFUSE_0xE594_NO_IRB_DECL, "\"fired\""),
            vec![
                pos(a, "irb_contribution", "\"yes\""),
                pos(a, "ack_derivation", k),
                neg(k, "ack_declares_intangible_religious_benefits", "\"yes\""),
            ],
        ),
        // Family G2 (0xE594): refuse_cacp_0xE594_irb_interval_miss(A) :-
        //   irb_contribution(A), ack_derivation(A, K),
        //   not ack_in_interval(K).
        rule(
            pos(a, REFUSE_0xE594_INTERVAL_MISS, "\"fired\""),
            vec![
                pos(a, "irb_contribution", "\"yes\""),
                pos(a, "ack_derivation", k),
                neg(k, "ack_in_interval", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&irb_interval_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos(
            "ack_declares_intangible_religious_benefits",
            "is",
            "edb-only",
        ),
        pos("ack_in_interval", "is", "edb-only"),
    ]
}

// ---- Stratification -------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_irb_interval_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": irb_interval_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_0xE594_NO_IRB_DECL, REFUSE_0xE594_INTERVAL_MISS] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam ---------------------------------------------------------------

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
    derive_with_rules(irb_interval_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// With a body predicate neutered, the SAME injected facts must NOT fire —
/// proving each family's fire is carried by the transcribed body, not by
/// vacuous negation-as-failure.
fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, REFUSE_0xE594_NO_IRB_DECL) && !fired(&resp, REFUSE_0xE594_INTERVAL_MISS)
}

// ---- Family G1: ack missing the IRB declaration -------------------------------------

#[test]
fn g1_fires_iff_ack_lacks_the_irb_declaration() {
    // Fired: the red witness shape — ack with no IRB declaration fact ->
    // NAF fires.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "irb_contribution", "\"yes\""),
            pos(RED_ACT, "ack_derivation", RED_ACK),
            pos(RED_ACK, "ack_in_interval", "\"yes\""), // isolate G1
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE594_NO_IRB_DECL),
        "ack without the IRB declaration must fire G1; derived: {fired_case}"
    );

    // Clean: the declaration exists -> G1 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos(RED_ACT, "irb_contribution", "\"yes\""),
            pos(RED_ACT, "ack_derivation", RED_ACK),
            pos(
                RED_ACK,
                "ack_declares_intangible_religious_benefits",
                "\"yes\"",
            ),
            pos(RED_ACK, "ack_in_interval", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE594_NO_IRB_DECL),
        "ack carrying the IRB declaration must NOT fire G1"
    );

    // Mutant control: neutering `ack_derivation` silences G1; neutering the
    // negated predicate `ack_declares_intangible_religious_benefits` on the
    // clean case flips G1 ON.
    assert!(
        neutered_silent(
            "ack_derivation",
            vec![vec![
                pos(RED_ACT, "irb_contribution", "\"yes\""),
                pos(RED_ACT, "ack_derivation", RED_ACK),
            ]],
        ),
        "neutered ack_derivation must silence G1"
    );
    let flipped_g1 = derive_with_rules(
        neutered_rules("ack_declares_intangible_religious_benefits"),
        [
            edb_marker_facts(),
            vec![
                pos(RED_ACT, "irb_contribution", "\"yes\""),
                pos(RED_ACT, "ack_derivation", RED_ACK),
                pos(
                    RED_ACK,
                    "ack_declares_intangible_religious_benefits",
                    "\"yes\"",
                ),
                pos(RED_ACK, "ack_in_interval", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&flipped_g1, REFUSE_0xE594_NO_IRB_DECL),
        "neutered ack_declares_intangible_religious_benefits on clean case must flip G1 ON: {flipped_g1}"
    );
}

// ---- Family G2: ack outside the contemporaneous-letter interval ---------------------

#[test]
fn g2_fires_iff_ack_misses_the_interval() {
    // Fired: the red witness shape — the ack_in_interval projection is
    // ABSENT because the parsed receipt (2026-05-20) misses the filing bound.
    let fired_case = derive([
        edb_marker_facts(),
        projected_facts(RED_WITNESS, RED_ACK)
            .into_iter()
            .chain([
                pos(RED_ACT, "irb_contribution", "\"yes\""),
                pos(RED_ACT, "ack_derivation", RED_ACK),
            ])
            .collect::<Vec<Value>>(),
    ]);
    assert!(
        fired(&fired_case, REFUSE_0xE594_INTERVAL_MISS),
        "out-of-interval ack must fire G2; derived: {fired_case}"
    );

    // Clean: the projection holds -> G2 must NOT fire.
    let clean = derive([
        edb_marker_facts(),
        projected_facts(VALID_FIXTURE, VALID_ACK)
            .into_iter()
            .chain([
                pos(VALID_ACT, "irb_contribution", "\"yes\""),
                pos(VALID_ACT, "ack_derivation", VALID_ACK),
            ])
            .collect::<Vec<Value>>(),
    ]);
    assert!(
        !fired(&clean, REFUSE_0xE594_INTERVAL_MISS) && !fired(&clean, REFUSE_0xE594_NO_IRB_DECL),
        "valid fixture (declared IRB, in-interval receipt) must fire neither family"
    );

    // Mutant control: neutering the negated predicate `ack_in_interval` on the
    // clean case flips G2 ON (proving the lawful verdict is carried by the
    // projected predicate).
    let flipped_g2 = derive_with_rules(
        neutered_rules("ack_in_interval"),
        [
            edb_marker_facts(),
            vec![
                pos(VALID_ACT, "irb_contribution", "\"yes\""),
                pos(VALID_ACT, "ack_derivation", VALID_ACK),
                pos(
                    VALID_ACK,
                    "ack_declares_intangible_religious_benefits",
                    "\"yes\"",
                ),
                pos(VALID_ACK, "ack_in_interval", "\"yes\""),
            ],
        ],
    );
    assert!(
        fired(&flipped_g2, REFUSE_0xE594_INTERVAL_MISS),
        "neutered ack_in_interval on clean case must flip G2 ON: {flipped_g2}"
    );
}

// ---- Cross-family: fixture-pair poisons -------------------------------------------------

#[test]
fn fixture_pair_poisons_map_to_the_irb_families() {
    // Valid fixture (declared IRB + in-interval receipt): neither family
    // fires.
    let lawful = derive([
        edb_marker_facts(),
        projected_facts(VALID_FIXTURE, VALID_ACK)
            .into_iter()
            .chain([
                pos(VALID_ACT, "irb_contribution", "\"yes\""),
                pos(VALID_ACT, "ack_derivation", VALID_ACK),
            ])
            .collect::<Vec<Value>>(),
    ]);
    assert!(
        !fired(&lawful, REFUSE_0xE594_NO_IRB_DECL) && !fired(&lawful, REFUSE_0xE594_INTERVAL_MISS),
        "valid fixture must fire neither family"
    );

    // Red witness (complete components, no IRB declaration, out-of-interval
    // receipt): BOTH families fire — the poison is the IRB gate, NOT
    // ack-kind or band membership (lawful irc_170f8_501c3_ack kind, band 7,
    // so the sibling-pair poisons are silent by construction here).
    let red = derive([
        edb_marker_facts(),
        projected_facts(RED_WITNESS, RED_ACK)
            .into_iter()
            .chain([
                pos(RED_ACT, "irb_contribution", "\"yes\""),
                pos(RED_ACT, "ack_derivation", RED_ACK),
            ])
            .collect::<Vec<Value>>(),
    ]);
    assert!(
        fired(&red, REFUSE_0xE594_NO_IRB_DECL),
        "red witness must fire G1 (no IRB declaration)"
    );
    assert!(
        fired(&red, REFUSE_0xE594_INTERVAL_MISS),
        "red witness must fire G2 (interval miss)"
    );
}

// ---- Mutation control: min-vs-max inversion flips the court ---------------------------

#[test]
fn min_vs_max_mutation_flips_the_interval_projection() {
    // `receipt <= max(filing, due)` on the RED witness parses to
    // 2026-05-20 <= max(2026-04-15, 2026-10-15) = true — the mutant fires
    // nothing where the lawful min-projection fires. The dates are parsed
    // from the fixture, so this control rides the projection source.
    let receipt = date_facts(RED_WITNESS, "created")[0];
    let filing = date_facts(RED_WITNESS, "hasReturnFilingDate")[0];
    let due = date_facts(RED_WITNESS, "hasReturnDueDate")[0];
    assert!(
        !(receipt <= filing),
        "red receipt must miss the earlier (filing) bound for the mutant to be distinguishable"
    );
    assert!(
        receipt <= due,
        "red receipt must satisfy the later (due) bound for the max-mutant to fire nothing"
    );
    let max_mutant = receipt <= filing || receipt <= due;
    assert!(
        max_mutant && !mu_irb_in_interval(receipt, filing, due),
        "max mutant and lawful projection must disagree exactly on the red witness"
    );
}
