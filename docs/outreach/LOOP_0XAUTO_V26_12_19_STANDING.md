# `LOOP-0xAUTO` v26.12.19 — Ecosystem Standing Report (`0xE620`)

**Standing law:** `0xE620` (Truth-Before-Narrative — `EVIDENCED` requires current, verifiable citations; stale or missing proof holds fail closed).
**Audit baseline:** `graphlaw` `HEAD` [`0bd9473`](file:///Users/sac/graphlaw) plus local workspace additions observed `2026-12-19` UTC/PST.
**Bottom line:** `LOOP-0xAUTO` v26.12.19 has a **small, real, tested in-process state machine and framing codecs**—it is **not** a GA autonomous platform, **not** a running daemon, **not** wired for live multi-provider failover, and **not** a full `L1BB-3` / PQC2 implementation.

> **Honest Wire-Format Warning:** The ecosystem currently contains **four incompatible binary/IPC layouts** plus one spec-only protocol: `GLAWARRW` v2 (`128B`, `SHA-512[..32]`), `AOSL` (`64B`, `FLAG_ARROW_SLAB = 1`, `0xEB10`), `FMAM IPC1` (`8B` + `64B` MetaHeader + `BLAKE3`), `Smalt Flight` (FlatBuffers Arrow IPC), and `L1BB-3` (`"L1B3"` / `"CF30"`, spec only). Do not conflate them in outreach or integration claims.

---

## 1. Verified Runnable Code

### Executed in this audit (`graphlaw`)

| Repo | Path | What Actually Runs | Verified Test Result |
| :--- | :--- | :--- | :--- |
| `graphlaw` | [`src/autonomic_loop.rs`](file:///Users/sac/graphlaw/src/autonomic_loop.rs) (519 LOC) | Deterministic 8-state `LOOP-0xAUTO` v26.12.19 FSM (`Sense`, `Ingest`, `Validate`, `Mutate`, `Verify`, `Commit`, `Rollback`, `Refused`), `WIP_CEILING = 1`, monotonic `(epoch, seq)`, `Verify -> Mutate` replan limit, `SHA-512[..32]` receipt chaining, constant-time verify (`ct_eq_bytes`). | **`7 passed; 0 failed`** (`cargo test --lib autonomic_loop`, `0.00s`) |
| `graphlaw` | [`src/blackboard.rs`](file:///Users/sac/graphlaw/src/blackboard.rs) | 64B-aligned `GLAWARRW` v2 Arrow Blackboard arena, bounded capacity, validity bitmap, directory publish/list/load, frame tamper rejection. | **`11 passed; 0 failed`** (`cargo test --lib blackboard`, `0.05s`) |
| `graphlaw` | [`src/egress/arrow.rs`](file:///Users/sac/graphlaw/src/egress/arrow.rs) | Standalone `ArrowEgressHeader` (`128B`, `align(64)`, magic `b"GLAWARRW"`, `v0x0002`, `64B` zero pad, `SHA-512[..32]`). Streaming `duckdb_eval` egress wiring is **still pending**. | **`16 passed; 0 failed`** (`cargo test --lib egress::arrow`, `0.00s`) |
| `graphlaw` | [`tests/arrow_blackboard_court.rs`](file:///Users/sac/graphlaw/tests/arrow_blackboard_court.rs) | Integration court covering arena monotonicity, filesystem exchange, 1-bit flips, truncation, invalid bitmaps, and Rust-to-Python verifier round-trip via [`scripts/verify_arrow_blackboard_header.py`](file:///Users/sac/graphlaw/scripts/verify_arrow_blackboard_header.py). | **`6 passed; 0 failed`** (`cargo test --test arrow_blackboard_court`, `0.13s`) |
| `graphlaw` | [`scripts/test_signal_to_outreach.py`](file:///Users/sac/graphlaw/scripts/test_signal_to_outreach.py) | Tests for [`scripts/signal_to_outreach.py`](file:///Users/sac/graphlaw/scripts/signal_to_outreach.py) outreach/claims-hygiene CLI. | **`9 passed; 0 failed`** (`python3 -m unittest`, `0.954s`) |

### Present on disk in sibling repos (tests **NOT** executed in this audit)

| Repo | Path | Format | Tests Defined (Source Count Only) |
| :--- | :--- | :--- | :--- |
| `glaw` | [`src/blackboard.rs`](file:///Users/sac/glaw/src/blackboard.rs) | `GLAWARRW` v2 verifier (delegates `sha512_32` to `graphlaw`) | `5` `#[test]` functions (not run here) |
| `ash_r2rml` | [`lib/ash_r2rml/arrow_blackboard.ex`](file:///Users/sac/ash_r2rml/lib/ash_r2rml/arrow_blackboard.ex) (307 LOC) | `GLAWARRW` v2 pure-Elixir codec | `0` dedicated `arrow_blackboard_test.exs` file found |
| `ash_pplan` | [`lib/ash_pplan/arrow_blackboard.ex`](file:///Users/sac/ash_pplan/lib/ash_pplan/arrow_blackboard.ex) (185 LOC) | `AOSL` `64B` header codec (`0xEB10` refusal) | `13` tests in [`test/ash_pplan/arrow_blackboard_test.exs`](file:///Users/sac/ash_pplan/test/ash_pplan/arrow_blackboard_test.exs) (not run here) |
| `ash_a2a` | [`lib/ash_a2a/arrow_blackboard.ex`](file:///Users/sac/ash_a2a/lib/ash_a2a/arrow_blackboard.ex) (306 LOC) | `AOSL` `64B` header codec + A2A/MCP framer | `15` tests in [`test/ash_a2a/arrow_blackboard_test.exs`](file:///Users/sac/ash_a2a/test/ash_a2a/arrow_blackboard_test.exs) (not run here) |
| `smalt` | [`lib/smalt/arrow_blackboard.ex`](file:///Users/sac/smalt/lib/smalt/arrow_blackboard.ex) (313 LOC) | `AOSL` `64B` header codec | `9` tests in [`test/smalt/arrow_blackboard_test.exs`](file:///Users/sac/smalt/test/smalt/arrow_blackboard_test.exs) (not run here) |
| `fmam` | [`adapters/arrow_blackboard.rs`](file:///Users/sac/fmam/adapters/arrow_blackboard.rs) (638 LOC) | `AOSL` `64B` `#![no_std]` `#![forbid(unsafe_code)]` codec (fenced `N09`, outside Ring 0 & prod WASM) | `2` `#[test]` functions in [`adapters/aosl_vectors_test.rs`](file:///Users/sac/fmam/adapters/aosl_vectors_test.rs) (not run here) |

*(Note: `osiris/crates/osiris-cognition/src/blackboard.rs` and `smalt/lib/smalt/flight/arrow.ex` are separate domain-local dialects, not `GLAWARRW` v2 or `AOSL`.)*

---

## 2. Contract / Schema / Ontology Artifacts

| Repo | Path | Role | Scope / Status |
| :--- | :--- | :--- | :--- |
| `graphlaw` | [`contracts/loop-0xauto-v26.12.19.schema.json`](file:///Users/sac/graphlaw/contracts/loop-0xauto-v26.12.19.schema.json) | JSON Schema Draft 2020-12 | Defines `LoopReceipt` and `LoopChain` (`wip_ceiling == 1`, `64`-hex digests, 8 states). Contract only; no CI court wired to validate emitted receipts yet. |
| `graphlaw` | [`ontologies/loop-0xauto-v26.12.19.ttl`](file:///Users/sac/graphlaw/ontologies/loop-0xauto-v26.12.19.ttl) (557 lines) | OWL/RDFS ontology | Models `LoopEngine`, `LoopState`, `LoopReceipt`, `Transition`, `WipCeiling`, `ReplanBudget`, `RedWitness`. Zero blank nodes. |
| `graphlaw` | [`ontologies/shapes/loop-0xauto-v26.12.19.shapes.ttl`](file:///Users/sac/graphlaw/ontologies/shapes/loop-0xauto-v26.12.19.shapes.ttl) (96 lines) | W3C SHACL shapes | Validates `loop:LoopReceipt` (`[LOOP-01]`..`[LOOP-08]`, zero blank nodes, `sh:pattern` enums). |
| `graphlaw` | [`contracts/arrow-blackboard-v2.schema.json`](file:///Users/sac/graphlaw/contracts/arrow-blackboard-v2.schema.json) | JSON Schema | `GLAWARRW` v2 header/slab contract. |
| `graphlaw` | [`ontologies/arrow-blackboard.ttl`](file:///Users/sac/graphlaw/ontologies/arrow-blackboard.ttl) | OWL/RDFS ontology | Arrow Blackboard domain model (516 lines). |
| `graphlaw` | [`ontologies/shapes/arrow-blackboard.shapes.ttl`](file:///Users/sac/graphlaw/ontologies/shapes/arrow-blackboard.shapes.ttl) | W3C SHACL shapes | Arrow Blackboard shape constraints. |
| `sjira` | [`docs/reference/RFC-L1BB-0003.md`](file:///Users/sac/sjira/docs/reference/RFC-L1BB-0003.md) | Proposed Standard (v3.0.0) | Spec only for `L1BB-3` (`"L1B3"`, `"CF30"`, `768B` ladder envelope, H0–H3 PQC, `RW-01`..`RW-26`). |
| `sjira` | [`docs/reference/RFC-L1BB-0003_L1BB.md`](file:///Users/sac/sjira/docs/reference/RFC-L1BB-0003_L1BB.md) | Condensed projection | Spec only (parent RFC wins on drift). |

### Observed Spec/Code Drift (Under `0xE620`)

1. **Replan transition wording:** [`src/autonomic_loop.rs`](file:///Users/sac/graphlaw/src/autonomic_loop.rs) enforces a `Verify -> Mutate` replan limit, whereas [`ontologies/loop-0xauto-v26.12.19.ttl`](file:///Users/sac/graphlaw/ontologies/loop-0xauto-v26.12.19.ttl#L45) comments describe `Verify-to-Sense or Rollback-to-Sense`.
2. **Stale cross-repo map:** [`docs/outreach/ARROW_BLACKBOARD_MAP.md`](file:///Users/sac/graphlaw/docs/outreach/ARROW_BLACKBOARD_MAP.md) still states `graphlaw` is the sole repository with runnable `GLAWARRW` v2 code; `glaw` and `ash_r2rml` now carry `GLAWARRW` v2 codecs, and `ash_pplan`, `ash_a2a`, `smalt`, and `fmam` carry `AOSL` codecs.

---

## 3. Unification Docs

| Repo | Path | Length | Note |
| :--- | :--- | :--- | :--- |
| `graphlaw` | [`docs/outreach/ARROW_BLACKBOARD_MAP.md`](file:///Users/sac/graphlaw/docs/outreach/ARROW_BLACKBOARD_MAP.md) | 59 lines | Cross-repo matrix (partially stale; see drift #2 above). |
| `graphlaw` | [`docs/outreach/CLAIMS_HYGIENE_GUARD.md`](file:///Users/sac/graphlaw/docs/outreach/CLAIMS_HYGIENE_GUARD.md) | 28 lines | Banned overclaims vs. defensible engineering statements. |
| `graphlaw` | [`docs/outreach/README.md`](file:///Users/sac/graphlaw/docs/outreach/README.md), [`SBIR_CAPABILITY_BRIEF.md`](file:///Users/sac/graphlaw/docs/outreach/SBIR_CAPABILITY_BRIEF.md), [`STANDARDS_MATRIX.md`](file:///Users/sac/graphlaw/docs/outreach/STANDARDS_MATRIX.md), [`COMPETITIVE_POSITIONING.md`](file:///Users/sac/graphlaw/docs/outreach/COMPETITIVE_POSITIONING.md), [`WITNESS_CATALOG.md`](file:///Users/sac/graphlaw/docs/outreach/WITNESS_CATALOG.md), [`SIGNAL_TO_OUTREACH_PLAYBOOK.md`](file:///Users/sac/graphlaw/docs/outreach/SIGNAL_TO_OUTREACH_PLAYBOOK.md) | — | Outreach/SBIR asset pack (prose/reference docs, not runtime proof). |
| `graphlaw` | [`docs/commercial-signal-brief.md`](file:///Users/sac/graphlaw/docs/commercial-signal-brief.md) | — | Commercial signal brief (untracked local file at audit time). |
| `glaw` | [`BLACKBOARD.md`](file:///Users/sac/glaw/BLACKBOARD.md) | 132 lines | `GLAWARRW` v2 slab exchange spec for `glaw`/`graphlaw`. |
| `anti-llm-cheat-lsp` | [`docs/ARROW_BLACKBOARD.md`](file:///Users/sac/anti-llm-cheat-lsp/docs/ARROW_BLACKBOARD.md) | 139 lines | Doc only; no runnable `GLAWARRW` v2 or `AOSL` codec. |
| `anti-cheat-scorecard` | [`docs/ARROW_BLACKBOARD.md`](file:///Users/sac/anti-cheat-scorecard/docs/ARROW_BLACKBOARD.md) | 77 lines | Doc only; no runnable codec. |
| `anti-llm-cheat` | [`docs/ARROW_BLACKBOARD.md`](file:///Users/sac/anti-llm-cheat/docs/ARROW_BLACKBOARD.md) | 47 lines | Doc only (deprecated crate); no runnable codec. |
| `smalt` | [`docs/ARROW_BLACKBOARD.md`](file:///Users/sac/smalt/docs/ARROW_BLACKBOARD.md) | 60 lines | Documents `AOSL` boundary. |
| `osiris` | [`docs/ARROW_BLACKBOARD.md`](file:///Users/sac/osiris/docs/ARROW_BLACKBOARD.md) | 68 lines | Documents local 6-level HEARSAY-II blackboard (distinct dialect). |
| `fmam` | [`docs/ARROW_BLACKBOARD.md`](file:///Users/sac/fmam/docs/ARROW_BLACKBOARD.md) | 81 lines | Documents fenced `N09` `AOSL` adapter. |
| `wasm4pm` | [`docs/ARROW_BLACKBOARD.md`](file:///Users/sac/wasm4pm/docs/ARROW_BLACKBOARD.md) | 76 lines | Doc only; no runnable codec. |

---

## 4. Unbuilt Targets (Do Not Claim as Shipped)

| Target | Current Reality | Missing to Move to `EVIDENCED` |
| :--- | :--- | :--- |
| **`LOOP-0xAUTO` daemon** | **Unbuilt.** Only an in-process Rust library FSM exists in [`src/autonomic_loop.rs`](file:///Users/sac/graphlaw/src/autonomic_loop.rs). | Long-running supervised process, durable WAL/recovery across crashes, signal/IPC ingress, and restart red-witness court. |
| **Live multi-provider failover** | **Unbuilt.** No live multi-provider routing, health probing, or automatic failover harness exists in `graphlaw` or verified sibling tests. | Real multi-provider integration tests, deterministic refusal/degradation codes, and measured failover cutover/replay receipts. |
| **Full `L1BB-3` / PQC2 stack** | **Spec only.** Defined in [`sjira/docs/reference/RFC-L1BB-0003.md`](file:///Users/sac/sjira/docs/reference/RFC-L1BB-0003.md). Zero repos implement `"L1B3"`, `"CF30"`, the `768B` hash-ladder envelope, or H0–H3 PQC (`ML-KEM`/`ML-DSA`/`SLH-DSA`/`LMS`/`XMSS`). | Runnable wire codec, real cryptographic library integration, cross-language vectors, and `RW-01`..`RW-26` red-witness courts. |
| **Streaming `duckdb_eval` egress wiring** | **Unbuilt.** [`src/egress/arrow.rs`](file:///Users/sac/graphlaw/src/egress/arrow.rs) is a standalone framing codec (Phase 2/3 streaming wiring still pending). | End-to-end streaming batch egress test producing verified `GLAWARRW` v2 frames from real query execution. |
