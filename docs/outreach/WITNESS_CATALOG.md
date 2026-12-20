# GraphLaw Red-Witness Court Catalog

A curated evaluator index of real, runnable integration test courts in
[`tests/`](../../tests/) — every entry cites an existing file and provides an
exact `cargo test --features abi,duckdb --test <name>` command. Across the
repository there are **114** `*_court.rs` binaries and **11** `*_matrix.rs`
binaries (including **14** `cacp_*_consolidated_court.rs` and **10**
`jtbd_*_matrix.rs` suites).

> **How to read this catalog:** Each court follows Chicago-pure outer-boundary
> discipline — positive invariants are paired with real negative mutants
> (tampered digests, malformed inputs, over-budget loops, injection attempts,
> or policy bypasses) through real GraphLaw boundaries (`abi::call`,
> `abi::call_json`, compilers, and receipt stores) with no mocks.

---

## 1. Flagship Consolidated Courts

| Court File | Run Command | Evaluator Takeaway |
| --- | --- | --- |
| [`tests/elixir_ast_court.rs`](../../tests/elixir_ast_court.rs) | `cargo test --features abi,duckdb --test elixir_ast_court` | Proves full Elixir source → AST → RDF → seal → quoted-JSON → emit round-trip determinism, complexity metrics, and structural refusal on tampered ASTs. |
| [`tests/chicago_sniff_dialect_court.rs`](../../tests/chicago_sniff_dialect_court.rs) | `cargo test --features abi,duckdb --test chicago_sniff_dialect_court` | Verifies hostile dialect sniffing, newline/size bounds (`MAX_REQUEST_BYTES`), and typed refusals across `abi::call` and `dialect::parse_rdf_typed`. |
| [`tests/genesis_consolidated_court.rs`](../../tests/genesis_consolidated_court.rs) | `cargo test --features abi,duckdb --test genesis_consolidated_court` | Consolidates Genesis law courts (Datalog, digest, Rust, SHACL, TBox pin) verifying constitutional invariants against live fixtures. |
| [`tests/gall_consolidated_court.rs`](../../tests/gall_consolidated_court.rs) | `cargo test --features abi,duckdb --test gall_consolidated_court` | Runs the GALL fixture-pair battery through the real `graphlaw-genesis` binary under `env -i` to prove gate non-vacuity on every run. |
| [`tests/op_core_consolidated_court.rs`](../../tests/op_core_consolidated_court.rs) | `cargo test --features abi,duckdb --test op_core_consolidated_court` | Covers core ABI op families (canonical modes, carriers, columnar, core utils) with paired positive and negative assertions. |
| [`tests/op_surface_consolidated_court.rs`](../../tests/op_surface_consolidated_court.rs) | `cargo test --features abi,duckdb --test op_surface_consolidated_court` | Exercises governance, IRI, N3 proof, parse/convert, reasoner, shapes lint/schema, and SPARQL update ops through `abi::call_json`. |
| [`tests/n3_engine_consolidated_court.rs`](../../tests/n3_engine_consolidated_court.rs) | `cargo test --features abi,duckdb --test n3_engine_consolidated_court` | Combines hostile N3 fuzzing, reasoner budget cliffs, purrdf corpus checks, proof forgery rejection, and proof round-trips in one binary. |
| [`tests/n3_proof_consolidated_court.rs`](../../tests/n3_proof_consolidated_court.rs) | `cargo test --features abi,duckdb --test n3_proof_consolidated_court` | Verifies N3 hypothesis isolation, limit censuses, proof leases, proof pipelines, and quantifier handling. |
| [`tests/abi_consolidated_court.rs`](../../tests/abi_consolidated_court.rs) | `cargo test --features abi,duckdb --test abi_consolidated_court` | Enforces ABI resource caps (`op_law` step cap, `op_datalog` rule/fact caps), numeric digit limits (`ResourceLimit`), and response builder contracts. |
| [`tests/surface_manifest_consolidated_court.rs`](../../tests/surface_manifest_consolidated_court.rs) | `cargo test --features abi,duckdb --test surface_manifest_consolidated_court` | Recomputes registry/surface digests, checks MCP manifest byte identity, and enforces typed `ResourceLimit` refusals. |

---

## 2. Security, Sandbox, WASM & Receipt Courts

| Court File | Run Command | Evaluator Takeaway |
| --- | --- | --- |
| [`tests/wasm_abi_consolidated_court.rs`](../../tests/wasm_abi_consolidated_court.rs) | `cargo test --features abi,duckdb --test wasm_abi_consolidated_court` | Runs the GWS-10 cold-chain pipeline in WASM, checks byte-identical WASM copies against `WASM_CAPABILITY_SET.md`, and tests WASM Datalog refusals. |
| [`tests/wasm_runtime_consolidated_court.rs`](../../tests/wasm_runtime_consolidated_court.rs) | `cargo test --features abi,duckdb --test wasm_runtime_consolidated_court` | Verifies WASM N3 admission, binary size budgets, and sandbox enclosure boundaries. |
| [`tests/chicago_hooks_wasm_host_court.rs`](../../tests/chicago_hooks_wasm_host_court.rs) | `cargo test --features abi,duckdb --test chicago_hooks_wasm_host_court` | Tests blank-node/refuse-guard ordering in `graphlaw::hooks` and WASI host-source isolation contracts. |
| [`tests/gws4_ipc_injection_court.rs`](../../tests/gws4_ipc_injection_court.rs) | `cargo test --features abi,duckdb --test gws4_ipc_injection_court` | Proves in-WASM DuckDB receives corpus data across the IPC linear-memory boundary without host filesystem access. |
| [`tests/attach_bypass_court.rs`](../../tests/attach_bypass_court.rs) | `cargo test --features abi,duckdb --test attach_bypass_court` | Blocks comment-camouflaged SQL `ATTACH` allowlist bypasses (`/* ... */ ATTACH`, `-- ... \n ATTACH`, nested comments). |
| [`tests/chicago_duckdb_columnar_ocel_court.rs`](../../tests/chicago_duckdb_columnar_ocel_court.rs) | `cargo test --features abi,duckdb --test chicago_duckdb_columnar_ocel_court` | Verifies 5-table Parquet columnar round-trips, SQL-in-RDF execution over Parquet views, and cold-chain OCEL Hive-partition checks. |
| [`tests/chicago_refusal_budget_smon_court.rs`](../../tests/chicago_refusal_budget_smon_court.rs) | `cargo test --features abi,duckdb --test chicago_refusal_budget_smon_court` | Tests SQL AST refusal shapes, SHACL cyclic recursion (`Gfp`) over-budget refusals, and self-monitoring `kh:query` malformed-input gates. |
| [`tests/chicago_query_ledger_court.rs`](../../tests/chicago_query_ledger_court.rs) | `cargo test --features abi,duckdb --test chicago_query_ledger_court` | Proves content-addressed ledger persistence, chain verification, gap markers, sidecar tamper-evidence, and crash recovery on real temp files. |
| [`tests/chicago_receipt_atomicity_v2_court.rs`](../../tests/chicago_receipt_atomicity_v2_court.rs) | `cargo test --features abi,duckdb --test chicago_receipt_atomicity_v2_court` | Pins `ReceiptStore` atomic writes, temp-sweep/tamper refusals, and `receipt_fold` v1/v2 `SHA-512[..32]` golden vectors. |
| [`tests/receipt_chain_consolidated_court.rs`](../../tests/receipt_chain_consolidated_court.rs) | `cargo test --features abi,duckdb --test receipt_chain_consolidated_court` | Verifies causal ordering, store crash resilience, chain validation, and epoch migration ports. |
| [`tests/receipt_store_consolidated_court.rs`](../../tests/receipt_store_consolidated_court.rs) | `cargo test --features abi,duckdb --test receipt_store_consolidated_court` | Rejects hostile IRIs/literals with typed refusals before writing to the receipt store. |
| [`tests/chicago_ddl_receipt_refusal_court.rs`](../../tests/chicago_ddl_receipt_refusal_court.rs) | `cargo test --features abi,duckdb --test chicago_ddl_receipt_refusal_court` | Pairs `ddl::extract` → `ddl::pddl` compilation with `SHA-512[..32]` receipt tamper refusals and `docs/refusals.md` registry parity. |
| [`tests/chicago_authority_stability_court.rs`](../../tests/chicago_authority_stability_court.rs) | `cargo test --features abi,duckdb --test chicago_authority_stability_court` | Validates API stability, authority manifests, and backend pins against negative mutants via `abi::call_json` and `registry`. |
| [`tests/chicago_kat_qualification_court.rs`](../../tests/chicago_kat_qualification_court.rs) | `cargo test --features abi,duckdb --test chicago_kat_qualification_court` | Checks BLAKE3 KAT vectors with 1-bit flip witnesses, mutant-marker scanning anti-vacuity, and qualification-algebra temporal/inheritance refusals. |
| [`tests/chicago_n3_outer_boundary_court.rs`](../../tests/chicago_n3_outer_boundary_court.rs) | `cargo test --features abi,duckdb --test chicago_n3_outer_boundary_court` | Drives `parse` (`n3`), `n3`, `n3_prove`, and `n3_check` through raw `abi::call` and `abi::call_json` with paired negative mutants. |
| [`tests/determinism_court.rs`](../../tests/determinism_court.rs) | `cargo test --features abi,duckdb --test determinism_court` | Proves byte-determinism across N=100 fresh seal iterations and real cross-run executions. |
| [`tests/two_verifier_court.rs`](../../tests/two_verifier_court.rs) | `cargo test --features abi,duckdb --test two_verifier_court` | Confirms two independent verifier instances agree byte-for-byte on `H_query = Fold(h_ast, P_params)`. |
| [`tests/shacl_consolidated_court.rs`](../../tests/shacl_consolidated_court.rs) | `cargo test --features abi,duckdb --test shacl_consolidated_court` | Enforces SHACL boundary cliffs, recursion depth guards, and evaluation budgets. |
| [`tests/ddl_consolidated_court.rs`](../../tests/ddl_consolidated_court.rs) | `cargo test --features abi,duckdb --test ddl_consolidated_court` | Verifies Arrow schema JSON emission and DDL extraction invariants. |
| [`tests/policy_consolidated_court.rs`](../../tests/policy_consolidated_court.rs) | `cargo test --features abi,duckdb --test policy_consolidated_court` | Runs real-data falsifiers for FOND strong-cyclic policy admission with no mocks. |
| [`tests/standalone_guards_consolidated_court.rs`](../../tests/standalone_guards_consolidated_court.rs) | `cargo test --features abi,duckdb --test standalone_guards_consolidated_court` | Bundles Datalog closure-explosion caps, `DeriveN3` tier gates, default-feature leak checks, 768-byte `PccfV2` frame checks, and SQL `FROM` validation. |
| [`tests/proof_receipt_misc_consolidated_court.rs`](../../tests/proof_receipt_misc_consolidated_court.rs) | `cargo test --features abi,duckdb --test proof_receipt_misc_consolidated_court` | Checks pre-hash byte caps, canonical lease digests, and receipt-chain golden vectors. |
| [`tests/governance_ocap_consolidated_court.rs`](../../tests/governance_ocap_consolidated_court.rs) | `cargo test --features abi,duckdb --test governance_ocap_consolidated_court` | Audits non-GALL inventory, object-capability (`ocap`) gating, and OCEL export invariants. |
| [`tests/counterparty_sanctions_consolidated_court.rs`](../../tests/counterparty_sanctions_consolidated_court.rs) | `cargo test --features abi,duckdb --test counterparty_sanctions_consolidated_court` | Exercises step-0 counterparty screening, UBO sanctions checks, and hostile ledger input refusals. |
| [`tests/finance_courts_consolidated_court.rs`](../../tests/finance_courts_consolidated_court.rs) | `cargo test --features abi,duckdb --test finance_courts_consolidated_court` | Covers BCBS 239 receipt-bound aggregation, DvP atomic settlement (CPMI-IOSCO P12), and collateral rehypothecation gating (Dodd-Frank §732 / CFTC 1.20). |
| [`tests/runtime_engines_consolidated_court.rs`](../../tests/runtime_engines_consolidated_court.rs) | `cargo test --features abi,duckdb --test runtime_engines_consolidated_court` | Tests `graphlaw-run-eh` exit-code taxonomy, `purrdf` capabilities, and cross-engine cold-chain determinism (native ABI, WASM, COLD-1). |
| [`tests/parity_interop_consolidated_court.rs`](../../tests/parity_interop_consolidated_court.rs) | `cargo test --features abi,duckdb --test parity_interop_consolidated_court` | Verifies byte-identical `rdfc12` canonicalization parity with pre-5.x purrdf, `sa2a-run14-verify` corpus checks, and PL 119-21 / IRC 170(f)(8) dual-engine rail checks. |
| [`tests/p28_lease_insa_consolidated_court.rs`](../../tests/p28_lease_insa_consolidated_court.rs) | `cargo test --features abi,duckdb --test p28_lease_insa_consolidated_court` | Differential courts for INSA chain/law order, lease admission, and lease authorization. |
| [`tests/smon_quarantine_consolidated_court.rs`](../../tests/smon_quarantine_consolidated_court.rs) | `cargo test --features abi,duckdb --test smon_quarantine_consolidated_court` | Covers quarantine admission/vacuity (add `--features pack-tools` for the `smon_tools::pack_tools` module). |
| [`tests/canonical_agi_consolidated_court.rs`](../../tests/canonical_agi_consolidated_court.rs) | `cargo test --features abi,duckdb --test canonical_agi_consolidated_court` | Covers canonical ABI checks plus AGI floor statutory-rule and time-shape Datalog courts. |
| [`tests/evidence_duckdb_ccorp_consolidated_court.rs`](../../tests/evidence_duckdb_ccorp_consolidated_court.rs) | `cargo test --features abi,duckdb --test evidence_duckdb_ccorp_consolidated_court` | Covers evidence-ring concurrency/recovery and C-corp floor Datalog invariants. |
| [`tests/domain_rules_consolidated_court.rs`](../../tests/domain_rules_consolidated_court.rs) | `cargo test --features abi,duckdb --test domain_rules_consolidated_court` | Bundles domain-rule, hooks-rule, and beneficiary time-shape Datalog courts. |
| [`tests/docs_framing_consolidated_court.rs`](../../tests/docs_framing_consolidated_court.rs) | `cargo test --features abi,duckdb --test docs_framing_consolidated_court` | Pins README "First 10 minutes" example outputs, TC-MEGA-FIBO-01 anti-vacuity falsifiers, and admission-fuel sieve framing. |

---

## 3. JTBD Cross-Product Benchmark Matrices (10 Suites)

Every `jtbd_*_matrix.rs` suite exhaustively tests a Job-To-Be-Done across valid
inputs and adversarial/degraded cells through real GraphLaw boundaries:

| Matrix File | Run Command | Evaluator Takeaway |
| --- | --- | --- |
| [`tests/jtbd_abi_matrix.rs`](../../tests/jtbd_abi_matrix.rs) | `cargo test --features abi,duckdb --test jtbd_abi_matrix` | Exercises the 39-op JSON ABI boundary across valid calls, invalid hosts, bad types, oversize payloads, depth-65 nesting, and empty requests. |
| [`tests/jtbd_canon_sha512_matrix.rs`](../../tests/jtbd_canon_sha512_matrix.rs) | `cargo test --features abi,duckdb --test jtbd_canon_sha512_matrix` | Proves deterministic SHA-512 canonical digests (zero BLAKE3) across shared bnodes, named graphs, unicode literals, and reordered triples. |
| [`tests/jtbd_datalog_evidence_matrix.rs`](../../tests/jtbd_datalog_evidence_matrix.rs) | `cargo test --features abi,duckdb --test jtbd_datalog_evidence_matrix` | Verifies stratified Datalog with honest search-completeness evidence, rejecting unstratified cycles and malformed closure declarations. |
| [`tests/jtbd_ddl_projection_matrix.rs`](../../tests/jtbd_ddl_projection_matrix.rs) | `cargo test --features abi,duckdb --test jtbd_ddl_projection_matrix` | Projects ontologies to PostgreSQL/DuckDB DDL with zero SQL-injection escapes, deterministic output, and typed `DdlRefusal` rejection. |
| [`tests/jtbd_n3_proof_matrix.rs`](../../tests/jtbd_n3_proof_matrix.rs) | `cargo test --features abi,duckdb --test jtbd_n3_proof_matrix` | Covers a 15-cell N3 `n3` / `n3_prove` / `n3_check` matrix through `abi::call_json` with no engine shortcuts. |
| [`tests/jtbd_parse_dialect_matrix.rs`](../../tests/jtbd_parse_dialect_matrix.rs) | `cargo test --features abi,duckdb --test jtbd_parse_dialect_matrix` | Tests 6 RDF dialects × 12 payload/attack classes (72 cells) including remote, nested, protocol-relative, `data:`, and `file:` `@context` attacks. |
| [`tests/jtbd_pccf_lease_quarantine_matrix.rs`](../../tests/jtbd_pccf_lease_quarantine_matrix.rs) | `cargo test --features abi,duckdb --test jtbd_pccf_lease_quarantine_matrix` | Validates 9 frame/lease cells across 768-byte PCCF frames, retired 736-byte frames, flipped seal bits, bad profiles, and receipted quarantine gates. |
| [`tests/jtbd_policy_plan_qual_matrix.rs`](../../tests/jtbd_policy_plan_qual_matrix.rs) | `cargo test --features abi,duckdb --test jtbd_policy_plan_qual_matrix` | Exercises policy admission, qualification standing/temporal laws, and capacity admission fail-closed on degenerate inputs. |
| [`tests/jtbd_shacl_shex_matrix.rs`](../../tests/jtbd_shacl_shex_matrix.rs) | `cargo test --features abi,duckdb --test jtbd_shacl_shex_matrix` | Validates a 10-cell SHACL/ShEx/schema-import matrix with bounded depth and malformed datatype-map refusals. |
| [`tests/jtbd_sql_ast_security_matrix.rs`](../../tests/jtbd_sql_ast_security_matrix.rs) | `cargo test --features abi,duckdb --test jtbd_sql_ast_security_matrix` | Compiles RDF SQL-AST safely across a 23-cell injection/security matrix (including bounded vs. unbounded `UPDATE` refusals). |

---

## 4. CACP Regulatory & Custody Consolidated Courts (14 Suites)

Domain-specific statutory, tax, financial-rail, and supply-chain Datalog courts
proving fail-closed enforcement with typed refusal codes:

| Court File | Run Command | Evaluator Takeaway |
| --- | --- | --- |
| [`tests/cacp_501c3_daf_consolidated_court.rs`](../../tests/cacp_501c3_daf_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_501c3_daf_consolidated_court` | Enforces 501(c)(3) EIN matching, non-501(c)(3) recipient refusal (`0xE591`), DAF sponsorship, and beneficiary model gates. |
| [`tests/cacp_anonymity_variance_consolidated_court.rs`](../../tests/cacp_anonymity_variance_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_anonymity_variance_consolidated_court` | Enforces anonymity zero-egress (`0xE597`), missing variance-power (`0xE596`), prohibited pooled custody (`0xE592`), and tenant-bulkhead gates. |
| [`tests/cacp_bank_cent_consolidated_court.rs`](../../tests/cacp_bank_cent_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_bank_cent_consolidated_court` | Proves bank-rail trace digest pinning (`0xE595`) and exact integer-cent conservation (`0xE593`). |
| [`tests/cacp_cargo_custody_consolidated_court.rs`](../../tests/cacp_cargo_custody_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_cargo_custody_consolidated_court` | Enforces cargo chain-of-custody conservation (`0xE133`) and transfer rules (`0xE145`) via ABI JSON and on-disk `.dl` fixture pairs. |
| [`tests/cacp_cmms_multisite_consolidated_court.rs`](../../tests/cacp_cmms_multisite_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_cmms_multisite_consolidated_court` | Verifies CMMS lifecycle (`0xE13D`), rank-integration (`0xE142`), and multi-site asset topology Datalog rules. |
| [`tests/cacp_core_gov_consolidated_court.rs`](../../tests/cacp_core_gov_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_core_gov_consolidated_court` | Covers CACP aggregator-tenant, conflict-of-interest (COI), and core IFR governance gates. |
| [`tests/cacp_custodian_transfer_consolidated_court.rs`](../../tests/cacp_custodian_transfer_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_custodian_transfer_consolidated_court` | Verifies custodian ingestion rules, fixture pairs, constant-source guards, and direct-transfer attestation. |
| [`tests/cacp_floors_ingestion_consolidated_court.rs`](../../tests/cacp_floors_ingestion_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_floors_ingestion_consolidated_court` | Tests statutory floor fixture pairs (`0xE131`) for C-corp and individual AGI ingestion thresholds. |
| [`tests/cacp_irc170f8_irb_consolidated_court.rs`](../../tests/cacp_irc170f8_irb_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_irc170f8_irb_consolidated_court` | Enforces IRC §170(f)(8) acknowledgment completeness (`0xE594`) and intangible religious benefits (IRB) interval gates. |
| [`tests/cacp_lien_subcontract_consolidated_court.rs`](../../tests/cacp_lien_subcontract_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_lien_subcontract_consolidated_court` | Enforces lien-waiver conservation (`0xE13A`), rank-integration (`0xE141`), and subcontract compliance gates. |
| [`tests/cacp_misc_consolidated_court.rs`](../../tests/cacp_misc_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_misc_consolidated_court` | Covers margin and motor-carrier (`MC`) number registration Datalog rules. |
| [`tests/cacp_nte_carrier_consolidated_court.rs`](../../tests/cacp_nte_carrier_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_nte_carrier_consolidated_court` | Enforces Not-To-Exceed (NTE) per-load rate-confirmation and carrier/broker compliance rules. |
| [`tests/cacp_platform_letter_consolidated_court.rs`](../../tests/cacp_platform_letter_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_platform_letter_consolidated_court` | Enforces platform-fee leakage (`0xE150`), time-shape, and letter-interval statutory gates. |
| [`tests/cacp_trust_tax_consolidated_court.rs`](../../tests/cacp_trust_tax_consolidated_court.rs) | `cargo test --features abi,duckdb --test cacp_trust_tax_consolidated_court` | Verifies trust formula-clause misfire (`0xE131`) and trust taxonomy (`0xE137`) fixture-pair statutory gates. |

---

## Quick Evaluator Smoke Run

Run a fast, high-signal cross-section covering AST sealing, dialect security,
ABI boundaries, N3 proofs, SQL-AST security, and DuckDB columnar execution:

```bash
cargo test --features abi,duckdb \
  --test elixir_ast_court \
  --test chicago_sniff_dialect_court \
  --test jtbd_abi_matrix \
  --test jtbd_parse_dialect_matrix \
  --test jtbd_n3_proof_matrix \
  --test jtbd_sql_ast_security_matrix \
  --test attach_bypass_court \
  --test chicago_duckdb_columnar_ocel_court
```
