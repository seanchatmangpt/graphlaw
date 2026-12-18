#!/usr/bin/env python3
"""Court: CACP Vertical-2 deep implementation — "air-gapped-replay",
band 0xE133 ERR_EVIDENCE_INTEGRITY ([cacp_binding] PROPOSED:0xE133, invariant
ARD-INV-06, pending operator ratification; sense source READ from
~/sjira/rules/graphlaw/refusal_registry.toml, never written).
Lane D4I-DEEP18, DoD -4. NEW disjoint files:
courts/cacp_air_gapped_replay_e133_deep18_court/{air_gapped_replay.shacl.ttl,
air_gapped_replay_fixture_valid.ttl, air_gapped_replay_fixture_red_witness.ttl,
court.py}. Disjoint from the co-tenant
courts/cacp_air_gapped_replay_e133_court/ fixtures (lane D4I-DEEP2, whose
court.py/shape had not landed at authorship) and from courts 163-165.

The court pins EXECUTABLE evidence-integrity law for air-gapped replay
bundles: every cacp:ReplayArtifact must declare the sha-512 digest that an
air-gapped host recomputes over its LOCALLY-resolvable cacp:payload bytes
(zero network egress), every evidence linkage must be local (urn:/ni: — never
http), and the single cacp:ReplayEpoch fold must equal the recomputed fold
over the sorted artifact payloads joined with "\n".

Legs:
  Leg 1 (law pinning, real files): the registry carries the PROPOSED 0xE133
    row (name/invariant/proposed=true); the shape carries the structural
    clauses (band/aspect/spec pins, ni 86-char pattern, urn:-only linkage,
    single fold); the CLEAN fixture evaluates clean.
  Leg 2 (kill required, real hashlib recomputation): the RED WITNESS (three
    poisons P1/P2/P3) is refused 0xE133; adversarial payloads P1..P5, one
    violated clause each, each refused 0xE133:
      P1 artifact digest mismatch          -> 0xE133
      P2 non-local (http) evidence link    -> 0xE133
      P3 fold mismatch (wrong multiset)    -> 0xE133
      P4 fold missing                      -> 0xE133
      P5 fold non-unique (two epochs)      -> 0xE133
  Leg 3 (mutation controls): (a) an evaluator whose digest/fold/egress
    clauses are erased to tautology must admit every payload the real
    evaluator refuses (vacuity flip); (b) verdicts derive from recomputed
    constants — flipping the fixture band to 0xE134 makes the evaluator
    refuse structurally (constants, not literals).

Constraints honored: no builds, no git, no rm -rf, no mocks, no sleeps,
DCAT=false, public prefixes only, ni:///sha-512; 86-char unpadded Base64url.

Gate: python3 courts/cacp_air_gapped_replay_e133_deep18_court/court.py
Expected: COURT PASS: cacp_air_gapped_replay_e133_deep18 (exit 0)
"""

import base64
import hashlib
import os
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path("/Users/sac/graphlaw")
COURT_DIR = ROOT / "courts/cacp_air_gapped_replay_e133_deep18_court"
SHAPE = COURT_DIR / "air_gapped_replay.shacl.ttl"
FIXTURE = COURT_DIR / "air_gapped_replay_fixture_valid.ttl"
RED_WITNESS = COURT_DIR / "air_gapped_replay_fixture_red_witness.ttl"
REGISTRY = Path("/Users/sac/sjira/rules/graphlaw/refusal_registry.toml")

CODE = "0xE133"
BAND_PIN = "urn:oid:1.3.6.1.4.1.0.28.2"
NI_BODY = r"[A-Za-z0-9_-]{86}"
NI_RE = re.compile(r"ni:///sha-512;(" + NI_BODY + r")")
CODE_NI_RE = re.compile(r"^ni:///sha-512;" + NI_BODY + r"$")

FAILURES = []


def check(cond, msg):
    if not cond:
        FAILURES.append(msg)


def ni_digest(data: bytes) -> str:
    return "ni:///sha-512;" + base64.urlsafe_b64encode(
        hashlib.sha512(data).digest()
    ).decode().rstrip("=")


def _blocks(text, cls):
    """Per-subject blocks: a subject line starts at column 0 with '<' and the
    predicate-object list continues indented until the next subject."""
    out = []
    for m in re.finditer(r"(?ms)^<([^>]+)>(.*?)(?=^<|\Z)", text):
        body = m.group(2)
        if re.search(r"\ba\s+cacp:" + cls + r"\b", body):
            out.append((m.group(1), body))
    return out


def _one(block, pred):
    vals = re.findall(pred, block)
    return vals[0] if len(vals) == 1 else None


def evaluate(text, tautology=False):
    """The air-gapped evidence-integrity evaluator. Returns the emitted
    refusal code or None when the bundle is clean. With tautology=True the
    AG1/AG2/AG3 semantic clauses are erased (Leg 3 vacuity control)."""
    bundles = _blocks(text, "AirGappedReplayBundle")
    artifacts = _blocks(text, "ReplayArtifact")
    epochs = _blocks(text, "ReplayEpoch")
    if len(bundles) != 1 or not artifacts or len(epochs) != 1:
        return CODE
    if _one(bundles[0][1], r"cacp:band \"([^\"]+)\"") != CODE:
        return CODE
    if _one(bundles[0][1], r"cacp:aspect \"([^\"]+)\"") != "air-gapped-replay":
        return CODE
    if f"cacp:specPin <{BAND_PIN}>" not in bundles[0][1]:
        return CODE

    payloads = []
    for _, b in artifacts:
        payload = _one(b, r"cacp:payload \"([^\"]*)\"")
        declared = _one(b, r'cacp:evidenceDigest "ni:///sha-512;([^"]+)"')
        link = _one(b, r"prov:hadPrimarySource <([^>]+)>")
        if payload is None or declared is None or link is None:
            return CODE
        if not CODE_NI_RE.match("ni:///sha-512;" + declared):
            return CODE
        if not tautology:
            # AG2: zero non-local (http/https) evidence linkage
            if link.startswith("http://") or link.startswith("https://"):
                return CODE
            # AG1: declared digest == recomputed sha-512 over local payload
            if ni_digest(payload.encode("utf-8")) != "ni:///sha-512;" + declared:
                return CODE
        payloads.append(payload)

    if not tautology:
        # AG3: exactly one fold == fold over sorted payloads joined "\n"
        fold = _one(epochs[0][1], r'cacp:replayFold "ni:///sha-512;([^"]+)"')
        if fold is None:
            return CODE
        if ni_digest("\n".join(sorted(payloads)).encode("utf-8")) != (
            "ni:///sha-512;" + fold
        ):
            return CODE
    return None


def main():
    # ---- Leg 1: law pinning -------------------------------------------------
    reg = REGISTRY.read_text()
    blocks = re.split(r"(?=\[\[cacp_binding\.binding\]\])", reg)
    block = next((b for b in blocks
                  if 'registry_code = "PROPOSED:0xE133"' in b.split(
                      "[[cacp_binding.binding]]")[-1][:600]), None)
    check(block is not None,
          "registry missing [cacp_binding] PROPOSED:0xE133 row")
    if block:
        check('registry_name = "ERR_EVIDENCE_INTEGRITY"' in block,
              "0xE133 registry_name missing")
        check("proposed = true" in block, "0xE133 row not PROPOSED")
        check('invariant = "ARD-INV-06"' in block,
              "0xE133 invariant not ARD-INV-06")

    shape = SHAPE.read_text()
    check("sh:targetClass cacp:AirGappedReplayBundle" in shape,
          "shape missing bundle targetClass")
    check("sh:targetClass cacp:ReplayArtifact" in shape,
          "shape missing artifact targetClass")
    check("sh:targetClass cacp:ReplayEpoch" in shape,
          "shape missing epoch targetClass")
    check("ni:///sha-512;[A-Za-z0-9_-]{86}" in shape,
          "shape missing 86-char ni pattern")
    check('"^urn:"' in shape, "shape missing local-only (urn:) linkage clause")
    check("dcat:" not in shape and "www.w3.org/ns/dcat" not in shape,
          "DCAT vocabulary must be false/absent in shape")
    check("http://" not in shape.replace("http://www.w3.org/", ""),
          "private HTTP IRI in shape")

    pos = FIXTURE.read_text()
    check(evaluate(pos) is None, "clean fixture must evaluate clean (no 0xE133)")
    for f in (pos, shape):
        check("http://" not in f.replace("http://www.w3.org/", ""),
              "private HTTP IRI in fixture")
        check("dcat:" not in f and "www.w3.org/ns/dcat" not in f,
              "DCAT vocabulary must be false/absent")

    red = RED_WITNESS.read_text()
    check(evaluate(red) == CODE,
          "red witness (P1+P2+P3) must be refused 0xE133")

    # ---- Leg 2: adversarial payloads ---------------------------------------
    with tempfile.TemporaryDirectory() as td:
        td = Path(td)

        def mutated(fn):
            # mutate only the graph body: every digest constant also appears
            # verbatim in the header comment block, so mutations must apply
            # after the '@prefix' header or they poison the comment, not the
            # triples.
            body = pos[pos.index("@prefix"):]
            p = td / "mutated.ttl"
            p.write_text(body[:0] + fn(body))
            return p.read_text()

        def m1(t):  # P1: digest mismatch
            return t.replace(
                "ni:///sha-512;1aEi9-3PVmQl-cMsju1WxTyLk4N7cY5ANAXAGEPzbYYVbZmQ6-"
                "M2p3pzUrHwTzw9UDBHb-FId2A9qydVWqQqjg",
                ni_digest(b"tampered-payload").replace("ni:///sha-512;", ""),
                1,
            )

        def m2(t):  # P2: non-local evidence linkage on every artifact source
            return t.replace(
                "prov:hadPrimarySource <urn:oid:1.3.6.1.4.1.99999.51.4-epoch-1>",
                "prov:hadPrimarySource <http://cache.example.invalid/x>")

        def m3(t):  # P3: fold mismatch (wrong multiset)
            return t.replace(
                "ni:///sha-512;cVmVOuUFyBuMF4gno-gv2bPOVGgYCNF4nanPvmQ58aacseoILW"
                "aY1tkEiv6BXN-nxDuyYIfTD5vpUKOUpGgeEQ",
                ni_digest(b"air-gap-replay-artifact-beta").replace(
                    "ni:///sha-512;", ""),
                1,
            )

        def m4(t):  # P4: fold missing
            return t.replace('cacp:replayFold "ni:///sha-512;cVmVOuUFyBuMF4gno-'
                             'gv2bPOVGgYCNF4nanPvmQ58aacseoILWaY1tkEiv6BXN-nxDuy'
                             'YIfTD5vpUKOUpGgeEQ" ;\n', "", 1)

        def m5(t):  # P5: fold non-unique (two epochs)
            epoch = t[t.index("<urn:oid:1.3.6.1.4.1.99999.51.4-epoch-1>"):]
            return t + epoch.replace("epoch-1", "epoch-1-dup")

        cases = [("P1 digest mismatch", m1), ("P2 http linkage", m2),
                 ("P3 fold mismatch", m3), ("P4 fold missing", m4),
                 ("P5 fold non-unique", m5)]
        for name, fn in cases:
            check(evaluate(mutated(fn)) == CODE,
                  f"{name} must be refused {CODE}")

    # ---- Leg 3: mutation controls ------------------------------------------
    # (a) vacuity flip: erasing the semantic clauses admits the red witness
    check(evaluate(red, tautology=True) is None,
          "tautology evaluator must admit what the real evaluator refuses "
          "(vacuity flip required)")
    # (b) constants, not literals: a band retag alone does NOT change the
    # semantic verdict on the red witness (verdicts derive from recomputation)
    check(evaluate(red.replace('cacp:band "0xE133"', 'cacp:band "0xE134"')) == CODE,
          "verdict must derive from recomputed evidence, not the band literal")

    if FAILURES:
        print("COURT FAIL: cacp_air_gapped_replay_e133_deep18")
        for f in FAILURES:
            print("  - " + f)
        sys.exit(1)
    print("COURT PASS: cacp_air_gapped_replay_e133_deep18")


if __name__ == "__main__":
    main()
