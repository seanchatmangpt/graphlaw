#!/usr/bin/env bash
set -euo pipefail

ROOT="${1:-$(cd "$(dirname "$0")/.." && pwd)}"

# Allowlist only 0xE820/ban rules, this gate script, and immutable archives.
HITS="$(
  rg -n --no-heading 'blake3' "$ROOT" \
    --glob '!scripts/graphlaw_no_blake3_gate.sh' \
    --glob '!receipts/**' \
    --glob '!docs/archive/**' \
    --glob '!CHANGELOG.md' \
    --glob '!target/**' \
    --glob '!.git/**' \
    --glob '!*.lock' \
    | grep -v -E '0xE820|no_blake3|ban|refuse|forbid|disallow' \
    || true
)"

if [ -n "$HITS" ]; then
  echo "graphlaw_no_blake3_gate: FAIL (0xE820: forbidden blake3 reference found)" >&2
  echo "$HITS" >&2
  exit 1
fi

echo "graphlaw_no_blake3_gate: PASS"
exit 0
