//! Canonicalization shim over purrdf 5.x. Receipts hash RDFC-1.0 canonical N-Quads
//! (SHA-256 family, the form the pre-5.x purrdf produced), so this pins the explicit
//! `rdfc12` entry point instead of 5.x's new default nested-refinement labelling, and
//! exposes the N-Quads as a plain field, the shape every receipt path here consumes.

use purrdf::rdfc12::{CanonHash, RDFC_V2_CORPUS_POLICY, try_canonicalize_with};
use purrdf::{CanonError, CanonicalizationControl, RdfDataset};

/// Canonical form of a dataset (the N-Quads text receipts hash).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canon {
    /// Canonical N-Quads, every line `'\n'`-terminated.
    pub nquads: String,
}

/// Canonicalize `ds` as RDFC-1.0 (SHA-256) under the corpus search policy.
pub fn try_canonicalize(ds: &RdfDataset) -> Result<Canon, CanonError> {
    let mut control = CanonicalizationControl::new(RDFC_V2_CORPUS_POLICY, None);
    let c = try_canonicalize_with(ds, CanonHash::Sha256, &mut control)?;
    Ok(Canon {
        nquads: c.nquads().to_string(),
    })
}
