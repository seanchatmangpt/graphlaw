# DDL

Standing: UNVERIFIED

Ontology-to-`*DDL` projection (v26.11.30). Source of requirements:
`docs/jira/v26.11.30/ARD-PRD.md`. Every item below is UNVERIFIED until a receipt embeds
`sha == HEAD`, the gate command, and its un-piped exit code.

## What the projection does

One admitted RDF graph projects deterministically to planner domain files (PDDL, HDDL,
RDDL, POWL) and storage schemas (Postgres `.sql`, frozen-duckdb `.ddl`, Arrow schema). The
vocabulary namespace is `ddl: <https://graphlaw.dev/ddl#>`. Emitters are pure functions of
the shared `Model` (`src/ddl/model.rs`).

Falsifier: two emitted artifacts from one graph disagree on a predicate name, arity, or
datatype and the gate still exits 0; or the same graph yields byte-different output across
two runs.

## Pipeline

```text
schema.sql
  -> inward Direct Mapping (W3C RDF, via sql_ast)      PRD-7
  -> shape-admitted graph                              admit
  -> N3/Datalog closure (reachable objects only)       PRD-8
  -> emit (planning || storage)                        PRD-1..5
  -> cross-identity check (predicate <-> column 1:1)   PRD-6
  -> receipt BLAKE3(Canon(G) || emitter-id || params)  PRD-9
```

## Emitters

| PRD | Output | Module | Court (`cargo test --test ...`) |
|---|---|---|---|
| PRD-1 | PDDL 2.1 domain+problem | `src/ddl/pddl.rs` | `ddl_pddl_court` |
| PRD-2 | HDDL task/method hierarchy | `src/ddl/hddl.rs` | `ddl_hddl_court` |
| PRD-3 | RDDL stochastic shock model | `src/ddl/rddl.rs` | `ddl_rddl_court` |
| PRD-4 | POWL/Petri-net conformance net | `src/ddl/powl.rs` | `ddl_powl_court` |
| PRD-5 | Postgres `.sql` | `src/ddl/storage_sql.rs` | `ddl_storage_court` |
| PRD-5 | frozen-duckdb `.ddl` | `src/ddl/storage_duckdb.rs` | `ddl_storage_court` |
| PRD-5 | Arrow schema | `src/ddl/arrow_schema.rs` | `ddl_storage_court` |
| PRD-6 | cross-emitter identity | `src/ddl/cross_identity.rs` | `ddl_cross_identity_court` |
| PRD-7 | inward Direct Mapping | `src/ddl/direct_mapping.rs` | `ddl_direct_mapping_court` |
| PRD-8 | closure pruning | `src/ddl/closure.rs` | `ddl_closure_pruning_court` |
| PRD-9 | projection receipt | `src/ddl/receipt.rs` | `ddl_receipt_court` |

Supporting modules named in `src/ddl/mod.rs`: `model`, `extract`, `refusal`. Module
existence and court results are UNVERIFIED.

Acceptance details per the PRD:

- PRD-1: emitted `.pddl` re-parses; dropping a precondition triple changes the output.
- PRD-5: DDL executes on real frozen-duckdb; a row violating a shape is rejected. Postgres
  PK/FK/CHECK derive from SHACL `sh:minCount` / `sh:datatype`.
- PRD-6: renaming one predicate in one emitter must flip the court.
- PRD-9: replay yields byte-identical files.

## Refusal behavior

- An unprojectable construct (for example an N3 quoted formula with no PDDL analogue) is a
  typed `Unsupported` refusal with a stable code appended to `docs/refusals.md`. It is
  never silently dropped. Codes are append-only.
- Exceeding `MAX_WORK_QUADS`, `ENTAIL_MAX_*`, or `MAX_DATALOG_DERIVED_FACTS` is
  `ResourceLimit`.
- Input never panics; refusals are typed.

## Determinism rules

- Emitters are pure functions of `(Canon(G), params)`: no clocks, no hash-map iteration
  order, no LLM in the path.
- Emitted files are generated, never hand-edited; the pack lives under `ggen/` and renders
  through templates.
- Emitters read the graph only through queries stored in the pack (`queries/`).
- SQL and planner emitters compile on every target including wasm: no
  `#[cfg(target_arch)]` carve-outs, no `duckdb` feature.
- Planner files are validated with an existing parser or solver named in each court.
- Each court carries an operator-inversion mutation.

## See Also

`docs/jira/v26.11.30/ARD-PRD.md` · `docs/refusals.md` · `docs/reference/sql-rdf-rec.md` ·
`CHANGELOG.md`
