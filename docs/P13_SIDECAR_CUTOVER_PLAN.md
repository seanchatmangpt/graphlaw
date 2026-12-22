# P13 Sidecar Cutover Plan

## Scope and Status

This document specifies the cutover plan for the six sidecar cutover tuples bridging operational runtimes to `graphlaw` under ABI v2 (`*_sha512`).

- **Standing Labels:** `ga_eligible = false`, `crypto_mode = "SHA-512-CHAIN-PHASE0"`, `extraction_mode = "PHASE1_SPEC_ONLY_NO_AUTO_EXTRACT"`.
- **Digest Standard:** All content-addressed identifiers and integrity bindings use full 64-byte (128 lowercase hexadecimal character) `sha512:` digests. Legacy or truncated digest prefixes are rejected fail-closed with `0xE820`.
- **Protected State:** `ops/BLOCKED.md` remains read-only and untouched during this cutover phase.

## Sidecar Cutover Tuples

Each tuple defines the authoritative boundary, pre-cutover verification, cutover action, and rollback condition.

| # | Tuple | Role | Cutover Target | Refusal / Guard |
|---|-------|------|----------------|-----------------|
| 1 | `CHAIN` | Integrity chain verification | Full `sha512:` 128-hex chain links under `SHA-512-CHAIN-PHASE0` | `0xE820` on prefix or length mismatch |
| 2 | `ASSETS` | Static & packaged asset manifest | Manifest entries keyed and verified by `sha512:` digests | `0xE820` on digest mismatch or missing entry |
| 3 | `id` | Canonical record & artifact identity | Deterministic `sha512:`-derived identity fields (ABI v2 `*_sha512`) | `0xE820` on legacy prefix or truncated ID |
| 4 | `graphlaw.wasm` | Sandboxed WASM verifier artifact | Rebuilt WASM binary pinned by `sha512:` digest in manifest | `0xE820` on hash drift; fail-closed load |
| 5 | `strata_gate_differential` | Differential gate across strata | Parity check comparing native and sidecar outputs on identical fixtures | Non-zero exit on any divergence |
| 6 | `refusal_crosswalk` | Refusal code mapping table | Aligned crosswalk to authoritative `~/sjira/rules/graphlaw/refusal_registry.toml` | Fail-closed on unmapped or drifted code |

## Cutover Sequence

1. **Pre-Cutover Freeze:** Record repository `HEAD`, working tree status, and current manifest digests. Confirm `ops/BLOCKED.md` is unmodified.
2. **Tuple Alignment (`CHAIN`, `ASSETS`, `id`):** Verify all serialized fields emit full 128-hex lowercase `sha512:` digests and reject legacy or truncated prefixes in red-witness tests.
3. **WASM Artifact Pinning (`graphlaw.wasm`):** Build and pin the `graphlaw.wasm` artifact by its `shasum -a 512` digest. Confirm sidecar loaders reject any unpinned or modified binary.
4. **Differential Gate (`strata_gate_differential`):** Execute the differential suite against paired positive and negative (red-witness) inputs inside a hermetic `env -i` environment. All outputs must match identically with zero unmapped divergences.
5. **Crosswalk Verification (`refusal_crosswalk`):** Validate every refusal code emitted by the sidecar against `refusal_registry.toml` in `~/sjira` (preserving slot `0xE501` and all guard codes).
6. **Sealing:** Emit a TOML cutover receipt using `[receipt_meta]` with `shasum -a 512` bindings. Keep `ga_eligible = false` until external production evidence requirements are satisfied.

## Rollback Policy

If any tuple fails its positive or red-witness check, abort the cutover and restore only the affected paths via targeted `git restore -- <path>`. Do not force-push, rebase, or modify `ops/BLOCKED.md`.
