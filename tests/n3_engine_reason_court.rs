//! Chicago-school courts for the vendored N3 forward reasoner
//! (`graphlaw::n3_engine`). Ported from purrdf-n3 rev 2223f89
//! `tests/n3_reason.rs` (harness=false upstream) into plain libtest tests.
//!
//! Real reasoner over real parsed N3 documents, asserting on final derived
//! triple sets. No mocks.

use std::collections::BTreeSet;

use graphlaw::n3_engine::{
    Document, Graph, Name, PreparedReasoner, ReasonerError, ReasonerLimit, ReasonerOptions,
    ReasonerResult, Rule, Term, Triple, parse_n3, reason, reason_document,
};

const HEAD: &str = "\
@prefix : <http://example.org/> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix log: <http://www.w3.org/2000/10/swap/log#> .
@prefix math: <http://www.w3.org/2000/10/swap/math#> .
@prefix string: <http://www.w3.org/2000/10/swap/string#> .
@prefix list: <http://www.w3.org/2000/10/swap/list#> .
";

/// Reason over a program; assert the run completed with no semantic errors.
fn reason_ok(program: &str) -> ReasonerResult {
    let doc = parse_n3(program, None).expect("program should parse");
    let result = reason_document(&doc, &ReasonerOptions::default());
    assert!(
        result.is_complete(),
        "reasoning must complete: {:?}",
        result.incomplete_summary()
    );
    assert!(
        result.errors.is_empty(),
        "no semantic errors: {:?}",
        result.errors
    );
    result
}

fn iri(name: &str) -> Term {
    Term::Iri(Name::from(name))
}

fn so_pairs(result: &ReasonerResult, predicate: &str) -> BTreeSet<(Term, Term)> {
    result
        .closure
        .iter()
        .filter(|t| t.p == iri(predicate))
        .map(|t| (t.s.clone(), t.o.clone()))
        .collect()
}

fn object_values(result: &ReasonerResult, subject: &str, predicate: &str) -> BTreeSet<String> {
    result
        .closure
        .iter()
        .filter(|t| t.s == iri(subject) && t.p == iri(predicate))
        .filter_map(|t| match &t.o {
            Term::Literal(l) => Some(l.value.as_str().to_string()),
            _ => None,
        })
        .collect()
}

fn w_val(result: &ReasonerResult, p: &str) -> BTreeSet<String> {
    object_values(
        result,
        "http://example.org/w",
        &format!("http://example.org/{p}"),
    )
}

fn yes() -> BTreeSet<String> {
    BTreeSet::from(["yes".to_string()])
}

#[test]
fn implication_chaining_across_rules() {
    let program = format!(
        "{HEAD}
        :alice :parent :bob .
        :bob :parent :carol .
        :bob :parent :dave .
        {{ ?x :parent ?y . ?y :parent ?z }} => {{ ?x :grandparent ?z }} .
        {{ ?x :grandparent ?z }} => {{ ?x :egp ?z }} ."
    );
    let result = reason_ok(&program);
    let egp = so_pairs(&result, "http://example.org/egp");
    let expect: BTreeSet<(Term, Term)> = [
        ("http://example.org/alice", "http://example.org/carol"),
        ("http://example.org/alice", "http://example.org/dave"),
    ]
    .iter()
    .map(|(s, o)| (iri(s), iri(o)))
    .collect();
    assert_eq!(egp, expect);
}

#[test]
fn recursive_rules_reach_fixpoint() {
    let mut program = format!(
        "{HEAD}
        {{ ?x :parent ?y }} => {{ ?x :ancestor ?y }} .
        {{ ?x :ancestor ?y . ?y :ancestor ?z }} => {{ ?x :ancestor ?z }} .\n"
    );
    for i in 0..4 {
        program.push_str(&format!(":n{i} :parent :n{} .\n", i + 1));
    }
    let result = reason_ok(&program);
    let anc = so_pairs(&result, "http://example.org/ancestor");
    let expect: BTreeSet<(Term, Term)> = (0..5usize)
        .flat_map(|i| (i + 1..5).map(move |j| (i, j)))
        .map(|(i, j)| {
            (
                iri(&format!("http://example.org/n{i}")),
                iri(&format!("http://example.org/n{j}")),
            )
        })
        .collect();
    assert_eq!(anc.len(), 10, "{anc:?}");
    assert_eq!(anc, expect);
}

#[test]
fn builtin_math_family() {
    let program = format!(
        "{HEAD}
        :card :sum ( 2 3 ) .
        {{ ?e :sum ( ?a ?b ) .
           ( ?a ?b ) math:sum ?t .
        }} => {{ ?e :total ?t }} ."
    );
    let result = reason_ok(&program);
    assert_eq!(
        object_values(
            &result,
            "http://example.org/card",
            "http://example.org/total"
        ),
        BTreeSet::from(["5".to_string()])
    );
}

#[test]
fn builtin_string_family() {
    let program = format!(
        "{HEAD}
        :greeting :head \"Hello, \" .
        :greeting :tail \"world\" .
        {{ ?g :head ?a .
           ?g :tail ?b .
           ( ?a ?b ) string:concatenation ?c .
        }} => {{ ?g :text ?c }} .
        {{ ?g :text ?c .
           ?c string:startsWith \"Hello\" .
        }} => {{ ?g :greeting \"yes\" }} ."
    );
    let result = reason_ok(&program);
    assert_eq!(
        object_values(
            &result,
            "http://example.org/greeting",
            "http://example.org/text"
        ),
        BTreeSet::from(["Hello, world".to_string()])
    );
    assert_eq!(
        object_values(
            &result,
            "http://example.org/greeting",
            "http://example.org/greeting"
        ),
        yes()
    );
}

#[test]
fn builtin_list_family() {
    let program = format!(
        "{HEAD}
        :hand :cards ( 3 1 2 ) .
        {{ ?h :cards ?l .
           ?l list:reverse ?r .
        }} => {{ ?h :reversed ?r }} .
        {{ ?h :reversed ?r .
           ?r list:sort ?s .
        }} => {{ ?h :sorted ?s }} ."
    );
    let result = reason_ok(&program);
    let sorted: Vec<Vec<String>> = result
        .closure
        .iter()
        .filter(|t| {
            t.s == iri("http://example.org/hand") && t.p == iri("http://example.org/sorted")
        })
        .filter_map(|t| match &t.o {
            Term::List(items) => Some(
                items
                    .iter()
                    .map(|item| match item {
                        Term::Literal(l) => l.value.as_str().to_string(),
                        other => panic!("expected literal list items, got {other:?}"),
                    })
                    .collect(),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(sorted, vec![vec!["1", "2", "3"]]);
}

#[test]
fn termination_on_cyclic_data() {
    let program = format!(
        "{HEAD}
        :a :next :b . :b :next :c . :c :next :a .
        {{ ?x :next ?y }} => {{ ?x :reaches ?y }} .
        {{ ?x :reaches ?y . ?y :reaches ?z }} => {{ ?x :reaches ?z }} ."
    );
    let result = reason_ok(&program);
    let r = so_pairs(&result, "http://example.org/reaches");
    assert_eq!(r.len(), 9, "{r:?}");
    assert!(r.contains(&(iri("http://example.org/a"), iri("http://example.org/a"))));
}

#[test]
fn budget_closure_facts_limit() {
    let program = format!(
        "{HEAD}
        :a :next :b . :b :next :c . :c :next :d .
        {{ ?x :next ?y }} => {{ ?x :reaches ?y }} .
        {{ ?x :reaches ?y . ?y :reaches ?z }} => {{ ?x :reaches ?z }} ."
    );
    let doc = parse_n3(&program, None).expect("program should parse");
    let opts = ReasonerOptions {
        max_closure_facts: 3,
        ..ReasonerOptions::default()
    };
    let result = reason_document(&doc, &opts);
    assert!(!result.is_complete());
    assert!(
        result.limits_reached.contains(&ReasonerLimit::ClosureFacts),
        "{:?}",
        result.limits_reached
    );
    assert!(!result.derived.is_empty());
}

#[test]
fn budget_iterations_limit() {
    let program = format!(
        "{HEAD}
        :a :next :b . :b :next :c . :c :next :a .
        {{ ?x :next ?y }} => {{ ?x :reaches ?y }} .
        {{ ?x :reaches ?y . ?y :reaches ?z }} => {{ ?x :reaches ?z }} ."
    );
    let doc = parse_n3(&program, None).expect("program should parse");
    let opts = ReasonerOptions {
        max_iterations: 2,
        ..ReasonerOptions::default()
    };
    let result = reason_document(&doc, &opts);
    assert!(!result.is_complete());
    assert!(
        result.limits_reached.contains(&ReasonerLimit::Iterations),
        "{:?}",
        result.limits_reached
    );
}

#[test]
fn formula_binder_sets_mint_distinct_skolems() {
    let same_triples = || {
        vec![Triple::new(
            iri("http://example.org/x"),
            iri("http://example.org/p"),
            Term::Blank(Name::from("q")),
        )]
    };
    let f_a = Graph {
        universals: BTreeSet::new(),
        existentials: BTreeSet::new(),
        triples: same_triples(),
    };
    let f_b = Graph {
        universals: BTreeSet::new(),
        existentials: [Name::from("q")].into(),
        triples: same_triples(),
    };
    assert_ne!(Term::Formula(f_a.clone()), Term::Formula(f_b.clone()));

    let log_skolem = iri("http://www.w3.org/2000/10/swap/log#skolem");
    let skolem_rule = |subject: Term, predicate: &'static str| {
        Rule::new(
            Graph::from(vec![Triple::new(
                subject,
                log_skolem.clone(),
                Term::var("sk"),
            )]),
            vec![Triple::new(
                iri("http://example.org/w"),
                iri(predicate),
                Term::var("sk"),
            )],
            true,
        )
    };
    let mut doc = Document::new();
    doc.rules = vec![
        skolem_rule(Term::Formula(f_a), "http://example.org/first_genid"),
        skolem_rule(Term::Formula(f_b), "http://example.org/second_genid"),
    ];
    let result = reason_document(&doc, &ReasonerOptions::default());
    assert!(result.is_complete(), "{:?}", result.incomplete_summary());

    let genid = |predicate: &str| -> BTreeSet<String> {
        result
            .closure
            .iter()
            .filter(|t| t.p == iri(predicate))
            .map(|t| match &t.o {
                Term::Iri(v) => v.as_str().to_string(),
                other => panic!("expected a skolem IRI, got {other:?}"),
            })
            .collect()
    };
    let first = genid("http://example.org/first_genid");
    let second = genid("http://example.org/second_genid");
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(second.len(), 1, "{second:?}");
    assert!(
        first.is_disjoint(&second),
        "distinct binder sets must mint distinct skolem IRIs; both saw {first:?}"
    );
}

#[test]
fn unknown_builtin_is_typed_error_not_silent_complete() {
    let program = format!(
        "{HEAD}
        :in :value 5 .
        {{ ?i :value ?v . ?v math:totallyUnknownOp ?y . }} => {{ :out :got ?y }} ."
    );
    let doc = parse_n3(&program, None).expect("program should parse");
    let result = reason_document(&doc, &ReasonerOptions::default());
    assert!(!result.is_complete());
    let named = result.errors.iter().any(|e| {
        matches!(e, ReasonerError::UnsupportedBuiltin { builtin, .. }
            if builtin == "http://www.w3.org/2000/10/swap/math#totallyUnknownOp")
    });
    assert!(named, "{:?}", result.errors);
}

#[test]
fn known_builtins_still_complete_without_errors() {
    let program = format!(
        "{HEAD}
        :s :p :o .
        {{ ?a :p ?b . ?b log:implies ?c . }} => {{ :x :ruleData ?c }} .
        :t rdf:type :C .
        {{ ?t rdf:type ?c . }} => {{ :x :typed ?c }} ."
    );
    let result = reason_ok(&program);
    assert!(!result.derived.is_empty());
}

#[test]
fn math_equal_to_compares_decimals_exactly() {
    let program = format!(
        "{HEAD}
        {{ 0.30000000000000004 math:equalTo 0.3 . }} => {{ :w :eq \"yes\" }} .
        {{ 0.30000000000000004 math:notEqualTo 0.3 . }} => {{ :w :neq \"yes\" }} ."
    );
    let result = reason_ok(&program);
    assert!(w_val(&result, "eq").is_empty());
    assert_eq!(w_val(&result, "neq"), yes());
}

#[test]
fn math_equal_to_handles_nan_and_big_decimals() {
    let program = format!(
        "{HEAD}
        {{ \"NaN\"^^xsd:decimal math:notEqualTo 5 . }} => {{ :w :nanneq \"yes\" }} .
        {{ \"NaN\"^^xsd:decimal math:equalTo \"NaN\"^^xsd:decimal . }} => {{ :w :naneq \"yes\" }} .
        {{ \"100000000000000000001\"^^xsd:decimal math:notEqualTo \"100000000000000000000\"^^xsd:decimal . }} => {{ :w :bigdiff \"yes\" }} .
        {{ \"100000000000000000001\"^^xsd:decimal math:equalTo \"100000000000000000000\"^^xsd:decimal . }} => {{ :w :bigeq \"yes\" }} ."
    );
    let result = reason_ok(&program);
    assert_eq!(w_val(&result, "nanneq"), yes());
    assert!(w_val(&result, "naneq").is_empty());
    assert_eq!(w_val(&result, "bigdiff"), yes());
    assert!(w_val(&result, "bigeq").is_empty());
}

#[test]
fn math_equal_to_still_equates_equal_decimals() {
    let program = format!(
        "{HEAD}
        {{ 0.3 math:equalTo 0.30 . }} => {{ :w :equiv \"yes\" }} .
        {{ 3 math:equalTo 3.0 . }} => {{ :w :cross \"yes\" }} ."
    );
    let result = reason_ok(&program);
    assert_eq!(w_val(&result, "equiv"), yes());
    assert_eq!(w_val(&result, "cross"), yes());
}

#[test]
fn exponentiation_never_mints_non_finite_literals() {
    let program = format!(
        "{HEAD}
        {{ ( 2 10000000 ) math:exponentiation ?x . }} => {{ :w :overflow \"yes\" }} .
        {{ ( 1 ?e ) math:exponentiation 10 . }} => {{ :w :base1 \"yes\" }} .
        {{ ( -8 0.5 ) math:exponentiation ?x . }} => {{ :w :negbase \"yes\" }} ."
    );
    let result = reason_ok(&program);
    for p in ["overflow", "base1", "negbase"] {
        assert!(
            w_val(&result, p).is_empty(),
            "{p} fired: {:?}",
            w_val(&result, p)
        );
    }
}

#[test]
fn exponentiation_still_computes_finite_results() {
    let program = format!(
        "{HEAD}
        {{ ( 2 10 ) math:exponentiation ?x . }} => {{ :w :pow ?x }} .
        {{ ( 2 ?e ) math:exponentiation 1024 . }} => {{ :w :loge ?e }} .
        {{ ( 9 0.5 ) math:exponentiation ?x . }} => {{ :w :sqrt ?x }} ."
    );
    let result = reason_ok(&program);
    assert_eq!(w_val(&result, "pow"), BTreeSet::from(["1024".to_string()]));
    assert_eq!(w_val(&result, "loge"), BTreeSet::from(["10".to_string()]));
    assert_eq!(w_val(&result, "sqrt"), BTreeSet::from(["3".to_string()]));
}

#[test]
fn prepared_reasoner_derives_over_separate_data_document() {
    let program = parse_n3(
        &format!("{HEAD} {{ ?x :parent ?y . ?y :parent ?z }} => {{ ?x :grandparent ?z }} ."),
        None,
    )
    .expect("program should parse");
    let data = parse_n3(
        &format!("{HEAD} :alice :parent :bob . :bob :parent :carol ."),
        None,
    )
    .expect("data should parse");
    let prepared = PreparedReasoner::new(program);
    let result = prepared.reason(&data, &ReasonerOptions::default());
    assert!(result.is_complete(), "{:?}", result.incomplete_summary());
    let gp = so_pairs(&result, "http://example.org/grandparent");
    assert_eq!(
        gp,
        BTreeSet::from([(
            iri("http://example.org/alice"),
            iri("http://example.org/carol")
        )])
    );
}

#[test]
fn top_level_reason_returns_n3_for_derived_triples() {
    let program = format!(
        "{HEAD}
        :alice :parent :bob . :bob :parent :carol .
        {{ ?x :parent ?y . ?y :parent ?z }} => {{ ?x :grandparent ?z }} ."
    );
    let out = reason(&program).expect("reasoning should succeed");
    assert!(out.contains("grandparent"), "{out}");
    assert!(out.contains("carol"), "{out}");
}
