//! Independent literal oracle for `BACKEND_AUTHORITIES`.
//!
//! The expected list is written out here by hand. Changing any capability,
//! authority, or pinned revision in `src/lib.rs` requires editing this file.

use graphlaw::{BACKEND_AUTHORITIES, BackendAuthority};

const EXPECTED: &[(&str, &str, &str)] = &[
    ("RDF 1.2 / codecs / storage IR", "purrdf", "5.1.0"),
    ("SPARQL 1.1/1.2", "purrdf::sparql", "5.1.0"),
    ("SHACL", "purrdf::shapes", "5.1.0"),
    ("ShEx 2.1", "purrdf::shex", "5.1.0"),
    ("Datalog", "purrdf::datalog", "5.1.0"),
    ("RDF/RDFS/OWL-RL entailment", "purrdf::entail", "5.1.0"),
    (
        "Knowledge hooks (kh: orchestration over SPARQL)",
        "purrdf::sparql",
        "5.1.0",
    ),
    ("Notation3", "purrdf::n3", "vendored@2223f89"),
    (
        "Vectorized columnar execution, Parquet scan, and SIMD aggregations",
        "frozen-duckdb",
        "2.0.2",
    ),
    (
        "Columnar RDF storage (Arrow/Parquet-shaped content store) and CanonArrow egress",
        "purrdf-columnar",
        "5.1.0",
    ),
];

fn matches_expected(actual: &[BackendAuthority]) -> bool {
    actual.len() == EXPECTED.len()
        && actual
            .iter()
            .zip(EXPECTED)
            .all(|(a, (c, au, r))| a.capability == *c && a.authority == *au && a.revision == *r)
}

#[test]
fn backend_authorities_equal_literal_oracle() {
    assert_eq!(BACKEND_AUTHORITIES.len(), 10, "authority count drifted");
    assert!(
        matches_expected(BACKEND_AUTHORITIES),
        "BACKEND_AUTHORITIES drifted from the literal oracle: {BACKEND_AUTHORITIES:?}"
    );
}

#[test]
fn backend_authorities_oracle_flips_on_mutated_copy() {
    // Revision mutation.
    let mut rev = BACKEND_AUTHORITIES.to_vec();
    rev[0].revision = "5.1.1";
    assert!(!matches_expected(&rev), "revision mutation not detected");

    // Authority mutation.
    let mut auth = BACKEND_AUTHORITIES.to_vec();
    auth[8].authority = "duckdb";
    assert!(!matches_expected(&auth), "authority mutation not detected");

    // Capability removal.
    let mut dropped = BACKEND_AUTHORITIES.to_vec();
    dropped.pop();
    assert!(!matches_expected(&dropped), "removal not detected");

    // Reorder.
    let mut swapped = BACKEND_AUTHORITIES.to_vec();
    swapped.swap(0, 1);
    assert!(!matches_expected(&swapped), "reorder not detected");
}
