# SPDX-FileCopyrightText: 2026 Sean Chatman <https://github.com/seanchatmangpt/graphlaw/graphs/contributors>
#
# SPDX-License-Identifier: MIT
defmodule GraphlawExFetchRedirectTest do
  use ExUnit.Case, async: true

  alias Mix.Tasks.GraphlawEx.Fetch

  doctest Mix.Tasks.GraphlawEx.Fetch

  # Minimal raw HTTP/1.1 server on 127.0.0.1: serves `handler.(n)` (the raw
  # response for the n-th connection), then closes each connection.
  defp serve(handler) do
    {:ok, lsock} =
      :gen_tcp.listen(0, [:binary, active: false, reuseaddr: true, ip: {127, 0, 0, 1}])

    {:ok, port} = :inet.port(lsock)
    pid = spawn_link(fn -> accept_loop(lsock, handler, 0) end)

    on_exit(fn ->
      :gen_tcp.close(lsock)
      Process.unlink(pid)
      Process.exit(pid, :kill)
    end)

    port
  end

  defp accept_loop(lsock, handler, n) do
    case :gen_tcp.accept(lsock, 5_000) do
      {:ok, sock} ->
        read_request(sock, "")
        _ = :gen_tcp.send(sock, handler.(n))
        :gen_tcp.close(sock)
        accept_loop(lsock, handler, n + 1)

      {:error, reason} when reason in [:closed, :timeout] ->
        :ok
    end
  end

  defp read_request(sock, acc) do
    if String.contains?(acc, "\r\n\r\n") do
      :ok
    else
      case :gen_tcp.recv(sock, 0, 5_000) do
        {:ok, data} -> read_request(sock, acc <> data)
        {:error, _} -> :ok
      end
    end
  end

  defp redirect(location),
    do:
      "HTTP/1.1 302 Found\r\nLocation: #{location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"

  defp ok(body),
    do:
      "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\n" <>
        "Content-Length: #{byte_size(body)}\r\nConnection: close\r\n\r\n" <> body

  describe "follow_policy/3" do
    test "https allowlisted ok; http, foreign host, and non-http schemes refused" do
      assert :ok = Fetch.follow_policy("https://github.com/x", ["github.com"], false)

      for url <- [
            "http://github.com/x",
            "https://evil.example/x",
            "ftp://github.com/x",
            "http://127.0.0.1:1/x"
          ] do
        assert {:error, {:redirect_refused, ^url}} =
                 Fetch.follow_policy(url, ["github.com"], false)
      end
    end

    test "http is allowed only for 127.0.0.1 under allow_http?" do
      assert :ok = Fetch.follow_policy("http://127.0.0.1:80/x", [], true)

      assert {:error, {:redirect_refused, _}} =
               Fetch.follow_policy("http://example.com/x", ["example.com"], true)
    end

    test "allow_hosts_for includes defaults, source host, and extras once" do
      hosts = Fetch.allow_hosts_for("github.com", ["mirror.example"])
      assert "objects.githubusercontent.com" in hosts
      assert "release-assets.githubusercontent.com" in hosts
      assert "mirror.example" in hosts
      assert Enum.count(hosts, &(&1 == "github.com")) == 1
    end
  end

  describe "fetch_with/2 against a real loopback server" do
    test "plain 200 within cap returns the body" do
      port = serve(fn _ -> ok("hello") end)

      assert {:ok, "hello"} =
               Fetch.fetch_with("http://127.0.0.1:#{port}/a",
                 allow_hosts: [],
                 allow_http?: true,
                 max_bytes: 100
               )
    end

    test "first hop over http is refused without the seam" do
      port = serve(fn _ -> ok("hello") end)
      url = "http://127.0.0.1:#{port}/a"

      assert {:error, {:redirect_refused, ^url}} =
               Fetch.fetch_with(url, allow_hosts: ["127.0.0.1"], max_bytes: 100)
    end

    test "redirect to http downgrade is refused" do
      port = serve(fn _ -> redirect("http://github.com/evil") end)

      assert {:error, {:redirect_refused, "http://github.com/evil"}} =
               Fetch.fetch_with("http://127.0.0.1:#{port}/a",
                 allow_hosts: ["github.com"],
                 allow_http?: true,
                 max_bytes: 100
               )
    end

    test "redirect to a non-allowlisted https host is refused" do
      port = serve(fn _ -> redirect("https://evil.example/x") end)

      assert {:error, {:redirect_refused, "https://evil.example/x"}} =
               Fetch.fetch_with("http://127.0.0.1:#{port}/a",
                 allow_hosts: ["github.com"],
                 allow_http?: true,
                 max_bytes: 100
               )
    end

    test "redirect loop ends in too_many_redirects" do
      port_ref = :atomics.new(1, [])
      port = serve(fn _ -> redirect("http://127.0.0.1:#{:atomics.get(port_ref, 1)}/loop") end)
      :atomics.put(port_ref, 1, port)

      assert {:error, :too_many_redirects} =
               Fetch.fetch_with("http://127.0.0.1:#{port}/a",
                 allow_hosts: [],
                 allow_http?: true,
                 max_bytes: 100
               )
    end

    test "relative redirect to an allowed loopback target is followed" do
      port =
        serve(fn
          0 -> redirect("/final")
          _ -> ok("done")
        end)

      assert {:ok, "done"} =
               Fetch.fetch_with("http://127.0.0.1:#{port}/a",
                 allow_hosts: [],
                 allow_http?: true,
                 max_bytes: 100
               )
    end

    test "oversize body is refused with a typed error" do
      port = serve(fn _ -> ok(String.duplicate("x", 5_000)) end)

      assert {:error, {:body_too_large, 1_000}} =
               Fetch.fetch_with("http://127.0.0.1:#{port}/a",
                 allow_hosts: [],
                 allow_http?: true,
                 max_bytes: 1_000
               )
    end

    test "body exactly at the cap is accepted" do
      port = serve(fn _ -> ok(String.duplicate("x", 1_000)) end)

      assert {:ok, body} =
               Fetch.fetch_with("http://127.0.0.1:#{port}/a",
                 allow_hosts: [],
                 allow_http?: true,
                 max_bytes: 1_000
               )

      assert byte_size(body) == 1_000
    end
  end
end
