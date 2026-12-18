//! Genesis Conservation bridge: D_genesis = SHA-512(RDFC-1.0(O_genesis*)).
//!
//! The canon path (`src/canon.rs`) produces canonical N-Quads via purrdf's
//! `rdfc12` entry point; `law.rs`'s identity layer digests the same canonical
//! bytes with BLAKE3 (`blake3:...`, law.rs:1053-1067). This module binds the
//! constitution's SHA-512 form onto the identical canonical input, so both
//! digest families move together under any canonical-input mutation.
//! No BLAKE3 here: the SHA-512 is computed directly over `Canon.nquads`.
//!
//! Reuses the existing `sha2` dependency (already pinned in Cargo.toml,
//! `sha2 = { version = "0.10", default-features = false }`) and
//! `canon::try_canonicalize_sha512` — no new dependencies.

use crate::canon::try_canonicalize_sha512;
use purrdf::RdfDataset;
#[cfg(test)]
use sha2::{Digest, Sha512};

/// Typed failure for the genesis digest path (canonicalization failure only;
/// the SHA-512 itself is total).
#[derive(Debug)]
pub struct DigestError {
    /// Underlying canonicalization refusal, message-carrying, never swallowed.
    pub source: purrdf::CanonError,
}

impl std::fmt::Display for DigestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "genesis_digest: canonicalization failed: {}",
            self.source
        )
    }
}

impl std::error::Error for DigestError {}

/// Compute the Genesis Conservation digest of `graph`:
/// `ni:///sha-512;<86-char unpadded base64url>` over the RDFC-1.0 canonical
/// N-Quads of `graph`.
pub fn genesis_digest(graph: &RdfDataset) -> Result<String, DigestError> {
    Ok(genesis_digest_parts(graph)?.0)
}

/// Same canonical input, both forms: `(ni:///sha-512;..., lowercase hex)`.
pub fn genesis_digest_parts(graph: &RdfDataset) -> Result<(String, String), DigestError> {
    let (_canon, ni) = try_canonicalize_sha512(graph).map_err(|source| DigestError { source })?;
    let hex = hex_form(&ni);
    Ok((ni, hex))
}

/// The lowercase hex SHA-512 of the same canonical bytes (recomputed from the
/// canonical N-Quads, not from the ni string, so the two encodings cannot drift).
#[cfg(test)]
fn hex_form_of_canonical(graph: &RdfDataset) -> Result<String, DigestError> {
    let canon = crate::canon::try_canonicalize(graph).map_err(|source| DigestError { source })?;
    Ok(hex::encode(Sha512::digest(canon.nquads.as_bytes())))
}

/// Lowercase hex of the digest whose unpadded-base64url encoding is `ni`.
fn hex_form(ni: &str) -> String {
    let b64 = ni
        .strip_prefix("ni:///sha-512;")
        .expect("ni prefix from sha512_ni_digest");
    let bytes = base64url_decode(b64);
    hex::encode(bytes)
}

/// Unpadded base64url -> bytes (RFC 4648 §5, strict about the alphabet).
fn base64url_decode(s: &str) -> Vec<u8> {
    let mut table = [255u8; 256];
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    for (i, &c) in T.iter().enumerate() {
        table[c as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u32;
    for &c in s.as_bytes() {
        let v = table[c as usize];
        assert!(v != 255, "invalid base64url char in ni digest: {c:?}");
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    debug_assert_eq!(bits, 4, "86-char base64url of 64 octets leaves 4 bits");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ds(ttl: &str) -> std::sync::Arc<RdfDataset> {
        purrdf::parse_dataset(ttl.as_bytes(), "text/turtle", None).expect("parse")
    }

    #[test]
    fn parts_agree() {
        let g = ds("<urn:a> <urn:b> <urn:c> .");
        let (_ni, hex) = genesis_digest_parts(&g).expect("digest");
        assert_eq!(hex_form_of_canonical(&g).expect("hex"), hex);
        assert_eq!(hex.len(), 128);
    }
}
