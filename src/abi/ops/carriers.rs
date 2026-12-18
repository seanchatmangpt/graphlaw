//! `carrier_project` / `carrier_decode`: lossless byte-cover codecs
//! (purrdf-yaml, purrdf-json, purrdf-toml, purrdf-markdown) as ABI ops.
//!
//! `carrier_project` turns source text into an RDF 1.2 byte cover (N-Quads) and
//! proves, in-process, that the cover decodes back to the exact source bytes.
//! `carrier_decode` reconstructs the source bytes from a cover supplied as a
//! data spec. Every resource bound is part of the codec profile identity and is
//! a fixed constant here (identical in both ops, so a cover projected by one
//! always decodes under the other); callers may only tighten the source-byte cap.
//! Pool/thread-free by construction: no codec here spawns threads.
//!
//! xml / cbor (`purrdf-lex`) are lexical layers with no to-RDF carrier API and
//! are refused typed (`CarrierUnsupportedCodec`), never silently skipped.

use std::sync::Arc;

use purrdf::RdfDataset;
use serde_json::{Value, json};

use super::super::{
    Fail, Res, bad, check_limit, fail_with_details, nquads_of, opt_str_strict, spec_of,
    state_field, str_field,
};
use crate::dialect::{Dialect, Engine, Refusal, RefusalKind};
use crate::law::LawState;

/// Most source bytes a `carrier_project` request may carry.
pub const MAX_CARRIER_SOURCE_BYTES: usize = 4 * 1024 * 1024;
/// Most bytes of cover N-Quads `carrier_decode` accepts / `carrier_project` returns.
pub const MAX_CARRIER_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Most quads a projected cover may hold.
pub const MAX_CARRIER_QUADS: usize = 500_000;
/// Most syntax nodes / value occurrences admitted by a codec.
pub const MAX_CARRIER_NODES: usize = 100_000;
/// Deepest container nesting admitted by a codec.
pub const MAX_CARRIER_DEPTH: usize = 64;
/// Ceiling on per-phase codec working storage, in bytes (fits the 64 MiB wasm sandbox).
pub const MAX_CARRIER_MODEL_BYTES: usize = 32 * 1024 * 1024;
const MAX_MESSAGE_BYTES: usize = 512;
const DEFAULT_SOURCE: &str = "https://example.org/carrier/source";

#[derive(Clone, Copy)]
enum Codec {
    Yaml,
    Json,
    Toml,
    Markdown,
}

impl Codec {
    fn name(self) -> &'static str {
        match self {
            Codec::Yaml => "yaml",
            Codec::Json => "json",
            Codec::Toml => "toml",
            Codec::Markdown => "markdown",
        }
    }
}

fn codec_of(v: &Value) -> Res<Codec> {
    match str_field(v, "codec")? {
        "yaml" | "yml" => Ok(Codec::Yaml),
        "json" => Ok(Codec::Json),
        "toml" => Ok(Codec::Toml),
        "markdown" | "md" => Ok(Codec::Markdown),
        other @ ("xml" | "cbor") => Err(fail_with_details(
            Refusal {
                kind: RefusalKind::Unsupported,
                dialect: None,
                engine: Some(Engine::PurRdf),
                message: format!("codec `{other}` is a lexical layer with no to-RDF carrier API")
                    .into(),
            },
            json!({"code": "CarrierUnsupportedCodec", "codec": other}),
        )),
        other => Err(bad(format!("unknown carrier codec `{other}`"))),
    }
}

fn bounded(s: &str) -> String {
    if s.len() <= MAX_MESSAGE_BYTES {
        return s.to_owned();
    }
    let mut n = MAX_MESSAGE_BYTES;
    while n > 0 && !s.is_char_boundary(n) {
        n -= 1;
    }
    format!("{}…[truncated {} bytes]", &s[..n], s.len() - n)
}

fn resource_limit(name: &str, max: u64) -> Fail {
    fail_with_details(
        Refusal {
            kind: RefusalKind::ResourceLimit,
            dialect: None,
            engine: Some(Engine::PurRdf),
            message: format!("carrier resource limit `{name}` exceeded (max {max})").into(),
        },
        json!({"code": "ResourceLimit", "limit": name, "max": max}),
    )
}

fn rejected(codec: Codec, err: &dyn std::fmt::Debug) -> Fail {
    fail_with_details(
        Refusal {
            kind: RefusalKind::EngineRejected,
            dialect: None,
            engine: Some(Engine::PurRdf),
            message: bounded(&format!("{} carrier refused: {err:?}", codec.name())).into(),
        },
        json!({"code": "CarrierRefused", "codec": codec.name()}),
    )
}

const STORAGE: &str = "carrier_storage_bytes";

fn yaml_err(e: purrdf::yaml::YamlError) -> Fail {
    use purrdf::yaml::YamlError as E;
    match e {
        E::Limit { resource, limit } => resource_limit(resource, limit as u64),
        E::Storage(_) => resource_limit(STORAGE, MAX_CARRIER_MODEL_BYTES as u64),
        other => rejected(Codec::Yaml, &other),
    }
}

fn json_err(e: purrdf::json::JsonError) -> Fail {
    use purrdf::json::JsonError as E;
    match e {
        E::Limit { resource, limit } => resource_limit(resource, limit),
        E::Storage(_) => resource_limit(STORAGE, MAX_CARRIER_MODEL_BYTES as u64),
        other => rejected(Codec::Json, &other),
    }
}

fn toml_err(e: purrdf::toml::TomlError) -> Fail {
    use purrdf::toml::TomlError as E;
    match e {
        E::Limit {
            resource, limit, ..
        } => resource_limit(resource, limit),
        E::Storage(_) => resource_limit(STORAGE, MAX_CARRIER_MODEL_BYTES as u64),
        other => rejected(Codec::Toml, &other),
    }
}

fn md_err(e: purrdf::markdown::MarkdownError) -> Fail {
    use purrdf::markdown::{MarkdownError as E, SyntaxError as S};
    match e {
        E::Syntax(S::Limit {
            resource, limit, ..
        }) => resource_limit(resource, limit),
        other => rejected(Codec::Markdown, &other),
    }
}

fn yaml_profile() -> Res<purrdf::yaml::Profile> {
    use purrdf::yaml as y;
    let mut b = y::Bounds::standard();
    b.syntax.syntax.max_input_bytes = MAX_CARRIER_SOURCE_BYTES;
    b.syntax.syntax.max_allocation_bytes = MAX_CARRIER_MODEL_BYTES;
    b.syntax.syntax.max_occurrences = MAX_CARRIER_NODES as u64;
    b.syntax.syntax.max_depth = MAX_CARRIER_DEPTH;
    b.syntax.max_documents = 10_000;
    b.max_cover_spans = 2 * MAX_CARRIER_NODES + 1;
    b.max_partition_bytes = MAX_CARRIER_MODEL_BYTES;
    b.max_statements = MAX_CARRIER_QUADS;
    b.max_payload_bytes = MAX_CARRIER_MODEL_BYTES;
    b.max_projection_bytes = MAX_CARRIER_MODEL_BYTES;
    b.max_decode_bytes = MAX_CARRIER_MODEL_BYTES;
    let vocabulary = y::Vocabulary::standard().map_err(yaml_err)?;
    y::Profile::new("graphlaw-carrier-yaml", 1, vocabulary, b).map_err(yaml_err)
}

fn json_profile() -> Res<purrdf::json::Profile> {
    use purrdf::json as j;
    let b = j::Bounds {
        max_source_bytes: MAX_CARRIER_SOURCE_BYTES as u64,
        max_values: MAX_CARRIER_NODES as u32,
        max_depth: MAX_CARRIER_DEPTH as u16,
        max_pointer_bytes: MAX_CARRIER_OUTPUT_BYTES as u64,
    };
    let vocabulary = j::Vocabulary::standard().map_err(json_err)?;
    j::Profile::new("graphlaw-carrier-json", 1, vocabulary, b).map_err(json_err)
}

fn toml_profile() -> Res<purrdf::toml::Profile> {
    use purrdf::toml as t;
    let b = t::Bounds {
        max_source_bytes: MAX_CARRIER_SOURCE_BYTES as u64,
        max_nodes: MAX_CARRIER_NODES as u32,
        max_depth: MAX_CARRIER_DEPTH as u32,
        max_model_bytes: MAX_CARRIER_MODEL_BYTES as u64,
    };
    let vocabulary = t::Vocabulary::standard().map_err(toml_err)?;
    t::Profile::new("graphlaw-carrier-toml", 1, vocabulary, b).map_err(toml_err)
}

fn md_profile() -> Res<purrdf::markdown::Profile> {
    use purrdf::markdown as m;
    let vocabulary = m::Vocabulary::standard().map_err(md_err)?;
    Ok(m::Profile::new("graphlaw-carrier-markdown", 1, vocabulary))
}

fn md_limits() -> purrdf::markdown::SyntaxLimits {
    purrdf::markdown::SyntaxLimits {
        source_bytes: MAX_CARRIER_SOURCE_BYTES,
        auxiliary_bytes: MAX_CARRIER_MODEL_BYTES,
        work: 200_000_000,
        containers: MAX_CARRIER_DEPTH,
        nesting: MAX_CARRIER_DEPTH,
        link_part_bytes: 64 * 1024,
    }
}

/// (root IRI, cover, N-Quads, bytes decoded back in-process)
struct Cover {
    root: String,
    nquads: String,
    quads: usize,
    decoded: String,
}

fn cover_of(codec: Codec, text: &str, source: &str) -> Res<Cover> {
    let (root, nquads, quads, decoded) = match codec {
        Codec::Yaml => {
            use purrdf::yaml as y;
            let profile = yaml_profile()?;
            let doc = y::analyze(
                y::SourceDocument {
                    id: source,
                    bytes: text.as_bytes(),
                },
                &profile,
            )
            .map_err(yaml_err)?;
            let root = doc.id().to_owned();
            let ds = y::project(&doc, &profile).map_err(yaml_err)?;
            let decoded = y::decode_stream(&ds, &root, &profile).map_err(yaml_err)?;
            let (nq, n) = serialize(&ds)?;
            (root, nq, n, decoded)
        }
        Codec::Json => {
            use purrdf::json as j;
            let profile = json_profile()?;
            let doc = j::analyze(
                j::SourceDocument {
                    id: source,
                    bytes: text.as_bytes(),
                },
                &profile,
            )
            .map_err(json_err)?;
            let root = doc.id().to_owned();
            let ds: Arc<RdfDataset> = j::project(&doc, &profile).map_err(json_err)?;
            let decoded = j::decode_document(&ds, &root, &profile).map_err(json_err)?;
            let (nq, n) = serialize(&ds)?;
            (root, nq, n, decoded)
        }
        Codec::Toml => {
            use purrdf::toml as t;
            let profile = toml_profile()?;
            let doc = t::analyze(
                t::SourceDocument {
                    id: source,
                    bytes: text.as_bytes(),
                },
                &profile,
            )
            .map_err(toml_err)?;
            let root = doc.id().to_owned();
            let ds: Arc<RdfDataset> = t::project(&doc, &profile).map_err(toml_err)?;
            let decoded = t::decode_document(&ds, &root, &profile).map_err(toml_err)?;
            let (nq, n) = serialize(&ds)?;
            (root, nq, n, decoded)
        }
        Codec::Markdown => {
            use purrdf::markdown as m;
            let profile = md_profile()?;
            let doc = m::analyze_with_limits(
                &m::SourceDocument {
                    id: source,
                    bytes: text.as_bytes(),
                },
                &profile,
                md_limits(),
            )
            .map_err(md_err)?;
            let nq: String = m::render(&doc).iter().map(|c| c.turtle.as_str()).collect();
            let quads = nq.lines().filter(|l| !l.is_empty()).count();
            check_limit("carrier_quads", quads, MAX_CARRIER_QUADS)?;
            check_limit("carrier_output_bytes", nq.len(), MAX_CARRIER_OUTPUT_BYTES)?;
            let state = LawState::parse(nq.as_bytes(), Dialect::NTriples, None)?;
            let decoded = m::decode_document(state.dataset(), &profile.vocabulary, source)
                .map_err(|e| rejected(Codec::Markdown, &e))?;
            (source.to_owned(), nq, quads, decoded)
        }
    };
    Ok(Cover {
        root,
        nquads,
        quads,
        decoded,
    })
}

fn serialize(ds: &RdfDataset) -> Res<(String, usize)> {
    let quads = ds.quad_count();
    check_limit("carrier_quads", quads, MAX_CARRIER_QUADS)?;
    let nq = nquads_of(ds)?;
    check_limit("carrier_output_bytes", nq.len(), MAX_CARRIER_OUTPUT_BYTES)?;
    Ok((nq, quads))
}

fn source_cap(v: &Value) -> Res<usize> {
    match v.get("max_source_bytes") {
        None | Some(Value::Null) => Ok(MAX_CARRIER_SOURCE_BYTES),
        Some(n) => {
            let n = n
                .as_u64()
                .ok_or_else(|| bad("`max_source_bytes` must be an unsigned integer"))?;
            Ok(usize::try_from(n)
                .unwrap_or(usize::MAX)
                .min(MAX_CARRIER_SOURCE_BYTES))
        }
    }
}

pub(in crate::abi) fn op_carrier_project(v: &Value) -> Res<Value> {
    let codec = codec_of(v)?;
    let text = str_field(v, "text")?;
    check_limit("carrier_source_bytes", text.len(), source_cap(v)?)?;
    let source = opt_str_strict(v, "source")?.unwrap_or(DEFAULT_SOURCE);
    let cover = cover_of(codec, text, source)?;
    if cover.decoded != text {
        return Err(fail_with_details(
            Refusal {
                kind: RefusalKind::EngineRejected,
                dialect: None,
                engine: Some(Engine::PurRdf),
                message: format!(
                    "{} carrier roundtrip mismatch: decoded bytes differ from source",
                    codec.name()
                )
                .into(),
            },
            json!({
                "code": "CarrierRoundtripFailed",
                "codec": codec.name(),
                "source_bytes": text.len(),
                "decoded_bytes": cover.decoded.len(),
            }),
        ));
    }
    Ok(json!({
        "codec": codec.name(),
        "root": cover.root,
        "nquads": cover.nquads,
        "quads": cover.quads,
        "source_bytes": text.len(),
        "roundtrip": true,
    }))
}

pub(in crate::abi) fn op_carrier_decode(v: &Value) -> Res<Value> {
    let codec = codec_of(v)?;
    let root = str_field(v, "root")?;
    let cover_text = str_field(spec_of(v, "data")?, "text")?;
    check_limit(
        "carrier_decode_input_bytes",
        cover_text.len(),
        MAX_CARRIER_OUTPUT_BYTES,
    )?;
    let data = state_field(v, "data")?;
    check_limit("carrier_quads", data.quad_count(), MAX_CARRIER_QUADS)?;
    let ds: &RdfDataset = data.dataset();
    let text = match codec {
        Codec::Yaml => purrdf::yaml::decode_stream(ds, root, &yaml_profile()?).map_err(yaml_err)?,
        Codec::Json => {
            purrdf::json::decode_document(ds, root, &json_profile()?).map_err(json_err)?
        }
        Codec::Toml => {
            purrdf::toml::decode_document(ds, root, &toml_profile()?).map_err(toml_err)?
        }
        Codec::Markdown => purrdf::markdown::decode_document(ds, &md_profile()?.vocabulary, root)
            .map_err(|e| rejected(Codec::Markdown, &e))?,
    };
    check_limit("carrier_source_bytes", text.len(), MAX_CARRIER_SOURCE_BYTES)?;
    Ok(json!({"codec": codec.name(), "text": text, "bytes": text.len()}))
}
