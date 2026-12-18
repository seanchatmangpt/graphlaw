//! Court: duckdb op policy seams (wasm ATTACH refusal, memory split, path
//! allowlist for views/COPY, incremental page-byte cap).
//!
//! The `cfg(target_arch = "wasm32")` branch cannot execute on a native host;
//! its body is the cfg-independent `enforce_policy_wasm_branch`, executed
//! here, plus native tests of the pure allowlist the split shares.

use graphlaw::duckdb_op::{
    MAX_SESSIONS, conn_memory_limit_mib, enforce_attach_policy_with, enforce_copy_policy_with,
    enforce_path_policy_with, enforce_policy_wasm_branch, enforce_purrdf_dir_policy_with,
    gate_purrdf_dir_request_with, path_under_roots, reject_multi_statement,
};

fn root() -> String {
    let d = std::env::temp_dir().join(format!("graphlaw-wasm-policy-{}", std::process::id()));
    std::fs::create_dir_all(&d).expect("root dir");
    std::fs::canonicalize(&d)
        .expect("canon")
        .to_string_lossy()
        .into_owned()
}

#[test]
fn path_inside_root_admits_outside_refuses() {
    let r = root();
    let f = format!("{r}/a.csv");
    std::fs::write(&f, "x\n1\n").expect("write");
    assert!(path_under_roots(&f, &r, false));
    assert!(path_under_roots(&format!("{r}/*.csv"), &r, false));
    assert!(!path_under_roots("/etc/passwd", &r, false));
    assert!(!path_under_roots(&format!("{r}/../etc/passwd"), &r, false));
    assert!(!path_under_roots("/etc/*.conf", &r, false));
    assert!(!path_under_roots("relative.csv", &r, false));
    assert!(!path_under_roots(&f, "", false));
}

#[test]
fn env_unset_and_env_empty_are_both_closed_for_mounts() {
    let err = enforce_path_policy_with("/etc/passwd", None, false).expect_err("unset is closed");
    assert!(format!("{err:?}").contains("GRAPHLAW_ATTACH_ROOTS"));
    let err = enforce_path_policy_with("/etc/passwd", Some(""), false).expect_err("closed");
    assert!(format!("{err:?}").contains("GRAPHLAW_ATTACH_ROOTS"));
}

#[test]
fn unset_roots_refuse_a_view_glob_even_for_a_real_file() {
    let r = root();
    let f = format!("{r}/unset-roots.csv");
    std::fs::write(&f, "x\n1\n").expect("write");
    let glob = format!("{r}/*.csv");
    // The identical glob is admitted under an explicit root...
    assert_eq!(
        enforce_path_policy_with(&glob, Some(&r), false).map_err(|e| format!("{e:?}")),
        Ok(())
    );
    // ...and refused with roots unset (no open default).
    let err = enforce_path_policy_with(&glob, None, false).expect_err("unset refuses glob");
    assert!(format!("{err:?}").contains("GRAPHLAW_ATTACH_ROOTS"));
    let err = enforce_path_policy_with(&f, None, false).expect_err("unset refuses literal");
    assert!(format!("{err:?}").contains("GRAPHLAW_ATTACH_ROOTS"));
}

#[test]
fn copy_to_and_from_go_through_the_allowlist() {
    let r = root();
    let ok_to = format!("COPY (SELECT 'x' AS a) TO '{r}/out.csv' (FORMAT CSV)");
    assert!(
        enforce_copy_policy_with(&ok_to, Some(&r)).is_ok(),
        "missing leaf under root"
    );
    let bad_to = "COPY (SELECT 1) TO '/tmp/escape-graphlaw.csv'";
    assert!(enforce_copy_policy_with(bad_to, Some(&r)).is_err());
    let bad_from = "COPY t FROM '/etc/passwd'";
    assert!(enforce_copy_policy_with(bad_from, Some(&r)).is_err());
    // decoy literal inside the subquery does not satisfy the check
    let decoy = format!("COPY (SELECT '{r}/x') TO '/tmp/escape-graphlaw.csv'");
    assert!(enforce_copy_policy_with(&decoy, Some(&r)).is_err());
    // non-COPY statements are untouched; unset roots refuse COPY paths
    assert_eq!(
        enforce_copy_policy_with("SELECT 1", Some(&r)).map_err(|e| format!("{e:?}")),
        Ok(())
    );
    assert_eq!(
        enforce_copy_policy_with("SELECT 1", None).map_err(|e| format!("{e:?}")),
        Ok(())
    );
    assert!(enforce_copy_policy_with(bad_to, None).is_err());
    assert!(enforce_copy_policy_with(&ok_to, None).is_err());
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("graphlaw-w81-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("scratch");
    std::fs::canonicalize(&d).expect("canon")
}

#[cfg(unix)]
#[test]
fn symlink_in_glob_directory_segment_is_refused() {
    let base = scratch("glob");
    let r = base.join("root");
    let outside = base.join("outside");
    std::fs::create_dir_all(r.join("good")).expect("good");
    std::fs::create_dir_all(&outside).expect("outside");
    std::fs::write(r.join("good/x.csv"), "a\n1\n").expect("w");
    std::fs::write(outside.join("x.csv"), "a\n2\n").expect("w");
    std::os::unix::fs::symlink(&outside, r.join("evil")).expect("symlink dir");
    let rs = r.to_string_lossy().into_owned();
    let glob = format!("{rs}/*/x.csv");
    assert!(
        enforce_path_policy_with(&glob, Some(&rs), false).is_err(),
        "non-final wildcard"
    );
    // final-segment glob whose match is a symlink to a file outside roots
    std::os::unix::fs::symlink(outside.join("x.csv"), r.join("good/leak.csv"))
        .expect("symlink file");
    let g2 = format!("{rs}/good/*.csv");
    assert!(
        enforce_path_policy_with(&g2, Some(&rs), false).is_err(),
        "matched symlink escapes"
    );
    std::fs::remove_file(r.join("good/leak.csv")).expect("rm");
    assert!(
        enforce_path_policy_with(&g2, Some(&rs), false).is_ok(),
        "clean glob admits"
    );
    let _ = std::fs::remove_dir_all(&base);
}

fn populate_layout(d: &std::path::Path) {
    std::fs::create_dir_all(d).expect("layout dir");
    for t in purrdf_columnar::Table::ALL {
        std::fs::write(d.join(t.file_name()), b"").expect("layout file");
    }
}

#[test]
fn purrdf_parquet_dir_outside_roots_refused() {
    let base = scratch("purrdf");
    let r = base.join("root");
    let outside = base.join("outside");
    std::fs::create_dir_all(&r).expect("root");
    std::fs::create_dir_all(&outside).expect("outside");
    let rs = r.to_string_lossy().into_owned();
    // Positive control: identical full layout inside roots is ADMITTED,
    // outside roots is REFUSED (policy seam; file validity is mount-time).
    let inside_dir = r.join("pq");
    let outside_dir = outside.join("pq");
    populate_layout(&inside_dir);
    populate_layout(&outside_dir);
    assert!(
        enforce_purrdf_dir_policy_with(&inside_dir, Some(&rs)).is_ok(),
        "control admits"
    );
    assert!(enforce_purrdf_dir_policy_with(&outside_dir, Some(&rs)).is_err());
    // The exec_on seam: same gate, request-shaped.
    let req = serde_json::json!({ "purrdf_parquet_dir": inside_dir.to_string_lossy() });
    let got = gate_purrdf_dir_request_with(&req, Some(&rs)).expect("admitted");
    assert_eq!(got.as_deref(), Some(inside_dir.as_path()));
    let bad = serde_json::json!({ "purrdf_parquet_dir": outside_dir.to_string_lossy() });
    assert!(gate_purrdf_dir_request_with(&bad, Some(&rs)).is_err());
    assert!(
        gate_purrdf_dir_request_with(&serde_json::json!({}), Some(&rs))
            .expect("none")
            .is_none()
    );
    assert!(enforce_purrdf_dir_policy_with(&outside, Some(&rs)).is_err());
    assert!(
        enforce_purrdf_dir_policy_with(&r, None).is_err(),
        "unset roots fail closed"
    );
    assert!(
        enforce_purrdf_dir_policy_with(&r, Some("")).is_err(),
        "empty roots fail closed"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn multi_statement_copy_attach_is_refused() {
    let r = root();
    let sql = format!("COPY t TO '{r}/o.csv'; ATTACH '/evil'");
    assert!(enforce_copy_policy_with(&sql, Some(&r)).is_err());
    let sql2 = format!("COPY (SELECT 1) TO '{r}/o2.csv'; -- c\n SELECT 1");
    assert!(enforce_copy_policy_with(&sql2, Some(&r)).is_err());
    // a trailing semicolon and a `;` inside a literal stay admitted
    let ok = format!("COPY (SELECT ';') TO '{r}/o3.csv';  ");
    assert_eq!(
        enforce_copy_policy_with(&ok, Some(&r)).map_err(|e| format!("{e:?}")),
        Ok(())
    );
}

#[test]
fn lexer_bypasses_are_refused() {
    let r = root();
    // dollar-quote hides a `'`; the `;` after is top level
    let d1 = "SELECT $$ ' $$; ATTACH '/evil' AS x";
    assert!(reject_multi_statement(d1).is_err());
    assert!(enforce_attach_policy_with(d1, Some(&r)).is_err());
    assert!(enforce_copy_policy_with(d1, Some(&r)).is_err());
    let d2 = "SELECT $tag$ ' $$ $tag$; ATTACH '/evil' AS x";
    assert!(reject_multi_statement(d2).is_err());
    // E'\'' keeps the string open past the escaped quote
    let e1 = "SELECT E'\\''; ATTACH '/evil' AS x";
    assert!(reject_multi_statement(e1).is_err());
    assert!(enforce_attach_policy_with(e1, Some(&r)).is_err());
    // `;;`
    assert!(reject_multi_statement("SELECT 1;;").is_err());
    // multi-statement through the attach seam
    assert!(enforce_attach_policy_with("SELECT 1; ATTACH 'f' AS evil", Some(&r)).is_err());
    // admitted shapes: `;` inside every literal kind, one trailing `;`
    for ok in [
        "SELECT $$;$$",
        "SELECT $t$ ; $t$;",
        "SELECT E'\\';';",
        "SELECT 'a'';b', \"x;y\" /* ; /* ; */ ; */ -- ;\n;",
    ] {
        assert_eq!(
            reject_multi_statement(ok).map_err(|e| format!("{e:?}")),
            Ok(()),
            "{ok}"
        );
    }
    // `$1` parameter is not a dollar quote
    assert!(reject_multi_statement("SELECT $1; SELECT 2").is_err());
}

#[test]
fn glob_recursion_and_remote_urls_are_refused() {
    let r = root();
    std::fs::write(format!("{r}/g.csv"), "x\n").expect("w");
    assert!(!path_under_roots(&format!("{r}/**"), &r, false));
    assert!(!path_under_roots(&format!("{r}/**/*.csv"), &r, false));
    assert!(!path_under_roots(&format!("{r}/a**.csv"), &r, false));
    assert!(!path_under_roots("s3://b/x", &r, false));
    assert!(!path_under_roots("https://h/x.parquet", &r, false));
    assert!(enforce_path_policy_with("s3://b/x", Some("s3://b"), false).is_err());
    let copy = "COPY t FROM 's3://b/x.parquet'";
    assert!(enforce_copy_policy_with(copy, Some(&r)).is_err());
    assert!(
        path_under_roots(&format!("{r}/g.csv"), &r, false),
        "control"
    );
}

#[test]
fn e_string_escape_bypasses_are_refused_for_copy_and_attach() {
    let r = root();
    std::fs::write(format!("{r}/real.db"), b"").expect("w");
    // Hex, octal and unicode escapes decode differently in the engine.
    for esc in ["\\x2f", "\\057", "\\u002f", "\\056", "\\n"] {
        let copy = format!("COPY t TO E'{r}/.{esc}..{esc}out.csv'");
        assert!(enforce_copy_policy_with(&copy, Some(&r)).is_err(), "{copy}");
        let attach = format!("ATTACH E'{r}/real{esc}.db' AS x");
        assert!(
            enforce_attach_policy_with(&attach, Some(&r)).is_err(),
            "{attach}"
        );
    }
    let hex_dotdot = format!("COPY t TO E'{r}/.\\x2f..\\x2fout.csv'");
    assert!(enforce_copy_policy_with(&hex_dotdot, Some(&r)).is_err());
    // Isolation: the lexer-decoded text (`\a` -> `a`) is an in-root path
    // (`real.db` exists; `out.csv` is an allowed missing leaf), so ONLY the
    // bad-escape rule can refuse.
    let iso_attach = format!("ATTACH E'{r}/re\\al.db' AS x");
    let err = enforce_attach_policy_with(&iso_attach, Some(&r)).expect_err("bad_escape");
    assert!(format!("{err:?}").contains("backslash escape"), "{err:?}");
    let iso_copy = format!("COPY t TO E'{r}/o\\ut.csv'");
    let err = enforce_copy_policy_with(&iso_copy, Some(&r)).expect_err("bad_escape");
    assert!(format!("{err:?}").contains("backslash escape"), "{err:?}");
    // Same text without the escape admits.
    assert_eq!(
        enforce_attach_policy_with(&format!("ATTACH E'{r}/real.db' AS x"), Some(&r))
            .map_err(|e| format!("{e:?}")),
        Ok(())
    );
    // Control: E-string with only `\\` / `\'` escapes and a plain in-root path admits.
    let ok = format!("COPY t TO E'{r}/out-ok.csv'");
    assert_eq!(
        enforce_copy_policy_with(&ok, Some(&r)).map_err(|e| format!("{e:?}")),
        Ok(()),
        "control"
    );
    let ok_attach = format!("ATTACH E'{r}/real.db' AS x");
    assert!(
        enforce_attach_policy_with(&ok_attach, Some(&r)).is_ok(),
        "attach control"
    );
}

fn msg<T: std::fmt::Debug>(r: Result<(), T>) -> String {
    format!("{:?}", r.expect_err("expected refusal"))
}

#[test]
fn cr_terminated_line_comment_does_not_hide_a_statement() {
    let r = root();
    // `\r` ends a `--` comment: the `;` after it is a top-level separator.
    let sql = "SELECT 1 -- c\r; ATTACH '/evil' AS x";
    assert!(msg(reject_multi_statement(sql)).contains("multi-statement"));
    // leading comment ended by `\r` exposes the real leading keyword
    let attach = "-- c\rATTACH '/etc/evil' AS x";
    assert!(
        msg(enforce_attach_policy_with(attach, Some(&r))).contains("outside GRAPHLAW_ATTACH_ROOTS")
    );
    // control: comment ended by `\n` is unchanged, and a `;` inside the comment text stays hidden
    assert_eq!(
        reject_multi_statement("SELECT 1 -- ; x\r\n").map_err(|e| format!("{e:?}")),
        Ok(())
    );
}

#[test]
fn unicode_escape_path_literals_are_refused() {
    let r = root();
    std::fs::write(format!("{r}/real.db"), b"").expect("w");
    let copy = format!("COPY t TO U&'{r}/o.csv'");
    let m = msg(enforce_copy_policy_with(&copy, Some(&r)));
    assert!(m.contains("U& unicode-escape"), "{m}");
    let attach = format!("ATTACH U&'{r}/real.db' AS x");
    let m = msg(enforce_attach_policy_with(&attach, Some(&r)));
    assert!(m.contains("U& unicode-escape"), "{m}");
    // lowercase prefix
    let m = msg(enforce_copy_policy_with(
        &format!("COPY t FROM u&'{r}/real.db'"),
        Some(&r),
    ));
    assert!(m.contains("U& unicode-escape"), "{m}");
    // controls: plain literals with the same text admit
    assert_eq!(
        enforce_copy_policy_with(&format!("COPY t TO '{r}/o.csv'"), Some(&r))
            .map_err(|e| format!("{e:?}")),
        Ok(())
    );
    assert_eq!(
        enforce_attach_policy_with(&format!("ATTACH '{r}/real.db' AS x"), Some(&r))
            .map_err(|e| format!("{e:?}")),
        Ok(())
    );
}

#[test]
fn copy_subquery_file_readers_go_through_the_allowlist() {
    let r = root();
    std::fs::write(format!("{r}/in.csv"), "x\n1\n").expect("w");
    for f in [
        "read_csv",
        "read_csv_auto",
        "read_parquet",
        "read_json",
        "read_json_auto",
        "read_text",
        "read_blob",
        "glob",
        "parquet_scan",
        "sniff_csv",
    ] {
        let bad = format!("COPY (SELECT * FROM {f}('/etc/passwd')) TO '{r}/o'");
        let m = msg(enforce_copy_policy_with(&bad, Some(&r)));
        assert!(
            m.contains("outside GRAPHLAW_ATTACH_ROOTS allowlist: /etc/passwd"),
            "{f}: {m}"
        );
        let ok = format!("COPY (SELECT * FROM {f}('{r}/in.csv')) TO '{r}/o'");
        assert!(
            enforce_copy_policy_with(&ok, Some(&r)).is_ok(),
            "control {f}"
        );
    }
    // list argument, uppercase, quoted function name, replacement scan
    let list = format!("COPY (SELECT * FROM read_csv(['{r}/in.csv', '/etc/passwd'])) TO '{r}/o'");
    assert!(msg(enforce_copy_policy_with(&list, Some(&r))).contains("/etc/passwd"));
    let up = format!("COPY (SELECT * FROM READ_CSV('/etc/passwd')) TO '{r}/o'");
    assert!(msg(enforce_copy_policy_with(&up, Some(&r))).contains("/etc/passwd"));
    let q = format!("COPY (SELECT * FROM \"read_csv\"('/etc/passwd')) TO '{r}/o'");
    assert!(msg(enforce_copy_policy_with(&q, Some(&r))).contains("/etc/passwd"));
    let scan = format!("COPY (SELECT * FROM '/etc/passwd') TO '{r}/o'");
    assert!(msg(enforce_copy_policy_with(&scan, Some(&r))).contains("/etc/passwd"));
    let scan_ok = format!("COPY (SELECT * FROM '{r}/in.csv') TO '{r}/o'");
    assert!(
        enforce_copy_policy_with(&scan_ok, Some(&r)).is_ok(),
        "control"
    );
    // keyword argument literals after the path are not paths
    let kw = format!("COPY (SELECT * FROM read_csv('{r}/in.csv', delim=',')) TO '{r}/o'");
    assert_eq!(
        enforce_copy_policy_with(&kw, Some(&r)).map_err(|e| format!("{e:?}")),
        Ok(()),
        "control"
    );
    // non-literal first argument
    let nl = format!("COPY (SELECT * FROM read_csv(p)) TO '{r}/o'");
    assert!(msg(enforce_copy_policy_with(&nl, Some(&r))).contains("non-literal copy target"));
}

#[test]
fn non_literal_copy_target_is_refused() {
    let r = root();
    for bad in [
        "COPY t TO stdout",
        "COPY t FROM STDIN",
        "COPY t TO (SELECT 1)",
        "COPY t TO 1",
    ] {
        let m = msg(enforce_copy_policy_with(bad, Some(&r)));
        assert!(m.contains("non-literal copy target"), "{bad}: {m}");
    }
    // control: literal target admits
    assert_eq!(
        enforce_copy_policy_with(&format!("COPY t TO '{r}/lit.csv'"), Some(&r))
            .map_err(|e| format!("{e:?}")),
        Ok(())
    );
}

const OUTSIDE: &str = "outside GRAPHLAW_ATTACH_ROOTS allowlist";

#[test]
fn quoted_identifier_replacement_scan_is_policy_checked() {
    let r = root();
    std::fs::write(format!("{r}/in.csv"), "x\n1\n").expect("w");
    let bad = format!("COPY (SELECT * FROM \"/etc/passwd.csv\") TO '{r}/o'");
    let m = msg(enforce_copy_policy_with(&bad, Some(&r)));
    assert!(m.contains(OUTSIDE) && m.contains("/etc/passwd.csv"), "{m}");
    let bad_join = format!("COPY (SELECT * FROM t JOIN \"/etc/passwd.csv\" ON true) TO '{r}/o'");
    let m = msg(enforce_copy_policy_with(&bad_join, Some(&r)));
    assert!(m.contains("/etc/passwd.csv"), "{m}");
    let ok = format!("COPY (SELECT * FROM \"{r}/in.csv\") TO '{r}/o'");
    assert_eq!(
        enforce_copy_policy_with(&ok, Some(&r)).map_err(|e| format!("{e:?}")),
        Ok(()),
        "control"
    );
    // an alias after AS is not a table position
    let alias = format!("COPY (SELECT * FROM '{r}/in.csv' AS \"/etc/a\") TO '{r}/o'");
    assert!(
        enforce_copy_policy_with(&alias, Some(&r)).is_ok(),
        "alias control"
    );
}

#[test]
fn comma_join_from_list_is_policy_checked() {
    let r = root();
    std::fs::write(format!("{r}/in.csv"), "x\n1\n").expect("w");
    let bad = format!("COPY (SELECT * FROM t, '/etc/x.csv') TO '{r}/o'");
    let m = msg(enforce_copy_policy_with(&bad, Some(&r)));
    assert!(m.contains(OUTSIDE) && m.contains("/etc/x.csv"), "{m}");
    let bad_q = format!("COPY (SELECT * FROM a, b, \"/etc/x.csv\" WHERE 1=1) TO '{r}/o'");
    assert!(msg(enforce_copy_policy_with(&bad_q, Some(&r))).contains("/etc/x.csv"));
    let after_on = format!("COPY (SELECT * FROM a JOIN b ON a.i = b.i, '/etc/x.csv') TO '{r}/o'");
    assert!(msg(enforce_copy_policy_with(&after_on, Some(&r))).contains("/etc/x.csv"));
    let ok = format!("COPY (SELECT * FROM t, '{r}/in.csv') TO '{r}/o'");
    assert_eq!(
        enforce_copy_policy_with(&ok, Some(&r)).map_err(|e| format!("{e:?}")),
        Ok(()),
        "control"
    );
    // literals after the from-list ended are not table positions
    let tail = format!("COPY (SELECT * FROM t WHERE a IN ('x', 'y') ORDER BY 1, 2) TO '{r}/o'");
    assert_eq!(
        enforce_copy_policy_with(&tail, Some(&r)).map_err(|e| format!("{e:?}")),
        Ok(()),
        "control"
    );
}

#[test]
fn file_reader_first_argument_must_be_exactly_one_literal() {
    let r = root();
    std::fs::write(format!("{r}/in.csv"), "x\n1\n").expect("w");
    let concat = format!(
        "COPY (SELECT * FROM read_csv('{r}/' || chr(46) || chr(46) || chr(47) || 'etc/passwd')) TO '{r}/o'"
    );
    let m = msg(enforce_copy_policy_with(&concat, Some(&r)));
    assert!(m.contains("non-literal copy target"), "{m}");
    let call = format!("COPY (SELECT * FROM read_csv(concat('{r}/', 'x'))) TO '{r}/o'");
    assert!(msg(enforce_copy_policy_with(&call, Some(&r))).contains("non-literal copy target"));
    let bad_list = format!("COPY (SELECT * FROM read_csv(['{r}/in.csv' || 'x'])) TO '{r}/o'");
    assert!(msg(enforce_copy_policy_with(&bad_list, Some(&r))).contains("non-literal copy target"));
    let empty = format!("COPY (SELECT * FROM read_csv([])) TO '{r}/o'");
    assert!(msg(enforce_copy_policy_with(&empty, Some(&r))).contains("non-literal copy target"));
    // controls: one literal, a list of literals, trailing keyword arguments
    for ok in [
        format!("read_csv('{r}/in.csv')"),
        format!("read_csv(['{r}/in.csv', '{r}/in.csv'])"),
        format!("read_csv('{r}/in.csv', header = true)"),
    ] {
        let sql = format!("COPY (SELECT * FROM {ok}) TO '{r}/o'");
        assert!(
            enforce_copy_policy_with(&sql, Some(&r)).is_ok(),
            "control {ok}"
        );
    }
}

#[test]
fn extended_file_reading_functions_are_policy_checked() {
    let r = root();
    std::fs::write(format!("{r}/in.csv"), "x\n1\n").expect("w");
    for f in [
        "parquet_file_metadata",
        "parquet_kv_metadata",
        "parquet_bloom_probe",
        "read_xlsx",
        "st_read",
        "delta_scan",
        "iceberg_scan",
        "sqlite_scan",
        "sqlite_attach",
    ] {
        let bad = format!("COPY (SELECT * FROM {f}('/etc/passwd')) TO '{r}/o'");
        let m = msg(enforce_copy_policy_with(&bad, Some(&r)));
        assert!(m.contains(OUTSIDE) && m.contains("/etc/passwd"), "{f}: {m}");
        let ok = format!("COPY (SELECT * FROM {f}('{r}/in.csv')) TO '{r}/o'");
        assert!(
            enforce_copy_policy_with(&ok, Some(&r)).is_ok(),
            "control {f}"
        );
    }
}

#[test]
fn non_copy_statements_go_through_the_file_scan_policy() {
    let r = root();
    std::fs::write(format!("{r}/in.csv"), "x\n1\n").expect("w");
    let bad = [
        "SELECT * FROM read_csv('/etc/passwd')".to_string(),
        "WITH w AS (SELECT * FROM read_csv('/etc/passwd')) SELECT * FROM w".to_string(),
        "CREATE VIEW v AS SELECT * FROM read_parquet('/etc/p.parquet')".to_string(),
        "INSERT INTO t SELECT * FROM '/etc/passwd.csv'".to_string(),
        "SELECT * FROM t, '/etc/passwd.csv'".to_string(),
        "SELECT * FROM \"/etc/passwd.csv\"".to_string(),
    ];
    for sql in &bad {
        let m = msg(enforce_copy_policy_with(sql, Some(&r)));
        assert!(m.contains(OUTSIDE) && m.contains("/etc/"), "{sql}: {m}");
    }
    let m = msg(enforce_copy_policy_with(
        "SELECT * FROM read_csv(p)",
        Some(&r),
    ));
    assert!(m.contains("non-literal copy target"), "{m}");
    // EXPORT / IMPORT DATABASE
    let m = msg(enforce_copy_policy_with(
        "EXPORT DATABASE '/etc/x'",
        Some(&r),
    ));
    assert!(m.contains(OUTSIDE) && m.contains("/etc/x"), "{m}");
    let m = msg(enforce_copy_policy_with(
        "IMPORT DATABASE '/etc/x'",
        Some(&r),
    ));
    assert!(m.contains(OUTSIDE) && m.contains("/etc/x"), "{m}");
    let m = msg(enforce_copy_policy_with("EXPORT DATABASE db", Some(&r)));
    assert!(m.contains("non-literal copy target"), "{m}");
    // controls: in-root readers admit; plain statements admit even with no roots
    let dir = format!("{r}/imp");
    std::fs::create_dir_all(&dir).expect("dir");
    for ok in [
        format!("SELECT * FROM read_csv('{r}/in.csv')"),
        format!("SELECT * FROM '{r}/in.csv'"),
        format!("CREATE VIEW v AS SELECT * FROM \"{r}/in.csv\""),
        format!("EXPORT DATABASE '{r}/exp-out' (FORMAT PARQUET)"),
        format!("IMPORT DATABASE '{dir}'"),
    ] {
        assert!(
            enforce_copy_policy_with(&ok, Some(&r)).is_ok(),
            "control {ok}"
        );
    }
    for plain in [
        "SELECT 'a' FROM t WHERE b = 'c'",
        "SELECT * FROM \"t\" JOIN \"main\".\"u\" ON true",
        "CREATE TABLE t AS SELECT * FROM \"v\", u",
        "INSERT INTO t VALUES ('x')",
        "DELETE FROM t WHERE a = 'x'",
    ] {
        assert!(
            enforce_copy_policy_with(plain, None).is_ok(),
            "control {plain}"
        );
    }
}

#[test]
fn w269_json_ndjson_text_blob_readers_are_policy_checked() {
    let r = root();
    std::fs::write(format!("{r}/in.csv"), "x\n1\n").expect("w");
    for f in [
        "read_json_objects",
        "read_json_objects_auto",
        "read_ndjson",
        "read_ndjson_auto",
        "read_ndjson_objects",
        "read_text",
        "read_blob",
    ] {
        let bad = format!("SELECT * FROM {f}('/etc/passwd')");
        let m = msg(enforce_copy_policy_with(&bad, Some(&r)));
        assert!(m.contains(OUTSIDE) && m.contains("/etc/passwd"), "{f}: {m}");
        let ok = format!("SELECT * FROM {f}('{r}/in.csv')");
        assert!(
            enforce_copy_policy_with(&ok, Some(&r)).is_ok(),
            "control {f}"
        );
    }
}

#[test]
fn w269_pragma_import_database_load_install_are_policy_checked() {
    let r = root();
    let m = msg(enforce_copy_policy_with(
        "PRAGMA import_database('/etc/x')",
        Some(&r),
    ));
    assert!(m.contains(OUTSIDE) && m.contains("/etc/x"), "{m}");
    for bad in [
        "LOAD '/tmp/evil.duckdb_extension'",
        "INSTALL '/tmp/evil.duckdb_extension'",
        "load '/tmp/evil.duckdb_extension'",
    ] {
        let m = msg(enforce_copy_policy_with(bad, Some(&r)));
        assert!(m.contains(OUTSIDE) && m.contains("/tmp/evil"), "{bad}: {m}");
    }
    let dir = format!("{r}/pragma-imp");
    std::fs::create_dir_all(&dir).expect("dir");
    let ok_pragma = format!("PRAGMA import_database('{dir}')");
    assert!(
        enforce_copy_policy_with(&ok_pragma, Some(&r)).is_ok(),
        "control"
    );
    let ext = format!("{r}/ext.duckdb_extension");
    std::fs::write(&ext, b"").expect("w");
    assert_eq!(
        enforce_copy_policy_with(&format!("LOAD '{ext}'"), Some(&r)).map_err(|e| format!("{e:?}")),
        Ok(())
    );
    assert_eq!(
        enforce_copy_policy_with(&format!("INSTALL '{ext}'"), Some(&r))
            .map_err(|e| format!("{e:?}")),
        Ok(())
    );
    // bare extension names carry no path
    assert!(
        enforce_copy_policy_with("LOAD httpfs", None).is_ok(),
        "control"
    );
    assert!(
        enforce_copy_policy_with("INSTALL httpfs", None).is_ok(),
        "control"
    );
}

#[test]
fn v2611_4182_quoted_bare_extension_names_admit_paths_still_refuse() {
    let r = root();
    for ok in [
        "LOAD 'httpfs'",
        "LOAD \"httpfs\"",
        "INSTALL 'httpfs'",
        "INSTALL httpfs FROM 'community'",
        "INSTALL httpfs FROM 'core'",
        "INSTALL httpfs FROM 'core_nightly'",
    ] {
        assert_eq!(
            enforce_copy_policy_with(ok, Some(&r)).map_err(|e| format!("{e:?}")),
            Ok(()),
            "{ok}"
        );
        assert!(
            enforce_copy_policy_with(ok, None).is_ok(),
            "{ok} (no roots)"
        );
    }
    for bad in [
        "LOAD 'http://x'",
        "LOAD '../x.duckdb_extension'",
        "LOAD '/tmp/x'",
        "LOAD '.hidden'",
        "LOAD 'C:x'",
        "INSTALL 'http://x'",
        "INSTALL httpfs FROM 'http://x'",
        "INSTALL httpfs FROM '/tmp/x'",
        "INSTALL httpfs FROM '../x'",
        "INSTALL httpfs FROM 'evilrepo'",
    ] {
        let m = msg(enforce_copy_policy_with(bad, Some(&r)));
        assert!(m.contains(OUTSIDE), "{bad}: {m}");
    }
}

#[test]
fn w269_export_import_check_every_path_literal() {
    let r = root();
    let dir = format!("{r}/w269-dir");
    std::fs::create_dir_all(&dir).expect("dir");
    for bad in [
        format!("EXPORT DATABASE '{r}/ok-out' TO '/tmp/evil-w269'"),
        "EXPORT DATABASE db TO '/tmp/evil-w269'".to_string(),
        format!("EXPORT DATABASE '/tmp/evil-w269' TO '{r}/ok-out'"),
        format!("IMPORT DATABASE '{dir}' FROM '/tmp/evil-w269'"),
    ] {
        let m = msg(enforce_copy_policy_with(&bad, Some(&r)));
        assert!(
            m.contains(OUTSIDE) && m.contains("/tmp/evil-w269"),
            "{bad}: {m}"
        );
    }
    for ok in [
        format!("EXPORT DATABASE '{r}/a-out' TO '{r}/b-out'"),
        format!("EXPORT DATABASE db TO '{r}/c-out' (FORMAT PARQUET, COMPRESSION 'zstd')"),
        format!("IMPORT DATABASE '{dir}'"),
    ] {
        assert!(
            enforce_copy_policy_with(&ok, Some(&r)).is_ok(),
            "control {ok}"
        );
    }
}

#[test]
fn w269_summarize_describe_pivot_literal_is_table_position() {
    let r = root();
    std::fs::write(format!("{r}/in.csv"), "x\n1\n").expect("w");
    for kw in ["SUMMARIZE", "DESCRIBE", "PIVOT", "UNPIVOT"] {
        let bad = format!("{kw} '/etc/passwd.csv'");
        let m = msg(enforce_copy_policy_with(&bad, Some(&r)));
        assert!(
            m.contains(OUTSIDE) && m.contains("/etc/passwd.csv"),
            "{bad}: {m}"
        );
        let ok = format!("{kw} '{r}/in.csv'");
        assert!(
            enforce_copy_policy_with(&ok, Some(&r)).is_ok(),
            "control {ok}"
        );
    }
    let nested = "SELECT * FROM (SUMMARIZE '/etc/passwd.csv')";
    assert!(msg(enforce_copy_policy_with(nested, Some(&r))).contains("/etc/passwd.csv"));
    // compiled SELECT over plain tables and plain identifiers: no over-refusal
    for plain in [
        "SELECT a, 'lit' FROM t WHERE b = 'c'",
        "SUMMARIZE t",
        "DESCRIBE \"t\"",
        "PIVOT t ON a USING sum(b)",
        "SELECT * FROM t JOIN u ON t.a = u.a WHERE t.x IN ('p', 'q')",
    ] {
        assert!(
            enforce_copy_policy_with(plain, None).is_ok(),
            "control {plain}"
        );
    }
}

#[test]
fn from_keyword_inside_functions_and_distinct_is_not_a_path() {
    let r = root();
    std::fs::write(format!("{r}/in.csv"), "x\n1\n").expect("w");
    for ok in [
        "x IS DISTINCT FROM 'foo'",
        "x IS NOT DISTINCT FROM 'foo'",
        "extract(year FROM '2020-01-01') = 2020",
        "substring(x FROM 'a.*')  = 'a'",
        "trim(BOTH 'x' FROM y) = 'a'",
        "position('a' IN y) = 1 AND position(x FROM 'z') = 1",
    ] {
        let sql = format!("COPY (SELECT * FROM t WHERE {ok}) TO '{r}/o'");
        assert!(
            enforce_copy_policy_with(&sql, Some(&r)).is_ok(),
            "control {ok}"
        );
        let bare = format!("SELECT * FROM t WHERE {ok}");
        assert!(
            enforce_copy_policy_with(&bare, Some(&r)).is_ok(),
            "bare {ok}"
        );
    }
    // the exemption is scoped: a real FROM list after the call still refuses
    let still =
        format!("COPY (SELECT extract(year FROM '2020-01-01') FROM '/etc/passwd.csv') TO '{r}/o'");
    let m = msg(enforce_copy_policy_with(&still, Some(&r)));
    assert!(m.contains("/etc/passwd.csv"), "{m}");
    let distinct_then_scan = format!(
        "COPY (SELECT DISTINCT * FROM '/etc/passwd.csv' WHERE x IS DISTINCT FROM 'a') TO '{r}/o'"
    );
    let m = msg(enforce_copy_policy_with(&distinct_then_scan, Some(&r)));
    assert!(m.contains("/etc/passwd.csv"), "{m}");
}

#[test]
fn unterminated_inputs_are_refused() {
    for bad in [
        "SELECT 'a; DROP TABLE x",
        "SELECT $$ ; DROP",
        "SELECT $t$ ; DROP $$",
        "SELECT 1; /* ; DROP",
        "SELECT 1 /* ; DROP",
        "SELECT \"a; DROP",
        "SELECT E'\\'; DROP",
    ] {
        assert!(reject_multi_statement(bad).is_err(), "{bad}");
    }
    // Trailing `;` with whitespace / terminated comments stays admitted.
    for ok in [
        "SELECT 1;",
        "SELECT 1;  \n",
        "SELECT 1; /* c */ -- d",
        "SELECT 1 -- tail",
    ] {
        assert_eq!(
            reject_multi_statement(ok).map_err(|e| format!("{e:?}")),
            Ok(()),
            "{ok}"
        );
    }
}

#[test]
fn wasm_branch_refuses_multi_statement_and_attach() {
    assert!(enforce_policy_wasm_branch("SELECT 1; ATTACH '/evil'").is_err());
    assert!(enforce_policy_wasm_branch("ATTACH '/evil'").is_err());
    assert!(enforce_policy_wasm_branch("SELECT 'a; DROP TABLE x").is_err());
    assert_eq!(
        enforce_policy_wasm_branch("SELECT 1;").map_err(|e| format!("{e:?}")),
        Ok(()),
        "control"
    );
    assert_eq!(
        enforce_policy_wasm_branch("SELECT 1").map_err(|e| format!("{e:?}")),
        Ok(()),
        "control"
    );
}

#[test]
fn double_quoted_copy_target_is_policy_checked() {
    let r = root();
    let bad = "COPY t TO \"/etc/x\"";
    assert!(enforce_copy_policy_with(bad, Some(&r)).is_err());
    assert!(enforce_copy_policy_with(bad, None).is_err());
    let ok = format!("COPY t TO \"{r}/dq-out.csv\"");
    assert!(
        enforce_copy_policy_with(&ok, Some(&r)).is_ok(),
        "inside roots admits"
    );
    let bad_from = "COPY t FROM \"/etc/passwd\"";
    assert!(enforce_copy_policy_with(bad_from, Some(&r)).is_err());
}

#[test]
fn purrdf_gate_seam_refuses_before_returning_a_dir() {
    let base = scratch("seam");
    let r = base.join("root");
    std::fs::create_dir_all(&r).expect("root");
    let rs = r.to_string_lossy().into_owned();
    let outside = base.join("outside");
    populate_layout(&outside);
    let bad = serde_json::json!({ "purrdf_parquet_dir": outside.to_string_lossy() });
    assert!(gate_purrdf_dir_request_with(&bad, Some(&rs)).is_err());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn wasm_memory_is_divided_and_sessions_lowered() {
    assert_eq!(conn_memory_limit_mib(false), 32);
    let w = conn_memory_limit_mib(true);
    assert!(
        w * (2 + 1) <= 32,
        "wasm per-connection limit sums within 32 MiB"
    );
    #[cfg(not(target_arch = "wasm32"))]
    assert_eq!(MAX_SESSIONS, 16);
    #[cfg(target_arch = "wasm32")]
    assert_eq!(MAX_SESSIONS, 2);
}
