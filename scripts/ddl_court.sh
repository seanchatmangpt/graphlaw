#!/usr/bin/env bash
# DDL projection gate. Foreground, un-piped rc per step, fail-closed.
# Runs every ddl_* court (required set + any extra tests/ddl_*.rs), then a
# graphlaw-wasm typecheck gated behind WASI_SDK_PATH (loud SKIP, never a pass).
set -u

command -v cargo >/dev/null 2>&1 || { echo "cargo not found: refusing to fake-pass"; exit 2; }
command -v git >/dev/null 2>&1 || { echo "git not found: refusing to fake-pass"; exit 2; }
command -v awk >/dev/null 2>&1 || { echo "awk not found: refusing to fake-pass"; exit 2; }
command -v df >/dev/null 2>&1 || { echo "df not found: refusing to fake-pass"; exit 2; }

free_g=$(df -g ~ | awk 'NR==2 {print $4}')
if [ -z "${free_g:-}" ] || [ "$free_g" -lt 20 ]; then
  echo "DISK-REFUSED: ${free_g:-unknown}G free under ~ (need >=20G)"
  exit 2
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 2
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target-ddlcourt}"

REQUIRED=(
  ddl_pddl_court ddl_hddl_court ddl_rddl_court ddl_powl_court
  ddl_storage_court ddl_cross_identity_court ddl_direct_mapping_court
  ddl_closure_pruning_court chicago_ddl_receipt_refusal_court
)

# Required set plus any additional tests/ddl_*.rs found on disk (deduped).
TESTS=("${REQUIRED[@]}")
for f in tests/ddl_*.rs; do
  [ -e "$f" ] || continue
  n="$(basename "$f" .rs)"
  found=0
  for t in "${TESTS[@]}"; do [ "$t" = "$n" ] && found=1; done
  [ "$found" -eq 0 ] && TESTS+=("$n")
done

NAMES=()
CMDS=()
RCS=()

cargo check --tests
rc=$?
echo "GATE check_tests rc=$rc"
NAMES+=("check_tests"); CMDS+=("cargo check --tests"); RCS+=("$rc")

for t in "${TESTS[@]}"; do
  if [ ! -f "tests/$t.rs" ]; then
    echo "MISSING TEST FILE $t"
    echo "GATE $t rc=1"
    NAMES+=("$t"); CMDS+=("cargo test --test $t (MISSING TEST FILE)"); RCS+=("1")
    continue
  fi
  cargo test --test "$t"
  rc=$?
  echo "GATE $t rc=$rc"
  NAMES+=("$t"); CMDS+=("cargo test --test $t"); RCS+=("$rc")
done

# wasm typecheck step: SKIP is loud and typed, recorded as rc=SKIP (not a pass).
skipped=0
if [ -z "${WASI_SDK_PATH:-}" ] || [ ! -d "${WASI_SDK_PATH}" ]; then
  echo "SKIP(wasm_typecheck): WASI_SDK_PATH unset or not a directory (${WASI_SDK_PATH:-unset}); wasm boundary UNVERIFIED"
  NAMES+=("wasm_typecheck"); CMDS+=("cargo build -p graphlaw-wasm (SKIP: WASI_SDK_PATH absent)"); RCS+=("SKIP")
  skipped=1
else
  cargo build -p graphlaw-wasm
  rc=$?
  echo "GATE wasm_typecheck rc=$rc"
  NAMES+=("wasm_typecheck"); CMDS+=("cargo build -p graphlaw-wasm"); RCS+=("$rc")
fi

fail=0
for r in "${RCS[@]}"; do
  [ "$r" = "SKIP" ] && continue
  [ "$r" -ne 0 ] && fail=1
done

{
  echo "=== DDL COURT RECEIPT ==="
  echo "sha=$(git rev-parse HEAD)"
  echo "dirty=$(git status --porcelain | wc -l | tr -d ' ')"
  echo "CARGO_TARGET_DIR=$CARGO_TARGET_DIR"
  for i in "${!NAMES[@]}"; do
    echo "step ${NAMES[$i]} rc=${RCS[$i]} cmd: ${CMDS[$i]}"
  done
  echo "skipped=$skipped"
  echo "exit=$fail"
  echo "=== END RECEIPT ==="
} > "${RECEIPT_OUT:-/dev/stdout}"

exit "$fail"
