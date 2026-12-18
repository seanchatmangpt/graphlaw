#!/usr/bin/env python3
"""Real probe: verify zero counterparty-IRI egress for vault v1 (0xE597
family R2). Exit 0 = no egress evidenced; nonzero = an anonymity egress
breach is present."""
import sys
from pathlib import Path
FIXTURE = Path(__file__).resolve().parent.parent / "pooled_custody_fixture_valid.ttl"
text = FIXTURE.read_text()
if 'cacp:subject "vault:v1"' not in text:
    sys.stderr.write("vault v1 absent from estate fixture\n")
    sys.exit(24)  # 0xE597 family R2 signal
if "cacp:zeroIriEgressEvidence" not in text:
    sys.stderr.write("zero-egress duty unevidenced\n")
    sys.exit(24)
for banned in ("http://", "egressEndpoint", "externalRecipient"):
    if banned in text.replace("http://www.w3.org/", ""):
        sys.stderr.write(f"egress marker present in fixture: {banned}\n")
        sys.exit(24)
sys.exit(0)
