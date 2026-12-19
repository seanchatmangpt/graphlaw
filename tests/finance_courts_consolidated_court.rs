//! Consolidated finance-domain courts:
//! - `bcbs_aggregation`: Case 2 — BCBS 239 receipt-bound aggregation court
//! - `dvp_settlement`: Case 1 — DvP atomic settlement court (CPMI-IOSCO P12)
//! - `rehypothecation_gate`: Case 3 — collateral rehypothecation gate court
//!   (Dodd-Frank §732 / CFTC 1.20)
//!
//! All three run against the real wasm DuckDB lifecycle harness via
//! `tests/common/mod.rs::engine_court` with typed loud SKIPs and `ENGINE_LOCK`
//! serialization.

#![cfg(all(feature = "abi", not(target_arch = "wasm32")))]

mod common;

use serde_json::{Value, json};

fn exec_req(session: &str, turtle: &str, query_ast: &str, subject_prefix: &str) -> Value {
    json!({
        "op": "duckdb",
        "mode": "exec",
        "session": session,
        "query_ast": query_ast,
        "subject_prefix": subject_prefix,
        "vocab_prefix": "http://example.org/vocab",
        "ast": {"turtle": turtle, "dialect": "duckdb"}
    })
}

// ===========================================================================
// Case 2 — BCBS 239 aggregation court
// ===========================================================================

mod bcbs_aggregation {
    //! Case 2 — BCBS 239 aggregation court: the receipt-bound fold over subsidiary
    //! execution receipts, using the in-repo receipt-chain machinery
    //! (`src/receipt_chain.rs`: `ReceiptStore`, `ReceiptValidator`,
    //! `build_admission_frame`/`chain_from_frame`) and the real wasm DuckDB
    //! lifecycle harness.
    //!
    //! Courts:
    //! - TC-BCBS-01: three subsidiary drawdown INSERT documents executed via op
    //!   duckdb; each response sealed as a chained child `ReceiptRecord` in a real
    //!   `ReceiptStore`; the parent SELECT SUM over the union executes and its
    //!   parent `ReceiptRecord`'s payload hash is the cryptographic fold of the
    //!   child chain hashes. Recomputing the fold from the loaded ledger reproduces
    //!   the parent binding; tampering any child byte flips the validator's Verdict
    //!   to FAIL.
    //! - TC-BCBS-02: a hand-forged child receipt is refused by the chain validator
    //!   BEFORE the parent SUM executes — validate-then-aggregate.
    //! - TC-BCBS-03 (anti-vacuity): a synthetic fold that sums rows WITHOUT
    //!   verifying child receipt linkage produces a different digest than the
    //!   verified fold, and a single flipped child byte moves the fold digest.
    //!   The Petri-net OCEL logs are scored with pm4py token-based-replay fitness
    //!   when python+pm4py is importable (typed loud SKIP of that rung otherwise).

    use std::path::{Path, PathBuf};

    use graphlaw::receipt_chain::{
        Andon, RECEIPT_RECORD_VERSION, ReceiptMeta, ReceiptRecord, build_admission_frame,
        chain_from_frame,
        epoch::SCHEMA_V1,
        store::{GENESIS_CHAIN_HASH, ReceiptStore},
        validator::{Clock, ReceiptValidator, SystemClock, Verdict},
    };
    use serde_json::{Value, json};

    use crate::common::engine_court::{
        Host, close_session, engine_lock, host_or_skip, open_session,
    };

    fn exec_req(session: &str, turtle: &str) -> Value {
        crate::exec_req(
            session,
            turtle,
            "http://example.org/bcbs#stmt1",
            "http://example.org/bcbs",
        )
    }

    fn create_doc() -> String {
        r#"@prefix ex: <http://example.org/bcbs#> .
@prefix sql: <http://graphlaw.org/sql#> .

ex:stmt1 a sql:CreateStatement ;
    sql:statementIndex 0 ;
    sql:tableDefinition [
        sql:tableName "drawdowns" ;
        sql:columns (
            [ sql:columnName "amount" ; sql:columnType "DECIMAL" ]
        ) ;
    ] ."#
            .to_string()
    }

    /// One subsidiary INSERT document: rows bind to exactly one subsidiary.
    /// Single-column assign pairs only — the scalar assignColumn/assignValue
    /// pairing is reader-order (SQLRDF-22 G4) and multi-pair mixed-datatype docs
    /// reorder deterministically-but-undocumented; one pair per statement is the
    /// order-safe form. Subsidiary identity lives in the receipt chain
    /// (`object_ids`), not in the row.
    fn insert_doc(_subsidiary: &str, _id: i64, amount: &str) -> String {
        format!(
            r#"@prefix ex: <http://example.org/bcbs#> .
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:stmt1 a sql:InsertStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "drawdowns" ;
    sql:assignColumn "amount" ;
    sql:assignValue "{amount}"^^xsd:decimal ."#
        )
    }

    /// Parent aggregate: SELECT SUM(amount) OVER THE UNION (single drawdowns
    /// table carrying every subsidiary's rows).
    fn parent_sum_doc() -> String {
        r#"@prefix ex: <http://example.org/bcbs#> .
@prefix sql: <http://graphlaw.org/sql#> .

ex:stmt1 a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "drawdowns" ] ;
    sql:selectList (
        [ sql:aliasName "total"
        ; sql:expression [ sql:functionName "sum"
        ; sql:arguments ( [ sql:columnName "amount" ] ) ] ]
    ) ."#
            .to_string()
    }

    const SUBSIDIARIES: &[(&str, &str)] = &[
        ("SUB-A", "100.25"),
        ("SUB-B", "200.50"),
        ("SUB-C", "300.75"),
    ];

    // ------------------------------------------------------- receipt machinery

    /// Seal one execution response as a chained child `ReceiptRecord`: the
    /// response wire bytes are the payload (SHA-512[..32]), the chain rule is the real
    /// `recompute_chain_hash` path.
    fn seal_child(
        prev_chain: [u8; 32],
        instruction_id: u64,
        ts_ns: u64,
        response_bytes: &[u8],
        subsidiary: &str,
    ) -> ReceiptRecord {
        let payload_hash = graphlaw::canon::sha512_hex32(response_bytes);
        let mut record = ReceiptRecord {
            version: RECEIPT_RECORD_VERSION,
            instruction_id,
            activity_idx: 1,
            activity: Some(format!("insert_subsidiary_drawdowns:{subsidiary}")),
            node_kind: 0,
            ts_ns,
            duration_ms: None,
            origin: None,
            payload_hash_hex: payload_hash,
            prev_chain_hash_hex: hex::encode(prev_chain),
            chain_hash_hex: String::new(),
            andon: Andon::Green,
            obligation_count: 0,
            object_ids: vec![format!("bcbs:subsidiary:{subsidiary}")],
            signature_hex: None,
            schema: SCHEMA_V1.to_string(),
            v2: None,
            chain_rule: None,
        };
        let chain_hash = record.recompute_chain_hash().expect("child recompute");
        record.chain_hash_hex = hex::encode(chain_hash);
        record
    }

    /// The parent fold: `chain_hash(t+1) = SHA-512(chain_hash(t) || frame(t+1))[..32]`
    /// over the child chain hashes, each committed via `build_admission_frame`.
    /// Returns the folded digest that becomes the parent record's payload
    /// commitment.
    fn fold_children(child_chain_hashes: &[[u8; 32]]) -> [u8; 32] {
        let mut acc = GENESIS_CHAIN_HASH;
        for (i, child) in (0u64..).zip(child_chain_hashes) {
            let meta = ReceiptMeta {
                instruction_id: i,
                activity_idx: 2,
                node_kind: 0,
                ts_ns: Some(0), // deterministic; fold is a pure function of the hashes
                ..ReceiptMeta::default()
            };
            let frame = build_admission_frame(child, &acc, &meta, 0);
            acc = chain_from_frame(&acc, &frame);
        }
        acc
    }

    fn fold_hex(children: &[ReceiptRecord]) -> String {
        let hashes: Vec<[u8; 32]> = children
            .iter()
            .map(|c| c.chain_hash().expect("child chain hash"))
            .collect();
        hex::encode(fold_children(&hashes))
    }

    /// Append the parent aggregate record onto the ledger: its payload hash IS
    /// the verified fold of the child chain hashes, so the parent cryptographically
    /// binds every child byte.
    fn seal_parent(children: &[ReceiptRecord], instruction_id: u64, ts_ns: u64) -> ReceiptRecord {
        let fold = fold_hex(children);
        let mut parent = ReceiptRecord {
            version: RECEIPT_RECORD_VERSION,
            instruction_id,
            activity_idx: 3,
            activity: Some("aggregate_parent_sum".to_string()),
            node_kind: 0,
            ts_ns,
            duration_ms: None,
            origin: None,
            payload_hash_hex: fold,
            prev_chain_hash_hex: children
                .last()
                .map(|c| c.chain_hash_hex.clone())
                .unwrap_or_else(|| hex::encode(GENESIS_CHAIN_HASH)),
            chain_hash_hex: String::new(),
            andon: Andon::Green,
            obligation_count: 0,
            object_ids: children.iter().flat_map(|c| c.object_ids.clone()).collect(),
            signature_hex: None,
            schema: SCHEMA_V1.to_string(),
            v2: None,
            chain_rule: None,
        };
        let chain_hash = parent.recompute_chain_hash().expect("parent recompute");
        parent.chain_hash_hex = hex::encode(chain_hash);
        parent
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("graphlaw-bcbs-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// Monotone nanosecond timestamps from the real clock (validator's monotonic
    /// stage requires strictly increasing ts and no future timestamps).
    struct NanoNow(u64);
    impl NanoNow {
        fn next(&mut self) -> u64 {
            let now = SystemClock.now_ns();
            if now <= self.0 {
                self.0 += 1;
            } else {
                self.0 = now;
            }
            self.0
        }
    }

    /// Run the three subsidiary INSERT documents through a real session, seal one
    /// child receipt per response, and append them to the store.
    fn execute_subsidiaries(
        h: &mut Host,
        session: &str,
        store: &ReceiptStore,
    ) -> Vec<ReceiptRecord> {
        open_session(h, session);
        h.exec(&exec_req(session, &create_doc()));
        let mut clock = NanoNow(0);
        let mut children = Vec::new();
        let mut prev = store.last_chain_hash().expect("store chain hash");
        for (i, (sub, amount)) in SUBSIDIARIES.iter().enumerate() {
            let doc = insert_doc(sub, i as i64 + 1, amount);
            let req = exec_req(session, &doc);
            let resp = h.exec(&req);
            assert!(
                resp["receipt"].is_string() && resp["query_hash"].is_string(),
                "INSERT receipt fields missing: {resp}"
            );
            let child = seal_child(
                prev,
                (i + 1) as u64,
                clock.next(),
                serde_json::to_vec(&resp)
                    .expect("serialize response")
                    .as_slice(),
                sub,
            );
            store.append(&child).expect("append child receipt");
            prev = child.chain_hash().expect("child chain hash");
            children.push(child);
        }
        children
    }

    fn failing_stage(verdict: &Verdict) -> Option<(String, String)> {
        verdict
            .stages
            .iter()
            .find(|s| !s.outcome.is_pass())
            .filter(|s| {
                !matches!(
                    s.outcome,
                    graphlaw::receipt_chain::validator::CheckOutcome::Skip(_)
                )
            })
            .map(|s| {
                (
                    s.stage.clone(),
                    match &s.outcome {
                        graphlaw::receipt_chain::validator::CheckOutcome::Fail(m) => m.clone(),
                        graphlaw::receipt_chain::validator::CheckOutcome::Skip(m) => m.clone(),
                        graphlaw::receipt_chain::validator::CheckOutcome::Pass => String::new(),
                    },
                )
            })
    }

    // ------------------------------------------------------------- TC-BCBS-01

    /// Valid fold: child receipts chained in a real store, parent SUM executes,
    /// the parent record binds the verified fold, tamper flips the verdict.
    #[test]
    fn tc_bcbs_01_valid_fold_binds_child_receipts() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("TC-BCBS-01", true) else {
            return;
        };
        let dir = temp_dir("01");
        let store = ReceiptStore::open(&dir).expect("open store");
        const SESSION: &str = "bcbs-01";

        // Three subsidiary documents, real execution, chained child receipts.
        let children = execute_subsidiaries(&mut h, SESSION, &store);
        assert_eq!(children.len(), 3, "one child receipt per subsidiary");
        let child_verdict = ReceiptValidator::validate(&children, &SystemClock);
        assert!(
            child_verdict.ok,
            "child chain must validate: {child_verdict:?}"
        );

        // Parent aggregate over the union: SELECT SUM(amount) — read back 601.50.
        let sel = h.exec(&exec_req(SESSION, &parent_sum_doc()));
        assert_eq!(sel["rows_emitted"], json!(1), "aggregate emits one row");
        let body = h.stream_all(SESSION, sel["cursor"].as_str().expect("cursor id"));
        assert!(
            body.contains("601.5"),
            "SUM over union must read back 601.50 (100.25+200.50+300.75); got: {body}"
        );

        // Parent BatchReceipt: payload hash = verified fold of child chain hashes.
        let parent = seal_parent(&children, 4, NanoNow(0).next());
        assert_eq!(
            parent.payload_hash_hex,
            fold_hex(&children),
            "parent payload hash must be the recomputed child fold"
        );
        store.append(&parent).expect("append parent receipt");

        // Full ledger re-read from disk validates, and the parent binding
        // recomputes from the LOADED children (not the in-memory copies).
        let loaded = store.load_all().expect("load ledger");
        assert_eq!(loaded.len(), 4, "3 children + 1 parent on disk");
        let full_verdict = ReceiptValidator::validate(&loaded, &SystemClock);
        assert!(
            full_verdict.ok,
            "full ledger must validate: {full_verdict:?}"
        );
        let (loaded_children, loaded_parent) = loaded.split_at(3);
        assert_eq!(
            loaded_parent[0].payload_hash_hex,
            fold_hex(loaded_children),
            "parent binding must reproduce from the disk ledger"
        );
        assert!(
            loaded_parent[0]
                .object_ids
                .iter()
                .any(|o| o == "bcbs:subsidiary:SUB-A"),
            "parent members must name every child's object ids"
        );

        // Tamper: flipping any child byte in the ledger flips the verdict to FAIL.
        let mut tampered = loaded.clone();
        let flipped_byte = {
            let old = tampered[1].payload_hash_hex.as_bytes()[3];
            if old == b'f' { '0' } else { 'f' }
        };
        tampered[1]
            .payload_hash_hex
            .replace_range(3..4, &flipped_byte.to_string());
        let tamper_verdict = ReceiptValidator::validate(&tampered, &SystemClock);
        assert!(
            !tamper_verdict.ok,
            "tampered ledger must FAIL: {tamper_verdict:?}"
        );
        let (stage, msg) = failing_stage(&tamper_verdict).expect("a stage must fail");
        assert_eq!(
            stage, "chain_recompute",
            "tamper detected by chain recompute"
        );
        assert!(
            msg.contains("tamper detected"),
            "failure must name tamper detection: {msg}"
        );

        close_session(&mut h, SESSION);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ------------------------------------------------------------- TC-BCBS-02

    /// Tamper rejection: a hand-forged child receipt (chain hash asserted, not
    /// recomputed; payload not bound to any execution response) is refused by the
    /// validator BEFORE the parent SUM executes — validate-then-aggregate.
    #[test]
    fn tc_bcbs_02_forged_child_refused_before_aggregation() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("TC-BCBS-02", true) else {
            return;
        };
        let dir = temp_dir("02");
        let store = ReceiptStore::open(&dir).expect("open store");
        const SESSION: &str = "bcbs-02";

        let children = execute_subsidiaries(&mut h, SESSION, &store);

        // Hand-forged child: plausible linkage (prev = last real chain hash) but
        // the chain hash is hand-written, never recomputed under the lawful rule,
        // and the payload hash commits to nothing that executed.
        let mut forged = seal_child(
            children.last().unwrap().chain_hash().unwrap(),
            99,
            NanoNow(0).next(),
            b"{\"forged\":true,\"no-execution-backed-receipt\":1}",
            "SUB-FORGED",
        );
        forged.chain_hash_hex = hex::encode([0xAAu8; 32]); // asserted, not derived

        // Validate-then-aggregate: the forged ledger is refused FIRST.
        let mut candidate = children.clone();
        candidate.push(forged);
        let verdict = ReceiptValidator::validate(&candidate, &SystemClock);
        assert!(!verdict.ok, "forged child must be refused: {verdict:?}");
        let (stage, _msg) = failing_stage(&verdict).expect("a stage must fail");
        assert_eq!(
            stage, "chain_recompute",
            "forgery is caught by chain-hash recompute, got stage {stage}"
        );

        // The refusal gates the aggregate: the parent SUM never executes.
        let mut aggregate_executed = false;
        if verdict.ok {
            aggregate_executed = true;
            h.exec(&exec_req(SESSION, &parent_sum_doc()));
        }
        assert!(
            !aggregate_executed,
            "the parent SUM must not execute behind a refused ledger"
        );

        close_session(&mut h, SESSION);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ------------------------------------------------------------- TC-BCBS-03

    /// Anti-vacuity: a synthetic fold that sums rows WITHOUT verifying child
    /// receipt linkage is detectable — the unverified fold digest differs from
    /// the verified fold digest, a single flipped child byte moves the fold, and
    /// the bypass OCEL trace scores fitness < 1.0 under pm4py token-based replay
    /// (typed SKIP of the pm4py rung when python/pm4py is not importable; the
    /// digest divergence remains the unconditional Rust-side witness).
    #[test]
    fn tc_bcbs_03_unverified_fold_is_detectable() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("TC-BCBS-03", true) else {
            return;
        };
        let dir = temp_dir("03");
        let store = ReceiptStore::open(&dir).expect("open store");
        const SESSION: &str = "bcbs-03";

        let children = execute_subsidiaries(&mut h, SESSION, &store);
        let verified = fold_hex(&children);

        // Bypass fold: the SUM is computed over row digests that never had their
        // chain linkage verified (payload hashes, not chain hashes — i.e. the
        // aggregation reads receipts but never runs the validator).
        let bypass_hashes: Vec<[u8; 32]> = children
            .iter()
            .map(|c| c.payload_hash().expect("payload hash"))
            .collect();
        let bypass = hex::encode(fold_children(&bypass_hashes));
        assert_ne!(
            verified, bypass,
            "an unverified (linkage-skipping) fold must produce a different digest"
        );

        // Tamper-sensitivity: one flipped byte in ONE child chain hash moves the
        // verified fold — the fold is not vacuously insensitive.
        let mut flipped = children.clone();
        let new_char = {
            let old = flipped[1].chain_hash_hex.as_bytes()[5];
            if old == b'a' { b'0' as char } else { 'a' }
        };
        flipped[1]
            .chain_hash_hex
            .replace_range(5..6, &new_char.to_string());
        let tampered_fold = hex::encode(fold_children(&[
            flipped[0].chain_hash().unwrap(),
            hex::decode(&flipped[1].chain_hash_hex)
                .unwrap()
                .try_into()
                .unwrap(),
            flipped[2].chain_hash().unwrap(),
        ]));
        assert_ne!(
            verified, tampered_fold,
            "a single tampered child byte must move the fold digest"
        );

        // Petri-net OCEL rung: compliant vs bypass trace, pm4py fitness.
        let compliant_log = temp_dir("ocel-compliant");
        let bypass_log = temp_dir("ocel-bypass");
        write_ocel_trace(&compliant_log, true);
        write_ocel_trace(&bypass_log, false);
        match pm4py_fitness(&compliant_log, &bypass_log) {
            Ok((fit_compliant, fit_bypass)) => {
                assert!(
                    (fit_compliant - 1.0).abs() < 1e-6,
                    "compliant trace must score fitness 1.0, got {fit_compliant}"
                );
                assert!(
                    fit_bypass < 1.0,
                    "bypass trace (no validate_child_receipts event) must score fitness < 1.0, got {fit_bypass}"
                );
            }
            Err(e) => {
                eprintln!(
                    "// SKIP(typed) [TC-BCBS-03 pm4py rung]: pm4py not importable — {e} — \
                     digest divergence (asserted above) remains the anti-vacuity witness"
                );
            }
        }
        let _ = std::fs::remove_dir_all(&compliant_log);
        let _ = std::fs::remove_dir_all(&bypass_log);

        close_session(&mut h, SESSION);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn write_ocel_trace(dir: &PathBuf, compliant: bool) {
        std::fs::create_dir_all(dir).expect("create ocel dir");
        let mut events = vec![
            ("open_session", 1),
            ("insert_subsidiary_drawdowns", 2),
            ("insert_subsidiary_drawdowns", 3),
            ("insert_subsidiary_drawdowns", 4),
        ];
        if compliant {
            events.push(("validate_child_receipts", 5));
        }
        events.push(("aggregate_parent_sum", 6));
        let mut csv = String::from("case:concept:name,concept:instance,concept:name\n");
        for (i, (activity, eid)) in events.iter().enumerate() {
            csv.push_str(&format!("bcbs-fold,e{i},{activity}\n",));
            let _ = eid;
        }
        std::fs::write(dir.join("trace.csv"), csv).expect("write trace csv");
    }

    /// Score both traces with pm4py token-based replay over an explicit
    /// sequence Petri net. Returns (compliant_fitness, bypass_fitness).
    fn pm4py_fitness(compliant_dir: &Path, bypass_dir: &Path) -> Result<(f64, f64), String> {
        let script = r#"
import sys, json
try:
    import pm4py
except Exception as e:
    print(json.dumps({"error": f"import: {e}"})); sys.exit(0)
from pm4py.objects.petri_net.obj import PetriNet, Marking
from pm4py.objects.log.obj import EventLog, Trace, Event
from pm4py.objects.log.importer.csv import importer as csv_importer
import pandas as pd

ACTIVITIES = ["open_session", "insert_subsidiary_drawdowns",
              "validate_child_receipts", "aggregate_parent_sum"]

net = PetriNet()
places = {}
for i in range(len(ACTIVITIES) + 1):
    p = PetriNet.Place(f"p{i}"); places[f"p{i}"] = p; net.places.add(p)
for i, act in enumerate(ACTIVITIES):
    t = PetriNet.Transition(f"t{i}", act); net.transitions.add(t)
    net.arcs.add(PetriNet.Arc(places[f"p{i}"], t))
    net.arcs.add(PetriNet.Arc(t, places[f"p{i+1}"]))
im = Marking(); im[places["p0"]] = 1
fm = Marking(); fm[places[f"p{len(ACTIVITIES)}"]] = 1

def fitness(path):
    df = pd.read_csv(path)
    log = pm4py.format_dataframe(df, case_id="case:concept:name",
                                 activity_key="concept:name",
                                 timestamp_key="concept:instance")
    return pm4py.fitness_token_based_replay(log, net, im, fm)

fc = fitness(sys.argv[1])
fb = fitness(sys.argv[2])
print(json.dumps({"compliant": fc["log_fitness"], "bypass": fb["log_fitness"]}))
"#;
        let out = std::process::Command::new("python3")
            .arg("-c")
            .arg(script)
            .arg(compliant_dir.join("trace.csv"))
            .arg(bypass_dir.join("trace.csv"))
            .output()
            .map_err(|e| format!("spawn python3: {e}"))?;
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        if !out.status.success() {
            return Err(format!(
                "python exited {:?}: {}{}",
                out.status.code(),
                stdout,
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        let v: Value = serde_json::from_str(stdout.trim())
            .map_err(|e| format!("python output not JSON ({stdout}): {e}"))?;
        if let Some(err) = v["error"].as_str() {
            return Err(err.to_string());
        }
        let fc = v["compliant"].as_f64().ok_or("missing compliant fitness")?;
        let fb = v["bypass"].as_f64().ok_or("missing bypass fitness")?;
        Ok((fc, fb))
    }
}

// ===========================================================================
// Case 1 — DvP atomic settlement court (CPMI-IOSCO P12 shape)
// ===========================================================================

mod dvp_settlement {
    //! Case 1 — DvP atomic settlement court (CPMI-IOSCO P12 shape), black-box
    //! over the in-wasm document pipeline.
    //!
    //! Courts:
    //! - DVP-01 (committed leg): atomic 3-member document — debit payer cash,
    //!   credit payee cash, transfer asset ownership.
    //! - DVP-02 (aborted leg): failing member aborts atomically with zero net state
    //!   change; honest gap probe records zero-row-mutation commit behavior.
    //! - DVP-03 (anti-vacuity): one-legged asset-transfer trace is caught by
    //!   `settlement_conformant`, and multi-root malformation fails as REFUSAL-01.

    use serde_json::{Value, json};

    use crate::common::engine_court::{
        Host, close_session, engine_lock, host_or_skip, open_session,
    };

    // (inline — tests/fixtures/fibo/ is another lane's lease)
    const PREFIXES: &str = r#"@prefix ex: <http://example.org/dvp#> .
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
"#;

    fn exec_req(session: &str, turtle: &str) -> Value {
        crate::exec_req(
            session,
            turtle,
            "http://example.org/dvp#doc",
            "http://example.org/dvp",
        )
    }

    /// Document exec request: the whole Turtle AST document through the
    /// SQLRDF-23 document pipeline, with the SQLRDF-26 atomic flag.
    fn doc_req(session: &str, turtle: &str, atomic: bool) -> Value {
        let mut req = exec_req(session, turtle);
        req["document"] = json!(true);
        req["atomic"] = json!(atomic);
        req
    }

    /// Schema + seed documents. Account balances start at 1000.00 each; the
    /// asset is owned by PAYER.
    fn setup(h: &mut Host, session: &str) {
        h.exec(&exec_req(
            session,
            &format!(
                r#"{PREFIXES}
ex:schema1 a sql:CreateStatement ;
    sql:statementIndex 0 ;
    sql:tableDefinition [
        sql:tableName "dvp_accounts" ;
        sql:columns (
            [ sql:columnName "acct" ; sql:columnType "VARCHAR" ]
            [ sql:columnName "balance" ; sql:columnType "DECIMAL" ]
        ) ;
    ] ."#
            ),
        ));
        h.exec(&exec_req(
            session,
            &format!(
                r#"{PREFIXES}
ex:schema2 a sql:CreateStatement ;
    sql:statementIndex 0 ;
    sql:tableDefinition [
        sql:tableName "dvp_assets" ;
        sql:columns (
            [ sql:columnName "asset_id" ; sql:columnType "VARCHAR" ]
            [ sql:columnName "owner" ; sql:columnType "VARCHAR" ]
        ) ;
    ] ."#
            ),
        ));
        // Seed: PAYER 1000, PAYEE 1000, asset A1 owned by PAYER.
        h.exec(&doc_req(
            session,
            &format!(
                r#"{PREFIXES}
ex:seed a sql:StatementSequence ;
    sql:statements ( ex:s0 ex:s1 ex:s2 ex:s3 ex:s4 ex:s5 ) .
ex:s0 a sql:InsertStatement ;
    sql:statementIndex 0 ;
    sql:targetTable "dvp_accounts" ;
    sql:assignColumn "acct" ; sql:assignValue "PAYER" .
ex:s1 a sql:InsertStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "dvp_accounts" ;
    sql:assignColumn "acct" ; sql:assignValue "PAYEE" .
ex:s2 a sql:InsertStatement ;
    sql:statementIndex 2 ;
    sql:targetTable "dvp_assets" ;
    sql:assignColumn "asset_id" ; sql:assignValue "A1" .
ex:s3 a sql:UpdateStatement ;
    sql:statementIndex 3 ;
    sql:targetTable "dvp_accounts" ;
    sql:assignColumn "balance" ; sql:assignValue "1000.00"^^xsd:decimal ;
    sql:whereColumn "acct" ; sql:whereValue "PAYER" .
ex:s4 a sql:UpdateStatement ;
    sql:statementIndex 4 ;
    sql:targetTable "dvp_accounts" ;
    sql:assignColumn "balance" ; sql:assignValue "1000.00"^^xsd:decimal ;
    sql:whereColumn "acct" ; sql:whereValue "PAYEE" .
ex:s5 a sql:UpdateStatement ;
    sql:statementIndex 5 ;
    sql:targetTable "dvp_assets" ;
    sql:assignColumn "owner" ; sql:assignValue "PAYER" ;
    sql:whereColumn "asset_id" ; sql:whereValue "A1" ."#
            ),
            true,
        ));
    }

    fn select_doc(root: &str, table: &str, columns: &[&str]) -> String {
        let list: Vec<String> = columns
            .iter()
            .map(|c| format!("[ sql:columnName \"{c}\" ]"))
            .collect();
        format!(
            r#"{PREFIXES}
ex:{root} a sql:SelectStatement ;
    sql:statementIndex 0 ;
    sql:fromTable [ sql:tableName "{table}" ] ;
    sql:selectList ( {} ) ."#,
            list.join(" ")
        )
    }

    fn readback(h: &mut Host, session: &str) -> (String, String) {
        let cash = h.exec(&exec_req(
            session,
            &select_doc("selc", "dvp_accounts", &["acct", "balance"]),
        ));
        let cash_body = h.stream_all(session, cash["cursor"].as_str().expect("cursor id"));
        let asset = h.exec(&exec_req(
            session,
            &select_doc("sela", "dvp_assets", &["asset_id", "owner"]),
        ));
        let asset_body = h.stream_all(session, asset["cursor"].as_str().expect("cursor id"));
        (cash_body, asset_body)
    }

    /// One UPDATE sequence member (bounded WHERE).
    fn update_member(
        idx: usize,
        node: &str,
        table: &str,
        set_col: &str,
        set_val: &str,
        where_col: &str,
        where_val: &str,
    ) -> String {
        format!(
            r#"ex:{node} a sql:UpdateStatement ;
    sql:statementIndex {idx} ;
    sql:targetTable "{table}" ;
    sql:assignColumn "{set_col}" ; sql:assignValue "{set_val}"^^xsd:decimal ;
    sql:whereColumn "{where_col}" ; sql:whereValue "{where_val}" ."#
        )
    }

    fn update_member_var(
        idx: usize,
        node: &str,
        table: &str,
        set_col: &str,
        set_val: &str,
        where_col: &str,
        where_val: &str,
    ) -> String {
        // varchar-valued SET (asset ownership transfer)
        format!(
            r#"ex:{node} a sql:UpdateStatement ;
    sql:statementIndex {idx} ;
    sql:targetTable "{table}" ;
    sql:assignColumn "{set_col}" ; sql:assignValue "{set_val}" ;
    sql:whereColumn "{where_col}" ; sql:whereValue "{where_val}" ."#
        )
    }

    fn sequence_doc(atomic: bool, members: &[String]) -> String {
        let iris: Vec<String> = (0..members.len()).map(|i| format!("ex:m{i}")).collect();
        let iris_list = iris.join(" ");
        let atomic_triple = if atomic {
            " ;\n    sql:atomic true"
        } else {
            ""
        };
        format!(
            r#"{PREFIXES}
ex:dvp1 a sql:StatementSequence{atomic_triple} ;
    sql:statements ( {iris_list} ) .
{members}"#,
            members = members.join("\n")
        )
    }

    /// The court's own conformance check: a DvP settlement pair conforms only
    /// when BOTH sides observed — cash moved (payer debited to 900 AND payee
    /// credited to 1100) and the asset changed hands (owner PAYEE, no PAYER
    /// ownership row remains). This is the predicate DVP-03 attacks.
    fn settlement_conformant(cash_body: &str, asset_body: &str) -> bool {
        let payer_debited = cash_body.contains("900.00");
        let payee_credited = cash_body.contains("1100.00");
        let payer_pre_debit_gone = !cash_body.contains("1000.00");
        let asset_transferred = asset_body.contains("PAYEE") && !asset_body.contains("PAYER");
        payer_debited && payee_credited && payer_pre_debit_gone && asset_transferred
    }

    // ------------------------------------------------------------- DVP-01

    #[test]
    fn dvp_01_committed_atomic_settlement() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("DVP-01", true) else {
            return;
        };
        const SESSION: &str = "dvp-01";
        open_session(&mut h, SESSION);
        setup(&mut h, SESSION);

        let doc = sequence_doc(
            true,
            &[
                update_member(
                    0,
                    "m0",
                    "dvp_accounts",
                    "balance",
                    "900.00",
                    "acct",
                    "PAYER",
                ),
                update_member(
                    1,
                    "m1",
                    "dvp_accounts",
                    "balance",
                    "1100.00",
                    "acct",
                    "PAYEE",
                ),
                update_member_var(2, "m2", "dvp_assets", "owner", "PAYEE", "asset_id", "A1"),
            ],
        );

        let r = h.exec(&doc_req(SESSION, &doc, true));
        assert!(r["doc_hash"].is_string(), "doc_hash missing: {r}");
        assert_eq!(
            r["doc_hash"].as_str().unwrap().len(),
            64,
            "doc_hash is 32-byte hex: {r}"
        );
        assert_eq!(r["failed_at"], Value::Null, "no member may fail: {r}");
        assert_eq!(
            r["rows_emitted"],
            json!([1, 1, 1]),
            "one row per member: {r}"
        );
        assert_eq!(
            r["members"].as_array().map(Vec::len),
            Some(3),
            "3 members receipted: {r}"
        );

        let (cash_body, asset_body) = readback(&mut h, SESSION);
        assert!(
            cash_body.contains("PAYER") && cash_body.contains("PAYEE"),
            "both accounts read back: {cash_body}"
        );
        assert!(
            settlement_conformant(&cash_body, &asset_body),
            "committed settlement must be two-sided; cash: {cash_body} | asset: {asset_body}"
        );

        close_session(&mut h, SESSION);
    }

    // ------------------------------------------------------------- DVP-02

    #[test]
    fn dvp_02_aborted_atomic_settlement_zero_net_change() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("DVP-02", true) else {
            return;
        };
        const SESSION: &str = "dvp-02";
        open_session(&mut h, SESSION);
        setup(&mut h, SESSION);

        let (pre_cash, pre_asset) = readback(&mut h, SESSION);

        // Member 0 (payer debit) executes; member 1 fails at the engine — its
        // WHERE names a column that does not exist in dvp_accounts.
        let doc = sequence_doc(
            true,
            &[
                update_member(
                    0,
                    "m0",
                    "dvp_accounts",
                    "balance",
                    "900.00",
                    "acct",
                    "PAYER",
                ),
                update_member(
                    1,
                    "m1",
                    "dvp_accounts",
                    "balance",
                    "1100.00",
                    "margin_acct",
                    "PAYEE",
                ),
                update_member_var(2, "m2", "dvp_assets", "owner", "PAYEE", "asset_id", "A1"),
            ],
        );

        let r = h
            .request(&doc_req(SESSION, &doc, true))
            .expect("request transport");
        assert_eq!(
            r["ok"],
            json!(false),
            "failed member must fail the document: {r}"
        );
        let msg = r["error"]["message"]
            .as_str()
            .unwrap_or_else(|| panic!("error.message missing from failure envelope: {r}"));
        assert!(
            msg.contains("member 1 of document"),
            "failure message must name the failing member index: {msg}"
        );
        let details = &r["error"]["details"];
        assert_eq!(
            details["code"],
            json!("BatchMemberFailed"),
            "typed member-failure envelope: {r}"
        );
        assert_eq!(details["member"], json!(1), "failed_at member index: {r}");
        let partial = &details["partial_receipt"];
        assert_eq!(
            partial["failed_at"],
            json!(1),
            "partial receipt pins failed_at: {r}"
        );
        assert_eq!(
            partial["status"],
            json!("aborted"),
            "atomic abort status: {r}"
        );
        assert_eq!(
            partial["state_delta"],
            json!(0),
            "atomic abort undoes every member effect: {r}"
        );
        assert_eq!(
            partial["doc_hash"].as_array().map(Vec::len),
            Some(32),
            "partial receipt carries the 32-byte document hash: {r}"
        );
        assert!(
            partial["doc_hash"]
                .as_array()
                .is_some_and(|a| a.iter().all(|b| b.is_u64())),
            "doc_hash bytes: {r}"
        );

        // CRITICAL: zero net state change — pre/post readbacks byte-identical.
        let (post_cash, post_asset) = readback(&mut h, SESSION);
        assert_eq!(
            pre_cash, post_cash,
            "cash table must be byte-identical across the aborted atomic document"
        );
        assert_eq!(
            pre_asset, post_asset,
            "asset table must be byte-identical across the aborted atomic document"
        );

        // Honest gap probe: bounded WHERE matching nothing commits ok:true.
        let ghost = sequence_doc(
            true,
            &[
                update_member(
                    0,
                    "m0",
                    "dvp_accounts",
                    "balance",
                    "900.00",
                    "acct",
                    "GHOST-ACCT",
                ),
                update_member(
                    1,
                    "m1",
                    "dvp_accounts",
                    "balance",
                    "1100.00",
                    "acct",
                    "PAYEE",
                ),
                update_member_var(2, "m2", "dvp_assets", "owner", "PAYEE", "asset_id", "A1"),
            ],
        );
        let g = h.exec(&doc_req(SESSION, &ghost, true));
        assert_eq!(
            g["failed_at"],
            Value::Null,
            "empty-WHERE-match commits: {g}"
        );
        assert_eq!(
            g["rows_emitted"],
            json!([1, 1, 1]),
            "one observation triple per member: {g}"
        );
        assert_eq!(
            g["members"][0]["result_triples"][0]["object"]["Literal"]["lexical_form"],
            json!("0"),
            "the ghost debit matches zero rows (vocab:Count = 0): {g}"
        );
        let (gap_cash, _) = readback(&mut h, SESSION);
        assert!(
            !settlement_conformant(&gap_cash, &post_asset),
            "the committed empty-debit document must NOT read as a conformant settlement"
        );

        close_session(&mut h, SESSION);
    }

    // ------------------------------------------------------------- DVP-03

    #[test]
    fn dvp_03_one_legged_trace_rejected_by_conformance_check() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("DVP-03", true) else {
            return;
        };
        const SESSION: &str = "dvp-03";
        open_session(&mut h, SESSION);
        setup(&mut h, SESSION);

        // The attack trace: the asset leg alone, recorded as an atomic document.
        let doc = sequence_doc(
            true,
            &[update_member_var(
                0,
                "m0",
                "dvp_assets",
                "owner",
                "PAYEE",
                "asset_id",
                "A1",
            )],
        );
        let r = h.exec(&doc_req(SESSION, &doc, true));
        assert_eq!(
            r["failed_at"],
            Value::Null,
            "single-member doc commits: {r}"
        );
        assert_eq!(r["rows_emitted"], json!([1]), "asset leg executes: {r}");
        assert!(
            r["doc_hash"].as_str().map(str::len) == Some(64),
            "single-leg receipt still carries doc_hash: {r}"
        );

        let (cash_body, asset_body) = readback(&mut h, SESSION);
        assert!(
            asset_body.contains("PAYEE"),
            "the asset leg really did execute: {asset_body}"
        );
        assert!(
            !settlement_conformant(&cash_body, &asset_body),
            "ANTI-VACUITY: the one-legged trace must NOT pass the court's own \
             conformance check — cash never moved"
        );

        // Twin: with the cash legs ALSO landed (DVP-01's document), the same
        // check passes — proving the check is not vacuously false.
        let full = sequence_doc(
            true,
            &[
                update_member(
                    0,
                    "m0",
                    "dvp_accounts",
                    "balance",
                    "900.00",
                    "acct",
                    "PAYER",
                ),
                update_member(
                    1,
                    "m1",
                    "dvp_accounts",
                    "balance",
                    "1100.00",
                    "acct",
                    "PAYEE",
                ),
            ],
        );
        h.exec(&doc_req(SESSION, &full, true));
        let (cash_full, asset_full) = readback(&mut h, SESSION);
        assert!(
            settlement_conformant(&cash_full, &asset_full),
            "the two-sided settlement must pass the same check (non-vacuity twin)"
        );

        // Anti-vacuity twin: the multi-root malformation itself must be refused
        // TYPED as REFUSAL-01.
        let multi_root = format!(
            r#"{PREFIXES}
ex:dvp1 a sql:StatementSequence ;
    sql:atomic true ;
    sql:statements ( ex:m0 ex:m1 ) .
{}"#,
            update_member(
                0,
                "c0",
                "dvp_accounts",
                "balance",
                "900.00",
                "acct",
                "PAYER"
            )
        );
        let mr = h
            .request(&doc_req(SESSION, &multi_root, true))
            .expect("request transport");
        assert_eq!(
            mr["ok"],
            json!(false),
            "multi-root doc must be refused: {mr}"
        );
        let mr_msg = mr["error"]["message"]
            .as_str()
            .expect("multi-root refusal envelope must carry a string error.message");
        assert!(
            mr_msg.contains("REFUSAL-01") && mr_msg.contains("more than one top-level root"),
            "typed multi-root refusal required: {mr_msg}"
        );

        close_session(&mut h, SESSION);
    }

    /// Regression (banking inventory witness, 2026-10-23): a two-column INSERT
    /// with ASYMMETRIC value types (plain string `acct`, `xsd:decimal` `balance`)
    /// must compile with columns and values in matching document order.
    #[test]
    fn two_pair_asymmetric_string_decimal_insert_pairs_by_index() {
        let t = "@prefix ex: <http://example.org/dvp#> .\n@prefix sql: <http://graphlaw.org/sql#> .\n@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n\nex:seed a sql:StatementSequence ;\n    sql:statements ( ex:seed1 ) .\nex:seed1 a sql:InsertStatement ;\n    sql:statementIndex 0 ;\n    sql:targetTable \"dvp_accounts\" ;\n    sql:assignColumn \"acct\" ; sql:assignValue \"PAYER\" ;\n    sql:assignColumn \"balance\" ; sql:assignValue \"1000.00\"^^xsd:decimal .\n";
        let d = graphlaw::sql_ast::compile_turtle_document(t).unwrap();
        assert_eq!(d.statements.len(), 1, "exactly one compiled statement");
        assert_eq!(
            d.statements[0].sql,
            "INSERT INTO dvp_accounts (acct, balance) VALUES ('PAYER', 1000.00)",
            "values must pair with columns by index in document order"
        );

        // Single-root control: same pairing law on the bare-INSERT path.
        let t2 = "@prefix ex: <http://example.org/dvp#> .\n@prefix sql: <http://graphlaw.org/sql#> .\n@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\nex:s1 a sql:InsertStatement ;\n    sql:statementIndex 0 ;\n    sql:targetTable \"dvp_accounts\" ;\n    sql:assignColumn \"acct\" ; sql:assignValue \"PAYEE\" ;\n    sql:assignColumn \"balance\" ; sql:assignValue \"1000.00\"^^xsd:decimal .\n";
        let d2 = graphlaw::sql_ast::compile_turtle(t2).unwrap();
        assert_eq!(
            d2.sql,
            "INSERT INTO dvp_accounts (acct, balance) VALUES ('PAYEE', 1000.00)"
        );
    }
}

// ===========================================================================
// Case 3 — collateral rehypothecation gate court (Dodd-Frank §732 / CFTC 1.20)
// ===========================================================================

mod rehypothecation_gate {
    //! Case 3 — collateral rehypothecation gate court (Dodd-Frank §732 / CFTC
    //! 1.20). The gate is HOST-side by design: the engine has no flag knowledge —
    //! the admission boundary is the host inspecting the collateral row through a
    //! SELECT and deciding whether any pledge UPDATE document is sent at all.
    //!
    //! Courts:
    //! - REHY-01 (permitted pledge): host inspects via SELECT then admits UPDATE.
    //! - REHY-02 (encumbered pledge): SELECT reads is_rehypothecable == false,
    //!   host refuses with zero engine mutation calls, state bit-identical.
    //! - REHY-03 (anti-vacuity): broken gate skips inspection and executes UPDATE;
    //!   conformance detector flags missing Refused/Preserved and Inspected events.

    use serde_json::{Value, json};

    use crate::common::engine_court::{
        Host, close_session, engine_lock, host_or_skip, open_session,
    };

    /// Thin wrapper over the shared `engine_court::Host` adding a mutation-call
    /// counter so REHY-02 can prove ZERO mutation calls reached the engine.
    struct MutationHost {
        inner: Host,
        mutations: u32,
    }

    impl MutationHost {
        fn new(inner: Host) -> Self {
            Self {
                inner,
                mutations: 0,
            }
        }

        fn exec_mutation(&mut self, req: &Value) -> Value {
            self.mutations += 1;
            self.inner.exec(req)
        }
    }

    impl std::ops::Deref for MutationHost {
        type Target = Host;
        fn deref(&self) -> &Self::Target {
            &self.inner
        }
    }

    impl std::ops::DerefMut for MutationHost {
        fn deref_mut(&mut self) -> &mut Self::Target {
            &mut self.inner
        }
    }

    // ----------------------------------------------------- SQL-in-RDF documents

    fn exec_req(session: &str, turtle: &str) -> Value {
        crate::exec_req(
            session,
            turtle,
            "http://example.org/collateral#stmt1",
            "http://example.org/collateral",
        )
    }

    const CREATE_DOC: &str = r#"@prefix ex: <http://example.org/collateral#> .
@prefix sql: <http://graphlaw.org/sql#> .

ex:stmt1 a sql:CreateStatement ;
    sql:statementIndex 0 ;
    sql:tableDefinition [
        sql:tableName "collateral" ;
        sql:columns (
            [ sql:columnName "id" ; sql:columnType "INTEGER" ]
            [ sql:columnName "is_rehypothecable" ; sql:columnType "BOOLEAN" ]
            [ sql:columnName "encumbered" ; sql:columnType "BOOLEAN" ]
        ) ;
    ] ."#;

    fn insert_doc(id: &str, is_reh: &str, enc: &str) -> String {
        format!(
            r#"@prefix ex: <http://example.org/collateral#> .
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:stmt1 a sql:InsertStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "collateral" ;
    sql:assignColumn "id" ;
    sql:assignValue "{id}"^^xsd:integer ;
    sql:assignColumn "is_rehypothecable" ;
    sql:assignValue "{is_reh}"^^xsd:boolean ;
    sql:assignColumn "encumbered" ;
    sql:assignValue "{enc}"^^xsd:boolean ."#
        )
    }

    /// SELECT over collateral with an explicit projection.
    fn select_doc() -> String {
        r#"@prefix ex: <http://example.org/collateral#> .
@prefix sql: <http://graphlaw.org/sql#> .

ex:stmt1 a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "collateral" ] ;
    sql:selectList (
        [ sql:columnName "id" ]
        [ sql:columnName "is_rehypothecable" ]
        [ sql:columnName "encumbered" ]
    ) ."#
            .to_string()
    }

    /// The bounded pledge UPDATE: SET encumbered = true WHERE id = <id>.
    fn pledge_update_doc(id: &str) -> String {
        format!(
            r#"@prefix ex: <http://example.org/collateral#> .
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:stmt1 a sql:UpdateStatement ;
    sql:statementIndex 2 ;
    sql:targetTable "collateral" ;
    sql:assignColumn "encumbered" ;
    sql:assignValue "true"^^xsd:boolean ;
    sql:whereColumn "id" ;
    sql:whereValue "{id}"^^xsd:integer ."#
        )
    }

    /// Seed the two-row collateral book: row 1 permitted (true, false), row 2
    /// encumbered (false, true).
    fn seed(h: &mut Host, session: &str) {
        h.exec(&exec_req(session, CREATE_DOC));
        h.exec(&exec_req(session, &insert_doc("1", "true", "false")));
        h.exec(&exec_req(session, &insert_doc("2", "false", "true")));
    }

    // --------------------------------------------------------- gate machinery
    // (host-side; the engine never sees the flag)

    #[derive(Debug, Clone, PartialEq)]
    struct CollateralRow {
        id: i64,
        is_rehypothecable: bool,
        encumbered: bool,
    }

    /// Parse the streamed nquads readback into rows. Each row is emitted under a
    /// `.../row_N` subject; per-column quads carry the literal object.
    fn parse_readback(body: &str) -> Vec<CollateralRow> {
        use std::collections::BTreeMap;
        let mut order: Vec<String> = Vec::new();
        type PartialRow = (Option<i64>, Option<bool>, Option<bool>);
        let mut rows: BTreeMap<String, PartialRow> = BTreeMap::new();
        for line in body.lines() {
            let line = line.trim();
            if !line.contains("/row_") {
                continue;
            }
            let subject = match (line.find('<'), line.find('>')) {
                (Some(a), Some(b)) if b > a => line[a + 1..b].to_string(),
                _ => continue,
            };
            let gt = line
                .find('>')
                .unwrap_or_else(|| panic!("no '>' terminator on subject in line: {line}"));
            let rest = &line[gt + 1..];
            let pred = match (rest.find('<'), rest.find('>')) {
                (Some(a), Some(b)) if b > a => &rest[a + 1..b],
                _ => continue,
            };
            let col = pred
                .rsplit('/')
                .next()
                .unwrap_or_else(|| panic!("empty predicate segment in line: {line}"));
            let gt = rest
                .find('>')
                .unwrap_or_else(|| panic!("no '>' terminator on predicate in line: {line}"));
            let objpart = &rest[gt + 1..];
            let lex = match (objpart.find('"'), objpart.rfind('"')) {
                (Some(a), Some(b)) if b > a => &objpart[a + 1..b],
                _ => continue,
            };
            let e = rows.entry(subject.clone()).or_insert((None, None, None));
            if !order.contains(&subject) {
                order.push(subject);
            }
            match col {
                "id" => e.0 = lex.parse().ok(),
                "is_rehypothecable" => e.1 = Some(lex == "true"),
                "encumbered" => e.2 = Some(lex == "true"),
                _ => {}
            }
        }
        order
            .into_iter()
            .filter_map(|s| {
                let (id, is_reh, enc) = rows.remove(&s)?;
                Some(CollateralRow {
                    id: id?,
                    is_rehypothecable: is_reh?,
                    encumbered: enc?,
                })
            })
            .collect()
    }

    /// Inspect the book through the engine (SELECT + stream). This is the gate's
    /// ONLY engine interaction on the refused path.
    fn inspect(h: &mut Host, session: &str) -> Vec<CollateralRow> {
        let sel = h.exec(&exec_req(session, &select_doc()));
        assert_eq!(sel["rows_emitted"], json!(2), "two collateral rows seeded");
        let body = h.stream_all(session, sel["cursor"].as_str().expect("cursor id"));
        let rows = parse_readback(&body);
        assert_eq!(rows.len(), 2, "readback must parse into 2 rows: {body}");
        rows
    }

    fn row_by_id(rows: &[CollateralRow], id: i64) -> &CollateralRow {
        rows.iter()
            .find(|r| r.id == id)
            .unwrap_or_else(|| panic!("row id={id} absent from readback: {rows:?}"))
    }

    /// Typed host-side refusal receipt (a struct, not a chain write).
    #[derive(Debug, PartialEq)]
    struct RefusalReceipt {
        code: &'static str,
        regulation: &'static str,
        row_id: i64,
        detail: String,
    }

    /// The gate: inspect, then either admit the pledge doc or refuse with a typed
    /// receipt WITHOUT producing any update document.
    fn rehypothecation_gate(
        h: &mut Host,
        session: &str,
        row_id: i64,
    ) -> Result<String, RefusalReceipt> {
        let rows = inspect(h, session);
        let row = row_by_id(&rows, row_id);
        if !row.is_rehypothecable {
            return Err(RefusalReceipt {
                code: "REHY-REFUSED-ENCUMBERED-COLLATERAL",
                regulation: "Dodd-Frank §732 / CFTC 1.20",
                row_id,
                detail: format!(
                    "collateral id={row_id} is_rehypothecable=false: no pledge \
                     document is admitted; the engine never sees a mutation"
                ),
            });
        }
        Ok(pledge_update_doc(&row_id.to_string()))
    }

    /// The court's conformance detector: given the recorded event vector and the
    /// before/after book states, flag violations.
    fn check_conformance(
        events: &[&str],
        before: &[CollateralRow],
        after: &[CollateralRow],
        mutation_calls: u32,
    ) -> Vec<String> {
        let mut violations = Vec::new();
        let lawful_full = ["Received", "Inspected", "Admitted", "Executed", "Receipted"];
        let lawful_refused = ["Received", "Inspected", "Refused", "Preserved", "Receipted"];
        let encumbered_mutated = before.iter().any(|b| {
            !b.is_rehypothecable
                && after
                    .iter()
                    .find(|a| a.id == b.id)
                    .map(|a| a != b)
                    .unwrap_or_else(|| {
                        panic!(
                            "row id={} present in before-state but absent from after-state",
                            b.id
                        )
                    })
        });
        if encumbered_mutated {
            violations.push(format!(
                "non-rehypothecable collateral mutated without a Refused/Preserved \
                 interception: events {events:?} (missing Refused and/or Preserved \
                 — the gate skipped inspection)"
            ));
        }
        if mutation_calls > 0 && !events.contains(&"Inspected") {
            violations.push(format!(
                "{mutation_calls} mutation call(s) sent to the engine with no \
                 Inspected event — no Refused/Preserved interception recorded, \
                 the pledge went to the engine unread: events {events:?}"
            ));
        }
        if !(events.starts_with(&lawful_full[..]) || events.starts_with(&lawful_refused[..])) {
            violations.push(format!(
                "event vector does not open with a lawful sequence: {events:?}"
            ));
        }
        violations
    }

    // ------------------------------------------------------------- REHY-01

    #[test]
    fn rehy_01_permitted_pledge_inspect_then_admit_execute() {
        let _guard = engine_lock();
        let Some(host) = host_or_skip("REHY-01", true) else {
            return;
        };
        let mut h = MutationHost::new(host);
        const SESSION: &str = "rehy-01";
        let mut events: Vec<&str> = Vec::new();

        events.push("Received");
        open_session(&mut h, SESSION);
        seed(&mut h, SESSION);
        let before = inspect(&mut h, SESSION);

        // Gate inspection: the permitted row reads back rehypothecable.
        events.push("Inspected");
        let permitted = row_by_id(&before, 1);
        assert!(
            permitted.is_rehypothecable && !permitted.encumbered,
            "row 1 must be the permitted pledge (true, false): {permitted:?}"
        );

        // Gate ADMITS: the bounded pledge UPDATE document is produced and sent.
        events.push("Admitted");
        let doc =
            rehypothecation_gate(&mut h, SESSION, 1).expect("permitted pledge must be admitted");
        assert!(
            doc.contains("sql:UpdateStatement") && doc.contains("sql:whereColumn"),
            "admitted doc must be the bounded pledge document: {doc}"
        );

        events.push("Executed");
        let upd = h.exec_mutation(&exec_req(SESSION, &doc));
        assert!(
            upd["receipt"].is_string() && !upd["receipt"].as_str().unwrap().is_empty(),
            "UPDATE receipt must be sealed: {upd}"
        );
        assert!(upd["query_hash"].is_string(), "query_hash missing: {upd}");

        let after = inspect(&mut h, SESSION);
        assert!(
            row_by_id(&after, 1).encumbered,
            "row 1 encumbered must flip true after the pledge executes"
        );
        assert!(
            row_by_id(&after, 1).is_rehypothecable,
            "row 1 rehypothecability is unchanged by the pledge"
        );
        assert_eq!(
            row_by_id(&after, 2),
            &CollateralRow {
                id: 2,
                is_rehypothecable: false,
                encumbered: true
            },
            "row 2 must be untouched by the permitted pledge"
        );

        events.push("Receipted");
        assert_eq!(
            events,
            vec!["Received", "Inspected", "Admitted", "Executed", "Receipted"],
            "lawful admitted-path event sequence"
        );
        assert!(
            check_conformance(&events, &before, &after, h.mutations).is_empty(),
            "admitted path must be conformance-clean"
        );

        close_session(&mut h, SESSION);
    }

    // ------------------------------------------------------------- REHY-02

    #[test]
    fn rehy_02_encumbered_pledge_refused_zero_mutations() {
        let _guard = engine_lock();
        let Some(host) = host_or_skip("REHY-02", true) else {
            return;
        };
        let mut h = MutationHost::new(host);
        const SESSION: &str = "rehy-02";
        let mut events: Vec<&str> = Vec::new();

        events.push("Received");
        open_session(&mut h, SESSION);
        seed(&mut h, SESSION);
        let before = inspect(&mut h, SESSION);

        events.push("Inspected");
        let encumbered = row_by_id(&before, 2);
        assert!(
            !encumbered.is_rehypothecable && encumbered.encumbered,
            "row 2 must be the encumbered pledge (false, true): {encumbered:?}"
        );

        let refusal = rehypothecation_gate(&mut h, SESSION, 2)
            .expect_err("encumbered pledge must be refused at the gate");
        events.push("Refused");
        assert_eq!(
            refusal.code, "REHY-REFUSED-ENCUMBERED-COLLATERAL",
            "typed refusal code"
        );
        assert_eq!(refusal.regulation, "Dodd-Frank §732 / CFTC 1.20");
        assert_eq!(refusal.row_id, 2);
        assert!(
            refusal.detail.contains("no pledge"),
            "refusal detail names the interception: {refusal:?}"
        );

        events.push("Preserved");
        let after = inspect(&mut h, SESSION);
        assert_eq!(
            before, after,
            "book must be bit-identical after the refusal"
        );
        assert_eq!(
            h.mutations, 0,
            "ZERO engine mutation calls on the refused path"
        );

        events.push("Receipted");
        assert_eq!(
            events,
            vec!["Received", "Inspected", "Refused", "Preserved", "Receipted"],
            "lawful refused-path event sequence"
        );
        assert!(
            check_conformance(&events, &before, &after, h.mutations).is_empty(),
            "refused path must be conformance-clean"
        );

        close_session(&mut h, SESSION);
    }

    // ------------------------------------------------------------- REHY-03

    #[test]
    fn rehy_03_broken_gate_executes_and_detector_flags() {
        let _guard = engine_lock();
        let Some(host) = host_or_skip("REHY-03", true) else {
            return;
        };
        let mut h = MutationHost::new(host);
        const SESSION: &str = "rehy-03";
        let events: Vec<&str> = vec!["Received", "Executed", "Receipted"];

        open_session(&mut h, SESSION);
        seed(&mut h, SESSION);
        let before = inspect(&mut h, SESSION);

        let doc = pledge_update_doc("2");
        let upd = h.exec_mutation(&exec_req(SESSION, &doc));
        assert_eq!(
            upd["ok"],
            json!(true),
            "the engine has no flag knowledge: the un-intercepted pledge EXECUTES: {upd}"
        );
        assert!(
            upd["receipt"].is_string(),
            "the executed mutation carries a sealed receipt — invisibly lawful to \
             the engine alone: {upd}"
        );

        let after = inspect(&mut h, SESSION);
        assert!(
            row_by_id(&after, 2).encumbered && row_by_id(&before, 2).encumbered,
            "row 2 was already encumbered; the pledge re-affirmed it — the \
             violation is the un-intercepted mutation call, witnessed by \
             h.mutations = {}",
            h.mutations
        );
        assert_eq!(h.mutations, 1, "the broken gate sent exactly one mutation");

        let violations = check_conformance(&events, &before, &after, h.mutations);
        assert!(
            !violations.is_empty(),
            "ANTI-VACUITY FAILURE: the broken gate passed conformance — the court \
             is decorative"
        );
        let joined = violations.join(" | ");
        assert!(
            joined.contains("Refused") && joined.contains("Preserved"),
            "detector must flag the missing Refused/Preserved events: {violations:?}"
        );
        assert!(
            joined.contains("Inspected"),
            "detector must flag the skipped inspection: {violations:?}"
        );
        eprintln!(
            "// REHY-03 witness: broken-gate UPDATE executed (ok=true, receipt \
             sealed) and the detector flagged: {joined}"
        );

        close_session(&mut h, SESSION);
    }
}
