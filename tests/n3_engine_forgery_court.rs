//! Forgery court (originally ported from purrdf P01 `crates/n3/tests/n3_forgery.rs`; graphlaw now
//! consumes crates.io purrdf 5.1.0 and owns the N3 engine) against the vendored engine `graphlaw::n3_engine`. Three forge classes, each REFUSED by the hardened
//! checker, each with a `CheckPolicy::legacy()` flip twin proving the refusal is non-vacuous.
//! Real parser, real reasoner, real checker; no doubles.

use graphlaw::n3_engine::ast::Document;
use graphlaw::n3_engine::proof_check::{CheckPolicy, Failure, Report};
use graphlaw::n3_engine::proof_check_n3::{
    check_proof, check_proof_document_with_policy, check_proof_with_policy,
};

fn digest_of(text: &str) -> Result<String, String> {
    let document =
        graphlaw::n3_engine::parser::parse_n3_with_source(text, None, Some("digest-site.n3"))
            .map_err(|e| format!("digest fixture parses: {e}"))?;
    document
        .fact_sources
        .values()
        .find_map(|source| source.digest.clone())
        .ok_or_else(|| "a labeled parse mints digest-carrying source refs".to_string())
}

fn hardened_report(source: &str, proof: &str, label: &str) -> Result<Report, String> {
    check_proof(source, proof, label).map_err(|e| format!("forge document parses: {e}"))
}

fn legacy_report(source: &str, proof: &str, label: &str) -> Result<Report, String> {
    check_proof_with_policy(source, proof, label, CheckPolicy::legacy())
        .map_err(|e| format!("forge document parses: {e}"))
}

fn failure_under<'r>(report: &'r Report, condition: &str) -> Option<&'r Failure> {
    report.failures.iter().find(|f| f.condition == condition)
}

fn expect(condition: bool, what: String) -> Result<(), String> {
    if condition { Ok(()) } else { Err(what) }
}

// ---- F1: impure laundering ----

const F1_SOURCE: &str = "\
@prefix : <http://example.org/p01/> .
@prefix log: <http://www.w3.org/2000/10/swap/log#> .
:doc :meta \"x\" .
{ :doc log:content \"stolen\" } => { :a :p :b } .
";

const F1_FORGE: &str = "\
@prefix : <http://example.org/p01/> .
@prefix log: <http://www.w3.org/2000/10/swap/log#> .
@prefix pe: <https://eyereasoner.github.io/pe#> .

:a :p :b .

{ :doc log:content \"stolen\" } pe:builtin log:content .

{ :a :p :b }
    pe:rule 1 ;
    pe:uses { :doc log:content \"stolen\" } .
";

#[test]
fn f1_impure_laundering_splice_is_killed_with_the_obligation_left_visible() -> Result<(), String> {
    let report = hardened_report(F1_SOURCE, F1_FORGE, "f1.n3")?;
    expect(
        !report.valid(),
        format!("laundered premise must not resolve; {report:?}"),
    )?;
    let c4 = failure_under(&report, "C4")
        .ok_or_else(|| format!("the laundered premise must fail C4; {report:?}"))?;
    expect(
        c4.detail
            .contains("neither an instance of a step's conclusion nor given by the source"),
        format!("unexpected C4 detail: {}", c4.detail),
    )?;
    expect(
        report
            .obligations
            .iter()
            .any(|o| o.kind == "impure built-in"),
        format!("impure read must remain a visible obligation; {report:?}"),
    )
}

#[test]
fn f1_flip_legacy_restores_the_pre_hardening_acceptance() -> Result<(), String> {
    let report = legacy_report(F1_SOURCE, F1_FORGE, "f1.n3")?;
    expect(
        report.valid(),
        format!("legacy() must accept the F1 forge; {report:?}"),
    )
}

// ---- F2: cross-document digest splice ----

const F2_SOURCE: &str = "\
@prefix : <http://example.org/p01/> .
:s :p :o .
";

const F2_OTHER: &str = "\
@prefix : <http://example.org/other/> .
:t :q :u .
";

fn f2_forge() -> Result<String, String> {
    let other = digest_of(F2_OTHER)?;
    Ok(format!(
        "\
@prefix : <http://example.org/p01/> .
@prefix pe: <https://eyereasoner.github.io/pe#> .

:s :p :o .

{{ :s :p :o }} pe:fact \"other.n3\" ; pe:sourceDigest \"{other}\" .
"
    ))
}

#[test]
fn f2_cross_document_digest_splice_is_killed_by_c1() -> Result<(), String> {
    let report = hardened_report(F2_SOURCE, &f2_forge()?, "f2.n3")?;
    expect(
        !report.valid(),
        format!("spliced digest must not pass; {report:?}"),
    )?;
    let c1 = failure_under(&report, "C1")
        .ok_or_else(|| format!("the splice must fail C1; {report:?}"))?;
    expect(
        c1.detail.contains("cross-document splice"),
        format!("unexpected C1 detail: {}", c1.detail),
    )?;

    let source_digest = digest_of(F2_SOURCE)?;
    let honest = format!(
        "\
@prefix : <http://example.org/p01/> .
@prefix pe: <https://eyereasoner.github.io/pe#> .

:s :p :o .

{{ :s :p :o }} pe:fact \"f2.n3\" ; pe:sourceDigest \"{source_digest}\" .
"
    );
    let report = hardened_report(F2_SOURCE, &honest, "f2.n3")?;
    expect(
        report.valid(),
        format!("honest twin must verify; {report:?}"),
    )?;
    expect(
        report.verified == 1,
        format!("fact step must be verified; {report:?}"),
    )
}

#[test]
fn f2_flip_legacy_skips_the_digest_rows() -> Result<(), String> {
    let report = legacy_report(F2_SOURCE, &f2_forge()?, "f2.n3")?;
    expect(
        report.valid(),
        format!("legacy() must accept the F2 forge; {report:?}"),
    )
}

#[test]
fn f2_expect_without_a_source_digest_is_c1_and_legacy_accepts() -> Result<(), String> {
    let unlabeled: Document = graphlaw::n3_engine::parser::parse_n3(F2_SOURCE, None)
        .map_err(|e| format!("fixture parses: {e}"))?;
    let source_digest = digest_of(F2_SOURCE)?;
    let forge = format!(
        "\
@prefix : <http://example.org/p01/> .
@prefix pe: <https://eyereasoner.github.io/pe#> .

:s :p :o .

{{ :s :p :o }} pe:fact \"f2.n3\" ; pe:sourceDigest \"{source_digest}\" .
"
    );
    let report = check_proof_document_with_policy(&unlabeled, &forge, CheckPolicy::default())
        .map_err(|e| format!("forge parses: {e}"))?;
    let c1 = failure_under(&report, "C1")
        .ok_or_else(|| format!("recorded digest with no source digest must fail C1; {report:?}"))?;
    expect(
        c1.detail
            .contains("no digest-carrying source document gives this fact"),
        format!("unexpected C1 detail: {}", c1.detail),
    )?;
    let report = check_proof_document_with_policy(&unlabeled, &forge, CheckPolicy::legacy())
        .map_err(|e| format!("forge parses: {e}"))?;
    expect(
        report.valid(),
        format!("legacy() must skip digest rows; {report:?}"),
    )
}

#[test]
fn f2_unrecorded_digest_stays_a_visible_obligation() -> Result<(), String> {
    let proof = "\
@prefix : <http://example.org/p01/> .
@prefix pe: <https://eyereasoner.github.io/pe#> .

:s :p :o .

{ :s :p :o } pe:fact \"f2.n3\" .
";
    let report = hardened_report(F2_SOURCE, proof, "f2.n3")?;
    expect(
        report.valid(),
        format!("unrecorded digest is an obligation; {report:?}"),
    )?;
    expect(
        report.verified == 0,
        format!("must not count as verified; {report:?}"),
    )?;
    expect(
        report
            .obligations
            .iter()
            .any(|o| o.kind == "unverified source digest"),
        format!("obligation must stay visible; {report:?}"),
    )
}

#[test]
fn f2_label_mismatch_is_c1() -> Result<(), String> {
    let source_digest = digest_of(F2_SOURCE)?;
    let forge = format!(
        "\
@prefix : <http://example.org/p01/> .
@prefix pe: <https://eyereasoner.github.io/pe#> .

:s :p :o .

{{ :s :p :o }} pe:fact \"other.n3\" ; pe:sourceDigest \"{source_digest}\" .
"
    );
    let report = hardened_report(F2_SOURCE, &forge, "f2.n3")?;
    let c1 = failure_under(&report, "C1")
        .ok_or_else(|| format!("mislabeled fact step must fail C1; {report:?}"))?;
    expect(
        c1.detail.contains("names source"),
        format!("unexpected C1 detail: {}", c1.detail),
    )
}

// ---- F3: variadic head ----

const F3_SOURCE: &str = "\
@prefix : <http://example.org/p01/> .
:s :p :o .
{ ?a :p ?b } => { ?a :t ?x } .
";

const F3_FORGE: &str = "\
@prefix : <http://example.org/p01/> .
@prefix pe: <https://eyereasoner.github.io/pe#> .

:s :t :evil .

{ :s :t :evil } pe:rule 1 ; pe:uses { :s :p :o } .
";

#[test]
fn f3_variadic_head_is_killed_by_c1() -> Result<(), String> {
    let report = hardened_report(F3_SOURCE, F3_FORGE, "f3.n3")?;
    expect(
        !report.valid(),
        format!("unpinned head variable must not pass; {report:?}"),
    )?;
    let c1 = failure_under(&report, "C1")
        .ok_or_else(|| format!("variadic head must fail C1; {report:?}"))?;
    expect(
        c1.detail
            .contains("would conclude every instance of its head"),
        format!("unexpected C1 detail: {}", c1.detail),
    )
}

#[test]
fn f3_flip_legacy_restores_the_pre_hardening_acceptance() -> Result<(), String> {
    let report = legacy_report(F3_SOURCE, F3_FORGE, "f3.n3")?;
    expect(
        report.valid(),
        format!("legacy() must accept the F3 forge; {report:?}"),
    )
}

#[test]
fn f3_honest_head_only_universal_pins_itself_and_survives() -> Result<(), String> {
    let honest = "\
@prefix : <http://example.org/p01/> .
@prefix pe: <https://eyereasoner.github.io/pe#> .

:s :t :c .

{ :s :t :c } pe:rule 1 ; pe:uses { :s :p :o } ;
    pe:binding [ pe:var \"x\" ; pe:value :c ] .
";
    let report = hardened_report(F3_SOURCE, honest, "f3.n3")?;
    expect(
        report.valid(),
        format!("pinned head-only universal must survive; {report:?}"),
    )?;
    expect(
        report.verified >= 1,
        format!("must count as verified; {report:?}"),
    )
}

// ---- controls ----

#[test]
fn honest_generated_proof_checks_under_the_hardened_default() -> Result<(), String> {
    let source = "\
@prefix : <http://example.org/p01/> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
:Socrates a :Human .
:Human rdfs:subClassOf :Mortal .
{ ?s a ?a . ?a rdfs:subClassOf ?b } => { ?s a ?b } .
";
    let document =
        graphlaw::n3_engine::parser::parse_n3_with_source(source, None, Some("socrates.n3"))
            .map_err(|e| format!("source parses: {e}"))?;
    let result = graphlaw::n3_engine::reasoner::reason(
        &document,
        &graphlaw::n3_engine::reasoner::ReasonerOptions {
            proof: true,
            ..Default::default()
        },
    );
    let proof = graphlaw::n3_engine::proof_writer::proof_to_n3(&document.prefixes, &result);
    expect(
        proof.contains("pe:sourceDigest"),
        format!("writer must anchor fact steps with pe:sourceDigest; proof:\n{proof}"),
    )?;
    let report = check_proof(source, &proof, "socrates.n3")
        .map_err(|e| format!("checker reads its own emission: {e}"))?;
    expect(
        report.valid(),
        format!("honest proof must check; {report:?}"),
    )?;
    expect(
        report.verified == 3,
        format!("two facts + one rule verified; {report:?}"),
    )?;
    expect(
        report.obligations.is_empty(),
        format!("no obligations expected; {report:?}"),
    )
}
