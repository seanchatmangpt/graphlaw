//! Proof-carrying compilation and SHA-512[..32] sealing for Elixir AST programs.

use crate::canon::{base64url_no_pad, ct_eq_bytes, sha512_32, sha512_bytes};

use super::ast::ExProgram;
use super::emitter::emit_program;
use super::parser::parse_source;
use super::rdf_codec::{from_turtle, to_turtle};
use super::refusals::ExAstError;
use super::validate::validate_program;

/// Domain separation prefix for Elixir AST admission seals (v1).
const SEAL_DOMAIN: &[u8] = b"graphlaw:elixir-ast:seal:v1\0";

/// Build the length-prefixed, domain-separated preimage for sealing `(turtle, source)`.
fn seal_preimage(turtle: &str, source: &str) -> Vec<u8> {
    let turtle_bytes = turtle.as_bytes();
    let source_bytes = source.as_bytes();
    let mut buf =
        Vec::with_capacity(SEAL_DOMAIN.len() + 8 + turtle_bytes.len() + 8 + source_bytes.len());
    buf.extend_from_slice(SEAL_DOMAIN);
    buf.extend_from_slice(&(turtle_bytes.len() as u64).to_le_bytes());
    buf.extend_from_slice(turtle_bytes);
    buf.extend_from_slice(&(source_bytes.len() as u64).to_le_bytes());
    buf.extend_from_slice(source_bytes);
    buf
}

/// Compute `(admission_seal, seal_hex, ni_digest)` in a single SHA-512 pass over `preimage`.
fn digest_seal(preimage: &[u8]) -> ([u8; 32], String, String) {
    let full = sha512_bytes(preimage);
    let mut seal = [0u8; 32];
    seal.copy_from_slice(&full[..32]);
    let seal_hex = hex::encode(seal);
    let ni_digest = format!("ni:///sha-512;{}", base64url_no_pad(&full));
    (seal, seal_hex, ni_digest)
}

/// Validated Elixir AST program paired with its canonical source, RDF Turtle graph,
/// and domain-separated SHA-512[..32] admission seal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledElixir {
    /// Validated Elixir AST program.
    pub program: ExProgram,
    /// Canonical Elixir source text emitted from `program`.
    pub source: String,
    /// Canonical RDF Turtle serialization emitted from `program`.
    pub turtle: String,
    /// Truncated 32-byte SHA-512 admission seal over `(turtle, source)`.
    pub admission_seal: [u8; 32],
    /// Lowercase hexadecimal encoding (64 chars) of `admission_seal`.
    pub seal_hex: String,
    /// RFC 6920 `ni:///sha-512;<base64url>` digest over the seal preimage.
    pub ni_digest: String,
}

impl CompiledElixir {
    /// Recompute `admission_seal`, `seal_hex`, and `ni_digest` from `(self.turtle, self.source)`
    /// and verify all three in constant time.
    pub fn verify_seal(&self) -> bool {
        let preimage = seal_preimage(&self.turtle, &self.source);
        let (expected_seal, expected_hex, expected_ni) = digest_seal(&preimage);
        ct_eq_bytes(&self.admission_seal, &expected_seal)
            && ct_eq_bytes(self.seal_hex.as_bytes(), expected_hex.as_bytes())
            && ct_eq_bytes(self.ni_digest.as_bytes(), expected_ni.as_bytes())
    }
}

/// Compute the domain-separated SHA-512[..32] admission seal over:
/// `b"graphlaw:elixir-ast:seal:v1\0" || len(turtle) as u64 LE || turtle || len(source) as u64 LE || source`.
pub fn compute_seal(turtle: &str, source: &str) -> [u8; 32] {
    sha512_32(&seal_preimage(turtle, source))
}

/// Validate `program`, emit canonical Elixir source and RDF Turtle, and seal the artifact.
pub fn compile_program(program: ExProgram) -> Result<CompiledElixir, ExAstError> {
    validate_program(&program)?;
    let source = emit_program(&program);
    let turtle = to_turtle(&program);
    let preimage = seal_preimage(&turtle, &source);
    let (admission_seal, seal_hex, ni_digest) = digest_seal(&preimage);
    Ok(CompiledElixir {
        program,
        source,
        turtle,
        admission_seal,
        seal_hex,
        ni_digest,
    })
}

/// Parse Elixir source text, then validate, emit, and seal the resulting program.
pub fn compile_source(src: &str) -> Result<CompiledElixir, ExAstError> {
    let program = parse_source(src)?;
    compile_program(program)
}

/// Parse an RDF Turtle AST graph, then validate, emit, and seal the resulting program.
pub fn compile_turtle(turtle: &str) -> Result<CompiledElixir, ExAstError> {
    let program = from_turtle(turtle)?;
    compile_program(program)
}

#[cfg(test)]
mod tests {
    use super::{compile_source, digest_seal};
    use crate::canon::{sha512_32, sha512_hex32, sha512_ni_digest};

    #[test]
    fn digest_seal_matches_canon_helpers() {
        let samples: &[&[u8]] = &[
            b"",
            b"graphlaw",
            b"graphlaw:elixir-ast:seal:v1\0\x01\x00\x00\x00\x00\x00\x00\x00a",
            &[0x00, 0xff, 0x80, 0x7f, 0x42],
        ];
        for &preimage in samples {
            let (seal, seal_hex, ni_digest) = digest_seal(preimage);
            assert_eq!(seal, sha512_32(preimage));
            assert_eq!(seal_hex, sha512_hex32(preimage));
            assert_eq!(ni_digest, sha512_ni_digest(preimage));
        }
    }

    #[test]
    fn verify_seal_accepts_fresh_and_rejects_flipped_seal_hex() {
        const SRC: &str = "\
defmodule Math.Adder do
  def add(a, b) do
    a + b
  end
end
";
        let compiled = compile_source(SRC).expect("valid source must compile");
        assert!(compiled.verify_seal());

        let mut tampered = compiled;
        let mut bytes = tampered.seal_hex.into_bytes();
        bytes[0] = if bytes[0] == b'0' { b'1' } else { b'0' };
        tampered.seal_hex = String::from_utf8(bytes).expect("valid ASCII hex");
        assert!(!tampered.verify_seal());
    }
}
