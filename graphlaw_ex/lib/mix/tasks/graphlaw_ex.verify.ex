# SPDX-FileCopyrightText: 2026 Sean Chatman <https://github.com/seanchatmangpt/graphlaw/graphs/contributors>
#
# SPDX-License-Identifier: MIT
defmodule Mix.Tasks.GraphlawEx.Verify do
  @shortdoc "Verifies the vendored engine against its ABI v1 legacy pin (BLAKE3; pending ABI v2 SHA-512 cutover, publish/CI gate)"
  @moduledoc """
  Verifies the engine `graphlaw.wasm` against its ABI v1 legacy digest pin
  (pending coordinated ABI v2 `sha512` cutover) via
  `GraphlawEx.EngineLoad.verify_artifact/2`. Exits non-zero with
  `REFUSED_ARTIFACT_INTEGRITY` on any mismatch.

  This is a publish/CI-time gate; the library never runs it at boot.

      mix graphlaw_ex.verify
      mix graphlaw_ex.verify --path priv/graphlaw/graphlaw.wasm

  ## Options

    * `--path` - engine file to verify (default: `GraphlawEx.WasmConfig.wasm_path/0`).
      A path other than the vendored engine is verified against its ABI v1 legacy
      `<path>.blake3` sidecar (pending ABI v2 `sha512` cutover); with no sidecar
      there is no pin and the task fails.

  The ABI v1 legacy pin comes only from `GraphlawEx.WasmConfig` (`MANIFEST.json`
  `artifact.blake3` for the vendored engine, or the `<path>.blake3` sidecar for
  a foreign `--path`, pending ABI v2 `sha512` cutover). When the manifest
  carries `artifact.size`, the byte size must match too.

  See also `mix graphlaw_ex.doctor` for a full environment report.
  """
  use Mix.Task

  alias GraphlawEx.EngineLoad
  alias GraphlawEx.WasmConfig

  @impl Mix.Task
  def run(args) do
    {opts, _rest, invalid} = OptionParser.parse(args, strict: [path: :string])

    if invalid != [] do
      Mix.raise(
        "unknown options: #{inspect(invalid)}. Usage: mix graphlaw_ex.verify [--path FILE]"
      )
    end

    Mix.Task.run("app.config")
    path = Keyword.get(opts, :path) || WasmConfig.wasm_path()

    bytes =
      case File.read(path) do
        {:ok, bytes} ->
          bytes

        {:error, reason} ->
          Mix.raise(
            "cannot read #{path}: #{:file.format_error(reason)}; run mix graphlaw_ex.fetch"
          )
      end

    verify_opts = if Keyword.has_key?(opts, :path), do: [wasm_path: path], else: []

    case EngineLoad.verify_artifact(bytes, verify_opts) do
      :ok ->
        # ABI v1 legacy pin check (pending ABI v2 sha512 cutover); output format is pinned by test/mix_tasks_test.exs.
        case WasmConfig.expected_blake3(verify_opts) do
          pin when is_binary(pin) ->
            check_size!(path, byte_size(bytes), verify_opts)
            Mix.shell().info("graphlaw_ex: #{path} (#{byte_size(bytes)} bytes)")
            Mix.shell().info("graphlaw_ex: blake3 #{pin} OK")

          _unpinned_or_missing ->
            Mix.raise(
              "REFUSED_ARTIFACT_INTEGRITY: #{path} has no legacy ABI v1 digest pin " <>
                "(no MANIFEST legacy artifact pin or #{path} sidecar; ABI v2 sha512 cutover pending); " <>
                "nothing to verify against"
            )
        end

      {:error, {code, details}} ->
        Mix.raise("#{code}: #{format_details(details)}")
    end
  end

  defp format_details(details) when is_map(details) do
    details
    |> Enum.sort()
    |> Enum.map_join(", ", fn {key, value} -> "#{key}=#{format_value(value)}" end)
  end

  defp format_value(nil), do: "none"
  defp format_value(value) when is_binary(value), do: value
  defp format_value(value) when is_atom(value), do: Atom.to_string(value)
  defp format_value(value), do: inspect(value, limit: 10, printable_limit: 200)

  # The manifest size applies only to the vendored (pinned) engine, never to a
  # foreign --path verified against its own sidecar.
  defp check_size!(path, actual, verify_opts) do
    vendored? =
      case Keyword.fetch(verify_opts, :wasm_path) do
        {:ok, p} -> Path.expand(p) == Path.expand(WasmConfig.vendored_path())
        :error -> true
      end

    with true <- vendored?,
         {:ok, manifest} <- WasmConfig.manifest(),
         size when is_integer(size) <- get_in(manifest, ["artifact", "size"]),
         true <- size != actual do
      Mix.raise(
        "REFUSED_ARTIFACT_INTEGRITY: #{path} size mismatch: " <>
          "expected #{size} bytes, actual #{actual}"
      )
    else
      _ -> :ok
    end
  end
end
