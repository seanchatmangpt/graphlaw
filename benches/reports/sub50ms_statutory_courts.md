# sub50ms_statutory_courts

As of 2026-12-18: **the timing figures below are historical (from the 2026-10-26
run) and were not re-run in this pass.** Re-verified against sources on this
date: ceilings (500 µs / 5 ms / 30 ms, 40 ms budget, 50 ms strict) and iteration
counts (full run SHACL 2,000, N3 400; `--quick` 400 / 100) match
`benches/statutory_boundary_50ms.rs` (lines 21, 138-141, 250-267); the
`[[bench]]` entry exists in `Cargo.toml`.

Corrections applied 2026-12-18 after source audit:
- Hash primitive is **SHA-512-32** (`sha2::Sha512`, truncated to 32 bytes in
  `src/duckdb_eval.rs`), NOT BLAKE3.
- N3 leg runs the vendored **`graphlaw::n3`** engine with
  `ReasonerOptions { proof: true, ..ReasonerOptions::default() }`, NOT
  `purrdf::n3` and NOT `src/law.rs::reason_n3_bounded`'s stricter ABI `N3_MAX_*`
  caps.
- `benches/statutory_boundary_50ms.rs` now wraps receipt inputs/outputs in
  `std::hint::black_box` inside the loop and calls `std::process::exit(1)` on
  gate failure (previously it only printed `GATE FAILURE` and exited 0).

Statutory boundary benchmark report: the 80/20 EU-AI-Act operational envelope
(Art. 12 logging, Art. 14 fail-closed oversight, Art. 15 deductive
traceability), measured on the real `graphlaw` pipeline — real SHA-512-32 receipt
folds, real SHACL validation over a real candidate state, real bounded N3
derivation with proofs over quarantined `{ ... }` formulas. No mocks, no
sleeps; every leg asserts on real output state and every gate can fail
(incomplete fixpoints fail the gate by construction).

## Method

- Harness: `benches/statutory_boundary_50ms.rs` (harness = false, nearest-rank
  quantiles over per-iteration `Instant` samples).
- Fixtures sized to the directive's operational sweet spot: receipt legs over
  a 4 KiB canonical statement + 3 params; SHACL over a ≤ 64-quad candidate
  state (degree ≤ 8) against a depth ≤ 2 closed shape (id/acct/qty cardinality
  + datatype + IRI nodeKind); N3 over a policy program with two formula
  rules (threshold + halt) and a `math:greaterThan` builtin gate via vendored
  `graphlaw::n3` with `ReasonerOptions { proof: true, ..ReasonerOptions::default() }`.
- Fail-closed legs assert the invariant, not the timing: the conforming
  candidate must conform 400/400 (2,000/2,000 full) and the violating
  candidate (undeclared `ex:ghost` property under `sh:closed`) must be
  halted 100% of runs. An incomplete N3 fixpoint panics the bench.
- Machine disclosure: 100,000 receipt iters, 2,000 SHACL iters, 400 N3
  iters, macOS aarch64, `cargo bench --bench statutory_boundary_50ms`
  (profile `bench`, optimized).

## Historical measured results (2026-10-26 run; NOT re-measured on 2026-12-18)

| Gate | Leg | p50 | p95 | p99 | Ceiling | Verdict |
|---|---|---|---|---|---|---|
| Art. 12 receipt issuance | `admitted_statement_hash` (full re-absorb) | 2,750 ns | 2,834 ns | 3,041 ns | 500 µs | PASS (164× headroom) |
| Art. 12 receipt issuance | `fold_params_anchored` | **125 ns** | 125 ns | 125 ns | 500 µs | PASS (flat across 100k iters) |
| Art. 14 SHACL boundary | `validate_candidate` (conforming) | 63,334 ns | 69,667 ns | 74,666 ns | 5 ms | PASS (67× headroom) |
| Art. 14 SHACL boundary | `failclosed_halt` (violating → halt) | 70,375 ns | 73,375 ns | 81,917 ns | 5 ms | PASS |
| Art. 15 bounded N3 proof | `n3_derive_proof` (formula rules + `math:*`, proofs on) | 30,292 ns | 31,125 ns | 38,375 ns | 30 ms | PASS (780× headroom) |

**End-to-end: sum of gate p99s = 195.1 µs against the 40 ms budget — 205×
headroom under the strict 50 ms ceiling.** `overall: ALL GATES PASS`.

## Reproduce

```sh
cargo bench -p graphlaw --bench statutory_boundary_50ms -- --quick
```

(The full run drops `-- --quick`; iteration counts are printed in the header.
Gate verdicts are recomputed per run — a gate that cannot fail is not a
gate.)

## Structural comparison (incumbent columns are claims, not benchmarks)

The incumbent columns are **structural claims drawn from vendor-documented
architecture**, not numbers measured here. The Sovereign column carries this
run's measured numbers.

| Statutory invariant | Incumbent graph DBs (Stardog, GraphDB) | Frontier-AI / wrapper stacks | Sovereign substrate (`graphlaw_wasm`) |
|---|---|---|---|
| Art. 12 wire receipt | Narrative `explain` diagnostics; no sealed artifact | Ephemeral prompt logs; LLM-as-judge (probabilistic) | **Historical 125 ns p99 (2026-10-26)** anchored SHA-512-32 fold; seal at the boundary |
| Art. 14 oversight halt | Server-side; no in-process fail-closed sandbox halt | Cloud round-trip; async tool-call timeouts | **Measured 82 µs p99** halt: candidate state → non-conformance → stop, in-process |
| Art. 15 proof search | Cost-based planners; derivation path not sealed | Stochastic steps; no closed derivation object | **Measured 38 µs p99** bounded derivation, proofs emitted, fail-closed on incompleteness |
| Portability & footprint | JVM/Lisp server runtimes; server-only | Cloud REST; data leaves the perimeter | **Measured 60,880,445 B single wasm32-wasip1 module**, zero network |

## Witnesses (all from this tree)

- `graphlaw_wasm.wasm` — 60,880,445 B at the 2026-10-26 run (the artifact today is
  62,909,537 B, the 2026-10-29 GL28-13 relink, `priv/graphlaw.wasm` re-read
  2026-11-09; `tests/wasm_size_court.rs` carries the live ceiling), links and executes N3 inside the
  module (`wasm_abi` 71 passed, `chicago_cross_authority` 25 passed,
  `wasm_n3_admission` 3 passed, `wasm_size_court` 4/4).
- Receipt hot path: `benches/tc_hot_01.rs` (anchored fold ≤ 250 ns p99
  reference, consistent with this run's flat 125 ns).
- Migration + audit receipts: `receipts/2026-10-25-n3-upstreaming-purrdf.md`
  (archived out of the tree; `git show 095ce07:receipts/2026-10-25-n3-upstreaming-purrdf.md`).

## Honest caveats (binding)

1. Incumbent columns are structural claims from vendor-documented
   architecture — not benchmarked here, and Stardog's `explain` does emit
   proof trees; the defensible differentiator is sealed, machine-checkable
   wire artifacts vs. narrative diagnostics, plus in-sandbox execution.
2. The 2026-10-25 audit
   (`docs/reference/n3-audit-100-report.md`, read it for the current verdict) held verdict
   **conditional**: the N3 proof pipeline's court coverage is being closed in
   the current fix wave. This bench is now a positive witness for Art. 15
   latency and completeness (incomplete fixpoints fail the gate), but it does
   not substitute for those courts.
3. Numbers are from one host (macOS aarch64), bench profile, iteration
   counts as disclosed. Reruns recompute verdicts.
