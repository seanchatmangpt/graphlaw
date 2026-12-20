#!/usr/bin/env python3
"""Verify 128-byte GLAWARRW v2 Arrow blackboard egress slab frames.

Wire layout mirrors `src/egress/arrow.rs` (`ArrowEgressHeader`):
  [0:8]     magic            b"GLAWARRW"
  [8:10]    schema_version   u16 LE (0x0002)
  [10:12]   flags            u16 LE (bits 0..2)
  [12:16]   batch_count      u32 LE
  [16:20]   payload_offset   u32 LE (128)
  [20:28]   payload_byte_len u64 LE
  [28:36]   total_byte_len   u64 LE (128 + payload_byte_len + 64)
  [36:68]   triples_digest   [u8; 32]
  [68:100]  columnar_digest  [u8; 32] (SHA-512[:32] over payload)
  [100:128] reserved         [u8; 28] (all zero)
  [128:128+payload_byte_len] payload
  [128+payload_byte_len:...] trailing pad [u8; 64] (all zero)
"""

from __future__ import annotations

import argparse
import hashlib
import hmac
import json
import struct
import sys
from pathlib import Path

MAGIC = b"GLAWARRW"
HEADER_SIZE = 128
TRAILING_PAD_SIZE = 64
MIN_FRAME_SIZE = HEADER_SIZE + TRAILING_PAD_SIZE
SCHEMA_VERSION = 2
PAYLOAD_OFFSET = 128

FLAG_HAS_NULLS = 1 << 0
FLAG_BIG_ENDIAN = 1 << 1
FLAG_STRICT_PROJECTION_ORDER = 1 << 2
FLAGS_MASK = FLAG_HAS_NULLS | FLAG_BIG_ENDIAN | FLAG_STRICT_PROJECTION_ORDER

_HEADER_FIELDS = struct.Struct("<HHIIQQ")  # offsets 8..36 (28 bytes)
_ZERO_RESERVED = bytes(28)
_ZERO_TRAILING_PAD = bytes(TRAILING_PAD_SIZE)


def verify_frame(data: bytes) -> dict:
    """Parse and verify a complete GLAWARRW v2 slab frame.

    Returns a dictionary of decoded header metadata on success.
    Raises ValueError on any structural, padding, or digest failure.
    """
    if not isinstance(data, (bytes, bytearray, memoryview)):
        raise ValueError("frame data must be bytes-like")
    buf = bytes(data)

    if len(buf) < MIN_FRAME_SIZE:
        raise ValueError(
            f"frame too short: {len(buf)} bytes (minimum {MIN_FRAME_SIZE})"
        )

    magic = buf[0:8]
    if magic != MAGIC:
        raise ValueError(f"bad magic: {magic!r} (expected {MAGIC!r})")

    schema_version, flags, batch_count, payload_offset, payload_byte_len, total_byte_len = (
        _HEADER_FIELDS.unpack_from(buf, 8)
    )

    if schema_version != SCHEMA_VERSION:
        raise ValueError(
            f"bad schema_version: {schema_version} (expected {SCHEMA_VERSION})"
        )

    if flags & ~FLAGS_MASK:
        raise ValueError(
            f"undefined flag bits set: 0x{flags:04x} (mask 0x{FLAGS_MASK:04x})"
        )

    if payload_offset != PAYLOAD_OFFSET:
        raise ValueError(
            f"bad payload_offset: {payload_offset} (expected {PAYLOAD_OFFSET})"
        )

    expected_total = HEADER_SIZE + payload_byte_len + TRAILING_PAD_SIZE
    if total_byte_len != expected_total or total_byte_len != len(buf):
        raise ValueError(
            f"length mismatch: total_byte_len={total_byte_len}, "
            f"expected={expected_total}, actual_len={len(buf)}"
        )

    triples_digest = buf[36:68]
    columnar_digest = buf[68:100]

    reserved = buf[100:128]
    if reserved != _ZERO_RESERVED:
        raise ValueError("reserved region [100:128] is not all zero")

    payload = buf[HEADER_SIZE : HEADER_SIZE + payload_byte_len]
    trailing_pad = buf[HEADER_SIZE + payload_byte_len :]
    if trailing_pad != _ZERO_TRAILING_PAD:
        raise ValueError("trailing 64-byte pad is not all zero")

    computed_digest = hashlib.sha512(payload).digest()[:32]
    if not hmac.compare_digest(computed_digest, columnar_digest):
        raise ValueError(
            f"columnar_digest mismatch: header={columnar_digest.hex()}, "
            f"computed={computed_digest.hex()}"
        )

    return {
        "ok": True,
        "magic": magic.decode("ascii"),
        "schema_version": schema_version,
        "flags": flags,
        "batch_count": batch_count,
        "payload_offset": payload_offset,
        "payload_byte_len": payload_byte_len,
        "total_byte_len": total_byte_len,
        "triples_digest_hex": triples_digest.hex(),
        "columnar_digest_hex": columnar_digest.hex(),
    }


def build_frame(
    payload: bytes,
    *,
    flags: int = 0,
    batch_count: int = 1,
    triples_digest: bytes | None = None,
) -> bytes:
    """Build a valid GLAWARRW v2 slab frame for testing."""
    if triples_digest is None:
        triples_digest = hashlib.sha512(b"triples-witness").digest()[:32]
    if len(triples_digest) != 32:
        raise ValueError("triples_digest must be 32 bytes")
    payload_byte_len = len(payload)
    total_byte_len = HEADER_SIZE + payload_byte_len + TRAILING_PAD_SIZE
    columnar_digest = hashlib.sha512(payload).digest()[:32]

    header = bytearray(HEADER_SIZE)
    header[0:8] = MAGIC
    _HEADER_FIELDS.pack_into(
        header,
        8,
        SCHEMA_VERSION,
        flags,
        batch_count,
        PAYLOAD_OFFSET,
        payload_byte_len,
        total_byte_len,
    )
    header[36:68] = triples_digest
    header[68:100] = columnar_digest
    # header[100:128] remains zero-filled.
    return bytes(header) + payload + _ZERO_TRAILING_PAD


def _flip_bit(frame: bytes, offset: int, bit: int = 0) -> bytes:
    buf = bytearray(frame)
    buf[offset] ^= 1 << bit
    return bytes(buf)


def run_self_test() -> int:
    payload = b"canon-arrow-blackboard-v2-payload"
    valid = build_frame(
        payload,
        flags=FLAG_HAS_NULLS | FLAG_STRICT_PROJECTION_ORDER,
        batch_count=2,
    )
    result = verify_frame(valid)
    assert result["ok"] is True
    assert result["schema_version"] == SCHEMA_VERSION
    assert result["payload_offset"] == PAYLOAD_OFFSET
    assert result["payload_byte_len"] == len(payload)
    assert result["total_byte_len"] == len(valid)

    empty_valid = build_frame(b"")
    empty_result = verify_frame(empty_valid)
    assert empty_result["ok"] is True
    assert empty_result["total_byte_len"] == MIN_FRAME_SIZE

    cases = [
        ("truncated_191b", valid[: MIN_FRAME_SIZE - 1], "frame too short"),
        ("magic_flip", _flip_bit(valid, 0, 0), "bad magic"),
        ("schema_version_flip", _flip_bit(valid, 8, 0), "bad schema_version"),
        ("flags_bad_bit3", _flip_bit(valid, 10, 3), "undefined flag bits"),
        ("flags_bad_bit15", _flip_bit(valid, 11, 7), "undefined flag bits"),
        ("payload_offset_flip", _flip_bit(valid, 16, 0), "bad payload_offset"),
        ("payload_byte_len_flip", _flip_bit(valid, 20, 0), "length mismatch"),
        ("total_byte_len_flip", _flip_bit(valid, 28, 0), "length mismatch"),
        ("extra_trailing_byte", valid + b"\x00", "length mismatch"),
        ("columnar_digest_flip", _flip_bit(valid, 68, 0), "columnar_digest"),
        ("reserved_start_flip", _flip_bit(valid, 100, 0), "reserved"),
        ("reserved_end_flip", _flip_bit(valid, 127, 7), "reserved"),
        ("payload_flip", _flip_bit(valid, HEADER_SIZE, 0), "columnar_digest"),
        ("trailing_pad_flip", _flip_bit(valid, len(valid) - 1, 0), "trailing"),
        ("non_bytes_input", "not-bytes", "bytes-like"),
    ]

    for name, mutated, expected_substr in cases:
        try:
            verify_frame(mutated)
        except ValueError as exc:
            if expected_substr not in str(exc):
                print(
                    f"FAIL {name}: unexpected error {exc!r} (expected {expected_substr!r})",
                    file=sys.stderr,
                )
                return 1
            print(f"PASS {name}: rejected ({exc})")
        else:
            print(f"FAIL {name}: mutated frame was unexpectedly accepted", file=sys.stderr)
            return 1

    print(
        f"PASS valid_frame: {result['total_byte_len']} bytes, "
        f"columnar_digest={result['columnar_digest_hex'][:16]}..."
    )
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Verify 128-byte GLAWARRW v2 Arrow blackboard slab frames."
    )
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--file", type=Path, help="Path to a raw GLAWARRW v2 frame file")
    group.add_argument(
        "--self-test",
        action="store_true",
        help="Build a valid frame and verify 1-bit flip rejections",
    )
    args = parser.parse_args(argv)

    if args.self_test:
        return run_self_test()

    try:
        data = args.file.read_bytes()
        result = verify_frame(data)
    except (OSError, ValueError) as exc:
        print(json.dumps({"ok": False, "error": str(exc)}), file=sys.stderr)
        return 1

    print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
