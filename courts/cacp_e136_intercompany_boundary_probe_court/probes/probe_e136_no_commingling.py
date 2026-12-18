#!/usr/bin/env python3
"""Real probe: verify the no-commingling marker for flow f3 (0xE136 family
R3). Exit 0 = evidenced; nonzero = boundary law violated."""
import sys
from pathlib import Path
FIXTURE = Path(__file__).resolve().parent.parent / "intercompany_boundary_fixture_valid.ttl"
text = FIXTURE.read_text()
if 'cacp:subject "flow:f3:corp-gamma->corp-alpha"' not in text:
    sys.stderr.write("flow f3 absent from estate fixture\n")
    sys.exit(14)
if "cacp:noComminglingEvidence" not in text:
    sys.stderr.write("no-commingling duty unevided\n")
    sys.exit(14)
sys.exit(0)
