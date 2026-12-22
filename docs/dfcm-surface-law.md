# dfcm-surface-law

Design for Combinatorial Maximalism (DfCM) for the graphlaw ABI.

- **Status:** Normative
- **Scope:** graphlaw ABI, purrdf capability exposure, ggen wiring seams, verification courts
- **Governing equation:** ΔS_admitted + Φ_lease ≡ R_receipt (mod Σ_PQC)

## 1. Purpose

Traditional surface governance (YAGNI) prunes capabilities to bound human maintenance
cost. Under autonomous agent swarms and ontology-driven projection (ggen), the marginal
cost of exposing a capability approaches zero while the cost of premature pruning, which
blocks unforeseen N x N compositions, dominates.

DfCM replaces surface minimization with mechanically sealed maximalism: expose every
non-plumbing capability of the substrate (purrdf, frozen-duckdb, the vendored n3_engine)
as a first-class, receipted, fail-closed operation, and account for every exclusion as a
registered divergence.

## 2. The five laws

### Law 1: Expose the substrate, do not pre-prune

Any semantic, reasoning, query, validation, or columnar capability in upstream purrdf or
frozen-duckdb MUST be either:

1. exposed through the graphlaw ABI with full authority, cap, and refusal wiring, or
2. listed in the registered divergences (section 4) with an explicit rationale.

Silent omission of an upstream capability is a specification defect.

### Law 2: One fact, zero-cost fan-out (ggen seams)

Capability metadata (crate provenance, `BACKEND_AUTHORITIES` rows, `OpDef` listings in
`src/registry/definitions.rs`, `Step::capability()` mappings in `src/law.rs`, and the
`src/abi.rs` dispatch table) MUST project from one canonical RDF graph via ggen
`inject: true` marked seams. This is the target state. Currently adopted: only the
`BACKEND_AUTHORITIES` rows (`ggen/wiring/templates/backend_authorities.tera`, file
exists; that no other seam is adopted is UNVERIFIED). The `OpDef`,
`Step::capability()` and dispatch-table seams are NOT yet adopted (UNVERIFIED gap).

- Hand-copying capability metadata across Rust, `registry/`, `graphlaw_ex` and `js/` is
  prohibited once a seam is adopted.
- Every template adoption MUST pass a Round-Trip First gate: a zero-byte diff against the
  committed file before any content change.

### Law 3: Total refusals replace minimal surface area

Safety and portability are enforced through typed, fail-closed refusals
(`RefusalKind`/`RefusalCode`), never by omitting operations or compiling them out.

- `#[cfg(target_arch)]` gating of ABI operation registration or exposure is FORBIDDEN.
  Resource caps and host-policy internals (for example `MAX_SESSIONS` and the ATTACH and
  path policy in `src/duckdb_op.rs`) may differ per target, but the op stays advertised and
  refuses typed.
- Capabilities that need host primitives unavailable on wasm32-wasip1 (wall-clock `NOW()`,
  entropy `RAND()`/`UUID()`, OS threads, filesystem or network I/O) MUST stay in the ABI
  and fail closed with a typed refusal where no host source exists. On wasm32-wasip1 the
  host source (`src/wasm_host_source.rs`) is the `std` clock and entropy lowered to WASI
  calls, installed once per process; it is NOT attested (attested injection is an Aleph
  concern and is not implemented here).

### Law 4: Orthogonal composition over bespoke pipelines

Every admitted operation MUST read and emit canonical substrate representations (RDF 1.2
or canonical N-Quads, 5-table Parquet columnar views, or SHA-512-sealed receipts) so the
output of any operation A can be the input of any operation B without bespoke glue.

### Law 5: Independent oracles scale with surface area

Code generation MUST NEVER certify itself. The ggen graph owns names, listings and
dispatch tables. Verification oracles stay hand-written literals on the other side of
the wall:

- `tests/backend_authorities_pin.rs`
- `tests/authority_manifest.rs`
- `tests/canon_parity_rdfc12_court.rs`
- `tests/jtbd_canon_sha512_matrix.rs`
- golden digest pins and CI provenance checks

## 3. Admission criteria for new purrdf ops

A new operation is ADMITTED if and only if all eight gates pass.

| # | Gate | Requirement | Enforcing artifact |
|---|---|---|---|
| 1 | Single authority | Exactly one `BACKEND_AUTHORITIES` row with an honest revision | `src/lib.rs`, `tests/wire_completeness_court.rs` |
| 2 | Graph and seam wiring | Declared in the capability graph; projected into definitions, dispatch and `Step::capability()` | ggen sync, `cargo check --all-targets` |
| 3 | Deterministic resource caps | Explicit `MAX_*` limits; no unbounded recursion or allocation | `src/registry/definitions.rs`, manifest caps |
| 4 | Typed refusals | Every upstream error variant maps to a documented `RefusalKind`; no blanket flattening | `docs/refusals.md`, op refusal court |
| 5 | WASM parity | Compiles unconditionally for wasm32-wasip1; runs deterministically or refuses typed under `GRAPHLAW_WASM` (wasm courts are env-gated by `GRAPHLAW_WASM`, vacuous without it) | `tests/wasi_patch_guard.rs`, wasm court |
| 6 | Receipt and canonical stability | Deterministic SHA-512 receipts under the pinned canon (`RDFC_V2_CORPUS_POLICY`, rdfc12) | `tests/canon_parity_rdfc12_court.rs` |
| 7 | Positive and negative courts | One positive, one negative refusal, one cross-op composition test | `tests/*_court.rs` |
| 8 | Single-chain pin regen | `scripts/regen_pins.sh` completes; any `courts/code-partition/*` update carries an operator receipt | `registry/ARTIFACTS.sha512`, `registry/` |

## 4. Registered-divergence rules

An upstream capability MAY be excluded from the ABI only if it falls in an approved class
and is recorded in the divergence register (`ontologies/dfcm-divergences.ttl` or an
equivalent graph node).

### Approved exclusion classes

1. `plumbing`: internal codecs, crypto primitives or low-level parsers with no standalone
   semantic operation (`purrdf-hash`, `purrdf-zstd`, `purrdf-ed25519`, `purrdf-iri`,
   `purrdf-xsd`, `cdt`, `deflate`, `stack`).
2. `ambient-authority`: needs network, ambient filesystem or non-deterministic external
   state (SERVICE federation, remote LOAD).
3. `digest-breaking`: alternative canonicalization or legacy verification modes
   (nested-refinement canonical labelling, `CheckPolicy::legacy` over the ABI) that would
   invalidate recorded receipts.
4. `unverified-target`: wasm32-wasip1 behavior not yet proven under `GRAPHLAW_WASM`
   (temporary; requires a tracking ticket).

### Register schema (required fields)

- `capability_id`: exact upstream crate and symbol path.
- `exclusion_class`: one of `plumbing`, `ambient-authority`, `digest-breaking`,
  `unverified-target`.
- `rationale`: one-sentence technical justification.
- `review_trigger`: the condition that re-opens admission (for example "WASM host-source
  clock gate verified", or "Never: violates sandbox").

### Enforcement

Two courts enforce the surface law today:

- `tests/wire_completeness_court.rs` checks authority-to-op totality: every
  `BACKEND_AUTHORITIES` row is reachable through an advertised op and every advertised op is
  backed by a row.
- `tests/dfcm_divergence_court.rs` checks the divergence register
  (`ontologies/dfcm-divergences.ttl`): complete fields, closed class vocabulary, unique ids,
  and no excluded surface exposed as an ABI op.

Closed-world enumeration of every upstream purrdf or frozen-duckdb symbol is NOT enforced
(UNVERIFIED gap): exposure decisions are recorded in the register, not derived from the
upstream crates.

## 5. Change protocol (generate, then pin once)

1. Edit the capability graph or divergence register; never hand-edit generated seam regions.
2. Run `ggen sync` and verify zero unintended diffs outside marked regions.
3. Update hand-written oracles (Law 5) in a separate, reviewable commit hunk.
4. Run `scripts/regen_pins.sh`, rebuild wasm32-wasip1, and re-pin `courts/code-partition/*`
   with a receipt.
5. Close with an un-piped `cargo publish --dry-run` on a clean working tree.

## See also

- `docs/jira/v26.11.30/ops-expansion.md`
- `docs/jira/v26.11.30/ops-expansion-exclusions.md`
- `docs/refusals.md`
