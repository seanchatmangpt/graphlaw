//! Chicago-pure seal court for `graphlaw::elixir_ast`.
//!
//! Verifies domain-separated SHA-512[..32] sealing, Turtle round-trip seal
//! identity, 1-bit tamper rejection across every sealed field, and fail-closed
//! refusal of unsafe remote calls at both `compile_source` and `compile_turtle`.

use graphlaw::elixir_ast::{
    BinaryOp, DefKind, ExExpr, ExFunction, ExLiteral, ExModule, ExPattern, ExProgram, Ident,
    ModuleName, RefusalCode, compile_program, compile_source, compile_turtle, compute_seal,
    to_turtle,
};

const SAFE_SOURCE: &str = "\
defmodule Math.Adder do
  def add(a, b) do
    a + b
  end
end
";

const UNSAFE_SOURCE: &str = "\
defmodule Danger.Runner do
  def run() do
    Code.eval_string(\"1 + 1\")
  end
end
";

fn safe_program() -> ExProgram {
    ExProgram {
        modules: vec![ExModule {
            name: ModuleName("Math.Adder".to_string()),
            moduledoc: None,
            directives: Vec::new(),
            struct_def: None,
            attributes: Vec::new(),
            functions: vec![ExFunction {
                kind: DefKind::Def,
                name: Ident("add".to_string()),
                params: vec![
                    ExPattern::Var("a".to_string()),
                    ExPattern::Var("b".to_string()),
                ],
                guard: None,
                body: ExExpr::Binary {
                    op: BinaryOp::Add,
                    left: Box::new(ExExpr::Var("a".to_string())),
                    right: Box::new(ExExpr::Var("b".to_string())),
                },
                doc: None,
                spec: None,
            }],
        }],
    }
}

fn unsafe_program() -> ExProgram {
    ExProgram {
        modules: vec![ExModule {
            name: ModuleName("Danger.Runner".to_string()),
            moduledoc: None,
            directives: Vec::new(),
            struct_def: None,
            attributes: Vec::new(),
            functions: vec![ExFunction {
                kind: DefKind::Def,
                name: Ident("run".to_string()),
                params: Vec::new(),
                guard: None,
                body: ExExpr::RemoteCall {
                    module: ModuleName("Code".to_string()),
                    name: Ident("eval_string".to_string()),
                    args: vec![ExExpr::Lit(ExLiteral::String("1 + 1".to_string()))],
                },
                doc: None,
                spec: None,
            }],
        }],
    }
}

/// Flip the least-significant bit of the first ASCII byte in `s`, preserving UTF-8.
fn flip_one_bit(s: &str) -> String {
    let mut bytes = s.as_bytes().to_vec();
    let idx = bytes
        .iter()
        .position(|b| b.is_ascii())
        .expect("sealed string must contain at least one ASCII byte");
    bytes[idx] ^= 0x01;
    String::from_utf8(bytes).expect("flipping bit 0 of an ASCII byte preserves UTF-8")
}

#[test]
fn compile_source_seals_deterministically_and_roundtrips_turtle() {
    let first = compile_source(SAFE_SOURCE).expect("safe source must compile");
    let second = compile_source(SAFE_SOURCE).expect("repeated compile must succeed");

    assert!(first.verify_seal(), "freshly compiled artifact must verify");
    assert!(
        first.ni_digest.starts_with("ni:///sha-512;"),
        "unexpected ni_digest prefix: {}",
        first.ni_digest
    );
    assert_eq!(first.seal_hex.len(), 64, "seal_hex must be 64 hex chars");
    assert!(
        first
            .seal_hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "seal_hex must be lowercase hex: {}",
        first.seal_hex
    );
    assert_eq!(
        first.admission_seal,
        compute_seal(&first.turtle, &first.source),
        "admission_seal must match compute_seal(turtle, source)"
    );

    assert_eq!(first.source, second.source);
    assert_eq!(first.turtle, second.turtle);
    assert_eq!(first.admission_seal, second.admission_seal);
    assert_eq!(first.seal_hex, second.seal_hex);
    assert_eq!(first.ni_digest, second.ni_digest);

    let from_ttl = compile_turtle(&first.turtle).expect("canonical turtle must recompile");
    assert!(from_ttl.verify_seal(), "recompiled artifact must verify");
    assert_eq!(from_ttl.admission_seal, first.admission_seal);
    assert_eq!(from_ttl.seal_hex, first.seal_hex);
    assert_eq!(from_ttl.ni_digest, first.ni_digest);
}

#[test]
fn compile_program_matches_compile_source_seal() {
    let from_src = compile_source(SAFE_SOURCE).expect("safe source must compile");
    let from_prog = compile_program(safe_program()).expect("safe program must compile");

    assert!(from_prog.verify_seal());
    assert_eq!(from_prog.admission_seal, from_src.admission_seal);
    assert_eq!(from_prog.seal_hex, from_src.seal_hex);
    assert_eq!(from_prog.ni_digest, from_src.ni_digest);
}

#[test]
fn one_bit_flip_in_any_sealed_field_fails_verify_seal() {
    let base = compile_source(SAFE_SOURCE).expect("safe source must compile");
    assert!(base.verify_seal(), "baseline must verify before mutation");

    let mut bad_source = base.clone();
    bad_source.source = flip_one_bit(&bad_source.source);
    assert!(!bad_source.verify_seal(), "1-bit flip in source must fail");

    let mut bad_turtle = base.clone();
    bad_turtle.turtle = flip_one_bit(&bad_turtle.turtle);
    assert!(!bad_turtle.verify_seal(), "1-bit flip in turtle must fail");

    let mut bad_seal = base.clone();
    bad_seal.admission_seal[0] ^= 0x01;
    assert!(
        !bad_seal.verify_seal(),
        "1-bit flip in admission_seal must fail"
    );

    let mut bad_hex = base.clone();
    bad_hex.seal_hex = flip_one_bit(&bad_hex.seal_hex);
    assert!(!bad_hex.verify_seal(), "1-bit flip in seal_hex must fail");

    let mut bad_ni = base.clone();
    bad_ni.ni_digest = flip_one_bit(&bad_ni.ni_digest);
    assert!(!bad_ni.verify_seal(), "1-bit flip in ni_digest must fail");
}

#[test]
fn unsafe_call_refuses_at_compile_source_and_compile_turtle() {
    let src_err = compile_source(UNSAFE_SOURCE).expect_err("unsafe source must refuse");
    assert_eq!(
        src_err.code,
        RefusalCode::UnsafeCall,
        "expected UnsafeCall from compile_source, got {src_err}"
    );

    let unsafe_ttl = to_turtle(&unsafe_program());
    let ttl_err = compile_turtle(&unsafe_ttl).expect_err("unsafe turtle must refuse");
    assert_eq!(
        ttl_err.code,
        RefusalCode::UnsafeCall,
        "expected UnsafeCall from compile_turtle, got {ttl_err}"
    );
}
