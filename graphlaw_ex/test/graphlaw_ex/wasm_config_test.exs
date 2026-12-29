# SPDX-FileCopyrightText: 2026 Sean Chatman <https://github.com/seanchatmangpt/graphlaw/graphs/contributors>
#
# SPDX-License-Identifier: MIT
defmodule GraphlawEx.WasmConfigTest do
  # Note: Legacy digest-expectation test coverage in this module awaits
  # coordinated ABI v2 `expected_sha512/1` migration; assertions remain unchanged.
  use ExUnit.Case, async: false

  alias GraphlawEx.WasmConfig

  doctest GraphlawEx.Config.Keys

  @env "GRAPHLAW_WASM_PATH"
  @vendored WasmConfig.vendored_path()

  setup do
    prior_env = System.get_env(@env)

    prior_app =
      case Application.fetch_env(:graphlaw_ex, :wasm_path) do
        {:ok, v} -> {:ok, v}
        :error -> :error
      end

    System.delete_env(@env)
    Application.delete_env(:graphlaw_ex, :wasm_path)

    on_exit(fn ->
      case prior_env do
        nil -> System.delete_env(@env)
        v -> System.put_env(@env, v)
      end

      case prior_app do
        {:ok, v} -> Application.put_env(:graphlaw_ex, :wasm_path, v)
        :error -> Application.delete_env(:graphlaw_ex, :wasm_path)
      end
    end)

    :ok
  end

  describe "path resolution (4 tiers)" do
    test "explicit opts win over everything" do
      System.put_env(@env, "/from/env.wasm")
      assert WasmConfig.wasm_path(wasm_path: "/from/opts.wasm") == "/from/opts.wasm"
    end

    test "the environment tier is next" do
      System.put_env(@env, "/from/env.wasm")
      assert WasmConfig.wasm_path() == "/from/env.wasm"
    end

    test "then application config, then the vendored default" do
      Application.put_env(:graphlaw_ex, :wasm_path, "/from/app_config.wasm")
      assert WasmConfig.wasm_path() == "/from/app_config.wasm"

      Application.delete_env(:graphlaw_ex, :wasm_path)
      assert WasmConfig.wasm_path() == @vendored
    end

    test "empty strings do not count as present" do
      System.put_env(@env, "")
      assert WasmConfig.wasm_path() == @vendored
    end
  end

  describe "the pin" do
    test "pinned_sha256/0 reads the vendored manifest" do
      assert {:ok, manifest} = WasmConfig.manifest()
      assert manifest["artifact"]["sha256"] == WasmConfig.pinned_sha256()
      assert WasmConfig.pinned_sha256() =~ ~r/\A[0-9a-f]{64}\z/
    end

    @tag :tmp_dir
    test "the security property: env and app-config paths STAY pinned", %{tmp_dir: tmp} do
      foreign = Path.join(tmp, "foreign.wasm")
      File.write!(foreign, "not really wasm")

      System.put_env(@env, foreign)
      assert WasmConfig.expected_sha256() == WasmConfig.pinned_sha256()

      Application.put_env(:graphlaw_ex, :wasm_path, foreign)
      assert WasmConfig.expected_sha256() == WasmConfig.pinned_sha256()

      System.delete_env(@env)
      Application.delete_env(:graphlaw_ex, :wasm_path)
      assert WasmConfig.expected_sha256(wasm_path: foreign) == :unpinned
      # The vendored path itself, named explicitly, is still pinned.
      assert WasmConfig.expected_sha256(wasm_path: @vendored) == WasmConfig.pinned_sha256()
      # opts[:expected_sha256] wins when given.
      assert WasmConfig.expected_sha256(wasm_path: foreign, expected_sha256: :unpinned) ==
               :unpinned

      assert WasmConfig.expected_sha256(expected_sha256: "ab" |> String.duplicate(32)) ==
               String.duplicate("ab", 32)
    end
  end

  describe "expected_sha512/1" do
    @tag :tmp_dir
    test "foreign path is unpinned without a sidecar, pinned to the sidecar with one",
         %{tmp_dir: tmp} do
      foreign = Path.join(tmp, "foreign.wasm")
      File.write!(foreign, "x")
      assert WasmConfig.expected_sha512(wasm_path: foreign) == :unpinned

      digest = "sha512:" <> String.duplicate("ab", 64)
      File.write!(foreign <> ".sha512", digest <> "  foreign.wasm\n")
      assert WasmConfig.expected_sha512(wasm_path: foreign) == digest

      assert WasmConfig.expected_sha512(wasm_path: foreign, expected_sha512: :unpinned) ==
               :unpinned
    end

    @tag :tmp_dir
    test "a malformed sidecar fails closed", %{tmp_dir: tmp} do
      foreign = Path.join(tmp, "foreign.wasm")
      File.write!(foreign, "x")
      File.write!(foreign <> ".sha512", "not-hex\n")
      assert WasmConfig.expected_sha512(wasm_path: foreign) == nil
    end
  end

  describe "limits/1 store counts" do
    test "zero is a real bound for store counts but not for timeouts" do
      assert WasmConfig.limits(instances: 0).instances == 0
      assert WasmConfig.limits(memories: 0).memories == 0
      # Audit 2026-11-25 (V2): invalid runtime opts raise, never silently fall through.
      assert_raise ArgumentError, ~r/invalid option :fuel/, fn -> WasmConfig.limits(fuel: 0) end

      assert_raise ArgumentError, ~r/invalid option :timeout_ms/, fn ->
        WasmConfig.limits(timeout_ms: "5")
      end

      assert WasmConfig.limits(timeout_ms: nil).timeout_ms == 5_000
    end
  end

  describe "import allowlist" do
    test "is the closed wasi_snapshot_preview1 list from the real module" do
      assert {:ok, allow} = WasmConfig.import_allowlist()
      assert length(allow) == 28
      names = Enum.map(allow, &elem(&1, 0))
      assert "proc_exit" in names and "fd_write" in names and "path_open" in names

      for {_name, {:fn, params, results}} <- allow do
        assert Enum.all?(params ++ results, &(&1 in [:i32, :i64, :f32, :f64, :v128]))
      end
    end
  end

  describe "limits/1" do
    test "fuel follows the deadline by default" do
      assert %{fuel: 5_000_000_000, timeout_ms: 5_000, fuel_per_ms: 1_000_000} =
               WasmConfig.limits()

      assert WasmConfig.limits(timeout_ms: 100).fuel == 100_000_000
      assert WasmConfig.limits(fuel: 7).fuel == 7
    end

    test "invalid runtime values raise naming the key; nil means absent" do
      assert_raise ArgumentError, ~r/invalid option :timeout_ms/, fn ->
        WasmConfig.limits(timeout_ms: 0)
      end

      assert_raise ArgumentError, ~r/invalid option :max_queue/, fn ->
        WasmConfig.limits(max_queue: -3)
      end

      assert WasmConfig.limits(max_queue: nil).max_queue == 64
    end
  end
end
