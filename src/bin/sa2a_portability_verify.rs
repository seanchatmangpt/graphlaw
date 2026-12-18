//! Verify the SA2A run12 portable evidence corpus through GraphLaw's real JSON ABI.
//! This is evidence verification only: it never grants authority or performs DO.
use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::ExitCode};

fn corpus_dir() -> PathBuf {
    std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("conformance/sa2a/portable/run12")
        })
}
fn request(v: Value) -> Result<Value, String> {
    serde_json::from_slice(&graphlaw::abi::call(v.to_string().as_bytes()))
        .map_err(|e| format!("GraphLaw ABI returned non-JSON: {e}"))
}
fn fail(msg: String) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(2)
}
fn main() -> ExitCode {
    let dir = corpus_dir();
    let mut files: Vec<_> = match fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(e) => fail(format!(
            "cannot read run12 corpus dir {}: {e}",
            dir.display()
        )),
    }
    .map(|e| match e {
        Ok(e) => e.path(),
        Err(e) => fail(format!("cannot read entry in {}: {e}", dir.display())),
    })
    .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("ttl"))
    .collect();
    files.sort();
    let mut admitted = 0usize;
    let mut refused = 0usize;
    for path in &files {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => fail(format!(
                "cannot read corpus file {} as UTF-8: {e}",
                path.display()
            )),
        };
        let parsed = request(json!({"op":"parse","text":text,"dialect":"turtle"}))
            .unwrap_or_else(|e| fail(format!("{}: parse: {e}", path.display())));
        assert_eq!(
            parsed["ok"],
            true,
            "{} failed GraphLaw parse: {}",
            path.display(),
            parsed
        );
        let canonical = request(json!({"op":"canonical","data":{"text":text,"dialect":"turtle"}}))
            .unwrap_or_else(|e| fail(format!("{}: canonicalize: {e}", path.display())));
        assert_eq!(
            canonical["ok"],
            true,
            "{} failed RDFC canonicalization: {}",
            path.display(),
            canonical
        );
        if text.contains("sa2a:expected \"ADMIT\"") {
            admitted += 1;
            for invariant in [
                "sa2a:authority \"NONE\"",
                "sa2a:consequence \"EVIDENCE_ONLY\"",
                "sa2a:canonicalization \"RDFC-1.0\"",
            ] {
                assert!(
                    text.contains(invariant),
                    "{} missing {}",
                    path.display(),
                    invariant
                );
            }
        } else if text.contains("sa2a:expected \"REFUSE\"") {
            refused += 1;
            assert!(
                text.contains("sa2a:violation"),
                "{} refusal lacks typed violation",
                path.display()
            );
        } else {
            fail(format!("{} lacks expected disposition", path.display()));
        }
    }
    assert_eq!(
        files.len(),
        50,
        "run12 corpus must contain exactly 50 vectors"
    );
    println!(
        "{{\"ok\":true,\"vectors\":{},\"admit\":{},\"refuse\":{},\"authority\":\"NONE\"}}",
        files.len(),
        admitted,
        refused
    );
    ExitCode::SUCCESS
}
