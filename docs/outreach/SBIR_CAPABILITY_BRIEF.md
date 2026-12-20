# GraphLaw — SBIR / Defense Technical Capability Brief

**Baseline:** `graphlaw v26.12.18` (commit `1dc3cb9`) · **MSRV:** Rust `1.98.0` (edition 2024) · **Repo:** `github.com/seanchatmangpt/graphlaw`

## 1. Summary

GraphLaw is a library-backed semantic law-state boundary for Rust, WebAssembly, and BEAM/Elixir. It models operational and policy state as immutable, content-addressed RDF datasets identified by **RDFC-1.0** canonicalization and **`ni:///sha-512;`** (`sha2::Sha512`) digests. State transitions are admitted only when upstream-owned reasoning and validation steps succeed; failed preconditions return typed refusals and produce no child state. Admitted transitions emit cryptographically linked receipts verifiable offline without contacting an operator or cloud coordinator.

## 2. Core Technical Capabilities

| Capability | Mechanism / Authority | Notes |
|---|---|---|
| **RDF, SPARQL, Validation & Rules** | `purrdf 5.1.0` (crates.io) | RDF 1.2 codecs, SPARQL 1.1/1.2, SHACL, ShEx 2.1, Datalog / stratified fixpoint, RDF/RDFS/OWL-RL entailment. |
| **Notation3 Logic & Proofs** | Vendored `src/n3_engine` | Origin `purrdf crates/n3 @2223f89`, including P01 proof-checker hardening. Separate logic tier (`n3` op), never silently down-converted to a dataset. |
| **SQL-in-RDF Edge Analytics** | `frozen-duckdb 2.0.2` (`duckdb` feature, opt-in) | RDF ASTs (`sql-ast.ttl`) validated by SHACL before pushdown to DuckDB. 35 PEG-generated statement classes; typed `REFUSAL-01..04`. `tests/sieve_court.rs` witnesses 1,000,000-row in-engine `GROUP BY` reduction into a 64-row default envelope; oversized results refuse with `ResourceLimit`. |
| **Elixir AST-in-RDF** | `graphlaw::elixir_ast` | Source → AST → RDF Turtle → domain-separated `SHA-512[..32]` seal → quoted-JSON → emit → SHACL conformance, unsafe-call refusal, and bound-limit checks. |
| **Content Addressing & Receipts** | RDFC-1.0 + `sha2::Sha512` + `ed25519-dalek =2.2.0` | `ni:///sha-512;` state IDs; 99-byte causal frame hashing (`SHA-512[..32]` chain in `src/receipt_chain.rs::frame`); Ed25519 attestations over caller-supplied seeds. |
| **Typed Refusal Boundary** | `Plan::admit` / `graphlaw-verify` | First violated precondition refuses with `PlanRefused { index, action, missing, violated_absent }`. `graphlaw-verify` replays plans and verifies Ed25519 receipts offline (`ADMITTED` exit 0 / `REFUSED` exit 1). |
| **Dialect Routing** | `dialect::sniff` | Routes 14 dialects (dataset syntaxes, N3, ShExC/J, SPARQL, SQL-in-RDF); ambiguous input refuses with `Ambiguous` instead of guessing. |

**Production rule:** GraphLaw does not reimplement W3C standards algorithms or build a custom relational engine; it composes pinned upstream authorities and owns the admission, refusal, and receipt boundary.

## 3. Target Runtimes & ABI Surface

- **Rust (native):** Core library plus standalone CLIs (`graphlaw-verify`, `graphlaw-registry`, `graphlaw-genesis`, `graphlaw-attest`, `graphlaw-run-eh`). Default `graphlaw` build omits `frozen-duckdb`, `bindgen`, and `clang-sys`.
- **WebAssembly (`wasm32-wasip1`):** Single `graphlaw-wasm` artifact hosted under `wasmtime 48` (W3C exception handling). Library facade also compiles under `wasm32-unknown-unknown` without WASI imports. Wire surface is pinned by `contracts/abi-manifest.json` (**39 hashed ABI ops**).
- **BEAM / Elixir:** `graphlaw_ex/` wrapper executes the same WASM artifact under `wasmtime`.
- **JS / TypeScript:** `@seanchatmangpt/graphlaw` wraps the WASM module for Node/browser consumers (see Known Limits regarding sync/publish state).

## 4. Verification Snapshot (`v26.12.18` / `1dc3cb9`)

- **Supply chain:** `cargo deny` clean.
- **Feature matrix:** 4/4 feature flags verified.
- **Unit tests:** 240/240 library tests passing.
- **Integration tests:** 2,417 integration tests passing.
- **Elixir AST court:** 55/55 `elixir_ast_court` tests passing (covers round-trips, `SHA-512[..32]` tamper rejection, SHACL conformance, unsafe-call/injection refusals, and bounds).
- **Conformance & parity:** Vendored W3C RDF 1.1 syntax court (`w3c_conformance`), N3/Datalog/OWL-RL agreement court (`differential`), and native-vs-WASM differential court (`wasm_native_differential`). Out-of-tree `pm4pytest/graphlaw` suite exercises real binaries over subprocess in CI.

## 5. Defense / Mission-Systems Fit

1. **Disconnected Fail-Closed Decision Gates:** Evaluates policy preconditions locally and refuses non-compliant actions with structured diagnostics when cloud/HQ links are denied or intermittent.
2. **Offline-Verifiable Audit Trails:** Allows an independent verifier with only the start state, candidate plan, receipt store, and trusted Ed25519 public key to validate an execution chain without network access or trusting the operator.
3. **Bounded Edge Data Reduction:** Pushes declarative aggregations into embedded columnar execution and caps output envelopes, reducing telemetry volume before transmission while binding the query AST and parameters to a `ni:///sha-512;` receipt.
4. **AST-Level Policy Gating (BEAM/Elixir):** Represents Elixir modules as RDF graphs for SHACL validation, cyclomatic/unsafe-call auditing, and tamper-evident sealing prior to deployment.

## 6. What This Does Not Replace / Known Limits

- **Not a complete security architecture:** GraphLaw does not replace host OS/kernel/hypervisor hardening, network segmentation, hardware roots of trust, physical security, or incident response. Memory-safety guarantees for native builds do not extend into linked C/C++ code when the optional `duckdb` (`frozen-duckdb`) feature is enabled.
- **Not a KMS, HSM, or FIPS-validated module:** Ed25519 signing keys come from caller-supplied seeds with no built-in RNG or key-custody subsystem. Cryptographic primitives (`sha2`, `ed25519-dalek`) are not claimed to be FIPS 140-3 validated.
- **Trust & operational boundaries:** A receipt proves consistency with the admitted state transition and possession of the signing key; it cannot prevent key compromise, side-channel attacks, host tampering during execution, or garbage/malicious data submitted prior to admission.
- **No formal total-correctness proof:** High test counts and property/differential courts reduce regression risk; they do not prove the absence of defects in GraphLaw, `purrdf`, `frozen-duckdb`, or `wasmtime`.
- **WASM footprint:** The pinned DuckDB-linked `wasm32-wasip1` artifact is **62,909,469 bytes** (~60 MiB; policy ceiling 128 MiB in `tests/wasm_size_court.rs`), suitable for edge servers/gateways rather than constrained microcontrollers.
- **ABI & packaging discrepancies to note:**
  - The hashed manifest covers **39 ABI ops**; `src/abi.rs::dispatch` contains 40 match arms because `duckdb` is dispatched outside the hashed table.
  - `js/npm/wasm/graphlaw.wasm` and `js/npm/src/generated/artifact-meta.ts` are noted in `README.md` as +68 bytes stale pending sync; npm publishing is blocked on one-time Trusted Publisher setup.
  - `v26.12.18` is not currently published on crates.io (consume via git; `cargo publish --dry-run` on a clean tree is not asserted).
- **Licensing review required for procurement:** `Cargo.toml` declares `license = "MIT"`, while `README.md` references `LICENSE.md` (P28 Sovereign Invariant License v2.1.0, `urn:graphlaw:license:p28-sil:v2.1.0-sovereign`). Contracting teams should reconcile the governing license terms before adoption.
