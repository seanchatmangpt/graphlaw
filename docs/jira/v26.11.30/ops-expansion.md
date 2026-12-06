# ops-expansion

Standing: UNVERIFIED

Repo-materialized backlog of the ops-expansion wave (v26.11.30). Session lane ids are not
referenceable after the session; this table is the durable index. Nothing below has been
compiled or run: every row stays UNVERIFIED until its gate prints a real result.

## Contract common to every row

- Each op is a handler `op_<name>` in its own file under `src/abi/ops/`, with a Chicago court in
  `tests/op_<name>_court.rs` (positive, negative, cap-exceeded; each flips under mutation).
- Resource caps are `MAX_*` consts in the op file (count-based and byte-based). No wall-clock
  deadline in the ABI, no sleeps.
- wasm32-wasip1 hazards are typed refusals, never `cfg(target_arch)` gating of the SQL surface.
- Upstream errors map to typed refusals (ResourceLimit for governor stops); no string catch-alls.
- Coordinator-owned seams (lanes never edit): the ops `mod` line, the dispatch arm in the ABI,
  the OpDef in the registry definitions, BACKEND_AUTHORITIES rows, refusal register rows,
  op-examples entries, `Cargo.toml`, receipts.
- Refusal codes are append-only; new codes continue after the last row in `docs/refusals.md`.

## Backlog

| Row | Op / lane | Goal | Owned files | Gate | Closure condition |
|---|---|---|---|---|---|
| 1 | N3 proof | Expose N3 derivation with proof trace output | `src/abi/ops/n3_proof.rs`, `tests/op_n3_proof_court.rs` | `cargo test --test op_n3_proof_court` | Court passes; proof size cap refusal flips under mutation |
| 2 | reasoner | Expose purrdf reasoner entailment over a state | `src/abi/ops/reasoner.rs`, `tests/op_reasoner_court.rs` | `cargo test --test op_reasoner_court` | Court passes; iteration cap maps to ResourceLimit |
| 3 | shapes schema/lint | Expose SHACL shapes schema check and lint | `src/abi/ops/shapes_lint.rs`, `tests/op_shapes_lint_court.rs` | `cargo test --test op_shapes_lint_court` | Court passes on valid and malformed shapes graphs |
| 4 | columnar | Expose the purrdf columnar engine query path | `src/abi/ops/columnar.rs`, `tests/op_columnar_court.rs` | `cargo test --test op_columnar_court` | Court passes; row and byte caps enforced |
| 5 | sparql update | Expose SPARQL Update against a state | `src/abi/ops/sparql_update.rs`, `tests/op_sparql_update_court.rs` | `cargo test --test op_sparql_update_court` | Court passes; post-update state read back matches |
| 6 | datalog evidence | Expose datalog derivation evidence (why-provenance) | `src/abi/ops/datalog_evidence.rs`, `tests/op_datalog_evidence_court.rs` | `cargo test --test op_datalog_evidence_court` | Court passes; evidence size cap refusal flips |
| 7 | core utils | Expose small purrdf core utilities that make sense on the wire | `src/abi/ops/core_utils.rs`, `tests/op_core_utils_court.rs` | `cargo test --test op_core_utils_court` | Court passes, or lane reports no-op with reasons |
| 8 | iri | Expose IRI parse, normalize, resolve | `src/abi/ops/iri.rs`, `tests/op_iri_court.rs` | `cargo test --test op_iri_court` | Court passes; malformed IRI yields typed refusal |
| 9 | carriers | Expose carrier (serialization format) conversion | `src/abi/ops/carriers.rs`, `tests/op_carriers_court.rs` | `cargo test --test op_carriers_court` | Court passes; round-trip state equality asserted |
| 10 | canonical modes | Expose canonicalization mode selection | `src/abi/ops/canonical_modes.rs`, `tests/op_canonical_modes_court.rs` | `cargo test --test op_canonical_modes_court` | Court passes; each mode yields a distinct stable digest |
| 11 | caps | Expose the capability and cap surface for the new ops | `src/abi/ops/caps_surface.rs`, `tests/op_caps_surface_court.rs` | `cargo test --test op_caps_surface_court` | Court passes; reported caps equal the consts |
| 12 | refusal mapping | Map every upstream purrdf error to a typed refusal | `src/abi/ops/refusal_map.rs`, `tests/op_refusal_map_court.rs` | `cargo test --test op_refusal_map_court` | No catch-all string error remains for new ops |
| 13 | wasm courts | Run datalog and new-op courts under the wasm artifact | `tests/op_wasm_courts.rs` | `GRAPHLAW_WASM=<abs wasm path> cargo test --test op_wasm_courts` | Courts execute (not loud-skip); explicit-pool sites in datalog resolved or typed-refused |

## Open premise: datalog on wasm32-wasip1

Unverified: whether the three explicit `ThreadPoolBuilder::new()` sites in purrdf-datalog sit
inside test-only code, and whether a failed `.build().unwrap()` panics under `panic=abort`.
Resolution order: (1) grep the sites for cfg and test context; (2) if non-test, a typed refusal
in graphlaw for the affected options; (3) upstream fix in purrdf; (4) fork or patch only as a
last resort, because it would restore the pinned-rev problem that blocked publishing.

## Gate for this document

`bash scripts/doc_staleness_gate.sh` must exit 0. This file carries no line-number anchors, no
64-hex digests, and no banned stale strings.

## See Also

- `docs/jira/v26.11.30/purrdf-5-1-0-migration.md`
- `docs/jira/v26.11.30/LANES.md`
- `docs/refusals.md`
