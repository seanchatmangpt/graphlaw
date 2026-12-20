#!/usr/bin/env python3
"""Convert a JSON enforcement/refusal signal into a grounded outreach brief.

Zero-dependency Python 3 stdlib CLI that fails closed (exit code 2 with a
typed JSON refusal on stderr) when input is malformed, fails schema validation,
or contains banned security overclaims.

Usage:
    signal_to_outreach.py --input signal.json [--claims-text "..."] [--output brief.md]
    cat signal.json | signal_to_outreach.py --input -
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import unicodedata
from pathlib import Path
from typing import Any

EXIT_OK = 0
EXIT_REFUSED = 2

VALID_SIGNAL_TYPES = ("cve", "regulatory", "audit_gap", "sbir")

BANNED_OVERCLAIMS = (
    "invulnerable",
    "breach impossible",
    "zero forensics",
    "virtually zero threat",
    "unbreakable",
    "impassable",
)

_BANNED_PATTERNS = tuple(
    (
        phrase,
        re.compile(
            r"\b" + r"\s+".join(re.escape(part) for part in phrase.split()) + r"\b",
            re.IGNORECASE,
        ),
    )
    for phrase in BANNED_OVERCLAIMS
)

_MARKDOWN_MARKER_RE = re.compile(r"[*~`]+")
_WORD_SEPARATOR_RE = re.compile(r"[-_\u2010-\u2015\u2212]+")
_WHITESPACE_RE = re.compile(r"\s+")


def _normalize_variants(text: str) -> tuple[str, ...]:
    """Return canonicalized text variants resistant to formatting/invisible evasion."""
    nfkc = unicodedata.normalize("NFKC", text)
    # Variant 1: strip invisible format chars (e.g. ZWSP/ZWNJ/ZWJ/soft hyphen)
    # so split single words like "invuln\u200berable" collapse back together.
    cf_stripped = "".join(ch for ch in nfkc if unicodedata.category(ch) != "Cf")
    # Variant 2: replace invisible format chars with spaces so phrases separated
    # by zero-width/soft-hyphen chars like "breach\u200bimpossible" still match.
    cf_spaced = "".join(
        " " if unicodedata.category(ch) == "Cf" else ch for ch in nfkc
    )

    variants: list[str] = []
    for raw in (cf_stripped, cf_spaced):
        cleaned = _MARKDOWN_MARKER_RE.sub("", raw)
        cleaned = _WORD_SEPARATOR_RE.sub(" ", cleaned)
        cleaned = _WHITESPACE_RE.sub(" ", cleaned).strip()
        if cleaned and cleaned not in variants:
            variants.append(cleaned)
    return tuple(variants)

_DEFENSIBLE_ANGLES = {
    "cve": (
        "Frame the conversation around deterministic, reproducible enforcement "
        "against the reported defect class. Emphasize fail-closed refusal "
        "behavior, pinned verification commands, and auditable evidence rather "
        "than broad security absolutes."
    ),
    "regulatory": (
        "Connect the regulatory requirement to machine-checkable policy gates "
        "and verifiable refusal receipts. Position the control boundary as a "
        "measurable reduction in compliance drift with explicit failure modes."
    ),
    "audit_gap": (
        "Focus on closing the specific audit finding with a deterministic "
        "check that emits structured pass/refusal output. Highlight that "
        "reviewers can re-run the same verification command to inspect state."
    ),
    "sbir": (
        "Tie the research topic to concrete, falsifiable engineering "
        "milestones: formal refusal semantics, zero-dependency verification "
        "harnesses, and reproducible test artifacts suitable for evaluation."
    ),
}

_EMAIL_SUBJECT_PREFIX = {
    "cve": "Reproducible enforcement check for",
    "regulatory": "Machine-checkable gate for",
    "audit_gap": "Closing audit finding",
    "sbir": "Verifiable control boundary for",
}


def emit_refusal(
    refusal_type: str,
    reason: str,
    *,
    signal_id: str | None = None,
    matches: list[dict[str, str]] | None = None,
) -> int:
    """Write a typed JSON refusal to stderr and return exit code 2."""
    payload: dict[str, Any] = {
        "status": "REFUSED",
        "refusal_type": refusal_type,
        "exit_code": EXIT_REFUSED,
        "signal_id": signal_id,
        "reason": reason,
    }
    if matches is not None:
        payload["matches"] = matches
    sys.stderr.write(json.dumps(payload, indent=2, sort_keys=True) + "\n")
    return EXIT_REFUSED


def read_input_text(input_arg: str) -> str:
    """Read raw JSON text from stdin ('-') or a file path."""
    if input_arg == "-":
        return sys.stdin.read()
    path = Path(input_arg)
    return path.read_text(encoding="utf-8")


def validate_signal(raw: Any) -> tuple[dict[str, Any] | None, str | None]:
    """Validate required and optional fields of a signal object."""
    if not isinstance(raw, dict):
        return None, "Signal payload must be a JSON object."

    required_fields = ("signal_id", "signal_type", "source", "summary")
    cleaned: dict[str, Any] = {}

    for field in required_fields:
        value = raw.get(field)
        if not isinstance(value, str) or not value.strip():
            return None, f"Field '{field}' must be a non-empty string."
        cleaned[field] = value.strip()

    signal_type = cleaned["signal_type"].lower()
    if signal_type not in VALID_SIGNAL_TYPES:
        allowed = ", ".join(VALID_SIGNAL_TYPES)
        return None, f"Field 'signal_type' must be one of: {allowed}."
    cleaned["signal_type"] = signal_type

    for opt_field in ("refusal_code", "evidence_cmd"):
        value = raw.get(opt_field)
        if value is None:
            cleaned[opt_field] = None
        elif isinstance(value, str):
            stripped = value.strip()
            cleaned[opt_field] = stripped if stripped else None
        else:
            return None, f"Optional field '{opt_field}' must be a string or null."

    return cleaned, None


def find_banned_overclaims(fields: list[tuple[str, str]]) -> list[dict[str, str]]:
    """Return all banned overclaim phrases found across named text fields."""
    matches: list[dict[str, str]] = []
    for field_name, text in fields:
        if not text:
            continue
        variants = _normalize_variants(text)
        for phrase, pattern in _BANNED_PATTERNS:
            if any(pattern.search(variant) for variant in variants):
                matches.append({"field": field_name, "phrase": phrase})
    return matches


def render_brief(signal: dict[str, Any]) -> str:
    """Render a deterministic, grounded markdown outreach brief."""
    signal_id = signal["signal_id"]
    signal_type = signal["signal_type"]
    source = signal["source"]
    summary = signal["summary"]
    refusal_code = signal["refusal_code"]
    evidence_cmd = signal["evidence_cmd"]

    angle = _DEFENSIBLE_ANGLES[signal_type]
    subject_prefix = _EMAIL_SUBJECT_PREFIX[signal_type]
    subject = f"{subject_prefix} {signal_id}"

    summary_lines = [
        f"- **Signal ID:** `{signal_id}`",
        f"- **Signal Type:** `{signal_type}`",
        f"- **Source:** {source}",
    ]
    if refusal_code:
        summary_lines.append(f"- **Refusal Code:** `{refusal_code}`")
    summary_lines.append(f"- **Summary:** {summary}")

    refusal_sentence = (
        f" It maps directly to refusal code `{refusal_code}` so policy violations "
        "fail closed with structured output."
        if refusal_code
        else " It is structured to fail closed with explicit refusal output when a check does not pass."
    )
    verify_sentence = (
        "You can reproduce the verification step locally using the command in the brief."
        if evidence_cmd
        else "If useful, I can share a reproducible local verification command tailored to your environment."
    )

    email_body = (
        f"**Subject:** {subject}\n\n"
        "Hi [Name],\n\n"
        f"I saw {signal_id} ({source}): {summary}\n\n"
        "We focus on turning signals like this into deterministic, inspectable "
        f"checks rather than prose assurances.{refusal_sentence} {verify_sentence}\n\n"
        "Would a brief technical note showing how this boundary behaves under "
        "both passing and failing inputs be useful to your team?\n\n"
        "Best,\n"
        "[Sender]"
    )

    if evidence_cmd:
        verification_block = f"```sh\n{evidence_cmd}\n```"
    else:
        verification_block = (
            "No `evidence_cmd` was provided in the input signal.\n\n"
            "```sh\n"
            f"# TODO: attach a reproducible verification command for {signal_id}\n"
            "```"
        )

    sections = [
        f"# Outreach Brief: {signal_id}",
        "",
        "## Signal Summary",
        "",
        "\n".join(summary_lines),
        "",
        "## Defensible Angle",
        "",
        angle,
        "",
        "## Cold Email Draft",
        "",
        email_body,
        "",
        "## Verification Command",
        "",
        verification_block,
        "",
    ]
    return "\n".join(sections)


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Generate a deterministic, grounded markdown outreach brief from a "
            "JSON enforcement/refusal signal. Fails closed (exit 2) on banned "
            "overclaims or invalid input."
        )
    )
    parser.add_argument(
        "--input",
        required=True,
        metavar="FILE|-",
        help="Path to input JSON signal file, or '-' to read from stdin.",
    )
    parser.add_argument(
        "--claims-text",
        default="",
        help="Optional draft claims text to scan for banned overclaims.",
    )
    parser.add_argument(
        "--output",
        default=None,
        metavar="PATH",
        help="Optional output path for the markdown brief (defaults to stdout).",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)

    try:
        raw_text = read_input_text(args.input)
    except OSError as exc:
        return emit_refusal("invalid_input", f"Failed to read input '{args.input}': {exc}")

    try:
        parsed = json.loads(raw_text)
    except json.JSONDecodeError as exc:
        return emit_refusal("invalid_input", f"Invalid JSON input: {exc}")

    signal, schema_error = validate_signal(parsed)
    if schema_error is not None or signal is None:
        raw_id = parsed.get("signal_id") if isinstance(parsed, dict) else None
        signal_id = raw_id.strip() if isinstance(raw_id, str) and raw_id.strip() else None
        return emit_refusal("invalid_schema", schema_error or "Invalid signal schema.", signal_id=signal_id)

    matches = find_banned_overclaims(
        [
            ("signal_id", signal["signal_id"]),
            ("source", signal["source"]),
            ("summary", signal["summary"]),
            ("refusal_code", signal["refusal_code"] or ""),
            ("evidence_cmd", signal["evidence_cmd"] or ""),
            ("claims_text", args.claims_text),
        ]
    )
    if matches:
        phrases = ", ".join(sorted({m["phrase"] for m in matches}))
        return emit_refusal(
            "banned_overclaim",
            f"Banned overclaim phrase(s) detected: {phrases}.",
            signal_id=signal["signal_id"],
            matches=matches,
        )

    brief = render_brief(signal)

    if args.output:
        out_path = Path(args.output)
        try:
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(brief, encoding="utf-8")
        except OSError as exc:
            return emit_refusal(
                "invalid_input",
                f"Failed to write output '{args.output}': {exc}",
                signal_id=signal["signal_id"],
            )
    else:
        sys.stdout.write(brief)

    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main())
