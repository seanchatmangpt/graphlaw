# SPDX-FileCopyrightText: 2026 Sean Chatman <https://github.com/seanchatmangpt/graphlaw/graphs/contributors>
#
# SPDX-License-Identifier: MIT
# projection target: ontologies/graphlaw-elixir.ttl; hand-written until projected
defmodule GraphlawEx.WasmConfig do
  @moduledoc """
  Resolves where the GraphLaw engine lives, which digest it must have, and the
  resource limits the host runs it under.

  ## Path resolution

  In order: `opts[:wasm_path]`, the `GRAPHLAW_WASM_PATH` environment variable,
  `config :graphlaw_ex, :wasm_path`, the vendored `priv/graphlaw/graphlaw.wasm`
  when it exists, then the user cache
  `<cache root>/<digest>/graphlaw.wasm` when it exists (no network), else the
  vendored path. Cache and priv paths stay pinned.

  The cache root is `GRAPHLAW_CACHE_DIR`, else `$XDG_CACHE_HOME/graphlaw_ex`,
  else `~/.cache/graphlaw_ex`; see `cache_root/0`. If none resolves (no `HOME`),
  `cache_path_result/0` returns a typed `:no_cache_dir` error.

  ## Pin

  The pin is `artifact.sha512` in `priv/graphlaw/MANIFEST.json`.
  `expected_sha512/1` decides which digest a load must match:

    * `opts[:expected_sha512]` wins when given (`:unpinned` is the explicit
      opt-out);
    * an explicit `opts[:wasm_path]` that differs from the vendored path is
      `:unpinned` (the caller chose the bytes and says so in code);
    * anything else, including a path supplied through the environment or
      application config, STAYS pinned to the manifest, so the environment can
      not swap the admission engine.

  If the manifest is unreadable the pin is `nil`; loaders must treat `nil` as a
  refusal, never as "unpinned".

  ## Import allowlist

  `import_allowlist/0` reads `host_abi.imports` from the manifest: the closed
  set of `{name, {:fn, params, results}}` WASI functions the engine may import.
  `GraphlawEx.EngineLoad` refuses any other import.

  ## Limits

  `limits/1` bounds every request. `fuel` defaults to `timeout_ms * fuel_per_ms`,
  so the CPU budget follows the deadline instead of being a separate, looser
  number. `max_response_bytes` caps what the host copies out of engine memory.

  ## Configuration keys

  Every key under `config :graphlaw_ex` (check them with `validate/0` or
  `validate!/0`). Keys, minimums and defaults come from the single table in
  `GraphlawEx.Config.Keys`:

    * `:auto_start` (boolean, default `false`) - start the host pool with the
      application (`GraphlawEx.Application`).
    * `:wasm_path` (non-empty string) - engine path; the pin still applies.
    * `:fuel` (pos integer) - CPU budget per request; default
      `timeout_ms * fuel_per_ms`.
    * `:timeout_ms` (pos integer, default 5000) - per-request deadline.
    * `:fuel_per_ms` (pos integer, default 1_000_000)
    * `:instantiate_fuel` (pos integer, default 1_000_000_000)
    * `:memory_limit_bytes` (pos integer, default 268_435_456)
    * `:recycle_bytes` (pos integer, default 134_217_728)
    * `:max_queue` (pos integer, default 64)
    * `:max_response_bytes` (pos integer, default 33_554_432)
    * `:table_elements`, `:instances`, `:tables`, `:memories` (integer >= 0;
      defaults 100_000, 10, 10, 4)

  Pool size is not an application-config key: pass `size: n` to
  `GraphlawEx.Pool` (default `System.schedulers_online/0`).

  ## Usage

      GraphlawEx.WasmConfig.wasm_path()
      GraphlawEx.WasmConfig.expected_sha256(wasm_path: "/tmp/other.wasm")
      #=> :unpinned

  ## Failure modes

  `manifest/0` returns `:wasm_unreadable` when `MANIFEST.json` cannot be read
  and `:invalid_json` when it is not a JSON object. `pinned_sha256/0` collapses
  every manifest defect to `nil`; `import_allowlist/0` collapses them to
  `:unavailable`. Both are fail-closed for `GraphlawEx.EngineLoad`.
  """

  alias GraphlawEx.Refusal

  @env "GRAPHLAW_WASM_PATH"
  @manifest_rel "priv/graphlaw/MANIFEST.json"
  @wasm_rel "priv/graphlaw/graphlaw.wasm"

  # Derived from GraphlawEx.Config.Keys (the one key table); `:fuel` is derived in limits/1.
  @defaults GraphlawEx.Config.Keys.defaults()

  @typedoc "Resource limits applied by `GraphlawEx.Host`."
  @type limits :: %{
          fuel: pos_integer(),
          fuel_per_ms: pos_integer(),
          instantiate_fuel: pos_integer(),
          memory_limit_bytes: pos_integer(),
          recycle_bytes: pos_integer(),
          max_queue: pos_integer(),
          max_response_bytes: pos_integer(),
          table_elements: non_neg_integer(),
          instances: non_neg_integer(),
          tables: non_neg_integer(),
          memories: non_neg_integer(),
          timeout_ms: pos_integer()
        }

  @typedoc "Options accepted by the resolvers in this module (all optional)."
  @type opts :: [
          wasm_path: String.t(),
          expected_sha256: String.t() | :unpinned,
          expected_sha512: String.t() | :unpinned,
          fuel: pos_integer(),
          timeout_ms: pos_integer(),
          fuel_per_ms: pos_integer(),
          instantiate_fuel: pos_integer(),
          memory_limit_bytes: pos_integer(),
          recycle_bytes: pos_integer(),
          max_queue: pos_integer(),
          max_response_bytes: pos_integer(),
          table_elements: non_neg_integer(),
          instances: non_neg_integer(),
          tables: non_neg_integer(),
          memories: non_neg_integer()
        ]

  @typedoc "One allowed WASI import: `{name, {:fn, params, results}}` with wasm value-type atoms."
  @type import_allow :: {String.t(), {:fn, [atom()], [atom()]}}

  @doc "Every key accepted under `config :graphlaw_ex` (see `GraphlawEx.Config`)."
  @spec config_keys() :: [atom()]
  defdelegate config_keys, to: GraphlawEx.Config, as: :keys

  @doc """
  Validates `config :graphlaw_ex` (or the given keyword list); delegates to
  `GraphlawEx.Config.validate/1`.

      iex> GraphlawEx.WasmConfig.validate(timeout_ms: 100, auto_start: true)
      :ok
      iex> {:error, [msg]} = GraphlawEx.WasmConfig.validate(timeout: 100)
      iex> msg =~ "did you mean :timeout_ms"
      true
  """
  @spec validate(keyword()) :: :ok | {:error, [String.t()]}
  def validate(config \\ Application.get_all_env(:graphlaw_ex)) do
    if Keyword.keyword?(config) do
      GraphlawEx.Config.validate(config)
    else
      {:error, ["expected a keyword list, got #{inspect(config)}"]}
    end
  end

  @doc "Like `validate/1` but raises `ArgumentError`; delegates to `GraphlawEx.Config.validate!/1`."
  @spec validate!(keyword()) :: :ok
  def validate!(config \\ Application.get_all_env(:graphlaw_ex)) do
    if Keyword.keyword?(config) do
      GraphlawEx.Config.validate!(config)
    else
      raise ArgumentError, "expected a keyword list, got #{inspect(config)}"
    end
  end

  @doc "The vendored engine path inside this application's `priv` directory."
  @spec vendored_path() :: String.t()
  def vendored_path, do: app_path(@wasm_rel)

  @doc "Resolves the engine path; see the module doc for the order."
  @spec wasm_path(opts()) :: String.t()
  def wasm_path(opts \\ []) do
    present(Keyword.get(opts, :wasm_path)) ||
      present(System.get_env(@env)) ||
      present(Application.get_env(:graphlaw_ex, :wasm_path)) ||
      staged_path()
  end

  @doc """
  The user-cache engine path `~/.cache/graphlaw_ex/<sha512-hex>/graphlaw.wasm` for
  the pinned ABI v2 digest (`pinned_sha512/0`), or `nil` when the pin is
  unavailable. Pure path computation.
  """
  @spec cache_path() :: String.t() | nil
  def cache_path do
    case cache_path_result() do
      {:ok, path} -> path
      {:error, _} -> nil
    end
  end

  @typedoc "Why the cache path could not be computed."
  @type cache_error :: {:no_pin, String.t()} | {:no_cache_dir, String.t()}

  @doc """
  Like `cache_path/0` but typed: `{:error, {:no_pin, message}}` when the ABI v2
  `artifact.sha512` pin is unavailable, `{:error, {:no_cache_dir, message}}` when
  no cache root can be resolved (none of `GRAPHLAW_CACHE_DIR`, `XDG_CACHE_HOME`,
  `HOME` set).
  """
  @spec cache_path_result() :: {:ok, String.t()} | {:error, cache_error()}
  def cache_path_result do
    case cache_root() do
      {:ok, root} ->
        case pinned_sha512() do
          "sha512:" <> hex ->
            {:ok, Path.join([root, hex, "graphlaw.wasm"])}

          nil ->
            {:error, {:no_pin, "no valid ABI v2 artifact.sha512 pin in MANIFEST.json or sidecar"}}
        end

      {:error, _} = error ->
        error
    end
  end

  @doc """
  The cache root directory: `GRAPHLAW_CACHE_DIR`, else `$XDG_CACHE_HOME/graphlaw_ex`,
  else `~/.cache/graphlaw_ex`. A typed error when none is resolvable (e.g. `HOME`
  unset), never a silent `nil`.
  """
  @spec cache_root() :: {:ok, String.t()} | {:error, {:no_cache_dir, String.t()}}
  def cache_root do
    cond do
      dir = present(System.get_env("GRAPHLAW_CACHE_DIR")) ->
        {:ok, dir}

      xdg = present(System.get_env("XDG_CACHE_HOME")) ->
        {:ok, Path.join(xdg, "graphlaw_ex")}

      home = present(System.user_home()) ->
        {:ok, Path.join([home, ".cache", "graphlaw_ex"])}

      true ->
        {:error,
         {:no_cache_dir,
          "cannot resolve the wasm cache directory: set GRAPHLAW_CACHE_DIR, XDG_CACHE_HOME or HOME"}}
    end
  end

  # Vendored priv path when present, else the user cache when it exists, else
  # the vendored path (so loaders report the canonical missing location).
  defp staged_path do
    vendored = vendored_path()
    cached = cache_path()

    cond do
      File.exists?(vendored) -> vendored
      is_binary(cached) and File.exists?(cached) -> cached
      true -> vendored
    end
  end

  @doc "Reads and decodes `priv/graphlaw/MANIFEST.json`."
  @spec manifest() :: {:ok, map()} | {:error, Refusal.t()}
  def manifest do
    with {:ok, path} <- app_path_result(@manifest_rel) do
      key = {__MODULE__, :manifest, path}

      case :persistent_term.get(key, nil) do
        %{} = cached ->
          {:ok, cached}

        nil ->
          with {:ok, raw} <- read_manifest(path),
               {:ok, decoded} <- decode_manifest(raw, path) do
            :persistent_term.put(key, decoded)
            {:ok, decoded}
          end
      end
    end
  end

  @doc """
  Drops the cached decoded manifest so the next `manifest/0` re-reads disk.
  Only successful decodes are cached; tests that rewrite `MANIFEST.json` call this.
  """
  @spec invalidate_manifest_cache() :: :ok
  def invalidate_manifest_cache do
    for {{__MODULE__, :manifest, _} = key, _} <- :persistent_term.get() do
      :persistent_term.erase(key)
    end

    :ok
  end

  @doc "The pinned engine SHA-256 (`artifact.sha256`), or `nil` when the manifest is unusable."
  @spec pinned_sha256() :: String.t() | nil
  def pinned_sha256 do
    case manifest() do
      {:ok, manifest} ->
        case get_in(manifest, ["artifact", "sha256"]) do
          sha when is_binary(sha) ->
            if sha256_hex?(sha), do: String.downcase(sha), else: nil

          _ ->
            nil
        end

      {:error, _} ->
        nil
    end
  end

  defp resolve_manifest_path(nil), do: app_path_result(@manifest_rel)
  defp resolve_manifest_path(path), do: {:ok, path}

  @doc """
  ABI v2 pinned engine digest: `artifact.sha512` in the manifest (the
  authority), cross-checked against the `<wasm>.sha512` sidecar when one exists.
  Returns a canonical `"sha512:<128 lowercase hex>"` string, or `nil` when the
  manifest pin is missing, invalid, or the sidecar disagrees or is invalid (fail
  closed); see `pinned_sha512_result/2` for the typed reason.
  """
  @spec pinned_sha512() :: String.t() | nil
  def pinned_sha512 do
    case pinned_sha512_result() do
      {:ok, digest} -> digest
      {:error, _} -> nil
    end
  end

  @doc """
  Typed form of the ABI v2 `pinned_sha512/0` pin. The manifest
  `artifact.sha512` is the authority; a `<wasm>.sha512` sidecar is only a
  cross-check. Both must be canonical `"sha512:<128 lowercase hex>"` (non-zero).
  Legacy prefixes, 64-hex digests, uppercase hex, all-zero digests, and
  mismatched sidecars fail closed with `:invalid_sha512_pin` / `:"0xE820"`.

  Paths default to the application's priv manifest and vendored engine.
  """
  @spec pinned_sha512_result(String.t() | nil, String.t() | nil) ::
          {:ok, String.t()} | {:error, Refusal.t() | :no_pin}
  def pinned_sha512_result(manifest_path \\ nil, wasm_path \\ nil) do
    with {:ok, manifest_path} <- resolve_manifest_path(manifest_path),
         wasm_path = wasm_path || vendored_path(),
         {:ok, raw} <- read_manifest(manifest_path),
         {:ok, manifest} <- decode_manifest(raw, manifest_path) do
      case get_in(manifest, ["artifact", "sha512"]) do
        nil ->
          {:error, :no_pin}

        digest when is_binary(digest) ->
          if sha512_digest?(digest) do
            verify_sha512_sidecar(wasm_path, digest)
          else
            {:error,
             Refusal.new(
               :wasm_digest_mismatch,
               "invalid ABI v2 MANIFEST artifact.sha512 in #{manifest_path}: " <>
                 "expected sha512:<128 lowercase hex>",
               %{path: manifest_path, detail: :invalid_sha512_pin, guard_code: :"0xE820"}
             )}
          end

        _other ->
          {:error,
           Refusal.new(
             :wasm_digest_mismatch,
             "invalid ABI v2 MANIFEST artifact.sha512 in #{manifest_path}: " <>
               "expected sha512:<128 lowercase hex>",
             %{path: manifest_path, detail: :invalid_sha512_pin, guard_code: :"0xE820"}
           )}
      end
    end
  end

  @doc """
  The ABI v2 digest a load must match: a `"sha512:<128 lowercase hex>"` string,
  `:unpinned` (explicit foreign `:wasm_path` without a sidecar), or `nil` when
  the pin is unavailable or invalid (fail closed).
  `opts[:expected_sha512]` wins when given.
  """
  @spec expected_sha512(opts()) :: String.t() | :unpinned | nil
  def expected_sha512(opts \\ []) do
    case Keyword.fetch(opts, :expected_sha512) do
      {:ok, :unpinned} ->
        :unpinned

      {:ok, value} when is_binary(value) ->
        if sha512_digest?(value), do: value, else: nil

      {:ok, _} ->
        nil

      :error ->
        case Keyword.get(opts, :wasm_path) do
          path when is_binary(path) and path != "" ->
            if Path.expand(path) == Path.expand(vendored_path()) do
              pinned_sha512()
            else
              case sidecar_sha512(path) do
                {:ok, digest} -> digest
                {:error, :invalid} -> nil
                :none -> :unpinned
              end
            end

          _ ->
            pinned_sha512()
        end
    end
  end

  defp verify_sha512_sidecar(wasm_path, manifest_digest) do
    case sidecar_sha512(wasm_path) do
      :none ->
        {:ok, manifest_digest}

      {:ok, ^manifest_digest} ->
        {:ok, manifest_digest}

      {:ok, other} ->
        {:error,
         Refusal.new(
           :wasm_digest_mismatch,
           "ABI v2 sidecar #{wasm_path}.sha512 (#{other}) disagrees with MANIFEST " <>
             "artifact.sha512 (#{manifest_digest}); the manifest is the authority",
           %{path: wasm_path <> ".sha512", detail: :invalid_sha512_pin, guard_code: :"0xE820"}
         )}

      {:error, :invalid} ->
        {:error,
         Refusal.new(
           :wasm_digest_mismatch,
           "invalid ABI v2 sidecar #{wasm_path}.sha512: expected sha512:<128 lowercase hex>",
           %{path: wasm_path <> ".sha512", detail: :invalid_sha512_pin, guard_code: :"0xE820"}
         )}
    end
  end

  defp sidecar_sha512(wasm_path) do
    case File.read(wasm_path <> ".sha512") do
      {:error, :enoent} ->
        :none

      {:ok, raw} ->
        case String.split(raw) do
          [token | _] ->
            if sha512_digest?(token), do: {:ok, token}, else: {:error, :invalid}

          [] ->
            {:error, :invalid}
        end

      {:error, _} ->
        {:error, :invalid}
    end
  end

  @doc """
  The digest a load must match: a hex string, `:unpinned`, or `nil` when the
  pin is unavailable (fail closed).
  """
  @spec expected_sha256(opts()) :: String.t() | :unpinned | nil
  def expected_sha256(opts \\ []) do
    case Keyword.fetch(opts, :expected_sha256) do
      {:ok, value} -> value
      :error -> default_expected(opts)
    end
  end

  @doc """
  Resource limits: `opts` over `config :graphlaw_ex` over the defaults. `fuel` is
  `opts[:fuel]` (or config) when given, else `timeout_ms * fuel_per_ms`.
  """
  @spec limits(opts()) :: limits()
  def limits(opts \\ []) do
    base = Map.new(@defaults, fn {key, default} -> {key, limit(opts, key, default)} end)
    Map.put(base, :fuel, limit(opts, :fuel, base.timeout_ms * base.fuel_per_ms))
  end

  @doc """
  The closed WASI import allowlist from the manifest (`host_abi.imports`), or
  `:unavailable` when the manifest is unusable or declares none (loaders must
  refuse, never allow-all).
  """
  @spec import_allowlist() :: {:ok, [import_allow()]} | :unavailable
  def import_allowlist do
    case manifest() do
      {:ok, manifest} ->
        case get_in(manifest, ["host_abi", "imports"]) do
          [_ | _] = rows ->
            case decode_imports(rows) do
              {:ok, allow} -> {:ok, allow}
              :error -> :unavailable
            end

          _ ->
            :unavailable
        end

      {:error, _} ->
        :unavailable
    end
  end

  defp decode_imports(rows) do
    Enum.reduce_while(rows, {:ok, []}, fn
      %{"name" => name, "params" => params, "results" => results}, {:ok, acc}
      when is_binary(name) and is_list(params) and is_list(results) ->
        {:cont,
         {:ok,
          [{name, {:fn, Enum.map(params, &type_atom/1), Enum.map(results, &type_atom/1)}} | acc]}}

      _other, _acc ->
        {:halt, :error}
    end)
    |> case do
      {:ok, allow} -> {:ok, Enum.reverse(allow)}
      :error -> :error
    end
  end

  defp type_atom("i32"), do: :i32
  defp type_atom("i64"), do: :i64
  defp type_atom("f32"), do: :f32
  defp type_atom("f64"), do: :f64
  defp type_atom("v128"), do: :v128
  defp type_atom(other), do: {:unknown_type, other}

  defp default_expected(opts) do
    case Keyword.get(opts, :wasm_path) do
      path when is_binary(path) and path != "" ->
        if Path.expand(path) == Path.expand(vendored_path()), do: pinned_sha256(), else: :unpinned

      _ ->
        pinned_sha256()
    end
  end

  # Runtime opts are strict (invalid raises); the app-env value is validated by
  # GraphlawEx.Config at boot and keeps the lenient fallback.
  defp limit(opts, key, default) do
    case Keyword.get(opts, key) do
      nil ->
        env = Application.get_env(:graphlaw_ex, key)
        if is_integer(env) and env >= min_limit(key), do: env, else: default

      value when is_integer(value) ->
        if value >= min_limit(key), do: value, else: bad_limit!(key, value)

      value ->
        bad_limit!(key, value)
    end
  end

  @spec bad_limit!(atom(), term()) :: no_return()
  defp bad_limit!(key, value) do
    raise ArgumentError,
          "invalid option #{inspect(key)}: must be an integer >= #{min_limit(key)}, " <>
            "got #{inspect(value)}"
  end

  # Store count limits treat 0 as a real bound; every other limit must be positive.
  defp min_limit(key), do: GraphlawEx.Config.min_limit(key)

  defp read_manifest(path) do
    case File.read(path) do
      {:ok, raw} ->
        {:ok, raw}

      {:error, reason} ->
        {:error,
         Refusal.new(:invalid_json, "cannot read #{path}: #{:file.format_error(reason)}", %{
           path: path
         })}
    end
  end

  defp decode_manifest(raw, path) do
    case Jason.decode(raw) do
      {:ok, %{} = manifest} -> {:ok, manifest}
      _ -> {:error, Refusal.new(:invalid_json, "#{path} is not a JSON object", %{path: path})}
    end
  end

  # No compile-time __DIR__ fallback: a path baked at build time would point at a
  # build machine's tree. When the application is not loaded, say so.
  defp app_path_result(rel) do
    {:ok, Application.app_dir(:graphlaw_ex, rel)}
  rescue
    ArgumentError ->
      {:error,
       Refusal.new(
         :invalid_json,
         "application :graphlaw_ex is not loaded; cannot resolve #{rel} " <>
           "(start or load the application first)",
         %{path: rel, detail: :app_not_loaded}
       )}
  end

  defp app_path(rel) do
    case app_path_result(rel) do
      {:ok, path} -> path
      {:error, %Refusal{message: message}} -> raise ArgumentError, message
    end
  end

  defp present(value) when is_binary(value) and value != "", do: value
  defp present(_value), do: nil

  defp sha256_hex?(sha), do: byte_size(sha) == 64 and String.match?(sha, ~r/\A[0-9a-fA-F]{64}\z/)

  defp sha512_digest?("sha512:" <> hex) when byte_size(hex) == 128 do
    String.match?(hex, ~r/\A[0-9a-f]{128}\z/) and hex != String.duplicate("0", 128)
  end

  defp sha512_digest?(_), do: false
end
