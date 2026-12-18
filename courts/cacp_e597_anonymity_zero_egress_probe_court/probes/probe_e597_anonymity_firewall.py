#!/usr/bin/env python3
"""Real probe: verify the anonymity firewall marker (0xE549 sense routed
through 0xE597 per registry notes) for firewall f1. Exit 0 = evidenced;
nonzero = firewall unevidenced."""
import sys
from pathlib import Path
FIXTURE = Path(__file__).resolve().parent.parent / "pooled_custody_fixture_valid.ttl"
text = FIXTURE.read_text()
if 'cacp:subject "firewall:f1"' not in text:
    sys.stderr.write("firewall f1 absent from estate fixture\n")
    sys.exit(25)  # 0xE597 family R3 signal
if "cacp:anonymityFirewallEvidence" not in text:
    sys.stderr.write("anonymity-firewall duty unevidenced\n")
    sys.exit(25)
sys.exit(0)
