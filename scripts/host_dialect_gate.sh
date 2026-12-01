#!/usr/bin/env bash
# Host-dialect ladder gate. Foreground, un-piped rc per step, fail-closed.
set -u

command -v cargo >/dev/null 2>&1 || { echo "cargo not found: refusing to fake-pass"; exit 2; }

free_g=$(df -g ~ | awk 'NR==2 {print $4}')
if [ -z "${free_g:-}" ] || [ "$free_g" -lt 20 ]; then
  echo "DISK-REFUSED: ${free_g:-unknown}G free under ~ (need >=20G)"
  exit 2
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 2
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target-hostgate}"

TESTS=(
  host_dialect_matrix host_sparql_court host_shex_court
  host_n3_shacl_hooks_prompt_court host_shacl_extensions_court
  host_nondataset_dialect_court host_hostile_dialect_inputs_court
  canonical_cross_dialect parser_capability_probe rdf_star_probe_court
  rdf12_direction_court jsonld_remote_context_court shacl_js_refusal_court
  shacl_gfp_budget_court hooks_blank_node_binding_court hooks_guard_court
  hooks_budget_boundaries_court hooks_single_trigger_court w3c_conformance
  w3c_extra_conformance abi_manifest_court registry_artifacts registry_limits
  wire_completeness_court
)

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

fail=0
for r in "${RCS[@]}"; do [ "$r" -ne 0 ] && fail=1; done

{
  echo "=== HOST DIALECT GATE RECEIPT ==="
  echo "sha=$(git rev-parse HEAD)"
  echo "dirty=$(git status --porcelain | wc -l | tr -d ' ')"
  echo "CARGO_TARGET_DIR=$CARGO_TARGET_DIR"
  for i in "${!NAMES[@]}"; do
    echo "step ${NAMES[$i]} rc=${RCS[$i]} cmd: ${CMDS[$i]}"
  done
  echo "exit=$fail"
  echo "=== END RECEIPT ==="
} > "${RECEIPT_OUT:-/dev/stdout}"

exit "$fail"
