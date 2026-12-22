# API stability

GraphLaw's workspace version is 26.12.18 (`Cargo.toml`); the capability-registry
schema `graphlaw.capability-registry/1` and `ABI_VERSION = 1` were frozen at v26.9.29 and
remain additive-only. This page states what downstream crates and JSON-ABI hosts may
rely on, how deprecations work, and how the minimum supported Rust version moves.

## What is stable

- **Public types and functions** in `graphlaw::{abi_manifest, attest, datalog, dialect,
  duckdb_eval, duckdb_op, egress, entailment, evidence_ring, events, hooks, law, n3, pccf, plan,
  policy, proof_lease, qualification, query_cache, query_ledger, receipt, receipt_chain,
  receipt_store, rdf, rules, registry, shacl, shacl_guard, shex, smon, sparql, sql_ast,
  sql_statement_kinds, tier}` and, with `--features abi`, `graphlaw::abi` (module list from
  `src/lib.rs:76-254`; `abi`, `abi_manifest`, `qualification`, `registry` need feature `abi`,
  `smon` needs `pack-tools`, `evidence_ring` needs `evidentiary-ring` and a non-wasm target;
  `pccf` is a wire-frame leaf: `parse_pccf` length fence only, no admit entry point). Crate-root items:
  `LawState`, `ReceiptRecord`, `ReceiptValidator`.
  Lease policy API (`abi::LeasePolicy`, `abi::set_lease_policy`, `abi::lease_policy`,
  `src/abi.rs:48`) is part of the `abi` surface. Removing or changing the signature
  of any of them requires a semver-major release (`26.x` calendar versions: a change of the
  first component or an explicit CHANGELOG "Breaking" entry).
- **Growable enums are `#[non_exhaustive]`**: `Step`, `Dialect`, `Engine`, `RefusalKind`,
  `PolicyRefusalKind`, `LeaseReason`, `ReceiptReason`, `Ceiling`, `N3Error`, `LawError`,
  `StoreError`, `AttestError`, `TripleError`. Adding a variant is a minor change; downstream
  `match` expressions must carry a wildcard arm. `tests/chicago_authority_stability_court.rs` is a downstream-crate
  falsifier for this, and each enum's rustdoc has a doctest showing the `_ =>` arm.
- **Structs callers construct with literals stay constructible** (`Lease`, `Plan`, `Action`,
  `Problem`, `Entry`, `Outcome`): adding a field to them is a breaking change and is called out
  in the CHANGELOG. Prefer `Plan::builder()`, `Action::builder()` and `Triple` so callers never
  hand-write N-Triples.
- **ABI JSON codes**: the `details.code` values listed in `docs/refusals.md` (for example
  `PlanRefused`, `ReceiptRequired`, `LeaseRefused`) and the stable `as_str()` names of
  `LeaseReason` and `ReceiptReason` never change meaning. New codes may be added; hosts must treat
  an unknown code as a refusal.
- **Removed: `graphlaw::abi_bin`** (experimental echo-only framing) is archived under
  `docs/archive/abi-bin-v2/`; it is not part of the crate.
- **Hidden op**: ABI op `duckdb` (op 15) dispatches on every target but is absent from the
  registry's 39 ops and from `surface_sha512`; the 39-op table (14 original + 25 purrdf 5.1.0
  expansion ops) is the stable surface.
- **Re-exports**: `graphlaw::purrdf` and `graphlaw::purrdf_columnar` are whole-crate escape
  hatches (`src/lib.rs:112-115`); `graphlaw::duckdb_eval` (with `frozen_duckdb`) likewise.
  Their API is that of the pinned upstream (`purrdf` 5.1.0 from crates.io in `Cargo.toml:51`,
  `frozen-duckdb 2.0.2`). The `n3` module is backed by the n3 engine vendored in
  `src/n3_engine` (purrdf 5.x no longer ships `purrdf::n3`), and receipt canonicalization goes
  through the shim in `src/canon.rs`.
  The modules `rdf`, `sparql`, `shacl`, `shex`, `datalog`, `entailment`, `events` and `n3`
  re-export explicit item lists from purrdf (`src/lib.rs:115-166`); the lists are the surface,
  nothing outside them is promised, and `rdf` is documented unstable.

## Deprecation policy

1. A deprecated item gets `#[deprecated(since = "…", note = "use X")]` and a CHANGELOG line under
   "Deprecated".
2. It keeps working for at least one full minor release before removal.
3. Removal is listed under "Removed" with the replacement.

## MSRV policy

`rust-version` in `Cargo.toml` is 1.98. It is raised only in a minor release, and every raise gets
a CHANGELOG line ("MSRV: 1.98 -> 1.9x"). CI builds on the pinned toolchain in
`rust-toolchain.toml`.

## ABI_VERSION contract

`graphlaw::abi::ABI_VERSION` (currently `1`) is reported in every `capabilities` response as
`abi` and `abi_version`.

- It is bumped on any incompatible request or response change (removed or retyped field, changed
  meaning of an existing code).
- Adding an optional request field, a new op, a new response field or a new refusal `code` does
  **not** bump it.
- A host must check `abi_version` equals the value it was written against and refuse to run
  otherwise. The wasm module and the crate are released together, so their `ABI_VERSION` match.

### Capability registry and surface digest

`registry/capability-registry.json` (schema `graphlaw.capability-registry/1`) is emitted from
`src/registry.rs` and described by the `capabilities` response fields `registry_schema`,
`registry_sha512` and `surface_sha512`.

- **Additive-field rule**: registry fields, ops, dialects, refusal codes, limits and enum
  values may be added without bumping `ABI_VERSION` or the schema id. Removing or retyping a
  registry field, or changing the meaning of an existing name, is an ABI break and bumps
  `ABI_VERSION`. `enum` lists are informational; hosts must not reject values outside them.
- **Surface digest**: `surface_sha512` is the full 64-byte `SHA-512` digest (128 lowercase hex chars, `sha512:` prefix) over the canonical JSON (sorted keys, compact) of
  `{abi_version, ops, other_dialects, rdf_dialects}` with ops and dialects in registry order. It
  changes only when the public op or dialect surface changes.
- **Older engines**: engines older than v26.9.29 do not report `registry_schema`,
  `registry_sha512` or `surface_sha512`. Consumers must tolerate their absence: compute
  `surface_sha512` host-side from the live `capabilities` response and treat `registry_sha512`
  as unknown.
- **Emission**: the JSON and Turtle files are generated; `graphlaw-registry --check` fails when the
  committed files differ from the Rust table.

### Digest pins vs versions (W09, 2026-10-20)

The wasm artifact digest pins (`registry/ARTIFACTS.sha512`, `priv/graphlaw.wasm.sha512`) and the
crate versions move on independent axes:

- **`ABI_VERSION` bumps only on wire-incompatible changes** to the JSON-over-linear-memory
  contract (removed or retyped field, changed meaning of an existing code). Calendar version
  changes and digest re-pins are never, by themselves, an ABI bump.
- **A crate calendar break without an ABI break ships a new digest pin, not an `ABI_VERSION`
  bump.** Rebuild the wasm artifact, then the coordinator re-pins both `registry/ARTIFACTS.sha512`
  and `priv/graphlaw.wasm.sha512` in the same commit as the version bump.
- **Never ship a crate release whose digest pin predates its own version.** If the pins carry
  `pin-source=<older>` than the crate version, the release is blocked until
  a rebuild produces a fresh digest at the released source state. The current
  pin digest is
  `fa155830…d107` # historical — interim pin superseded by 58a44095…d2280a
  (57,781,384 B, tag section count 1, re-pinned 2026-10-23); the legacy
  `f149433c…` (7,104,147 B, tag section count 0) is historical. See
  [WASM.md](WASM.md).

## Checks

- `cargo-semver-checks` is the intended mechanical gate and is wired to CI: job `semver` in
  `.github/workflows/ci.yml` runs `obi1kenobi/cargo-semver-checks-action@v2` (pinned) with
  `package: graphlaw` on every push and PR.
- Missing-docs status: `#![deny(missing_docs)]` is active at crate root (`src/lib.rs`), so an
  undocumented public item is a compile error, not a warning.
- `graphlaw-registry --check` keeps the committed registry files equal to the Rust table.
- `cargo deny check` and `cargo audit` gate the dependency tree (`deny.toml`).
