# runner-exit-codes

As of 2026-11-09: table re-diffed against `RunError::code`/`diagnostic` in
`src/bin/graphlaw_run_eh.rs` (codes 0, 2, 84, 86, 90-99; all match).

Typed exit codes for the graphlaw stdio runner. Source of truth:
`src/bin/graphlaw_run_eh.rs` (`RunError::code`). Diagnostics are one line on
stderr; malformed input never panics the runner — every failure is typed.
Exit codes are stable; courts depend on them.

The legacy `graphlaw-run` wasmi host was retired 2026-10-24
(`docs/adr/ADR-wasmi-retirement.md`); `graphlaw-run-eh` is the sole
packet-4 stdio runner and every exit code below is stub-compatible with the
retired host's contract.

## graphlaw-run-eh (wasmtime 48 host, `src/bin/graphlaw_run_eh.rs`)

The packet-4 stdio host for the pinned artifact: wasmtime 48 with the W3C
exception-handler proposal (`wasm_exceptions(true)`). Compiled under
`--features runner-eh` (`required-features` on the `[[bin]]`). EH artifacts
are its native input (no Tag-section preflight needed). The host hardens the
boundary: the WASI environment is sterile (explicitly empty — nothing from
the host env reaches the guest), the frame prefix is bounded by
`graphlaw::abi::MAX_REQUEST_BYTES` and refused pre-allocation (92), and
every guest execution runs under a fuel budget of `100_000_000_000` units (reset
per request) with epoch interruption driven by a host watchdog that increments
the engine epoch every 50 ms; a spent budget is a typed refusal (98), never a
raw trap or hang, and a guest stalling past the armed epoch deadline traps
`Interrupt` and exits typed 99 (`--epoch-ticks` arms the deadline; the default
1e9 ticks ≈ 1.6 years is the disarmed production posture).

| Code | Name / condition | stderr shape | Recovery |
|---|---|---|---|
| 0 | Clean EOF at frame boundary | silent | Normal completion. |
| 2 | Usage / artifact I/O fault | `<message>` | Fix argv or the artifact path. |
| 84 | Digest mismatch (CLI digest-pin flag; checks digest equality; ABI v2 pins use full 128-hex lowercase `SHA-512`) | `ARTIFACT DIGEST MISMATCH` | Re-pin or rebuild. |
| 86 | Guest trap (`--crash`, or > 64 MiB) | `guest trap` | Court fixture; shrink payload. |
| 90 | EOF mid-frame | `EOF mid-frame` | Fix the driver. |
| 91 | Stdin read error | `stdin read error: <io>` | Fix driver/pipe. |
| 92 | Frame length prefix exceeds MAX_REQUEST_BYTES | `frame length <len> exceeds cap <cap>` | Driver: chunk or shrink the frame. |
| 93 | Malformed envelope (bad base64) | `malformed envelope` | Fix the payload. |
| 94 | Non-JSON ABI response | `non-JSON response: <e>` | Rebuild the artifact. |
| 95 | Invalid wasm (or engine config) | `invalid wasm artifact: <e>` | Rebuild or repoint. |
| 96 | Instantiate/link/export failure | `wasm instantiation failed: <e>` | Rebuild vs ABI. |
| 97 | Guest ABI / memory fault | `guest ABI fault` + frames | Read backtrace; rebuild. |
| 98 | Guest fuel budget spent (`FUEL_PER_REQUEST` = 100_000_000_000) | `guest exhausted fuel budget 100000000000` | Driver: shrink the request or raise the budget. |
| 99 | Guest epoch deadline expired (watchdog stall past `--epoch-ticks`; default disarmed) | `guest epoch deadline expired after <ticks> ticks (wall-clock strangle)` | Driver: arm more ticks, or the guest is genuinely stalled — respawn. |

Exact diagnostic strings (each prefixed `graphlaw-run-eh: `):

```text
ARTIFACT DIGEST MISMATCH for <path>: expected <hex>, got <hex>
guest trap (crash mode or memory wall)
EOF mid-frame
frame length <len> exceeds cap <cap>
stdin read error: <io error>
malformed envelope (bad base64 payload)
module returned non-JSON response: <serde error>
invalid wasm artifact: <engine error>
wasm instantiation failed: <error>
guest ABI fault: <detail>
guest exhausted fuel budget 100000000000
guest epoch deadline expired after <ticks> ticks (wall-clock strangle)
```

Diagnostics on 97: the anyhow chain is rendered with `{:#}` (root cause, e.g.
"uninitialized element 0", reaches stderr), and the engine prints one
`graphlaw-run-eh: guest frame #N in <op>: <fn name>` line per backtrace frame
(`WasmBacktraceDetails::Enable` at config).

`--hang` behaves identically: reads one frame then never replies and never
exits (the court's fail-closed timeout fixture); there is no exit code — the
driver must enforce the timeout.

## Import policy (exit 96)

Only `wasi_snapshot_preview1` imports are accepted. A module importing
anything else fails instantiation with `unexpected host import <m>::<n>`.
Missing or mistyped `gl_alloc` / `gl_free` / `gl_call` / `memory` exports and
an `_initialize` trap are also 96.

## `--wasm` / `GRAPHLAW_WASM` resolution ladder

Resolution order in `graphlaw_run_eh.rs` (`args` parse and `wasm_path` fallback chain, ~lines 220-250):

1. `--wasm <path>` — highest precedence; missing value is exit 2.
2. `GRAPHLAW_WASM` env var, when `--wasm` is absent.
3. Working-tree build default:
   `target/wasm32-wasip1/wasm/graphlaw_wasm.wasm`

An unreadable default artifact is exit 2, not a fallback.

## Artifact digest gate (84)

The runner computes a lowercase hex `SHA-512` digest over the loaded bytes
(`graphlaw::canon::sha512_hex32` in `src/bin/graphlaw_run_eh.rs`) and compares
against the supplied digest-pin CLI flag value (the legacy compatibility flag
in `src/bin/graphlaw_run_eh.rs`; missing flag value is exit 2). Comparison
happens after the file read but before engine parse and before any packet-4
frame is processed, so a mismatched artifact is never instantiated or served.
Mismatch prints path, expected, and got digests and exits 84. To obtain an
ABI v2 digest pin: `shasum -a 512 target/.../graphlaw_wasm.wasm` or the pinned
row in `registry/ARTIFACTS.sha512`.

> **Note (ABI v2):** Exit `84` checks digest equality against the supplied pin.
> ABI v2 pins use full 128-hex lowercase `SHA-512` (`shasum -a 512`).

## Courts

- `tests/graphlaw_run_eh_court.rs` — black-box court over the real binary:
  7 `#[test]` fns (witnessed 7/0 on 2026-10-24; not re-run this pass) covering 0, 84, 90, 95, 96 (non-WASI
  import and missing-ABI-exports legs), and 97 (pending artifact-pin
  capabilities frame, loud pending-skip until the pin lands).
- `tests/wasm_enclosure_court.rs` — the hard-enclosure court: per-op fuel
  calibration from the registry controls, typed `guest_fuel`/`guest_epoch`
  envelopes, the epoch-stall leg, the 9000-frame leaking campaign, the
  63/64 + 31/33 stack probes, and the runner's exit-99 watchdog leg.
- `tests/wasm_frame_bound_court.rs` — frame-bound court over the same binary
  (4 `#[test]` fns as of 2026-11-09: the EH legs; the wasmi legs were retired with the host).
- `docs/how-to/run-the-wasm-module.md` — operator how-to for driving the
  runner.

## See Also

- `docs/how-to/run-the-wasm-module.md`
- `tests/graphlaw_run_eh_court.rs`
- `docs/refusals.md` (typed refusal register)
