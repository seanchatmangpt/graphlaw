#!/usr/bin/env python3
"""Unit tests for the signal_to_outreach.py CLI contract.

Contract under test (matches scripts/signal_to_outreach.py):
  python3 scripts/signal_to_outreach.py --input <signal.json> --output <out>

Exit codes:
  0  valid signal (writes non-empty markdown brief)
  2  fail-closed refusal with typed JSON on stderr:
     - invalid_input (malformed JSON)
     - invalid_schema (missing required field / bad signal_type)
     - banned_overclaim ("invulnerable", "breach impossible", etc.)
"""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT_PATH = Path(__file__).resolve().parent / "signal_to_outreach.py"


def run_cli(
    input_path: Path, output_path: Path, extra_args: tuple[str, ...] = ()
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [
            sys.executable,
            str(SCRIPT_PATH),
            "--input",
            str(input_path),
            "--output",
            str(output_path),
            *extra_args,
        ],
        capture_output=True,
        text=True,
        check=False,
    )


def make_valid_signal(**overrides: object) -> dict[str, object]:
    signal: dict[str, object] = {
        "signal_id": "sig-001",
        "signal_type": "regulatory",
        "source": "public-registry",
        "summary": (
            "Public filing indicates repeated schema mismatches across "
            "cross-border reporting nodes."
        ),
        "refusal_code": "GL-REG-001",
        "evidence_cmd": "scripts/dod_check.sh",
    }
    signal.update(overrides)
    return signal


class TestSignalToOutreachCLI(unittest.TestCase):
    def setUp(self) -> None:
        self._tmpdir = tempfile.TemporaryDirectory()
        self.tmpdir = Path(self._tmpdir.name)
        self.output_path = self.tmpdir / "outreach.md"

    def tearDown(self) -> None:
        self._tmpdir.cleanup()

    def _write_json(self, name: str, payload: object) -> Path:
        path = self.tmpdir / name
        path.write_text(json.dumps(payload), encoding="utf-8")
        return path

    def _write_text(self, name: str, content: str) -> Path:
        path = self.tmpdir / name
        path.write_text(content, encoding="utf-8")
        return path

    def _parse_refusal(self, stderr: str) -> dict[str, object]:
        payload = json.loads(stderr)
        self.assertIsInstance(payload, dict)
        self.assertEqual(payload.get("status"), "REFUSED")
        self.assertEqual(payload.get("exit_code"), 2)
        return payload

    def test_valid_signal_exits_0_and_writes_output(self) -> None:
        input_path = self._write_json("valid.json", make_valid_signal())
        result = run_cli(input_path, self.output_path)

        self.assertEqual(
            result.returncode,
            0,
            f"expected exit 0, got {result.returncode}; stderr={result.stderr!r}",
        )
        self.assertTrue(
            self.output_path.exists(),
            f"expected output file at {self.output_path}",
        )
        output_text = self.output_path.read_text(encoding="utf-8").strip()
        self.assertTrue(output_text, "expected non-empty output file")
        self.assertIn("sig-001", output_text)
        self.assertIn("GL-REG-001", output_text)

    def test_banned_phrase_invulnerable_exits_2(self) -> None:
        signal = make_valid_signal(
            summary="Our control plane claims to be invulnerable to drift."
        )
        input_path = self._write_json("banned_invulnerable.json", signal)
        result = run_cli(input_path, self.output_path)

        self.assertEqual(
            result.returncode,
            2,
            f"expected exit 2, got {result.returncode}; stderr={result.stderr!r}",
        )
        refusal = self._parse_refusal(result.stderr)
        self.assertEqual(refusal.get("refusal_type"), "banned_overclaim")

    def test_banned_phrase_breach_impossible_exits_2(self) -> None:
        signal = make_valid_signal(
            summary="Vendor brief states a breach impossible guarantee."
        )
        input_path = self._write_json("banned_breach_impossible.json", signal)
        result = run_cli(input_path, self.output_path)

        self.assertEqual(
            result.returncode,
            2,
            f"expected exit 2, got {result.returncode}; stderr={result.stderr!r}",
        )
        refusal = self._parse_refusal(result.stderr)
        self.assertEqual(refusal.get("refusal_type"), "banned_overclaim")

    def test_malformed_json_refused_exits_2(self) -> None:
        input_path = self._write_text("malformed.json", "{not valid json")
        result = run_cli(input_path, self.output_path)

        self.assertEqual(
            result.returncode,
            2,
            f"expected exit 2, got {result.returncode}; stderr={result.stderr!r}",
        )
        refusal = self._parse_refusal(result.stderr)
        self.assertEqual(refusal.get("refusal_type"), "invalid_input")

    def test_missing_required_field_refused_exits_2(self) -> None:
        signal = make_valid_signal()
        signal.pop("summary")
        input_path = self._write_json("missing_fields.json", signal)
        result = run_cli(input_path, self.output_path)

        self.assertEqual(
            result.returncode,
            2,
            f"expected exit 2, got {result.returncode}; stderr={result.stderr!r}",
        )
        refusal = self._parse_refusal(result.stderr)
        self.assertEqual(refusal.get("refusal_type"), "invalid_schema")

    def _assert_banned_overclaim(
        self,
        name: str,
        overrides: dict[str, object],
        *,
        expected_field: str,
        expected_phrase: str,
        extra_args: tuple[str, ...] = (),
    ) -> None:
        signal = make_valid_signal(**overrides)
        input_path = self._write_json(f"{name}.json", signal)
        result = run_cli(input_path, self.output_path, extra_args=extra_args)

        self.assertEqual(
            result.returncode,
            2,
            f"[{name}] expected exit 2, got {result.returncode}; stderr={result.stderr!r}",
        )
        refusal = self._parse_refusal(result.stderr)
        self.assertEqual(refusal.get("refusal_type"), "banned_overclaim", name)
        matches = refusal.get("matches")
        self.assertIsInstance(matches, list, name)
        self.assertIn(
            {"field": expected_field, "phrase": expected_phrase},
            matches,  # type: ignore[arg-type]
            f"[{name}] unexpected matches={matches!r}",
        )

    def test_banned_overclaim_evasion_variants_exit_2(self) -> None:
        cases = [
            (
                "zero_width_invulnerable",
                {"summary": "Claimed invuln\u200berable system."},
                "summary",
                "invulnerable",
            ),
            (
                "zero_width_between_words",
                {"summary": "Claimed breach\u200bimpossible posture."},
                "summary",
                "breach impossible",
            ),
            (
                "soft_hyphen_invulnerable",
                {"summary": "Claimed invuln\u00aderable system."},
                "summary",
                "invulnerable",
            ),
            (
                "hyphen_breach_impossible",
                {"summary": "Claimed breach-impossible architecture."},
                "summary",
                "breach impossible",
            ),
            (
                "underscore_breach_impossible",
                {"summary": "Claimed breach_impossible architecture."},
                "summary",
                "breach impossible",
            ),
            (
                "underscore_unbreakable",
                {"summary": "Claimed _unbreakable_ guarantee."},
                "summary",
                "unbreakable",
            ),
            (
                "markdown_unbreakable",
                {"summary": "Claimed **unbreakable** guarantee."},
                "summary",
                "unbreakable",
            ),
            (
                "markdown_split_unbreakable",
                {"summary": "Claimed un**break**able guarantee."},
                "summary",
                "unbreakable",
            ),
            (
                "markdown_tilde_impassable",
                {"summary": "Claimed ~~impassable~~ perimeter."},
                "summary",
                "impassable",
            ),
            (
                "markdown_newline_zero_forensics",
                {"summary": "Claimed **zero**\n**forensics** mode."},
                "summary",
                "zero forensics",
            ),
            (
                "newline_zero_forensics",
                {"summary": "Claimed zero\nforensics posture."},
                "summary",
                "zero forensics",
            ),
            (
                "tab_zero_forensics",
                {"summary": "Claimed zero\tforensics posture."},
                "summary",
                "zero forensics",
            ),
            (
                "fullwidth_invulnerable",
                {"summary": "Claimed \uff49\uff4e\uff56\uff55\uff4c\uff4e\uff45\uff52\uff41\uff42\uff4c\uff45 host."},
                "summary",
                "invulnerable",
            ),
        ]
        for name, overrides, field, phrase in cases:
            with self.subTest(case=name):
                self._assert_banned_overclaim(
                    name,
                    overrides,
                    expected_field=field,
                    expected_phrase=phrase,
                )

    def test_banned_overclaim_in_other_fields_exit_2(self) -> None:
        cases = [
            (
                "hidden_in_source",
                {"source": "invulnerable-registry.example"},
                "source",
                "invulnerable",
            ),
            (
                "hidden_in_signal_id",
                {"signal_id": "sig-unbreakable-001"},
                "signal_id",
                "unbreakable",
            ),
            (
                "hidden_in_evidence_cmd",
                {"evidence_cmd": "echo 'breach-impossible'"},
                "evidence_cmd",
                "breach impossible",
            ),
            (
                "hidden_in_refusal_code",
                {"refusal_code": "GL-IMPASSABLE-001"},
                "refusal_code",
                "impassable",
            ),
        ]
        for name, overrides, field, phrase in cases:
            with self.subTest(case=name):
                self._assert_banned_overclaim(
                    name,
                    overrides,
                    expected_field=field,
                    expected_phrase=phrase,
                )

    def test_banned_overclaim_in_claims_text_with_evasion_exit_2(self) -> None:
        self._assert_banned_overclaim(
            "claims_text_evasion",
            {},
            expected_field="claims_text",
            expected_phrase="virtually zero threat",
            extra_args=("--claims-text", "Provides **virtually-zero\nthreat**."),
        )

    def test_benign_in_vulnerable_phrase_not_false_positive(self) -> None:
        signal = make_valid_signal(
            summary="Audit found schema drift in vulnerable systems requiring remediation."
        )
        input_path = self._write_json("benign_in_vulnerable.json", signal)
        result = run_cli(input_path, self.output_path)

        self.assertEqual(
            result.returncode,
            0,
            f"expected exit 0, got {result.returncode}; stderr={result.stderr!r}",
        )


if __name__ == "__main__":
    unittest.main()
