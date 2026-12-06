//! PRD-9 court: replay is byte-identical; one flipped byte / param / graph triple fails verify.

use graphlaw::ddl::receipt::{canonical_bytes_from_turtle, projection_receipt, verify};
use graphlaw::ddl::refusal::DdlRefusal;

const G: &str = "@prefix ex: <https://example.org/> .\nex:a ex:p ex:b .\nex:b ex:p ex:c .\n";
const G_REORDERED: &str =
    "@prefix ex: <https://example.org/> .\nex:b ex:p ex:c .\nex:a ex:p ex:b .\n";
const G_MUT: &str = "@prefix ex: <https://example.org/> .\nex:a ex:p ex:b .\nex:b ex:p ex:d .\n";
const EMITTER: &str = "pddl/1";
const PARAMS: &str = "dialect=pddl;strict=1";

fn files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "domain.pddl",
            b"(define (domain d) (:predicates (p ?x)))\n".to_vec(),
        ),
        (
            "problem.pddl",
            b"(define (problem q) (:domain d))\n".to_vec(),
        ),
    ]
}

fn refs<'a>(v: &'a [(&'static str, Vec<u8>)]) -> Vec<(&'static str, &'a [u8])> {
    v.iter().map(|(p, b)| (*p, b.as_slice())).collect()
}

#[test]
fn replay_is_byte_identical_and_verifies() {
    let canon = canonical_bytes_from_turtle(G).expect("canon");
    let f = files();
    let r1 = projection_receipt(&canon, EMITTER, PARAMS, &refs(&f)).expect("receipt");
    let canon2 = canonical_bytes_from_turtle(G_REORDERED).expect("canon");
    let mut rev = f.clone();
    rev.reverse();
    let r2 = projection_receipt(&canon2, EMITTER, PARAMS, &refs(&rev)).expect("receipt");
    assert_eq!(
        r1, r2,
        "replay (reordered graph and file order) must be identical"
    );
    assert_eq!(r1.files.len(), 2);
    verify(&r1, &canon, &refs(&f)).expect("verify");
}

#[test]
fn flipping_one_byte_of_one_file_fails() {
    let canon = canonical_bytes_from_turtle(G).expect("canon");
    let f = files();
    let r = projection_receipt(&canon, EMITTER, PARAMS, &refs(&f)).expect("receipt");
    for fi in 0..f.len() {
        let mut m = f.clone();
        m[fi].1[0] ^= 0x01;
        assert!(
            verify(&r, &canon, &refs(&m)).is_err(),
            "file {fi} flip must fail"
        );
    }
}

#[test]
fn flipping_a_param_or_emitter_fails() {
    let canon = canonical_bytes_from_turtle(G).expect("canon");
    let f = files();
    let r = projection_receipt(&canon, EMITTER, PARAMS, &refs(&f)).expect("receipt");
    let mut p = r.clone();
    p.params = "dialect=pddl;strict=0".to_string();
    assert!(verify(&p, &canon, &refs(&f)).is_err());
    let mut e = r.clone();
    e.emitter_id = "pddl/2".to_string();
    assert!(verify(&e, &canon, &refs(&f)).is_err());
}

#[test]
fn mutated_graph_missing_file_and_duplicate_path_fail() {
    let canon = canonical_bytes_from_turtle(G).expect("canon");
    let canon_mut = canonical_bytes_from_turtle(G_MUT).expect("canon");
    assert_ne!(canon, canon_mut);
    let f = files();
    let r = projection_receipt(&canon, EMITTER, PARAMS, &refs(&f)).expect("receipt");
    assert!(
        matches!(
            verify(&r, &canon_mut, &refs(&f)),
            Err(DdlRefusal::Drift { .. })
        ),
        "graph mutation must be Drift"
    );
    assert!(
        verify(&r, &canon, &refs(&f)[..1]).is_err(),
        "dropped file must fail"
    );
    let dup = vec![("a", &b"x"[..]), ("a", &b"y"[..])];
    assert!(matches!(
        projection_receipt(&canon, EMITTER, PARAMS, &dup),
        Err(DdlRefusal::Malformed { .. })
    ));
}

#[test]
fn tampered_receipt_digest_fails() {
    let canon = canonical_bytes_from_turtle(G).expect("canon");
    let f = files();
    let mut r = projection_receipt(&canon, EMITTER, PARAMS, &refs(&f)).expect("receipt");
    r.receipt_digest_hex = "0".repeat(64);
    assert!(verify(&r, &canon, &refs(&f)).is_err());
}
