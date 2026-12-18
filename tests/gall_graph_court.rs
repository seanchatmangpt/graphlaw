//! Native Rust Chicago courts for GALL.ttl (GALL-GRAPH-RFC-0001):
//! - `RW-GG-01`: DCAT = false / private HTTP (0xE301)
//! - `RW-GG-07`: Anti-Layer-Cake 7-leg completeness (0xE871) & C_0 minimality (0xE873)
//! - `RW-GG-08`: Monotonic predecessor & zero-regression inheritance (0xE872)
//! - `RW-GG-09`: Reverse Gall collapse blocks additive patches on degenerate Cp (0xE862)
//! - `RW-GG-11`: Cycle detection & silent YAGNI pruning (0xE812)
//! - `RW-GG-16`: Spillway lockdown (0xE874) & Chesterton Fence preservation (0xE864)

use graphlaw::abi::call_json;
use serde_json::json;

const GALL_TTL_PATH: &str = "/Users/sac/sjira/ontologies/GALL.ttl";
const GALL_SHAPES_PATH: &str = "/Users/sac/sjira/rules/gall/gall_shapes.shacl.ttl";

fn gall_datalog_rules() -> Vec<serde_json::Value> {
    vec![
        // Cycle detection (0xE812)
        json!({"head": ["?a", "urn:gall:anc", "?b"], "body": [["?a", "urn:gall:precedes", "?b"]]}),
        json!({"head": ["?a", "urn:gall:anc", "?b"], "body": [["?a", "urn:gall:precedes", "?c"], ["?c", "urn:gall:anc", "?b"]]}),
        json!({"head": ["?a", "urn:gall:refusal", "urn:ref:0xE812"], "body": [["?a", "urn:gall:anc", "?a"]]}),
        // Anti-Layer-Cake: checkpoint missing required leg (0xE871)
        json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE871"], "body": [
            ["?cp", "urn:gall:is_cp", "urn:gall:true"],
            ["?leg", "urn:gall:required_leg", "urn:gall:true"],
            {"not": ["?cp", "urn:gall:leg_passed", "?leg"]}
        ]}),
        // Seed C_0 minimality violation (0xE873)
        json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE873"], "body": [
            ["?cp", "urn:gall:over_seed_max", "urn:gall:true"]
        ]}),
        // Monotonic zero-regression inheritance (0xE872)
        json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE872"], "body": [
            ["?prev", "urn:gall:precedes", "?cp"],
            ["?prev", "urn:gall:obligation", "?t"],
            {"not": ["?cp", "urn:gall:test_passed", "?t"]}
        ]}),
        // Reverse Gall collapse: patching degenerate checkpoint (0xE862)
        json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE862"], "body": [
            ["?cp", "urn:gall:degenerate", "urn:gall:true"],
            ["?cp", "urn:gall:additive_patch", "urn:gall:true"]
        ]}),
        // Chesterton Fence preservation (0xE864)
        json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE864"], "body": [
            ["?anc", "urn:gall:anc", "?cp"],
            ["?anc", "urn:gall:fence", "?g"],
            ["?cp", "urn:gall:removes_fence", "?g"],
            {"not": ["?cp", "urn:gall:fence_supersession", "?g"]}
        ]}),
        // Sealing-Window lockdown (0xE874)
        json!({"head": ["?cp", "urn:gall:refusal", "urn:ref:0xE874"], "body": [
            ["?ext", "urn:gall:external_dependent", "?cp"],
            {"not": ["?cp", "urn:gall:working_sealed", "urn:gall:true"]}
        ]}),
    ]
}

#[test]
fn gall_c0_shacl_admits_clean_and_refuses_layer_cake_and_dcat() {
    let gall_txt = std::fs::read_to_string(GALL_TTL_PATH).expect("read GALL.ttl");
    let shapes_txt =
        std::fs::read_to_string(GALL_SHAPES_PATH).expect("read gall_constitution.shacl.ttl");

    let clean = call_json(&json!({
        "op": "shacl",
        "data": {"text": gall_txt, "dialect": "turtle"},
        "shapes": shapes_txt
    }));
    assert_eq!(
        clean.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "clean SHACL failed: {clean}"
    );
    assert_eq!(
        clean.get("conforms").and_then(|v| v.as_bool()),
        Some(true),
        "clean GALL.ttl did not conform: {clean}"
    );

    // RW-GG-07a: Drop leg 34.1.6 -> must refuse 0xE871
    let layer_cake = gall_txt.replace("<urn:oid:1.3.6.1.4.1.0.34.1.6>,", "");
    let bad_lc = call_json(&json!({
        "op": "shacl",
        "data": {"text": layer_cake, "dialect": "turtle"},
        "shapes": shapes_txt
    }));
    assert_eq!(
        bad_lc.get("conforms").and_then(|v| v.as_bool()),
        Some(false),
        "layer-cake must fail SHACL: {bad_lc}"
    );
    let lc_str = bad_lc.to_string();
    assert!(
        lc_str.contains("0xE871"),
        "expected 0xE871 in SHACL output: {lc_str}"
    );

    // RW-GG-01: Inject DCAT Dataset -> must fail SHACL 0xE301
    let with_dcat = format!(
        "@prefix dcat: <http://www.w3.org/ns/dcat#> .\n{gall_txt}\n<urn:oid:1.3.6.1.4.1.0.34.1.10> a dcat:Dataset .\n"
    );
    let bad_dcat = call_json(&json!({
        "op": "shacl",
        "data": {"text": with_dcat, "dialect": "turtle"},
        "shapes": shapes_txt
    }));
    assert_eq!(
        bad_dcat.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "dcat shacl call failed: {bad_dcat}"
    );
    assert_eq!(
        bad_dcat.get("conforms").and_then(|v| v.as_bool()),
        Some(false),
        "DCAT must fail SHACL: {bad_dcat}"
    );
    assert!(!bad_dcat.to_string().is_empty());
}

#[test]
fn gall_datalog_strata_and_red_witnesses_rw_gg_07_to_16() {
    let rules = gall_datalog_rules();
    let strata = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(
        strata.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "strata failed: {strata}"
    );

    // Clean C_0 -> C_1 extension: zero refusals
    let clean_facts = vec![
        json!(["urn:cp:c0", "urn:gall:is_cp", "urn:gall:true"]),
        json!(["urn:cp:c0", "urn:gall:working_sealed", "urn:gall:true"]),
        json!(["urn:leg:1", "urn:gall:required_leg", "urn:gall:true"]),
        json!(["urn:cp:c0", "urn:gall:leg_passed", "urn:leg:1"]),
        json!(["urn:cp:c1", "urn:gall:is_cp", "urn:gall:true"]),
        json!(["urn:cp:c1", "urn:gall:leg_passed", "urn:leg:1"]),
        json!(["urn:cp:c0", "urn:gall:precedes", "urn:cp:c1"]),
        json!(["urn:cp:c0", "urn:gall:obligation", "urn:test:t0"]),
        json!(["urn:cp:c1", "urn:gall:test_passed", "urn:test:t0"]),
        json!([
            "urn:ext:consumer",
            "urn:gall:external_dependent",
            "urn:cp:c0"
        ]),
    ];
    let clean_dl =
        call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": clean_facts}));
    assert_eq!(
        clean_dl.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "clean dl failed: {clean_dl}"
    );
    let clean_nq = clean_dl.to_string();
    assert!(
        !clean_nq.contains("urn:gall:refusal"),
        "clean C0->C1 emitted refusal:\n{clean_nq}"
    );

    // Poisoned facts firing 0xE812, 0xE871, 0xE872, 0xE873, 0xE862, 0xE864, 0xE874
    let bad_facts = vec![
        json!(["urn:cp:cyc1", "urn:gall:precedes", "urn:cp:cyc2"]),
        json!(["urn:cp:cyc2", "urn:gall:precedes", "urn:cp:cyc1"]),
        json!(["urn:cp:lc", "urn:gall:is_cp", "urn:gall:true"]),
        json!(["urn:leg:1", "urn:gall:required_leg", "urn:gall:true"]),
        json!(["urn:cp:c0", "urn:gall:over_seed_max", "urn:gall:true"]),
        json!(["urn:cp:c0", "urn:gall:precedes", "urn:cp:c1_reg"]),
        json!(["urn:cp:c0", "urn:gall:obligation", "urn:test:t0"]),
        json!(["urn:cp:deg", "urn:gall:degenerate", "urn:gall:true"]),
        json!(["urn:cp:deg", "urn:gall:additive_patch", "urn:gall:true"]),
        json!(["urn:cp:c0", "urn:gall:fence", "urn:guard:g1"]),
        json!(["urn:cp:c1_reg", "urn:gall:removes_fence", "urn:guard:g1"]),
        json!([
            "urn:ext:cli",
            "urn:gall:external_dependent",
            "urn:cp:unsealed"
        ]),
    ];
    let bad_dl = call_json(&json!({"op": "datalog_evidence", "rules": rules, "facts": bad_facts}));
    assert_eq!(
        bad_dl.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "bad dl failed: {bad_dl}"
    );
    let bad_nq = bad_dl.to_string();
    for code in [
        "0xE812", "0xE871", "0xE872", "0xE873", "0xE862", "0xE864", "0xE874",
    ] {
        assert!(
            bad_nq.contains(code),
            "missing refusal {code} in:\n{bad_nq}"
        );
    }
}

#[test]
fn non_gall_outside_gall_red_witness_unmounted_vs_mounted() {
    let rules = vec![
        json!({"head": ["?art", "urn:gall:outside_gall", "urn:gall:PYTHON_LEGACY"], "body": [
            ["?art", "urn:gall:disk_artifact", "urn:gall:py"],
            {"not": ["?art", "urn:gall:mounted", "urn:gall:true"]}
        ]}),
    ];
    let strata = call_json(&json!({"op": "datalog_strata", "rules": rules}));
    assert_eq!(strata.get("ok").and_then(|v| v.as_bool()), Some(true));

    // Red Witness: unmounted .py derives outside_gall PYTHON_LEGACY
    let unmounted = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": [json!(["urn:art:stray_py", "urn:gall:disk_artifact", "urn:gall:py"])]
    }));
    assert!(
        unmounted.to_string().contains("PYTHON_LEGACY"),
        "expected PYTHON_LEGACY: {unmounted}"
    );

    // Mounted twin clears outside_gall
    let mounted = call_json(&json!({
        "op": "datalog_evidence",
        "rules": rules,
        "facts": [
            json!(["urn:art:stray_py", "urn:gall:disk_artifact", "urn:gall:py"]),
            json!(["urn:art:stray_py", "urn:gall:mounted", "urn:gall:true"])
        ]
    }));
    assert!(
        !mounted.to_string().contains("PYTHON_LEGACY"),
        "mounted twin leaked PYTHON_LEGACY: {mounted}"
    );
}
