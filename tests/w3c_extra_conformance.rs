//! Offline conformance courts for suites that have no generated manifest:
//! N3, SHACL core, SPARQL syntax, JSON-LD to-RDF.
//!
//! Data resolution (no network, ever): `tests/fixtures/w3c-extra/<suite>/...`
//! when vendored there, else the local PurRdf checkout (`W3C_EXTRA_PURRDF`,
//! default `/Users/sac/purrdf`). See `tests/fixtures/w3c-extra/PROVENANCE.md`.
//!
//! Every entry lands in exactly one bucket: passed (positive accepted /
//! SHACL report matched / JSON-LD N-Quads matched), refused (negative
//! correctly refused with a typed refusal), known_diverged (registered in
//! `KNOWN_DIVERGENCES`), missing_data (file or kind not usable; named loudly).
//! An unregistered divergence fails the court. `W3C_EXTRA_PRINT=1` prints
//! `DIVERGENCE-CANDIDATE <suite> <id>` lines and does not fail on them.
//! A suite with no local data prints `SKIP [w3c-extra] reason: <suite> no local data`.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const SUITES: &[&str] = &["n3", "shacl", "sparql", "jsonld"];

/// Registered engine divergences: (suite, id, reason). Empty until the
/// coordinator's first W3C_EXTRA_PRINT=1 run names real candidates.
const KNOWN_DIVERGENCES: &[(&str, &str, &str)] = &[
    // Same rows as tests/n3_corpus_court.rs REGISTER (read: case.n3 uses `:local`
    // with no `@prefix :`, and rules.n3 uses `@forAll ?x`).
    (
        "n3",
        "prefixes-base-conforming/case.n3",
        "undeclared default prefix `:local` expected to resolve against @base; engine requires explicit `@prefix :` (typed UnknownPrefix)",
    ),
    (
        "n3",
        "universal-forall-rules/rules.n3",
        "purrdf crates/n3 parse_quantifier accepts only IRI/prefixed-name operands; corpus spells `@forAll ?x .`",
    ),
];

/// Named ledger of entries the court cannot exercise (Outcome::Missing), e.g.
/// SPARQL Update-syntax entries ("update syntax not covered by this court").
/// (suite, id, reason). The full suite passed with missing_data==0, so no
/// Update entries exist in the current manifests and the ledger is empty. If one
/// appears, the court fails naming it until registered here; a registered row
/// that no longer occurs fails as stale, so the count is exact.
const KNOWN_UNCOVERED: &[(&str, &str, &str)] = &[];

const MF: &str = "http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const SH: &str = "http://www.w3.org/ns/shacl#";
const SHT: &str = "http://www.w3.org/ns/shacl-test#";
const N3T: &str = "http://example.org/n3/test#";

fn print_mode() -> bool {
    std::env::var("W3C_EXTRA_PRINT").is_ok_and(|v| v == "1")
}

fn fixtures_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/w3c-extra")
}

fn purrdf_root() -> PathBuf {
    match std::env::var("W3C_EXTRA_PURRDF") {
        Ok(v) => PathBuf::from(v),
        Err(_) => PathBuf::from("/Users/sac/purrdf"),
    }
}

/// Candidate (fixture-relative, purrdf-relative) data files per suite.
fn candidates(suite: &str) -> Vec<(PathBuf, PathBuf)> {
    let mut out = Vec::new();
    match suite {
        "n3" => out.push((
            PathBuf::from("n3/manifest.ttl"),
            PathBuf::from("corpora/n3/n3/manifest.ttl"),
        )),
        "shacl" => {
            for d in [
                "node",
                "property",
                "path",
                "targets",
                "misc",
                "complex",
                "validation-reports",
            ] {
                out.push((
                    PathBuf::from(format!("shacl/core/{d}/manifest.ttl")),
                    PathBuf::from(format!("vectors/shacl/core/{d}/manifest.ttl")),
                ));
            }
        }
        "sparql" => {
            for d in 1..=5 {
                out.push((
                    PathBuf::from(format!("sparql/w3c-sparql10/syntax-sparql{d}/manifest.ttl")),
                    PathBuf::from(format!(
                        "crates/sparql-conformance/suite/w3c-sparql10/syntax-sparql{d}/manifest.ttl"
                    )),
                ));
            }
            out.push((
                PathBuf::from("sparql/w3c-sparql11/syntax-query/manifest.ttl"),
                PathBuf::from(
                    "crates/sparql-conformance/suite/w3c-sparql11/syntax-query/manifest.ttl",
                ),
            ));
        }
        "jsonld" => out.push((
            PathBuf::from("jsonld/vectors.json"),
            PathBuf::from("crates/rdf/tests/fixtures/jsonld-w3c-rec/vectors.json"),
        )),
        _ => {}
    }
    out
}

/// Existing data files for a suite: vendored fixtures win over the PurRdf checkout.
fn locate(suite: &str) -> Vec<PathBuf> {
    let c = candidates(suite);
    let vendored: Vec<PathBuf> = c
        .iter()
        .map(|(f, _)| fixtures_root().join(f))
        .filter(|p| p.is_file())
        .collect();
    if !vendored.is_empty() {
        return vendored;
    }
    c.iter()
        .map(|(_, p)| purrdf_root().join(p))
        .filter(|p| p.is_file())
        .collect()
}

fn absent_suites() -> Vec<&'static str> {
    SUITES
        .iter()
        .copied()
        .filter(|s| locate(s).is_empty())
        .collect()
}

// ---------------------------------------------------------------- engine

fn call(req: Value) -> Value {
    graphlaw::abi::call_json(&req)
}

fn is_ok(v: &Value) -> bool {
    v.get("ok").and_then(Value::as_bool) == Some(true)
}

fn refusal_msg(v: &Value) -> String {
    let e = &v["error"];
    format!(
        "{}: {}",
        e["kind"].as_str().unwrap_or("?"),
        e["message"].as_str().unwrap_or("?")
    )
}

fn file_uri(p: &Path) -> String {
    format!("file://{}", p.display())
}

fn path_of_iri(iri: &str) -> Option<PathBuf> {
    let rest = iri.strip_prefix("file://")?;
    let rest = rest.split('#').next().unwrap_or(rest);
    Some(PathBuf::from(rest))
}

/// Last two path components, the stable per-suite entry id.
fn id_of(iri_or_path: &str) -> String {
    let s = iri_or_path.split('#').next().unwrap_or(iri_or_path);
    let parts: Vec<&str> = s.rsplit('/').take(2).collect();
    match parts.as_slice() {
        [a, b] => format!("{b}/{a}"),
        [a] => (*a).to_string(),
        _ => s.to_string(),
    }
}

// ------------------------------------------------------- manifest graph

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Node {
    Iri(String),
    Blank(String),
    Lit(String),
}

struct Graph {
    by_subject: HashMap<Node, Vec<(String, Node)>>,
}

fn node_of(t: &Value) -> Option<Node> {
    let v = t["value"].as_str()?.to_string();
    match t["type"].as_str()? {
        "uri" => Some(Node::Iri(v)),
        "bnode" => Some(Node::Blank(v)),
        "literal" => Some(Node::Lit(v)),
        _ => None,
    }
}

impl Graph {
    fn load(path: &Path) -> Result<Graph, String> {
        let text =
            std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
        let base = file_uri(path);
        let r = call(json!({
            "op": "sparql",
            "data": {"text": text, "dialect": "turtle", "base": base},
            "base": base,
            "query": "SELECT ?s ?p ?o WHERE { ?s ?p ?o }",
        }));
        if !is_ok(&r) {
            return Err(format!(
                "manifest {} refused: {}",
                path.display(),
                refusal_msg(&r)
            ));
        }
        let mut by_subject: HashMap<Node, Vec<(String, Node)>> = HashMap::new();
        for row in r["rows"].as_array().cloned().unwrap_or_default() {
            let (Some(s), Some(p), Some(o)) = (
                node_of(&row[0]),
                row[1]["value"].as_str().map(str::to_string),
                node_of(&row[2]),
            ) else {
                continue;
            };
            by_subject.entry(s).or_default().push((p, o));
        }
        Ok(Graph { by_subject })
    }

    fn objs(&self, s: &Node, p: &str) -> Vec<Node> {
        self.by_subject
            .get(s)
            .map(|v| {
                v.iter()
                    .filter(|(q, _)| q == p)
                    .map(|(_, o)| o.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn first(&self, s: &Node, p: &str) -> Option<Node> {
        self.objs(s, p).into_iter().next()
    }

    /// Items of an RDF list head, or the node itself when it is a plain IRI.
    fn items(&self, head: &Node) -> Vec<Node> {
        let nil = Node::Iri(format!("{RDF}nil"));
        if let Node::Iri(_) = head
            && *head != nil
        {
            return vec![head.clone()];
        }
        let mut out = Vec::new();
        let mut cur = head.clone();
        let mut guard = 0;
        while cur != nil && guard < 100_000 {
            guard += 1;
            match self.first(&cur, &format!("{RDF}first")) {
                Some(x) => out.push(x),
                None => break,
            }
            match self.first(&cur, &format!("{RDF}rest")) {
                Some(n) => cur = n,
                None => break,
            }
        }
        out
    }

    fn type_names(&self, s: &Node) -> Vec<String> {
        self.objs(s, &format!("{RDF}type"))
            .into_iter()
            .filter_map(|n| if let Node::Iri(i) = n { Some(i) } else { None })
            .collect()
    }
}

struct Entry {
    graph: Rc<Graph>,
    node: Node,
}

fn collect_entries(
    manifest: &Path,
    seen: &mut Vec<PathBuf>,
    out: &mut Vec<Entry>,
    missing: &mut Vec<String>,
) {
    let canon = manifest.to_path_buf();
    if seen.contains(&canon) {
        return;
    }
    seen.push(canon);
    let graph = match Graph::load(manifest) {
        Ok(g) => Rc::new(g),
        Err(e) => {
            missing.push(format!("{}: {e}", id_of(&manifest.display().to_string())));
            return;
        }
    };
    let me = Node::Iri(file_uri(manifest));
    for head in graph.objs(&me, &format!("{MF}entries")) {
        for item in graph.items(&head) {
            out.push(Entry {
                graph: Rc::clone(&graph),
                node: item,
            });
        }
    }
    for inc in graph.objs(&me, &format!("{MF}include")) {
        for item in graph.items(&inc) {
            if let Node::Iri(i) = item
                && let Some(p) = path_of_iri(&i)
            {
                collect_entries(&p, seen, out, missing);
            }
        }
    }
}

// --------------------------------------------------------------- buckets

enum Outcome {
    Pass,
    Refused,
    Diverged(String),
    Missing(String),
}

#[derive(Default)]
struct Report {
    passed: usize,
    refused: usize,
    known_diverged: usize,
    missing_data: usize,
    known_uncovered: usize,
    uncovered_hit: Vec<(String, String)>,
    unregistered_missing: Vec<(String, String)>,
    stale_uncovered: Vec<String>,
    unregistered: Vec<(String, String)>,
    stale_register: Vec<String>,
}

impl Report {
    fn total(&self) -> usize {
        self.passed
            + self.refused
            + self.known_diverged
            + self.missing_data
            + self.unregistered.len()
    }
}

fn record(suite: &str, id: &str, o: Outcome, r: &mut Report, registered_hit: &mut Vec<String>) {
    match o {
        Outcome::Pass => r.passed += 1,
        Outcome::Refused => r.refused += 1,
        Outcome::Missing(why) => {
            r.missing_data += 1;
            eprintln!("MISSING-DATA [w3c-extra] {suite} {id}: {why}");
            if KNOWN_UNCOVERED
                .iter()
                .any(|(s, i, _)| *s == suite && *i == id)
            {
                r.known_uncovered += 1;
                r.uncovered_hit.push((suite.to_string(), id.to_string()));
            } else {
                r.unregistered_missing.push((id.to_string(), why));
            }
        }
        Outcome::Diverged(why) => {
            if KNOWN_DIVERGENCES
                .iter()
                .any(|(s, i, _)| *s == suite && *i == id)
            {
                r.known_diverged += 1;
                registered_hit.push(id.to_string());
            } else {
                if print_mode() {
                    println!("DIVERGENCE-CANDIDATE {suite} {id}");
                }
                eprintln!("DIVERGENCE [w3c-extra] {suite} {id}: {why}");
                r.unregistered.push((id.to_string(), why));
            }
        }
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))
}

/// Property lookup on the action bnode first, then on the entry itself.
fn action_iri(e: &Entry, preds: &[&str]) -> Option<String> {
    let g = &e.graph;
    let action = g.first(&e.node, &format!("{MF}action"));
    for scope in [action, Some(e.node.clone())].into_iter().flatten() {
        for p in preds {
            if let Some(Node::Iri(i)) = g.first(&scope, p) {
                return Some(i);
            }
        }
    }
    None
}

// ------------------------------------------------------------ suite runs

fn syntax_entry(
    e: &Entry,
    dialect: &str,
    preds: &[&str],
    negative_marker: &str,
) -> (String, Outcome) {
    let types = e.graph.type_names(&e.node);
    let Some(src) = action_iri(e, preds) else {
        return (
            id_of(&format!("{:?}", e.node)),
            Outcome::Missing("no action document".into()),
        );
    };
    let id = id_of(&src);
    if types.iter().any(|t| t.contains("Update")) {
        return (
            id,
            Outcome::Missing("update syntax not covered by this court".into()),
        );
    }
    let negative = types.iter().any(|t| t.contains(negative_marker));
    let positive = types
        .iter()
        .any(|t| t.contains("PositiveSyntax") || t.ends_with("Parse") || t.ends_with("Rules"));
    if !negative && !positive {
        return (
            id,
            Outcome::Missing(format!("unrecognised entry kind {types:?}")),
        );
    }
    let Some(path) = path_of_iri(&src) else {
        return (id, Outcome::Missing(format!("non-file action {src}")));
    };
    let text = match read(&path) {
        Ok(t) => t,
        Err(e) => return (id, Outcome::Missing(e)),
    };
    // graphlaw's `parse` op for SPARQL calls `SparqlParser::parse_query(text)` and
    // ignores `base` (src/dialect.rs check()), so relative IRIs (`<a>`, `<>`, `<x>`)
    // are refused as unresolvable. Supply the base in-band as a BASE prologue
    // declaration; the grammar allows repeated BASE/PREFIX, so a case's own
    // prologue still parses and negative cases stay negative.
    let text = if dialect == "sparql" {
        format!("BASE <{src}>\n{text}")
    } else {
        text
    };
    let r = call(json!({"op": "parse", "dialect": dialect, "text": text, "base": src}));
    let out = match (negative, is_ok(&r)) {
        (true, false) => Outcome::Refused,
        (true, true) => Outcome::Diverged("negative syntax test accepted".into()),
        (false, true) => Outcome::Pass,
        (false, false) => Outcome::Diverged(format!("positive refused: {}", refusal_msg(&r))),
    };
    (id, out)
}

fn shacl_entry(e: &Entry) -> (String, Outcome) {
    let id = match &e.node {
        Node::Iri(i) => id_of(i),
        other => id_of(&format!("{other:?}")),
    };
    if !e
        .graph
        .type_names(&e.node)
        .iter()
        .any(|t| *t == format!("{SHT}Validate"))
    {
        return (id, Outcome::Missing("not an sht:Validate entry".into()));
    }
    let (Some(dg), Some(sg)) = (
        action_iri(e, &[&format!("{SHT}dataGraph")]),
        action_iri(e, &[&format!("{SHT}shapesGraph")]),
    ) else {
        return (id, Outcome::Missing("missing data/shapes graph".into()));
    };
    let (Some(dp), Some(sp)) = (path_of_iri(&dg), path_of_iri(&sg)) else {
        return (id, Outcome::Missing("non-file graph".into()));
    };
    let (data, shapes) = match (read(&dp), read(&sp)) {
        (Ok(d), Ok(s)) => (d, s),
        (Err(e), _) | (_, Err(e)) => return (id, Outcome::Missing(e)),
    };
    let Some(res) = e.graph.first(&e.node, &format!("{MF}result")) else {
        return (id, Outcome::Missing("no mf:result".into()));
    };
    let Some(Node::Lit(conforms)) = e.graph.first(&res, &format!("{SH}conforms")) else {
        return (
            id,
            Outcome::Missing("mf:result is not a sh:ValidationReport".into()),
        );
    };
    let expected_results = e.graph.objs(&res, &format!("{SH}result")).len();
    let r = call(json!({
        "op": "shacl",
        "data": {"text": data, "dialect": "turtle", "base": dg},
        "shapes": shapes,
        "base": sg,
    }));
    if !is_ok(&r) {
        return (
            id,
            Outcome::Diverged(format!("refused: {}", refusal_msg(&r))),
        );
    }
    let got_conforms = r["conforms"].as_bool().map(|b| b.to_string());
    let got_results = r["results"].as_array().map_or(0, Vec::len);
    if got_conforms.as_deref() != Some(conforms.as_str()) {
        return (
            id,
            Outcome::Diverged(format!("conforms expected {conforms} got {got_conforms:?}")),
        );
    }
    if got_results != expected_results {
        return (
            id,
            Outcome::Diverged(format!(
                "results expected {expected_results} got {got_results}"
            )),
        );
    }
    (id, Outcome::Pass)
}

fn norm_nquads(s: &str) -> Vec<String> {
    let mut v: Vec<String> = s
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut out = String::new();
            let mut chars = l.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '_' && chars.peek() == Some(&':') {
                    out.push_str("_:b");
                    chars.next();
                    while chars.peek().is_some_and(|c| !c.is_whitespace()) {
                        chars.next();
                    }
                } else {
                    out.push(c);
                }
            }
            out
        })
        .collect();
    v.sort();
    v
}

fn run_jsonld(files: &[PathBuf], rep: &mut Report, hits: &mut Vec<String>) {
    for f in files {
        let doc: Value =
            match read(f).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())) {
                Ok(d) => d,
                Err(e) => {
                    record("jsonld", "vectors.json", Outcome::Missing(e), rep, hits);
                    continue;
                }
            };
        for v in doc["vectors"].as_array().cloned().unwrap_or_default() {
            let vid = v["id"].as_str().unwrap_or("?");
            let id = format!("jsonld/{vid}");
            let (Some(input), Some(expected)) =
                (v["input"].as_str(), v["expected_nquads"].as_str())
            else {
                record(
                    "jsonld",
                    &id,
                    Outcome::Missing("vector lacks input/expected".into()),
                    rep,
                    hits,
                );
                continue;
            };
            let r = call(json!({
                "op": "convert",
                "dialect": "jsonld",
                "to": "nquads",
                "text": input,
                "base": format!("https://w3c.github.io/json-ld-api/tests/toRdf/{vid}-in.jsonld"),
            }));
            let o = if !is_ok(&r) {
                Outcome::Diverged(format!("refused: {}", refusal_msg(&r)))
            } else if norm_nquads(r["text"].as_str().unwrap_or("")) == norm_nquads(expected) {
                Outcome::Pass
            } else {
                Outcome::Diverged("N-Quads differ from expected".into())
            };
            record("jsonld", &id, o, rep, hits);
        }
    }
}

fn run_suite(suite: &str) -> Option<Report> {
    let files = locate(suite);
    if files.is_empty() {
        println!("SKIP [w3c-extra] reason: {suite} no local data");
        return None;
    }
    let mut rep = Report::default();
    let mut hits: Vec<String> = Vec::new();
    if print_mode() {
        for f in &files {
            if let Ok(bytes) = std::fs::read(f) {
                println!(
                    "PROVENANCE {suite} {} sha512_32={}",
                    f.display(),
                    graphlaw::canon::sha512_hex32(&bytes)
                );
            }
        }
    }
    if suite == "jsonld" {
        run_jsonld(&files, &mut rep, &mut hits);
    } else {
        let mut entries = Vec::new();
        let mut missing = Vec::new();
        let mut seen = Vec::new();
        for f in &files {
            collect_entries(f, &mut seen, &mut entries, &mut missing);
        }
        for m in missing {
            record(
                suite,
                &m,
                Outcome::Missing("manifest unreadable".into()),
                &mut rep,
                &mut hits,
            );
        }
        for e in &entries {
            let (id, o) = match suite {
                "n3" => syntax_entry(
                    e,
                    "n3",
                    &[
                        &format!("{N3T}sourceDocument"),
                        &format!("{N3T}ruleDocument"),
                    ],
                    "NegativeSyntax",
                ),
                "sparql" => syntax_entry(e, "sparql", &[&format!("{MF}action")], "NegativeSyntax"),
                _ => shacl_entry(e),
            };
            record(suite, &id, o, &mut rep, &mut hits);
        }
    }
    for (s, i, _) in KNOWN_DIVERGENCES {
        if *s == suite && !hits.iter().any(|h| h == i) {
            rep.stale_register.push((*i).to_string());
        }
    }
    for (s, i, _) in KNOWN_UNCOVERED {
        if *s == suite && !rep.uncovered_hit.iter().any(|(hs, hi)| hs == s && hi == i) {
            rep.stale_uncovered.push((*i).to_string());
        }
    }
    println!(
        "RECEIPT [w3c-extra] {suite}: passed={} refused={} known_diverged={} missing_data={} unregistered_diverged={} total={}",
        rep.passed,
        rep.refused,
        rep.known_diverged,
        rep.missing_data,
        rep.unregistered.len(),
        rep.total()
    );
    Some(rep)
}

fn court(suite: &str) {
    let Some(rep) = run_suite(suite) else {
        panic!(
            "W3C_EXTRA_SUITE_ABSENT[{suite}]: no local fixtures under tests/fixtures/w3c-extra or W3C_EXTRA_PURRDF; a court with no data must not pass"
        );
    };
    assert!(
        rep.total() > 0,
        "{suite}: data present but zero entries enumerated"
    );
    assert!(
        rep.unregistered_missing.is_empty(),
        "{suite}: entries Missing and not in KNOWN_UNCOVERED: {:#?}",
        rep.unregistered_missing
    );
    assert!(
        rep.stale_uncovered.is_empty(),
        "{suite}: KNOWN_UNCOVERED rows no longer occur, remove them: {:?}",
        rep.stale_uncovered
    );
    let expected_uncovered = KNOWN_UNCOVERED
        .iter()
        .filter(|(s, _, _)| *s == suite)
        .count();
    assert_eq!(
        rep.known_uncovered, expected_uncovered,
        "{suite}: uncovered count must equal the KNOWN_UNCOVERED rows exactly"
    );
    assert_eq!(
        rep.missing_data, rep.known_uncovered,
        "{suite}: Missing entries beyond the ledger"
    );
    assert!(
        rep.stale_register.is_empty(),
        "{suite}: KNOWN_DIVERGENCES entries now pass or vanished, remove them: {:?}",
        rep.stale_register
    );
    assert!(
        rep.unregistered.is_empty(),
        "{suite}: unregistered divergences: {:#?}",
        rep.unregistered
    );
}

#[test]
fn w3c_extra_n3() {
    court("n3");
}

#[test]
fn w3c_extra_shacl_core() {
    court("shacl");
}

#[test]
fn w3c_extra_sparql_syntax() {
    court("sparql");
}

#[test]
fn w3c_extra_jsonld_to_rdf() {
    court("jsonld");
}

/// Panic-on-absent policy: any suite with no local data fails loudly (the
/// per-suite courts panic too). For each absent suite, first confirm the
/// absence is real (no candidate on disk under either root), then fail.
#[test]
fn w3c_extra_absent_suites_really_absent() {
    let absent = absent_suites();
    for suite in &absent {
        for (f, p) in candidates(suite) {
            assert!(
                !fixtures_root().join(&f).exists() && !purrdf_root().join(&p).exists(),
                "{suite}: ledger says absent but {f:?} / {p:?} exists"
            );
        }
    }
    assert!(
        absent.is_empty(),
        "W3C_EXTRA_SUITE_ABSENT{absent:?}: no local fixtures under tests/fixtures/w3c-extra or W3C_EXTRA_PURRDF; absence is a failure, not a skip"
    );
}
