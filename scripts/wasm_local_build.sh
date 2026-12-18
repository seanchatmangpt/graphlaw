#!/usr/bin/env bash
# Local graphlaw-wasm build mirroring .github/workflows/ci.yml (native job):
# compile the wrap shim, then build the wasm32-wasip1 module with the EH feature.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

command -v cargo >/dev/null 2>&1 || { echo "REFUSED: cargo not found" >&2; exit 2; }
command -v df >/dev/null 2>&1 || { echo "REFUSED: df not found" >&2; exit 2; }
command -v shasum >/dev/null 2>&1 || command -v sha256sum >/dev/null 2>&1 \
  || { echo "REFUSED: shasum/sha256sum not found" >&2; exit 2; }

# DISK: >= 20 GiB free on $HOME volume.
avail_kb="$(df -Pk "$HOME" | awk 'NR==2{print $4}')"
if [ "${avail_kb:-0}" -lt $((20 * 1024 * 1024)) ]; then
  echo "DISK-REFUSED: under 20G free on ~ ($(df -h "$HOME" | awk 'NR==2{print $4}'))" >&2
  exit 2
fi

SDK="${WASI_SDK_PATH:-/Users/sac/wasi-sdks/wasi-sdk-34}"
CLANG="$HOME/.frozen-duckdb/cache/v2.0.0-dev-wasm32-wasip1/bin/clang"
[ -x "$CLANG" ] || CLANG="$SDK/bin/clang"
[ -x "$CLANG" ] || { echo "REFUSED: no wasm clang (frozen-duckdb cache or $SDK/bin/clang)" >&2; exit 2; }
[ -d "$SDK" ] || { echo "REFUSED: WASI_SDK_PATH $SDK missing" >&2; exit 2; }

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target-wasm}"
mkdir -p "$CARGO_TARGET_DIR"

SHIM_C=tests/fixtures/wasm-shim/glaw_wrap_shim.c
SHIM_O="$(cd "$CARGO_TARGET_DIR" && pwd)/glaw_wrap_shim.o"
[ -f "$SHIM_C" ] || { echo "REFUSED: $SHIM_C missing" >&2; exit 2; }
"$CLANG" --target=wasm32-wasip1 -c "$SHIM_C" -o "$SHIM_O"

export WASI_SDK_PATH="$SDK"
export CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS="-C target-feature=+exception-handling -C link-arg=$SHIM_O -C link-arg=--wrap=open -C link-arg=--wrap=openat -C link-arg=--wrap=fcntl"
export BINDGEN_EXTRA_CLANG_ARGS="--target=wasm32-wasip1 --sysroot=$SDK/share/wasi-sysroot"

rc=0
cargo build --locked -p graphlaw-wasm --target wasm32-wasip1 --profile wasm || rc=$?

ART="$CARGO_TARGET_DIR/wasm32-wasip1/wasm/graphlaw_wasm.wasm"
if [ "$rc" -eq 0 ] && [ -f "$ART" ]; then
  if command -v sha256sum >/dev/null 2>&1; then sum256="$(sha256sum "$ART" | awk '{print $1}')"
  else sum256="$(shasum -a 256 "$ART" | awk '{print $1}')"; fi
  if command -v sha512sum >/dev/null 2>&1; then sum512="$(sha512sum "$ART" | awk '{print $1}')"
  else sum512="$(shasum -a 512 "$ART" | awk '{print $1}')"; fi
  if command -v b3sum >/dev/null 2>&1; then sum_b3="$(b3sum "$ART" | awk '{print $1}')"
  else sum_b3="MISSING"; fi
  echo "artifact: $ROOT/$ART"
  echo "sha256:   $sum256"
  echo "sha512:   $sum512"
  echo "b3sum:    $sum_b3"
  echo "size:     $(wc -c < "$ART" | tr -d ' ') bytes"
fi
exit "$rc"
