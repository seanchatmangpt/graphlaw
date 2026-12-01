# ARD-PRD-ECOSYSTEM-v26.11.30

Standing: UNVERIFIED

Ecosystem-wide Architecture Requirements Document + Product Requirements Document unifying `lith`
(`ggen`, `star-toml`, `cargo-cicd`, `frozen-rust`), `graphlaw`, `fmam` (`aleph`), `smalt`,
`avec`/`cgap`, `autofde-lab`/`wasm4pm`, and `affidavit` around the compile-time software
lithography and zero-LLM-runtime thesis.

Source: "The Ledger Does Not Hallucinate" (external essay, 2026-11-30) treated strictly as **O**,
not **O\***. Every market size, Nobel-economics, or historical narrative claim in that essay is
unadmitted input and is not asserted here. Only items with an executable acceptance gate below are
requirements; each stays `UNVERIFIED` until a receipt embeds `sha == HEAD`, the exact command, and
its un-piped exit code. The graphlaw-scoped subset is `ARD-PRD.md` in this directory.

## 1. Thesis (testable form)

An enterprise operational system (storage schemas, zero-copy wire layouts, multi-paradigm planning
domains, fault-tolerant runtime supervision, statutory audit evidence) can be compiled
deterministically from one canonicalized, shape-admitted public ontology (`O*`) with **zero LLM in
the runtime path**. Eliminating manual specification drift between ledger, planner, and runtime
turns operational execution into a replayable, fail-closed state machine
(`ΔS_admitted + Φ_lease ≡ R_receipt (mod Σ_PQC)`).

**Falsifier:** any runtime execution path invokes an LLM/stochastic token API; any two projected
artifacts (storage DDL, Arrow wire schema, planner domain, Ash/BEAM surface) disagree on a
predicate name, arity, or datatype and the gate exits `0`; or replaying the same
`(Canon(G), params)` produces byte-different outputs or non-matching `BLAKE3` receipts.

## 2. Existing capital (do not rebuild)

| Capability | Ecosystem locus | Standing |
|---|---|---|
| Semantic law-state admission (RDF, N3, Datalog, SHACL, ShEx, SQL-RDF) | `graphlaw` (`src/law.rs`, `src/sql_ast.rs`, `src/dialect.rs`) | host dialect gate 25/25 at `24da8e6`; courts exist |
| Embedded analytical engine + anti-poison cache | `frozen-duckdb` (v1.5.5 / v2.0.0-dev) | published / active dev |
| Software lithography + ontology packs + TOML config | `lith` (`ggen`, `ggen-marketplace`, `star-toml`, `cargo-cicd`) | packs and dialect templates exist |
| Distributed runtime, WASM microkernels, BEAM/Reactor, FFB | `fmam` (`aleph`), `fnox`, `ash_graphlaw`, `ash_r2rml`, `ash_pplan`, `ash_affidavit` | DfCM target v27.1.1; `iron_bird.rs` surety tests exist |
| Local Erlang/Elixir-only Azure loopback substrate | `smalt` (zero Python) | active; loopback surfaces exist |
| Freestanding `#![no_std]` columnar Arrow/Parquet + BEAM turnstile | `avec`, `cgap`, `bcinr` | `bcinr` published on crates.io |
| Planning solvers + WASM process mining | `autofde-lab`, `wasm4pm`, `zcode-cli` (POWL v2, OCEL 2.0, AIMD) | repos and harnesses exist |
| Cryptographic receipts + post-quantum attestation | `affidavit`, `graphlaw/src/attest.rs`, `purrdf::try_canonicalize` | courts exist |

## 3. Product requirements

| ID | Requirement | Locus | Acceptance gate |
|---|---|---|---|
| ECO-PRD-1 | Inward legacy ledger ingestion: lift raw `schema.sql` via W3C Direct Mapping (`sql_ast`) into shape-admitted `O*` without manual code reading | `graphlaw` | `cargo test --test ddl_direct_mapping_court` on real fixture schemas; malformed schema yields a typed refusal |
| ECO-PRD-2 | N3/Datalog closure and SQL-RDF pre-grounding over `frozen-duckdb` before emitting planner problems | `graphlaw` + `frozen-duckdb` | `cargo test --test ddl_closure_pruning_court`: unreachable objects absent from emitted problems; mutation removing closure flips the court |
| ECO-PRD-3 | Synchronized multi-planner `*DDL`: `.pddl`, `.hddl`, `.rddl`, `.powl` from one admitted graph via `ggen` pack `ddl-planning` | `lith` (`ggen`) | `cargo test --test ddl_pddl_court --test ddl_hddl_court --test ddl_rddl_court --test ddl_powl_court`: all outputs re-parse in external parsers/solvers |
| ECO-PRD-4 | Synchronized storage, wire and cloud `*DDL`: Postgres `.sql` (PK/FK/CHECK/RLS), frozen-duckdb `.ddl`, `avec` Arrow IPC schemas, Ash/BEAM resources, `smalt` loopback definitions | `lith` + `avec` + `smalt` | `cargo test --test ddl_storage_court`: DDL executes on real frozen-duckdb; shape-violating row rejected; `smalt` loopback boots cleanly |
| ECO-PRD-5 | Cross-emitter 1:1 predicate-to-column identity across planner files, storage columns, and Arrow slots | `graphlaw` + `lith` | `cargo test --test ddl_cross_identity_court`: renaming one predicate in one emitter must fail the gate |
| ECO-PRD-6 | Zero-LLM runtime actuation and FFB overlay through `fmam` WASM microkernels and BEAM SessionActors | `fmam` + `avec` + `autofde-lab` | `cargo test --test iron_bird` + `mix test test/ffb_zero_llm_court_test.exs`: egress to external LLM endpoints blocked; fault-injected cycles hold "Never" invariants |
| ECO-PRD-7 | Immutable receipt and statutory evidence pack: one `BLAKE3(Canon(G) \|\| emitter-id \|\| params)` receipt over all projected artifacts plus PROV-O / P-PLAN / OCEL 2.0 traces sufficient for deterministic replay and third-party audit | `affidavit` + `graphlaw` + `fmam` | `cargo test --test ddl_receipt_court`: replay yields byte-identical artifacts and matching digest; tampering one byte fails verification |

## 4. Architecture requirements

- **ECO-ARD-1 Zero LLM in runtime path.** `fmam`, `smalt`, `avec`, `wasm4pm`, `graphlaw` runtime
  contain no stochastic token APIs, prompt templates, or frontier-model network calls. LLM use is
  quarantined to offline authoring behind admission gates.
- **ECO-ARD-2 Pure determinism.** `ggen` emitters and `graphlaw` admission passes are pure
  functions of `(Canon(G), params)`: no wall-clock in hashed payloads, no nondeterministic
  iteration, byte-identical replay.
- **ECO-ARD-3 TOML over JSON.** Config, pack manifests (`pack.toml`), and protocol schemas use TOML
  (`star-toml`); JSON only at external legacy wire boundaries required by a third-party standard.
- **ECO-ARD-4 Generator-owned outputs.** Projected `.pddl`, `.hddl`, `.rddl`, `.powl`, `.sql`,
  `.ddl`, `.arrow`, and resource stubs are template-rendered under `ggen/`, never hand-edited or
  assembled by ad-hoc Rust string concatenation.
- **ECO-ARD-5 Public ontologies first.** Packs bind to W3C/IEEE/OMG vocabularies (FIBO, Brick,
  RealEstateCore, OCEL 2.0, P-PLAN, PROV-O, AIRO); `v26.11.30` proves itself vocabulary-agnostically
  on `tests/fixtures/step0/` first.
- **ECO-ARD-6 Fail-closed typed refusal.** Unprojectable constructs or invariant violations return
  append-only typed refusal codes (`docs/refusals.md`), never silent drops.
- **ECO-ARD-7 No target gating, `#![no_std]` core.** Kernels, columnar codecs, and emitters compile
  across native and `wasm32` without `#[cfg(target_arch)]` carve-outs or Python dependencies.
- **ECO-ARD-8 Hard resource budgets.** Every admission, closure, and projection pass charges bounded
  limits (`MAX_WORK_QUADS`, `ENTAIL_MAX_*`, `MAX_DATALOG_DERIVED_FACTS`, AIMD WIP caps); exceeding
  any bound returns `ResourceLimit`.
- **ECO-ARD-9 Chicago testing and adversarial mutation.** Courts run against real frozen-duckdb,
  real external PDDL/HDDL/RDDL/POWL parsers, and real `smalt` loopback ports; every court carries at
  least one operator-inversion mutation that flips exit `0` to non-zero.

## 5. Non-goals and excluded premises

- No unadmitted economic or benchmark claims: market sizes, Nobel-economics assertions, LLM
  planning-failure percentages, and throughput/latency numbers are unadmitted **O**. Performance
  claims enter **O\*** only as reproducible `benches/` outputs with `sha == HEAD` receipts.
- No custom solver rewrites: emit standard-grammar files validated by existing solvers and parsers.
- No domain-pack coupling in the core gate: FIBO, Brick, and OCEL 2.0 packs layer on after the
  vocabulary-agnostic `step0` gates pass.
- No legal or accounting advice: ECO-PRD-7 provides replayable technical evidence only; legal
  conformity (Directive (EU) 2024/2853, EU AI Act, CRA) and GAAP capitalization (ASC 350-40 /
  ASU 2025-06) determinations remain with qualified counsel and auditors.

## 6. Work breakdown (HDDL-style) and lane lease split

`BUILD-ECOSYSTEM-LITHOGRAPHY` ->

1. `inward-and-close` (ECO-PRD-1, ECO-PRD-2)
2. parallel `[emit-planners (ECO-PRD-3)]` || `[emit-storage-wire-cloud (ECO-PRD-4)]`
3. `verify-cross-identity` (ECO-PRD-5)
4. `runtime-ffb-surety` (ECO-PRD-6)
5. `seal-receipt-and-replay` (ECO-PRD-7)

Disjoint lease split (omnibus-compatible):

- **Group A (`graphlaw`):** `src/sql_ast.rs`, `src/law.rs`, `tests/ddl_direct_mapping_court.rs`,
  `tests/ddl_closure_pruning_court.rs`.
- **Group B (`lith` / `ggen`):** `ggen/ddl-planning/`, `ggen/ddl-storage/`, `queries/`, `pack.toml`,
  `tests/ddl_*_court.rs`.
- **Group C (`fmam` / `smalt` / `avec`):** `crates/fmam-surety/tests/iron_bird.rs`,
  `test/ffb_zero_llm_court_test.exs`, Arrow IPC bindings.
- **Group D (`affidavit` / coordinator):** `Cargo.toml`, `docs/refusals.md`,
  `tests/ddl_receipt_court.rs`, git tags, omnibus receipt aggregation.

## 7. Release gate

1. `bash scripts/host_dialect_gate.sh` exits `0` (25/25).
2. All `ddl_*_court` tests exit `0` un-piped; an operator-inversion mutation on each emitter flips
   its court.
3. `cargo test --test iron_bird` and `mix test test/ffb_zero_llm_court_test.exs` exit `0` with zero
   external LLM egress.
4. Full workspace `cargo test` and `mix test` pass with zero mocks.
5. Every receipt in `receipts/omnibus/` embeds `sha == HEAD`, the exact command, and its un-piped
   exit code.

## 8. Status against this document (coordinator, 2026-11-30)

Standing for every row remains UNVERIFIED until receipts exist. Observed in this checkout, not
receipted: ECO-PRD-1/2/3/4/5/7 courts under `tests/ddl_*_court.rs` pass in a foreground run
(`/tmp/ddl-run3.out`, 109 tests, rc=0). Open against this document:

- ECO-PRD-6: `test/ffb_zero_llm_court_test.exs` does not exist; not in this repo. Not run.
- ECO-PRD-4: Ash/BEAM resource and `smalt` loopback emitters do not exist; only Postgres,
  frozen-duckdb, and Arrow emitters are implemented; no RLS emission.
- ECO-ARD-4: emitters are Rust string builders under `src/ddl/`; the `ggen/ddl-planning/` pack
  (templates) is being reconciled byte-for-byte against them by `tests/ddl_ggen_pack_court.rs`
  (in flight). Until that court passes, ECO-ARD-4 is not met.
- ECO-ARD-8: only `closure` and `extract` charge budgets; emitters do not.
- ECO-ARD-3: the Arrow emitter output is JSON by the Arrow integration format (third-party
  boundary); no other JSON.
