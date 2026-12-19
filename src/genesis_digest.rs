//! Genesis Conservation bridge: D_genesis = SHA-512(RDFC-1.0(O_genesis*)).
//!
//! The canon path (`src/canon.rs`) produces canonical N-Quads via purrdf's
//! `rdfc12` entry point; `law.rs`'s identity layer digests the same canonical
//! bytes with truncated SHA-512 (`SHA-512[..32]`). This module binds the
//! constitution's full SHA-512 form onto the identical canonical input, so both
//! digest forms move together under any canonical-input mutation.
//!
//! Reuses the existing `sha2` dependency (already pinned in Cargo.toml,
//! `sha2 = { version = "0.10", default-features = false }`) and
//! `canon::try_canonicalize_sha512` — no new dependencies.

use crate::canon::{sha512_hex, sha512_ni_digest, try_canonicalize, try_canonicalize_sha512};
use purrdf::RdfDataset;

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

impl std::error::Error for DigestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// Compute the Genesis Conservation digest of `graph`:
/// `ni:///sha-512;<86-char unpadded base64url>` over the RDFC-1.0 canonical
/// N-Quads of `graph`.
pub fn genesis_digest(graph: &RdfDataset) -> Result<String, DigestError> {
    try_canonicalize_sha512(graph)
        .map(|(_canon, ni)| ni)
        .map_err(|source| DigestError { source })
}

/// Same canonical input, both forms: `(ni:///sha-512;..., lowercase hex)`.
///
/// Both encodings are computed directly from the same canonical N-Quads bytes
/// so there is no base64url decode round-trip, no panic path, and no drift.
pub fn genesis_digest_parts(graph: &RdfDataset) -> Result<(String, String), DigestError> {
    let canon = try_canonicalize(graph).map_err(|source| DigestError { source })?;
    let raw = canon.nquads.as_bytes();
    Ok((sha512_ni_digest(raw), sha512_hex(raw)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha512};

    fn ds(ttl: &str) -> std::sync::Arc<RdfDataset> {
        purrdf::parse_dataset(ttl.as_bytes(), "text/turtle", None).expect("parse")
    }

    #[test]
    fn parts_agree() {
        let g = ds("<urn:a> <urn:b> <urn:c> .");
        let (ni, hex) = genesis_digest_parts(&g).expect("digest");
        let canon = try_canonicalize(&g).expect("canon");
        let expected_hex = hex::encode(Sha512::digest(canon.nquads.as_bytes()));
        assert_eq!(expected_hex, hex);
        assert_eq!(genesis_digest(&g).expect("ni"), ni);
        assert_eq!(hex.len(), 128);
    }

    #[test]
    fn digest_error_display_and_source() {
        use std::error::Error;

        let err = DigestError {
            source: purrdf::CanonError::Stopped,
        };
        let display = err.to_string();
        assert!(display.starts_with("genesis_digest: canonicalization failed: "));
        assert!(display.contains(&err.source.to_string()));

        let src = err.source().expect("DigestError::source must return Some");
        assert_eq!(src.to_string(), err.source.to_string());
    }
}
