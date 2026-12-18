#!/usr/bin/env python3
"""Real probe: verify the segregation marker for pool p1 (0xE592 family R2)."""
import sys
from pathlib import Path
FIXTURE = Path(__file__).resolve().parent.parent / "pooled_custody_fixture_valid.ttl"
text = FIXTURE.read_text()
if 'cacp:subject "pool:p1"' not in text:
    sys.stderr.write("pool p1 absent from estate fixture\n")
    sys.exit(14)
if "cacp:segregationEvidence" not in text:
    sys.stderr.write("segregation duty unevidenced\n")
    sys.exit(14)
sys.exit(0)
