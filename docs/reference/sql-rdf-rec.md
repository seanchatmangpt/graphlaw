# W3C Recommendation: SQL in RDF (`sql-rdf`)

> **Status line (SQLRDF-12):** This file is the **conformance text for graphlaw
> v26.10.22** — it is the pasted Recommendation text under which tickets
> SQLRDF-01..SQLRDF-11 were written. It is **not** a fetched W3C publication,
> and its W3C status claims below are document text, not facts asserted by
> this repository.
>
> **As of 2026-11-09:** unchanged as the conformance text for graphlaw; the
> normative text below is not edited. Later tickets (SQLRDF-12..SQLRDF-28) extend
> the implemented surface, see `docs/refusals.md` and
> `docs/reference-generated/sql-rdf-conformance.md` (regenerated from
> `cargo test --test sql_rdf_conformance`). Cite by section.

**World Wide Web Consortium (W3C Recommendation 22 October 2026)**

* **This version:** `https://www.w3.org/TR/2026/REC-sql-rdf-20261022/`
* **Latest published version:** `https://www.w3.org/TR/sql-rdf/`
* **Editor:** Sir Tim Berners-Lee, *World Wide Web Consortium / GraphLaw Architecture Working Group*
* **Authors & Contributors:** GraphLaw Semantic Systems Architecture Working Group

---

## Abstract

When we first conceived the World Wide Web, the foundational premise was universality: that any piece of information, whether a scientific article, a raw tabular observation, or an abstract computational model, could be named, addressed, and interconnected through dereferenceable Uniform Resource Identifiers (URIs). The Semantic Web extended this vision by introducing the Resource Description Framework (RDF)—asserting that the structure of human knowledge is inherently a graph of relations.

Yet for four decades, the vast majority of the world's operational data has remained locked within relational databases, expressed through Structured Query Language (SQL) statements that are treated by web agents as opaque strings of characters. When queries exist only as unstructured strings, they cannot be reasoned over, statically verified, checked against decentralized policy graphs, or safely compiled without introducing security vulnerabilities such as injection attacks.

This specification, **SQL in RDF (`sql-rdf`)**, establishes an open, normative standard that represents relational syntax, relational algebra, and execution trees as first-class, verifiable RDF graphs. Grounded in the Parsing Expression Grammar (PEG) of DuckDB 2.0.0-dev and validated through closed-world Shapes Constraint Language (SHACL) shapes, `sql-rdf` unifies relational queries with graph semantics, providing a deterministic, verifiable, and fail-closed bridge between the relational universe and the Semantic Web.

---

## Status of This Document

This section describes the status of this document at the time of its publication. Other documents may supersede this document. A list of current W3C publications and the latest revision of this technical report can be found in the W3C technical reports index at `https://www.w3.org/TR/`.

This document has been reviewed by W3C Members, software architects, and relational engine implementers, and is endorsed by the Director as a W3C Recommendation. It is a stable document and may be used as reference material or cited from another document.

---

## 1. Philosophical Foundations & Architectural Principles

### 1.1 The Web of Data and the Relational Silo

The World Wide Web succeeded because it did not dictate a uniform storage architecture for servers; instead, it specified a uniform protocol (HTTP) and a uniform identifier space (URIs). When the Semantic Web was framed, our goal was not to eliminate specialized computing systems, but to enable interoperability at the semantic layer.

Relational databases excel at bulk vectorized arithmetic, row-and-column storage layouts, and algebraic joins. However, the mechanism through which applications communicate with these engines—SQL text—has remained an architectural silo. A SQL query passed over an operational connection is typically a black box to intermediate proxies, web agents, and decentralized verification nodes. By elevating the SQL Abstract Syntax Tree (AST) into an RDF graph, we bring relational operations directly into the Web of Data.

### 1.2 The Principle of Least Power

The *Principle of Least Power* suggests that on the Web, one should choose the least powerful language suitable for a given task. When query operations are expressed as imperative scripts or string-interpolated procedural code, understanding their intent requires full Turing-complete execution.

Expressing queries as declarative RDF graphs constrained by SHACL ensures that:

* The query structure can be statically analyzed without running it.
* Security policies, access controls, and operational scopes can be mathematically proven prior to evaluation.
* The semantics of the operation remain invariant across execution environments, from native database engines to embedded sandboxes.

### 1.3 Scope Discrimination: Viewing vs. Processing

Drawing upon the ARGOS access-control model, this specification recognizes that relational evaluation entails two distinct actions: *viewing* data and *processing* data. A column referenced in a `SELECT` clause crosses the execution boundary into the consumer's view. Conversely, a column referenced inside a `WHERE`, `JOIN`, or `HAVING` predicate is processed internally by the engine to filter records, but may never be exposed to the user. `sql-rdf` models this boundary normatively via explicit scoping properties (`sql:ViewScope` and `sql:ProcessScope`), allowing semantic graphs to guard against side-channel exfiltration while supporting query optimization.

### 1.4 Fail-Closed Execution and Cryptographic Determinism

In the open Semantic Web, we operate under the Open-World Assumption (OWA): the absence of a triple merely implies that an assertion is unknown. However, database operations must be safe. A query missing a mandatory predicate cannot be assumed benign; an unrecognized token cannot be ignored.

`sql-rdf` mandates a **Fail-Closed** execution posture. Conforming systems MUST validate graph ASTs against strict, closed-world SHACL shapes prior to admission. An admitted AST produces an immutable, content-addressable BLAKE3 query hash:

$$\mathbf{H}_{\text{query}} = \operatorname{BLAKE3}\left(\operatorname{Canon}(G_{\text{AST}}) \mathbin{\Vert} \mathbf{P}_{\text{params}}\right)$$

> **Harmonization note (2026-10-22, SQLRDF-18):** the full P28-SIL license form of this
> hash (LICENSE-P28-SIL.md §1.5) carries a third term,
> $\oint_{\partial \Omega} \omega_{\text{context}}$ — the **deployment epoch**: an
> immutable, deployment-scoped `u64` epoch identifier assigned once at substrate
> initialization, not ambient hardware state. The two-term formula above is the
> $\omega_{\text{context}} = 0$ (single-deployment) special case; the epoch term is
> **reserved** and zero-valued in single-deployment mode. Within a deployment the
> epoch is constant, so receipts stay deterministic and replayable; across
> deployments receipts are domain-separated. Conforming implementations MAY ignore
> the term while it is reserved.

This receipt certifies that the state transition $\Delta S_{\text{admitted}}$ conforms strictly to cryptographic resource leases $\mathbf{\Phi}_{\text{lease}}$:

$$\Delta S_{\text{admitted}} + \mathbf{\Phi}_{\text{lease}} \equiv \mathbf{R}_{\text{receipt}} \pmod{\mathbf{\Sigma}_{\text{PQC}}}$$

---

## 2. Conformance & Notation

The key words **MUST**, **MUST NOT**, **REQUIRED**, **SHALL**, **SHALL NOT**, **SHOULD**, **SHOULD NOT**, **RECOMMENDED**, **NOT RECOMMENDED**, **MAY**, and **OPTIONAL** in this document are to be interpreted as described in BCP 14 (RFC 2119, RFC 8174).

* **Namespace IRI:** `http://graphlaw.org/sql#`
* **Normative Prefix:** `sql:`

---

## 3. The `sql-rdf` Vocabulary Specification

### 3.1 Taxonomy of Statement Classes

Every relational command is modeled as an instance of `sql:Statement`, which descends from the root abstract class `sql:ASTNode`. The taxonomy incorporates thirty-five statement alternatives derived directly from the DuckDB 2.0.0-dev PEG grammar (`common.gram`, commit `b6013f7aa2`).

```turtle
@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .
@prefix sql:  <http://graphlaw.org/sql#> .

# Root Classes
sql:ASTNode a rdfs:Class ;
    rdfs:label "AST Node" ;
    rdfs:comment "Abstract superclass of all SQL Abstract Syntax Tree elements." .

sql:Statement a rdfs:Class ;
    rdfs:subClassOf sql:ASTNode ;
    rdfs:label "SQL Statement" ;
    rdfs:comment "Top-level relational statement capable of compilation and execution." .

# Major Statement Families
sql:DataQueryStatement a rdfs:Class ; rdfs:subClassOf sql:Statement .
sql:DataManipulationStatement a rdfs:Class ; rdfs:subClassOf sql:Statement .
sql:DataDefinitionStatement a rdfs:Class ; rdfs:subClassOf sql:Statement .
sql:TransactionStatement a rdfs:Class ; rdfs:subClassOf sql:Statement .
sql:SessionStatement a rdfs:Class ; rdfs:subClassOf sql:Statement .
sql:ExtensionStatement a rdfs:Class ; rdfs:subClassOf sql:Statement .
```

### 3.2 Normative Statement Inventory & Engine Execution Status

Conforming implementations **MUST** recognize all 35 statement classes (the 35 `SQL_STATEMENTS` entries of `ggen/sql-dialect/sql_statement_kinds.rs`, re-derived with `grep -c '^    ("[A-Za-z]*Statement",' ggen/sql-dialect/sql_statement_kinds.rs` = 35). The compiler (`src/sql_ast.rs`) does not reproduce full SQL semantics for most of them. Per-class behavior is one of: compiles-with-semantics, expression form (rendered from nested `sql:*` nodes, tried first at `compile_command` :3511) falling back to a **fixed template** with placeholder-only substitution, or refused. Two classes (`ConnectStatement`, `DisconnectStatement`) are refused with REFUSAL-02 at `compile_statement_arm` (:2075); the other 33 compile and are sent to `frozen-duckdb`. A compiled template is not evidence that the engine performs the class's full semantics. `PivotStatement`, `UnpivotStatement` and `SetOperationStatement` have compile arms (:2090-2096) but are not among the 35 inventory classes. Line numbers are `src/sql_ast.rs` as of this edit.

| Statement Class IRI | Classification | DuckDB 2.0.0-dev PEG Rule | Execution Status & Behavior |
| --- | --- | --- | --- |
| `sql:SelectStatement` | `sql:DataQueryStatement` | `SelectStatement` | Compiles with semantics (`extract_select_statement`, :2071) to parameterized DQL. |
| `sql:InsertStatement` | `sql:DataManipulationStatement` | `InsertStatement` | Compiles with semantics (:3547): `INSERT INTO t (cols) VALUES (vals)` from paired `assignColumn`/`assignValue`; zero or mismatched pairs refuse REFUSAL-01. No expression form. |
| `sql:UpdateStatement` | `sql:DataManipulationStatement` | `UpdateStatement` | Compiles with semantics (:3567): `UPDATE t SET c = v[, ...] WHERE wc = wv`; missing `whereColumn` or `whereValue` refuses REFUSAL-05 (:3527). No expression form. |
| `sql:DeleteStatement` | `sql:DataManipulationStatement` | `DeleteStatement` | Compiles with semantics (:3597): `DELETE FROM t WHERE wc = wv`; missing where refuses REFUSAL-05 (:3527), so the bare `DELETE FROM t` branch (:3606) is unreachable. |
| `sql:MergeIntoStatement` | `sql:DataManipulationStatement` | `MergeIntoStatement` | Compiles with semantics only when `sql:usingSource` is present (`compile_merge`, :2080-2086). Otherwise fixed template (:3641): `MERGE INTO t USING (SELECT v AS c) s ON t.c = s.c WHEN MATCHED THEN UPDATE SET c = s.c`. |
| `sql:CreateStatement` | `sql:DataDefinitionStatement` | `CreateStatement` | Expression form with `sql:tableDefinition` (:2968, column list and types); otherwise fixed template `CREATE TABLE t (c INTEGER)` (:3609). |
| `sql:AlterStatement` | `sql:DataDefinitionStatement` | `AlterStatement` | Expression form with `sql:alterAction` (:2999); otherwise fixed template `ALTER TABLE t ADD COLUMN c INTEGER` (:3615). |
| `sql:DropStatement` | `sql:DataDefinitionStatement` | `DropStatement` | Expression form with `sql:dropTarget` (:2984, `IF EXISTS` optional); otherwise fixed template `DROP TABLE IF EXISTS t` (:3614). |
| `sql:TruncateStatement` | `sql:DataDefinitionStatement` | `TruncateStatement` | Expression form with `sql:truncateTarget` (:3008); otherwise fixed template `TRUNCATE t` (:3620). |
| `sql:CommentStatement` | `sql:DataDefinitionStatement` | `CommentStatement` | Expression form with `sql:comment` (:3022); otherwise fixed template `COMMENT ON TABLE t IS v` (:3678). |
| `sql:CopyStatement` | `sql:DataManipulationStatement` | `CopyStatement` | Expression form with `sql:copyOperation` (:3046, CSV/PARQUET/JSON, caller path); otherwise fixed template `COPY t TO '/tmp/graphlaw-rdf-t.csv' (FORMAT CSV)` (:3627). |
| `sql:ExportStatement` | `sql:SessionStatement` | `ExportStatement` | Expression form with an export target (:3066); otherwise fixed template `EXPORT DATABASE '/tmp/graphlaw-rdf-export-n'` (:3631). |
| `sql:ImportStatement` | `sql:SessionStatement` | `ImportStatement` | Expression form (:3075); otherwise fixed multi-statement template that ATTACHes a scratch DB, exports, and re-imports (:3635-3640), not an import of caller data. |
| `sql:PrepareStatement` | `sql:SessionStatement` | `PrepareStatement` | Expression form (:3084); otherwise fixed template `PREPARE n AS SELECT v` (:3662). |
| `sql:ExecuteStatement` | `sql:SessionStatement` | `ExecuteStatement` | Expression form (:3095); otherwise fixed template `PREPARE n AS SELECT v; EXECUTE n` (:3667). The prepare is part of the same compiled text. |
| `sql:DeallocateStatement` | `sql:SessionStatement` | `DeallocateStatement` | Expression form (:3102); otherwise fixed template `PREPARE n AS SELECT 1; DEALLOCATE n` (:3673). |
| `sql:ExplainStatement` | `sql:SessionStatement` | `ExplainStatement` | Expression form (:3109); otherwise fixed template `EXPLAIN SELECT c FROM t` (:3622). |
| `sql:VacuumStatement` | `sql:SessionStatement` | `VacuumStatement` | Fixed template `VACUUM`, no inputs (:3649). |
| `sql:AnalyzeStatement` | `sql:SessionStatement` | `AnalyzeStatement` | Expression form with `sql:analyzeTarget` (:3015); otherwise fixed template `ANALYZE t` (:3621). |
| `sql:CheckpointStatement` | `sql:SessionStatement` | `CheckpointStatement` | Fixed template `CHECKPOINT`, no inputs (:3650). |
| `sql:CallStatement` | `sql:SessionStatement` | `CallStatement` | Expression form (:3116); otherwise fixed template `CALL t()` with no arguments (:3661). |
| `sql:PragmaStatement` | `sql:SessionStatement` | `PragmaStatement` | Expression form (:3134); otherwise fixed template `PRAGMA t` (:3660). |
| `sql:SetStatement` | `sql:SessionStatement` | `SetStatement` | Expression form (:3141); otherwise fixed template `SET t = v` (:3654). |
| `sql:ResetStatement` | `sql:SessionStatement` | `ResetStatement` | Expression form with `sql:resetTarget` (:3152); otherwise fixed template `RESET t` (:3659). |
| `sql:TransactionStatement` | `sql:TransactionStatement` | `TransactionStatement` | Expression form (:3159) maps `sql:transactionAction` to `BEGIN`, `COMMIT`, or `ROLLBACK` (absent action defaults to `BEGIN`). The fixed-template fallback (:3651) emits only `BEGIN`, so COMMIT/ROLLBACK are unreachable there. COMMIT/ROLLBACK without an active BEGIN surface the engine error at execution. |
| `sql:LoadStatement` | `sql:ExtensionStatement` | `LoadStatement` | Expression form (:3177); otherwise fixed template `LOAD n` (:3683). |
| `sql:InstallStatement` | `sql:ExtensionStatement` | `InstallStatement` | Expression form (:3184, optional `FROM path`); otherwise fixed template `INSTALL n FROM v` (:3684). |
| `sql:UpdateExtensionsStatement` | `sql:ExtensionStatement` | `UpdateExtensionsStatement` | Fixed template `UPDATE EXTENSIONS`, no inputs (:3653). |
| `sql:ExtensionRepositoryStatement` | `sql:ExtensionStatement` | `ExtensionRepositoryStatement` | Expression form (:3222); otherwise fixed template `SET allow_extension_repositories='allowed'; CREATE OR REPLACE EXTENSION REPOSITORY ...` (:3698). |
| `sql:ExternalResourceStatement` | `sql:SessionStatement` | `ExternalResourceStatement` | Fixed template `SHOW EXTERNAL RESOURCES`, no inputs (:3652); it lists resources and does not manage credentials or endpoints. |
| `sql:AttachStatement` | `sql:SessionStatement` | `AttachStatement` | Expression form with `sql:attachTarget` (:3195, caller path and alias); otherwise fixed template `ATTACH ':memory:' AS n` (:3689). |
| `sql:DetachStatement` | `sql:SessionStatement` | `DetachStatement` | Expression form (:3208); otherwise fixed template `ATTACH ':memory:' AS n; DETACH n` (:3694-3696). |
| `sql:UseStatement` | `sql:SessionStatement` | `UseStatement` | Expression form (:3215); otherwise fixed template `ATTACH ':memory:' AS n; USE n` (:3690-3692). |
| `sql:ConnectStatement` | `sql:SessionStatement` | `ConnectStatement` | **Refused, REFUSAL-02** at compile (:2075-2079, `UnimplementedStatement`); never reaches the engine. Illustrative text `CONNECT LOCAL is not yet implemented`; courts pin loose substrings `not yet implemented` / `no active CONNECT` at `tests/duckdb_statement_kinds.rs:123-124`. |
| `sql:DisconnectStatement` | `sql:SessionStatement` | `DisconnectStatement` | **Refused, REFUSAL-02** at compile (:2075-2079); same arm and same substring pin (`tests/duckdb_statement_kinds.rs:123-124`). |

### 3.3 Syntactic Clauses and Scoped Expressions

Statement nodes link to their constituent syntactic clauses via functional subproperties of `sql:hasClause`. To enforce sequence without resorting to brittle blank-node chains, clauses containing ordered expressions **MUST** employ standard `rdf:List` collections.

```turtle
# Clause Relations
sql:hasClause a rdf:Property ;
    rdfs:domain sql:Statement ;
    rdfs:range sql:ASTNode .

sql:select a rdf:Property ;
    rdfs:subPropertyOf sql:hasClause ;
    rdfs:domain sql:SelectStatement ;
    rdfs:range rdf:List ;
    rdfs:comment "Ordered projection list evaluated under sql:ViewScope." .

sql:from a rdf:Property ;
    rdfs:subPropertyOf sql:hasClause ;
    rdfs:domain sql:Statement ;
    rdfs:range rdf:List ;
    rdfs:comment "List of data sources, joins, or table-valued functions." .

sql:where a rdf:Property ;
    rdfs:subPropertyOf sql:hasClause ;
    rdfs:domain sql:Statement ;
    rdfs:range sql:Expression ;
    rdfs:comment "Filtering expression evaluated under sql:ProcessScope." .

sql:groupBy a rdf:Property ;
    rdfs:subPropertyOf sql:hasClause ;
    rdfs:domain sql:SelectStatement ;
    rdfs:range rdf:List .

sql:having a rdf:Property ;
    rdfs:subPropertyOf sql:hasClause ;
    rdfs:domain sql:SelectStatement ;
    rdfs:range sql:Expression .

sql:orderBy a rdf:Property ;
    rdfs:subPropertyOf sql:hasClause ;
    rdfs:domain sql:SelectStatement ;
    rdfs:range rdf:List .

sql:limit a rdf:Property ;
    rdfs:subPropertyOf sql:hasClause ;
    rdfs:domain sql:SelectStatement ;
    rdfs:range xsd:integer .

sql:offset a rdf:Property ;
    rdfs:subPropertyOf sql:hasClause ;
    rdfs:domain sql:SelectStatement ;
    rdfs:range xsd:integer .

# Scoping Properties
sql:Scope a rdfs:Class .
sql:ViewScope a sql:Scope ;
    rdfs:comment "Scope for terms exposed directly in query outputs." .
sql:ProcessScope a sql:Scope ;
    rdfs:comment "Scope for terms evaluated internally in predicates or joins." .

sql:scope a rdf:Property ;
    rdfs:domain sql:ASTNode ;
    rdfs:range sql:Scope .
```

---

## 4. Closed-World Validation: Normative SHACL Shapes

To guarantee deterministic execution and reject malformed syntax trees prior to engine evaluation, an implementation **MUST** validate all graphs against the SHACL shapes defined in `ontologies/sql-ast.ttl`.

```turtle
@prefix sh:  <http://www.w3.org/ns/shacl#> .
@prefix sql: <http://graphlaw.org/sql#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

# Statement Invariant Shape
sql:StatementBaseShape a sh:NodeShape ;
    sh:targetClass sql:Statement ;
    sh:property [
        sh:path sql:statementIndex ;
        sh:datatype xsd:integer ;
        sh:minCount 1 ;
        sh:maxCount 1 ;
        sh:severity sh:Violation ;
        sh:message "Every statement MUST contain an integer execution sequence index." ;
    ] .

# Select Statement Shape
sql:SelectStatementShape a sh:NodeShape ;
    sh:targetClass sql:SelectStatement ;
    sh:property [
        sh:path sql:select ;
        sh:minCount 1 ;
        sh:maxCount 1 ;
        sh:node sql:OrderedListShape ;
        sh:severity sh:Violation ;
        sh:message "A SelectStatement MUST contain exactly one projection list." ;
    ] ;
    sh:property [
        sh:path sql:from ;
        sh:maxCount 1 ;
        sh:node sql:OrderedListShape ;
        sh:severity sh:Violation ;
    ] ;
    sh:property [
        sh:path sql:where ;
        sh:maxCount 1 ;
        sh:class sql:Expression ;
        sh:severity sh:Violation ;
    ] .

# Binary Expression Shape
sql:BinaryExpressionShape a sh:NodeShape ;
    sh:targetClass sql:BinaryExpression ;
    sh:property [
        sh:path sql:left ;
        sh:minCount 1 ;
        sh:maxCount 1 ;
        sh:class sql:ASTNode ;
        sh:severity sh:Violation ;
    ] ;
    sh:property [
        sh:path sql:operator ;
        sh:minCount 1 ;
        sh:maxCount 1 ;
        sh:datatype xsd:string ;
        sh:in ( "=" "!=" "<" "<=" ">" ">=" "AND" "OR" "+" "-" "*" "/" "%" "LIKE" "ILIKE" ) ;
        sh:severity sh:Violation ;
        sh:message "Expression operator MUST be an approved comparison, logical, or arithmetic token." ;
    ] ;
    sh:property [
        sh:path sql:right ;
        sh:minCount 1 ;
        sh:maxCount 1 ;
        sh:class sql:ASTNode ;
        sh:severity sh:Violation ;
    ] .

# Ordered Collection Shape
sql:OrderedListShape a sh:NodeShape ;
    sh:property [
        sh:path rdf:first ;
        sh:minCount 1 ;
        sh:maxCount 1 ;
        sh:severity sh:Violation ;
    ] ;
    sh:property [
        sh:path rdf:rest ;
        sh:minCount 1 ;
        sh:maxCount 1 ;
        sh:severity sh:Violation ;
    ] .
```

---

## 5. Formal Typed Refusal Taxonomy

When an incoming graph violates syntactic constraints, requests an unexecutable operation, or exceeds environment isolation boundaries, the implementation **MUST NOT** crash or raise generic database exceptions. Instead, it **MUST** emit a structured, typed refusal adhering to `docs/refusals.md`.

| Refusal Code | Category Identifier | Normative Trigger Condition | Recovery / Remediation |
| --- | --- | --- | --- |
| `REFUSAL-01` | `MalformedAstRefusal` | Node fails validation against shapes in `ontologies/sql-ast.ttl`. | Graph returned to sender with SHACL validation report details. |
| `REFUSAL-02` | `UnimplementedStatementRefusal` | Node represents a recognized statement that the engine refuses (`ConnectStatement`, `DisconnectStatement`). | Operation rejected; recorded as a witnessed engine refusal. |
| `REFUSAL-03` | `ScopeIntegrityRefusal` | Term violates operational scope boundaries (e.g., aggregate placed inside `WHERE`). | Compilation rejected; sender must re-scope expression. |
| `REFUSAL-04` | `CapabilityRefusal` | Builtin SQL eval was given a reader that is not document-backed. The wasm module still admits and compiles SQL-in-RDF through `compile_turtle`. | Supply the admitted Turtle document (`query_document_turtle`) and compile with `compile_turtle`. |

---

## 6. Verification and Implementation Invariants

### 6.1 The Chicago (Classicist) Testing Doctrine

Conforming implementations of `sql-rdf` **MUST** be verified according to the **Chicago School of Test-Driven Development**:

1. **Zero Test Doubles:** Execution courts **MUST NOT** employ mocks, fakes, or simulated engine drivers. All tests must execute against real, in-memory `frozen-duckdb` instances.
2. **Anti-Vacuity Guarantees:** Test courts **MUST** enforce anti-vacuity mutation checks. Any test suite that passes in the presence of inverted operators or mutated data tables is non-conforming.
3. **Total Statement Coverage:** All 33 admitted statement types must execute to completion on dedicated connections, verifying engine state changes or valid result sets.

### 6.2 Certified Built-in Extensions

The runtime environment **MUST** certify that built-in engine extensions answer verification queries directly through the generated AST bindings:

| Extension Name | Catalog Status | Operational Verification Test | Certified Result |
| --- | --- | --- | --- |
| `core_functions` | Installed & Loaded | `SELECT list_sum([1, 2, 3])` | Returned integer `6` |
| `icu` | Installed & Loaded | `SELECT CASE WHEN count(*) > 0 THEN 1 ELSE 0 END FROM icu_calendar_names()` | Returned integer `1` |
| `json` | Installed & Loaded | `SELECT json_extract('{"a": 1}', '$.a')::INTEGER` | Returned integer `1` |
| `parquet` | Installed & Loaded | `COPY (...) TO 'surface.parquet'; SELECT count(*) FROM read_parquet(...)` | Returned integer `1` |
| `tpch` | Installed | `CALL dbgen(sf = 0.01); SELECT count(*) FROM nation` | Returned integer `25` (courted at `tests/duckdb_statement_kinds.rs:515-516` (fn `section6_2_certified_checks_run_through_compiled_ast_graphs`), count pinned at `:646`; supersedes earlier `sf = 0` wording) |

---

## 7. Concrete Example: Analytical Upsert Operation

To demonstrate end-to-end compilation, the following complete Turtle graph models an analytical upsert (`MERGE INTO`), joining a staged invoice aggregation subquery with an operational sales ledger.

```turtle
@prefix rdf:  <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix sql:  <http://graphlaw.org/sql#> .
@prefix xsd:  <http://www.w3.org/2001/XMLSchema#> .

_:mergeStatement a sql:MergeIntoStatement ;
    sql:statementIndex 1 ;
    sql:targetTable [
        a sql:TableIdentifier ;
        sql:schemaName "main" ;
        sql:tableName "regional_sales"
    ] ;
    sql:usingSource [
        a sql:SelectStatement ;
        sql:statementIndex 1 ;
        sql:select (
            [ a sql:ColumnIdentifier ;
              sql:columnName "region_id" ;
              sql:scope sql:ViewScope ]
            [ a sql:FunctionExpression ;
              sql:functionName "sum" ;
              sql:arguments ( [ a sql:ColumnIdentifier ; sql:columnName "amount" ; sql:scope sql:ProcessScope ] ) ;
              sql:alias "total_invoiced" ;
              sql:scope sql:ViewScope ]
        ) ;
        sql:from (
            [ a sql:TableIdentifier ;
              sql:schemaName "staging" ;
              sql:tableName "invoices" ]
        ) ;
        sql:where [
            a sql:BinaryExpression ;
            sql:left [ a sql:ColumnIdentifier ; sql:columnName "status" ; sql:scope sql:ProcessScope ] ;
            sql:operator "=" ;
            sql:right [ a sql:LiteralExpression ; sql:value "SETTLED" ; sql:datatype xsd:string ]
        ] ;
        sql:groupBy (
            [ a sql:ColumnIdentifier ; sql:columnName "region_id" ; sql:scope sql:ProcessScope ]
        )
    ] ;
    sql:mergeOn [
        a sql:BinaryExpression ;
        sql:left [ a sql:ColumnIdentifier ; sql:qualifier "main.regional_sales" ; sql:columnName "region_id" ; sql:scope sql:ProcessScope ] ;
        sql:operator "=" ;
        sql:right [ a sql:ColumnIdentifier ; sql:qualifier "src" ; sql:columnName "region_id" ; sql:scope sql:ProcessScope ]
    ] ;
    sql:whenMatched [
        a sql:MergeUpdateAction ;
        sql:setAssignments (
            [ a sql:Assignment ;
              sql:targetColumn "revenue" ;
              sql:valueExpression [
                  a sql:BinaryExpression ;
                  sql:left [ a sql:ColumnIdentifier ; sql:qualifier "main.regional_sales" ; sql:columnName "revenue" ; sql:scope sql:ProcessScope ] ;
                  sql:operator "+" ;
                  sql:right [ a sql:ColumnIdentifier ; sql:qualifier "src" ; sql:columnName "total_invoiced" ; sql:scope sql:ProcessScope ]
              ]
            ]
        )
    ] .
```

### 7.1 Target Parameterized SQL Projection

The AST compiler converts the graph into safe, parameterized SQL with no intermediate string concatenation:

```sql
MERGE INTO main.regional_sales
USING (
    SELECT region_id, sum(amount) AS total_invoiced
    FROM staging.invoices
    WHERE status = $1
    GROUP BY region_id
) AS src
ON main.regional_sales.region_id = src.region_id
WHEN MATCHED THEN UPDATE SET revenue = (main.regional_sales.revenue + src.total_invoiced);
```

* **Extracted Parameter Buffer:** `[$1 = "SETTLED"^^xsd:string]`
* **Receipt Determinism:** Produces an immutable BLAKE3 query hash binding the canonical graph and extracted literal buffer.

---

## 8. Epilogue: On the Future of Web Intelligence

The integration of relational engines and Semantic Web graphs is not a mere syntactic exercise; it is an architectural necessity. As artificial agents and autonomous software components increasingly mediate human affairs, we cannot rely on stochastic text generation to execute commands across critical relational datastores. By insisting that every query be an immutable graph, every shape be statically verified, and every state mutation be cryptographically provable, we ensure that the Web remains open, safe, and universally intelligible.
