//! Chicago outer-boundary court condensing `ddl_receipt_court` and `ddl_refusal_court`:
//! real `ddl::extract` -> `ddl::pddl` compilation, `SHA-512[..32]` receipt verification,
//! paired tamper/mutation refusals, and `docs/refusals.md` registry parity.

use graphlaw::ddl::extract::extract;
use graphlaw::ddl::pddl::{emit_domain, emit_problem};
use graphlaw::ddl::receipt::{FileDigest, canonical_bytes_from_turtle, projection_receipt, verify};
use graphlaw::ddl::refusal::DdlRefusal;
use graphlaw::dialect::{Refusal, RefusalKind};
use sha2::{Digest, Sha512};

const EMITTER: &str = "pddl/1";
const PARAMS: &str = "dialect=pddl;strict=1";
const DOMAIN_GRAPH: &[u8] = b"graphlaw.ddl.projection.graph.v1";
const DOMAIN_FILE: &[u8] = b"graphlaw.ddl.projection.file.v1";
const DOMAIN_RECEIPT: &[u8] = b"graphlaw.ddl.projection.receipt.v1";

fn sha512_hex32(domain: &[u8], parts: &[&[u8]]) -> String {
    let mut h = Sha512::new();
    h.update((domain.len() as u64).to_le_bytes());
    h.update(domain);
    for part in parts {
        h.update((part.len() as u64).to_le_bytes());
        h.update(part);
    }
    hex::encode(&h.finalize()[..32])
}

fn fold_hex32(graph_hex: &str, files: &[FileDigest]) -> String {
    let mut h = Sha512::new();
    h.update((DOMAIN_RECEIPT.len() as u64).to_le_bytes());
    h.update(DOMAIN_RECEIPT);
    h.update((graph_hex.len() as u64).to_le_bytes());
    h.update(graph_hex.as_bytes());
    h.update((files.len() as u64).to_le_bytes());
    for f in files {
        h.update((f.path.len() as u64).to_le_bytes());
        h.update(f.path.as_bytes());
        h.update((f.blake3_hex.len() as u64).to_le_bytes());
        h.update(f.blake3_hex.as_bytes());
    }
    hex::encode(&h.finalize()[..32])
}

fn compile_logistics() -> (String, Vec<u8>, Vec<(&'static str, Vec<u8>)>) {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/ddl/logistics_min.ttl"
    );
    let turtle = std::fs::read_to_string(path).expect("read logistics_min.ttl");
    let model = extract(&turtle).expect("extract logistics_min");
    let domain = emit_domain(&model).expect("emit domain");
    let problem = emit_problem(&model).expect("emit problem");
    let canon = canonical_bytes_from_turtle(&turtle).expect("canonicalize turtle");
    let files = vec![
        ("domain.pddl", domain.into_bytes()),
        ("problem.pddl", problem.into_bytes()),
    ];
    (turtle, canon, files)
}

fn refs<'a>(v: &'a [(&'static str, Vec<u8>)]) -> Vec<(&'static str, &'a [u8])> {
    v.iter().map(|(p, b)| (*p, b.as_slice())).collect()
}

fn all_refusals() -> Vec<DdlRefusal> {
    vec![
        DdlRefusal::Unsupported {
            construct: "owl:Restriction".into(),
        },
        DdlRefusal::Malformed {
            detail: "dangling list".into(),
        },
        DdlRefusal::ResourceLimit {
            limit: "ddl_tables",
        },
        DdlRefusal::Validator {
            detail: "duckdb: syntax".into(),
        },
        DdlRefusal::Drift {
            detail: "hash differs".into(),
        },
    ]
}

fn register_row<'a>(md: &'a str, code: &str) -> Option<(String, &'a str)> {
    let prefix = format!("| `{code}` |");
    md.lines().find(|l| l.starts_with(&prefix)).and_then(|l| {
        let cells: Vec<&str> = l.split('|').map(str::trim).collect();
        let name = cells.get(2).copied()?.trim_matches('`').to_string();
        Some((name, l))
    })
}

#[test]
fn compile_receipt_and_sha512_replay_are_byte_identical() {
    let (_turtle, canon, files) = compile_logistics();
    let r1 = projection_receipt(&canon, EMITTER, PARAMS, &refs(&files)).expect("receipt");

    // Reversed file slice order must yield a byte-identical receipt.
    let mut rev = files.clone();
    rev.reverse();
    let r2 = projection_receipt(&canon, EMITTER, PARAMS, &refs(&rev)).expect("receipt rev");
    assert_eq!(r1, r2);
    assert_eq!(r1.files.len(), 2);

    // Independent SHA-512[..32] cross-verification of graph, file, and folded digests.
    let expected_graph = sha512_hex32(
        DOMAIN_GRAPH,
        &[&canon, EMITTER.as_bytes(), PARAMS.as_bytes()],
    );
    assert_eq!(r1.graph_digest_hex, expected_graph);
    assert_eq!(r1.graph_digest_hex.len(), 64);
    for (f, (path, bytes)) in r1.files.iter().zip(files.iter()) {
        assert_eq!(f.path, *path);
        assert_eq!(f.blake3_hex, sha512_hex32(DOMAIN_FILE, &[bytes]));
    }
    assert_eq!(
        r1.receipt_digest_hex,
        fold_hex32(&r1.graph_digest_hex, &r1.files)
    );
    verify(&r1, &canon, &refs(&files)).expect("verify");

    // Triple-order invariance across canonicalization.
    let g1 = "@prefix ex: <https://example.org/> .\nex:a ex:p ex:b .\nex:b ex:p ex:c .\n";
    let g2 = "@prefix ex: <https://example.org/> .\nex:b ex:p ex:c .\nex:a ex:p ex:b .\n";
    assert_eq!(
        canonical_bytes_from_turtle(g1).expect("c1"),
        canonical_bytes_from_turtle(g2).expect("c2")
    );
}

#[test]
fn receipt_verify_rejects_every_tamper_mutant() {
    let (turtle, canon, files) = compile_logistics();
    let r = projection_receipt(&canon, EMITTER, PARAMS, &refs(&files)).expect("receipt");

    // Flip 1 byte in each emitted file.
    for fi in 0..files.len() {
        let mut m = files.clone();
        m[fi].1[0] ^= 0x01;
        assert!(matches!(
            verify(&r, &canon, &refs(&m)),
            Err(DdlRefusal::Drift { .. })
        ));
    }
    // Mutate params or emitter_id.
    let mut bad_p = r.clone();
    bad_p.params = "dialect=pddl;strict=0".into();
    assert!(matches!(
        verify(&bad_p, &canon, &refs(&files)),
        Err(DdlRefusal::Drift { .. })
    ));
    let mut bad_e = r.clone();
    bad_e.emitter_id = "pddl/2".into();
    assert!(matches!(
        verify(&bad_e, &canon, &refs(&files)),
        Err(DdlRefusal::Drift { .. })
    ));
    // Mutate graph triple.
    let mut_turtle =
        format!("{turtle}\n<https://example.org/extra> <https://example.org/p> \"1\" .\n");
    let canon_mut = canonical_bytes_from_turtle(&mut_turtle).expect("mut canon");
    assert_ne!(canon, canon_mut);
    assert!(matches!(
        verify(&r, &canon_mut, &refs(&files)),
        Err(DdlRefusal::Drift { .. })
    ));
    // Drop emitted file, tamper receipt digest, or pass duplicate path.
    assert!(matches!(
        verify(&r, &canon, &refs(&files)[..1]),
        Err(DdlRefusal::Drift { .. })
    ));
    let mut bad_d = r.clone();
    bad_d.receipt_digest_hex = "0".repeat(64);
    assert!(matches!(
        verify(&bad_d, &canon, &refs(&files)),
        Err(DdlRefusal::Drift { .. })
    ));
    assert!(matches!(
        projection_receipt(&canon, EMITTER, PARAMS, &[("a", b"x"), ("a", b"y")]),
        Err(DdlRefusal::Malformed { .. })
    ));
}

#[test]
fn ddl_compilation_refusals_surface_typed_codes() {
    assert!(matches!(
        extract("not valid turtle @@@"),
        Err(DdlRefusal::Malformed { .. })
    ));
    assert!(matches!(
        canonical_bytes_from_turtle("not valid turtle @@@"),
        Err(DdlRefusal::Malformed { .. })
    ));
    let unknown = "@prefix ddl: <https://graphlaw.dev/ddl#> .\n<https://example.org/x> a ddl:UnknownConstruct .\n";
    assert!(matches!(
        extract(unknown),
        Err(DdlRefusal::Unsupported { .. })
    ));
}

#[test]
fn refusal_registry_covers_every_code_with_anti_vacuity() {
    let md = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/refusals.md"))
        .expect("read docs/refusals.md");
    let refusals = all_refusals();
    let mut codes: Vec<&str> = refusals.iter().map(DdlRefusal::code).collect();
    for r in &refusals {
        assert!(r.to_string().starts_with(&format!("[{}]", r.code())));
        let (name, row) = register_row(&md, r.code())
            .unwrap_or_else(|| panic!("code {} missing from docs/refusals.md", r.code()));
        assert_eq!(name, r.name());
        assert!(row.contains("DdlRefusal::"));
    }
    codes.sort();
    codes.dedup();
    assert_eq!(codes.len(), 5);

    // Anti-vacuity: dropping DDL-REFUSAL-03 must fail lookup; unknown code is None.
    let mutated: String = md
        .lines()
        .filter(|l| !l.starts_with("| `DDL-REFUSAL-03` |"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(register_row(&md, "DDL-REFUSAL-03").is_some());
    assert!(register_row(&mutated, "DDL-REFUSAL-03").is_none());
    assert!(register_row(&md, "DDL-REFUSAL-99").is_none());
}

#[test]
fn ddl_refusal_converts_to_dialect_refusal_preserving_kind_and_code() {
    let kinds: Vec<RefusalKind> = all_refusals()
        .into_iter()
        .map(|r| Refusal::from(r).kind)
        .collect();
    assert_eq!(
        kinds,
        vec![
            RefusalKind::Unsupported,
            RefusalKind::EngineRejected,
            RefusalKind::ResourceLimit,
            RefusalKind::EngineRejected,
            RefusalKind::Unsupported,
        ]
    );
    let r: Refusal = DdlRefusal::Drift { detail: "x".into() }.into();
    assert!(r.message.as_str().contains("DDL-REFUSAL-05"));
}
