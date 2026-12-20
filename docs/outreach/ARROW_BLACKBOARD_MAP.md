# Arrow Blackboard & `GLAWARRW` v2 Cross-Repo Map

Concise index separating **runnable code**, **contract/historical docs**, and **specification** for:

1. **`GLAWARRW` v2** — `ArrowEgressHeader` (`128B`, `#[repr(C, align(64))]`) + payload + `64B` zero pad (`SHA-512[..32]` payload digest).
2. **`L1BB-3`** — Branchless L1-Resident Columnar Blackboard & Four-Horizon PQC (`RFC-L1BB-0003`, `64B`/`128B`/`192B`/`768B` wire formats).

> **Claims-hygiene summary:** As of this audit, **`graphlaw` is the only repository among the 12 with runnable `GLAWARRW` v2 code**, and that module is a standalone header/framing codec with unit tests—not yet wired into `duckdb_eval` streaming egress. **None of the 12 repositories currently implement the full `L1BB-3` wire protocol** (`"L1B3"`, `"CF30"`, 768B hash-ladder envelope, or H0–H3 PQC stack). Sibling repos that mention Arrow or blackboards use separate, incompatible wire layouts.

---

## Upstream Specification (`sjira`, Spec Only)

| Artifact | Status | Summary |
| :--- | :--- | :--- |
| [`sjira/docs/reference/RFC-L1BB-0003.md`](file:///Users/sac/sjira/docs/reference/RFC-L1BB-0003.md) | **Spec** (Proposed Standard, v3.0.0, 2026-12-13) | Full normative text for `L1BB-3`: H0–H3 four-horizon PQC layering, 22 capability seams (`CAP-MEM`..`CAP-CBOM-DOSSIER`), wire formats (`128B` `"L1B3"` arena header, `64B` FCD, `64B` ring slot, `768B` hash-ladder envelope, `192B` `"CF30"` inter-domain frame prefix), refusal codes `0xE101`–`0xE827`, and Red Witnesses `RW-01`..`RW-26`. |
| [`sjira/docs/reference/RFC-L1BB-0003_L1BB.md`](file:///Users/sac/sjira/docs/reference/RFC-L1BB-0003_L1BB.md) | **Spec** (Condensed reference, v3.0.0) | Condensed implementation projection of `RFC-L1BB-0003` (parent RFC wins on drift). |

---

## 12-Repository Status Matrix

Status tags: **Runnable (`GLAWARRW` v2)** · **Indirect Dep** · **Separate Dialect** · **Sibling Spec Ref** · **None**.

| # | Repo | `GLAWARRW` v2 | `L1BB-3` | Classification & Evidence |
| :--- | :--- | :--- | :--- | :--- |
| 1 | `graphlaw` | **Partial (runnable codec)** | None | **Runnable (`GLAWARRW` v2):** [`src/egress/arrow.rs`](file:///Users/sac/graphlaw/src/egress/arrow.rs) defines `ArrowEgressHeader` (`128B`, `align(64)`, magic `b"GLAWARRW"`, `schema_version = 0x0002`, `payload_offset = 128`, `TRAILING_PAD = 64`, `reserved: [u8; 24]` over wire bytes `100..128`), `to_bytes`/`from_bytes`, `frame_bytes`/`unframe_and_verify` (length, zero-reserved, zero-pad, constant-time `SHA-512[..32]` check), `ArrowEgressHeaderError`, and `canon_arrow_empty_v1()`. Unit tests cover layout, round-trip, bad magic, tampered reserved, 1-bit payload tamper, nonzero trailing pad, and truncation. `src/duckdb_eval.rs` and `src/attest.rs` call `canon_arrow_empty_v1()` (court: [`tests/chicago_receipt_atomicity_v2_court.rs`](file:///Users/sac/graphlaw/tests/chicago_receipt_atomicity_v2_court.rs)); streaming egress wiring into `duckdb_eval` is still pending (Phase 2/3). **Contract doc (archived):** [`ADR-canonarrow-dual-witness-egress.md`](file:///Users/sac/graphlaw/docs/archive/jira/v26.10.22/ADR-canonarrow-dual-witness-egress.md) (note: archived ADR specifies BLAKE3; live `src/egress/arrow.rs` uses `SHA-512[..32]`). |
| 2 | `glaw` | Indirect dep only | None | **Indirect Dep:** [`glaw/Cargo.toml`](file:///Users/sac/glaw/Cargo.toml) pulls in `graphlaw` (`features = ["abi", "duckdb", "evidentiary-ring"]`). No direct `GLAWARRW`, `ArrowEgressHeader`, or `L1BB-3` references in `glaw/src/`, `README.md`, or `OUTREACH.md`. |
| 3 | `ash_pplan` | None | None | **None:** [`test/frontier_evidence_test.exs`](file:///Users/sac/ash_pplan/test/frontier_evidence_test.exs) probes optional `GraphLawBridge` (fails closed `{:error, {:unsupported, :ash_graphlaw}}` when absent). No Arrow Blackboard wire codec. |
| 4 | `ash_a2a` | None | Sibling RFC only | **Sibling Spec Ref:** [`test/genesis_conformance_test.exs`](file:///Users/sac/ash_a2a/test/genesis_conformance_test.exs#L552-L575) cites `RFC-L1BB-0005` §6 for MCP/A2A slots (`0xE840`–`0xE848`). No `GLAWARRW` v2 or `L1BB-3` columnar blackboard code. |
| 5 | `ash_r2rml` | None | None | **None:** No `GLAWARRW`, `ArrowEgressHeader`, `L1BB-3`, or Arrow Blackboard files in `lib/` or `test/`. |
| 6 | `anti-llm-cheat-lsp` | None | None | **None:** No `GLAWARRW`, `ArrowEgressHeader`, `L1BB-3`, or Arrow Blackboard code. (Hits for `arrow` are Elixir `->` token rules.) |
| 7 | `anti-cheat-scorecard` | None | None | **None:** No `GLAWARRW`, `ArrowEgressHeader`, `L1BB-3`, or Arrow Blackboard code. |
| 8 | `anti-llm-cheat` | None | None | **None:** Legacy/deprecated crate (`publish = false`). No `GLAWARRW`, `ArrowEgressHeader`, `L1BB-3`, or Arrow Blackboard code. (Hits for `arrow` are Elixir `->` AST parsing.) |
| 9 | `smalt` | Separate dialect | None | **Separate Dialect (runnable Arrow IPC writer):** [`lib/smalt/flight/arrow.ex`](file:///Users/sac/smalt/lib/smalt/flight/arrow.ex) builds pure-Elixir Arrow IPC streams via hand-rolled FlatBuffers (`Smalt.Flight.FB`) for `128B` logical settlement rows (`0xFFFFFFFF` continuation / EOS); [`lib/smalt/flight.ex`](file:///Users/sac/smalt/lib/smalt/flight.ex) provides a JSON ticket/`do_get` Flight shim. Incompatible with `GLAWARRW` v2 and `L1BB-3`. |
| 10 | `osiris` | Separate dialect | None | **Separate Dialect (runnable domain blackboard):** [`crates/osiris-cognition/src/blackboard.rs`](file:///Users/sac/osiris/crates/osiris-cognition/src/blackboard.rs) implements a 6-level HEARSAY-II fixed-slot hypothesis blackboard backed by a `16 KiB` `#[repr(C, align(64))]` `BlackboardSlab` (`256 × 64B`). Contract docs: [`RFC-OSIRIS-27.1.1.md`](file:///Users/sac/osiris/docs/RFC-OSIRIS-27.1.1.md), [`PRD-ARD-OSIRIS-26.12.2.md`](file:///Users/sac/osiris/docs/PRD-ARD-OSIRIS-26.12.2.md). Not `GLAWARRW` v2 or `L1BB-3`. |
| 11 | `fmam` | Separate dialect | None | **Separate Dialect (runnable `IPC1` slab codec):** [`packages/py-fmam/fmam/arrow_slab.py`](file:///Users/sac/fmam/packages/py-fmam/fmam/arrow_slab.py) mirrors the `cgap-arrow` `"IPC1"` (`0x49504331`) window format (`8B` prefix + `64B` FNV-1a32 `MetaHeader` + alignment-64 padding carrying `BLAKE3(body)` at `72..104` + body + pad + `8B` EOS). [`crates/fmam-core/src/dflss_arrow.rs`](file:///Users/sac/fmam/crates/fmam-core/src/dflss_arrow.rs) handles op `0x041F` (`dflss_capability`) over `cgap_arrow::ipc` windows (`FLAG_ARROW_SLAB`). Incompatible with `GLAWARRW` v2 (`SHA-512[..32]`) and `L1BB-3`. |
| 12 | `wasm4pm` | None | None | **None:** [`docs/tutorials/cognition_contracts.md`](file:///Users/sac/wasm4pm/docs/tutorials/cognition_contracts.md) documents 55-breed cognition contracts with BLAKE3 receipt chains. No `GLAWARRW` v2 or `L1BB-3` wire codec. |

---

## Wire Format Divergence Cheat Sheet

Do **not** conflate these three binary formats in outreach or integration specs:

| Format | Magic / Framing | Header / Pad | Digest / Integrity | Where Implemented |
| :--- | :--- | :--- | :--- | :--- |
| **`GLAWARRW` v2** | `b"GLAWARRW"`, `v0x0002` | `128B` header (`align(64)`) + payload + `64B` zero pad | `SHA-512[..32]` (`columnar_digest`, `triples_digest`) | `graphlaw/src/egress/arrow.rs` (codec + unit tests only) |
| **`L1BB-3`** | `0x4C314233` (`"L1B3"`), `0x43463330` (`"CF30"`) | `128B` arena, `64B` FCD/slot, `768B` envelope, `192B` prefix | `SHA-512` 8-rung ladder, `AES-256-GMAC/GCM`, `ML-KEM`/`ML-DSA`/`SLH-DSA`/`LMS`/`XMSS` | **Spec only** (`sjira/docs/reference/RFC-L1BB-0003.md`) |
| **FMAM `IPC1`** | `0x49504331` (`"IPC1"`) | `8B` prefix + `64B` `MetaHeader` + align-64 pad + body + pad + `8B` EOS | `FNV-1a32` header seal + `BLAKE3(body)` at `72..104` | `fmam/crates/fmam-core/src/dflss_arrow.rs`, `arrow_slab.py` |
| **Smalt Flight** | Arrow IPC `0xFFFFFFFF` / FlatBuffers | Schema + RecordBatch + EOS (`128B` logical row) | Row validation prior to stream encode | `smalt/lib/smalt/flight/arrow.ex` |

---

## Related `graphlaw` Outreach Docs

- [`README.md`](./README.md) — Asset pack index.
- [`STANDARDS_MATRIX.md`](./STANDARDS_MATRIX.md) — Standards-to-module mapping (includes CanonArrow / `purrdf-columnar`).
- [`CLAIMS_HYGIENE_GUARD.md`](./CLAIMS_HYGIENE_GUARD.md) — Pre-publication guardrail table.
