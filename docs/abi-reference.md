# ABI reference

The JSON ABI (feature `abi`, `src/abi.rs`) exposes every GraphLaw capability as UTF-8 JSON in and
out. `ABI_VERSION` is `1`. The machine-readable form is the
[capability registry](capability-registry.md); this page is the prose companion, re-read from
`src/abi.rs` and `src/law.rs`.

## Envelope

Request: `{"op": "<name>", ...}`. Response on success: the op's fields plus `"ok": true`. Response
on refusal:

```json
{"ok": false,
 "error": {"kind": "EngineRejected", "engine": "PurRdf", "dialect": "Turtle",
           "message": "...", "details": {"code": "NotAdmitted"}}}
```

- `kind` is one of `NotSemanticContent`, `Ambiguous`, `EngineRejected`, `Unsupported`,
  `ResourceLimit`, `TierMismatch`, `DuckDb`, `BareSql`, `Fuse` (registry `refusal_kinds`,
  `registry/capability-registry.json`).
- `engine` (`PurRdf` or `FrozenDuckdb`) and `dialect` are `null` when not applicable.
- `details` is present only for refusals that carry a machine-readable `code`; see
  [Refusals](refusals.md).
- A request that is not JSON, lacks `op`, names an unknown op, or lacks a required field is refused
  with kind `Unsupported` and no `details`.

WebAssembly calling convention: exports `gl_alloc(len)`, `gl_free`, `gl_call(ptr, len)`, memory.
`gl_call` returns `(out_ptr << 32) | out_len`. See the README for detail.

## Limits

Checked before or during the call; exceeding one is a `ResourceLimit` refusal with
`details.code = "ResourceLimit"`.

| `limit` name | constant | value |
|---|---|---|
| `request_bytes` | `MAX_REQUEST_BYTES` | 16,777,216 |
| `json_depth` | `MAX_JSON_DEPTH` | 64 |
| `plan_actions` | `MAX_PLAN_ACTIONS` | 1,000 |
| `atoms_per_field` | `MAX_ATOMS_PER_FIELD` | 10,000 |
| `policy_entries` | `MAX_POLICY_ENTRIES` | 100,000 |
| `law_steps` | `MAX_LAW_STEPS` | 1,000 |
| `datalog_rules` | `MAX_DATALOG_RULES` | 10,000 |
| `datalog_facts` | `MAX_DATALOG_FACTS` | 100,000 |
| `datalog_derived_facts` | `MAX_DATALOG_DERIVED_FACTS` | 200,000 |
| `datalog_join_steps` | `MAX_DATALOG_JOIN_STEPS` | 50,000,000 |
| `datalog_output_bytes` | `MAX_DATALOG_OUTPUT_BYTES` | 8,388,608 (8 MiB) |
| `n3_iterations` | `law::N3_MAX_ITERATIONS` | 4,000 |

Constants: `src/abi.rs:55-89`, `src/law.rs:458-486`. The authoritative full set (also
`n3_max_*`, `hooks_max_*`, `shacl_*`, `duckdb_*`, `max_outstanding_alloc_bytes` = 16,777,216)
is `limits` in `registry/capability-registry.json`, with per-limit scope/source in
`limit_meta`. The `datalog_derived_facts`, `datalog_join_steps` and `datalog_output_bytes`
limits bound `op_datalog` (`src/abi/ops/query_engines.rs:172`); refusal `limit` names
are the left column (registry key minus `max_` prefix where `refusal_name` is set).
## Data spec versus flat text

The ABI is deliberately not uniform, and hosts must follow it per op.

- **Data spec** `{"text": "...", "dialect"?: "turtle", "hint"?: "ttl", "base"?: "..."}`: an object
  under `data` (and `pack` for `hooks`). Without `dialect` the router sniffs the content. A bare
  string where a data spec is required is refused (`"data" must be a data spec object`).
  Used by: `canonical`, `sparql`, `shacl`, `shex`, `entail`, `hooks`, `law`.
- **Flat text**: `text`, `dialect`, `hint`, `base` at the top level of the request. Used by:
  `sniff`, `parse`, `convert`, `n3` (which takes only `text`).
- `policy` takes `problem` and `policy` as a JSON object or array or a JSON string.

Dialect names accepted on the wire, case-insensitive: `turtle`/`ttl`, `trig`, `ntriples`/`nt`,
`nquads`/`nq`, `rdfxml`/`rdf`/`owl`, `jsonld`, `yamlld`, `trix`, `hextuples`/`hext`, `n3`,
`shexc`/`shex`, `shexj`, `sparql`/`rq`, `sql`. Unknown names are refused (`Unsupported`).

## Terms

SPARQL solution cells and ShEx entry nodes are term objects:

| `type` | fields |
|---|---|
| `uri` | `value` |
| `bnode` | `value` (label) |
| `literal` | `value`, `datatype`, and `xml:lang` when a language tag exists |
| `triple` | `value` (Debug rendering of the quoted triple) |

An unbound SPARQL cell is JSON `null`. SHACL result fields are different: `focus`, `path`,
`value`, `shape` and `component` are Display strings, not term objects.

## Ops

Forty ops are dispatched (`src/abi.rs`). Ops 1-39 are the advertised registry table
(`OPS`, `src/registry/definitions.rs:349`), in registry order: the 14 original ops, then the 25
purrdf 5.1.0 expansion ops (15-39). The hidden op, `duckdb` (frozen-duckdb analytical eval,
`src/duckdb_op.rs`), is dispatched by the module on every target but is
unadvertised: it is absent from `capabilities.ops` and off the hashed 39-op
table in `contracts/abi-manifest.json` by digest-stability choice. Absence
from `capabilities` is not a refusal; the op still dispatches.

Refusal sets used below (`src/registry/definitions.rs:273-320`). Kinds: ROUTED =
`NotSemanticContent`, `Ambiguous`, `EngineRejected`, `Unsupported`, `ResourceLimit`; ENGINE =
`EngineRejected`, `Unsupported`, `ResourceLimit`; CAPABILITIES = `Unsupported`, `ResourceLimit`;
N3_PROOF = ENGINE + `Fuse`. Every op also lists `ResourceLimit` as a `details.code`.

### 1. `capabilities`

Request: none. Response: `abi`, `abi_version`, `crate`, `authorities[]` (`capability`,
`authority`, `revision`), `rdf_dialects[]`, `other_dialects[]`, `ops[]`. From v26.9.29 also
`registry_schema`, `registry_sha512`, `surface_sha512` (see
[capability registry](capability-registry.md)). In the pre-v26.9.29 source the lists are literals
in `abi.rs`; the contract moves them to `src/registry.rs`.

### 2. `sniff`

Request: `text`*, `hint`. Response: `dialect`, `engine` (Debug names, for example `Turtle`,
`PurRdf`). Refuses with `NotSemanticContent` or `Ambiguous`.

### 3. `parse`

Request (flat): `text`*, `dialect`, `hint`, `base`. Response: `dialect`, and either `quads`
and `id` (RDF dialects) or `valid: true` (non-RDF dialects such as `n3`, `sparql`, `shexc`,
`shexj`, which are syntax-checked only).

### 4. `convert`

Request (flat): `text`*, `to`*, `dialect`, `hint`, `base`. `to` must name an RDF dialect.
Response: `text` (serialization of the dataset), `id`.

### 5. `canonical`

Request: `data`* (data spec). Response: `id` (`sha512:` of the RDFC-1.0 canonical form), `nquads`,
`quads`.

### 6. `sparql`

Request: `data`*, `query`*, `base`. Response is a tagged union on `kind`:

| `kind` | fields |
|---|---|
| `solutions` | `variables` (list of strings), `rows` (list of rows of term-or-null) |
| `graph` | `nquads`, `quads` |
| `boolean` | `value` |

### 7. `shacl`

Request: `data`*, `shapes`* (Turtle string, not a data spec), `base`. Response: `conforms`,
`results[]` each with `focus`, `path` (nullable), `value` (nullable), `severity` (Debug name),
`component`, `shape`, `message`. A non-conforming graph is a normal `ok` response; refusal happens
only for unusable shapes or data.

### 8. `shex`

Request: `data`*, `schema`* (string), `schema_dialect` (`shexc` default, or `shexj`), `map`*
(shape map string), `base`. Response: `conforms`, `entries[]` each with `node` (term object),
`shape` (Debug string), `status` (Debug string), `reason`.

### 9. `n3`

Request (flat): `text`* (N3 with rules). Response: `derived` (the reasoner output; type `any`).
Bounded by `n3_iterations`.

### 10. `entail`

Request: `data`*, `regime`* (`simple`, `rdf`, `rdfs`, `owl-rl`, `d`; anything else is refused).
Response: `nquads` (closure), `added` (quads beyond the input).

### 11. `datalog`

Request: `rules`* (list of `{head, body}`; atoms are `[s, p, o]` where `p` is an IRI string;
terms starting with `?` are variables, terms starting with `"` are literals, others are IRIs),
`facts`* (list of `[s, p, o]` strings). Response: `count`, `facts` (sorted `[s, p, o]` triples).
Bounded by `datalog_rules`, `datalog_facts`, `datalog_derived_facts`, `datalog_join_steps`
and `datalog_output_bytes` (see Limits); overrun is a `ResourceLimit` refusal.

### 12. `hooks`

Request: `pack`* (data spec holding `kh:` hooks), `data`* (data spec). Response: `id`, `rounds`,
`quads`, `nquads`, `firings[]` (`hook`, `round`, `added`, `row`). A `kh:Effect "refuse"`
hook that fires halts the call with `hook-refused: <hook iri>: <reason>` and commits no state;
refuse hooks always evaluate, so a caller-supplied `kh:Firing` marker cannot suppress them
(`src/hooks.rs:295`, [Refusals](refusals.md)).

### 13. `law`

Request: `data`* (data spec), `steps`* (list of step objects), lease fields (below). Response:
`states` (state ids: input first, then one per step), `receipts[]`, `nquads` (final state).

Receipt objects carry `step`, `parent`, `child`, `added`, `authority`, `revision`, and
`lease_id` when a lease is in force. Plan-action receipts also carry `plan_sha512` and `index`.

Steps, with the ceiling a lease must grant (from `Step::required_ceiling`) and the lease scope
name (from `Step::name`):

| wire step | fields | scope name | ceiling |
|---|---|---|---|
| `shacl` | `shapes`* | `admit:shacl` | observe |
| `n3` | `rules`* | `derive:n3` | construct |
| `rdfs` | none | `derive:rdfs` | construct |
| `owl-rl` | none | `derive:owl-rl` | construct |
| `hooks` | `pack`* (data spec) | `derive:hooks` | construct |
| `plan` | `plan`* (`actions[]` of `name`, `pre`, `pre_not`?, `add`, `del`; `goal`, `goal_not`?; N-Triples strings) | `admit:plan` | select |
| `record-receipts` | none | (not leased) | none |
| `require-receipt` | `step_name`* | `admit:require-receipt` | observe |
| `require-signed-receipt` | `step_name`*, `trusted_keys`* | `admit:require-signed-receipt` | observe |

`record-receipts` writes every receipt produced so far into the state; `require-receipt` refuses
unless that step's receipt is recorded; `require-signed-receipt` also needs a valid attestation
by one of the step's trusted keys. `plan` yields one receipt per action.

Lease request fields (all optional; give at most one of `signed_lease` and `lease`):

- `signed_lease`: `{"lease": {id, holder, ceiling, scope[], expires_unix, issued_unix?},
  "attestation": {key_id, payload_sha512, signature}}` plus `trusted_keys` (hex Ed25519 public
  keys) and optional `max_skew_secs` (default 60). Verified offline; expiry is judged by the
  module's own clock and any `now_unix` is ignored.
- `lease` with `unverified_lease: true` and `now_unix`: an unsigned lease at a caller-chosen time.
  Without `unverified_lease: true` the request is refused (`UnverifiedLeaseRefused`). It proves
  nothing about who issued the lease.
- `ceiling` is `observe`, `select` or `construct`.

### 14. `policy`

Request: `problem`*, `policy`* (each a JSON object/array or a JSON string). Strong-cyclic
admission of a FOND policy. Response: `initial_states`, `reachable`, `goal_states`, `entries`
(list of `[state, action]`), `ntriples`. Refusals: `PolicyRefused`.

### 15. `carrier_project`

Request: `codec`* (`yaml`, `json`, `toml`, `markdown`), `text`*, `source`, `max_source_bytes`
(nullable). Response: `codec`, `root`, `nquads`, `quads`, `source_bytes`, `roundtrip`. Kinds: ENGINE.
Codes: `ResourceLimit`, `CarrierRefused`, `CarrierUnsupportedCodec`.

### 16. `carrier_decode`

Request: `codec`*, `root`* (cover root IRI), `data`* (data spec). Response: `codec`, `text`, `bytes`.
Kinds: ROUTED. Codes: as `carrier_project`.

### 17. `columnar_project`

Request: `data`*. Response: `files` (base64 Parquet keyed by table, five tables), `manifest`
(per-table rows/bytes/SHA-512, `total_bytes`, `source_manifest_b64`, `source_manifest_sha512`),
`lossless`. Kinds: ROUTED. Codes: `ResourceLimit`.

### 18. `columnar_read`

Request: `files`* (object of base64 Parquet, all five tables). Response: `nquads`, `quads`,
`blobs`, `blob_bytes`, `lossless`. Kinds: ENGINE. Codes: `ResourceLimit`.

### 19. `describe`

Request: `data`*, `subject`* (IRI). Symmetric concise bounded description. Response: `nquads`,
`quads`. Kinds: ROUTED. Codes: `ResourceLimit`.

### 20. `dataset_statistics`

Request: `data`*. Response: `quads`, `terms`, `serialized_statements`, `distinct_subjects`,
`distinct_predicates`, `distinct_objects`, `named_graphs`, `default_graph_quads`,
`predicate_counts`. Kinds: ROUTED. Codes: `ResourceLimit`.

### 21. `sssom_parse`

Request: `text`* (SSSOM TSV), `rdf` (boolean). Response: `meta`, `mappings`, `diagnostics`
(`severity`, `code`, `message`, `instance`, `check`), and `nquads` when `rdf` is true. Kinds: ENGINE.
Codes: `ResourceLimit`.

### 22. `sssom_serialize`

Request: `mappings`* (`subject_id`, `predicate_id`, `object_id`, `mapping_justification`, ...),
`meta`. Response: `text` (SSSOM TSV). Kinds: ENGINE. Codes: `ResourceLimit`.

### 23. `imports_closure`

Request: `data`*, `documents` (nullable map of import IRI to data spec), `fetch` (must be absent or
false; remote fetch is refused). Offline only. Response: `resolved`, `unresolved`, `edges`.
Kinds: ROUTED. Codes: `ResourceLimit`.

### 24. `iri`

Request: `action`* (`parse`, `normalize`, `resolve`, `expand`, `compact`, `host`, `langtag`),
`inputs`* (list of strings), `base` (required for `resolve`), `prefixes` (required for `expand` and
`compact`). Response: `action`, `count`, `results` (a malformed item is `{ok: false, code,
message}`, not a refusal). Kinds: CAPABILITIES. Codes: `ResourceLimit`.

### 25. `datalog_evidence`

Request: `rules`*, `facts`*, `completeness` (`complete` default, `undetermined`, `not_evaluated`),
`closure_declared` (default true). Response is tagged on `outcome`: `complete` carries `count`,
`facts`, `evidence` (`rows`, `complete`, `undetermined`, `not_evaluated`, `scope`);
`undetermined` carries `rule`, `site`. Kinds: ENGINE. Codes: `ResourceLimit`.

### 26. `datalog_check`

Request: `rules`*, `facts`*, `goal`* (`[s, p, o]`). SLG-tabled backward resolution; each answer
proof is re-checked. Response: `status` (`complete` or `partial`), `count`, `answers` (`atom`,
`bindings`, `derivation_id`, `checked`). Kinds: ENGINE. Codes: `ResourceLimit`.

### 27. `datalog_strata`

Request: `rules`*. Response: `strata` (predicate to level), `max_stratum`. Kinds: ENGINE.
Codes: `ResourceLimit`.

### 28. `n3_prove`

Request: `text`*, `label` (default `source.n3`). Response: `proof` (N3 in the `pe:` vocabulary),
`label`, `derived`, `steps`. Kinds: N3_PROOF (includes `Fuse`). Codes: `ResourceLimit`.

### 29. `n3_check`

Request: `source`*, `proof`*, `label`. Re-performs every proof step under the hardened
`CheckPolicy`. Response: `valid` (always true on ok), `steps`, `verified`, `obligations`,
`failures`, `counts`. An invalid proof is a refusal. Kinds: ENGINE. Codes: `ResourceLimit`,
`N3-PROOF-INVALID`.

### 30. `entail_report`

Request: `data`*, `regime`* (`simple`, `rdf`, `rdfs`, `owl-rl`, `d`, `owl-direct`),
`max_stored_facts`, `max_join_steps`. Response: `regime`, `completeness` (`exact`,
`exact-within-boundaries`, `sound-incomplete`), `missing_rules`, `rules_fired`, `boundaries`,
`extensions`, `contract_hash`, `withheld_surrogates`, `budget`, `termination`, `inconsistency`,
`added`, `closure_quads`. Kinds: ROUTED. Codes: `ResourceLimit`, `ENTAIL-INCONSISTENT`,
`REASONER-UNSATISFIABLE`, `REASONER-UNDECIDED`.

### 31. `reason_check`

Request: `data`*, `service`* (`consistency`, `satisfiability`, `classify`, `realize`, `instances`),
`class` (required for `satisfiability` and `instances`). Response: `service`, `certificate`
(DlCertificate), and per service `verdict`, `subsumptions`, `equivalences`, `unsatisfiable`,
`types`, `instances`. Kinds: ROUTED. Codes: as `entail_report`.

### 32. `entail_explain`

Request: `data`*, `regime`* (`simple`, `rdf`, `rdfs`, `owl-rl`, `d`), `subject`*, `predicate`*,
`object`*, `graph`, `max_stored_facts`, `max_join_steps`. Response: `regime`, `conclusion`,
`asserted`, `steps`, `rules`, `backward`, `digest`, `checked` (always true), `derived`. Kinds:
ROUTED. Codes: `ResourceLimit`, `ENTAIL-INCONSISTENT`, `REASONER-UNSATISFIABLE`,
`REASONER-UNDECIDED`, `EXPLAIN-NOT-DERIVED`, `EXPLAIN-EXISTENTIAL`,
`EXPLAIN-BACKWARD-DISAGREEMENT`, `EXPLAIN-UNCHECKED`.

### 33. `shapes_lint`

Request: `shapes`* (Turtle), `base`. Response: `clean`, `findings`, `load_error`, `shacl_shacl`,
`diagnostics` (`rule`, `shape`, `message`), `unexecuted`, `unanchored_imports`, `report`.
Kinds: ENGINE. Codes: `ResourceLimit`.

### 34. `shapes_profile`

Request: `profile`, `query`, `purpose` (required with `query`; eleven values from
`select-constraint` to `scalar-expression`, see registry enum), `parameters` (nullable).
Response: `profile`, `profiles`, `admitted` (true, false, or null without a query), `refusal`
(`reason`, `variable`, `message`, or null). Kinds: ENGINE. Codes: `ResourceLimit`.

### 35. `shapes_rules`

Request: `shapes`*, `data`*, `base`, `limits` (nullable; `max_term_generating_rounds`,
`max_generated_terms`, `max_stored_facts`, `max_join_steps`). SHACL-AF rule processor. Response:
`inferred`, `ntriples`, `contract_hash`. Kinds: ROUTED. Codes: `ResourceLimit`.

### 36. `shapes_compile`

Request: `shapes`*, `primary_prefix`*, `prefixes`, `mode` (`shaped_only` default,
`ontology_complete`), `ontology` (data spec, required for `ontology_complete`), `base`. Response:
`key`, `mode`, `coverage`, `class_expressions`, `schema_json`, `openapi_json`, `losses`. Kinds:
ROUTED. Codes: `ResourceLimit`, `SHAPES-SCHEMA-COMPILE-REFUSED`,
`SHAPES-SCHEMA-NAMESPACE-REFUSED`, `SHAPES-SCHEMA-SHAPES-REFUSED`, `SHAPES-SCHEMA-EMIT-REFUSED`,
`SHAPES-SCHEMA-IMPORT-REFUSED`.

### 37. `shapes_emit`

Request: `format`* (`linkml`, `typescript`, `graphql`, `pydantic`), `name`*, `docstring`*,
`shapes`*, `primary_prefix`*, `module_docstring`, `fallback_scalar` (default `JSON`), `linkml`
(`schema_id`, `default_prefix`, `prefixes`; required for `linkml`), plus the `shapes_compile`
optional fields. Response: `format`, `key`, `artifacts`, `details`, `losses`, `compile_losses`.
Kinds: ROUTED. Codes: as `shapes_compile`.

### 38. `shapes_import`

Request: `format`* (`json_schema`, `linkml`), `schema`*, `primary_prefix`*, `prefixes`,
`datatypes` (IRI overrides). Response: `format`, `shape_count`, `shapes` (`id`,
`property_shapes`, `constraints`), `losses`. Kinds: ENGINE. Codes: as `shapes_compile`.

### 39. `sparql_update`

Request: `data`*, `update`*, `base`. Atomic SPARQL 1.1 Update on the in-memory dataset. Response:
`operations`, `quads_before`, `quads`, `nquads`. Kinds: ROUTED. Codes: `ResourceLimit`,
`SparqlUpdateLoadRefused`, `SparqlUpdateServiceRefused` (`LOAD` and `SERVICE` are refused).

### Hidden op: `duckdb`

Module-owned, unadvertised op (`"duckdb" => crate::duckdb_op::dispatch(v)`,
`src/abi.rs`). Cursor-streamed analytical eval over frozen-duckdb; `exec`
mode takes `views`, `query_ast` and an `ast.turtle` Turtle AST document
(compiled via `compile_turtle`; raw SQL text is a typed SQLRDF-17 refusal)
and returns `{"ok":true,"receipt","query_hash","rows_emitted","cursor","more"}`.
`max_rows` is the result-row envelope (absent: 64; `0` refused); an overrun is
a typed `ResourceLimit` refusal (`limit: "duckdb_result_rows"`). ATTACH is
fail-closed unless `GRAPHLAW_ATTACH_ROOTS` allows the path; on wasm32 ATTACH is refused outright
(`src/duckdb_op.rs:372`). Full wire
contract: the module doc of `src/duckdb_op.rs`.

## Lease policy

`abi::LeasePolicy` (`NoneAllowed` default, `Required`), `abi::set_lease_policy`,
`abi::lease_policy` (`src/abi/lease.rs:39-44`, re-exported at `src/abi.rs:48`). Under `Required`
a `law` request with no lease is refused with `details.code = "LeaseRequired"` before any step
runs. A request may tighten the process policy with `"lease_policy": "required"`; it never
loosens a `Required` host; any other value is refused (`src/abi/lease.rs:53`).
`LeaseRequired` is documented in [Refusals](refusals.md) and is not in the registry's
`refusal_codes` list (10 codes at the time of this edit).

## Not in the ABI

Signing keys, key distribution, and revocation are outside the module; the caller supplies
`trusted_keys`. The module holds no state between calls.

## See Also

- [Capability registry](capability-registry.md)
- [Refusals](refusals.md)
- [API stability](api-stability.md)

External sibling (`../ggen-marketplace`, separate repo):

- [How to represent a Rust ABI crate](../../ggen-marketplace/docs/how-to/represent-a-rust-abi-crate.md)
- [Ontology maturity L4-L5](../../ggen-marketplace/docs/reference/ONTOLOGY-MATURITY-L4-L5.md) (the ggen bridge doctrine)
- [rust-wasi-wasmex-pack](../../ggen-marketplace/packs/rust-wasi-wasmex-pack/README.md) (canonical consumer pack rendering this FFI)

## Binary ABI v2 (archived)

The echo-only `abi_bin` v2 framing was removed from the crate at its v26.11.26 delete
criterion (no consumer). Source and court are preserved as text under
`docs/archive/abi-bin-v2/`.
