# purrdf-5-1-0-migration

Standing: UNVERIFIED

- Id: PURRDF-5.1.0
- Title: Migrate purrdf family from git-only pin to crates.io 5.1.0
- Status: UNVERIFIED (no gate below has been run)
- Conformance target: `cargo publish --dry-run` succeeds for graphlaw; supply chain is
  crates.io only.

## Define

Charter: `cargo publish --dry-run` is blocked while purrdf deps are git-only (a git dep
cannot publish). Move the purrdf family to crates.io 5.1.0 and re-qualify.

## Measure (read from disk, working tree)

- `Cargo.toml` already reads `purrdf`, `purrdf-columnar`, `purrdf-lex`, `purrdf-hash`
  = `"5.1.0"` (registry form). Already implemented: the version edit. Not yet done: the
  comment at `Cargo.toml` still says "ONE source: the rev-pinned fork ... No crates.io
  fallback" (stale).
- `src/n3_engine/` exists (ast, lexer, parser, proof_check, proof_writer, rdf_compat, ...).
  Impact against 5.1.0 is unmeasured.
- `src/canon.rs` exists; canonicalization parity vs the old pin is unmeasured.
- `deny.toml` still reference git deps / `allow-git` for the fork.
- `README.md` still described the retired git fork as the purrdf source.

## Open items

1. Fork WASI clock gate (branch graphlaw-carried): confirm 5.1.0 carries it or file upstream.
2. `deny.toml` licenses: re-derive allow-list (MulanPSL-2.0 entry, `deny.toml`) and
   drop `allow-git` for 5.1.0's tree.
3. README version text (`README.md`) and the stale `Cargo.toml` comment.

## Acceptance

| Gate | Status |
|---|---|
| `cargo check --all-targets` | UNVERIFIED |
| `cargo test --test chicago_validation` | UNVERIFIED |
| `cargo test --test sql_rdf_dialect` | UNVERIFIED |
| `cargo test --test trust_attest` | UNVERIFIED |
| `cargo test` (full) | UNVERIFIED |
| canon parity court (receipt hash unchanged vs old pin on fixed vectors) | UNVERIFIED |
| `cargo deny check` | UNVERIFIED |
| `cargo publish --dry-run` | UNVERIFIED |

A receipt for each gate must embed real command output and un-piped exit code.

## See Also

`INDEX.md` · `LANES.md` · `receipts/omnibus-gates.md`
