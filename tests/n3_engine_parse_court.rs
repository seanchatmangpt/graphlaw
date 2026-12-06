//! Parse-level courts for the vendored N3 engine (`graphlaw::n3_engine`).
//!
//! Ported from purrdf rev 2223f89 `crates/n3/tests/n3_parse.rs` (harness = false)
//! to plain libtest. Chicago discipline: the real parser runs on inline N3 text
//! and assertions land on the parsed `Document` (final state). Error courts
//! assert the concrete `EyeronError` message content and byte offset.

use graphlaw::n3_engine::{
    Document, Graph, Literal, Name, Term, Triple, parse_n3, parse_n3_with_source,
};

const BASE: &str = "http://example.org/base/";
const PFX: &str = "@prefix : <http://example.org/> .\n";

fn iri(t: &Term) -> Option<&str> {
    match t {
        Term::Iri(n) => Some(n.as_str()),
        _ => None,
    }
}

fn is_blank(t: &Term) -> bool {
    matches!(t, Term::Blank(_))
}

fn parse(src: &str, base: Option<&str>) -> Result<Document, String> {
    parse_n3(src, base).map_err(|e| e.to_string())
}

/// Require a typed refusal; returns (message, offset).
fn refuse(src: &str, base: Option<&str>) -> Result<(String, Option<usize>), String> {
    match parse_n3(src, base) {
        Err(e) => Ok((e.message, e.offset)),
        Ok(doc) => Err(format!("expected refusal, parsed Ok into {:?}", doc.facts)),
    }
}

fn expect(cond: bool, what: String) -> Result<(), String> {
    if cond { Ok(()) } else { Err(what) }
}

fn literal_of(t: &Term) -> Result<&Literal, String> {
    match t {
        Term::Literal(l) => Ok(l),
        o => Err(format!("expected literal, got {o:?}")),
    }
}

fn formula_of(t: &Term) -> Result<&Graph, String> {
    match t {
        Term::Formula(g) => Ok(g),
        o => Err(format!("expected formula, got {o:?}")),
    }
}

fn fact<'a>(
    doc: &'a Document,
    pred: impl Fn(&Triple) -> bool,
    what: &str,
) -> Result<&'a Triple, String> {
    doc.facts
        .iter()
        .find(|t| pred(t))
        .ok_or_else(|| format!("no fact matching {}: facts were {:?}", what, doc.facts))
}

fn ex(local: &str) -> String {
    format!("http://example.org/{local}")
}

fn blank_label(t: &Term) -> Result<String, String> {
    match t {
        Term::Blank(b) => Ok(b.as_str().to_string()),
        o => Err(format!("expected fresh path node, got {o:?}")),
    }
}

fn same_blank(t: &Term, label: &str) -> Result<(), String> {
    match t {
        Term::Blank(b) if b.as_str() == label => Ok(()),
        o => Err(format!("expected same path node {label}, got {o:?}")),
    }
}

// ---------------------------------------------------------------- prefixes

#[test]
fn turtle_style_prefixes_resolve() -> Result<(), String> {
    let doc = parse(
        "@prefix ex: <http://example.org/> .\nex:s ex:p ex:o .\n",
        Some(BASE),
    )?;
    expect(
        doc.prefixes.get("ex").map(String::as_str) == Some("http://example.org/"),
        "@prefix must be registered".into(),
    )?;
    expect(
        doc.facts.len() == 1,
        format!("one fact expected, got {:?}", doc.facts),
    )?;
    let t = &doc.facts[0];
    expect(
        iri(&t.s) == Some("http://example.org/s"),
        format!("s {:?}", t.s),
    )?;
    expect(
        iri(&t.p) == Some("http://example.org/p"),
        format!("p {:?}", t.p),
    )?;
    expect(
        iri(&t.o) == Some("http://example.org/o"),
        format!("o {:?}", t.o),
    )
}

#[test]
fn default_prefix_and_relative_iri_resolution() -> Result<(), String> {
    let doc = parse(
        "@prefix : <http://example.org/> .\n:s :p <relative> .\n",
        Some(BASE),
    )?;
    let t = fact(&doc, |_| true, "any")?;
    expect(
        iri(&t.s) == Some("http://example.org/s"),
        format!("s {:?}", t.s),
    )?;
    expect(
        iri(&t.o) == Some("http://example.org/base/relative"),
        format!("relative IRI must resolve against base, got {:?}", t.o),
    )
}

// ---------------------------------------------------------------- literals

#[test]
fn literals_with_lang_tag_and_datatype() -> Result<(), String> {
    let src = concat!(
        "@prefix : <http://example.org/> .\n",
        "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .\n",
        ":x :label \"hello\"@en ;\n",
        "   :age \"42\"^^xsd:integer ;\n",
        "   :note \"plain\" .\n",
    );
    let doc = parse(src, Some(BASE))?;
    let label = fact(
        &doc,
        |t| iri(&t.p) == Some("http://example.org/label"),
        "lang literal",
    )?;
    let l = literal_of(&label.o)?;
    expect(l.value.as_str() == "hello", format!("{l:?}"))?;
    expect(
        l.language.as_ref().map(|n| n.as_str()) == Some("en"),
        format!("{l:?}"),
    )?;
    expect(l.datatype.is_none(), format!("{l:?}"))?;

    let age = fact(
        &doc,
        |t| iri(&t.p) == Some("http://example.org/age"),
        "typed literal",
    )?;
    let l = literal_of(&age.o)?;
    expect(l.value.as_str() == "42", format!("{l:?}"))?;
    expect(
        l.datatype.as_ref().map(|n| n.as_str()) == Some("http://www.w3.org/2001/XMLSchema#integer"),
        format!("{l:?}"),
    )?;

    let note = fact(
        &doc,
        |t| iri(&t.p) == Some("http://example.org/note"),
        "plain literal",
    )?;
    let l = literal_of(&note.o)?;
    expect(
        l.value.as_str() == "plain" && l.language.is_none() && l.datatype.is_none(),
        format!("{l:?}"),
    )
}

// ------------------------------------------------------- nested triple terms

fn check_states_triple(doc: &Document) -> Result<(), String> {
    let t = fact(
        doc,
        |t| iri(&t.p) == Some("http://example.org/states"),
        "triple-term fact",
    )?;
    let g = formula_of(&t.o)?;
    expect(
        g.triples.len() == 1,
        format!("one nested triple expected, got {:?}", g.triples),
    )?;
    let inner = &g.triples[0];
    expect(
        iri(&inner.s) == Some("http://example.org/s"),
        format!("{inner:?}"),
    )?;
    expect(
        iri(&inner.p) == Some("http://example.org/p"),
        format!("{inner:?}"),
    )?;
    expect(
        iri(&inner.o) == Some("http://example.org/o"),
        format!("{inner:?}"),
    )
}

#[test]
fn nested_triple_term_becomes_formula_term() -> Result<(), String> {
    let doc = parse(&format!("{PFX}:c :states << :s :p :o >> .\n"), Some(BASE))?;
    check_states_triple(&doc)
}

#[test]
fn parenthesized_triple_term_is_accepted() -> Result<(), String> {
    let doc = parse(
        &format!("{PFX}:c :states << ( :s :p :o ) >> .\n"),
        Some(BASE),
    )?;
    check_states_triple(&doc)
}

// ---------------------------------------------------------------- formulas

#[test]
fn formula_context_as_term_and_rule() -> Result<(), String> {
    let src =
        format!("{PFX}:doc :mentions {{ :s :p :o . }} .\n{{ ?s :p ?o . }} => {{ ?o :p ?s . }} .\n");
    let doc = parse(&src, Some(BASE))?;
    let m = fact(
        &doc,
        |t| iri(&t.p) == Some("http://example.org/mentions"),
        "formula object",
    )?;
    let g = formula_of(&m.o)?;
    expect(g.triples.len() == 1, format!("{g:?}"))?;
    expect(
        doc.rules.len() == 1,
        format!("one rule expected, got {:?}", doc.rules),
    )?;
    let rule = &doc.rules[0];
    expect(rule.is_forward, "=> is a forward rule".into())?;
    expect(
        rule.premise.triples.len() == 1 && rule.conclusion.triples.len() == 1,
        format!("{rule:?}"),
    )?;
    expect(
        rule.premise.free_variables().iter().next().is_some(),
        "rule variables must remain free in the premise".into(),
    )
}

// --------------------------------------------------------------- quantifiers

#[test]
fn for_all_registers_root_universals() -> Result<(), String> {
    let doc = parse(
        &format!("{PFX}@forAll :x, :y .\n:x :knows :y .\n"),
        Some(BASE),
    )?;
    expect(
        doc.universals.len() == 2,
        format!("universals {:?}", doc.universals),
    )?;
    expect(
        !doc.facts.is_empty(),
        "quantified statement must still parse as a fact".into(),
    )
}

#[test]
fn for_some_registers_root_existentials() -> Result<(), String> {
    let doc = parse(&format!("{PFX}@forSome :w .\n:a :met :w .\n"), Some(BASE))?;
    expect(
        doc.existentials.len() == 1,
        format!("existentials {:?}", doc.existentials),
    )
}

// ---------------------------------------------------------------- errors

#[test]
fn error_unclosed_triple_term_names_the_construct_with_offset() -> Result<(), String> {
    let (msg, off) = refuse(&format!("{PFX}:c :states << :s :p :o .\n"), Some(BASE))?;
    let lower = msg.to_lowercase();
    expect(
        lower.contains("<<") || lower.contains("triple"),
        format!("message: {msg}"),
    )?;
    expect(off.is_some(), format!("offset {off:?}"))
}

#[test]
fn error_unknown_prefix_is_refused_with_position() -> Result<(), String> {
    let (msg, off) = refuse("nosuch:s nosuch:p nosuch:o .", Some(BASE))?;
    expect(msg.contains("nosuch"), format!("message: {msg}"))?;
    expect(
        off == Some(0),
        format!("offense starts at byte 0, got {off:?}"),
    )
}

#[test]
fn error_invalid_language_tag_is_refused() -> Result<(), String> {
    let src = format!("{PFX}:x :label \"hi\"@e--n .\n");
    let (msg, off) = refuse(&src, Some(BASE))?;
    expect(msg.contains("language tag"), format!("message: {msg}"))?;
    expect(
        off == src.find("@e--n"),
        format!("must point at the langtag, got {off:?}"),
    )
}

#[test]
fn language_tag_case_folds_on_n3_profile() -> Result<(), String> {
    let doc = parse(
        &format!("{PFX}:x :p \"v\"@EN ; :q \"v\"@en .\n"),
        Some(BASE),
    )?;
    let mut tags: Vec<Name> = doc
        .facts
        .iter()
        .filter_map(|t| match &t.o {
            Term::Literal(l) => l.language.clone(),
            _ => None,
        })
        .collect();
    expect(
        tags.len() == 2,
        format!("two tagged literals expected, got {tags:?}"),
    )?;
    tags.sort();
    tags.dedup();
    expect(tags == vec![Name::from("en")], format!("tags {tags:?}"))
}

#[test]
fn error_dangling_statement_is_refused() -> Result<(), String> {
    let src = format!("{PFX}:s :p\n");
    let (_msg, off) = refuse(&src, Some(BASE))?;
    expect(
        off.is_some_and(|o| o >= src.len() - 2),
        format!(
            "refusal should point at/near EOF ({}), got {:?}",
            src.len(),
            off
        ),
    )
}

#[test]
fn source_label_lands_in_rendered_diagnostic() -> Result<(), String> {
    let src = "<< :s :p";
    let err = match parse_n3_with_source(src, None, Some("broken.n3")) {
        Err(e) => e,
        Ok(d) => return Err(format!("truncated document parsed Ok: {:?}", d.facts)),
    };
    let rendered = err.with_source_location(src, "broken.n3");
    expect(
        rendered.starts_with("broken.n3:"),
        format!("rendered: {rendered}"),
    )?;
    expect(rendered.contains('^'), format!("no caret line: {rendered}"))
}

// ------------------------------------------- verb-path chain triples

#[test]
fn verb_path_chain_triples_are_kept_forward() -> Result<(), String> {
    let doc = parse(&format!("{PFX}:s :a!:b :o .\n"), Some(BASE))?;
    let chain = fact(
        &doc,
        |t| iri(&t.s) == Some("http://example.org/a") && iri(&t.p) == Some("http://example.org/b"),
        "chain `:a :b _:pathN`",
    )?;
    let label = blank_label(&chain.o)?;
    let asserted = fact(
        &doc,
        |t| iri(&t.s) == Some("http://example.org/s") && iri(&t.o) == Some("http://example.org/o"),
        "`:s _:pathN :o`",
    )?;
    same_blank(&asserted.p, &label)
}

#[test]
fn verb_path_chain_triples_are_kept_reverse() -> Result<(), String> {
    let doc = parse(&format!("{PFX}:s :a^:b :o .\n"), Some(BASE))?;
    let chain = fact(
        &doc,
        |t| {
            is_blank(&t.s)
                && iri(&t.p) == Some("http://example.org/b")
                && iri(&t.o) == Some("http://example.org/a")
        },
        "reverse chain `_:pathN :b :a`",
    )?;
    let label = blank_label(&chain.s)?;
    let asserted = fact(
        &doc,
        |t| iri(&t.s) == Some("http://example.org/s") && iri(&t.o) == Some("http://example.org/o"),
        "`:s _:pathN :o`",
    )?;
    same_blank(&asserted.p, &label)
}

#[test]
fn verb_path_chains_survive_verb_lists() -> Result<(), String> {
    let doc = parse(&format!("{PFX}:s :a!:b :o ; :c!:d :e .\n"), Some(BASE))?;
    for (a, b) in [("a", "b"), ("c", "d")] {
        let (sa, sb) = (ex(a), ex(b));
        let chain = fact(
            &doc,
            |t| iri(&t.s) == Some(sa.as_str()) && iri(&t.p) == Some(sb.as_str()),
            "chain triple",
        )?;
        blank_label(&chain.o)?;
    }
    Ok(())
}

#[test]
fn is_of_path_keeps_chain_and_orientation() -> Result<(), String> {
    let doc = parse(&format!("{PFX}:s is :a!:b of :o .\n"), Some(BASE))?;
    let chain = fact(
        &doc,
        |t| iri(&t.s) == Some("http://example.org/a") && iri(&t.p) == Some("http://example.org/b"),
        "chain `:a :b _:pathN`",
    )?;
    let label = blank_label(&chain.o)?;
    let asserted = fact(
        &doc,
        |t| iri(&t.s) == Some("http://example.org/o") && iri(&t.o) == Some("http://example.org/s"),
        "`:o _:pathN :s`",
    )?;
    same_blank(&asserted.p, &label)
}

#[test]
fn triple_term_predicate_path_chain_is_kept() -> Result<(), String> {
    let doc = parse(
        &format!("{PFX}:c :states << :s :a!:b :o >> .\n"),
        Some(BASE),
    )?;
    let chain = fact(
        &doc,
        |t| iri(&t.s) == Some("http://example.org/a") && iri(&t.p) == Some("http://example.org/b"),
        "chain `:a :b _:pathN`",
    )?;
    let label = blank_label(&chain.o)?;
    let nested = fact(
        &doc,
        |t| iri(&t.p) == Some("http://example.org/states"),
        "triple-term fact",
    )?;
    let g = formula_of(&nested.o)?;
    expect(g.triples.len() == 1, format!("{:?}", g.triples))?;
    same_blank(&g.triples[0].p, &label)
}

// ------------------------------------------------- bare-word fabrication

#[test]
fn error_bare_word_is_refused_not_fabricated() -> Result<(), String> {
    let (msg, off) = refuse("nope nope nope .", Some(BASE))?;
    expect(msg.contains("nope"), format!("message: {msg}"))?;
    expect(off == Some(0), format!("offset {off:?}"))
}

#[test]
fn error_bare_word_datatype_is_refused() -> Result<(), String> {
    let src = format!("{PFX}:x :p \"1\"^^foo .\n");
    let (msg, off) = refuse(&src, Some(BASE))?;
    expect(msg.contains("foo"), format!("message: {msg}"))?;
    expect(off == src.find("foo"), format!("offset {off:?}"))
}

// ------------------------------------------ eager @prefix split (lexer)

#[test]
fn error_at_prefix_suffix_word_is_refused() -> Result<(), String> {
    let (msg, off) = refuse("@prefixfr: <http://x/> .\n", None)?;
    expect(msg.contains("prefixfr"), format!("message: {msg}"))?;
    expect(off == Some(0), format!("offset {off:?}"))
}

#[test]
fn langtag_prefix_word_keeps_its_language() -> Result<(), String> {
    let doc = parse(&format!("{PFX}:x :p \"lit\"@prefixfr .\n"), Some(BASE))?;
    let t = fact(
        &doc,
        |t| iri(&t.p) == Some("http://example.org/p"),
        "langtag fact",
    )?;
    let l = literal_of(&t.o)?;
    expect(
        l.language.as_ref().map(|n| n.as_str()) == Some("prefixfr"),
        format!("{:?}", l.language),
    )
}

// ------------------------------------------- exponentless number literal

#[test]
fn error_number_without_exponent_digit_is_refused() -> Result<(), String> {
    for tail in ["1e", "1e+", "1e-"] {
        let src = format!("{PFX}:x :p {tail} .\n");
        let (msg, off) = refuse(&src, Some(BASE))?;
        expect(msg.contains("exponent"), format!("`{tail}` message: {msg}"))?;
        expect(off == src.find(tail), format!("`{tail}` offset {off:?}"))?;
    }
    let doc = parse(&format!("{PFX}:x :p 1e5 .\n"), Some(BASE))?;
    expect(doc.facts.len() == 1, format!("{:?}", doc.facts))?;
    let lit = literal_of(&doc.facts[0].o)?;
    expect(lit.value.as_str() == "1e5", format!("{:?}", lit.value))?;
    expect(
        lit.datatype.as_ref().map(|n| n.as_str())
            == Some("http://www.w3.org/2001/XMLSchema#double"),
        format!("{:?}", lit.datatype),
    )
}

// ------------------------------------------ spaced N3 path operators

#[test]
fn spaced_path_operators_parse_like_unspaced() -> Result<(), String> {
    let spaced = parse(&format!("{PFX}\n:s :p1 ! :p2 :o .\n"), None)?;
    let unspaced = parse(&format!("{PFX}\n:s :p1!:p2 :o .\n"), None)?;
    expect(
        spaced.facts == unspaced.facts,
        format!("spaced {:?}\nunspaced {:?}", spaced.facts, unspaced.facts),
    )?;
    expect(spaced.facts.len() == 2, format!("{:?}", spaced.facts))
}

#[test]
fn spaced_reverse_path_operator_orients_the_chain_backwards() -> Result<(), String> {
    let doc = parse(&format!("{PFX}:s :p :o ^ :q .\n"), Some(BASE))?;
    let chain = fact(
        &doc,
        |t| {
            is_blank(&t.s)
                && iri(&t.p) == Some("http://example.org/q")
                && iri(&t.o) == Some("http://example.org/o")
        },
        "reverse chain `_:pathN :q :o`",
    )?;
    let label = blank_label(&chain.s)?;
    let asserted = fact(
        &doc,
        |t| iri(&t.s) == Some("http://example.org/s") && iri(&t.p) == Some("http://example.org/p"),
        "`:s :p _:pathN`",
    )?;
    same_blank(&asserted.o, &label)
}

#[test]
fn spaced_path_composite_item_splits_correctly() -> Result<(), String> {
    let spaced = parse(&format!("{PFX}\n:s :p1 ! :p2^:p3 :o .\n"), None)?;
    let unspaced = parse(&format!("{PFX}\n:s :p1!:p2^:p3 :o .\n"), None)?;
    expect(
        spaced.facts == unspaced.facts,
        format!("spaced {:?}\nunspaced {:?}", spaced.facts, unspaced.facts),
    )?;
    expect(spaced.facts.len() == 3, format!("{:?}", spaced.facts))
}

#[test]
fn error_leading_path_operator_still_refused() -> Result<(), String> {
    let (msg, _off) = refuse(&format!("{PFX}! :p :q :r .\n"), Some(BASE))?;
    expect(msg.contains("path component"), format!("message: {msg}"))
}
