#!/usr/bin/env python3
"""Real probe: verify the distinct-entity marker for flow f1 (0xE136 family
R1). Exit 0 = evidenced; nonzero = boundary law violated."""
import sys
from pathlib import Path
FIXTURE = Path(__file__).resolve().parent.parent / "intercompany_boundary_fixture_valid.ttl"
text = FIXTURE.read_text()
if 'cacp:subject "flow:f1:corp-alpha->corp-beta"' not in text:
    sys.stderr.write("flow f1 absent from estate fixture\n")
    sys.exit(14)
if "cacp:distinctEntityEvidence" not in text:
    sys.stderr.write("distinct-entity duty unevidenced\n")
    sys.exit(14)
sys.exit(0)
