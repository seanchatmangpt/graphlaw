//! Step 0 counterparty admission court (FINRA / SEC Form D shapes). Real ABI op `shacl`,
//! real fixtures under tests/fixtures/step0; no mocks.

use serde_json::{Value, json};

const SHAPES: &str = include_str!("fixtures/step0/step0_counterparty_admission.shacl.ttl");
const VALID: &str = include_str!("fixtures/step0/witness_valid_rung3.ttl");
const MUTANT: &str = include_str!("fixtures/step0/witness_mutant_rung1.ttl");

fn run(data: &str) -> Value {
    graphlaw::abi::call_json(&json!({
        "op": "shacl",
        "data": {"text": data, "dialect": "turtle"},
        "shapes": SHAPES,
    }))
}

fn codes(r: &Value) -> Vec<String> {
    let mut v: Vec<String> = r["results"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    let m = x["message"].as_str().unwrap_or("");
                    let c = m.split(':').next().unwrap_or("").to_string();
                    format!("{}|{}", c, x["severity"].as_str().unwrap_or(""))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.dedup();
    v
}

fn mutate(from: &str, to: &str) -> String {
    assert!(VALID.contains(from), "mutation anchor absent: {from}");
    VALID.replacen(from, to, 1)
}

const E500: &str = "E500-EMPTY-GRAPH|Violation";
const E503: &str = "E503-RUNG-REJECT|Violation";

fn assert_killed(name: &str, data: &str, want: &[&str]) {
    let r = run(data);
    assert_eq!(r["ok"], json!(true), "{name}: {r}");
    assert_eq!(r["conforms"], json!(false), "{name} must be rejected: {r}");
    assert_eq!(codes(&r), want, "{name}: {r}");
}

#[test]
fn valid_rung3_sponsor_conforms_with_zero_results() {
    let r = run(VALID);
    assert_eq!(r["ok"], json!(true), "{r}");
    assert_eq!(r["conforms"], json!(true), "{r}");
    assert_eq!(r["results"], json!([]), "{r}");
}

#[test]
fn empty_graph_fails_closed_with_exactly_e500() {
    let r = run("");
    assert_eq!(r["ok"], json!(true), "{r}");
    assert_eq!(r["conforms"], json!(false), "{r}");
    assert_eq!(codes(&r), [E500], "{r}");
    assert_eq!(r["results"].as_array().map(Vec::len), Some(1), "{r}");
}

#[test]
fn rung1_unregistered_finder_is_killed() {
    assert_killed("rung1", MUTANT, &[E500, E503]);
}

#[test]
fn spoofed_spv_track_records_are_killed() {
    for (name, from, to) in [
        (
            "zero_sold",
            "fibo-fnd-acc-cur:hasAmount 4250000.00",
            "fibo-fnd-acc-cur:hasAmount 0.00",
        ),
        (
            "under_floor",
            "fibo-fnd-acc-cur:hasAmount 4250000.00",
            "fibo-fnd-acc-cur:hasAmount 500000.00",
        ),
        ("bad_cik", "\"0001984512\"", "\"1984512\""),
        ("bad_accession", "\"0001984512-26-000001\"", "\"nope\""),
        (
            "late_filing",
            "\"2026-04-10\"^^xsd:date",
            "\"2026-06-10\"^^xsd:date",
        ),
    ] {
        assert_killed(name, &mutate(from, to), &[E500, E503]);
    }
}

#[test]
fn borrowed_form_d_without_sponsor_in_item3_is_killed() {
    let d = mutate(
        "cmns-col:isIncludedIn ex:EdgarRepoInstance ;\n    prov:wasAssociatedWith ex:Sponsor_Principal_Valid .",
        "cmns-col:isIncludedIn ex:EdgarRepoInstance ;\n    prov:wasAssociatedWith ex:Someone_Else .\nex:Someone_Else a prov:Agent .",
    );
    assert_killed("borrowed", &d, &[E500, E503]);
}

#[test]
fn item12_unregistered_finder_taint_is_killed() {
    let d = format!(
        "{VALID}\nex:FormD_ClinicRollup_I prov:qualifiedUsage [ prov:entity ex:Finder_NoCrd ] .\nex:Finder_NoCrd a prov:Agent .\n"
    );
    assert_killed("item12_taint", &d, &[E500, E503]);
}

#[test]
fn missing_blake3_receipt_is_killed_by_envelope() {
    let d = mutate(
        "dcterms:identifier \"blake3:8f4e2c1a9b0d7e6f5a4c3b2d1e0f9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d3e2f\"",
        "dcterms:identifier \"md5:abc\"",
    );
    assert_killed("no_receipt", &d, &[E500]);
}

#[test]
fn shelf_floor_boundary_is_exactly_one_million() {
    let at = mutate(
        "fibo-fnd-acc-cur:hasAmount 4250000.00",
        "fibo-fnd-acc-cur:hasAmount 1000000.00",
    );
    let r = run(&at);
    assert_eq!(
        r["conforms"],
        json!(true),
        "exactly $1,000,000 must admit: {r}"
    );
    let below = mutate(
        "fibo-fnd-acc-cur:hasAmount 4250000.00",
        "fibo-fnd-acc-cur:hasAmount 999999.99",
    );
    assert_killed("below_floor", &below, &[E500, E503]);
}
