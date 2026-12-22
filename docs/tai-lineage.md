# tai-lineage

Why graphlaw admits closed-world. Historical framing supplied by the operator; the repo
claims below it are checkable against `docs/dfcm-surface-law.md` and `docs/aleph-boundary.md`.

## Two laws of nature

The Web was built at CERN for academic document sharing. Broken links, missing metadata and
conflicting claims were survivable. "Anyone can say anything about anything" plus Postel's Law
("be liberal in what you accept") put the Open-World Assumption into modern software. The goal
was frictionless publishing, never adjudication or physical control.

Technology Applications, Inc. (TAI) worked under the opposite law. Founded 1977 in Alexandria,
Virginia by retired Air Force Lt. Col. James I. Chatman (chief executive 1977-1993), TAI
built software and systems integration for the U.S. Navy, DoD, NASA and DOT. An unvalidated
state transition there meant a turbine overspeed, a blown bus frame or a failed mission.

## What TAI built, and the graphlaw ancestor of each practice

TAI worked from a 1977 U.S. Navy contract baseline: real-time gas-turbine naval ship
propulsion simulators, strategic command-and-control modernization, and high-availability
federal computing. It combined Ada (MIL-STD-1815A), CASE toolchains and Total Quality
Leadership.

| TAI practice | graphlaw descendant |
|---|---|
| Ada `package` spec separate from `package body`; nothing crosses a boundary unadmitted | capability registry (`src/registry/definitions.rs`, `BACKEND_AUTHORITIES` in `src/lib.rs`) separate from handler bodies |
| Range-bounded subtypes (shaft RPM, exhaust gas temperature, fuel-valve state) failing closed | typed `RefusalKind`/`RefusalCode` with stable codes (`docs/refusals.md`), per-op count and byte caps |
| CASE traceability: requirement, diagram, code, test vector in one chain | ontology to ggen projection, sealed in `registry/ARTIFACTS.sha512` and `ASSETS.sha512` |
| Deterministic real-time tasking (rendezvous), bounded memory, no GC pauses | Aleph lease handing a finite snapshot to a fuel-metered WASM kernel |

## Three lineages

| Axis | Academic Web (CERN / W3C / JSON) | TAI (Ada + CASE, 1977-1993) | Aleph + graphlaw + ggen |
|---|---|---|---|
| Goal | Frictionless publishing, open discovery | Zero-defect physical and C2 assurance | Deterministic state admission under autonomous swarms |
| World | Open: missing fact is unknown | Closed: missing invariant is a fault | Split: open BEAM membrane, closed graphlaw turnstile |
| Boundary | Postel: accept malformed input, coerce | Strict package specs, range-checked subtypes | RDF 1.2 admission, SHACL/Datalog/N3, typed refusals |
| Wiring | Hand-edited glue, REST/JSON drift | CASE repositories, MIL-STD traceability | ggen ontology seams, SHA-512 receipts |
| Bottleneck | Cannot prove negatives or seal state | Human clerical cost of formal specs | Wiring cost driven toward zero by ggen and agent swarms |

## Why the pendulum swings back

In the 1990s the open web displaced Ada and CASE because human clerical bandwidth was the
bottleneck: hand-written formal specs and hand-kept traceability could not compete with
shipping loosely typed scripts. Generative AI inverts that. Code is cheap, high-volume and
stochastic, so accept-anything-and-sort-it-out-at-runtime amplifies hallucination and attack
surface. What TAI did by hand with compilers, CASE repositories and TQL inspection is now
mechanizable: ontologies replace CASE diagrams, ggen replaces boilerplate, and graphlaw
enforces closed-world admission inside a WASM module.

## Boundary with the repo's own claims

Operator testimony supplies the TAI history. The graphlaw column is checked by the courts and
receipts named in `docs/dfcm-surface-law.md`; nothing in this file adds a gate.

## See Also

- `docs/aleph-boundary.md`
- `docs/dfcm-surface-law.md`
- `docs/refusals.md`
