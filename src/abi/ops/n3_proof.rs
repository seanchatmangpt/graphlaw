//! ABI ops `n3_prove` and `n3_check`: Notation3 proof production and proof
//! checking over the vendored `crate::n3_engine`.
//!
//! * `n3_prove` reasons with proof reconstruction under the same ceilings as
//!   `n3` (`law::N3_MAX_*`) and returns the proof as N3 text in the `pe:`
//!   vocabulary (`proof_to_n3`).
//! * `n3_check` re-performs every step of a proof document against its source
//!   under the hardened `CheckPolicy::default()`. `CheckPolicy::legacy()` is
//!   deliberately NOT reachable over the ABI: a request naming `legacy` or
//!   `policy` is refused. An invalid proof is a typed refusal
//!   (`details.code == "N3-PROOF-INVALID"`), never `ok:true`.

use serde_json::{Value, json};

use super::super::{
    Fail, Res, bad, check_limit, fail_with_details, limit, opt_str_strict, str_field,
};
use crate::dialect::{Dialect, Refusal, RefusalKind};
use crate::law::{
    N3_MAX_BACKWARD_DEPTH, N3_MAX_BACKWARD_SOLUTIONS_PER_GOAL, N3_MAX_DERIVED_FACTS,
    N3_MAX_ITERATIONS, N3_MAX_MATCH_STEPS, N3_MAX_TERM_BYTES, N3_MAX_TOTAL_BYTES,
    N3_MAX_TOTAL_STEPS, ReasonerLimitCensus,
};
use crate::n3_engine as n3;

/// Maximum bytes of the N3 source program accepted by `n3_prove` / `n3_check`.
pub const MAX_N3_PROOF_SOURCE_BYTES: usize = 4 * 1024 * 1024;
/// Maximum bytes of a proof document accepted by `n3_check`.
pub const MAX_N3_PROOF_BYTES: usize = 8 * 1024 * 1024;
/// Maximum lines of a proof document accepted by `n3_check`.
pub const MAX_N3_PROOF_LINES: usize = 200_000;
/// Maximum bytes of proof text `n3_prove` may emit.
pub const MAX_N3_PROOF_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Maximum derivation records (proof steps) `n3_prove` may reconstruct.
pub const MAX_N3_PROOF_STEPS: usize = 100_000;
/// Maximum bytes of the `label` field.
pub const MAX_N3_PROOF_LABEL_BYTES: usize = 256;

const DEFAULT_LABEL: &str = "source.n3";
const CODE_INVALID: &str = "N3-PROOF-INVALID";

fn label_of(v: &Value) -> Res<&str> {
    let label = opt_str_strict(v, "label")?.unwrap_or(DEFAULT_LABEL);
    check_limit(
        "n3_proof_label_bytes",
        label.len(),
        MAX_N3_PROOF_LABEL_BYTES,
    )?;
    Ok(label)
}

fn engine_refusal(e: n3::EyeronError) -> Fail {
    Fail::from(Refusal::engine(Dialect::N3, e))
}

pub(in crate::abi) fn op_n3_prove(v: &Value) -> Res<Value> {
    let text = str_field(v, "text")?;
    let label = label_of(v)?;
    check_limit(
        "n3_proof_source_bytes",
        text.len(),
        MAX_N3_PROOF_SOURCE_BYTES,
    )?;
    let doc = n3::parse_n3_with_source(text, None, Some(label)).map_err(engine_refusal)?;
    let options = n3::ReasonerOptions {
        proof: true,
        include_explicit: true,
        max_iterations: N3_MAX_ITERATIONS,
        max_term_bytes: N3_MAX_TERM_BYTES,
        max_total_bytes: N3_MAX_TOTAL_BYTES,
        max_closure_facts: N3_MAX_DERIVED_FACTS,
        max_match_steps: N3_MAX_MATCH_STEPS,
        max_total_steps: N3_MAX_TOTAL_STEPS,
        max_backward_depth: N3_MAX_BACKWARD_DEPTH,
        max_backward_solutions_per_goal: N3_MAX_BACKWARD_SOLUTIONS_PER_GOAL,
        ..n3::ReasonerOptions::default()
    };
    let result = n3::reason_document(&doc, &options);
    if let Some(summary) = result.incomplete_summary() {
        if let Some(reached) = n3::ReasonerLimit::ALL
            .iter()
            .find(|l| result.limits_reached.contains(l))
        {
            let (name, observed, max) = (*reached).graphlaw_row(&result, &options);
            return Err(limit(name, observed, max));
        }
        return Err(engine_refusal(n3::EyeronError::new(summary)));
    }
    if let Some(fuse) = &result.fuse {
        let report = n3::fuse_report(&doc.prefixes, fuse);
        return Err(fail_with_details(
            Refusal {
                kind: RefusalKind::Fuse,
                dialect: Some(Dialect::N3),
                engine: Some(Dialect::N3.engine()),
                message: report.clone().into(),
            },
            json!({"code": "Fuse", "message": report}),
        ));
    }
    check_limit("n3_proof_steps", result.proofs.len(), MAX_N3_PROOF_STEPS)?;
    let proof = n3::proof_to_n3(&doc.prefixes, &result);
    check_limit(
        "n3_proof_output_bytes",
        proof.len(),
        MAX_N3_PROOF_OUTPUT_BYTES,
    )?;
    Ok(json!({
        "proof": proof,
        "label": label,
        "derived": result.derived.len(),
        "steps": result.proofs.len(),
    }))
}

pub(in crate::abi) fn op_n3_check(v: &Value) -> Res<Value> {
    // CheckPolicy::legacy() restores pre-hardening acceptance; it is never
    // selectable over the ABI, and asking for it is refused, not ignored.
    for key in ["legacy", "policy", "trusted_resolve", "trusted_digest"] {
        if v.get(key).is_some() {
            return Err(bad(format!(
                "field `{key}` is not accepted: n3_check always runs the hardened CheckPolicy"
            )));
        }
    }
    let source = str_field(v, "source")?;
    let proof = str_field(v, "proof")?;
    let label = label_of(v)?;
    check_limit(
        "n3_proof_source_bytes",
        source.len(),
        MAX_N3_PROOF_SOURCE_BYTES,
    )?;
    check_limit("n3_proof_bytes", proof.len(), MAX_N3_PROOF_BYTES)?;
    check_limit("n3_proof_lines", proof.lines().count(), MAX_N3_PROOF_LINES)?;
    let report = n3::proof_check_n3::check_proof(source, proof, label).map_err(engine_refusal)?;
    let obligations: Vec<Value> = report
        .obligations
        .iter()
        .map(|o| json!({"kind": o.kind, "conclusion": o.conclusion}))
        .collect();
    let failures: Vec<Value> = report
        .failures
        .iter()
        .map(|f| json!({"condition": f.condition, "conclusion": f.conclusion, "detail": f.detail}))
        .collect();
    let counts: serde_json::Map<String, Value> = report
        .counts
        .iter()
        .map(|(k, n)| ((*k).to_owned(), json!(n)))
        .collect();
    let body = json!({
        "valid": report.valid(),
        "steps": report.steps,
        "verified": report.verified,
        "obligations": obligations,
        "failures": failures,
        "counts": counts,
    });
    if !report.valid() {
        let message = match report.failures.first() {
            Some(first) => format!(
                "proof refused: {} validity condition failure(s); first: {} {}",
                report.failures.len(),
                first.condition,
                first.detail
            ),
            None => "proof refused: proof did not satisfy validity checks".to_owned(),
        };
        let mut details = body;
        details["code"] = json!(CODE_INVALID);
        return Err(fail_with_details(
            Refusal {
                kind: RefusalKind::EngineRejected,
                dialect: Some(Dialect::N3),
                engine: Some(Dialect::N3.engine()),
                message: message.into(),
            },
            details,
        ));
    }
    Ok(body)
}
