# SPDX-License-Identifier: MIT
defmodule GraphlawExW353UnpinnedGuardTest do
  # async: false — flips an application-env flag.
  use ExUnit.Case, async: false

  setup do
    prior = Application.get_env(:graphlaw_ex, :allow_unpinned)

    on_exit(fn ->
      if is_nil(prior),
        do: Application.delete_env(:graphlaw_ex, :allow_unpinned),
        else: Application.put_env(:graphlaw_ex, :allow_unpinned, prior)
    end)

    :ok
  end

  test "unpinned start is refused when allow_unpinned is not true" do
    for flag <- [false, nil, :yes] do
      Application.put_env(:graphlaw_ex, :allow_unpinned, flag)

      assert {:error, {:wasm_digest_mismatch, %{reason: :unpinned_refused, path: path}}} =
               GraphlawEx.start_link(
                 name: :w353_unpinned,
                 wasm_path: __ENV__.file,
                 expected_sha512: :unpinned
               )

      assert path == __ENV__.file
    end
  end

  test "a foreign wasm_path (implicitly unpinned) is refused without the flag" do
    Application.put_env(:graphlaw_ex, :allow_unpinned, false)

    assert {:error, {:wasm_digest_mismatch, %{reason: :unpinned_refused}}} =
             GraphlawEx.start_link(name: :w353_foreign, wasm_path: __ENV__.file)
  end

  test "a wrong hex pin is still a digest mismatch with actual bytes digest" do
    Application.put_env(:graphlaw_ex, :allow_unpinned, true)

    true_sha =
      "sha512:" <>
        (:crypto.hash(:sha512, File.read!(__ENV__.file)) |> Base.encode16(case: :lower))

    wrong_pin = "sha512:" <> String.duplicate("ab", 64)

    assert {:error, {:wasm_digest_mismatch, %{expected: ^wrong_pin, actual: actual}}} =
             GraphlawEx.start_link(
               name: :w353_wrong,
               wasm_path: __ENV__.file,
               expected_sha512: wrong_pin
             )

    assert actual == true_sha
  end

  test "Host.start_link refuses an invalid pin with :invalid_pin and 0xE820" do
    Application.put_env(:graphlaw_ex, :allow_unpinned, true)

    assert {:ok, pid} =
             GraphlawEx.Host.start_link(
               name: :w353_host_invalid_pin,
               wasm_path: __ENV__.file,
               expected_sha512: "00"
             )

    try do
      assert {:error,
              %GraphlawEx.Refusal{
                code: :wasm_digest_mismatch,
                details: %{reason: :invalid_pin, refusal_hex: "0xE820"}
              }} = GraphlawEx.Host.info(pid)
    after
      GenServer.stop(pid)
    end
  end

  test "Red Witness: legacy expected_sha256 opt fails closed with 0xE820" do
    Application.put_env(:graphlaw_ex, :allow_unpinned, true)

    assert {:error, {:wasm_digest_mismatch, %{reason: :invalid_pin, refusal_hex: "0xE820"}}} =
             GraphlawEx.start_link(
               name: :w353_legacy_opt,
               wasm_path: __ENV__.file,
               expected_sha256: String.duplicate("00", 32)
             )
  end
end
