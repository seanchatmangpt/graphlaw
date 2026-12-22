# GraphLaw

GraphLaw is a library-backed semantic law-state boundary for Rust: immutable,
content-addressed RDF states, admitted transitions with receipts, and typed refusals —
over three pinned upstream engines, without reimplementing any standards algorithm.

## Install

The current version of `graphlaw` is not published on crates.io (earlier versions were; see Release); depend on it from git:

```toml
[dependencies]
graphlaw = { git = "https://github.com/seanchatmangpt/graphlaw" }
```

Elixir consumers: the `graphlaw_ex/` wrapper runs the same wasm artifact under wasmtime;
see [graphlaw_ex/README.md](graphlaw_ex/README.md).

MSRV 1.98 (pinned by `rust-toolchain.toml` at 1.98.0; purrdf 5.1.0 from crates.io is the RDF dependency). Feature flags: `abi` (JSON ABI, registry, verification binaries),
`pack-tools` (self-monitoring pack tooling).

## First 10 minutes

Every command below was executed against this exact tree; expected outputs are real.

```sh
cargo run --example quickstart_plan
# plan-action -> ni:///sha-512;… (one per action; graphlaw hashes with SHA-512 via sha2::Sha512, zero legacy digest crate)
# final state: ni:///sha-512;…  (last receipt child == final state id)

cargo run --example refused_plan
# REFUSED at index 1, action `paint` + the unmet triple

cargo run --example receipt_feedback
# before record: receipt required: no recorded receipt for step `derive:rdfs`
# after record:  admitted by `admit:require-receipt`

cargo test --test differential
# N3 (purrdf::n3), Datalog and OWL-RL (PurRDF) must agree on a transitive closure

cargo test --test wasm_abi          # builds the WASI module and drives the hashed 39-op table (the module dispatches 40 arms, the `dispatch` fn in `src/abi.rs`, including `duckdb` (op-15 in the DuckDB design doc), which is not in the hashed table; count UNVERIFIED until the court runs)
                                    #   prerequisite: WASI_SDK_PATH at a wasi-sdk root (bin/clang + share/cmake/wasi-sdk-p1.cmake; CI installs wasi-sdk 34 at /opt/wasi-sdk, local /Users/sac/wasi-sdks/wasi-sdk-34) and CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS="-C target-feature=+exception-handling"; the frozen-duckdb cache dir ~/.frozen-duckdb/cache/v2.0.0-dev-wasm32-wasip1 is the engine archive, not a wasi-sdk. Alternatively point GRAPHLAW_WASM at a prebuilt module. Recipe: docs/WASM.md.

cargo test --test sql_rdf_dialect   # SQL-in-RDF compile + admission courts
cargo test --test chicago_validation  # Chicago receipt/execution courts
cargo test --test duckdb_statement_kinds  # 35 PEG statement kinds on real frozen-duckdb
```

## Documentation

Organized Diataxis-style; the hub is [docs/index.md](docs/index.md). Start with the
[Quickstart](docs/quickstart.md), then pick a how-to from the index.

| | |
|---|---|
| **Tutorial** | [Quickstart](docs/quickstart.md) |
| **How-to** | [Run the WASM module](docs/how-to/run-the-wasm-module.md) · [First in-WASM SQL lifecycle](docs/how-to/first-in-wasm-sql-lifecycle.md) · [Persistent DuckDB sessions](docs/how-to/persistent-duckdb-sessions.md) · [Document sequences](docs/how-to/document-sequences.md) · [Signed leases](docs/how-to/authorize-with-signed-leases.md) · [Offline verification](docs/how-to/verify-without-trusting-the-operator.md) · [Knowledge hooks](docs/how-to/use-knowledge-hooks.md) · [Edge Ingestion & Compaction](docs/how-to/how-to-edge-ingestion-and-compaction.md) · [Use from JavaScript](docs/how-to/use-from-javascript.md) |
| **Reference** | [ABI reference](docs/abi-reference.md) · [Capability registry](docs/capability-registry.md) · [Refusals](docs/refusals.md) · [API stability](docs/api-stability.md) · [WASM integration](docs/wasm-integration.md) · [WASM runbook](docs/WASM.md) · [Dialects](docs/DIALECTS.md) · [Conformance claim](docs/reference/conformance_claim.md) · [WASM gap register](docs/reference/wasm-gap-register.md) |
| **Explanation** | [Qualification algebra](docs/QUALIFICATION_ALGEBRA.md) · [Chicago courts](docs/CHICAGO_N3_DATALOG.md) ([FIBO](docs/CHICAGO_FIBO.md), [cross-authority](docs/CHICAGO_CROSS_AUTHORITY.md)) · [Receipt fields](docs/explanation/receipt-fields.md) · [Edge Sovereignty & Compaction](docs/explanation/edge-sovereignty-and-zero-trust-compaction.md) |

## Edge Sovereignty & Embedded Analytical Substrate (`frozen-duckdb`)

GraphLaw unconditionally embeds the **`frozen-duckdb 2.0.2`** analytical engine, unlocking
local analytical ingestion and zero-trust semantic compaction at the extreme edge.
Compaction ratios and latencies are workload-dependent and intentionally uncited; the
reduction claim is court-scoped: `tests/sieve_court.rs` witnesses a 1,000,000-row
in-engine GROUP BY reduction landing inside the evaluator's default 64-row result
envelope.

* **High-Throughput Local Ingestion**: Sensor streams and OCEL v2 event traces are
  appended directly into local columnar Arrow/Parquet buffers. Throughput is
  workload-dependent; no fixed latency figure is asserted.
* **Declarative SQL-in-RDF Pushdowns**: Structured analytical reductions are authored as W3C RDF ASTs (`sql-ast.ttl`), validated by a fail-closed SHACL pre-flight gate, and pushed down into DuckDB's vectorized execution engine. 35 statement classes are
  generated from the DuckDB PEG grammar (`ggen/sql-dialect/`), with expression-level
  compilation for SELECT and the command classes, typed `REFUSAL-01..04` refusals, and
  SHA-512 receipts (`sha2::Sha512` / `ni:///sha-512;`) binding the canonical AST graph + parameters.
* **Signed Semantic Compaction**: Massive event bursts reduce to minimal,
  cryptographically verifiable RDF facts sealed with SHA-512 (`ni:///sha-512;`) execution receipts. Burst
  sizes and output footprints are workload-dependent; no fixed ratio is asserted. The
  court-witnessed surface is `tests/sieve_court.rs`: a 10^6-row source reduces
  in-engine to 64 result rows inside the default envelope, and any result set over the
  envelope refuses with a typed `ResourceLimit` (`duckdb_result_rows`).
* **WASM size**: The pinned artifact in `registry/ARTIFACTS.sha512` is **62,909,469 bytes**
  (SHA-512 pin in `priv/graphlaw.wasm.sha512`, byte-identical to `priv/graphlaw.wasm` and
  `graphlaw_ex/priv/graphlaw/graphlaw.wasm` on this tree) — the
  shipped DuckDB-linked new-EH artifact (`priv/graphlaw.wasm.sha512`,
  `registry/ARTIFACTS.sha512` wasm row; note `js/npm/wasm/graphlaw.wasm` and
  `js/npm/src/generated/artifact-meta.ts` are +68 B stale pending sync). Every earlier
  pin is superseded; the historical rows are retained as comments in
  `registry/ARTIFACTS.sha512` and in git history. The size court ceiling is the 128 MB policy
  ceiling (134,217,728 B, re-anchored 2026-10-29 under GL28-13; `tests/wasm_size_court.rs`) —
  a policy bound, not a slimming claim. A SQL-in-RDF document parsed as `sql` returns the same
  dataset id as the same bytes parsed as Turtle. `REFUSAL-04` is the non-document-backed
  builtin reader, not a missing engine.
* **Disconnected Fail-Closed Operations**: Missing filter bounds or excursion breaches trigger immediate local actuator lockouts and quarantined states without requiring an upstream cloud coordinator.

See [docs/how-to/how-to-edge-ingestion-and-compaction.md](docs/how-to/how-to-edge-ingestion-and-compaction.md) and [docs/explanation/edge-sovereignty-and-zero-trust-compaction.md](docs/explanation/edge-sovereignty-and-zero-trust-compaction.md).

## JavaScript / TypeScript

The WASM module is also wrapped as the npm package
`@seanchatmangpt/graphlaw`, so the same law-state surface can be driven from
Node or the browser without touching Rust. See
[docs/how-to/use-from-javascript.md](docs/how-to/use-from-javascript.md).

> **Publish state**: the npm version is whatever `npm view @seanchatmangpt/graphlaw version`
> reports; `js/npm/package.json` is the source for the next publish. A newer publish is
> typed-blocked on the one-time npm Trusted Publisher configuration (GL28-12 in
> `docs/archive/jira/v26.10.28/GL28-BACKLOG.md`).

```sh
npm i @seanchatmangpt/graphlaw
```

```js
import { createClient } from '@seanchatmangpt/graphlaw'
```

## The law-state loop

`dialect::sniff` routes a document to its owning engine by content. `LawState` is an
immutable dataset identified by the SHA-512 (`sha2::Sha512` / `ni:///sha-512;`) digest of its RDFC-1.0 canonical form.
`LawState::transition(&Step)` runs an upstream-owned step (SHACL admission, N3
derivation, RDFS/OWL-RL entailment) and returns the child state with a `Receipt` naming
the authority; a refused step yields no state. `receipt::record` writes a receipt into
the state, changing its id — so verification loops can require prior receipts
(`Step::RequireReceipt`). `Plan::admit` replays a candidate plan action-by-action into a
chain of content-addressed states; the first violated precondition refuses with
`PlanRefused { index, action, missing, violated_absent }`.

## Dialects and tiers

`dialect::sniff` recognizes 14 dialects under a two-tier model: dataset
syntaxes (Turtle, TriG, N-Triples, N-Quads, RDF/XML, JSON-LD, YAML-LD, TriX,
HexTuples) route to PurRDF; Notation3 routes to the vendored N3 engine (`src/n3_engine`) as a separate logic
tier (`n3` op, never silently down-converted to a dataset); ShExC, ShExJ, SPARQL,
and SQL-in-RDF complete the 14. Ambiguous content
(TriG vs ShExC) is refused with `Ambiguous` demanding a hint rather than
guessed. The parse surface is pinned by the vendored W3C RDF 1.1 syntax
conformance court (`cargo test --test w3c_conformance`). The N3 logic tier's
parse and proof surface is pinned by the N3 engine vendored at `src/n3_engine` (origin purrdf `crates/n3`
@2223f89; purrdf 5.x no longer ships `purrdf::n3`). Full matrix:
[docs/DIALECTS.md](docs/DIALECTS.md).

## WebAssembly module

The `graphlaw-wasm` member builds one artifact for `wasm32-wasip1` (the lib
facade also compiles clean under `wasm32-unknown-unknown`, WASI-import-free).
The artifact is pinned by digest and byte size
(`registry/ARTIFACTS.sha512` `wasm` row + the `priv/graphlaw.wasm.sha512`
sidecar; checked by `tests/registry_artifacts.rs` and
`scripts/wasm_audit.sh`). The wire surface is pinned by
`contracts/abi-manifest.json`, byte-compared against live constants by
`tests/abi_manifest_court.rs`. A differential court
(`tests/wasm_native_differential.rs`) replays canonical inputs natively
and through the module in a real wasm runtime, asserting byte-identical
results. Host runner: `graphlaw-run-eh` (wasmtime 48, `wasm_exceptions`
enabled) is the sole packet-4 stdio runner — it hosts the DuckDB-linked
artifact; sessions, document sequences, and the SQL surface run there. The
wasmi-based `graphlaw-run` binary was retired 2026-10-24
(`docs/adr/ADR-wasmi-retirement.md`; the EH runner is a
wire-superset with the same exit-code contract). Build and embed details:
[docs/WASM.md](docs/WASM.md).

## Engines and authorities

Capability | Authority
---|---
RDF 1.2, codecs, SPARQL 1.1/1.2, SHACL, ShEx 2.1, Datalog/stratified fixpoint, RDF/RDFS/OWL-RL entailment | PurRDF 5.1.0 (crates.io)
Notation3 parsing/reasoning/proofs | **Notation3** — vendored engine at `src/n3_engine` (origin purrdf crates/n3 @2223f89)
Vectorized columnar execution, Parquet scan pipelines, SIMD aggregations | DuckDB 2.0 (`frozen-duckdb = "2.0.2"`)

GraphLaw owns the composition boundary and semantic assets (ontologies, packs,
queries) and the decision about which upstream implementation has standing.
`graphlaw::BACKEND_AUTHORITIES` documents the map in code.

## Capability registry

The public op surface is published as a machine-readable registry
(`registry/capability-registry.json` + Turtle + `op-examples.json`), emitted by the
`graphlaw-registry` binary and carried as release assets with `.sha512` files. See
[docs/capability-registry.md](docs/capability-registry.md).

## External oracle

An out-of-tree pytest suite (the `pm4pytest/graphlaw` suite in `ggen-marketplace`)
drives this repo's real binaries and examples over subprocess — no mocks, no
in-process fakes. CI runs it as the `external-oracle` job
(`.github/workflows/ci.yml`); see [docs/how-to/verify-without-trusting-the-operator.md](docs/how-to/verify-without-trusting-the-operator.md)
for the offline-verification discipline it exercises.

## Verifying without trusting the operator

```sh
graphlaw-verify --start state.nt --plan plan.json --receipts ./receipts \
    --trusted-key <hex-public-key>
```

Replays the plan, checks the receipt store holds exactly the replayed chain, verifies
every Ed25519 attestation — offline, no sockets. `ADMITTED` (0) or
`REFUSED: <code>: <detail>` (1). Details: [docs/how-to/verify-without-trusting-the-operator.md](docs/how-to/verify-without-trusting-the-operator.md).

## License

Execution/use of the kernel is governed by the P28 Sovereign Invariant License v2.1.0, `urn:graphlaw:license:p28-sil:v2.1.0-sovereign` ([LICENSE.md](LICENSE.md)) — statutory metric classifications with the $50M Class-I safe harbor, anti-circumvention ratchet, harmonic regularization, and zero hot-path drag invariant, with its implementation-status appendix non-normative.

## Releasing

CI (`.github/workflows/release.yml`) builds and tests, tags `vX.Y.Z`, and creates the GitHub release with `graphlaw.wasm` (plus checksum) whenever a change that bumps the version in `Cargo.toml` reaches `main`. The current version (`Cargo.toml` 26.12.18) depends on purrdf from crates.io 5.1.0 (no git fork), so the crate should be publishable (UNVERIFIED until `cargo publish --dry-run` passes on a clean tree; the current version is not yet published); CI still builds `graphlaw.wasm` release assets. Earlier versions were published to crates.io (the local registry index lists 26.9.28 through 26.10.21, and the 26.10.13 `.crate` is cached; ggen consumes registry 26.10.13). Building `graphlaw` for WASI works directly from the sources: `cargo build -p graphlaw-wasm --target wasm32-wasip1 --profile wasm`.

## Production rule

No standards algorithm is reimplemented in GraphLaw. If an admitted upstream library
lacks a required standard feature, GraphLaw either refuses that feature or contributes
the capability upstream — it does not create another local parser, reasoner, validator,
query engine, or fixpoint implementation. GraphLaw does not build a relational execution engine; it delegates tabular pushdown and Parquet zone-map evaluation to `frozen-duckdb 2.0`, restricting GraphLaw's scope strictly to AST validation, declarative translation, and cryptographic receipt issuance. The pre-v26.9.28 engine remains available
through Git history only; see [MIGRATION.md](MIGRATION.md) for the old-to-new surface
map, [SECURITY.md](SECURITY.md) for key-custody and supported-versions policy, and
[docs/api-stability.md](docs/api-stability.md) for the stability contract
(`#[non_exhaustive]`, `#![deny(missing_docs)]`, cargo-semver-checks/deny/audit in CI).
