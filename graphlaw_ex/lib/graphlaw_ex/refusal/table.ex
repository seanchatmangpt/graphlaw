# SPDX-License-Identifier: MIT
# projection target: ontologies/graphlaw-governance.ttl; hand-written until projected
defmodule GraphlawEx.Refusal.Table do
  @moduledoc """
  Pure data for the closed refusal table: codes, classes, broken terms, docs,
  the engine wire-code map, client codes, constructor codes and payload lift
  keys. No policy lives here; `GraphlawEx.Refusal` owns the logic.

  `:ceiling_unmet` is a client-only entry: it has class, broken term and doc
  here, but is not in `codes/0` (the host table stays closed).

      iex> GraphlawEx.Refusal.Table.class(:saturated)
      :blocked_resource

      iex> GraphlawEx.Refusal.Table.class(:ceiling_unmet)
      :refused_structure

      iex> GraphlawEx.Refusal.Table.class(:nope)
      nil
  """

  @codes [
    :saturated,
    :call_timeout,
    :call_trapped,
    :call_exited,
    :fuel_exhausted,
    :wasm_digest_mismatch,
    :wasm_import_surface_mismatch,
    :malformed_response,
    :invalid_json,
    :invalid_encoding,
    :resource_limit,
    :engine_unclassified,
    :invalid_capability_request,
    :unknown_capability,
    :capability_response_undecodable,
    :policy_refused,
    :not_admitted,
    :plan_refused,
    :receipt_required,
    :engine_refused,
    :lease_revoked,
    :receipt_refused,
    :lease_refused,
    :unverified_lease_refused,
    :fuse,
    :shacl_js_refused,
    :duckdb_failure,
    :batch_member_failed,
    :carrier_refused,
    :carrier_unsupported_codec,
    :n3_proof_invalid,
    :entail_inconsistent,
    :reasoner_unsatisfiable,
    :reasoner_undecided,
    :explain_not_derived,
    :explain_existential,
    :explain_backward_disagreement,
    :explain_unchecked,
    :sparql_update_load_refused,
    :sparql_update_service_refused,
    :shapes_schema_compile_refused,
    :shapes_schema_namespace_refused,
    :shapes_schema_shapes_refused,
    :shapes_schema_emit_refused,
    :shapes_schema_import_refused
  ]

  @classes [:blocked_resource, :refused_structure, :refused_identity, :unsupported]

  @broken_terms [:mu_on_O, :R_missing_consequence, :R_missing_identity, :R_missing_standing]

  # code => {class, broken_term, doc}
  @entries %{
    saturated:
      {:blocked_resource, :R_missing_consequence,
       "The host queue is full (max_queue), so the request was shed instead of waiting."},
    call_timeout:
      {:blocked_resource, :R_missing_consequence,
       "The call did not finish within the configured timeout_ms."},
    call_trapped:
      {:blocked_resource, :R_missing_consequence,
       "The WASM call trapped while executing; the instance is recycled."},
    call_exited:
      {:blocked_resource, :R_missing_consequence,
       "The WASM program exited during the call; the instance is recycled."},
    fuel_exhausted:
      {:blocked_resource, :R_missing_consequence,
       "The call used up its fuel budget before the engine returned."},
    wasm_digest_mismatch:
      {:refused_identity, :R_missing_identity,
       "The sha512 of the WASM bytes differs from the pinned digest, so the module is not the admitted GraphLaw release."},
    wasm_import_surface_mismatch:
      {:refused_identity, :R_missing_identity,
       "The module imports outside the manifest's closed WASI allowlist, so it is not the pinned GraphLaw shape."},
    malformed_response:
      {:refused_structure, :mu_on_O,
       "The engine response was valid JSON but lacked the expected envelope fields."},
    invalid_json:
      {:refused_structure, :mu_on_O,
       "A request could not be encoded as JSON, or an engine response was not valid JSON."},
    invalid_encoding:
      {:refused_structure, :mu_on_O,
       "The request contained text that is not valid UTF-8 and was refused before reaching the engine."},
    resource_limit:
      {:blocked_resource, :R_missing_consequence,
       "A request or response exceeded a size cap, or the engine hit a resource limit, before it could decide."},
    engine_unclassified:
      {:unsupported, :R_missing_standing,
       "The engine returned a refusal variant this library does not know; it is carried verbatim and classified unsupported rather than guessed."},
    invalid_capability_request:
      {:refused_structure, :mu_on_O,
       "A typed capability request failed validation before the engine was called."},
    unknown_capability:
      {:refused_structure, :mu_on_O,
       "The named capability is not in the GraphLaw capability registry."},
    capability_response_undecodable:
      {:refused_structure, :mu_on_O,
       "The engine returned a capability response that is not a JSON object, so it cannot be decoded into a typed result."},
    policy_refused:
      {:refused_structure, :mu_on_O, "The engine refused the FOND policy as not strong-cyclic."},
    not_admitted: {:refused_structure, :mu_on_O, "The engine did not admit the law chain."},
    plan_refused: {:refused_structure, :mu_on_O, "The engine refused the plan step."},
    receipt_required:
      {:refused_identity, :R_missing_identity,
       "The engine required a receipt the caller did not supply."},
    engine_refused:
      {:unsupported, :R_missing_standing,
       "The engine refused without a more specific known code."},
    lease_revoked:
      {:refused_identity, :R_missing_standing,
       "An Art.14 operator revocation epoch covers this engine; the call was shed before any engine mutation."},
    receipt_refused:
      {:refused_identity, :R_missing_identity,
       "The engine refused to mint or accept a receipt; the admission has no identity anchor."},
    lease_refused:
      {:refused_identity, :R_missing_standing,
       "The engine refused the lease; the caller holds no standing for the operation."},
    unverified_lease_refused:
      {:refused_structure, :mu_on_O,
       "The lease could not be verified against the admitted structure, so the operation was refused."},
    fuse:
      {:refused_structure, :mu_on_O,
       "The engine's fuse tripped on a malformed or unadmitted structure before any evaluation."},
    shacl_js_refused:
      {:refused_structure, :mu_on_O,
       "The shapes graph carries SHACL-JS (sh:js), which the engine refuses typed and never evaluates."},
    duckdb_failure:
      {:blocked_resource, :R_missing_consequence,
       "The engine's DuckDB statement failed to execute, so no consequence was produced."},
    batch_member_failed:
      {:blocked_resource, :R_missing_consequence,
       "One batch member failed; the batch's partial receipt and observed/max counts are carried in details."},
    carrier_refused:
      {:refused_structure, :mu_on_O,
       "The engine refused the carrier projection or decoding request."},
    carrier_unsupported_codec:
      {:refused_structure, :mu_on_O, "The requested carrier codec is unsupported by the engine."},
    n3_proof_invalid:
      {:refused_structure, :mu_on_O, "The Notation3 proof failed independent proof checking."},
    entail_inconsistent:
      {:refused_structure, :mu_on_O,
       "The dataset is inconsistent under the requested entailment regime."},
    reasoner_unsatisfiable:
      {:refused_structure, :mu_on_O, "A class expression is unsatisfiable under the DL reasoner."},
    reasoner_undecided:
      {:refused_structure, :mu_on_O,
       "The DL reasoner could not decide the requested service within its bounded envelope."},
    explain_not_derived:
      {:refused_structure, :mu_on_O,
       "The target triple was not derived under the entailment closure."},
    explain_existential:
      {:refused_structure, :mu_on_O,
       "The derivation relies on an existential step outside the direct explanation fragment."},
    explain_backward_disagreement:
      {:refused_structure, :mu_on_O, "Forward derivation and backward explanation disagreed."},
    explain_unchecked:
      {:refused_structure, :mu_on_O, "The generated explanation could not be re-checked."},
    sparql_update_load_refused:
      {:refused_structure, :mu_on_O, "SPARQL Update LOAD is refused in offline WASM execution."},
    sparql_update_service_refused:
      {:refused_structure, :mu_on_O,
       "SPARQL Update SERVICE is refused in offline WASM execution."},
    shapes_schema_compile_refused:
      {:refused_structure, :mu_on_O, "Compiling the SHACL shapes schema was refused."},
    shapes_schema_namespace_refused:
      {:refused_structure, :mu_on_O,
       "The SHACL shapes schema prefix or namespace is invalid or refused."},
    shapes_schema_shapes_refused:
      {:refused_structure, :mu_on_O, "The SHACL shapes input graph failed schema compilation."},
    shapes_schema_emit_refused:
      {:refused_structure, :mu_on_O,
       "Emitting the target schema artifact from compiled SHACL shapes was refused."},
    shapes_schema_import_refused:
      {:refused_structure, :mu_on_O,
       "Importing an external schema into SHACL shapes was refused."},
    # client-only (GL28-7 authority pre-gate); not in @codes
    ceiling_unmet:
      {:refused_structure, :R_missing_standing,
       "The authority pre-gate refused the call before engine dispatch: the presented lease claims a ceiling below the op's floor."}
  }

  @engine_codes %{
    "ResourceLimit" => :resource_limit,
    "PolicyRefused" => :policy_refused,
    "NotAdmitted" => :not_admitted,
    "PlanRefused" => :plan_refused,
    "ReceiptRequired" => :receipt_required,
    "ReceiptRefused" => :receipt_refused,
    "LeaseRefused" => :lease_refused,
    "UnverifiedLeaseRefused" => :unverified_lease_refused,
    "Refused" => :engine_refused,
    "Fuse" => :fuse,
    "SHACL-JS-REFUSED" => :shacl_js_refused,
    "DuckDb" => :duckdb_failure,
    "BatchMemberFailed" => :batch_member_failed,
    "CarrierRefused" => :carrier_refused,
    "CarrierUnsupportedCodec" => :carrier_unsupported_codec,
    "N3-PROOF-INVALID" => :n3_proof_invalid,
    "ENTAIL-INCONSISTENT" => :entail_inconsistent,
    "REASONER-UNSATISFIABLE" => :reasoner_unsatisfiable,
    "REASONER-UNDECIDED" => :reasoner_undecided,
    "EXPLAIN-NOT-DERIVED" => :explain_not_derived,
    "EXPLAIN-EXISTENTIAL" => :explain_existential,
    "EXPLAIN-BACKWARD-DISAGREEMENT" => :explain_backward_disagreement,
    "EXPLAIN-UNCHECKED" => :explain_unchecked,
    "SparqlUpdateLoadRefused" => :sparql_update_load_refused,
    "SparqlUpdateServiceRefused" => :sparql_update_service_refused,
    "SHAPES-SCHEMA-COMPILE-REFUSED" => :shapes_schema_compile_refused,
    "SHAPES-SCHEMA-NAMESPACE-REFUSED" => :shapes_schema_namespace_refused,
    "SHAPES-SCHEMA-SHAPES-REFUSED" => :shapes_schema_shapes_refused,
    "SHAPES-SCHEMA-EMIT-REFUSED" => :shapes_schema_emit_refused,
    "SHAPES-SCHEMA-IMPORT-REFUSED" => :shapes_schema_import_refused
  }

  # Rust `RefusalKind` variant names (the `error.kind` wire string is the Debug
  # name, src/abi.rs) => Elixir atom. Total over all 10 arms.
  @kinds %{
    "NotSemanticContent" => :not_semantic_content,
    "Ambiguous" => :ambiguous,
    "EngineRejected" => :engine_rejected,
    "Unsupported" => :unsupported,
    "ResourceLimit" => :resource_limit,
    "TierMismatch" => :tier_mismatch,
    "DuckDb" => :duckdb,
    "BareSql" => :bare_sql,
    "Fuse" => :fuse,
    "ShaclJs" => :shacl_js
  }

  @capability_client_codes [
    :invalid_capability_request,
    :unknown_capability,
    :capability_response_undecodable
  ]

  @constructor_codes [
    :lease_revoked,
    :saturated,
    :call_timeout,
    :call_trapped,
    :call_exited,
    :fuel_exhausted,
    :wasm_digest_mismatch,
    :wasm_import_surface_mismatch,
    :malformed_response,
    :invalid_json,
    :invalid_encoding,
    :resource_limit,
    :engine_unclassified
  ]

  # Engine payload keys lifted into `details` per code (kernel json! keys).
  @lift_keys %{
    receipt_refused: ["step", "reason"],
    lease_refused: ["reason", "lease_id", "step"],
    unverified_lease_refused: ["reason", "lease_id", "step"],
    batch_member_failed: ["member", "message", "partial_receipt", "limit", "observed", "max"]
  }

  @doc "Every closed host-table refusal code, in table order."
  @spec codes() :: [atom()]
  def codes, do: @codes

  @doc "Every refusal class."
  @spec classes() :: [atom()]
  def classes, do: @classes

  @doc "Every failure-taxonomy term."
  @spec broken_terms() :: [atom()]
  def broken_terms, do: @broken_terms

  @doc "Engine wire code string to refusal code."
  @spec engine_codes() :: %{String.t() => atom()}
  def engine_codes, do: @engine_codes

  @doc "Rust `RefusalKind` wire name (`error.kind`) to Elixir atom, all 10 arms."
  @spec kinds() :: %{String.t() => atom()}
  def kinds, do: @kinds

  @doc "Capability-layer client codes (subset of `codes/0`)."
  @spec capability_client_codes() :: [atom()]
  def capability_client_codes, do: @capability_client_codes

  @doc "Codes that have a public per-code constructor."
  @spec constructor_codes() :: [atom()]
  def constructor_codes, do: @constructor_codes

  @doc "Payload keys lifted into `details` for a code (`[]` when none)."
  @spec lift_keys(atom()) :: [String.t()]
  def lift_keys(code), do: Map.get(@lift_keys, code, [])

  @doc "Class of a code (closed codes and client-only entries), or `nil`."
  @spec class(term()) :: atom() | nil
  def class(code), do: pick(code, 0)

  @doc "Broken term of a code, or `nil`."
  @spec broken_term(term()) :: atom() | nil
  def broken_term(code), do: pick(code, 1)

  @doc "One-line doc of a code, or `nil`."
  @spec doc(term()) :: String.t() | nil
  def doc(code), do: pick(code, 2)

  defp pick(code, idx) do
    case Map.fetch(@entries, code) do
      {:ok, entry} -> elem(entry, idx)
      :error -> nil
    end
  end
end
