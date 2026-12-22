#!/usr/bin/env bash
# receipt_chain_sync.sh — SHA-512 sidecar chain over receipts/ (lane L52).
#
# Enumerates every file under receipts/ (recursive, sorted by relpath),
# computes /usr/bin/shasum -a 512 per file, and writes receipts/CHAIN.blake3
# (legacy path; cut over atomically to receipts/CHAIN.sha512 when re-minting):
#   one line per receipt:   <digest>  <relpath>
#   final line:             chain_head  <digest-of-concatenated-digests>
#
# Modes:
#   (default)        sync: verify existing chain, then write/update CHAIN.blake3.
#                    TAMPER-DETECTED + exit 1 if any receipt file's digest
#                    changed vs the existing chain (receipts are immutable;
#                    a new file only extends the chain, it never rewrites one).
#   --check          verify only, no write. exit 0 verified / 1 tamper-or-missing.
#
# Target tree: defaults to the repo containing this script; an optional second
# argument names another root (e.g. a /tmp copy for tamper-testing):
#   scripts/receipt_chain_sync.sh [--check] [repo-root]
#
# Idempotent: second sync run with no receipt changes verifies and writes
# a byte-identical CHAIN.blake3.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [ "${2:-}" != "" ]; then
  REPO_ROOT="$(cd "$2" && pwd)"
fi
RECEIPTS_DIR="$REPO_ROOT/receipts"
# Legacy file receipts/CHAIN.blake3 still exists on disk and must be cut over
# atomically to $RECEIPTS_DIR/CHAIN.sha512 when re-minting the chain.
CHAIN="$RECEIPTS_DIR/CHAIN.blake3"
MODE="${1:-sync}"

if [ "$MODE" != "--check" ] && [ "$MODE" != "sync" ]; then
  echo "USAGE: $0 [sync|--check]" >&2
  exit 2
fi

cd "$REPO_ROOT"

# Enumerate all receipt files recursively, sorted, relative to repo root.
FILES=()
while IFS= read -r f; do
  FILES+=("$f")
done < <(cd "$RECEIPTS_DIR" && find . -type f ! -name 'CHAIN.blake3' ! -name 'CHAIN.sha512' -print | sed 's|^\./||' | LC_ALL=C sort | sed 's|^|receipts/|')

if [ "${#FILES[@]}" -eq 0 ]; then
  echo "TAMPER-CHECK-SKIP: no receipt files under $RECEIPTS_DIR" >&2
  exit 1
fi

# Current per-file digests, sorted order.
CURRENT="$(/usr/bin/shasum -a 512 "${FILES[@]}")"
CURRENT_HEAD="$(printf '%s' "$CURRENT" | /usr/bin/shasum -a 512 | awk '{print $1}')"

verify_against_chain() {
  if [ ! -f "$CHAIN" ]; then
    echo "NO-CHAIN: $CHAIN missing" >&2
    return 1
  fi
  local existing_head
  existing_head="$(awk '$1=="chain_head"{print $2}' "$CHAIN")"
  if [ -z "$existing_head" ]; then
    echo "TAMPER-DETECTED: $CHAIN has no chain_head line" >&2
    return 1
  fi
  local drifted=0
  local chain_body chain_head_computed
  chain_body="$(grep -v '^chain_head ' "$CHAIN" || true)"
  chain_head_computed="$(printf '%s' "$chain_body" | /usr/bin/shasum -a 512 | awk '{print $1}')"
  if [ "$existing_head" != "$chain_head_computed" ]; then
    echo "TAMPER-DETECTED: chain_head mismatch (chain=$existing_head computed=$chain_head_computed)" >&2
    drifted=1
  elif [ "$MODE" = "--check" ] && [ "$existing_head" != "$CURRENT_HEAD" ]; then
    echo "TAMPER-DETECTED: chain_head mismatch (chain=$existing_head current=$CURRENT_HEAD)" >&2
    drifted=1
  fi
  if [ "$MODE" = "--check" ]; then
    local unlisted
    unlisted="$(LC_ALL=C comm -23 <(printf '%s\n' "${FILES[@]}") <(awk 'NF>=2 && $1!="chain_head"{print $2}' "$CHAIN" | LC_ALL=C sort))"
    if [ -n "$unlisted" ]; then
      while IFS= read -r f; do
        echo "TAMPER-DETECTED: $f (unlisted file not in chain)" >&2
      done <<< "$unlisted"
      drifted=1
    fi
  fi
  # Verify each receipt file listed in the existing chain against its recorded digest.
  while read -r digest relpath; do
    [ "$digest" = "chain_head" ] && continue
    if [ ! -f "$relpath" ]; then
      echo "TAMPER-DETECTED: $relpath (file listed in chain is missing)" >&2
      drifted=1
      continue
    fi
    local actual
    actual="$(/usr/bin/shasum -a 512 "$relpath" | awk '{print $1}')"
    if [ "$actual" != "$digest" ]; then
      echo "TAMPER-DETECTED: $relpath (chain=$digest actual=$actual)" >&2
      drifted=1
    fi
  done < <(awk 'NF>=2{print $1, $2}' "$CHAIN")
  return "$drifted"
}

if [ "$MODE" = "--check" ]; then
  if verify_against_chain; then
    echo "VERIFIED: $(grep -cv '^chain_head' "$CHAIN" || true) receipts match CHAIN.blake3; head=$CURRENT_HEAD"
    exit 0
  fi
  exit 1
fi

# sync mode: existing chain must verify before any write.
if [ -f "$CHAIN" ]; then
  if ! verify_against_chain; then
    echo "REFUSED: chain drift above; receipts are immutable — no CHAIN.blake3 write (exit 1)" >&2
    exit 1
  fi
fi

NEW_CHAIN="$(printf '%s\nchain_head %s\n' "$CURRENT" "$CURRENT_HEAD")"
if [ -f "$CHAIN" ] && [ "$(cat "$CHAIN")" = "$NEW_CHAIN" ]; then
  echo "NO-OP: CHAIN.blake3 already current; head=$CURRENT_HEAD"
  exit 0
fi

printf '%s\n' "$NEW_CHAIN" > "$CHAIN"
echo "SYNCED: ${#FILES[@]} receipts chained; head=$CURRENT_HEAD -> $CHAIN"
