//! ddl-planning ggen pack court (ARD-2/ARD-3): the real `ggen` binary renders
//! `ggen/ddl-planning` over each fixture graph and every rendered file must be byte-identical to
//! the `src/ddl` emitter output for the same graph. Real subprocess, real files, no doubles.
//!
//! Anti-vacuity: one triple of a temp copy of the fixture is mutated; the ggen output and the
//! emitter output must both change, and must still agree byte-for-byte.
//!
//! `ggen` missing is a failure (panic) unless `GRAPHLAW_ALLOW_BLOCKED=1`, which prints a loud
//! BLOCKED line and returns (never a silent pass). Override the binary with `GGEN_BIN`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use graphlaw::ddl::Model;
use graphlaw::ddl::extract::extract;
use graphlaw::ddl::{arrow_schema, hddl, pddl, powl, rddl, storage_duckdb, storage_sql};

/// (rendered file name written by the pack, emitter id).
const OUTPUTS: &[(&str, &str)] = &[
    ("domain.pddl", "pddl-domain"),
    ("problem.pddl", "pddl-problem"),
    ("domain.hddl", "hddl-domain"),
    ("domain.rddl", "rddl"),
    ("net.powl", "powl"),
    ("schema.postgres.sql", "postgres"),
    ("schema.duckdb.ddl", "duckdb"),
    ("schema.arrow.json", "arrow"),
];

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture(name: &str) -> String {
    let p = root().join("tests/fixtures/ddl").join(name);
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("read fixture {}: {e}", p.display()))
}

fn ggen_bin() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("GGEN_BIN") {
        return Some(PathBuf::from(p));
    }
    let local = PathBuf::from("/Users/sac/.local/bin/ggen");
    if local.is_file() {
        return Some(local);
    }
    match Command::new("ggen").arg("--version").output() {
        Ok(o) if o.status.success() => Some(PathBuf::from("ggen")),
        _ => None,
    }
}

fn unique_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock must be after UNIX_EPOCH")
        .as_nanos();
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!(
        "graphlaw-ddl-pack-{tag}-{}-{nanos}-{n}",
        std::process::id()
    ));
    fs::create_dir_all(&d).unwrap_or_else(|e| panic!("mkdir {}: {e}", d.display()));
    d
}

fn copy_pack(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap_or_else(|e| panic!("mkdir {}: {e}", dst.display()));
    let entries = fs::read_dir(src).unwrap_or_else(|e| panic!("read_dir {}: {e}", src.display()));
    for ent in entries {
        let ent = ent.unwrap_or_else(|e| panic!("dir entry: {e}"));
        let name = ent.file_name().to_string_lossy().to_string();
        if matches!(
            name.as_str(),
            ".ggen" | ".ggen-v2" | "generated" | "ontology"
        ) {
            continue;
        }
        let to = dst.join(&name);
        let ft = ent
            .file_type()
            .unwrap_or_else(|e| panic!("file_type {name}: {e}"));
        if ft.is_dir() {
            copy_pack(&ent.path(), &to);
        } else {
            fs::copy(ent.path(), &to).unwrap_or_else(|e| panic!("copy {name}: {e}"));
        }
    }
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            let n = ent.file_name().to_string_lossy().to_string();
            if !matches!(n.as_str(), "templates" | "queries" | "ontology") {
                subdirs.push(p);
            }
        } else if ent.file_name().to_string_lossy() == name {
            return Some(p);
        }
    }
    subdirs.into_iter().find_map(|d| find_file(&d, name))
}

/// Render the pack over `ttl` with the real ggen; returns file name -> bytes as text.
fn render_pack(bin: &Path, ttl: &str, tag: &str) -> BTreeMap<String, String> {
    let work = unique_dir(tag);
    let pack = work.join("pack");
    copy_pack(&root().join("ggen/ddl-planning"), &pack);
    fs::create_dir_all(pack.join("ontology")).unwrap_or_else(|e| panic!("mkdir ontology: {e}"));
    fs::write(pack.join("ontology/model.ttl"), ttl)
        .unwrap_or_else(|e| panic!("write model.ttl: {e}"));
    let toml_path = pack.join("ggen.toml");
    let toml = fs::read_to_string(&toml_path).unwrap_or_else(|e| panic!("read ggen.toml: {e}"));
    let mut seen = false;
    let rewritten: Vec<String> = toml
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("source =") {
                seen = true;
                "source = \"ontology/model.ttl\"".to_string()
            } else {
                l.to_string()
            }
        })
        .collect();
    assert!(
        seen,
        "pack ggen.toml has no [ontology] source line to rewrite"
    );
    fs::write(&toml_path, rewritten.join("\n") + "\n")
        .unwrap_or_else(|e| panic!("write ggen.toml: {e}"));

    let out = Command::new(bin)
        .args(["sync", "run", "--skip-ea-admission"])
        .current_dir(&pack)
        .output()
        .unwrap_or_else(|e| panic!("spawn {}: {e}", bin.display()));
    assert!(
        out.status.success(),
        "ggen sync run failed (exit {:?})\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let mut files = BTreeMap::new();
    for (name, _) in OUTPUTS {
        let p = find_file(&pack, name).unwrap_or_else(|| {
            panic!(
                "ggen exited 0 but did not write {name} under {}\nstdout:\n{}",
                pack.display(),
                String::from_utf8_lossy(&out.stdout)
            )
        });
        let bytes = fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let text = String::from_utf8(bytes).unwrap_or_else(|e| panic!("{name} is not UTF-8: {e}"));
        files.insert((*name).to_string(), text);
    }
    let _ = fs::remove_dir_all(&work);
    files
}

/// Emitter output per rendered file; `Err` carries the typed refusal text.
fn emit_all(model: &Model) -> BTreeMap<String, Result<String, String>> {
    fn s<T: std::fmt::Debug>(r: Result<String, T>) -> Result<String, String> {
        r.map_err(|e| format!("{e:?}"))
    }
    let mut m = BTreeMap::new();
    m.insert("domain.pddl".to_string(), s(pddl::emit_domain(model)));
    m.insert("problem.pddl".to_string(), s(pddl::emit_problem(model)));
    m.insert("domain.hddl".to_string(), s(hddl::emit_domain(model)));
    m.insert("domain.rddl".to_string(), s(rddl::emit(model)));
    m.insert("net.powl".to_string(), s(powl::emit(model)));
    m.insert(
        "schema.postgres.sql".to_string(),
        s(storage_sql::emit(model)),
    );
    m.insert(
        "schema.duckdb.ddl".to_string(),
        s(storage_duckdb::emit(model)),
    );
    m.insert(
        "schema.arrow.json".to_string(),
        s(arrow_schema::emit(model)),
    );
    m
}

fn first_diff(a: &str, b: &str) -> String {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let i = x
        .iter()
        .zip(y.iter())
        .position(|(p, q)| p != q)
        // No differing byte: one input is a prefix of the other, so the split is the shorter length.
        .unwrap_or_else(|| x.len().min(y.len()));
    let lo = i.saturating_sub(40);
    let ctx = |t: &[u8]| String::from_utf8_lossy(&t[lo..t.len().min(i + 60)]).to_string();
    format!(
        "first difference at byte {i} (ggen len {}, emitter len {})\n  ggen:    {:?}\n  emitter: {:?}",
        x.len(),
        y.len(),
        ctx(x),
        ctx(y)
    )
}

/// Byte-compare every file the emitters accept; returns the compared file names.
fn compare(label: &str, bin: &Path, ttl: &str) -> (BTreeMap<String, String>, Vec<String>) {
    let model = extract(ttl).unwrap_or_else(|e| panic!("{label}: extract refused: {e:?}"));
    let emitted = emit_all(&model);
    let rendered = render_pack(bin, ttl, label);
    let mut compared = Vec::new();
    for (name, emit) in &emitted {
        let got = rendered
            .get(name)
            .unwrap_or_else(|| panic!("{label}: pack rendered no {name}"));
        if let Ok(want) = emit {
            assert!(
                got == want,
                "{label}: {name} differs from emitter\n{}",
                first_diff(got, want)
            );
            compared.push(name.clone());
        }
    }
    (rendered, compared)
}

fn run_fixture(bin: &Path, name: &str, expect: &[&str], mutate: (&str, &str)) {
    let ttl = fixture(name);
    let (base_rendered, compared) = compare(&format!("{name}-base"), bin, &ttl);
    let mut want: Vec<String> = expect.iter().map(|s| (*s).to_string()).collect();
    want.sort();
    let mut got = compared.clone();
    got.sort();
    assert_eq!(
        got, want,
        "{name}: set of emitter-accepted outputs changed (a refusal flipped)"
    );

    // Anti-vacuity: mutate one triple; pack and emitters must both change, and still agree.
    assert!(
        ttl.matches(mutate.0).count() == 1,
        "{name}: mutation anchor {:?} must occur exactly once",
        mutate.0
    );
    let mutated = ttl.replace(mutate.0, mutate.1);
    assert_ne!(mutated, ttl, "{name}: mutation did not change the fixture");
    let base_model = extract(&ttl).unwrap_or_else(|e| panic!("{name}: extract: {e:?}"));
    let mut_model = extract(&mutated).unwrap_or_else(|e| panic!("{name}-mut: extract: {e:?}"));
    let (mut_rendered, mut_compared) = compare(&format!("{name}-mut"), bin, &mutated);
    let (base_emit, mut_emit) = (emit_all(&base_model), emit_all(&mut_model));
    let mut changed = 0usize;
    for file in &mut_compared {
        let emitter_changed = base_emit.get(file) != mut_emit.get(file);
        let pack_changed = base_rendered.get(file) != mut_rendered.get(file);
        assert_eq!(
            emitter_changed, pack_changed,
            "{name}: {file}: mutation changed one side only"
        );
        if emitter_changed {
            changed += 1;
        }
    }
    assert!(
        changed > 0,
        "{name}: mutation {:?} changed no compared output (vacuous court)",
        mutate.0
    );
}

fn bin_or_blocked() -> Option<PathBuf> {
    match ggen_bin() {
        Some(b) => Some(b),
        None => {
            if std::env::var("GRAPHLAW_ALLOW_BLOCKED").as_deref() == Ok("1") {
                eprintln!(
                    "BLOCKED: ggen binary not found (GGEN_BIN, /Users/sac/.local/bin/ggen, PATH); GRAPHLAW_ALLOW_BLOCKED=1"
                );
                None
            } else {
                panic!(
                    "ggen binary not found (set GGEN_BIN or install ggen); GRAPHLAW_ALLOW_BLOCKED=1 to record BLOCKED instead"
                );
            }
        }
    }
}

#[test]
fn pack_matches_emitters_logistics_min() {
    let Some(bin) = bin_or_blocked() else { return };
    run_fixture(
        &bin,
        "logistics_min.ttl",
        &[
            "domain.pddl",
            "problem.pddl",
            "domain.hddl",
            "domain.rddl",
            "schema.postgres.sql",
            "schema.duckdb.ddl",
            "schema.arrow.json",
        ],
        ("ddl:name \"truck\"", "ddl:name \"lorry\""),
    );
}

#[test]
fn pack_matches_emitters_step0_gate() {
    let Some(bin) = bin_or_blocked() else { return };
    run_fixture(
        &bin,
        "step0_gate.ttl",
        &[
            "domain.pddl",
            "domain.hddl",
            "net.powl",
            "schema.postgres.sql",
            "schema.duckdb.ddl",
            "schema.arrow.json",
        ],
        ("ddl:name \"legal_name\"", "ddl:name \"legal_nm\""),
    );
}
