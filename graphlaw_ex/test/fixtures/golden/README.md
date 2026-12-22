# golden fixtures (Gate 2 differential)

- `data.ttl`, `query.rq`: inputs.
- `native_canonical.json`, `native_sparql.json`, `id.sha512`: NATIVE-MINTED by
  `cargo run --example golden_mint -- <golden_dir>` in `/Users/sac/graphlaw`
  (native `graphlaw::abi::call_json`, ABI v2). Never hand-edit; re-mint. `id.sha512`
  holds the `sha512:`-prefixed canonical id of `data.ttl` plus a newline.
  The differential court compares the pinned wasm engine against these.
- `canonical.nq`, `bindings.json`: hand-derived from the spec (reference text,
  not asserted by the differential court; superseded by the native goldens).
- `MANIFEST.json`: file inventory with origin. Per-file SHA-512 fields are null
  (UNVERIFIED) until derived with a hash tool.
