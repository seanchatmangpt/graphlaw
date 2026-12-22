# Signal-to-Outreach Playbook

A practical operating playbook for turning four live enforcement signals into
evidence-backed outreach assets grounded in what GraphLaw actually implements
and witnesses today.

Every outreach package consists of three artifacts:
1. **Incident Brief** (internal + leave-behind one-pager)
2. **Cold Email** (strictly under 120 words, body + sign-off)
3. **Executable Red-Witness** (reproducible red→green test proving the boundary flips)

---

## Claim Discipline (Read First)

Do not send any asset that violates these boundaries. If a claim cannot be
pinned to a court in this repository or a real witness output, cut it.

| Banned Claim | Defensible Replacement |
|---|---|
| "invulnerable" / "unhackable" | "enforces fail-closed pre-parse caps and typed refusals at the boundary" |
| "breach impossible" / "zero-trust guarantee" | "narrows blast radius via an empty WASI env, zero preopened dirs, and import allowlisting" |
| "zero forensics" / "no incident response needed" | "produces content-addressed `ni:///sha-512;` state and execution receipts verifiable offline with `graphlaw-verify`" |
| "cryptographically proves truth" | "plain receipts prove presence only; authenticated claims require Ed25519 signed receipts (`receipt::require_signed`) or signed leases" |
| "fixes DuckDB / PurRDF bugs" | "vulnerabilities in PurRDF, purrdf-n3, or `frozen-duckdb` belong upstream; GraphLaw enforces resource, import, and admission boundaries around them" |
| "hard latency / compaction ratios" | "workload-dependent; court-witnessed surface is `tests/sieve_court.rs` (1,000,000-row reduction inside the default 64-row result envelope)" |

Always disclose known limits when relevant (source: [SECURITY.md](../../SECURITY.md)):
- **Plain vs. signed receipts**: `receipt::record` / `receipt::require` prove presence only. Authenticated use requires Ed25519 attestations (`attest`), `receipt::require_signed`, signed leases with a verifier-supplied `Clock`, and `graphlaw-verify`. Key custody, distribution, and revocation are outside the library.
- **WASM signing**: the WASM ABI has no signing op; hosts issue and sign leases/receipts natively. Setting `unverified_lease: true` opts out of signature checks.
- **Scalar-fallback COPY caveat**: `sql:CopyStatement` without `sql:copyOperation` renders a hardcoded `/tmp/graphlaw-rdf-<table>.csv` path outside attach allowlists; prefer expression-form COPY and host sandboxing.
- **Native vs. ABI caps**: `abi::call` enforces `MAX_REQUEST_BYTES` (16 MiB), `MAX_JSON_DEPTH` (64), and `MAX_NUMBER_DIGITS` (64) before parsing. Native Rust entry points bypassing `abi::call` are not automatically covered.
- **Support line**: fixes land forward on `main` only; no backports or LTS branches.

---

## Signal Triage Matrix

| # | Live Enforcement Signal | Target Buyer | SLA | Primary GraphLaw Surface | Anchor Court / Reference |
|---|---|---|---|---|---|
| 1 | Memory / parser CVE in an incumbent | AppSec / Platform Security Lead | < 24h from advisory | `graphlaw-run-eh` (wasmtime 48) + `abi::call` pre-parse walls | `tests/wasm_frame_bound_court.rs`, `tests/wasm_env_isolation_court.rs`, [SECURITY.md](../../SECURITY.md) |
| 2 | Regulatory / tax / audit failure | Head of Compliance / GRC Eng | < 72h from filing/notice | `compile_turtle` SHACL pre-flight + typed `REFUSAL-01..03` + admission seal | `docs/refusal-playbook.md`, `tests/sql_rdf_dialect` |
| 3 | Chain-of-custody / receipt drift | Forensic / Integrity / Audit Eng | < 48h from disclosure | `ni:///sha-512;` state chain + `receipt::require_signed` + `graphlaw-verify` | `docs/how-to/verify-without-trusting-the-operator.md`, `tests/chicago_validation` |
| 4 | SBIR / NATO / EU procurement topic | Capture Manager / Principal Investigator | 7–14 days pre-deadline | Disconnected WASM (`wasi_snapshot_preview1` allowlist) + `frozen-duckdb` compaction | `tests/sieve_court.rs`, `docs/how-to/how-to-edge-ingestion-and-compaction.md` |

---

## Playbook 1: Memory / Parser CVE in an Incumbent

### Trigger Criteria
- Public CVE (or vendor advisory) involving untrusted input parsing, oversized frames, deep nesting, env/secret leakage, or unbounded resource consumption in a data/query/policy engine used by the target org.
- Target's stack is publicly known (job posts, SBOM, engineering blog, advisory "affected products" list).

### Incident Brief Template

```markdown
# Incident Brief: <CVE-ID> — Boundary Containment Assessment

- **Signal**: <CVE-ID> | Severity: <CVSS / vendor rating> | Published: <YYYY-MM-DD>
- **Affected component**: <incumbent name + version range>
- **Failure class**: <e.g., oversized frame allocation | deep JSON nesting | env leak | unbounded execution>
- **Target exposure hypothesis**: <1 sentence tying CVE class to target's workflow>
- **GraphLaw boundary mapping**:
  - Frame wall (`graphlaw-run-eh`): rejects frames > `MAX_REQUEST_BYTES` (16 MiB) with exit 92 before body allocation (`WALL_BYTES` = 64 MiB before `gl_alloc`).
  - Pre-parse caps (`src/abi.rs`): `MAX_REQUEST_BYTES` (16 MiB), `MAX_JSON_DEPTH` (64), `MAX_NUMBER_DIGITS` (64) checked before JSON parse.
  - Sandbox isolation: fail-closed `wasi_snapshot_preview1` import allowlist, zero preopened host directories, sterile environment (no `inherit_env`/`env`/`envs`).
  - Fuel metering: 100,000,000,000-unit `FUEL_PER_REQUEST` cap; exhaustion returns typed exit 98.
- **Honest scope note**: Does not patch upstream parser bugs inside PurRDF, purrdf-n3, or `frozen-duckdb`. Constrains untrusted input size, host access, and execution budget at the runner/ABI boundary.
- **Red-witness link**: `<path/to/witness-receipt.toml>` (red input → exit 92/98 or refusal; control input → exit 0).
```

### Cold Email Template (< 120 words)

**Subject:** Boundary test for <CVE-ID> failure class

```text
Hi <Name>,

Saw <CVE-ID> affecting <incumbent/parser> via <failure class, e.g., oversized frame / deep nesting>.

Patching the upstream parser is necessary, but teams also check whether untrusted inputs hit hard walls before allocation or host access.

We built a small reproducible witness on GraphLaw's WASM runner (`graphlaw-run-eh`): frames over 16 MiB exit 92 before body allocation, env inheritance is disabled, no host dirs are preopened, and fuel exhaustion exits 98. It does not eliminate upstream engine bugs, but it bounds blast radius.

Happy to send the 1-page brief and the red→green test harness so your team can compare against your current boundary.

Best,
<Sender>
```

*(Body + sign-off: 104 words including placeholders; verify under 120 after filling placeholders.)*

### Executable Red-Witness Structure

Goal: prove the boundary rejects the CVE-shaped input **before** body allocation or host leakage, while admitting a well-formed control input.

```sh
#!/usr/bin/env bash
set -euo pipefail

# Prerequisite: graphlaw-run-eh built with `--features runner-eh` and pinned priv/graphlaw.wasm.
# Adapt paths to your local build output.
RUNNER="${GRAPHLAW_RUNNER:-target/release/graphlaw-run-eh}"
WASM="${GRAPHLAW_WASM:-priv/graphlaw.wasm}"

# 1. Existing repo courts (baseline verification)
cargo test --test wasm_frame_bound_court
cargo test --test wasm_env_isolation_court

# 2. Witness leg A (RED — adversarial input): frame length header = MAX_REQUEST_BYTES + 1
#    Expected: exit code 92 before any body allocation.
python3 - <<'PY'
import struct, subprocess, sys
oversize_len = (16 * 1024 * 1024) + 1
payload = struct.pack("<I", oversize_len)  # header only; runner must refuse pre-body
proc = subprocess.run([sys.argv[1], sys.argv[2]], input=payload, capture_output=True)
assert proc.returncode == 92, f"expected exit 92, got {proc.returncode}"
print("RED WITNESS HELD: oversize frame refused pre-body with exit 92")
PY
"$RUNNER" "$WASM"

# 3. Witness leg B (CONTROL — valid minimal request): must not trigger exit 92/98.
#    Supply a valid ABI request JSON frame for your target op and assert exit 0.
```

> **Non-vacuity rule**: If the runner exits 92 on the valid control input, or exits 0 on the oversize frame, the witness is invalid — do not send.

---

## Playbook 2: Regulatory / Tax / Audit Failure

### Trigger Criteria
- Public enforcement order, restatement, tax penalty, audit deficiency, or SOX/internal-control material weakness tied to unvalidated queries, mutated reporting rules, silent type coercion, or scope leakage between raw/process data and published views.

### Incident Brief Template

```markdown
# Incident Brief: <Entity / Docket / Filing> — Pre-Execution Admission Gap

- **Signal**: <enforcement notice / restatement / audit finding> | Date: <YYYY-MM-DD>
- **Control failure**: <e.g., silent coercion of bad numeric literal | aggregate leaking across scope | query modified post-approval>
- **Audit question**: "Can a reviewer prove the executed query matched the approved specification and refused malformed inputs?"
- **GraphLaw boundary mapping**:
  - Sole-admission path: queries authored as RDF ASTs and compiled via `compile_turtle`, which pins the canonical graph digest before execution.
  - Typed refusals (never silent coercion):
    - `REFUSAL-01`: missing `sql:statementIndex`, unparseable `xsd:integer` literal (`LITERAL_NOT_INT`), unknown `sql:joinType` IRI.
    - `REFUSAL-03`: aggregate in WHERE/JOIN/GROUP BY or `sql:ProcessScope` column projected into consumer view.
    - Admission seal mismatch (`ReceiptError`): mutating a sealed field (`sql`, `receipt_state`, `canon_graph_bytes`) after `compile_turtle` refuses before any engine call.
- **Honest scope note**: Enforces structural and scope constraints on admitted SQL-in-RDF statements. Does not replace statutory interpretation, tax counsel, or legal sign-off.
- **Red-witness link**: `<path/to/witness-receipt.toml>` (malformed/mutated AST → typed refusal; corrected AST → admitted + `ni:///sha-512;` digest).
```

### Cold Email Template (< 120 words)

**Subject:** Re: <enforcement / audit finding> — failing closed before execution

```text
Hi <Name>,

In <notice/restatement>, <control gap, e.g., silent coercion / post-approval query drift> turned into a reportable finding.

When reporting pipelines rely on runtime exceptions or manual review, malformed logic slips into production outputs before anyone notices.

GraphLaw puts a SHACL pre-flight gate and admission seal in front of DuckDB execution via `compile_turtle`: bad integer literals refuse typed (`REFUSAL-01`), restricted columns cannot cross into view projections (`REFUSAL-03`), and post-compile query mutation refuses before any engine call.

Want the 1-page mapping and a runnable red→green test showing the refusal flip?

Best,
<Sender>
```

*(Body + sign-off: 91 words including placeholders; verify under 120 after filling placeholders.)*

### Executable Red-Witness Structure

Goal: prove a malformed or post-compile-mutated reporting query **refuses typed** before engine execution, and the corrected query compiles and executes with a pinned digest.

```sh
#!/usr/bin/env bash
set -euo pipefail

# 1. Run the real refusal probe and SQL-in-RDF dialect courts in this repo.
cargo test --test sql_rdf_dialect
cargo run --example refusal_probe

# 2. Assert required typed refusal classes appear in output:
#    - [REFUSAL-01] MalformedAstRefusal (e.g., LITERAL_NOT_INT, JOIN_TYPE_IRI)
#    - [REFUSAL-03] ScopeIntegrityRefusal (ProcessScope column in projection)
#    - admission seal mismatch (CompiledQuery mutated after compile_turtle)
#
# 3. Record red→green pair for the prospect's specific rule:
#    - Red fixture: <prospect_bad_rule.ttl>  -> expect typed refusal (non-zero / Err)
#    - Green fixture: <prospect_good_rule.ttl> -> expect admitted + ni:///sha-512; receipt
```

---

## Playbook 3: Chain-of-Custody / Receipt Drift

### Trigger Criteria
- Public disclosure of altered audit logs, mismatched artifact digests, unsigned workflow approvals, disputed provenance, or operator-trusted verification failing during an external audit or dispute.

### Incident Brief Template

```markdown
# Incident Brief: <Incident / Audit Finding> — Receipt & Custody Drift

- **Signal**: <disputed log / unsigned transition / digest mismatch> | Date: <YYYY-MM-DD>
- **Custody gap**: <e.g., logs editable by operator | presence-only receipt treated as authenticated | clock/lease unchecked>
- **Verification question**: "Can an independent third party verify every transition offline without trusting the operator?"
- **GraphLaw boundary mapping**:
  - Content-addressed transitions: every admitted transition links parent → child state via `ni:///sha-512;` (`sha2::Sha512`).
  - Plain vs. authenticated separation: plain `receipt::record` / `receipt::require` prove **presence only**. Authenticated custody uses Ed25519 attestations (`attest`), `receipt::require_signed` / `Step::RequireSignedReceipt`, and signed leases checked against a verifier-supplied `Clock`.
  - Offline verification: `graphlaw-verify` checks the receipt chain without live operator trust.
- **Honest scope note**: Key custody, distribution, and revocation are outside the library. The WASM ABI has no signing op; signing happens natively on the host.
- **Red-witness link**: `<path/to/witness-receipt.toml>` (missing/forged/unsigned receipt → refused; valid signed receipt → admitted).
```

### Cold Email Template (< 120 words)

**Subject:** Offline receipt verification for <custody / log drift>

```text
Hi <Name>,

Read about <incident/audit gap> involving <log tampering / missing chain-of-custody proof>.

A common trap is treating a plain hash or log entry as authenticated proof — it only proves presence if the operator controls writes.

GraphLaw separates the two explicitly: state transitions chain via `ni:///sha-512;` digests, plain receipts prove presence only, and authenticated steps require Ed25519 signatures (`receipt::require_signed`) or signed leases checked against a verifier-supplied clock via `graphlaw-verify` offline.

Key custody stays in your infrastructure, not ours.

Would a 1-page brief plus an offline red→green verification test be useful?

Best,
<Sender>
```

*(Body + sign-off: 93 words including placeholders; verify under 120 after filling placeholders.)*

### Executable Red-Witness Structure

Goal: prove the verifier **rejects** a missing, plain (unsigned), or mutated receipt, and **admits** only a properly chained / signed receipt verified offline.

```sh
#!/usr/bin/env bash
set -euo pipefail

# 1. Baseline receipt-feedback example: missing receipt refuses, recorded receipt admits.
cargo run --example receipt_feedback
# Expected:
#   before record: receipt required: no recorded receipt for step `derive:rdfs`
#   after record:  admitted by `admit:require-receipt`

# 2. Chicago validation courts (real receipt/execution verification).
cargo test --test chicago_validation

# 3. Signed-receipt witness (implement per docs/how-to/authorize-with-signed-leases.md
#    and docs/how-to/verify-without-trusting-the-operator.md):
#    - Red leg A: present plain (unsigned) receipt to Step::RequireSignedReceipt -> expect REFUSED.
#    - Red leg B: mutate 1 byte of signed payload or advance verifier Clock past lease expiry -> expect REFUSED.
#    - Green leg: valid Ed25519 signed receipt within lease window -> expect ADMITTED by `graphlaw-verify`.
```

---

## Playbook 4: SBIR / NATO / EU Procurement Topic

### Trigger Criteria
- Open solicitation (SBIR/STTR, NATO DIANA / ACT, EU EDF / Horizon / NIS2 / DORA-adjacent call) calling for disconnected/edge analytics, auditable AI/symbolic decision gates, sovereign data compaction, or verifiable multi-party interchange without cloud dependency.

### Incident Brief Template

```markdown
# Topic Brief: <Solicitation ID> — <Topic Title>

- **Source**: <SAM.gov / DIANA / EU Funding Portal URL> | Deadline: <YYYY-MM-DD>
- **Key requirements extracted**:
  1. <e.g., disconnected / DDIL operation without cloud coordinator>
  2. <e.g., deterministic, auditable decision trace / provenance>
  3. <e.g., bounded resource footprint / edge deployment>
- **GraphLaw capability mapping** (only court-witnessed claims):
  - **Disconnected execution**: `graphlaw-run-eh` runs `priv/graphlaw.wasm` (pinned 62,909,469 B artifact; 128 MB policy ceiling in `tests/wasm_size_court.rs`) with zero preopened dirs, empty env, `wasi_snapshot_preview1` allowlist, and 100B fuel cap.
  - **Local analytical compaction**: unconditionally embeds `frozen-duckdb 2.0.2`. `tests/sieve_court.rs` witnesses a 1,000,000-row in-engine `GROUP BY` reduction landing inside the default 64-row result envelope; exceeding the envelope refuses typed (`ResourceLimit` / `duckdb_result_rows`).
  - **Cross-engine semantic agreement**: `tests/differential` checks N3, Datalog, and OWL-RL agreement on transitive closure.
  - **Deterministic provenance**: `ni:///sha-512;` receipts verified offline via `graphlaw-verify`.
- **Honest scope note**: Compaction ratios and latency are workload-dependent and not asserted as fixed specs. Upstream engine CVEs remain upstream.
- **Red-witness link**: `<path/to/witness-receipt.toml>` (over-envelope result → `ResourceLimit`; air-gapped compaction → 64 rows + digest).
```

### Cold Email Template (< 120 words)

**Subject:** Evidence-backed input for <Solicitation ID> (<short topic>)

```text
Hi <Name>,

<Solicitation ID> asks for <key requirement: disconnected edge analytics / verifiable provenance>.

Most proposals describe the architecture on slides. We can attach an executable witness built on GraphLaw's pinned WASM runtime (`priv/graphlaw.wasm`, zero preopened dirs, empty env, fuel-metered) and embedded `frozen-duckdb`.

In our existing court (`tests/sieve_court.rs`), a 1,000,000-row local reduction lands inside a 64-row envelope with a `ni:///sha-512;` receipt; over-envelope results refuse typed with `ResourceLimit`. No fixed latency or ratio claims — just reproducible tests.

Open to a 1-page mapping and runnable harness ahead of <deadline>?

Best,
<Sender>
```

*(Body + sign-off: 90 words including placeholders; verify under 120 after filling placeholders.)*

### Executable Red-Witness Structure

Goal: prove the edge artifact reduces a large local dataset inside a strict envelope with a verifiable receipt, refuses over-envelope results, and runs with no host filesystem or environment exposure.

```sh
#!/usr/bin/env bash
set -euo pipefail

# 1. Analytical envelope & compaction court (1,000,000-row reduction -> 64-row envelope).
cargo test --test sieve_court

# 2. Cross-engine semantic agreement court (N3, Datalog, OWL-RL).
cargo test --test differential

# 3. WASM size ceiling & isolation courts (policy ceiling 128 MiB; env isolation; frame bound).
cargo test --test wasm_size_court
cargo test --test wasm_env_isolation_court
cargo test --test wasm_frame_bound_court

# 4. Air-gap note: run graphlaw-run-eh with network disabled and inspect stdout/stderr receipt digest.
#    Verify independently with `graphlaw-verify` (offline, no operator credentials).
```

---

## Standard Red-Witness Receipt Schema

Attach one TOML receipt per outreach package (store outside core repo law trees if prospect-specific):

```toml
[witness]
signal_type = "cve | regulatory | custody | procurement"
signal_ref = "<CVE-ID / Docket / Solicitation ID>"
captured_at_utc = "<YYYY-MM-DDTHH:MM:SSZ>"
graphlaw_commit = "<git rev-parse HEAD>"
wasm_pin_sha512 = "sha512:1bdd60d7caba985b977ddad5def188e13f8b083cd340beb58b414aea57f18dd8be93e049c29e832a4b02d4ee58fa84b6ff0cf059e8ac2b38cdd28c271f947419" # update if registry/ARTIFACTS.sha512 changes

[red_leg]
input_desc = "<adversarial / malformed / oversize / unsigned input>"
input_sha512 = "ni:///sha-512;<base64url>"
expected = "<exit 92 | exit 98 | REFUSAL-01 | REFUSAL-03 | ResourceLimit | ReceiptError>"
observed = "<exact exit code or verbatim refusal line>"
status = "PASS | FAIL"

[green_leg]
input_desc = "<valid control input>"
input_sha512 = "ni:///sha-512;<base64url>"
expected = "exit 0 / ADMITTED"
observed = "<exact exit code + output ni:///sha-512; state digest>"
status = "PASS | FAIL"

[limits]
honest_limits = [
  "<e.g., plain receipts prove presence only>",
  "<e.g., upstream engine bugs belong upstream>",
]
```

---

## Pre-Send Verification Checklist

Run before every outreach send:

1. **Word count**: Cold email body + sign-off is strictly **under 120 words** after placeholders are replaced.
2. **Banned-phrase scan**: Case-insensitive check returns zero hits for:
   - `invulnerable`
   - `breach impossible`
   - `zero forensics`
   - `unhackable`
   - `guarantees security`
3. **Court flip verified**: Both `red_leg` (refuses as expected) and `green_leg` (admits as expected) ran against the current tree; neither was assumed.
4. **Honest limit included**: At least one relevant limit from [SECURITY.md](../../SECURITY.md) is stated in the Incident Brief.
5. **Version & pin match**: `priv/graphlaw.wasm` pin and repo claims match the current tree (`registry/ARTIFACTS.sha512`).
