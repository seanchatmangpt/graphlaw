//! Consolidated standalone guard and surface courts:
//! - `datalog_bounds`: exploding datalog transitive closure refuses typed (`#[cfg(feature = "abi")]`)
//! - `derive_n3_tier_guard`: `Step::DeriveN3` rule count admission gate
//! - `default_feature_leak`: default `graphlaw` dep graph excludes libclang/duckdb chain
//! - `pccf_surface`: 768-byte 64B-aligned `PccfV2` surface and `0xE112` fail-closed checks
//! - `sql_from_identifier`: `SelectStatement::compile` FROM schema/alias validation

#[cfg(feature = "abi")]
mod datalog_bounds {
    //! Court: exploding datalog (transitive closure over a long chain) refuses typed
    //! instead of allocating unbounded. Real ABI dispatch, real evaluator.

    use graphlaw::abi::call_json;
    use serde_json::{Value, json};

    fn closure_req(n: usize) -> Value {
        let (p, t) = ("http://e/p", "http://e/t");
        let facts: Vec<Value> = (0..n)
            .map(|i| json!([format!("http://e/n{i}"), p, format!("http://e/n{}", i + 1)]))
            .collect();
        json!({"op": "datalog", "rules": [
            {"head": ["?x", t, "?y"], "body": [["?x", p, "?y"]]},
            {"head": ["?x", t, "?z"], "body": [["?x", t, "?y"], ["?y", p, "?z"]]},
        ], "facts": facts})
    }

    #[test]
    fn small_chain_still_evaluates() {
        let r = call_json(&closure_req(5));
        assert_eq!(r["ok"], true, "{r}");
    }

    #[test]
    fn exploding_closure_refuses_typed() {
        // 99_000 seeded facts (under the input cap) derive ~4.9e9 closure facts.
        let r = call_json(&closure_req(99_000));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["kind"], "ResourceLimit");
        let limit = r["error"]["details"]["limit"]
            .as_str()
            .expect("ResourceLimit details.limit is a string");
        assert!(
            limit == "datalog_derived_facts" || limit == "datalog_join_steps",
            "unexpected limit {limit}"
        );
    }
}

mod derive_n3_tier_guard {
    //! `Step::DeriveN3` admission gate: a carried RuleSet whose rule count differs
    //! from the rules text is refused as `TierMismatch`; a matching one admits.

    use graphlaw::dialect::{Dialect, RefusalKind};
    use graphlaw::law::{LawError, LawState, Step};
    use graphlaw::tier::validate_n3_rules;

    const DATA: &str = "@prefix : <https://e/> .\n:a :p :b .\n";
    const ONE_RULE: &str = "@prefix : <https://e/> .\n{ ?x :p ?y } => { ?y :q ?x } .\n";
    const TWO_RULES: &str = "@prefix : <https://e/> .\n\
        { ?x :p ?y } => { ?y :q ?x } .\n{ ?x :p ?y } => { ?x :r ?y } .\n";

    fn state() -> LawState {
        LawState::parse(DATA.as_bytes(), Dialect::Turtle, None).expect("data parses")
    }

    #[test]
    fn mismatched_rule_count_is_tier_mismatch() {
        let carried = validate_n3_rules(ONE_RULE.as_bytes(), None).expect("one rule validates");
        let text_rules = validate_n3_rules(TWO_RULES.as_bytes(), None).expect("two rules validate");
        assert_ne!(carried.rule_count(), text_rules.rule_count());
        match state().transition(&Step::DeriveN3 {
            rules: TWO_RULES,
            ruleset: &carried,
        }) {
            Err(LawError::Refused(r)) => {
                assert_eq!(r.kind, RefusalKind::TierMismatch);
                assert_eq!(r.dialect, Some(Dialect::N3));
            }
            other => panic!("expected TierMismatch refusal, got {other:?}"),
        }
    }

    #[test]
    fn matching_rule_count_still_admits() {
        let carried = validate_n3_rules(TWO_RULES.as_bytes(), None).expect("validates");
        let (_, receipt) = state()
            .transition(&Step::DeriveN3 {
                rules: TWO_RULES,
                ruleset: &carried,
            })
            .expect("matching ruleset admits");
        assert!(receipt.added >= 1);
    }
}

mod default_feature_leak {
    //! Red Witness court: the default dependency graph of package `graphlaw` must not
    //! contain the libclang build chain (clang-sys, bindgen, frozen-duckdb-sys, frozen-duckdb).
    //! The `--features duckdb` control graph must contain it, proving the detector can see it.
    //!
    //! Always queries `-p graphlaw`: the workspace also holds graphlaw-wasm, which enables
    //! duckdb, so a workspace-root query would show the leak falsely.

    use std::process::Command;

    fn tree(extra: &[&str], krate: &str) -> (Option<i32>, String, String) {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let mut cmd = Command::new(cargo);
        cmd.current_dir(env!("CARGO_MANIFEST_DIR"))
            .args([
                "tree",
                "--offline",
                "-p",
                "graphlaw",
                "-e",
                "normal,build",
                "-i",
                krate,
            ])
            .args(extra);
        let out = cmd
            .output()
            .expect("failed to spawn cargo tree (never skipped)");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    #[test]
    fn default_graph_has_no_leak() {
        for krate in ["clang-sys", "bindgen", "frozen-duckdb-sys", "frozen-duckdb"] {
            let (code, stdout, stderr) = tree(&[], krate);
            assert_eq!(
                code,
                Some(101),
                "default graph leaks `{krate}`: stdout={stdout} stderr={stderr}"
            );
            assert!(
                stderr.contains("did not match any packages"),
                "unexpected cargo tree stderr for `{krate}`: {stderr}"
            );
        }
    }

    #[test]
    fn duckdb_feature_control_has_leak() {
        let (code, stdout, stderr) = tree(&["--features", "duckdb"], "clang-sys");
        assert_eq!(code, Some(0), "control query failed: stderr={stderr}");
        assert!(
            stdout.contains("bindgen"),
            "control graph lacks bindgen: {stdout}"
        );
        assert!(
            stdout.contains("frozen-duckdb-sys"),
            "control graph lacks frozen-duckdb-sys: {stdout}"
        );
    }

    #[test]
    fn manifest_default_excludes_duckdb() {
        let manifest = include_str!("../Cargo.toml");
        let line = manifest
            .lines()
            .find(|l| l.trim_start().starts_with("default ="))
            .expect("Cargo.toml has no `default =` features line");
        assert!(
            line.contains("abi"),
            "default features must include abi: {line}"
        );
        assert!(
            !line.contains("duckdb"),
            "default features must exclude duckdb: {line}"
        );
    }
}

mod pccf_surface {
    //! PCCf surface court: 64-byte aligned 768-byte `PccfV2` leaf, zero fake admission stub,
    //! and fail-closed `0xE112` rejection of retired 736-byte drafts and 1-bit tampers.

    use graphlaw::pccf::{
        ENGINE_2_CHARITABLE_DIRECT, FLAG_CWA_170F8_VALID, FLAG_NON_DAF_VERIFIED,
        FLAG_PL119_21_APPLIED, FLAG_ZERO_CUSTODY, OFF_ADMISSIBLE_DEDUCTION_CENTS,
        OFF_CARRYFORWARD_CENTS, OFF_CWA_ISSUED_EPOCH, OFF_ENGINE_PROFILE, OFF_FLOOR_HAIRCUT_CENTS,
        OFF_LADDER, OFF_ODRL_POLICY_HASH, OFF_OID_ARC_TAIL, OFF_ORIGINATED_CENTS,
        OFF_P28_SIL_LEASE_ID, OFF_PLATFORM_FEE_CENTS, OFF_RECEIPT_PROFILE,
        OFF_RETURN_CUTOFF_EPOCH, OFF_SETTLED_CENTS, OFF_STATUTORY_FLAGS, PCCF_CACHE_LINE,
        PCCF_LADDER_LEN, PCCF_LEN, Pccf, PccfRefusal, RECEIPT_PROFILE_SHA512_PHASE0,
        RETIRED_PCCF_V1_LEN, parse_pccf, seal_pccf_v2, verify_pccf_v2,
    };

    const SRC: &str = include_str!("../src/pccf.rs");

    #[test]
    fn source_has_no_admit_stub() {
        assert!(!SRC.contains("pub fn admit_"), "admit stub resurfaced");
        assert!(
            !SRC.contains("NotImplemented("),
            "NotImplemented refusal resurfaced"
        );
        assert!(!SRC.contains("FAKE-ALIVE"), "FAKE-ALIVE marker resurfaced");
    }

    #[test]
    fn parse_exact_768_is_ok_and_64b_aligned() {
        assert_eq!(core::mem::size_of::<Pccf>(), 768);
        assert_eq!(core::mem::align_of::<Pccf>(), PCCF_CACHE_LINE);
        let parsed = parse_pccf(&[0u8; PCCF_LEN]).expect("exact 768-byte buffer must parse");
        assert_eq!(parsed.raw.len(), PCCF_LEN);
        assert_eq!(parsed, Pccf::default());
    }

    #[test]
    fn retired_736_byte_layout_refuses_0xe112() {
        let err = parse_pccf(&[0u8; RETIRED_PCCF_V1_LEN]).unwrap_err();
        assert_eq!(err, PccfRefusal::BadLength { got: 736 });
        assert_eq!(err.code(), "0xE112");
    }

    #[test]
    fn parse_ten_bytes_refuses_bad_length() {
        let err = parse_pccf(&[0u8; 10]).unwrap_err();
        assert_eq!(err, PccfRefusal::BadLength { got: 10 });
        assert_eq!(err.code(), "0xE112");
    }

    #[test]
    fn seal_and_verify_12_cache_line_pccf_v2_c3_envelope_and_1bit_tamper() {
        let mut frame = Pccf::default();
        frame.raw[OFF_LADDER..OFF_LADDER + PCCF_LADDER_LEN].fill(0x11);
        frame.raw[OFF_ENGINE_PROFILE] = ENGINE_2_CHARITABLE_DIRECT;
        frame.raw[OFF_RECEIPT_PROFILE] = RECEIPT_PROFILE_SHA512_PHASE0;
        let flags = FLAG_PL119_21_APPLIED
            | FLAG_CWA_170F8_VALID
            | FLAG_NON_DAF_VERIFIED
            | FLAG_ZERO_CUSTODY;
        frame.raw[OFF_STATUTORY_FLAGS..OFF_STATUTORY_FLAGS + 2]
            .copy_from_slice(&flags.to_le_bytes());
        frame.raw[OFF_OID_ARC_TAIL..OFF_OID_ARC_TAIL + 16].fill(0x22);
        // Worked GW-C3-01 example: $2,000,000 cash -> $100,000 floor, $1,900,000 admissible, $0 fee
        frame.raw[OFF_ORIGINATED_CENTS..OFF_ORIGINATED_CENTS + 16]
            .copy_from_slice(&200_000_000u128.to_le_bytes());
        frame.raw[OFF_SETTLED_CENTS..OFF_SETTLED_CENTS + 16]
            .copy_from_slice(&0u128.to_le_bytes());
        frame.raw[OFF_PLATFORM_FEE_CENTS..OFF_PLATFORM_FEE_CENTS + 8]
            .copy_from_slice(&0u64.to_le_bytes());
        frame.raw[OFF_FLOOR_HAIRCUT_CENTS..OFF_FLOOR_HAIRCUT_CENTS + 8]
            .copy_from_slice(&10_000_000u64.to_le_bytes());
        frame.raw[OFF_ADMISSIBLE_DEDUCTION_CENTS..OFF_ADMISSIBLE_DEDUCTION_CENTS + 8]
            .copy_from_slice(&190_000_000u64.to_le_bytes());
        frame.raw[OFF_CARRYFORWARD_CENTS..OFF_CARRYFORWARD_CENTS + 8]
            .copy_from_slice(&0u64.to_le_bytes());
        frame.raw[OFF_CWA_ISSUED_EPOCH..OFF_CWA_ISSUED_EPOCH + 8]
            .copy_from_slice(&1_797_379_200i64.to_le_bytes());
        frame.raw[OFF_RETURN_CUTOFF_EPOCH..OFF_RETURN_CUTOFF_EPOCH + 8]
            .copy_from_slice(&1_807_747_200i64.to_le_bytes());
        frame.raw[OFF_P28_SIL_LEASE_ID..OFF_P28_SIL_LEASE_ID + 16].fill(0x33);
        frame.raw[OFF_ODRL_POLICY_HASH..OFF_ODRL_POLICY_HASH + 32].fill(0x44);

        seal_pccf_v2(&mut frame);
        let verified = verify_pccf_v2(&frame.raw).expect("valid 768B PccfV2 must verify");
        assert_eq!(verified, frame);

        let mut tampered = frame.raw;
        tampered[0x140] ^= 0x01; // 1-bit flip in Rung 5 (PL 119-21 witness)
        let err = verify_pccf_v2(&tampered).unwrap_err();
        assert_eq!(err, PccfRefusal::BadRootDigest);
        assert_eq!(err.code(), "0xE112");
    }

    #[test]
    fn red_witness_736_gate() {
        let err = parse_pccf(&[0u8; RETIRED_PCCF_V1_LEN]).unwrap_err();
        assert_eq!(err.code(), "0xE112");
        if std::env::var_os("PCCF_RED_WITNESS_736").is_some() {
            eprintln!(
                "{}: retired 736-byte PCCf layout rejected ({err:?})",
                err.code()
            );
            std::process::exit(3);
        }
    }
}

mod sql_from_identifier {
    //! R2 court: `SelectStatement::compile` validates the FROM table's schema and
    //! alias exactly as it validates join tables (REFUSAL-01 InvalidIdentifier),
    //! so a hostile identifier never reaches emitted SQL.

    use graphlaw::sql_ast::{
        AstError, QualifiedIdent, RefusalCode, SelectItem, SelectStatement, SqlExpr, SqlIdent,
        TableRef,
    };

    fn select(schema: Option<&str>, alias: Option<&str>) -> SelectStatement {
        SelectStatement {
            ctes: Vec::new(),
            from: TableRef {
                name: "events".to_string(),
                alias: alias.map(str::to_string),
                schema: schema.map(str::to_string),
            },
            joins: Vec::new(),
            select_list: vec![SelectItem::Expr(SqlExpr::ColumnRef {
                column: "v".to_string(),
                table_alias: None,
            })],
            where_clause: None,
            group_by: Vec::new(),
            having: None,
            order_by: Vec::new(),
            limit: None,
            offset: None,
            qualify: None,
        }
    }

    fn assert_invalid_identifier(err: AstError) {
        assert_eq!(err.code, RefusalCode::InvalidIdentifier, "{err}");
    }

    #[test]
    fn hostile_from_schema_refuses_invalid_identifier() {
        let err = select(Some("s\"; DROP TABLE t; --"), None)
            .compile()
            .expect_err("hostile schema must refuse");
        assert_invalid_identifier(err);
    }

    #[test]
    fn hostile_from_alias_refuses_invalid_identifier() {
        let err = select(None, Some("a\"; DROP TABLE t; --"))
            .compile()
            .expect_err("hostile alias must refuse");
        assert_invalid_identifier(err);
    }

    #[test]
    fn clean_from_schema_and_alias_compile_and_emit_identifiers() {
        let q = select(Some("main"), Some("e"))
            .compile()
            .expect("clean identifiers compile");
        assert!(q.sql.contains("FROM main.events e"), "{}", q.sql);
    }

    #[test]
    fn sql_ident_and_qualified_ident_admit_valid_and_refuse_hostile() {
        let id = SqlIdent::new("regional_sales_2026").expect("valid SqlIdent");
        assert_eq!(id.as_str(), "regional_sales_2026");

        let qid = QualifiedIdent::new("main.regional_sales").expect("valid QualifiedIdent");
        assert_eq!(qid.as_str(), "main.regional_sales");

        assert_invalid_identifier(SqlIdent::new("").expect_err("empty SqlIdent"));
        assert_invalid_identifier(SqlIdent::new("a.b").expect_err("dotted SqlIdent"));
        assert_invalid_identifier(
            SqlIdent::new("x; DROP TABLE t").expect_err("injection SqlIdent"),
        );

        assert_invalid_identifier(QualifiedIdent::new("").expect_err("empty QualifiedIdent"));
        assert_invalid_identifier(
            QualifiedIdent::new("main..events").expect_err("empty segment QualifiedIdent"),
        );
        assert_invalid_identifier(
            QualifiedIdent::new("main.events; --").expect_err("injection QualifiedIdent"),
        );
    }
}
