# Migration to library-backed GraphLaw

This document migrates `graphlaw` **26.9.28 → 26.10.28** (workspace calendar
version). Each section header below carries the version pair it applies to;
a section without a version pair applies to the whole 26.9.28 → 26.10.22
move (the 26.10.22 → 26.10.28 section is at the end).

v26.9.28 intentionally removes the historical implementation API. Migrate by
using the authoritative surfaces re-exported by `graphlaw`.

| Removed GraphLaw implementation | Replacement |
| --- | --- |
| `parser/*`, N3 pest grammar | `graphlaw::n3` (purrdf::n3) |
| `reasoner/*`, `builtins/*`, `backwardchaining` | `graphlaw::n3` (purrdf::n3) |
| `datalog`, `aggregation`, rule indexing/fixpoint code | `graphlaw::datalog` (PurRDF) |
| `tripleindex`, encoder/decoder storage machinery | `graphlaw::rdf` (PurRDF) |
| `sparql/*`, `queryengine` | `graphlaw::sparql` (PurRDF) |
| `shacl/*` | `graphlaw::shacl` (PurRDF) |
| `shex_native`, `shexc_parser` | `graphlaw::shex` (PurRDF) |
| `owlrl/*` | `graphlaw::entailment` (PurRDF) |
| local RDF event/window plumbing | `graphlaw::events` where covered by PurRDF |
| relational / SQL engine | `graphlaw::sql_ast::compile_turtle` (sole admission; see below) |
| local WASM wrapper | build the library-backed crate for `wasm32-wasip1` directly (see below) |

`compile_turtle` compiles a Turtle document conforming to `ontologies/sql-ast.ttl`
into a `CompiledQuery`, evaluated by `graphlaw::duckdb_eval` over
`frozen-duckdb 2.0` (a normal, non-optional dependency).

The WASM module target is `wasm32-wasip1`:
`cargo build -p graphlaw-wasm --target wasm32-wasip1 --profile wasm`.
Build prerequisite: `WASI_SDK_PATH` must point at a wasi-sdk root (`bin/clang`
and `share/cmake/wasi-sdk-p1.cmake`; CI installs wasi-sdk 34 at
`/opt/wasi-sdk`, local `/Users/sac/wasi-sdks/wasi-sdk-34`; the link also needs
`CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS="-C target-feature=+exception-handling"` — the engine cache
`~/.frozen-duckdb/cache/v2.0.0-dev-wasm32-wasip1` is not a wasi-sdk). With the
variable set the link is green; without it the build fails typed at
frozen-duckdb-sys `build.rs` (`WASI_SDK_PATH required`). Full runbook:
`docs/WASM.md` ("Build prerequisite"). `wasm32-unknown-unknown` is not a
supported module target — it needs a JavaScript host.

There is deliberately no compatibility implementation that can silently take
over when an upstream engine rejects an input. That prevents the same document
from acquiring different semantics depending on which internal path happened to
accept it.

GraphLaw-specific ontology, pack and query assets remain in the repository.

## Artifact digest migration: SHA-512 ABI v2 (supersedes 26.10.13 -> 26.10.14)

Artifact pins use SHA-512 (`shasum -a 512` / `sha512sum` format
`<128-hex>  <filename>`), and ABI v2 `*_sha512` fields carry full 64-byte
(128 lowercase hex char) `sha512:<128-hex>` digests (legacy non-SHA-512 or
truncated digests are rejected fail-closed under `0xE820`):

- `priv/graphlaw.wasm.sha512` (SHA-512 pin for `priv/graphlaw.wasm`)
- release-asset sidecars `*.sha512` produced by `shasum -a 512` / `sha512sum` in `release.yml`
- `registry/ARTIFACTS.sha512`

Consumers and scripts must use `shasum -a 512` / `sha512sum` (or standard
SHA-512 via `node:crypto#createHash("sha512")` / WebCrypto `SHA-512`). The
only remaining sha256 use is an internal wasm ABI-surface comparison in
`js.yml`, which never touches the artifact pin.

## SQL-in-RDF admission and typed refusals (26.10.21 -> 26.10.22)

The sql-rdf surface has one admission entry point. Hand-assembled query
structs are not an admitted path.

- **Compile through `compile_turtle`.** Call
  `graphlaw::sql_ast::compile_turtle(&str)` with a Turtle document conforming
  to `ontologies/sql-ast.ttl`. It returns `Result<CompiledQuery, AstError>`.
  `CompiledQuery`'s fields are public, but there is no admitted way to
  construct one outside admission: a hand-built query carries no
  `receipt_state`/`canon_graph_bytes`, and eval refuses it typed
  (`EvaluatorError::NoCanonicalGraph`, `src/duckdb_eval.rs`).
- **Refusals are pure data.** `compile_turtle` never returns a stringly error.
  Failures are `AstError { code: RefusalCode, ctx: RefusalContext }` — a
  stable refusal code plus a fixed-size rendering context. Render (or match on
  the code) at the edge; do not parse error strings. The code register lives
  in `docs/refusals.md` (REFUSAL-01..04).
- **Receipts hash two nodes.** An admitted statement's receipt is
  `H_query = SHA-512(Canon(G_AST) || P_params)` — the canonicalized AST graph
  plus the typed parameters, computed once per compile
  (`graphlaw::sql_ast::CompiledQuery::canon_graph_bytes` — a public field, set
  once at compile time). There is no
  legacy hash arm keyed on absent fields; consumers pinning old receipt
  digests must recompute.
- **`frozen-duckdb` is a normal dependency.** Version 2.0.2 from crates.io
  (manifest spec `version = "2.0.2"`, `Cargo.lock` resolves 2.0.2),
  non-optional in `Cargo.toml` — there is no duckdb feature gate to enable.
  Evaluation runs on real frozen-duckdb connections
  (`graphlaw::duckdb_eval`). This tree has no `[patch]` for frozen-duckdb;
  local and published builds both resolve 2.0.2 from crates.io.

## Op-15 `duckdb` is host-only in the wasm artifact (26.10.22)

The `duckdb` ABI op is now compiled only for non-wasm targets: the dispatch arm
is `#[cfg(not(target_arch = "wasm32"))]`-gated (`src/abi.rs`; the `duckdb` arm is now unconditional at `src/abi.rs:333`), and
`duckdb_op`/`duckdb_eval`/SQL builtins are documented host-only
(`src/lib.rs:246-257`). The wasm module still admits and compiles SQL-in-RDF
through `compile_turtle` unchanged; what is absent inside wasm is the
frozen-duckdb execution step.

> **SUPERSEDED (2026-10-23, SQLRDF-21 EH closure)**: the section below
> described the 26.10.22 mid-wave state, in which the `duckdb` op was
> host-only. It is superseded by "EH closure and in-module `duckdb`
> promotion" further down: the cfg gates are gone and the op runs inside the
> module. Retained for migration-path provenance; do not act on it.

Callers invoking op-15 (`"op": "duckdb"`) through the wasm artifact
(`priv/graphlaw.wasm` / `graphlaw-run` wasmi runner) must move the execution
call to the **host dispatch** (native `graphlaw::abi::call` with the
`duckdb` op, or the `graphlaw-verify`/host binaries). If you call the wasm
artifact anyway, the typed refusal you will see is:

```json
{ "kind": "Unsupported", "message": "unknown op `duckdb`" }
```

(produced by the fallthrough arm at `src/abi.rs:334`:
`other => Err(bad(format!("unknown op \`{other}\`")))` with
`RefusalKind::Unsupported`, `src/abi.rs:174-180`). This is a typed refusal,
not a crash or trap. Do not string-match the message at the edge — match on
`kind == "Unsupported"` and route execution to the host. The in-wasm SQL
execution path is expected to return with the EH-wall emsdk rebuild; until
that lands, host dispatch is the only execution route for the `duckdb` op.

## MERGE `ON` must reference a target column (26.10.22)

A MERGE statement whose `ON` condition references no target-qualified column
is now refused. Constant-only `ON` conditions (e.g. `ON $1 = $2`) match every
target row, making `WHEN MATCHED` fan-out unbounded, so admission rejects them
typed as `REFUSAL-03` arm 7 (`MERGE_ON_NO_TARGET_COLUMN`,
`src/sql_ast.rs:987-993`; register entry `docs/refusals.md`, REFUSAL-03 row).
The refusal surfaces as `sql_ast::AstError::ShaclViolation` with
`[REFUSAL-03]` in the message; appended arms carry
`code: RefusalCode::ScopeIntegrity` with `shape_id` =
`refusal_arm::MERGE_ON_NO_TARGET_COLUMN` (= 7).

Migration: qualify the `ON` condition to at least one target column, e.g.
`ON t.id = s.id` instead of `ON $1 = $2`. See the REFUSAL-03 recovery text in
`docs/refusals.md`.

## EH closure and in-module `duckdb` promotion (26.10.22, SQLRDF-21)

Reference: SQLRDF-21 (archived; see git history and `docs/archive/jira/v26.10.28/RECEIPTS.md`). The exception-handling wall is
closed: the archive rebuild carries `-mllvm -wasm-use-legacy-eh=0` (new-EH
`try_table`/`throw` artifact), hosted by wasmtime 48 with `wasm_exceptions`;
wasmi 2.0.0 cannot host it (no exceptions-proposal support). The `duckdb` op
(op-15) is promoted in-module: the host-only cfg gates are gone and the op
authorities include frozen-duckdb on wasm. Raw SQL text is still refused —
SQLRDF-17 stands.

What consumers must change:

1. **wasmi-hosted callers had to move to `graphlaw-run-eh`.** The linked
   artifact uses new EH; wasmi cannot host it. If you drove the module
   through the wasmi-based `graphlaw-run` runner: that binary (and its
   `runner` cargo feature) was retired 2026-10-24
   (`docs/adr/ADR-wasmi-retirement.md`); the
   wasmtime-48-based `graphlaw-run-eh` binary (cargo feature `runner-eh`) or
   a wasmtime 48 host with `wasm_exceptions` enabled is the replacement —
   it is a wire-superset with the same exit-code contract.
2. **Archive rebuilds must carry the flag.** Any rebuild of the wasm artifact
   from the frozen-duckdb archive must pass `-mllvm
   -wasm-use-legacy-eh=0`; a legacy-EH rebuild produces an artifact no
   available runtime hosts (the MIXED wall).
3. **The 7.1 MB pin class is legacy.** Artifact pins in the ~7.1 MB class
   (legacy-EH builds) are superseded; pin the new-EH artifact SHA-512 digest
   from `priv/graphlaw.wasm.sha512` / `registry/ARTIFACTS.sha512`. The exact
   new digest is pending the integration receipt — do not carry a remembered
   value forward.
4. **Supersession.** The section "Op-15 `duckdb` is host-only in the wasm
   artifact (26.10.22)" above no longer applies to the current artifact: the
   `unknown op \`duckdb\`` wasm refusal is retired. The MERGE `ON`
   target-column refusal (REFUSAL-03 arm 7) still applies, and MERGE is now
   classified mutating (execution bumps the epoch counter). WHERE-less
   UPDATE/DELETE refuse `REFUSAL-05` and require BOTH where-predicates.

## purrdf fork swap, vendor removal, 1.98 toolchain (26.10.22 -> 26.10.28)

Source of truth: `CHANGELOG.md` `[26.10.28]` and `docs/archive/jira/v26.10.28/RECEIPTS.md`.

1. **purrdf is git-sourced from the fork.** The purrdf family (`purrdf`,
   `purrdf-columnar`, and all transitives) resolves from
   [seanchatmangpt/purrdf](https://github.com/seanchatmangpt/purrdf) at rev
   `2223f8945e19eb9aed750fe038b0fa833bd17c83` (`Cargo.toml`, `Cargo.lock`:
   the then-pinned fork version). It was the sole purrdf source: there was no crates.io fallback.
2. **`vendor/` is gone.** `vendor/` (purrdf, purrdf-n3, purrdf-sparql-eval,
   purrdf-testkit), `[patch.crates-io]`, the `wasi-patched-deps` feature, `build.rs`
   and the patch-guard courts are deleted. The WASI clock gate and the P01
   proof-checker hardening live in the fork at the pinned rev. Consumers that
   enabled `wasi-patched-deps` must drop the feature; building wasm needs no
   patching: `cargo build -p graphlaw-wasm --target wasm32-wasip1 --profile wasm`.
3. **No crates.io publish.** graphlaw depends on a git rev, so the crate cannot
   publish; distribution is this repository and GitHub release assets
   (v26.10.28).
4. **Toolchain 1.98.0.** `rust-toolchain.toml` pins 1.98.0 (was 1.96.0); the fork
   declares MSRV 1.98 and cargo refuses older toolchains at resolution. All CI
   workflow pins moved with it.
5. **Result-row sieve.** DuckDB eval result sets are capped at
   `DEFAULT_ROW_ENVELOPE = 64`; larger results refuse typed
   `EvaluatorError::RowEnvelopeExceeded` (use `eval_ast_query_bounded` /
   `eval_ast_document_bounded` to set the envelope explicitly).
6. **Artifact pin.** Re-read the SHA-512 pin from `priv/graphlaw.wasm.sha512` /
   `registry/ARTIFACTS.sha512` (current wasm pin `1bdd60d7…`, 62,909,469 B),
   never a remembered digest.

## Lease policy and re-export lists (26.10.28 -> 26.11.25)

Source of truth: `CHANGELOG.md` `[26.11.25]`.

1. **Lease policy.** Rust hosts opt in with `graphlaw::abi::set_lease_policy(LeasePolicy::Required)`
   or per request with `"lease_policy": "required"`; lease-less requests are refused with
   `LeaseRequired` (`src/abi/lease.rs:39,109`). Elixir defaults to `:required`
   (`graphlaw_ex/config/config.exs:3`); set `config :graphlaw_ex, :lease_policy, :none_allowed`
   in test envs only (`graphlaw_ex/config/test.exs:5`).
2. **Wildcard re-exports dropped.** `graphlaw::{sparql,shacl,shex,datalog,entailment,events,n3}`
   export explicit item lists (`src/lib.rs:118-166`). Items from geo, text, retrieval, gts and
   validate are reachable via `graphlaw::purrdf::...` (unstable, `src/lib.rs:112`).
3. **Wasm not in the Hex tarball.** Run `mix graphlaw_ex.fetch`, or set `GRAPHLAW_WASM_PATH`
   for air-gapped hosts; the path stays pinned to the manifest digest.
4. **op_datalog limits.** Queries exceeding the new derivation/join/output caps now refuse.

## purrdf git fork -> crates.io 5.1.0 (26.11.30)

Source of truth: `CHANGELOG.md` `[v26.11.30]`. Tests not yet run against this move (UNVERIFIED).

1. **Canonicalization.** `graphlaw::rdf::try_canonicalize` now returns `graphlaw::canon::Canon`
   (canonical N-Quads in field `nquads`; `src/canon.rs`).
2. **`CanonHash` removed.** `graphlaw::rdf::CanonHash` no longer exists; hash the `Canon`
   output through `graphlaw::canon` (RDFC-1.0 SHA-256 via `purrdf::rdfc12`).
3. **N3 re-exports.** `graphlaw::n3` items now come from `crate::n3_engine` (vendored), not
   `purrdf::n3`, which purrdf 5.x dropped.
4. **API shape.** shapes `ProcessorFailure` variants carry `Arc` causes; `QueryOptions` is
   passed by reference.
