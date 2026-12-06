//! DfCM divergence-register court (docs/dfcm-surface-law.md section 4).
//!
//! The register `ontologies/dfcm-divergences.ttl` must (a) parse with graphlaw's real
//! Turtle parser, (b) carry every required field per row, (c) use only the closed class
//! set with unique ids, (d) cover EX-01..EX-07 of the exclusions doc, and (e) never
//! collide with a real ABI op name (an excluded surface must not be exposed).
//! A planted-violation control proves the validator refuses bad registers.

use graphlaw::dialect::{Dialect, parse_rdf};
use graphlaw::registry::op_names;
use std::collections::BTreeSet;

const REGISTER: &str = include_str!("../ontologies/dfcm-divergences.ttl");
const CLASSES: &[&str] = &[
    "plumbing",
    "ambient-authority",
    "digest-breaking",
    "unverified-target",
];
const REQUIRED: &[&str] = &["id", "surface", "class", "reason", "closeCondition"];

#[derive(Debug, Default)]
struct Row {
    fields: Vec<(String, String)>,
}

impl Row {
    fn get(&self, k: &str) -> Vec<&str> {
        self.fields
            .iter()
            .filter(|(f, _)| f == k)
            .map(|(_, v)| v.as_str())
            .collect()
    }
}

/// Reads the one-property-per-line layout; a row starts at `dfcm:EX-.. a dfcm:Divergence`.
fn rows(src: &str) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for line in src.lines() {
        let t = line.trim();
        if t.starts_with("dfcm:") && t.contains(" a dfcm:Divergence") {
            out.push(Row::default());
        } else if let (Some(rest), Some(row)) = (t.strip_prefix("dfcm:"), out.last_mut())
            && let Some((key, val)) = rest.split_once(' ')
        {
            let v = val.trim().trim_end_matches(['.', ';']).trim();
            if let Some(s) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                row.fields.push((key.to_string(), s.to_string()));
            }
        }
    }
    out
}

/// Returns every violation found; empty means the register is lawful.
fn violations(src: &str, ops: &[&str]) -> Vec<String> {
    let mut v = Vec::new();
    if let Err(r) = parse_rdf(src.as_bytes(), Dialect::Turtle, None) {
        v.push(format!("register does not parse: {r:?}"));
        return v;
    }
    let rs = rows(src);
    let mut ids = BTreeSet::new();
    for (i, r) in rs.iter().enumerate() {
        for f in REQUIRED {
            let vals = r.get(f);
            if vals.len() != 1 || vals[0].trim().is_empty() {
                v.push(format!("row {i}: field {f} missing, empty or repeated"));
            }
        }
        if let Some(c) = r.get("class").first()
            && !CLASSES.contains(c)
        {
            v.push(format!("row {i}: class {c:?} outside closed set"));
        }
        if let Some(id) = r.get("id").first()
            && !ids.insert(id.to_string())
        {
            v.push(format!("duplicate id {id}"));
        }
        for b in r.get("blockedOp") {
            if ops.contains(&b) {
                v.push(format!(
                    "row {i}: excluded surface {b:?} is exposed as an ABI op"
                ));
            }
        }
    }
    v
}

#[test]
fn register_is_lawful_against_real_registry() {
    let ops = op_names();
    let v = violations(REGISTER, &ops);
    assert!(v.is_empty(), "violations: {v:#?}");
}

#[test]
fn register_covers_every_exclusion_in_the_doc() {
    let ids: BTreeSet<String> = rows(REGISTER)
        .iter()
        .filter_map(|r| r.get("id").first().map(|s| s.to_string()))
        .collect();
    let want: BTreeSet<String> = (1..=7).map(|n| format!("EX-{n:02}")).collect();
    assert_eq!(ids, want);
}

#[test]
fn every_abi_op_is_wired_with_a_unique_nonempty_name() {
    let ops = op_names();
    let set: BTreeSet<&str> = ops.iter().copied().collect();
    assert!(!ops.is_empty());
    assert_eq!(set.len(), ops.len(), "duplicate op names");
    assert!(ops.iter().all(|o| !o.trim().is_empty()));
}

#[test]
fn planted_violations_are_refused() {
    let ops = op_names();
    // Missing field.
    let missing = REGISTER.replacen("    dfcm:reason ", "    dfcm:why ", 1);
    assert!(
        violations(&missing, &ops)
            .iter()
            .any(|m| m.contains("reason"))
    );
    // Class outside the closed set.
    let bad_class = REGISTER.replacen("\"plumbing\"", "\"vibes\"", 1);
    assert!(
        violations(&bad_class, &ops)
            .iter()
            .any(|m| m.contains("closed set"))
    );
    // Duplicate id.
    let dup = REGISTER.replacen("\"EX-02\"", "\"EX-01\"", 1);
    assert!(
        violations(&dup, &ops)
            .iter()
            .any(|m| m.contains("duplicate id"))
    );
    // Excluded surface exposed as a real op.
    let real = ops[0];
    let exposed = REGISTER.replacen("\"hash\"", &format!("\"{real}\""), 1);
    assert!(
        violations(&exposed, &ops)
            .iter()
            .any(|m| m.contains("exposed as an ABI op"))
    );
    // Unparseable Turtle.
    let broken = format!("{REGISTER}\ndfcm:EX-99 a dfcm:Divergence ; dfcm:id");
    assert!(
        violations(&broken, &ops)
            .iter()
            .any(|m| m.contains("does not parse"))
    );
}
