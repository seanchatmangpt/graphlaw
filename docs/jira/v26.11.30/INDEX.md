# INDEX

Standing: PARTIAL

Index of v26.11.30 requirements (source: `ARD-PRD.md`). Statuses are quoted from
`receipts/omnibus-gates.md` (gates at HEAD `f3ea5580fec2737b1a8489647ae216ef9f7939f0`,
un-piped exit codes). PASS only where that receipt shows the court's step rc=0; otherwise
PARTIAL / UNVERIFIED / OPEN. Wasm typecheck was SKIPPED (WASI_SDK_PATH absent). Lane receipts
live in `receipts/lane-NN.md`. Lane ownership: `LANES.md`. Validator lines name the tool the
court source references (`tests/ddl_*_court.rs`); "none named" means the court source references
no external validator.

## Product requirements

| ID | Gate command | Owning lane | Status |
|---|---|---|---|
| PRD-1 | `cargo test --test ddl_pddl_court` | L2 pddl (fixtures L15, refusals L16) | PASS (`step ddl_pddl_court rc=0`) |
| PRD-2 | `cargo test --test ddl_hddl_court` | L3 hddl | PASS (`step ddl_hddl_court rc=0`) |
| PRD-3 | `cargo test --test ddl_rddl_court` | L4 rddl | PASS (`step ddl_rddl_court rc=0`) |
| PRD-4 | `cargo test --test ddl_powl_court` | L5 powl | PASS (`step ddl_powl_court rc=0`) |
| PRD-5 | `cargo test --test ddl_storage_court` | L7 duckdb+storage court (L6 postgres, L8 arrow) | PASS (`step ddl_storage_court rc=0`; also `ddl_postgres_court`, `ddl_arrow_court` rc=0) |
| PRD-6 | `cargo test --test ddl_cross_identity_court` | L9 cross-identity | PASS (`step ddl_cross_identity_court rc=0`) |
| PRD-7 | `cargo test --test ddl_direct_mapping_court` | L10 direct-mapping | PASS (`step ddl_direct_mapping_court rc=0`) |
| PRD-8 | `cargo test --test ddl_closure_pruning_court` | L11 closure | PASS (`step ddl_closure_pruning_court rc=0`) |
| PRD-9 | `cargo test --test ddl_receipt_court` | L12 receipt | PASS (`step ddl_receipt_court rc=0`) |

Validators:

- PRD-1: ferroplan.
- PRD-2: ferroplan.
- PRD-3: pyRDDLGym.
- PRD-4: pm4py.
- PRD-5: frozen-duckdb (`GraphLawDuckDB`).
- PRD-6: none named (court source references Arrow only).
- PRD-7: none named.
- PRD-8: none named.
- PRD-9: none named.

## Architecture requirements

| ID | Gate command | Owning lane | Status |
|---|---|---|---|
| ARD-1 Determinism | `cargo test --test ddl_receipt_court` (replay byte-identical) | L12 receipt | PASS (`step ddl_receipt_court rc=0`) |
| ARD-2 Generator-owned outputs | `cargo test --test ddl_pddl_court` (pack render path) | L14 ggen pack | PARTIAL (pack renders byte-identical: `ddl_ggen_pack_court rc=0`; emitters remain Rust) |
| ARD-3 Single source | `cargo test --test ddl_cross_identity_court` | L13 ontology | PARTIAL (`ddl_cross_identity_court rc=0`, `ddl_ggen_pack_court rc=0`; emitters remain Rust) |
| ARD-4 Typed refusal | `cargo test --lib` (refusal module) plus `docs/refusals.md` diff | L16 refusals | PARTIAL (`step ddl_refusal_court rc=0`; `cargo test --lib` not in receipt) |
| ARD-5 No target gating | `cargo check` (no `cfg(target_arch)` / `duckdb` feature in `src/ddl/`) | L18 skeptic | PARTIAL (`step check_tests rc=0`; `wasm_typecheck rc=SKIP`) |
| ARD-6 Budgets | `cargo test --test ddl_budget_court` (target; supersedes closure-pruning ResourceLimit case) | L11 closure | PASS (`step ddl_budget_court rc=0` at fb32e8e2b72fa30437631fc1a5f1bb1d433fb090; receipts/omnibus-gates.md) |
| ARD-7 Prior art first | per-court named parser/solver (see PRD-1..4 courts) | L2-L5 | PARTIAL (pddl/hddl/rddl/powl courts rc=0; validators ferroplan, pyRDDLGym, pm4py) |
| ARD-8 Chicago testing | `bash scripts/mutation_court.sh` (each emitter mutation flips its court) | L19 mutation script | UNVERIFIED (not run in receipt) |

Validators:

- ARD-1: none named.
- ARD-2: ggen.
- ARD-3: none named (ggen pack court rc=0).
- ARD-4: none named.
- ARD-5: none (compile gate only).
- ARD-6: none (in-court Model over `MAX_EMIT_WORK_ITEMS`; no external validator needed).
- ARD-7: ferroplan, pyRDDLGym, pm4py.
- ARD-8: none (mutation court not run); frozen-duckdb is the Chicago collaborator in storage/postgres courts.

## Release gate

| Gate | Command | Owning lane | Status |
|---|---|---|---|
| Host dialects 25/25 | `bash scripts/host_dialect_gate.sh` | coordinator | PASS (exit 0, 25 steps rc=0) |
| All ddl courts | `bash scripts/ddl_court.sh` | coordinator | PASS (exit 0, every court step rc=0; wasm_typecheck SKIP) |
| Wasm typecheck | `cargo build -p graphlaw-wasm` | coordinator | UNVERIFIED (SKIP: WASI_SDK_PATH absent) |
| Publish dry run | `cargo publish --dry-run --allow-dirty -p graphlaw` | coordinator | REFUSED by design (exit 101; `purrdf` git-sourced) |
| Full suite | `cargo test` | coordinator | UNVERIFIED (not in receipt) |
| Emitter mutation flips court | `bash scripts/mutation_court.sh` | L19 mutation script | UNVERIFIED (not in receipt) |
| Docs | `docs/reference/` ddl entries | L20 docs | UNVERIFIED (not in receipt) |

Validators:

- Host dialects: none named (host dialect courts).
- All ddl courts: ferroplan, pyRDDLGym, pm4py, frozen-duckdb, ggen (per court rows above).
- Wasm, publish, full suite, mutation, docs: none (not run or refused).

## See Also

`ARD-PRD.md` · `LANES.md` · `receipts/omnibus-gates.md` · `docs/refusals.md`
