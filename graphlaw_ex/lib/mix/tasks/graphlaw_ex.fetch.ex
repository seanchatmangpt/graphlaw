# SPDX-FileCopyrightText: 2026 Sean Chatman <https://github.com/seanchatmangpt/graphlaw/graphs/contributors>
#
# SPDX-License-Identifier: MIT
defmodule Mix.Tasks.GraphlawEx.Fetch do
  @shortdoc "Stages the graphlaw wasm artifact (env path, staged, or GitHub Release)"

  @moduledoc """
  Stages the graphlaw wasm at `GraphlawEx.WasmConfig.cache_path/0`
  (`<cache root>/<sha512-hex>/graphlaw.wasm`; the root is `GRAPHLAW_CACHE_DIR`,
  else `$XDG_CACHE_HOME/graphlaw_ex`, else `~/.cache/graphlaw_ex`), which is
  where the loader looks.
  The wasm is not shipped in the Hex package.

  Resolution order:

    1. `GRAPHLAW_WASM_PATH` set: verify SHA-512 of that file and copy it
       to the cache path. No network.
    2. Cache path present with matching digest: no-op.
    3. Otherwise download the GitHub Release asset for this package version
       (URL derived from graphlaw_ex's own `source_url` and version), verify
       SHA-512 before placing it. Fails closed; partial files are deleted.

  This is the only place in the library that touches the network.
  """

  use Mix.Task

  @max_redirects 5
  @asset "graphlaw.wasm"

  # Captured at compile time from graphlaw_ex's OWN project (when this task is
  # compiled as a dependency, Mix.Project.config() is graphlaw_ex's, not the
  # consumer's). Evaluating it at run time would read the consumer's config.
  @source_url Mix.Project.config()[:source_url]
  @version Mix.Project.config()[:version]

  defp release_url, do: "#{@source_url}/releases/download/v#{@version}/#{@asset}"

  @impl Mix.Task
  def run(args) do
    {opts, _rest} =
      OptionParser.parse!(args, strict: [path: :string, allow_host: [:string, :keep]])

    Mix.Task.run("app.config")

    # Stage where WasmConfig actually reads: the pinned user-cache path.
    target =
      case GraphlawEx.WasmConfig.cache_path_result() do
        {:ok, path} -> path
        {:error, {_code, message}} -> fail(message)
      end

    expected = expected_sha512()

    case opts[:path] || System.get_env("GRAPHLAW_WASM_PATH") do
      path when is_binary(path) and path != "" -> from_path(path, target, expected)
      _ -> from_staged_or_release(target, expected)
    end
  end

  defp from_path(path, target, expected) do
    with {:ok, bytes} <- File.read(path),
         :ok <- verify(bytes, expected) do
      place(bytes, target)
      Mix.shell().info("graphlaw_ex.fetch: staged #{path} -> #{target}")
    else
      {:error, reason} -> fail("source #{path}: #{format_error(reason)}")
    end
  end

  defp from_staged_or_release(target, expected) do
    with {:ok, bytes} <- File.read(target),
         :ok <- verify(bytes, expected) do
      Mix.shell().info("graphlaw_ex.fetch: #{target} present, digest ok")
    else
      {:error, {:REFUSED_ARTIFACT_INTEGRITY, _}} ->
        Mix.shell().info("graphlaw_ex.fetch: cache present but digest mismatch, re-downloading")

        download(target, expected)

      {:error, :enoent} ->
        download(target, expected)

      {:error, reason} ->
        Mix.shell().info(
          "graphlaw_ex.fetch: cache read/verify error (#{inspect(reason)}), re-downloading"
        )

        download(target, expected)
    end
  end

  defp download(target, expected) do
    url = release_url()
    Mix.shell().info("graphlaw_ex.fetch: downloading #{url}")

    with {:ok, bytes} <- http_get(url, @max_redirects),
         :ok <- verify(bytes, expected) do
      place(bytes, target)
      Mix.shell().info("graphlaw_ex.fetch: verified and placed #{target}")
    else
      {:error, reason} ->
        fail("download failed closed: #{format_error(reason)}")
    end
  end

  @default_allow_hosts [
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com"
  ]
  @default_max_bytes 128 * 1024 * 1024

  defp http_get(url, _redirects) do
    allow = allow_hosts_for(source_host(), extra_allow_hosts())
    fetch_with(url, allow_hosts: allow, max_bytes: max_bytes())
  end

  defp source_host do
    case @source_url && URI.parse(@source_url).host do
      host when is_binary(host) -> host
      _ -> nil
    end
  end

  defp extra_allow_hosts do
    {opts, _, _} = OptionParser.parse(System.argv(), strict: [allow_host: [:string, :keep]])
    Keyword.get_values(opts, :allow_host)
  end

  @doc false
  @spec allow_hosts_for(String.t() | nil, [String.t()]) :: [String.t()]
  def allow_hosts_for(source_host, extra),
    do: Enum.uniq(@default_allow_hosts ++ List.wrap(source_host) ++ extra)

  # Artifact size from MANIFEST.json (`artifact.size`) exactly, else 128 MiB.
  defp max_bytes do
    with {:ok, manifest} <- GraphlawEx.WasmConfig.manifest(),
         size when is_integer(size) and size > 0 <- get_in(manifest, ["artifact", "size"]) do
      size
    else
      other ->
        Mix.shell().info(
          "graphlaw_ex.fetch: manifest size unavailable (#{inspect(other)}), using default #{@default_max_bytes}"
        )

        @default_max_bytes
    end
  end

  @doc """
  Decides whether a URL may be fetched or followed.

  `https` with an allowlisted host is accepted. `http` is accepted only when
  `allow_http?` is true and the host is `127.0.0.1` (test seam).

      iex> Mix.Tasks.GraphlawEx.Fetch.follow_policy("https://github.com/a", ["github.com"], false)
      :ok
      iex> Mix.Tasks.GraphlawEx.Fetch.follow_policy("http://github.com/a", ["github.com"], false)
      {:error, {:redirect_refused, "http://github.com/a"}}
  """
  @spec follow_policy(String.t(), [String.t()], boolean()) ::
          :ok | {:error, {:redirect_refused, String.t()}}
  def follow_policy(url, allow_hosts, allow_http?) do
    case URI.parse(url) do
      %URI{scheme: "https", host: host} when is_binary(host) ->
        if host in allow_hosts, do: :ok, else: {:error, {:redirect_refused, url}}

      %URI{scheme: "http", host: "127.0.0.1"} when allow_http? ->
        :ok

      _ ->
        {:error, {:redirect_refused, url}}
    end
  end

  @doc """
  Fetches `url`, following up to #{@max_redirects} redirects manually; every hop
  (including the first) must satisfy `follow_policy/3`, and the body is capped.

  Options: `:allow_hosts` (list), `:allow_http?` (default false, loopback only),
  `:max_bytes`. Returns `{:ok, binary}` or a typed error
  (`{:redirect_refused, url}`, `:too_many_redirects`, `{:body_too_large, max}`, ...).
  """
  @spec fetch_with(String.t(), keyword()) :: {:ok, binary()} | {:error, term()}
  def fetch_with(url, opts) do
    {:ok, _} = Application.ensure_all_started(:inets)
    {:ok, _} = Application.ensure_all_started(:ssl)

    do_fetch(
      url,
      @max_redirects,
      Keyword.fetch!(opts, :allow_hosts),
      Keyword.get(opts, :allow_http?, false),
      Keyword.get(opts, :max_bytes, @default_max_bytes)
    )
  end

  defp do_fetch(_url, redirects, _hosts, _http?, _max) when redirects < 0,
    do: {:error, :too_many_redirects}

  defp do_fetch(url, redirects, hosts, http?, max) do
    with :ok <- follow_policy(url, hosts, http?) do
      http_opts = [
        ssl: [
          verify: :verify_peer,
          cacerts: :public_key.cacerts_get(),
          customize_hostname_check: [
            match_fun: :public_key.pkix_verify_hostname_match_fun(:https)
          ]
        ],
        autoredirect: false,
        timeout: 120_000
      ]

      req = {String.to_charlist(url), []}

      case :httpc.request(:get, req, http_opts, sync: false, stream: :self, body_format: :binary) do
        {:ok, ref} -> collect(ref, max, nil, 0, [], url, redirects, hosts, http?)
        {:error, reason} -> {:error, {:http, reason}}
      end
    end
  end

  defp collect(ref, max, headers, size, acc, url, redirects, hosts, http?) do
    receive do
      {:http, {^ref, :stream_start, hdrs}} ->
        collect(ref, max, hdrs, size, acc, url, redirects, hosts, http?)

      {:http, {^ref, :stream_start, hdrs, _pid}} ->
        collect(ref, max, hdrs, size, acc, url, redirects, hosts, http?)

      {:http, {^ref, :stream, chunk}} ->
        size = size + byte_size(chunk)

        if size > max do
          :httpc.cancel_request(ref)
          {:error, {:body_too_large, max}}
        else
          collect(ref, max, headers, size, [acc, chunk], url, redirects, hosts, http?)
        end

      {:http, {^ref, :stream_end, _hdrs}} ->
        {:ok, IO.iodata_to_binary(acc)}

      {:http, {^ref, {{_, status, _}, hdrs, body}}} when status in [301, 302, 303, 307, 308] ->
        _ = body

        case List.keyfind(hdrs, ~c"location", 0) do
          {_, loc} ->
            next = url |> URI.merge(to_string(loc)) |> URI.to_string()
            do_fetch(next, redirects - 1, hosts, http?, max)

          nil ->
            {:error, {:redirect_without_location, status}}
        end

      {:http, {^ref, {{_, 200, _}, _hdrs, body}}} when is_binary(body) ->
        if byte_size(body) > max, do: {:error, {:body_too_large, max}}, else: {:ok, body}

      {:http, {^ref, {{_, status, _}, _, _}}} ->
        {:error, {:http_status, status}}

      {:http, {^ref, {:error, reason}}} ->
        {:error, {:http, reason}}
    after
      120_000 ->
        :httpc.cancel_request(ref)
        {:error, {:http, :timeout}}
    end
  end

  defp verify(bytes, expected_sha512) do
    if is_binary(bytes) and is_binary(expected_sha512) do
      GraphlawEx.EngineLoad.verify_artifact(bytes, expected_sha512: expected_sha512)
    else
      {:error, {:REFUSED_ARTIFACT_INTEGRITY, %{expected: expected_sha512, actual: nil}}}
    end
  end

  defp place(bytes, target) do
    File.mkdir_p!(Path.dirname(target))
    part = target <> ".part"

    try do
      File.write!(part, bytes)
      File.rename!(part, target)
    rescue
      error ->
        File.rm(part)
        fail("cannot place #{target}: #{Exception.message(error)}")
    end
  end

  @remedy "stage a pinned build manually and set GRAPHLAW_WASM_PATH=/abs/graphlaw.wasm " <>
            "(or pass --path), then re-run mix graphlaw_ex.fetch"

  defp format_error({:redirect_refused, url}),
    do: "redirect_refused #{url} (https + allowlisted host required; see --allow-host)"

  defp format_error({:body_too_large, max}),
    do: "body exceeded #{max} bytes; aborted before verify"

  defp format_error({:http_status, status}),
    do: "HTTP #{status} from #{release_url()}; #{@remedy}"

  defp format_error({:http, reason}),
    do: "network error #{inspect(reason, limit: 10, printable_limit: 200)}; #{@remedy}"

  defp format_error({:REFUSED_ARTIFACT_INTEGRITY, %{expected: e, actual: a}}),
    do: "REFUSED_ARTIFACT_INTEGRITY sha512 expected #{e}, actual #{a}; #{@remedy}"

  defp format_error({:REFUSED_ARTIFACT_INTEGRITY, detail}),
    do: "REFUSED_ARTIFACT_INTEGRITY #{inspect(detail, limit: 10)}; #{@remedy}"

  defp format_error(reason) when is_atom(reason) do
    case :file.format_error(reason) do
      ~c"unknown POSIX error" ++ _ -> inspect(reason)
      msg -> to_string(msg)
    end
  end

  defp format_error(reason), do: inspect(reason, limit: 10, printable_limit: 200)

  # One pin source: `priv/graphlaw/MANIFEST.json` (same as `mix graphlaw_ex.doctor`).
  defp expected_sha512 do
    GraphlawEx.WasmConfig.pinned_sha512() ||
      fail("missing or invalid artifact.sha512 in MANIFEST.json")
  end

  @spec fail(String.t()) :: no_return()
  defp fail(msg), do: Mix.raise("graphlaw_ex.fetch: #{msg}")
end
