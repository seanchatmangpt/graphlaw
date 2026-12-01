#!/usr/bin/env bash
# W04 — WASM artifact size ceiling + header court.
# Subject: the wasm32-wasip1 artifact for the CURRENT wasm/Cargo.toml VERSION.
# Exit codes: 0 pass / 1 breach (header, size, tag-walk error, or
# [FAIL-ENGINE] zero Tag sections = DuckDB engine not linked) / 3 missing-subject
# or bad WASM_AUDIT_SELFTEST value.
# Mirrors frozen-duckdb scripts/doctor/checks/bin_audit.sh discipline:
# measure a /tmp copy, every absence is loud, never substitute another artifact.
#
# Non-vacuity: WASM_AUDIT_FATFIXTURE=<path> points the court at a padded file
# instead of the real subject; a file over the ceiling MUST exit 1.
# WASM_AUDIT_SELFTEST=notags|tags builds a tiny temp module: notags (header
# only) MUST exit 1 [FAIL-ENGINE]; tags (one Tag(13) section) MUST exit 0.
# SELFTEST is refused (exit 3) unless the harness also sets WASM_AUDIT_HARNESS=1.
set -u

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WASM_MANIFEST="$REPO_ROOT/wasm/Cargo.toml"

# --- derive VERSION from wasm/Cargo.toml (single source of truth) ---
VERSION="$(sed -n 's/^version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' "$WASM_MANIFEST" | head -n1)"
if [[ -z "$VERSION" ]]; then
    echo "[FAIL] cannot derive version from $WASM_MANIFEST" >&2
    exit 3
fi

TMP_COPY=""
SELFTEST_FILE=""
cleanup() { rm -f "${TMP_COPY:-}" "${SELFTEST_FILE:-}"; }
trap cleanup EXIT

if [[ -n "${WASM_AUDIT_SELFTEST:-}" ]]; then
    # An ambient WASM_AUDIT_SELFTEST would swap the real subject for a fixture
    # and could exit 0 on it; only the harness (WASM_AUDIT_HARNESS=1) may select it.
    if [[ "${WASM_AUDIT_HARNESS:-}" != "1" ]]; then
        echo "[FAIL] WASM_AUDIT_SELFTEST set without WASM_AUDIT_HARNESS=1 — refusing to substitute the real subject" >&2
        exit 3
    fi
    SELFTEST_FILE="$(mktemp -t wasm_audit_selftest.XXXXXX)"
    case "$WASM_AUDIT_SELFTEST" in
        notags) printf '\x00asm\x01\x00\x00\x00' > "$SELFTEST_FILE" ;;
        tags)   printf '\x00asm\x01\x00\x00\x00\x0d\x01\x00' > "$SELFTEST_FILE" ;;
        *)
            echo "[FAIL] WASM_AUDIT_SELFTEST must be notags|tags (got '${WASM_AUDIT_SELFTEST}')" >&2
            exit 3
            ;;
    esac
    SUBJECT="$SELFTEST_FILE"
    echo "== wasm_audit: SELFTEST mode (${WASM_AUDIT_SELFTEST}; expect exit $([[ "$WASM_AUDIT_SELFTEST" == notags ]] && echo 1 || echo 0)) =="
elif [[ -n "${WASM_AUDIT_FATFIXTURE:-}" ]]; then
    SUBJECT="$WASM_AUDIT_FATFIXTURE"
    echo "== wasm_audit: FATFIXTURE mode (non-vacuity probe) =="
else
    # Subject resolution ladder (wasip1 layout varies by cargo profile era):
    # 1. GRAPHLAW_WASM override (explicit, wins)
    # 2. target/wasm32-wasip1/wasm/graphlaw_wasm.wasm   (legacy final-artifact dir)
    # 3. target/wasm32-wasip1/release/graphlaw_wasm.wasm (current release-dir layout)
    if [[ -n "${GRAPHLAW_WASM:-}" ]]; then
        SUBJECT="$GRAPHLAW_WASM"
    else
        SUBJECT=""
        for candidate in \
            "$REPO_ROOT/target/wasm32-wasip1/wasm/graphlaw_wasm.wasm" \
            "$REPO_ROOT/target/wasm32-wasip1/release/graphlaw_wasm.wasm"
        do
            if [[ -f "$candidate" ]]; then
                SUBJECT="$candidate"
                break
            fi
        done
        if [[ -z "$SUBJECT" ]]; then
            # keep the legacy path for the MISSING message; absence check below exits 3
            SUBJECT="$REPO_ROOT/target/wasm32-wasip1/wasm/graphlaw_wasm.wasm"
        fi
    fi
    echo "== wasm_audit: subject = wasm v${VERSION} artifact =="
fi

# --- 128 MB size-policy ceiling, re-anchored 2026-10-29 (GL28-13) from the
# 64 MiB sandbox wall. Ceiling MATCHES POLICY, not a slimming claim.
# Historical note: pre-DuckDB-pin artifacts were the 7.1 MB engine-free
# class; the DuckDB-linked artifact is the M4 witness class (~45 MB). A
# tag-count-0 artifact at that size class means the engine did not link. ---
MAX_BYTES=134217728

if [[ ! -f "$SUBJECT" ]]; then
    echo "[MISSING] wasm artifact not found: $SUBJECT" >&2
    echo "[MISSING] build with: cargo build -p graphlaw-wasm --target wasm32-wasip1 --release" >&2
    exit 3
fi

echo "subject: $SUBJECT"
real_size="$(stat -f%z "$SUBJECT")"
echo "real size: ${real_size} bytes"

# --- (1) header magic: \0asm (canonical W04 court) ---
header="$(xxd -p -l4 "$SUBJECT")"
echo "header: ${header}"
if [[ "$header" != "0061736d" ]]; then
    echo "[FAIL] header magic ${header} is not 0061736d (\\0asm) — not a wasm module" >&2
    exit 1
fi
echo "[PASS] wasm header magic \\0asm present"

# --- (2) size ceiling on a stripped /tmp copy ---
TMP_COPY="$(mktemp -t wasm_audit.XXXXXX)"
cp "$SUBJECT" "$TMP_COPY"
if ! strip "$TMP_COPY" 2>/dev/null; then
    echo "[WARN] strip failed on tmp copy (wasm objects often unstrippable); measuring unstripped" >&2
    cp "$SUBJECT" "$TMP_COPY"
fi
measured_size="$(stat -f%z "$TMP_COPY")"
echo "measured size: ${measured_size} bytes (ceiling ${MAX_BYTES} = 128 MB)"
if (( measured_size > MAX_BYTES )); then
    echo "[FAIL] wasm size ${measured_size} exceeds ceiling ${MAX_BYTES} (128 MB)" >&2
    echo "== wasm_audit: BREACH =="
    exit 1
fi
echo "[PASS] wasm size within ceiling"

# --- (3) Tag-section count (section id 13). The DuckDB-linked artifact MUST
# carry Tag sections (wasm exception handling emitted by the linked engine);
# count 0 means the engine did not link. Fail-closed: a zero count prints
# [FAIL-ENGINE] and exits 1 (as does a malformed section walk, ERR); the
# ceiling gate (2) also exits 1 on breach — no gate in this script stays exit 0.
tag_count="$(python3 - "$SUBJECT" <<'PYEOF'
import sys
b = open(sys.argv[1], 'rb').read()
if b[:4] != b'\x00asm':
    print('ERR'); sys.exit(0)
i, tags = 8, 0
n = len(b)
try:
    while i < n:
        sid = b[i]; i += 1
        size, shift = 0, 0
        while True:
            x = b[i]; i += 1
            size |= (x & 0x7f) << shift
            shift += 7
            if not (x & 0x80):
                break
        i += size
        if i > n:
            print('ERR'); sys.exit(0)
        if sid == 13:
            tags += 1
    print(tags)
except IndexError:
    print('ERR')
PYEOF
)"
if [[ "$tag_count" == "ERR" ]]; then
    echo "[FAIL] tag sections: section walk failed (malformed section framing)" >&2
    exit 1
elif (( tag_count == 0 )); then
    echo "[FAIL-ENGINE] 0 Tag(13) sections — the DuckDB engine did NOT link \
into this artifact (engine-linked modules emit exception tag sections)" >&2
    exit 1
else
    echo "[INFO] tag sections: ${tag_count} Tag(13) section(s) — engine link present"
fi

echo "== wasm_audit: PASS =="
exit 0
