#!/usr/bin/env python3
"""Verify a JSON array of LOOP-0xAUTO v26.12.19 receipts.

Zero-dependency Python 3 stdlib CLI enforcing:
  - Legal state transition table:
      Sense    -> Ingest | Refused
      Ingest   -> Validate | Rollback | Refused
      Validate -> Mutate | Rollback | Refused
      Mutate   -> Verify | Rollback | Refused
      Verify   -> Commit | Rollback | Mutate | Refused
      Commit   -> Sense
      Rollback -> Sense
      Refused  -> Sense
  - Strictly increasing monotonic (epoch, seq) tuple.
  - wip_active <= 1 (WIP_CEILING = 1).
  - replan_depth <= max_replan_depth (--max-replan, default 3),
    incremented on Verify -> Mutate, reset to 0 on Commit/Rollback/Refused.
  - prev_digest matches previous receipt's state_digest.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path
from typing import Any

SCHEMA_NAME = "LOOP-0xAUTO"
SCHEMA_VERSION = "v26.12.19"
WIP_CEILING = 1
DEFAULT_MAX_REPLAN_DEPTH = 3

VALID_STATES: frozenset[str] = frozenset(
    {
        "sense",
        "ingest",
        "validate",
        "mutate",
        "verify",
        "commit",
        "rollback",
        "refused",
    }
)

TERMINAL_RESET_STATES: frozenset[str] = frozenset({"commit", "rollback", "refused"})

LEGAL_TRANSITIONS: dict[str, frozenset[str]] = {
    "sense": frozenset({"ingest", "refused"}),
    "ingest": frozenset({"validate", "rollback", "refused"}),
    "validate": frozenset({"mutate", "rollback", "refused"}),
    "mutate": frozenset({"verify", "rollback", "refused"}),
    "verify": frozenset({"commit", "rollback", "mutate", "refused"}),
    "commit": frozenset({"sense"}),
    "rollback": frozenset({"sense"}),
    "refused": frozenset({"sense"}),
}


class VerificationError(ValueError):
    """Raised when a LOOP-0xAUTO receipt chain violates an invariant."""


def _require_non_neg_int(receipt: dict[str, Any], field: str, index: int) -> int:
    if field not in receipt:
        raise VerificationError(f"receipt[{index}]: missing required field {field!r}")
    value = receipt[field]
    if isinstance(value, bool) or not isinstance(value, int):
        raise VerificationError(
            f"receipt[{index}]: field {field!r} must be an integer, got {value!r}"
        )
    if value < 0:
        raise VerificationError(
            f"receipt[{index}]: field {field!r} must be >= 0, got {value}"
        )
    return value


def _require_state(receipt: dict[str, Any], index: int) -> str:
    if "state" not in receipt:
        raise VerificationError(f"receipt[{index}]: missing required field 'state'")
    raw = receipt["state"]
    if not isinstance(raw, str) or not raw.strip():
        raise VerificationError(
            f"receipt[{index}]: field 'state' must be a non-empty string, got {raw!r}"
        )
    state = raw.strip().lower()
    if state not in VALID_STATES:
        raise VerificationError(
            f"receipt[{index}]: unknown state {raw!r} "
            f"(expected one of {sorted(VALID_STATES)})"
        )
    return state


def _require_digest(receipt: dict[str, Any], field: str, index: int) -> str:
    if field not in receipt:
        raise VerificationError(f"receipt[{index}]: missing required field {field!r}")
    value = receipt[field]
    if not isinstance(value, str) or not value:
        raise VerificationError(
            f"receipt[{index}]: field {field!r} must be a non-empty string, got {value!r}"
        )
    return value


def verify_receipts(
    receipts: Any,
    max_replan_depth: int = DEFAULT_MAX_REPLAN_DEPTH,
) -> dict[str, Any]:
    """Verify a list of LOOP-0xAUTO receipt dictionaries.

    Returns a summary dictionary on success.
    Raises VerificationError on the first violated invariant.
    """
    if isinstance(max_replan_depth, bool) or not isinstance(max_replan_depth, int) or max_replan_depth < 0:
        raise VerificationError(
            f"max_replan_depth must be a non-negative integer, got {max_replan_depth!r}"
        )

    if not isinstance(receipts, list):
        raise VerificationError(
            f"expected JSON array of receipts, got {type(receipts).__name__}"
        )

    if not receipts:
        return {
            "ok": True,
            "schema": f"{SCHEMA_NAME} {SCHEMA_VERSION}",
            "count": 0,
            "max_replan_depth": max_replan_depth,
            "wip_ceiling": WIP_CEILING,
        }

    prev_state: str | None = None
    prev_pos: tuple[int, int] | None = None
    prev_replan: int | None = None
    prev_state_digest: str | None = None
    max_replan_seen = 0
    replan_count = 0

    for idx, receipt in enumerate(receipts):
        if not isinstance(receipt, dict):
            raise VerificationError(
                f"receipt[{idx}]: expected object, got {type(receipt).__name__}"
            )

        state = _require_state(receipt, idx)
        epoch = _require_non_neg_int(receipt, "epoch", idx)
        seq = _require_non_neg_int(receipt, "seq", idx)
        wip_active = _require_non_neg_int(receipt, "wip_active", idx)
        replan_depth = _require_non_neg_int(receipt, "replan_depth", idx)
        state_digest = _require_digest(receipt, "state_digest", idx)

        # WIP ceiling invariant
        if wip_active > WIP_CEILING:
            raise VerificationError(
                f"receipt[{idx}]: wip_active={wip_active} exceeds WIP_CEILING={WIP_CEILING}"
            )

        # Replan depth upper bound invariant
        if replan_depth > max_replan_depth:
            raise VerificationError(
                f"receipt[{idx}]: replan_depth={replan_depth} exceeds "
                f"max_replan_depth={max_replan_depth}"
            )

        if idx == 0:
            if "prev_digest" in receipt and receipt["prev_digest"] is not None:
                if not isinstance(receipt["prev_digest"], str):
                    raise VerificationError(
                        f"receipt[0]: field 'prev_digest' must be string or null, "
                        f"got {receipt['prev_digest']!r}"
                    )
            if state in TERMINAL_RESET_STATES and replan_depth != 0:
                raise VerificationError(
                    f"receipt[0]: replan_depth must be 0 in state {state!r}, "
                    f"got {replan_depth}"
                )
        else:
            assert prev_state is not None
            assert prev_pos is not None
            assert prev_replan is not None
            assert prev_state_digest is not None

            # Legal state transition invariant
            allowed = LEGAL_TRANSITIONS[prev_state]
            if state not in allowed:
                raise VerificationError(
                    f"receipt[{idx}]: illegal transition {prev_state!r} -> {state!r} "
                    f"(allowed: {sorted(allowed)})"
                )

            # Strictly increasing (epoch, seq) invariant
            cur_pos = (epoch, seq)
            if cur_pos <= prev_pos:
                if epoch < prev_pos[0]:
                    raise VerificationError(
                        f"receipt[{idx}]: epoch regression {cur_pos} <= {prev_pos}"
                    )
                raise VerificationError(
                    f"receipt[{idx}]: non-monotonic (epoch, seq) {cur_pos} <= {prev_pos}"
                )

            # Digest chain continuity invariant
            prev_digest = receipt.get("prev_digest")
            if prev_digest != prev_state_digest:
                raise VerificationError(
                    f"receipt[{idx}]: broken prev_digest {prev_digest!r} != "
                    f"previous state_digest {prev_state_digest!r}"
                )

            # Replan depth transition rules
            if prev_state == "verify" and state == "mutate":
                expected_replan = prev_replan + 1
                if replan_depth != expected_replan:
                    raise VerificationError(
                        f"receipt[{idx}]: replan_depth must increment to "
                        f"{expected_replan} on 'verify' -> 'mutate', got {replan_depth}"
                    )
                replan_count += 1
            elif state in TERMINAL_RESET_STATES:
                if replan_depth != 0:
                    raise VerificationError(
                        f"receipt[{idx}]: replan_depth must reset to 0 on "
                        f"{state!r}, got {replan_depth}"
                    )
            else:
                if replan_depth != prev_replan:
                    raise VerificationError(
                        f"receipt[{idx}]: unexpected replan_depth change "
                        f"{prev_replan} -> {replan_depth} on {prev_state!r} -> {state!r}"
                    )

        if replan_depth > max_replan_seen:
            max_replan_seen = replan_depth

        prev_state = state
        prev_pos = (epoch, seq)
        prev_replan = replan_depth
        prev_state_digest = state_digest

    return {
        "ok": True,
        "schema": f"{SCHEMA_NAME} {SCHEMA_VERSION}",
        "count": len(receipts),
        "max_replan_depth": max_replan_depth,
        "max_replan_seen": max_replan_seen,
        "replan_transitions": replan_count,
        "wip_ceiling": WIP_CEILING,
        "final_state": prev_state,
        "final_pos": list(prev_pos) if prev_pos is not None else None,
        "final_digest": prev_state_digest,
    }


def _digest(label: str) -> str:
    return hashlib.sha256(label.encode("utf-8")).hexdigest()


def _make_chain(
    steps: list[tuple[str, int, int, int, int]],
    initial_prev: str = "0" * 64,
) -> list[dict[str, Any]]:
    """Build a synthetic receipt chain from (state, epoch, seq, wip, replan) tuples."""
    chain: list[dict[str, Any]] = []
    prev_digest = initial_prev
    for idx, (state, epoch, seq, wip_active, replan_depth) in enumerate(steps):
        state_digest = _digest(f"{SCHEMA_NAME}:{idx}:{state}:{epoch}:{seq}:{replan_depth}")
        chain.append(
            {
                "state": state,
                "epoch": epoch,
                "seq": seq,
                "wip_active": wip_active,
                "replan_depth": replan_depth,
                "prev_digest": prev_digest,
                "state_digest": state_digest,
            }
        )
        prev_digest = state_digest
    return chain


def run_self_test() -> int:
    """Run built-in verification self-tests. Returns process exit code."""
    cases: list[tuple[str, bool, list[dict[str, Any]], int, str | None]] = []

    # 1. Valid chain including a Verify -> Mutate replan and Commit -> Sense rollover
    valid_chain = _make_chain(
        [
            ("Sense", 1, 0, 0, 0),
            ("Ingest", 1, 1, 1, 0),
            ("Validate", 1, 2, 1, 0),
            ("Mutate", 1, 3, 1, 0),
            ("Verify", 1, 4, 1, 0),
            ("Mutate", 1, 5, 1, 1),
            ("Verify", 1, 6, 1, 1),
            ("Commit", 1, 7, 1, 0),
            ("Sense", 2, 0, 0, 0),
            ("Refused", 2, 1, 0, 0),
            ("Sense", 3, 0, 0, 0),
        ]
    )
    cases.append(("valid_chain", True, valid_chain, DEFAULT_MAX_REPLAN_DEPTH, None))

    # 2. Illegal transition: Sense -> Mutate
    illegal_transition = _make_chain(
        [
            ("Sense", 1, 0, 0, 0),
            ("Mutate", 1, 1, 1, 0),
        ]
    )
    cases.append(
        ("illegal_transition", False, illegal_transition, DEFAULT_MAX_REPLAN_DEPTH, "illegal transition")
    )

    # 3. Broken prev_digest
    broken_digest = _make_chain(
        [
            ("Sense", 1, 0, 0, 0),
            ("Ingest", 1, 1, 1, 0),
        ]
    )
    broken_digest[1]["prev_digest"] = "f" * 64
    cases.append(
        ("broken_prev_digest", False, broken_digest, DEFAULT_MAX_REPLAN_DEPTH, "broken prev_digest")
    )

    # 4. wip_active = 2 exceeds WIP_CEILING = 1
    wip_overflow = _make_chain(
        [
            ("Sense", 1, 0, 0, 0),
            ("Ingest", 1, 1, 2, 0),
        ]
    )
    cases.append(
        ("wip_active_overflow", False, wip_overflow, DEFAULT_MAX_REPLAN_DEPTH, "wip_active=2")
    )

    # 5. replan_depth overflow (> max_replan_depth=3)
    replan_overflow = _make_chain(
        [
            ("Sense", 1, 0, 0, 0),
            ("Ingest", 1, 1, 1, 0),
            ("Validate", 1, 2, 1, 0),
            ("Mutate", 1, 3, 1, 0),
            ("Verify", 1, 4, 1, 0),
            ("Mutate", 1, 5, 1, 1),
            ("Verify", 1, 6, 1, 1),
            ("Mutate", 1, 7, 1, 2),
            ("Verify", 1, 8, 1, 2),
            ("Mutate", 1, 9, 1, 3),
            ("Verify", 1, 10, 1, 3),
            ("Mutate", 1, 11, 1, 4),
        ]
    )
    cases.append(
        ("replan_depth_overflow", False, replan_overflow, DEFAULT_MAX_REPLAN_DEPTH, "replan_depth=4")
    )

    # 6. epoch regression
    epoch_regression = _make_chain(
        [
            ("Sense", 2, 0, 0, 0),
            ("Ingest", 2, 1, 1, 0),
            ("Validate", 1, 99, 1, 0),
        ]
    )
    cases.append(
        ("epoch_regression", False, epoch_regression, DEFAULT_MAX_REPLAN_DEPTH, "epoch regression")
    )

    passed = 0
    for name, expect_ok, chain, max_replan, expect_substr in cases:
        try:
            summary = verify_receipts(chain, max_replan_depth=max_replan)
            if expect_ok:
                print(f"PASS {name}: count={summary['count']} replans={summary['replan_transitions']}")
                passed += 1
            else:
                print(f"FAIL {name}: expected VerificationError containing {expect_substr!r}, got OK")
        except VerificationError as exc:
            if not expect_ok and (expect_substr is None or expect_substr in str(exc)):
                print(f"PASS {name}: rejected ({exc})")
                passed += 1
            else:
                print(f"FAIL {name}: unexpected error ({exc})")

    total = len(cases)
    print(f"self-test: {passed}/{total} passed")
    return 0 if passed == total else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=f"Verify a JSON array of {SCHEMA_NAME} {SCHEMA_VERSION} receipts."
    )
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument(
        "--file",
        type=Path,
        help="Path to a JSON file containing an array of LOOP-0xAUTO receipts.",
    )
    mode.add_argument(
        "--self-test",
        action="store_true",
        help="Run built-in self-tests covering valid and invalid receipt chains.",
    )
    parser.add_argument(
        "--max-replan",
        type=int,
        default=DEFAULT_MAX_REPLAN_DEPTH,
        help=f"Maximum allowed replan_depth (default: {DEFAULT_MAX_REPLAN_DEPTH}).",
    )
    args = parser.parse_args(argv)

    if args.self_test:
        return run_self_test()

    try:
        raw = args.file.read_text(encoding="utf-8")
        data = json.loads(raw)
        summary = verify_receipts(data, max_replan_depth=args.max_replan)
    except (OSError, json.JSONDecodeError, VerificationError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
