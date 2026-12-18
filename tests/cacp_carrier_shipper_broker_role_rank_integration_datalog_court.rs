//! Court: CACP CARRIER-SHIPPER-BROKER ROLE PENALTY-FREE RANK-INTEGRATION
//! family — the Vertical-1 gate datalog-rule aspect (lane D3I-T12-6, DoD
//! -3), mirroring the sibling rank-integration court idiom
//! (tests/cacp_uva_rank_integration_datalog_court.rs 0xE13D lane D3I-T8-6,
//! tests/cacp_cmms_lifecycle_rank_integration_datalog_court.rs 0xE142 lane
//! D3I-T10-6, tests/cacp_multisite_asset_topology_rank_integration_datalog_court.rs
//! 0xE144 lane D3I-T10-6), which mirror tests/cacp_subcontract_rank_datalog_court.rs
//! (0xE140) <- tests/cacp_coi_datalog_court.rs (0xE139) <- tests/cacp_datalog_court.rs
//! -> tests/genesis_datalog_court.rs.
//!
//! Family (PROPOSED code 0xE145, next unallocated sense in the 0xE14x band
//! after the base carrier-shipper-broker role family 0xE143 (lane D3I-T12-1,
//! tests/cacp_carrier_shipper_broker_role_datalog_court.rs) and the
//! multisite rank sibling 0xE144; rows 0xE130..0xE138 documented in sjira
//! rules/graphlaw/refusal_registry.toml [cacp_binding]; proposed = true,
//! pending operator ratification — no ratified sense is renumbered, and the
//! co-tenant-owned registry is not edited by this lane):
//!
//!   Family RSR1 (0xE145): refuse_cacp_0xE145_broker_rank_not_derived(B) :-
//!     broker(B), broker_party_ref(B, P), not rank_join_conserved(B, P).
//!   Family RSR2 (0xE145): refuse_cacp_0xE145_party_out_of_order(P) :-
//!     role_entity(P), broker(B), not party_precedes(P, B).
//!
//! Semantics (rank-integration over the carrier/shipper -> broker join): a
//! broker role declaration's actuation rank is DERIVED from its two
//! counterparties through the party-join — (RSR1) a broker LINKED to a party
//! whose rank-join conservation leg is absent (the broker's derived rank is
//! not carried by that party's declaration digest) has no lawful derived
//! rank; (RSR2) a party entity joined by a broker that does NOT pre-date the
//! broker declaration breaks the party-then-broker order, so the broker's
//! rank cannot integrate. Both families carry negation-as-failure over
//! EDB-only predicates (`rank_join_conserved`, `party_precedes` — no
//! defining clauses), so the program stratifies above stratum 0.
//!
//! Disjointness disclosure (FILE COLLISION / family collision): sibling
//! lanes landed the carrier-shipper-broker SHAPE aspect (sjira
//! rules/cacp/cacp_carrier_shipper_broker_role.shacl.ttl RSB-01..04 +
//! fixture pair, lane D3I-T12-1, 0xE143). This court is the lane-unique
//! RANK-INTEGRATION family (0xE145): RSR1 is rank-join conservation (not
//! the RSB-03 link-presence law — the shape owns link presence; the datalog
//! family owns whether the join CONSERVES the broker's derived rank), RSR2
//! is party-then-broker temporal order (not present in the shape set at
//! all). Disjoint content, disjoint file (NEW file in graphlaw tests/,
//! owned surface of this lane).
//!
//! Pinned APIs (same seam as tests/cacp_uva_rank_integration_datalog_court.rs):
//! - ABI op dispatch entry: `graphlaw::abi::call_json` (src/abi.rs).
//!   `"datalog_evidence"` -> `op_datalog_evidence`
//!   (src/abi/ops/datalog_evidence.rs); `"datalog_strata"` ->
//!   `op_datalog_strata` (same module), the stratification check.
//!
//! Transcription note (fail-honest): there is NO on-disk `.dl` fixture for
//! the carrier-shipper-broker rank-integration family (checked 2026-12-14);
//! the rule text above is the transcription source and the fire-iff +
//! neutered-predicate mutant controls carry the non-vacuity burden.
//! Documented rewrites (same house rules as the sibling rank courts, forced
//! by the strictly 3-ary `[s, p, o]` atom form — see `triple()` in
//! datalog_evidence.rs):
//! - unary `p(X)` -> `[X, p, "yes"]`; binary `p(X,Y)` -> `[X, p, Y]`.
//! - negation-as-failure atoms target EDB-only predicates (no defining
//!   clauses), the genesis/cacp idiom — stratification lawful.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

// ---- Refuse head constants (dispatch naming) ---------------------------------

const REFUSE_RSR1: &str = "refuse_cacp_0xE145_broker_rank_not_derived";
const REFUSE_RSR2: &str = "refuse_cacp_0xE145_party_out_of_order";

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

/// The carrier-shipper-broker rank-integration program (dispatch text,
/// family order). Every negated atom targets an EDB-only predicate
/// (`rank_join_conserved`, `party_precedes` — no defining clauses), so
/// stratification is lawful.
fn broker_rank_rules() -> Vec<Value> {
    let b = "?b";
    let b2 = "?b2";
    let p = "?p";
    vec![
        // Family RSR1: refuse_cacp_0xE145_broker_rank_not_derived(B) :-
        //   broker(B), broker_party_ref(B, P), not rank_join_conserved(B, P).
        rule(
            pos(b, REFUSE_RSR1, "\"fired\""),
            vec![
                pos(b, "broker", "\"yes\""),
                pos(b, "broker_party_ref", p),
                neg(b, "rank_join_conserved", p),
            ],
        ),
        // Family RSR2: refuse_cacp_0xE145_party_out_of_order(P) :-
        //   role_entity(P), broker(B), not party_precedes(P, B).
        rule(
            pos(p, REFUSE_RSR2, "\"fired\""),
            vec![
                pos(p, "role_entity", "\"yes\""),
                pos(b2, "broker", "\"yes\""),
                neg(p, "party_precedes", b2),
            ],
        ),
    ]
}

/// Neuter one predicate across the program (mutant control: rename a body
/// predicate so no body atom can match the injected facts). Inverting the
/// rename must flip every fire-iff test — a court that cannot flip is FAIL.
fn neutered_rules(predicate: &str) -> Vec<Value> {
    let mutant_marker = format!("{predicate}_NEUTERED");
    let text = serde_json::to_string(&broker_rank_rules()).expect("rules serialize");
    let neutered = text.replace(&format!("\"{predicate}\""), &format!("\"{mutant_marker}\""));
    serde_json::from_str(&neutered).expect("neutered rules deserialize")
}

/// EDB-only marker facts so the negation targets are enumerated, not derived
/// (mirrors edb_marker_facts() in the sibling rank-integration courts).
fn edb_marker_facts() -> Vec<Value> {
    vec![
        pos("rank_join_conserved", "is", "edb-only"),
        pos("party_precedes", "is", "edb-only"),
    ]
}

// ---- Evaluation seam -----------------------------------------------------------

/// Evaluate the rank program over `facts`; return derived facts.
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
    derive_with_rules(broker_rank_rules(), facts)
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
    !fired(&resp, REFUSE_RSR1) && !fired(&resp, REFUSE_RSR2)
}

// ---- Family RSR1: broker rank join not conserved ---------------------------------

#[test]
fn rsr1_fires_iff_broker_party_rank_join_not_conserved() {
    // Fired: broker linked to a party with NO rank_join_conserved leg.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "broker", "\"yes\""),
            pos("b1", "broker_party_ref", "p1"),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_RSR1),
        "linked broker with an unconserved rank join must fire RSR1; derived: {fired_case}"
    );

    // Clean: rank_join_conserved(b1, p1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "broker", "\"yes\""),
            pos("b1", "broker_party_ref", "p1"),
            pos("b1", "rank_join_conserved", "p1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_RSR1),
        "broker with a conserved rank join must NOT fire RSR1"
    );

    // Boundary: TWO party links, only the first conserved — RSR1 still fires
    // for the unconserved second leg (the join is per-party, not per-broker).
    let partial = derive([
        edb_marker_facts(),
        vec![
            pos("b1", "broker", "\"yes\""),
            pos("b1", "broker_party_ref", "p1"),
            pos("b1", "broker_party_ref", "p2"),
            pos("b1", "rank_join_conserved", "p1"),
        ],
    ]);
    assert!(
        fired(&partial, REFUSE_RSR1),
        "one conserved party leg never satisfies the other: RSR1 fires"
    );

    // Mutant control: neutered broker must silence both families.
    assert!(
        neutered_silent(
            "broker",
            vec![vec![
                pos("b1", "broker", "\"yes\""),
                pos("b1", "broker_party_ref", "p1"),
            ]]
        ),
        "neutered broker must silence RSR1..RSR2"
    );
}

// ---- Family RSR2: party declared after the broker that joins it -------------------

#[test]
fn rsr2_fires_iff_party_does_not_precede_broker() {
    // Fired: party entity with NO party_precedes(b, ...) leg toward its broker.
    let fired_case = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "role_entity", "\"yes\""),
            pos("b1", "broker", "\"yes\""),
        ],
    ]);
    assert!(
        fired(&fired_case, REFUSE_RSR2),
        "party not preceding its joining broker must fire RSR2: {fired_case}"
    );

    // Clean: party_precedes(p1, b1) present -> no fire.
    let clean = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "role_entity", "\"yes\""),
            pos("b1", "broker", "\"yes\""),
            pos("p1", "party_precedes", "b1"),
        ],
    ]);
    assert!(
        !fired(&clean, REFUSE_RSR2),
        "party declared before its broker must NOT fire RSR2"
    );

    // Boundary: the party precedes a DIFFERENT broker only — the join is
    // pairwise, so RSR2 still fires for the unpreceded pair.
    let wrong_pair = derive([
        edb_marker_facts(),
        vec![
            pos("p1", "role_entity", "\"yes\""),
            pos("b1", "broker", "\"yes\""),
            pos("b2", "broker", "\"yes\""),
            pos("p1", "party_precedes", "b2"),
        ],
    ]);
    assert!(
        fired(&wrong_pair, REFUSE_RSR2),
        "precedence toward a different broker is not precedence toward b1: RSR2 fires"
    );

    // Mutant control: neutered role_entity must silence both families.
    assert!(
        neutered_silent(
            "role_entity",
            vec![vec![
                pos("p1", "role_entity", "\"yes\""),
                pos("b1", "broker", "\"yes\""),
            ]]
        ),
        "neutered role_entity must silence RSR1..RSR2"
    );
}

// ---- Stratification law ----------------------------------------------------------

#[test]
fn stratification_is_lawful_for_the_broker_rank_family() {
    // All negation targets are EDB-only (no defining clauses), the genesis/
    // cacp idiom: the stratification check must accept the program.
    let resp = call_json(&json!({
        "op": "datalog_strata",
        "rules": broker_rank_rules(),
    }));
    assert_eq!(
        resp["ok"], true,
        "datalog_strata must accept the EDB-only broker rank family: {resp}"
    );
}
