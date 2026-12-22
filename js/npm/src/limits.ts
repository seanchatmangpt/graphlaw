/**
 * ABI limits, mirrored from registry/capability-registry.json `limits`.
 *
 * This file is a HAND-MAINTAINED MIRROR of the registry document (not generated):
 * scripts/gen-types.mjs owns src/generated/types.ts; this module intentionally stays
 * the single source for LIMITS/ABI_VERSION so the npm package does not depend on the
 * generator to ship. Drift is guarded by test/limits.test.ts, which compares these
 * values against registry/capability-registry.json itself — a registry change that is
 * not mirrored here fails the test, and vice versa.
 *
 * Mirrored from registry document with:
 *   registry_sha512: sha512:0dbb057943056236933cab7cb5c89446b8f4adcf910c6701c0305642f4fd87cf5f0a8e41ba3942d8fd8c3f056c0cb4761f6e52fbc2523d54fe5ba80aba741155
 *
 * Registry `limits` (key -> value):
 *
 * | key                          | value     |
 * |------------------------------|-----------|
 * | hooks_max_firings            | 10000     |
 * | hooks_max_rounds             | 64        |
 * | hooks_max_state_quads        | 1000000   |
 * | max_atoms_per_field          | 10000     |
 * | max_json_depth               | 64        |
 * | max_outstanding_alloc_bytes  | 16777216  |
 * | max_plan_actions             | 1000      |
 * | max_plan_total_atoms         | 100000    |
 * | max_policy_entries           | 100000    |
 * | max_request_bytes            | 16777216  |
 * | n3_max_derived_facts         | 500000    |
 * | n3_max_iterations            | 4000      |
 * | n3_max_match_steps           | 200000    |
 * | n3_max_term_bytes            | 65536     |
 * | n3_max_total_bytes           | 268435456 |
 * | n3_max_backward_depth        | 32        |
 * | n3_max_backward_solutions_per_goal | 1024 |
 * | n3_max_term_depth            | 64        |
 * | n3_max_total_steps           | 50000000  |
 * | datalog_derived_facts        | 200000    |
 * | datalog_join_steps           | 50000000  |
 * | datalog_output_bytes         | 8388608   |
 * | default_max_skew_secs        | 60        |
 * | max_datalog_facts            | 100000    |
 * | max_datalog_rules            | 10000     |
 * | max_law_steps                | 1000      |
 * | duckdb_max_chunk_bytes       | 16777216  |
 * | duckdb_max_chunk_rows        | 10000     |
 * | duckdb_max_cursors           | 64        |
 * | duckdb_max_exec_rows         | 100000    |
 * | duckdb_max_retained_rows     | 1000000   |
 * | duckdb_max_sessions          | 16        |
 * | duckdb_max_views             | 64        |
 * | duckdb_memory_limit_bytes    | 33554432  |
 * | shacl_degree                 | 128       |
 * | shacl_quads                  | 16384     |
 * | shacl_shapes_bytes           | 131072    |
 * | shacl_validation_depth       | 16        |
 * | sql_ast_max_depth            | 64        |
 *
 * To refresh: update LIMITS below to match the registry, update the table above,
 * and run the drift-guard test.
 */
export const LIMITS = {
  hooks_max_firings: 10000,
  hooks_max_rounds: 64,
  hooks_max_state_quads: 1000000,
  max_atoms_per_field: 10000,
  max_json_depth: 64,
  max_outstanding_alloc_bytes: 16777216,
  max_plan_actions: 1000,
  max_plan_total_atoms: 100000,
  max_policy_entries: 100000,
  max_request_bytes: 16777216,
  n3_max_derived_facts: 500000,
  n3_max_iterations: 4000,
  n3_max_match_steps: 200000,
  n3_max_term_bytes: 65536,
  n3_max_total_bytes: 268435456,
  n3_max_backward_depth: 32,
  n3_max_backward_solutions_per_goal: 1024,
  n3_max_term_depth: 64,
  n3_max_total_steps: 50000000,
  datalog_derived_facts: 200000,
  datalog_join_steps: 50000000,
  datalog_output_bytes: 8388608,
  default_max_skew_secs: 60,
  max_datalog_facts: 100000,
  max_datalog_rules: 10000,
  max_law_steps: 1000,
  duckdb_max_chunk_bytes: 16777216,
  duckdb_max_chunk_rows: 10000,
  duckdb_max_cursors: 64,
  duckdb_max_exec_rows: 100000,
  duckdb_max_retained_rows: 1000000,
  duckdb_max_sessions: 16,
  duckdb_max_views: 64,
  duckdb_memory_limit_bytes: 33554432,
  shacl_degree: 128,
  shacl_quads: 16384,
  shacl_shapes_bytes: 131072,
  shacl_validation_depth: 16,
  sql_ast_max_depth: 64,
} as const;

/** Union of the limit names (registry `limits` keys) mirrored in {@link LIMITS}. */
export type LimitName = keyof typeof LIMITS;

/** ABI version this package is built against. Registry `abi_version`. */
export const ABI_VERSION = 1;
