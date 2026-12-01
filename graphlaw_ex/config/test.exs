# SPDX-FileCopyrightText: 2026 Sean Chatman <https://github.com/seanchatmangpt/graphlaw/graphs/contributors>
#
# SPDX-License-Identifier: MIT
import Config

config :graphlaw_ex, :kill_switch_test_mode, true
# Existing rdfs/chicago example suites run lease-less; production default is :required.
config :graphlaw_ex, :lease_policy, :none_allowed
# Existing suites boot foreign wasm with expected_sha256: :unpinned; the W353 guard
# refuses that unless this flag is set. The guard court overrides it per-test.
config :graphlaw_ex, :allow_unpinned, true
