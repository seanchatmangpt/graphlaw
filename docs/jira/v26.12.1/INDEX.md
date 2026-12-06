# INDEX

Standing: UNVERIFIED

Index of v26.12.1 requirements. Milestone: purrdf 5.1.0 migration (git fork rev 2223f89 to
crates.io purrdf 5.1.0) plus 25-op ABI expansion (registry 14 -> 39 ops, ABI digest bump;
duckdb stays op-15). Every status below is UNVERIFIED until the coordinator fills
`receipts/purrdf-5-1-0-release.md` from real runs (sha == HEAD, command, un-piped exit, output).
Lane ownership: `LANES.md`.

## Requirements

| ID | Requirement | Gate command | Owning lane | Status |
|---|---|---|---|---|
| R-1 | purrdf 5.1.0 from crates.io, no git source | `cargo check` | L1 migration | UNVERIFIED |
| R-2 | canon parity: `src/canon.rs` rdfc12 Sha256 pin matches pre-migration receipt hashes | `cargo test` (canon courts) | L1 migration | UNVERIFIED |
| R-3 | `BACKEND_AUTHORITIES` revisions '5.1.0' in `src/lib.rs` | `cargo test` | L1 migration | UNVERIFIED |
| R-4 | 25 new ops: registry 14 -> 39 | `cargo test --lib registry` | L2 ops | UNVERIFIED |
| R-5 | duckdb stays op-15 (no renumber) | `cargo test --lib registry` | L2 ops | UNVERIFIED |
| R-6 | ABI digest bump; `contracts/abi-manifest.json`, `registry/*` regenerated, never hand-patched | registry sync flow | L3 registry | UNVERIFIED |
| R-7 | code-partition pins current | partition court (`courts/code-partition/*`) | coordinator | UNVERIFIED |

## Release gates

| Gate | Command | Owner | Status |
|---|---|---|---|
| fmt | `cargo fmt --check` | coordinator | UNVERIFIED |
| clippy | `cargo clippy --all-targets -- -D warnings` | coordinator | UNVERIFIED |
| test | `cargo test` | coordinator | UNVERIFIED |
| registry | registry sync flow + `scripts/regen_pins.sh --check` | coordinator | UNVERIFIED |
| wasm | `cargo build -p graphlaw-wasm --target wasm32-wasip1 --profile wasm` | coordinator | UNVERIFIED |
| partition | code-partition court | coordinator | UNVERIFIED |
| deny | `cargo deny check` | coordinator | UNVERIFIED |
| doc | `cargo doc --no-deps` | coordinator | UNVERIFIED |
| publish dry-run | `cargo publish --dry-run -p graphlaw` (target: 100% success, zero warnings) | coordinator | UNVERIFIED |

## See Also

`LANES.md` · `receipts/purrdf-5-1-0-release.md` · `../v26.11.30/INDEX.md`
