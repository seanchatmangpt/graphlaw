//! Ontology-to-`*DDL` projection (v26.11.30). Contract owned by the coordinator:
//! lanes own the submodules named below and never edit this file or `model.rs`.
//! See `docs/jira/v26.11.30/ARD-PRD.md`.
#![allow(missing_docs)]

pub mod arrow_schema;
pub mod budget;
pub mod closure;
pub mod cross_identity;
#[cfg(feature = "duckdb")] // W1.1: engine-backed catalog readback
pub mod direct_mapping;
pub mod extract;
pub mod hddl;
pub mod model;
pub mod pddl;
pub mod powl;
pub mod rddl;
pub mod receipt;
pub mod refusal;
#[cfg(feature = "duckdb")] // W1.1: engine-backed storage
pub mod storage_duckdb;
pub mod storage_sql;

pub use model::*;
