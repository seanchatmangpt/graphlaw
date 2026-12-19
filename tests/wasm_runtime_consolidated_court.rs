//! Consolidated WASM runtime court (EC15 — WASM cluster B compression).
//!
//! Merges six unpinned WASM runtime integration test targets into one binary:
//! - `mod n3_admission` (from `tests/wasm_n3_admission.rs`)
//! - `mod size_court` (from `tests/wasm_size_court.rs`)
//! - `mod enclosure_court` (from `tests/wasm_enclosure_court.rs`)
//! - `mod fibo_egress_eh` (from `tests/wasm_fibo_egress_eh.rs`)
//! - `mod fibo_fixtures_eh` (from `tests/wasm_fibo_fixtures_eh.rs`)
//! - `mod duckdb_lifecycle_eh` (from `tests/wasm_duckdb_lifecycle_eh.rs`)
//!
//! Shared wasmtime 48 + W3C EH host harness is deduplicated in `mod eh_harness`.
//! Note: `tests/wasm_memory_wall.rs` and `tests/wasm_native_differential.rs` are
//! kept separate because they are pinned by `tests/no_mock_markers.rs`.

#![cfg(all(feature = "abi", not(target_arch = "wasm32")))]

mod common;

// ------------------------------------------------------------------ shared EH harness

/// Shared wasmtime 48 W3C-exceptions host harness for the DuckDB-in-WASM courts.
mod eh_harness {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use serde_json::{Value, json};
    use wasmtime::{Config, Engine, Instance, Linker, Memory, Module, Store, TypedFunc};
    use wasmtime_wasi::WasiCtxBuilder;
    use wasmtime_wasi::p1::{WasiP1Ctx, add_to_linker_sync};

    use super::common::engine_court::wasm_path;

    /// The frozen engine segfaults when engine-heavy tests run concurrently;
    /// serialize the wasm-engine courts with a process-local lock (structural
    /// sync, no sleeps).
    static ENGINE_LOCK: Mutex<()> = Mutex::new(());

    /// Lock without poison cascade: a court that panics must not fail its
    /// siblings with PoisonError — each court reports its own outcome.
    pub fn engine_lock() -> std::sync::MutexGuard<'static, ()> {
        ENGINE_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Classification of a Host construction or call failure.
    #[derive(Debug)]
    pub enum HostError {
        /// gl_call / instantiate trapped on uninitialized element — stale/mismatched artifact.
        Trap(String),
        /// Anything else (missing exports, bad imports, instantiation failure).
        Fatal(String),
    }

    impl std::fmt::Display for HostError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                HostError::Trap(s) | HostError::Fatal(s) => f.write_str(s),
            }
        }
    }

    /// One wasmtime host around a compiled module: wasi_snapshot_preview1 imports
    /// plus the gl_alloc/gl_call/gl_free JSON-over-linear-memory ABI.
    pub struct Host {
        store: Store<WasiP1Ctx>,
        memory: Memory,
        alloc: TypedFunc<u32, u32>,
        free: TypedFunc<(u32, u32), ()>,
        call: TypedFunc<(u32, u32), u64>,
    }

    pub fn fail_classify(stage: &str, e: wasmtime::Error) -> HostError {
        let s = format!("{stage}: {e}");
        if e.to_string().contains("uninitialized element") {
            HostError::Trap(s)
        } else {
            HostError::Fatal(s)
        }
    }

    impl Host {
        /// Construct a host with `wasm_exceptions(true)` and optional `/tmp` preopen.
        pub fn new(bytes: &[u8], preopen_tmp: bool) -> Result<Self, HostError> {
            let mut cfg = Config::new();
            cfg.wasm_exceptions(true);
            let engine = Engine::new(&cfg).map_err(|e| HostError::Fatal(format!("engine: {e}")))?;
            let module = Module::new(&engine, bytes)
                .map_err(|e| HostError::Fatal(format!("module: {e}")))?;
            // The only imports allowed are WASI's (clock, random, stdio).
            for i in module.imports() {
                if i.module() != "wasi_snapshot_preview1" {
                    return Err(HostError::Fatal(format!(
                        "unexpected host import {}::{}",
                        i.module(),
                        i.name()
                    )));
                }
            }
            let mut wasi = WasiCtxBuilder::new();
            wasi.inherit_stdio().inherit_env();
            if preopen_tmp {
                wasi.preopened_dir("/tmp", "/tmp", wasmtime_wasi::FsPerms::ReadWrite)
                    .map_err(|e| HostError::Fatal(format!("preopen /tmp: {e}")))?;
            }
            let mut store = Store::new(&engine, wasi.build_p1());
            let mut linker = <Linker<WasiP1Ctx>>::new(&engine);
            add_to_linker_sync(&mut linker, |ctx| ctx)
                .map_err(|e| HostError::Fatal(format!("wasi linker: {e}")))?;
            let instance: Instance = linker
                .instantiate(&mut store, &module)
                .map_err(|e| fail_classify("instantiate", e))?;
            // Reactor-style modules expose `_initialize`; hosts must call it once.
            if let Ok(init) = instance.get_typed_func::<(), ()>(&mut store, "_initialize") {
                init.call(&mut store, ())
                    .map_err(|e| fail_classify("_initialize", e))?;
            }
            let memory = instance
                .get_memory(&mut store, "memory")
                .ok_or_else(|| HostError::Fatal("module does not export memory".into()))?;
            let missing = |name: &'static str, e: wasmtime::Error| {
                HostError::Fatal(format!("missing or mistyped export {name}: {e}"))
            };
            Ok(Host {
                alloc: instance
                    .get_typed_func::<u32, u32>(&mut store, "gl_alloc")
                    .map_err(|e| missing("gl_alloc", e))?,
                free: instance
                    .get_typed_func::<(u32, u32), ()>(&mut store, "gl_free")
                    .map_err(|e| missing("gl_free", e))?,
                call: instance
                    .get_typed_func::<(u32, u32), u64>(&mut store, "gl_call")
                    .map_err(|e| missing("gl_call", e))?,
                store,
                memory,
            })
        }

        pub fn request_bytes(&mut self, body: &[u8]) -> Result<Vec<u8>, HostError> {
            let ptr = self
                .alloc
                .call(&mut self.store, body.len() as u32)
                .map_err(|e| fail_classify("gl_alloc", e))?;
            if ptr == 0 {
                return Err(HostError::Fatal(
                    "gl_alloc refused a pre-checked request".into(),
                ));
            }
            self.memory
                .write(&mut self.store, ptr as usize, body)
                .map_err(|e| HostError::Fatal(format!("memory write: {e}")))?;
            let packed = self
                .call
                .call(&mut self.store, (ptr, body.len() as u32))
                .map_err(|e| fail_classify("gl_call", e))?;
            let (out_ptr, out_len) = ((packed >> 32) as u32, (packed & 0xffff_ffff) as u32);
            let mut out = vec![0u8; out_len as usize];
            self.memory
                .read(&self.store, out_ptr as usize, &mut out)
                .map_err(|e| HostError::Fatal(format!("memory read: {e}")))?;
            self.free
                .call(&mut self.store, (out_ptr, out_len))
                .map_err(|e| fail_classify("gl_free", e))?;
            Ok(out)
        }

        pub fn request(&mut self, req: &Value) -> Result<Value, HostError> {
            let out = self.request_bytes(req.to_string().as_bytes())?;
            serde_json::from_slice(&out)
                .map_err(|e| HostError::Fatal(format!("response is not JSON: {e}")))
        }

        pub fn exec(&mut self, req: &Value) -> Value {
            let r = self.request(req).expect("request transport");
            assert_eq!(r["ok"], json!(true), "exec request failed: {req} -> {r}");
            r
        }

        /// Stream a cursor fully and return the N-Triples body.
        pub fn stream_all(&mut self, session: &str, cursor: &str) -> String {
            let mut body = String::new();
            loop {
                let page = self.exec(&json!({
                    "op": "duckdb", "mode": "stream", "session": session,
                    "cursor": cursor, "max_rows": 100
                }));
                if let Some(b) = page["nquads"].as_str() {
                    body.push_str(b);
                }
                if page["more"].as_bool() != Some(true) {
                    return body;
                }
            }
        }
    }

    /// One fresh instance per court. Returns Err(trap message) when the first
    /// gl_call traps on an uninitialized element — the pending-artifact signal.
    pub fn try_host(preopen_tmp: bool) -> Result<Host, String> {
        let path = wasm_path().ok_or_else(|| "artifact-missing".to_string())?;
        let bytes =
            std::fs::read(&path).map_err(|e| format!("fatal: read {}: {e}", path.display()))?;
        match Host::new(&bytes, preopen_tmp) {
            Ok(h) => Ok(h),
            Err(HostError::Trap(e)) => Err(format!("trap: {e}")),
            Err(HostError::Fatal(e)) => Err(format!("fatal: {e}")),
        }
    }

    /// Typed loud SKIP for the pending-artifact state; returns a host otherwise.
    pub fn host_or_skip(test_name: &str, preopen_tmp: bool) -> Option<Host> {
        match try_host(preopen_tmp) {
            Ok(h) => Some(h),
            Err(reason) => {
                if std::env::var("GRAPHLAW_REQUIRE_WASM").as_deref() == Ok("1") {
                    panic!(
                        "GRAPHLAW_REQUIRE_WASM=1 but [{test_name}] cannot run: {reason} (V2611-091)"
                    );
                }
                let kind = if reason == "artifact-missing" {
                    "artifact not built"
                } else if reason.starts_with("trap:") {
                    "first gl_call trapped on uninitialized element (stale/mismatched artifact)"
                } else {
                    "host construction failed"
                };
                eprintln!(
                    "// SKIP(typed) [{test_name}]: {kind} — reason: {reason} — \
                     suite pending-artifact; build with `WASI_SDK_PATH=<wasi-sdk> \
                     cargo build -p graphlaw-wasm --target wasm32-wasip1 --profile wasm`"
                );
                None
            }
        }
    }

    pub fn fixture(name: &str) -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/fibo")
            .join(name);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read fixture {}: {e}", path.display()))
    }

    pub fn exec_req_with(
        session: &str,
        turtle: &str,
        query_ast: &str,
        subject_prefix: &str,
    ) -> Value {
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

    pub fn open_session(h: &mut Host, name: &str) {
        let r = h.exec(&json!({"op": "duckdb", "mode": "open", "session": name}));
        assert_eq!(r["session"], json!(name), "session open reply: {r}");
    }

    pub fn close_session(h: &mut Host, name: &str) {
        h.exec(&json!({"op": "duckdb", "mode": "close", "session": name}));
    }
}

// ------------------------------------------------------------------ n3_admission

mod n3_admission {
    //! GWS-6 court: Phase-6 N3 admission through the wasm ABI (`op: n3`).
    //!
    //! The case study's Phase-6 classification (release on duration<=300 AND
    //! maxTemp<-15, quarantine on duration>300) runs as an N3 ruleset over the
    //! Phase-5 materialized triples, inside the compiled wasm module, exactly as a
    //! wasmex host would drive it.

    use super::common;

    use serde_json::json;

    const RULESET: &str = r#"
@prefix bio: <http://biopharma.org/vocab#> .
@prefix gl:  <http://graphlaw.org/gl#> .
@prefix math: <http://www.w3.org/2000/10/swap/math#> .

# RULE 1 — quarantine on cumulative excursion duration > 300 s
{
    ?batch a bio:ExcursionBatch ;
        bio:totalDuration ?d ;
        bio:maxTemp ?t ;
        bio:recordedProof ?p .
    ?d math:greaterThan 300 .
} => {
    ?batch a bio:QuarantinedBatch ;
        gl:auditProof ?p ;
        gl:status "QUARANTINE" .
} .

# RULE 2 — release on duration <= 300 AND maxTemp < -15 C
{
    ?batch a bio:ExcursionBatch ;
        bio:totalDuration ?d ;
        bio:maxTemp ?t ;
        bio:recordedProof ?p .
    ?d math:notGreaterThan 300 .
    ?t math:lessThan -15 .
} => {
    ?batch a bio:ReleasedBatch ;
        gl:auditProof ?p ;
        gl:status "RELEASED-21CFR211.165" .
} .
"#;

    /// Phase-5 materialized triples: COLD-1's corpus values (BATCH-MAB-9042:
    /// 140 s / -18.2 C compliant; BATCH-MAB-9043: 450 s / -12.4 C breach) plus
    /// BATCH-MAB-9044, typed but missing its recorded audit proof (bio:recordedProof).
    const DATA: &str = r#"
@prefix bio: <http://biopharma.org/vocab#> .
@prefix gl:  <http://graphlaw.org/gl#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

<http://biopharma.org/batches/BATCH-MAB-9042> a bio:ExcursionBatch ;
    bio:totalDuration 140 ;
    bio:maxTemp -18.2 ;
    bio:recordedProof "aa"^^xsd:hexBinary .

<http://biopharma.org/batches/BATCH-MAB-9043> a bio:ExcursionBatch ;
    bio:totalDuration 450 ;
    bio:maxTemp -12.4 ;
    bio:recordedProof "bb"^^xsd:hexBinary .

<http://biopharma.org/batches/BATCH-MAB-9044> a bio:ExcursionBatch ;
    bio:totalDuration 120 ;
    bio:maxTemp -19.0 .
"#;

    fn admission_request() -> serde_json::Value {
        json!({"op": "n3", "text": format!("{DATA}\n{RULESET}")})
    }

    fn derived_text() -> String {
        let r = common::ok(&admission_request());
        r["derived"].as_str().unwrap().to_string()
    }

    #[test]
    fn n3_admission_partitions_released_vs_quarantined() {
        let derived = derived_text();

        // 9042: 140 <= 300 and -18.2 < -15 -> released, with proof + status
        assert!(
            derived.contains("<http://biopharma.org/batches/BATCH-MAB-9042> a bio:ReleasedBatch"),
            "9042 must derive ReleasedBatch, derived was:\n{derived}"
        );
        assert!(
            derived.contains("gl:status \"RELEASED-21CFR211.165\""),
            "{derived}"
        );

        // 9043: 450 > 300 -> quarantined (fail-closed), never released
        assert!(
            derived
                .contains("<http://biopharma.org/batches/BATCH-MAB-9043> a bio:QuarantinedBatch"),
            "9043 must derive QuarantinedBatch, derived was:\n{derived}"
        );
        assert!(derived.contains("gl:status \"QUARANTINE\""), "{derived}");
        assert!(
            !derived.contains("9043") || !derived.contains("ReleasedBatch\n"),
            "9043 must never be released"
        );

        // Exactly one of each — the rules must not cross-fire.
        assert_eq!(derived.matches("ReleasedBatch").count(), 1, "{derived}");
        assert_eq!(derived.matches("QuarantinedBatch").count(), 1, "{derived}");
    }

    #[test]
    fn n3_admission_is_fail_closed_for_incomplete_premises() {
        let derived = derived_text();

        // BATCH-MAB-9044 is typed but has no bio:recordedProof on record, so neither
        // rule's premise completes: it derives NOTHING. Absence of evidence is
        // quarantine, not release.
        assert!(
            !derived.contains("BATCH-MAB-9044"),
            "fail-closed: incomplete batch must derive nothing, derived was:\n{derived}"
        );
        // The document itself is not refused: the n3 op succeeds, the partition
        // for that subject is simply empty.
        assert_eq!(common::ok(&admission_request())["ok"], json!(true));
    }

    #[test]
    fn n3_admission_matches_native_differential() {
        // wasm and native abi agree byte-identically on the same admission request.
        let req = admission_request();
        let w = common::wasm(&req);
        let n = common::native(&req);
        assert_eq!(w, n);
        assert_eq!(w["ok"], json!(true));
    }
}

// ------------------------------------------------------------------ size_court

mod size_court {
    //! W04 — WASM artifact size ceiling + header court (native companion to
    //! scripts/wasm_audit.sh). Honors GRAPHLAW_WASM and CARGO_TARGET_DIR.

    use std::path::PathBuf;
    use std::process::Command;

    const MAX_BYTES: u64 = 134_217_728; // 128 MB
    const ENGINE_LINK_MIN_BYTES: u64 = 40_000_000; // 40 MB
    const WASM_MAGIC: [u8; 4] = [0x00, b'a', b's', b'm'];
    const TAG_SECTION_ID: u8 = 13;

    fn subject() -> Option<PathBuf> {
        if let Ok(p) = std::env::var("GRAPHLAW_WASM") {
            let p = PathBuf::from(p);
            return if p.is_file() { Some(p) } else { None };
        }
        let target_dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target-wasm"));
        let p = target_dir.join("wasm32-wasip1/wasm/graphlaw_wasm.wasm");
        if p.is_file() { Some(p) } else { None }
    }

    fn require_engine() -> bool {
        std::env::var("GRAPHLAW_REQUIRE_ENGINE").as_deref() == Ok("1")
    }

    fn engine_link_env_resolved() -> bool {
        match std::env::var("GRAPHLAW_WASM") {
            Ok(p) => PathBuf::from(p).is_file(),
            Err(_) => false,
        }
    }

    fn script_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scripts/wasm_audit.sh")
    }

    fn walk_sections(bytes: &[u8]) -> Result<(usize, usize), String> {
        if bytes.len() < 8 || !bytes.starts_with(&WASM_MAGIC) {
            return Err("not a wasm module (bad header)".into());
        }
        let mut i = 8usize;
        let mut total = 0usize;
        let mut tags = 0usize;
        while i < bytes.len() {
            let id = bytes[i];
            i += 1;
            let mut size: u64 = 0;
            let mut shift = 0u32;
            loop {
                if i >= bytes.len() {
                    return Err(format!("truncated LEB128 at byte {i}"));
                }
                let b = bytes[i];
                i += 1;
                size |= u64::from(b & 0x7f) << shift;
                shift += 7;
                if b & 0x80 == 0 {
                    break;
                }
                if shift >= 35 {
                    return Err("overlong LEB128".into());
                }
            }
            let end = i
                .checked_add(usize::try_from(size).map_err(|_| "section size overflow")?)
                .ok_or("section end overflow")?;
            if end > bytes.len() {
                return Err(format!(
                    "section id {id} claims {size} bytes past EOF (payload at {i}, file {})",
                    bytes.len()
                ));
            }
            total += 1;
            if id == TAG_SECTION_ID {
                tags += 1;
            }
            i = end;
        }
        Ok((total, tags))
    }

    #[test]
    fn wasm_artifact_within_size_ceiling_and_valid_header() {
        let Some(path) = subject() else {
            panic!(
                "SKIP is not a pass: no wasm artifact (set GRAPHLAW_WASM or build \
                 `cargo build -p graphlaw-wasm --target wasm32-wasip1 --profile wasm`). \
                 The size court did not run."
            );
        };

        let bytes = std::fs::read(&path)
            .unwrap_or_else(|e| panic!("WASM_SIZE_COURT: cannot read {}: {e}", path.display()));
        let len = bytes.len() as u64;
        assert!(
            bytes.starts_with(&WASM_MAGIC),
            "WASM_SIZE_COURT: {} lacks \\0asm header magic — not a wasm module",
            path.display()
        );
        assert!(
            len <= MAX_BYTES,
            "WASM_SIZE_COURT: {} is {} bytes, exceeding the {}-byte (128 MB) ceiling by {} bytes. \
             Slim the artifact (features/opt-levels/strip) before landing.",
            path.display(),
            len,
            MAX_BYTES,
            len - MAX_BYTES
        );
        let (sections, tags) = walk_sections(&bytes).unwrap_or_else(|e| {
            panic!(
                "WASM_SIZE_COURT: section walk of {} failed: {e}",
                path.display()
            )
        });
        println!(
            "NOTICE [wasm-size-verified]: {} = {} bytes <= {} ceiling; header \\0asm valid; \
             {sections} sections, {tags} Tag(13) sections.",
            path.display(),
            len,
            MAX_BYTES
        );
    }

    #[test]
    fn wasm_artifact_proves_engine_link_when_env_resolves() {
        if !engine_link_env_resolved() {
            if require_engine() {
                panic!(
                    "WASM_SIZE_COURT: GRAPHLAW_REQUIRE_ENGINE=1 but GRAPHLAW_WASM is not set \
                     (or path is not a file) — engine link not verified."
                );
            }
            println!(
                "SKIP [wasm-engine-link]: GRAPHLAW_WASM not set (or path not a file); \
                 the engine-link size-class assertion is environment-gated and did not run. \
                 SKIP is not a pass."
            );
            return;
        }
        let path = PathBuf::from(std::env::var("GRAPHLAW_WASM").expect("checked above"));
        let bytes = std::fs::read(&path)
            .unwrap_or_else(|e| panic!("WASM_SIZE_COURT: cannot read {}: {e}", path.display()));
        let len = bytes.len() as u64;
        if len < ENGINE_LINK_MIN_BYTES {
            if require_engine() {
                panic!(
                    "WASM_SIZE_COURT: GRAPHLAW_REQUIRE_ENGINE=1 but {} is {} bytes \
                     (< {}-byte M4 witness) — engine link not verified.",
                    path.display(),
                    len,
                    ENGINE_LINK_MIN_BYTES
                );
            }
            println!(
                "SKIP [wasm-engine-link]: {} is {} bytes — LEGACY engine-free pin class \
                 (< {}-byte M4 witness). The DuckDB engine did NOT link into this artifact; \
                 the engine-link assertion is not applicable to a legacy artifact.",
                path.display(),
                len,
                ENGINE_LINK_MIN_BYTES
            );
            return;
        }
        let (_, tags) = walk_sections(&bytes).unwrap_or_else(|e| {
            panic!(
                "WASM_SIZE_COURT: section walk of {} failed: {e}",
                path.display()
            )
        });
        assert!(
            tags > 0,
            "WASM_SIZE_COURT: {} is {} bytes (engine-link size class) but carries ZERO \
             Tag(13) sections — a linked exception-handling engine must emit tag sections; \
             size suggests the engine linked but sections say otherwise.",
            path.display(),
            len
        );
        println!(
            "NOTICE [wasm-engine-link]: {} = {} bytes >= {} (M4 witness class), \
             {tags} Tag(13) section(s) — DuckDB engine link proven.",
            path.display(),
            len,
            ENGINE_LINK_MIN_BYTES
        );
    }

    #[test]
    fn wasm_audit_script_refuses_fat_fixture() {
        let tmp = std::env::temp_dir().join("graphlaw_wasm_audit_fatfixture.bin");
        std::fs::write(&tmp, vec![0u8; MAX_BYTES as usize + 1]).expect("write fat fixture");
        let out = Command::new("bash")
            .arg(script_path())
            .env("WASM_AUDIT_FATFIXTURE", &tmp)
            .output()
            .expect("run wasm_audit.sh");
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(
            out.status.code(),
            Some(1),
            "WASM_SIZE_COURT_VACUOUS: wasm_audit.sh accepted a fixture over the {}-byte ceiling \
             (exit {:?}); the court cannot detect a breach. stderr: {}",
            MAX_BYTES,
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        println!(
            "NOTICE [wasm-court-non-vacuous]: script exit 1 on fat fixture over {}-byte ceiling.",
            MAX_BYTES
        );
    }

    #[test]
    fn wasm_audit_script_loud_missing_subject() {
        let out = Command::new("bash")
            .arg(script_path())
            .env("WASM_AUDIT_FATFIXTURE", "/nonexistent/graphlaw.wasm")
            .output()
            .expect("run wasm_audit.sh");
        assert_eq!(
            out.status.code(),
            Some(3),
            "WASM_SIZE_COURT_VACUOUS: missing subject did not exit 3 (got {:?})",
            out.status.code()
        );
        assert!(
            !out.stderr.is_empty(),
            "WASM_SIZE_COURT_VACUOUS: missing-subject refusal must be loud (stderr)"
        );
    }
}

// ------------------------------------------------------------------ enclosure_court

mod enclosure_court {
    //! WP P03 — the hard-enclosure court: memory wall + fuel + epoch in one
    //! wasmtime host around the REAL compiled module.

    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};

    use super::common;
    use super::common::enclosure::{
        CALIBRATION_FLOOR, CALIBRATION_SEED, EPOCH_DISARMED_TICKS, EnclosureError, EnclosureHost,
        FuelPolicy, UNBOUNDED_FUEL, next_pow2_ceil,
    };

    const OPS: &[&str] = &[
        "capabilities",
        "sniff",
        "parse",
        "convert",
        "canonical",
        "sparql",
        "shacl",
        "n3",
        "entail",
    ];

    fn control_for(op: &str) -> Value {
        let raw = common::read("registry/op-examples.json");
        let doc: Value = serde_json::from_str(&raw).expect("op-examples.json is valid JSON");
        let examples = doc["examples"]
            .as_array()
            .unwrap_or_else(|| panic!("op-examples.json has no examples array"));
        let mut found = Vec::new();
        for ex in examples {
            if ex["op"] == json!(op)
                && ex["positive_control"] == json!(true)
                && ex["outcome"] == json!("ok")
            {
                found.push(ex["request"].clone());
            }
        }
        assert!(
            !found.is_empty(),
            "no positive control for op {op} in registry/op-examples.json"
        );
        found.swap_remove(0)
    }

    fn doubling_fixture() -> Value {
        const FACTS: usize = 250;
        const SEED_LEN: usize = 30_000;
        let mut doc = String::from(
            "@prefix : <urn:h> .\n@prefix string: <http://www.w3.org/2000/10/swap/string#> .\n",
        );
        for i in 0..FACTS {
            doc.push_str(&format!(" :f{i} :s \"{}\" .\n", "y".repeat(SEED_LEN)));
        }
        doc.push_str("{ ?a :s ?x . (?x ?x) string:concatenation ?y } => { ?a :s ?y } .\n");
        json!({"op": "n3", "text": doc})
    }

    fn backward_chain(depth: usize) -> String {
        let mut s = String::from("@prefix : <https://d.test/> .\n{\n");
        for i in 1..=depth {
            s.push_str(&format!(
                "  {{ :g{i} :deep true }} <= {{ :g{} :deep true }} .\n",
                i - 1
            ));
        }
        s.push_str("  :g0 :deep true .\n} log:conclusion ?c .\n{ ?c a ?x . ?c log:conclusion ?d } => { :fired :yes true } .\n");
        s
    }

    fn nested_formulae(d: usize) -> Value {
        let mut body = String::from("@prefix ex: <https://e/> .\nex:s ex:p ");
        for _ in 0..d {
            body.push_str("{ ex:s ex:p ");
        }
        body.push_str("ex:o");
        for _ in 0..d {
            body.push_str(" }");
        }
        body.push_str(" .");
        json!({"op": "n3", "text": body})
    }

    const EH_BIN_REL: &str = "debug/graphlaw-run-eh";

    fn eh_bin() -> PathBuf {
        if let Some(p) = std::env::var_os("GRAPHLAW_RUN_EH") {
            let p = PathBuf::from(p);
            assert!(
                p.is_file(),
                "GRAPHLAW_RUN_EH set but missing: {}",
                p.display()
            );
            return p;
        }
        if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR") {
            let p = PathBuf::from(dir).join(EH_BIN_REL);
            if p.is_file() {
                return p;
            }
        }
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(EH_BIN_REL);
        assert!(
            p.is_file(),
            "graphlaw-run-eh binary not found (set GRAPHLAW_RUN_EH or build with \
             `cargo build -p graphlaw --bin graphlaw-run-eh --features runner-eh`)"
        );
        p
    }

    struct Outcome {
        code: i32,
        stderr: String,
        stdout: Vec<u8>,
    }

    fn run_eh(args: &[&str], frames: &[u8], deadline: Duration) -> Outcome {
        let bin = eh_bin();
        let artifact = common::enclosure::artifact_path();
        let mut child = Command::new(&bin)
            .args(args)
            .arg("--wasm")
            .arg(&artifact)
            .env_remove("GRAPHLAW_WASM")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("spawn graphlaw-run-eh at {}: {e}", bin.display()));
        if let Some(mut si) = child.stdin.take() {
            si.write_all(frames)
                .expect("write runner stdin (pipe capacity suffices for court frames)");
        }
        let started = Instant::now();
        loop {
            match child.try_wait().expect("poll graphlaw-run-eh") {
                Some(status) => {
                    let mut stderr = String::new();
                    if let Some(mut e) = child.stderr.take() {
                        let _ = e.read_to_string(&mut stderr);
                    }
                    let mut stdout = Vec::new();
                    if let Some(mut o) = child.stdout.take() {
                        let _ = o.read_to_end(&mut stdout);
                    }
                    return Outcome {
                        code: status.code().unwrap_or_else(|| {
                            panic!("child exited without a status code: {status}")
                        }),
                        stderr,
                        stdout,
                    };
                }
                None => {
                    assert!(
                        started.elapsed() < deadline,
                        "EH-COURT TIMEOUT: graphlaw-run-eh {args:?} did not exit within \
                         {deadline:?} — hang is a failure, not a pass"
                    );
                    std::thread::sleep(Duration::from_millis(50)); // SLEEP-CLASS: POLL-STEP
                }
            }
        }
    }

    fn frame(body: &[u8]) -> Vec<u8> {
        let mut f = Vec::with_capacity(4 + body.len());
        f.extend_from_slice(&(body.len() as u32).to_be_bytes());
        f.extend_from_slice(body);
        f
    }

    fn assert_limit_envelope(bytes: &[u8], limit: &str, budget: u64) -> Value {
        let v: Value = serde_json::from_slice(bytes).unwrap_or_else(|e| {
            panic!(
                "envelope is not JSON ({e}): {}",
                String::from_utf8_lossy(bytes)
            )
        });
        assert_eq!(v["ok"], json!(false), "envelope must refuse: {v}");
        assert_eq!(v["error"]["kind"], json!("ResourceLimit"), "{v}");
        assert_eq!(v["error"]["details"]["code"], json!("ResourceLimit"), "{v}");
        assert_eq!(v["error"]["details"]["limit"], json!(limit), "{v}");
        assert_eq!(v["error"]["details"]["observed"], json!(0), "{v}");
        assert_eq!(v["error"]["details"]["max"], json!(budget), "{v}");
        v
    }

    fn calibrated_budget(
        host: &mut EnclosureHost,
        op: &str,
        control: &Value,
    ) -> (u64, u64, Vec<u8>) {
        let (_, spend) = host.exec_seeded(control, CALIBRATION_SEED);
        assert!(
            spend > 0,
            "op {op} spent no fuel at the {CALIBRATION_SEED} seed — metering is off"
        );
        let budget = next_pow2_ceil(4 * spend).max(CALIBRATION_FLOOR);
        (budget, spend, Vec::new())
    }

    fn synthesized_from(e: EnclosureError) -> Vec<u8> {
        common::enclosure::synthesized_envelope(&e)
    }

    #[test]
    fn calibration_per_op_budgets_admit_with_headroom_and_stay_deterministic() {
        let mut calibrator = EnclosureHost::new(FuelPolicy::Unbounded, 2000);
        let mut table: BTreeMap<String, u64> = BTreeMap::new();
        let mut spends: BTreeMap<String, u64> = BTreeMap::new();
        for op in OPS {
            let control = control_for(op);
            let (budget, spend, _) = calibrated_budget(&mut calibrator, op, &control);
            eprintln!(
                "calibration {op}: spend {spend} fuel @ {CALIBRATION_SEED} -> budget {budget}"
            );
            table.insert((*op).to_string(), budget);
            spends.insert((*op).to_string(), spend);
        }
        assert_eq!(table.len(), 9, "nine ops calibrated");

        let mut host = EnclosureHost::new(FuelPolicy::PerOp(table.clone()), 2000);
        for op in OPS {
            let control = control_for(op);
            let budget = table[*op];
            let spend1 = spends[*op];

            let (admission, spend_adm) = host.exec_seeded(&control, budget);
            assert_eq!(
                admission["ok"],
                json!(true),
                "op {op} refused at its calibrated budget {budget}: {admission}"
            );
            assert!(
                spend_adm <= budget,
                "op {op} spent {spend_adm} over its budget {budget}"
            );

            let seed2 = (budget as f64 * 1.2).ceil() as u64;
            let (bytes2, spend2) = host.exec_seeded_bytes(&control, seed2);
            let v2: Value = serde_json::from_slice(&bytes2).expect("determinism response is JSON");
            assert_eq!(
                v2["ok"],
                json!(true),
                "op {op} refused at 1.2x budget: {v2}"
            );
            let (bytes1, _) = host.exec_seeded_bytes(&control, budget);
            assert_eq!(
                bytes1, bytes2,
                "op {op} response is not byte-identical across seeds {budget} vs {seed2}"
            );
            assert!(
                spend2 <= spend1 + spend1 / 5,
                "op {op} re-measured spend {spend2} drifted past 1.2x of {spend1}"
            );
        }
    }

    #[test]
    fn synthesized_envelopes_match_the_module_limit_shape_and_a_real_fuel_breach_is_typed() {
        let fuel = synthesized_from(EnclosureError::Fuel { budget: 123_456 });
        assert_limit_envelope(&fuel, "guest_fuel", 123_456);
        let epoch = synthesized_from(EnclosureError::Epoch { ticks: 40 });
        assert_limit_envelope(&epoch, "guest_epoch", 40);

        let native = graphlaw::abi::limit_response("json_depth", 200, 64);
        let synthesized =
            common::enclosure::synthesized_envelope(&EnclosureError::Trap("unused".into()));
        let _ = synthesized;
        let miss = common::enclosure::synthesized_envelope(&EnclosureError::Fatal("unused".into()));
        let miss_v: Value = serde_json::from_slice(&miss).expect("missing-buffer envelope is JSON");
        assert_eq!(miss_v["ok"], json!(false));
        assert_eq!(miss_v["error"]["kind"], json!("Unsupported"));
        let native_v: Value = serde_json::from_slice(&native).expect("native limit shape");
        assert_eq!(native_v["error"]["details"]["limit"], json!("json_depth"));
        assert_eq!(native_v["error"]["details"]["observed"], json!(200));
        assert_eq!(native_v["error"]["details"]["max"], json!(64));

        let mut table = BTreeMap::new();
        table.insert("parse".to_string(), 1u64);
        let mut host = EnclosureHost::new(FuelPolicy::PerOp(table), 2000);
        let control = control_for("parse");
        match host.probe(&control) {
            Err(EnclosureError::Fuel { budget }) => {
                assert_eq!(budget, 1, "the breach names the breached budget");
                let env = host.request_envelope(&control);
                assert_limit_envelope(&env, "guest_fuel", 1);
                assert_eq!(
                    env,
                    graphlaw::abi::limit_response("guest_fuel", 0, 1),
                    "synthesized envelope must be byte-identical to the module limit shape"
                );
            }
            other => panic!("parse at budget 1 must breach fuel typed; got {other:?}"),
        }
    }

    #[test]
    fn epoch_stall_fires_interrupt_typed_and_the_instance_still_serves() {
        let stall = doubling_fixture();
        const ARMED_TICKS: u64 = 2;

        let mut disarmed = EnclosureHost::new(FuelPolicy::Unbounded, EPOCH_DISARMED_TICKS);
        let twin_started = Instant::now();
        let done = disarmed
            .probe(&stall)
            .unwrap_or_else(|e| panic!("disarmed fixture must complete typed, got {e:?}"));
        eprintln!(
            "anti-vacuity twin: fixture completed typed in {:?}",
            twin_started.elapsed()
        );
        assert_eq!(done["ok"], json!(false), "fixture completes typed: {done}");
        assert_eq!(
            done["error"]["kind"],
            json!("ResourceLimit"),
            "the in-module term cap answers: {done}"
        );
        drop(disarmed);

        let mut host = EnclosureHost::new(FuelPolicy::Unbounded, ARMED_TICKS);
        let started = Instant::now();
        match host.probe(&stall) {
            Err(EnclosureError::Epoch { ticks }) => {
                assert_eq!(ticks, ARMED_TICKS, "the fire names the armed deadline");
            }
            other => panic!("expected the epoch deadline to fire; got {other:?}"),
        }
        let fired = started.elapsed();
        eprintln!(
            "epoch deadline fired after {fired:?} (armed {ARMED_TICKS} ticks x 50 ms watchdog, \
             in-process watchdog density accelerates ticks)"
        );
        let _ = &started;
        assert!(
            fired >= Duration::from_millis(50),
            "epoch fired at {fired:?} — faster than one watchdog interval; \
             the engine epoch advanced without any tick"
        );
        assert!(
            fired < Duration::from_secs(60),
            "epoch fired at {fired:?} — the deadline did not strangle within budget"
        );

        let env = host.request_envelope(&stall);
        assert_limit_envelope(&env, "guest_epoch", ARMED_TICKS);
        assert_eq!(
            env,
            graphlaw::abi::limit_response("guest_epoch", 0, ARMED_TICKS as usize)
        );

        let cap = control_for("capabilities");
        let after = host.exec(&cap);
        assert_eq!(after["ok"], json!(true), "post-kill capabilities: {after}");

        let mut fresh = EnclosureHost::new(FuelPolicy::Unbounded, EPOCH_DISARMED_TICKS);
        let r = fresh.exec(&cap);
        assert_eq!(r["ok"], json!(true), "respawned host: {r}");
    }

    #[test]
    fn campaign_9ops_1000_leaking_calls_windows_fenced_typed_and_respawn_serves() {
        const WINDOWS: usize = 10;
        const CALLS_PER_WINDOW: usize = 100;
        const FENCE_PAGES_PER_WINDOW: u64 = 64;
        const ACCEL: u64 = 3;

        let mut calibrator = EnclosureHost::new(FuelPolicy::Unbounded, 2000);
        let mut table: BTreeMap<String, u64> = BTreeMap::new();
        for op in OPS {
            let control = control_for(op);
            let (budget, spend, _) = calibrated_budget(&mut calibrator, op, &control);
            eprintln!("campaign calibration {op}: spend {spend} -> budget {budget}");
            table.insert((*op).to_string(), budget);
        }
        drop(calibrator);

        let mut host = EnclosureHost::new(FuelPolicy::PerOp(table), EPOCH_DISARMED_TICKS);
        let mut curves: BTreeMap<&str, Vec<u64>> = OPS.iter().map(|&op| (op, vec![])).collect();
        let mut first_bytes: BTreeMap<&str, Vec<u8>> = BTreeMap::new();

        for op in OPS {
            let control = control_for(op);
            let warm = host.request_envelope_leaking(&control);
            let warm_v: Value = serde_json::from_slice(&warm).expect("warmup frame is JSON");
            assert_eq!(warm_v["ok"], json!(true), "{op} warmup frame: {warm_v}");
            curves.get_mut(op).unwrap().push(host.memory_pages());
            for w in 0..WINDOWS {
                let mut window_first: Option<Vec<u8>> = None;
                let mut window_last: Option<Vec<u8>> = None;
                for c in 0..CALLS_PER_WINDOW {
                    let out = host.request_envelope_leaking(&control);
                    let v: Value = serde_json::from_slice(&out).unwrap_or_else(|e| {
                        panic!(
                            "{op} window {w} call {c}: frame is not a typed JSON envelope ({e}): {}",
                            String::from_utf8_lossy(&out)
                        )
                    });
                    assert_eq!(
                        v["ok"],
                        json!(true),
                        "{op} window {w} call {c} refused mid-campaign: {v}"
                    );
                    if c == 0 {
                        window_first = Some(out.clone());
                        if w == 0 {
                            first_bytes.insert(op, out.clone());
                        } else {
                            assert_eq!(
                                &out, &first_bytes[op],
                                "{op} window {w} first response diverged from window 0"
                            );
                        }
                    }
                    if c == CALLS_PER_WINDOW - 1 {
                        window_last = Some(out);
                    }
                }
                assert_eq!(
                    window_first, window_last,
                    "{op} window {w}: first and last responses differ — nondeterminism"
                );
                curves.get_mut(op).unwrap().push(host.memory_pages());
            }
            let curve = &curves[op];
            let deltas: Vec<u64> = curve.windows(2).map(|d| d[1] - d[0]).collect();
            let worst = *deltas
                .iter()
                .max()
                .expect("campaign yields >= 2 window samples");
            let first_delta = *deltas.first().expect("campaign yields >= 2 window samples");
            eprintln!("campaign {op}: pages {curve:?} deltas {deltas:?}");
            assert!(
                worst <= FENCE_PAGES_PER_WINDOW,
                "{op}: per-window growth {worst} pages exceeds the fence {FENCE_PAGES_PER_WINDOW}: {curve:?}"
            );
            assert!(
                worst <= first_delta * ACCEL + 8,
                "{op}: accelerating leak curve (worst {worst} vs first {first_delta}): {deltas:?}"
            );
        }

        let cap = control_for("capabilities");
        let after = host.exec(&cap);
        assert_eq!(
            after["ok"],
            json!(true),
            "post-campaign capabilities: {after}"
        );
        drop(host);

        let mut fresh = EnclosureHost::new(FuelPolicy::Unbounded, EPOCH_DISARMED_TICKS);
        let r = fresh.exec(&cap);
        assert_eq!(r["ok"], json!(true), "respawned host: {r}");
    }

    #[test]
    fn stack_probes_formula_nesting_63_64_and_backward_depth_31_33() {
        let mut calibrator = EnclosureHost::new(FuelPolicy::Unbounded, 2000);

        let refuse64 = nested_formulae(64);
        let (_, spend64) = calibrator.exec_seeded(&refuse64, CALIBRATION_SEED);
        let budget_n3 = next_pow2_ceil(4 * spend64).max(CALIBRATION_FLOOR);
        let mut table = BTreeMap::new();
        table.insert("n3".to_string(), budget_n3);
        let mut host = EnclosureHost::new(FuelPolicy::PerOp(table), 2000);

        let admit63 = host.exec(&nested_formulae(63));
        assert_eq!(admit63["ok"], json!(true), "depth 63 must parse: {admit63}");
        let refuse = host
            .probe(&refuse64)
            .unwrap_or_else(|e| panic!("depth 64 must hit the in-module guard, not {e:?}"));
        assert_eq!(refuse["ok"], json!(false), "depth 64 must refuse: {refuse}");
        assert_eq!(
            refuse["error"]["kind"],
            json!("EngineRejected"),
            "the in-module parse guard must answer (a host fuel envelope would be ResourceLimit): {refuse}"
        );
        let msg = refuse["error"]["message"]
            .as_str()
            .expect("refusal envelope carries a string error.message");
        assert!(
            msg.contains("nested more than"),
            "refusal must name the nesting guard: {msg}"
        );

        let mut table_b = BTreeMap::new();
        table_b.insert("n3".to_string(), CALIBRATION_FLOOR);
        let mut host_b = EnclosureHost::new(FuelPolicy::PerOp(table_b), 2000);
        for d in [31usize, 33, 40] {
            let doc = json!({"op": "n3", "text": backward_chain(d)});
            let (_, spend) = host_b.exec_seeded_bytes(&doc, CALIBRATION_SEED);
            assert!(
                spend * 4 <= CALIBRATION_FLOOR,
                "depth {d} spend {spend} must keep the {CALIBRATION_FLOOR} budget >= 4x measured"
            );
            let v = host_b
                .probe(&doc)
                .unwrap_or_else(|e| panic!("depth {d} must admit under its budget, got {e:?}"));
            assert_eq!(
                v["ok"],
                json!(true),
                "depth {d} must admit typed (witnessed observed law): {v}"
            );
            eprintln!(
                "backward depth {d}: admitted typed under {CALIBRATION_FLOOR} budget, spend {spend} fuel"
            );
        }
    }

    #[test]
    fn run_eh_epoch_watchdog_exit99_and_default_posture_serves() {
        let stall = doubling_fixture();
        let mut frames = frame(stall.to_string().as_bytes());
        frames.extend(frame(br#"{"op":"capabilities"}"#));

        let out = run_eh(&["--epoch-ticks", "8"], &frames, Duration::from_secs(240));
        assert_eq!(out.code, 99, "stall must exit 99; stderr: {}", out.stderr);
        assert!(
            out.stderr.contains("epoch deadline expired"),
            "diagnostic must name the epoch deadline: {}",
            out.stderr
        );
        assert!(
            out.stderr.contains("wall-clock strangle"),
            "diagnostic must name the wall-clock strangle: {}",
            out.stderr
        );
        assert!(
            out.stderr.contains("guest frame #"),
            "the guest backtrace rides stderr for diagnosis: {}",
            out.stderr
        );

        let mut cap_frames = frame(br#"{"op":"capabilities"}"#);
        cap_frames.extend(frame(br#"{"op":"capabilities"}"#));
        let out = run_eh(&[], &cap_frames, Duration::from_secs(240));
        assert_eq!(
            out.code, 0,
            "default posture must serve; stderr: {}",
            out.stderr
        );
        assert!(
            out.stdout.len() > 8,
            "at least one reply frame expected, got {} bytes",
            out.stdout.len()
        );
        let (l, _) = (
            u32::from_be_bytes([out.stdout[0], out.stdout[1], out.stdout[2], out.stdout[3]])
                as usize,
            (),
        );
        assert!(out.stdout.len() >= 4 + l, "truncated reply frame");
        let reply: Value = serde_json::from_slice(&out.stdout[4..4 + l]).expect("reply is JSON");
        assert_eq!(reply["ok"], json!(true), "capabilities reply: {reply}");
    }

    #[test]
    fn enclosure_constants_and_failclosed_uncalibrated_ops_hold() {
        const {
            assert!(UNBOUNDED_FUEL >= 1_000_000_000_000_000);
            assert!(EPOCH_DISARMED_TICKS == 1u64 << 62);
        }

        let mut table = BTreeMap::new();
        table.insert("parse".to_string(), CALIBRATION_FLOOR);
        let mut host = EnclosureHost::new(FuelPolicy::PerOp(table), 2000);
        let cap = control_for("capabilities");
        match host.probe(&cap) {
            Err(EnclosureError::Fuel { budget }) => {
                assert_eq!(budget, 0, "uncalibrated op fails closed at zero budget");
                let env = host.request_envelope(&cap);
                assert_limit_envelope(&env, "guest_fuel", 0);
            }
            other => panic!("uncalibrated op must fail closed typed; got {other:?}"),
        }
        let parse = control_for("parse");
        let r = host.exec(&parse);
        assert_eq!(r["ok"], json!(true), "calibrated op admits: {r}");
    }

    #[test]
    fn unseeded_store_false_red_is_real() {
        let bytes = std::fs::read(common::enclosure::artifact_path()).expect("artifact");
        let mut cfg = wasmtime::Config::new();
        cfg.wasm_exceptions(true);
        cfg.consume_fuel(true);
        cfg.epoch_interruption(true);
        cfg.cranelift_opt_level(wasmtime::OptLevel::None);
        let engine = wasmtime::Engine::new(&cfg).expect("engine");
        let module = wasmtime::Module::new(&engine, &bytes[..]).expect("module");
        let mut store = wasmtime::Store::new(
            &engine,
            wasmtime_wasi::WasiCtxBuilder::new()
                .inherit_stdio()
                .build_p1(),
        );
        let mut linker = <wasmtime::Linker<wasmtime_wasi::p1::WasiP1Ctx>>::new(&engine);
        wasmtime_wasi::p1::add_to_linker_sync(&mut linker, |ctx| ctx).expect("links WASI");
        let instantiate = linker.instantiate(&mut store, &module);
        match instantiate {
            Err(e) => {
                let s = format!("{e:#}");
                assert!(
                    s.contains("fuel") || s.contains("interrupt") || s.contains("epoch"),
                    "the trap should name fuel or the epoch deadline: {s}"
                );
                eprintln!("false-red witnessed at instantiate: {s}");
            }
            Ok(instance) => {
                if let Ok(init) = instance.get_typed_func::<(), ()>(&mut store, "_initialize") {
                    let r = init.call(&mut store, ());
                    let err = r.expect_err("unseeded _initialize must trap (false red)");
                    let s = format!("{err:#}");
                    assert!(
                        s.contains("fuel") || s.contains("interrupt") || s.contains("epoch"),
                        "the trap should name fuel or the epoch deadline: {s}"
                    );
                    eprintln!("false-red witnessed at _initialize: {s}");
                } else {
                    panic!(
                        "module instantiates unseeded and exposes no _initialize — \
                         the false red did not fire; the enclosure's seeding law is untestable"
                    );
                }
            }
        }
    }
}

// ------------------------------------------------------------------ fibo_egress_eh

mod fibo_egress_eh {
    //! TC-FIBO-08 (COPY egress) — consolidated from `tests/wasm_fibo_egress_eh.rs`.

    use super::eh_harness::{
        close_session, engine_lock, exec_req_with, fixture, host_or_skip, open_session,
    };
    use serde_json::Value;

    const FIBO_SUBJECT: &str = "http://example.org/fibo#stmt1";

    fn exec_req(session: &str, turtle: &str) -> Value {
        exec_req_with(session, turtle, FIBO_SUBJECT, "http://example.org/fibo")
    }

    #[test]
    fn tc_fibo_08_copy_executes_with_pid_keyed_egress() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("TC-FIBO-08-compile", true) else {
            return;
        };
        const SESSION: &str = "fibo-08";

        let egress = format!("/tmp/fibo_accounts_{}.csv", std::process::id());
        let _ = std::fs::remove_file(&egress);
        let doc = fixture("tc08_copy.ttl").replace("/tmp/fibo_accounts.csv", &egress);
        assert!(
            doc.contains(&egress),
            "egress path rewrite must land in the admitted document"
        );

        open_session(&mut h, SESSION);
        h.exec(&exec_req(SESSION, &fixture("tc01_create.ttl")));
        h.exec(&exec_req(SESSION, &fixture("tc01_insert.ttl")));

        let cp = h.exec(&exec_req(SESSION, &doc));
        assert!(
            cp["receipt"].is_string() && cp["query_hash"].is_string(),
            "COPY receipt fields missing: {cp}"
        );

        let meta = std::fs::metadata(&egress)
            .unwrap_or_else(|e| panic!("COPY egress file {egress} missing: {e}"));
        assert!(meta.len() > 0, "egress artifact must carry bytes");
        if let Some(digest) = cp["digest"].as_str() {
            assert!(
                !digest.is_empty(),
                "G3 receipt digest present but empty: {cp}"
            );
        }
        let _ = std::fs::remove_file(&egress);

        close_session(&mut h, SESSION);
    }
}

// ------------------------------------------------------------------ fibo_fixtures_eh

mod fibo_fixtures_eh {
    //! Court 2 — materialized FIBO court-matrix fixtures (from `tests/wasm_fibo_fixtures_eh.rs`).

    use super::eh_harness::{
        close_session, engine_lock, exec_req_with, fixture, host_or_skip, open_session,
    };
    use serde_json::{Value, json};

    const FIBO_SUBJECT: &str = "http://example.org/fibo#stmt1";

    fn exec_req(session: &str, turtle: &str) -> Value {
        exec_req_with(session, turtle, FIBO_SUBJECT, "http://example.org/fibo")
    }

    fn select_doc(columns: &[&str]) -> String {
        let list: Vec<String> = columns
            .iter()
            .map(|c| format!("[ sql:columnName \"{c}\" ]"))
            .collect();
        format!(
            r#"@prefix sql: <http://graphlaw.org/sql#> .
@prefix ex: <http://example.org/fibo#> .
ex:stmt1 a sql:SelectStatement ;
    sql:statementIndex 1 ;
    sql:fromTable [ sql:tableName "fibo_accounts" ] ;
    sql:selectList ( {} ) ."#,
            list.join(" ")
        )
    }

    #[test]
    fn tc_fibo_01_create_insert_readback() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("TC-FIBO-01", false) else {
            return;
        };
        const SESSION: &str = "fibo-01";
        open_session(&mut h, SESSION);

        h.exec(&exec_req(SESSION, &fixture("tc01_create.ttl")));
        let ins = h.exec(&exec_req(SESSION, &fixture("tc01_insert.ttl")));
        assert!(
            ins["receipt"].is_string() && ins["query_hash"].is_string(),
            "INSERT receipt fields missing: {ins}"
        );

        let sel = h.exec(&exec_req(SESSION, &select_doc(&["id", "balance"])));
        assert_eq!(sel["rows_emitted"], json!(1), "exactly one row inserted");
        let body = h.stream_all(SESSION, sel["cursor"].as_str().expect("cursor id"));
        assert!(
            body.contains("1250.50") || body.contains("1250.5"),
            "balance must read back 1250.50; got: {body}"
        );

        close_session(&mut h, SESSION);
    }

    #[test]
    fn tc_fibo_02_bounded_update_executes_and_readback() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("TC-FIBO-02", false) else {
            return;
        };
        const SESSION: &str = "fibo-02";
        open_session(&mut h, SESSION);

        h.exec(&exec_req(SESSION, &fixture("tc01_create.ttl")));
        h.exec(&exec_req(SESSION, &fixture("tc01_insert.ttl")));

        let upd = h.exec(&exec_req(SESSION, &fixture("tc02_update_bounded.ttl")));
        assert!(
            upd["receipt"].is_string() && upd["query_hash"].is_string(),
            "UPDATE receipt fields missing: {upd}"
        );

        let sel = h.exec(&exec_req(SESSION, &select_doc(&["id", "balance"])));
        let body = h.stream_all(SESSION, sel["cursor"].as_str().expect("cursor id"));
        assert!(
            body.contains("99000.25"),
            "updated balance 99000.25 must appear; got: {body}"
        );
        assert!(
            !body.contains("1250.5"),
            "the pre-update balance must be gone after the bounded UPDATE; got: {body}"
        );

        close_session(&mut h, SESSION);
    }

    #[test]
    fn tc_fibo_03_unbounded_delete_refused_and_table_unchanged() {
        let _guard = engine_lock();
        let Some(mut h) = host_or_skip("TC-FIBO-03", false) else {
            return;
        };
        const SESSION: &str = "fibo-03";
        open_session(&mut h, SESSION);

        h.exec(&exec_req(SESSION, &fixture("tc01_create.ttl")));
        h.exec(&exec_req(SESSION, &fixture("tc01_insert.ttl")));

        let r = h
            .request(&exec_req(SESSION, &fixture("tc03_delete_unbounded.ttl")))
            .expect("request transport");
        assert_eq!(r["ok"], json!(false), "WHERE-less DELETE must refuse: {r}");
        let msg = r["error"]["message"]
            .as_str()
            .unwrap_or_else(|| panic!("refusal envelope missing error.message: {r}"));
        assert!(
            msg.contains("[REFUSAL-05] UnboundedMutationRefusal"),
            "refusal message must carry [REFUSAL-05] UnboundedMutationRefusal; got: {msg}"
        );

        let sel = h.exec(&exec_req(SESSION, &select_doc(&["id", "balance"])));
        assert_eq!(
            sel["rows_emitted"],
            json!(1),
            "row survives the refused DELETE"
        );
        let body = h.stream_all(SESSION, sel["cursor"].as_str().expect("cursor id"));
        assert!(
            body.contains("1250.5"),
            "pre-update balance must survive the refused mutation: {body}"
        );

        close_session(&mut h, SESSION);
    }
}

// ------------------------------------------------------------------ duckdb_lifecycle_eh

mod duckdb_lifecycle_eh {
    //! Court 1 — full in-wasm DDL->DML->SELECT->receipt lifecycle under wasmtime 48
    //! (from `tests/wasm_duckdb_lifecycle_eh.rs`).

    use std::path::PathBuf;

    use serde_json::{Value, json};

    use super::common::engine_court::wasm_path;
    use super::eh_harness::{
        Host, close_session, engine_lock, exec_req_with, fixture, open_session,
    };

    fn host() -> Host {
        let path = wasm_path().expect("wasm artifact missing; see Court C's typed SKIP");
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        Host::new(&bytes, false).unwrap_or_else(|e| panic!("instantiate {}: {e}", path.display()))
    }

    fn create_doc() -> String {
        fixture("tc01_create.ttl")
    }

    fn insert_doc() -> String {
        fixture("tc01_insert.ttl")
    }

    fn insert_row2_doc() -> String {
        r#"@prefix ex: <http://example.org/fibo#> .
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:stmt1 a sql:InsertStatement ;
    sql:statementIndex 1 ;
    sql:targetTable "fibo_accounts" ;
    sql:assignColumn "balance" ;
    sql:assignValue "250.00"^^xsd:decimal ."#
            .to_string()
    }

    fn sum_select_doc() -> String {
        r#"@prefix ex: <http://example.org/queries#> .
@prefix sql: <http://graphlaw.org/sql#> .

ex:stmt1 a sql:SelectStatement ;
    sql:statementIndex 5 ;
    sql:fromTable [ sql:tableName "fibo_accounts" ] ;
    sql:selectList ( [ sql:expression [
        sql:function <http://graphlaw.org/functions#SUM> ;
        sql:argument [ sql:columnName "balance" ] ] ] ) ."#
            .to_string()
    }

    fn load_core_functions_doc() -> String {
        r#"@prefix ex: <http://example.org/fibo#> .
@prefix sql: <http://graphlaw.org/sql#> .

ex:stmt1 a sql:LoadStatement ;
    sql:statementIndex 4 ;
    sql:targetTable "core_functions" ."#
            .to_string()
    }

    fn rows_select_doc() -> String {
        r#"@prefix ex: <http://example.org/fibo#> .
@prefix sql: <http://graphlaw.org/sql#> .

ex:stmt1 a sql:SelectStatement ;
    sql:statementIndex 5 ;
    sql:fromTable [ sql:tableName "fibo_accounts" ] ;
    sql:selectList ( [ sql:columnName "balance" ] ) ;
    sql:orderBy ( [ sql:columnName "balance" ] ) ."#
            .to_string()
    }

    fn update_doc() -> String {
        r#"@prefix ex: <http://example.org/fibo#> .
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:stmt1 a sql:UpdateStatement ;
    sql:statementIndex 2 ;
    sql:targetTable "fibo_accounts" ;
    sql:assignColumn "balance" ;
    sql:assignValue "99000.25"^^xsd:decimal ;
    sql:whereColumn "balance" ;
    sql:whereValue "1250.50"^^xsd:decimal ."#
            .to_string()
    }

    fn unbounded_update_doc() -> String {
        r#"@prefix ex: <http://example.org/fibo#> .
@prefix sql: <http://graphlaw.org/sql#> .
@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .

ex:stmt1 a sql:UpdateStatement ;
    sql:statementIndex 2 ;
    sql:targetTable "fibo_accounts" ;
    sql:assignColumn "balance" ;
    sql:assignValue "99000.25"^^xsd:decimal ."#
            .to_string()
    }

    fn exec_req(session: &str, turtle: &str) -> Value {
        exec_req_with(
            session,
            turtle,
            "http://example.org/queries#Q",
            "http://example.org/data",
        )
    }

    #[test]
    fn court_c_module_instantiates_under_wasmtime_with_exceptions() {
        let _guard = engine_lock();
        let Some(path) = wasm_path() else {
            if std::env::var("GRAPHLAW_REQUIRE_WASM").as_deref() == Ok("1") {
                panic!("GRAPHLAW_REQUIRE_WASM=1 but wasm artifact is missing (V2611-091)");
            }
            eprintln!(
                "// SKIP(typed): artifact not built — build with `WASI_SDK_PATH=<wasi-sdk> \
                 cargo build -p graphlaw-wasm --target wasm32-wasip1 --profile wasm`"
            );
            return;
        };
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        match Host::new(&bytes, false) {
            Ok(_host) => {}
            Err(e) => panic!(
                "module {} failed to instantiate under wasmtime+exceptions: {e}",
                path.display()
            ),
        }
    }

    #[test]
    fn court_a_ddl_dml_select_receipt_lifecycle() {
        let _guard = engine_lock();
        let mut h = host();
        const SESSION: &str = "lifecycle-a";
        open_session(&mut h, SESSION);

        let create = h.exec(&exec_req(SESSION, &create_doc()));
        assert!(
            create["receipt"].is_string() && create["query_hash"].is_string(),
            "CREATE receipt fields missing: {create}"
        );

        for doc in [&insert_doc(), &insert_row2_doc()] {
            let ins = h.exec(&exec_req(SESSION, doc));
            assert!(
                ins["receipt"].is_string() && ins["query_hash"].is_string(),
                "INSERT receipt fields missing: {ins}"
            );
        }

        let load = h.exec(&exec_req(SESSION, &load_core_functions_doc()));
        assert!(
            load["receipt"].is_string() && load["query_hash"].is_string(),
            "LOAD receipt fields missing: {load}"
        );
        let _sum = h.exec(&exec_req(SESSION, &sum_select_doc()));
        let sum = h.exec(&exec_req(SESSION, &sum_select_doc()));
        assert_eq!(
            sum["rows_emitted"],
            json!(1),
            "SUM aggregate emits exactly one row"
        );
        let body = h.stream_all(SESSION, sum["cursor"].as_str().expect("cursor id"));
        assert!(
            body.contains("1500.5"),
            "SUM(balance) over [1250.50, 250.00] must read back 1500.50; got: {body}"
        );

        let upd = h.exec(&exec_req(SESSION, &update_doc()));
        assert!(
            upd["receipt"].is_string() && upd["query_hash"].is_string(),
            "UPDATE receipt fields missing: {upd}"
        );

        let all = h.exec(&exec_req(SESSION, &rows_select_doc()));
        assert_eq!(all["rows_emitted"], json!(2), "exactly two rows survive");
        let rows = h.stream_all(SESSION, all["cursor"].as_str().expect("cursor id"));
        assert!(rows.contains("250"), "row 250.00 untouched: {rows}");
        assert!(
            rows.contains("99000.25"),
            "1250.50 was updated to 99000.25: {rows}"
        );
        assert!(
            !rows.contains("1250.5"),
            "1250.50 must be gone after UPDATE: {rows}"
        );

        let sum2 = h.exec(&exec_req(SESSION, &sum_select_doc()));
        let body2 = h.stream_all(SESSION, sum2["cursor"].as_str().expect("cursor id"));
        assert!(
            body2.contains("99250.25"),
            "SUM(balance) after UPDATE must be 99250.25; got: {body2}"
        );

        close_session(&mut h, SESSION);
    }

    #[test]
    fn court_b_whereless_update_refused_and_table_unchanged() {
        let _guard = engine_lock();
        let mut h = host();
        const SESSION: &str = "lifecycle-b";
        open_session(&mut h, SESSION);

        h.exec(&exec_req(SESSION, &create_doc()));
        h.exec(&exec_req(SESSION, &insert_doc()));
        h.exec(&exec_req(SESSION, &insert_row2_doc()));

        let r = h
            .request(&exec_req(SESSION, &unbounded_update_doc()))
            .expect("request transport");
        assert_eq!(
            r["ok"],
            json!(false),
            "WHERE-less UPDATE must be refused, not executed: {r}"
        );
        let msg = r["error"]["message"]
            .as_str()
            .unwrap_or_else(|| panic!("refusal envelope missing error.message: {r}"));
        assert!(
            msg.contains("[REFUSAL-05]"),
            "refusal must carry the stable code [REFUSAL-05]; got: {msg}"
        );

        let all = h.exec(&exec_req(SESSION, &rows_select_doc()));
        assert_eq!(all["rows_emitted"], json!(2), "no row was added or removed");
        let rows = h.stream_all(SESSION, all["cursor"].as_str().expect("cursor id"));
        assert!(
            rows.contains("1250.5") && rows.contains("250"),
            "both original values survive the refused mutation: {rows}"
        );
        assert!(
            !rows.contains("99000.25"),
            "the unbounded mutation never landed: {rows}"
        );

        close_session(&mut h, SESSION);
    }

    const LEGACY_DIGEST: &str = "f149433c6e1a84ec95e961ac92b16b65b28e15d6fd8546beb1779d3b54a02e7e";

    #[test]
    fn court_d_legacy_pin_shipped_artifact_refuses_duckdb_op() {
        let _guard = engine_lock();
        let shipped = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("priv/graphlaw.wasm");
        let bytes = match std::fs::read(&shipped) {
            Ok(b) => b,
            Err(_) => {
                if std::env::var("GRAPHLAW_REQUIRE_WASM").as_deref() == Ok("1") {
                    panic!(
                        "GRAPHLAW_REQUIRE_WASM=1 but {} is missing (V2611-091)",
                        shipped.display()
                    );
                }
                eprintln!(
                    "// SKIP(typed): legacy witness artifact {} missing — before-state \
                     refusal lives in the receipt now",
                    shipped.display()
                );
                return;
            }
        };
        let digest = graphlaw::canon::sha512_hex32(&bytes);
        if digest != LEGACY_DIGEST {
            if std::env::var("GRAPHLAW_REQUIRE_WASM").as_deref() == Ok("1") {
                panic!(
                    "GRAPHLAW_REQUIRE_WASM=1 but {} digest {digest} no longer matches the legacy \
                     pin ({LEGACY_DIGEST}) (V2611-3635)",
                    shipped.display()
                );
            }
            eprintln!(
                "// SKIP(typed): {} digest {digest} no longer matches the legacy \
                 pre-duckdb pin ({LEGACY_DIGEST}); artifact re-pinned past the before-state",
                shipped.display()
            );
            return;
        }
        let mut h = match Host::new(&bytes, false) {
            Ok(h) => h,
            Err(e) => {
                if std::env::var("GRAPHLAW_REQUIRE_WASM").as_deref() == Ok("1") {
                    panic!(
                        "GRAPHLAW_REQUIRE_WASM=1 but legacy artifact cannot be driven: {e} (V2611-091)"
                    );
                }
                eprintln!(
                    "// SKIP(typed): cannot drive the legacy artifact under the \
                     wasmtime EH host: {e}"
                );
                return;
            }
        };
        let out = h
            .request(&json!({"op": "duckdb", "mode": "close", "cursor": "x"}))
            .expect("request transport");
        assert_eq!(out["ok"], Value::Bool(false), "{out}");
        assert_eq!(out["error"]["kind"], "Unsupported", "{out}");
        let msg = out["error"]["message"]
            .as_str()
            .expect("close-refusal envelope must carry a string error.message");
        assert!(msg.contains("unknown op"), "{out}");
    }
}
