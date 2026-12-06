#!/usr/bin/env bash
# Reproduce the external validators the ddl courts require: pyRDDLGym (RDDL), pm4py (POWL).
# Scope: ddl_rddl_court and ddl_powl_court ONLY. ddl_hddl/pddl courts need a ~/ferroplan checkout
# (examples/parse.rs); ddl_ggen_pack_court needs the ggen binary. This script does not unblock those.
# The courts FAIL (not skip) when this venv is missing unless GRAPHLAW_ALLOW_BLOCKED=1.
set -euo pipefail
command -v uv >/dev/null 2>&1 || { echo "REFUSED: uv not found (refusing to fake-pass)" >&2; exit 2; }
V="${GRAPHLAW_VALIDATOR_VENV:-$HOME/.cache/graphlaw-validators/venv}"
mkdir -p "$(dirname "$V")"
# Prefer 3.12; fall back to any interpreter uv can find if 3.12 is unavailable.
[ -x "$V/bin/python" ] || uv venv -q --python 3.12 "$V" || uv venv -q "$V"
uv pip install -q --python "$V/bin/python" pyRDDLGym pm4py
"$V/bin/python" -c "import pyRDDLGym, pm4py; print('validators ok:', '$V/bin/python')"
