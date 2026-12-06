# ops-expansion-exclusions

Standing: UNVERIFIED

Register of purrdf 5.1.0 capabilities deliberately NOT exposed as graphlaw ABI ops. Each row is
a design decision from reading source, not a run result. Nothing here has been built or executed
for wasm. A row is reopened only with a receipt that falsifies its reason.

## Exclusions

| Id | Capability | Reason not exposed | Reopen condition |
|---|---|---|---|
| EX-01 | Plumbing crates: hash, zstd, ed25519, iri-internal, xsd, cdt, deflate, stack | Internal building blocks with no standalone law. Graphlaw already surfaces their effects through admission, receipts (`src/attest.rs` for ed25519) and dialect ops. A raw op would duplicate a surface and widen the ABI with no admission semantics. | A court shows a user-visible behaviour reachable only through the raw crate |
| EX-02 | SPARQL SERVICE federation | Needs outbound network. The wasm unit has none, and a host-only op would split the ABI by target. | A network-free, receipted fixture resolver exists |
| EX-03 | Remote LOAD and remote imports (owl:imports, HTTP dereference) | Same network dependency, plus non-replayable inputs break receipt replay. | Inputs are supplied inline by the caller |
| EX-04 | `CheckPolicy::legacy` | Legacy policy relaxes checks that the admission law requires. Over the ABI it would be an unreceipted bypass. The strict policy is the only one reachable. | Never |
| EX-05 | Nested-refinement canonical labelling | Changes canonical labels, so every recorded digest and receipt (`receipts/CHAIN.blake3`, `ASSETS.blake3`) would stop verifying. | A versioned digest scheme with a migration receipt |
| EX-06 | `fixed::FixedHasher` | Hash output is not stable across builds or targets. It must never be persisted or surfaced in any receipt or response. | Never |
| EX-07 | Threads and mmap | The wasm32-wasip1 unit has neither. Explicit `ThreadPoolBuilder` sites (`seminaive.rs`, `ordered.rs`, `factors.rs` in purrdf-datalog) are not reached through an op. Any option that would need them becomes a typed refusal, not `#[cfg(target_arch)]` gating of the SQL surface. | The sites are shown to be test-only, or upstream falls back on pool failure |

## UNVERIFIED

- Whether the three `ThreadPoolBuilder` sites sit in `#[cfg(test)]` code.
- Whether `.build().unwrap()` panics under `panic=abort` on wasm.
- No wasm build or `GRAPHLAW_WASM` court was run for any row above.

## See Also

[LANES](LANES.md) · [purrdf-5-1-0-migration](purrdf-5-1-0-migration.md) ·
[refusals](../../refusals.md)
