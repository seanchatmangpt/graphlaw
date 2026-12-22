// GENERATED from registry/capability-registry.json
// registry_sha512: sha512:0dbb057943056236933cab7cb5c89446b8f4adcf910c6701c0305642f4fd87cf5f0a8e41ba3942d8fd8c3f056c0cb4761f6e52fbc2523d54fe5ba80aba741155
// Do not edit by hand; run `npm run gen` to regenerate.

import type { DataSpec, Term } from '../types.js';

// Structured response/request shapes documented in the ABI contract report
// (the registry types these as bare object / list<object>).
/**
 * One SHACL validation result (shacl response `results`).
 */
export interface ShaclResult {
  /** Focus node of the violation. */
  focus: string;
  /** Property path (IRI) the violation was found on. */
  path: string;
  /** offending value. */
  value: unknown;
  /** Severity IRI (e.g. sh:Violation). */
  severity: string;
  /** Constraint component IRI (e.g. sh:MinCountConstraintComponent). */
  component: string;
  /** Shape IRI that produced the result. */
  shape: string;
  /** Human-readable message, when present. */
  message?: string;
}

/**
 * One ShEx validation entry (shex response `entries`).
 */
export interface ShexEntry {
  /** Node that was validated. */
  node: Term;
  /** Shape IRI it was validated against. */
  shape: string;
  /** Validation status. */
  status: 'conformant' | 'nonconformant' | string;
  /** Failure reason, when nonconformant. */
  reason?: string;
}

/**
 * One hook firing within a round (hooks response `firings`).
 */
export interface HookFiring {
  /** Hook name. */
  hook: string;
  /** Round in which it fired. */
  round: number;
  /** Quads added by the hook. */
  added: number;
  /** Resulting row. */
  row: unknown;
}

/**
 * One Datalog rule (datalog request `rules`).
 */
export interface DatalogRule {
  /** Rule head as a [s, p, o] triple. */
  head: [string, string, string];
  /** Rule body as a list of [s, p, o] triples. */
  body: [string, string, string][];
}

/** Time-boxed authority grant for law steps. */
export interface Lease {
  /** Lease identifier. */
  id: string;
  /** Identity of the lease holder. */
  holder: string;
  /** Highest authority the lease grants. */
  ceiling: Ceiling;
  /** Step names the lease covers. */
  scope: string[];
  /** Expired when now >= expires_unix. */
  expires_unix: number;
  /** Issuer-stated issue time; 0 means not stated. */
  issued_unix: number;
}

/** A lease with its Ed25519 attestation. */
export interface SignedLease {
  /** The lease being attested. */
  lease: Lease;
  /** Signature over the lease. */
  attestation: Attestation;
}

/** Record of one executed law step. */
export interface Receipt {
  /** Id of the parent state. */
  parent: string;
  /** Id of the child state. */
  child: string;
  /** Step name, for example derive:rdfs. */
  step: string;
  /** Backend authority capability. */
  authority: string;
  /** Backend authority revision. */
  revision: string;
  /** Quads added by the step. */
  added: number;
  /** Lease id when the step ran under a lease. */
  lease_id?: string | null;
  /** Plan digest for plan steps. */
  plan_sha512?: string | null;
  /** Digest of the external subject, when bound. */
  subject_sha512?: string | null;
}

/** Ed25519 attestation over a canonical payload. */
export interface Attestation {
  /** Full 64-byte lowercase 128-hex `sha512:` digest of the canonical payload. */
  payload_sha512: string;
  /** Identifier of the signing key. */
  key_id: string;
  /** Lowercase hex Ed25519 signature over the payload. */
  signature: string;
}

/** Ordered candidate plan and the goal it claims to reach. */
export interface Plan {
  /** Actions in replay order. */
  actions: Action;
  /** Triples that must hold after the last action. */
  goal: string;
  /** Triples that must be absent after the last action. */
  goal_not: string;
}

/** One plan action over ground triples. */
export interface Action {
  /** Action name, for example go a b. */
  name: string;
  /** Triples that must hold before the action. */
  pre: string;
  /** Triples that must be absent before the action. */
  pre_not: string;
  /** Triples added by the action. */
  add: string;
  /** Triples removed by the action. */
  del: string;
}

/** One FOND policy entry. */
export interface PolicyEntry {
  /** State the entry applies to. */
  state: string;
  /** Action chosen in the state. */
  action: string;
  /** Possible outcomes of the action. */
  outcomes: PolicyOutcome;
}

/** One possible outcome of a policy action. */
export interface PolicyOutcome {
  /** State reached by the outcome. */
  state: string;
  /** Probability in parts per million. */
  probability_ppm: number;
}

/** Registry enum Ceiling. */
export type Ceiling = "observe" | "select" | "construct";
export const Ceiling_VALUES = ["observe", "select", "construct"] as const;

/** Registry enum LeaseReason. */
export type LeaseReason = "expired" | "out_of_scope" | "ceiling" | "bad_signature" | "untrusted_key" | "clock_skew";
export const LeaseReason_VALUES = ["expired", "out_of_scope", "ceiling", "bad_signature", "untrusted_key", "clock_skew"] as const;

/** Registry enum ReceiptReason. */
export type ReceiptReason = "unattested" | "bad_signature" | "untrusted_key";
export const ReceiptReason_VALUES = ["unattested", "bad_signature", "untrusted_key"] as const;

/** Registry enum PolicyRefusalKind. */
export type PolicyRefusalKind = "MissingEntry" | "InventedOutcome" | "BadMass" | "DeadEnd" | "Malformed";
export const PolicyRefusalKind_VALUES = ["MissingEntry", "InventedOutcome", "BadMass", "DeadEnd", "Malformed"] as const;

/** Refusal kinds (error.kind). */
export type RefusalKind = "NotSemanticContent" | "Ambiguous" | "EngineRejected" | "Unsupported" | "ResourceLimit" | "TierMismatch" | "DuckDb" | "BareSql" | "Fuse" | "ShaclJs";
export const REFUSAL_KIND_VALUES = ["NotSemanticContent", "Ambiguous", "EngineRejected", "Unsupported", "ResourceLimit", "TierMismatch", "DuckDb", "BareSql", "Fuse", "ShaclJs"] as const;

/** Refusal detail codes (error.details.code). */
export type RefusalCode = "Refused" | "ResourceLimit" | "PlanRefused" | "ReceiptRequired" | "ReceiptRefused" | "LeaseRefused" | "NotAdmitted" | "DuckDb" | "UnverifiedLeaseRefused" | "PolicyRefused" | "CarrierRefused" | "CarrierUnsupportedCodec" | "N3-PROOF-INVALID" | "ENTAIL-INCONSISTENT" | "REASONER-UNSATISFIABLE" | "REASONER-UNDECIDED" | "EXPLAIN-NOT-DERIVED" | "EXPLAIN-EXISTENTIAL" | "EXPLAIN-BACKWARD-DISAGREEMENT" | "EXPLAIN-UNCHECKED" | "SparqlUpdateLoadRefused" | "SparqlUpdateServiceRefused" | "SHAPES-SCHEMA-COMPILE-REFUSED" | "SHAPES-SCHEMA-NAMESPACE-REFUSED" | "SHAPES-SCHEMA-SHAPES-REFUSED" | "SHAPES-SCHEMA-EMIT-REFUSED" | "SHAPES-SCHEMA-IMPORT-REFUSED" | "Fuse";

/** Backend engines. */
export type Engine = "PurRdf" | "FrozenDuckdb";

/** Dialect wire names accepted in requests. */
export type DialectName = "turtle" | "trig" | "ntriples" | "nquads" | "rdfxml" | "jsonld" | "yamlld" | "trix" | "hextuples" | "n3" | "sparql" | "sql" | "shexc" | "shexj";
/** Dialect names as reported in responses (Rust variant names). */
export type DialectResponseName = "Turtle" | "TriG" | "NTriples" | "NQuads" | "RdfXml" | "JsonLd" | "YamlLd" | "TriX" | "HexTuples" | "N3" | "Sparql" | "SqlRdf" | "ShExC" | "ShExJ";

/** Entailment regimes. */
export type Regime = "simple" | "rdf" | "rdfs" | "owl-rl" | "d";

/** Report ABI version, crate version, semantic authorities, dialects, ops and registry digests. */
export interface CapabilitiesRequest {

}

/** Success response for capabilities. */
export interface CapabilitiesResponse {
  /** ABI revision (legacy alias of abi_version). */
  abi?: number;
  /** ABI revision. */
  abi_version?: number;
  /** GraphLaw crate version. */
  crate?: string;
  /** Semantic authority map: {capability, authority, revision}. */
  authorities?: Record<string, unknown>[];
  /** RDF dialect wire names. */
  rdf_dialects?: string[];
  /** Non-RDF dialect wire names. */
  other_dialects?: string[];
  /** ABI op names in registry order. */
  ops?: string[];
  /** Registry schema id; absent on engines older than v26.9.29. */
  registry_schema?: string;
  /** Registry digest; absent on engines older than v26.9.29. */
  registry_sha512?: string;
  /** Surface digest; absent on engines older than v26.9.29. */
  surface_sha512?: string;
}

/** Route text to a dialect and owning engine without parsing it. */
export interface SniffRequest {
  /** Text to route. */
  text: string;
  /** File extension or name hint. */
  hint?: string | null;
}

/** Success response for sniff. */
export interface SniffResponse {
  /** Sniffed dialect (Rust variant name). */
  dialect?: string;
  /** Owning engine (PurRdf or FrozenDuckdb). */
  engine?: string;
}

/** Parse text with the owning engine; counts quads or validates syntax. */
export interface ParseRequest {
  /** Text to parse. */
  text: string;
  /** Dialect name; sniffed when omitted. */
  dialect?: string | null;
  /** File extension or name hint for sniffing. */
  hint?: string | null;
  /** Base IRI. */
  base?: string | null;
}

/** Success response for parse. */
export interface ParseResponse {
  /** Dialect used (Rust variant name). */
  dialect?: string;
  /** Quad count; present for RDF dialects. */
  quads?: number;
  /** Content-addressed state id; present for RDF dialects. */
  id?: string;
  /** Syntax validity; present for non-RDF dialects. */
  valid?: boolean;
}

/** Serialize parsed RDF text into another RDF dialect. */
export interface ConvertRequest {
  /** Text to convert. */
  text: string;
  /** Target RDF dialect name. */
  to: string;
  /** Source dialect name; sniffed when omitted. */
  dialect?: string | null;
  /** File extension or name hint for sniffing. */
  hint?: string | null;
  /** Base IRI. */
  base?: string | null;
}

/** Success response for convert. */
export interface ConvertResponse {
  /** Serialized output. */
  text?: string;
  /** Content-addressed id of the source state. */
  id?: string;
}

/** Canonicalize a dataset to N-Quads and return its content-addressed id. */
export interface CanonicalRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
}

/** Success response for canonical. */
export interface CanonicalResponse {
  /** Content-addressed state id. */
  id?: string;
  /** Canonical N-Quads. */
  nquads?: string;
  /** Quad count. */
  quads?: number;
}

/** Evaluate a SPARQL query over a dataset. */
export interface SparqlRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** SPARQL query text. */
  query: string;
  /** Base IRI. */
  base?: string | null;
}

/** Success response union for sparql, discriminated by kind. */
export type SparqlResponse =
  | (SparqlSolutions)
  | (SparqlGraph)
  | (SparqlBoolean)
;
/** Success response for sparql (solutions). */
export interface SparqlSolutions {
  kind: "solutions";
  /** Projected variable names. */
  variables?: string[];
  /** Solution rows; null marks an unbound cell. */
  rows?: (Term | null)[][];
}

/** Success response for sparql (graph). */
export interface SparqlGraph {
  kind: "graph";
  /** Constructed graph as N-Quads. */
  nquads?: string;
  /** Quad count of the constructed graph. */
  quads?: number;
}

/** Success response for sparql (boolean). */
export interface SparqlBoolean {
  kind: "boolean";
  /** ASK result. */
  value?: boolean;
}


/** Validate a dataset against SHACL shapes. */
export interface ShaclRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** SHACL shapes graph as Turtle text. */
  shapes: string;
  /** Base IRI. */
  base?: string | null;
}

/** Success response for shacl. */
export interface ShaclResponse {
  /** True when the data conforms. */
  conforms?: boolean;
  /** Validation results: {focus, path, value, severity, component, shape, message}. */
  results?: ShaclResult[];
}

/** Validate a dataset against a ShEx schema and shape map. */
export interface ShexRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** ShEx schema text. */
  schema: string;
  /** Schema syntax. */
  schema_dialect?: string | null;
  /** Shape map text. */
  map: string;
  /** Base IRI. */
  base?: string | null;
}

/** Success response for shex. */
export interface ShexResponse {
  /** True when every map entry is conformant. */
  conforms?: boolean;
  /** Shape map entries: {node, shape, status, reason}. */
  entries?: ShexEntry[];
}

/** Run bounded Notation3 forward reasoning over a document. */
export interface N3Request {
  /** Notation3 document with data and rules. */
  text: string;
}

/** Success response for n3. */
export interface N3Response {
  /** Reasoner output; shape is owned by purrdf::n3. */
  derived?: unknown;
}

/** Materialize an entailment regime over a dataset. */
export interface EntailRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** Entailment regime. */
  regime: string;
}

/** Success response for entail. */
export interface EntailResponse {
  /** Closure as N-Quads. */
  nquads?: string;
  /** Quads added by materialization. */
  added?: number;
}

/** Evaluate Datalog rules over triple facts to a fixpoint. */
export interface DatalogRequest {
  /** Rules: {head: [s,p,o], body: [[s,p,o], ...]}; terms starting with ? are variables. */
  rules: DatalogRule[];
  /** Ground facts as [subject, predicate, object] strings. */
  facts: string[][];
}

/** Success response for datalog. */
export interface DatalogResponse {
  /** Number of facts in the fixpoint. */
  count?: number;
  /** Sorted fixpoint facts as [subject, predicate, object]. */
  facts?: string[][];
}

/** Materialize a knowledge-hook pack over a dataset. */
export interface HooksRequest {
  /** Hook pack as a data spec (kh: vocabulary). */
  pack: DataSpec;
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
}

/** Success response for hooks. */
export interface HooksResponse {
  /** Content-addressed id of the materialized state. */
  id?: string;
  /** Fixpoint rounds executed. */
  rounds?: number;
  /** Quad count of the materialized state. */
  quads?: number;
  /** Materialized state as N-Quads. */
  nquads?: string;
  /** Hook firings: {hook, round, added, row}. */
  firings?: HookFiring[];
}

/** Run an ordered chain of law steps with receipts and optional lease authorization. */
export interface LawRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** Ordered law steps; see law_steps. */
  steps: Record<string, unknown>[];
  /** Signed lease {lease, attestation}; verified offline against trusted_keys. */
  signed_lease?: SignedLease;
  /** Unsigned lease; refused unless unverified_lease is true. */
  lease?: Lease;
  /** Hex Ed25519 public keys trusted to sign leases. */
  trusted_keys?: string[];
  /** Clock skew tolerance for signed leases in seconds. */
  max_skew_secs?: number | null;
  /** Accept an unsigned lease; proves nothing about its issuer. */
  unverified_lease?: boolean;
  /** Caller clock in unix seconds; used only with an unverified lease. */
  now_unix?: number;
}

/** Success response for law. */
export interface LawResponse {
  /** State ids after each step, starting with the input. */
  states?: string[];
  /** Receipts, one per transition. */
  receipts?: Receipt[];
  /** Final state as N-Quads. */
  nquads?: string;
}

/** Admit a FOND policy as strong-cyclic against a planning problem. */
export interface PolicyRequest {
  /** Planning problem as a JSON object or JSON text. */
  problem: string | Record<string, unknown>;
  /** Policy as a JSON object, entries array or JSON text. */
  policy: string | Record<string, unknown>;
}

/** Success response for policy. */
export interface PolicyResponse {
  /** Initial states of the problem. */
  initial_states?: string[];
  /** States reachable under the policy. */
  reachable?: string[];
  /** Reachable goal states. */
  goal_states?: string[];
  /** Admitted policy entries as [state, action]. */
  entries?: string[][];
  /** Admitted policy as N-Triples. */
  ntriples?: string;
}

/** Project YAML/JSON/TOML/Markdown source into a lossless RDF byte cover and prove the round trip. */
export interface Carrier_projectRequest {
  /** Carrier codec. */
  codec: string;
  /** Source text. */
  text: string;
  /** Source label. */
  source?: string;
  /** Tighten the source-byte cap. */
  max_source_bytes?: number | null;
}

/** Success response for carrier_project. */
export interface Carrier_projectResponse {
  /** Canonical codec name. */
  codec?: string;
  /** Cover root IRI. */
  root?: string;
  /** Cover as N-Quads. */
  nquads?: string;
  /** Quad count. */
  quads?: number;
  /** Source byte length. */
  source_bytes?: number;
  /** Cover decoded back to the exact source bytes. */
  roundtrip?: boolean;
}

/** Reconstruct source bytes from a carrier cover. */
export interface Carrier_decodeRequest {
  /** Carrier codec. */
  codec: string;
  /** Cover root IRI. */
  root: string;
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
}

/** Success response for carrier_decode. */
export interface Carrier_decodeResponse {
  /** Canonical codec name. */
  codec?: string;
  /** Decoded source text. */
  text?: string;
  /** Decoded byte length. */
  bytes?: number;
}

/** Write a dataset as five in-memory Parquet tables plus a source manifest. */
export interface Columnar_projectRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
}

/** Success response for columnar_project. */
export interface Columnar_projectResponse {
  /** Base64 Parquet bytes keyed by table name. */
  files?: unknown;
  /** Per-table rows/bytes/SHA-512, total_bytes, source_manifest_b64, source_manifest_sha512. */
  manifest?: unknown;
  /** No losses reported. */
  lossless?: boolean;
}

/** Read five base64 Parquet tables back to N-Quads. */
export interface Columnar_readRequest {
  /** Base64 Parquet text keyed by table name (all five required). */
  files: unknown;
}

/** Success response for columnar_read. */
export interface Columnar_readResponse {
  /** Dataset as N-Quads. */
  nquads?: string;
  /** Quad count. */
  quads?: number;
  /** Blob count. */
  blobs?: number;
  /** Total blob bytes. */
  blob_bytes?: number;
  /** No losses reported. */
  lossless?: boolean;
}

/** Symmetric concise bounded description of a subject. */
export interface DescribeRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** Subject IRI. */
  subject: string;
}

/** Success response for describe. */
export interface DescribeResponse {
  /** Description as N-Quads. */
  nquads?: string;
  /** Quad count. */
  quads?: number;
}

/** Term, subject, predicate, object and graph statistics of a dataset. */
export interface Dataset_statisticsRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
}

/** Success response for dataset_statistics. */
export interface Dataset_statisticsResponse {
  /** Quad count. */
  quads?: number;
  /** Term count. */
  terms?: number;
  /** Canonical statement lines. */
  serialized_statements?: number;
  /** Distinct subjects. */
  distinct_subjects?: number;
  /** Distinct predicates. */
  distinct_predicates?: number;
  /** Distinct objects. */
  distinct_objects?: number;
  /** Named graphs. */
  named_graphs?: string[];
  /** Quads in the default graph. */
  default_graph_quads?: number;
  /** Quad count per predicate. */
  predicate_counts?: unknown;
}

/** Parse SSSOM TSV into a mapping set with validation diagnostics. */
export interface Sssom_parseRequest {
  /** SSSOM TSV. */
  text: string;
  /** Also return the mapping set as N-Quads. */
  rdf?: boolean;
}

/** Success response for sssom_parse. */
export interface Sssom_parseResponse {
  /** Mapping set metadata. */
  meta?: unknown;
  /** Mappings. */
  mappings?: Record<string, unknown>[];
  /** Validation diagnostics: {severity, code, message, instance, check}. */
  diagnostics?: Record<string, unknown>[];
  /** RDF projection; present when rdf is true. */
  nquads?: string;
}

/** Serialize a mapping set to SSSOM TSV. */
export interface Sssom_serializeRequest {
  /** Mappings: {subject_id, predicate_id, object_id, mapping_justification, ...}. */
  mappings: Record<string, unknown>[];
  /** Mapping set metadata. */
  meta?: unknown;
}

/** Success response for sssom_serialize. */
export interface Sssom_serializeResponse {
  /** SSSOM TSV. */
  text?: string;
}

/** Compute the owl:imports closure over caller-supplied documents (offline only). */
export interface Imports_closureRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** Map of import IRI to data spec. */
  documents?: unknown | null;
  /** Must be absent or false; remote fetch is refused. */
  fetch?: boolean;
}

/** Success response for imports_closure. */
export interface Imports_closureResponse {
  /** Imports resolved from documents, in visit order. */
  resolved?: string[];
  /** Imports with no supplied document. */
  unresolved?: string[];
  /** [from, to] import edges. */
  edges?: string[][];
}

/** RFC 3986/3987 parse, normalize, resolve, CURIE expand/compact, host and BCP 47 langtag batch actions. */
export interface IriRequest {
  /** Action. */
  action: string;
  /** Input strings. */
  inputs: string[];
  /** Base IRI; required for resolve. */
  base?: string;
  /** Prefix to namespace map; required for expand and compact. */
  prefixes?: unknown;
}

/** Success response for iri. */
export interface IriResponse {
  /** Action performed. */
  action?: string;
  /** Result count. */
  count?: number;
  /** Per-item results; a malformed item is {ok:false, code, message}. */
  results?: Record<string, unknown>[];
}

/** Semi-naive Datalog with per-row search-completeness evidence. */
export interface Datalog_evidenceRequest {
  /** Rules: {head, body}; terms starting with ? are variables. */
  rules: Record<string, unknown>[];
  /** Ground facts as [subject, predicate, object] strings. */
  facts: string[][];
  /** Declared negation-scope completeness. */
  completeness?: string;
  /** Whether closure is declared. */
  closure_declared?: boolean;
}

/** Success response union for datalog_evidence, discriminated by outcome. */
export type Datalog_evidenceResponse =
  | (Datalog_evidenceComplete)
  | (Datalog_evidenceUndetermined)
;
/** Success response for datalog_evidence (complete). */
export interface Datalog_evidenceComplete {
  outcome: "complete";
  /** Facts in the fixpoint. */
  count?: number;
  /** Sorted fixpoint facts. */
  facts?: string[][];
  /** {rows, complete, undetermined, not_evaluated, scope}. */
  evidence?: unknown;
}

/** Success response for datalog_evidence (undetermined). */
export interface Datalog_evidenceUndetermined {
  outcome: "undetermined";
  /** Rule at which evaluation stayed undetermined. */
  rule?: unknown;
  /** Undetermined site. */
  site?: string;
}


/** SLG-tabled backward resolution of a goal; every answer proof is re-checked. */
export interface Datalog_checkRequest {
  /** Rules: {head, body}; terms starting with ? are variables. */
  rules: Record<string, unknown>[];
  /** Ground facts as [subject, predicate, object] strings. */
  facts: string[][];
  /** Goal triple [s, p, o]. */
  goal: string[];
}

/** Success response for datalog_check. */
export interface Datalog_checkResponse {
  /** complete or partial. */
  status?: string;
  /** Answer count. */
  count?: number;
  /** Answers: {atom, bindings, derivation_id, checked}. */
  answers?: Record<string, unknown>[];
}

/** Predicate stratification of a Datalog rule program. */
export interface Datalog_strataRequest {
  /** Rules: {head, body}; terms starting with ? are variables. */
  rules: Record<string, unknown>[];
}

/** Success response for datalog_strata. */
export interface Datalog_strataResponse {
  /** Predicate to stratum level. */
  strata?: unknown;
  /** Highest stratum. */
  max_stratum?: number;
}

/** Run bounded N3 reasoning and return the proof as N3 text in the pe: vocabulary. */
export interface N3_proveRequest {
  /** Notation3 document. */
  text: string;
  /** Source label. */
  label?: string;
}

/** Success response for n3_prove. */
export interface N3_proveResponse {
  /** Proof as N3. */
  proof?: string;
  /** Source label. */
  label?: string;
  /** Derived fact count. */
  derived?: number;
  /** Proof step count. */
  steps?: number;
}

/** Re-perform every step of an N3 proof against its source under the hardened CheckPolicy. */
export interface N3_checkRequest {
  /** N3 source program. */
  source: string;
  /** Proof document. */
  proof: string;
  /** Source label. */
  label?: string;
}

/** Success response for n3_check. */
export interface N3_checkResponse {
  /** Always true on ok; an invalid proof is a refusal. */
  valid?: boolean;
  /** Steps. */
  steps?: number;
  /** Verified steps. */
  verified?: number;
  /** {kind, conclusion}. */
  obligations?: Record<string, unknown>[];
  /** {condition, conclusion, detail}. */
  failures?: Record<string, unknown>[];
  /** Counts by kind. */
  counts?: unknown;
}

/** Materialize an entailment regime and return the full ReasoningReport. */
export interface Entail_reportRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** Entailment regime. */
  regime: string;
  /** Narrow the stored-fact cap. */
  max_stored_facts?: number;
  /** Narrow the join-step cap. */
  max_join_steps?: number;
}

/** Success response for entail_report. */
export interface Entail_reportResponse {
  /** Regime name. */
  regime?: string;
  /** exact, exact-within-boundaries or sound-incomplete. */
  completeness?: string;
  /** Rules not applied. */
  missing_rules?: string[];
  /** {rule, count}. */
  rules_fired?: Record<string, unknown>[];
  /** Boundary constructs. */
  boundaries?: string[];
  /** Extensions. */
  extensions?: string[];
  /** Contract hash. */
  contract_hash?: string;
  /** Withheld surrogate count. */
  withheld_surrogates?: unknown;
  /** {join_steps, stored_facts, term_arena_bytes}. */
  budget?: unknown;
  /** Termination cause; null when none. */
  termination?: unknown;
  /** Inconsistency rule; null when none. */
  inconsistency?: unknown;
  /** Quads added. */
  added?: number;
  /** Closure quad count. */
  closure_quads?: number;
}

/** Description-Logic reasoner services, each with its DlCertificate. */
export interface Reason_checkRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** Reasoner service. */
  service: string;
  /** Class IRI; required for satisfiability and instances. */
  class?: string;
}

/** Success response for reason_check. */
export interface Reason_checkResponse {
  /** Service run. */
  service?: string;
  /** DlCertificate. */
  certificate?: unknown;
  /** true, false or unknown. */
  verdict?: string;
  /** classify only. */
  subsumptions?: (Term | null)[][];
  /** classify only. */
  equivalences?: (Term | null)[][];
  /** classify only. */
  unsatisfiable?: Term[];
  /** realize only. */
  types?: (Term | null)[][];
  /** instances only. */
  instances?: Term[];
}

/** A re-checked ChaseProof for one conclusion triple. */
export interface Entail_explainRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** Entailment regime. */
  regime: string;
  /** Subject IRI. */
  subject: string;
  /** Predicate IRI. */
  predicate: string;
  /** Object IRI. */
  object: string;
  /** Graph IRI. */
  graph?: string;
  /** Narrow the stored-fact cap. */
  max_stored_facts?: number;
  /** Narrow the join-step cap. */
  max_join_steps?: number;
}

/** Success response for entail_explain. */
export interface Entail_explainResponse {
  /** Regime token. */
  regime?: string;
  /** {subject, predicate, object}. */
  conclusion?: unknown;
  /** Asserted rather than inferred. */
  asserted?: boolean;
  /** Proof steps. */
  steps?: unknown;
  /** Rules used. */
  rules?: string[];
  /** Backward-resolution status. */
  backward?: string;
  /** Proof digest (hex). */
  digest?: string;
  /** Always true. */
  checked?: boolean;
  /** Fact re-derived by the checker. */
  derived?: unknown;
}

/** Cold certify report for a SHACL shapes graph. */
export interface Shapes_lintRequest {
  /** Shapes graph as Turtle. */
  shapes: string;
  /** Base IRI. */
  base?: string;
}

/** Success response for shapes_lint. */
export interface Shapes_lintResponse {
  /** No findings. */
  clean?: boolean;
  /** Finding count. */
  findings?: unknown;
  /** Load error; null when none. */
  load_error?: unknown;
  /** SHACL-SHACL results. */
  shacl_shacl?: Record<string, unknown>[];
  /** {rule, shape, message}. */
  diagnostics?: Record<string, unknown>[];
  /** Unexecuted count; null when none. */
  unexecuted?: unknown;
  /** Unanchored import count. */
  unanchored_imports?: number;
  /** Rendered report. */
  report?: string;
}

/** Dated SHACL law identities and optional SPARQL query admission under a law. */
export interface Shapes_profileRequest {
  /** SHACL profile id; defaults to the legacy profile. */
  profile?: string;
  /** SPARQL query to test for admission. */
  query?: string;
  /** Query purpose; required with query. */
  purpose?: string;
  /** Pre-bound parameter names. */
  parameters?: string[] | null;
}

/** Success response for shapes_profile. */
export interface Shapes_profileResponse {
  /** Selected profile identity. */
  profile?: unknown;
  /** All known profiles. */
  profiles?: Record<string, unknown>[];
  /** true, false, or null when no query was given. */
  admitted?: unknown;
  /** {reason, variable, message}, or null. */
  refusal?: unknown;
}

/** Run the SHACL-AF rule processor under explicit resource limits. */
export interface Shapes_rulesRequest {
  /** Shapes graph as Turtle. */
  shapes: string;
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** Base IRI. */
  base?: string;
  /** Narrowing limits: max_term_generating_rounds, max_generated_terms, max_stored_facts, max_join_steps. */
  limits?: unknown | null;
}

/** Success response for shapes_rules. */
export interface Shapes_rulesResponse {
  /** Inferred triple count. */
  inferred?: number;
  /** Inferred triples as N-Triples. */
  ntriples?: string;
  /** Contract hash. */
  contract_hash?: string;
}

/** Ontology-aware SHACL to JSON Schema/OpenAPI compilation with coverage manifest. */
export interface Shapes_compileRequest {
  /** Shapes graph as Turtle. */
  shapes: string;
  /** Primary namespace prefix. */
  primary_prefix: string;
  /** Prefix to namespace map. */
  prefixes?: unknown;
  /** Schema surface mode. */
  mode?: string;
  /** Ontology; required for ontology_complete. */
  ontology?: DataSpec;
  /** Base IRI. */
  base?: string;
}

/** Success response for shapes_compile. */
export interface Shapes_compileResponse {
  /** Compilation cache key. */
  key?: string;
  /** Mode used. */
  mode?: string;
  /** Coverage manifest. */
  coverage?: unknown;
  /** Class-expression manifest; null when absent. */
  class_expressions?: unknown;
  /** JSON Schema text. */
  schema_json?: string;
  /** OpenAPI text. */
  openapi_json?: string;
  /** Loss ledger. */
  losses?: unknown;
}

/** Compile shapes then project to LinkML, TypeScript, GraphQL or Pydantic. */
export interface Shapes_emitRequest {
  /** Emit format. */
  format: string;
  /** Schema name. */
  name: string;
  /** Docstring. */
  docstring: string;
  /** Module docstring; defaults to docstring. */
  module_docstring?: string;
  /** GraphQL fallback scalar. */
  fallback_scalar?: string;
  /** LinkML config {schema_id, default_prefix, prefixes}; required for linkml. */
  linkml?: unknown;
  /** Shapes graph as Turtle. */
  shapes: string;
  /** Primary namespace prefix. */
  primary_prefix: string;
  /** Prefix to namespace map. */
  prefixes?: unknown;
  /** Schema surface mode. */
  mode?: string;
  /** Ontology; required for ontology_complete. */
  ontology?: DataSpec;
  /** Base IRI. */
  base?: string;
}

/** Success response for shapes_emit. */
export interface Shapes_emitResponse {
  /** Format emitted. */
  format?: string;
  /** Compilation cache key. */
  key?: string;
  /** Artifact path to text. */
  artifacts?: unknown;
  /** Format-specific details (model_paths, element_names). */
  details?: unknown;
  /** Emit loss ledger. */
  losses?: unknown;
  /** Compile loss ledger. */
  compile_losses?: unknown;
}

/** Import JSON Schema or LinkML back to SHACL shapes. */
export interface Shapes_importRequest {
  /** Import format. */
  format: string;
  /** Schema text. */
  schema: string;
  /** Primary namespace prefix. */
  primary_prefix: string;
  /** Prefix to namespace map. */
  prefixes?: unknown;
  /** Datatype IRI overrides: string, boolean, integer, number, date_time, date, time, uri. */
  datatypes?: unknown;
}

/** Success response for shapes_import. */
export interface Shapes_importResponse {
  /** Format imported. */
  format?: string;
  /** Imported node shapes. */
  shape_count?: number;
  /** {id, property_shapes, constraints}. */
  shapes?: Record<string, unknown>[];
  /** Loss ledger. */
  losses?: unknown;
}

/** Atomic SPARQL 1.1 Update over the in-memory dataset; LOAD and SERVICE are refused. */
export interface Sparql_updateRequest {
  /** Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted. */
  data: DataSpec;
  /** SPARQL Update text. */
  update: string;
  /** Base IRI. */
  base?: string;
}

/** Success response for sparql_update. */
export interface Sparql_updateResponse {
  /** Operation count. */
  operations?: number;
  /** Quads before. */
  quads_before?: number;
  /** Quads after. */
  quads?: number;
  /** Resulting dataset as N-Quads. */
  nquads?: string;
}

