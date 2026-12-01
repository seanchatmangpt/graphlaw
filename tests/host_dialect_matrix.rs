//! Host dialect matrix: every wire dialect is driven through `abi::call` on
//! the host (non-wasm). Dataset dialects must agree on quad count and
//! canonical id; non-dataset dialects must sniff, validate, and refuse a bad
//! sample with a typed refusal. No skips.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const DATASET: &[(&str, &str, &str)] = &[
    (
        "turtle",
        "Turtle",
        "<http://e/s> <http://e/p> \"o\" .\n",
    ),
    (
        "trig",
        "TriG",
        "{ <http://e/s> <http://e/p> \"o\" . }\n",
    ),
    (
        "ntriples",
        "NTriples",
        "<http://e/s> <http://e/p> \"o\" .\n",
    ),
    (
        "nquads",
        "NQuads",
        "<http://e/s> <http://e/p> \"o\" .\n",
    ),
    (
        "rdfxml",
        "RdfXml",
        "<?xml version=\"1.0\"?>\n<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"http://e/s\"><p xmlns=\"http://e/\">o</p></rdf:Description></rdf:RDF>\n",
    ),
    (
        "jsonld",
        "JsonLd",
        "{\"@id\":\"http://e/s\",\"http://e/p\":\"o\"}",
    ),
    (
        "yamlld",
        "YamlLd",
        "\"@id\": http://e/s\nhttp://e/p: o\n",
    ),
    (
        "trix",
        "TriX",
        "<TriX xmlns=\"http://www.w3.org/2004/03/trix/trix-1/\"><graph><triple><uri>http://e/s</uri><uri>http://e/p</uri><plainLiteral>o</plainLiteral></triple></graph></TriX>",
    ),
    (
        "hextuples",
        "HexTuples",
        "[\"http://e/s\",\"http://e/p\",\"o\",\"http://www.w3.org/2001/XMLSchema#string\",\"\",\"\"]\n",
    ),
];

const BAD: &[(&str, &str)] = &[
    ("turtle", "<http://e/s> <http://e/p"),
    ("trig", "{ <http://e/s> <http://e/p"),
    ("ntriples", "<http://e/s> <http://e/p>"),
    ("nquads", "<http://e/s> <http://e/p>"),
    ("rdfxml", "<rdf:RDF"),
    ("jsonld", "{\"@id\":"),
    ("yamlld", "a: [unclosed"),
    ("trix", "<TriX"),
    ("hextuples", "[\"only\",\"two\"]"),
    ("n3", "@prefix : <http://e/> . :s :p"),
    ("shexc", "<http://e/S> { <http://e/p"),
    ("shexj", "{\"type\":"),
    ("sparql", "SELECT * WHERE { ?s ?p"),
    ("sql", "@prefix sql: <http://graphlaw.org/sql#> . <http://e/q> a sql:SelectStatement ."),
];

const N3: &str = "@prefix : <http://e/> .\n{ ?x :p :o } => { ?x :q :o } .\n";
const SHEXC: &str = "<http://e/S> { <http://e/p> . }\n";
const SHEXJ: &str = "{\"type\":\"Schema\",\"@context\":\"http://www.w3.org/ns/shex.jsonld\",\"shapes\":[{\"type\":\"Shape\",\"id\":\"http://e/S\",\"expression\":{\"type\":\"TripleConstraint\",\"predicate\":\"http://e/p\"}}]}";
const SPARQL: &str = "SELECT * WHERE { ?s ?p ?o }";
const SQL: &str = r#"
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
@prefix ex:  <http://example.org/queries#> .
ex:Q a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "telemetry_events" ] ;
    sql:selectList ( [ sql:columnName "batch_id" ] ) ;
    sql:whereClause [
        sql:operator sql:GreaterThan ;
        sql:leftOperand [ sql:columnName "latency_ms" ] ;
        sql:rightOperand [ sql:literalValue "400"^^xsd:integer ]
    ] .
"#;

fn ok(v: &Value, ctx: &str) {
    assert_eq!(v["ok"], json!(true), "{ctx}: {v}");
}

fn refused(v: &Value, ctx: &str) {
    assert_eq!(v["ok"], json!(false), "{ctx}: expected refusal, got {v}");
    assert!(
        v["error"]["kind"].is_string() && v["error"]["message"].is_string(),
        "{ctx}: refusal not typed: {v}"
    );
}

#[test]
fn dataset_dialects_parse_agree_on_counts_and_canonical_id() {
    let mut ids = Vec::new();
    for (name, dname, text) in DATASET {
        let p = call_json(&json!({"op":"parse","dialect":name,"text":text}));
        ok(&p, name);
        assert_eq!(p["dialect"], json!(dname), "{name}: {p}");
        assert_eq!(p["quads"], json!(1), "{name}: {p}");
        let c = call_json(&json!({"op":"canonical","data":{"dialect":name,"text":text}}));
        ok(&c, name);
        assert_eq!(c["id"], p["id"], "{name}: canonical id != parse id");
        assert_eq!(c["quads"], json!(1), "{name}: {c}");
        ids.push(((*name).to_string(), c["id"].clone(), c["nquads"].clone()));
    }
    for (name, id, nq) in &ids {
        assert_eq!(id, &ids[0].1, "{name}: canonical id differs from turtle");
        assert_eq!(nq, &ids[0].2, "{name}: canonical nquads differ from turtle");
    }
}

/// Hint-less sniff samples, each unambiguous for its dialect. Derived from
/// `src/dialect/sniff.rs`:
/// - TriG (`{` block) and ShExC are brace-delimited: without a `trig`/`shex`
///   hint the sniffer refuses `Ambiguous`; they are covered by the hinted test.
/// - YamlLd has no content or hint route in `sniff`; it is selected only by
///   an explicit `dialect` on parse, so it is not in this table.
/// - Turtle needs a `@prefix`/`@base` declaration, else an all-absolute-IRI
///   line is N-Triples; N-Quads needs a 4-term line (the 3-term DATASET
///   sample is N-Triples).
const SNIFF_NO_HINT: &[(&str, &str)] = &[
    ("Turtle", "@prefix e: <http://e/> .\ne:s e:p \"o\" .\n"),
    ("NTriples", "<http://e/s> <http://e/p> \"o\" .\n"),
    ("NQuads", "<http://e/s> <http://e/p> \"o\" <http://e/g> .\n"),
    ("RdfXml", DATASET[4].2),
    ("JsonLd", DATASET[5].2),
    ("TriX", DATASET[7].2),
    ("HexTuples", DATASET[8].2),
    ("N3", N3),
    ("ShExJ", SHEXJ),
    ("Sparql", SPARQL),
    ("SqlRdf", SQL),
];

#[test]
fn unambiguous_samples_sniff_to_their_own_name_without_a_hint() {
    for (dname, text) in SNIFF_NO_HINT {
        let s = call_json(&json!({"op":"sniff","text":text}));
        ok(&s, dname);
        assert_eq!(s["dialect"], json!(dname), "{dname}: {s}");
    }
}

#[test]
fn hint_required_dialects_sniff_with_their_hint_and_refuse_without() {
    for (hint, dname, text) in [
        ("trig", "TriG", DATASET[1].2),
        ("shexc", "ShExC", SHEXC),
    ] {
        let s = call_json(&json!({"op":"sniff","text":text,"hint":hint}));
        ok(&s, hint);
        assert_eq!(s["dialect"], json!(dname), "{hint}: {s}");
        let bare = call_json(&json!({"op":"sniff","text":text}));
        refused(&bare, hint);
    }
}

#[test]
fn yamlld_is_hint_only_in_sniff() {
    let text = DATASET[6].2;
    for hint in ["yamlld", "yaml-ld", "YAMLLD"] {
        let s = call_json(&json!({"op":"sniff","text":text,"hint":hint}));
        ok(&s, hint);
        assert_eq!(s["dialect"], json!("YamlLd"), "{hint}: {s}");
    }
    // No content route: the hint-less sample skeletonises to a Turtle-shaped
    // document (no directive, not line-based) and routes Turtle.
    let bare = call_json(&json!({"op":"sniff","text":text}));
    ok(&bare, "yamlld bare");
    assert_eq!(bare["dialect"], json!("Turtle"), "bare: {bare}");
    // Explicit dialect still parses to one quad.
    let p = call_json(&json!({"op":"parse","dialect":"yamlld","text":text}));
    ok(&p, "yamlld parse");
    assert_eq!(p["quads"], json!(1), "{p}");
}

#[test]
fn dataset_dialects_convert_to_every_dataset_dialect_with_stable_id() {
    let base = call_json(&json!({"op":"parse","dialect":"turtle","text":DATASET[0].2}));
    ok(&base, "turtle");
    for (from, _, text) in DATASET {
        for (to, _, _) in DATASET {
            let c = call_json(&json!({"op":"convert","dialect":from,"text":text,"to":to}));
            ok(&c, &format!("{from}->{to}"));
            assert_eq!(c["id"], base["id"], "{from}->{to}: id drift");
            // Round trip: the converted text parses back to the same id.
            let back = call_json(
                &json!({"op":"parse","dialect":to,"text":c["text"].as_str().expect("convert returns text")}),
            );
            ok(&back, &format!("{to} reparse"));
            assert_eq!(back["id"], base["id"], "{from}->{to} reparse id drift");
        }
    }
}

/// Derived from `op_convert` (src/abi/ops/parse_convert.rs): a `to` without a
/// media type is refused by `bad(..)` (kind Unsupported, "RDF dialect"); a
/// `from` of N3 is refused by `LawState::parse` as Unsupported (see
/// canonical_cross_dialect.rs).
#[test]
fn convert_to_or_from_non_dataset_dialects_is_refused_unsupported() {
    for to in ["n3", "shexc", "shexj", "sparql"] {
        let c = call_json(&json!({"op":"convert","dialect":"turtle","text":DATASET[0].2,"to":to}));
        refused(&c, &format!("turtle->{to}"));
        assert_eq!(c["error"]["kind"], json!("Unsupported"), "turtle->{to}: {c}");
        let msg = c["error"]["message"].as_str().expect("refusal message");
        assert!(msg.contains("RDF dialect"), "turtle->{to}: {c}");
    }
    let c = call_json(&json!({"op":"convert","dialect":"n3","text":N3,"to":"turtle"}));
    refused(&c, "n3->turtle");
    assert_eq!(c["error"]["kind"], json!("Unsupported"), "n3->turtle: {c}");
}

#[test]
fn non_dataset_dialects_validate_and_sniff() {
    for (name, dname, text) in [
        ("n3", "N3", N3),
        ("shexc", "ShExC", SHEXC),
        ("shexj", "ShExJ", SHEXJ),
        ("sparql", "Sparql", SPARQL),
    ] {
        let p = call_json(&json!({"op":"parse","dialect":name,"text":text}));
        ok(&p, name);
        assert_eq!(p["dialect"], json!(dname), "{name}: {p}");
        assert_eq!(p["valid"], json!(true), "{name}: {p}");
        // Brace-delimited ShExC is Ambiguous without a hint (sniff.rs); the
        // refusal without a hint is pinned in the hint-required test.
        let s = if name == "shexc" {
            call_json(&json!({"op":"sniff","text":text,"hint":"shexc"}))
        } else {
            call_json(&json!({"op":"sniff","text":text}))
        };
        ok(&s, name);
        assert_eq!(s["dialect"], json!(dname), "{name}: sniff {s}");
    }
}

#[test]
fn sql_dialect_parses_sniffs_and_shares_canonical_surface() {
    let p = call_json(&json!({"op":"parse","dialect":"sql","text":SQL}));
    ok(&p, "sql");
    assert_eq!(p["dialect"], json!("SqlRdf"));
    assert!(p["quads"].as_u64().unwrap_or(0) > 1, "{p}");
    let s = call_json(&json!({"op":"sniff","text":SQL}));
    ok(&s, "sql sniff");
    assert_eq!(s["dialect"], json!("SqlRdf"));
    let c = call_json(&json!({"op":"canonical","data":{"dialect":"sql","text":SQL}}));
    ok(&c, "sql canonical");
    assert_eq!(c["id"], p["id"]);
    // Same text as plain Turtle yields the same graph id.
    let t = call_json(&json!({"op":"parse","dialect":"turtle","text":SQL}));
    ok(&t, "sql as turtle");
    assert_eq!(t["id"], p["id"]);
}

#[test]
fn every_dialect_refuses_a_bad_sample_with_a_typed_refusal() {
    assert_eq!(BAD.len(), 14);
    for (name, text) in BAD {
        let p = call_json(&json!({"op":"parse","dialect":name,"text":text}));
        refused(&p, name);
        // Derived from `From<ParseRefusal> for Refusal` (src/dialect.rs): every
        // BAD sample is a Syntax-class parse failure (purrdf diagnostic, n3,
        // sparql, shex, or sql_ast compile error), none is a formula, remote
        // context, limit, or non-UTF-8 input, so all map to EngineRejected.
        assert_eq!(p["error"]["kind"], json!("EngineRejected"), "{name}: {p}");
    }
}

#[test]
fn bare_sniff_refusal_for_brace_delimited_dialects_is_ambiguous() {
    for text in [DATASET[1].2, SHEXC] {
        let bare = call_json(&json!({"op":"sniff","text":text}));
        refused(&bare, "bare sniff");
        assert_eq!(bare["error"]["kind"], json!("Ambiguous"), "{bare}");
    }
}

#[test]
fn sql_and_n3_parse_report_valid_and_agree_with_sniff() {
    let n3 = call_json(&json!({"op":"parse","dialect":"n3","text":N3}));
    ok(&n3, "n3");
    assert_eq!(n3["valid"], json!(true), "{n3}");
    let n3s = call_json(&json!({"op":"sniff","text":N3}));
    ok(&n3s, "n3 sniff");
    assert_eq!(n3s["dialect"], n3["dialect"], "{n3s} vs {n3}");
    let sql = call_json(&json!({"op":"parse","dialect":"sql","text":SQL}));
    ok(&sql, "sql");
    let sqls = call_json(&json!({"op":"sniff","text":SQL}));
    ok(&sqls, "sql sniff");
    assert_eq!(sqls["dialect"], sql["dialect"], "{sqls} vs {sql}");
}

/// Named graph + blank node, authored once as N-Quads, serialized into every
/// dataset dialect by the real serializer, reparsed. Graph-capable targets
/// must preserve the RDFC canonical id (blank-node labels are normalised).
const NAMED_BNODE: &str =
    "_:b <http://e/p> \"o\" <http://e/g> .\n_:b <http://e/q> <http://e/o> <http://e/g> .\n";

#[test]
fn named_graph_and_blank_node_round_trip_across_dataset_dialects() {
    let base = call_json(&json!({"op":"parse","dialect":"nquads","text":NAMED_BNODE}));
    ok(&base, "nquads fixture");
    assert_eq!(base["quads"], json!(2), "{base}");
    for (to, _, _) in DATASET {
        let c = call_json(&json!({"op":"convert","dialect":"nquads","text":NAMED_BNODE,"to":to}));
        ok(&c, &format!("nquads->{to}"));
        assert_eq!(c["id"], base["id"], "nquads->{to}: source id drift");
        let back = call_json(
            &json!({"op":"parse","dialect":to,"text":c["text"].as_str().expect("convert returns text")}),
        );
        ok(&back, &format!("{to} reparse"));
        if ["trig", "nquads", "jsonld", "trix", "hextuples", "yamlld"].contains(to) {
            assert_eq!(back["quads"], json!(2), "{to}: {back}");
            assert_eq!(back["id"], base["id"], "{to}: named-graph/bnode id drift");
        }
    }
}
