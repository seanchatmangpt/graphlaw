//! PCCf surface court: the leaf exposes no fake admission entry point.

use graphlaw::pccf::{PccfRefusal, parse_pccf};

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
fn parse_exact_736_is_ok() {
    assert!(parse_pccf(&[0u8; 736]).is_ok());
}

#[test]
fn parse_ten_bytes_refuses_bad_length() {
    assert_eq!(
        parse_pccf(&[0u8; 10]).unwrap_err(),
        PccfRefusal::BadLength { got: 10 }
    );
}
