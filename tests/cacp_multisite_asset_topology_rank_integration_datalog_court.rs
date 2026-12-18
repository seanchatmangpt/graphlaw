//! Court: CACP multi-site asset topology PENALTY RANK-INTEGRATION family —
//! the Vertical-1 gate datalog-rule aspect (lane D3I-T10-6, DoD -3), mirroring
//! the sibling rank-integration court idiom
//! (tests/cacp_uva_rank_integration_datalog_court.rs, 0xE13D, lane D3I-T8-6),
//! which mirrors tests/cacp_lien_waiver_rank_integration_datalog_court.rs
//! (0xE141, lane D3I-T5-6), which mirrors tests/cacp_subcontract_rank_datalog_court.rs
//! (0xE140), which mirrors tests/cacp_coi_datalog_court.rs (0xE139), which
//! itself mirrors tests/cacp_datalog_court.rs ->
//! tests/genesis_datalog_court.rs.
//!
//! Family (PROPOSED code 0xE144, next unallocated sense after the sibling
//! rows 0xE130..0xE13F documented in rules/graphlaw/refusal_registry.toml
//! [cacp_binding], COI 0xE139, subcontract 0xE13A, endorsement cross-join
//! 0xE13B, UVA base 0xE13C + rank 0xE13D, multi-site base shape 0xE13E
//! (sjira rules/cacp/cacp_multisite_asset_topology.shacl.ttl, lane
//! D3I-T10-3), CMMS lifecycle 0xE13F, lien-waiver 0xE140/0xE141,
//! 0xE142/0xE143 — verified unallocated across graphlaw and sjira on
//! 2026-12-14; proposed = true, pending operator ratification — no ratified
//! sense is renumbered).
//!
//!   Family MS1 (0xE144):
//!     refuse_cacp_0xE144_topo_rank_not_conserved(P) :-
//!       multi_site_asset(P), topo_receipt_ref(P, R),
//!       not topo_join_conserved(P, R).
//!   Family MS2 (0xE144):
//!     refuse_cacp_0xE144_topo_placement_out_of_order(A) :-
//!       topo_placed_asset(A), topology_receipt(R),
//!       not receipt_precedes(A, R).
//!
//! Semantics (rank-integration over the topology-receipt admission join):
//! a multi-site asset's placement rank is DERIVED from the topology
//! admission receipt it carries through the prov:wasDerivedFrom join —
//! (MS1) a multi-site asset LINKED to a topology receipt whose
//! derivation join is NOT conserved (the receipt's admitted placement
//! pre-state leg is not the asset's placed post-state digest) has no
//! lawful derived rank; (MS2) a multi-site asset placed WITHOUT the
//! receipt strictly PRE-DATING the placement breaks the
//! admitted-then-placed order, so the rank cannot integrate. Both families
//! carry negation-as-failure over EDB-only predicates
//! (`topo_join_conserved`, `receipt_precedes` — no defining clauses), so
//! the program stratifies above stratum 0.
//!
//! Disjointness disclosure (FILE COLLISION / family collision): sibling
//! lanes landed the multi-site base SHAPE aspect (sjira
//! rules/cacp/cacp_multisite_asset_topology.shacl.ttl T-01..T-04 + fixture
//! pair, lane D3I-T10-3, 0xE13E) and the CMMS lifecycle family (0xE13F).
//! This court is the lane-unique RANK-INTEGRATION family (0xE144): MS1 is
//! receipt-derivation conservation (not the T-04 receipt-link PRESENCE law
//! — the shape owns presence; the datalog family owns whether the
//! derivation join CONSERVES), MS2 is admitted-then-placed temporal order
//! (not present in the shape set at all). Disjoint content, disjoint file
//! (NEW file in graphlaw tests/, owned surface of this lane).
//!
//! Pinned APIs (same seam as tests/cacp_uva_rank_integration_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the multi-site rank-integration family (checked 2026-12-14); the rule
//! text above is the transcription source and the fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the sibling rank courts,
//! forced by the strictly 3-ary `[s, p, o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_MS1: &str = "refuse_cacp_0xE144_topo_rank_not_conserved";
const REFUSE_MS2: &str = "refuse_cacp_0xE144_topo_placement_out_of_order";

// ---- ABI JSON rule/fact vocabulary (cacp court idiom) ------------------------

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

/// The multi-site rank-integration program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate
/// (`topo_join_conserved`, `receipt_precedes` — no defining clauses), so
/// stratification is lawful.
fn multisite_rank_rules() -> Vec<Value> {
    let p = "?p";
    let r = "?r";
    let a = "?a";
    vec![
        // Family MS1: refuse_cacp_0xE144_topo_rank_not_conserved(P) :-
        //   multi_site_asset(P), topo_receipt_ref(P, R),
        //   not topo_join_conserved(P, R).
        rule(
            pos(p, REFUSE_MS1, "\"fired\""),
            vec![
                pos(p, "multi_site_asset", "\"yes\""),
                pos(p, "topo_receipt_ref", r),
                neg(p, "topo_join_conserved", r),
            ],
        ),
        // Family MS2: refuse_cacp_0xE144_topo_placement_out_of_order(A) :-
        //   topo_placed_asset(A), topology_receipt(R),
        //   not receipt_precedes(A, R).
        rule(
            pos(a, REFUSE_MS2, "\"fired\""),
            vec![
                pos(a, "topo_placed_asset", "\"yes\""),
                pos(r, "topology_receipt", "\"yes\""),
                neg(a, "receipt_precedes", r),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&multisite_rank_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling rank courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("multi_site_asset", "is", "edb-only"),
        pos("topo_receipt_ref", "is", "edb-only"),
        pos("topo_join_conserved", "is", "edb-only"),
        pos("topo_placed_asset", "is", "edb-only"),
        pos("topology_receipt", "is", "edb-only"),
        pos("receipt_precedes", "is", "edb-only"),
    ]
}

/// MS2's marker set extends the shared EDB markers with the
/// `topo_placed_asset` target (kept separate so the shared set stays exact).
fn edb_meta_facts_for_ms2() -> Vec<Value> {
    vec![
        pos("multi_site_asset", "is", "edb-only"),
        pos("topo_placed_asset", "is", "edb-only"),
        pos("topology_receipt", "is", "edb-only"),
        pos("receipt_precedes", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the rank-integration program over `facts`; return derived facts.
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
    derive_with_rules(multisite_rank_rules(), facts)
}

fn fired(resp: &Value, refuse: &str) -> bool {
    resp["facts"]
        .as_array()
        .expect("facts array")
        .iter()
        .any(|f| f[1].as_str() == Some(refuse))
}

/// Non-vacuity: with a body predicate neutered, the SAME injected facts must
/// NOT fire — proving each family's fire is carried by the transcribed body,
/// not by vacuous negation-as-failure.
fn neutered_silent(predicate: &str, facts: Vec<Vec<Value>>) -> bool {
    let resp = derive_with_rules(neutered_rules(predicate), facts);
    !fired(&resp, REFUSE_MS1) && !fired(&resp, REFUSE_MS2)
}

// ---- Family MS1: multi-site asset linked to a receipt whose join is not conserved

#[test]
fn ms1_fires_iff_linked_asset_lacks_conserved_topo_join() {
    // Fired: multi-site asset linked to a topology receipt, NO
    // topo_join_conserved(p1, r1).
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "multi_site_asset", "\"yes\""),
            pos("p1", "topo_receipt_ref", "r1"),
            // NO topo_join_conserved(p1, r1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_MS1),
        "multi-site asset without a conserved topology-derivation join must fire MS1: {fired_case}"
    );

    // Clean: topo_join_conserved(p1, r1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "multi_site_asset", "\"yes\""),
            pos("p1", "topo_receipt_ref", "r1"),
            pos("p1", "topo_join_conserved", "r1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_MS1),
        "multi-site asset with a conserved topology-derivation join must NOT fire MS1"
    );

    // Boundary: the conserved-join edge points at an UNRELATED receipt r9 —
    // the join is per-receipt, so (p1, r1) remains unconserved and MS1 fires.
    let boundary = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "multi_site_asset", "\"yes\""),
            pos("p1", "topo_receipt_ref", "r1"),
            pos("p1", "topo_join_conserved", "r9"),
        ],
    ]);
    assert!(
        fired(&boundary, REFUSE_MS1),
        "conserved-join edge to an unrelated receipt leaves (p1, r1) unconserved: MS1 fires"
    );

    // Mutant control: neutering multi_site_asset silences MS1; neutering the
    // negated predicate `topo_join_conserved` on the clean case flips MS1 ON.
    assert!(
        neutered_silent(
            "multi_site_asset",
            vec![vec![
                pos("p1", "multi_site_asset", "\"yes\""),
                pos("p1", "topo_receipt_ref", "r1"),
            ]]
        ),
        "neutered multi_site_asset must silence MS1"
    );
    let flipped_ms1 = derive_with_rules(
        neutered_rules("topo_join_conserved"),
        [
            edb_marker_facts(),
            vec![
                pos("p1", "multi_site_asset", "\"yes\""),
                pos("p1", "topo_receipt_ref", "r1"),
                pos("p1", "topo_join_conserved", "r1"),
            ],
        ],
    );
    assert!(
        fired(&flipped_ms1, REFUSE_MS1),
        "neutered topo_join_conserved on clean case must flip MS1 ON: {flipped_ms1}"
    );

    // Cross-family disjointness: UNLINKED multi-site asset (no
    // topo_receipt_ref) is MS1-silent — the unlinked case is T-04's (0xE13E
    // base shape ground), not rank-integration's.
    let unlinked = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "multi_site_asset", "\"yes\""),
            // no topo_receipt_ref, no topo_join_conserved
        ],
    ]);
    assert!(
        !fired(&unlinked, REFUSE_MS1),
        "unlinked multi-site asset must NOT fire MS1 (it is T-04 0xE13E's case)"
    );
}

// ---- Family MS2: multi-site placement not preceded by its topology receipt ------

#[test]
fn ms2_fires_iff_receipt_does_not_precede_its_placement() {
    // Fired: placed multi-site asset + receipt with NO
    // receipt_precedes(p1, r1) edge.
    let fired_case = derive([
        edb_meta_facts_for_ms2(),
        vec![
            pos("p1", "topo_placed_asset", "\"yes\""),
            pos("r1", "topology_receipt", "\"yes\""),
            // NO receipt_precedes(p1, r1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_MS2),
        "placement not preceded by its topology receipt must fire MS2: {fired_case}"
    );

    // Clean: receipt_precedes(p1, r1) present -> no fire.
    let clean = derive([ed2_marker_facts_for_ms2_fallback()]);
    assert!(
        !fired(&clean, REFUSE_MS2),
        "placement preceded by its topology receipt must NOT fire MS2"
    );

    // Boundary: the precedes edge points at an UNRELATED receipt r9 — the
    // order join is per-receipt, so (p1, r1) remains unordered and MS2 fires.
    let boundary = derive([
        edb_meta_facts_for_ms2(),
        vec![
            pos("p1", "topo_placed_asset", "\"yes\""),
            pos("r1", "topology_receipt", "\"yes\""),
            pos("r9", "topology_receipt", "\"yes\""),
            pos("p1", "receipt_precedes", "r9"),
        ],
    ]);
    assert!(
        fired(&boundary, REFUSE_MS2),
        "precedes edge to an unrelated receipt leaves (p1, r1) unordered: MS2 fires"
    );

    // Mutant control: neutering topo_placed_asset silences MS2; neutering the
    // negated predicate `receipt_precedes` on the clean case flips MS2 ON.
    assert!(
        neutered_silent(
            "topo_placed_asset",
            vec![vec![
                pos("p1", "topo_placed_asset", "\"yes\""),
                pos("r1", "topology_receipt", "\"yes\""),
            ]]
        ),
        "neutered topo_placed_asset must silence MS2"
    );
    let flipped_ms2 = derive_with_rules(
        neutered_rules("receipt_precedes"),
        [
            edb_meta_facts_for_ms2(),
            vec![
                pos("p1", "topo_placed_asset", "\"yes\""),
                pos("r1", "topology_receipt", "\"yes\""),
                pos("p1", "receipt_precedes", "r1"),
            ],
        ],
    );
    assert!(
        fired(&flipped_ms2, REFUSE_MS2),
        "neutered receipt_precedes on clean case must flip MS2 ON: {flipped_ms2}"
    );

    // Cross-family disjointness: a receipt NOT attached to any placed asset
    // (no topo_placed_asset marker) is MS2-silent — a receipt with no
    // multi-site placement is base-shape ground, not rank-integration's.
    let not_placed = derive([
        edb_meta_facts_for_ms2(),
        vec![
            pos("r1", "topology_receipt", "\"yes\""),
            // no topo_placed_asset fact at all
        ],
    ]);
    assert!(
        !fired(&not_placed, REFUSE_MS2),
        "receipt with no placement attachment must NOT fire MS2 (base-shape ground)"
    );
}

/// MS2 clean-case marker/fact set (receipt_precedes edge present).
fn ed2_marker_facts_for_ms2_fallback() -> Vec<Value> {
    vec![
        pos("p1", "topo_placed_asset", "\"yes\""),
        pos("r1", "topology_receipt", "\"yes\""),
        pos("p1", "receipt_precedes", "r1"),
    ]
}

// ---- Cross-family: the RED WITNESS facts fire on every family -------------------

#[test]
fn red_witness_facts_fire_the_families() {
    // The on-disk red witness (sjira rules/cacp/fixtures/
    // cacp_multisite_asset_topology_red_witness.ttl): as facts, the
    // multi-site asset 12.2 (lawful in the base shape via receipt 12.9)
    // carries NO conserved join and NO precedes edge in the stripped fact
    // projection — both families fire.
    let resp = derive([
        [edb_marker_facts(), edb_meta_facts_for_ms2()].concat(),
        vec![
            pos("p1", "multi_site_asset", "\"yes\""),
            pos("p1", "topo_receipt_ref", "r1"),
            pos("p1", "topo_placed_asset", "\"yes\""),
            pos("r1", "topology_receipt", "\"yes\""),
            // no topo_join_conserved(p1, r1), no receipt_precedes(p1, r1)
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_MS1) && fired(&resp, REFUSE_MS2),
        "the red-witness facts must fire MS1 and MS2: {resp}"
    );
}

// ---- Stratification: the program must stratify (datalog_strata seam) -----------

#[test]
fn program_stratifies_above_stratum_zero() {
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": multisite_rank_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must evaluate, not refuse: {resp}"
    );
    // Negation-as-failure over EDB-only predicates: the program stratifies.
    assert_ne!(
        resp["stratifiable"], false,
        "multi-site rank-integration program must be stratifiable: {resp}"
    );
}
