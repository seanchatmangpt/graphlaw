# LANES

Standing: UNVERIFIED

20-lane partition for v26.11.30. File sets are disjoint. Coordinator owns `Cargo.toml`,
`src/ddl/mod.rs`, `src/ddl/model.rs`, and git. Lanes cannot run cargo; the coordinator runs
every gate. Status is filled by the coordinator from real gate output only.

| Lane | Area | Owned files | Gate | Receipt | Status |
|---|---|---|---|---|---|
| L1 | extract | `src/ddl/extract.rs` | compile via coordinator | `receipts/lane-01.md` | open |
| L2 | pddl | `src/ddl/pddl.rs`, `tests/ddl_pddl_court.rs` | `cargo test --test ddl_pddl_court` | `receipts/lane-02.md` | open |
| L3 | hddl | `src/ddl/hddl.rs`, `tests/ddl_hddl_court.rs` | `cargo test --test ddl_hddl_court` | `receipts/lane-03.md` | open |
| L4 | rddl | `src/ddl/rddl.rs`, `tests/ddl_rddl_court.rs` | `cargo test --test ddl_rddl_court` | `receipts/lane-04.md` | open |
| L5 | powl | `src/ddl/powl.rs`, `tests/ddl_powl_court.rs` | `cargo test --test ddl_powl_court` | `receipts/lane-05.md` | open |
| L6 | postgres | `src/ddl/storage_sql.rs` | compile via coordinator; court in L7 | `receipts/lane-06.md` | open |
| L7 | duckdb + storage court | `src/ddl/storage_duckdb.rs`, `tests/ddl_storage_court.rs` | `cargo test --test ddl_storage_court` | `receipts/lane-07.md` | open |
| L8 | arrow | `src/ddl/arrow_schema.rs` | compile via coordinator; court in L7 | `receipts/lane-08.md` | open |
| L9 | cross-identity | `src/ddl/cross_identity.rs`, `tests/ddl_cross_identity_court.rs` | `cargo test --test ddl_cross_identity_court` | `receipts/lane-09.md` | open |
| L10 | direct-mapping | `src/ddl/direct_mapping.rs`, `tests/ddl_direct_mapping_court.rs` | `cargo test --test ddl_direct_mapping_court` | `receipts/lane-10.md` | open |
| L11 | closure | `src/ddl/closure.rs`, `tests/ddl_closure_pruning_court.rs` | `cargo test --test ddl_closure_pruning_court` | `receipts/lane-11.md` | open |
| L12 | receipt | `src/ddl/receipt.rs`, `tests/ddl_receipt_court.rs` | `cargo test --test ddl_receipt_court` | `receipts/lane-12.md` | open |
| L13 | ontology | `ontologies/` ddl vocabulary (`ddl:` = `https://graphlaw.dev/ddl#`) | coordinator-run SHACL/registry check | `receipts/lane-13.md` | open |
| L14 | ggen pack | `ggen/ddl-planning/` | pack render via coordinator | `receipts/lane-14.md` | open |
| L15 | fixtures | `tests/fixtures/ddl/` | consumed by L2-L12 courts | `receipts/lane-15.md` | open |
| L16 | refusals | `src/ddl/refusal.rs`, `docs/refusals.md` (append-only) | `cargo test --lib` | `receipts/lane-16.md` | open |
| L17 | this | `docs/jira/v26.11.30/INDEX.md`, `LANES.md`, `receipts/` | file existence only | `receipts/lane-17.md` | open |
| L18 | skeptic | read-only audit; owns no source files | adversarial review of L1-L16 | `receipts/lane-18.md` | open |
| L19 | mutation script | `scripts/` ddl mutation script (solo run; serialize against all lanes) | `bash scripts/mutation_court.sh` | `receipts/lane-19.md` | open |
| L20 | docs | `docs/reference/` ddl entries, standalone `docs/*.md` | link/path check | `receipts/lane-20.md` | open |

Owned-file paths for L1-L12 follow the `mod.rs` module list and the PRD court names; paths for
L13-L16, L19, L20 are directory-level and are confirmed by each lane's receipt.

## See Also

`INDEX.md` · `ARD-PRD.md`
