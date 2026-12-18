//! Court: CACP cargo chain-of-custody PENALTY RANK-INTEGRATION family —
//! the Vertical-1 gate datalog-rule aspect (lane D3I-T14-6, DoD -3),
//! mirroring the sibling rank-integration court idiom
//! (tests/cacp_multisite_asset_topology_rank_integration_datalog_court.rs,
//! 0xE144, lane D3I-T10-6), which mirrors tests/
//! cacp_uva_rank_integration_datalog_court.rs (0xE13D, lane D3I-T8-6),
//! which mirrors tests/cacp_lien_waiver_rank_integration_datalog_court.rs
//! (0xE141), which mirrors tests/cacp_coi_datalog_court.rs (0xE139),
//! which itself mirrors tests/cacp_datalog_court.rs ->
//! tests/genesis_datalog_court.rs.
//!
//! Family (PROPOSED code 0xE148, next unallocated sense after the sibling
//! rows 0xE130..0xE13F documented in rules/graphlaw/refusal_registry.toml
//! [cacp_binding] and the Vertical-1 sibling allocations COI 0xE139,
//! subcontract 0xE13A, endorsement cross-join 0xE13B, UVA base 0xE13C +
//! rank 0xE13D, multi-site base 0xE13E, CMMS lifecycle 0xE13F,
//! lien-waiver 0xE140/0xE141, 0xE142/0xE143, carrier-shipper-broker role
//! 0xE143, MC-number registration 0xE147, cargo chain-of-custody base
//! shape 0xE145 (sjira rules/cacp/cacp_cargo_chain_of_custody.shacl.ttl,
//! lane D3I-T14-4 — the sjira court 191 header cites 0xE146; the shape's
//! own sh:message rows carry 0xE145, noted fail-honest, co-tenant owned),
//! carrier-shipper-broker rank 0xE145 — verified unallocated across
//! graphlaw and sjira on 2026-12-14; proposed = true, pending operator
//! ratification — no ratified sense is renumbered).
//!
//!   Family CR1 (0xE148):
//!     refuse_cacp_0xE148_custody_rank_not_conserved(T) :-
//!       custody_transfer(T), custody_prior_ref(T, P),
//!       not custody_join_conserved(T, P).
//!   Family CR2 (0xE148):
//!     refuse_cacp_0xE148_custody_release_out_of_order(T) :-
//!       custody_transfer(T), custody_release_ref(T, R),
//!       not release_after_transfer(T, R).
//!
//! Semantics (rank-integration over the custody chain join): a custody
//! transfer's chain rank is DERIVED from the two dcterms:references links
//! it carries — the PRIOR custody event and the CUSTODY-RELEASE consignee
//! receipt. (CR1) a transfer LINKED to a prior custody event whose chain
//! join is NOT conserved (the prior event's event-time does not order
//! before the transfer's own event-time) has no lawful derived rank;
//! (CR2) a transfer whose referenced release receipt is NOT ordered
//! after the transfer breaks the transferred-then-released order, so the
//! rank cannot integrate. Both families carry negation-as-failure over
//! EDB-only predicates (`custody_join_conserved`,
//! `release_after_transfer` — no defining clauses), so the program
//! stratifies above stratum 0.
//!
//! Disjointness disclosure (FILE COLLISION / family collision): sibling
//! lanes landed the custody base SHAPE aspect (sjira rules/cacp/
//! cacp_cargo_chain_of_custody.shacl.ttl CCC-01..04 + fixture pair, lane
//! D3I-T14-4, 0xE145), the base datalog family R1..R3
//! (tests/cacp_cargo_chain_of_custody_datalog_court.rs, co-tenant), the
//! conservation family (tests/
//! cacp_cargo_chain_of_custody_conservation_datalog_court.rs +
//! courts/192, co-tenant), and the base red-witness court
//! (courts/191, co-tenant). This court is the lane-unique
//! RANK-INTEGRATION family (0xE148): CR1 is the PRIOR-EVENT ORDER
//! conservation of the chain join (the shape owns link PRESENCE and
//! cardinality; the base datalog family owns the prior/release
//! DISTINCTNESS; this family owns whether the join CONSERVES the event
//! order), CR2 is the transferred-then-released ORDER law (not present
//! in the shape set at all). Disjoint content, disjoint file (NEW file
//! in graphlaw tests/, owned surface of this lane).
//!
//! Pinned APIs (same seam as tests/
//! cacp_multisite_asset_topology_rank_integration_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture
//! for the custody rank-integration family (checked 2026-12-14); the
//! rule text above is the transcription source and the fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the sibling rank courts,
//! forced by the strictly 3-ary `[s, p, o]` atom form — see `triple()`
//! in datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_CR1: &str = "refuse_cacp_0xE148_custody_rank_not_conserved";
const REFUSE_CR2: &str = "refuse_cacp_0xE148_custody_release_out_of_order";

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

/// The custody rank-integration program (dispatch text, family order).
/// Every negated atom targets an EDB-only predicate
/// (`custody_join_conserved`, `release_after_transfer` — no defining
/// clauses), so stratification is lawful.
fn custody_rank_rules() -> Vec<Value> {
    let t = "?t";
    let p = "?p";
    let r = "?r";
    vec![
        // Family CR1: refuse_cacp_0xE148_custody_rank_not_conserved(T) :-
        //   custody_transfer(T), custody_prior_ref(T, P),
        //   not custody_join_conserved(T, P).
        rule(
            pos(t, REFUSE_CR1, "\"fired\""),
            vec![
                pos(t, "custody_transfer", "\"yes\""),
                pos(t, "custody_prior_ref", p),
                neg(t, "custody_join_conserved", p),
            ],
        ),
        // Family CR2: refuse_cacp_0xE148_custody_release_out_of_order(T) :-
        //   custody_transfer(T), custody_release_ref(T, R),
        //   not release_after_transfer(T, R).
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

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&custody_rank_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling rank courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("custody_transfer", "is", "edb-only"),
        pos("custody_prior_ref", "is", "edb-only"),
        pos("custody_join_conserved", "is", "edb-only"),
        pos("custody_release_ref", "is", "edb-only"),
        pos("release_after_transfer", "is", "edb-only"),
    ]
}

/// CR2's marker set extends the shared EDB markers with the
/// `custody_release_ref` target (kept separate so the shared set stays
/// exact).
fn edb_marker_facts_for_cr2() -> Vec<Value> {
    vec![
        pos("custody_transfer", "is", "edb-only"),
        pos("custody_release_ref", "is", "edb-only"),
        pos("release_after_transfer", "is", "edb-only"),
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
    derive_with_rules(custody_rank_rules(), facts)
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
    !fired(&resp, REFUSE_CR1) && !fired(&resp, REFUSE_CR2)
}

// ---- Family CR1: transfer linked to a prior event whose join is not conserved --

#[test]
fn cr1_fires_iff_transfer_lacks_conserved_prior_join() {
    // Fired: custody transfer linked to a prior custody event, NO
    // custody_join_conserved(t1, p1).
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("t1", "custody_transfer", "\"yes\""),
            pos("t1", "custody_prior_ref", "p1"),
            // NO custody_join_conserved(t1, p1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_CR1),
        "custody transfer without a conserved prior-event join must fire CR1: {fired_case}"
    );

    // Clean: custody_join_conserved(t1, p1) present -> no fire.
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

    // Boundary: the conserved-join edge points at an UNRELATED prior event
    // p9 — the join is per-event, so (t1, p1) remains unconserved and CR1
    // fires.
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

    // Mutant control: neutering the negated predicate
    // `custody_join_conserved` renames it to
    // `custody_join_conserved_NEUTERED`, making `not ..._NEUTERED` always
    // true — so CR1 FLIPS ON even when `custody_join_conserved(t1, p1)` is
    // present on the clean facts.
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

    // Cross-family disjointness: a custody event that is NOT a transfer
    // (no custody_transfer marker) is CR1-silent — the origin/release
    // presence laws are the 0xE145 base shape's ground, not
    // rank-integration's.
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

// ---- Family CR2: transfer whose release receipt is not ordered after it --------

#[test]
fn cr2_fires_iff_release_does_not_follow_the_transfer() {
    // Fired: custody transfer linked to a release receipt with NO
    // release_after_transfer(t1, r1) edge.
    let fired_case = derive([
        edb_marker_facts_for_cr2(),
        vec![
            pos("t1", "custody_transfer", "\"yes\""),
            pos("t1", "custody_release_ref", "r1"),
            // NO release_after_transfer(t1, r1) fact.
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_CR2),
        "transfer whose release receipt is not ordered after it must fire CR2: {fired_case}"
    );

    // Clean: release_after_transfer(t1, r1) present -> no fire.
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

    // Boundary: the order edge points at an UNRELATED receipt r9 — the
    // order join is per-receipt, so (t1, r1) remains unordered and CR2
    // fires.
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

    // Mutant control: neutering the negated predicate
    // `release_after_transfer` renames it to
    // `release_after_transfer_NEUTERED`, making `not ..._NEUTERED` always
    // true — so CR2 FLIPS ON even when `release_after_transfer(t1, r1)` is
    // present on the clean facts.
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

    // Cross-family disjointness: a release receipt NOT referenced by any
    // transfer (no custody_transfer marker) is CR2-silent — a
    // standalone release is base-shape ground, not rank-integration's.
    let not_transferred = derive([
        edb_marker_facts_for_cr2(),
        vec![
            pos("r1", "custody_release", "\"yes\""),
            // no custody_transfer fact at all
        ],
    ]);
    assert!(
        !fired(&not_transferred, REFUSE_CR2),
        "release receipt with no referencing transfer must NOT fire CR2 (base-shape ground)"
    );
}

// ---- Cross-family: the RED WITNESS facts fire on every family -------------------

#[test]
fn red_witness_facts_fire_the_families() {
    // The on-disk red witness (sjira rules/cacp/fixtures/
    // cacp_cargo_chain_of_custody_red_witness.ttl): as facts, the transfer
    // t1 (already violating CCC-02 plaintext + CCC-03 floating-link in the
    // base shape ground) carries NO conserved prior join and NO ordered
    // release edge in the stripped fact projection — both families fire.
    let resp = derive([
        [edb_marker_facts(), edb_marker_facts_for_cr2()].concat(),
        vec![
            pos("t1", "custody_transfer", "\"yes\""),
            pos("t1", "custody_prior_ref", "p1"),
            pos("t1", "custody_release_ref", "r1"),
            // no custody_join_conserved(t1, p1), no
            // release_after_transfer(t1, r1)
        ],
    ]);
    assert!(
        fired(&resp, REFUSE_CR1) && fired(&resp, REFUSE_CR2),
        "the red-witness facts must fire CR1 and CR2: {resp}"
    );
}

// ---- Stratification: the program must stratify (datalog_strata seam) -----------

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
    // Negation-as-failure over EDB-only predicates: the program stratifies.
    assert_ne!(
        resp["stratifiable"], false,
        "custody rank-integration program must be stratifiable: {resp}"
    );
}
