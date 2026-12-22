# GraphLaw — Commercial Enforcement-Signal Brief

**Package:** `graphlaw` v26.12.18 (Rust 2024, MSRV 1.98; git dependency, not yet on crates.io)  
**Repo:** `https://github.com/seanchatmangpt/graphlaw`  
**Audience:** SBIR Technical Reviewers, Government Program Leads, Compliance & Security Architects

## 1. Live Enforcement Signals Answered
- **Policy & Transition Admission:** Refuses state transitions evaluated through `Plan::admit` that violate declared preconditions; replays actions step-by-step and fails closed with `PlanRefused { index, action, missing, violated_absent }` on the first violated precondition (does not guard mutations that bypass the boundary).
- **Chain-of-Custody & Audit Verification:** `graphlaw-verify` replays a start state, plan, and receipt store offline (zero sockets) and verifies every Ed25519 attestation (`ADMITTED` exit 0 or `REFUSED` exit 1) without trusting the operator to report execution honestly (assumes a trusted caller-supplied public key, intact verifier binary/host, and valid policy rules).
- **Dialect & Analytical Gate Enforcement:** Ambiguous inputs (e.g., TriG vs. ShExC) refuse with `Ambiguous` rather than guessing; optional SQL-in-RDF pushdowns (`duckdb` feature, off by default) enforce SHACL pre-flight checks, typed `REFUSAL-01..04`, and a `ResourceLimit` (`duckdb_result_rows`) row envelope.
- **Receipt-Gated Progression:** `receipt::record` alters the content-addressed state ID, allowing downstream `Step::RequireReceipt` gates to require that a matching recorded receipt is bound to the replayed state (assumes signing-key custody is intact).

## 2. Target Buyer Fit
| Buyer | Enforcement Problem | GraphLaw Boundary |
|---|---|---|
| **SBIR / R&D Evaluators** | Reproducible, auditable autonomous or agentic plans without hand-rolled reasoners | Content-addressed `LawState` + differential courts across pinned upstream engines |
| **Gov / Defense Programs** | Air-gapped, disconnected verification with no cloud coordinator | Offline `graphlaw-verify` CLI + WASI artifact (`graphlaw-run-eh`, wasmtime 48) |
| **Compliance Architects** | Demonstrable policy gating & tamper-evident logs (e.g., technical controls relevant to EU AI Act Art. 12/14/15; not a certification) | SHA-512 (`ni:///sha-512;`) RDFC-1.0 state IDs + Ed25519 receipt/lease attestations |

## 3. Verified Capabilities (Grounded in Repo)
- **Immutable Law-State Core:** `LawState` identified by SHA-512 (`sha2::Sha512` / `ni:///sha-512;`) of its RDFC-1.0 canonical form; `LawState::transition(&Step)` emits a child state + `Receipt` naming the authority, or yields no state on refusal.
- **Three Pinned Authorities (Zero Reimplemented Standards):**
  - `purrdf 5.1.0` (crates.io): RDF 1.2, codecs, SPARQL 1.1/1.2, SHACL, ShEx 2.1, Datalog/stratified fixpoint, RDF/RDFS/OWL-RL entailment.
  - Vendored Notation3 engine (`src/n3_engine`, origin `purrdf crates/n3 @2223f89`): N3 parsing, reasoning, and proofs as a separate logic tier.
  - `frozen-duckdb 2.0.2` (opt-in `duckdb` feature): SQL-in-RDF pushdowns across 35 PEG statement classes; `tests/sieve_court.rs` witnesses a 1,000,000-row GROUP BY reduction inside the default 64-row envelope.
- **14 Sniffed Dialects:** `dialect::sniff` routes Turtle, TriG, N-Triples, N-Quads, RDF/XML, JSON-LD, YAML-LD, TriX, HexTuples, Notation3, ShExC, ShExJ, SPARQL, and SQL-in-RDF.
- **Cryptography & ABI Surface:** Ed25519 (`ed25519-dalek =2.2.0`, caller-supplied seeds, no RNG); machine-readable registry (`registry/capability-registry.json`, Turtle, `op-examples.json`); `contracts/abi-manifest.json` pinned by `tests/abi_manifest_court.rs`.
- **Portable Delivery:** Native Rust lib & CLIs (`graphlaw-verify`, `graphlaw-registry`, `graphlaw-genesis`, `graphlaw-attest`, `graphlaw-run-eh`), WASI module (`graphlaw-wasm`, 62,909,469 B pinned in `registry/ARTIFACTS.sha512`, 128 MB policy ceiling), plus `graphlaw_ex/` (Elixir) and `@seanchatmangpt/graphlaw` (JS/TS) wrappers.
- **Test & Court Infrastructure:** Differential, W3C RDF 1.1 syntax, Chicago validation, and SQL-in-RDF suites live in-tree; the out-of-tree `pm4pytest/graphlaw` suite (in `ggen-marketplace`) is wired as the `external-oracle` CI job in `.github/workflows/ci.yml`.

## 4. Honest Limits & Open Packaging Gaps
- **No Fabricated Metrics or SLAs:** Compaction ratios, ingestion throughput, and latencies are workload-dependent and intentionally uncited. A `statutory_boundary_50ms` bench exists in `Cargo.toml`, but no formal compliance certification or fixed latency figure is claimed.
- **Unverified / Pending Counts:** `README.md` notes the WASM `dispatch` op table (39 hashed ops vs. 40 arms incl. `duckdb`) is `UNVERIFIED` until `tests/wasm_abi` runs with `WASI_SDK_PATH` or `GRAPHLAW_WASM`.
- **Feature & Packaging State:** `duckdb` is opt-in (off by default in `Cargo.toml` per GAP-034) though `graphlaw-wasm` links it. Current `26.12.18` is not published on crates.io (`cargo publish --dry-run` unverified). npm publish is blocked on Trusted Publisher config (GL28-12), and `js/npm/wasm/graphlaw.wasm` is noted as +68 B stale pending sync.
- **License Metadata Reconciliation Needed:** `Cargo.toml` declares `MIT`, while `README.md` points execution/use to the P28 Sovereign Invariant License v2.1.0 (`LICENSE.md`). Confirm governing license terms before procurement.
- **Security & Assurance Non-Goals (Residual Risk):** Fail-closed admission, SHA-512 content addressing, and Ed25519 attestations do **not** eliminate policy-authoring errors, logic bugs, compromised signing keys, privileged host/OS compromise, dependency CVEs, side channels, resource exhaustion outside configured bounds, or defects in `unsafe`/FFI boundaries (including the optional `frozen-duckdb` native archive).
- **No Direct Runtime Tests Executed for This Brief:** Facts above are read directly from `README.md`, `Cargo.toml`, and `src/bin/graphlaw_attest.rs` without claiming a fresh CI/test run.

## 5. Recommended Next Proof Step (Evaluation Path)
1. Run `cargo run --example quickstart_plan`, `refused_plan`, and `receipt_feedback` to inspect real `ni:///sha-512;` receipts and `PlanRefused` output.
2. Run `graphlaw-verify --start state.nt --plan plan.json --receipts ./receipts --trusted-key <hex-public-key>` to validate offline Ed25519 replay.
3. Reconcile license metadata (`Cargo.toml` vs. `LICENSE.md`), sync the stale npm WASM copy, and confirm whether the `duckdb` feature is required for target deployment.
