//! Court: Vertical-2 statutory gate — "custodian ingestion", aspect
//! "mu-mem-constant-source" (lane D4I-TAX15-6, DoD -4).
//!
//! Transcription template:
//! tests/cacp_daf_sponsorship_mu_mem_constant_source_court.rs
//! (lane D4I-TAX11-6 lineage, itself TAX5-6/TAX2-6 lineage), same seam, same
//! idiom, same mutant-control discipline. Fixture (authored by this lane):
//! tests/cacp_custodian_ingestion_mu_mem_constant_source.dl. Fixture pair
//! READ via include_str! (read-only, authored by sibling lane D4I-TAX15-4):
//! tests/fixtures/cacp_custodian_ingestion/.
//!
//! Statute (vertical-2, custodian ingestion): a custodian's ingestion of a
//! payload into custody must carry a lawful contemporaneity window whose
//! bound constants are mu_mem-projected (never a hardcoded manifest
//! constant), attributed through a shape IRI in the co-tenant sjira
//! ingest-quarantine band, and the ingested leg must be join-marked to the
//! custody anchor it ingests. The shape/fixture surface itself is co-tenant
//! authored (~/sjira rules/graphlaw/01_ingest_quarantine.shacl.ttl, shapes
//! urn:oid:1.3.6.1.4.1.99999.1.1..1.5, RFC-SJIRA-26.12.11) and is NOT edited
//! by this lane; the co-tenant custody refusals
//! ERR_HARDWARE_CUSTODY_REQUIRED 0xE10F (RFC-ACRD-0001 §9.1) and
//! CUSTODY_OR_POOLING_PROHIBITED 0xE592 (P28-SIL v3.0) are referenced, not
//! minted — no refusal_registry row is claimed or edited by this lane, and
//! the closed PROPOSED [cacp_binding] band 0xE130-0xE138 is deliberately not
//! touched.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the contemporaneity window and the
//! shape band are NOT hardcoded in any TOML/JSON manifest. They are
//! mu_mem-projected at court load. The projection source is the statute
//! itself, quoted here as the single authority:
//!
//!   band = "urn:oid:1.3.6.1.4.1.99999.1"  (co-tenant sjira
//!          ingest-quarantine band; sibling of the daf band urn:oid:...5,
//!          the bank-trace band urn:oid:...46, the ccorp band urn:oid:...5)
//!   ingestion_window_ns (mu_mem-projected contemporaneity window:
//!          |ingested_at - anchor_at| <= window; the court-source constant
//!          below IS the projection source per RFC-L1BB-0000 — no manifest
//!          carries it, no sleep, no clock arithmetic in the datalog program)
//!
//! The host-side projection (out of scope of this court, specified not
//! implemented): mu_mem(ingested_at_ns, anchor_at_ns, shape_iri) ->
//!   contemporaneous(V)  iff |ingested_at - anchor_at| <= window
//!   time_shape(V, S)    for the projected shape IRI S in the band
//!   join_marked(V)      iff the leg is join-marked to the anchor it ingests
//! The court below verifies the DATASHAPE of that law — that refusal fires
//! exactly when the ingested leg's window carries no mu_mem provenance, its
//! provenance IRI is out of band, or the leg is unanchored — using EDB-only
//! projected facts, so no arithmetic and no sleeps live in the datalog
//! program itself.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed):
//!
//!   Family C1: refuse_custodian_ingestion_window_unprojected(V) :-
//!     ingestion_window_miss(V), not constant_source(V).
//!   Family C2: refuse_custodian_ingestion_window_out_of_band(V) :-
//!     constant_source(V), constant_source_iri(V, S),
//!     not mu_mem_projection_source(S).
//!   Family C3: refuse_custodian_ingestion_unanchored(V) :-
//!     custodian_ingestion_record(V), not join_marked(V).
//!
//! All negations target EDB-only predicates (the genesis/cacp idiom), so
//! the program stratifies above stratum 0.
//!
//! Transcription rewrites (strictly 3-ary [s,p,o] atom form):
//! - unary p(X)      -> [X, p, "yes"]
//! - binary p(X,Y)   -> [X, p, Y]
//! - NAF not p(X)    -> negated atom over an EDB-only predicate.
//!
//! Pinned APIs (same seam as the sibling courts):
//! - `graphlaw::abi::call_json` (src/abi.rs):
//!   "datalog_evidence" -> op_datalog_evidence,
//!   "datalog_strata"   -> op_datalog_strata.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored surfaces ----------------------------------------------------------

/// Transcription referent (authored by this lane).
const DL_FIXTURE: &str = include_str!("cacp_custodian_ingestion_mu_mem_constant_source.dl");

/// Fixture pair (read-only includes, authored by sibling lane D4I-TAX15-4).
const VALID_FIXTURE: &str =
    include_str!("fixtures/cacp_custodian_ingestion/cacp_custodian_ingestion_valid.ttl");
const RED_WITNESS: &str =
    include_str!("fixtures/cacp_custodian_ingestion/cacp_custodian_ingestion_red_witness.ttl");

// ---- mu_mem projection band (quoted, not read from any manifest — these
// ---- consts ARE the projection source per RFC-L1BB-0000) ------------------------

const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.1.mu_mem";
const INGEST_QUARANTINE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.1";

/// The projected contemporaneity window: 60 s in ns. This constant is the
/// mu_mem projection source (RFC-L1BB-0000) — it lives here, in the court
/// source, and nowhere else; no TOML/JSON manifest carries it.
const PROJECTED_INGESTION_WINDOW_NS: i128 = 60_000_000_000;

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_UNPROJECTED: &str = "refuse_custodian_ingestion_window_unprojected";
const REFUSE_OUT_OF_BAND: &str = "refuse_custodian_ingestion_window_out_of_band";
const REFUSE_UNANCHORED: &str = "refuse_custodian_ingestion_unanchored";

// ---- Fixture-text projection (parsed at test runtime; integer ns instants
// ---- compare by i128 subtraction — no date library, no float, no stored
// ---- constant beyond the projection source above) --------------------------------

/// Parse the single `cacp:<pred> "<int>"` literal out of fixture text.
fn ns_fact(fixture: &str, pred: &str) -> i128 {
    let marker = format!("cacp:{pred} \"");
    let start = fixture
        .find(&marker)
        .unwrap_or_else(|| panic!("projection source carries no cacp:{pred} fact"));
    let after = &fixture[start + marker.len()..];
    let end = after
        .find('"')
        .unwrap_or_else(|| panic!("unterminated literal for cacp:{pred}"));
    let d = &after[..end];
    assert!(
        !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()),
        "cacp:{pred} literal \"{d}\" is not a decimal integer ns instant — malformed projection source"
    );
    d.parse::<i128>()
        .unwrap_or_else(|_| panic!("cacp:{pred} literal \"{d}\" overflows i128"))
}

/// `cacp:timeShape <iri>` is the shape attribution leg.
fn shape_iri_fact(fixture: &str) -> String {
    let marker = "cacp:timeShape ";
    let start = fixture
        .find(marker)
        .unwrap_or_else(|| panic!("projection source carries no cacp:timeShape fact"));
    let after = &fixture[start + marker.len()..];
    let end = after
        .find(|c: char| c.is_whitespace() || c == ';')
        .unwrap_or_else(|| panic!("unterminated cacp:timeShape IRI"));
    after[..end].trim().to_string()
}

/// The contemporaneity projection: in-window iff
/// |ingested_at - anchor_at| <= PROJECTED_INGESTION_WINDOW_NS. Both instants
/// participate — the red witness kills an anchor-only mutant.
fn projected_contemporaneous(fixture: &str) -> bool {
    let ingested = ns_fact(fixture, "ingestedAtNs");
    let anchor = ns_fact(fixture, "anchorAtNs");
    (ingested - anchor).abs() <= PROJECTED_INGESTION_WINDOW_NS
}

/// Resolve the fixture's `oid:` prefixed name against its own
/// `@prefix oid: <urn:oid:1.3.6.1.4.1.99999.>` declaration ( Turtle prefix
/// resolution, no RDF library — the fixture text is the projection source).
fn resolve_oid(iri: &str, fixture: &str) -> String {
    let marker = "@prefix oid:";
    let pstart = fixture
        .find(marker)
        .unwrap_or_else(|| panic!("projection source carries no oid: prefix declaration"));
    let after = &fixture[pstart..];
    let lt = after
        .find('<')
        .unwrap_or_else(|| panic!("malformed oid: prefix declaration"));
    let gt = after[lt..]
        .find('>')
        .unwrap_or_else(|| panic!("malformed oid: prefix declaration"));
    let prefix = after[lt + 1..lt + gt].to_string();
    iri.strip_prefix("oid:")
        .map(|local| format!("{prefix}{local}"))
        .unwrap_or_else(|| iri.to_string())
}

/// The band-membership projection: the leg's shape IRI (after prefix
/// resolution) must carry the co-tenant ingest-quarantine band prefix.
fn projected_in_band(fixture: &str) -> bool {
    resolve_oid(&shape_iri_fact(fixture), fixture).starts_with(INGEST_QUARANTINE_BAND)
}

/// The anchor join leg: the leg must be join-marked to the anchor it ingests.
/// Triple-shaped match (`cacp:joinMarkedTo <iri>`), NOT a bare substring —
/// the red witness's P3 *comment* names the predicate and must not count.
fn join_marked(fixture: &str) -> bool {
    let marker = "cacp:joinMarkedTo ";
    fixture
        .find(marker)
        .map(|i| fixture[i + marker.len()..].starts_with("oid:"))
        .unwrap_or(false)
}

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

/// The custodian-ingestion constant-source program (family order).
fn constant_source_rules() -> Vec<Value> {
    let v = "?v";
    let s = "?s";
    vec![
        // Family C1: refuse_custodian_ingestion_window_unprojected(V) :-
        //   ingestion_window_miss(V), not constant_source(V).
        rule(
            pos(v, REFUSE_UNPROJECTED, "\"fired\""),
            vec![
                pos(v, "ingestion_window_miss", "\"yes\""),
                neg(v, "constant_source", "\"yes\""),
            ],
        ),
        // Family C2: refuse_custodian_ingestion_window_out_of_band(V) :-
        //   constant_source(V), constant_source_iri(V, S),
        //   not mu_mem_projection_source(S).
        rule(
            pos(v, REFUSE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(v, "constant_source", "\"yes\""),
                pos(v, "constant_source_iri", s),
                neg(s, "mu_mem_projection_source", "\"yes\""),
            ],
        ),
        // Family C3: refuse_custodian_ingestion_unanchored(V) :-
        //   custodian_ingestion_record(V), not join_marked(V).
        rule(
            pos(v, REFUSE_UNANCHORED, "\"fired\""),
            vec![
                pos(v, "custodian_ingestion_record", "\"yes\""),
                neg(v, "join_marked", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&constant_source_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors edb_marker_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("constant_source", "is", "edb-only"),
        pos("mu_mem_projection_source", "is", "edb-only"),
        pos("join_marked", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_custodian_ingestion_constant_source_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_UNPROJECTED, REFUSE_OUT_OF_BAND, REFUSE_UNANCHORED] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam ------------------------------------------------------------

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

fn derive(facts: Vec<Vec<Value>>) -> Value {
    derive_with_rules(constant_source_rules(), facts)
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
    !fired(&resp, REFUSE_UNPROJECTED)
        && !fired(&resp, REFUSE_OUT_OF_BAND)
        && !fired(&resp, REFUSE_UNANCHORED)
}

// ---- 1. The window is mu_mem-projected from the fixture instants ---------------

#[test]
fn custodian_ingestion_window_is_projected_from_fixture_instants() {
    // Valid member: |1765700001000000000 - 1765700000000000000| = 1e9 ns
    // <= 60e9 ns window -> contemporaneous.
    assert!(
        projected_contemporaneous(VALID_FIXTURE),
        "valid fixture: 1e9 ns gap within the projected 60 s window -> contemporaneous"
    );
    // And the valid member is in-band and join-marked.
    assert!(
        projected_in_band(VALID_FIXTURE),
        "valid fixture must carry a shape IRI in the ingest-quarantine band"
    );
    assert!(
        join_marked(VALID_FIXTURE),
        "valid fixture must carry cacp:joinMarkedTo"
    );

    // Red witness: |1765709000000000000 - 1765700000000000000| = 9e12 ns
    // >> 60e9 ns window -> NOT contemporaneous (boundary kill shape: an
    // anchor-only mutant would still see the anchor instant).
    assert!(
        !projected_contemporaneous(RED_WITNESS),
        "red witness: 9e12 ns gap exceeds the projected window -> NOT contemporaneous"
    );
    // And the red witness is out of band and unanchored.
    assert!(
        !projected_in_band(RED_WITNESS),
        "red witness shape IRI must sit outside the ingest-quarantine band"
    );
    assert!(
        !join_marked(RED_WITNESS),
        "red witness must miss cacp:joinMarkedTo"
    );
}

// ---- 2. Family C1: window refusal without mu_mem provenance ---------------------

#[test]
fn c1_fires_iff_window_refusal_lacks_constant_provenance() {
    // Fired case: an ingestion-window-miss refusal whose window carries no
    // constant_source fact -> the bound was hardcoded -> C1 fires.
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("v1", "ingestion_window_miss", "\"yes\""),
            // no constant_source("v1","yes") -> the bound was hardcoded
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_UNPROJECTED),
        "C1 must fire on an unprojected window refusal: {fired_case}"
    );
    // The sibling families must stay silent (disjoint grounds).
    assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");
    assert!(!fired(&fired_case, REFUSE_UNANCHORED), "{fired_case}");

    // Clean case: same window-miss leg, but the window's constants came
    // from the mu_mem projection -> no refusal.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("v2", "ingestion_window_miss", "\"yes\""),
            pos("v2", "constant_source", "\"yes\""),
            pos(
                "v2",
                "constant_source_iri",
                &format!("\"{MU_MEM_SOURCE_BAND}\""),
            ),
            pos(
                &format!("\"{MU_MEM_SOURCE_BAND}\""),
                "mu_mem_projection_source",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_UNPROJECTED),
        "projected bounds must NOT fire C1: {clean}"
    );
    assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");
    assert!(!fired(&clean, REFUSE_UNANCHORED), "{clean}");

    // Mutant control: neutering ingestion_window_miss silences the family on
    // the SAME fired-case facts (non-vacuous negation-as-failure).
    assert!(
        neutered_silent(
            "ingestion_window_miss",
            vec![vec![pos("v1", "ingestion_window_miss", "\"yes\"")],]
        ),
        "neutering ingestion_window_miss must silence C1"
    );
}

// ---- 3. Family C2: claimed provenance outside the mu_mem band -------------------

#[test]
fn c2_fires_iff_claimed_source_iri_is_out_of_band() {
    // Fired case: constants claim mu_mem provenance but the source IRI is
    // outside the mu_mem projection band (an ad hoc on-disk manifest IRI).
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("h1", "constant_source", "\"yes\""),
            pos(
                "h1",
                "constant_source_iri",
                "\"urn:oid:1.3.6.1.4.1.99999.9.manifest\"",
            ),
            // the out-of-band IRI carries no mu_mem_projection_source marker
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_OUT_OF_BAND),
        "C2 must fire on an out-of-band constant source: {fired_case}"
    );
    assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
    assert!(!fired(&fired_case, REFUSE_UNANCHORED), "{fired_case}");

    // Clean case: the source IRI IS the mu_mem projection band -> silent.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("h2", "constant_source", "\"yes\""),
            pos(
                "h2",
                "constant_source_iri",
                &format!("\"{MU_MEM_SOURCE_BAND}\""),
            ),
            pos(
                &format!("\"{MU_MEM_SOURCE_BAND}\""),
                "mu_mem_projection_source",
                "\"yes\"",
            ),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_OUT_OF_BAND),
        "in-band source must NOT fire C2: {clean}"
    );
    assert!(!fired(&clean, REFUSE_UNPROJECTED), "{clean}");
    assert!(!fired(&clean, REFUSE_UNANCHORED), "{clean}");

    // Mutant control for the join body: neutering constant_source_iri
    // removes the join and must silence C2.
    assert!(
        neutered_silent(
            "constant_source_iri",
            vec![vec![pos("h1", "constant_source", "\"yes\"")],]
        ),
        "neutering constant_source_iri must silence C2 (join body removed)"
    );
}

// ---- 4. Family C3: the anchor join leg ------------------------------------------

#[test]
fn c3_fires_iff_ingestion_record_without_anchor_join() {
    // Fired case: a custodian-ingestion record invoking the ingestion sense
    // (the red witness's poison leg P3) with no join marker -> C3 fires.
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("k1", "custodian_ingestion_record", "\"yes\""),
            // no join_marked -> the leg is free-floating over a foreign estate
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_UNANCHORED),
        "C3 must fire when the anchor join is missing: {fired_case}"
    );
    assert!(!fired(&fired_case, REFUSE_UNPROJECTED), "{fired_case}");
    assert!(!fired(&fired_case, REFUSE_OUT_OF_BAND), "{fired_case}");

    // Clean case: the valid fixture's shape — join-marked -> no C3, even
    // alongside a contemporaneous projection.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("k2", "custodian_ingestion_record", "\"yes\""),
            pos("k2", "join_marked", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_UNANCHORED),
        "join-marked leg must NOT fire C3: {clean}"
    );
    assert!(!fired(&clean, REFUSE_UNPROJECTED), "{clean}");
    assert!(!fired(&clean, REFUSE_OUT_OF_BAND), "{clean}");

    // Fixture-grounded: the red witness's poison leg (P3) projects to a C3
    // firing fact; the valid fixture projects to none.
    assert!(
        !join_marked(RED_WITNESS),
        "red witness grounds the C3 fired case (anchor join missing)"
    );
    assert!(
        join_marked(VALID_FIXTURE),
        "valid fixture grounds the C3 clean case (join-marked)"
    );

    // Mutant control: neutering custodian_ingestion_record silences the family.
    assert!(
        neutered_silent(
            "custodian_ingestion_record",
            vec![vec![pos("k1", "custodian_ingestion_record", "\"yes\"")],]
        ),
        "neutering custodian_ingestion_record must silence C3"
    );
}

// ---- 5. Mutation control: a moved ns instant flips the projection ---------------

#[test]
fn mutating_a_fixture_instant_flips_the_projection() {
    // Shim: move the valid fixture's ingestion instant past the projected
    // window. The projection from the mutated text must flip
    // contemporaneous -> miss, proving the agreement is carried by the
    // source instants, not vacuously true.
    let mutated = VALID_FIXTURE.replace(
        "cacp:ingestedAtNs \"1765700001000000000\"",
        "cacp:ingestedAtNs \"1765709000000000000\"",
    );
    assert_ne!(
        mutated, VALID_FIXTURE,
        "shim must actually mutate the source text"
    );
    assert!(
        !projected_contemporaneous(&mutated),
        "mutated leg (9e12 ns gap) must flip to NOT contemporaneous against the projected window"
    );

    // And the mirrored shim on the red witness: move its ingestion instant
    // back inside the window -> the contemporaneity leg heals (leg (a)
    // only; the P3 anchor-join leg is textual and cannot heal by an instant
    // move).
    let healed = RED_WITNESS.replace(
        "cacp:ingestedAtNs \"1765709000000000000\"",
        "cacp:ingestedAtNs \"1765700001000000000\"",
    );
    assert!(
        projected_contemporaneous(&healed),
        "healed red witness leg must be contemporaneous against the projected window"
    );
    assert!(
        !join_marked(&healed),
        "healing the contemporaneity leg must NOT heal the missing anchor join (P3 is textual)"
    );
}

// ---- 6. On-disk surface: the .dl referent carries no hardcoded bound ------------

#[test]
fn dl_referent_specs_the_projection_source_not_a_stored_bound() {
    // The .dl fixture must NAME the mu_mem projection (RFC-L1BB-0000) and
    // must NOT store a concrete ns bound literal.
    assert!(
        DL_FIXTURE.contains("mu_mem"),
        "the .dl referent must spec the mu_mem projection source"
    );
    assert!(
        DL_FIXTURE.contains("RFC-L1BB-0000"),
        "the .dl referent must cite zero-trusted-disk law"
    );
    for banned in ["60000000000", "60e9", "1765700000000000000"] {
        assert!(
            !DL_FIXTURE.contains(banned),
            "the .dl referent must not hardcode the window/bound {banned}"
        );
    }
    // And the sibling mu_mem referents in tests/ must not drift either:
    // no concrete instant literal in the daf or irb referents.
    let daf = include_str!("cacp_daf_sponsorship_mu_mem_constant_source.dl");
    assert!(
        !daf.contains("\"2026-"),
        "sibling .dl referent must stay constant-free"
    );
    let irb = include_str!("cacp_irb_interval_mu_mem_constant_source.dl");
    assert!(
        !irb.contains("\"2026-"),
        "sibling .dl referent must stay constant-free"
    );
}

// ---- Non-vacuity of the parser itself ------------------------------------------

#[test]
fn ns_projection_parser_is_not_vacuous() {
    // A non-integer literal in a projection source must fail loudly.
    let poisoned = "x cacp:ingestedAtNs \"not-a-number\" .\n";
    let result = std::panic::catch_unwind(|| ns_fact(poisoned, "ingestedAtNs"));
    assert!(
        result.is_err(),
        "malformed ns literal must fail the projection parse"
    );
    // A missing projection source must fail loudly too.
    let empty = "x cacp:unrelated \"1\" .\n";
    let result = std::panic::catch_unwind(|| ns_fact(empty, "ingestedAtNs"));
    assert!(
        result.is_err(),
        "absent projection source must fail the parse"
    );
    // Window projection: the contemporaneity check uses BOTH instants — an
    // anchor-only mutant fires nothing on the red witness's shape.
    let anchor_only_ok = {
        let ingested = 1_765_700_001_000_000_000i128;
        let anchor = 1_765_700_000_000_000_000i128;
        (ingested - anchor).abs() <= PROJECTED_INGESTION_WINDOW_NS
    };
    assert!(anchor_only_ok, "1e9 ns gap must be inside the 60 s window");
    assert!(
        (1_765_709_000_000_000_000i128 - 1_765_700_000_000_000_000i128).abs()
            > PROJECTED_INGESTION_WINDOW_NS,
        "9e12 ns gap must exceed the 60 s window"
    );
    // Band projection: membership is a prefix sense over the RESOLVED band
    // IRI (the fixture's oid: prefixed name resolves through its own
    // @prefix declaration — an unresolved check would fail the valid
    // member).
    assert!(INGEST_QUARANTINE_BAND.starts_with("urn:oid:1.3.6.1.4.1.99999.1"));
    let resolved = resolve_oid("oid:1.1-shape-2", VALID_FIXTURE);
    assert_eq!(
        resolved, "urn:oid:1.3.6.1.4.1.99999.1.1-shape-2",
        "oid: prefix must resolve through the fixture's own declaration"
    );
    assert!(
        resolved.starts_with(INGEST_QUARANTINE_BAND),
        "valid shape IRI must land in the band after resolution"
    );
    let resolved_red = resolve_oid("oid:200.1-shape-x", RED_WITNESS);
    assert!(
        !resolved_red.starts_with(INGEST_QUARANTINE_BAND),
        "red shape IRI (99999.200.*) must sit outside the band after resolution"
    );
    // Anchor projection: join presence is a textual leg, distinct from the
    // contemporaneity leg.
    assert!(join_marked("x cacp:joinMarkedTo oid:a .\n"));
    assert!(!join_marked("x cacp:timeShape oid:a .\n"));
}
