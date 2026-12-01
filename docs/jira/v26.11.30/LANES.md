# LANES

Standing: PARTIAL

20-lane partition for v26.11.30. File sets are disjoint. Coordinator owns `Cargo.toml`,
`src/ddl/mod.rs`, `src/ddl/model.rs`, and git. Lanes cannot run cargo; the coordinator runs
every gate. Status is quoted from `receipts/omnibus-gates.md` (HEAD
`f3ea5580fec2737b1a8489647ae216ef9f7939f0`): PASS only where that receipt shows the lane's court
step rc=0; otherwise PARTIAL / UNVERIFIED. Wasm typecheck SKIPPED (WASI_SDK_PATH absent).

| Lane | Area | Owned files | Gate | Receipt | Status | Validator |
|---|---|---|---|---|---|---|
| L1 | extract | `src/ddl/extract.rs` | compile via coordinator | `receipts/lane-01.md` | PASS (`ddl_extract_court rc=0`) | none named |
| L2 | pddl | `src/ddl/pddl.rs`, `tests/ddl_pddl_court.rs` | `cargo test --test ddl_pddl_court` | `receipts/lane-02.md` | PASS (`ddl_pddl_court rc=0`) | ferroplan |
| L3 | hddl | `src/ddl/hddl.rs`, `tests/ddl_hddl_court.rs` | `cargo test --test ddl_hddl_court` | `receipts/lane-03.md` | PASS (`ddl_hddl_court rc=0`) | ferroplan |
| L4 | rddl | `src/ddl/rddl.rs`, `tests/ddl_rddl_court.rs` | `cargo test --test ddl_rddl_court` | `receipts/lane-04.md` | PASS (`ddl_rddl_court rc=0`) | pyRDDLGym |
| L5 | powl | `src/ddl/powl.rs`, `tests/ddl_powl_court.rs` | `cargo test --test ddl_powl_court` | `receipts/lane-05.md` | PASS (`ddl_powl_court rc=0`) | pm4py |
| L6 | postgres | `src/ddl/storage_sql.rs` | compile via coordinator; court in L7 | `receipts/lane-06.md` | PASS (`ddl_postgres_court rc=0`) | frozen-duckdb |
| L7 | duckdb + storage court | `src/ddl/storage_duckdb.rs`, `tests/ddl_storage_court.rs` | `cargo test --test ddl_storage_court` | `receipts/lane-07.md` | PASS (`ddl_storage_court rc=0`) | frozen-duckdb |
| L8 | arrow | `src/ddl/arrow_schema.rs` | compile via coordinator; court in L7 | `receipts/lane-08.md` | PASS (`ddl_arrow_court rc=0`) | none named |
| L9 | cross-identity | `src/ddl/cross_identity.rs`, `tests/ddl_cross_identity_court.rs` | `cargo test --test ddl_cross_identity_court` | `receipts/lane-09.md` | PASS (`ddl_cross_identity_court rc=0`) | none named |
| L10 | direct-mapping | `src/ddl/direct_mapping.rs`, `tests/ddl_direct_mapping_court.rs` | `cargo test --test ddl_direct_mapping_court` | `receipts/lane-10.md` | PASS (`ddl_direct_mapping_court rc=0`) | none named |
| L11 | closure | `src/ddl/closure.rs`, `tests/ddl_closure_pruning_court.rs` | `cargo test --test ddl_closure_pruning_court` | `receipts/lane-11.md` | PASS (`ddl_closure_pruning_court rc=0`); ARD-6 budget court OPEN-IN-FLIGHT (`tests/ddl_budget_court.rs` not landed) | none named |
| L12 | receipt | `src/ddl/receipt.rs`, `tests/ddl_receipt_court.rs` | `cargo test --test ddl_receipt_court` | `receipts/lane-12.md` | PASS (`ddl_receipt_court rc=0`) | none named |
| L13 | ontology | `ontologies/` ddl vocabulary (`ddl:` = `https://graphlaw.dev/ddl#`) | coordinator-run SHACL/registry check | `receipts/lane-13.md` | PARTIAL (`check_tests rc=0`, `registry_artifacts rc=0` in host gate; no dedicated ontology step) | none named |
| L14 | ggen pack | `ggen/ddl-planning/` | pack render via coordinator | `receipts/lane-14.md` | PARTIAL (`ddl_ggen_pack_court rc=0`: pack renders byte-identical; emitters remain Rust) | ggen |
| L15 | fixtures | `tests/fixtures/ddl/` | consumed by L2-L12 courts | `receipts/lane-15.md` | PARTIAL (consumed by courts with rc=0; no dedicated step) | none named |
| L16 | refusals | `src/ddl/refusal.rs`, `docs/refusals.md` (append-only) | `cargo test --lib` | `receipts/lane-16.md` | PARTIAL (`ddl_refusal_court rc=0`; `cargo test --lib` not in receipt) | none named |
| L17 | this | `docs/jira/v26.11.30/INDEX.md`, `LANES.md`, `receipts/` | file existence only | `receipts/lane-17.md` | PARTIAL (INDEX/LANES updated from `receipts/omnibus-gates.md`) | none |
| L18 | skeptic | read-only audit; owns no source files | adversarial review of L1-L16 | `receipts/lane-18.md` | UNVERIFIED (not in receipt) | none |
| L19 | mutation script | `scripts/` ddl mutation script (solo run; serialize against all lanes) | `bash scripts/mutation_court.sh` | `receipts/lane-19.md` | UNVERIFIED (not in receipt) | none |
| L20 | docs | `docs/reference/` ddl entries, standalone `docs/*.md` | link/path check | `receipts/lane-20.md` | UNVERIFIED (not in receipt) | none |

Owned-file paths for L1-L12 follow the `mod.rs` module list and the PRD court names; paths for
L13-L16, L19, L20 are directory-level and are confirmed by each lane's receipt.

## See Also

`INDEX.md` · `ARD-PRD.md` · `receipts/omnibus-gates.md`
