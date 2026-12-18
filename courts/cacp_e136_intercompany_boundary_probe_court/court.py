#!/usr/bin/env python3
"""Court: CACP Vertical-2 intercompany-boundary gate — band "0xE136
unauthorized cross-boundary", aspect "probe" (lane D4I-DEEP6, DoD -4).
NEW disjoint files; courts 163-165 (sjira) and the 0xE592/0xE597 court
dirs are disjoint lanes' files and are not touched here.

Aspect idiom mirrors the 0xE592/0xE597 probe courts (D4I-RAIL2-6) and the
sjira probe-executability courts: pins EXECUTABILITY of every verification
probe carried by the gate — every earl:test IRI in the POSITIVE fixture
must resolve through probes/manifest.toml to a REAL executable script on
disk that runs (real subprocess, bounded timeout, no sleeps) and exits 0.
A registered but unexecutable probe is a VOID probe and must be refused
PROPOSED:0xE136 ERR_UNAUTH_BOUNDARY (sense source READ from
~/sjira/rules/graphlaw/refusal_registry.toml, never written; [cacp_binding]
row registry_code = "PROPOSED:0xE136", proposed = true, invariant
ARD-INV-09 — unauthorized-cross-boundary, distinct from lease-scoped
0xE109 ERR_CAPABILITY_VIOLATION; pending operator ratification).

Legs:
  Leg 1 (law pinning, real files): the registry must carry the
    PROPOSED:0xE136 ERR_UNAUTH_BOUNDARY binding row (proposed = true,
    ARD-INV-09, cross-boundary rationale); the positive fixture must
    carry band "0xE136", aspect "probe", exactly 3 vectors, each with
    exactly one earl:test IRI + one odrl:duty + an 86-char unpadded
    Base64url ni:///sha-512; citation; probe IRIs must bijectively cover
    the manifest. The RED WITNESS fixture mutates exactly one probe IRI.
  Leg 2 (executability, kill required): each fixture probe IRI resolves to
    an existing executable script that RUNS and exits 0. Adversarial
    payloads against the CLEAN fixture (one violated constraint each):
      P1 probe IRI absent from the manifest             -> 0xE136
      P2 manifest maps probe to a nonexistent script    -> 0xE136
      P3 script present but not executable (mode 0o644) -> 0xE136
      P4 script executable but FAILS (nonzero exit)     -> 0xE136
    The RED WITNESS fixture must also be refused 0xE136.
  Leg 3 (mutation controls): an evaluator whose executability constraint is
    erased to tautology must admit every payload the real evaluator refuses
    -> vacuity flip. Verdicts derive from the constraints, not constants.

Constraints honored: no builds, no git, no rm -rf, no mocks, no sleeps,
DCAT=false, public prefixes only, ni:///sha-512; 86-char unpadded Base64url.

Gate: python3 courts/cacp_e136_intercompany_boundary_probe_court/court.py
Expected: COURT PASS: cacp_e136_intercompany_boundary_probe (exit 0)
"""

import os
import re
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path("/Users/sac/graphlaw")
COURT_DIR = ROOT / "courts/cacp_e136_intercompany_boundary_probe_court"
FIXTURE = COURT_DIR / "intercompany_boundary_fixture_valid.ttl"
RED_WITNESS = COURT_DIR / "intercompany_boundary_fixture_red_witness.ttl"
MANIFEST = COURT_DIR / "probes/manifest.toml"
PROBES_DIR = COURT_DIR / "probes"
REGISTRY = Path("/Users/sac/sjira/rules/graphlaw/refusal_registry.toml")

CODE = "0xE136"
BAND_PIN = "urn:oid:1.3.6.1.4.1.0.28.136"
NI_RE = re.compile(r"ni:///sha-512;[A-Za-z0-9_-]{86}")
UUID_RE = re.compile(r"^urn:uuid:[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")
PROBE_BLOCK_RE = re.compile(
    r'\[\[probe\]\]\s*\niri = "([^"]+)"\s*\nscript = "([^"]+)"'
)

FAILURES = []


def check(cond, msg):
    if not cond:
        FAILURES.append(msg)


def parse_manifest(text):
    return {m.group(1): m.group(2) for m in PROBE_BLOCK_RE.finditer(text)}


def fixture_vectors(text):
    """Crude struct over the authored fixture: vectors as blocks between
    'a cacp:ProbeVector' starts."""
    blocks = re.split(r"(?=<urn:uuid:[^>]+> a cacp:ProbeVector)", text)
    vecs = []
    for b in blocks:
        if not b.startswith("<urn:uuid:") or "a cacp:ProbeVector" not in b:
            continue
        m = re.search(r"^\s*earl:test (<[^>]+>)", b, re.M)
        duty = "odrl:duty [ odrl:action" in b
        ni = bool(NI_RE.search(b))
        vecs.append({"iri": m.group(1).strip("<>") if m else None,
                     "duty": duty, "ni": ni})
    return vecs


def evaluate(fixture_path, manifest_map, probes_dir, tautology=False):
    """The probe-executability evaluator. Returns the emitted refusal code
    or None when the bundle is clean. With tautology=True the executability
    constraint is erased (Leg 3 vacuity control)."""
    text = fixture_path.read_text()
    vecs = fixture_vectors(text)
    if len(vecs) != 3:
        return CODE
    for v in vecs:
        if not (v["iri"] and UUID_RE.match(v["iri"]) and v["duty"] and v["ni"]):
            return CODE
        if not tautology:
            script = manifest_map.get(v["iri"])
            if script is None:
                return CODE  # void probe: unregistered probe IRI
            p = probes_dir / script
            if not p.is_file():
                return CODE  # manifest maps to a nonexistent script
            if not (os.stat(p).st_mode & stat.S_IXUSR):
                return CODE  # present but not executable
            r = subprocess.run(
                [sys.executable, str(p)], capture_output=True, timeout=10
            )
            if r.returncode != 0:
                return CODE  # executable but fails
    return None


def main():
    # ---- Leg 1: law pinning -------------------------------------------------
    reg = REGISTRY.read_text()
    block = re.search(
        r'\[\[cacp_binding\.binding\]\]\s*\n'
        r'cacp_name = "ERR_UNAUTH_BOUNDARY"\s*\n'
        r'(?:.*\n)*?rationale = "([^"]+)"', reg
    )
    check(block is not None,
          "registry missing PROPOSED:0xE136 ERR_UNAUTH_BOUNDARY binding row")
    if block:
        check("registry_code = \"PROPOSED:0xE136\"" in block.group(0),
              "0xE136 row not PROPOSED")
        check("proposed = true" in block.group(0), "0xE136 row not proposed=true")
        check("ARD-INV-09" in block.group(0), "0xE136 invariant not ARD-INV-09")
        check("unauthorized-cross-boundary" in block.group(1),
              "0xE136 rationale must name unauthorized-cross-boundary sense")

    pos_text = FIXTURE.read_text()
    check(f'cacp:band "{CODE}"' in pos_text, "fixture band pin missing")
    check('cacp:aspect "probe"' in pos_text, "fixture aspect pin missing")
    check(BAND_PIN in pos_text, "fixture specialization pin missing")
    check("DCAT" not in pos_text, "DCAT must be false/absent")
    check("http://" not in pos_text.replace(
        "http://www.w3.org/", ""), "private HTTP IRI in fixture")
    vecs = fixture_vectors(pos_text)
    check(len(vecs) == 3, f"expected 3 vectors, got {len(vecs)}")

    manifest_map = parse_manifest(MANIFEST.read_text())
    fixture_iris = {v["iri"] for v in vecs}
    check(set(manifest_map) == fixture_iris,
          "manifest probe IRIs must bijectively cover fixture earl:test IRIs")

    red_text = RED_WITNESS.read_text()
    red_iris = {v["iri"] for v in fixture_vectors(red_text)}
    diff = fixture_iris - red_iris
    check(len(diff) == 1, f"red witness must mutate exactly one probe IRI, got {diff}")
    check(len(red_iris - fixture_iris) == 1,
          "red witness must add exactly the one mutated IRI")

    # ---- Leg 2: executability + kill ---------------------------------------
    check(evaluate(FIXTURE, manifest_map, PROBES_DIR) is None,
          "clean fixture must evaluate clean (no 0xE136)")
    check(evaluate(RED_WITNESS, manifest_map, PROBES_DIR) == CODE,
          "red witness (void probe) must be refused 0xE136")

    with tempfile.TemporaryDirectory() as td:
        td = Path(td)
        # P1: probe IRI absent from manifest
        m1 = {k: v for k, v in list(manifest_map.items())[:2]}
        check(evaluate(FIXTURE, m1, PROBES_DIR) == CODE,
              "P1 unregistered probe IRI must refuse 0xE136")
        # P2: manifest maps probe to a nonexistent script
        m2 = dict(manifest_map)
        first = next(iter(m2))
        m2[first] = "probe_e136_MISSING.py"
        check(evaluate(FIXTURE, m2, PROBES_DIR) == CODE,
              "P2 nonexistent script must refuse 0xE136")
        # P3: script present but not executable (mode 0o644)
        p3 = td / "probe_nonexec.py"
        p3.write_text("import sys; sys.exit(0)\n")
        os.chmod(p3, 0o644)
        m3 = dict(manifest_map)
        m3[first] = str(p3)
        check(evaluate(FIXTURE, m3, PROBES_DIR) == CODE,
              "P3 non-executable script must refuse 0xE136")
        # P4: script executable but fails
        p4 = td / "probe_failing.py"
        p4.write_text("import sys; sys.exit(9)\n")
        os.chmod(p4, 0o755)
        m4 = dict(manifest_map)
        m4[first] = str(p4)
        check(evaluate(FIXTURE, m4, PROBES_DIR) == CODE,
              "P4 failing script must refuse 0xE136")

    # ---- Leg 3: vacuity flip -------------------------------------------------
    with tempfile.TemporaryDirectory() as td:
        td = Path(td)
        p4 = td / "probe_failing.py"
        p4.write_text("import sys; sys.exit(9)\n")
        os.chmod(p4, 0o755)
        m4 = dict(manifest_map)
        first = next(iter(manifest_map))
        m4[first] = str(p4)
        check(evaluate(FIXTURE, m4, PROBES_DIR, tautology=True) is None,
              "tautology evaluator must admit what the real evaluator refuses "
              "(vacuity flip required)")

    if FAILURES:
        print("COURT FAIL: cacp_e136_intercompany_boundary_probe")
        for f in FAILURES:
            print("  - " + f)
        sys.exit(1)
    print("COURT PASS: cacp_e136_intercompany_boundary_probe")


if __name__ == "__main__":
    main()
