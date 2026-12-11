# graphlaw

Rust law-admission kernel: RDF/SHACL graphs admit through one executable law
(`src/law.rs`), project to SQL/DuckDB (`src/sql_ast.rs`, `src/duckdb_eval.rs`),
sign receipts (Ed25519, `src/attest.rs`), and run the same artifact on host and
wasm (`wasm/`, `graphlaw-run-eh` wasmtime packet-4 stdio runner). Version 26.11.25,
Rust 1.98.0 (`rust-toolchain.toml`), frozen-duckdb 2.0.2, purrdf 5.1.0 from crates.io.

## Agents

Never dispatch the built-in generic agents (`general-purpose`, `claude`).
Only use agents defined in `.claude/agents/` plus read-only Explore/Plan.
Subagent prompts always carry the absolute repo path (`/Users/sac/graphlaw`)
and a lane file-ownership list.

## Commands

```bash
cargo check                                     # fastest compile gate
cargo test                                      # full host suite (default feature: abi; DuckDB is a required dependency)
cargo test --test chicago_validation            # Chicago receipt/execution courts
cargo test --test sql_rdf_dialect               # SQL-in-RDF compile + admission courts
cargo test --test duckdb_statement_kinds        # 35 PEG statement kinds on real frozen-duckdb
cargo test --test trust_attest                  # Ed25519 attestation courts
bash scripts/preflight.sh                       # disk >= 20 GiB + wasi-sdk root check
bash scripts/regen_pins.sh [--check]            # regenerate source-hash pins in order, then verify
bash scripts/mutation_court.sh                  # anti-vacuity: gates must flip on mutation
bash scripts/spc_court.sh                       # SPC gate: Cpk ≥ 1.33 on the receipt fold path (P28-SIL program)
# WASI_SDK_PATH (/opt/wasi-sdk) is a wasi-sdk root (bin/clang, share/cmake/wasi-sdk-p1.cmake);
# CI installs wasi-sdk 34 there.
# ~/.frozen-duckdb/cache/v2.0.0-dev-wasm32-wasip1 is the engine archive, not a wasi-sdk.
# Local workstation: the SDK lives at /Users/sac/wasi-sdks/wasi-sdk-34 (CI installs /opt/wasi-sdk).
# The link also requires the EH target-feature (CI exports it; without it: undefined _Unwind_GetWasmLPadContext).
# This bare recipe still fails to link locally (UNVERIFIED fix: scripts/wasm_local_build.sh, which mirrors CI's
# shim + --wrap flags and the engine-cache SDK; see docs/WASM.md "Local workstation recipe"):
WASI_SDK_PATH=/Users/sac/wasi-sdks/wasi-sdk-34 \
CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS="-C target-feature=+exception-handling" \
  cargo build -p graphlaw-wasm --target wasm32-wasip1 --profile wasm
bash scripts/host_dialect_gate.sh               # host-dialect court ladder; per-step rc + receipt, exit 1 on any failure
WASI_SDK_PATH="/opt/wasi-sdk" \
cargo test -p graphlaw-wasm                     # host contract around wasm/src/lib.rs
./target/debug/graphlaw-verify                  # receipt verify CLI
```

### Test ladder

Cheapest rung that answers the question; escalate only on failure. After
fixing a failure, rerun the boundary rung first, then expand — never rerun an
unchanged failing command without a new hypothesis.

0. `bash scripts/preflight.sh` — disk/wasi-sdk preconditions; `scripts/regen_pins.sh --check` — pins
1. `cargo check` — compile gate (~fast)
2. `cargo test --test <target>` — single court file
3. `cargo test` — full host suite
4. `bash scripts/mutation_court.sh` — anti-vacuity sweep (dirty tree: `--force` is the sanctioned flag — mutates in place, restores byte-exact)
5. `bash scripts/spc_court.sh` — SPC gate: Cpk ≥ 1.33 on the receipt fold path
6. `cargo build -p graphlaw-wasm --target wasm32-wasip1 --profile wasm` + `cargo test -p graphlaw-wasm` — wasm boundary courts

### Env-gated courts
- `GRAPHLAW_WASM=<abs path to graphlaw_wasm.wasm>` — wasm artifact courts execute instead of loud-skip
- `GRAPHLAW_REQUIRE_WASM_PIN=1 GRAPHLAW_WASM=<path>` — enforces the ARTIFACTS wasm pin against actual bytes
- `GRAPHLAW_RUN_EH=<abs graphlaw-run-eh binary>` — the packet-4 stdio runner courts (build with `--features runner-eh`)

Exit discipline: a loud SKIP with a typed reason is not a pass; a gate that
cannot exit 1 is the failure.

## Layout

- `src/` — law kernel: `law.rs` (admission), `sql_ast.rs` (sql-rdf compiler),
  `duckdb_eval.rs` (frozen-duckdb eval + receipts), `attest.rs` (Ed25519),
  `tier.rs` (admission tiers), `abi.rs` (op ABI, feature `abi`), `dialect.rs`
- `ontologies/` — canonical graphs + SHACL shapes (`sql-ast.ttl`); never
  hand-edit generated projections (see Generated artifacts)
- `ggen/` — dialect packs (`sql-dialect/`: statement classes, SQL statement
  kinds, extensions)
- `tests/` — courts; `chicago_validation.rs`, `sql_rdf_dialect.rs`,
  `duckdb_statement_kinds.rs`, `trust_attest.rs` are the sql-rdf acceptance set
- `wasm/` — `graphlaw-wasm` is the unit. It links this crate, including
  frozen-duckdb. SQL-in-RDF admits and evaluates inside that module.
- The purrdf family is crates.io 5.1.0 (no git source, no fork branch); the n3 engine is
  vendored in `src/n3_engine` and canonicalization is pinned in `src/canon.rs`
- `docs/refusals.md` — the typed refusal register (REFUSAL-01..05),
  every refusal has a stable code + trigger + recovery; flips are receipt-gated
- `docs/jira/v<version>/` — active milestone window (the newest `docs/jira/v*`
  directory; list it to find the current one). Older windows were archived out of
  the tree 2026-11-09; recover from git history.
- `receipts/` — durable receipts (per-file blake3 digests; `receipts/CHAIN.blake3`
  is the sidecar chain written by `scripts/receipt_chain_sync.sh`, re-run after
  any receipts/ change; the in-memory OCEL frame chain rule lives in
  `src/receipt_chain.rs`). Index: `RECEIPTS-INDEX.md`.

## Generated artifacts (never hand-edit)

| Artifact | Regenerate |
|---|---|
| `registry/ARTIFACTS.blake3`, `registry/capability-registry.json` | registry sync flow (`src/registry.rs` / `graphlaw-registry` bin) |
| `registry/mcp-manifest.json` | registry sync flow (`src/registry.rs` / `graphlaw-registry` bin) |
| conformance vectors | `scripts/gen_w3c_manifest.sh` |
| generated docs under `docs/reference-generated/` | their generators, never patch |

## Conventions

- **duckdb is an opt-in feature, OFF by default**: the default build must keep
  clang-sys/bindgen out (`cargo tree -p graphlaw -i clang-sys` exits 101); the
  wasm crate and engine courts opt in explicitly (`--features duckdb`). Never
  `#[cfg(target_arch)]`-gate the SQL surface out of any target —
  graphlaw-wasm is one unit and must typecheck AND link it.
  Refusal codes are append-only (`docs/refusals.md`); never renumber.
- **Disk discipline**: check `df -h /` (≥20 GiB free) before full suites/benches;
  lane `CARGO_TARGET_DIR=target-lane*` roots are leases — the coordinator deletes
  every lane's build root at integration. ENOSPC has killed all-lane waves.
- **Coordinator-owned files**: `Cargo.toml` and git transitions are
  coordinator-only; lanes never edit the manifest (concurrent edits revert
  each other — witnessed 3×).
- **Mutation court runs solo**: `scripts/mutation_court.sh` mutates the tree in
  place; serialize it against all lanes or its inversions false-red concurrent
  lanes' compiles.
- **Mutation court cost**: ~13 min/mutant (a full run exceeds the 2 h background cap); baseline must be green
  first; the killing suite is `.cargo/mutants.toml` `additional_cargo_test_args` — a court not listed there
  kills nothing.
- **Hand-kept mirrors (no generator)**: `ontologies/graphlaw-elixir.ttl` `gle:ecm-*` rows (gated by
  `cargo test --lib registry::emit_ttl`) and `registry/capability-registry.schema.json` (ungated).
- **Subagent builds**: hook `nocompile_guard.py` refuses subagent `cargo`; lanes write code, the coordinator runs
  every build and test.
- **Limits**: `N3_MAX_ITERATIONS` 4_000 (iteration cap trips before the 50M step cap); `SHACL_GFP_MAX_PAIRS`
  100_000 / `SHACL_GFP_MAX_ITERATIONS` 1_000 (not in registry/manifest); hooks charge ~3x state quads per firing
  against `MAX_WORK_QUADS`.
- **graphlaw_ex regeneration**: `graphlaw_ex/scripts/ggen_sync.sh` refuses with FM-PACK-008 until the
  `graphlaw-ash-capability-pack` hash is restored or `ggen.lock` is deleted and re-locked (operator call).
- **Parallel cargo**: concurrent lanes/courts MUST use their own `CARGO_TARGET_DIR` (e.g. `target-<lane>`) — shared `target/` deadlocks on cargo's package cache; the mutation court serializes against everything.
- **Chicago (classicist) testing**: real frozen-duckdb connections
  (`GraphLawDuckDB::open_in_memory[_allowing_unsigned_extensions]`), assert on
  real table readbacks; mocks/stubs banned by default. Anti-vacuity: a court
  must flip under the operator inversion/mutation, or it is FAIL.
- **No-sleep**: no `Process.sleep`/`std::thread::sleep` as coordination; poll
  observables or use structural sync. A sleep is a defect.
- **Receipts**: embed REAL command output (exit code, counts, hashes). A
  receipt with no embedded output is not a receipt. Receipt hash for sql-rdf
  is BLAKE3(Canon(G_AST) || P_params) via `purrdf::try_canonicalize`.
- **Refusals**: typed and stable-coded (`docs/refusals.md`). Never crash or
  raise a generic DB error where a typed refusal belongs.
- **Lanes**: one canonical checkout, no worktrees/clones. Lane file ownership
  is disjoint and stated in the dispatch prompt; coordinator owns git.
  Lane build isolation: `CARGO_TARGET_DIR=target-lane<N>`. No `git stash` in
  shared checkouts — snapshot via `git show HEAD:path > /tmp/...`. Compile-freeze
  SLA: fix or revert a shared-compile break within ~10 min; minimal unblock
  fixes disclosed in both lanes' reports.
- **Commits**: `git commit -F <file>`, never inline `-m`.
- **Never** rebase, force-push, or `git reset --hard`; merge only, fix forward.
- **Generated files** are regenerated, never patched by hand.
- **Conformance text**: the sql-rdf Recommendation lives at
  `docs/reference/sql-rdf-rec.md` — cite by section; its W3C status claims are
  document text, not facts asserted by this repo.

## Lithography

Loaded again on session start by `.claude/hooks/lithography_card.py`.

- A pinned axiom is re-pinned only with a receipt. A generated projection
  (`docs/reference-generated/`, `registry/ARTIFACTS.blake3`,
  `registry/capability-registry.json`, `registry/capability-registry.ttl`,
  `registry/mcp-manifest.json`)
  is regenerated, never patched. A leaf edit names one owned path and one court.
- Every dispatch carries `/Users/sac/graphlaw` and a disjoint file lease.
- Tool refusals: `GENERIC_AGENT_REFUSED`, `REFUSED(topology)`,
  `MANIFEST-REFUSED`, `DISK-REFUSED`,
  `LITHO-REFUSED(generated|registry-artifact|pin-file|staging|unreadable)`.
  Pin files are `courts/code-partition/axioms.blake3`,
  `axioms.blake3.next`, and `manifest.json`. A path containing `_split/`
  is staging. File tools refuse those; Bash remains the coordinator hatch.
- Cheapest court rung first. A loud SKIP is not a pass. A deny is not a
  receipt. Do not rephrase a refused tool into a second attempt.
- `court-runner` stays read-only. Axiom `.rs` sources stay editable: the
  partition manifest is not a live allow-list.
