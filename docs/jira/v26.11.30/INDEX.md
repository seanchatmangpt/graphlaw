# INDEX

Standing: UNVERIFIED

Index of v26.11.30 requirements (source: `ARD-PRD.md`). Every row stays `open` until the
coordinator fills it from a real gate run whose receipt embeds `sha == HEAD`, the command, and
its un-piped exit code. Lane receipts live in `receipts/lane-NN.md`. Lane ownership: `LANES.md`.

## Product requirements

| ID | Gate command | Owning lane | Status |
|---|---|---|---|
| PRD-1 | `cargo test --test ddl_pddl_court` | L2 pddl (fixtures L15, refusals L16) | open |
| PRD-2 | `cargo test --test ddl_hddl_court` | L3 hddl | open |
| PRD-3 | `cargo test --test ddl_rddl_court` | L4 rddl | open |
| PRD-4 | `cargo test --test ddl_powl_court` | L5 powl | open |
| PRD-5 | `cargo test --test ddl_storage_court` | L7 duckdb+storage court (L6 postgres, L8 arrow) | open |
| PRD-6 | `cargo test --test ddl_cross_identity_court` | L9 cross-identity | open |
| PRD-7 | `cargo test --test ddl_direct_mapping_court` | L10 direct-mapping | open |
| PRD-8 | `cargo test --test ddl_closure_pruning_court` | L11 closure | open |
| PRD-9 | `cargo test --test ddl_receipt_court` | L12 receipt | open |

## Architecture requirements

| ID | Gate command | Owning lane | Status |
|---|---|---|---|
| ARD-1 Determinism | `cargo test --test ddl_receipt_court` (replay byte-identical) | L12 receipt | open |
| ARD-2 Generator-owned outputs | `cargo test --test ddl_pddl_court` (pack render path) | L14 ggen pack | open |
| ARD-3 Single source | `cargo test --test ddl_cross_identity_court` | L13 ontology | open |
| ARD-4 Typed refusal | `cargo test --lib` (refusal module) plus `docs/refusals.md` diff | L16 refusals | open |
| ARD-5 No target gating | `cargo check` (no `cfg(target_arch)` / `duckdb` feature in `src/ddl/`) | L18 skeptic | open |
| ARD-6 Budgets | `cargo test --test ddl_closure_pruning_court` (ResourceLimit case) | L11 closure | open |
| ARD-7 Prior art first | per-court named parser/solver (see PRD-1..4 courts) | L2-L5 | open |
| ARD-8 Chicago testing | `bash scripts/mutation_court.sh` (each emitter mutation flips its court) | L19 mutation script | open |

## Release gate

| Gate | Command | Owning lane | Status |
|---|---|---|---|
| Host dialects 25/25 | `bash scripts/host_dialect_gate.sh` | coordinator | open |
| All ddl courts | `cargo test --test 'ddl_*'` (each exit 0) | coordinator | open |
| Full suite | `cargo test` | coordinator | open |
| Emitter mutation flips court | `bash scripts/mutation_court.sh` | L19 mutation script | open |
| Docs | `docs/reference/` ddl entries | L20 docs | open |

## See Also

`ARD-PRD.md` · `LANES.md` · `docs/refusals.md`
