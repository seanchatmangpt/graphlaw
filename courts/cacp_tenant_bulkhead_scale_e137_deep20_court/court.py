#!/usr/bin/env python3
"""Court: CACP Vertical-2 tenant-isolation gate — band PROPOSED "0xE137
ERR_TENANT_VIOLATION", aspect "tenant-bulkhead-scale" (lane D4I-DEEP20,
DoD -4). NEW disjoint files; the sibling court dirs (cacp_e592/e597/e136,
deep18) are disjoint lanes' files and are not touched here.

The court is the executable evaluator for the TB-shape
(tenant_bulkhead_scale.shacl.ttl, same directory): the shape carries the
structural clauses; the semantic clauses TB1/TB2/TB3 are evaluated here over
REAL recomputed sha-512 digests (a shape cannot hash; the court is the hash
court). Sense source READ from
~/sjira/rules/graphlaw/refusal_registry.toml, never written ([cacp_binding]
row registry_code = "PROPOSED:0xE137", proposed = true, invariant ARD-INV-10
— no ratified multi-tenant isolation sense exists; pending operator
ratification).

Legs:
  Leg 1 (law pinning, real files): the registry must carry the
    PROPOSED:0xE137 ERR_TENANT_VIOLATION binding row (proposed = true,
    ARD-INV-10, tenant-isolation rationale); the positive fixture must carry
    band "0xE137", aspect "tenant-bulkhead-scale", the P28-SIL spec pin, a
    declared fleetCapacity, an ni:///sha-512 bulkhead fold, and 3 tenants /
    3 partitions / 3 resources. The RED WITNESS fixture shares partition p1
    between tenant:alpha and tenant:beta (exactly one mutated fact).
  Leg 2 (isolation + scale, kill required): the evaluator recomputes every
    digest and enforces:
      TB1 declared evidence digest == sha-512 over the local payload bytes
      TB2 partition -> tenant injective (one bulkhead per tenant)
      TB3 positive integer caps summing to the declared fleetCapacity, and
          the declared fold == recomputed fold over sorted payloads
    Adversarial payloads against the CLEAN fixture (one violated clause
    each), all refused 0xE137:
      P1 partition shared by two tenants (the red-witness mutation) -> 0xE137
      P2 evidence digest tampered                       -> 0xE137
      P3 partition cap erased                           -> 0xE137
      P4 fleetCapacity no longer equals the cap sum     -> 0xE137
    The RED WITNESS fixture must also be refused 0xE137.
  Leg 3 (mutation controls): an evaluator whose TB2 isolation constraint is
    erased to tautology must admit the red witness the real evaluator
    refuses -> vacuity flip. Verdicts derive from the constraints, not
    constants.

Constraints honored: no builds, no git, no rm -rf, no mocks, no sleeps,
DCAT=false, public prefixes only, ni:///sha-512; 86-char unpadded Base64url.
Zero private HTTP IRIs; graphlaw is the sole RDF boundary (this court reads
fixture/shape text directly, no direct duckdb naming in any public
artifact).

Gate: python3 courts/cacp_tenant_bulkhead_scale_e137_deep20_court/court.py
Expected: COURT PASS: cacp_tenant_bulkhead_scale_e137_deep20 (exit 0)
"""

import base64
import hashlib
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path("/Users/sac/graphlaw")
COURT_DIR = ROOT / "courts/cacp_tenant_bulkhead_scale_e137_deep20_court"
FIXTURE = COURT_DIR / "tenant_bulkhead_scale_fixture_valid.ttl"
RED_WITNESS = COURT_DIR / "tenant_bulkhead_scale_fixture_red_witness.ttl"
SHAPE = COURT_DIR / "tenant_bulkhead_scale.shacl.ttl"
REGISTRY = Path("/Users/sac/sjira/rules/graphlaw/refusal_registry.toml")

CODE = "0xE137"
BAND_PIN = "urn:oid:1.3.6.1.4.1.0.28.2"
NI_RE = re.compile(r"ni:///sha-512;[A-Za-z0-9_-]{86}")

FAILURES = []


def check(cond, msg):
    if not cond:
        FAILURES.append(msg)


def ni_digest(text):
    d = hashlib.sha512(text.encode("utf-8")).digest()
    return "ni:///sha-512;" + base64.urlsafe_b64encode(d).decode().rstrip("=")


def parse_blocks(text, cls):
    """Blocks between subject lines whose rdf:type list contains cls."""
    pat = re.compile(
        r"<([^>]+)>\s*((?:a\s[^\n;]*|\n\s*a\s[^\n;]*|(?:\n?[ \t]+[^\n;]*)*?);)*?"
        , re.M)
    blocks = []
    for m in re.finditer(r"<([^>]+)>\s*a\s+cacp:" + cls + r"\s*;", text):
        subject = m.group(1)
        # block runs to the next subject line (a '<urn:...>' at col 0) or EOF
        nxt = re.search(r"\n<urn:", text[m.end():])
        end = m.end() + nxt.start() if nxt else len(text)
        blocks.append((subject, text[m.start():end]))
    return blocks


def get_literal(block, prop):
    m = re.search(r"cacp:" + prop + r"\s+(\"[^\"]*\"|<[^>]*>|[0-9]+)", block)
    if not m:
        return None
    v = m.group(1)
    if v.startswith('"'):
        return v.strip('"')
    if v.startswith("<"):
        return v.strip("<>")
    return v


def get_prop_list(block, prop):
    return re.findall(r"cacp:" + prop + r"\s+<([^>]+)>", block)


def get_sources(block):
    return re.findall(r"prov:hadPrimarySource\s+<([^>]+)>", block)


def evaluate(fixture_path, tautology=False):
    """The tenant-bulkhead evaluator over a fixture file. Returns the emitted
    refusal code or None when the estate is clean. With tautology=True the
    TB2 isolation constraint is erased (Leg 3 vacuity control)."""
    text = Path(fixture_path).read_text()
    gates = parse_blocks(text, "TenantBulkheadGate")
    tenants = parse_blocks(text, "BulkheadTenant")
    partitions = parse_blocks(text, "BulkheadPartition")
    resources = parse_blocks(text, "BulkheadResource")
    folds = parse_blocks(text, "BulkheadFold")

    if len(gates) != 1 or len(tenants) != 3 or len(partitions) != 3 \
            or len(resources) != 3 or len(folds) != 1:
        return CODE
    gate = gates[0][1]
    if get_literal(gate, "band") != CODE:
        return CODE
    if get_literal(gate, "aspect") != "tenant-bulkhead-scale":
        return CODE
    if f"cacp:specPin <{BAND_PIN}>" not in gate:
        return CODE
    fleet_cap = get_literal(gate, "fleetCapacity")
    if fleet_cap is None:
        return CODE

    # TB1: every declared digest must equal sha-512 over the payload bytes.
    for _, rb in resources:
        payload = get_literal(rb, "payload")
        declared = get_literal(rb, "evidenceDigest")
        if payload is None or declared is None or declared != ni_digest(payload):
            return CODE

    # TB2: partition -> tenant injectivity (one bulkhead per tenant).
    if not tautology:
        part_tenants = {}
        for tsub, tb in tenants:
            part = get_prop_list(tb, "partition")
            if len(part) != 1:
                return CODE
            part_tenants.setdefault(part[0], set()).add(tsub)
        if len(part_tenants) != 3:
            return CODE
        for p, ts in part_tenants.items():
            if len(ts) > 1:
                return CODE  # a bulkhead shared by two tenants

    # TB3: scale conservation — positive integer caps summing to
    # fleetCapacity, and the declared fold equal to the recomputed fold
    # over the sorted payload bytes.
    total = 0
    for _, pb in partitions:
        cap = get_literal(pb, "concurrencyCap")
        if cap is None or not cap.isdigit() or int(cap) <= 0:
            return CODE
        total += int(cap)
    if total != int(fleet_cap):
        return CODE
    payloads = sorted(get_literal(rb, "payload") for _, rb in resources)
    declared_fold = get_literal(folds[0][1], "bulkheadFold")
    if declared_fold is None or declared_fold != ni_digest("\n".join(payloads)):
        return CODE
    return None


def main():
    # ---- Leg 1: law pinning -------------------------------------------------
    reg = REGISTRY.read_text()
    row = re.search(
        r'\[\[cacp_binding\.binding\]\]\s*\n'
        r'cacp_name = "ERR_TENANT_VIOLATION"\s*\n(?:.*\n)*?'
        r'rationale = "([^"]+)"', reg)
    check(row is not None, "registry missing PROPOSED:0xE137 cacp_binding row")
    if row:
        check('registry_code = "PROPOSED:0xE137"' in row.group(0),
              "binding row is not PROPOSED:0xE137")
        check('registry_name = "ERR_TENANT_VIOLATION"' in row.group(0),
              "binding row name mismatch")
        check("proposed = true" in row.group(0), "0xE137 row not proposed")
        check("ARD-INV-10" in row.group(0), "0xE137 row not ARD-INV-10")
        check("isolation" in row.group(1).lower(),
              "0xE137 rationale not tenant-isolation")

    shape_text = SHAPE.read_text()
    check('sh:hasValue "0xE137"' in shape_text, "shape band pin missing")
    check('sh:hasValue "tenant-bulkhead-scale"' in shape_text,
          "shape aspect pin missing")
    check("sh:closed true" in shape_text, "shape closed-world clauses missing")

    pos_text = FIXTURE.read_text()
    check(f'cacp:band "{CODE}"' in pos_text, "fixture band pin missing")
    check('cacp:aspect "tenant-bulkhead-scale"' in pos_text,
          "fixture aspect pin missing")
    check(f"cacp:specPin <{BAND_PIN}>" in pos_text, "fixture spec pin missing")
    check("DCAT" not in pos_text, "DCAT must be false/absent")
    check("http://" not in pos_text.replace("http://www.w3.org/", ""),
          "private HTTP IRI in fixture")

    # The red witness must differ from the positive fixture in exactly the
    # one bulkhead-binding fact: beta's partition moved from p2 to p1.
    red_text = RED_WITNESS.read_text()
    pos_t2 = re.search(r"(<urn:oid:1\.3\.6\.1\.4\.1\.99999\.53\.2-tenant-t2>"
                       r"[^<]*cacp:partition <[^>]+>)", pos_text).group(1)
    red_t2 = re.search(r"(<urn:oid:1\.3\.6\.1\.4\.1\.99999\.53\.2-tenant-t2>"
                       r"[^<]*cacp:partition <[^>]+>)", red_text)
    check(red_t2 is not None and "partition-p1" in red_t2.group(1),
          "red witness must rebind tenant:beta to partition p1")

    # ---- Leg 2: isolation + scale, kill required ----------------------------
    check(evaluate(FIXTURE) is None,
          "clean fixture must evaluate clean (no 0xE137)")
    check(evaluate(RED_WITNESS) == CODE,
          "red witness (shared bulkhead) must be refused 0xE137")

    with tempfile.TemporaryDirectory() as td:
        td = Path(td)

        def payload(mutator, name):
            p = td / name
            p.write_text(mutator(pos_text))
            return p

        # P2: evidence digest tampered (TB1)
        def m2(t):
            return t.replace(
                "ni:///sha-512;2Iy-1ym4pyr0PgfCLwSR01DtI1ewXTRcbfWuQxP4KjXyk4NFfnNnTYFFmxffVI0M8SCntXqE6khPe4AeoiJnBA",
                "ni:///sha-512;AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA")
        check(evaluate(payload(m2, "p2.ttl")) == CODE,
              "P2 tampered evidence digest must refuse 0xE137")

        # P3: partition cap erased (TB3)
        def m3(t):
            return t.replace("    cacp:concurrencyCap 12 ;\n", "")
        check(evaluate(payload(m3, "p3.ttl")) == CODE,
              "P3 erased partition cap must refuse 0xE137")

        # P4: fleetCapacity no longer equals the cap sum (TB3 conservation)
        def m4(t):
            return t.replace("cacp:fleetCapacity 30 ;", "cacp:fleetCapacity 31 ;")
        check(evaluate(payload(m4, "p4.ttl")) == CODE,
              "P4 capacity-conservation breach must refuse 0xE137")

    # ---- Leg 3: vacuity flip -------------------------------------------------
    check(evaluate(RED_WITNESS, tautology=True) is None,
          "tautology evaluator (TB2 erased) must admit the red witness the "
          "real evaluator refuses (vacuity flip required)")

    if FAILURES:
        print("COURT FAIL: cacp_tenant_bulkhead_scale_e137_deep20")
        for f in FAILURES:
            print("  - " + f)
        sys.exit(1)
    print("COURT PASS: cacp_tenant_bulkhead_scale_e137_deep20")


if __name__ == "__main__":
    main()
