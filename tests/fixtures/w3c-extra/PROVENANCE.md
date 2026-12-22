# w3c-extra provenance

Standing: PARTIAL

No data is vendored here yet: the authoring lane had no shell, so nothing was copied or hashed.
`tests/w3c_extra_conformance.rs` reads fixtures from this directory when present
(`n3/manifest.ttl`, `shacl/core/<dir>/manifest.ttl`, `sparql/w3c-sparql{10,11}/...`,
`jsonld/vectors.json`) and otherwise reads the local PurRdf checkout
(`W3C_EXTRA_PURRDF`, default `/Users/sac/purrdf`). No network access.

## Source map

| suite | local source (PurRdf checkout) | format |
|---|---|---|
| n3 | `corpora/n3/n3/manifest.ttl` (+ 9 included manifests, `case.n3` files) | mf manifest, n3t types |
| shacl | `vectors/shacl/core/{node,property,path,targets,misc,complex,validation-reports}/manifest.ttl` | sht:Validate |
| sparql | `crates/sparql-conformance/suite/w3c-sparql10/syntax-sparql{1..5}`, `w3c-sparql11/syntax-query` | mf Positive/NegativeSyntaxTest |
| jsonld | `crates/rdf/tests/fixtures/jsonld-w3c-rec/vectors.json` (REC-2020-07-16, 73 to-RDF vectors) | JSON vectors |

## Hashes

sha256 per manifest: UNVERIFIED (not computed). Run with `W3C_EXTRA_PRINT=1` to print
SHA-512 (32-byte prefix) of each root file as `PROVENANCE <suite> <path> sha512_32=<hex>`; to vendor, copy the
paths above under this directory and record `shasum -a 256` here.
