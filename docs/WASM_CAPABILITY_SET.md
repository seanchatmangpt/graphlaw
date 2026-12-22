# WASM_CAPABILITY_SET

Which graphlaw `abi` ops the fmam wasm build refuses, and how the four graphlaw.wasm copies are
kept identical. Court: `tests/wasm_copies_identical_court.rs`. Repair tool:
`scripts/sync_wasm_copies.sh`.

## Artifact copies (GAP-043)

Canonical artifact: `priv/graphlaw.wasm`, pinned by `priv/graphlaw.wasm.sha512` (first field
`1bdd60d7caba985b977ddad5def188e13f8b083cd340beb58b414aea57f18dd8be93e049c29e832a4b02d4ee58fa84b6ff0cf059e8ac2b38cdd28c271f947419`; `registry/ARTIFACTS.sha512`
also carries it). Three copies were observed byte-identical at 62,909,469 bytes; the fourth
differed:

| Copy | Observed 2026-12 |
|---|---|
| `priv/graphlaw.wasm` (canonical) | 62,909,469 bytes, matches pin |
| `graphlaw_ex/priv/graphlaw/graphlaw.wasm` | identical |
| `../ash_graphlaw/priv/graphlaw/graphlaw.wasm` | identical |
| `js/npm/wasm/graphlaw.wasm` | +68 bytes, stale (Nov 17) |

`js/npm/scripts/build.mjs` also copies `priv/graphlaw.wasm` into `js/npm/wasm` and regenerates
`js/npm/src/generated/artifact-meta.ts`; `sync_wasm_copies.sh` only keeps the bytes in step and
never builds (builds were not byte-reproducible on 2026-09-30).

The court fails while any copy diverges. `GRAPHLAW_REQUIRE_SIBLINGS=1` makes an absent
`../ash_graphlaw` or `../fmam` a hard failure instead of a loud SKIP.

## Refused ops on the fmam wasm32 build

fmam forwards `0x0101` to `graphlaw::abi::call`. On `target_arch = "wasm32"` only, four ops are
refused before dispatch with `RefusedNotImplemented` (`0xE507`): they hang in the wasm build
(liveness refusal, exact string match). Host builds answer all fourteen ops through the kernel.
Source of truth: `LIVENESS_REFUSED_OPS` and `LogicSubOpOrdinal` in
`fmam/crates/fmam-core/src/bank_01_logic.rs`.

| Ordinal | Op | fmam result on wasm32 |
|---|---|---|
| 0..=9 | capabilities, convert, sniff, parse, canonical, shex, entail, datalog, law, policy | admitted |
| 10 | hooks | `0xE507` |
| 11 | n3 | `0xE507` |
| 12 | shacl | `0xE507` |
| 13 | sparql | `0xE507` |
| above 13 | out of range | `0xE502` (`RefusedBadEnvelope`) |

Machine-readable lines (read by the court; edit only together with the fmam source):

REFUSED_OPS_WASM32: hooks n3 shacl sparql
ORDINALS_10_13: hooks n3 shacl sparql

## Scope and caveats

- This set describes the fmam wasm32 guard, not a statement about which ops `priv/graphlaw.wasm`
  itself can serve; that is UNVERIFIED here (see `tests/wasm_n3_admission.rs` for graphlaw's own
  wasm courts).
- `0xE507` is also `E507_ArenaCeiling` in planlaw. Codes are namespace-private: tag every code
  by kernel (`fmam:0xE507`, `planlaw:0xE507`), never compare raw numbers across kernels.
- The court pins the documented list against the fmam source text, so a change to either side
  turns it red until both agree.

## See Also

`scripts/sync_wasm_copies.sh` · `tests/wasm_copies_identical_court.rs` · `docs/WASM.md`
