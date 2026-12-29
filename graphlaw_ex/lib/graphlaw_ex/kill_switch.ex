# SPDX-FileCopyrightText: 2026 Sean Chatman <https://github.com/seanchatmangpt/graphlaw/graphs/contributors>
#
# SPDX-License-Identifier: MIT
defmodule GraphlawEx.KillSwitch do
  @moduledoc """
  Art.14 operator kill-switch (GL28-6): a signed HMAC-SHA-512 revocation, verified
  once at publication (`install/2`), enforced per call by a single
  `:persistent_term` integer compare inside `GraphlawEx.Host.handle_call/3` —
  a pre-envelope check that runs after server-side shedding (`saturated/1`)
  and before `run_request/5`, so a revoked call costs no fuel, no `gl_alloc`,
  no write, no `gl_call` and no recycle.

  The revocation document mirrors `Authority`'s signed-lease container with
  inverted polarity:

      %{
        "revocation" => %{
          "epoch" => 7,
          "scope" => "all",        # or a "sha512:<128 hex>" wasm digest
          "issued_unix" => 1_769_000_000,
          "reason" => "art14-order-2026-10-28"
        },
        "attestation" => %{
          "key_id" => "ops-2026",
          "alg" => "hmac-sha512",
          "signature" => "<hex HMAC-SHA-512 over canonical_json(revocation)>"
        }
      }

  Epochs are monotone: `install/2` refuses epoch <= current with a typed
  refusal carrying `reason: :stale_epoch`, so a replayed old revocation cannot
  roll the state back to a permissive epoch.

  Trusted operator keys come only from the `install/2` second argument
  (runtime config) — a caller-supplied document can never introduce its own
  trust anchor.

  ## As an authority input

  The kill-switch is the operator-level, revoking half of the authority model.
  `GraphlawEx.Authority.authorize/2` decides whether a caller *presented* enough
  (a signed lease's ceiling and scope); `check/1` decides whether the operator has
  *withdrawn* authority for an engine (`"all"` or one `wasm_sha512`). A call is
  authorized only when both pass; revocation always wins. `check/1` is pure with
  respect to its arguments (it reads one `:persistent_term`), and its refusal maps
  through `GraphlawEx.Error.wrap/1` like any other, so downstream policy layers can
  treat a revoked engine as a forbidden-class denial via `evidence["refusal_code"]
  == "lease_revoked"`.
  """

  require Logger

  alias GraphlawEx.Refusal

  @pt_key {__MODULE__, :epoch}
  @zero_sha512_hex String.duplicate("0", 128)
  @allowed_algs ~w(hmac-sha512 sha512-hmac sha512)

  @typedoc "Operator trust anchors: `key_id` -> 32-byte or 64-byte HMAC-SHA-512 key (raw binary or hex string)."
  @type trusted_keys :: %{optional(String.t()) => binary() | String.t()}

  @doc """
  Verifies a revocation document against `trusted_keys` and, on success,
  installs its epoch under `{GraphlawEx.KillSwitch, :epoch}`.

  Returns `{:ok, %{epoch, scope}}` (the reason and key id are never handed
  back to callers) or `{:error, %GraphlawEx.Refusal{code: :lease_revoked}}` — a
  malformed, untrusted, badly-signed or stale document is refused at
  publication and the epoch term is left untouched. `scope` must be `"all"` or a
  lowercase non-zero `sha512:` 128-hex digest (ABI v2). Installs are serialized,
  so the epoch never regresses under concurrent publication.
  """
  @spec install(map(), trusted_keys()) :: {:ok, map()} | {:error, Refusal.t()}
  def install(doc, trusted_keys) when is_map(doc) and is_map(trusted_keys) do
    doc |> safe_install(trusted_keys) |> emit_install(doc)
  end

  def install(_doc, _trusted_keys) do
    {:error,
     Refusal.new(:lease_revoked, "install requires a document map and a trusted-keys map", %{
       reason: :malformed
     })}
  end

  defp safe_install(doc, trusted_keys) do
    do_install(doc, trusted_keys)
  rescue
    # Unencodable revocation values (tuples, pids, ...) must refuse, not crash.
    _ in [FunctionClauseError, ArgumentError, Protocol.UndefinedError, Jason.EncodeError] ->
      {:error,
       Refusal.new(:lease_revoked, "revocation document is not canonicalizable", %{
         reason: :malformed
       })}
  end

  # Telemetry: [:graphlaw_ex, :kill_switch, :installed | :refused]. Telemetry
  # must never break an install, so emission failures are swallowed.
  defp emit_install({:ok, %{epoch: epoch, scope: scope}} = result, _doc) do
    safe_emit(:installed, %{epoch: epoch, scope: scope})
    result
  end

  defp emit_install({:error, %Refusal{details: details}} = result, doc) do
    safe_emit(:refused, %{
      reason: Map.get(details || %{}, :reason),
      epoch: get_in_epoch(doc)
    })

    result
  end

  defp get_in_epoch(%{"revocation" => %{"epoch" => e}}) when is_integer(e), do: e
  defp get_in_epoch(_), do: nil

  defp safe_emit(kind, metadata) do
    GraphlawEx.Telemetry.emit([:graphlaw_ex, :kill_switch, kind], %{count: 1}, metadata)
  rescue
    e ->
      Logger.warning("kill_switch telemetry emit failed (kind=#{kind}): #{inspect(e.__struct__)}")
      {:error, {:telemetry_failed, e.__struct__}}
  catch
    catch_kind, _reason ->
      Logger.warning("kill_switch telemetry emit caught (kind=#{kind}): #{inspect(catch_kind)}")
      {:error, {:telemetry_caught, catch_kind}}
  end

  @doc """
  TEST-ONLY. Clears the installed revocation (epoch back to `0`). Refused with a
  typed refusal unless `Application.get_env(:graphlaw_ex, :kill_switch_test_mode)`
  is `true` (set in `config/test.exs`). A tripped switch stays tripped across
  worker recycles because the state lives in `:persistent_term`.
  """
  @spec reset() :: :ok | {:error, Refusal.t()}
  def reset, do: erase()

  defp do_install(doc, trusted_keys) do
    with {:ok, rev} <- revocation_of(doc),
         {:ok, att} <- attestation_of(doc),
         :ok <- alg_of(att),
         {:ok, pk} <- key_of(att, trusted_keys),
         :ok <- signature_of(att, rev, pk) do
      scope = normalize_scope(rev["scope"])
      epoch = rev["epoch"]

      # Compare-and-put under a lock restricted to `[node()]`: the epoch check
      # and the put are one critical section, so a concurrent lower epoch can
      # never overwrite. The scope is deliberately NODE-LOCAL (the epoch lives
      # in this node's :persistent_term); cluster-wide propagation is the job of
      # the `:kill_switch_propagate` hook in `KillSwitch.Server`, and
      # `KillSwitch.Server` is the sole durable writer.
      :global.trans({{__MODULE__, :install}, self()}, fn -> compare_and_put(epoch, scope) end, [
        node()
      ])
      |> case do
        :aborted ->
          {:error,
           Refusal.new(:lease_revoked, "install could not be serialized", %{reason: :lock_failed})}

        result ->
          result
      end
    end
  end

  defp compare_and_put(epoch, scope) do
    with :ok <- monotone_epoch(%{"epoch" => epoch}) do
      :persistent_term.put(@pt_key, %{
        epoch: epoch,
        scope: scope,
        installed_at: System.system_time(:second)
      })

      {:ok, %{epoch: epoch, scope: scope}}
    end
  end

  defp normalize_scope("all"), do: "all"
  defp normalize_scope("sha512:" <> _ = scope), do: scope
  defp normalize_scope(scope), do: String.downcase(scope)

  defp valid_scope?("all"), do: true

  defp valid_scope?("sha512:" <> hex) when byte_size(hex) == 128,
    do: hex != @zero_sha512_hex and Regex.match?(~r/\A[0-9a-f]{128}\z/, hex)

  defp valid_scope?(_), do: false

  defp sha512_prefix?(<<p1, p2, p3, p4, p5, p6, ?:, _::binary>>)
       when p1 in [?s, ?S] and p2 in [?h, ?H] and p3 in [?a, ?A] and
              p4 == ?5 and p5 == ?1 and p6 == ?2,
       do: true

  defp sha512_prefix?(_), do: false

  @doc """
  The per-call gate. Accepts an ABI v2 digest (`"sha512:" <> 128` lowercase
  non-zero hex) or a map / keyword list carrying `:wasm_sha512`. Returns `:ok`
  when no revocation is installed and the digest is valid and not covered by
  the installed scope; otherwise
  `{:error, %GraphlawEx.Refusal{code: :lease_revoked, class: :refused_identity,
  broken_term: :R_missing_standing}}` with details carrying `:epoch`, `:scope`,
  and `:wasm_sha512`. Malformed, uppercase, or all-zero `sha512:` digests are
  refused fail-closed without downcasing. An exception while checking is treated
  as tripped (fail closed).
  """
  @spec check(String.t() | map() | keyword() | nil) :: :ok | {:error, Refusal.t()}
  def check(%{wasm_sha512: wasm_sha512}), do: check(wasm_sha512)

  def check(opts) when is_list(opts) do
    if Keyword.has_key?(opts, :wasm_sha512) do
      check(Keyword.get(opts, :wasm_sha512))
    else
      check(nil)
    end
  end

  def check(digest) when is_binary(digest) do
    if sha512_prefix?(digest) do
      check_sha512(digest)
    else
      check_unscoped(digest)
    end
  rescue
    _ -> {:error, revoked_refusal(%{epoch: nil, scope: nil}, digest)}
  catch
    _kind, _reason -> {:error, revoked_refusal(%{epoch: nil, scope: nil}, digest)}
  end

  def check(other) do
    check_unscoped(other)
  rescue
    _ -> {:error, revoked_refusal(%{epoch: nil, scope: nil}, other)}
  catch
    _kind, _reason -> {:error, revoked_refusal(%{epoch: nil, scope: nil}, other)}
  end

  defp check_sha512(digest) do
    case :persistent_term.get(@pt_key, nil) do
      nil ->
        if valid_scope?(digest) do
          :ok
        else
          {:error, revoked_refusal(%{epoch: nil, scope: nil}, digest)}
        end

      %{scope: "all"} = installed ->
        {:error, revoked_refusal(installed, digest)}

      %{scope: scope} = installed ->
        if valid_scope?(digest) and scope != digest do
          :ok
        else
          {:error, revoked_refusal(installed, digest)}
        end
    end
  end

  defp check_unscoped(digest) do
    case :persistent_term.get(@pt_key, nil) do
      nil ->
        :ok

      %{scope: "all"} = installed ->
        {:error, revoked_refusal(installed, digest)}

      _scope_mismatch ->
        :ok
    end
  end

  @doc "The installed epoch, or `0` when nothing is installed."
  @spec current_epoch() :: non_neg_integer()
  def current_epoch do
    case :persistent_term.get(@pt_key, nil) do
      nil -> 0
      %{epoch: epoch} -> epoch
    end
  end

  @doc "Canonical JSON (recursively sorted keys, JSON string escaping) the signature covers."
  @spec canonical_json(term()) :: String.t()
  def canonical_json(value), do: value |> canonical_iodata() |> IO.iodata_to_binary()

  @doc """
  TEST-ONLY court seam: erases the installed epoch (back to `0`). Refused unless
  `Application.get_env(:graphlaw_ex, :kill_switch_test_mode)` is `true`. An
  operator re-admits by installing a *higher* epoch whose scope misses the
  engine — production never calls this.
  """
  @spec erase() :: :ok | {:error, Refusal.t()}
  def erase do
    if Application.get_env(:graphlaw_ex, :kill_switch_test_mode, false) == true do
      :persistent_term.erase(@pt_key)
      :ok
    else
      {:error,
       Refusal.new(:lease_revoked, "kill-switch erase/reset is test-only", %{
         reason: :test_only
       })}
    end
  end

  # ------------------------------------------------------------------
  # Install pipeline
  # ------------------------------------------------------------------

  defp revocation_of(doc) do
    case doc do
      %{"revocation" => %{"epoch" => epoch, "scope" => scope} = rev}
      when is_integer(epoch) and epoch > 0 and is_binary(scope) and scope != "" ->
        if valid_scope?(scope) do
          {:ok, rev}
        else
          {:error,
           Refusal.new(
             :lease_revoked,
             "revocation scope must be \"all\" or a lowercase non-zero sha512: 128-hex digest",
             %{reason: :bad_scope}
           )}
        end

      _ ->
        {:error,
         Refusal.new(
           :lease_revoked,
           "revocation document lacks {revocation: {epoch > 0, scope}}",
           %{
             reason: :malformed
           }
         )}
    end
  end

  defp attestation_of(%{"attestation" => %{"key_id" => key_id, "alg" => alg, "signature" => sig}})
       when is_binary(key_id) and is_binary(sig) do
    {:ok, %{key_id: key_id, alg: alg, signature: sig}}
  end

  defp attestation_of(_) do
    {:error,
     Refusal.new(
       :lease_revoked,
       "revocation document lacks {attestation: {key_id, alg, signature}}",
       %{
         reason: :malformed
       }
     )}
  end

  defp alg_of(%{alg: alg}) when alg in @allowed_algs, do: :ok

  defp alg_of(%{alg: other}) do
    {:error,
     Refusal.new(
       :lease_revoked,
       "0xE401: unsupported attestation alg #{bounded(other)} refused",
       %{reason: :bad_alg, refusal_hex: "0xE401"}
     )}
  end

  defp key_of(%{key_id: key_id}, trusted_keys) do
    case Map.fetch(trusted_keys, key_id) do
      {:ok, raw} ->
        case decode_key(raw) do
          {:ok, key} ->
            {:ok, key}

          _not_a_key ->
            {:error,
             untrusted("trusted key for #{bounded(key_id)} is not a 32/64-byte HMAC-SHA-512 key")}
        end

      :error ->
        {:error, untrusted("attestation key_id #{bounded(key_id)} is not a trusted operator key")}
    end
  end

  defp signature_of(%{signature: signature}, rev, key) do
    with {:ok, sig} <- decode_signature(signature) do
      expected = sign_mac(key, canonical_json(rev))

      if byte_size(sig) == 64 and :crypto.hash_equals(sig, expected) do
        :ok
      else
        {:error,
         Refusal.new(:lease_revoked, "revocation signature does not verify", %{
           reason: :invalid_signature
         })}
      end
    end
  end

  @doc false
  @spec sign_mac(binary(), binary()) :: binary()
  def sign_mac(key, message) when is_binary(key) and is_binary(message) do
    :crypto.mac(:hmac, :sha512, key, message)
  end

  defp monotone_epoch(%{"epoch" => epoch}) do
    current = current_epoch()

    if epoch > current do
      :ok
    else
      {:error,
       Refusal.new(
         :lease_revoked,
         "epoch #{epoch} is not above the installed epoch #{current}",
         %{
           reason: :stale_epoch,
           epoch: epoch,
           current_epoch: current
         }
       )}
    end
  end

  defp revoked_refusal(installed, digest) do
    Refusal.new(
      :lease_revoked,
      "operator revocation epoch #{installed.epoch} covers this engine",
      %{epoch: installed.epoch, scope: installed.scope, wasm_sha512: digest}
    )
  end

  defp bounded(value), do: inspect(value, printable_limit: 64, limit: 8)

  defp untrusted(message), do: Refusal.new(:lease_revoked, message, %{reason: :unknown_key_id})

  defp decode_key(key) when is_binary(key) and byte_size(key) == 32, do: {:ok, key}

  defp decode_key(key) when is_binary(key) and byte_size(key) == 64 do
    case hex_decode(key) do
      {:ok, raw} when byte_size(raw) == 32 -> {:ok, raw}
      _ -> {:ok, key}
    end
  end

  defp decode_key(key) when is_binary(key) do
    case hex_decode(key) do
      {:ok, raw} when byte_size(raw) in [32, 64] -> {:ok, raw}
      _ -> :error
    end
  end

  defp decode_key(_), do: :error

  defp decode_signature(sig) when is_binary(sig) do
    if String.valid?(sig), do: hex_decode(sig), else: {:ok, sig}
  end

  defp hex_decode(binary) when is_binary(binary) and rem(byte_size(binary), 2) == 0 do
    case Base.decode16(binary, case: :mixed) do
      {:ok, raw} ->
        {:ok, raw}

      :error ->
        {:error,
         Refusal.new(:lease_revoked, "attestation field is not hex", %{reason: :malformed})}
    end
  end

  defp hex_decode(_),
    do:
      {:error, Refusal.new(:lease_revoked, "attestation field is not hex", %{reason: :malformed})}

  # ------------------------------------------------------------------
  # Canonical JSON (sorted keys; the sign-over form of the revocation map)
  # ------------------------------------------------------------------

  defp canonical_iodata(%{} = map) do
    entries =
      map
      |> Map.new(fn {k, v} -> {to_json_key(k), v} end)
      |> Enum.sort(:desc)

    inner =
      Enum.map_intersperse(entries, ?,, fn {k, v} ->
        [Jason.encode!(k), ?:, canonical_iodata(v)]
      end)

    [?{, inner, ?}]
  end

  defp canonical_iodata(list) when is_list(list) do
    inner = Enum.map_intersperse(list, ?,, &canonical_iodata/1)
    [?[, inner, ?]]
  end

  defp canonical_iodata(value) when is_binary(value), do: Jason.encode!(value)
  defp canonical_iodata(value) when is_integer(value), do: Integer.to_string(value)
  defp canonical_iodata(true), do: "true"
  defp canonical_iodata(false), do: "false"
  defp canonical_iodata(nil), do: "null"
  defp canonical_iodata(value) when is_float(value), do: Jason.encode!(value)

  defp to_json_key(k) when is_binary(k), do: k
  defp to_json_key(k) when is_atom(k), do: Atom.to_string(k)
  defp to_json_key(k) when is_integer(k), do: Integer.to_string(k)
end
