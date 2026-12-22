/// Schema identifier of the registry document.
pub const REGISTRY_SCHEMA: &str = "graphlaw.capability-registry/1";

/// Namespace of the consumer-facing capability vocabulary.
pub const GAC_NAMESPACE: &str = "http://seanchatmangpt.github.io/packs/graphlaw-ash-capability#";

/// Base IRI under which registry individuals are minted.
pub const REGISTRY_BASE: &str = "https://graphlaw.dev/registry#";

/// Default value of a registry field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldDefault {
    /// No default.
    None,
    /// String default.
    Str(&'static str),
    /// Integer default.
    Int(i64),
    /// Boolean default.
    Bool(bool),
}

/// One field of a request, response variant, refusal detail or law step.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    /// snake_case wire name.
    pub name: &'static str,
    /// Type from the closed vocabulary (`string`, `integer`, `list<term>`, ...).
    pub ty: &'static str,
    /// Whether the field must be present.
    pub required: bool,
    /// Whether an explicit JSON null is accepted as absent.
    pub nullable: bool,
    /// One-line documentation.
    pub doc: &'static str,
    /// Informational enumeration (never client-enforced); empty when none.
    pub enum_values: &'static [&'static str],
    /// Default value.
    pub default: FieldDefault,
}

impl Field {
    const fn new(name: &'static str, ty: &'static str, required: bool, doc: &'static str) -> Self {
        Field {
            name,
            ty,
            required,
            nullable: false,
            doc,
            enum_values: &[],
            default: FieldDefault::None,
        }
    }

    const fn nullable(mut self) -> Self {
        self.nullable = true;
        self
    }

    const fn with_enum(mut self, values: &'static [&'static str]) -> Self {
        self.enum_values = values;
        self
    }

    const fn with_default(mut self, default: FieldDefault) -> Self {
        self.default = default;
        self
    }
}

const fn req(name: &'static str, ty: &'static str, doc: &'static str) -> Field {
    Field::new(name, ty, true, doc)
}

const fn opt(name: &'static str, ty: &'static str, doc: &'static str) -> Field {
    Field::new(name, ty, false, doc)
}

/// One response shape of an op.
#[derive(Debug, Clone, Copy)]
pub struct Variant {
    /// Discriminating tag value; `None` for untagged ops.
    pub tag: Option<&'static str>,
    /// Field carrying the tag; `None` for untagged ops.
    pub tag_field: Option<&'static str>,
    /// Fields of this variant.
    pub fields: &'static [Field],
}

/// One ABI op.
#[derive(Debug, Clone, Copy)]
pub struct Op {
    /// Wire name.
    pub name: &'static str,
    /// One-line summary.
    pub summary: &'static str,
    /// Request fields (the `op` key itself is implicit).
    pub request: &'static [Field],
    /// Response variants.
    pub responses: &'static [Variant],
    /// Refusal kinds the op source can emit.
    pub refusal_kinds: &'static [&'static str],
    /// `details.code` values the op source can emit.
    pub refusal_codes: &'static [&'static str],
}

/// One `details.code` refusal code.
#[derive(Debug, Clone, Copy)]
pub struct RefusalCodeRow {
    /// Wire code.
    pub code: &'static str,
    /// Top-level refusal kind that accompanies the code, when fixed.
    pub kind: Option<&'static str>,
    /// Detail fields.
    pub fields: &'static [Field],
}

/// One step of the `law` op.
#[derive(Debug, Clone, Copy)]
pub struct LawStepRow {
    /// Wire name.
    pub name: &'static str,
    /// Lease ceiling the step requires; `None` when the step is not leased.
    pub ceiling: Option<&'static str>,
    /// Step fields.
    pub fields: &'static [Field],
}

/// One dialect row.
#[derive(Debug, Clone, Copy)]
pub struct DialectRow {
    /// Wire name.
    pub name: &'static str,
    /// Additional accepted names.
    pub aliases: &'static [&'static str],
    /// Name used in responses (the Rust variant name).
    pub response_name: &'static str,
    /// Media type, for RDF dialects that serialize.
    pub media_type: Option<&'static str>,
}

/// Engines that own dialects.
pub const ENGINES: &[&str] = &["PurRdf", "FrozenDuckdb"];
/// Refusal kinds.
pub const REFUSAL_KINDS: &[&str] = &[
    "NotSemanticContent",
    "Ambiguous",
    "EngineRejected",
    "Unsupported",
    "ResourceLimit",
    "TierMismatch",
    "DuckDb",
    "BareSql",
    "Fuse",
    "ShaclJs",
];
/// Entailment regimes.
pub const REGIMES: &[&str] = &["simple", "rdf", "rdfs", "owl-rl", "d"];
/// Lease ceilings.
pub const LEASE_CEILINGS: &[&str] = &["observe", "select", "construct"];
/// Lease refusal reasons.
pub const LEASE_REASONS: &[&str] = &[
    "expired",
    "out_of_scope",
    "ceiling",
    "bad_signature",
    "untrusted_key",
    "clock_skew",
];
/// Receipt refusal reasons.
pub const RECEIPT_REASONS: &[&str] = &["unattested", "bad_signature", "untrusted_key"];
/// Policy refusal kinds.
pub const POLICY_REFUSAL_KINDS: &[&str] = &[
    "MissingEntry",
    "InventedOutcome",
    "BadMass",
    "DeadEnd",
    "Malformed",
];

/// RDF dialects, in wire order.
pub const RDF_DIALECTS: &[DialectRow] = &[
    DialectRow {
        name: "turtle",
        aliases: &["ttl"],
        response_name: "Turtle",
        media_type: Some("text/turtle"),
    },
    DialectRow {
        name: "trig",
        aliases: &[],
        response_name: "TriG",
        media_type: Some("application/trig"),
    },
    DialectRow {
        name: "ntriples",
        aliases: &["nt"],
        response_name: "NTriples",
        media_type: Some("application/n-triples"),
    },
    DialectRow {
        name: "nquads",
        aliases: &["nq"],
        response_name: "NQuads",
        media_type: Some("application/n-quads"),
    },
    DialectRow {
        name: "rdfxml",
        aliases: &["rdf", "owl"],
        response_name: "RdfXml",
        media_type: Some("application/rdf+xml"),
    },
    DialectRow {
        name: "jsonld",
        aliases: &[],
        response_name: "JsonLd",
        media_type: Some("application/ld+json"),
    },
    DialectRow {
        name: "yamlld",
        aliases: &[],
        response_name: "YamlLd",
        media_type: Some("application/ld+yaml"),
    },
    DialectRow {
        name: "trix",
        aliases: &[],
        response_name: "TriX",
        media_type: Some("application/trix"),
    },
    DialectRow {
        name: "hextuples",
        aliases: &["hext"],
        response_name: "HexTuples",
        media_type: Some("application/x-hextuples"),
    },
];

/// Non-RDF dialects, in wire order.
pub const OTHER_DIALECTS: &[DialectRow] = &[
    DialectRow {
        name: "n3",
        aliases: &[],
        response_name: "N3",
        media_type: None,
    },
    DialectRow {
        name: "sparql",
        aliases: &["rq"],
        response_name: "Sparql",
        media_type: None,
    },
    DialectRow {
        name: "sql",
        aliases: &[],
        response_name: "SqlRdf",
        media_type: Some("text/turtle"),
    },
    DialectRow {
        name: "shexc",
        aliases: &["shex"],
        response_name: "ShExC",
        media_type: None,
    },
    DialectRow {
        name: "shexj",
        aliases: &[],
        response_name: "ShExJ",
        media_type: None,
    },
];

const KINDS_ROUTED: &[&str] = &[
    "NotSemanticContent",
    "Ambiguous",
    "EngineRejected",
    "Unsupported",
    "ResourceLimit",
];
const KINDS_ENGINE: &[&str] = &["EngineRejected", "Unsupported", "ResourceLimit"];
const KINDS_SNIFF: &[&str] = &[
    "NotSemanticContent",
    "Ambiguous",
    "Unsupported",
    "ResourceLimit",
];
const KINDS_CAPABILITIES: &[&str] = &["Unsupported", "ResourceLimit"];
const CODES_LIMIT: &[&str] = &["ResourceLimit"];
const KINDS_N3_PROOF: &[&str] = &["EngineRejected", "Unsupported", "ResourceLimit", "Fuse"];
const CODES_N3_PROVE: &[&str] = &["ResourceLimit", "Fuse"];
const CODES_CARRIER: &[&str] = &["ResourceLimit", "CarrierRefused", "CarrierUnsupportedCodec"];
const CODES_N3_CHECK: &[&str] = &["ResourceLimit", "N3-PROOF-INVALID"];
const CODES_REASONER: &[&str] = &[
    "ResourceLimit",
    "ENTAIL-INCONSISTENT",
    "REASONER-UNSATISFIABLE",
    "REASONER-UNDECIDED",
];
const CODES_EXPLAIN: &[&str] = &[
    "ResourceLimit",
    "ENTAIL-INCONSISTENT",
    "REASONER-UNSATISFIABLE",
    "REASONER-UNDECIDED",
    "EXPLAIN-NOT-DERIVED",
    "EXPLAIN-EXISTENTIAL",
    "EXPLAIN-BACKWARD-DISAGREEMENT",
    "EXPLAIN-UNCHECKED",
];
const CODES_SPARQL_UPDATE: &[&str] = &[
    "ResourceLimit",
    "SparqlUpdateLoadRefused",
    "SparqlUpdateServiceRefused",
];
const CODES_SCHEMA: &[&str] = &[
    "ResourceLimit",
    "SHAPES-SCHEMA-COMPILE-REFUSED",
    "SHAPES-SCHEMA-NAMESPACE-REFUSED",
    "SHAPES-SCHEMA-SHAPES-REFUSED",
    "SHAPES-SCHEMA-EMIT-REFUSED",
    "SHAPES-SCHEMA-IMPORT-REFUSED",
];
const RULES_ARR: Field = req(
    "rules",
    "list<object>",
    "Rules: {head, body}; terms starting with ? are variables.",
);
const FACTS_ARR: Field = req(
    "facts",
    "list<list<string>>",
    "Ground facts as [subject, predicate, object] strings.",
);

const DATA: Field = req(
    "data",
    "data_spec",
    "Data to operate on: an object {text, dialect?, hint?, base?}; the dialect is sniffed when omitted.",
);

const NOT_TAGGED: Option<&str> = None;

const fn one(fields: &'static [Field]) -> Variant {
    Variant {
        tag: NOT_TAGGED,
        tag_field: NOT_TAGGED,
        fields,
    }
}

/// The 39 advertised ABI ops in wire order (the 14 original ops, then the purrdf 5.1.0 expansion).
pub const OPS: &[Op] = &[
    Op {
        name: "capabilities",
        summary: "Report ABI version, crate version, semantic authorities, dialects, ops and registry digests.",
        request: &[],
        responses: &[one(&[
            req(
                "abi",
                "integer",
                "ABI revision (legacy alias of abi_version).",
            ),
            req("abi_version", "integer", "ABI revision."),
            req("crate", "string", "GraphLaw crate version."),
            req(
                "authorities",
                "list<object>",
                "Semantic authority map: {capability, authority, revision}.",
            ),
            req("rdf_dialects", "list<string>", "RDF dialect wire names."),
            req(
                "other_dialects",
                "list<string>",
                "Non-RDF dialect wire names.",
            ),
            req("ops", "list<string>", "ABI op names in registry order."),
            opt(
                "registry_schema",
                "string",
                "Registry schema id; absent on engines older than v26.9.29.",
            ),
            opt(
                "registry_sha512",
                "string",
                "Registry digest; absent on engines older than v26.9.29.",
            ),
            opt(
                "surface_sha512",
                "string",
                "Surface digest; absent on engines older than v26.9.29.",
            ),
        ])],
        refusal_kinds: KINDS_CAPABILITIES,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "sniff",
        summary: "Route text to a dialect and owning engine without parsing it.",
        request: &[
            req("text", "string", "Text to route."),
            opt("hint", "string", "File extension or name hint.").nullable(),
        ],
        responses: &[one(&[
            req("dialect", "string", "Sniffed dialect (Rust variant name)."),
            req(
                "engine",
                "string",
                "Owning engine (PurRdf or FrozenDuckdb).",
            ),
        ])],
        refusal_kinds: KINDS_SNIFF,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "parse",
        summary: "Parse text with the owning engine; counts quads or validates syntax.",
        request: &[
            req("text", "string", "Text to parse."),
            opt("dialect", "string", "Dialect name; sniffed when omitted.").nullable(),
            opt(
                "hint",
                "string",
                "File extension or name hint for sniffing.",
            )
            .nullable(),
            opt("base", "string", "Base IRI.").nullable(),
        ],
        responses: &[one(&[
            req("dialect", "string", "Dialect used (Rust variant name)."),
            opt("quads", "integer", "Quad count; present for RDF dialects."),
            opt(
                "id",
                "string",
                "Content-addressed state id; present for RDF dialects.",
            ),
            opt(
                "valid",
                "boolean",
                "Syntax validity; present for non-RDF dialects.",
            ),
        ])],
        refusal_kinds: KINDS_ROUTED,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "convert",
        summary: "Serialize parsed RDF text into another RDF dialect.",
        request: &[
            req("text", "string", "Text to convert."),
            req("to", "string", "Target RDF dialect name."),
            opt(
                "dialect",
                "string",
                "Source dialect name; sniffed when omitted.",
            )
            .nullable(),
            opt(
                "hint",
                "string",
                "File extension or name hint for sniffing.",
            )
            .nullable(),
            opt("base", "string", "Base IRI.").nullable(),
        ],
        responses: &[one(&[
            req("text", "string", "Serialized output."),
            req("id", "string", "Content-addressed id of the source state."),
        ])],
        refusal_kinds: KINDS_ROUTED,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "canonical",
        summary: "Canonicalize a dataset to N-Quads and return its content-addressed id.",
        request: &[DATA],
        responses: &[one(&[
            req("id", "string", "Content-addressed state id."),
            req("nquads", "string", "Canonical N-Quads."),
            req("quads", "integer", "Quad count."),
        ])],
        refusal_kinds: KINDS_ROUTED,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "sparql",
        summary: "Evaluate a SPARQL query over a dataset.",
        request: &[
            DATA,
            req("query", "string", "SPARQL query text."),
            opt("base", "string", "Base IRI.").nullable(),
        ],
        responses: &[
            Variant {
                tag: Some("solutions"),
                tag_field: Some("kind"),
                fields: &[
                    req("variables", "list<string>", "Projected variable names."),
                    req(
                        "rows",
                        "list<list<term>>",
                        "Solution rows; null marks an unbound cell.",
                    ),
                ],
            },
            Variant {
                tag: Some("graph"),
                tag_field: Some("kind"),
                fields: &[
                    req("nquads", "string", "Constructed graph as N-Quads."),
                    req("quads", "integer", "Quad count of the constructed graph."),
                ],
            },
            Variant {
                tag: Some("boolean"),
                tag_field: Some("kind"),
                fields: &[req("value", "boolean", "ASK result.")],
            },
        ],
        refusal_kinds: KINDS_ROUTED,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "shacl",
        summary: "Validate a dataset against SHACL shapes.",
        request: &[
            DATA,
            req("shapes", "string", "SHACL shapes graph as Turtle text."),
            opt("base", "string", "Base IRI.").nullable(),
        ],
        responses: &[one(&[
            req("conforms", "boolean", "True when the data conforms."),
            req(
                "results",
                "list<object>",
                "Validation results: {focus, path, value, severity, component, shape, message}.",
            ),
        ])],
        refusal_kinds: KINDS_ROUTED,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "shex",
        summary: "Validate a dataset against a ShEx schema and shape map.",
        request: &[
            DATA,
            req("schema", "string", "ShEx schema text."),
            opt("schema_dialect", "string", "Schema syntax.")
                .with_enum(&["shexc", "shexj"])
                .with_default(FieldDefault::Str("shexc"))
                .nullable(),
            req("map", "string", "Shape map text."),
            opt("base", "string", "Base IRI.").nullable(),
        ],
        responses: &[one(&[
            req(
                "conforms",
                "boolean",
                "True when every map entry is conformant.",
            ),
            req(
                "entries",
                "list<object>",
                "Shape map entries: {node, shape, status, reason}.",
            ),
        ])],
        refusal_kinds: KINDS_ROUTED,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "n3",
        summary: "Run bounded Notation3 forward reasoning over a document.",
        request: &[req(
            "text",
            "string",
            "Notation3 document with data and rules.",
        )],
        responses: &[one(&[req(
            "derived",
            "any",
            "Reasoner output; shape is owned by purrdf::n3.",
        )])],
        refusal_kinds: KINDS_ENGINE,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "entail",
        summary: "Materialize an entailment regime over a dataset.",
        request: &[
            DATA,
            req("regime", "string", "Entailment regime.").with_enum(REGIMES),
        ],
        responses: &[one(&[
            req("nquads", "string", "Closure as N-Quads."),
            req("added", "integer", "Quads added by materialization."),
        ])],
        refusal_kinds: KINDS_ROUTED,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "datalog",
        summary: "Evaluate Datalog rules over triple facts to a fixpoint.",
        request: &[
            req(
                "rules",
                "list<object>",
                "Rules: {head: [s,p,o], body: [[s,p,o], ...]}; terms starting with ? are variables.",
            ),
            req(
                "facts",
                "list<list<string>>",
                "Ground facts as [subject, predicate, object] strings.",
            ),
        ],
        responses: &[one(&[
            req("count", "integer", "Number of facts in the fixpoint."),
            req(
                "facts",
                "list<list<string>>",
                "Sorted fixpoint facts as [subject, predicate, object].",
            ),
        ])],
        refusal_kinds: KINDS_ENGINE,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "hooks",
        summary: "Materialize a knowledge-hook pack over a dataset.",
        request: &[
            req(
                "pack",
                "data_spec",
                "Hook pack as a data spec (kh: vocabulary).",
            ),
            DATA,
        ],
        responses: &[one(&[
            req(
                "id",
                "string",
                "Content-addressed id of the materialized state.",
            ),
            req("rounds", "integer", "Fixpoint rounds executed."),
            req("quads", "integer", "Quad count of the materialized state."),
            req("nquads", "string", "Materialized state as N-Quads."),
            req(
                "firings",
                "list<object>",
                "Hook firings: {hook, round, added, row}.",
            ),
        ])],
        refusal_kinds: KINDS_ROUTED,
        refusal_codes: CODES_LIMIT,
    },
    Op {
        name: "law",
        summary: "Run an ordered chain of law steps with receipts and optional lease authorization.",
        request: &[
            DATA,
            req("steps", "list<object>", "Ordered law steps; see law_steps."),
            opt(
                "signed_lease",
                "object",
                "Signed lease {lease, attestation}; verified offline against trusted_keys.",
            ),
            opt(
                "lease",
                "object",
                "Unsigned lease; refused unless unverified_lease is true.",
            ),
            opt(
                "trusted_keys",
                "list<string>",
                "Hex Ed25519 public keys trusted to sign leases.",
            ),
            opt(
                "max_skew_secs",
                "integer",
                "Clock skew tolerance for signed leases in seconds.",
            )
            .nullable(),
            opt(
                "unverified_lease",
                "boolean",
                "Accept an unsigned lease; proves nothing about its issuer.",
            ),
            opt(
                "now_unix",
                "integer",
                "Caller clock in unix seconds; used only with an unverified lease.",
            ),
        ],
        responses: &[one(&[
            req(
                "states",
                "list<string>",
                "State ids after each step, starting with the input.",
            ),
            req("receipts", "list<object>", "Receipts, one per transition."),
            req("nquads", "string", "Final state as N-Quads."),
        ])],
        refusal_kinds: KINDS_ROUTED,
        refusal_codes: &[
            "Refused",
            "ResourceLimit",
            "PlanRefused",
            "ReceiptRequired",
            "ReceiptRefused",
            "LeaseRefused",
            "NotAdmitted",
            "UnverifiedLeaseRefused",
        ],
    },
    Op {
        name: "policy",
        summary: "Admit a FOND policy as strong-cyclic against a planning problem.",
        request: &[
            req(
                "problem",
                "json_or_string",
                "Planning problem as a JSON object or JSON text.",
            ),
            req(
                "policy",
                "json_or_string",
                "Policy as a JSON object, entries array or JSON text.",
            ),
        ],
        responses: &[one(&[
            req(
                "initial_states",
                "list<string>",
                "Initial states of the problem.",
            ),
            req(
                "reachable",
                "list<string>",
                "States reachable under the policy.",
            ),
            req("goal_states", "list<string>", "Reachable goal states."),
            req(
                "entries",
                "list<list<string>>",
                "Admitted policy entries as [state, action].",
            ),
            req("ntriples", "string", "Admitted policy as N-Triples."),
        ])],
        refusal_kinds: KINDS_ENGINE,
        refusal_codes: &["ResourceLimit", "PolicyRefused"],
    },
    Op { name: "carrier_project", summary: "Project YAML/JSON/TOML/Markdown source into a lossless RDF byte cover and prove the round trip.",
        request: &[
            req("codec", "string", "Carrier codec.").with_enum(&["yaml", "json", "toml", "markdown"]),
            req("text", "string", "Source text."),
            opt("source", "string", "Source label."),
            opt("max_source_bytes", "integer", "Tighten the source-byte cap.").nullable(),
        ],
        responses: &[one(&[
            req("codec", "string", "Canonical codec name."),
            req("root", "string", "Cover root IRI."),
            req("nquads", "string", "Cover as N-Quads."),
            req("quads", "integer", "Quad count."),
            req("source_bytes", "integer", "Source byte length."),
            req("roundtrip", "boolean", "Cover decoded back to the exact source bytes."),
        ])],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_CARRIER },
    Op { name: "carrier_decode", summary: "Reconstruct source bytes from a carrier cover.",
        request: &[
            req("codec", "string", "Carrier codec.").with_enum(&["yaml", "json", "toml", "markdown"]),
            req("root", "string", "Cover root IRI."),
            DATA,
        ],
        responses: &[one(&[
            req("codec", "string", "Canonical codec name."),
            req("text", "string", "Decoded source text."),
            req("bytes", "integer", "Decoded byte length."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_CARRIER },
    Op { name: "columnar_project", summary: "Write a dataset as five in-memory Parquet tables plus a source manifest.",
        request: &[DATA],
        responses: &[one(&[
            req("files", "object", "Base64 Parquet bytes keyed by table name."),
            req("manifest", "object", "Per-table rows/bytes/SHA-512, total_bytes, source_manifest_b64, source_manifest_sha512."),
            req("lossless", "boolean", "No losses reported."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_LIMIT },
    Op { name: "columnar_read", summary: "Read five base64 Parquet tables back to N-Quads.",
        request: &[req("files", "object", "Base64 Parquet text keyed by table name (all five required).")],
        responses: &[one(&[
            req("nquads", "string", "Dataset as N-Quads."),
            req("quads", "integer", "Quad count."),
            req("blobs", "integer", "Blob count."),
            req("blob_bytes", "integer", "Total blob bytes."),
            req("lossless", "boolean", "No losses reported."),
        ])],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_LIMIT },
    Op { name: "describe", summary: "Symmetric concise bounded description of a subject.",
        request: &[DATA, req("subject", "string", "Subject IRI.")],
        responses: &[one(&[req("nquads", "string", "Description as N-Quads."), req("quads", "integer", "Quad count.")])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_LIMIT },
    Op { name: "dataset_statistics", summary: "Term, subject, predicate, object and graph statistics of a dataset.",
        request: &[DATA],
        responses: &[one(&[
            req("quads", "integer", "Quad count."),
            req("terms", "integer", "Term count."),
            req("serialized_statements", "integer", "Canonical statement lines."),
            req("distinct_subjects", "integer", "Distinct subjects."),
            req("distinct_predicates", "integer", "Distinct predicates."),
            req("distinct_objects", "integer", "Distinct objects."),
            req("named_graphs", "list<string>", "Named graphs."),
            req("default_graph_quads", "integer", "Quads in the default graph."),
            req("predicate_counts", "object", "Quad count per predicate."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_LIMIT },
    Op { name: "sssom_parse", summary: "Parse SSSOM TSV into a mapping set with validation diagnostics.",
        request: &[
            req("text", "string", "SSSOM TSV."),
            opt("rdf", "boolean", "Also return the mapping set as N-Quads."),
        ],
        responses: &[one(&[
            req("meta", "object", "Mapping set metadata."),
            req("mappings", "list<object>", "Mappings."),
            req("diagnostics", "list<object>", "Validation diagnostics: {severity, code, message, instance, check}."),
            opt("nquads", "string", "RDF projection; present when rdf is true."),
        ])],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_LIMIT },
    Op { name: "sssom_serialize", summary: "Serialize a mapping set to SSSOM TSV.",
        request: &[
            req("mappings", "list<object>", "Mappings: {subject_id, predicate_id, object_id, mapping_justification, ...}."),
            opt("meta", "object", "Mapping set metadata."),
        ],
        responses: &[one(&[req("text", "string", "SSSOM TSV.")])],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_LIMIT },
    Op { name: "imports_closure", summary: "Compute the owl:imports closure over caller-supplied documents (offline only).",
        request: &[
            DATA,
            opt("documents", "object", "Map of import IRI to data spec.").nullable(),
            opt("fetch", "boolean", "Must be absent or false; remote fetch is refused."),
        ],
        responses: &[one(&[
            req("resolved", "list<string>", "Imports resolved from documents, in visit order."),
            req("unresolved", "list<string>", "Imports with no supplied document."),
            req("edges", "list<list<string>>", "[from, to] import edges."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_LIMIT },
    Op { name: "iri", summary: "RFC 3986/3987 parse, normalize, resolve, CURIE expand/compact, host and BCP 47 langtag batch actions.",
        request: &[
            req("action", "string", "Action.").with_enum(&["parse", "normalize", "resolve", "expand", "compact", "host", "langtag"]),
            req("inputs", "list<string>", "Input strings."),
            opt("base", "string", "Base IRI; required for resolve."),
            opt("prefixes", "object", "Prefix to namespace map; required for expand and compact."),
        ],
        responses: &[one(&[
            req("action", "string", "Action performed."),
            req("count", "integer", "Result count."),
            req("results", "list<object>", "Per-item results; a malformed item is {ok:false, code, message}."),
        ])],
        refusal_kinds: KINDS_CAPABILITIES, refusal_codes: CODES_LIMIT },
    Op { name: "datalog_evidence", summary: "Semi-naive Datalog with per-row search-completeness evidence.",
        request: &[
            RULES_ARR, FACTS_ARR,
            opt("completeness", "string", "Declared negation-scope completeness.")
                .with_enum(&["complete", "undetermined", "not_evaluated"])
                .with_default(FieldDefault::Str("complete")),
            opt("closure_declared", "boolean", "Whether closure is declared.").with_default(FieldDefault::Bool(true)),
        ],
        responses: &[
            Variant { tag: Some("complete"), tag_field: Some("outcome"), fields: &[
                req("count", "integer", "Facts in the fixpoint."),
                req("facts", "list<list<string>>", "Sorted fixpoint facts."),
                req("evidence", "object", "{rows, complete, undetermined, not_evaluated, scope}."),
            ] },
            Variant { tag: Some("undetermined"), tag_field: Some("outcome"), fields: &[
                req("rule", "any", "Rule at which evaluation stayed undetermined."),
                req("site", "string", "Undetermined site."),
            ] },
        ],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_LIMIT },
    Op { name: "datalog_check", summary: "SLG-tabled backward resolution of a goal; every answer proof is re-checked.",
        request: &[
            RULES_ARR, FACTS_ARR,
            req("goal", "list<string>", "Goal triple [s, p, o]."),
        ],
        responses: &[one(&[
            req("status", "string", "complete or partial.").with_enum(&["complete", "partial"]),
            req("count", "integer", "Answer count."),
            req("answers", "list<object>", "Answers: {atom, bindings, derivation_id, checked}."),
        ])],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_LIMIT },
    Op { name: "datalog_strata", summary: "Predicate stratification of a Datalog rule program.",
        request: &[RULES_ARR],
        responses: &[one(&[
            req("strata", "object", "Predicate to stratum level."),
            req("max_stratum", "integer", "Highest stratum."),
        ])],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_LIMIT },
    Op { name: "n3_prove", summary: "Run bounded N3 reasoning and return the proof as N3 text in the pe: vocabulary.",
        request: &[
            req("text", "string", "Notation3 document."),
            opt("label", "string", "Source label.").with_default(FieldDefault::Str("source.n3")),
        ],
        responses: &[one(&[
            req("proof", "string", "Proof as N3."),
            req("label", "string", "Source label."),
            req("derived", "integer", "Derived fact count."),
            req("steps", "integer", "Proof step count."),
        ])],
        refusal_kinds: KINDS_N3_PROOF, refusal_codes: CODES_N3_PROVE },
    Op { name: "n3_check", summary: "Re-perform every step of an N3 proof against its source under the hardened CheckPolicy.",
        request: &[
            req("source", "string", "N3 source program."),
            req("proof", "string", "Proof document."),
            opt("label", "string", "Source label.").with_default(FieldDefault::Str("source.n3")),
        ],
        responses: &[one(&[
            req("valid", "boolean", "Always true on ok; an invalid proof is a refusal."),
            req("steps", "integer", "Steps."),
            req("verified", "integer", "Verified steps."),
            req("obligations", "list<object>", "{kind, conclusion}."),
            req("failures", "list<object>", "{condition, conclusion, detail}."),
            req("counts", "object", "Counts by kind."),
        ])],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_N3_CHECK },
    Op { name: "entail_report", summary: "Materialize an entailment regime and return the full ReasoningReport.",
        request: &[
            DATA,
            req("regime", "string", "Entailment regime.").with_enum(&["simple", "rdf", "rdfs", "owl-rl", "d", "owl-direct"]),
            opt("max_stored_facts", "integer", "Narrow the stored-fact cap."),
            opt("max_join_steps", "integer", "Narrow the join-step cap."),
        ],
        responses: &[one(&[
            req("regime", "string", "Regime name."),
            req("completeness", "string", "exact, exact-within-boundaries or sound-incomplete."),
            req("missing_rules", "list<string>", "Rules not applied."),
            req("rules_fired", "list<object>", "{rule, count}."),
            req("boundaries", "list<string>", "Boundary constructs."),
            req("extensions", "list<string>", "Extensions."),
            req("contract_hash", "string", "Contract hash."),
            req("withheld_surrogates", "any", "Withheld surrogate count."),
            req("budget", "object", "{join_steps, stored_facts, term_arena_bytes}."),
            req("termination", "any", "Termination cause; null when none."),
            req("inconsistency", "any", "Inconsistency rule; null when none."),
            req("added", "integer", "Quads added."),
            req("closure_quads", "integer", "Closure quad count."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_REASONER },
    Op { name: "reason_check", summary: "Description-Logic reasoner services, each with its DlCertificate.",
        request: &[
            DATA,
            req("service", "string", "Reasoner service.").with_enum(&["consistency", "satisfiability", "classify", "realize", "instances"]),
            opt("class", "string", "Class IRI; required for satisfiability and instances."),
        ],
        responses: &[one(&[
            req("service", "string", "Service run."),
            req("certificate", "object", "DlCertificate."),
            opt("verdict", "string", "true, false or unknown."),
            opt("subsumptions", "list<list<term>>", "classify only."),
            opt("equivalences", "list<list<term>>", "classify only."),
            opt("unsatisfiable", "list<term>", "classify only."),
            opt("types", "list<list<term>>", "realize only."),
            opt("instances", "list<term>", "instances only."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_REASONER },
    Op { name: "entail_explain", summary: "A re-checked ChaseProof for one conclusion triple.",
        request: &[
            DATA,
            req("regime", "string", "Entailment regime.").with_enum(&["simple", "rdf", "rdfs", "owl-rl", "d"]),
            req("subject", "string", "Subject IRI."),
            req("predicate", "string", "Predicate IRI."),
            req("object", "string", "Object IRI."),
            opt("graph", "string", "Graph IRI."),
            opt("max_stored_facts", "integer", "Narrow the stored-fact cap."),
            opt("max_join_steps", "integer", "Narrow the join-step cap."),
        ],
        responses: &[one(&[
            req("regime", "string", "Regime token."),
            req("conclusion", "object", "{subject, predicate, object}."),
            req("asserted", "boolean", "Asserted rather than inferred."),
            req("steps", "any", "Proof steps."),
            req("rules", "list<string>", "Rules used."),
            req("backward", "string", "Backward-resolution status."),
            req("digest", "string", "Proof digest (hex)."),
            req("checked", "boolean", "Always true."),
            req("derived", "object", "Fact re-derived by the checker."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_EXPLAIN },
    Op { name: "shapes_lint", summary: "Cold certify report for a SHACL shapes graph.",
        request: &[
            req("shapes", "string", "Shapes graph as Turtle."),
            opt("base", "string", "Base IRI."),
        ],
        responses: &[one(&[
            req("clean", "boolean", "No findings."),
            req("findings", "any", "Finding count."),
            req("load_error", "any", "Load error; null when none."),
            req("shacl_shacl", "list<object>", "SHACL-SHACL results."),
            req("diagnostics", "list<object>", "{rule, shape, message}."),
            req("unexecuted", "any", "Unexecuted count; null when none."),
            req("unanchored_imports", "integer", "Unanchored import count."),
            req("report", "string", "Rendered report."),
        ])],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_LIMIT },
    Op { name: "shapes_profile", summary: "Dated SHACL law identities and optional SPARQL query admission under a law.",
        request: &[
            opt("profile", "string", "SHACL profile id; defaults to the legacy profile."),
            opt("query", "string", "SPARQL query to test for admission."),
            opt("purpose", "string", "Query purpose; required with query.").with_enum(&[
                "select-constraint", "select-validator", "ask-validator", "construct-rule", "global-construct-rule",
                "function", "target-type", "select-target", "ask-target", "select-expression", "scalar-expression"]),
            opt("parameters", "list<string>", "Pre-bound parameter names.").nullable(),
        ],
        responses: &[one(&[
            req("profile", "object", "Selected profile identity."),
            req("profiles", "list<object>", "All known profiles."),
            req("admitted", "any", "true, false, or null when no query was given."),
            req("refusal", "any", "{reason, variable, message}, or null."),
        ])],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_LIMIT },
    Op { name: "shapes_rules", summary: "Run the SHACL-AF rule processor under explicit resource limits.",
        request: &[
            req("shapes", "string", "Shapes graph as Turtle."),
            DATA,
            opt("base", "string", "Base IRI."),
            opt("limits", "object", "Narrowing limits: max_term_generating_rounds, max_generated_terms, max_stored_facts, max_join_steps.").nullable(),
        ],
        responses: &[one(&[
            req("inferred", "integer", "Inferred triple count."),
            req("ntriples", "string", "Inferred triples as N-Triples."),
            req("contract_hash", "string", "Contract hash."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_LIMIT },
    Op { name: "shapes_compile", summary: "Ontology-aware SHACL to JSON Schema/OpenAPI compilation with coverage manifest.",
        request: &[
            req("shapes", "string", "Shapes graph as Turtle."),
            req("primary_prefix", "string", "Primary namespace prefix."),
            opt("prefixes", "object", "Prefix to namespace map."),
            opt("mode", "string", "Schema surface mode.").with_enum(&["shaped_only", "ontology_complete"])
                .with_default(FieldDefault::Str("shaped_only")),
            opt("ontology", "data_spec", "Ontology; required for ontology_complete."),
            opt("base", "string", "Base IRI."),
        ],
        responses: &[one(&[
            req("key", "string", "Compilation cache key."),
            req("mode", "string", "Mode used."),
            req("coverage", "any", "Coverage manifest."),
            req("class_expressions", "any", "Class-expression manifest; null when absent."),
            req("schema_json", "string", "JSON Schema text."),
            req("openapi_json", "string", "OpenAPI text."),
            req("losses", "any", "Loss ledger."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_SCHEMA },
    Op { name: "shapes_emit", summary: "Compile shapes then project to LinkML, TypeScript, GraphQL or Pydantic.",
        request: &[
            req("format", "string", "Emit format.").with_enum(&["linkml", "typescript", "graphql", "pydantic"]),
            req("name", "string", "Schema name."),
            req("docstring", "string", "Docstring."),
            opt("module_docstring", "string", "Module docstring; defaults to docstring."),
            opt("fallback_scalar", "string", "GraphQL fallback scalar.").with_default(FieldDefault::Str("JSON")),
            opt("linkml", "object", "LinkML config {schema_id, default_prefix, prefixes}; required for linkml."),
            req("shapes", "string", "Shapes graph as Turtle."),
            req("primary_prefix", "string", "Primary namespace prefix."),
            opt("prefixes", "object", "Prefix to namespace map."),
            opt("mode", "string", "Schema surface mode.").with_enum(&["shaped_only", "ontology_complete"])
                .with_default(FieldDefault::Str("shaped_only")),
            opt("ontology", "data_spec", "Ontology; required for ontology_complete."),
            opt("base", "string", "Base IRI."),
        ],
        responses: &[one(&[
            req("format", "string", "Format emitted."),
            req("key", "string", "Compilation cache key."),
            req("artifacts", "object", "Artifact path to text."),
            req("details", "object", "Format-specific details (model_paths, element_names)."),
            req("losses", "any", "Emit loss ledger."),
            req("compile_losses", "any", "Compile loss ledger."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_SCHEMA },
    Op { name: "shapes_import", summary: "Import JSON Schema or LinkML back to SHACL shapes.",
        request: &[
            req("format", "string", "Import format.").with_enum(&["json_schema", "linkml"]),
            req("schema", "string", "Schema text."),
            req("primary_prefix", "string", "Primary namespace prefix."),
            opt("prefixes", "object", "Prefix to namespace map."),
            opt("datatypes", "object", "Datatype IRI overrides: string, boolean, integer, number, date_time, date, time, uri."),
        ],
        responses: &[one(&[
            req("format", "string", "Format imported."),
            req("shape_count", "integer", "Imported node shapes."),
            req("shapes", "list<object>", "{id, property_shapes, constraints}."),
            req("losses", "any", "Loss ledger."),
        ])],
        refusal_kinds: KINDS_ENGINE, refusal_codes: CODES_SCHEMA },
    Op { name: "sparql_update", summary: "Atomic SPARQL 1.1 Update over the in-memory dataset; LOAD and SERVICE are refused.",
        request: &[
            DATA,
            req("update", "string", "SPARQL Update text."),
            opt("base", "string", "Base IRI."),
        ],
        responses: &[one(&[
            req("operations", "integer", "Operation count."),
            req("quads_before", "integer", "Quads before."),
            req("quads", "integer", "Quads after."),
            req("nquads", "string", "Resulting dataset as N-Quads."),
        ])],
        refusal_kinds: KINDS_ROUTED, refusal_codes: CODES_SPARQL_UPDATE },
];

/// `details.code` refusal codes, in registry order.
pub const REFUSAL_CODES: &[RefusalCodeRow] = &[
    RefusalCodeRow {
        code: "Refused",
        kind: None,
        fields: &[req(
            "kind",
            "string",
            "Refusal kind of the underlying engine refusal.",
        )],
    },
    RefusalCodeRow {
        code: "ResourceLimit",
        kind: Some("ResourceLimit"),
        fields: &[
            req("limit", "string", "Name of the exceeded limit."),
            opt(
                "observed",
                "integer",
                "Observed size; absent for iteration limits.",
            ),
            req("max", "integer", "Configured maximum."),
        ],
    },
    RefusalCodeRow {
        code: "PlanRefused",
        kind: Some("EngineRejected"),
        fields: &[
            req("index", "integer", "Index of the refused plan action."),
            req("action", "string", "Name of the refused action."),
            req("unmet", "list<string>", "Unmet precondition atoms."),
            req(
                "violated_absent",
                "list<string>",
                "Atoms that were required absent but present.",
            ),
        ],
    },
    RefusalCodeRow {
        code: "ReceiptRequired",
        kind: Some("EngineRejected"),
        fields: &[req("step", "string", "Step name with no recorded receipt.")],
    },
    RefusalCodeRow {
        code: "ReceiptRefused",
        kind: Some("EngineRejected"),
        fields: &[
            req("step", "string", "Step name whose receipt was refused."),
            req("reason", "string", "Refusal reason.").with_enum(RECEIPT_REASONS),
        ],
    },
    RefusalCodeRow {
        code: "LeaseRefused",
        kind: Some("EngineRejected"),
        fields: &[
            req("reason", "string", "Refusal reason.").with_enum(LEASE_REASONS),
            req("lease_id", "string", "Id of the refused lease."),
            req("step", "string", "Step that was refused."),
        ],
    },
    RefusalCodeRow {
        code: "NotAdmitted",
        kind: Some("EngineRejected"),
        fields: &[req(
            "violations",
            "list<object>",
            "SHACL violations: {focus, path, component, message, severity}.",
        )],
    },
    RefusalCodeRow {
        code: "DuckDb",
        kind: Some("DuckDb"),
        fields: &[req(
            "message",
            "string",
            "Diagnostic text from the DuckDB substrate (ABI op `duckdb`; dispatches inside the graphlaw-wasm unit on every target (in-module, not host-only) but stays off the hashed 39-op table for digest stability).",
        )],
    },
    RefusalCodeRow {
        code: "UnverifiedLeaseRefused",
        kind: Some("Unsupported"),
        fields: &[],
    },
    RefusalCodeRow {
        code: "PolicyRefused",
        kind: Some("EngineRejected"),
        fields: &[
            req("policy_kind", "string", "Policy refusal kind.").with_enum(POLICY_REFUSAL_KINDS),
            req("state", "string", "State at which the policy was refused."),
            req(
                "action",
                "string",
                "Action at which the policy was refused.",
            ),
        ],
    },
    RefusalCodeRow {
        code: "CarrierRefused",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "CarrierUnsupportedCodec",
        kind: Some("Unsupported"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "N3-PROOF-INVALID",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "ENTAIL-INCONSISTENT",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "REASONER-UNSATISFIABLE",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "REASONER-UNDECIDED",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "EXPLAIN-NOT-DERIVED",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "EXPLAIN-EXISTENTIAL",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "EXPLAIN-BACKWARD-DISAGREEMENT",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "EXPLAIN-UNCHECKED",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "SparqlUpdateLoadRefused",
        kind: Some("Unsupported"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "SparqlUpdateServiceRefused",
        kind: Some("Unsupported"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "SHAPES-SCHEMA-COMPILE-REFUSED",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "SHAPES-SCHEMA-NAMESPACE-REFUSED",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "SHAPES-SCHEMA-SHAPES-REFUSED",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "SHAPES-SCHEMA-EMIT-REFUSED",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "SHAPES-SCHEMA-IMPORT-REFUSED",
        kind: Some("EngineRejected"),
        fields: &[opt("detail", "string", "Diagnostic detail.")],
    },
    RefusalCodeRow {
        code: "Fuse",
        kind: Some("Fuse"),
        fields: &[opt(
            "message",
            "string",
            "Fuse report: the N3 reasoner halted at its bounded closure.",
        )],
    },
];

/// Steps accepted by the `law` op, in registry order.
pub const LAW_STEPS: &[LawStepRow] = &[
    LawStepRow {
        name: "shacl",
        ceiling: Some("observe"),
        fields: &[req(
            "shapes",
            "string",
            "SHACL shapes graph as Turtle text.",
        )],
    },
    LawStepRow {
        name: "n3",
        ceiling: Some("construct"),
        fields: &[req("rules", "string", "Notation3 rules text.")],
    },
    LawStepRow {
        name: "rdfs",
        ceiling: Some("construct"),
        fields: &[],
    },
    LawStepRow {
        name: "owl-rl",
        ceiling: Some("construct"),
        fields: &[],
    },
    LawStepRow {
        name: "sql",
        ceiling: Some("observe"),
        fields: &[],
    },
    LawStepRow {
        name: "hooks",
        ceiling: Some("construct"),
        fields: &[req("pack", "data_spec", "Hook pack as a data spec.")],
    },
    LawStepRow {
        name: "plan",
        ceiling: Some("select"),
        fields: &[req(
            "plan",
            "object",
            "Plan {actions: [{name, pre, pre_not?, add, del}], goal, goal_not?} with N-Triples strings.",
        )],
    },
    LawStepRow {
        name: "record-receipts",
        ceiling: None,
        fields: &[],
    },
    LawStepRow {
        name: "require-receipt",
        ceiling: Some("observe"),
        fields: &[req(
            "step_name",
            "string",
            "Step whose receipt must already be recorded.",
        )],
    },
    LawStepRow {
        name: "require-signed-receipt",
        ceiling: Some("observe"),
        fields: &[
            req(
                "step_name",
                "string",
                "Step whose receipt must carry a valid attestation.",
            ),
            req(
                "trusted_keys",
                "list<string>",
                "Hex Ed25519 public keys trusted to attest the receipt.",
            ),
        ],
    },
];

/// Dispatch ops kept off the hashed `OPS` list so `registry_sha512` stays
/// stable until an explicit digest bump. `"duckdb"` is module-owned: it links
/// into the wasm unit and executes inside the module, but it stays unadvertised
/// from `op_names()` / `capabilities.ops` (digest stability). Absence from
/// `op_names()` / `capabilities` is not a capability refusal and is not
/// REFUSAL-04.
/// `tests/registry_dispatch.rs` composes the full native dispatch contract as
/// `op_names() + NATIVE_ONLY_OPS` and asserts it equals the parsed `fn dispatch`
/// arms.
pub const NATIVE_ONLY_OPS: &[&str] = &["duckdb"];

/// An op dispatched by `abi::dispatch` but deliberately absent from [`OPS`]
/// (and therefore from `surface_sha512`).
#[derive(Debug, Clone, Copy)]
pub struct HiddenOp {
    /// Wire op name.
    pub name: &'static str,
    /// ABI op number.
    pub abi_op_number: u32,
    /// Why the op is not advertised.
    pub reason: &'static str,
}

/// Explicit hidden-op register; mirrors `gl:op-duckdb` in the governance ontology.
pub const HIDDEN_OPS: &[HiddenOp] = &[HiddenOp {
    name: "duckdb",
    abi_op_number: 15,
    reason: "unadvertised from capabilities.ops by digest-stability choice; not host-only and not REFUSAL-04",
}];

/// ABI op names in registry order.
pub fn op_names() -> Vec<&'static str> {
    OPS.iter().map(|o| o.name).collect()
}

/// RDF dialect wire names in registry order.
pub fn rdf_dialect_names() -> Vec<&'static str> {
    RDF_DIALECTS.iter().map(|d| d.name).collect()
}

/// Non-RDF dialect wire names in registry order.
pub fn other_dialect_names() -> Vec<&'static str> {
    OTHER_DIALECTS.iter().map(|d| d.name).collect()
}
