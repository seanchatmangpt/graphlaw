//! ABI ops `columnar_project` / `columnar_read`: the `purrdf-columnar` five-table
//! Parquet codec, in memory only.
//!
//! * `columnar_project` — dataset spec -> five Parquet files (base64, keyed by
//!   `Table::name()`) plus a manifest (per-table rows/bytes/SHA-512, the
//!   `PURRCOLM` source manifest). Written through `write_to` into `Vec` sinks;
//!   no filesystem, no threads, so the op is identical on host and
//!   `wasm32-wasip1`. `WriteOptions::default()` throughout.
//! * `columnar_read` — five base64 Parquet files -> N-Quads, via the strict
//!   `purrdf_columnar::read` path (profile, canonical order, blob digests).
//!
//! Every cap is a typed `ResourceLimit`; codec refusals are typed
//! `EngineRejected` (N-Quads dialect) with the native diagnostic bounded.

use purrdf::ContentStore;
use purrdf_columnar::{
    ColumnarError, ColumnarSinkError, ParquetFiles, Table, WriteOptions, read, source_manifest,
    write_to,
};
use serde_json::{Map, Value, json};

use super::super::{Fail, Res, bad, check_limit, fail_with_details, limit, nquads_of, state_field};
use crate::dialect::{Dialect, Refusal, RefusalKind};

/// Most quads accepted by `columnar_project`.
pub const MAX_COLUMNAR_INPUT_QUADS: usize = 20_000;
/// Most Parquet bytes (all five tables together) `columnar_project` will emit.
pub const MAX_COLUMNAR_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Most decoded Parquet bytes (all five tables together) `columnar_read` accepts.
pub const MAX_COLUMNAR_READ_INPUT_BYTES: usize = 8 * 1024 * 1024;
/// Most quads `columnar_read` will return.
pub const MAX_COLUMNAR_READ_QUADS: usize = 200_000;
/// Most bytes of N-Quads `columnar_read` will materialize in its response.
pub const MAX_COLUMNAR_READ_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(char::from(B64[(n >> 18) as usize & 63]));
        out.push(char::from(B64[(n >> 12) as usize & 63]));
        out.push(if chunk.len() > 1 {
            char::from(B64[(n >> 6) as usize & 63])
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            char::from(B64[n as usize & 63])
        } else {
            '='
        });
    }
    out
}

/// Strict RFC 4648 decode: standard alphabet, mandatory padding, no whitespace.
fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if !b.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    let groups = b.len() / 4;
    for (gi, g) in b.chunks(4).enumerate() {
        let last = gi + 1 == groups;
        let pad = g.iter().rev().take_while(|c| **c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for (i, c) in g.iter().enumerate() {
            let v = if i >= 4 - pad {
                0
            } else {
                B64.iter().position(|a| a == c)? as u32
            };
            n = (n << 6) | v;
        }
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
}

fn clamp(v: u64) -> usize {
    usize::try_from(v).unwrap_or(usize::MAX)
}

/// Map a native codec error: size/storage exhaustion is `ResourceLimit`, the
/// rest is a bounded `EngineRejected`.
fn columnar_fail(e: ColumnarError) -> Fail {
    match e {
        ColumnarError::LimitExceeded {
            context,
            value,
            maximum,
        } => limit(context, clamp(value), clamp(maximum)),
        e @ ColumnarError::Storage(_) => fail_with_details(
            Refusal {
                kind: RefusalKind::ResourceLimit,
                dialect: None,
                engine: None,
                message: format!("resource limit `columnar_storage` exceeded: {e}").into(),
            },
            json!({"code": "ResourceLimit", "limit": "columnar_storage"}),
        ),
        other => Fail::from(Refusal::engine_display(Dialect::NQuads, other)),
    }
}

pub(in crate::abi) fn op_columnar_project(v: &Value) -> Res<Value> {
    let data = state_field(v, "data")?;
    check_limit(
        "columnar_input_quads",
        data.quad_count(),
        MAX_COLUMNAR_INPUT_QUADS,
    )?;
    let blobs = ContentStore::new();
    let mut files: Vec<(Table, Vec<u8>)> = Table::ALL.iter().map(|t| (*t, Vec::new())).collect();
    let mut total = 0usize;
    let report = write_to(
        &**data.dataset(),
        &blobs,
        &WriteOptions::default(),
        |table, chunk| {
            total = total.saturating_add(chunk.len());
            if total > MAX_COLUMNAR_OUTPUT_BYTES {
                return Err(total);
            }
            if let Some((_, buf)) = files.iter_mut().find(|(t, _)| *t == table) {
                buf.extend_from_slice(chunk);
            }
            Ok(())
        },
    )
    .map_err(|e| match e {
        ColumnarSinkError::Sink { cause, .. } => {
            limit("columnar_output_bytes", cause, MAX_COLUMNAR_OUTPUT_BYTES)
        }
        ColumnarSinkError::Codec(c) => columnar_fail(c),
        other => Fail::from(Refusal::engine(Dialect::NQuads, other)),
    })?;
    let arr: [Vec<u8>; 5] = files
        .into_iter()
        .map(|(_, b)| b)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| bad("columnar writer did not produce five tables"))?;
    let parquet = ParquetFiles::from_array(arr);
    let mut tables = Vec::with_capacity(5);
    let mut file_map = Map::new();
    for ((table, bytes), rep) in parquet.iter().zip(report.tables.iter()) {
        tables.push(json!({
            "table": table.name(),
            "file": table.file_name(),
            "bytes": bytes.len(),
            "rows": rep.rows,
            "row_groups": rep.row_groups,
            "data_pages": rep.data_pages,
            "sha512": format!("sha512:{}", crate::canon::sha512_hex(bytes)),
        }));
        file_map.insert(table.name().to_owned(), Value::String(b64_encode(bytes)));
    }
    let manifest = source_manifest(&parquet).map_err(columnar_fail)?;
    Ok(json!({
        "files": file_map,
        "manifest": {
            "tables": tables,
            "total_bytes": total,
            "source_manifest_b64": b64_encode(&manifest),
            "source_manifest_sha512": format!("sha512:{}", crate::canon::sha512_hex(&manifest)),
        },
        "lossless": report.losses.is_empty(),
    }))
}

pub(in crate::abi) fn op_columnar_read(v: &Value) -> Res<Value> {
    let spec = v
        .get("files")
        .and_then(Value::as_object)
        .ok_or_else(|| bad("missing object field `files`"))?;
    if let Some(k) = spec
        .keys()
        .find(|k| !Table::ALL.iter().any(|t| t.name() == k.as_str()))
    {
        return Err(bad(format!("unknown table `{k}` in `files`")));
    }
    let mut decoded: Vec<Vec<u8>> = Vec::with_capacity(5);
    let mut total = 0usize;
    for table in Table::ALL {
        let s = spec
            .get(table.name())
            .and_then(Value::as_str)
            .ok_or_else(|| bad(format!("missing base64 string `files.{}`", table.name())))?;
        // Bound by encoded length BEFORE decoding.
        total = total.saturating_add(s.len() / 4 * 3);
        check_limit(
            "columnar_read_input_bytes",
            total,
            MAX_COLUMNAR_READ_INPUT_BYTES,
        )?;
        decoded.push(
            b64_decode(s)
                .ok_or_else(|| bad(format!("`files.{}` is not valid base64", table.name())))?,
        );
    }
    let arr: [Vec<u8>; 5] = decoded
        .try_into()
        .map_err(|_| bad("expected exactly five tables"))?;
    let got = read(&ParquetFiles::from_array(arr)).map_err(columnar_fail)?;
    check_limit(
        "columnar_read_quads",
        got.dataset.quad_count(),
        MAX_COLUMNAR_READ_QUADS,
    )?;
    let nquads = nquads_of(&got.dataset)?;
    check_limit(
        "columnar_read_output_bytes",
        nquads.len(),
        MAX_COLUMNAR_READ_OUTPUT_BYTES,
    )?;
    let blob_bytes: usize = got.blobs.iter().map(|(_, p)| p.len()).sum();
    Ok(json!({
        "nquads": nquads,
        "quads": got.dataset.quad_count(),
        "blobs": got.blobs.iter().count(),
        "blob_bytes": blob_bytes,
        "lossless": got.losses.is_empty(),
    }))
}
