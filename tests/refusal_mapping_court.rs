//! Court: upstream purrdf errors map to typed graphlaw refusal kinds, not the
//! `EngineRejected` wildcard. Real upstream error values, real `LawState` path.

use graphlaw::dialect::{Dialect, Engine, Refusal, RefusalKind};
use graphlaw::law::LawState;
use purrdf::shapes::ProcessorFailure as P;
use purrdf::sparql::host_source::{HostInput, HostSourceMissing};
use purrdf::{CanonError, RdfDiagnostic, RdfSeverity};
use std::convert::Infallible;

#[test]
fn canon_resource_exhaustion_is_resource_limit() {
    let stopped: CanonError<Infallible> = CanonError::Stopped;
    let counter: CanonError<Infallible> = CanonError::CounterCapacity;
    let ws: CanonError<Infallible> = CanonError::OwnedWorkspaceUnavailable;
    for e in [stopped, counter, ws] {
        let r = Refusal::from_canon_error(&e);
        assert_eq!(r.kind, RefusalKind::ResourceLimit, "{e}");
        assert_eq!(r.engine, Some(Engine::PurRdf));
        assert!(r.message.as_str().contains("canonicalization refused"));
    }
}

#[test]
fn canon_content_errors_stay_engine_rejected() {
    let invalid: CanonError<Infallible> =
        CanonError::Invalid(RdfDiagnostic::new(RdfSeverity::Error, "x", "bad rewrite"));
    let r = Refusal::from_canon_error(&invalid);
    assert_eq!(r.kind, RefusalKind::EngineRejected);
    let inconsistent: CanonError<Infallible> = CanonError::SourceInconsistent;
    assert_eq!(
        Refusal::from_canon_error(&inconsistent).kind,
        RefusalKind::EngineRejected
    );
}

#[test]
fn processor_depth_and_stack_margin_are_resource_limit() {
    let cases = [
        P::ExpressionStackMargin,
        P::CallStackMargin {
            iri: "urn:f".into(),
        },
        P::CallDepth {
            iri: "urn:f".into(),
            limit: 8,
        },
        P::ExpressionDepth { depth: 9, limit: 8 },
    ];
    for p in &cases {
        let r = Refusal::from_processor_failure(p);
        assert_eq!(r.kind, RefusalKind::ResourceLimit, "{p:?}");
        assert_eq!(r.engine, Some(Engine::PurRdf));
    }
}

#[test]
fn processor_non_resource_failure_is_engine_rejected() {
    let p = P::IncompleteRelation { relations: vec![] };
    assert_eq!(
        Refusal::from_processor_failure(&p).kind,
        RefusalKind::EngineRejected
    );
}

#[test]
fn host_source_missing_is_unsupported_and_names_input() {
    for (input, name) in [(HostInput::Clock, "clock"), (HostInput::Entropy, "entropy")] {
        let r = Refusal::from_host_source_missing(&HostSourceMissing::new(input));
        assert_eq!(r.kind, RefusalKind::Unsupported);
        assert!(r.message.as_str().contains(name), "{}", r.message);
    }
}

#[test]
fn state_kernel_still_admits_a_normal_document() {
    // Positive control: the remapped from_dataset path is not a blanket refusal.
    let s = LawState::parse(b"<urn:a> <urn:p> <urn:b> .\n", Dialect::NTriples, None)
        .expect("plain n-triples parse and canonicalize");
    assert!(s.id().starts_with("blake3:"));
}
