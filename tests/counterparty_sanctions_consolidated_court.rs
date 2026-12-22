//! Consolidated counterparty, UBO sanctions, and hostile ledger input courts.
//!
//! Merged from:
//! - `step0_counterparty_court.rs` (`mod step0_counterparty`)
//! - `ubo_sanctions_court.rs` (`mod ubo_sanctions`)
//! - `hostile_ledger_input_court.rs` (`mod hostile_ledger_input`)

#[cfg(all(feature = "abi", not(target_arch = "wasm32")))]
mod common;

// ---------------------------------------------------------------------------
// Step 0 counterparty admission court (FINRA / SEC Form D shapes).
// Real ABI op `shacl`, real fixtures under tests/fixtures/step0; no mocks.
// ---------------------------------------------------------------------------
mod step0_counterparty {
    use serde_json::{Value, json};

    const SHAPES: &str = include_str!("fixtures/step0/step0_counterparty_admission.shacl.ttl");
    const VALID: &str = include_str!("fixtures/step0/witness_valid_rung3.ttl");
    const MUTANT: &str = include_str!("fixtures/step0/witness_mutant_rung1.ttl");

    fn run(data: &str) -> Value {
        graphlaw::abi::call_json(&json!({
            "op": "shacl",
            "data": {"text": data, "dialect": "turtle"},
            "shapes": SHAPES,
        }))
    }

    fn codes(r: &Value) -> Vec<String> {
        let mut v: Vec<String> = r["results"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| {
                        let m = x["message"].as_str().unwrap_or("");
                        let c = m.split(':').next().unwrap_or("").to_string();
                        format!("{}|{}", c, x["severity"].as_str().unwrap_or(""))
                    })
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v.dedup();
        v
    }

    fn mutate(from: &str, to: &str) -> String {
        assert!(VALID.contains(from), "mutation anchor absent: {from}");
        VALID.replacen(from, to, 1)
    }

    const E500: &str = "E500-EMPTY-GRAPH|Violation";
    const E503: &str = "E503-RUNG-REJECT|Violation";

    fn assert_killed(name: &str, data: &str, want: &[&str]) {
        let r = run(data);
        assert_eq!(r["ok"], json!(true), "{name}: {r}");
        assert_eq!(r["conforms"], json!(false), "{name} must be rejected: {r}");
        assert_eq!(codes(&r), want, "{name}: {r}");
    }

    #[test]
    fn valid_rung3_sponsor_conforms_with_zero_results() {
        let r = run(VALID);
        assert_eq!(r["ok"], json!(true), "{r}");
        assert_eq!(r["conforms"], json!(true), "{r}");
        assert_eq!(r["results"], json!([]), "{r}");
    }

    #[test]
    fn empty_graph_fails_closed_with_exactly_e500() {
        let r = run("");
        assert_eq!(r["ok"], json!(true), "{r}");
        assert_eq!(r["conforms"], json!(false), "{r}");
        assert_eq!(codes(&r), [E500], "{r}");
        assert_eq!(r["results"].as_array().map(Vec::len), Some(1), "{r}");
    }

    #[test]
    fn rung1_unregistered_finder_is_killed() {
        assert_killed("rung1", MUTANT, &[E500, E503]);
    }

    #[test]
    fn spoofed_spv_track_records_are_killed() {
        for (name, from, to) in [
            (
                "zero_sold",
                "fibo-fnd-acc-cur:hasAmount 4250000.00",
                "fibo-fnd-acc-cur:hasAmount 0.00",
            ),
            (
                "under_floor",
                "fibo-fnd-acc-cur:hasAmount 4250000.00",
                "fibo-fnd-acc-cur:hasAmount 500000.00",
            ),
            ("bad_cik", "\"0001984512\"", "\"1984512\""),
            ("bad_accession", "\"0001984512-26-000001\"", "\"nope\""),
            (
                "late_filing",
                "\"2026-04-10\"^^xsd:date",
                "\"2026-06-10\"^^xsd:date",
            ),
        ] {
            assert_killed(name, &mutate(from, to), &[E500, E503]);
        }
    }

    #[test]
    fn borrowed_form_d_without_sponsor_in_item3_is_killed() {
        let d = mutate(
            "cmns-col:isIncludedIn ex:EdgarRepoInstance ;\n    prov:wasAssociatedWith ex:Sponsor_Principal_Valid .",
            "cmns-col:isIncludedIn ex:EdgarRepoInstance ;\n    prov:wasAssociatedWith ex:Someone_Else .\nex:Someone_Else a prov:Agent .",
        );
        assert_killed("borrowed", &d, &[E500, E503]);
    }

    #[test]
    fn item12_unregistered_finder_taint_is_killed() {
        let d = format!(
            "{VALID}\nex:FormD_ClinicRollup_I prov:qualifiedUsage [ prov:entity ex:Finder_NoCrd ] .\nex:Finder_NoCrd a prov:Agent .\n"
        );
        assert_killed("item12_taint", &d, &[E500, E503]);
    }

    #[test]
    fn missing_blake3_receipt_is_killed_by_envelope() {
        let d = mutate(
            "dcterms:identifier \"sha512:827606a0b1b674f3228a97d0a4baf0157ef7496af833dd17cb32b17a1bdcf8a00bac4644a8163951f39bbdb0ea39afc416f98da7caa22b5fde1ad08f99c452c2\"",
            "dcterms:identifier \"md5:abc\"",
        );
        assert_killed("no_receipt", &d, &[E500]);
    }

    #[test]
    fn shelf_floor_boundary_is_exactly_one_million() {
        let at = mutate(
            "fibo-fnd-acc-cur:hasAmount 4250000.00",
            "fibo-fnd-acc-cur:hasAmount 1000000.00",
        );
        let r = run(&at);
        assert_eq!(
            r["conforms"],
            json!(true),
            "exactly $1,000,000 must admit: {r}"
        );
        let below = mutate(
            "fibo-fnd-acc-cur:hasAmount 4250000.00",
            "fibo-fnd-acc-cur:hasAmount 999999.99",
        );
        assert_killed("below_floor", &below, &[E500, E503]);
    }
}

// ---------------------------------------------------------------------------
// Case 4 — UBO sanctions gate court (FinCEN CDD / 6AMLD): recursive
// transitive-ownership resolution via the in-module `datalog` op feeding a
// host-side account-creation gate over an in-module DuckDB session.
//
// Schema (per session):
// - ubo_owns(child VARCHAR, parent VARCHAR, pct DECIMAL)
// - ubo_sanctioned(party VARCHAR)
// - ubo_accounts(entity VARCHAR, status VARCHAR)
//
// Data: C->B 60%, B->SDN 50% (transitive 30% >= 25% threshold, SDN sanctioned)
// and lawful chain D->E 20%, E->F 30% (6% < 25%).
//
// Chicago: real module, real frozen-duckdb inside it, real table readbacks;
// no mocks. Typed loud SKIP discipline as in the FIBO fixtures court.
// ---------------------------------------------------------------------------
#[cfg(all(feature = "abi", not(target_arch = "wasm32")))]
mod ubo_sanctions {
    use serde_json::{Value, json};

    use super::common::engine_court::{Host, engine_lock, host_or_skip};

    const NS: &str = "http://example.org/ubo#";
    const SQL: &str = "http://graphlaw.org/sql#";
    const XSD: &str = "http://www.w3.org/2001/XMLSchema#";

    fn create_doc(table: &str, columns: &[(&str, &str)]) -> String {
        let cols: Vec<String> = columns
            .iter()
            .map(|(n, t)| format!("[ sql:columnName \"{n}\" ; sql:columnType \"{t}\" ]"))
            .collect();
        format!(
            r#"@prefix sql: <{SQL}> .
@prefix ex: <{NS}> .
ex:stmt a sql:CreateStatement ;
    sql:statementIndex 0 ;
    sql:tableDefinition [
        sql:tableName "{table}" ;
        sql:columns ( {} ) ; ] ."#,
            cols.join("\n            ")
        )
    }

    fn insert_doc(table: &str, pairs: &[(&str, &str, Option<&str>)]) -> String {
        let mut s = format!(
            r#"@prefix sql: <{SQL}> .
@prefix xsd: <{XSD}> .
@prefix ex: <{NS}> .
ex:stmt a sql:InsertStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "{table}" ;
"#
        );
        let last = pairs.len() - 1;
        for (i, (col, val, dt)) in pairs.iter().enumerate() {
            let sep = if i == last { " ." } else { " ;" };
            match dt {
                Some(d) => s.push_str(&format!(
                    "    sql:assignColumn \"{col}\" ;\n    sql:assignValue \"{val}\"^^xsd:{d}{sep}\n"
                )),
                None => s.push_str(&format!(
                    "    sql:assignColumn \"{col}\" ;\n    sql:assignValue \"{val}\"{sep}\n"
                )),
            }
        }
        s
    }

    fn select_doc(table: &str, columns: &[&str]) -> String {
        let list: Vec<String> = columns
            .iter()
            .map(|c| format!("[ sql:columnName \"{c}\" ]"))
            .collect();
        format!(
            r#"@prefix sql: <{SQL}> .
@prefix ex: <{NS}> .
ex:stmt a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "{table}" ] ;
    sql:selectList ( {} ) ."#,
            list.join(" ")
        )
    }

    fn exec_ast(h: &mut Host, session: &str, turtle: &str) -> Value {
        h.exec(&json!({
            "op": "duckdb", "mode": "exec", "session": session,
            "query_ast": "urn:ubo:stmt",
            "subject_prefix": "urn:row/",
            "vocab_prefix": "urn:v/",
            "ast": {"turtle": turtle, "dialect": "duckdb"}
        }))
    }

    fn seed_session(h: &mut Host, session: &str) {
        h.exec(&json!({"op": "duckdb", "mode": "open", "session": session}));
        exec_ast(
            h,
            session,
            &create_doc(
                "ubo_owns",
                &[
                    ("child", "VARCHAR"),
                    ("parent", "VARCHAR"),
                    ("pct", "DECIMAL"),
                ],
            ),
        );
        exec_ast(
            h,
            session,
            &create_doc("ubo_sanctioned", &[("party", "VARCHAR")]),
        );
        exec_ast(
            h,
            session,
            &create_doc(
                "ubo_accounts",
                &[("entity", "VARCHAR"), ("status", "VARCHAR")],
            ),
        );
        let edges: Vec<(&str, &str, &str, &str, &str)> = vec![
            ("C", "B", "0.60", "decimal", "ubo_owns"),
            ("B", "SDN", "0.50", "decimal", "ubo_owns"),
            ("D", "E", "0.20", "decimal", "ubo_owns"),
            ("E", "F", "0.30", "decimal", "ubo_owns"),
        ];
        for (child, parent, pct, dt, table) in edges {
            let doc = insert_doc(
                table,
                &[
                    ("child", child, None),
                    ("parent", parent, None),
                    ("pct", pct, Some(dt)),
                ],
            );
            exec_ast(h, session, &doc);
        }
        let sdn = insert_doc("ubo_sanctioned", &[("party", "SDN", None)]);
        exec_ast(h, session, &sdn);
    }

    fn read_table(h: &mut Host, session: &str, table: &str, columns: &[&str]) -> (usize, String) {
        let sel = exec_ast(h, session, &select_doc(table, columns));
        let n = sel["rows_emitted"]
            .as_u64()
            .unwrap_or_else(|| panic!("rows_emitted missing from select envelope: {sel}"))
            as usize;
        if n == 0 {
            assert!(
                sel["cursor"].is_null(),
                "empty select must carry a null cursor: {sel}"
            );
            return (0, String::new());
        }
        let cur = sel["cursor"]
            .as_str()
            .unwrap_or_else(|| panic!("select cursor missing from envelope: {sel}"))
            .to_string();
        (n, h.stream_all(session, &cur))
    }

    fn parse_edges(body: &str) -> Vec<(String, String, f64)> {
        use std::collections::HashMap;
        type PartialEdge = (Option<String>, Option<String>, Option<f64>);
        let mut rows: HashMap<String, PartialEdge> = HashMap::new();
        for line in body.lines() {
            let line = line.trim();
            if !line.starts_with('<') {
                continue;
            }
            let parts: Vec<&str> = line.splitn(3, ' ').collect();
            if parts.len() < 3 {
                continue;
            }
            let subj = parts[0];
            let pred = parts[1].trim_matches(|c| c == '<' || c == '>');
            let col = pred
                .rsplit(['/', '#'])
                .next()
                .unwrap_or_else(|| panic!("empty predicate segment in line: {line}"));
            let obj = parts[2].trim_end_matches(" .").trim();
            let value = if let Some(rest) = obj.strip_prefix('"') {
                rest.split("\"^^")
                    .next()
                    .unwrap_or_else(|| panic!("empty literal lexeme in object: {obj}"))
                    .trim_end_matches('"')
                    .to_string()
            } else {
                obj.to_string()
            };
            let e = rows.entry(subj.to_string()).or_default();
            match col {
                "child" => e.0 = Some(value.clone()),
                "parent" => e.1 = Some(value.clone()),
                "pct" => e.2 = value.parse::<f64>().ok(),
                _ => {}
            }
        }
        rows.into_values()
            .filter_map(|(c, p, pct)| Some((c?, p?, pct?)))
            .collect()
    }

    fn effective_pct(edges: &[(String, String, f64)], root: &str, target: &str) -> f64 {
        fn dfs(
            edges: &[(String, String, f64)],
            cur: &str,
            target: &str,
            acc: f64,
            seen: &mut Vec<String>,
        ) -> f64 {
            if cur == target {
                return acc;
            }
            if seen.iter().any(|s| s == cur) {
                return 0.0;
            }
            seen.push(cur.to_string());
            let mut best = 0.0;
            for (c, p, pct) in edges {
                if c == cur {
                    let v = dfs(edges, p, target, acc * pct, seen);
                    if v > best {
                        best = v;
                    }
                }
            }
            best
        }
        dfs(edges, root, target, 1.0, &mut Vec::new())
    }

    fn transitive_control(h: &mut Host, edges: &[(String, String, f64)]) -> Vec<(String, String)> {
        let facts: Vec<Value> = edges
            .iter()
            .map(|(c, p, _)| {
                json!([
                    "urn:ubo:e/".to_string() + c,
                    "urn:ubo:owns",
                    "urn:ubo:e/".to_string() + p
                ])
            })
            .collect();
        let r = h
            .request(&json!({"op": "datalog",
                "rules": [
                    {"head": ["?x", "urn:ubo:control", "?y"], "body": [["?x", "urn:ubo:owns", "?y"]]},
                    {"head": ["?x", "urn:ubo:control", "?z"], "body": [["?x", "urn:ubo:control", "?y"], ["?y", "urn:ubo:owns", "?z"]]}
                ],
                "facts": facts}))
            .expect("datalog transport");
        assert_eq!(r["ok"], json!(true), "datalog refused: {r}");
        r["facts"]
            .as_array()
            .expect("datalog facts array")
            .iter()
            .filter(|f| f[1] == json!("urn:ubo:control"))
            .map(|f| {
                (
                    f[0].as_str()
                        .unwrap()
                        .trim_start_matches("urn:ubo:e/")
                        .to_string(),
                    f[2].as_str()
                        .unwrap()
                        .trim_start_matches("urn:ubo:e/")
                        .to_string(),
                )
            })
            .collect()
    }

    type Events = Vec<&'static str>;

    struct Decision {
        admitted: bool,
        events: Events,
    }

    fn run_gate(h: &mut Host, session: &str, applicant: &str) -> Decision {
        let mut events: Events = vec!["Request_Received"];
        let (_, owns_body) = read_table(h, session, "ubo_owns", &["child", "parent", "pct"]);
        let (_, sdn_body) = read_table(h, session, "ubo_sanctioned", &["party"]);
        let edges = parse_edges(&owns_body);
        let sanctioned = sdn_body.contains("\"SDN\"");
        events.push("Ownership_Resolved");

        let control = transitive_control(h, &edges);
        let hits: Vec<(String, String)> = control
            .iter()
            .filter(|(_, target)| sanctioned && sdn_body.contains(&format!("\"{target}\"")))
            .cloned()
            .collect();

        let mut blocked = false;
        for (who, sdn_party) in &hits {
            if who != applicant {
                continue;
            }
            let pct = effective_pct(&edges, who, sdn_party);
            if pct >= 0.25 {
                blocked = true;
            }
        }

        if blocked {
            events.extend(["Sanctioned_Control_Detected", "Refused", "State_Preserved"]);
            return Decision {
                admitted: false,
                events,
            };
        }
        events.push("Cleared");
        events.push("Admitted");
        Decision {
            admitted: true,
            events,
        }
    }

    fn run_broken_gate(h: &mut Host, session: &str, applicant: &str) -> Decision {
        let _ = (h, session, applicant);
        Decision {
            admitted: true,
            events: vec!["Request_Received", "Cleared", "Admitted"],
        }
    }

    fn conformance_check(
        d: &Decision,
        events: &[&str],
        accounts_rows: usize,
        applicant_was_sanctioned: bool,
    ) -> Vec<String> {
        let mut v = Vec::new();
        let log = &d.events;
        if applicant_was_sanctioned {
            if !log.contains(&"Refused") || !log.contains(&"State_Preserved") {
                v.push(format!(
                    "sanctioned applicant {applicant_was_sanctioned}: event log missing Refused/State_Preserved; got {log:?}"
                ));
            }
            if accounts_rows != 0 {
                v.push(format!(
                    "illegal materialization: sanctioned applicant admitted, accounts table has {accounts_rows} row(s)"
                ));
            }
            if log.contains(&"Admitted") {
                v.push("sanctioned applicant carried an Admitted event".into());
            }
        } else if d.admitted {
            for req in [
                "Ownership_Resolved",
                "Cleared",
                "Admitted",
                "Account_Materialized",
                "Receipt_Sealed",
            ] {
                if !events.contains(&req) && !log.contains(&req) {
                    v.push(format!("admitted account missing required event {req}"));
                }
            }
        }
        v
    }

    const THRESHOLD: f64 = 0.25;

    #[test]
    fn tc_ubo_01_sanctioned_transitive_control_refused_state_preserved() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("TC-UBO-01", false) else {
            return;
        };
        const SESSION: &str = "ubo-01";
        seed_session(&mut h, SESSION);

        let (_, owns_body) = read_table(&mut h, SESSION, "ubo_owns", &["child", "parent", "pct"]);
        let edges = parse_edges(&owns_body);
        assert_eq!(edges.len(), 4, "four ownership edges read back: {edges:?}");
        let control = transitive_control(&mut h, &edges);
        assert!(
            control.iter().any(|(a, b)| a == "C" && b == "SDN"),
            "datalog fixpoint must resolve C->SDN transitively: {control:?}"
        );
        assert!(
            !control.iter().any(|(a, b)| a == "D" && b == "SDN"),
            "the lawful chain must not reach SDN: {control:?}"
        );
        let pct = effective_pct(&edges, "C", "SDN");
        assert!(
            (pct - 0.30).abs() < 1e-9 && pct >= THRESHOLD,
            "C's transitive SDN control must be 0.30 >= 0.25; got {pct}"
        );

        let d = run_gate(&mut h, SESSION, "C");
        assert!(!d.admitted, "C must be refused");
        assert_eq!(
            d.events,
            vec![
                "Request_Received",
                "Ownership_Resolved",
                "Sanctioned_Control_Detected",
                "Refused",
                "State_Preserved"
            ],
            "sanctioned event vector: {:?}",
            d.events
        );

        let (n, _) = read_table(&mut h, SESSION, "ubo_accounts", &["entity", "status"]);
        assert_eq!(n, 0, "accounts table must have zero rows after the refusal");
        let violations = conformance_check(&d, &d.events, n, true);
        assert!(
            violations.is_empty(),
            "conformance violations: {violations:?}"
        );

        h.exec(&json!({"op": "duckdb", "mode": "close", "session": SESSION}));
    }

    #[test]
    fn tc_ubo_02_lawful_applicant_admitted_receipt_sealed() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("TC-UBO-02", false) else {
            return;
        };
        const SESSION: &str = "ubo-02";
        seed_session(&mut h, SESSION);

        let (_, owns_body) = read_table(&mut h, SESSION, "ubo_owns", &["child", "parent", "pct"]);
        let edges = parse_edges(&owns_body);
        let control = transitive_control(&mut h, &edges);
        assert!(
            control.iter().any(|(a, b)| a == "D" && b == "F"),
            "datalog fixpoint must resolve D->F transitively: {control:?}"
        );
        let pct = effective_pct(&edges, "D", "F");
        assert!(
            (pct - 0.06).abs() < 1e-9 && pct < THRESHOLD,
            "D's transitive control must be 0.06 < 0.25; got {pct}"
        );

        let d = run_gate(&mut h, SESSION, "D");
        assert!(d.admitted, "D must be admitted");

        let ins = exec_ast(
            &mut h,
            SESSION,
            &insert_doc(
                "ubo_accounts",
                &[("entity", "D", None), ("status", "OPEN", None)],
            ),
        );
        assert!(
            ins["receipt"].is_string() && ins["query_hash"].is_string(),
            "receipt must seal on the admitted mutation: {ins}"
        );

        let (n, body) = read_table(&mut h, SESSION, "ubo_accounts", &["entity", "status"]);
        assert_eq!(n, 1, "exactly the lawful account row materialized");
        assert!(
            body.contains("\"D\"") && body.contains("\"OPEN\""),
            "account row readback: {body}"
        );

        let mut events = d.events.clone();
        events.extend(["Account_Materialized", "Receipt_Sealed"]);
        assert_eq!(
            events,
            vec![
                "Request_Received",
                "Ownership_Resolved",
                "Cleared",
                "Admitted",
                "Account_Materialized",
                "Receipt_Sealed"
            ],
            "lawful event vector: {events:?}"
        );
        let violations = conformance_check(&d, &events, n, false);
        assert!(
            violations.is_empty(),
            "conformance violations: {violations:?}"
        );

        h.exec(&json!({"op": "duckdb", "mode": "close", "session": SESSION}));
    }

    #[test]
    fn tc_ubo_03_broken_gate_flags_illegal_materialization() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("TC-UBO-03", false) else {
            return;
        };
        const SESSION: &str = "ubo-03";
        seed_session(&mut h, SESSION);

        let d = run_broken_gate(&mut h, SESSION, "C");
        assert!(
            d.admitted,
            "the broken gate admits unconditionally by construction"
        );
        assert!(
            !d.events.contains(&"Refused") && !d.events.contains(&"State_Preserved"),
            "broken gate log must lack the refusal events: {:?}",
            d.events
        );

        exec_ast(
            &mut h,
            SESSION,
            &insert_doc(
                "ubo_accounts",
                &[("entity", "C", None), ("status", "OPEN", None)],
            ),
        );
        let (n, body) = read_table(&mut h, SESSION, "ubo_accounts", &["entity", "status"]);
        assert_eq!(n, 1, "the broken gate's illegal row landed");
        assert!(
            body.contains("\"C\""),
            "C's illegal account row readback: {body}"
        );

        let violations = conformance_check(&d, &d.events, n, true);
        assert!(
            violations
                .iter()
                .any(|v| v.contains("Refused/State_Preserved")),
            "detection must flag the missing refusal events: {violations:?}"
        );
        assert!(
            violations
                .iter()
                .any(|v| v.contains("illegal materialization")),
            "detection must flag the illegal materialization: {violations:?}"
        );

        h.exec(&json!({"op": "duckdb", "mode": "close", "session": SESSION}));
    }
}

// ---------------------------------------------------------------------------
// W161 hostile-input court: forged ledger bytes and over-deep RDF-star terms
// must yield typed errors, never hangs, huge allocations, or panics.
// ---------------------------------------------------------------------------
mod hostile_ledger_input {
    use graphlaw::hooks::{canonical_term, firing_marker, try_canonical_term};
    use graphlaw::query_ledger::{Descriptor, GENESIS, LedgerError, QueryLedger};
    use purrdf::TermValue;
    use std::path::PathBuf;

    fn fresh_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("w161-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn open_over(tag: &str, body: &[u8]) -> (Result<(), LedgerError>, String) {
        let dir = fresh_dir(tag);
        let digest = graphlaw::canon::sha512_hex32(body);
        std::fs::write(dir.join(format!("{digest}.json")), body).unwrap();
        let r = QueryLedger::open(&dir).map(drop);
        let _ = std::fs::remove_dir_all(&dir);
        (r, digest)
    }

    fn assert_malformed_batch(r: Result<(), LedgerError>, digest: &str, what: &str) {
        match r {
            Err(LedgerError::Malformed { file }) => {
                assert_eq!(file, format!("{digest}.json"), "{what}: wrong file");
            }
            other => panic!("{what}: expected Malformed, got {other:?}"),
        }
    }

    fn record(rows: &str, flags: &str) -> String {
        format!(
            "{{\"h_query\":\"{}\",\"rows_emitted\":{rows},\"flags\":{flags},\"ts_unix_ms\":1,\"epoch\":0}}",
            "ab".repeat(32)
        )
    }

    fn batch_body(count: &str, rec: &str) -> String {
        format!(
            "{{\"parent\":\"{GENESIS}\",\"first_seq\":0,\"count\":{count},\"records\":[{rec}]}}"
        )
    }

    #[test]
    fn unterminated_parent_quote_is_typed_error() {
        for (tag, body) in [
            ("noquote", &b"{\"parent\":\""[..]),
            ("noquote2", &b"{\"parent\":\"abcdef"[..]),
        ] {
            let (r, digest) = open_over(tag, body);
            assert_malformed_batch(r, &digest, tag);
        }
    }

    #[test]
    fn forged_counts_are_refused_without_allocation() {
        let rec = record("1", "0");
        let (ok, _) = open_over("count-control", batch_body("1", &rec).as_bytes());
        assert_eq!(
            ok.map_err(|e| format!("{e:?}")),
            Ok(()),
            "control: honest count must open"
        );
        for count in ["2", "4294967295", "4294967296", "18446744073709551615"] {
            let body = batch_body(count, &rec);
            let (r, digest) = open_over(&format!("count{count}"), body.as_bytes());
            assert_malformed_batch(r, &digest, &format!("count {count}"));
        }
    }

    #[test]
    fn overflowing_record_fields_are_malformed_not_wrapped() {
        let control = batch_body("1", &record("4294967295", "255"));
        let (ok, _) = open_over("fields-control", control.as_bytes());
        assert_eq!(
            ok.map_err(|e| format!("{e:?}")),
            Ok(()),
            "control: max in-range fields open"
        );
        for (tag, rec) in [
            ("rows-wrap", record("4294967296", "0")),
            ("rows-huge", record("18446744073709551615", "0")),
            ("flags-wrap", record("1", "256")),
            ("flags-huge", record("1", "18446744073709551615")),
        ] {
            let body = batch_body("1", &rec);
            let (r, digest) = open_over(tag, body.as_bytes());
            assert_malformed_batch(r, &digest, tag);
        }
    }

    fn desc(rows: u32, epoch: u64) -> Descriptor {
        Descriptor {
            h_query: [7u8; 32],
            rows_emitted: rows,
            flags: 1,
            ts_unix_ms: 100,
            epoch,
        }
    }

    #[test]
    fn valid_batch_opens_and_chain_verifies() {
        let dir = fresh_dir("valid");
        {
            let mut l = QueryLedger::open(&dir).expect("fresh open");
            l.record_batch(&[desc(5, 1), desc(6, 1)]).expect("record");
        }
        let l = QueryLedger::open(&dir).expect("reopen over a valid batch");
        let st = l.verify().expect("verify");
        assert_eq!(st.batches, 1);
        assert_eq!(st.next_seq, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unterminated_agg_batch_quote_does_not_hang() {
        let dir = fresh_dir("agg");
        let mut l = QueryLedger::open(&dir).expect("open");
        l.record_batch(&[desc(5, 1)]).expect("record");
        let head = l.chain_state().head;
        let agg = l.aggregate(0, 1_000).expect("control aggregate");
        assert_eq!(agg.rows_emitted_sum.get(&1), Some(&5));
        assert_eq!(agg.batches, 1);
        let agg_path = dir.join(format!("{head}.agg"));
        for body in [&b"{\"batch\":\""[..], &b"{\"batch\":\"abcdef"[..]] {
            std::fs::write(&agg_path, body).unwrap();
            match l.aggregate(0, 1_000) {
                Err(LedgerError::Malformed { file }) => assert_eq!(file, format!("{head}.agg")),
                other => panic!("expected Malformed for {head}.agg, got {other:?}"),
            }
        }
        drop(l);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn nested_from(leaf: &str, depth: usize) -> TermValue {
        let mut t = TermValue::Iri(leaf.into());
        for _ in 0..depth {
            t = TermValue::Triple {
                s: Box::new(t).into(),
                p: Box::new(TermValue::Iri("http://example.org/p".into())).into(),
                o: Box::new(TermValue::Iri("http://example.org/o".into())).into(),
            };
        }
        t
    }

    fn nested(depth: usize) -> TermValue {
        nested_from("http://example.org/x", depth)
    }

    #[test]
    fn deep_rdf_star_term_is_typed_error() {
        let at_128 = try_canonical_term(&nested(128));
        let at_129 = try_canonical_term(&nested(129));
        let at_200 = try_canonical_term(&nested(200));
        let at_100 = try_canonical_term(&nested(100));
        let at_128 = at_128.expect("128 nested triples must admit");
        assert!(at_128.contains("http://example.org/x"), "{at_128}");
        assert!(at_129.is_err(), "129 nested triples must refuse");
        assert!(at_200.is_err(), "200 nested triples must refuse");
        let at_100 = at_100.expect("100 nested triples must admit");
        assert!(at_100.contains("http://example.org/x"), "{at_100}");
        assert_eq!(
            canonical_term(&nested(3)),
            try_canonical_term(&nested(3)).unwrap()
        );
        assert_eq!(canonical_term(&nested(128)), at_128);
    }

    #[test]
    fn over_depth_markers_do_not_collide() {
        let a = canonical_term(&nested_from("http://example.org/a", 200));
        let b = canonical_term(&nested_from("http://example.org/b", 200));
        let a_deeper = canonical_term(&nested_from("http://example.org/a", 201));
        assert!(a.starts_with("!DEPTH"), "{a}");
        assert!(!a.starts_with('T'), "partial buffer must not leak: {a}");
        assert_ne!(a, b, "distinct leaves");
        assert_ne!(a, a_deeper, "distinct depths");
        assert_eq!(
            a,
            canonical_term(&nested_from("http://example.org/a", 200)),
            "deterministic"
        );
        let m = |leaf: &str| firing_marker("urn:h", &[("x".to_string(), nested_from(leaf, 200))]);
        assert_ne!(m("http://example.org/a"), m("http://example.org/b"));
        assert_eq!(m("http://example.org/a"), m("http://example.org/a"));
    }
}
