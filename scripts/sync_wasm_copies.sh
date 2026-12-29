#!/usr/bin/env bash
# sync_wasm_copies.sh - copy the canonical graphlaw.wasm to every consumer copy, then
# verify every copy against the SHA-512 pin. NEVER builds a wasm (builds were not
# byte-reproducible on 2026-09-30: copy only).
#
# Canonical : priv/graphlaw.wasm  (pin: priv/graphlaw.wasm.sha512, also registry/ARTIFACTS.sha512)
# Copies    : graphlaw_ex/priv/graphlaw/graphlaw.wasm
#             ../ash_graphlaw/priv/graphlaw/graphlaw.wasm   (override: ASH_GRAPHLAW_ROOT)
#             js/npm/wasm/graphlaw.wasm
#
# Note: js/npm/scripts/build.mjs ALSO copies priv/graphlaw.wasm into js/npm/wasm and
# regenerates js/npm/src/generated/artifact-meta.ts. Run that build after this script
# when artifact-meta.ts must be refreshed; this script only keeps the bytes in step.
#
# Usage:
#   bash scripts/sync_wasm_copies.sh            copy canonical over the copies, then verify
#   bash scripts/sync_wasm_copies.sh --check    verify only, copy nothing (exit 1 on divergence)
#   bash scripts/sync_wasm_copies.sh --self-test  planted-fault negative controls in a scratch dir
#
# Exit codes: 0 all copies identical to the pinned canonical | 1 divergence / pin mismatch
#             2 refused (shasum or pin or canonical or target package root missing).
set -u

MODE="sync"
case "${1:-}" in
  "") MODE="sync" ;;
  --check) MODE="check" ;;
  --self-test) MODE="self-test" ;;
  -h|--help) sed -n '2,24p' "$0"; exit 0 ;;
  *) echo "sync_wasm_copies: unknown argument: $1" >&2; exit 2 ;;
esac

ROOT="${GRAPHLAW_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
ASH="${ASH_GRAPHLAW_ROOT:-$ROOT/../ash_graphlaw}"

CANON="$ROOT/priv/graphlaw.wasm"
PIN="$ROOT/priv/graphlaw.wasm.sha512"

refuse() { echo "REFUSED: $1" >&2; exit 2; }

sha512_file() { shasum -a 512 "$1" 2>/dev/null | awk '{print $1}'; }

run_sync() {
  command -v shasum >/dev/null 2>&1 || refuse "shasum missing; refusing to fake-pass"
  [ -f "$PIN" ] || refuse "pin file missing: $PIN"
  [ -f "$CANON" ] || refuse "canonical wasm missing: $CANON"

  local pinned actual
  pinned=$(awk 'NR==1 {print $1}' "$PIN")
  [ -n "$pinned" ] || refuse "pin file has no hash on line 1: $PIN"
  actual=$(sha512_file "$CANON")
  [ -n "$actual" ] || refuse "shasum -a 512 failed on canonical: $CANON"
  if [ "$actual" != "$pinned" ]; then
    echo "FAIL canonical $CANON sha512 $actual != pin $pinned" >&2
    return 1
  fi

  local targets=(
    "$ROOT|$ROOT/graphlaw_ex/priv/graphlaw/graphlaw.wasm"
    "$ASH|$ASH/priv/graphlaw/graphlaw.wasm"
    "$ROOT|$ROOT/js/npm/wasm/graphlaw.wasm"
  )
  local rc=0 entry pkg dst got
  for entry in "${targets[@]}"; do
    pkg="${entry%%|*}"
    dst="${entry#*|}"
    [ -d "$pkg" ] || refuse "target package root missing: $pkg (for $dst)"
    if [ "$MODE" = "sync" ]; then
      mkdir -p "$(dirname "$dst")" || refuse "cannot create $(dirname "$dst")"
      got=$(sha512_file "$dst")
      if [ "$got" != "$pinned" ]; then
        cp "$CANON" "$dst.tmp.$$" || refuse "copy failed: $dst"
        mv -f "$dst.tmp.$$" "$dst" || refuse "rename failed: $dst"
        echo "copied  $dst"
      fi
    fi
    got=$(sha512_file "$dst")
    if [ "$got" = "$pinned" ]; then
      echo "ok      $dst sha512 $got"
    else
      echo "FAIL    $dst sha512 '${got:-unreadable}' != pin $pinned" >&2
      rc=1
    fi
  done
  return $rc
}

self_test() {
  command -v shasum >/dev/null 2>&1 || refuse "shasum missing; refusing to fake-pass"
  local d fails=0
  d=$(mktemp -d "${TMPDIR:-/tmp}/sync_wasm_selftest.XXXXXX") || refuse "mktemp failed"
  mkdir -p "$d/gl/priv" "$d/gl/graphlaw_ex/priv/graphlaw" "$d/gl/js/npm/wasm" \
           "$d/ash/priv/graphlaw"
  printf 'canonical-bytes-0123456789' > "$d/gl/priv/graphlaw.wasm"
  printf '%s  priv/graphlaw.wasm\n' "$(sha512_file "$d/gl/priv/graphlaw.wasm")" > "$d/gl/priv/graphlaw.wasm.sha512"
  printf 'canonical-bytes-0123456789' > "$d/gl/graphlaw_ex/priv/graphlaw/graphlaw.wasm"
  printf 'canonical-bytes-0123456789' > "$d/ash/priv/graphlaw/graphlaw.wasm"
  printf 'canonical-bytes-0123456789-STALE-TAIL' > "$d/gl/js/npm/wasm/graphlaw.wasm"
  local env=(env GRAPHLAW_ROOT="$d/gl" ASH_GRAPHLAW_ROOT="$d/ash")

  # control 1: planted stale copy must be detected by --check (exit 1)
  "${env[@]}" bash "$0" --check >/dev/null 2>&1; local rc=$?
  if [ "$rc" -ne 1 ]; then echo "SELF-TEST FAIL: planted stale copy not detected (rc=$rc)"; fails=$((fails+1)); fi
  # control 2: sync must repair it (exit 0) and --check must then pass
  "${env[@]}" bash "$0" >/dev/null 2>&1; rc=$?
  if [ "$rc" -ne 0 ]; then echo "SELF-TEST FAIL: sync did not converge (rc=$rc)"; fails=$((fails+1)); fi
  "${env[@]}" bash "$0" --check >/dev/null 2>&1; rc=$?
  if [ "$rc" -ne 0 ]; then echo "SELF-TEST FAIL: post-sync check red (rc=$rc)"; fails=$((fails+1)); fi
  # control 3: canonical that disagrees with the pin must fail (exit 1)
  printf 'tampered' > "$d/gl/priv/graphlaw.wasm"
  "${env[@]}" bash "$0" --check >/dev/null 2>&1; rc=$?
  if [ "$rc" -ne 1 ]; then echo "SELF-TEST FAIL: pin mismatch not detected (rc=$rc)"; fails=$((fails+1)); fi
  # control 4: missing pin must refuse (exit 2)
  rm "$d/gl/priv/graphlaw.wasm.sha512"
  "${env[@]}" bash "$0" --check >/dev/null 2>&1; rc=$?
  if [ "$rc" -ne 2 ]; then echo "SELF-TEST FAIL: missing pin not refused (rc=$rc)"; fails=$((fails+1)); fi

  rm -f "$d/gl/priv/graphlaw.wasm" "$d/gl/graphlaw_ex/priv/graphlaw/graphlaw.wasm" \
        "$d/gl/js/npm/wasm/graphlaw.wasm" "$d/ash/priv/graphlaw/graphlaw.wasm"
  rmdir "$d/gl/priv" "$d/gl/graphlaw_ex/priv/graphlaw" "$d/gl/graphlaw_ex/priv" "$d/gl/graphlaw_ex" \
        "$d/gl/js/npm/wasm" "$d/gl/js/npm" "$d/gl/js" "$d/gl" \
        "$d/ash/priv/graphlaw" "$d/ash/priv" "$d/ash" "$d" 2>/dev/null
  if [ "$fails" -eq 0 ]; then echo "self-test: all 4 negative controls fired"; return 0; fi
  return 1
}

case "$MODE" in
  self-test) self_test; exit $? ;;
  *) run_sync; exit $? ;;
esac
