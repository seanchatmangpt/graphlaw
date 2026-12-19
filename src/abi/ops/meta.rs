use serde_json::{Value, json};

use super::super::{ABI_VERSION, Res, bad, opt_str_strict, state_field, str_field};
use crate::dialect::{Refusal, RefusalKind, sniff};

/// `frozen-duckdb` is a normal dependency of every target — including the wasm
/// unit — so every backend authority is reported on all targets.
/// An optional request `authority` (exact match against the authority name)
/// narrows the reported `authorities` list; absent reports all of them.
fn report_authority(authority: &str, wanted: Option<&str>) -> bool {
    wanted.is_none_or(|w| w == authority)
}

/// Resource cap: `canonical` refuses a dataset above this quad count.
pub(in crate::abi) const MAX_CANONICAL_QUADS: usize = 200_000;
/// Resource cap: `canonical` refuses canonical N-Quads above this many bytes.
pub(in crate::abi) const MAX_CANONICAL_BYTES: usize = 64 * 1024 * 1024;

/// Request-aware form: dispatch arm should call `capabilities_with(v)`.
pub(in crate::abi) fn capabilities_with(v: &Value) -> Res<Value> {
    let wanted = opt_str_strict(v, "authority")?;
    // P28-SIL overflow policy: the evidentiary counters are runtime facts, not
    // hashed surface inputs — cfg-gated additive keys (absent with the feature
    // off, so target-invariance / digest inputs are unchanged).
    #[cfg(all(feature = "evidentiary-ring", not(target_arch = "wasm32")))]
    let evidentiary_counters = {
        let ring = crate::evidence_ring::EvidenceRing::global();
        let dropped = ring.map(|r| r.dropped_total()).unwrap_or(0);
        // Gap markers are counted read-only from the ledger's `gaps/` dir; a
        // full QueryLedger::open here would re-verify the chain under the
        // drainer's exclusive handle (racy), so we only read_dir the markers.
        // Return `None` (JSON `null`) — never a partial count or `Some(0)` —
        // when opening or iterating `gaps/` fails with an I/O error other than
        // `NotFound`, so callers can distinguish "zero gaps" from "unreadable".
        let gaps: Option<u64> = match ring.and_then(|r| r.ledger_dir()) {
            None => Some(0),
            Some(d) => match std::fs::read_dir(d.join("gaps")) {
                Ok(mut entries) => {
                    match entries.try_fold(0u64, |n, entry| {
                        let name = entry?.file_name().to_string_lossy().into_owned();
                        if name.starts_with("gap-") && name.ends_with(".json") {
                            Ok::<_, std::io::Error>(n + 1)
                        } else {
                            Ok(n)
                        }
                    }) {
                        Ok(n) => Some(n),
                        // Mid-iteration I/O error: do not report a partial count
                        // as `Some(n)` or silently drop it via `.ok()`. Surface as
                        // `None` (JSON `null`) to preserve the `Option<u64>` contract.
                        Err(_) => None,
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(0),
                Err(_) => None,
            },
        };
        json!({
            "evidentiary_ring_dropped": dropped,
            "evidentiary_ledger_gaps": gaps,
        })
    };
    #[cfg(not(all(feature = "evidentiary-ring", not(target_arch = "wasm32"))))]
    let evidentiary_counters = json!({});
    let mut caps = json!({
        "abi": ABI_VERSION,
        "abi_version": ABI_VERSION,
        "crate": env!("CARGO_PKG_VERSION"),
        "authorities": crate::BACKEND_AUTHORITIES.iter().filter(|a| report_authority(a.authority, wanted)).map(|a| json!({
            "capability": a.capability, "authority": a.authority, "revision": a.revision,
        })).collect::<Vec<_>>(),
        "rdf_dialects": crate::registry::rdf_dialect_names(),
        "other_dialects": crate::registry::other_dialect_names(),
        "ops": crate::registry::op_names(),
        "registry_schema": crate::registry::REGISTRY_SCHEMA,
        "registry_blake3": crate::registry::registry_blake3(),
        "surface_blake3": crate::registry::surface_blake3(),
    });
    let obj = caps.as_object_mut().expect("capabilities object");
    for (k, v) in evidentiary_counters.as_object().expect("json object") {
        obj.insert(k.clone(), v.clone());
    }
    Ok(caps)
}

pub(in crate::abi) fn op_sniff(v: &Value) -> Res<Value> {
    let d = sniff(str_field(v, "text")?.as_bytes(), opt_str_strict(v, "hint")?)?;
    Ok(json!({"dialect": format!("{d:?}"), "engine": format!("{:?}", d.engine())}))
}

pub(in crate::abi) fn op_canonical(v: &Value) -> Res<Value> {
    use purrdf::CanonError;
    use purrdf::CanonicalizationControl;
    use purrdf::rdfc12::{
        CANON_PROFILE_ID, CANON_PROFILE_VERSION, CanonHash, RDFC_V2_CORPUS_POLICY,
        try_canonicalize_with,
    };

    // Default stays SHA-256 under the corpus policy: receipt bytes unchanged.
    let (hash, hash_name) = match opt_str_strict(v, "hash")? {
        None => (CanonHash::Sha256, "sha256"),
        Some(h) if h.eq_ignore_ascii_case("sha256") => (CanonHash::Sha256, "sha256"),
        Some(h) if h.eq_ignore_ascii_case("sha384") => (CanonHash::Sha384, "sha384"),
        Some(h) => {
            return Err(bad(format!(
                "unknown canonical hash `{h}` (expected sha256|sha384)"
            )));
        }
    };
    // Nested-refinement labelling is refused by design: receipts hash RDFC-1.0
    // `c14nN` labelling only.
    let labelling = opt_str_strict(v, "labelling")?;
    let labeling = opt_str_strict(v, "labeling")?;
    if let Some(l) = labelling.or(labeling) {
        let norm = l.to_ascii_lowercase();
        if norm != "rdfc10" && norm != "rdfc-1.0" && norm != "c14n" {
            return Err(bad(format!(
                "canonical labelling `{l}` refused by design: only RDFC-1.0 c14nN labelling is exposed (nested-refinement labelling is not admitted)"
            )));
        }
    }

    let s = state_field(v, "data")?;
    super::super::check_limit("canonical_quads", s.quad_count(), MAX_CANONICAL_QUADS)?;
    let mut control = CanonicalizationControl::new(RDFC_V2_CORPUS_POLICY, None);
    let c = try_canonicalize_with(s.dataset(), hash, &mut control).map_err(|e| match e {
        CanonError::BudgetExceeded(_) => super::super::fail_with_details(
            Refusal {
                kind: RefusalKind::ResourceLimit,
                dialect: None,
                engine: None,
                message: "resource limit `canonical_search_budget` exceeded"
                    .to_string()
                    .into(),
            },
            json!({"code": "ResourceLimit", "limit": "canonical_search_budget"}),
        ),
        other => bad(format!("{other:?}")),
    })?;
    let nquads = c.nquads().to_string();
    super::super::check_limit("canonical_bytes", nquads.len(), MAX_CANONICAL_BYTES)?;
    Ok(json!({
        "id": s.id(), "nquads": nquads, "quads": s.quad_count(),
        "hash": hash_name,
        "profile": {"id": CANON_PROFILE_ID, "version": CANON_PROFILE_VERSION},
        "labelling": "rdfc10",
    }))
}
