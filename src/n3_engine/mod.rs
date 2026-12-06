//! Notation3 engine: parsing, forward reasoning and proofs over RDF 1.2.
//!
//! Vendored from purrdf-n3 (rev 2223f89), which purrdf 4.x/5.x no longer
//! publishes. Owned by graphlaw from here on.
#![allow(missing_docs, clippy::all, clippy::pedantic)]

pub mod ast;
pub mod error;
pub mod lexer;
pub mod parser;
pub mod printing;
pub mod proof_check;
pub mod proof_check_n3;
pub mod proof_writer;
pub mod rdf_compat;
pub mod reasoner;
pub mod sudoku;
pub(crate) mod swar;

pub use ast::{Document, Graph, Literal, Name, Rule, SourceRef, Term, Triple};
pub use error::{EyeronError, Result};
pub use parser::{is_rdf_message_log, parse_n3, parse_n3_with_source, parse_rdf_message_log};
pub use printing::{
    document_debug, fuse_report, rdf_result_to_string, result_to_string, triples_to_n3,
    triples_to_trig,
};
pub use proof_writer::proof_to_n3;
pub use reasoner::{
    CompletionStatus, FiredFuse, PreparedReasoner, ReasonerError, ReasonerLimit, ReasonerOptions,
    ReasonerResult, ReasonerStatistics, reason as reason_document,
};

/// Parse an N3 string, run the forward reasoner, and return the N3 output for
/// newly-derived triples.
pub fn reason(input: &str) -> Result<String> {
    let doc = if is_rdf_message_log(input) {
        parse_rdf_message_log(input, None)?
    } else {
        parse_n3(input, None)?
    };
    // Only `.derived` is read below: skip the `.explicit`/`.explicit_sources`
    // clone of every fact in `doc` that this function has no use for.
    let options = ReasonerOptions {
        include_explicit: false,
        ..ReasonerOptions::default()
    };
    let result = reason_document(&doc, &options);
    if let Some(summary) = result.incomplete_summary() {
        return Err(EyeronError::new(summary));
    }
    Ok(result_to_string(&doc.prefixes, &result.derived))
}
