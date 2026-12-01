# How to handle refusals

`GraphLawError` carries the ABI error object: `kind`, `message`, `dialect`, `engine` and
`details` (`code` plus code-specific fields). An agent should branch on `kind` and
`details.code`, never on message text.

## Kinds
<!-- cap: refusal_kind:NotSemanticContent -->
<!-- cap: refusal_kind:Ambiguous -->
<!-- cap: refusal_kind:EngineRejected -->
<!-- cap: refusal_kind:Unsupported -->
<!-- cap: refusal_kind:ResourceLimit -->
<!-- cap: refusal_kind:Fuse -->
<!-- cap: refusal_kind:ShaclJs -->
<!-- cap: refusal_kind:TierMismatch -->
<!-- cap: refusal_kind:DuckDb -->
<!-- cap: refusal_kind:BareSql -->

| `kind` | Agent response |
|---|---|
| `NotSemanticContent` | input is empty/HTML/an HTTP error: re-fetch |
| `Ambiguous` | resend with `hint` |
| `EngineRejected` | the owning engine rejected the document: fix the text |
| `Unsupported` | malformed or unusable request: fix the request |
| `ResourceLimit` | split the work; see [limits](stay-inside-the-limits.md) |
| `Fuse` | an N3 inference fuse became provable: the rules forbid the derived situation; fix the rule chain |
| `ShaclJs` | `sh:js` in a shapes graph (`details.code` `SHACL-JS-REFUSED`): use `sh:sparql` or core components |
| `TierMismatch` | the document belongs to the other semantic tier (e.g. N3 logic given to an RDF-layer op): send it to the owning op |
| `DuckDb` | the DuckDB substrate failed or was misused (unknown cursor, bad view mount, engine error): fix the request |
| `BareSql` | the document is bare SQL, not SPARQL: wrap it as sql-rdf or send hint `sql` |

## Codes (`details.code`)
<!-- cap: refusal_code:Refused -->
<!-- cap: refusal_code:ResourceLimit -->
<!-- cap: refusal_code:PlanRefused -->
<!-- cap: refusal_code:ReceiptRequired -->
<!-- cap: refusal_code:ReceiptRefused -->
<!-- cap: refusal_code:LeaseRefused -->
<!-- cap: refusal_code:NotAdmitted -->
<!-- cap: refusal_code:DuckDb -->
<!-- cap: refusal_code:UnverifiedLeaseRefused -->
<!-- cap: refusal_code:PolicyRefused -->

`Refused` (a `law` step surfaced an upstream kind), `ResourceLimit`, `PlanRefused`,
`ReceiptRequired`, `ReceiptRefused`, `LeaseRefused`, `UnverifiedLeaseRefused`, `NotAdmitted`,
`DuckDb`, `PolicyRefused`.

| `details.code` | Meaning |
|---|---|
| `SHACL-JS-REFUSED` | shapes graph carries `sh:js` / `sh:JSConstraint`; kind `ShaclJs` |

## Policy kinds
<!-- cap: policy_kind:MissingEntry -->
<!-- cap: policy_kind:InventedOutcome -->
<!-- cap: policy_kind:BadMass -->
<!-- cap: policy_kind:DeadEnd -->
<!-- cap: policy_kind:Malformed -->

`MissingEntry`, `InventedOutcome`, `BadMass`, `DeadEnd`, `Malformed` (in `details.policy_kind`).

## See Also

[Refusal register](../../../refusals.md) | [Playbook](../../../refusal-playbook.md)
