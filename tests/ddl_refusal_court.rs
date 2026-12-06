//! DDL refusal court: every `DdlRefusal` code is registered in `docs/refusals.md`.

use graphlaw::ddl::refusal::DdlRefusal;
use graphlaw::dialect::{Refusal, RefusalKind};

fn all() -> Vec<DdlRefusal> {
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

/// Parse register rows: first-cell code -> (name cell, full row).
fn register_row<'a>(md: &'a str, code: &str) -> Option<(String, &'a str)> {
    let prefix = format!("| `{code}` |");
    md.lines().find(|l| l.starts_with(&prefix)).and_then(|l| {
        let cells: Vec<&str> = l.split('|').map(str::trim).collect();
        // A row without a name cell is not a register row: None, never "".
        let name = cells.get(2).copied()?.trim_matches('`').to_string();
        Some((name, l))
    })
}

#[test]
fn every_code_is_registered_with_matching_name() {
    let md = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/refusals.md"))
        .expect("read docs/refusals.md");
    for r in all() {
        let (name, row) = register_row(&md, r.code())
            .unwrap_or_else(|| panic!("code {} missing from docs/refusals.md", r.code()));
        assert_eq!(name, r.name(), "name cell for {}", r.code());
        assert!(
            row.contains("DdlRefusal::"),
            "carrier cell for {}",
            r.code()
        );
    }
}

#[test]
fn codes_are_distinct_and_display_carries_code() {
    let mut codes: Vec<&str> = all().iter().map(|r| r.code()).collect();
    let rendered: Vec<String> = all().iter().map(|r| r.to_string()).collect();
    for (r, text) in all().iter().zip(&rendered) {
        assert!(text.starts_with(&format!("[{}]", r.code())));
    }
    codes.sort();
    codes.dedup();
    assert_eq!(codes.len(), 5);
}

#[test]
fn anti_vacuity_unregistered_code_is_not_found() {
    let md = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/refusals.md"))
        .expect("read docs/refusals.md");
    // Mutation: drop the DDL-REFUSAL-03 row; the lookup must now fail.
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
fn from_maps_into_dialect_refusal_kinds() {
    let kinds: Vec<RefusalKind> = all().into_iter().map(|r| Refusal::from(r).kind).collect();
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
