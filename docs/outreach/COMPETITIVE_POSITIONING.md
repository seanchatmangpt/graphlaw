# GraphLaw: Competitive & Architectural Positioning

An honest architectural differentiation note on where `graphlaw` fits, where it does **not** fit, and how to evaluate it with minimal operational risk.

> **Scope note:** Every capability named below reflects the current repository implementation (`Cargo.toml` 26.12.18). GraphLaw is a library-backed semantic law-state boundary over three pinned upstream engines (`PurRDF` 5.1.0, the vendored N3 engine at `src/n3_engine`, and `frozen-duckdb` 2.0.2). It is not a hosted SaaS platform, network sensor, or turnkey compliance suite.

---

## Executive Summary

| Dimension | Traditional SIEM / Scanner | Brittle ETL / Policy Glue | Ad-Hoc JSON / C Validation | GraphLaw |
|---|---|---|---|---|
| **Primary job** | Detect, correlate, and alert on events or posture drift across a fleet | Move data between tools and apply imperative checks in scripts/DAGs | Reject malformed payloads on an API/boundary hot path | Enforce deterministic, fail-closed semantic state transitions with content-addressed receipts |
| **Execution timing** | Mostly post-hoc (log ingestion, scheduled scans, retrospective queries) | Pipeline-time (batch or webhook-triggered) | Request-time (local syntax/field checks) | Transition-time (before child state is emitted) |
| **Failure semantics** | Alert emitted; bad state may already exist | Partial writes, silent coercions, or untyped script failures | Ad-hoc error strings or HTTP status codes; no state provenance | Typed refusal (`details.code`) and **no child state** produced |
| **Audit artifact** | Log entries trusted to the operator's collector | CI logs, DAG run history, or mutable database rows | Optional application logs | Immutable RDFC-1.0 + SHA-512 (`ni:///sha-512;`) state IDs and Ed25519-signed receipts verifiable offline |
| **Rule authoring** | Vendor query DSL / regex / rulesets | Imperative code (Python, SQL strings, YAML templates, jq) | Hand-written conditionals, JSON Schema, C structs | Standards-backed semantic graphs: SHACL, ShEx 2.1, SPARQL 1.1/1.2, N3, Datalog, SQL-in-RDF ASTs |
| **Verification model** | Re-query the SIEM / trust collector integrity | Re-run the pipeline or inspect source code | Read validator source and trust runtime logs | Offline replay via `graphlaw-verify` without sockets or operator trust |

---

## Comparison by Category

### 1. GraphLaw vs. Traditional SIEM / Scanner

**How they differ:**
A SIEM or scanner is an **observability and detection system**. It ingests telemetry from endpoints, clouds, and networks, searches for indicators or misconfigurations, and routes alerts to humans or SOAR playbooks. Because it operates downstream of execution, it excels at broad fleet visibility and incident investigation, not at preventing an invalid state transition from producing an admitted artifact.

GraphLaw is an **admission and transition boundary**. It evaluates a candidate transition (`LawState::transition(&Step)` or `Plan::admit`) against declared constraints before issuing a child state or receipt. If a precondition, SHACL shape, lease check, or SQL AST scope rule fails, GraphLaw refuses with a typed error code and yields no child state.

**Honest trade-off:**
- GraphLaw does **not** replace endpoint/network telemetry collection, threat intelligence feeds, anomaly detection, alert routing, case management, or long-term log retention.
- GraphLaw is much narrower: it governs explicit, structured state transitions whose inputs can be represented as RDF/semantic datasets or SQL-in-RDF ASTs inside bounded resource limits (e.g., `MAX_REQUEST_BYTES` = 16 MiB, `MAX_PLAN_ACTIONS` = 1,000).

### 2. GraphLaw vs. Brittle ETL / Policy Glue

**How they differ:**
Teams routinely stitch together policy enforcement using shell scripts, Python lambdas, Airflow/dbt tasks, string-templated SQL, and bespoke YAML configs. Over time, this glue tends to accumulate three failure modes:
1. **Silent degradation:** missing fields default to empty strings or `0`, ambiguous inputs are guessed, and unknown enum values fall through.
2. **Non-reproducible audits:** proving *why* an artifact was approved last month requires reconstructing script versions, env vars, and external API responses.
3. **Scattered semantics:** the same rule is re-implemented separately in ingestion code, SQL transforms, and downstream validators.

GraphLaw centralizes the admission boundary over pinned standards engines and refuses ambiguity rather than guessing:
- **Dialect routing:** `dialect::sniff` routes 14 dialects (dataset syntaxes, Notation3, ShExC/ShExJ, SPARQL, SQL-in-RDF) and refuses ambiguous TriG-vs-ShExC inputs with `Ambiguous` instead of guessing.
- **No silent coercions on SQL-in-RDF:** invalid `xsd:integer`/`xsd:double` literals, unknown join-type IRIs, scope-integrity violations, and unbounded `UPDATE`/`DELETE` mutations refuse with stable `REFUSAL-01..05` markers before contacting `frozen-duckdb`.
- **Canonical state chaining:** `receipt::record` writes receipts into the state itself, changing its SHA-512 `ni:///sha-512;` digest so downstream gates (`Step::RequireReceipt`, `require-signed-receipt`) mechanically verify prior steps.

**Honest trade-off:**
- Adopting RDF/SHACL/N3/SQL-in-RDF has a real authoring and learning curve compared to a 30-line Python script.
- For one-off internal data plumbing that does not require third-party replayability or fail-closed transition proofs, simple ETL scripts are faster to write and easier to staff.

### 3. GraphLaw vs. Ad-Hoc JSON / C Validation Layers

**How they differ:**
Hand-rolled JSON validators and C struct checks are fast, minimal-dependency, and well suited for checking wire framing, field types, and integer bounds at an API edge. However, they are poor at expressing:
- **Relational or graph-level invariants** (transitive closure, cross-entity preconditions, cardinality/shape constraints across a dataset).
- **Cryptographic provenance** binding the exact canonical input state, rule/step authority, and resulting output state.
- **Portable cross-runtime execution** with identical results across Rust, Node/browser (`@seanchatmangpt/graphlaw`), Elixir (`graphlaw_ex`), and standalone WASI (`graphlaw-run-eh`).

GraphLaw provides a single JSON-in/JSON-out ABI (`ABI_VERSION = 1`, `gl_call`) with typed refusal envelopes (`kind`, `engine`, `dialect`, `details.code`) and bounded limits (`request_bytes`, `json_depth`, `datalog_*`, `n3_*`, `duckdb_result_rows`). It delegates standards algorithms to upstream engines rather than hand-rolling parsers or evaluators.

**Honest trade-off:**
- **Footprint:** The pinned DuckDB-linked WASI artifact (`registry/ARTIFACTS.blake3`) is **62,909,469 bytes (~60 MiB)**. It is not a drop-in replacement for a few-kilobyte C parser in severely memory- or flash-constrained environments.
- **Throughput:** GraphLaw is intentionally not marketed with universal microsecond latency claims. Canonicalization (RDFC-1.0), SHA-512 hashing, SHACL/N3/Datalog evaluation, and Ed25519 verification cost more than raw struct checks on an ultra-hot packet path.
- **Licensing:** Execution/use of the kernel is governed by the P28 Sovereign Invariant License v2.1.0 (`LICENSE.md`), which teams should review against their internal legal policy before embedding.

---

## What It Replaces

GraphLaw is a defensible replacement for:

1. **Custom policy-glue validators** that mix parsing, ad-hoc conditionals, and string-concatenated SQL to gate state transitions, where silent defaults or untyped errors are unacceptable.
2. **Duplicated multi-language rule engines** where the same admission logic is maintained separately in Rust, JS/TS, and Elixir services—replaced by one pinned WASM/JSON ABI artifact with differential native-vs-WASM tests (`tests/wasm_native_differential.rs`).
3. **Bespoke audit-log stitching** used to *argue* after the fact that a sequence of plan steps ran against a specific state—replaced by content-addressed `LawState` chains and offline-verifiable Ed25519 receipts (`graphlaw-verify`).
4. **Hand-rolled SQL safety regexes/linters** on structured analytical queries that can be expressed as SQL-in-RDF ASTs (`sql-ast.ttl`) and gated by fail-closed SHACL shapes and `REFUSAL-01..05` refusals before reaching `frozen-duckdb`.
5. **One-off standards parsers/reasoners** inside internal repos—GraphLaw enforces a production rule against reimplementing standards algorithms locally, routing instead to `PurRDF`, the vendored N3 engine, and `frozen-duckdb`.

---

## What It Complements (Does Not Replace)

GraphLaw should run **alongside**, not instead of:

1. **SIEM, EDR, and vulnerability scanners:** Continue collecting logs, monitoring infrastructure, and alerting on runtime behavior. GraphLaw can feed typed refusal envelopes (`{"ok": false, "error": {...}}`) and receipt digests *into* your existing SIEM as high-signal structured events.
2. **Ingress API gateways and wire parsers:** Keep lightweight JSON Schema, protobuf, or C framing checks at the outer network edge to reject garbage bytes cheaply before invoking GraphLaw's semantic boundary.
3. **Key management / HSM / PKI infrastructure:** GraphLaw verifies Ed25519 receipt attestations and signed leases against caller-supplied `trusted_keys`, but it does not manage key rotation, HSM custody, or organizational PKI (see `SECURITY.md`).
4. **Workflow orchestrators and durable queues:** GraphLaw validates candidate plans (`Plan::admit`) and state transitions; it does not schedule retries, manage distributed locks, or replace CI/CD runners, Kubernetes controllers, or message brokers.
5. **Enterprise data warehouses and BI stacks:** `frozen-duckdb` supports local edge/in-process analytical reductions and bounded result envelopes (`DEFAULT_ROW_ENVELOPE = 64` rows in `src/duckdb_eval.rs`), not multi-petabyte shared warehouse serving.
6. **Human governance and threat modeling:** Semantic shapes only enforce the law you encode. They do not discover unmodeled business risks or replace security reviews.

---

## Lowest-Risk Pilot Seam

Do **not** put GraphLaw inline as a blocking production gate on day one.

The lowest-risk adoption path is **shadow refusal-mode validation** on a single high-value transition boundary:

> **CLI naming note:** This repository ships the binaries `graphlaw-verify`, `graphlaw-run-eh`, `graphlaw-registry`, `graphlaw-genesis`, and `graphlaw-attest` (built with `--features abi`), alongside the Rust library (`graphlaw`), the JSON/WASM ABI (`gl_call`), the npm wrapper (`@seanchatmangpt/graphlaw`), and the Elixir wrapper (`graphlaw_ex`). There is no `glaw` binary in this tree today; shadow-mode pilots should invoke `graphlaw-verify`, `graphlaw-run-eh`, or the JSON ABI directly.

### Pilot Design (Shadow Mode, Zero Blocking Impact)

1. **Pick one bounded seam:** Choose a single transition that already produces structured inputs and has clear pass/fail invariants—for example, a deployment/plan admission step, a compliance artifact handoff, or a structured analytical query template.
2. **Tap a copy asynchronously:** Emit the candidate start state, plan/step payload, and existing system verdict (allow/deny) to a shadow worker. Keep the existing production path authoritative.
3. **Run GraphLaw in observe-only mode:**
   - For **plan & receipt replay**: invoke `graphlaw-verify --start state.nt --plan plan.json --receipts ./receipts --trusted-key <hex>` and record exit codes (`0` = `ADMITTED`, `1` = `REFUSED: <code>: <detail>`, `2` = usage/I-O error).
   - For **single-step/ABI evaluation**: pass UTF-8 JSON requests (`{"op": "...", ...}`) through the JSON ABI or `graphlaw-run-eh` (wasmtime 48 host with `wasm_exceptions`) and log `ok`, `error.kind`, and `error.details.code`.
4. **Score discrepancies before enforcing:** Track four buckets over a fixed evaluation window:
   - Both allow (agreement)
   - Both refuse (agreement; compare refusal specificity)
   - Production allows, GraphLaw refuses (inspect for real missed invariants vs. overly strict shapes/limits)
   - Production refuses, GraphLaw allows (missing semantic rules to encode)
5. **Graduate only with an explicit exit criterion:** Promote GraphLaw from shadow mode to an advisory warning, and finally to a blocking gate, only after false-positive refusals drop to zero on representative traffic and operators confirm the resource envelope and binary footprint fit their deployment target.

### Why This Seam Is Safe

- **Zero hot-path latency or availability risk** to the existing system during evaluation.
- **No schema migration or rip-and-replace** of your SIEM, database, or orchestrator.
- **Immediate, auditable value** even in shadow mode: every refusal produces a stable `details.code` and actionable violation message (`docs/refusals.md`) rather than a generic boolean failure.
- **Trivial rollback:** Disable the shadow tap.

---

## Known Limits & Honest Caveats

- **Not a turnkey standard bundle:** Domain ontologies, SHACL shapes, and N3 rules must be authored or curated for your specific invariants.
- **Bounded-envelope design:** Requests, plan lengths, Datalog joins, N3 iterations, and DuckDB result rows are intentionally capped (`docs/abi-reference.md`). Workloads that exceed these bounds receive `ResourceLimit` refusals rather than consuming unbounded memory.
- **Artifact size:** The pinned WASI binary (`priv/graphlaw.wasm`) is ~62.9 MB because `frozen-duckdb` is embedded unconditionally. (A smaller core-only WASI artifact is not currently shipped separately in this tree.)
- **NPM publish state:** Check `npm view @seanchatmangpt/graphlaw version` for the currently published version; newer repo versions may be blocked on registry publishing tasks noted in `README.md`.
- **Single-repo perspective:** This document describes `graphlaw` as verified in this repository and does not make benchmark claims against named third-party commercial products.
