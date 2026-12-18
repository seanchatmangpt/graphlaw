#!/usr/bin/env bash
# Preflight: the two preconditions that otherwise surface as misleading failures.
# Authoritative errors remain the harness's typed BLOCKED-* refusals (tests/common/mod.rs).
set -u
free_gib=$(df -Pk "$HOME" | awk 'NR==2{printf "%d", $4/1048576}')
[ "${free_gib:-0}" -ge 20 ] || { echo "PREFLIGHT-REFUSED(disk): ${free_gib} GiB free under ~ (need >= 20)" >&2; exit 1; }
: "${WASI_SDK_PATH:=/Users/sac/wasi-sdks/wasi-sdk-34}"
[ -x "$WASI_SDK_PATH/bin/clang" ] && [ -f "$WASI_SDK_PATH/share/cmake/wasi-sdk-p1.cmake" ] \
  || { echo "PREFLIGHT-REFUSED(wasi-sdk): no wasip1 SDK root at WASI_SDK_PATH=$WASI_SDK_PATH" >&2; exit 1; }
export WASI_SDK_PATH
echo "PREFLIGHT-OK free=${free_gib}GiB WASI_SDK_PATH=$WASI_SDK_PATH"
