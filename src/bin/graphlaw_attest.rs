//! `graphlaw-attest`: sign/verify an arbitrary file with `graphlaw::attest`.
//!
//! ```text
//! graphlaw-attest sign   --key-seed-hex <hex> --in <file> [--out <attestation.json>]
//! graphlaw-attest verify --in <file> --attestation <json> --trusted-key <hex> [...]
//! graphlaw-attest pubkey --key-seed-hex <hex>
//! ```
//!
//! `sign` writes the canonical attestation JSON (and prints it). `verify`
//! re-reads the file and attestation, runs `attest::verify_bytes`, and prints
//! `VERIFIED` or `REFUSED: <error>`. Exit codes: 0 ok, 1 refused, 2 usage/IO.

use std::path::PathBuf;
use std::process::ExitCode;

use graphlaw::attest::{
    AttestError, Attestation, SigningKey, TrustedKeys, check_attest_algorithm, sign_bytes,
    verify_bytes,
};

struct Args {
    mode: Mode,
    seed_hex: Option<String>,
    input: Option<PathBuf>,
    out: Option<PathBuf>,
    attestation_path: Option<PathBuf>,
    keys: Vec<String>,
    alg: Option<String>,
}

enum Mode {
    Sign,
    Verify,
    Pubkey,
}

const HELP: &str = "\
graphlaw-attest — sign or verify an arbitrary file with SHA-512 attestations.

Usage:
  graphlaw-attest sign   --key-seed-hex <hex> --in <file> [--out <attestation.json>] [--alg <alg>]
  graphlaw-attest verify --in <file> --attestation <json> --trusted-key <hex> [...] [--alg <alg>]
  graphlaw-attest pubkey --key-seed-hex <hex>

Commands:
  sign    Sign the file; writes (or prints) the canonical attestation JSON
  verify  Re-read the file and attestation; prints `VERIFIED` or `REFUSED: <error>`
  pubkey  Print the SHA-512 verifying key derived from the 32-byte seed

Flags:
  --key-seed-hex <hex>  Signing seed, 64 hex chars (32 bytes)
  --in <file>           Payload file to sign or verify
  --out <file>          Where `sign` writes the attestation (default: stdout)
  --attestation <file>  Attestation JSON for `verify`
  --trusted-key <hex>   SHA-512 verifying key, 64 hex chars (32 bytes); repeatable
  --alg <alg>           Optional profile algorithm check (classical Ed25519 refuses 0xE401)

Exit codes: 0 ok, 1 refused (signature/verification/profile failure), 2 usage or I/O error.";

fn usage(msg: &str) -> ExitCode {
    eprintln!("graphlaw-attest: {msg}");
    eprintln!(
        "usage: graphlaw-attest sign --key-seed-hex <hex> --in <file> [--out <att.json>]\n       \
         graphlaw-attest verify --in <file> --attestation <json> --trusted-key <hex> [...]\n       \
         graphlaw-attest pubkey --key-seed-hex <hex>"
    );
    eprintln!("run `graphlaw-attest --help` for flag details");
    ExitCode::from(2)
}

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mode = match it.next().as_deref() {
        Some("sign") => Mode::Sign,
        Some("verify") => Mode::Verify,
        Some("pubkey") => Mode::Pubkey,
        Some("--help" | "-h") => return Err(HELP.to_string()),
        _ => return Err("first argument must be `sign`, `verify` or `pubkey` (try --help)".into()),
    };
    let (mut seed_hex, mut input, mut out, mut attestation_path, mut alg) =
        (None, None, None, None, None);
    let mut keys = Vec::new();
    while let Some(flag) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("`{flag}` needs a value"));
        match flag.as_str() {
            "--key-seed-hex" => seed_hex = Some(val()?),
            "--in" => input = Some(PathBuf::from(val()?)),
            "--out" => out = Some(PathBuf::from(val()?)),
            "--attestation" => attestation_path = Some(PathBuf::from(val()?)),
            "--trusted-key" => keys.push(val()?),
            "--alg" => alg = Some(val()?),
            other => return Err(format!("unknown argument `{other}` (try --help)")),
        }
    }
    match mode {
        Mode::Pubkey if seed_hex.is_none() => Err("pubkey needs --key-seed-hex".into()),
        Mode::Pubkey => Ok(Args {
            mode,
            seed_hex,
            input: None,
            out,
            attestation_path,
            keys,
            alg,
        }),
        _ => {
            let input = input.ok_or("missing --in")?;
            match mode {
                Mode::Sign if seed_hex.is_none() => Err("sign needs --key-seed-hex".into()),
                Mode::Sign => Ok(Args {
                    mode,
                    seed_hex,
                    input: Some(input),
                    out,
                    attestation_path,
                    keys,
                    alg,
                }),
                Mode::Verify if keys.is_empty() => {
                    Err("verify needs at least one --trusted-key".into())
                }
                Mode::Verify => Ok(Args {
                    mode,
                    seed_hex,
                    input: Some(input),
                    out,
                    attestation_path,
                    keys,
                    alg,
                }),
                Mode::Pubkey => unreachable!("handled in outer match above"),
            }
        }
    }
}

fn read(p: &std::path::Path) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn run(a: Args) -> Result<ExitCode, String> {
    if let Some(alg) = a.alg.as_deref()
        && let Err(e) = check_attest_algorithm(alg)
    {
        println!("REFUSED: 0xE401: {e}");
        return Ok(ExitCode::from(1));
    }
    if let Mode::Pubkey = a.mode {
        let seed_hex = a.seed_hex.as_deref().ok_or("pubkey needs --key-seed-hex")?;
        let key =
            SigningKey::from_seed_hex(seed_hex).map_err(|e| format!("--key-seed-hex: {e}"))?;
        println!("{}", key.verifying_key().to_hex());
        return Ok(ExitCode::SUCCESS);
    }
    let input = a.input.as_deref().ok_or("missing --in")?;
    let payload = read(input)?;
    match a.mode {
        Mode::Pubkey => unreachable!("handled above"),
        Mode::Sign => {
            let seed_hex = a.seed_hex.as_deref().ok_or("sign needs --key-seed-hex")?;
            let key =
                SigningKey::from_seed_hex(seed_hex).map_err(|e| format!("--key-seed-hex: {e}"))?;
            let att = sign_bytes(&key, &payload);
            let json = att.to_json();
            let text = format!("{json}\n");
            match &a.out {
                Some(p) => {
                    std::fs::write(p, text.as_bytes())
                        .map_err(|e| format!("{}: {e}", p.display()))?;
                    println!("{json}");
                }
                None => println!("{json}"),
            }
        }
        Mode::Verify => {
            let ap = a.attestation_path.ok_or("verify needs --attestation")?;
            let text = read(&ap)?;
            let text = String::from_utf8(text).map_err(|_| "attestation file is not UTF-8")?;
            let att = match Attestation::from_json(text.trim()) {
                Ok(att) => att,
                Err(AttestError::ProfileRefused0xE401(msg)) => {
                    println!("REFUSED: 0xE401: {msg}");
                    return Ok(ExitCode::from(1));
                }
                Err(e) => return Err(format!("attestation: {e}")),
            };
            let trusted =
                TrustedKeys::from_hex(&a.keys).map_err(|e| format!("--trusted-key: {e}"))?;
            if let Err(e) = verify_bytes(&payload, &att, &trusted) {
                if let AttestError::ProfileRefused0xE401(_) = e {
                    println!("REFUSED: 0xE401: {e}");
                } else {
                    println!("REFUSED: {e}");
                }
                return Ok(ExitCode::from(1));
            }
            println!("VERIFIED");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match parse_args() {
        // Help is routed through the error channel by the parser and printed
        // to stdout with exit 0 here.
        Err(m) if m == HELP => {
            println!("{m}");
            ExitCode::SUCCESS
        }
        Err(m) => usage(&m),
        Ok(a) => run(a).unwrap_or_else(|m| usage(&m)),
    }
}
