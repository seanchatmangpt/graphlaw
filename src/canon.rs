//! Canonicalization shim over purrdf 5.x. Receipts hash RDFC-1.0 canonical N-Quads
//! (SHA-256 family, the form the pre-5.x purrdf produced), so this pins the explicit
//! `rdfc12` entry point instead of 5.x's new default nested-refinement labelling, and
//! exposes the N-Quads as a plain field, the shape every receipt path here consumes.

use purrdf::rdfc12::{CanonHash, RDFC_V2_CORPUS_POLICY, try_canonicalize_with};
use purrdf::{CanonError, CanonicalizationControl, RdfDataset};
use sha2::{Digest, Sha512};

/// Canonical form of a dataset (the N-Quads text receipts hash).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canon {
    /// Canonical N-Quads (empty for an empty dataset; otherwise every line `'\n'`-terminated).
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

/// Encode bytes as unpadded Base64url (RFC 4648 §5).
pub fn base64url_no_pad(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let cap = (bytes.len() / 3) * 4
        + match bytes.len() % 3 {
            0 => 0,
            1 => 2,
            _ => 3,
        };
    let mut out = String::with_capacity(cap);
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i];
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] } else { 0 };
        let n = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if i + 1 < bytes.len() {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        }
        if i + 2 < bytes.len() {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        }
        i += 3;
    }
    out
}

/// Compute raw 64-byte SHA-512 digest.
pub fn sha512_bytes(bytes: &[u8]) -> [u8; 64] {
    let digest = Sha512::digest(bytes);
    let mut out = [0u8; 64];
    out.copy_from_slice(&digest);
    out
}

/// Compute 32-byte truncated SHA-512 digest (first 256 bits) for fixed 32-byte
/// binary frame slots (`OcelCausalFrame`, `OcelCausalReceipt`, etc.).
pub fn sha512_32(bytes: &[u8]) -> [u8; 32] {
    let digest = Sha512::digest(bytes);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest[..32]);
    out
}

/// Compute lowercase hex SHA-512 digest (128 hex chars).
pub fn sha512_hex(bytes: &[u8]) -> String {
    hex::encode(Sha512::digest(bytes))
}

/// Compute lowercase hex of the first 32 bytes of SHA-512 (64 hex chars).
pub fn sha512_hex32(bytes: &[u8]) -> String {
    hex::encode(sha512_32(bytes))
}

/// Compute `ni:///sha-512;<base64url>` over arbitrary canonical bytes (zero BLAKE3).
pub fn sha512_ni_digest(bytes: &[u8]) -> String {
    let digest = Sha512::digest(bytes);
    format!("ni:///sha-512;{}", base64url_no_pad(&digest))
}

/// Canonicalize `ds` via RDFC-1.0 and return `(Canon, ni:///sha-512;...)`.
pub fn try_canonicalize_sha512(ds: &RdfDataset) -> Result<(Canon, String), CanonError> {
    let canon = try_canonicalize(ds)?;
    let ni = sha512_ni_digest(canon.nquads.as_bytes());
    Ok((canon, ni))
}

/// Finish a streaming `Sha512` hasher and return the lowercase hex of its first 32 bytes.
pub(crate) fn sha512_finish_hex32(h: Sha512) -> String {
    hex::encode(&h.finalize()[..32])
}

/// Constant-time byte-slice equality using `black_box` to prevent LLVM from
/// lowering the XOR accumulator to short-circuiting `memcmp`.
/// Returns `false` if lengths differ.
pub(crate) fn ct_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    std::hint::black_box(diff) == 0
}

/// Escape an RDF N-Triples/Turtle `STRING_LITERAL_QUOTE` body (without outer quotes):
/// quotes, backslashes, `\n`, `\r`, `\t`, and uppercase `\uXXXX` for C0/DEL control bytes.
pub(crate) fn escape_nt_literal_body(s: &str) -> String {
    use std::fmt::Write as _;
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                let _ = write!(o, "\\u{:04X}", c as u32);
            }
            c => o.push(c),
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ct_eq_bytes_cases() {
        assert!(ct_eq_bytes(b"", b""));
        assert!(ct_eq_bytes(b"graphlaw", b"graphlaw"));
        assert!(!ct_eq_bytes(&[0xaa, 0x55], &[0xaa, 0x54]));
        assert!(!ct_eq_bytes(b"ab", b"abc"));
        assert!(!ct_eq_bytes(b"", b"a"));
    }

    #[test]
    fn escape_nt_literal_body_cases() {
        assert_eq!(escape_nt_literal_body(""), "");
        assert_eq!(escape_nt_literal_body("\""), "\\\"");
        assert_eq!(escape_nt_literal_body("\\"), "\\\\");
        assert_eq!(escape_nt_literal_body("\n"), "\\n");
        assert_eq!(escape_nt_literal_body("\r"), "\\r");
        assert_eq!(escape_nt_literal_body("\t"), "\\t");
        assert_eq!(escape_nt_literal_body("\x00"), "\\u0000");
        assert_eq!(escape_nt_literal_body("\x1f"), "\\u001F");
        assert_eq!(escape_nt_literal_body("\x7f"), "\\u007F");
        assert_eq!(escape_nt_literal_body("hello café 🌍"), "hello café 🌍");
    }

    #[test]
    fn base64url_no_pad_alphabet_and_no_padding() {
        assert_eq!(base64url_no_pad(b""), "");
        assert_eq!(base64url_no_pad(b"f"), "Zg");
        assert_eq!(base64url_no_pad(b"fo"), "Zm8");
        assert_eq!(base64url_no_pad(b"foo"), "Zm9v");
        let enc = base64url_no_pad(b"\xfb\xff\xfe");
        assert_eq!(enc, "-__-");
        for sample in [
            b"".as_slice(),
            b"f",
            b"fo",
            b"foo",
            b"\xfb\xff\xfe",
            b"\xfb\xef",
        ] {
            let s = base64url_no_pad(sample);
            assert!(!s.contains('+'));
            assert!(!s.contains('/'));
            assert!(!s.contains('='));
        }
    }

    #[test]
    fn sha512_finish_hex32_matches_sha512_hex32() {
        let h_empty = Sha512::new();
        assert_eq!(sha512_finish_hex32(h_empty), sha512_hex32(b""));

        let mut h = Sha512::new();
        h.update(b"graph");
        h.update(b"law");
        assert_eq!(sha512_finish_hex32(h), sha512_hex32(b"graphlaw"));
    }
}
