# PRD-KGC-HOOKS-27.1 & ARD-KGC-HOOKS-27.1 — Cybernetic Autonomic Knowledge-Hook & Multifractal Workflow Engine

- **Document ID:** `PRD-KGC-HOOKS-27.1` / `ARD-KGC-HOOKS-27.1`
- **Status:** Normative (Phase-0 SHA-512 Chain Standing)
- **CalVer / Wire CalVer:** `v27.1` (`v26.12.22` / `0x2612_2100`)
- **Substrate Authority:** `/Users/sac/graphlaw` (`graphlaw::hooks`, `graphlaw::blackboard`, `graphlaw::pccf`, `graphlaw::crypto_profile`, `graphlaw::law`, `graphlaw::autonomic_loop`)
- **Refusal Registry Authority:** `/Users/sac/sjira/rules/graphlaw/refusal_registry.toml`
- **DCAT Policy:** `dcat_enabled = false` (`0xE301`)
- **Crypto Mode:** `SHA-512-CHAIN-PHASE0` (zero legacy 32-byte hash algorithms per `0xE820`; `SHA-512` exclusive)
- **Standing:** `ga_eligible = false`, `pushed = false`, `extraction_mode = "PHASE1_SPEC_ONLY_NO_AUTO_EXTRACT"`, `ml_dsa_87_binding = "UNAVAILABLE_PHASE0_NO_RAW_MLDSA87_SIGNER"`

---

## Governing Equations (Design for Combinatorial Maximalism & Proof-Carrying First)

$$
R \vdash A = \mu(O^*)
$$

$$
\Delta S_{\text{admitted}} + \Phi_{\text{lease}} \equiv R_{\text{receipt}} \pmod{\Sigma_{\text{PQC}}}
$$

Every knowledge-hook materialization, workflow transition, and `ggen` projection MUST be a deterministic, decidable evaluation $\mu(O^*)$ over canonical public ontologies, bounded by a signed, time-boxed authority lease $\Phi_{\text{lease}}$, producing a content-addressed SHA-512 receipt $R_{\text{receipt}}$ (or a typed `0xE***` refusal with zero state mutation).

---

# Part I — Product Requirements Document (`PRD-KGC-HOOKS-27.1`)

## 1. Purpose & DfCM Mandate

KGC-Hooks-27.1 specifies the **Cybernetic Autonomic Knowledge-Hook & Multifractal Workflow Engine** across `graphlaw` (Rust Ring 0 / Core / WASM ABI), `ggen` (Software Lithography projection), `sjira` (refusal registry & autonomic lease control plane), `ash_graphlaw` (BEAM operational bridge), `ash_pplan` (POWL 2.0 / HTN / Saga workflow substrate), and `ash_a2a` (dual MCP + A2A 1.0 conformance membrane).

Under **Design for Combinatorial Maximalism (DfCM)**:

1. **Reject YAGNI & premature pruning:** Do not build narrow vertical hook scripts. Expose and compile the complete orthogonal capability surface of canonical public W3C/IEEE/FIBO ontologies onto one canonical fail-closed substrate.
2. **Typed refusals replace silent omission:** Unsupported dialects, unstratified cycles, unpinned ontologies, profile downgrades, or capacity breaches MUST fail closed with an exact registered `0xE***` refusal code from `/Users/sac/sjira/rules/graphlaw/refusal_registry.toml`.
3. **Decidable fragments only (`0xE301`, `0xE88E`):** Compile-time and Ring 0 admission are restricted to decidable fragments: Notation3 (`graphlaw::n3`), Stratified Datalog (`datalog_evidence` / `datalog_strata`), SQL-in-RDF (`sql_ast` / opt-in `duckdb`), stratified SHACL (`purrdf::shapes`), finite ODRL 2.2 leases, sound POWL 2.0, and HTN/FOND/CP-SAT (`graphlaw::policy`). Zero Turing-complete or unbounded loops.
4. **Compose, don't reinvent:** Wire existing sealed primitives in `graphlaw`, `ggen`, `sjira`, `ash_graphlaw`, `ash_pplan`, and `ash_a2a` rather than duplicating Datalog, SHACL, FOND, lease, or receipt machinery.

## 2. Grounded Substrate Inventory & Honesty Constraints

Per `docs/how-to/use-knowledge-hooks.md` and live source inspection:

| Component | Real Grounded Implementation | Honest Scope & Boundary |
|---|---|---|
| Knowledge Hook Engine | `graphlaw::hooks` (`src/hooks.rs`) | Executes `kh:kind "sparql"` triggers (`SELECT`) and `handler#sparql-construct` actions (`CONSTRUCT`) to fixpoint; `kh:effect "emit-delta"` merges delta + SHA-512 `firing_marker`; `kh:effect "refuse"` acts as a fail-closed fuse (`hook-refused`), leaving prior `LawState` unchanged even if a forged `kh:Firing` marker is supplied. |
| Legacy Hook IRIs vs New KGC-Hooks-27.1 | `KH` (`http://seanchatmangpt.github.io/graphlaw/kh#`) and `HANDLER_SPARQL_CONSTRUCT` in `src/hooks.rs` | Option comparison: (A) retain private `http://seanchatmangpt.github.io/` IRIs across specs vs (B) isolate `KH`/`HANDLER_SPARQL_CONSTRUCT` to the existing `HookPack::load` runtime boundary while authoring all new KGC-Hooks-27.1 specs, `ggen/kgc-hooks/` ontologies/templates, and `rules/kgc_hooks_27_1_ifr.{n3,dl}` with public W3C/IEEE/FIBO prefixes (`rdf`, `rdfs`, `xsd`, `sh`, `odrl`, `prov`, `pplan`, `time`, `qudt`, `earl`, `skos`, `dcterms`, `spdx`) + `urn:oid:` / `urn:uuid:` / `ni:///sha-512;` / `did:` (`DCAT = false`). Option (B) is selected because Option (A) trips the `0xE881` / `0xE301` falsifier (`CHRONON_PRIVATE_HTTP_IRI_FORBIDDEN` / `ONTOLOGY_HYGIENE`) enforced in `tests/kgc_hooks_27_1_ifr_court.rs`; reversible boundary route: a deterministic URI-mapping adapter translates `pplan:Plan` / `urn:oid:` descriptors to `KH` predicates at `HookPack::load` admission without mutating `src/hooks.rs`. |
| SQL-in-RDF | `graphlaw::sql_ast` + opt-in `duckdb` feature (`src/duckdb_op.rs`, `src/duckdb_eval.rs`) | SQL-in-RDF lives strictly in the opt-in `duckdb` op, NOT in `graphlaw::hooks` and NEVER in Ring 0 (`0xE304` forbids DuckDB in Ring 0). |
| Arrow Blackboard | `graphlaw::blackboard` (`src/blackboard.rs`) | Zero-unsafe, 64-byte aligned `GLAWARRW` v2 / `GLAWBB01` columnar slabs, bounded `BlackboardArena` enforcing strict `(epoch, seq)` monotonicity (`EpochRegression`), `O_NOFOLLOW` + atomic write (`fs_atomic::atomic_write`), 64 MiB cap. |
| 768-byte Proof Envelope | `graphlaw::pccf` (`src/pccf.rs`) | Reconciled 768-byte (`12 x 64 B`) `Pccf` (`PCCFV2\0\0` at `0x200`, LE, `OFF_ROOT_SEAL = 0x2C0`); rejects retired 736-byte drafts (`0xE607` registry / `0xE112` legacy); constant-time SHA-512 verification; integer-cent conservation check. |
| Crypto Profile Gate | `graphlaw::crypto_profile` (`src/crypto_profile.rs`) | Separates `0x0014` (`CNSA2-NSS`, `urn:oid:1.3.6.1.4.1.0.20.1`) from `0x0015` (`EU-NATO-HYBRID`, `urn:oid:1.3.6.1.4.1.0.20.2`) (`0xE824`), refuses classical/downgrade algorithms (`0xE401`), refuses disallowed hashes (`0xE820`). |
| Autonomic Loop & Law | `graphlaw::law` (`src/law.rs`) + `graphlaw::autonomic_loop` (`src/autonomic_loop.rs`) | `Step::Hooks`, `SignedLease` (`HMAC-SHA-512` Phase-0 attestation), `Ceiling::{Observe, Select, Construct}`, 8-state `LOOP-0xAUTO` FSM (`WIP_CEILING = 1`, full 64-byte SHA-512 receipt chain). |

## 3. Orthogonal Functional Requirements

- **FR-1 (Public-Ontology Pinning & Zero Blank Nodes):** All governance, compliance, and KGC-Hooks-27.1 IFR packs MUST parse cleanly as RDF/N3 with `DCAT = false` (`0xE301`), zero private HTTP/HTTPS ontology IRIs (`0xE881`), and zero RDF blank-node individuals (`0xE880`).
- **FR-2 (Bounded Deterministic Fixpoint):** `HookPack::materialize` MUST enforce `MAX_ROUNDS = 64`, `MAX_FIRINGS = 10_000`, `MAX_STATE_QUADS = 1_000_000`, `MAX_WORK_QUADS = 200_000`, and `MAX_ADDED_QUADS = 2_048`, failing closed with `ResourceLimit` or `Unsupported` rather than truncating. Trigger bindings carrying blank nodes MUST be refused for emit-delta hooks (`src/hooks.rs`).
- **FR-3 (Fail-Closed Refuse Fuses):** Any `kh:effect "refuse"` hook whose trigger matches MUST abort materialization (`hook-refused`), ignore any caller-forged `kh:Firing` marker, and leave the prior `LawState` byte-identical.
- **FR-4 (Six-Graph Disjointness & Quarantine Isolation):** Operational hook materialization MUST read only `G_ADMITTED` / pinned `G_ONTOLOGY` and NEVER promote or read unverified artifacts from `G_QUARANTINE` without passing SHACL/ShEx quarantine gates (`0xE409`).
- **FR-5 (Zero-Egress Vault Firewall):** Private vault triples or unmasked telemetry MUST NOT egress outside the trusted membrane; any vault confidentiality or zero-egress breach MUST emit active code `0xE597` (`ANONYMITY_ZERO_EGRESS_BREACH`; `0xE549` is `reserved_no_emit` `alias_of 0xE597` and MUST NOT be emitted by new code or rules).
- **FR-6 (Reconciled 768-byte `PccfV2` Conservation):** Every proof-carrying workflow envelope MUST be exactly 768 bytes (`12 x 64 B`), verified in constant time at `OFF_ROOT_SEAL = 0x2C0` via `SHA-512`, and conserve integer-cent / state deltas (`originated == settled + fees + haircuts + deductions + carryforward`; mismatch -> `0xE607`).
- **FR-7 (Cryptographic Profile Purity & ABI v2 SHA-512):** All digests MUST use lowercase `sha512:<128 hex>` or `ni:///sha-512;<86 base64url>`. Profile `0x0014` (`CNSA2-NSS`) MUST NOT admit `SLH-DSA` (`0xE401`), `RSA`, `ECDSA`, `EdDSA`, `ML-DSA-65`, `ML-KEM-768`, or legacy 32-byte hashes (`0xE820`), nor mix with `0x0015` (`0xE824`). In KGC-Hooks-27.1 projected manifests (`compliance.toml`), `allowed_digests` is strictly `["SHA-512"]` and `SHA-384` is explicitly listed in `banned_primitives` alongside `ML-DSA-65` and `RSA`.
- **FR-8 (Kingman Stability, WIP=1 & Lease-Bound POWL 2.0 Actions):** Queue utilization MUST satisfy $\rho \le \rho_{\max} = 0.80$ (`0xE210`); concurrent active mutation WIP MUST NOT exceed `1` (`0xE54B` / `LoopError::WipCeilingExceeded`); every workflow mutation MUST carry a valid non-expired `SignedLease` (`0xE201`) and bind to a verified POWL 2.0 / `AshPPlan` action (`0xE898`).
- **FR-9 (Software Lithography via `ggen`):** `ggen/kgc-hooks/` MUST project `test_policy.toml`, `compliance.toml`, and `ontology_pins.toml` deterministically from `ontology/kgc_hooks.ttl` via SPARQL `.rq` queries and `.tera` templates. Templates MUST NOT hardcode fake `[projection_seal]` digests; genuine seals are validated by `ggen check seal` (`0xE811` on tamper).

## 4. BDD Acceptance Criteria

- **Scenario A (Positive Admission & Fixpoint Saturation):**
  - *Given* a `pplan:Plan` conforming to `kgc_hooks.ttl` (`DCAT = false`, public W3C/IEEE/FIBO + `urn:oid:` IRIs, `0` blank nodes, `0x0014` profile, `SHA-512`, `PccfV2 = 768 B` balanced, $\rho \le 0.80$, `WIP = 1`, unexpired lease, bound POWL 2.0 action)
  - *When* evaluated through `rules/kgc_hooks_27_1_ifr.n3` and `rules/kgc_hooks_27_1_ifr.dl` (`datalog_strata` + `datalog_evidence`) and `HookPack::materialize`
  - *Then* N3 derives `earl:passed`, Datalog derives `kgc_hooks_admitted("WAVE_SEALED_PASS")` with zero `open_blocker` facts, and re-running `HookPack::materialize` on the saturated state yields `0` new firings and identical `LawState::id()`.
- **Scenario B (Refuse Fuse & Forged Marker Resistance):**
  - *Given* a hook pack with a `kh:effect "refuse"` fuse and a state seeded with a forged `kh:Firing` marker matching the refuse hook's trigger row
  - *When* `HookPack::materialize` executes
  - *Then* materialization fails closed with `hook-refused`, ignores the forged marker, and leaves the prior `LawState` ID and quad count unchanged.
- **Scenario C (Red Witness — Hygiene, Quarantine, Vault, Crypto, Conservation, Stability):**
  - *Given* single-fault Red Witness inputs injecting: (1) `dcat:` URI (`0xE301`), (2) private HTTP IRI (`0xE881`), (3) RDF blank node (`0xE880`), (4) `G_QUARANTINE` read (`0xE409`), (5) vault egress leak (`0xE597`), (6) `SLH-DSA` in `0x0014` (`0xE401`) or mixed `0x0014`+`0x0015` (`0xE824`) or non-`SHA-512` digest (`0xE820`), (7) 736 B retired `PccfV2` / 1-bit flip / unbalanced conservation (`0xE607`), (8) $\rho > 0.80$ (`0xE210`) or `WIP > 1` (`0xE54B`), (9) expired lease (`0xE201`) or unbound POWL 2.0 action (`0xE898`), or (10) non-stratified negation cycle (`0xE88E`)
  - *When* evaluated by the IFR rules, `graphlaw::pccf`, `graphlaw::crypto_profile`, or `datalog_strata`
  - *Then* admission fails closed and emits the exact corresponding `0xE***` refusal code.

## 5. Honest Standing & Non-Goals

- Phase-0 standing remains `ga_eligible = false`, `pushed = false`, `crypto_mode = "SHA-512-CHAIN-PHASE0"`, `extraction_mode = "PHASE1_SPEC_ONLY_NO_AUTO_EXTRACT"`, and `ml_dsa_87_binding = "UNAVAILABLE_PHASE0_NO_RAW_MLDSA87_SIGNER"`.
- Full GA hardware custody requires physical FIPS 140-3 HSM custody, 3-AZ Linux `netem` fault evidence, `BIS CCATS` clearance, and Darwin APFS `F_FULLFSYNC` resolution (`0xE308`).

---

# Part II — Architecture & Reference Design (`ARD-KGC-HOOKS-27.1`)

## 6. Stratified Ring Architecture

```
+-------------------------------------------------------------------------+
| Ring 2: Opt-In Analytical & Edge Transport                              |
|   - graphlaw::duckdb_op / sql_ast (feature = "duckdb" only)             |
|   - smalt AoQ v26.12.21 wire frames (crates/aoq-wire, b"AOQ\0")         |
|   - ash_a2a dual MCP 2026-07-28 + A2A 1.0 membrane                      |
+------------------------------------+------------------------------------+
                                     | SignedLease + 768B PccfV2 + GLAWARRW
+------------------------------------v------------------------------------+
| Ring 1: Compile-Time Admission & Software Lithography                   |
|   - ggen/kgc-hooks/ (kgc_hooks.ttl -> test_policy, compliance, pins)    |
|   - rules/kgc_hooks_27_1_ifr.n3 (decidable Notation3 admission rules)   |
|   - rules/kgc_hooks_27_1_ifr.dl (3-stratum Datalog closure & blockers)  |
|   - ash_a2a AshA2a.Verifiers.* + ash_pplan POWL 2.0 / Saga verifiers    |
+------------------------------------+------------------------------------+
                                     | Pure RDFC-1.0 / SHA-512 / #![no_std]
+------------------------------------v------------------------------------+
| Ring 0: Fail-Closed Core Substrate (Zero DuckDB [0xE304])               |
|   - graphlaw::hooks (HookPack fixpoint, MAX_ROUNDS=64, SHA-512 markers) |
|   - graphlaw::pccf (768 B PCCFV2\0\0, OFF_ROOT_SEAL=0x2C0, 0xE607)      |
|   - graphlaw::blackboard (GLAWARRW v2 / GLAWBB01 64 B aligned slabs)     |
|   - graphlaw::crypto_profile (0x0014 vs 0x0015, 0xE401/0xE820/0xE824)   |
|   - graphlaw::autonomic_loop (LOOP-0xAUTO 8-state FSM, WIP_CEILING=1)   |
+-------------------------------------------------------------------------+
```

## 7. Six-Graph Partition & Vault Isolation

| Graph Slot | Canonical Role | Mutability | Boundary Gate |
|---|---|---|---|
| `G_ONTOLOGY` | Public W3C/IEEE/FIBO TBoxes & `kgc_hooks.ttl` | Immutable pinned (`SHA-512`) | `0xE301`, `0xE880`, `0xE881`, `0xE814` |
| `G_STATE` | Content-addressed `LawState` (`RDFC-1.0` SHA-512 ID) | Append via `Step` transition | `0xE112`, `0xE811` |
| `G_HOOKS` | Admitted `HookPack` & IFR rule sets (`.n3`, `.dl`) | Compile-time validated | `0xE88E`, `0xE302` |
| `G_RECEIPTS` | `firing_marker`, `LoopReceipt` chain, `PccfV2` 768 B | Append-only SHA-512 chain | `0xE607`, `0xE820`, `0xE201` |
| `G_QUARANTINE` | Unverified external ingress / transducer outputs | Read-isolated | `0xE409` (`G_QUARANTINE_PROMOTION_REFUSED`) |
| `G_EGRESS` | External projection membrane (`AshA2a` / `AoQ`) | Policy-filtered zero-vault-leak | `0xE597` (`ANONYMITY_ZERO_EGRESS_BREACH`; `0xE549` deprecated alias) |

## 8. Reconciled 768-Byte `PccfV2` & `GLAWARRW` v2 Wire Contracts

Per `docs/PCCF_V2_LAYOUT_MAP.md` and `src/pccf.rs`:

1. **`graphlaw::pccf::Pccf` (`PCCFV2\0\0`, LE, `#[repr(C, align(64))]`, `768 B`):**
   - `0x000..0x200` (512 B, Lines `0..=7`): 8-rung `SHA-512` causal proof ladder (`OFF_LADDER`, non-zero enforced).
   - `0x200..0x240` (64 B, Line 8): Header (`magic = "PCCFV2\0\0"`, `version = 2`, `engine_profile`, `receipt_profile` [`0x02` -> `0x0014`, `0x03` -> `0x0015`, `0x01` Phase0 refused on NSS via `0xE820`], `refusal_code`, `statutory_flags`, `oid_arc_tail`, `calver_epoch_ordinal`, `cron_tzdb_pin_prefix`).
   - `0x240..0x280` (64 B, Line 9): Integer-cent range & conservation (`originated_cents == settled_cents + platform_fee_cents + floor_haircut_cents + admissible_deduction_cents + carryforward_cents`, `originated_cents > 0`; violation -> `0xE607`).
   - `0x280..0x2C0` (64 B, Line 10): Deontic lease & timing (`cwa_issued_epoch_sec <= return_cutoff_epoch_sec`, non-zero `p28_sil_lease_id`, non-zero `odrl_policy_oid_hash`).
   - `0x2C0..0x300` (64 B, Line 11): `OFF_ROOT_SEAL` (`SHA-512(raw[0x000..0x2C0])`, constant-time compare).
   - Compatibility boundary: `planlaw::dmedi::PccfV2Envelope` (`PCCF0002` at `0x000`, BE, `0xE812`) shares `768 B` size, `736 B` rejection, 64-byte alignment, and Line 11 `OFF_PCCF_ROOT_SEAL = 0x2C0`; cross-feeding fails closed (`0xE607`/`0xE112` vs `0xE812`).
2. **`graphlaw::blackboard::BlackboardSlab` (`GLAWARRW` v2 / `GLAWBB01`, `src/blackboard.rs`):**
   - Frames columnar `U64` / `I64` / `Bytes` payloads with `ValidityBitmap` inside `ArrowEgressHeader` envelopes, keyed by `triples_digest` and `SHA-512[..32]` `columnar_digest`, enforcing strict `(epoch, seq)` advancement in `BlackboardArena` and `O_NOFOLLOW` + atomic write on disk.

## 9. `ggen` Software Lithography Pipeline (`ggen/kgc-hooks/`)

1. Canonical source graph `ggen/kgc-hooks/ontology/kgc_hooks.ttl` declares policy, compliance (`0x0014` `CNSA2-NSS`), and ontology pin individuals using strictly public W3C/IEEE/FIBO + `urn:oid:` IRIs.
2. `ggen.toml` binds prefixes (`rdf`, `rdfs`, `xsd`, `sh`, `odrl`, `prov`, `pplan`, `time`, `qudt`, `earl`, `skos`, `dcterms`, `spdx`, `kgc` = `urn:oid:1.3.6.1.4.1.54392.2026.12.22.`), omitting `[project].version` and `[[generation.rules]]` per `ggen/ddl-planning/ggen.toml` frontmatter schema.
3. Three SPARQL queries (`queries/{test_policy,compliance,ontology_pins}.rq`) feed three Tera templates (`templates/{test_policy,compliance,ontology_pins}.toml.tera`) producing pure TOML manifests aligned with `/Users/sac/sjira/manifests/`.
4. Templates never embed hardcoded `[projection_seal]` digests; genuine seals (`source_graph_sha512`, `manifest_body_sha512`, `seal_block_sha512`) are computed and verified via `ggen check seal --manifest <path>` (`0xE811` on any 1-byte drift).

## 10. Authoritative Refusal Code Table

All codes below are cited directly from `/Users/sac/sjira/rules/graphlaw/refusal_registry.toml`:

| Hex Code | Registry Name | Spec / Owner | Trigger in KGC-Hooks-27.1 |
|---|---|---|---|
| `0xE101` | `ERR_WIRE_GRAMMAR_INVALID` | `RFC-ACRD-0001 §9.1` (`sjira`) | Malformed RDF/N3/TOML/JSON-ABI wire syntax |
| `0xE102` | `ERR_NAMESPACE_SMUGGLING` | `RFC-ACRD-0001 §9.1` (`sjira`) | Disallowed namespace smuggling in wire/DSL headers |
| `0xE103` | `ERR_DISALLOWED_VOCABULARY` | `RFC-ACRD-0001 §9.1` (`sjira`) | Unregistered vocabulary predicate/class in admission |
| `0xE104` | `ERR_UNPINNED_VOCABULARY` | `RFC-ACRD-0001 §9.1` (`sjira`) | Ontology missing pinned `SHA-512` digest |
| `0xE105` | `ERR_PROJECTION_DRIFT` | `RFC-ACRD-0001 §9.1` (`sjira`) | `ggen` rendered output diverges from canonical graph |
| `0xE106` | `ERR_IFR_UNSATISFIABLE` | `RFC-ACRD-0001 §9.1` (`sjira`) | IFR DAG unsatisfiable under acyclic projection |
| `0xE112` | `ERR_PROOF_ENVELOPE_INVALID` | `RFC-ACRD-0001 §9.1` (`sjira`) | Legacy `PccfRefusal::code()` compatibility envelope error |
| `0xE114` | `ERR_VACUOUS_CONFORMANCE` | `RFC-ACRD-0001 §9.1` (`sjira`) | Positive-only check lacking paired Red Witness |
| `0xE201` | `ERR_DFLSS_LEASE_EXPIRED_OR_REPLAYED` | `S086` (`sjira`) | Expired/replayed `SignedLease` or missing `:cas_epoch` |
| `0xE20D` | `ERR_HFP2_REASONER_TIMEOUT` | `S086` (`sjira`) | Bounded N3/Datalog/SPARQL step budget or deadline exceeded |
| `0xE210` | `ERR_KINGMAN_UTILIZATION_CEILING_EXCEEDED` | `S086` (`sjira`) | Queue utilization $\rho > \rho_{\max} = 0.80$ or 1 MiB chunk breach |
| `0xE301` | `ONTOLOGY_HYGIENE` | `RFC-SJIRA-26.12.11 §1` (`sjira`) | `DCAT = true`, non-public vocabulary, or TBox pin drift |
| `0xE302` | `SHACL_CLOSED_WORLD_VIOLATION` | `01_ingest_quarantine.shacl.ttl` (`sjira`) | Closed-world SHACL shape violation |
| `0xE304` | `RING0_FORBIDDEN_DEPENDENCY` | `RFC-DFCM-26.12.25` (`dfcm-conformance-edge`) | DuckDB or non-`no_std` dependency admitted into Ring 0 |
| `0xE308` | `DARWIN_APFS_FSYNC_ONLY` | `RFC-DFCM-26.12.25` (`dfcm-conformance-edge`) | Darwin APFS `fsync`-only non-GA durability boundary |
| `0xE401` | `CNSA2_NSS_CRYPTO_PROFILE_DOWNGRADE` | `CNSA2-NSS` (`sjira`) | Classical/`SLH-DSA`/`ML-DSA-65`/`ML-KEM-768` under `0x0014` |
| `0xE409` | `G_QUARANTINE_PROMOTION_REFUSED` | `RFC-SJIRA-26.12.11` (`sjira`) | Reading or promoting unverified `G_QUARANTINE` state |
| `0xE54B` | `DID_CONCURRENCY_VERIFIER_GATE` | `sjira` | `build_ceiling != 1` or `WIP > 1` concurrent writer violation |
| `0xE550` | `REFUSAL_SYSTEM5_EXPLORE_HOLD_VIOLATION` | `RFC-SJIRA-26.12.11 L12` (`sjira`) | Human explore/broadcast quiet-window violation (never blocks autonomous hardening) |
| `0xE597` | `ANONYMITY_ZERO_EGRESS_BREACH` | `P28-SIL v3.0` (`sjira`) | Vault isolation / zero-egress breach (`0xE549` is `reserved_no_emit` alias) |
| `0xE601` | `ERR_HFP2_PROOF_CHECKER_BYPASS` | `S086` (`sjira`) | Attempt to skip `proof_check_n3` / `check_fol_proof` |
| `0xE607` | `ERR_PCCFV2_768B_CONSERVATION_MISMATCH` | `S086` (`sjira`) | `PccfV2` len != 768 B (e.g. 736 B), root mismatch, or cent conservation breach |
| `0xE620` | `CORE_PROOF_HOLD_VACUITY` | `HEX-REG-RFC-0001` (`sjira`) | Narrative claim lacking proof-before-narrative backing |
| `0xE811` | `SEAL_TAMPER` | `RFC-SJIRA-26.12.11 L9` (`sjira`) | `ggen check seal` or receipt SHA-512 mismatch |
| `0xE812` | `VACUOUS_TEST` | `RFC-SJIRA-26.12.11 L2` (`sjira`) | Test/court missing real collaborator or negative control |
| `0xE813` | `LEASE_EXPIRED` | `RFC-SJIRA-26.12.11 L3` (`sjira`) | Expired atomic repo/workflow lease |
| `0xE814` | `PIN_DRIFT` | `RFC-SJIRA-26.12.11 L9` (`sjira`) | Toolchain or ontology pin mismatch |
| `0xE820` | `CRYPTO_ALGORITHM_DOWNGRADE_OR_SIG_INVALID` | `RFC-SJIRA-26.12.11 §4` (`sjira`) | Disallowed legacy 32-byte hash algorithm, truncated 64-hex digest, or Phase-0 `PccfV2` on NSS |
| `0xE824` | `CRYPTO_PROFILE_MISMATCH_OR_AMBIGUOUS` | `RFC-SJIRA-26.12.11 §4` (`sjira`) | Mixing mutually exclusive `0x0014` and `0x0015` profiles |
| `0xE840`–`0xE847` | `MCP_0xE840..0xE844` / `A2A_0xE845..0xE847` | `RFC-L1BB-0005` (`sjira`) | MCP tool/session or A2A agent card / ODRL / subject-kind membrane refusal |
| `0xE84A` | `UNVERIFIED_CROWD_ACTUATOR` | `CHG-RFC-A2A-HAM-0001` (`sjira`) | Unbonded worker assigned fiduciary task |
| `0xE84B` | `OUT_OF_BAND_CREDENTIAL_LEAK` | `CHG-RFC-A2A-HAM-0001` (`sjira`) | Credential requested via in-band/prefetched elicitation |
| `0xE864` | `CHESTERTON_FENCE_REMOVAL` | `GALL-GRAPH-RFC-0001` (`sjira`) | Removal of a standing invariant fence without replacement proof |
| `0xE880` | `CHRONON_BLANK_NODE_FORBIDDEN` | `CHRONON-FIBO-RFC-0001` (`sjira`) | Anonymous blank-node individual in governance/bridge RDF |
| `0xE881` | `CHRONON_PRIVATE_HTTP_IRI_FORBIDDEN` | `CHRONON-FIBO-RFC-0001` (`sjira`) | Non-public HTTP/HTTPS ontology IRI |
| `0xE882` | `CHRONON_DIGEST_CANON_INVALID` | `CHRONON-FIBO-RFC-0001` (`sjira`) | Non-RDFC-1.0 / malformed `sha512:` / `ni:///sha-512;` digest |
| `0xE885` | `GLEIF_ELF_BULKHEAD_VIOLATION` | `PPLAN-SAGA-RFC-0001` (`sjira`) | Legal-entity / bulkhead boundary breach |
| `0xE88E` | `GRAPHLAW_NON_STRATIFIED_NEGATION_CYCLE` | `CHRONON-FIBO-RFC-0001` (`sjira`) | Non-stratifiable negation cycle in Datalog rule program |
| `0xE896` | `A2A_MCP_IDEMPOTENCY_CONFLICT` | `PPLAN-SAGA-RFC-0001` (`sjira`) | Duplicate non-idempotent actuation across A2A/MCP |
| `0xE898` | `A2A_UNBOUND_POWL2_ACTION` | `PPLAN-SAGA-RFC-0001` (`sjira`) | A2A skill missing bound `AshPPlan` / POWL 2.0 action |

## 11. Verification & Gate Protocol

1. **Ontology & N3:** `/Users/sac/.local/bin/glaw rdf parse --input ggen/kgc-hooks/ontology/kgc_hooks.ttl --dialect turtle` and `/Users/sac/.local/bin/glaw n3 derive --input rules/kgc_hooks_27_1_ifr.n3`.
2. **`ggen` Projection & Seal:** Copy `ggen/kgc-hooks/` to an isolated temp dir, run `ggen sync run --skip-ea-admission`, validate `test_policy.toml`, `compliance.toml`, `ontology_pins.toml` via Python `tomllib`, and run `ggen check seal` + 1-byte drift `0xE811` Red Witness.
3. **Rust Court & Purity:** `cargo test --test kgc_hooks_27_1_ifr_court --test knowledge_hooks --test cnsa2_profile_isolation_court --test no_mock_markers`, `bash scripts/graphlaw_no_blake3_gate.sh`, and `anti-cheat scan tests/kgc_hooks_27_1_ifr_court.rs`.
