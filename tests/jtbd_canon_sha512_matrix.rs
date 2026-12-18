//! Joe Armstrong-style JTBD cross-product benchmark court for SHA-512 canonical digests.
//!
//! Job: Produce deterministic content digests with zero BLAKE3 across
//! `{single_triple, shared_bnodes, named_graphs, unicode_literal, multi_triple_reordered}`.

#![cfg(feature = "abi")]

use std::sync::Arc;
use std::time::Instant;

use graphlaw::canon::{
    sha512_32, sha512_bytes, sha512_hex, sha512_hex32, sha512_ni_digest, try_canonicalize,
    try_canonicalize_sha512,
};
use graphlaw::genesis_digest::{genesis_digest, genesis_digest_parts};
use graphlaw::purrdf::{RdfDataset, parse_dataset};

const NI_PREFIX: &str = "ni:///sha-512;";
const NI_PREFIX_LEN: usize = 14;
const NI_PAYLOAD_LEN: usize = 86;
const NI_TOTAL_LEN: usize = NI_PREFIX_LEN + NI_PAYLOAD_LEN;

struct Cell {
    name: &'static str,
    media_type: &'static str,
    input: &'static str,
    reordered: &'static str,
    mutated: &'static str,
}

const MATRIX: &[Cell] = &[
    Cell {
        name: "single_triple",
        media_type: "application/n-quads",
        input: "<urn:s1> <urn:p1> <urn:o1> .\n",
        reordered: "<urn:s1>  <urn:p1>  <urn:o1> .\n",
        mutated: "<urn:s1> <urn:p1> <urn:o2> .\n",
    },
    Cell {
        name: "shared_bnodes",
        media_type: "application/n-quads",
        input: "_:a <urn:rel> _:b .\n_:b <urn:rel> _:c .\n_:c <urn:val> \"1\" .\n",
        reordered: "_:z <urn:val> \"1\" .\n_:x <urn:rel> _:y .\n_:y <urn:rel> _:z .\n",
        mutated: "_:a <urn:rel> _:b .\n_:b <urn:rel> _:c .\n_:c <urn:val> \"2\" .\n",
    },
    Cell {
        name: "named_graphs",
        media_type: "application/n-quads",
        input: "<urn:s1> <urn:p> \"v1\" <urn:g1> .\n<urn:s2> <urn:p> \"v2\" <urn:g2> .\n",
        reordered: "<urn:s2> <urn:p> \"v2\" <urn:g2> .\n<urn:s1> <urn:p> \"v1\" <urn:g1> .\n",
        mutated: "<urn:s1> <urn:p> \"v1\" <urn:g1> .\n<urn:s2> <urn:p> \"v2\" <urn:g3> .\n",
    },
    Cell {
        name: "unicode_literal",
        media_type: "application/n-quads",
        input: "<urn:u1> <urn:label> \"café\" .\n<urn:u2> <urn:label> \"日本語\" .\n",
        reordered: "<urn:u2> <urn:label> \"日本語\" .\n<urn:u1> <urn:label> \"café\" .\n",
        mutated: "<urn:u1> <urn:label> \"cafè\" .\n<urn:u2> <urn:label> \"日本語\" .\n",
    },
    Cell {
        name: "multi_triple_reordered",
        media_type: "application/n-quads",
        input: concat!(
            "<urn:m1> <urn:p> \"a\" .\n",
            "<urn:m2> <urn:p> \"b\" .\n",
            "<urn:m3> <urn:p> \"c\" .\n",
            "<urn:m4> <urn:p> \"d\" .\n",
        ),
        reordered: concat!(
            "<urn:m3> <urn:p> \"c\" .\n",
            "<urn:m1> <urn:p> \"a\" .\n",
            "<urn:m4> <urn:p> \"d\" .\n",
            "<urn:m2> <urn:p> \"b\" .\n",
        ),
        mutated: concat!(
            "<urn:m1> <urn:p> \"a\" .\n",
            "<urn:m2> <urn:p> \"b\" .\n",
            "<urn:m3> <urn:p> \"c\" .\n",
            "<urn:m4> <urn:p> \"e\" .\n",
        ),
    },
];

struct DigestBundle {
    nquads: String,
    ni: String,
    hex32: String,
    hex64: String,
    bytes: [u8; 64],
}

fn parse(doc: &str, media_type: &str, cell: &str, label: &str) -> Arc<RdfDataset> {
    parse_dataset(doc.as_bytes(), media_type, None)
        .unwrap_or_else(|e| panic!("{cell}/{label}: parse failed: {e}"))
}

fn is_lower_hex(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_unpadded_base64url(s: &str) -> bool {
    !s.contains('=')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn byte_hamming_distance(a: &[u8], b: &[u8]) -> usize {
    assert_eq!(a.len(), b.len(), "mutation must preserve byte length");
    a.iter().zip(b.iter()).filter(|(x, y)| x != y).count()
}

fn compute_bundle(ds: &RdfDataset, cell: &str, label: &str) -> DigestBundle {
    let canon =
        try_canonicalize(ds).unwrap_or_else(|e| panic!("{cell}/{label}: canon failed: {e}"));
    let raw = canon.nquads.as_bytes();

    let ni = sha512_ni_digest(raw);
    let hex32 = sha512_hex32(raw);
    let hex64 = sha512_hex(raw);
    let bytes = sha512_bytes(raw);
    let bytes32 = sha512_32(raw);

    // Format & zero-BLAKE3 invariants
    assert_eq!(NI_PREFIX.len(), NI_PREFIX_LEN);
    assert!(
        ni.starts_with(NI_PREFIX),
        "{cell}/{label}: expected prefix {NI_PREFIX}, got {ni}"
    );
    assert_eq!(
        ni.len(),
        NI_TOTAL_LEN,
        "{cell}/{label}: expected ni length {NI_TOTAL_LEN}, got {}",
        ni.len()
    );
    assert!(
        !ni.contains("blake3"),
        "{cell}/{label}: unexpected blake3 marker in {ni}"
    );
    let payload = &ni[NI_PREFIX_LEN..];
    assert_eq!(payload.len(), NI_PAYLOAD_LEN);
    assert!(
        is_unpadded_base64url(payload),
        "{cell}/{label}: ni payload is not unpadded base64url: {payload}"
    );

    assert_eq!(hex32.len(), 64, "{cell}/{label}: hex32 must be 64 chars");
    assert!(
        is_lower_hex(&hex32),
        "{cell}/{label}: hex32 must be lowercase hex: {hex32}"
    );
    assert_eq!(hex64.len(), 128, "{cell}/{label}: hex must be 128 chars");
    assert!(
        is_lower_hex(&hex64),
        "{cell}/{label}: hex must be lowercase hex: {hex64}"
    );
    assert_eq!(
        &hex64[..64],
        hex32.as_str(),
        "{cell}/{label}: hex32 must match first 32 bytes of hex"
    );

    let decoded =
        hex::decode(&hex64).unwrap_or_else(|e| panic!("{cell}/{label}: hex::decode failed: {e}"));
    assert_eq!(
        decoded.as_slice(),
        &bytes,
        "{cell}/{label}: sha512_bytes must match hex::decode(sha512_hex)"
    );
    assert_eq!(
        &bytes[..32],
        &bytes32,
        "{cell}/{label}: sha512_32 must match first 32 bytes of sha512_bytes"
    );

    // Cross-check try_canonicalize_sha512 & genesis_digest entry points
    let (canon_pair, ni_pair) = try_canonicalize_sha512(ds)
        .unwrap_or_else(|e| panic!("{cell}/{label}: try_canonicalize_sha512 failed: {e}"));
    assert_eq!(canon_pair.nquads, canon.nquads);
    assert_eq!(ni_pair, ni);

    let g_ni =
        genesis_digest(ds).unwrap_or_else(|e| panic!("{cell}/{label}: genesis_digest failed: {e}"));
    let (gp_ni, gp_hex) = genesis_digest_parts(ds)
        .unwrap_or_else(|e| panic!("{cell}/{label}: genesis_digest_parts failed: {e}"));
    assert_eq!(g_ni, ni);
    assert_eq!(gp_ni, ni);
    assert_eq!(gp_hex, hex64);

    DigestBundle {
        nquads: canon.nquads,
        ni,
        hex32,
        hex64,
        bytes,
    }
}

#[test]
fn jtbd_canon_sha512_matrix() {
    let mut rows = Vec::with_capacity(MATRIX.len());

    for cell in MATRIX {
        assert_eq!(
            byte_hamming_distance(cell.input.as_bytes(), cell.mutated.as_bytes()),
            1,
            "{}: mutated fixture must differ by exactly 1 byte",
            cell.name
        );

        let ds_input = parse(cell.input, cell.media_type, cell.name, "input");
        let ds_reordered = parse(cell.reordered, cell.media_type, cell.name, "reordered");
        let ds_mutated = parse(cell.mutated, cell.media_type, cell.name, "mutated");

        let t0 = Instant::now();
        let base = compute_bundle(&ds_input, cell.name, "input");
        let elapsed_us = t0.elapsed().as_micros();

        let reord = compute_bundle(&ds_reordered, cell.name, "reordered");
        assert_eq!(
            base.nquads, reord.nquads,
            "{}: reordered nquads must match",
            cell.name
        );
        assert_eq!(
            base.ni, reord.ni,
            "{}: reordered sha512_ni_digest must match",
            cell.name
        );
        assert_eq!(
            base.hex32, reord.hex32,
            "{}: reordered sha512_hex32 must match",
            cell.name
        );
        assert_eq!(
            base.hex64, reord.hex64,
            "{}: reordered sha512_hex must match",
            cell.name
        );
        assert_eq!(
            base.bytes, reord.bytes,
            "{}: reordered sha512_bytes must match",
            cell.name
        );

        let mutd = compute_bundle(&ds_mutated, cell.name, "mutated");
        assert_ne!(
            base.nquads, mutd.nquads,
            "{}: 1-byte mutation must change canonical nquads",
            cell.name
        );
        assert_ne!(
            base.ni, mutd.ni,
            "{}: 1-byte mutation must flip sha512_ni_digest",
            cell.name
        );
        assert_ne!(
            base.hex32, mutd.hex32,
            "{}: 1-byte mutation must flip sha512_hex32",
            cell.name
        );
        assert_ne!(
            base.hex64, mutd.hex64,
            "{}: 1-byte mutation must flip sha512_hex",
            cell.name
        );
        assert_ne!(
            base.bytes, mutd.bytes,
            "{}: 1-byte mutation must flip sha512_bytes",
            cell.name
        );

        rows.push((cell.name, elapsed_us, base.ni));
    }

    eprintln!("jtbd_canon_sha512_matrix ({} cells):", rows.len());
    for (name, us, ni) in rows {
        eprintln!("  {name:<24} {us:>6} us  {ni}");
    }
}
