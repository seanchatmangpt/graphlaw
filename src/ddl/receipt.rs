//! PRD-9: one receipt per projection. `graph_digest` is truncated
//! `SHA-512[..32](len||domain || len||Canon(G) || len||emitter-id || len||params)`; every emitted
//! file carries its own truncated `SHA-512[..32]` digest; `receipt_digest` folds graph digest and
//! the sorted file digests so one value covers the whole projection. Pure function of its inputs
//! (ARD-1): no clocks, files sorted by path.

use sha2::{Digest, Sha512};

use super::refusal::DdlRefusal;

const DOMAIN_GRAPH: &[u8] = b"graphlaw.ddl.projection.graph.v1";
const DOMAIN_FILE: &[u8] = b"graphlaw.ddl.projection.file.v1";
const DOMAIN_RECEIPT: &[u8] = b"graphlaw.ddl.projection.receipt.v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDigest {
    pub path: String,
    pub blake3_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectionReceipt {
    pub emitter_id: String,
    pub params: String,
    pub graph_digest_hex: String,
    /// Sorted by `path`.
    pub files: Vec<FileDigest>,
    pub receipt_digest_hex: String,
}

fn put(h: &mut Sha512, bytes: &[u8]) {
    h.update((bytes.len() as u64).to_le_bytes());
    h.update(bytes);
}

fn finish_hex32(h: Sha512) -> String {
    hex::encode(&h.finalize()[..32])
}

fn graph_digest(canon: &[u8], emitter_id: &str, params: &str) -> String {
    let mut h = Sha512::new();
    put(&mut h, DOMAIN_GRAPH);
    put(&mut h, canon);
    put(&mut h, emitter_id.as_bytes());
    put(&mut h, params.as_bytes());
    finish_hex32(h)
}

fn file_digest(bytes: &[u8]) -> String {
    let mut h = Sha512::new();
    put(&mut h, DOMAIN_FILE);
    put(&mut h, bytes);
    finish_hex32(h)
}

fn fold(graph_hex: &str, files: &[FileDigest]) -> String {
    let mut h = Sha512::new();
    put(&mut h, DOMAIN_RECEIPT);
    put(&mut h, graph_hex.as_bytes());
    h.update((files.len() as u64).to_le_bytes());
    for f in files {
        put(&mut h, f.path.as_bytes());
        put(&mut h, f.blake3_hex.as_bytes());
    }
    finish_hex32(h)
}

fn drift(detail: String) -> DdlRefusal {
    DdlRefusal::Drift { detail }
}

fn digest_files(files: &[(&str, &[u8])]) -> Result<Vec<FileDigest>, DdlRefusal> {
    let mut out: Vec<FileDigest> = files
        .iter()
        .map(|(p, b)| FileDigest {
            path: (*p).to_string(),
            blake3_hex: file_digest(b),
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    for w in out.windows(2) {
        if w[0].path == w[1].path {
            return Err(DdlRefusal::Malformed {
                detail: format!("duplicate emitted path: {}", w[0].path),
            });
        }
    }
    Ok(out)
}

/// Builds the receipt. `canon_graph_bytes` is `Canon(G)` (RDFC-1.0 N-Quads from
/// `crate::canon::try_canonicalize`, see [`canonical_bytes_from_turtle`]).
/// Duplicate file paths are `Malformed`; `verify` mismatches are `Drift`, so this returns `Result`.
pub fn projection_receipt(
    canon_graph_bytes: &[u8],
    emitter_id: &str,
    params: &str,
    files: &[(&str, &[u8])],
) -> Result<ProjectionReceipt, DdlRefusal> {
    let files = digest_files(files)?;
    let graph_digest_hex = graph_digest(canon_graph_bytes, emitter_id, params);
    let receipt_digest_hex = fold(&graph_digest_hex, &files);
    Ok(ProjectionReceipt {
        emitter_id: emitter_id.to_string(),
        params: params.to_string(),
        graph_digest_hex,
        files,
        receipt_digest_hex,
    })
}

/// Recomputes from the claimed graph bytes and files; any divergence in graph, emitter id,
/// params, file set, or any file byte is `Err`.
pub fn verify(
    receipt: &ProjectionReceipt,
    canon_graph_bytes: &[u8],
    files: &[(&str, &[u8])],
) -> Result<(), DdlRefusal> {
    let fresh = projection_receipt(
        canon_graph_bytes,
        &receipt.emitter_id,
        &receipt.params,
        files,
    )?;
    if fresh.graph_digest_hex != receipt.graph_digest_hex {
        return Err(drift("graph/emitter/params digest mismatch".to_string()));
    }
    if fresh.files.len() != receipt.files.len() {
        return Err(drift(format!(
            "file count mismatch: receipt {} vs actual {}",
            receipt.files.len(),
            fresh.files.len()
        )));
    }
    for (a, b) in fresh.files.iter().zip(receipt.files.iter()) {
        if a != b {
            return Err(drift(format!("file mismatch at {}", b.path)));
        }
    }
    if fresh.receipt_digest_hex != receipt.receipt_digest_hex {
        return Err(drift("receipt digest mismatch".to_string()));
    }
    Ok(())
}

/// `Canon(G)` for a Turtle graph, via `crate::canon::try_canonicalize` (as sql-rdf does).
pub fn canonical_bytes_from_turtle(turtle: &str) -> Result<Vec<u8>, DdlRefusal> {
    let dataset = purrdf::parse_dataset(turtle.as_bytes(), "text/turtle", None).map_err(|e| {
        DdlRefusal::Malformed {
            detail: format!("graph parse refused: {e:?}"),
        }
    })?;
    let canon = crate::canon::try_canonicalize(&dataset).map_err(|e| DdlRefusal::Validator {
        detail: format!("canonicalization refused: {e:?}"),
    })?;
    Ok(canon.nquads.into_bytes())
}
