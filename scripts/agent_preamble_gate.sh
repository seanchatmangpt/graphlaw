#!/usr/bin/env bash
# agent_preamble_gate.sh - every .claude/agents/*.md must carry the shared fence lines.
# Read-only agents (frontmatter `tools:` has no Write/Edit) are exempt from the
# "edit only the files this agent owns" line only; they still need the other two.
# Usage: agent_preamble_gate.sh [--dir <agents dir>] | --self-test
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIR="$ROOT/.claude/agents"

check_dir() {
  local dir="$1" rc=0 f tools ro
  [ -d "$dir" ] || { echo "REFUSED: agents dir missing: $dir" >&2; return 2; }
  local n=0
  for f in "$dir"/*.md; do
    [ -f "$f" ] || continue
    n=$((n + 1))
    tools="$(grep -m1 '^tools:' "$f" || true)"
    ro=0
    case "$tools" in *Write*|*Edit*) ;; *) ro=1 ;; esac
    grep -qF "the coordinator owns git" "$f" \
      || { echo "FAIL: $f missing fence: coordinator owns git"; rc=1; }
    grep -qF "/Users/sac/graphlaw" "$f" \
      || { echo "FAIL: $f missing fence: repo path /Users/sac/graphlaw"; rc=1; }
    if [ "$ro" -eq 0 ]; then
      grep -qF "Lithography: edit only the files this agent owns" "$f" \
        || { echo "FAIL: $f missing fence: Lithography: edit only the files this agent owns"; rc=1; }
    fi
  done
  [ "$n" -gt 0 ] || { echo "FAIL: no agent files in $dir (vacuous gate)"; return 1; }
  return "$rc"
}

if [ "${1:-}" = "--self-test" ]; then
  T="$(mktemp -d)" || exit 2
  trap 'rm -rf "$T"' EXIT
  cp "$DIR"/*.md "$T"/ || { echo "self-test: copy failed"; exit 2; }
  check_dir "$T" >/dev/null || { echo "SELF-TEST FAIL: pristine copy rejected"; exit 1; }
  victim="$(grep -l '^tools:.*Write' "$T"/*.md | head -n1)"
  [ -n "$victim" ] || { echo "SELF-TEST FAIL: no writer agent to mutate"; exit 1; }
  grep -v "Lithography: edit only the files this agent owns" "$victim" > "$victim.new" && mv "$victim.new" "$victim"
  if check_dir "$T" >/dev/null; then
    echo "VACUOUS GATE: mutated copy ($victim) accepted"; exit 1
  fi
  echo "self-test PASS: pristine accepted, mutated rejected"
  exit 0
fi

[ "${1:-}" = "--dir" ] && [ -n "${2:-}" ] && DIR="$2"
check_dir "$DIR"
rc=$?
[ "$rc" -eq 0 ] && echo "agent preamble gate PASS"
exit "$rc"
