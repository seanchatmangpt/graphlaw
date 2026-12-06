
## v26.11.30 full `cargo test` needs disk (operator approval to delete build scratch)

- Purpose: release gate item 4 (full workspace `cargo test`). A full debug run needs ~40G of
  target dir; the volume holds 20G free (98% used), so `/tmp/shard-test.sh` refuses every shard
  (`DISK-REFUSED`, CLAUDE.md disk rule: under 20G free).
- Command (operator, after freeing space, e.g. removing stale `/Users/sac/graphlaw/target`
  (7.3G) and thinning snapshots): `rm -rf /Users/sac/graphlaw/target && tmutil thinlocalsnapshots / 30000000000 4 && /tmp/shard-test.sh`
  (script deletes its own `target-shard` between shards; results in `/tmp/shard/summary`).
- Expected result: every shard `rc=0`; known pre-existing failures are wasm-gated courts that
  panic `GRAPHLAW-WASM-BUILD-FAILED (BLOCKED-WASI-SDK ...)` until the wasm link is fixed.
- Rollback: none needed (build scratch only; `cargo` regenerates `target/`).
- [ ] done

## purrdf 5.1.0 migration: local wasm link and operator-only pins (2026-12-01)

- Purpose: wasm artifact (`GRAPHLAW_WASM`) for wasm courts and the wasm pin row. `graphlaw-wasm`
  compiles for wasm32-wasip1 but the local link fails with `undefined symbol:
  _Unwind_GetWasmLPadContext` / `__gxx_wasm_personality_v0` from `libfrozen_duckdb_sys`
  (wasi-sdk-34 at `/Users/sac/wasi-sdks/wasi-sdk-34`; adding sysroot `eh/libc++abi.a` and
  `eh/libunwind.a` did not resolve it). CI links with `/opt/wasi-sdk` (wasi-sdk 34).
- Command (operator or CI): `bash scripts/wasm_local_build.sh`; expected `artifact:` line and
  rc=0, then `GRAPHLAW_WASM=<artifact> cargo test --features abi --test wasm_datalog_court`.
- Rollback: none (build scratch in `target-wasm`).
- [ ] done

## purrdf 5.1.0 migration: partition court re-pin for `src/n3_engine/*` (operator receipt)

- Purpose: `bash scripts/partition_court.sh` G1 fails on 13 unclassified `src/n3_engine/*.rs`.
  Re-pinning `courts/code-partition/{manifest.json,axioms.blake3,axioms.blake3.next}` is an
  operator-receipted step (LITHO pin-file rule); classification of each file is the operator's.
- Command: classify the files in `manifest.json` (python snippet in the v26.11.30 receipt notes),
  then `bash scripts/partition_court.sh; echo exit=$?`; expected `VERDICT: PASS`.
- Rollback: `git checkout -- courts/code-partition/`.
- [ ] done

## purrdf 5.1.0 migration: python validators for env-gated courts

- Purpose: `ddl_powl_court`, `ddl_rddl_court` (venv) and `ocel_export_court`,
  `strata_gate_differential`, `refusal_crosswalk_differential` (bare `python3`) need pm4py,
  pyRDDLGym and rdflib; none installed.
- Command: `cd /Users/sac/graphlaw && bash scripts/ddl_validators_setup.sh && uv pip install --python "$HOME/.cache/graphlaw-validators/venv/bin/python" rdflib` then run the courts with
  `PATH="$HOME/.cache/graphlaw-validators/venv/bin:$PATH"`.
- Expected: courts execute instead of `BLOCKED(validator)`/missing-package failure.
- Rollback: `rm -rf ~/.cache/graphlaw-validators`.
- [ ] done
