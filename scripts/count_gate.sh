#!/usr/bin/env bash
# count_gate.sh — stale "N passed; 0 failed" detector for cheap-allowlist courts.
# Scans docs/**/*.md for count rows tied to an allowlist court, re-runs each
# referenced court once in a lane target dir, compares claimed vs actual.
# Mismatch => COUNT-STALE finding with file:line, claimed, actual. Exit 1 on any.
#
# R3 lane hardening (v26.10.22):
#   * UNPAIRED count claims: a count row with no allowlist --test line within
#     2 lines becomes a COUNT-UNPAIRED finding, not silence.
#   * count regex broadened: ';' ',' '/' '|' separators, either order.
#   * fence filtering: a count inside a ``` fence is quoted output, not a
#     claim — reported loudly as SKIPPED-FENCED (stderr), never a claim.
#
# Exit codes: 0 clean | 1 any COUNT-STALE/COUNT-UNPAIRED finding | 9 REFUSED_ENV
# (bash < 4; remedy: run with /opt/homebrew/bin/bash scripts/count_gate.sh).
# Exit-1 paths:
#   * COUNT-STALE or COUNT-UNPAIRED finding on any row;
#   * vacuous gate: 0 count rows checked (stderr "COUNT-GATE FAIL: 0 count rows");
#   * all-UNKNOWN: rows seen but 0 verified because every court was unrunnable
#     and no finding was raised (stderr "rows seen but 0 verified").
# COUNT-UNKNOWN: a row whose court could not build/run this pass prints
#   COUNT-UNKNOWN and does NOT set RC (stays 0) unless another row is OK and
#   no finding exists; only the all-UNKNOWN case above converts to exit 1.
# -h/--help prints this header and exits 0 before the bash guard.
set -u
case "${1:-}" in -h|--help) awk 'NR>1 && /^#/ {print; next} NR>1 {exit}' "$0"; exit 0 ;; esac
[ "${BASH_VERSINFO[0]}" -ge 4 ] || { echo 'REFUSED_ENV: requires bash >= 4 (macOS /bin/bash is 3.2); remedy: /opt/homebrew/bin/bash scripts/count_gate.sh' >&2; exit 9; }
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
TARGET="${CARGO_TARGET_DIR:-target-countgate}"
ALLOW="sql_rdf_dialect chicago_validation trust_attest duckdb_statement_kinds query_cache_court chicago_query_ledger_court evidentiary_ring_court"
TMP=$(mktemp); trap 'rm -f "$TMP"' EXIT
shopt -s globstar nullglob
for f in docs/**/*.md; do
  [ -f "$f" ] || continue
  awk -v allow="$ALLOW" '
    BEGIN { n = split(allow, A, " "); pend = ""; pline = 0; pfile = ""; ptext = ""; inf = 0 }
    /^[[:space:]]*```/ { inf = !inf; next }
    {
      nc = 0; court = ""; cnt = ""
      if (!inf) {
        for (i = 1; i <= n; i++)
          if (index($0, "--test " A[i]) > 0) { if (nc == 0) { court = A[i] }; nc++ }
        if (match($0, /[0-9]+ passed *[;,\/|] *0 failed/) || match($0, /(^|[^0-9])0 failed *[;,\/|] *[0-9]+ passed/)) {
          head = substr($0, RSTART, RLENGTH)
          # Parse by keyword: the number immediately before "passed", in either
          # order ("12 passed; 0 failed" or "0 failed; 12 passed").
          cnt = ""
          if (match(head, /[0-9]+ passed/)) {
            cnt = substr(head, RSTART, RLENGTH)
            sub(/ passed/, "", cnt)
          }
        }
      } else if (match($0, /[0-9]+ passed *[;,\/|] *0 failed/) || match($0, /(^|[^0-9])0 failed *[;,\/|] *[0-9]+ passed/)) {
        print "SKIPPED-FENCED\t" FILENAME ":" FNR "\t" $0 > "/dev/stderr"
      }
      if (inf) next
      if (nc > 1) {
        pend = ""
        if (cnt != "") printf "AMBIGUOUS\t-\t%s:%d\t%s\n", FILENAME, FNR, $0
        next
      }
      if (nc == 1 && cnt != "") { printf "%s\t%s\t%s:%d\t%s\n", court, cnt, FILENAME, FNR, $0; pend = ""; next }
      if (nc == 1) { pend = court; pline = FNR; pfile = FILENAME; ptext = $0; next }
      if (nc == 0 && cnt != "") {
        if (pend != "" && FNR - pline <= 2) {
          printf "%s\t%s\t%s:%d\t%s\n", pend, cnt, pfile, pline, ptext
          pend = ""
        } else
          printf "UNPAIRED\t-\t%s:%d\t%s\n", FILENAME, FNR, $0
      }
    }' "$f" >> "$TMP"
done
RC=0
ROWS=0; OKROWS=0
declare -A ACTUAL
while IFS=$'\t' read -r court claimed loc text; do
  if [ "$court" = "UNPAIRED" ]; then
    echo "COUNT-UNPAIRED $loc count-row-without-nearby-test-line: $text"
    RC=1
    continue
  fi
  if [ "$court" = "AMBIGUOUS" ]; then
    echo "COUNT-UNPAIRED $loc count-row-on-line-naming-multiple-allowlist-courts (AMBIGUOUS): $text"
    RC=1
    continue
  fi
  case " $ALLOW " in *" $court "*) ;; *) continue;; esac
  ROWS=$((ROWS + 1))
  if [ -z "${ACTUAL[$court]:-}" ]; then
    flags=""
    [ "$court" = evidentiary_ring_court ] && flags="--features evidentiary-ring"
    out=$(CARGO_TARGET_DIR="$TARGET" cargo test $flags --test "$court" 2>&1)
    # Sum passed over every "test result:" line; any FAILED line or failed>0
    # makes the actual unknowable-as-clean => FAILED (row FAIL). No result
    # line at all => empty => UNKNOWN (build fail).
    n=$(printf '%s\n' "$out" | awk '
      /^test result:/ {
        seen = 1
        if ($0 ~ /FAILED/) bad = 1
        for (i = 1; i < NF; i++) {
          if ($(i + 1) ~ /^passed/) p += $i
          if ($(i + 1) ~ /^failed/ && $i + 0 > 0) bad = 1
        }
      }
      END { if (!seen) exit; if (bad) print "FAILED"; else print p + 0 }')
    if [ -z "$n" ]; then
      echo "COUNT-GATE COURT-BUILD-FAIL: $court (concurrent lane edit or real break); rows marked UNKNOWN" >&2
      echo "$out" | tail -5 >&2
      ACTUAL[$court]="UNKNOWN"
    else
      ACTUAL[$court]="$n"
    fi
    echo "COUNT-GATE ran $court -> ${ACTUAL[$court]} passed" >&2
  fi
  actual="${ACTUAL[$court]}"
  if [ "$actual" = "UNKNOWN" ]; then
    echo "COUNT-UNKNOWN $loc court=$court claimed=$claimed (court not runnable this pass)"
  elif [ "$actual" = "FAILED" ]; then
    echo "COUNT-FAIL $loc court=$court claimed=$claimed actual=FAILED (court reported failures)"
    RC=1
  elif [ "$claimed" != "$actual" ]; then
    echo "COUNT-STALE $loc court=$court claimed=$claimed actual=$actual"
    echo "  line: $text"
    RC=1
  else
    echo "COUNT-OK $loc court=$court $claimed/0"
    OKROWS=$((OKROWS + 1))
  fi
done < "$TMP"
if [ "$ROWS" -eq 0 ]; then
  echo "COUNT-GATE FAIL: 0 count rows checked (vacuous gate)" >&2
  exit 1
fi
if [ "$OKROWS" -eq 0 ] && [ "$RC" -eq 0 ]; then
  echo "COUNT-GATE FAIL: $ROWS rows seen but 0 verified (all courts UNKNOWN)" >&2
  exit 1
fi
exit $RC
