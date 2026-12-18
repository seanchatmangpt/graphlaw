#!/usr/bin/env python3
"""Real probe: verify the boundary-crossing marker for flow f2 (0xE136
family R2). Exit 0 = evidenced; nonzero = boundary law violated."""
import sys
from pathlib import Path
FIXTURE = Path(__file__).resolve().parent.parent / "intercompany_boundary_fixture_valid.ttl"
text = FIXTURE.read_text()
if 'cacp:subject "flow:f2:corp-beta->corp-gamma"' not in text:
    sys.stderr.write("flow f2 absent from estate fixture\n")
    sys.exit(14)
if "cacp:boundaryCrossingEvidence" not in text:
    sys.stderr.write("boundary-crossing duty unevidenced\n")
    sys.exit(14)
if 'crossings "1"' not in text:
    sys.stderr.write("crossing count unevidenced\n")
    sys.exit(14)
sys.exit(0)
