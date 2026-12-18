//! Joe Armstrong-style JTBD cross-product benchmark court for SHA-512 canonical digests.
//!
//! Job: Produce deterministic content digests with zero BLAKE3 across
//! `{single_triple, shared_bnodes, named_graphs, unicode_literal, multi_triple_reordered}`.

#![cfg(feature = "abi")]

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use graphlaw::canon::{
    base64url_no_pad, sha512_32, sha512_bytes, sha512_hex, sha512_hex32, sha512_ni_digest,
    try_canonicalize, try_canonicalize_sha512,
};
use graphlaw::genesis_digest::{genesis_digest, genesis_digest_parts};
use graphlaw::purrdf::{RdfDataset, parse_dataset};
use sha2::{Digest, Sha512};

const NI_PREFIX: &str = "ni:///sha-512;";
const NI_PREFIX_LEN: usize = 14;
const NI_PAYLOAD_LEN: usize = 86;
const NI_TOTAL_LEN: usize = NI_PREFIX_LEN + NI_PAYLOAD_LEN;

// Independent FIPS 180-4 SHA-512("") known-answer test vectors.
const EMPTY_SHA512_HEX: &str = "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce\
47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e";
const EMPTY_SHA512_HEX32: &str = "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce";
const EMPTY_SHA512_NI: &str = "ni:///sha-512;\
z4PhNX7vuL3xVChQ1m2AB9Yg5AULVxXcg_SpIdNs6c5H0NE8XYXysP-DGNKHfuwvY7kxvUdBeoGlODJ6-SfaPg";

// Independent SHA-512("<urn:s1> <urn:p1> <urn:o1> .\n") known-answer test vectors.
const SINGLE_TRIPLE_SHA512_HEX: &str = "2a0ee0fed7a186e86e8ac77f595634f27ca5362d9e66add356c740bfc33105ce\
28d585de8100bb39d162b2be7046a17868287b33ece088e6644a5d4f82ed0819";
const SINGLE_TRIPLE_SHA512_NI: &str = "ni:///sha-512;\
Kg7g_tehhuhuisd_WVY08nylNi2eZq3TVsdAv8MxBc4o1YXegQC7OdFisr5wRqF4aCh7M-zgiOZkSl1Pgu0IGQ";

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
        && !s.contains('+')
        && !s.contains('/')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Independent strict RFC 4648 §5 unpadded base64url decoder.
/// Rejects `+`, `/`, `=`, invalid lengths, non-alphabet bytes, and non-zero trailing pad bits.
fn decode_base64url_no_pad_strict(s: &str) -> Result<Vec<u8>, String> {
    if !is_unpadded_base64url(s) {
        return Err(format!("not unpadded base64url alphabet: {s}"));
    }
    if s.len() % 4 == 1 {
        return Err(format!("invalid unpadded base64url length: {}", s.len()));
    }
    let mut out = Vec::with_capacity((s.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for b in s.bytes() {
        let val: u8 = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return Err(format!("invalid base64url byte: {b}")),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    if bits > 0 {
        let mask = (1u32 << bits) - 1;
        if (buf & mask) != 0 {
            return Err(format!("non-zero trailing pad bits ({bits} bits) in {s}"));
        }
    }
    Ok(out)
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

    // Independent SHA-512 oracle (not self-agreement with graphlaw::canon)
    let mut expected_bytes = [0u8; 64];
    expected_bytes.copy_from_slice(&Sha512::digest(raw));
    let expected_hex = hex::encode(expected_bytes);
    let expected_hex32 = &expected_hex[..64];

    assert_eq!(
        bytes, expected_bytes,
        "{cell}/{label}: sha512_bytes does not match independent SHA-512 (possible BLAKE3/SHA-256 substitution)"
    );
    assert_eq!(
        bytes32.as_slice(),
        &expected_bytes[..32],
        "{cell}/{label}: sha512_32 does not match first 32 bytes of independent SHA-512"
    );
    assert_eq!(
        hex64, expected_hex,
        "{cell}/{label}: sha512_hex does not match independent SHA-512"
    );
    assert_eq!(
        hex32, expected_hex32,
        "{cell}/{label}: sha512_hex32 does not match first 64 hex chars of independent SHA-512"
    );

    // Format & strict base64url round-trip invariants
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
    let payload = &ni[NI_PREFIX_LEN..];
    assert_eq!(payload.len(), NI_PAYLOAD_LEN);
    assert!(
        is_unpadded_base64url(payload),
        "{cell}/{label}: ni payload is not unpadded base64url: {payload}"
    );
    let ni_decoded = decode_base64url_no_pad_strict(payload)
        .unwrap_or_else(|e| panic!("{cell}/{label}: strict base64url decode failed: {e}"));
    assert_eq!(
        ni_decoded.as_slice(),
        &bytes,
        "{cell}/{label}: decoded sha512_ni_digest does not match sha512_bytes"
    );
    assert_eq!(
        ni_decoded.as_slice(),
        &expected_bytes,
        "{cell}/{label}: decoded sha512_ni_digest does not match independent SHA-512"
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
    let mut seen_ni = BTreeSet::new();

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

        assert!(
            seen_ni.insert(base.ni.clone()),
            "{}: duplicate sha512_ni_digest across distinct matrix cells: {}",
            cell.name,
            base.ni
        );
        rows.push((cell.name, elapsed_us, base.ni));
    }

    eprintln!("jtbd_canon_sha512_matrix ({} cells):", rows.len());
    for (name, us, ni) in rows {
        eprintln!("  {name:<24} {us:>6} us  {ni}");
    }
}

#[test]
fn empty_dataset_matches_fips_180_4_sha512() {
    let ds_empty = parse("", "application/n-quads", "empty_dataset", "input");
    let bundle = compute_bundle(&ds_empty, "empty_dataset", "input");
    assert!(
        bundle.nquads.is_empty(),
        "empty dataset must canonicalize to empty N-Quads, got {:?}",
        bundle.nquads
    );
    assert_eq!(bundle.hex64, EMPTY_SHA512_HEX);
    assert_eq!(bundle.hex32, EMPTY_SHA512_HEX32);
    assert_eq!(bundle.ni, EMPTY_SHA512_NI);

    // Direct byte-slice checks against FIPS 180-4 empty-input vector
    assert_eq!(sha512_hex(b""), EMPTY_SHA512_HEX);
    assert_eq!(sha512_hex32(b""), EMPTY_SHA512_HEX32);
    assert_eq!(sha512_ni_digest(b""), EMPTY_SHA512_NI);
}

#[test]
fn single_triple_matches_known_sha512_vector() {
    let raw_nq = "<urn:s1> <urn:p1> <urn:o1> .\n";
    let ds = parse(raw_nq, "application/n-quads", "single_triple_kat", "input");
    let bundle = compute_bundle(&ds, "single_triple_kat", "input");
    assert_eq!(bundle.nquads, raw_nq);
    assert_eq!(bundle.hex64, SINGLE_TRIPLE_SHA512_HEX);
    assert_eq!(bundle.hex32, &SINGLE_TRIPLE_SHA512_HEX[..64]);
    assert_eq!(bundle.ni, SINGLE_TRIPLE_SHA512_NI);
}

#[test]
fn isomorphic_bnode_renaming_and_base64url_alphabet() {
    // Pure blank-node renaming with identical statement order (disjoint labels)
    let iso_a = "_:b1 <urn:rel> _:b2 .\n_:b2 <urn:rel> _:b3 .\n_:b3 <urn:val> \"ok\" .\n";
    let iso_b = "_:q9 <urn:rel> _:q8 .\n_:q8 <urn:rel> _:q7 .\n_:q7 <urn:val> \"ok\" .\n";
    let iso_mut = "_:b1 <urn:rel> _:b2 .\n_:b2 <urn:rel> _:b3 .\n_:b3 <urn:val> \"no\" .\n";

    let a = compute_bundle(
        &parse(iso_a, "application/n-quads", "iso_chain", "a"),
        "iso_chain",
        "a",
    );
    let b = compute_bundle(
        &parse(iso_b, "application/n-quads", "iso_chain", "b"),
        "iso_chain",
        "b",
    );
    let m = compute_bundle(
        &parse(iso_mut, "application/n-quads", "iso_chain", "mut"),
        "iso_chain",
        "mut",
    );

    assert_eq!(
        a.nquads, b.nquads,
        "isomorphic bnodes must share canonical nquads"
    );
    assert_eq!(a.ni, b.ni, "isomorphic bnodes must share sha512_ni_digest");
    assert_eq!(
        a.hex32, b.hex32,
        "isomorphic bnodes must share sha512_hex32"
    );
    assert_eq!(a.hex64, b.hex64, "isomorphic bnodes must share sha512_hex");
    assert_eq!(
        a.bytes, b.bytes,
        "isomorphic bnodes must share sha512_bytes"
    );
    assert_ne!(a.ni, m.ni, "mutated bnode graph must flip digest");

    // Symmetric diamond with swapped branch labels and reversed order
    let sym_a = concat!(
        "_:root <urn:edge> _:left .\n",
        "_:root <urn:edge> _:right .\n",
        "_:left <urn:join> _:leaf .\n",
        "_:right <urn:join> _:leaf .\n",
    );
    let sym_b = concat!(
        "_:z <urn:join> _:w .\n",
        "_:y <urn:join> _:w .\n",
        "_:x <urn:edge> _:z .\n",
        "_:x <urn:edge> _:y .\n",
    );
    let sa = compute_bundle(
        &parse(sym_a, "application/n-quads", "iso_diamond", "a"),
        "iso_diamond",
        "a",
    );
    let sb = compute_bundle(
        &parse(sym_b, "application/n-quads", "iso_diamond", "b"),
        "iso_diamond",
        "b",
    );
    assert_eq!(
        sa.nquads, sb.nquads,
        "symmetric bnode diamond must canonicalize identically"
    );
    assert_eq!(
        sa.ni, sb.ni,
        "symmetric bnode diamond must share sha512_ni_digest"
    );
    assert_eq!(
        sa.bytes, sb.bytes,
        "symmetric bnode diamond must share sha512_bytes"
    );

    // Standard base64 of [0xfb, 0xff, 0xfe, 0x00] is "+//+AA=="; RFC 4648 §5 unpadded is "-__-AA".
    let sample = [0xfb, 0xff, 0xfe, 0x00];
    let encoded = base64url_no_pad(&sample);
    assert_eq!(encoded, "-__-AA");
    assert_eq!(
        decode_base64url_no_pad_strict(&encoded).expect("round-trip"),
        sample
    );
    // Strict decoder rejects standard base64 chars, padding, and non-zero trailing pad bits.
    assert!(decode_base64url_no_pad_strict("+//+AA==").is_err());
    assert!(decode_base64url_no_pad_strict("+//+AA").is_err());
    assert!(decode_base64url_no_pad_strict("-__-AA==").is_err());
    assert!(decode_base64url_no_pad_strict("AB").is_err()); // 0x01 has non-zero 4-bit tail
}
