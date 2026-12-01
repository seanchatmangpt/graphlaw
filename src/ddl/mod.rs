//! Ontology-to-`*DDL` projection (v26.11.30). Contract owned by the coordinator:
//! lanes own the submodules named below and never edit this file or `model.rs`.
//! See `docs/jira/v26.11.30/ARD-PRD.md`.
#![allow(missing_docs)]

pub mod model;
pub mod extract;
pub mod pddl;
pub mod hddl;
pub mod rddl;
pub mod powl;
pub mod storage_sql;
pub mod storage_duckdb;
pub mod arrow_schema;
pub mod cross_identity;
pub mod direct_mapping;
pub mod budget;
pub mod closure;
pub mod receipt;
pub mod refusal;

pub use model::*;
