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


def run_cli(input_path: Path, output_path: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [
            sys.executable,
            str(SCRIPT_PATH),
            "--input",
            str(input_path),
            "--output",
            str(output_path),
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


if __name__ == "__main__":
    unittest.main()
