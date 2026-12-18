#![cfg(feature = "abi")]
//! Chicago outer-boundary court for sniff routing, bounds, newlines, and hostile dialect inputs.
//! Every positive invariant is paired with a negative mutant through `abi::call` / `abi::call_json`
//! and `dialect::parse_rdf_typed`.

use graphlaw::abi::{MAX_REQUEST_BYTES, call, call_json};
use graphlaw::dialect::{Dialect, parse_rdf_typed, sniff};
use serde_json::{Value, json};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const DIALECTS: [&str; 14] = [
    "turtle",
    "trig",
    "ntriples",
    "nquads",
    "rdfxml",
    "jsonld",
    "yamlld",
    "trix",
    "hextuples",
    "n3",
    "shexc",
    "shexj",
    "sparql",
    "sql",
];

const KINDS: [&str; 10] = [
    "NotSemanticContent",
    "Ambiguous",
    "EngineRejected",
    "Unsupported",
    "ResourceLimit",
    "TierMismatch",
    "DuckDb",
    "BareSql",
    "Fuse",
    "ShaclJs",
];

fn sniff_op(text: &str) -> Value {
    call_json(&json!({"op": "sniff", "text": text}))
}

fn parse_op(dialect: &str, text: &str) -> Value {
    call_json(&json!({"op": "parse", "dialect": dialect, "text": text}))
}

fn assert_sniff_ok(text: &str, expected: &str) {
    let r = sniff_op(text);
    assert_eq!(r["ok"], true, "expected ok for {text:?}, got {r}");
    assert_eq!(r["dialect"], expected, "wrong dialect for {text:?}: {r}");
}

fn assert_refused(r: &Value, expected_kind: &str) {
    assert_eq!(r["ok"], false, "expected refusal, got {r}");
    assert_eq!(r["error"]["kind"], expected_kind, "wrong refusal: {r}");
    assert!(
        !r["error"]["message"].as_str().unwrap_or("").is_empty(),
        "empty refusal message: {r}"
    );
}

#[test]
fn sniff_strips_sql_in_literals_and_comments_but_routes_real_sql_rdf() {
    assert_sniff_ok("ex:s <p> \"predicate sql:foo\" .", "Turtle");
    assert_sniff_ok("ex:s <p> \"a sql:SelectStatement\" .", "Turtle");
    assert_sniff_ok(
        "# comment mentioning sql:SelectStatement\nex:s <p> <o> .",
        "Turtle",
    );
    // Paired mutant: real statement routes SqlRdf; empty refuses.
    assert_sniff_ok("ex:s a sql:SelectStatement .", "SqlRdf");
    assert_refused(&sniff_op("   \n\t  "), "NotSemanticContent");
}

#[test]
fn sniff_preserves_iri_hash_and_escaped_quotes_and_parse_refuses_malformed() {
    for nt in [
        "<http://e/s#t> <http://e/p> <http://e/o> .",
        "<http://e/s#t> <p> \"lit with # hash\" .",
        "<s> <p> \"escaped \\\" quote\" .",
        "<s> <p> \"tab\\there \\\" q\" .",
    ] {
        assert_sniff_ok(nt, "NTriples");
    }
    let ok = parse_op("ntriples", "<http://e/s#t> <http://e/p> \"lit \\\" #\" .\n");
    assert_eq!(ok["ok"], true, "{ok}");
    assert_eq!(ok["quads"], 1, "{ok}");
    // Paired negative mutant: unclosed literal refuses.
    assert_refused(
        &parse_op("ntriples", "<http://e/s#t> <http://e/p> \"unclosed .\n"),
        "EngineRejected",
    );
}

#[test]
fn sniff_refuses_bare_sql_but_routes_sparql() {
    assert_sniff_ok("SELECT * WHERE { ?s ?p ?o }", "Sparql");
    assert_sniff_ok(
        "PREFIX e: <https://e/> SELECT * WHERE { ?s ?p ?o }",
        "Sparql",
    );
    // Paired negative mutants: BareSql refusal, never misrouted to Sparql.
    assert_refused(&sniff_op("SELECT a, b FROM t"), "BareSql");
    assert_refused(&sniff_op("INSERT INTO t VALUES (1)"), "BareSql");
}

#[test]
fn sniff_head_budget_sees_past_600_and_hides_beyond_8k() {
    let mut within: String = (0..48)
        .map(|n| format!("@prefix p{n}: <http://example.org/vocab/p{n}#term> .\n"))
        .collect();
    within.push_str("ex:s a sql:SelectStatement .\n");
    assert_sniff_ok(&within, "SqlRdf");

    let mut beyond: String = (0..700)
        .map(|n| format!("ex:s{n} <http://e/p> <http://e/o> .\n"))
        .collect();
    beyond.push_str("ex:s a sql:SelectStatement .\n");
    assert_sniff_ok(&beyond, "Turtle");
}

#[test]
fn sniff_newline_preservation_lf_and_crlf() {
    assert_sniff_ok(
        "<http://e/a> <http://e/b> <http://e/c> .\n<http://e/d> <http://e/e> \"x\" .\n",
        "NTriples",
    );
    assert_sniff_ok(
        "<http://e/a> <http://e/b> <http://e/c> <http://e/g> .\n<http://e/d>   <http://e/e>\t<http://e/f> <http://e/g> .\n",
        "NQuads",
    );
    assert_sniff_ok(
        "@prefix e: <http://e/> .\n<http://e/a> <http://e/b> <http://e/c> .\n",
        "Turtle",
    );
    let big_nt: String = (0..2000)
        .map(|i| format!("<http://e/s{i}> <http://e/p> <http://e/o{i}> .\n"))
        .collect();
    assert_sniff_ok(&big_nt, "NTriples");
    // Paired CRLF checks + negative empty mutant.
    assert_sniff_ok(
        "<http://e/a> <http://e/b> <http://e/c> .\r\n<http://e/d> <http://e/e> \"x\" .\r\n",
        "NTriples",
    );
    assert_sniff_ok(
        "<http://e/a> <http://e/b> <http://e/c> <http://e/g> .\r\n<http://e/d> <http://e/e> <http://e/f> <http://e/g> .\r\n",
        "NQuads",
    );
    assert_refused(&sniff_op(""), "NotSemanticContent");
}

#[test]
fn sniff_16mib_parity_and_abi_oversize_refusal() {
    const BIG: usize = 16 * 1024 * 1024;
    let pad = |head: &str, filler: &str| {
        let mut v = head.as_bytes().to_vec();
        while v.len() < BIG {
            v.extend_from_slice(filler.as_bytes());
        }
        v
    };
    let head = "@prefix ex: <http://e/> .\nex:s ex:p ex:o .\n";
    let big_ttl = pad(head, "ex:s ex:p \"caf\u{e9} \u{1f600}\" .\n");
    assert_eq!(
        sniff(&big_ttl, None).map_err(|r| r.kind),
        sniff(head.as_bytes(), None).map_err(|r| r.kind)
    );
    assert_eq!(
        sniff(
            &pad("ex:q a sql:SelectStatement .\n", "# comment line\n"),
            None
        )
        .map_err(|r| r.kind),
        Ok(Dialect::SqlRdf)
    );
    let nt = "<http://a> <http://b> <http://c> .\n";
    let big_nt = pad(nt, nt);
    assert_eq!(
        sniff(&big_nt, None).map_err(|r| r.kind),
        sniff(&big_nt[..nt.len() * 4000], None).map_err(|r| r.kind)
    );
    // Source law: sniff.rs must not collect a full-document Vec<char>.
    for (n, line) in include_str!("../src/dialect/sniff.rs").lines().enumerate() {
        if !line.trim_start().starts_with("//") {
            assert!(!line.contains("Vec<char>"), "sniff.rs:{}: {line}", n + 1);
        }
    }
    // Paired negative mutant: oversize wire request refuses with ResourceLimit.
    let over: Value = serde_json::from_slice(&call(&vec![b' '; MAX_REQUEST_BYTES + 1])).unwrap();
    assert_refused(&over, "ResourceLimit");
}

#[test]
fn parse_rdf_typed_local_ok_vs_remote_context_and_bad_utf8() {
    let local = br#"{"@context":{"name":"http://schema.org/name"},"@id":"http://e/1","name":"ok"}"#;
    let parsed = parse_rdf_typed(local, Dialect::JsonLd, None).expect("local JSON-LD parses");
    assert_eq!(parsed.quad_count(), 1);
    // Paired negative mutants: remote @context, invalid UTF-8, non-dataset dialect.
    let remote = br#"{"@context":"https://example.org/ctx.jsonld","@id":"http://e/1"}"#;
    assert!(parse_rdf_typed(remote, Dialect::JsonLd, None).is_err());
    // YAML-LD flow map/array under non-@context key and duplicate anchor overwrite.
    let flow_bypass =
        br#""@graph": [{"@context": "https://evil.example/ctx.jsonld", "@id": "http://e/s"}]"#;
    assert!(parse_rdf_typed(flow_bypass, Dialect::YamlLd, None).is_err());
    let dup_anchor =
        b"a: &evil https://evil.example/ctx.jsonld\n\"@context\": *evil\nb: &evil ctx.jsonld\n";
    assert!(parse_rdf_typed(dup_anchor, Dialect::YamlLd, None).is_err());
    assert!(parse_rdf_typed(&[0xFF, 0xFE], Dialect::Turtle, None).is_err());
    assert!(parse_rdf_typed(b"SELECT ?s WHERE { ?s ?p ?o }", Dialect::Sparql, None).is_err());
}

fn hostile_request(op: &str, dialect: &str, raw_invalid_utf8: bool, text: &str) -> Vec<u8> {
    if raw_invalid_utf8 {
        let to = if op == "convert" {
            r#","to":"ntriples""#
        } else {
            ""
        };
        let mut out =
            format!(r#"{{"op":"{op}","dialect":"{dialect}","hint":"{dialect}"{to},"text":""#)
                .into_bytes();
        out.extend_from_slice(&[0xFF, 0xFE]);
        out.extend_from_slice(b"\"}");
        return out;
    }
    let mut v = json!({"op": op, "text": text, "dialect": dialect, "hint": dialect});
    if op == "convert" {
        v["to"] = json!("ntriples");
    }
    v.to_string().into_bytes()
}

fn run_cell(bytes: Vec<u8>) -> Result<Value, String> {
    let (tx, rx) = mpsc::channel();
    let h = thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let _ = tx.send(call(&bytes));
        })
        .map_err(|e| format!("spawn failed: {e}"))?;
    match rx.recv_timeout(Duration::from_secs(20)) {
        Ok(out) => {
            let _ = h.join();
            serde_json::from_slice(&out).map_err(|e| format!("response not JSON: {e}"))
        }
        Err(mpsc::RecvTimeoutError::Timeout) => Err("TIMEOUT after 20s".into()),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err("worker PANICKED".into()),
    }
}

#[test]
fn hostile_inputs_across_all_14_dialects_never_panic_hang_or_untyped_refuse() {
    let mut failures = Vec::new();
    for d in DIALECTS {
        let nest = match d {
            "rdfxml" | "trix" => "<a>",
            "sql" | "sparql" | "ntriples" | "nquads" => "(",
            _ => "[",
        }
        .repeat(10_000);
        let tok = match d {
            "rdfxml" | "trix" => "<a/>",
            "jsonld" | "shexj" | "hextuples" | "yamlld" => "{} ",
            _ => "<urn:x> ",
        };
        let rep = tok.repeat((64 * 1024) / tok.len() + 1);
        let line = "a".repeat(1024 * 1024);
        let payloads = [
            ("empty", false, ""),
            ("nul", false, "\0\0\0\0"),
            ("invalid_utf8", true, ""),
            ("repeat_64k", false, rep.as_str()),
            ("nest_10k", false, nest.as_str()),
            ("line_1mib", false, line.as_str()),
        ];
        for (label, raw_bad, text) in payloads {
            for op in ["sniff", "parse", "convert"] {
                let cell = format!("{d}/{label}/{op}");
                let r = match run_cell(hostile_request(op, d, raw_bad, text)) {
                    Ok(r) => r,
                    Err(e) => {
                        failures.push(format!("{cell}: {e}"));
                        continue;
                    }
                };
                if r["ok"] == true {
                    continue;
                }
                let kind = r["error"]["kind"].as_str().unwrap_or("<missing>");
                let msg = r["error"]["message"].as_str().unwrap_or("");
                if !KINDS.contains(&kind) || msg.is_empty() {
                    failures.push(format!("{cell}: kind `{kind}` msg `{msg}`"));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} failing cells:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
