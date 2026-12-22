//! Receipted quarantine admission.
//!
//! A data graph enters quarantine as text. It is parsed by graphlaw's own
//! dialect router, validated by the EXISTING graphlaw SHACL admission gate
//! ([`crate::law::Step::AdmitShacl`]) or the EXISTING ShEx validator
//! ([`crate::shex::validate_shape_map`]), and either admitted with a truncated `SHA-512[..32]`
//! receipt or refused with a typed kind and machine-readable details. No
//! validation logic lives here; graphlaw stays the only route to purrdf.
//!
//! Receipt = truncated `SHA-512[..32]` over a domain tag, the verdict, the dialect tags, the
//! RDFC-1.0 canonical identity of the data graph (`LawState::id`, so
//! serialization-only differences hash identically) and the exact shapes /
//! shape-map bytes, each length-prefixed.

use crate::dialect::Dialect;
use crate::law::{LawError, LawState};

const DOMAIN_TAG: &[u8] = b"graphlaw:quarantine:v1\0";
const VERDICT_ADMITTED: &[u8] = b"admitted";
/// Receipt format version. Bumped deliberately, never derived from the crate
/// version, so unrelated releases do not change admitted receipts.
const QUARANTINE_RECEIPT_VERSION: &str = "quarantine-receipt-1";

/// Shapes dialect and its dialect-specific inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShapesDialect {
    /// SHACL shapes graph in Turtle.
    Shacl,
    /// ShEx compact syntax; `shape_map` selects the (node, shape) pairs to check.
    ShExC {
        /// ShEx shape map text (e.g. `<http://e/n>@<http://e/Shape>`).
        shape_map: String,
    },
    /// ShEx JSON syntax; `shape_map` selects the (node, shape) pairs to check.
    ShExJ {
        /// ShEx shape map text.
        shape_map: String,
    },
}

impl ShapesDialect {
    fn tag(&self) -> &'static [u8] {
        match self {
            ShapesDialect::Shacl => b"shacl",
            ShapesDialect::ShExC { .. } => b"shexc",
            ShapesDialect::ShExJ { .. } => b"shexj",
        }
    }

    fn shape_map(&self) -> &str {
        match self {
            ShapesDialect::Shacl => "",
            ShapesDialect::ShExC { shape_map } | ShapesDialect::ShExJ { shape_map } => shape_map,
        }
    }
}

/// Why a quarantined graph was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedKind {
    /// The data graph text did not parse in its declared dialect.
    MalformedData,
    /// The shapes text did not parse or failed structural checks.
    MalformedShapes,
    /// The data graph parsed but violates the shapes (SHACL violations or
    /// non-conformant ShEx shape-map entries).
    ShapeViolation,
    /// The shapes graph crossed a hard physical admission cap.
    ShapesLimit,
    /// The shapes are well-formed but vacuous: empty / whitespace-only text,
    /// a SHACL graph with no `sh:NodeShape` / `sh:PropertyShape` subject, or
    /// an empty ShEx shape map. Admitting against them would validate nothing.
    VacuousShapes,
    /// The validation engine refused or failed for another reason.
    EngineRefused,
}

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const SH_NODE_SHAPE: &str = "http://www.w3.org/ns/shacl#NodeShape";
const SH_PROPERTY_SHAPE: &str = "http://www.w3.org/ns/shacl#PropertyShape";

/// RDF data dialects admissible as quarantined data. N3 / rule / query / ShEx
/// / SQL dialects are not RDF data graphs.
fn is_rdf_data_dialect(d: Dialect) -> bool {
    matches!(
        d,
        Dialect::Turtle
            | Dialect::TriG
            | Dialect::NTriples
            | Dialect::NQuads
            | Dialect::RdfXml
            | Dialect::JsonLd
            | Dialect::YamlLd
            | Dialect::TriX
            | Dialect::HexTuples
    )
}

const SH_NS: &str = "http://www.w3.org/ns/shacl#";
const RDFS_SUBCLASS_OF: &str = "http://www.w3.org/2000/01/rdf-schema#subClassOf";
const RDFS_CLASS: &str = "http://www.w3.org/2000/01/rdf-schema#Class";
const OWL_CLASS: &str = "http://www.w3.org/2002/07/owl#Class";

/// `sh:` predicates that never constrain a value node on their own.
const NON_CONSTRAINT_SH: &[&str] = &[
    "targetClass",
    "targetNode",
    "targetSubjectsOf",
    "targetObjectsOf",
    "deactivated",
    "name",
    "description",
    "order",
    "group",
    "severity",
    "message",
    "path",
    "property",
    "ignoredProperties",
    "flags",
];

/// `sh:` constraints whose given value can never reject any value node.
fn is_trivially_true_sh(local: &str, value: &purrdf::TermValue) -> bool {
    let purrdf::TermValue::Literal { lexical_form, .. } = value else {
        return false;
    };
    let lex = lexical_form.trim();
    match local {
        "closed" | "uniqueLang" | "qualifiedValueShapesDisjoint" => lex == "false" || lex == "0",
        "minCount" | "qualifiedMinCount" => lex.parse::<i64>() == Ok(0),
        _ => false,
    }
}

/// Facts about the quarantined data graph that decide whether a SHACL target
/// selects at least one focus node.
struct DataFacts {
    nodes: std::collections::BTreeSet<String>,
    predicates: std::collections::BTreeSet<String>,
    /// Every class that has an instance, closed upward over `rdfs:subClassOf`.
    instance_classes: std::collections::BTreeSet<String>,
}

fn data_facts(ds: &purrdf::RdfDataset) -> DataFacts {
    use std::collections::{BTreeMap, BTreeSet};
    let mut nodes = BTreeSet::new();
    let mut predicates = BTreeSet::new();
    let mut direct: BTreeSet<String> = BTreeSet::new();
    let mut supers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for q in ds.quads() {
        let s = match ds.term_value(q.s) {
            purrdf::TermValue::Iri(i) => Some(i),
            _ => None,
        };
        let p = match ds.term_value(q.p) {
            purrdf::TermValue::Iri(i) => Some(i),
            _ => None,
        };
        let o = match ds.term_value(q.o) {
            purrdf::TermValue::Iri(i) => Some(i),
            _ => None,
        };
        if let Some(s) = &s {
            nodes.insert(s.clone());
        }
        if let Some(o) = &o {
            nodes.insert(o.clone());
        }
        if let Some(p) = &p {
            predicates.insert(p.clone());
            if let (Some(o), true) = (&o, p == RDF_TYPE) {
                direct.insert(o.clone());
            }
            if let (Some(s), Some(o), true) = (&s, &o, p == RDFS_SUBCLASS_OF) {
                supers.entry(s.clone()).or_default().push(o.clone());
            }
        }
    }
    let mut instance_classes = BTreeSet::new();
    let mut work: Vec<String> = direct.into_iter().collect();
    while let Some(c) = work.pop() {
        if !instance_classes.insert(c.clone()) {
            continue;
        }
        if let Some(ups) = supers.get(&c) {
            work.extend(ups.iter().cloned());
        }
    }
    DataFacts {
        nodes,
        predicates,
        instance_classes,
    }
}

/// A shape has a constraint when it carries a non-target, non-annotation `sh:`
/// predicate, or an `sh:property` whose referenced shape is itself live.
fn shape_has_constraint<K: Ord + Copy>(
    rows: &std::collections::BTreeMap<K, Vec<(Option<String>, K)>>,
    deactivated: &std::collections::BTreeSet<K>,
    shape: K,
    visiting: &mut std::collections::BTreeSet<K>,
) -> bool {
    if deactivated.contains(&shape) || !visiting.insert(shape) {
        return false;
    }
    let found = rows.get(&shape).is_some_and(|props| {
        props.iter().any(
            |(p, o)| match p.as_deref().and_then(|p| p.strip_prefix(SH_NS)) {
                Some("property") => shape_has_constraint(rows, deactivated, *o, visiting),
                Some(local) => !NON_CONSTRAINT_SH.contains(&local),
                None => false,
            },
        )
    });
    visiting.remove(&shape);
    found
}

/// Reason the SHACL shapes graph is vacuous against `data`, or `None` when at
/// least one live (not deactivated, constrained, target-matching) shape exists
/// or when the shapes text does not parse (the engine then reports the typed
/// `MalformedShapes` refusal itself).
fn shacl_vacuity(shapes: &str, data: &purrdf::RdfDataset) -> Option<String> {
    use std::collections::{BTreeMap, BTreeSet};
    let ds = crate::shacl_guard::parse_shapes_for_guard(shapes, None).ok()?;
    let mut rows: BTreeMap<_, Vec<(Option<String>, _)>> = BTreeMap::new();
    let mut shapes_typed = BTreeSet::new();
    let mut implicit_class = BTreeSet::new();
    let mut deactivated = BTreeSet::new();
    let mut target_iris: BTreeMap<_, Vec<(String, String)>> = BTreeMap::new();
    let mut implicit_iri = BTreeMap::new();
    for q in ds.quads() {
        let p = match ds.term_value(q.p) {
            purrdf::TermValue::Iri(i) => Some(i),
            _ => None,
        };
        let o = ds.term_value(q.o);
        let trivial = p
            .as_deref()
            .and_then(|p| p.strip_prefix(SH_NS))
            .is_some_and(|l| is_trivially_true_sh(l, &o));
        rows.entry(q.s)
            .or_default()
            .push((if trivial { None } else { p.clone() }, q.o));
        let Some(p) = p else { continue };
        if trivial {
            continue;
        }
        if p == RDF_TYPE {
            if let purrdf::TermValue::Iri(i) = &o {
                if i == SH_NODE_SHAPE || i == SH_PROPERTY_SHAPE {
                    shapes_typed.insert(q.s);
                } else if i == RDFS_CLASS || i == OWL_CLASS {
                    implicit_class.insert(q.s);
                }
            }
        } else if p == format!("{SH_NS}deactivated") {
            if let purrdf::TermValue::Literal { lexical_form, .. } = &o {
                let lex = lexical_form.trim();
                if lex == "true" || lex == "1" {
                    deactivated.insert(q.s);
                }
            }
        } else if let Some(local) = p.strip_prefix(SH_NS) {
            if local == "property" {
                shapes_typed.insert(q.o);
            } else if !NON_CONSTRAINT_SH.contains(&local)
                || matches!(
                    local,
                    "targetClass" | "targetNode" | "targetSubjectsOf" | "targetObjectsOf"
                )
            {
                shapes_typed.insert(q.s);
            }
            if matches!(
                local,
                "targetClass" | "targetNode" | "targetSubjectsOf" | "targetObjectsOf"
            ) {
                let v = match &o {
                    purrdf::TermValue::Iri(i) => i.clone(),
                    _ => continue,
                };
                target_iris
                    .entry(q.s)
                    .or_default()
                    .push((local.to_string(), v));
            }
        }
    }
    for q in ds.quads() {
        if implicit_class.contains(&q.s)
            && let purrdf::TermValue::Iri(i) = ds.term_value(q.s)
        {
            implicit_iri.insert(q.s, i);
        }
    }
    if shapes_typed.is_empty() {
        return Some(
            "shapes graph declares no sh:NodeShape or sh:PropertyShape subject".to_string(),
        );
    }
    let facts = data_facts(data);
    let mut empty_target_reason = String::from(
        "no shape is live: every shape is deactivated, has no constraint, has no target, \
         or its targets select no node in the data graph",
    );
    let mut any_live = false;
    for s in &shapes_typed {
        if deactivated.contains(s) {
            continue;
        }
        if !shape_has_constraint(&rows, &deactivated, *s, &mut BTreeSet::new()) {
            continue;
        }
        let mut targets: Vec<(String, String)> = target_iris.get(s).cloned().unwrap_or_default();
        if let Some(i) = implicit_iri.get(s) {
            targets.push(("targetClass".to_string(), i.clone()));
        }
        if targets.is_empty() {
            continue;
        }
        let matched = targets.iter().any(|(kind, v)| match kind.as_str() {
            "targetClass" => facts.instance_classes.contains(v),
            "targetNode" => facts.nodes.contains(v),
            "targetSubjectsOf" | "targetObjectsOf" => facts.predicates.contains(v),
            _ => false,
        });
        if matched {
            any_live = true;
            break;
        }
        empty_target_reason =
            "every constrained shape's targets select no node in the data graph".to_string();
    }
    if any_live {
        None
    } else {
        Some(empty_target_reason)
    }
}

/// IRI nodes written as fixed focus nodes in a ShEx shape map (`<iri>@shape`).
fn shape_map_fixed_nodes(map: &str) -> Vec<String> {
    let mut out = Vec::new();
    let b = map.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'#' {
            // Comment (an IRI-internal '#' is consumed by the '<' branch below).
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b[i] == b'<'
            && let Some(rel) = map[i + 1..].find('>')
        {
            let end = i + 1 + rel;
            let mut rest = map[end + 1..].trim_start();
            while rest.starts_with('#') {
                match rest.find('\n') {
                    Some(nl) => rest = rest[nl + 1..].trim_start(),
                    None => {
                        rest = "";
                        break;
                    }
                }
            }
            if rest.starts_with('@') {
                out.push(map[i + 1..end].to_string());
            }
            i = end + 1;
            continue;
        }
        i += 1;
    }
    out
}

/// One machine-readable refusal detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalDetail {
    /// Focus node (SHACL) or shape-map node (ShEx).
    pub focus: String,
    /// Property path, when the violated constraint has one (SHACL).
    pub path: Option<String>,
    /// Violated constraint component IRI (SHACL), typed limit name, or the
    /// ShEx shape label.
    pub component: String,
    /// Engine message / reason.
    pub message: String,
}

/// Verdict of [`admit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The data graph conforms; the receipt binds input bytes and verdict.
    Admitted {
        /// Truncated `SHA-512[..32]` receipt.
        receipt_sha512: [u8; 32],
    },
    /// The data graph was refused.
    Refused {
        /// Typed refusal class.
        kind: RefusedKind,
        /// Machine-readable details.
        details: Vec<RefusalDetail>,
    },
}

fn refused(kind: RefusedKind, focus: &str, component: &str, message: String) -> Verdict {
    Verdict::Refused {
        kind,
        details: vec![RefusalDetail {
            focus: focus.to_string(),
            path: None,
            component: component.to_string(),
            message,
        }],
    }
}

fn receipt(
    data_id: &str,
    shapes: &str,
    dialect: &ShapesDialect,
    data_dialect: Dialect,
) -> [u8; 32] {
    use sha2::{Digest, Sha512};
    let mut h = Sha512::new();
    let mut field = |bytes: &[u8]| {
        h.update((bytes.len() as u64).to_le_bytes());
        h.update(bytes);
    };
    field(DOMAIN_TAG);
    field(VERDICT_ADMITTED);
    field(QUARANTINE_RECEIPT_VERSION.as_bytes());
    field(dialect.tag());
    field(format!("{data_dialect:?}").as_bytes());
    field(data_id.as_bytes());
    field(shapes.as_bytes());
    field(dialect.shape_map().as_bytes());
    let digest = h.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest[..32]);
    out
}

/// Admit or refuse `data` against `shapes`.
///
/// Parsing and validation are delegated to graphlaw's existing law state,
/// SHACL admission step and ShEx validator.
pub fn admit(
    data: &str,
    data_dialect: Dialect,
    shapes: &str,
    shapes_dialect: &ShapesDialect,
) -> Verdict {
    if !is_rdf_data_dialect(data_dialect) {
        return refused(
            RefusedKind::MalformedData,
            "<data-graph>",
            "dialect",
            format!("{data_dialect:?} is not an RDF data dialect"),
        );
    }
    let state = match LawState::parse(data.as_bytes(), data_dialect, None) {
        Ok(s) => s,
        Err(r) => {
            return refused(
                RefusedKind::MalformedData,
                "<data-graph>",
                "parse",
                r.to_string(),
            );
        }
    };
    if shapes.trim().is_empty() {
        return refused(
            RefusedKind::VacuousShapes,
            "<shapes-graph>",
            "vacuous_shapes",
            "shapes text is empty or whitespace-only".to_string(),
        );
    }
    match shapes_dialect {
        ShapesDialect::Shacl => {
            if let Some(reason) = shacl_vacuity(shapes, state.dataset()) {
                return refused(
                    RefusedKind::VacuousShapes,
                    "<shapes-graph>",
                    "vacuous_shapes",
                    reason,
                );
            }
        }
        ShapesDialect::ShExC { shape_map } | ShapesDialect::ShExJ { shape_map } => {
            if shape_map.trim().is_empty() {
                return refused(
                    RefusedKind::VacuousShapes,
                    "<shape-map>",
                    "vacuous_shapes",
                    "ShEx shape map is empty or whitespace-only".to_string(),
                );
            }
        }
    }
    let passed = match shapes_dialect {
        ShapesDialect::Shacl => validate_shacl(&state, shapes),
        ShapesDialect::ShExC { shape_map } => validate_shex(&state, shapes, shape_map, true),
        ShapesDialect::ShExJ { shape_map } => validate_shex(&state, shapes, shape_map, false),
    };
    match passed {
        Some(refusal) => refusal,
        None => Verdict::Admitted {
            receipt_sha512: receipt(state.id(), shapes, shapes_dialect, data_dialect),
        },
    }
}

/// `None` = conforms.
fn validate_shacl(state: &LawState, shapes: &str) -> Option<Verdict> {
    match state.transition(&crate::law::Step::AdmitShacl { shapes_ttl: shapes }) {
        Ok(_) => None,
        Err(LawError::NotAdmitted { results, .. }) => {
            let limit = results
                .iter()
                .any(|v| v.component.starts_with("shacl_validation_"));
            let kind = if limit {
                RefusedKind::ShapesLimit
            } else {
                RefusedKind::ShapeViolation
            };
            Some(Verdict::Refused {
                kind,
                details: results
                    .into_iter()
                    .map(|v| RefusalDetail {
                        focus: v.focus,
                        path: v.path,
                        component: v.component,
                        message: v.message,
                    })
                    .collect(),
            })
        }
        Err(LawError::Refused(r)) => Some(refused(
            RefusedKind::MalformedShapes,
            "<shapes-graph>",
            "shapes",
            r.to_string(),
        )),
        Err(other) => Some(refused(
            RefusedKind::EngineRefused,
            "<shapes-graph>",
            "engine",
            other.to_string(),
        )),
    }
}

/// `None` = conforms.
fn validate_shex(
    state: &LawState,
    schema_text: &str,
    map_text: &str,
    compact: bool,
) -> Option<Verdict> {
    let parsed = if compact {
        crate::shex::parse_shexc(schema_text, None)
    } else {
        crate::shex::parse_shexj(schema_text, None)
    };
    let schema = match parsed {
        Ok(s) => s,
        Err(e) => {
            return Some(refused(
                RefusedKind::MalformedShapes,
                "<shapes-graph>",
                "shapes",
                format!("{e:?}"),
            ));
        }
    };
    if let Err(e) = crate::shex::check_structure(&schema) {
        return Some(refused(
            RefusedKind::MalformedShapes,
            "<shapes-graph>",
            "shapes",
            format!("{e:?}"),
        ));
    }
    if schema.shapes.is_empty() && schema.start.is_none() {
        return Some(refused(
            RefusedKind::VacuousShapes,
            "<shapes-graph>",
            "shapes",
            "ShEx schema declares no shapes and no start expression".to_string(),
        ));
    }
    let map = match crate::shex::validate_shape_map(
        &schema,
        state.dataset(),
        map_text,
        None,
        &crate::shex::ValidationOptions::default(),
    ) {
        Ok(m) => m,
        Err(e) => {
            return Some(refused(
                RefusedKind::EngineRefused,
                "<shape-map>",
                "shex",
                format!("{e:?}"),
            ));
        }
    };
    let present = data_facts(state.dataset()).nodes;
    if let Some(absent) = shape_map_fixed_nodes(map_text)
        .into_iter()
        .find(|n| !present.contains(n))
    {
        return Some(refused(
            RefusedKind::VacuousShapes,
            &absent,
            "absent_node",
            "ShEx shape map selects a node absent from the data graph".to_string(),
        ));
    }
    if map.entries.is_empty() {
        return Some(refused(
            RefusedKind::VacuousShapes,
            "<shape-map>",
            "vacuous_shapes",
            "ShEx shape map selected zero (node, shape) pairs".to_string(),
        ));
    }
    if map.all_conformant() {
        return None;
    }
    Some(Verdict::Refused {
        kind: RefusedKind::ShapeViolation,
        details: map
            .entries
            .iter()
            .map(|e| RefusalDetail {
                focus: format!("{:?}", e.node),
                path: None,
                component: format!("{:?}", e.shape),
                message: format!("status={:?} reason={:?}", e.status, e.reason),
            })
            .collect(),
    })
}
