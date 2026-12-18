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
//! Note on `yamlld`: the `@context` fixtures below are JSON-form YAML-LD because
//! `src/dialect/refusal.rs::jsonld_remote_context` currently decodes only via
//! `serde_json::from_slice`, so non-JSON YAML-LD bypasses the pre-parse guard.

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
