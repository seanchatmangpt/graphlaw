//! R03 cross-dialect canonical-identity court (V05 lane).
//!
//! Same RDF content serialized in different dialects must yield the identical
//! RDFC-1.0 + BLAKE3 canonical id (`LawState::from_dataset`), a named graph
//! must be distinguished from the default graph, blank-node relabeling must
//! not move identity, N3 must be refused as `Unsupported`, and the whole
//! court must be non-vacuous (a one-quad perturbation moves the id).
//!
//! Every `admit_or_skip` site is asserted to admit (empty skip ledger); a
//! refusal there fails the court rather than being skipped.
use std::collections::BTreeMap;

use graphlaw::dialect::{Dialect, RefusalKind};
use graphlaw::law::LawState;

/// Per-test pass/skip ledger. Skips are typed, never silent.
#[derive(Default)]
struct Ledger {
    pass: BTreeMap<&'static str, usize>,
    skip: BTreeMap<&'static str, String>,
}

impl Ledger {
    fn note_pass(&mut self, dialect: &'static str) {
        *self.pass.entry(dialect).or_insert(0) += 1;
    }
    fn note_skip(&mut self, dialect: &'static str, why: String) {
        self.skip.insert(dialect, why);
    }
}

/// Parse `text` as `dialect`; on refusal, record a typed skip and return None.
fn admit_or_skip(
    ledger: &mut Ledger,
    name: &'static str,
    text: &str,
    dialect: Dialect,
    what: &str,
) -> Option<LawState> {
    match LawState::parse(text.as_bytes(), dialect, None) {
        Ok(state) => {
            ledger.note_pass(name);
            Some(state)
        }
        Err(r) => {
            assert_eq!(
                r.kind,
                RefusalKind::Unsupported,
                "{what}: {dialect:?} refused with non-Unsupported kind ({:?}): {}",
                r.kind,
                r.message
            );
            ledger.note_skip(name, format!("{what}: {}", r.message));
            None
        }
    }
}

// ---------------------------------------------------------------- fixtures

/// Pure 3-triple graph (no blank nodes), same content in every dialect.
const PURE_TTL: &str = r#"@prefix ex: <http://example.org/> .
ex:alice ex:knows ex:bob .
ex:bob ex:knows ex:carol .
ex:carol ex:knows ex:alice .
"#;

const PURE_NT: &str = "<http://example.org/alice> <http://example.org/knows> <http://example.org/bob> .\n\
<http://example.org/bob> <http://example.org/knows> <http://example.org/carol> .\n\
<http://example.org/carol> <http://example.org/knows> <http://example.org/alice> .\n";

const PURE_RDFXML: &str = r#"<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:ex="http://example.org/">
  <rdf:Description rdf:about="http://example.org/alice">
    <ex:knows rdf:resource="http://example.org/bob"/>
  </rdf:Description>
  <rdf:Description rdf:about="http://example.org/bob">
    <ex:knows rdf:resource="http://example.org/carol"/>
  </rdf:Description>
  <rdf:Description rdf:about="http://example.org/carol">
    <ex:knows rdf:resource="http://example.org/alice"/>
  </rdf:Description>
</rdf:RDF>
"#;

const PURE_JSONLD: &str = r#"{
  "@context": {"ex": "http://example.org/"},
  "@graph": [
    {"@id": "ex:alice", "ex:knows": {"@id": "ex:bob"}},
    {"@id": "ex:bob", "ex:knows": {"@id": "ex:carol"}},
    {"@id": "ex:carol", "ex:knows": {"@id": "ex:alice"}}
  ]
}"#;

/// TriG default-graph form (no graph block): same three triples.
const PURE_TRIG: &str = r#"@prefix ex: <http://example.org/> .
ex:alice ex:knows ex:bob .
ex:bob ex:knows ex:carol .
ex:carol ex:knows ex:alice .
"#;

/// Same three triples as the pure graph, placed in one named graph.
const DATASET_TRIG: &str = r#"@prefix ex: <http://example.org/> .
ex:g {
  ex:alice ex:knows ex:bob .
  ex:bob ex:knows ex:carol .
  ex:carol ex:knows ex:alice .
}
"#;

const DATASET_NQ: &str = "<http://example.org/alice> <http://example.org/knows> <http://example.org/bob> <http://example.org/g> .\n\
<http://example.org/bob> <http://example.org/knows> <http://example.org/carol> <http://example.org/g> .\n\
<http://example.org/carol> <http://example.org/knows> <http://example.org/alice> <http://example.org/g> .\n";

/// Default-graph (no graph term) form of the same three triples.
const DEFAULT_GRAPH_NQ: &str = "<http://example.org/alice> <http://example.org/knows> <http://example.org/bob> .\n\
<http://example.org/bob> <http://example.org/knows> <http://example.org/carol> .\n\
<http://example.org/carol> <http://example.org/knows> <http://example.org/alice> .\n";

/// Blank-node cycle graph (isomorphic under relabeling).
const BNODE_NT: &str = "_:x <http://example.org/knows> _:y .\n\
_:y <http://example.org/knows> _:z .\n\
_:z <http://example.org/knows> _:x .\n";

const BNODE_NT_RELABELED: &str = "_:p <http://example.org/knows> _:q .\n\
_:q <http://example.org/knows> _:r .\n\
_:r <http://example.org/knows> _:p .\n";

// N3 (rule syntax, Eyeron-owned) — must be refused as Unsupported.
const N3_DOC: &str = r#"@prefix ex: <http://example.org/> .
{ ex:alice ex:knows ex:bob . } => { ex:bob ex:knows ex:alice . } .
"#;

// ------------------------------------------------------------------ courts

#[test]
fn graph_court_pure_graph_id_identical_across_dialects() {
    // REQUIRED set: every dialect must parse; a refusal fails with its text.
    let sources: Vec<(&'static str, &str, Dialect)> = vec![
        ("turtle", PURE_TTL, Dialect::Turtle),
        ("ntriples", PURE_NT, Dialect::NTriples),
        ("nquads", DEFAULT_GRAPH_NQ, Dialect::NQuads),
        ("trig", PURE_TRIG, Dialect::TriG),
        ("rdfxml", PURE_RDFXML, Dialect::RdfXml),
        ("jsonld", PURE_JSONLD, Dialect::JsonLd),
    ];
    let mut ids: Vec<(&'static str, String)> = Vec::new();
    for (name, text, dialect) in sources {
        let state = LawState::parse(text.as_bytes(), dialect, None).unwrap_or_else(|r| {
            panic!(
                "{name}: required dialect refused ({:?}): {}",
                r.kind, r.message
            )
        });
        assert_eq!(state.quad_count(), 3, "{name}: expected 3 quads");
        ids.push((name, state.id().to_string()));
    }
    let (first_name, first) = &ids[0];
    for (name, id) in &ids {
        assert_eq!(
            id, first,
            "{name} drifted from {first_name} on identical content"
        );
    }
}

const PURE_YAMLLD: &str = "\"@context\":\n  ex: http://example.org/\n\"@graph\":\n  - \"@id\": ex:alice\n    ex:knows: {\"@id\": ex:bob}\n  - \"@id\": ex:bob\n    ex:knows: {\"@id\": ex:carol}\n  - \"@id\": ex:carol\n    ex:knows: {\"@id\": ex:alice}\n";

const PURE_TRIX: &str = r#"<?xml version="1.0"?>
<TriX xmlns="http://www.w3.org/2004/03/trix/trix-1/">
  <graph>
    <triple><uri>http://example.org/alice</uri><uri>http://example.org/knows</uri><uri>http://example.org/bob</uri></triple>
    <triple><uri>http://example.org/bob</uri><uri>http://example.org/knows</uri><uri>http://example.org/carol</uri></triple>
    <triple><uri>http://example.org/carol</uri><uri>http://example.org/knows</uri><uri>http://example.org/alice</uri></triple>
  </graph>
</TriX>
"#;

const PURE_HEXT: &str = "[\"http://example.org/alice\", \"http://example.org/knows\", \"http://example.org/bob\", \"globalId\", \"\", \"\"]\n\
[\"http://example.org/bob\", \"http://example.org/knows\", \"http://example.org/carol\", \"globalId\", \"\", \"\"]\n\
[\"http://example.org/carol\", \"http://example.org/knows\", \"http://example.org/alice\", \"globalId\", \"\", \"\"]\n";

/// Additional required members. UNVERIFIED at authoring time (not run): if a
/// dialect genuinely refuses, this fails with the refusal text; re-pin that
/// dialect to its exact typed refusal rather than loosening to a skip.
#[test]
fn graph_court_extended_dialects_match_turtle_id() {
    let want = LawState::parse(PURE_TTL.as_bytes(), Dialect::Turtle, None)
        .expect("turtle baseline must parse")
        .id()
        .to_string();
    for (name, text, dialect) in [
        ("yamlld", PURE_YAMLLD, Dialect::YamlLd),
        ("trix", PURE_TRIX, Dialect::TriX),
        ("hextuples", PURE_HEXT, Dialect::HexTuples),
    ] {
        let state = LawState::parse(text.as_bytes(), dialect, None)
            .unwrap_or_else(|r| panic!("{name}: refused ({:?}): {}", r.kind, r.message));
        assert_eq!(state.quad_count(), 3, "{name}: expected 3 quads");
        assert_eq!(
            state.id().to_string(),
            want,
            "{name} id drifted from turtle"
        );
    }
}

#[test]
fn dataset_court_named_graph_id_matches_across_trig_and_nquads() {
    let mut ledger = Ledger::default();
    let trig = admit_or_skip(
        &mut ledger,
        "trig",
        DATASET_TRIG,
        Dialect::TriG,
        "dataset court",
    );
    let nq = admit_or_skip(
        &mut ledger,
        "nquads",
        DATASET_NQ,
        Dialect::NQuads,
        "dataset court",
    );
    eprintln!(
        "dataset-court receipt: passes={:?} skips={:?}",
        ledger.pass, ledger.skip
    );
    assert!(
        ledger.skip.is_empty(),
        "unexpected skips: {:?}",
        ledger.skip
    );
    match (trig, nq) {
        (Some(a), Some(b)) => {
            assert_eq!(a.quad_count(), 3, "trig named-graph quad count");
            assert_eq!(b.quad_count(), 3, "nquads named-graph quad count");
            assert_eq!(
                a.id(),
                b.id(),
                "same named-graph contents in trig vs nquads must share one id"
            );
        }
        (a, b) => panic!(
            "dataset court could not run: trig={:?} nquads={:?} (skips={:?})",
            a.is_some(),
            b.is_some(),
            ledger.skip
        ),
    }
}

#[test]
fn dataset_court_named_graph_differs_from_default_graph() {
    let named = LawState::parse(DATASET_NQ.as_bytes(), Dialect::NQuads, None)
        .expect("nquads named-graph fixture must parse");
    let default = LawState::parse(DEFAULT_GRAPH_NQ.as_bytes(), Dialect::NQuads, None)
        .expect("nquads default-graph fixture must parse");
    assert_ne!(
        named.id(),
        default.id(),
        "identical triples in a named graph vs the default graph MUST yield different ids"
    );
}

#[test]
fn blank_node_court_relabeling_and_cross_dialect_id() {
    // Relabeling within one dialect must not move identity.
    let a = LawState::parse(BNODE_NT.as_bytes(), Dialect::NQuads, None)
        .expect("bnode nquads fixture must parse");
    let b = LawState::parse(BNODE_NT_RELABELED.as_bytes(), Dialect::NQuads, None)
        .expect("relabeled bnode nquads fixture must parse");
    assert_eq!(
        a.id(),
        b.id(),
        "blank-node relabeling must not move identity"
    );

    // Cross-dialect: bnode graph parsed as NTriples vs NQuads (default graph)
    // must land on the same canonical id (extends canonical_abi bnode court).
    let mut ledger = Ledger::default();
    let nt = admit_or_skip(
        &mut ledger,
        "ntriples",
        BNODE_NT,
        Dialect::NTriples,
        "bnode cross-dialect court",
    );
    eprintln!(
        "bnode-court receipt: passes={:?} skips={:?}",
        ledger.pass, ledger.skip
    );
    let nt = nt.expect("ntriples bnode fixture must admit (probe: quads=3)");
    assert_eq!(
        a.id(),
        nt.id(),
        "bnode graph identity must not depend on triples-vs-quads surface dialect"
    );
    assert!(
        ledger.skip.is_empty(),
        "unexpected skips: {:?}",
        ledger.skip
    );
}

const BNODE_TTL: &str = "@prefix ex: <http://example.org/> .\n\
_:x ex:knows _:y .\n_:y ex:knows _:z .\n_:z ex:knows _:x .\n";

const BNODE_RDFXML: &str = r#"<?xml version="1.0"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:ex="http://example.org/">
  <rdf:Description rdf:nodeID="x"><ex:knows rdf:nodeID="y"/></rdf:Description>
  <rdf:Description rdf:nodeID="y"><ex:knows rdf:nodeID="z"/></rdf:Description>
  <rdf:Description rdf:nodeID="z"><ex:knows rdf:nodeID="x"/></rdf:Description>
</rdf:RDF>
"#;

/// Blank-node cycle plus a named graph holding a bnode-subject triple.
const BNODE_DATASET_NQ: &str = "_:x <http://example.org/knows> _:y .\n\
_:y <http://example.org/knows> _:z .\n\
_:z <http://example.org/knows> _:x .\n\
_:m <http://example.org/knows> <http://example.org/alice> <http://example.org/g> .\n";

/// Real `abi` convert (no mocks): NQuads text -> `to` dialect text.
fn abi_convert(text: &str, from: &str, to: &str) -> String {
    let resp = graphlaw::abi::call_json(&serde_json::json!({
        "op": "convert", "text": text, "dialect": from, "to": to
    }));
    assert_eq!(resp["ok"], true, "convert {from}->{to} refused: {resp}");
    resp["text"]
        .as_str()
        .unwrap_or_else(|| panic!("convert {from}->{to}: no text in {resp}"))
        .to_string()
}

#[test]
fn blank_node_court_handwritten_turtle_and_rdfxml_match_nquads() {
    let want = LawState::parse(BNODE_NT.as_bytes(), Dialect::NQuads, None)
        .expect("bnode nquads must parse")
        .id()
        .to_string();
    for (name, text, dialect) in [
        ("turtle", BNODE_TTL, Dialect::Turtle),
        ("rdfxml", BNODE_RDFXML, Dialect::RdfXml),
    ] {
        let s = LawState::parse(text.as_bytes(), dialect, None)
            .unwrap_or_else(|r| panic!("{name}: refused ({:?}): {}", r.kind, r.message));
        assert_eq!(s.quad_count(), 3, "{name}: expected 3 quads");
        assert_eq!(
            s.id().to_string(),
            want,
            "{name} bnode id drifted from nquads"
        );
    }
}

#[test]
fn blank_node_court_converted_dialects_share_canonical_id() {
    // Triples-only dialects get the bnode cycle; every dialect is produced by
    // real abi convert from the NQuads form, re-parsed, and compared.
    let want = LawState::parse(BNODE_NT.as_bytes(), Dialect::NQuads, None)
        .expect("bnode nquads must parse")
        .id()
        .to_string();
    for (name, dialect) in [
        ("turtle", Dialect::Turtle),
        ("rdfxml", Dialect::RdfXml),
        ("jsonld", Dialect::JsonLd),
        ("yamlld", Dialect::YamlLd),
        ("trix", Dialect::TriX),
        ("hextuples", Dialect::HexTuples),
    ] {
        let text = abi_convert(BNODE_NT, "nquads", name);
        let s = LawState::parse(text.as_bytes(), dialect, None)
            .unwrap_or_else(|r| panic!("{name}: reparse refused ({:?}): {}", r.kind, r.message));
        assert_eq!(s.quad_count(), 3, "{name}: expected 3 quads");
        assert_eq!(s.id().to_string(), want, "{name} bnode id drifted");
    }
}

#[test]
fn dataset_court_named_graph_and_bnode_across_all_dataset_dialects() {
    let base = LawState::parse(BNODE_DATASET_NQ.as_bytes(), Dialect::NQuads, None)
        .expect("bnode dataset nquads must parse");
    assert_eq!(base.quad_count(), 4, "dataset fixture quad count");
    let want = base.id().to_string();
    for (name, dialect) in [
        ("trig", Dialect::TriG),
        ("jsonld", Dialect::JsonLd),
        ("yamlld", Dialect::YamlLd),
        ("trix", Dialect::TriX),
        ("hextuples", Dialect::HexTuples),
    ] {
        let text = abi_convert(BNODE_DATASET_NQ, "nquads", name);
        let s = LawState::parse(text.as_bytes(), dialect, None)
            .unwrap_or_else(|r| panic!("{name}: reparse refused ({:?}): {}", r.kind, r.message));
        assert_eq!(s.quad_count(), 4, "{name}: named graph must survive");
        assert_eq!(s.id().to_string(), want, "{name} dataset id drifted");
    }
}

#[test]
fn n3_is_refused_unsupported_for_canonical() {
    let r = LawState::parse(N3_DOC.as_bytes(), Dialect::N3, None);
    let err = r.expect_err("N3 rule document must be refused by the canonical path");
    assert_eq!(
        err.kind,
        RefusalKind::Unsupported,
        "N3 refusal must be typed Unsupported, got {:?}: {}",
        err.kind,
        err.message
    );
}

#[test]
fn nonvacuity_one_quad_perturbation_moves_id() {
    let base = LawState::parse(DEFAULT_GRAPH_NQ.as_bytes(), Dialect::NQuads, None)
        .expect("base fixture must parse");
    let perturbed_text = DEFAULT_GRAPH_NQ.replace("example.org/carol", "example.org/mallory");
    let perturbed = LawState::parse(perturbed_text.as_bytes(), Dialect::NQuads, None)
        .expect("perturbed fixture must parse");
    assert_ne!(
        base.id(),
        perturbed.id(),
        "court is VACUOUS: a one-quad perturbation failed to move the canonical id"
    );
}
