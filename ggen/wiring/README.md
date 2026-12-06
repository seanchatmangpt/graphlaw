# wiring

Projection of `BACKEND_AUTHORITIES` (`src/lib.rs`, 10 rows) from RDF.

## Files

- `ontology.ttl`, `authorities.ttl`, `ops.ttl` — graph (10 capabilities, 9 authorities, 39 ops).
- `ggen.toml` — manifest (no `[project].version`; path pack with `lock = false`).
- `templates/backend_authorities.tera` — emits `host/backend_authorities.rs`; the region between
  `GGEN-INJECT-BEGIN` / `GGEN-INJECT-END` must equal `src/lib.rs` lines of the const, byte for byte.
- `gates/*.rq` — SPARQL SELECT gates; every returned row is a violation.

## See Also

`ggen/ddl-planning/ggen.toml`, `graphlaw_ex/ggen.toml`.
