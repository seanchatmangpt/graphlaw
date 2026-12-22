#!/usr/bin/env bash
# witness_gate.sh — M02 lane (v26.10.22)
# Law: a factual build/run witness in docs/**/*.md must cite an existing
# receipts/ row or an existing path. Scans 64-hex digests (SHA-512 ABI v2 uses 128-hex) and
# `target-lane*` citations; each must resolve to a receipts/ file containing
# it, or an existing dir/file on disk.
# Skips fenced code blocks (quoted court output) and lines carrying a validly
# formed `witness-gate:allow(reason,YYYY-MM-DD)` (dropped in the awk, before
# any digest/lane grep). Bare allows fail. Excludes generated
# docs/reference-generated/ and the frozen docs/archive/ (historical receipts).
# Non-vacuity: flags docs/WASM.md:44/47/99 (target-lane114 + unregistered
# 9d299ed8…) today; a doc citing a registered digest passes. The self-check
# runs the real scan pipeline over a planted probe file and requires a flag.
# A gate that cannot exit 1 is the failure.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
RECEIPTS="$ROOT/receipts"
[ -d "$RECEIPTS" ] || { echo "WITNESS-GATE REFUSED: no receipts/ dir at $RECEIPTS" >&2; exit 2; }
RECEIPT_DIGESTS=$(grep -rhoE '[0-9a-f]{64}' "$RECEIPTS" 2>/dev/null | sort -u)
if [ "$#" -eq 0 ]; then
  [ -d "$ROOT/docs" ] || { echo "WITNESS-GATE REFUSED [SUBJECT_MISSING]: no docs/ dir at $ROOT/docs" >&2; exit 2; }
  FILES=$(find "$ROOT/docs" -name '*.md' -type f -not -path "*/reference-generated/*" -not -path "$ROOT/docs/archive/*")
else
  FILES="$*"
fi
[ -n "$FILES" ] || { echo "WITNESS-GATE REFUSED [SUBJECT_MISSING]: no markdown files to scan" >&2; exit 2; }

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# scan_files <file>...: prints "WITNESS-GATE FAIL: ..." lines to stdout for
# every violation; prints nothing when clean. Uses $WORK scratch files.
scan_files() {
  local f m rest ln line dig lane b
  : > "$WORK/filtered"
  for f in "$@"; do
    awk -v F="$f" '
      BEGIN { inf = 0; held = "" }
      /^```/ {
        if (!inf) { inf = 1; held = held $0 "\n" }
        else { inf = 0; held = "" }
        next
      }
      {
        if (inf) { held = held F ":" FNR ":" $0 "\n"; next }
        if ($0 ~ /witness-gate:allow/) {
          if ($0 ~ /witness-gate:allow\([^)]*,[ ]*[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]\)/) next
          print "BARE-ALLOW\t" F ":" FNR "\t" $0
        }
        print F ":" FNR ":" $0
      }
      END {
        if (inf) {
          # unmatched fence: the exemption must not silently disable the rest of
          # the file. Warn loudly and check the held lines anyway.
          print "UNBALANCED-FENCE\t" F > "/dev/stderr"
          printf "%s", held
        }
      }
    ' "$f"
  done > "$WORK/filtered"
  grep -E '^BARE-ALLOW' "$WORK/filtered" | while IFS= read -r b; do
    echo "WITNESS-GATE FAIL: bare 'witness-gate:allow' without (reason,YYYY-MM-DD) — $b"
  done
  grep -vE '^BARE-ALLOW' "$WORK/filtered" > "$WORK/body" || true
  grep -E '[0-9a-f]{64}|target-lane[A-Za-z0-9_-]*' "$WORK/body" > "$WORK/hit" || true
  while IFS= read -r m; do
    [ -n "$m" ] || continue
    f=${m%%:*}; rest=${m#*:}; ln=${rest%%:*}; line=${rest#*:}
    for dig in $(printf '%s\n' "$line" | grep -oE '[0-9a-f]{64}'); do
      if ! printf '%s\n' "$RECEIPT_DIGESTS" | grep -qx "$dig"; then
        echo "WITNESS-GATE FAIL: $f:$ln unregistered 64-hex digest $dig"
      fi
    done
    for lane in $(printf '%s\n' "$line" | grep -oE 'target-lane[A-Za-z0-9_-]*' | sort -u); do
      if [ ! -e "$ROOT/$lane" ]; then
        echo "WITNESS-GATE FAIL: $f:$ln cites nonexistent lane dir $lane (build witness must cite receipts/)"
      fi
    done
  done < "$WORK/hit"
}

# Self-check (non-vacuity): run the real pipeline over a planted probe file.
_probe="0000000000000000000000000000000000000000000000000000000000000000"
if printf '%s\n' "$RECEIPT_DIGESTS" | grep -qx "$_probe"; then
  echo "WITNESS-GATE REFUSED: self-check probe digest is registered; gate would be vacuous" >&2
  exit 2
fi
PROBE_FILE="$WORK/probe.md"
{
  printf 'planted unregistered digest %s\n' "$_probe"
  printf 'allowed digest %s witness-gate:allow(self-check,2026-01-01)\n' "1111111111111111111111111111111111111111111111111111111111111111"
} > "$PROBE_FILE"
_probe_out=$(scan_files "$PROBE_FILE" 2>/dev/null)
case "$_probe_out" in
  *"probe.md:1 unregistered 64-hex digest $_probe"*) ;;
  *) echo "WITNESS-GATE REFUSED: self-check: scan pipeline failed to flag planted unregistered digest" >&2; exit 2 ;;
esac
case "$_probe_out" in
  *"1111111111111111"*) echo "WITNESS-GATE REFUSED: self-check: validly-formed allow line was not dropped" >&2; exit 2 ;;
esac

# shellcheck disable=SC2086
OUT=$(scan_files $FILES)
status=0
if [ -n "$OUT" ]; then
  printf '%s\n' "$OUT"
  status=1
fi
if [ "$status" -eq 0 ]; then
  echo "WITNESS-GATE PASS"
fi
exit "$status"
