# Commercial Outreach & SBIR Asset Pack

Index for the `graphlaw` ecosystem commercial outreach, SBIR proposal, and technical evaluator asset pack.

## GraphLaw Outreach Documents

| Document | Purpose |
| :--- | :--- |
| [SBIR_CAPABILITY_BRIEF.md](./SBIR_CAPABILITY_BRIEF.md) | Defense / SBIR technical capability brief covering `graphlaw v26.12.18`, core composition, target runtimes (native Rust, WASM, BEAM/Elixir), and verification snapshot. |
| [COMPETITIVE_POSITIONING.md](./COMPETITIVE_POSITIONING.md) | Architectural positioning: where `graphlaw` fits, where it does not fit, and low-risk evaluation paths. |
| [STANDARDS_MATRIX.md](./STANDARDS_MATRIX.md) | O(1) mapping from published standards (RDFC-1.0, N3, SHACL, Datalog, SQL-in-RDF/DuckDB, Apache Arrow, and more) to exact modules, ontologies/shapes, and test courts. |
| [WITNESS_CATALOG.md](./WITNESS_CATALOG.md) | Curated evaluator index of runnable integration test courts in `tests/` with exact `cargo test --features abi,duckdb --test <name>` commands. |
| [SIGNAL_TO_OUTREACH_PLAYBOOK.md](./SIGNAL_TO_OUTREACH_PLAYBOOK.md) | Operating playbook for turning enforcement/refusal signals (`cve`, `regulatory`, `audit_gap`, `sbir`) into incident briefs, short emails, and executable red-witnesses. |
| [CLAIMS_HYGIENE_GUARD.md](./CLAIMS_HYGIENE_GUARD.md) | Pre-publication guardrail table of banned overclaims vs. defensible engineering claims, residual limits, and a reviewer checklist. |

## Automation Scripts

- [signal_to_outreach.py](../../scripts/signal_to_outreach.py) — Zero-dependency Python 3 stdlib CLI that converts a JSON enforcement/refusal signal into a grounded outreach brief. Fails closed (exit `2`) on malformed input, schema errors, or banned security overclaims.
- [test_signal_to_outreach.py](../../scripts/test_signal_to_outreach.py) — `unittest` suite covering the `signal_to_outreach.py` CLI contract and exit codes.

Run the script test suite:

```sh
python3 -m unittest scripts/test_signal_to_outreach.py
```

## Sibling Repository Outreach Briefs

| Repository | Brief | Focus / Status Note |
| :--- | :--- | :--- |
| `glaw` | [glaw/OUTREACH.md](../../../glaw/OUTREACH.md) | Unified `clap-noun-verb` CLI evaluator quickstart over `graphlaw 26.12.18` (`abi`, `duckdb`, `evidentiary-ring`; `SHA-512` profile, `blake3_exposed: false`). |
| `anti-llm-cheat` | [anti-llm-cheat/OUTREACH_BRIEF.md](../../../anti-llm-cheat/OUTREACH_BRIEF.md) | Legacy/deprecated crate (`26.6.19`, `publish = false`); superseded by `anti-llm-cheat-lsp` for installation and external outreach. |
| `anti-llm-cheat-lsp` | [anti-llm-cheat-lsp/OUTREACH_BRIEF.md](../../../anti-llm-cheat-lsp/OUTREACH_BRIEF.md) | Canonical Rust LSP 3.18 server and directory scanner (`v26.6.30`, `publish = false`) flagging LLM shortcut, overclaim, stub, and structural-hygiene patterns. |
| `anti-cheat-scorecard` | [anti-cheat-scorecard/OUTREACH_BRIEF.md](../../../anti-cheat-scorecard/OUTREACH_BRIEF.md) | Go fork of OpenSSF Scorecard adding the `Anti-Cheat` check (65 detector packages across 9 categories). Not affiliated with OpenSSF; built from source. |
| `ash_pplan` | [ash_pplan/docs/OUTREACH_BRIEF.md](../../../ash_pplan/docs/OUTREACH_BRIEF.md) | P-PLAN/PROV-O control plane over Ash, AshStateMachine, and Reactor (`v26.12.18`, standing `PARTIAL_ALIVE`, `ga_eligible = false`). |
| `ash_a2a` | [ash_a2a/docs/OUTREACH_BRIEF.md](../../../ash_a2a/docs/OUTREACH_BRIEF.md) | `Spark.Dsl.Extension` exposing Ash actions as A2A agent skills with Genesis ingress guards and fail-closed conformance runners (`v26.12.1`). |
| `ash_r2rml` | [ash_r2rml/docs/OUTREACH_BRIEF.md](../../../ash_r2rml/docs/OUTREACH_BRIEF.md) | W3C R2RML and RDF semantic mapping compiler for Ash Framework (`v26.11.25`, standing `PARTIAL_ALIVE`). |

## Claims Discipline

Every external claim in this pack must be reproducible via a real command, benchmark artifact, or runnable test court in its owning repository—no hype, no unmeasured numbers, and no absolute immunity language. State the exact layer where a guarantee holds and the residual limits that remain. Before publishing any draft, check it against [CLAIMS_HYGIENE_GUARD.md](./CLAIMS_HYGIENE_GUARD.md) and pass it through [signal_to_outreach.py](../../scripts/signal_to_outreach.py).
