//! Typed refusals for the `*DDL` projection (v26.11.30). Codes are stable and
//! registered in `docs/refusals.md` ("Appended DDL projection refusals"); never renumber.

use crate::dialect::{Refusal, RefusalKind, RefusalMessage};

/// Why a DDL projection step refused. Refusals are typed; nothing is skipped silently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DdlRefusal {
    /// The ontology uses a construct the projection does not support.
    Unsupported { construct: String },
    /// The input graph or model is structurally malformed.
    Malformed { detail: String },
    /// A documented resource limit was exceeded.
    ResourceLimit { limit: &'static str },
    /// A downstream validator (SQL engine, parser, shape check) rejected the output.
    Validator { detail: String },
    /// Re-emission differs from the pinned/previous output.
    Drift { detail: String },
}

impl DdlRefusal {
    /// Stable register code (`docs/refusals.md`).
    pub fn code(&self) -> &'static str {
        match self {
            DdlRefusal::Unsupported { .. } => "DDL-REFUSAL-01",
            DdlRefusal::Malformed { .. } => "DDL-REFUSAL-02",
            DdlRefusal::ResourceLimit { .. } => "DDL-REFUSAL-03",
            DdlRefusal::Validator { .. } => "DDL-REFUSAL-04",
            DdlRefusal::Drift { .. } => "DDL-REFUSAL-05",
        }
    }

    /// Register name of the variant.
    pub fn name(&self) -> &'static str {
        match self {
            DdlRefusal::Unsupported { .. } => "DdlUnsupported",
            DdlRefusal::Malformed { .. } => "DdlMalformed",
            DdlRefusal::ResourceLimit { .. } => "DdlResourceLimit",
            DdlRefusal::Validator { .. } => "DdlValidator",
            DdlRefusal::Drift { .. } => "DdlDrift",
        }
    }
}

impl std::fmt::Display for DdlRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}: ", self.code(), self.name())?;
        match self {
            DdlRefusal::Unsupported { construct } => {
                write!(f, "unsupported construct `{construct}`")
            }
            DdlRefusal::Malformed { detail } => write!(f, "malformed input: {detail}"),
            DdlRefusal::ResourceLimit { limit } => write!(f, "resource limit `{limit}` exceeded"),
            DdlRefusal::Validator { detail } => write!(f, "validator rejected output: {detail}"),
            DdlRefusal::Drift { detail } => write!(f, "output drift: {detail}"),
        }
    }
}

impl std::error::Error for DdlRefusal {}

impl From<DdlRefusal> for Refusal {
    fn from(r: DdlRefusal) -> Self {
        let kind = match &r {
            DdlRefusal::Unsupported { .. } | DdlRefusal::Drift { .. } => RefusalKind::Unsupported,
            DdlRefusal::Malformed { .. } | DdlRefusal::Validator { .. } => {
                RefusalKind::EngineRejected
            }
            DdlRefusal::ResourceLimit { .. } => RefusalKind::ResourceLimit,
        };
        Refusal {
            kind,
            dialect: None,
            engine: None,
            message: RefusalMessage::Dynamic(r.to_string()),
        }
    }
}
