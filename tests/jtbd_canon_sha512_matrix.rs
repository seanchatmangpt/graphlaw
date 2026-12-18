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
    Cell {
        name: "language_tagged_literals",
        media_type: "application/n-quads",
        input: concat!(
            "<urn:l1> <urn:lbl> \"hello\"@en .\n",
            "<urn:l2> <urn:lbl> \"bonjour\"@fr .\n",
            "<urn:l3> <urn:lbl> \"howdy\"@en-US .\n",
        ),
        reordered: concat!(
            "<urn:l3> <urn:lbl> \"howdy\"@en-US .\n",
            "<urn:l1> <urn:lbl> \"hello\"@en .\n",
            "<urn:l2> <urn:lbl> \"bonjour\"@fr .\n",
        ),
        mutated: concat!(
            "<urn:l1> <urn:lbl> \"hello\"@es .\n",
            "<urn:l2> <urn:lbl> \"bonjour\"@fr .\n",
            "<urn:l3> <urn:lbl> \"howdy\"@en-US .\n",
        ),
    },
    Cell {
        name: "typed_literals_escaped",
        media_type: "application/n-quads",
        input: concat!(
            "<urn:t1> <urn:n> \"1\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
            "<urn:t2> <urn:s> \"line1\\nline2\\t\\\"quoted\\\"\\\\end\" .\n",
        ),
        reordered: concat!(
            "<urn:t2> <urn:s> \"line1\\nline2\\t\\\"quoted\\\"\\\\end\" .\n",
            "<urn:t1> <urn:n> \"1\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
        ),
        mutated: concat!(
            "<urn:t1> <urn:n> \"2\"^^<http://www.w3.org/2001/XMLSchema#integer> .\n",
            "<urn:t2> <urn:s> \"line1\\nline2\\t\\\"quoted\\\"\\\\end\" .\n",
        ),
    },
    Cell {
        name: "bnode_cycle_with_tail",
        media_type: "application/n-quads",
        input: concat!(
            "_:a <urn:next> _:b .\n",
            "_:b <urn:next> _:c .\n",
            "_:c <urn:next> _:a .\n",
            "_:b <urn:tail> \"t\" .\n",
        ),
        reordered: concat!(
            "_:z <urn:tail> \"t\" .\n",
            "_:y <urn:next> _:x .\n",
            "_:z <urn:next> _:y .\n",
            "_:x <urn:next> _:z .\n",
        ),
        mutated: concat!(
            "_:a <urn:next> _:b .\n",
            "_:b <urn:next> _:c .\n",
            "_:c <urn:next> _:a .\n",
            "_:b <urn:tail> \"u\" .\n",
        ),
    },
    Cell {
        name: "bnode_twin_2hop",
        media_type: "application/n-quads",
        input: concat!(
            "_:r <urn:p> _:a1 .\n",
            "_:r <urn:p> _:b1 .\n",
            "_:a1 <urn:q> _:a2 .\n",
            "_:b1 <urn:q> _:b2 .\n",
            "_:a2 <urn:k> \"A\" .\n",
            "_:b2 <urn:k> \"B\" .\n",
        ),
        reordered: concat!(
            "_:n2 <urn:k> \"B\" .\n",
            "_:m2 <urn:k> \"A\" .\n",
            "_:n1 <urn:q> _:n2 .\n",
            "_:m1 <urn:q> _:m2 .\n",
            "_:root <urn:p> _:n1 .\n",
            "_:root <urn:p> _:m1 .\n",
        ),
        mutated: concat!(
            "_:r <urn:p> _:a1 .\n",
            "_:r <urn:p> _:b1 .\n",
            "_:a1 <urn:q> _:a2 .\n",
            "_:b1 <urn:q> _:b2 .\n",
            "_:a2 <urn:k> \"A\" .\n",
            "_:b2 <urn:k> \"C\" .\n",
        ),
    },
    Cell {
        name: "shared_bnode_named_graphs",
        media_type: "application/n-quads",
        input: concat!(
            "_:s <urn:p> \"x\" <urn:g1> .\n",
            "_:s <urn:p> \"y\" <urn:g2> .\n",
            "_:s <urn:link> _:t <urn:g1> .\n",
        ),
        reordered: concat!(
            "_:u <urn:link> _:v <urn:g1> .\n",
            "_:u <urn:p> \"y\" <urn:g2> .\n",
            "_:u <urn:p> \"x\" <urn:g1> .\n",
        ),
        mutated: concat!(
            "_:s <urn:p> \"x\" <urn:g1> .\n",
            "_:s <urn:p> \"y\" <urn:g2> .\n",
            "_:s <urn:link> _:t <urn:g3> .\n",
        ),
    },
    Cell {
        name: "bnode_graph_name",
        media_type: "application/n-quads",
        input: concat!(
            "<urn:s> <urn:p> \"1\" _:g1 .\n",
            "_:g1 <urn:meta> \"m\" .\n",
        ),
        reordered: concat!(
            "_:gx <urn:meta> \"m\" .\n",
            "<urn:s> <urn:p> \"1\" _:gx .\n",
        ),
        mutated: concat!(
            "<urn:s> <urn:p> \"2\" _:g1 .\n",
            "_:g1 <urn:meta> \"m\" .\n",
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

#[test]
fn duplicate_quads_and_format_equivalence() {
    let single = "<urn:s1> <urn:p1> \"hello\" .\n";
    let dup = "<urn:s1> <urn:p1> \"hello\" .\n<urn:s1>  <urn:p1>  \"hello\" .\n";
    let typed_str = "<urn:s1> <urn:p1> \"hello\"^^<http://www.w3.org/2001/XMLSchema#string> .\n";
    let ttl = "<urn:s1> <urn:p1> \"hello\" .";

    let b_single = compute_bundle(
        &parse(single, "application/n-quads", "dup_eq", "single"),
        "dup_eq",
        "single",
    );
    let b_dup = compute_bundle(
        &parse(dup, "application/n-quads", "dup_eq", "dup"),
        "dup_eq",
        "dup",
    );
    let b_typed_str = compute_bundle(
        &parse(typed_str, "application/n-quads", "dup_eq", "xsd_string"),
        "dup_eq",
        "xsd_string",
    );
    let b_ttl = compute_bundle(
        &parse(ttl, "text/turtle", "dup_eq", "turtle"),
        "dup_eq",
        "turtle",
    );

    assert_eq!(
        b_single.nquads, b_dup.nquads,
        "duplicate quads must collapse to set semantics"
    );
    assert_eq!(b_single.ni, b_dup.ni);
    assert_eq!(
        b_single.nquads, b_typed_str.nquads,
        "plain literal and explicit xsd:string must canonicalize identically in RDF 1.1 / RDFC-1.0"
    );
    assert_eq!(b_single.ni, b_typed_str.ni);
    assert_eq!(
        b_single.nquads, b_ttl.nquads,
        "Turtle and N-Quads parses of the same triple must canonicalize identically"
    );
    assert_eq!(b_single.ni, b_ttl.ni);

    // Unicode escape \u00E9 vs raw UTF-8 é
    let raw_utf8 = "<urn:u> <urn:lbl> \"café\" .\n";
    let escaped = "<urn:u> <urn:lbl> \"caf\\u00E9\" .\n";
    let b_raw = compute_bundle(
        &parse(raw_utf8, "application/n-quads", "unicode_esc", "raw"),
        "unicode_esc",
        "raw",
    );
    let b_esc = compute_bundle(
        &parse(escaped, "application/n-quads", "unicode_esc", "escaped"),
        "unicode_esc",
        "escaped",
    );
    assert_eq!(
        b_raw.nquads, b_esc.nquads,
        "unicode escape and raw UTF-8 must canonicalize identically"
    );
    assert_eq!(b_raw.ni, b_esc.ni);

    // Language tag case-insensitivity (RFC 5646 / RDF 1.1 / RDFC-1.0 lowercases or preserves)
    let lang_lower = "<urn:l> <urn:lbl> \"café\"@en .\n";
    let lang_upper = "<urn:l> <urn:lbl> \"café\"@EN .\n";
    let b_ll = compute_bundle(
        &parse(lang_lower, "application/n-quads", "lang_case", "lower"),
        "lang_case",
        "lower",
    );
    let b_lu = compute_bundle(
        &parse(lang_upper, "application/n-quads", "lang_case", "upper"),
        "lang_case",
        "upper",
    );
    assert_eq!(
        b_ll.nquads, b_lu.nquads,
        "language tags @en and @EN must canonicalize identically"
    );
    assert_eq!(b_ll.ni, b_lu.ni);
}

#[test]
fn bnode_automorphism_and_c14n_labels() {
    let c2_a = "_:a <urn:next> _:b .\n_:b <urn:next> _:a .\n";
    let c2_b = "_:z <urn:next> _:x .\n_:x <urn:next> _:z .\n";
    let c3 = "_:a <urn:next> _:b .\n_:b <urn:next> _:c .\n_:c <urn:next> _:a .\n";

    let b_c2a = compute_bundle(&parse(c2_a, "application/n-quads", "c2", "a"), "c2", "a");
    let b_c2b = compute_bundle(&parse(c2_b, "application/n-quads", "c2", "b"), "c2", "b");
    let b_c3 = compute_bundle(&parse(c3, "application/n-quads", "c3", "a"), "c3", "a");

    assert_eq!(b_c2a.nquads, b_c2b.nquads);
    assert_eq!(b_c2a.ni, b_c2b.ni);
    assert_eq!(
        b_c2a.nquads.lines().count(),
        2,
        "2-cycle must emit exactly 2 canonical quads, got:\n{}",
        b_c2a.nquads
    );
    assert!(
        b_c2a.nquads.contains("_:c14n0") && b_c2a.nquads.contains("_:c14n1"),
        "2-cycle must use RDFC-1.0 _:c14n0/_:c14n1 labels, got:\n{}",
        b_c2a.nquads
    );
    assert_eq!(b_c3.nquads.lines().count(), 3);
    assert_ne!(
        b_c2a.ni, b_c3.ni,
        "2-cycle and 3-cycle must have distinct digests"
    );

    // 4-cycle (symmetric automorphism group D4)
    let c4_a = concat!(
        "_:a <urn:e> _:b .\n",
        "_:b <urn:e> _:c .\n",
        "_:c <urn:e> _:d .\n",
        "_:d <urn:e> _:a .\n",
    );
    let c4_b = concat!(
        "_:p4 <urn:e> _:p1 .\n",
        "_:p2 <urn:e> _:p3 .\n",
        "_:p1 <urn:e> _:p2 .\n",
        "_:p3 <urn:e> _:p4 .\n",
    );
    let b_c4a = compute_bundle(&parse(c4_a, "application/n-quads", "c4", "a"), "c4", "a");
    let b_c4b = compute_bundle(&parse(c4_b, "application/n-quads", "c4", "b"), "c4", "b");
    assert_eq!(b_c4a.nquads, b_c4b.nquads);
    assert_eq!(b_c4a.ni, b_c4b.ni);
    assert_eq!(b_c4a.nquads.lines().count(), 4);
    for idx in 0..4 {
        let label = format!("_:c14n{idx}");
        assert!(
            b_c4a.nquads.contains(&label),
            "4-cycle missing canonical label {label}:\n{}",
            b_c4a.nquads
        );
    }
}

#[test]
fn base64url_no_pad_rfc4648_vectors_and_edge_lengths() {
    // RFC 4648 §10 test vectors with `=` padding stripped
    let vectors: &[(&[u8], &str)] = &[
        (b"", ""),
        (b"f", "Zg"),
        (b"fo", "Zm8"),
        (b"foo", "Zm9v"),
        (b"foob", "Zm9vYg"),
        (b"fooba", "Zm9vYmE"),
        (b"foobar", "Zm9vYmFy"),
    ];
    for &(input, expected) in vectors {
        let encoded = base64url_no_pad(input);
        assert_eq!(encoded, expected, "mismatch for input {input:?}");
        assert_eq!(
            decode_base64url_no_pad_strict(&encoded).expect("round-trip"),
            input
        );
    }
    for len in 0usize..=66 {
        let buf: Vec<u8> = (0..len).map(|i| ((i * 37 + 0xA5) & 0xFF) as u8).collect();
        let encoded = base64url_no_pad(&buf);
        assert!(is_unpadded_base64url(&encoded));
        assert_eq!(encoded.len(), (len * 4).div_ceil(3));
        assert_eq!(
            decode_base64url_no_pad_strict(&encoded).expect("round-trip"),
            buf
        );
    }
}
