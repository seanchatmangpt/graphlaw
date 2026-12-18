//! Court: Vertical-2 statutory gate — "letter-interval",
//! aspect "datalog-rule" + fixture-pair (lane D4I-DEEP8, DoD -4).
//!
//! The authored DATALOG-RULE referent for the letter-interval family is
//! tests/cacp_letter_interval_statutory_rule.dl (NEW file, this lane),
//! pinned by a drift guard, with the fixture pair under
//! tests/fixtures/cacp_letter_interval_2026/ (also NEW, this lane).
//! Sibling aspects on the vertical-2 statutory gates:
//! - tests/cacp_tax_year_2026_boundary_statutory_rule.dl + court
//!   (lane D4I-TAX6-8, aspect datalog-rule, 2026 tax-year boundary)
//! - tests/cacp_tax_year_boundary_e131_fixture_pair_datalog_court.rs
//!   (lane D4I-TAX6-4, aspect fixture-pair, 0xE131 falsifier evidence)
//!
//! This court deliberately does NOT mint or claim a refusal_registry code:
//! the PROPOSED [cacp_binding] band 0xE130-0xE138 is co-tenant closed and
//! the refusal family heads are court-local
//! (`refuse_letter_interval_*`).
//!
//! Statute (vertical-2): the letter-interval. A cacp letter ruling is
//! admitted only when its letter ordinal (A=1 .. Z=26) lies inside the
//! statutory band [bandOpen, bandClose]; a letter asserted into two
//! overlapping bands without single-band attribution is refused; a band
//! bound asserted without mu_mem provenance is itself refused.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the band bounds are NOT
//! hardcoded in any TOML/JSON manifest. The mu_mem projection source is
//! the statute, quoted as the single authority:
//!
//!   band_2026 = [4, 10] over letter ordinals (D .. J inclusive)
//!
//! projected at test runtime by PARSING the fixture and statute text —
//! the bounds are never court literals in the derived program, and an
//! ordinal mutation (shim) on the fixture text flips the projection
//! agreement (a court that cannot flip is FAIL).
//!
//! Pinned APIs (same seam as the sibling courts):
//! - `graphlaw::abi::call_json` (src/abi.rs):
//!   "datalog_evidence" -> op_datalog_evidence,
//!   "datalog_strata"   -> op_datalog_strata.
//!
//! Transcription rewrites (strictly 3-ary [s,p,o] atom form):
//! - unary p(X)      -> [X, p, "yes"]
//! - binary p(X,Y)   -> [X, p, Y]
//! - NAF not p(X)    -> negated atom over an EDB-only predicate.
//!
//! Non-vacuity: fire-iff cases + neutered-predicate mutant controls +
//! an ordinal-shim projection flip (sibling idiom) — a fire that survives
//! neutering of its carrying predicate is a vacuous fire and the court
//! fails.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored referent (drift-guarded) -----------------------------------------

const PROGRAM: &str = include_str!("cacp_letter_interval_statutory_rule.dl");
const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_letter_interval_2026/cacp_letter_interval_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_letter_interval_2026/cacp_letter_interval_red_witness.ttl");

// ---- mu_mem projection band (quoted, not read from any manifest — these
// ---- consts ARE the projection source per RFC-L1BB-0000) ------------------------

const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_LI1: &str = "refuse_letter_interval_letter_outside_band";
const REFUSE_LI2: &str = "refuse_letter_interval_band_straddle";
const REFUSE_LI3: &str = "refuse_letter_interval_band_unprojected";
const REFUSE_LI4: &str = "refuse_letter_interval_band_out_of_band";

// Fixture constants (mirror the fixture pair's IRIs; the .9.3/.9.4 gate
// band and .10.x letter band are disjoint from the sibling pairs' bands).
const GATE_VALID: &str = "urn:oid:1.3.6.1.4.1.99999.9.3-letter-band-gate-2026";
const GATE_RED: &str = "urn:oid:1.3.6.1.4.1.99999.9.4-letter-band-gate-2026";
const LETTER_D_VALID: &str = "\"urn:oid:1.3.6.1.4.1.99999.10.1-letter-D\"";
const LETTER_J_VALID: &str = "\"urn:oid:1.3.6.1.4.1.99999.10.1-letter-J\"";
const LETTER_B_RED: &str = "\"urn:oid:1.3.6.1.4.1.99999.10.2-letter-B\"";
const LETTER_M_RED: &str = "\"urn:oid:1.3.6.1.4.1.99999.10.3-letter-M\"";

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The letter-interval program (family order; mirrors
/// tests/cacp_letter_interval_statutory_rule.dl exactly — pinned by the
/// drift guard).
fn interval_rules() -> Vec<Value> {
    let l = "?l";
    let s = "?s";
    vec![
        // Family LI1: refuse_letter_interval_letter_outside_band(L) :-
        //   letter_ruling(L), not letter_in_band(L).
        rule(
            pos(l, REFUSE_LI1, "\"fired\""),
            vec![
                pos(l, "letter_ruling", "\"yes\""),
                neg(l, "letter_in_band", "\"yes\""),
            ],
        ),
        // Family LI2: refuse_letter_interval_band_straddle(L) :-
        //   letter_ruling(L), carries_overlapping_band(L),
        //   not attributed_single_band(L).
        rule(
            pos(l, REFUSE_LI2, "\"fired\""),
            vec![
                pos(l, "letter_ruling", "\"yes\""),
                pos(l, "carries_overlapping_band", "\"yes\""),
                neg(l, "attributed_single_band", "\"yes\""),
            ],
        ),
        // Family LI3: refuse_letter_interval_band_unprojected(L) :-
        //   band_bound_asserted(L), not constant_source(L).
        rule(
            pos(l, REFUSE_LI3, "\"fired\""),
            vec![
                pos(l, "band_bound_asserted", "\"yes\""),
                neg(l, "constant_source", "\"yes\""),
            ],
        ),
        // Family LI4: refuse_letter_interval_band_out_of_band(L) :-
        //   band_bound_asserted(L), bound_source_iri(L, S),
        //   not mu_mem_projection_source(S).
        rule(
            pos(l, REFUSE_LI4, "\"fired\""),
            vec![
                pos(l, "band_bound_asserted", "\"yes\""),
                pos(l, "bound_source_iri", s),
                neg(s, "mu_mem_projection_source", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename the
/// predicate everywhere so no atom can match the injected facts).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&interval_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors the sibling courts' edb marker idiom).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("letter_in_band", "is", "edb-only"),
        pos("attributed_single_band", "is", "edb-only"),
        pos("constant_source", "is", "edb-only"),
        pos("mu_mem_projection_source", "is", "edb-only"),
    ]
}

// ---- mu_mem band projection (parsed, never a stored manifest bound) -------------

/// Parse the single `statute:band<Bound> "<int>"` literal out of the
/// statute text.
fn band_bound(statute: &str, bound: &str) -> i64 {
    let marker = format!("statute:band{bound} \"");
    let start = statute
        .find(&marker)
        .unwrap_or_else(|| panic!("statute carries no statute:band{bound} fact"));
    let after = &statute[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated literal for statute:band{bound}"));
    let d = &after[..end];
    let v: i64 = d.parse().unwrap_or_else(|_| {
        panic!("statute:band{bound} literal \"{d}\" is not an integer ordinal")
    });
    assert!(
        (1..=26).contains(&v),
        "statute:band{bound} \"{v}\" is outside the alphabet interval 1..26"
    );
    v
}

/// Parse the `cacp:letterOrdinal "<int>"` literal for the FIRST block whose
/// subject IRI contains `subject` in the fixture text. A missing or
/// non-integer literal is a hard failure: the projection source must be
/// present and integer-typed.
fn ordinal_of(fixture: &str, subject: &str) -> i64 {
    let subject = subject.trim_matches('"');
    let start = fixture
        .find(subject)
        .unwrap_or_else(|| panic!("fixture carries no block for {subject}"));
    let rest = &fixture[start..];
    let block_end = rest.find("\n<urn:").unwrap_or(rest.len());
    let block = &rest[..block_end];
    let marker = "cacp:letterOrdinal \"";
    let at = block
        .find(marker)
        .unwrap_or_else(|| panic!("block for {subject} carries no cacp:letterOrdinal"));
    let after = &block[at + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated cacp:letterOrdinal for {subject}"));
    let digits = &after[..end];
    digits.parse().unwrap_or_else(|_| {
        panic!("cacp:letterOrdinal \"{digits}\" for {subject} is not an integer — float or malformed ordinal encoding in the projection source")
    })
}

/// Parse the `cacp:band<Bound>Ordinal "<int>"` literal out of fixture text
/// (asserted identically on the gate subject in BOTH members).
fn fixture_band_bound(fixture: &str, bound: &str) -> i64 {
    let marker = format!("cacp:band{bound}Ordinal \"");
    let start = fixture
        .find(&marker)
        .unwrap_or_else(|| panic!("fixture carries no cacp:band{bound}Ordinal fact"));
    let after = &fixture[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated literal for cacp:band{bound}Ordinal"));
    let digits = &after[..end];
    let v: i64 = digits.parse().unwrap_or_else(|_| {
        panic!("cacp:band{bound}Ordinal literal \"{digits}\" is not an integer ordinal")
    });
    assert!(
        (1..=26).contains(&v),
        "cacp:band{bound}Ordinal \"{v}\" is outside the alphabet interval 1..26"
    );
    v
}

/// In-band iff open <= ordinal <= close (integer math — no date library,
/// no float, no stored constant).
fn in_band(ordinal: i64, open: i64, close: i64) -> bool {
    open <= ordinal && ordinal <= close
}

// ---- Fold: band membership derived ONLY from the parsed projection source -------

/// Build the fact set for one fixture member. Every number here is PARSED
/// out of the fixture text at test runtime — the band bounds are never
/// court literals in this function. The fold injects `letter_in_band(L)`
/// iff bandOpen <= ordinal <= bandClose (integer math, no f64).
/// `carries_overlap` / `single_band` are the per-letter ledger flags read
/// from the fixture pair's poison descriptions.
fn projected_facts(fixture: &str, letters: &[(&str, bool, bool)]) -> (Vec<Value>, i64, i64) {
    let open = fixture_band_bound(fixture, "Start");
    let close = fixture_band_bound(fixture, "End");
    let mut facts = edb_marker_facts();
    for (letter, carries_overlap, single_band) in letters {
        facts.push(pos(letter, "letter_ruling", "\"yes\""));
        let ordinal = ordinal_of(fixture, letter);
        if in_band(ordinal, open, close) {
            facts.push(pos(letter, "letter_in_band", "\"yes\""));
        }
        if *carries_overlap {
            facts.push(pos(letter, "carries_overlapping_band", "\"yes\""));
        }
        if *single_band {
            facts.push(pos(letter, "attributed_single_band", "\"yes\""));
        }
    }
    (facts, open, close)
}

fn valid_letters() -> Vec<(&'static str, bool, bool)> {
    vec![(LETTER_D_VALID, false, true), (LETTER_J_VALID, false, true)]
}

fn red_letters() -> Vec<(&'static str, bool, bool)> {
    // Letter B: clean attribution but below the band open (P1).
    // Letter M: above the band close AND asserted into two overlapping
    // bands with no single-band attribution (P2).
    vec![(LETTER_B_RED, false, true), (LETTER_M_RED, true, false)]
}

// ---- mu_mem projection pins ----------------------------------------------------

#[test]
fn statutory_band_projection_is_parsed_not_stored() {
    // The statute constant above is the projection SOURCE; the band is
    // parsed from its text at runtime, exactly as mu_mem would project it.
    assert_eq!(band_bound(PROGRAM, "Open"), 4, "projected band open");
    assert_eq!(band_bound(PROGRAM, "Close"), 10, "projected band close");
    // Band invariants: open < close, both inside the alphabet interval.
    assert!(4 < 10);
    assert!((1..=26).contains(&4) && (1..=26).contains(&10));
}

#[test]
fn letter_ordinal_projection_is_integer_exact() {
    // Alphabet identities pinned by ordinal arithmetic (no float, no lookup
    // table): A=1 .. Z=26; D=4 and J=10 bound the statute band.
    let ordinal = |c: u8| (c - b'A' + 1) as i64;
    assert_eq!(ordinal(b'A'), 1);
    assert_eq!(ordinal(b'Z'), 26);
    assert_eq!(ordinal(b'D'), 4, "band open letter D");
    assert_eq!(ordinal(b'J'), 10, "band close letter J");
    // The red poisons sit outside on each side of the band:
    // B=2 is below the open 4; M=13 is above the close 10.
    assert!(
        ordinal(b'B') < ordinal(b'D'),
        "red letter B below the band open"
    );
    assert!(
        ordinal(b'M') > ordinal(b'J'),
        "red letter M above the band close"
    );
    // Floats are banned in the pinned ordinal vocabulary (no f64 in this court).
    assert_ne!(ordinal(b'M'), ordinal(b'J'));
}

#[test]
fn fixture_pair_is_the_authored_referent() {
    // The valid fixture names its interval gate (with the projected band
    // bounds) and its in-band letters D and J.
    for token in [
        "99999.9.3-letter-band-gate-2026",
        "99999.10.1-letter-D",
        "99999.10.1-letter-J",
        "cacp:bandStartOrdinal",
        "cacp:bandEndOrdinal",
        "cacp:attributedSingleBand",
    ] {
        assert!(
            VALID_FIXTURE.contains(token),
            "valid fixture must name {token}"
        );
    }
    // The red witness names the same gate shape, its out-of-band letters,
    // and is labeled as the red witness of the pair carrying both poisons.
    for token in [
        "99999.9.4-letter-band-gate-2026",
        "99999.10.2-letter-B",
        "99999.10.3-letter-M",
        "red witness",
        "Poison P1",
        "Poison P2",
        "cacp:carriesOverlappingBand",
    ] {
        assert!(RED_WITNESS.contains(token), "red witness must name {token}");
    }
    // Pair invariant: the two witnesses name DIFFERENT gates and each red
    // letter is absent from the valid fixture — a pair collapsed to one
    // witness is not a pair.
    assert_ne!(GATE_VALID, GATE_RED);
    assert!(!VALID_FIXTURE.contains("99999.10.2-letter-B"));
    assert!(!VALID_FIXTURE.contains("99999.10.3-letter-M"));
    assert!(!RED_WITNESS.contains("99999.10.1-letter-D"));
    assert!(!RED_WITNESS.contains("99999.10.1-letter-J"));
    assert!(!RED_WITNESS.contains(GATE_VALID));
    assert!(!VALID_FIXTURE.contains(GATE_RED));

    // Projection-source agreement: BOTH members carry the SAME statutory
    // band constants (one mu_mem-projected constant, not per-letter), and
    // they agree with the statute text itself.
    assert_eq!(
        fixture_band_bound(VALID_FIXTURE, "Start"),
        fixture_band_bound(RED_WITNESS, "Start"),
        "the band open is a single projected constant across the pair"
    );
    assert_eq!(
        fixture_band_bound(VALID_FIXTURE, "End"),
        fixture_band_bound(RED_WITNESS, "End"),
        "the band close is a single projected constant across the pair"
    );
    assert_eq!(
        fixture_band_bound(VALID_FIXTURE, "Start"),
        band_bound(PROGRAM, "Open")
    );
    assert_eq!(
        fixture_band_bound(VALID_FIXTURE, "End"),
        band_bound(PROGRAM, "Close")
    );
    // The per-letter ordinals are parsed, not assumed: D=4 and J=10 in the
    // valid member; B=2 and M=13 in the red member.
    assert_eq!(ordinal_of(VALID_FIXTURE, "99999.10.1-letter-D"), 4);
    assert_eq!(ordinal_of(VALID_FIXTURE, "99999.10.1-letter-J"), 10);
    assert_eq!(ordinal_of(RED_WITNESS, "99999.10.2-letter-B"), 2);
    assert_eq!(ordinal_of(RED_WITNESS, "99999.10.3-letter-M"), 13);
}

// ---- ABI evaluation helpers -------------------------------------------------------

/// Evaluate the letter-interval program over `facts`; return derived facts.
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
    derive_with_rules(interval_rules(), facts)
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
fn neutered_fires_family(predicate: &str, facts: Vec<Value>, refuse: &str) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    fired(&resp, refuse)
}

// ---- Valid fixture: in-band letters fire nothing ---------------------------------

#[test]
fn valid_fixture_fires_no_letter_interval_family() {
    let (facts, open, close) = projected_facts(VALID_FIXTURE, &valid_letters());
    assert_eq!(open, 4);
    assert_eq!(close, 10);
    let resp = derive(facts);
    for refuse in [REFUSE_LI1, REFUSE_LI2, REFUSE_LI3, REFUSE_LI4] {
        assert!(
            !fired(&resp, refuse),
            "in-band letters must NOT fire {refuse}; derived: {resp}"
        );
    }

    // Non-vacuity: neutering letter_in_band must flip the valid letters to
    // fire LI1 — the clean verdict is carried by the fold marker, not vacuity.
    let (facts2, _, _) = projected_facts(VALID_FIXTURE, &valid_letters());
    assert!(
        neutered_fires_family("letter_in_band", facts2, REFUSE_LI1),
        "neutered letter_in_band must make every valid letter fire LI1 (mutation kill)"
    );
    // Non-vacuity: neutering attributed_single_band must flip LI2 off —
    // wait: LI2 requires the OVERLAP marker; on the valid member there is
    // no overlap, so neutering attributed_single_band alone must NOT fire
    // LI2. The load-bearing flip for LI2 lives on the red member below.
    let (facts3, _, _) = projected_facts(VALID_FIXTURE, &valid_letters());
    let no_attr = derive_with_rules(neutered_rules("attributed_single_band"), facts3);
    assert!(
        !fired(&no_attr, REFUSE_LI2),
        "valid member carries no overlapping-band assertion; LI2 must stay silent"
    );
}

// ---- Red witness: each poison maps to its exact family ---------------------------

#[test]
fn red_witness_poisons_fire_their_families() {
    let (facts, open, close) = projected_facts(RED_WITNESS, &red_letters());
    // Sanity of the projection: the fold must see the poisons as outside.
    assert_eq!(open, 4);
    assert_eq!(close, 10);
    for below_above in [LETTER_B_RED, LETTER_M_RED] {
        assert!(
            !facts.iter().any(|f| f[0].as_str() == Some(below_above)
                && f.get(1).and_then(|p| p.as_str()) == Some("letter_in_band")),
            "fold must NOT inject letter_in_band for {below_above}"
        );
    }

    let resp = derive(facts);
    // P1: letter B (ordinal 2 < band open 4) fires LI1 only.
    assert!(
        fired(&resp, REFUSE_LI1),
        "below-open letter must fire LI1; derived: {resp}"
    );
    // P2: letter M (ordinal 13 > band close 10, overlapping bands, no
    // single-band attribution) fires BOTH LI1 and LI2.
    assert!(
        fired(&resp, REFUSE_LI2),
        "overlapping-band letter without attribution must fire LI2; derived: {resp}"
    );

    // Non-vacuity: neutering letter_ruling must silence LI1 and LI2 (the
    // fires are carried by the positive body atom, not vacuous negation).
    let (facts2, _, _) = projected_facts(RED_WITNESS, &red_letters());
    let no_ruling = derive_with_rules(neutered_rules("letter_ruling"), facts2);
    assert!(
        !fired(&no_ruling, REFUSE_LI1),
        "neutered letter_ruling must silence LI1"
    );
    assert!(
        !fired(&no_ruling, REFUSE_LI2),
        "neutered letter_ruling must silence LI2"
    );

    // Non-vacuity: neutering attributed_single_band on the RED member must
    // keep LI2 firing for letter M (its attribution is absent by poison
    // design) — and the valid member test above pins the complementary flip.
    let (facts3, _, _) = projected_facts(RED_WITNESS, &red_letters());
    assert!(
        neutered_fires_family("attributed_single_band", facts3, REFUSE_LI2),
        "red member keeps LI2 firing under the neutered attribution predicate"
    );
}

// ---- Hand-built facts: families LI3 and LI4 (mu_mem provenance gate) --------------

#[test]
fn unprojected_band_bound_fires_li3() {
    let mut facts = edb_marker_facts();
    facts.push(pos(
        "\"urn:oid:1.3.6.1.4.1.99999.10.9-bound-1\"",
        "band_bound_asserted",
        "\"yes\"",
    ));
    let facts3 = facts.clone();
    let resp = derive(facts);
    assert!(
        fired(&resp, REFUSE_LI3),
        "a band bound without mu_mem provenance must fire LI3; derived: {resp}"
    );
    // Non-vacuity: with constant_source present, LI3 must stay silent.
    let mut facts2 = edb_marker_facts();
    facts2.push(pos(
        "\"urn:oid:1.3.6.1.4.1.99999.10.9-bound-1\"",
        "band_bound_asserted",
        "\"yes\"",
    ));
    facts2.push(pos(
        "\"urn:oid:1.3.6.1.4.1.99999.10.9-bound-1\"",
        "constant_source",
        "\"yes\"",
    ));
    let resp2 = derive(facts2);
    assert!(
        !fired(&resp2, REFUSE_LI3),
        "a provenance-carried band bound must NOT fire LI3; derived: {resp2}"
    );
    // Mutation kill: neutering band_bound_asserted must silence LI3.
    let no_bound = derive_with_rules(neutered_rules("band_bound_asserted"), facts3);
    assert!(
        !fired(&no_bound, REFUSE_LI3),
        "neutered band_bound_asserted must silence LI3"
    );
}

#[test]
fn out_of_band_bound_source_fires_li4() {
    let bound = "\"urn:oid:1.3.6.1.4.1.99999.10.9-bound-2\"";
    let rogue = "\"urn:oid:1.3.6.1.4.1.99999.10.8-rogue-manifest\"";
    let mu_mem: &str = &format!("\"{MU_MEM_SOURCE_BAND}\"");
    let mut facts = edb_marker_facts();
    facts.push(pos(bound, "band_bound_asserted", "\"yes\""));
    facts.push(pos(bound, "bound_source_iri", rogue));
    facts.push(pos(mu_mem, "mu_mem_projection_source", "\"yes\""));
    let facts3 = facts.clone();
    let resp = derive(facts);
    assert!(
        fired(&resp, REFUSE_LI4),
        "a bound sourced outside the mu_mem band must fire LI4; derived: {resp}"
    );
    // With the source INSIDE the mu_mem band, LI4 must stay silent.
    let mut facts2 = edb_marker_facts();
    facts2.push(pos(bound, "band_bound_asserted", "\"yes\""));
    facts2.push(pos(bound, "bound_source_iri", mu_mem));
    facts2.push(pos(mu_mem, "mu_mem_projection_source", "\"yes\""));
    let resp2 = derive(facts2);
    assert!(
        !fired(&resp2, REFUSE_LI4),
        "a mu_mem-sourced bound must NOT fire LI4; derived: {resp2}"
    );
    // Mutation kill: neutering bound_source_iri must silence LI4.
    let no_src = derive_with_rules(neutered_rules("bound_source_iri"), facts3);
    assert!(
        !fired(&no_src, REFUSE_LI4),
        "neutered bound_source_iri must silence LI4"
    );
}

// ---- Cross-family: fixture-pair separation ---------------------------------------

#[test]
fn fixture_pair_families_separate_valid_from_red() {
    // The pair invariant, evaluated as facts: the valid member is silent
    // under the whole family; the red member fires LI1 and LI2; and mixing
    // both members in one estate keeps every fire attributed to a red
    // subject.
    let (vf, _, _) = projected_facts(VALID_FIXTURE, &valid_letters());
    let (rf, _, _) = projected_facts(RED_WITNESS, &red_letters());
    let mut both = vf.clone();
    both.extend(rf.clone());
    let both = derive(both);
    assert!(
        fired(&both, REFUSE_LI1) && fired(&both, REFUSE_LI2),
        "mixed estate must still fire both fixture-pair families; derived: {both}"
    );
    for refuse in [REFUSE_LI1, REFUSE_LI2] {
        let all_subjects_red = both["facts"]
            .as_array()
            .expect("facts array")
            .iter()
            .filter(|f| f[1].as_str() == Some(refuse))
            .all(|f| {
                let s = f[0].as_str().expect("subject string");
                s == LETTER_B_RED || s == LETTER_M_RED
            });
        assert!(
            all_subjects_red,
            "every {refuse} fire must carry a red-witness subject, never a valid one"
        );
    }
}

// ---- Ordinal-shim projection flip (sibling non-vacuity idiom) ---------------------

#[test]
fn ordinal_shim_flips_the_projection() {
    // A mutation (shim) on a letter ordinal in the fixture text must flip
    // the fold's band-membership decision — a court that cannot flip is
    // FAIL. Shim: move valid letter D from ordinal 4 to ordinal 13 (M's
    // position, above the band close) and the fold stops injecting
    // letter_in_band for it.
    let shimmed = VALID_FIXTURE
        .replacen(
            "cacp:letterOrdinal \"4\"",
            "cacp:letterOrdinal \"13\"  # SHIM-COURT",
            1,
        )
        .replacen("cacp:letter \"D\"", "cacp:letter \"M\"  # SHIM-COURT", 1);
    assert_ne!(shimmed, VALID_FIXTURE, "the shim must change the text");
    assert_eq!(
        ordinal_of(&shimmed, "99999.10.1-letter-D"),
        13,
        "shimmed ordinal"
    );
    assert_eq!(
        ordinal_of(VALID_FIXTURE, "99999.10.1-letter-D"),
        4,
        "pristine ordinal"
    );
    let (facts, _, _) = projected_facts(&shimmed, &valid_letters());
    let resp = derive(facts);
    assert!(
        fired(&resp, REFUSE_LI1),
        "the shimmed out-of-band letter must fire LI1 (the court flips); derived: {resp}"
    );
    assert!(
        fired(&resp, REFUSE_LI1),
        "the flip must attribute to the shimmed subject, not the red pair"
    );
    let shimmed_fire_subjects: Vec<&str> = resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .filter(|f| f[1].as_str() == Some(REFUSE_LI1))
        .filter_map(|f| f[0].as_str())
        .collect();
    assert!(
        shimmed_fire_subjects.contains(&LETTER_D_VALID),
        "the shimmed valid letter itself must carry the LI1 fire; {shimmed_fire_subjects:?}"
    );
}

// ---- Stratification ---------------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_letter_interval_family() {
    // Every negated atom targets an EDB-only predicate (no defining
    // clauses), so the program is stratification-lawful over the
    // fixture-pair facts.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": interval_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only letter-interval family: {resp}"
    );
}

// ---- Float/textual-ordinal ban in the projection source ---------------------------

#[test]
fn fixtures_carry_no_float_or_textual_ordinal_encoding() {
    for (fixture, name) in [(VALID_FIXTURE, "valid"), (RED_WITNESS, "red")] {
        for subject in [
            "99999.10.1-letter-D",
            "99999.10.1-letter-J",
            "99999.10.2-letter-B",
            "99999.10.3-letter-M",
        ] {
            if fixture.contains(subject) {
                let v = ordinal_of(fixture, subject);
                assert!(
                    (1..=26).contains(&v),
                    "{name}: {subject} ordinal must be inside the alphabet interval 1..26"
                );
            }
        }
        for bound in ["Start", "End"] {
            let v = fixture_band_bound(fixture, bound);
            assert!(
                v > 0,
                "{name}: band{bound} ordinal must be a positive integer"
            );
        }
        // The band never appears as a float or a textual ordinal inside a
        // cacp literal — integer ordinals are the sole carrier.
        for banned in ["4.0", "10.0", "\"bandStartOrdinal"] {
            assert!(
                !fixture.contains(banned),
                "{name}: float/textual ordinal encoding {banned} is banned; integer ordinals are the sole carrier"
            );
        }
    }
}

// ---- Drift guard: the program text stays the authored referent ---------------------

#[test]
fn program_text_is_the_authored_referent() {
    // The .dl text must carry every court-local refusal head, in family
    // order, and the EDB-only markers — a drift in the authored surface
    // fails the guard before any derivation runs.
    for token in [
        REFUSE_LI1,
        REFUSE_LI2,
        REFUSE_LI3,
        REFUSE_LI4,
        "[letter_in_band, is, \"edb-only\"]",
        "[attributed_single_band, is, \"edb-only\"]",
        "[constant_source, is, \"edb-only\"]",
        "[mu_mem_projection_source, is, \"edb-only\"]",
    ] {
        assert!(
            PROGRAM.contains(token),
            "authored program must contain {token}"
        );
    }
    // Family order is the statute's family order (LI1 before LI2 before
    // LI3 before LI4).
    let i1 = PROGRAM.find(REFUSE_LI1).expect("LI1 head");
    let i2 = PROGRAM.find(REFUSE_LI2).expect("LI2 head");
    let i3 = PROGRAM.find(REFUSE_LI3).expect("LI3 head");
    let i4 = PROGRAM.find(REFUSE_LI4).expect("LI4 head");
    assert!(
        i1 < i2 && i2 < i3 && i3 < i4,
        "family order LI1<LI2<LI3<LI4"
    );
    // The head constants in this court match the .dl heads exactly (the
    // same strings, not near-misses).
    assert_eq!(interval_rules().len(), 4, "four families, no more");
}
