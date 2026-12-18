//! `sparql_update`: SPARQL 1.1 Update over the in-memory dataset state.
//!
//! The wasm unit has no network and no filesystem, so by design:
//! * `LOAD` (silent or not) is refused up front (`SparqlUpdateLoadRefused`), and the
//!   engine is additionally handed a resolver that denies every fetch plus a zero
//!   remote-request governor, so no fetch can be dispatched even if the pre-check
//!   were bypassed.
//! * `SERVICE` federation is refused up front (`SparqlUpdateServiceRefused`), also for
//!   `SERVICE SILENT`, which the engine would otherwise absorb as an empty bag.
//!
//! The request is atomic: the engine publishes only on full success, and the op
//! returns the resulting dataset as N-Quads. Resource caps are count- and byte-based.

use std::sync::Arc;

use purrdf::sparql::{
    GovernedUpdateOutcome, GraphResolveRequest, GraphResolver, GraphUpdateOperation, LoadError,
    QueryGovernors, QueryOptions, SparqlParser,
};
use purrdf::{RdfDataset, SparqlRequest};
use serde_json::{Value, json};

use super::super::{
    Res, check_limit, fail_with_details, nquads_of, opt_str_strict, state_field, str_field,
};
use crate::dialect::{Dialect, Refusal, RefusalKind};

/// Most bytes of update text accepted.
pub const MAX_SPARQL_UPDATE_BYTES: usize = 1024 * 1024;
/// Most operations (separated by `;`) in one update request.
pub const MAX_SPARQL_UPDATE_OPERATIONS: usize = 1_000;
/// Most quad patterns across all `INSERT DATA` / `DELETE DATA` blocks.
pub const MAX_SPARQL_UPDATE_DATA_QUADS: usize = 100_000;
/// Most quads allowed in the input dataset.
pub const MAX_SPARQL_UPDATE_INPUT_QUADS: usize = 500_000;
/// Most quads allowed in the dataset after the update.
pub const MAX_SPARQL_UPDATE_RESULT_QUADS: usize = 500_000;
/// Governor fuel ceiling (abstract evaluation steps) for one request.
pub const MAX_SPARQL_UPDATE_FUEL: u64 = 50_000_000;
/// Most bytes of N-Quads materialized in the response.
pub const MAX_SPARQL_UPDATE_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

/// A `LOAD` source that denies every fetch: no network, no filesystem.
struct DenyAllLoads;

impl GraphResolver for DenyAllLoads {
    fn resolve(&self, request: GraphResolveRequest<'_>) -> Result<Arc<RdfDataset>, LoadError> {
        Err(LoadError::HostDenied(format!(
            "graphlaw has no network or filesystem; LOAD <{}> refused",
            request.iri
        )))
    }
}

fn refused(code: &str, message: String) -> super::super::Fail {
    fail_with_details(
        Refusal {
            kind: RefusalKind::Unsupported,
            dialect: Some(Dialect::Sparql),
            engine: Some(Dialect::Sparql.engine()),
            message: message.into(),
        },
        json!({"code": code}),
    )
}

/// True when the update text contains the `SERVICE` keyword outside IRIs, strings,
/// comments, prefixed names and variables.
fn mentions_service(text: &str) -> bool {
    let b: Vec<char> = text.chars().collect();
    let n = b.len();
    let mut i = 0;
    while i < n {
        let c = b[i];
        match c {
            '#' => {
                while i < n && b[i] != '\n' && b[i] != '\r' {
                    i += 1;
                }
            }
            '"' | '\'' => {
                let triple = i + 2 < n && b[i + 1] == c && b[i + 2] == c;
                i += if triple { 3 } else { 1 };
                while i < n {
                    if b[i] == '\\' {
                        i += 2;
                        continue;
                    }
                    if b[i] == c {
                        if !triple {
                            i += 1;
                            break;
                        }
                        if i + 2 < n && b[i + 1] == c && b[i + 2] == c {
                            i += 3;
                            break;
                        }
                    }
                    i += 1;
                }
            }
            '<' => {
                // IRIREF: no whitespace, quotes or `<` before the closing `>`.
                let mut j = i + 1;
                while j < n
                    && !matches!(b[j], '>' | '<' | '"' | '\'' | '{' | '}' | '|')
                    && !b[j].is_whitespace()
                {
                    j += 1;
                }
                if j < n && b[j] == '>' {
                    i = j + 1;
                } else {
                    i += 1;
                }
            }
            c if c.is_alphanumeric() || c == '_' => {
                let start = i;
                while i < n && (b[i].is_alphanumeric() || b[i] == '_' || b[i] == '-') {
                    i += 1;
                }
                let word: String = b[start..i].iter().collect();
                let prev = if start == 0 { ' ' } else { b[start - 1] };
                let next = if i < n { b[i] } else { ' ' };
                if word.eq_ignore_ascii_case("service")
                    && !matches!(prev, '?' | '$' | ':')
                    && next != ':'
                {
                    return true;
                }
            }
            _ => i += 1,
        }
    }
    false
}

pub(in crate::abi) fn op_sparql_update(v: &Value) -> Res<Value> {
    let update = str_field(v, "update")?;
    check_limit("sparql_update_bytes", update.len(), MAX_SPARQL_UPDATE_BYTES)?;
    let data = state_field(v, "data")?;
    check_limit(
        "sparql_update_input_quads",
        data.quad_count(),
        MAX_SPARQL_UPDATE_INPUT_QUADS,
    )?;
    let base = opt_str_strict(v, "base")?;

    let mut parser = SparqlParser::new();
    if let Some(b) = base {
        parser = parser.with_base_iri(b);
    }
    let parsed = parser
        .parse_update(update)
        .map_err(|e| Refusal::engine(Dialect::Sparql, e))?;

    check_limit(
        "sparql_update_operations",
        parsed.operations.len(),
        MAX_SPARQL_UPDATE_OPERATIONS,
    )?;
    let mut data_quads = 0usize;
    for op in &parsed.operations {
        match op {
            GraphUpdateOperation::Load { source, .. } => {
                return Err(refused(
                    "SparqlUpdateLoadRefused",
                    format!(
                        "LOAD <{}> refused by design: graphlaw performs no network or filesystem fetch",
                        source.as_str()
                    ),
                ));
            }
            GraphUpdateOperation::InsertData { data }
            | GraphUpdateOperation::DeleteData { data } => {
                data_quads = data_quads.saturating_add(data.len());
            }
            _ => {}
        }
    }
    check_limit(
        "sparql_update_data_quads",
        data_quads,
        MAX_SPARQL_UPDATE_DATA_QUADS,
    )?;
    if mentions_service(update) {
        return Err(refused(
            "SparqlUpdateServiceRefused",
            "SERVICE federation refused by design: graphlaw performs no remote requests".to_owned(),
        ));
    }

    let before = data.quad_count();
    let mut ds = Arc::clone(data.dataset());
    let governors = QueryGovernors::METERED
        .with_fuel(MAX_SPARQL_UPDATE_FUEL)
        .with_max_remote_requests(0);
    let resolver = DenyAllLoads;
    let options = QueryOptions::new().with_load(Some(&resolver));
    let outcome = crate::sparql::NativeSparqlEngine::new()
        .update_governed(
            &mut ds,
            SparqlRequest {
                query: update,
                base_iri: base,
                substitutions: &[],
            },
            &options,
            &governors,
        )
        .map_err(|e| Refusal::engine(Dialect::Sparql, e))?;
    match outcome {
        GovernedUpdateOutcome::Applied { .. } => {}
        GovernedUpdateOutcome::BudgetExhausted { tripped, .. } => {
            return Err(fail_with_details(
                Refusal {
                    kind: RefusalKind::ResourceLimit,
                    dialect: None,
                    engine: None,
                    message: format!("sparql_update governor stopped the request: {tripped:?}")
                        .into(),
                },
                json!({
                    "code": "ResourceLimit",
                    "limit": "sparql_update_governor",
                    "max": MAX_SPARQL_UPDATE_FUEL,
                    "tripped": format!("{tripped:?}"),
                }),
            ));
        }
    }

    let after = ds.quad_count();
    check_limit(
        "sparql_update_result_quads",
        after,
        MAX_SPARQL_UPDATE_RESULT_QUADS,
    )?;
    let nquads = nquads_of(&ds)?;
    check_limit(
        "sparql_update_output_bytes",
        nquads.len(),
        MAX_SPARQL_UPDATE_OUTPUT_BYTES,
    )?;
    Ok(json!({
        "operations": parsed.operations.len(),
        "quads_before": before,
        "quads": after,
        "nquads": nquads,
    }))
}
