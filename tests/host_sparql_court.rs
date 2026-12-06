#![cfg(feature = "abi")]
//! Host SPARQL + ShEx courts through `graphlaw::abi::call_json` on a real loaded dataset.
//! Every call is bounded by a 5s deadline check (observed after return; no sleeps).

use graphlaw::abi::call_json;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const DATA: &str = r#"
<urn:a> <urn:knows> <urn:b> .
<urn:b> <urn:knows> <urn:c> .
<urn:c> <urn:knows> <urn:d> .
<urn:a> <urn:name> "Alice" .
<urn:b> <urn:name> "Bob" .
<urn:c> <urn:age> "30"^^<http://www.w3.org/2001/XMLSchema#integer> .
"#;

fn data() -> Value {
    json!({"text": DATA, "dialect": "ntriples"})
}

fn q(query: &str) -> Value {
    let t = Instant::now();
    let r = call_json(&json!({"op": "sparql", "data": data(), "query": query}));
    assert!(
        t.elapsed() < Duration::from_secs(5),
        "deadline exceeded: {query}"
    );
    r
}

fn payload(r: &Value) -> &Value {
    r.get("result").or_else(|| r.get("value")).unwrap_or(r)
}

fn rows(r: &Value) -> usize {
    assert_eq!(r["ok"], true, "{r}");
    payload(r)["rows"].as_array().map_or(usize::MAX, Vec::len)
}

#[test]
fn select_rows() {
    let r = q("SELECT ?s ?n WHERE { ?s <urn:name> ?n }");
    assert_eq!(rows(&r), 2, "{r}");
}

#[test]
fn construct_nquads() {
    let r = q("CONSTRUCT { ?s <urn:label> ?n } WHERE { ?s <urn:name> ?n }");
    assert_eq!(r["ok"], true, "{r}");
    let p = payload(&r);
    assert_eq!(p["kind"], "graph", "{r}");
    assert_eq!(p["quads"], 2, "{r}");
    let mut lines: Vec<&str> = p["nquads"].as_str().unwrap().lines().collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        vec![
            r#"<urn:a> <urn:label> "Alice" ."#,
            r#"<urn:b> <urn:label> "Bob" ."#
        ],
        "{r}"
    );
}

#[test]
fn ask() {
    assert_eq!(q("ASK { <urn:a> <urn:knows> <urn:b> }")["value"], true);
    assert_eq!(q("ASK { <urn:d> <urn:knows> <urn:a> }")["value"], false);
}

#[test]
fn describe() {
    let r = q("DESCRIBE <urn:a>");
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(payload(&r)["kind"], "graph", "{r}");
    let p = payload(&r);
    let nq = p["nquads"].as_str().unwrap();
    assert_eq!(
        p["quads"].as_u64().unwrap() as usize,
        nq.lines().count(),
        "{r}"
    );
    assert!(
        nq.lines().any(|l| l == "<urn:a> <urn:knows> <urn:b> ."),
        "{r}"
    );
    assert!(
        nq.lines().any(|l| l == r#"<urn:a> <urn:name> "Alice" ."#),
        "{r}"
    );
}

#[test]
fn property_paths() {
    assert_eq!(rows(&q("SELECT ?x WHERE { <urn:a> <urn:knows>+ ?x }")), 3);
    assert_eq!(rows(&q("SELECT ?x WHERE { <urn:a> <urn:knows>* ?x }")), 4);
    assert_eq!(rows(&q("SELECT ?x WHERE { <urn:a> <urn:knows>? ?x }")), 2);
}

#[test]
fn optional_union_filter() {
    assert_eq!(
        rows(&q(
            "SELECT ?s ?n WHERE { ?s <urn:knows> ?o OPTIONAL { ?s <urn:name> ?n } }"
        )),
        3
    );
    assert_eq!(
        rows(&q(
            "SELECT ?s WHERE { { ?s <urn:name> ?n } UNION { ?s <urn:age> ?n } }"
        )),
        3
    );
    assert_eq!(
        rows(&q(
            "SELECT ?s WHERE { ?s <urn:name> ?n FILTER(?n = \"Bob\") }"
        )),
        1
    );
}

/// op_sparql maps every engine error through `Refusal::engine(Dialect::Sparql, _)`,
/// so kind is always EngineRejected, engine PurRdf, dialect Sparql (abi::refusal_json
/// emits only kind/engine/dialect/message[/details]; there is no `field` key).
fn assert_typed_refusal(r: &Value, kind: &str) {
    assert_eq!(r["ok"], false, "{r}");
    let e = &r["error"];
    assert_eq!(e["kind"], kind, "{r}");
    assert_eq!(e["dialect"], "Sparql", "{r}");
    assert_eq!(e["engine"], "PurRdf", "{r}");
    assert!(
        e["message"].as_str().is_some_and(|m| !m.is_empty()),
        "empty message: {r}"
    );
    assert!(e.get("details").is_none(), "unexpected details: {r}");
}

#[test]
fn service_is_typed_refusal() {
    assert_typed_refusal(
        &q("SELECT * WHERE { SERVICE <http://127.0.0.1:1/sparql> { ?s ?p ?o } }"),
        "EngineRejected",
    );
}

#[test]
fn update_is_typed_refusal() {
    assert_typed_refusal(
        &q("INSERT DATA { <urn:x> <urn:p> <urn:y> }"),
        "EngineRejected",
    );
    assert_typed_refusal(&q("DELETE WHERE { ?s <urn:knows> ?o }"), "EngineRejected");
}

// ---- extended SPARQL 1.1 surface -------------------------------------------------
// Each call runs on a worker thread with recv_timeout(5s); a panic in the engine
// disconnects the channel and fails the test (never silently passes).

fn run_with(data: Value, query: String) -> Value {
    let (tx, rx) = std::sync::mpsc::channel();
    let q2 = query.clone();
    std::thread::spawn(move || {
        let _ = tx.send(call_json(
            &json!({"op": "sparql", "data": data, "query": q2}),
        ));
    });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(v) => v,
        Err(e) => panic!(
            "deadline/panic ({e:?}) for query prefix: {}",
            &query[..query.len().min(80)]
        ),
    }
}

fn run(query: &str) -> Value {
    run_with(data(), query.to_string())
}

fn n(query: &str) -> usize {
    rows(&run(query))
}

#[test]
fn aggregates() {
    assert_eq!(n("SELECT (COUNT(*) AS ?c) WHERE { ?s ?p ?o }"), 1);
    assert_eq!(n("SELECT (SUM(?a) AS ?t) WHERE { ?s <urn:age> ?a }"), 1);
    assert_eq!(
        n("SELECT ?s (COUNT(?o) AS ?c) WHERE { ?s <urn:knows> ?o } GROUP BY ?s"),
        3
    );
    assert_eq!(
        n("SELECT ?p (COUNT(*) AS ?c) WHERE { ?s ?p ?o } GROUP BY ?p"),
        3
    );
    assert_eq!(
        n("SELECT ?p WHERE { ?s ?p ?o } GROUP BY ?p HAVING (COUNT(*) > 2)"),
        1 // only urn:knows has 3
    );
}

#[test]
fn subquery_bind_values() {
    assert_eq!(
        n("SELECT ?s WHERE { { SELECT ?s WHERE { ?s <urn:name> ?n } } }"),
        2
    );
    assert_eq!(
        n("SELECT ?s ?x WHERE { ?s <urn:name> ?n BIND(1 AS ?x) }"),
        2
    );
    assert_eq!(
        n("SELECT ?s WHERE { VALUES ?s { <urn:a> <urn:c> } ?s <urn:knows> ?o }"),
        2
    );
}

#[test]
fn minus_and_exists() {
    assert_eq!(
        n("SELECT ?s WHERE { ?s <urn:knows> ?o MINUS { ?s <urn:name> ?n } }"),
        1
    );
    assert_eq!(
        n("SELECT ?s WHERE { ?s <urn:knows> ?o FILTER NOT EXISTS { ?s <urn:name> ?n } }"),
        1
    );
    assert_eq!(
        n("SELECT ?s WHERE { ?s <urn:knows> ?o FILTER EXISTS { ?s <urn:name> ?n } }"),
        2
    );
}

#[test]
fn order_limit_offset_distinct() {
    let base = "SELECT ?s ?o WHERE { ?s <urn:knows> ?o } ORDER BY ?s";
    assert_eq!(n(&format!("{base} LIMIT 2")), 2);
    assert_eq!(n(&format!("{base} OFFSET 2")), 1);
    assert_eq!(n(&format!("{base} OFFSET 5")), 0);
    assert_eq!(n("SELECT ?p WHERE { ?s ?p ?o }"), 6);
    assert_eq!(n("SELECT DISTINCT ?p WHERE { ?s ?p ?o }"), 3);
}

#[test]
fn builtin_functions() {
    assert_eq!(
        n("SELECT ?s WHERE { ?s <urn:name> ?n FILTER(STRLEN(?n) = 3) }"),
        1
    );
    assert_eq!(
        n("SELECT ?s WHERE { ?s <urn:name> ?n FILTER(REGEX(?n, \"^A\")) }"),
        1
    );
    assert_eq!(
        n("SELECT ?s WHERE { ?s <urn:name> ?n FILTER(LANG(?n) = \"\") }"),
        2
    );
    assert_eq!(
        n(
            "SELECT ?s WHERE { ?s <urn:age> ?a FILTER(DATATYPE(?a) = <http://www.w3.org/2001/XMLSchema#integer>) }"
        ),
        1
    );
    assert_eq!(
        n("SELECT ?s WHERE { ?s <urn:age> ?a FILTER(ABS(?a - 40) = 10) }"),
        1
    );
    assert_eq!(
        n(
            "SELECT ?m WHERE { ?s <urn:name> ?n BIND(CONCAT(?n, \"!\") AS ?m) FILTER(?m = \"Bob!\") }"
        ),
        1
    );
    assert_eq!(
        n("SELECT ?s WHERE { ?s <urn:knows> ?o FILTER(STR(?s) = \"urn:a\") }"),
        1
    );
}

#[test]
fn property_path_alt_inverse_negated() {
    assert_eq!(n("SELECT ?x WHERE { ?s <urn:knows>|<urn:name> ?x }"), 5);
    assert_eq!(n("SELECT ?x WHERE { <urn:b> ^<urn:knows> ?x }"), 1);
    assert_eq!(n("SELECT ?x WHERE { ?s !<urn:knows> ?x }"), 3);
    assert_eq!(
        n("SELECT ?x WHERE { <urn:a> <urn:knows>/<urn:knows> ?x }"),
        1
    );
}

const TRIG: &str = r#"
<urn:s> <urn:p> "d" .
<urn:g1> { <urn:s> <urn:p> "g1" . }
<urn:g2> { <urn:s> <urn:p> "g2a" . <urn:s> <urn:q> "g2b" . }
"#;

fn trig(query: &str) -> Value {
    run_with(json!({"text": TRIG, "dialect": "trig"}), query.to_string())
}

#[test]
fn named_graphs() {
    let r = trig("SELECT ?g ?o WHERE { GRAPH ?g { <urn:s> ?p ?o } }");
    assert_eq!(rows(&r), 3, "{r}");
    let r = trig("SELECT ?o WHERE { GRAPH <urn:g2> { ?s ?p ?o } }");
    assert_eq!(rows(&r), 2, "{r}");
    let r = trig("SELECT ?o FROM <urn:g1> WHERE { ?s ?p ?o }");
    assert_eq!(rows(&r), 1, "{r}");
    let r = trig("SELECT ?g FROM NAMED <urn:g1> WHERE { GRAPH ?g { ?s ?p ?o } }");
    assert_eq!(rows(&r), 1, "{r}");
}

#[test]
fn malformed_queries_refuse_typed() {
    for bad in [
        "SELEKT * WHERE { ?s ?p ?o }",
        "SELECT * WHERE { ?s ?p",
        "SELECT * WHERE { ?s ?p ?o ",
        "SELECT ?x WHERE { ?s <urn:p ?o }",
        "",
        "}}}}",
        "SELECT * WHERE { FILTER( }",
    ] {
        assert_typed_refusal(&run(bad), "EngineRejected");
    }
}

#[test]
fn deep_nesting_bounded() {
    let deep = format!(
        "SELECT * WHERE {{ {}?s ?p ?o{} }}",
        "{ ".repeat(200),
        " }".repeat(200)
    );
    assert_eq!(rows(&run(&deep)), 6);
    let parens = format!(
        "SELECT * WHERE {{ ?s ?p ?o FILTER({}true{}) }}",
        "(".repeat(200),
        ")".repeat(200)
    );
    assert_eq!(rows(&run(&parens)), 6);
    let union = format!(
        "SELECT * WHERE {{ {} }}",
        vec!["{ ?s <urn:name> ?n }"; 10_000].join(" UNION ")
    );
    assert_eq!(rows(&run(&union)), 20_000);
}

const SHEXC: &str = "PREFIX u: <urn:>\nu:P { u:name . }";
const SHEXJ: &str = r#"{"type":"Schema","shapes":[{"type":"Shape","id":"urn:P","expression":{"type":"TripleConstraint","predicate":"urn:name"}}]}"#;

fn shex(schema: &str, dialect: &str, map: &str) -> Value {
    let t = Instant::now();
    let r = call_json(&json!({"op":"shex","data":data(),"schema":schema,
        "schema_dialect":dialect,"map":map}));
    assert!(t.elapsed() < Duration::from_secs(5));
    r
}

#[test]
fn shex_c_and_j() {
    for (s, d) in [(SHEXC, "shexc"), (SHEXJ, "shexj")] {
        let ok = shex(s, d, "<urn:a>@<urn:P>");
        assert_eq!(ok["ok"], true, "{d}: {ok}");
        assert_eq!(payload(&ok)["conforms"], true, "{d}: {ok}");
        let bad = shex(s, d, "<urn:c>@<urn:P>");
        assert_eq!(bad["ok"], true, "{d}: {bad}");
        assert_eq!(payload(&bad)["conforms"], false, "{d}: {bad}");
    }
}
