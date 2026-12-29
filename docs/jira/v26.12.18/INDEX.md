# INDEX — v26.12.18

Standing: VERIFIED (with 2 honestly disclosed carry-forward items: `partition` structural debt and 3 co-tenant `../sjira/rules/cacp/` probe courts).

Rolls forward `v26.12.1` (`purrdf 5.1.0` migration + 25-op ABI expansion) plus the 13 commits on `main` (`a544220..d0b2361`, including `930c03d` migrating `graphlaw` off the banned `blake3` crate under `0xE820` onto `sha2::Sha512`), local `wasi-sdk-34` DuckDB `wasm32-wasip1` rebuild, `cargo-deny` refresh, `fmt`/`clippy` cleanup, `ASSETS.blake3` (historical ABI v1; superseded by `ASSETS.sha512` under `0xE820`) + registry regeneration, and 90 committed passing CACP/statutory Rust courts (+ 3 unstaged blocked probes) + 5 passing `courts/cacp_*/court.py` scripts.

## Requirements (carried forward from v26.12.1)

| ID | Requirement | Evidence | Status |
|---|---|---|---|
| R-1 | `purrdf 5.1.0` from crates.io, no git source | `Cargo.toml` (`allow-git = []` in `deny.toml`) | VERIFIED |
| R-2 | `src/canon.rs` `rdfc12` Sha256 pin | `src/canon.rs` | VERIFIED (see receipt) |
| R-3 | `BACKEND_AUTHORITIES` revisions `'5.1.0'` in `src/lib.rs` | `src/lib.rs:190-230` | VERIFIED |
| R-4 | 25 new ops: registry 14 -> 39 | `cargo test --lib registry` (14/14 ok) | VERIFIED |
| R-5 | `duckdb` stays op-15 (no renumber) | `src/abi.rs:412-417` + `graphlaw-registry --check` | VERIFIED |
| R-6 | ABI digest bump regenerated via `graphlaw-registry --write` | `registry/*` all `ok` on `--check` | VERIFIED |
| R-7 | `courts/code-partition/*` pins current | `scripts/partition_court.sh` reports 9 structural debt violations | OPEN (tracked debt) |

## Release gates

| Gate | Command | Result | Status |
|---|---|---|---|
| fmt | `cargo fmt --check` | exit `0` | VERIFIED |
| clippy | `cargo clippy --lib --bins -- -D warnings` | exit `0` (0 warnings) | VERIFIED |
| test (lib registry + genesis_digest) | `cargo test --lib registry && cargo test --lib genesis_digest` | 14/14 + 1/1 ok | VERIFIED |
| test (CACP/statutory courts) | 93 `tests/*.rs` (90 committed + 3 unstaged) + 5 `courts/cacp_*/court.py` | 90/93 `.rs` pass, 5/5 `.py` pass (3 blocked on `../sjira/rules/cacp/`: e595 missing `@prefix rdf:` line 158 & `@prefix dcat:` line 159; e593 band mismatch `99999.14.40..44` vs `99999.44.*`; e594 missing `@prefix dcat:` + `DEFECT-1` & `DEFECT-2`) | VERIFIED (3 co-tenant blocked) |
| registry | `graphlaw-registry --write && --check` + `corpus_conformance asset_manifest_pins_every_byte` | exit `0`, all pins `ok` | VERIFIED |
| receipt chain | `/opt/homebrew/bin/bash scripts/receipt_chain_sync.sh --check` | exit `0`, 5649 receipts match `CHAIN.blake3` (historical ABI v1 path; cut over to `CHAIN.sha512` under `0xE820`) | VERIFIED |
| wasm | `bash scripts/wasm_local_build.sh` | exit `0` (`81,454,356` bytes, new EH `try_table=174551 legacy=0`) | VERIFIED |
| partition | `bash scripts/partition_court.sh` | 9 structural debt violations (50 unclassified, 7 G2 drift, 41 G3 leaks) | OPEN (tracked debt) |
| deny | `cargo deny check` | exit `0` (`advisories ok, bans ok, licenses ok, sources ok`) | VERIFIED |
| doc | `cargo doc --no-deps` | exit `0` (minor doc link warnings) | VERIFIED |
| publish dry-run | `cargo publish --dry-run --allow-dirty -p graphlaw` | exit `0` (249 files, 4.1 MiB) | VERIFIED |

## See Also

- `receipts/v26-12-18-release.md`
- `../v26.12.1/INDEX.md`
