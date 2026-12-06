# LANES

Standing: UNVERIFIED

Lane partition for v26.12.1. File sets are disjoint. Coordinator owns `Cargo.toml`, git, and
every cargo/gate run; lanes cannot run cargo. Statuses are UNVERIFIED until filled from
`receipts/purrdf-5-1-0-release.md`.

| Lane | Area | Owned files | Gate | Status |
|---|---|---|---|---|
| L1 | purrdf 5.1.0 migration | `src/canon.rs`, `src/lib.rs` (`BACKEND_AUTHORITIES`) | `cargo check`, canon parity | UNVERIFIED |
| L2 | 25-op ABI expansion (14 -> 39; duckdb stays op-15) | `src/abi.rs`, `src/abi/ops/*` | `cargo test --lib registry` | UNVERIFIED |
| L3 | registry and digest regeneration | `registry/*`, `contracts/abi-manifest.json` (generated, never hand-patched) | registry sync flow | UNVERIFIED |
| L4 | partition pins | `courts/code-partition/*` (regenerated, not hand-edited) | partition court | UNVERIFIED |
| L5 | deny and publish dry-run | `deny.toml` | `cargo deny check`, `cargo publish --dry-run -p graphlaw` | UNVERIFIED |
| L6 | docs | `docs/jira/v26.12.1/` | file existence | UNVERIFIED |

## See Also

`INDEX.md` · `receipts/purrdf-5-1-0-release.md` · `../v26.11.30/LANES.md`
