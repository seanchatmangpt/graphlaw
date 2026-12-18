//! Court: CACP multi-site asset topology family — the Vertical-1 gate
//! datalog-rule aspect (lane D3I-T10-4, DoD -3), mirroring the CACP COI court
//! idiom (tests/cacp_coi_datalog_court.rs, itself mirroring
//! tests/cacp_datalog_court.rs / tests/genesis_datalog_court.rs).
//!
//! Family (PROPOSED code 0xE13E, band 0xE130-0xE13F documented as unallocated
//! space in rules/graphlaw/refusal_registry.toml [cacp_binding]; proposed =
//! true, pending operator ratification — sibling rows 0xE130..0xE138 follow
//! the same convention and are NOT renumbered):
//!
//!   Family A (0xE13E): refuse_cacp_0xE13E_site_placement_missing(A) :-
//!     asset(A), not has_site_placement(A, "yes").                 [T-01]
//!   Family B (0xE13E): refuse_cacp_0xE13E_offband_site_violation(A) :-
//!     asset(A), at_site(A, S), offband_site(S, "yes").            [T-01]
//!   Family C (0xE13E): refuse_cacp_0xE13E_foreign_tenant_violation(S) :-
//!     site(S), foreign_tenant(S, "yes").                          [T-02]
//!   Family D (0xE13E): refuse_cacp_0xE13E_site_grounding_violation(S) :-
//!     site(S), not site_grounded(S, "yes").                       [T-03]
//!   Family E (0xE13E): refuse_cacp_0xE13E_topology_admission_missing(A) :-
//!     multisite_asset(A), not topology_admitted(A, "yes").        [T-04]
//!
//! Semantics (transcribed from the shape
//! /Users/sac/sjira/rules/cacp/cacp_multisite_asset_topology.shacl.ttl):
//! every asset is placed in at least one registered site of its tenant
//! (T-01); registered sites are tenant-typed (T-02) and ni-grounded (T-03);
//! a multi-site asset carries exactly one topology admission receipt (T-04).
//!
//! Pinned APIs (same seam as tests/cacp_coi_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module).
//!
//! Transcription note (fail-honest, same house rules as the COI court,
//! forced by the strictly 3-ary `[s,p,o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure stays as a negated atom over an EDB-only predicate
//!   (no defining clauses: `has_site_placement`, `site_grounded`,
//!   `topology_admitted`), so the program stratifies above stratum 0 and the
//!   genesis/cacp idiom holds. Conformance senses that need aggregation over
//!   the fixture graph (>=2 distinct atLocation values, receipt cardinality,
//!   on-band pattern matching) are upstream structural facts in this
//!   transcription: `multisite_asset`, `has_site_placement`, `site_grounded`,
//!   `offband_site`, `foreign_tenant` arrive as EDB facts; the refusals are
//!   pure datalog joins over them.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (family naming) ------------------------------------

const REFUSE_A_PLACEMENT: &str = "refuse_cacp_0xE13E_site_placement_missing";
const REFUSE_B_OFFBAND: &str = "refuse_cacp_0xE13E_offband_site_violation";
const REFUSE_C_TENANT: &str = "refuse_cacp_0xE13E_foreign_tenant_violation";
const REFUSE_D_GROUNDING: &str = "refuse_cacp_0xE13E_site_grounding_violation";
const REFUSE_E_ADMISSION: &str = "refuse_cacp_0xE13E_topology_admission_missing";

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) --------------------------

/// `p` = positive atom `[s,p,o]`; `n` = negated atom.
fn rule(head: Value, body: Vec<Value>) -> Value {
    json!({"head": head, "body": body})
}

fn pos(s: &str, p: &str, o: &str) -> Value {
    json!([s, p, o])
}

fn neg(s: &str, p: &str, o: &str) -> Value {
    json!({"not": [s, p, o]})
}

/// The topology program (shape transcription, family order). Every negated
/// atom targets an EDB-only predicate (no defining clauses), so the program
/// stratifies.
fn topology_rules() -> Vec<Value> {
    let a = "?a"; // asset
    let s = "?s"; // site
    vec![
        // Family A (T-01): asset with no site placement at all.
        rule(
            pos(a, REFUSE_A_PLACEMENT, "\"fired\""),
            vec![
                pos(a, "asset", "\"yes\""),
                neg(a, "has_site_placement", "\"yes\""),
            ],
        ),
        // Family B (T-01): asset placed in an off-band site.
        rule(
            pos(a, REFUSE_B_OFFBAND, "\"fired\""),
            vec![
                pos(a, "asset", "\"yes\""),
                pos(a, "at_site", s),
                pos(s, "offband_site", "\"yes\""),
            ],
        ),
        // Family C (T-02): site attributed to a foreign tenant.
        rule(
            pos(s, REFUSE_C_TENANT, "\"fired\""),
            vec![
                pos(s, "site", "\"yes\""),
                pos(s, "foreign_tenant", "\"yes\""),
            ],
        ),
        // Family D (T-03): site without an ni grounding.
        rule(
            pos(s, REFUSE_D_GROUNDING, "\"fired\""),
            vec![
                pos(s, "site", "\"yes\""),
                neg(s, "site_grounded", "\"yes\""),
            ],
        ),
        // Family E (T-04): multi-site asset without topology admission.
        rule(
            pos(a, REFUSE_E_ADMISSION, "\"fired\""),
            vec![
                pos(a, "multisite_asset", "\"yes\""),
                neg(a, "topology_admitted", "\"yes\""),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&topology_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negated comparison predicates are enumerated,
/// not derived (mirrors edb_comparison_facts() in the COI court).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("has_site_placement", "is", "edb-only"),
        pos("site_grounded", "is", "edb-only"),
        pos("topology_admitted", "is", "edb-only"),
    ]
}

// ---- Stratification -------------------------------------------------------------

#[test]
fn strata_check_succeeds_over_the_topology_program() {
    let r = call_json(&json!({"op": "datalog_strata", "rules": topology_rules()}));
    assert_eq!(r["ok"], true, "stratification must succeed: {r}");
    let strata = r["strata"].as_object().expect("strata map");
    let has_key = |name: &str| strata.contains_key(name) || strata.keys().any(|k| k.contains(name));
    for refuse in [
        REFUSE_A_PLACEMENT,
        REFUSE_B_OFFBAND,
        REFUSE_C_TENANT,
        REFUSE_D_GROUNDING,
        REFUSE_E_ADMISSION,
    ] {
        assert!(
            has_key(refuse),
            "refuse predicate {refuse} must be stratified"
        );
    }
    let max = r["max_stratum"].as_i64().expect("max_stratum");
    assert!(max >= 1, "negation-carrying program needs strata above 0");
}

// ---- Evaluation seam -------------------------------------------------------------

/// Evaluate the topology program over `facts`; return the derived facts
/// response.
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
    derive_with_rules(topology_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// NOT fire — proving each family's fire above is carried by the transcribed
/// body, not by vacuous negation-as-failure.
fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, REFUSE_A_PLACEMENT)
        && !fired(&resp, REFUSE_B_OFFBAND)
        && !fired(&resp, REFUSE_C_TENANT)
        && !fired(&resp, REFUSE_D_GROUNDING)
        && !fired(&resp, REFUSE_E_ADMISSION)
}

// ---- Family A: missing site placement (T-01, Poison A) ----------------------------

#[test]
fn a_fires_iff_asset_has_no_site_placement() {
    // Fired: asset with no has_site_placement fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("\"asset/12.1\"", "asset", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_A_PLACEMENT),
        "asset without site placement must fire 0xE13E Family A; derived: {fired_case}"
    );

    // Clean: placement present -> no fire.
    let clean_placed = derive([
        edb_marker_facts(),
        vec![
            pos("\"asset/12.1\"", "asset", "\"yes\""),
            pos("\"asset/12.1\"", "has_site_placement", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean_placed, REFUSE_A_PLACEMENT),
        "asset with a placement must NOT fire Family A"
    );

    // Mutant control: neutered asset predicate must silence Family A.
    assert!(
        neutered_silent(
            "asset",
            vec![vec![pos("\"asset/12.1\"", "asset", "\"yes\"")]],
        ),
        "neutered asset must silence Family A"
    );
}

// ---- Family B: off-band site placement (T-01, Poison B) ----------------------------

#[test]
fn b_fires_iff_at_site_joins_to_an_offband_site() {
    // Fired: asset -> site -> offband_site.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("\"asset/12.2\"", "asset", "\"yes\""),
            pos("\"asset/12.2\"", "at_site", "\"site/9.9\""),
            pos("\"site/9.9\"", "offband_site", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_B_OFFBAND),
        "off-band placement must fire Family B; derived: {fired_case}"
    );

    // Boundary: on-band site with the same join shape must NOT fire.
    let clean_onband = derive([
        edb_marker_facts(),
        vec![
            pos("\"asset/12.2\"", "asset", "\"yes\""),
            pos("\"asset/12.2\"", "at_site", "\"site/11.1\""),
            pos("\"site/11.1\"", "offband_site", "\"no\""),
        ],
    ]);
    assert!(
        !fired(&clean_onband, REFUSE_B_OFFBAND),
        "on-band placement must NOT fire Family B"
    );

    // Boundary: offband fact on a site the asset does NOT reference — join
    // must not fire.
    let clean_unlinked = derive([
        edb_marker_facts(),
        vec![
            pos("\"asset/12.2\"", "asset", "\"yes\""),
            pos("\"asset/12.2\"", "at_site", "\"site/11.1\""),
            pos("\"site/9.9\"", "offband_site", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean_unlinked, REFUSE_B_OFFBAND),
        "offband fact on an unreferenced site must NOT fire Family B"
    );

    // Mutant control: neutered at_site join must silence Family B (targeted
    // head only; Family A may fire because no has_site_placement is injected).
    let neutered_b = derive_with_rules(
        neutered_rules("at_site"),
        vec![vec![
            pos("\"asset/12.2\"", "asset", "\"yes\""),
            pos("\"asset/12.2\"", "at_site", "\"site/9.9\""),
            pos("\"site/9.9\"", "offband_site", "\"yes\""),
        ]],
    );
    assert!(
        !fired(&neutered_b, REFUSE_B_OFFBAND),
        "neutered at_site must silence Family B: {neutered_b}"
    );
}

// ---- Family C: foreign-tenant site (T-02, Poison C) --------------------------------

#[test]
fn c_fires_iff_site_carries_a_foreign_tenant_fact() {
    // Fired.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("\"site/11.3\"", "site", "\"yes\""),
            pos("\"site/11.3\"", "foreign_tenant", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_C_TENANT),
        "foreign-tenant site must fire Family C; derived: {fired_case}"
    );

    // Clean: no foreign_tenant fact -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![pos("\"site/11.1\"", "site", "\"yes\"")],
    ]);
    assert!(
        !fired(&clean, REFUSE_C_TENANT),
        "site without a foreign_tenant fact must NOT fire Family C"
    );

    // Mutant control (targeted head only; Family D may fire because no
    // site_grounded is injected).
    let neutered_c = derive_with_rules(
        neutered_rules("foreign_tenant"),
        vec![vec![
            pos("\"site/11.3\"", "site", "\"yes\""),
            pos("\"site/11.3\"", "foreign_tenant", "\"yes\""),
        ]],
    );
    assert!(
        !fired(&neutered_c, REFUSE_C_TENANT),
        "neutered foreign_tenant must silence Family C: {neutered_c}"
    );
}

// ---- Family D: ungrounded site (T-03, Poison D) -------------------------------------

#[test]
fn d_fires_iff_site_has_no_grounded_fact() {
    // Fired: site with no site_grounded fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("\"site/11.4\"", "site", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_D_GROUNDING),
        "site without ni grounding must fire Family D; derived: {fired_case}"
    );

    // Clean: grounded site -> no fire.
    let clean_grounded = derive([
        edb_marker_facts(),
        vec![
            pos("\"site/11.1\"", "site", "\"yes\""),
            pos("\"site/11.1\"", "site_grounded", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean_grounded, REFUSE_D_GROUNDING),
        "grounded site must NOT fire Family D"
    );

    // Mutant control: neutered site predicate silences both C and D.
    assert!(
        neutered_silent(
            "site",
            vec![vec![
                pos("\"site/11.4\"", "site", "\"yes\""),
                pos("\"site/11.4\"", "foreign_tenant", "\"yes\""),
            ]],
        ),
        "neutered site must silence Families C and D"
    );
}

// ---- Family E: multi-site asset without topology admission (T-04, Poison E) ----------

#[test]
fn e_fires_iff_multisite_asset_has_no_admission() {
    // Fired: multi-site asset, no topology_admitted fact.
    let fired_case = derive([
        edb_marker_facts(),
        vec![pos("\"asset/12.3\"", "multisite_asset", "\"yes\"")],
    ]);
    assert!(
        fired(&fired_case, REFUSE_E_ADMISSION),
        "multi-site asset without topology admission must fire Family E; derived: {fired_case}"
    );

    // Clean: admission present -> no fire.
    let clean_admitted = derive([
        edb_marker_facts(),
        vec![
            pos("\"asset/12.2\"", "multisite_asset", "\"yes\""),
            pos("\"asset/12.2\"", "topology_admitted", "\"yes\""),
        ],
    ]);
    assert!(
        !fired(&clean_admitted, REFUSE_E_ADMISSION),
        "admitted multi-site asset must NOT fire Family E"
    );

    // Boundary: single-site asset (no multisite_asset fact) is outside
    // Family E's law entirely — T-04 never fires on it.
    let clean_single_site = derive([
        edb_marker_facts(),
        vec![pos("\"asset/12.1\"", "asset", "\"yes\"")],
    ]);
    assert!(
        !fired(&clean_single_site, REFUSE_E_ADMISSION),
        "single-site asset must NOT fire Family E (T-04 targets multi-site only)"
    );

    // Mutant control: neutered multisite_asset must silence Family E.
    assert!(
        neutered_silent(
            "multisite_asset",
            vec![vec![pos("\"asset/12.3\"", "multisite_asset", "\"yes\"")]],
        ),
        "neutered multisite_asset must silence Family E"
    );
}

// ---- Cross-family: the red-witness payload is refused by all five families ----------

#[test]
fn red_witness_payload_is_refused_by_all_five_families() {
    let resp = derive([
        edb_marker_facts(),
        vec![
            // Poison A: asset 12.1 with no placement.
            pos("\"asset/12.1\"", "asset", "\"yes\""),
            // Poison B: asset 12.2 placed in off-band site 9.9.
            pos("\"asset/12.2\"", "asset", "\"yes\""),
            pos("\"asset/12.2\"", "at_site", "\"site/9.9\""),
            pos("\"site/9.9\"", "offband_site", "\"yes\""),
            // Poison C: site 11.3 foreign tenant.
            pos("\"site/11.3\"", "site", "\"yes\""),
            pos("\"site/11.3\"", "foreign_tenant", "\"yes\""),
            // Poison D: site 11.4 ungrounded.
            pos("\"site/11.4\"", "site", "\"yes\""),
            // Poison E: multi-site asset 12.3 without admission.
            pos("\"asset/12.3\"", "multisite_asset", "\"yes\""),
        ],
    ]);
    for refuse in [
        REFUSE_A_PLACEMENT,
        REFUSE_B_OFFBAND,
        REFUSE_C_TENANT,
        REFUSE_D_GROUNDING,
        REFUSE_E_ADMISSION,
    ] {
        assert!(
            fired(&resp, refuse),
            "{refuse} must fire on the red payload: {resp}"
        );
    }
}

// ---- Cross-family: the valid fixture payload is refused by none ----------------------

#[test]
fn valid_fixture_payload_is_refused_by_no_family() {
    let resp = derive([
        edb_marker_facts(),
        vec![
            // Single-site asset 12.1 in registered site 11.1.
            pos("\"asset/12.1\"", "asset", "\"yes\""),
            pos("\"asset/12.1\"", "has_site_placement", "\"yes\""),
            pos("\"asset/12.1\"", "at_site", "\"site/11.1\""),
            // Multi-site asset 12.2 in 11.1 + 11.2, admitted via receipt 12.9.
            pos("\"asset/12.2\"", "asset", "\"yes\""),
            pos("\"asset/12.2\"", "has_site_placement", "\"yes\""),
            pos("\"asset/12.2\"", "at_site", "\"site/11.1\""),
            pos("\"asset/12.2\"", "at_site", "\"site/11.2\""),
            pos("\"asset/12.2\"", "multisite_asset", "\"yes\""),
            pos("\"asset/12.2\"", "topology_admitted", "\"yes\""),
            // Registered sites 11.1 + 11.2, tenant-typed and ni-grounded.
            pos("\"site/11.1\"", "site", "\"yes\""),
            pos("\"site/11.1\"", "site_grounded", "\"yes\""),
            pos("\"site/11.2\"", "site", "\"yes\""),
            pos("\"site/11.2\"", "site_grounded", "\"yes\""),
            // No offband_site / foreign_tenant facts anywhere.
        ],
    ]);
    for refuse in [
        REFUSE_A_PLACEMENT,
        REFUSE_B_OFFBAND,
        REFUSE_C_TENANT,
        REFUSE_D_GROUNDING,
        REFUSE_E_ADMISSION,
    ] {
        assert!(
            !fired(&resp, refuse),
            "valid payload must NOT fire {refuse}: {resp}"
        );
    }
}
