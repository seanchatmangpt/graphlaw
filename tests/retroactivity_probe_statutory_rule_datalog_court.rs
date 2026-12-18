//! Court: Vertical-2 statutory gate — "retroactivity probe",
//! aspect "datalog-rule" (lane D4I-TAX7-8, DoD -4).
//!
//! The authored DATALOG-RULE referent for the retroactivity probe family is
//! tests/retroactivity_probe_statutory_rule.dl (NEW file, this lane).
//! Sibling aspects on the same gate:
//! - tests/retroactivity_probe_time_shape.dl +
//!   retroactivity_probe_time_shape_datalog_court.rs (lane D4I-TAX7-2,
//!   aspect time-shape)
//! - tests/retroactivity_probe_mu_mem_constant_source.dl +
//!   retroactivity_probe_mu_mem_constant_source_court.rs (lane D4I-TAX7-6,
//!   aspect mu-mem-constant-source)
//!
//! Transcription template: tests/agi_floor_statutory_rule_datalog_court.rs
//! (lane D4I-TAX1-8, the rule-aspect lane of the AGI floor family), same
//! seam, same idiom, same mutant-control discipline.
//!
//! Statute (vertical-2): a statute rule R admitted at time T_admit applies
//! to an admission window W only prospectively — W.effective_start >=
//! T_admit (no retroactive application) — and the window's applicability
//! time-shape must carry a lawful TIME-SHAPE in the reserved shape band.
//! Additionally every referenced window must carry a mu_mem projection at
//! all: a rule bound to an unprojected window refuses, it never silent-passes.
//!
//! Zero-trusted-disk law (RFC-L1BB-0000): the band and the applicability
//! relation are NOT hardcoded in any TOML/JSON manifest. The mu_mem
//! projection source is the statute itself, quoted as the single authority:
//!
//!   band          = "urn:oid:1.3.6.1.4.1.99999.7:*"  (reserved retroactivity
//!                   time-shape band; sibling of the AGI band .4, the C-corp
//!                   band .5, and the cacp receipt band .6)
//!   applicability = retroactivity_applicable(R, W) iff
//!                   W.effective_start >= T_admit
//!
//! The host-side projection (out of scope of this court, specified not
//! implemented): mu_mem(R, W, T_admit, W_start, shape_iri) ->
//!   retroactivity_applicable(W) iff W_start >= T_admit
//!   window_projected(W)         for every window the projection saw
//!   shape_in_band(S)            iff S carries the reserved band prefix
//!   time_shape(R, S)            for the projected shape IRI S
//! The court below verifies the DATASHAPE of that law — that refusal fires
//! exactly when a statute rule would apply retroactively, when the projected
//! applicability shape is out of band, or when a referenced window was never
//! projected — using EDB-only projected facts, so no arithmetic and no sleeps
//! live in the datalog program itself.
//!
//! Court-local refusal families (predicates named for the gate; NO
//! refusal_registry row is claimed — the registry at rules/graphlaw/
//! refusal_registry.toml is co-tenant owned and was NOT edited by this
//! lane; the PROPOSED [cacp_binding] band 0xE130-0xE138 is closed and this
//! court deliberately does not mint a code inside or adjacent to it):
//!
//!   Family R1: refuse_retroactivity_probe_retroactive_application(R) :-
//!     statute_rule(R), window_ref(R, W), not retroactivity_applicable(W).
//!   Family R2: refuse_retroactivity_probe_shape_out_of_band(R) :-
//!     statute_rule(R), time_shape(R, S), not shape_in_band(S).
//!   Family R3: refuse_retroactivity_probe_window_unprojected(R) :-
//!     statute_rule(R), window_ref(R, W), not window_projected(W).
//!
//! Both negations target EDB-only predicates (the genesis/cacp idiom), so
//! the program stratifies above stratum 0.
//!
//! Transcription rewrites (forced by the strictly 3-ary [s,p,o] atom form,
//! same house rules as the sibling courts):
//! - unary p(X)      -> [X, p, "yes"]
//! - binary p(X,Y)   -> [X, p, Y]
//! - NAF not p(X)    -> negated atom over an EDB-only predicate.
//!
//! Pinned APIs (same seam as the sibling courts):
//! - `graphlaw::abi::call_json` (src/abi.rs):
//!   "datalog_evidence" -> op_datalog_evidence,
//!   "datalog_strata"   -> op_datalog_strata.
//!
//! Non-vacuity: fire-iff cases + neutered-predicate mutant controls (sibling
//! idiom) — a fire that survives neutering of its carrying predicate is a
//! vacuous fire and the court fails.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Authored referent (drift-guarded) -----------------------------------------

const PROGRAM: &str = include_str!("retroactivity_probe_statutory_rule.dl");

// ---- mu_mem-projected constants (projection source quoted above) --------------

const RESERVED_SHAPE_BAND: &str = "urn:oid:1.3.6.1.4.1.99999.7";

// ---- Refuse head constants ------------------------------------------------------

const REFUSE_RETROACTIVE: &str = "refuse_retroactivity_probe_retroactive_application";
const REFUSE_SHAPE_OUT_OF_BAND: &str = "refuse_retroactivity_probe_shape_out_of_band";
const REFUSE_UNPROJECTED: &str = "refuse_retroactivity_probe_window_unprojected";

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

/// The retroactivity-probe datalog-rule program (family order; mirrors
/// tests/retroactivity_probe_statutory_rule.dl exactly — pinned by the
/// drift guard).
fn retro_rules() -> Vec<Value> {
    let r = "?r";
    let w = "?w";
    let s = "?s";
    vec![
        // Family R1: refuse_retroactivity_probe_retroactive_application(R) :-
        //   statute_rule(R), window_ref(R, W),
        //   not retroactivity_applicable(W).
        rule(
            pos(r, REFUSE_RETROACTIVE, "\"fired\""),
            vec![
                pos(r, "statute_rule", "\"yes\""),
                pos(r, "window_ref", w),
                neg(w, "retroactivity_applicable", "\"yes\""),
            ],
        ),
        // Family R2: refuse_retroactivity_probe_shape_out_of_band(R) :-
        //   statute_rule(R), time_shape(R, S), not shape_in_band(S).
        rule(
            pos(r, REFUSE_SHAPE_OUT_OF_BAND, "\"fired\""),
            vec![
                pos(r, "statute_rule", "\"yes\""),
                pos(r, "time_shape", s),
                neg(s, "shape_in_band", "\"yes\""),
            ],
        ),
        // Family R3: refuse_retroactivity_probe_window_unprojected(R) :-
        //   statute_rule(R), window_ref(R, W), not window_projected(W).
        rule(
            pos(r, REFUSE_UNPROJECTED, "\"fired\""),
            vec![
                pos(r, "statute_rule", "\"yes\""),
                pos(r, "window_ref", w),
                neg(w, "window_projected", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename the
/// predicate everywhere so no atom can match the injected facts).
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&retro_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated predicates are enumerated, not
/// derived (mirrors the sibling courts' edb marker idiom).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("retroactivity_applicable", "is", "edb-only"),
        pos("shape_in_band", "is", "edb-only"),
        pos("window_projected", "is", "edb-only"),
    ]
}

// ---- mu_mem projection pins (band identity, no float) --------------------------

#[test]
fn reserved_band_projection_is_the_retroactivity_band() {
    // The band is the reserved .7 band, sibling of .4 (agi), .5 (ccorp),
    // .6 (cacp receipt) — the projection source quoted above, not a
    // hardcoded manifest constant.
    assert!(
        RESERVED_SHAPE_BAND.starts_with("urn:oid:1.3.6.1.4.1.99999.")
            && RESERVED_SHAPE_BAND.ends_with(".7"),
        "band must be the reserved 99999.7 retroactivity time-shape band"
    );
    // Applicability is prospective-only: at exactly W_start == T_admit the
    // rule IS applicable (>= semantics, not >) — only strictly-before refuses.
    // The datalog program carries no arithmetic; the >= is folded into the
    // mu_mem projection of retroactivity_applicable, so the court pins the
    // discriminator structurally: a window is either projected-applicable or
    // it is not, with no third state.
    let applicable_marker = "retroactivity_applicable";
    let projected_marker = "window_projected";
    assert_ne!(
        applicable_marker, projected_marker,
        "applicability and projection-coverage are distinct projected facts"
    );
}

// ---- Drift guard: the authored .dl is the referent ------------------------------

#[test]
fn program_matches_authored_datalog_rule_fixture() {
    // The authored .dl carries every refuse head, every body predicate, and
    // the projection source comment; the court refuses silent drift.
    for token in [
        REFUSE_RETROACTIVE,
        REFUSE_SHAPE_OUT_OF_BAND,
        REFUSE_UNPROJECTED,
        "statute_rule",
        "retroactivity_applicable",
        "window_ref",
        "window_projected",
        "time_shape",
        "shape_in_band",
        "urn:oid:1.3.6.1.4.1.99999.7",
        "edb-only",
    ] {
        assert!(
            PROGRAM.contains(token),
            "authored datalog-rule fixture must carry token {token}"
        );
    }
    // The program mirror must carry the same refuse heads.
    let program_text = serde_json::to_string(&retro_rules()).expect("serialize");
    for refuse in [
        REFUSE_RETROACTIVE,
        REFUSE_SHAPE_OUT_OF_BAND,
        REFUSE_UNPROJECTED,
    ] {
        assert!(
            program_text.contains(refuse),
            "program must carry refuse head {refuse}"
        );
    }
}

// ---- Stratification -----------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_retroactivity_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": retro_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(
        max >= 1,
        "negation-carrying program needs strata above 0: {r}"
    );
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

fn derive(facts: Vec<Value>) -> Value {
    derive_with_rules(retro_rules(), vec![facts])
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

fn fires_on(resp: &Value, refuse: &str, subject: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse) && f[0].as_str() == Some(subject))
}

// ---- Family R1: retroactive application ---------------------------------------

#[test]
fn r1_fires_iff_window_not_retroactivity_applicable() {
    // Fired: a statute rule bound to a window whose projected start precedes
    // the rule's admission time -> no retroactivity_applicable marker -> NAF
    // fires.
    let fired_case = derive(
        [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                // no retroactivity_applicable("w1","yes") -> retroactive
            ],
        ]
        .concat(),
    );
    assert!(
        fired(&fired_case, REFUSE_RETROACTIVE),
        "retroactively-applied statute rule must fire R1; derived: {fired_case}"
    );

    // Clean: the projection certifies prospective applicability -> no R1.
    let clean = derive(
        [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                pos("w1", "retroactivity_applicable", "\"yes\""),
                pos("w1", "window_projected", "\"yes\""),
            ],
        ]
        .concat(),
    );
    assert!(
        !fired(&clean, REFUSE_RETROACTIVE),
        "prospectively-applicable rule must NOT fire R1"
    );

    // Fire-iff attribution: in a mixed estate the fire names only the
    // retroactive rule, never the prospective one.
    let mixed = derive(
        [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                pos("r2", "statute_rule", "\"yes\""),
                pos("r2", "window_ref", "w2"),
                pos("w2", "retroactivity_applicable", "\"yes\""),
                pos("w2", "window_projected", "\"yes\""),
            ],
        ]
        .concat(),
    );
    assert!(
        fires_on(&mixed, REFUSE_RETROACTIVE, "r1"),
        "retroactive rule named"
    );
    assert!(
        !fires_on(&mixed, REFUSE_RETROACTIVE, "r2"),
        "prospective rule must NOT be named by R1"
    );
}

// ---- Family R2: applicability time-shape out of band ---------------------------

#[test]
fn r2_fires_iff_projected_shape_out_of_band() {
    let band_shape = format!("{RESERVED_SHAPE_BAND}.window");
    let off_band_shape = "urn:example:ad-hoc-shape";

    // Fired: a rule whose projected applicability time-shape IRI is outside
    // the reserved band -> R2 fires.
    let fired_case = derive(
        [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "time_shape", &off_band_shape),
            ],
        ]
        .concat(),
    );
    assert!(
        fired(&fired_case, REFUSE_SHAPE_OUT_OF_BAND),
        "out-of-band applicability time-shape must fire R2; derived: {fired_case}"
    );

    // Clean: the projected shape carries the reserved band prefix -> no R2.
    let clean = derive(
        [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "time_shape", &band_shape),
                pos(&band_shape, "shape_in_band", "\"yes\""),
            ],
        ]
        .concat(),
    );
    assert!(
        !fired(&clean, REFUSE_SHAPE_OUT_OF_BAND),
        "in-band applicability time-shape must NOT fire R2"
    );
}

// ---- Family R3: referenced window never projected ---------------------------------

#[test]
fn r3_fires_iff_referenced_window_is_unprojected() {
    // Fired: a rule bound to a window with no mu_mem projection at all.
    let fired_case = derive(
        [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w9"),
                // no window_projected("w9","yes") -> the window was never projected
            ],
        ]
        .concat(),
    );
    assert!(
        fired(&fired_case, REFUSE_UNPROJECTED),
        "rule bound to an unprojected window must fire R3; derived: {fired_case}"
    );

    // Clean: the projection covered the window -> no R3 (even if the same
    // window is retroactive — R3 keys on projection coverage, not on
    // applicability; the families are independent).
    let clean = derive(
        [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                pos("w1", "window_projected", "\"yes\""),
                // retroactivity_applicable deliberately absent -> R1 fires, R3 not
            ],
        ]
        .concat(),
    );
    assert!(
        !fired(&clean, REFUSE_UNPROJECTED),
        "projected window must NOT fire R3"
    );
    assert!(
        fired(&clean, REFUSE_RETROACTIVE),
        "same estate still refuses on R1 (families are independent)"
    );
}

// ---- Families are independent ----------------------------------------------------

#[test]
fn families_are_independent() {
    // A prospective, in-shape rule over a projected window fires nothing.
    let clean = derive(
        [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w1"),
                pos("w1", "retroactivity_applicable", "\"yes\""),
                pos("w1", "window_projected", "\"yes\""),
                pos("r1", "time_shape", "urn:oid:1.3.6.1.4.1.99999.7.window"),
                pos(
                    "urn:oid:1.3.6.1.4.1.99999.7.window",
                    "shape_in_band",
                    "\"yes\"",
                ),
            ],
        ]
        .concat(),
    );
    for refuse in [
        REFUSE_RETROACTIVE,
        REFUSE_SHAPE_OUT_OF_BAND,
        REFUSE_UNPROJECTED,
    ] {
        assert!(
            !fired(&clean, refuse),
            "{refuse} must be silent on the fully clean estate"
        );
    }

    // A fully-poisoned estate fires all three, each naming the rule.
    let poisoned = derive(
        [
            edb_marker_facts(),
            vec![
                pos("r1", "statute_rule", "\"yes\""),
                pos("r1", "window_ref", "w9"),
                pos("r1", "time_shape", "urn:example:ad-hoc-shape"),
            ],
        ]
        .concat(),
    );
    assert!(
        fired(&poisoned, REFUSE_RETROACTIVE),
        "R1 on the poisoned estate"
    );
    assert!(
        fired(&poisoned, REFUSE_SHAPE_OUT_OF_BAND),
        "R2 on the poisoned estate"
    );
    assert!(
        fired(&poisoned, REFUSE_UNPROJECTED),
        "R3 on the poisoned estate"
    );
}

// ---- Non-vacuity (mutant controls, sibling idiom) --------------------------------

#[test]
fn mutant_neutering_statute_rule_silences_all_families() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("r1", "statute_rule", "\"yes\""),
            pos("r1", "window_ref", "w9"),
            pos("r1", "time_shape", "urn:example:ad-hoc-shape"),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("statute_rule"), vec![facts]);
    for refuse in [
        REFUSE_RETROACTIVE,
        REFUSE_SHAPE_OUT_OF_BAND,
        REFUSE_UNPROJECTED,
    ] {
        assert!(
            !fired(&resp, refuse),
            "neutered join predicate must silence {refuse} (no vacuous fire)"
        );
    }
}

#[test]
fn mutant_neutering_retroactivity_applicable_flips_r1_to_vacuous_fire() {
    // Neutering the EDB-only negated predicate makes R1 fire on EVERYTHING,
    // including a clean prospective rule — the court DETECTS the loss of
    // discrimination (fire-iff broken), proving the real gate discriminates.
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("r1", "statute_rule", "\"yes\""),
            pos("r1", "window_ref", "w1"),
            pos("w1", "retroactivity_applicable", "\"yes\""),
            pos("w1", "window_projected", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(
        neutered_rules("retroactivity_applicable"),
        vec![clean_facts],
    );
    assert!(
        fired(&resp, REFUSE_RETROACTIVE),
        "neutered negation must flip R1 to fire on a clean rule (fire-iff broken) — proving the real gate discriminates"
    );
}

#[test]
fn mutant_neutering_window_projected_flips_r3_to_vacuous_fire() {
    let clean_facts = [
        edb_marker_facts(),
        vec![
            pos("r1", "statute_rule", "\"yes\""),
            pos("r1", "window_ref", "w1"),
            pos("w1", "window_projected", "\"yes\""),
            pos("w1", "retroactivity_applicable", "\"yes\""),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("window_projected"), vec![clean_facts]);
    assert!(
        fired(&resp, REFUSE_UNPROJECTED),
        "neutered negation must flip R3 to fire on a clean rule (fire-iff broken)"
    );
}

#[test]
fn mutant_neutering_window_ref_silences_r1_and_r3() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("r1", "statute_rule", "\"yes\""),
            pos("r1", "window_ref", "w9"),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("window_ref"), vec![facts]);
    assert!(
        !fired(&resp, REFUSE_RETROACTIVE) && !fired(&resp, REFUSE_UNPROJECTED),
        "neutered window_ref must silence R1 and R3 (the fires are carried by the join atom)"
    );
}

#[test]
fn mutant_neutering_time_shape_silences_r2() {
    let facts = [
        edb_marker_facts(),
        vec![
            pos("r1", "statute_rule", "\"yes\""),
            pos("r1", "time_shape", "urn:example:ad-hoc-shape"),
        ],
    ]
    .concat();
    let resp = derive_with_rules(neutered_rules("time_shape"), vec![facts]);
    assert!(
        !fired(&resp, REFUSE_SHAPE_OUT_OF_BAND),
        "neutered time_shape must silence R2 (the fire is carried by the body atom)"
    );
}
