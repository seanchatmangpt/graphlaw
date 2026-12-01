# HOST-DIALECTS-WAVE

Standing: UNVERIFIED

Index of the host-dialects wave lanes. No gate has been run for this index; every row is open
until a lane receipt embeds real command output. Owned-file columns are indicative lane
leases from the dispatch, not verified against the tree. Backlog items below are quoted from
`BACKLOG.md` in this directory.

## Lanes

| Lane | Subject | Owned files | Gate command | Status |
|---|---|---|---|---|
| 1 | fmam 0x0102 sqlrdf | `src/dialect.rs`, `src/dialect/sniff.rs` | `cargo test -p fmam-core --test host_14_dialects` (run in `/Users/sac/fmam`) | open |
| 2 | N3 liveness bound: iterations stay 4000; debug-build deadline 15s for the n3 budget case | n3 budget court under `tests/` | `cargo test --test host_n3_shacl_hooks_prompt_court` | open |
| 3 | n3_corpus_court + n3_quantifier_court | `tests/n3_corpus_court.rs`, `tests/n3_quantifier_court.rs` | `cargo test --test n3_quantifier_court --test n3_corpus_court` | open |
| 4 | hooks blank-node court | `src/hooks.rs`, hooks court under `tests/` | `cargo test --test hooks_blank_node_binding_court` | open |
| 5 | op_shacl inferred triples | `src/abi/ops/` op_shacl | `cargo test --test host_shacl_extensions_court` | open |
| 6 | sh:js refusal code | `docs/refusals.md`, refusal site in `src/` | `cargo test --test shacl_js_refusal_court --test host_shacl_extensions_court` | open |
| 7 | RDF-star mixed documents | `src/dialect/` RDF-star path | `cargo test --test rdf_star_probe_court` | open |
| 8 | W3C Eval equality | W3C eval court under `tests/` | `cargo test --test w3c_conformance` | open |
| 9 | W3C N3/SHACL/SPARQL/JSON-LD manifests | `scripts/gen_w3c_manifest.sh` (generator, never patch outputs) | `cargo test --test w3c_extra_conformance`, `bash scripts/gen_w3c_manifest.sh` | open |
| 10 | YAML-LD hint route | `src/dialect/sniff.rs` | `cargo test --test host_dialect_matrix` | open |
| 11 | SPARQL breadth | SPARQL courts under `tests/` | `cargo test --test host_sparql_court` | open |
| 12 | ShEx court | ShEx court under `tests/` | `cargo test --test host_shex_court` | open |
| 13 | wasm build + courts (coordinator) | none (coordinator) | `cargo build -p graphlaw-wasm --target wasm32-wasip1 --profile wasm` then `cargo test -p graphlaw-wasm` | open |
| 14 | fmam .aod ordinals 11/12 | none | none | DECLINED pending operator approval |
| 15 | stale docs | `docs/**` | doc re-read vs code | open |
| 16 | registry regeneration (coordinator) | generated registry artifacts, regenerated only | registry sync flow (`graphlaw-registry`) | open |
| 17 | receipts (coordinator) | `receipts/`, `receipts/CHAIN.blake3` | `bash scripts/receipt_chain_sync.sh` | open |
| 19 | skeptic pass A | read-only | adversarial re-run of lane gates | open |
| 20 | skeptic pass B | read-only | adversarial re-run of lane gates | open |

Lane 14: declined pending operator approval. In the fmam repo,
`/Users/sac/fmam/crates/fmam-core/src/bank_01_logic.rs:560` defines `validate_aod_dialect_ordinal`
(doc at :559; falsifier at :1083 states ordinals 6, 11, 12 and >=13 refuse `0xE505`
RefusedUnsupportedDialect). `/Users/sac/fmam/gates/001_aleph_closure.rq:416` pins the `0xE505`
status row; `:787-788` pin the `fmam_graphlaw_call` / `fmam_dialect_sniff` tool names. Verified by
`grep -n` / `sed -n` on disk.

## Wave 2 gap-closing

Standing: UNVERIFIED

Lanes G1-G20. No gate has been run for this section; every row is open until a lane receipt
embeds real command output. Owned files are indicative leases from the dispatch, not verified.

| Lane | Subject | Owned files | Status |
|---|---|---|---|
| G1 | RDF-star scanner dialect-aware | `src/dialect.rs` | open |
| G2 | SHACL Gfp bounds | `src/law.rs` | open |
| G3 | hooks guard | `src/hooks.rs` | open |
| G4 | hooks boundary courts | hooks court files under `tests/` | open |
| G5 | W3C update-syntax ledger | W3C ledger under `tests/` / generator outputs regenerated only | open |
| G6 | sparql kind pins | SPARQL kind pin court under `tests/` | open |
| G7 | dialect matrix pins | `tests/host_dialect_matrix.rs` | open |
| G8 | hooks_max court in n3 file | n3 court file under `tests/` | open |
| G9 | canonical bnode fixtures | bnode fixtures under `tests/` | open |
| G10 | non-dataset dialect court | non-dataset court under `tests/` | open |
| G11 | graphlaw_ex refusal table | `graphlaw_ex/lib/graphlaw_ex/refusal/table.ex` | open |
| G12 | python docs coverage | `docs/python/diataxis/coverage.json` and python docs | open |
| G13 | js limits mirror | `js/npm/src/limits.ts` | open |
| G14 | hooks + wasm docs | hooks and wasm docs under `docs/` | open |
| G15 | wasm local build script | wasm build script under `scripts/` | open |
| G16 | fmam yamlld hint | fmam repo dialect hint (`/Users/sac/fmam`) | open |
| G17 | this ledger | `docs/jira/v26.11.26/HOST-DIALECTS-WAVE.md` | open |
| G18 | hostile-input court | hostile-input court under `tests/` | open |
| G19 | shacl extensions court | `tests/host_shacl_extensions_court.rs` | open |
| G20 | jsonld/rdf12 court tightening | jsonld/rdf12 courts under `tests/` | open |

### Blocked items

- graphlaw_ex `ggen_sync` FM-PACK-008: pack hash mismatch. Remediation: restore the pack, or
  delete `ggen.lock`. Operator call.
- fmam .aod ordinals 11/12: declined (see Lane 14).
- rdflib: not installed.

## Open backlog items (from BACKLOG.md, re-read at write time)

| Id | Item | Status |
|---|---|---|
| B-DEF-1 | Advertise hidden duckdb op in capabilities.ops | OPEN |
| B-DEF-2 | Cargo.toml autobins, runner-eh docs.rs, wildcards, MSRV check, deny.toml expiries (lapse 2026-11-28) | OPEN |
| B-DEF-3 | Lease issued_unix Option, DialectDecl, DeriveN3 types; non_exhaustive on EvaluatorError and ProofLeaseError | OPEN |
| B-DEF-4 | Pool.Leases sharding | OPEN |
| B-DEF-5 | Kill-switch cluster propagation beyond the hook | OPEN |
| B-DEF-6 | ABI version negotiation on the wire | OPEN |
| B-DEF-7 | frozen-duckdb gating | OPEN |
| B-DEF-8 | ReceiptRecord omits DenialPolarity; add `denial: u64` | OPEN |

## See Also

`BACKLOG.md` · `docs/refusals.md`
