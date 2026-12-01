# Security Policy

## Supported versions

| version | supported |
|---|---|
| 26.11.25 (current workspace release line) | yes — the current workspace release line on `main` |
| 26.10.28 | prior workspace version; fixed forward on `main`, no per-version patches |
| 26.10.22 – 26.10.26 | prior workspace versions; fixed forward on `main`, no per-version patches |
| 26.10.14 – 26.10.21 | intermediate workspace versions; fixed forward on `main`, no per-version patches |
| v26.10.13 and earlier published releases / crates | no |
| `main` (development) | fixes land on `main` only; no backports, no LTS branches |
| all earlier published releases | no |

There is no long-term-support policy: only the current release line receives security
fixes, and `main` is fixed forward. The version string is gated to the workspace version
(`tests/docs_release_claims.rs::doc_version_lines_match_workspace_version`), so this table
moves with every workspace bump; published artifacts may lag the workspace line (the npm package
is still at 26.10.14, see README "Publish state"; graphlaw does not publish to crates.io — this
note is refreshed at publish time, not per-commit). Pin your own dependency versions accordingly.

## Reporting a vulnerability

Use GitHub private vulnerability reporting on `seanchatmangpt/graphlaw` (Security tab, "Report a
vulnerability"). Do not open a public issue for an undisclosed vulnerability.

## Scope

In scope: untrusted plan, policy, and JSON ABI input; receipt forgery; resource exhaustion
(memory, CPU, unbounded loops); egress via `COPY ... TO` and `ATTACH`; sandbox escapes from
the EH host (see "EH host sandbox" below). Vulnerabilities in PurRDF, purrdf-n3, or DuckDB
(`frozen-duckdb`) themselves belong upstream.

Egress specifics in scope:

- `COPY ... TO` writes whatever path the admitted statement names, as the host process user.
  If your process can write a path, so can an admitted COPY. Treat the statement graph as
  the egress authority.
- Scalar-fallback COPY: a `sql:CopyStatement` with no `sql:copyOperation` renders a
  hardcoded destination `/tmp/graphlaw-rdf-<table>.csv` (the scalar `"CopyStatement"` render
  arm in `src/sql_ast.rs`). That
  path is NOT covered by any attach allowlist and is written without a witness digest on the
  receipt. It is a known, lawful egress hole; prefer the expression form
  (`docs/how-to/egress-and-attach-policy.md`, "Scalar-fallback caveat").
- Native path policy (host library only): view globs, COPY targets, file-reading function
  paths, replacement-scan literals and `EXPORT`/`IMPORT DATABASE` paths are checked against
  `GRAPHLAW_ATTACH_ROOTS`. `LOAD` / `INSTALL` quoted literals are checked the same way
  (`src/duckdb_op.rs`, `enforce_copy_policy_with`) unless they are a bare extension name
  (no `/`, `\`, `..`, `:`, no leading `.`) or, after `INSTALL .. FROM`, one of `core`,
  `core_nightly`, `community`; the full list is in
  `docs/how-to/egress-and-attach-policy.md`, "Path policy". On wasm32 that path admission is
  a no-op and only ATTACH is refused (see "EH host sandbox").

## Known limits (as of 2026-11-26, v26.11.25; fixes are in CHANGELOG.md "Security")

- Plain receipts (`receipt::record` / `receipt::require`) prove presence only: a receipt is a
  content-addressed record, and anyone who can write a state can record one. Authenticated use needs
  the signed API: Ed25519 attestations (`attest`), `receipt::require_signed` /
  `Step::RequireSignedReceipt`, signed leases judged against a verifier-supplied `Clock`, and the
  `graphlaw-verify` binary. Key custody, distribution and revocation are outside the library.
- The wasm ABI has no signing op; hosts issue and sign leases and receipts natively. A request that
  sets `unverified_lease: true` opts out of lease signature checks and is not authenticated.
- Resource caps exist on the JSON ABI: `abi::call` checks `MAX_REQUEST_BYTES` (16 MiB,
  `src/abi.rs`), `MAX_JSON_DEPTH` (64) and `MAX_NUMBER_DIGITS` (64) before parsing
  (`abi::call`, checked in that order). DuckDB op caps (`src/duckdb_op.rs`):
  `DUCKDB_MEMORY_LIMIT` 32MiB, `DUCKDB_THREADS` 1, `MAX_CHUNK_ROWS` 10,000,
  `MAX_CHUNK_BYTES` 16 MiB, `MAX_CURSORS` 64, `MAX_RETAINED_ROWS` 1,000,000,
  `MAX_EXEC_ROWS` 100,000, `MAX_VIEWS` 64, `MAX_SESSIONS` 16 native / 2 wasm32
  (per-connection memory limit 32 MiB native, 10 MiB wasm32 via `conn_memory_limit_mib`). Other native Rust entry points that bypass `abi::call` do not go
  through these checks; whether any other native API enforces its own caps is UNVERIFIED.

## EH host sandbox (`graphlaw-run-eh`, wasmtime 48)

What the bundled EH runner (`src/bin/graphlaw_run_eh.rs`, feature `runner-eh`) does provide:

- Import allowlist is fail-closed: any import outside `wasi_snapshot_preview1` refuses
  instantiation (`src/bin/graphlaw_run_eh.rs:345-354`). No raw host functions, no
  custom-import surface.
- No filesystem access by default: the WASI context never preopens a directory
  (no `preopen_dir` call in the runner). An in-sandbox COPY/ATTACH cannot reach the host
  filesystem unless YOU preopen a directory in your own host embedding.
- Request-size wall: requests above `WALL_BYTES` (64 MiB,
  `src/bin/graphlaw_run_eh.rs:37`) are rejected before `gl_alloc`.
- Frame bound: a frame whose 4-byte length prefix exceeds
  `graphlaw::abi::MAX_REQUEST_BYTES` is refused with exit 92 before any body
  allocation (`read_frame`; court `tests/wasm_frame_bound_court.rs` 8/0 —
  at-cap admitted, cap+1 → 92, 0xFFFFFFFF → 92 pre-body, zero-len → 0;
  `docs/reference/wasm-gap-register.md` G4 CLOSED, 03:20 flip log).
- Sterile environment: the WASI context is built with no `inherit_env` /
  `env` / `envs` call at all — the guest environment is empty, so no host
  variable (keys, tokens, paths) reaches the module
  (`src/bin/graphlaw_run_eh.rs:355-363`; court
  `tests/wasm_env_isolation_court.rs` 3/0 with a positive-control leg,
  gap-register 03:20 entry).
- Fuel metering: every guest request runs under a 100,000,000,000-unit
  wasmtime fuel budget (`FUEL_PER_REQUEST`,
  `src/bin/graphlaw_run_eh.rs:48`); exhaustion is a typed exit 98, never a
  raw trap or an unbounded hang. The budget was calibrated against the
  pinned artifact on a red→red→green ladder (10M red, 1B red, 100B green;
  `git history, `receipts/2026-10-24-fuel-calibration.md` removed from the tree).

### Imported WASI capability inventory

The shipped artifact (`priv/graphlaw.wasm`, b3sum
`66369e37ad71d8c19817951565aad669379aa9b97ef5dacf7dda403f304cb117`,
62,909,469 B — the live pin) imports 28 functions, all
`wasi_snapshot_preview1`. Import inventory witnessed with
`wasm-objdump -x priv/graphlaw.wasm` on 2026-11-25 (`Import[28]`; all 28
names below match the section at that witness; re-witness against the
62,909,469 B pin is pending, UNVERIFIED until re-run):

`random_get`, `environ_get`, `environ_sizes_get`, `clock_time_get`,
`fd_close`, `fd_datasync`, `fd_fdstat_get`, `fd_fdstat_set_flags`,
`fd_filestat_get`, `fd_filestat_set_size`, `fd_pread`,
`fd_prestat_get`, `fd_prestat_dir_name`, `fd_pwrite`, `fd_read`,
`fd_readdir`, `fd_seek`, `fd_write`, `path_create_directory`,
`path_filestat_get`, `path_open`, `path_readlink`,
`path_remove_directory`, `path_rename`, `path_unlink_file`,
`poll_oneoff`, `proc_exit`, `sched_yield`.

The file-descriptor and `path_*` imports are the full ambient file-I/O
surface (open, read, write, seek, rename, unlink, directory create/
remove/readdir), and `environ_get` reads the host environment. This is
what the module is *capable of requesting* from any host; the EH
runner's zero-preopen posture is the containment — with no preopened
directory, `path_open` and the fd calls have no reachable filesystem
root, and the import allowlist still fail-closes anything outside
`wasi_snapshot_preview1`. Hosts that preopen a directory (or inherit
the env) grant exactly these calls real reach.

What it does NOT provide — do not over-assume:

- Wall-clock bound is opt-in. The runner spawns an epoch `Watchdog` thread that calls
  `Engine::increment_epoch` every `WATCHDOG_INTERVAL` (50 ms) and re-arms
  `store.set_epoch_deadline` each request. The default `EPOCH_TICKS` is 1,000,000,000
  (about 1.6 years), so the deadline is effectively disarmed unless you pass
  `--epoch-ticks N` (N > 0); a guest that stalls past N ticks traps `Interrupt` and the
  runner exits 99 (`RunError::EpochExpired`). Fuel (above) is the always-on CPU bound.
- wasm32 path policy: inside the module `enforce_attach_policy` refuses every ATTACH
  unconditionally (`enforce_policy_wasm_branch`; multi-statement input is refused first).
  The env is not read, so `GRAPHLAW_ATTACH_ROOTS` is irrelevant on wasm32. View-glob and
  COPY path admission (`enforce_path_policy`) is a no-op on wasm32; containment of those
  relies on the empty WASI preopen, not on a policy check.
- NO linear-memory ceiling is enforced on the store. `WALL_BYTES` caps the request frame,
  not guest heap growth; the module was only measured against a 64 MiB wall
  (`docs/WASM.md`, "smalt sandbox spec"). Do not feed it adversarial inputs expecting an
  OOM trap.
- `GRAPHLAW_ATTACH_ROOTS` is a NATIVE host-library control: `enforce_attach_policy` reads it
  only on non-wasm32 builds of `src/duckdb_op.rs`. It is never read inside the wasm
  module; if you preopen a directory into the guest, no allowlist follows it in.
- Stdio is inherited (`inherit_stdio`): the guest can write to the runner's stdout/stderr.

## Disclosure timeline (target, not a promise)

- Acknowledgement: target 7 days.
- Triage and severity: target 14 days.
- Fix and coordinated disclosure: target 90 days.
