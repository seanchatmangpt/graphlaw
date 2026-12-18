#!/usr/bin/env python3
"""Real probe: verify the sole-custody marker for asset a1 (0xE592 family R1).
Exit 0 = evidenced; nonzero = custody law violated."""
import sys
from pathlib import Path
FIXTURE = Path(__file__).resolve().parent.parent / "pooled_custody_fixture_valid.ttl"
text = FIXTURE.read_text()
if 'cacp:subject "asset:a1"' not in text:
    sys.stderr.write("asset a1 absent from estate fixture\n")
    sys.exit(14)  # 0xE592 family R1 signal
if "cacp:soleCustodyEvidence" not in text:
    sys.stderr.write("sole-custody duty unevidenced\n")
    sys.exit(14)
sys.exit(0)
