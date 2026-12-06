//! Proof round-trip courts for the vendored N3 engine (ported from purrdf-n3
//! `tests/n3_proofs.rs` at 2223f89, harness=false upstream, libtest here).
//!
//! Chicago discipline: real parser, real forward reasoner, real proof writer
//! and real proof checker execute; assertions land on the checker's report.

use graphlaw::n3_engine::ast::{Document, Graph, Name, Rule, Term, Triple};
use graphlaw::n3_engine::parser::parse_n3_with_source;
use graphlaw::n3_engine::proof_check::Report;
use graphlaw::n3_engine::proof_check_n3::check_proof;
use graphlaw::n3_engine::proof_writer::proof_to_n3;
use graphlaw::n3_engine::reasoner::{ReasonerOptions, reason as reason_document};
use std::collections::BTreeSet;

const SOURCE: &str = "@prefix : <http://example.org/> .\n\
                      @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
                      :Socrates a :Human .\n\
                      :Human rdfs:subClassOf :Mortal .\n\
                      { ?S a ?A . ?A rdfs:subClassOf ?B . } => { ?S a ?B . } .\n";

fn proof_text() -> String {
    let document = parse_n3_with_source(SOURCE, None, Some("test.n3")).expect("source parses");
    let result = reason_document(
        &document,
        &ReasonerOptions {
            proof: true,
            ..ReasonerOptions::default()
        },
    );
    assert!(
        result.is_complete(),
        "forward run must be complete, got {:?}",
        result.incomplete_summary()
    );
    assert!(!result.proofs.is_empty(), "no proofs were recorded");
    proof_to_n3(&document.prefixes, &result)
}

fn checked(proof: &str) -> Report {
    check_proof(SOURCE, proof, "test.n3").expect("proof document parses")
}

#[test]
fn generated_proof_checks() {
    let report = checked(&proof_text());
    assert!(
        report.valid(),
        "valid proof rejected: {:?}",
        report.failures
    );
    assert!(
        report.verified >= 3,
        "expected at least 3 verified steps, got {}",
        report.verified
    );
}

#[test]
fn proof_serialization_parses_back() {
    let proof = proof_text();
    let document = parse_n3_with_source(&proof, None, Some("proof.n3"))
        .expect("emitted proof re-parses as N3");
    assert!(
        !document.facts.is_empty(),
        "re-parsed proof document carries no triples"
    );
}

#[test]
fn tampered_conclusion_is_rejected() {
    let proof = proof_text().replace(":Socrates a :Mortal", ":Plato a :Mortal");
    assert!(
        proof.contains(":Plato a :Mortal"),
        "tamper anchor `:Socrates a :Mortal` not found in emitted proof"
    );
    let report = checked(&proof);
    assert!(!report.valid(), "tampered proof was admitted");
    assert!(
        !report.verdict().is_empty(),
        "checker produced an empty verdict for a forged proof"
    );
}

/// The writer's rule-step dedup must not swallow derivations that differ only
/// in a formula's existential binder set.
#[test]
fn dedup_keeps_binder_set_distinct_steps() {
    const X: &str = "http://example.org/x";
    const P: &str = "http://example.org/p";
    const W: &str = "http://example.org/w";
    const HOLDS: &str = "http://example.org/holds";
    const SKOLEM: &str = "http://www.w3.org/2000/10/swap/log#skolem";

    let same_triples = || {
        vec![Triple::new(
            Term::Iri(Name::from(X)),
            Term::Iri(Name::from(P)),
            Term::Blank(Name::from("q")),
        )]
    };
    let f_a = Graph {
        universals: BTreeSet::new(),
        existentials: BTreeSet::new(),
        triples: same_triples(),
    };
    let f_b = Graph {
        universals: BTreeSet::new(),
        existentials: [Name::from("q")].into(),
        triples: same_triples(),
    };
    assert_ne!(Term::Formula(f_a.clone()), Term::Formula(f_b.clone()));
    assert_eq!(
        format!("{:?}", Term::Formula(f_a.clone())),
        format!("{:?}", Term::Formula(f_b.clone())),
        "precondition: Debug cannot tell the two facts apart"
    );

    let holds_conclusion = |formula: Graph| {
        vec![Triple::new(
            Term::Iri(Name::from(W)),
            Term::Iri(Name::from(HOLDS)),
            Term::Formula(formula),
        )]
    };
    let skolem_rule = |subject: Term, conclusion: Vec<Triple>| {
        Rule::new(
            Graph::from(vec![Triple::new(
                subject,
                Term::Iri(Name::from(SKOLEM)),
                Term::var("sk"),
            )]),
            conclusion,
            true,
        )
    };
    let mut doc = Document::new();
    doc.rules = vec![
        skolem_rule(Term::Formula(f_a.clone()), holds_conclusion(f_a)),
        skolem_rule(Term::Formula(f_b.clone()), holds_conclusion(f_b)),
    ];

    let result = reason_document(
        &doc,
        &ReasonerOptions {
            proof: true,
            ..ReasonerOptions::default()
        },
    );
    assert!(
        result.is_complete(),
        "run must complete: {:?}",
        result.incomplete_summary()
    );
    let holds_count = result
        .closure
        .iter()
        .filter(|t| t.p == Term::Iri(Name::from(HOLDS)))
        .count();
    assert_eq!(holds_count, 2, "two distinct facts: {:?}", result.closure);

    let proof = proof_to_n3(&doc.prefixes, &result);
    assert_eq!(
        proof.matches("pe:rule").count(),
        2,
        "two distinct derivations must both appear as proof steps\nproof:\n{proof}"
    );
}
