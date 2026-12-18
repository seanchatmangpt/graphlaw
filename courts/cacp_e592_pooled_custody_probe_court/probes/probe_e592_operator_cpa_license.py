#!/usr/bin/env python3
"""Real probe: verify the CPA-license marker for operator o1 (0xE592 family R3)."""
import sys
from pathlib import Path
FIXTURE = Path(__file__).resolve().parent.parent / "pooled_custody_fixture_valid.ttl"
text = FIXTURE.read_text()
if 'cacp:subject "operator:o1"' not in text:
    sys.stderr.write("operator o1 absent from estate fixture\n")
    sys.exit(14)
if "cacp:cpaLicenseEvidence" not in text:
    sys.stderr.write("CPA-license duty unevidenced\n")
    sys.exit(14)
sys.exit(0)
