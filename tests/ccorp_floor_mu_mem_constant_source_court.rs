//! Court: Vertical-2 statutory gate — "1pct C-corp floor",
//! aspect "mu-mem-constant-source" (lane D4I-TAX2-6, DoD -4).
//!
//! Transcription template: tests/agi_floor_time_shape_datalog_court.rs
//! (lane D4I-TAX1-2 lineage), same seam, same idiom, same mutant-control
//! discipline. Fixture: tests/ccorp_floor_mu_mem_constant_source.dl
//! (authored by this lane).
//!
//! Statute (vertical-2): every C-corporation counterparty must, over any
//! admission window, spend at least 1% of that window's wall-clock duration
//! in verified (mu-admitted) execution — the "1pct C-corp floor".
//!
//! Aspect under court: mu-mem-constant-source. Zero-trusted-disk law
//! (RFC-L1BB-0000): the floor constant and the shape band are NOT hardcoded
//! in any TOML/JSON manifest; they live only as a mu_mem projection source,
//! projected at load. This court verifies BOTH:
//!
//! 1. the DATASHAPE of the refusal law over mu_mem-projected EDB facts
//!    (refusal fires exactly when the floor is unmet AND the window's
//!    constants did not come from the mu_mem projection, or the claimed
//!    constant source IRI is outside the mu_mem band) — no arithmetic, no
//!    sleeps in the datalog program itself;
//!
//! 2. the ON-DISK SURFACE of this repo: no TOML/JSON manifest under
//!    rules/, manifests/, or courts/ hardcodes the C-corp floor constant
//!    (0.01 / "1%" / 1/100) or its sibling ratios — the projection source
//!    must be spec'd, not stored (RFC-L1BB-0000 0xE901 class).
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry at rules/graphlaw/
//! refusal_registry.toml is co-tenant owned and was NOT edited by this
//! lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is closed and this
//! court deliberately does not mint a code inside or adjacent to it):
//!
//!   Family C1: refuse_ccorp_constant_source_unprojected(A) :-
//!     refuse_ccorp_floor_1pct_time_unmet(A), not constant_source(A).
//!   Family C2: refuse_ccorp_constant_source_out_of_band(A) :-
//!     constant_source(A), constant_source_iri(A, S),
//!     not mu_mem_projection_source(S).
//!
//! Both negations target EDB-only predicates (the genesis/cacp idiom), so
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

// ---- mu_mem-projected constants (projection source quoted; NOT read from
// ---- any manifest — the const declarations ARE the projection source) ----

const FLOOR_RATIO_NUMERATOR: u64 = 1;
const FLOOR_RATIO_DENOMINATOR: u64 = 100; // "1pct C-corp floor"
const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5";
const MU_MEM_SOURCE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.5.mu_mem";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_TIME_UNMET: &str = "refuse_ccorp_floor_1pct_time_unmet";
const REFUSE_UNPROJECTED: &str = "refuse_ccorp_constant_source_unprojected";
const REFUSE_OUT_OF_BAND: &str = "refuse_ccorp_constant_source_out_of_band";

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

/// The 1pct C-corp constant-source program (family order).
fn constant_source_rules() -> Vec<Value> {
    let a = "?a";
    let s = "?s";
    vec![
        // Family C1: refuse_ccorp_constant_source_unprojected(A) :-
        //   refuse_ccorp_floor_1pct_time_unmet(A), not constant_source(A).
        rule(
            pos(a, REFUSE_UNPROJECTED, "\"fired\""),
            vec![
                pos(a, REFUSE_TIME_UNMET, "\"yes\""),
                neg(a, "constant_source", "\"yes\""),
            ],
        ),
        // Family C2: refuse_ccorp_constant_source_out_of_band(A) :-
        //   constant_source(A), constant_source_iri(A, S),
        //   not mu_mem_projection_source(S).
        rule(
            pos(a, REFUSE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(a, "constant_source", "\"yes\""),
                pos(a, "constant_source_iri", s),
                neg(s, "mu_mem_projection_source", "\"yes\""),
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
/// derived (mirrors edb_comparison_facts() in the sibling courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("constant_source", "is", "edb-only"),
        pos("mu_mem_projection_source", "is", "edb-only"),
    ]
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_constant_source_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": constant_source_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [REFUSE_UNPROJECTED, REFUSE_OUT_OF_BAND] {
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
    !fired(&resp, REFUSE_UNPROJECTED) && !fired(&resp, REFUSE_OUT_OF_BAND)
}

// ---- Family C1: floor refusal without mu_mem constant provenance ---------------

#[test]
fn c1_fires_iff_floor_refusal_lacks_constant_provenance() {
    // Fired: a floor refusal (time-unmet) whose window carries no
    // constant_source fact -> the refusal rests on an unprojected
    // (hardcoded) constant -> C1 fires.
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("a1", REFUSE_TIME_UNMET, "\"yes\""),
            // no constant_source("a1","yes") -> constants were hardcoded
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_UNPROJECTED),
        "floor refusal without mu_mem constant provenance must fire C1; derived: {}",
        fired_case
    );

    // Clean: the projection certifies mu_mem-sourced constants -> C1 silent.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("a1", REFUSE_TIME_UNMET, "\"yes\""),
            pos("a1", "constant_source", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_UNPROJECTED),
        "floor refusal with mu_mem-projected constants must NOT fire C1"
    );

    // Fire-iff: another actor with provenance stays clean while a1 breaches.
    let mixed = derive(vec![
        edb_marker_facts(),
        vec![
            pos("a1", REFUSE_TIME_UNMET, "\"yes\""),
            pos("a2", REFUSE_TIME_UNMET, "\"yes\""),
            pos("a2", "constant_source", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&mixed, REFUSE_UNPROJECTED),
        "unprojected actor must fire C1 in the mixed case"
    );
    let c1_on_a2 = mixed["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(REFUSE_UNPROJECTED) && f[0].as_str() == Some("a2"));
    assert!(
        !c1_on_a2,
        "actor with mu_mem provenance must NOT be named by C1"
    );
}

// ---- Family C2: constant-source IRI outside the mu_mem band ----------------------

#[test]
fn c2_fires_iff_constant_source_iri_out_of_band() {
    let in_band = format!("{MU_MEM_SOURCE_BAND}.window-2026-12-14");
    let off_band = "file://etc/floor-constants.toml";

    // Fired: constants claim provenance but the source IRI is a static
    // on-disk manifest -> C2 fires.
    let fired_case = derive(vec![
        edb_marker_facts(),
        vec![
            pos("a1", "constant_source", "\"yes\""),
            pos("a1", "constant_source_iri", &off_band),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_OUT_OF_BAND),
        "file:// constant source must fire C2; derived: {}",
        fired_case
    );

    // Clean: source IRI inside the mu_mem projection band -> C2 silent.
    let clean = derive(vec![
        edb_marker_facts(),
        vec![
            pos("a1", "constant_source", "\"yes\""),
            pos("a1", "constant_source_iri", &in_band),
            pos(&in_band, "mu_mem_projection_source", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_OUT_OF_BAND),
        "mu_mem-band source IRI must NOT fire C2"
    );

    // Independence: an in-band actor still fires C1 when the floor refusal
    // lacks provenance; the families are independent.
    let independent = derive(vec![
        edb_marker_facts(),
        vec![
            pos("a3", REFUSE_TIME_UNMET, "\"yes\""),
            pos("a3", "constant_source", "\"yes\""),
            pos("a3", "constant_source_iri", &in_band),
            pos(&in_band, "mu_mem_projection_source", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&independent, REFUSE_UNPROJECTED),
        "provenance present -> C1 silent"
    );
    assert!(
        !fired(&independent, REFUSE_OUT_OF_BAND),
        "in-band source -> C2 silent"
    );
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_floor_refusal_silences_both_families() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("a1", REFUSE_TIME_UNMET, "\"yes\""),
            pos(
                "a1",
                "constant_source_iri",
                "file://etc/floor-constants.toml",
            ),
        ],
    ]
    .concat();
    assert!(
        neutered_silent(REFUSE_TIME_UNMET, vec![facts]),
        "neutering the join predicate must silence both families"
    );
}

#[test]
fn mutant_neutering_constant_source_flips_c1_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes C1 fire on EVERYTHING —
    // the court must DETECT that the fire is no longer discriminating by
    // asserting the clean case now fires (the fire-iff property is broken).
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("a1", REFUSE_TIME_UNMET, "\"yes\""),
            pos("a1", "constant_source", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("constant_source"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_UNPROJECTED),
        "neutered negation must flip C1 to fire on a provenance-clean window (fire-iff broken) — proving the real gate discriminates"
    );
}

// ---- On-disk surface: no hardcoded floor constants in TOML/JSON manifests --------
//
// Chicago-style: real files on real disk, bounded walk of the repo's manifest
// surfaces. The projection source must be spec'd (this file + the .dl
// fixture), not stored in a static manifest (RFC-L1BB-0000 0xE901 class).

fn manifest_surfaces() -> Vec<std::path::PathBuf> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    ["rules", "manifests", "courts"]
        .iter()
        .map(|d| root.join(d))
        .collect()
}

fn is_manifest(path: &std::path::Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("toml") | Some("json")
    )
}

fn collect_manifests(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return, // absent surface = nothing to scan
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_manifests(&path, out);
        } else if is_manifest(&path) {
            out.push(path);
        }
    }
}

#[test]
fn no_hardcoded_ccorp_floor_constants_in_on_disk_manifests() {
    let mut manifests = Vec::new();
    for dir in manifest_surfaces() {
        collect_manifests(&dir, &mut manifests);
    }
    assert!(
        !manifests.is_empty(),
        "manifest surface must be non-empty for the scan to be non-vacuous (found none under rules/manifests/courts)"
    );
    for path in &manifests {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        for needle in [
            "0.01",
            "1pct C-corp",
            "1pct c-corp",
            "ccorp_floor",
            "c_corp_floor",
            "urn:oid:1.3.6.1.4.1.99999.5",
        ] {
            assert!(
                !text.contains(needle),
                "zero-trusted-disk violation: {needle} hardcoded in {} — constants must live only in the mu_mem projection source",
                path.display()
            );
        }
    }
}

// ---- Program identity vs the authored fixture ------------------------------------

#[test]
fn program_matches_authored_fixture() {
    let fixture = include_str!("ccorp_floor_mu_mem_constant_source.dl");
    let program_text = serde_json::to_string(&constant_source_rules()).expect("serialize");
    // The fixture carries the refuse heads and the projection band; the
    // court refuses to drift from it silently.
    for token in [
        REFUSE_TIME_UNMET,
        REFUSE_UNPROJECTED,
        REFUSE_OUT_OF_BAND,
        "constant_source",
        "constant_source_iri",
        "mu_mem_projection_source",
        RESERVED_SHAPE_BAND,
    ] {
        assert!(
            fixture.contains(token),
            "authored fixture must carry token {token}"
        );
    }
    assert!(
        program_text.contains(REFUSE_UNPROJECTED) && program_text.contains(REFUSE_OUT_OF_BAND),
        "program must carry both refuse heads"
    );
    // Floor constant sanity: the projection source ratio is 1/100 == 1%.
    assert_eq!(
        FLOOR_RATIO_NUMERATOR as f64 / FLOOR_RATIO_DENOMINATOR as f64,
        0.01,
        "floor ratio must be exactly the statutory 1pct"
    );
}
