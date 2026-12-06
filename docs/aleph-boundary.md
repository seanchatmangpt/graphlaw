# aleph-boundary

What graphlaw is for Aleph, and where the line between graphlaw and Aleph falls.

For Aleph (fmam), graphlaw is the deterministic admission turnstile that turns raw
observations (O) into admitted state (O*). It is not an RDF utility library or a sidecar
database. The BEAM side runs the open world; graphlaw runs the closed world: a
zero-ambient-authority `wasm32-wasip1` or native microkernel. No state delta crosses into
the system unless it parses cleanly, satisfies its shape and entailment laws, runs within
caps, and emits a canonical BLAKE3 receipt.

## Division of sovereignty

| Layer | Responsibility | Failure mode |
|---|---|---|
| BEAM / OTP + Reactor | Concurrency, scheduling, fault isolation, execution leases, saga orchestration | Supervision restart, Reactor compensation |
| Ash membrane (`ash_a2a`, `ash_pplan`, `ash_r2rml`, `ash_surface`) | Domain modeling, resource boundaries, workflow plans, intent routing | Policy rejection before kernel invocation |
| `ash_graphlaw` + AOQ turnstile | Arrow/Parquet memory handoff and ABI marshalling between BEAM and WASM | Schema or ABI boundary refusal |
| graphlaw (purrdf 5.1.0, n3_engine, frozen-duckdb) | Law kernel: LangSec admission, SHACL/ShEx/OWL/Datalog/N3 reasoning, SQL-RDF pushdown, RDF 1.2 canonicalization | Typed deterministic `RefusalKind`/`RefusalCode`; never crashes, never leaks ambient state |
| `ash_affidavit` | Anchors graphlaw receipts into tamper-evident ledger chains | Cryptographic verification failure |

## Jobs only graphlaw does

1. **O to O\* turnstile.** Untrusted observations (A2A payloads, webhooks, R2RML/SQL
   sources) are parsed in all nine RDF formats and columnar frames under strict budgets,
   guarded by SHACL/ShEx before any Reactor step mutates state. The result is a canonical
   dataset plus receipt, or a typed `RefusalKind` that Reactor branches on.
2. **Multi-regime truth engine.** Plan and workflow guards need Datalog and SHACL.
   Policy and compliance need the vendored N3 engine and OWL entailment with inspectable
   proofs. Telemetry and OCEL analytics need frozen-duckdb with purrdf-columnar. Exposing
   every regime as an orthogonal ABI op is the point of the DfCM surface law
   (`docs/dfcm-surface-law.md`).
3. **Portable determinism.** The same artifact runs on a node, a local CLI agent and an
   edge or browser worker. For the same input graph and capability revision, `canon.rs`
   (rdfc12) yields the same canonical N-Quads and BLAKE3 digest everywhere.
4. **Self-describing capability projection.** The capability registry projects into
   `ash_graphlaw` actions, Reactor steps and refusal types through ggen, so the Elixir
   side does not hand-maintain wrappers per op.

## Litmus test: graphlaw or Aleph

Put it in graphlaw if it is a pure, bounded function:

    (G_in, Law, Caps) -> (G_out | Proof | Table, Receipt) or Refusal

Parsing, canonicalization, entailment, Datalog and N3 proof generation, governed SPARQL,
SHACL/ShEx and columnar SQL-RDF belong in the kernel.

Keep it in Aleph (BEAM, Reactor, Ash) if it touches time, retries, network (SERVICE
federation, remote LOAD), multi-tenant key custody, lease accounting or actor lifecycle.
Clock and entropy (`NOW()`, `RAND()`) enter graphlaw through the WASI host source
(`src/wasm_host_source.rs`: `std` clock and entropy lowered to WASI calls, installed once per
process, not attested). Attested injection by Aleph is a design goal, not an implemented gate.

Reactor decides when and under what lease an action runs. graphlaw decides what is true,
what is legal, and what receipt proves it.

## See also

- `docs/dfcm-surface-law.md`
- `docs/WASM.md`
- `docs/refusals.md`
