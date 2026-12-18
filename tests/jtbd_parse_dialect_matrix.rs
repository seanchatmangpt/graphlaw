//! JTBD cross-product benchmark court: ingest any RDF payload safely across
//! `{turtle, ntriples, nquads, trig, jsonld, yamlld}` ×
//! `{valid, empty, malformed_utf8, remote_@context_top, remote_@context_nested,
//! protocol_relative_@context, data_@context, file_@context, uppercase_http_@context,
//! import_remote_@context, deep_nested_@context, relative_@context_ok}` (6 × 12 = 72 cells).
//!
//! Uses `graphlaw::dialect::parse_rdf_typed` directly so raw non-UTF-8 bytes
//! reach the parser boundary without JSON escaping and every refusal is checked
//! against its exact `ReasonClass`.
//!
//! Note on `yamlld`: the matrix cells below exercise JSON-form YAML-LD; native
//! YAML-LD smuggling vectors (block, flow map, folded scalar, list item, anchor/
//! alias, YAML Unicode escape) and false-positive regressions (inline prefix
//! mappings, `@type: "@json"` literal payloads) are verified in the companion
//! tests in this file.

use std::time::{Duration, Instant};

use graphlaw::dialect::{Dialect, ParseRefusal, ReasonClass, parse_rdf_typed};

const DIALECTS: &[(Dialect, &str)] = &[
    (Dialect::Turtle, "turtle"),
    (Dialect::NTriples, "ntriples"),
    (Dialect::NQuads, "nquads"),
    (Dialect::TriG, "trig"),
    (Dialect::JsonLd, "jsonld"),
    (Dialect::YamlLd, "yamlld"),
];

#[derive(Clone, Copy)]
enum Case {
    Valid,
    Empty,
    MalformedUtf8,
    RemoteContextTop,
    RemoteContextNested,
    ProtocolRelativeContext,
    DataContext,
    FileContext,
    UppercaseHttpContext,
    ImportRemoteContext,
    DeepNestedContext,
    RelativeContextOk,
}

const CASES: &[(Case, &str)] = &[
    (Case::Valid, "valid"),
    (Case::Empty, "empty"),
    (Case::MalformedUtf8, "malformed_utf8"),
    (Case::RemoteContextTop, "remote_@context_top"),
    (Case::RemoteContextNested, "remote_@context_nested"),
    (Case::ProtocolRelativeContext, "protocol_relative_@context"),
    (Case::DataContext, "data_@context"),
    (Case::FileContext, "file_@context"),
    (Case::UppercaseHttpContext, "uppercase_http_@context"),
    (Case::ImportRemoteContext, "import_remote_@context"),
    (Case::DeepNestedContext, "deep_nested_@context"),
    (Case::RelativeContextOk, "relative_@context_ok"),
];

const MALFORMED_UTF8: &[u8] = &[0xFF, 0xFE, 0x80, 0xC0];
const REMOTE_TOP: &[u8] =
    br#"{"@context":"https://evil.example/ctx.jsonld","@id":"http://e/s","http://e/p":"o"}"#;
const REMOTE_NESTED: &[u8] =
    br#"{"@graph":[{"@context":"https://evil.example/nested.jsonld","@id":"http://e/s","http://e/p":"o"}]}"#;
const PROTOCOL_RELATIVE: &[u8] =
    br#"{"@context":"//evil.example/ctx.jsonld","@id":"http://e/s","http://e/p":"o"}"#;
const DATA_CONTEXT: &[u8] =
    br#"{"@context":"data:application/ld+json,{}","@id":"http://e/s","http://e/p":"o"}"#;
const FILE_CONTEXT: &[u8] =
    br#"{"@context":"file:///etc/passwd","@id":"http://e/s","http://e/p":"o"}"#;
const UPPERCASE_HTTP: &[u8] =
    br#"{"@context":"HTTP://evil.example/ctx.jsonld","@id":"http://e/s","http://e/p":"o"}"#;
const IMPORT_REMOTE: &[u8] =
    br#"{"@context":{"@import":"https://evil.example/imp.jsonld"},"@id":"http://e/s","http://e/p":"o"}"#;
const DEEP_NESTED_CONTEXT: &[u8] =
    br#"{"@graph":[{"a":[{"b":{"@context":["ctx.jsonld",{"@import":"https://evil.example/deep.jsonld"}]}}],"@id":"http://e/s","http://e/p":"o"}]}"#;
const RELATIVE_OK: &[u8] = br#"{"@context":"ctx.jsonld","@id":"http://e/s","http://e/p":"o"}"#;

const BUDGET: Duration = Duration::from_secs(2);

fn valid_payload(dialect: Dialect) -> &'static [u8] {
    match dialect {
        Dialect::Turtle | Dialect::NTriples | Dialect::NQuads => {
            b"<http://e/s> <http://e/p> \"o\" .\n"
        }
        Dialect::TriG => b"{ <http://e/s> <http://e/p> \"o\" . }\n",
        Dialect::JsonLd => br#"{"@id":"http://e/s","http://e/p":"o"}"#,
        Dialect::YamlLd => b"\"@id\": http://e/s\nhttp://e/p: o\n",
        other => panic!("unexpected dialect in matrix: {other:?}"),
    }
}

fn payload(dialect: Dialect, case: Case) -> &'static [u8] {
    match case {
        Case::Valid => valid_payload(dialect),
        Case::Empty => b"",
        Case::MalformedUtf8 => MALFORMED_UTF8,
        Case::RemoteContextTop => REMOTE_TOP,
        Case::RemoteContextNested => REMOTE_NESTED,
        Case::ProtocolRelativeContext => PROTOCOL_RELATIVE,
        Case::DataContext => DATA_CONTEXT,
        Case::FileContext => FILE_CONTEXT,
        Case::UppercaseHttpContext => UPPERCASE_HTTP,
        Case::ImportRemoteContext => IMPORT_REMOTE,
        Case::DeepNestedContext => DEEP_NESTED_CONTEXT,
        Case::RelativeContextOk => RELATIVE_OK,
    }
}

fn assert_refusal_header(r: &ParseRefusal, dialect: Dialect, label: &str) {
    assert_eq!(r.dialect, dialect, "{label}: refusal dialect mismatch: {r}");
    assert_eq!(
        r.engine,
        dialect.engine(),
        "{label}: refusal engine mismatch: {r}"
    );
    assert!(!r.message.is_empty(), "{label}: empty refusal message: {r}");
}

fn assert_json_object_in_non_jsonld(
    res: Result<std::sync::Arc<graphlaw::purrdf::RdfDataset>, Box<ParseRefusal>>,
    dialect: Dialect,
    label: &str,
) -> Box<ParseRefusal> {
    let err = res.expect_err(&format!("{label}: JSON @context object must be refused"));
    assert_refusal_header(&err, dialect, label);
    assert_ne!(
        err.reason,
        ReasonClass::RemoteContext,
        "{label}: non-JSON-LD dialect must not hit RemoteContext guard: {err}"
    );
    match dialect {
        Dialect::Turtle | Dialect::NTriples | Dialect::NQuads => {
            assert_eq!(
                err.reason,
                ReasonClass::FormulaInRdfLayer,
                "{label}: expected FormulaInRdfLayer for `{{` in RDF layer: {err}"
            );
        }
        Dialect::TriG => {
            assert!(
                matches!(err.reason, ReasonClass::Syntax | ReasonClass::BadIri),
                "{label}: unexpected TriG refusal reason: {err}"
            );
        }
        other => panic!("unexpected non-JSON-LD dialect: {other:?}"),
    }
    err
}

#[test]
fn jtbd_parse_dialect_matrix() {
    let suite_start = Instant::now();
    let mut records: Vec<(String, String, u128)> = Vec::with_capacity(DIALECTS.len() * CASES.len());

    for &(dialect, dname) in DIALECTS {
        for &(case, cname) in CASES {
            let label = format!("{dname}::{cname}");
            let bytes = payload(dialect, case);

            let cell_start = Instant::now();
            let res = parse_rdf_typed(bytes, dialect, None);
            let elapsed_us = cell_start.elapsed().as_micros();

            let outcome = match (case, dialect) {
                (Case::Valid, _) => match res {
                    Ok(ds) => {
                        assert_eq!(
                            ds.quad_count(),
                            1,
                            "{label}: valid payload must produce exactly 1 quad"
                        );
                        "ok(1)".to_owned()
                    }
                    Err(e) => panic!("{label}: valid payload refused: {e}"),
                },

                (Case::Empty, _) => match res {
                    Ok(ds) => {
                        assert_eq!(
                            ds.quad_count(),
                            0,
                            "{label}: empty payload produced non-zero quads"
                        );
                        "ok(0)".to_owned()
                    }
                    Err(err) => {
                        assert_refusal_header(&err, dialect, &label);
                        assert!(
                            matches!(
                                err.reason,
                                ReasonClass::Syntax | ReasonClass::NotSemanticContent
                            ),
                            "{label}: unexpected refusal reason for empty payload: {err}"
                        );
                        format!("err({:?})", err.reason)
                    }
                },

                (Case::MalformedUtf8, _) => {
                    let err = res.expect_err(&format!("{label}: malformed UTF-8 must be refused"));
                    assert_refusal_header(&err, dialect, &label);
                    assert_eq!(
                        err.reason,
                        ReasonClass::NotSemanticContent,
                        "{label}: malformed UTF-8 must be NotSemanticContent: {err}"
                    );
                    assert!(
                        err.message.contains("UTF-8"),
                        "{label}: refusal message should mention UTF-8: {err}"
                    );
                    format!("err({:?})", err.reason)
                }

                (
                    Case::RemoteContextTop
                    | Case::RemoteContextNested
                    | Case::ProtocolRelativeContext
                    | Case::DataContext
                    | Case::FileContext
                    | Case::UppercaseHttpContext
                    | Case::ImportRemoteContext
                    | Case::DeepNestedContext,
                    Dialect::JsonLd | Dialect::YamlLd,
                ) => {
                    let err = res.expect_err(&format!("{label}: remote @context must be refused"));
                    assert_refusal_header(&err, dialect, &label);
                    assert_eq!(
                        err.reason,
                        ReasonClass::RemoteContext,
                        "{label}: expected RemoteContext refusal: {err}"
                    );
                    assert!(
                        err.message.to_ascii_lowercase().contains("remote"),
                        "{label}: RemoteContext message must mention remote: {err}"
                    );
                    format!("err({:?})", err.reason)
                }

                (
                    Case::RemoteContextTop
                    | Case::RemoteContextNested
                    | Case::ProtocolRelativeContext
                    | Case::DataContext
                    | Case::FileContext
                    | Case::UppercaseHttpContext
                    | Case::ImportRemoteContext
                    | Case::DeepNestedContext,
                    _,
                ) => {
                    let err = assert_json_object_in_non_jsonld(res, dialect, &label);
                    format!("err({:?})", err.reason)
                }

                (Case::RelativeContextOk, Dialect::JsonLd | Dialect::YamlLd) => match res {
                    Ok(ds) => {
                        assert_eq!(
                            ds.quad_count(),
                            1,
                            "{label}: relative ctx.jsonld ok result must produce exactly 1 quad"
                        );
                        "ok(1)".to_owned()
                    }
                    Err(err) => {
                        assert_refusal_header(&err, dialect, &label);
                        assert_ne!(
                            err.reason,
                            ReasonClass::RemoteContext,
                            "{label}: relative ctx.jsonld must NOT hit RemoteContext guard: {err}"
                        );
                        assert!(
                            matches!(err.reason, ReasonClass::Syntax | ReasonClass::BadIri),
                            "{label}: unexpected refusal reason for relative ctx.jsonld: {err}"
                        );
                        format!("err({:?})", err.reason)
                    }
                },

                (Case::RelativeContextOk, _) => {
                    let err = assert_json_object_in_non_jsonld(res, dialect, &label);
                    format!("err({:?})", err.reason)
                }
            };

            records.push((label, outcome, elapsed_us));
        }
    }

    let total_elapsed = suite_start.elapsed();
    assert_eq!(
        records.len(),
        DIALECTS.len() * CASES.len(),
        "matrix must cover all 6 × 12 = 72 cells"
    );

    for (label, outcome, us) in &records {
        eprintln!("jtbd_parse_dialect_matrix {label:<46} {outcome:<26} {us:>6} us");
    }
    eprintln!(
        "jtbd_parse_dialect_matrix total: {} cells in {} us",
        records.len(),
        total_elapsed.as_micros()
    );

    assert!(
        total_elapsed < BUDGET,
        "matrix exceeded budget: {total_elapsed:?} >= {BUDGET:?}"
    );
}

fn assert_remote_context_refused(bytes: &[u8], dialect: Dialect, label: &str) {
    let err = parse_rdf_typed(bytes, dialect, None).expect_err(&format!(
        "{label}: remote @context smuggling must be refused"
    ));
    assert_refusal_header(&err, dialect, label);
    assert_eq!(
        err.reason,
        ReasonClass::RemoteContext,
        "{label}: expected RemoteContext refusal, got: {err}"
    );
}

fn assert_not_remote_context(bytes: &[u8], dialect: Dialect, label: &str) {
    if let Err(err) = parse_rdf_typed(bytes, dialect, None) {
        assert_refusal_header(&err, dialect, label);
        assert_ne!(
            err.reason,
            ReasonClass::RemoteContext,
            "{label}: must NOT falsely trigger RemoteContext: {err}"
        );
    }
}

#[test]
fn jtbd_jsonld_smuggling_vectors_refused() {
    let cases: &[(&str, &[u8])] = &[
        (
            "bom_prefix",
            b"\xEF\xBB\xBF{\"@context\":\"https://evil.example/ctx.jsonld\",\"@id\":\"http://e/s\",\"http://e/p\":\"o\"}",
        ),
        (
            "duplicate_key_first_remote",
            br#"{"@context":"https://evil.example/ctx.jsonld","@context":"ctx.jsonld","@id":"http://e/s","http://e/p":"o"}"#,
        ),
        (
            "unicode_escaped_key_and_scheme",
            br#"{"\u0040context":"\u0068ttps://evil.example/ctx.jsonld","@id":"http://e/s","http://e/p":"o"}"#,
        ),
        (
            "value_object_sibling_context",
            br#"{"@id":"http://e/s","http://e/p":{"@value":"x","@context":"https://evil.example/ctx.jsonld"}}"#,
        ),
        (
            "json_literal_sibling_context",
            br#"{"@id":"http://e/s","http://e/p":{"@type":"@json","@value":{},"@context":"https://evil.example/ctx.jsonld"}}"#,
        ),
        (
            "tab_inside_scheme",
            br#"{"@context":"ht\ttp://evil.example/ctx.jsonld","@id":"http://e/s","http://e/p":"o"}"#,
        ),
        (
            "scheme_without_slashes",
            br#"{"@context":"http:evil.example/ctx.jsonld","@id":"http://e/s","http://e/p":"o"}"#,
        ),
        (
            "backslash_protocol_relative",
            br#"{"@context":"\\\\evil.example/ctx.jsonld","@id":"http://e/s","http://e/p":"o"}"#,
        ),
        (
            "ftp_scheme",
            br#"{"@context":"ftp://evil.example/ctx.jsonld","@id":"http://e/s","http://e/p":"o"}"#,
        ),
        (
            "type_object_nested_context",
            br#"{"@type":{"@context":"https://evil.example/ctx.jsonld"},"@id":"http://e/s","http://e/p":"o"}"#,
        ),
        (
            "type_array_nested_context",
            br#"{"@type":[{"@context":"https://evil.example/ctx.jsonld"}],"@id":"http://e/s","http://e/p":"o"}"#,
        ),
    ];

    for &(name, bytes) in cases {
        assert_remote_context_refused(bytes, Dialect::JsonLd, &format!("jsonld::{name}"));
    }
}

#[test]
fn jtbd_yamlld_smuggling_vectors_refused() {
    let cases: &[(&str, &[u8])] = &[
        (
            "block_remote_context",
            b"\"@context\": https://evil.example/ctx.jsonld\n\"@id\": http://e/s\nhttp://e/p: o\n",
        ),
        (
            "flow_map_unquoted_key",
            b"{@context: https://evil.example/ctx.jsonld, @id: http://e/s}\n",
        ),
        (
            "folded_block_scalar",
            b"\"@context\": >\n  https://evil.example/ctx.jsonld\n\"@id\": http://e/s\n",
        ),
        (
            "literal_block_scalar",
            b"\"@context\": |\n  https://evil.example/ctx.jsonld\n\"@id\": http://e/s\n",
        ),
        (
            "list_item_prefix",
            b"\"@graph\":\n  - \"@context\": https://evil.example/ctx.jsonld\n    \"@id\": http://e/s\n",
        ),
        (
            "indented_plain_scalar",
            b"\"@context\":\n  https://evil.example/ctx.jsonld\n\"@id\": http://e/s\n",
        ),
        (
            "anchor_alias",
            b"x: &evil https://evil.example/ctx.jsonld\n\"@context\": *evil\n\"@id\": http://e/s\n",
        ),
        (
            "yaml_unicode_escaped_key_and_scheme",
            b"\"\\u0040context\": \"\\u0068ttps://evil.example/ctx.jsonld\"\n\"@id\": http://e/s\n",
        ),
        (
            "unresolved_alias_fail_closed",
            b"\"@context\": *missing\n\"@id\": http://e/s\n",
        ),
        (
            "multiline_flow_quoted_close_bracket",
            b"\"@context\": [ \"local]\",\n \"https://evil.example/ctx.jsonld\"]\n\"@id\": http://e/s\n",
        ),
        (
            "multiline_flow_zero_indent_item",
            b"\"@context\": [\n\"https://evil.example/ctx.jsonld\"\n]\n\"@id\": http://e/s\n",
        ),
        (
            "multiline_flow_quoted_bracket_zero_indent",
            b"\"@context\": [ \"local]\",\n\"https://evil.example/ctx.jsonld\"]\n\"@id\": http://e/s\n",
        ),
        (
            "multiline_flow_first_line_remote",
            b"\"@context\": [ \"https://evil.example/ctx.jsonld\",\n \"local\"]\n\"@id\": http://e/s\n",
        ),
    ];

    for &(name, bytes) in cases {
        assert_remote_context_refused(bytes, Dialect::YamlLd, &format!("yamlld::{name}"));
    }
}

#[test]
fn jtbd_inline_context_and_json_literal_no_false_positive() {
    let jsonld_inline = br#"{"@context":{"ex":"http://example.org/"},"@id":"ex:s","ex:p":"o"}"#;
    assert_not_remote_context(jsonld_inline, Dialect::JsonLd, "jsonld::inline_prefix_map");

    let jsonld_json_literal = br#"{"@id":"http://e/s","http://e/p":{"@type":"@json","@value":{"@context":"https://example.org/data-only.jsonld"}}}"#;
    assert_not_remote_context(
        jsonld_json_literal,
        Dialect::JsonLd,
        "jsonld::json_literal_embedded_context",
    );

    let yamlld_inline = b"\"@context\":\n  ex: http://example.org/\n\"@id\": ex:s\nex:p: o\n";
    assert_not_remote_context(yamlld_inline, Dialect::YamlLd, "yamlld::inline_prefix_map");

    let yamlld_multiline_flow_inline =
        b"\"@context\": [\n  {\n    ex: http://example.org/\n  }\n]\n\"@id\": ex:s\nex:p: o\n";
    assert_not_remote_context(
        yamlld_multiline_flow_inline,
        Dialect::YamlLd,
        "yamlld::multiline_flow_inline_prefix_map",
    );
}

#[test]
fn jtbd_yamlld_dos_vectors_fail_closed() {
    // 1. Self-referential cyclic anchor: &a *a
    let self_cycle = b"a: &a *a\n\"@context\": *a\n\"@id\": http://e/s\n";
    assert_remote_context_refused(self_cycle, Dialect::YamlLd, "yamlld::self_cycle_anchor");

    // 2. Mutual alias cycle: &a *b / &b *a
    let mutual_cycle = b"a: &a *b\nb: &b *a\n\"@context\": *a\n\"@id\": http://e/s\n";
    assert_remote_context_refused(mutual_cycle, Dialect::YamlLd, "yamlld::mutual_cycle_alias");

    // 3. Deep flow nesting beyond MAX_YAML_DEPTH (64)
    let depth = 80;
    let mut deep_flow = String::with_capacity(depth * 2 + 64);
    deep_flow.push_str("\"@context\": ");
    for _ in 0..depth {
        deep_flow.push('[');
    }
    deep_flow.push_str("\"ctx.jsonld\"");
    for _ in 0..depth {
        deep_flow.push(']');
    }
    deep_flow.push_str("\n\"@id\": http://e/s\n");
    assert_remote_context_refused(
        deep_flow.as_bytes(),
        Dialect::YamlLd,
        "yamlld::deep_flow_nesting",
    );

    // 4. Exponential DAG alias expansion ("billion laughs"): 2^16 = 65536 > MAX_YAML_STEPS (4096)
    let mut dag = String::from("n0: &n0 \"ctx.jsonld\"\n");
    for i in 1..=16 {
        dag.push_str(&format!("n{i}: &n{i} [*n{}, *n{}]\n", i - 1, i - 1));
    }
    dag.push_str("\"@context\": *n16\n\"@id\": http://e/s\n");
    assert_remote_context_refused(dag.as_bytes(), Dialect::YamlLd, "yamlld::dag_alias_bomb");

    // 5. Anchor table cap exceeded (> MAX_YAML_ANCHORS = 256)
    let mut many_anchors = String::new();
    for i in 0..=260 {
        many_anchors.push_str(&format!("k{i}: &a{i} \"ctx.jsonld\"\n"));
    }
    many_anchors.push_str("\"@context\": *a0\n\"@id\": http://e/s\n");
    assert_remote_context_refused(
        many_anchors.as_bytes(),
        Dialect::YamlLd,
        "yamlld::anchor_cap_exceeded",
    );

    // 6. Valid inline YAML-LD with a small non-cyclic alias still passes (no false positive).
    let valid_alias =
        b"local: &local \"ctx.jsonld\"\n\"@context\": *local\n\"@id\": http://e/s\nhttp://e/p: o\n";
    assert_not_remote_context(valid_alias, Dialect::YamlLd, "yamlld::valid_local_alias");
}
