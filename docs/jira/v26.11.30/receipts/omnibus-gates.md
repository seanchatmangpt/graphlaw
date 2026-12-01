# omnibus-gates

Standing: PARTIAL

Foreground gates at HEAD `f3ea5580fec2737b1a8489647ae216ef9f7939f0` (un-piped exit codes).
PARTIAL: wasm typecheck SKIPPED (WASI_SDK_PATH absent); ARD-6 emitter budgets, Ash/BEAM/smalt
emitters, and the zero-LLM ffb court (ecosystem doc) are not implemented.

## scripts/ddl_court.sh  (exit 0)

```text
=== DDL COURT RECEIPT ===
sha=f3ea5580fec2737b1a8489647ae216ef9f7939f0
dirty=93
CARGO_TARGET_DIR=target-coord
step check_tests rc=0 cmd: cargo check --tests
step ddl_pddl_court rc=0 cmd: cargo test --test ddl_pddl_court
step ddl_hddl_court rc=0 cmd: cargo test --test ddl_hddl_court
step ddl_rddl_court rc=0 cmd: cargo test --test ddl_rddl_court
step ddl_powl_court rc=0 cmd: cargo test --test ddl_powl_court
step ddl_storage_court rc=0 cmd: cargo test --test ddl_storage_court
step ddl_cross_identity_court rc=0 cmd: cargo test --test ddl_cross_identity_court
step ddl_direct_mapping_court rc=0 cmd: cargo test --test ddl_direct_mapping_court
step ddl_closure_pruning_court rc=0 cmd: cargo test --test ddl_closure_pruning_court
step ddl_receipt_court rc=0 cmd: cargo test --test ddl_receipt_court
step ddl_arrow_court rc=0 cmd: cargo test --test ddl_arrow_court
step ddl_extract_court rc=0 cmd: cargo test --test ddl_extract_court
step ddl_ggen_pack_court rc=0 cmd: cargo test --test ddl_ggen_pack_court
step ddl_postgres_court rc=0 cmd: cargo test --test ddl_postgres_court
step ddl_refusal_court rc=0 cmd: cargo test --test ddl_refusal_court
step wasm_typecheck rc=SKIP cmd: cargo build -p graphlaw-wasm (SKIP: WASI_SDK_PATH absent)
skipped=1
exit=0
=== END RECEIPT ===
```

## scripts/host_dialect_gate.sh  (exit 0, 25 steps rc=0)

```text
GATE check_tests rc=0
GATE host_dialect_matrix rc=0
GATE host_sparql_court rc=0
GATE host_shex_court rc=0
GATE host_n3_shacl_hooks_prompt_court rc=0
GATE host_shacl_extensions_court rc=0
GATE host_nondataset_dialect_court rc=0
GATE host_hostile_dialect_inputs_court rc=0
GATE canonical_cross_dialect rc=0
GATE parser_capability_probe rc=0
GATE rdf_star_probe_court rc=0
GATE rdf12_direction_court rc=0
GATE jsonld_remote_context_court rc=0
GATE shacl_js_refusal_court rc=0
GATE shacl_gfp_budget_court rc=0
GATE hooks_blank_node_binding_court rc=0
GATE hooks_guard_court rc=0
GATE hooks_budget_boundaries_court rc=0
GATE hooks_single_trigger_court rc=0
GATE w3c_conformance rc=0
GATE w3c_extra_conformance rc=0
GATE abi_manifest_court rc=0
GATE registry_artifacts rc=0
GATE registry_limits rc=0
GATE wire_completeness_court rc=0
```

## cargo publish --dry-run --allow-dirty -p graphlaw  (exit 101, REFUSED by design)

```text
error: failed to verify manifest at `/Users/sac/graphlaw/Cargo.toml`
  all dependencies must have a version requirement specified when publishing.
  dependency `purrdf` does not specify a version
```

`purrdf` is git-sourced by pin (CLAUDE.md); crates.io publish is not a supported path.
`cargo package --list --allow-dirty --no-verify` lists all new `src/ddl/*`, ontology, shape,
fixture and `ggen/ddl-planning` files.

## Re-run at HEAD fb32e8e2b72fa30437631fc1a5f1bb1d433fb090 (ARD-6 budgets landed)

scripts/ddl_court.sh exit 0; scripts/host_dialect_gate.sh exit 0 (25 steps rc=0).

```text
=== DDL COURT RECEIPT ===
sha=fb32e8e2b72fa30437631fc1a5f1bb1d433fb090
dirty=98
CARGO_TARGET_DIR=target-coord
step check_tests rc=0 cmd: cargo check --tests
step ddl_pddl_court rc=0 cmd: cargo test --test ddl_pddl_court
step ddl_hddl_court rc=0 cmd: cargo test --test ddl_hddl_court
step ddl_rddl_court rc=0 cmd: cargo test --test ddl_rddl_court
step ddl_powl_court rc=0 cmd: cargo test --test ddl_powl_court
step ddl_storage_court rc=0 cmd: cargo test --test ddl_storage_court
step ddl_cross_identity_court rc=0 cmd: cargo test --test ddl_cross_identity_court
step ddl_direct_mapping_court rc=0 cmd: cargo test --test ddl_direct_mapping_court
step ddl_closure_pruning_court rc=0 cmd: cargo test --test ddl_closure_pruning_court
step ddl_receipt_court rc=0 cmd: cargo test --test ddl_receipt_court
step ddl_arrow_court rc=0 cmd: cargo test --test ddl_arrow_court
step ddl_budget_court rc=0 cmd: cargo test --test ddl_budget_court
step ddl_extract_court rc=0 cmd: cargo test --test ddl_extract_court
step ddl_ggen_pack_court rc=0 cmd: cargo test --test ddl_ggen_pack_court
step ddl_postgres_court rc=0 cmd: cargo test --test ddl_postgres_court
step ddl_refusal_court rc=0 cmd: cargo test --test ddl_refusal_court
step wasm_typecheck rc=SKIP cmd: cargo build -p graphlaw-wasm (SKIP: WASI_SDK_PATH absent)
skipped=1
exit=0
=== END RECEIPT ===
```

```text
GATE check_tests rc=0
GATE host_dialect_matrix rc=0
GATE host_sparql_court rc=0
GATE host_shex_court rc=0
GATE host_n3_shacl_hooks_prompt_court rc=0
GATE host_shacl_extensions_court rc=0
GATE host_nondataset_dialect_court rc=0
GATE host_hostile_dialect_inputs_court rc=0
GATE canonical_cross_dialect rc=0
GATE parser_capability_probe rc=0
GATE rdf_star_probe_court rc=0
GATE rdf12_direction_court rc=0
GATE jsonld_remote_context_court rc=0
GATE shacl_js_refusal_court rc=0
GATE shacl_gfp_budget_court rc=0
GATE hooks_blank_node_binding_court rc=0
GATE hooks_guard_court rc=0
GATE hooks_budget_boundaries_court rc=0
GATE hooks_single_trigger_court rc=0
GATE w3c_conformance rc=0
GATE w3c_extra_conformance rc=0
GATE abi_manifest_court rc=0
GATE registry_artifacts rc=0
GATE registry_limits rc=0
GATE wire_completeness_court rc=0
```
