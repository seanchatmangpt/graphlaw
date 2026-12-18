#!/usr/bin/env python3
"""Real probe: verify the subject-anonymity marker for counterparty c1
(0xE597 family R1). Exit 0 = evidenced; nonzero = anonymity law violated."""
import sys
from pathlib import Path
FIXTURE = Path(__file__).resolve().parent.parent / "pooled_custody_fixture_valid.ttl"
text = FIXTURE.read_text()
if 'cacp:subject "counterparty:c1"' not in text:
    sys.stderr.write("counterparty c1 absent from estate fixture\n")
    sys.exit(23)  # 0xE597 family R1 signal
if "cacp:subjectAnonymityEvidence" not in text:
    sys.stderr.write("subject-anonymity duty unevidenced\n")
    sys.exit(23)
sys.exit(0)
