# ARD-PRD-v26.11.30

Standing: UNVERIFIED

Architecture Requirements Document + Product Requirements Document for graphlaw v26.11.30:
ontology-to-`*DDL` projection with planners as first-class projection targets. Source: an
external conversation (Gemini, 2026-11-30) treated as **O**, not **O\***. Every economic,
benchmark, and market figure in it is unadmitted input and is not asserted here. Only items
with a gate command below are requirements; each stays UNVERIFIED until a receipt embeds
`sha == HEAD`, the command, and its un-piped exit code.

## 1. Thesis (testable form)

The cost of writing planner domains (`.pddl`, `.hddl`, `.rddl`, `.powl`) and storage schemas
(`.sql`, `.ddl`, Arrow/Parquet schemas, Ash resources) is a specification cost. If one
admitted RDF graph projects deterministically to all of them, the cost of adding planner N+1
over an ontology is a template, not a project, and schema/planner drift is a compile error.

**Falsifier**: two emitted artifacts from one graph disagree on a predicate name, arity, or
datatype and the gate still exits 0; or the same graph yields byte-different output across
two runs.

## 2. Existing capital (do not rebuild)

| Capability | Locus | Standing |
|---|---|---|
| SQL-in-RDF compile + admission | `src/sql_ast.rs`, `ontologies/sql-ast.ttl` | per `tests/sql_rdf_dialect.rs` |
| 14 host dialects incl. N3, ShEx, SPARQL, SQL | `src/dialect.rs`, `scripts/host_dialect_gate.sh` | gate 25/25 at `24da8e6` |
| N3 rules, Datalog, SHACL, hooks | `src/law.rs`, `src/hooks.rs`, ABI ops | courts exist |
| RDFC canonicalization, BLAKE3 receipts | `purrdf::try_canonicalize`, `src/attest.rs` | courts exist |
| ggen dialect pack (statement kinds, extensions) | `ggen/sql-dialect/` | pack exists |
| Step 0 counterparty shapes | `tests/fixtures/step0/` | `step0_counterparty_court` |

## 3. Product requirements

| ID | Requirement | Acceptance gate |
|---|---|---|
| PRD-1 | `ggen` pack `ddl-planning` emits PDDL 2.1 domain+problem from an admitted graph of actions, preconditions, effects (P-PLAN steps) | `cargo test --test ddl_pddl_court`: emitted `.pddl` re-parses; mutation (drop a precondition triple) changes output |
| PRD-2 | Same pack emits HDDL task/method hierarchy | `cargo test --test ddl_hddl_court` |
| PRD-3 | Same pack emits RDDL for stochastic shock models | `cargo test --test ddl_rddl_court` |
| PRD-4 | Same pack emits POWL/Petri-net conformance net | `cargo test --test ddl_powl_court` |
| PRD-5 | Storage `*DDL` from the same graph: Postgres `.sql` (PK/FK/CHECK from SHACL `sh:minCount`/`sh:datatype`), frozen-duckdb `.ddl`, Arrow schema | `cargo test --test ddl_storage_court`: DDL executes on real frozen-duckdb; row violating a shape is rejected |
| PRD-6 | Cross-emitter identity: every predicate a planner file names maps 1:1 to a storage column | `cargo test --test ddl_cross_identity_court` (anti-vacuity: rename one predicate in one emitter, court must flip) |
| PRD-7 | Inward path: raw `schema.sql` -> W3C Direct Mapping RDF -> shape-admitted graph, via `sql_ast` | `cargo test --test ddl_direct_mapping_court` on a real fixture schema |
| PRD-8 | N3/Datalog pass: closure computed before emission; emitted problem files contain only reachable objects | `cargo test --test ddl_closure_pruning_court` |
| PRD-9 | One receipt per projection: BLAKE3(Canon(G) \|\| emitter-id \|\| params) covering all emitted files | `cargo test --test ddl_receipt_court`; replay yields byte-identical files |

## 4. Architecture requirements

- **ARD-1 Determinism**: emitters are pure functions of `(Canon(G), params)`; no clocks, no
  hash-map iteration order, no LLM in the path. Falsifier: PRD-9 replay differs.
- **ARD-2 Generator-owned outputs**: emitted files are generated, never hand-edited; the
  pack lives under `ggen/` and renders through templates, not Rust string-building.
- **ARD-3 Single source**: one admitted graph per projection; emitters read it only through
  SPARQL/SQL-RDF queries stored in the pack (`queries/`), so each emitter is auditable.
- **ARD-4 Typed refusal**: an unprojectable construct (e.g. N3 quoted formula with no PDDL
  analogue) is a typed `Unsupported` refusal with a stable code appended to
  `docs/refusals.md`; never silently dropped. Codes are append-only.
- **ARD-5 No target gating**: SQL and planner emitters compile on every target including
  wasm; no `#[cfg(target_arch)]` carve-outs and no `duckdb` feature.
- **ARD-6 Budgets**: emitters charge the existing limits (`MAX_WORK_QUADS`,
  `ENTAIL_MAX_*`, `MAX_DATALOG_DERIVED_FACTS`); exceeding any is `ResourceLimit`.
- **ARD-7 Prior art first**: PDDL/HDDL/RDDL syntax follows the published grammars; validate
  emitted files with an existing parser/solver (named in each court), not a local one.
- **ARD-8 Chicago testing**: real frozen-duckdb, real parsers/solvers, no mocks; each court
  carries an operator-inversion mutation.

## 5. Non-goals and excluded premises

- No claims about market size, revenue, Nobel-economics results, or benchmark superiority;
  those are unadmitted O. A benchmark claim enters only as a `benches/` result with receipt.
- No domain-specific ontology bindings (FIBO, Brick, OCEL) in v26.11.30; the pack is
  vocabulary-agnostic and proves itself on `tests/fixtures/step0/` first.
- No new planner solver implementations; emit domain files for existing solvers.

## 6. Work breakdown (HDDL-style)

`PROJECT-DDL` -> [`inward` (PRD-7)] ; [`admit+close` (PRD-8)] ; parallel
[`emit-planning` (PRD-1..4)] || [`emit-storage` (PRD-5)] ; `cross-identity` (PRD-6) ;
`receipt+replay` (PRD-9). Lease split: planning emitters / storage emitters / inward+closure /
receipt are disjoint file sets; coordinator owns `Cargo.toml` and git.

## 7. Release gate

`bash scripts/host_dialect_gate.sh` stays 25/25; all `ddl_*` courts exit 0; mutation of each
emitter flips its court; `cargo test` full suite; receipts carry `sha == HEAD`.

## See Also

`HOST-DIALECTS-WAVE.md` · `BACKLOG.md` (v26.11.26) · `docs/refusals.md` ·
`docs/reference/sql-rdf-rec.md`
