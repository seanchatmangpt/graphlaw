#![cfg(feature = "abi")]
//! Identity courts for the non-dataset dialects (ShExC, ShExJ, Sparql, SqlRdf, N3)
//! across sniff / parse / canonical, plus two cross-form equivalences, all via
//! `graphlaw::abi::call_json`. Expectations derived from:
//! - `src/dialect/sniff.rs`: hint `shex|shexc` -> ShExC (wins over content), `sql` -> SqlRdf;
//!   brace blocks without hint -> `Ambiguous`; `"type":"Schema"` JSON -> ShExJ;
//!   SELECT-led text with WHERE -> Sparql; `=>` -> N3.
//! - `src/abi/ops/parse_convert.rs`: `parse` of a media-less dialect returns
//!   `{dialect, valid:true}`; SqlRdf (Turtle media) returns `{quads, id}`.
//! - `src/abi/ops/meta.rs::op_canonical` -> `LawState::parse` -> `parse_rdf`, which
//!   refuses media-less dialects as `Unsupported`; SqlRdf is Turtle-backed and succeeds.

use graphlaw::abi::call_json;
use serde_json::{Value, json};

const SHEXC: &str = "<http://e/S> { <http://e/p> . }\n";
const SHEXJ: &str = "{\"type\":\"Schema\",\"@context\":\"http://www.w3.org/ns/shex.jsonld\",\"shapes\":[{\"type\":\"Shape\",\"id\":\"http://e/S\",\"expression\":{\"type\":\"TripleConstraint\",\"predicate\":\"http://e/p\"}}]}";
const SPARQL: &str = "SELECT * WHERE { ?s ?p ?o }";
const N3: &str = "@prefix : <http://e/> .\n{ ?x :p :o } => { ?x :q :o } .\n";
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

/// (wire name, Debug dialect name, text, hint-free sniff result).
/// `Err(())` means the hint-free sniff is the typed `Ambiguous` refusal.
const CASES: &[(&str, &str, &str, Result<&str, ()>)] = &[
    ("shexc", "ShExC", SHEXC, Err(())),
    ("shexj", "ShExJ", SHEXJ, Ok("ShExJ")),
    ("sparql", "Sparql", SPARQL, Ok("Sparql")),
    ("sql", "SqlRdf", SQL, Ok("SqlRdf")),
    ("n3", "N3", N3, Ok("N3")),
];

fn ok(v: &Value, ctx: &str) {
    assert_eq!(v["ok"], json!(true), "{ctx}: {v}");
}

fn kind<'a>(v: &'a Value, ctx: &str) -> &'a str {
    assert_eq!(v["ok"], json!(false), "{ctx}: expected refusal, got {v}");
    v["error"]["kind"]
        .as_str()
        .unwrap_or_else(|| panic!("{ctx}: refusal has no kind: {v}"))
}

#[test]
fn sniff_without_hint_pins_exact_dialect_or_ambiguous() {
    for (name, dname, text, expect) in CASES {
        let s = call_json(&json!({"op":"sniff","text":text}));
        match expect {
            Ok(d) => {
                ok(&s, name);
                assert_eq!(s["dialect"], json!(d), "{name}: {s}");
                assert_eq!(s["dialect"], json!(dname), "{name}: {s}");
            }
            Err(()) => assert_eq!(kind(&s, name), "Ambiguous", "{name}: {s}"),
        }
    }
}

#[test]
fn sniff_with_hint_pins_exact_dialect() {
    // (hint, text, expected dialect)
    for (hint, text, want) in [
        ("shex", SHEXC, "ShExC"),
        ("shexc", SHEXC, "ShExC"),
        ("SHEXC", SHEXC, "ShExC"),
        ("sql", SQL, "SqlRdf"),
        // Hints with no route are ignored: content decides.
        ("shexj", SHEXJ, "ShExJ"),
        ("json", SHEXJ, "ShExJ"),
        ("rq", SPARQL, "Sparql"),
        ("n3", N3, "N3"),
        // `shex` is a tie-breaker that wins over content routing.
        ("shex", SPARQL, "ShExC"),
    ] {
        let s = call_json(&json!({"op":"sniff","text":text,"hint":hint}));
        ok(&s, hint);
        assert_eq!(s["dialect"], json!(want), "hint {hint}: {s}");
    }
}

#[test]
fn parse_ok_for_each_dialect_and_stable_for_sql() {
    for (name, dname, text, _) in CASES {
        let p = call_json(&json!({"op":"parse","dialect":name,"text":text}));
        ok(&p, name);
        assert_eq!(p["dialect"], json!(dname), "{name}: {p}");
        if *name == "sql" {
            assert!(p["quads"].as_u64().unwrap_or(0) > 1, "{p}");
            let again = call_json(&json!({"op":"parse","dialect":name,"text":text}));
            assert_eq!(again["id"], p["id"], "sql parse id unstable");
        } else {
            assert_eq!(p["valid"], json!(true), "{name}: {p}");
        }
    }
    // Hint-routed parse (no explicit dialect) lands on the same dialect.
    let p = call_json(&json!({"op":"parse","text":SHEXC,"hint":"shex"}));
    ok(&p, "shex hint parse");
    assert_eq!(p["dialect"], json!("ShExC"), "{p}");
}

#[test]
fn bad_samples_are_typed_engine_rejections() {
    for (name, text) in [
        ("shexc", "<http://e/S> { <http://e/p"),
        ("shexj", "{\"type\":"),
        ("sparql", "SELECT * WHERE { ?s ?p"),
        ("n3", "@prefix : <http://e/> . :s :p"),
    ] {
        let p = call_json(&json!({"op":"parse","dialect":name,"text":text}));
        assert_eq!(kind(&p, name), "EngineRejected", "{name}: {p}");
    }
}

#[test]
fn canonical_is_unsupported_for_medialess_dialects_and_stable_for_sql() {
    for (name, _, text, _) in CASES {
        let c1 = call_json(&json!({"op":"canonical","data":{"dialect":name,"text":text}}));
        if *name == "sql" {
            ok(&c1, name);
            let id = c1["id"].as_str().expect("canonical id");
            assert!(id.starts_with("blake3:"), "{c1}");
            let c2 = call_json(&json!({"op":"canonical","data":{"dialect":name,"text":text}}));
            assert_eq!(c1["id"], c2["id"], "sql canonical id unstable");
            assert_eq!(c1["nquads"], c2["nquads"], "sql canonical nquads unstable");
            let p = call_json(&json!({"op":"parse","dialect":name,"text":text}));
            assert_eq!(p["id"], c1["id"], "sql parse id != canonical id");
        } else {
            assert_eq!(kind(&c1, name), "Unsupported", "{name}: {c1}");
            let c2 = call_json(&json!({"op":"canonical","data":{"dialect":name,"text":text}}));
            assert_eq!(c1, c2, "{name}: refusal unstable across repeats");
        }
    }
}

#[test]
fn shexc_and_shexj_forms_give_the_same_validation_verdict() {
    let data = "<http://e/a> <http://e/p> \"1\" .\n<http://e/b> <http://e/q> \"1\" .\n";
    let map = "<http://e/a>@<http://e/S>, <http://e/b>@<http://e/S>";
    let run = |schema: &str, sd: &str| {
        call_json(&json!({
            "op":"shex",
            "data":{"text":data,"dialect":"ntriples"},
            "schema":schema,
            "schema_dialect":sd,
            "map":map,
        }))
    };
    let c = run(SHEXC, "shexc");
    let j = run(SHEXJ, "shexj");
    ok(&c, "shexc");
    ok(&j, "shexj");
    assert_eq!(c["conforms"], json!(false), "b lacks p: {c}");
    assert_eq!(c["conforms"], j["conforms"], "verdict differs: {c} vs {j}");
    let view = |v: &Value| -> Vec<(Value, Value)> {
        v["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .map(|e| (e["node"].clone(), e["status"].clone()))
            .collect()
    };
    let (cv, jv) = (view(&c), view(&j));
    assert_eq!(cv.len(), 2, "{c}");
    assert_eq!(cv, jv, "per-node status differs: {c} vs {j}");
    let statuses: Vec<String> = cv.iter().map(|(_, s)| s.to_string()).collect();
    assert_ne!(statuses[0], statuses[1], "a and b must differ: {c}");
}

#[test]
fn sparql_via_hint_routed_data_matches_explicit_dialect_rows() {
    // TriG-shaped data is Ambiguous without a hint; with `hint:trig` it routes to
    // TriG exactly like an explicit `dialect:trig`.
    let data = "{ <http://e/s> <http://e/p> \"o\" . <http://e/s2> <http://e/p> \"o2\" . }\n";
    let query = "SELECT ?s ?o WHERE { ?s <http://e/p> ?o } ORDER BY ?o";
    let bare = call_json(&json!({"op":"sparql","query":query,"data":{"text":data}}));
    assert_eq!(kind(&bare, "unhinted trig data"), "Ambiguous", "{bare}");

    let hinted =
        call_json(&json!({"op":"sparql","query":query,"data":{"text":data,"hint":"trig"}}));
    let explicit =
        call_json(&json!({"op":"sparql","query":query,"data":{"text":data,"dialect":"trig"}}));
    ok(&hinted, "hinted");
    ok(&explicit, "explicit");
    assert_eq!(hinted["kind"], json!("solutions"), "{hinted}");
    assert_eq!(hinted["rows"].as_array().map(Vec::len), Some(2), "{hinted}");
    assert_eq!(hinted["rows"], explicit["rows"], "rows differ");
    assert_eq!(
        hinted["variables"], explicit["variables"],
        "variables differ"
    );

    // The query text itself sniffs to Sparql and parses under that dialect.
    let s = call_json(&json!({"op":"sniff","text":query}));
    ok(&s, "query sniff");
    assert_eq!(s["dialect"], json!("Sparql"), "{s}");
    let p = call_json(&json!({"op":"parse","text":query}));
    ok(&p, "query parse");
    assert_eq!(p["dialect"], json!("Sparql"), "{p}");
}
