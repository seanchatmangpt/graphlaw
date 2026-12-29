# SPDX-FileCopyrightText: 2026 Sean Chatman <https://github.com/seanchatmangpt/graphlaw/graphs/contributors>
#
# SPDX-License-Identifier: MIT
defmodule GraphlawEx.IntegrityTest do
  use ExUnit.Case, async: true

  # Gate 1: artifact integrity against EngineLoad.verify_artifact/2. The real
  # wasm is only ever READ; the mutation court flips a byte of an in-memory
  # copy that is also written to a TEMP file. A missing artifact or sidecar is a
  # loud [SKIP] unless GRAPHLAW_REQUIRE_ENGINE=1, where it flunks [MISSING-ARTIFACT].

  alias GraphlawEx.EngineLoad

  @moduletag timeout: 300_000

  setup do
    dir = Path.join(System.tmp_dir!(), "graphlaw-integrity-#{System.unique_integer([:positive])}")
    File.mkdir_p!(dir)
    on_exit(fn -> File.rm_rf!(dir) end)
    {:ok, dir: dir}
  end

  test "small bytes: matching pin ok, 1-byte mutation refused, no pin refused" do
    bytes = :binary.copy(<<7>>, 3000)
    pin = "sha512:" <> (:crypto.hash(:sha512, bytes) |> Base.encode16(case: :lower))

    assert :ok = EngineLoad.verify_artifact(bytes, expected_sha512: pin)

    assert {:error, {:REFUSED_ARTIFACT_INTEGRITY, %{expected: ^pin, actual: actual}}} =
             EngineLoad.verify_artifact(flip(bytes, 1500), expected_sha512: pin)

    assert actual != pin

    assert {:error, {:REFUSED_ARTIFACT_INTEGRITY, %{reason: :no_pin}}} =
             EngineLoad.verify_artifact(bytes, expected_sha512: nil)
  end

  # Absent artifact + GRAPHLAW_REQUIRE_ENGINE unset -> ExUnit skip (reported
  # skipped, via ExampleCase.skip_reason/0); env=1 -> skip_reason is false, the
  # test runs and with_artifact/1 flunks [MISSING-ARTIFACT].
  @real_artifact_skip (case GraphlawEx.ExampleCase.skip_reason() do
                         false -> false
                         reason -> "[SKIP] integrity court: " <> reason
                       end)

  @tag skip: @real_artifact_skip
  test "real artifact: valid bytes ok; 1-byte mutation of a temp copy refused", %{dir: dir} do
    with_artifact(fn bytes, pin ->
      assert :ok = EngineLoad.verify_artifact(bytes, expected_sha512: pin)

      copy = Path.join(dir, "graphlaw.wasm")
      File.write!(copy, flip(bytes, div(byte_size(bytes), 2)))
      mutated = File.read!(copy)

      refute mutated == bytes
      assert byte_size(mutated) == byte_size(bytes)

      assert {:error, {:REFUSED_ARTIFACT_INTEGRITY, %{expected: ^pin, actual: actual}}} =
               EngineLoad.verify_artifact(mutated, expected_sha512: pin)

      assert actual != pin

      # The real artifact is unchanged by the court.
      assert File.read!(wasm_path()) == bytes
    end)
  end

  test "pin equality: MANIFEST == sidecars == ARTIFACTS wasm row (== staged size when present)" do
    priv = Path.expand("../priv/graphlaw", __DIR__)
    artifacts = Path.expand("../../registry/ARTIFACTS.sha512", __DIR__)

    manifest = priv |> Path.join("MANIFEST.json") |> File.read!() |> Jason.decode!()
    m_sha512 = manifest["artifact"]["sha512"]
    m_sha256 = manifest["artifact"]["sha256"]

    assert is_binary(m_sha512) and Regex.match?(~r/\Asha512:[0-9a-f]{128}\z/, m_sha512)
    assert is_binary(m_sha256) and byte_size(m_sha256) == 64

    sha512_sidecar = Path.join(priv, "graphlaw.wasm.sha512")
    sha_sidecar = Path.join(priv, "graphlaw.wasm.sha256")

    for {path, expected} <- [{sha512_sidecar, m_sha512}, {sha_sidecar, m_sha256}] do
      if File.regular?(path) do
        assert sidecar_pin(path) == expected
      else
        missing("no integrity sidecar at #{path}")
      end
    end

    rows =
      artifacts
      |> File.read!()
      |> String.split("\n", trim: true)
      |> Enum.reject(&String.starts_with?(String.trim_leading(&1), "#"))
      |> Enum.map(&String.split/1)
      |> Enum.filter(&match?(["wasm", _, _, "graphlaw_wasm.wasm"], &1))

    assert [["wasm", row_sha512, row_size, "graphlaw_wasm.wasm"]] = rows
    assert "sha512:" <> String.downcase(row_sha512) == m_sha512

    staged = Path.join(priv, "graphlaw.wasm")

    if File.regular?(staged) do
      assert File.stat!(staged).size == String.to_integer(row_size)
    else
      missing("no staged wasm at #{staged}")
    end
  end

  defp sidecar_pin(path) do
    [pin | _] = path |> File.read!() |> String.split()
    String.downcase(pin)
  end

  defp flip(bytes, at) do
    <<head::binary-size(at), b, tail::binary>> = bytes
    <<head::binary, Bitwise.bxor(b, 0xFF), tail::binary>>
  end

  defp with_artifact(fun) do
    path = wasm_path()
    sidecar = path <> ".sha512"

    cond do
      not File.regular?(path) ->
        missing("no wasm artifact at #{path} (set GRAPHLAW_WASM_PATH or PRIV_WASM)")

      not File.regular?(sidecar) ->
        missing("no integrity sidecar at #{sidecar}")

      true ->
        [pin | _] = sidecar |> File.read!() |> String.split()
        fun.(File.read!(path), String.downcase(pin))
    end
  end

  # ExUnit has no runtime skip. Whole-test skips for an absent wasm ride the
  # compile-time `@tag skip:` above. For a sidecar absent mid-test: with
  # GRAPHLAW_REQUIRE_ENGINE=1 it flunks [MISSING-ARTIFACT]; otherwise it prints a
  # loud [SKIP] line and returns :skipped (never a silent pass).
  defp missing(reason) do
    if System.get_env("GRAPHLAW_REQUIRE_ENGINE") == "1" do
      flunk("[MISSING-ARTIFACT] integrity court: #{reason}. A missing artifact is not a pass.")
    else
      IO.puts("[SKIP] integrity court: #{reason} (GRAPHLAW_REQUIRE_ENGINE=1 makes this a failure)")
      :skipped
    end
  end

  # Same env order as GraphlawEx.WasmConfig: GRAPHLAW_WASM_PATH first, then the
  # PRIV_WASM lane override, then the app chain.
  defp wasm_path do
    System.get_env("GRAPHLAW_WASM_PATH") || System.get_env("PRIV_WASM") ||
      GraphlawEx.TestEngine.wasm_path()
  end
end
