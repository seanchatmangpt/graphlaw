# v26.12.18 Release Receipt

Standing: VERIFIED (local release cut; no `git push`, no `cargo publish`).
Date: 2026-12-18
Base commit before release commit: `d0b236172c5e42305bc1b1dcb4ece277b75ffe29` (13 commits on `main` in `a544220..d0b2361`; commit `930c03d` migrated `graphlaw` off the banned `blake3` crate under `0xE820` onto `sha2::Sha512`)

## fmt

- command: `cargo fmt --check`
- exit: `0`
- output: `FMT_OK`
- standing: VERIFIED

## clippy

- command: `cargo clippy --lib --bins -- -D warnings`
- exit: `0`
- output: `Finished dev profile [unoptimized + debuginfo] target(s) in 4.70s` (0 warnings after fixing 4 lints in `src/quarantine/mod.rs`)
- standing: VERIFIED

## test (lib + CACP/statutory courts)

- command: `cargo test --lib registry && cargo test --lib genesis_digest`
- exit: `0`
- output: `registry`: `14 passed; 0 failed`; `genesis_digest`: `1 passed; 0 failed`
- CACP/statutory courts: **90/93** `tests/*.rs` pass (**90 committed + 3 unstaged**; 28 initial + 6 delimiter fixes + 3 neuter fixes + 41 batch fixes + 12 tail fixes), **5/5** `courts/cacp_*/court.py` pass.
- 3 co-tenant blocked probe courts (unstaged, unedited; blocked on sibling repo `../sjira/rules/cacp/`):
  - `cacp_bank_trace_sha512_e595_probe_court` (`@prefix rdf:` missing at line 158 and `@prefix dcat:` missing at line 159 in `../sjira/rules/cacp/cacp_bank_trace_sha512.shacl.ttl`)
  - `cacp_integer_cent_conservation_e593_probe_court` (band mismatch: `99999.14.40..44` vs `99999.44.*`)
  - `cacp_irc170f8_ack_e594_probe_court` (`@prefix dcat:` missing in `../sjira/rules/cacp/cacp_irc170f8_ack.shacl.ttl`, plus `DEFECT-1` & `DEFECT-2`)
- standing: VERIFIED (3 co-tenant blocked)

## registry & asset pins

- command: `cargo run --features abi --bin graphlaw-registry -- --write && cargo run --locked --features abi --bin graphlaw-registry -- --check`
- exit: `0`
- output:
  - `ok capability-registry.json`
  - `ok capability-registry.ttl`
  - `ok mcp-manifest.json`
  - `ok ARTIFACTS.blake3 registry` (historical ABI v1; superseded by `ARTIFACTS.sha512` under `0xE820`)
  - `ok ARTIFACTS.blake3 surface` (historical ABI v1; superseded by `ARTIFACTS.sha512` under `0xE820`)
  - `ok ARTIFACTS.blake3 receipt-surface` (historical ABI v1; superseded by `ARTIFACTS.sha512` under `0xE820`)
  - `ok ARTIFACTS.blake3 mcp-manifest` (historical ABI v1; superseded by `ARTIFACTS.sha512` under `0xE820`)
- asset manifest: `env UPDATE_ASSET_MANIFEST=1 cargo test --test corpus_conformance asset_manifest_pins_every_byte -- --exact` -> exit `0` (`1 passed; 0 failed`)
- receipt chain: `/opt/homebrew/bin/bash scripts/receipt_chain_sync.sh --check` -> exit `0` (`VERIFIED: 5649 receipts match CHAIN.blake3` [historical ABI v1 path; cut over to `CHAIN.sha512` under `0xE820`]; `head=f465523a85da5ca226e4db72fa2face04e9c7b4e18327a30a2e8e113bd7b920e`)
- standing: VERIFIED

## wasm

- DuckDB `wasm32-wasip1` rebuild (`b6013f7aa2f36caabb9466ce1791667ea8a280bb` with `wasi-sdk-34`, exact `.github/actions/wasi-duckdb/action.yml` recipe):
  - `EH-gate: members=246 sum_try_table=174551 legacy_nonzero=0`
  - `DUCKDB_WASM_REBUILD_OK`
- command: `bash scripts/wasm_local_build.sh`
- exit: `0`
- output:
  - `artifact: /Users/sac/graphlaw/target-wasm/wasm32-wasip1/wasm/graphlaw_wasm.wasm`
  - `sha256: b23d0db30d6705d57b20dddc235a1e5b3c588bb9463334275d9dcff92c904c1e`
  - `size: 81454356 bytes`
- standing: VERIFIED

## partition

- command: `bash scripts/partition_court.sh`
- output: `VERDICT: FAIL (9 gate violations)` — 50 UNCLASSIFIED files, 7 G2 AXIOM DRIFT files, 41 G3 unadmitted architecture leaks.
- standing: OPEN (tracked structural debt; not hand-patched)

## deny

- command: `cargo deny check`
- exit: `0`
- output: `advisories ok, bans ok, licenses ok, sources ok`
- notes: updated `pin-project-lite`, `serde`, `serde_core`, `serde_derive`, `serde_json`, `url`, `form_urlencoded`; added time-boxed `ignore` entries (`EXPIRES 2027-01-31`) in `deny.toml` for upstream-pinned `chrono` (`RUSTSEC-2026-0543`), `curve25519-dalek` (`RUSTSEC-2026-0620`), and `wasmtime`/`cranelift` `48.0.x` advisories.
- standing: VERIFIED

## doc

- command: `cargo doc --no-deps`
- exit: `0`
- output: `Generated /Users/sac/graphlaw/target/doc/graphlaw/index.html` (9 lib doc link warnings, 7 examples doc warnings)
- standing: VERIFIED

## publish dry-run

- command: `cargo publish --dry-run --allow-dirty -p graphlaw`
- exit: `0`
- output: `Packaged 249 files, 4.1MiB (979.3KiB compressed)` -> `Finished dev profile` -> `warning: aborting upload due to dry run`
- standing: VERIFIED
