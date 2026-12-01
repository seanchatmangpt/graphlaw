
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
