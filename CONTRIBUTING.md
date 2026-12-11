# Contributing

Rust 1.98 (pinned by `rust-toolchain.toml`). Rules: normal branches, merge only (never rebase,
force-push, or `git reset --hard`); tests use real collaborators, not mocks. Multi-line commit
messages go through `git commit -F <file>`, never inline `-m`. Concurrent agents work one
canonical checkout with disjoint file-ownership lanes (no worktrees/clones; build isolation via
`CARGO_TARGET_DIR=target-lane<N>`); the coordinator owns git transitions.

## Gate (mirrors `.github/workflows/ci.yml`)

```sh
cargo fmt --check
cargo check --all-targets --all-features
cargo run --locked --features abi --bin graphlaw-registry -- --check
cargo clippy --all-targets --features pack-tools,abi -- -D warnings
cargo build --locked -p graphlaw-wasm --target wasm32-wasip1 --profile wasm
#   ^ requires the canonical relink env (WASI_SDK_PATH at the frozen-duckdb cache
#     SDK + wrap-shim RUSTFLAGS) — full command: docs/WASM.md
GRAPHLAW_WASM=$PWD/target/wasm32-wasip1/wasm/graphlaw_wasm.wasm \
    cargo test --locked --all-targets --features pack-tools,abi
cargo package -p graphlaw
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --features pack-tools,abi
cargo check --lib --target wasm32-unknown-unknown
```

Two supply-chain gates run in CI (`.github/workflows/ci.yml`, jobs `cargo-deny` and
`cargo-audit`) and locally as:

```sh
cargo deny check          # advisories + licenses + bans + sources, per deny.toml
cargo audit               # RustSec advisory DB against Cargo.lock
```

Doc claims are gated too: `tests/docs_release_claims.rs` reads README.md and
`.github/workflows/release.yml` from disk and fails when the release-flow prose
drifts from what the workflow actually does. Run it with
`cargo test --test docs_release_claims`.

The `graphlaw-registry --check` line fails when the committed `registry/` files differ from what
`src/registry.rs` emits. The registry-vs-dispatch court (a test that parses the `"<op>" => ...`
arms of `dispatch` in `src/abi.rs` and compares them with the registry op list) runs inside
`cargo test --all-targets --all-features`; keep one op per `dispatch` arm line so it can parse.

Install targets first: `rustup target add wasm32-wasip1 wasm32-unknown-unknown`.

## Embedded DuckDB 2.0 Substrate

GraphLaw embeds `frozen-duckdb 2.0.2` only under the opt-in `duckdb` feature (OFF by default, so the
default build has no frozen-duckdb-sys/bindgen/clang-sys). `--all-features` still enables `duckdb`
(intended). Leak gate (each must exit 101):

```sh
for c in clang-sys bindgen frozen-duckdb-sys; do cargo tree --locked -p graphlaw -e normal,build -i $c; echo "$c rc=$?"; done
```

Engine suites below need `--features duckdb`. Prebuilt native binaries are cached automatically in `~/.frozen-duckdb/cache/` (e.g., `libduckdb_arm64.dylib` on macOS).
Run DuckDB-specific integration suites:
```sh
cargo test --features duckdb --test test_edge_sovereign_ingestion --test test_cold_chain_ocel --test test_parquet_and_builtin_eval
```

## WebAssembly module

The canonical relink recipe (`WASI_SDK_PATH` at the unpacked frozen-duckdb
cache SDK plus the in-tree wrap shim from `tests/fixtures/wasm-shim/`;
full command in `docs/WASM.md`) produces
`target/wasm32-wasip1/wasm/graphlaw_wasm.wasm` (the `wasm` member is version-pinned in
`wasm/Cargo.toml`; the same commit must carry `registry/ARTIFACTS.blake3` and
`priv/graphlaw.wasm.blake3` for any version bump). `tests/wasm_abi.rs` runs it in a real wasm runtime
when `GRAPHLAW_WASM` points at it. The `graphlaw` lib facade must also compile
for `wasm32-unknown-unknown` (no WASI imports allowed in the facade); the
artifact itself is WASI-only. Building `graphlaw` for WASI works directly from the
pinned sources: the WASI clock gate lives in the purrdf fork at the rev pinned in
`Cargo.toml`.

## WASM and dialect court suites

CI's `wasm-court` job (`.github/workflows/ci.yml`) runs, besides `wasm_abi`, these landed suites — each loud-skips with a counted
`[SKIP]` line if its subject is absent, never a silent pass:

```sh
for t in wasm_size_court abi_manifest_court abi_bounds_court \
         canonical_cross_dialect parse_refusal_court tier_court \
         parser_capability_probe wasm_native_differential; do
    cargo test --locked --test $t
done
```

`wasm_native_differential` additionally needs `GRAPHLAW_WASM` (or will build
the module once): it replays N >= 30 canonical, keyless/clockless cases both
natively (`graphlaw::abi::call`) and through the compiled module, asserting
raw-byte equality. The dialect-side courts (`tier_court`,
`parse_refusal_court`, `canonical_cross_dialect`, `parser_capability_probe`)
and `w3c_conformance` run with plain `cargo test --test <name>` — no env or
artifact needed. `w3c_conformance` drives the vendored W3C RDF 1.1 syntax
suites (Turtle, N-Triples, N-Quads) listed in `tests/w3c_manifest.rs`.

After adding or removing fixtures under `tests/fixtures/w3c/`, regenerate the
manifest (it is GENERATED; never edit `tests/w3c_manifest.rs` by hand):

```sh
scripts/gen_w3c_manifest.sh   # from repo root; rewrites tests/w3c_manifest.rs
```

The artifact size/header court is a shell script, not a cargo test:

```sh
scripts/wasm_audit.sh   # derives the version from wasm/Cargo.toml, checks
                        # \0asm header magic + 64 MiB sandbox-wall ceiling on the artifact
                        # at $GRAPHLAW_WASM or the default target path
```

Non-vacuity: `WASM_AUDIT_FATFIXTURE=<path>` points it at an oversized file
that MUST exit 1.

## Examples

`cargo build --examples --all-features` must stay green; each example in `examples/` must run.

## Registry regeneration

After any change to an op, field, dialect, limit or refusal code, edit `src/registry.rs` (never
the emitted files), then run:

```sh
cargo run --features abi --bin graphlaw-registry -- --write
cargo run --features abi --bin graphlaw-registry -- --check
```

Commit `registry/` with the source change. See `docs/capability-registry.md`.
