//! Receipt feedback: `R_t -> O*_{t+1}`.
//!
//! [`record`] writes a [`Receipt`] into a [`LawState`] as RDF, so the record of
//! a prior transition becomes part of the observation the *next* admission
//! sees (and changes the state id). [`require`] is the gate behind
//! `Step::RequireReceipt`: it refuses unless the state holds a recorded receipt
//! for the named step whose subject is keyed by that receipt's own `child` id.
//!
//! **[`require`] proves presence only**: anyone who can write triples can write
//! a receipt. [`record_signed`] additionally records an `HMAC-SHA-512`
//! [`Attestation`] and [`require_signed`] refuses unless the receipt for the
//! step carries a valid attestation by a trusted key over its recorded fields.

use std::collections::BTreeSet;

use crate::attest::{
    AttestError, Attestation, ReceiptFields, TrustedKeys, receipt_payload, verify_bytes,
};
use crate::dialect::{Dialect, Refusal, RefusalKind, RefusalMessage, parse_rdf};
use crate::law::{LawError, LawState, Receipt, ReceiptReason};

const NS: &str = "urn:graphlaw:";

fn subject(child: &str) -> String {
    format!("{NS}receipt:{child}")
}

fn pred(name: &str) -> String {
    format!("{NS}p:{name}")
}

/// Stable refusal code: a receipt field that cannot be embedded in an IRI.
/// Append-only; see `docs/refusals.md` (register entry is coordinator-owned).
pub const REFUSAL_RECEIPT_IRI_INVALID: &str = "RECEIPT-IRI-INVALID";

/// Stable refusal code: a re-record of a child whose recorded fields differ
/// from what is already in the state (would poison the subject).
/// Append-only; registered in `docs/refusals.md`.
pub const REFUSAL_RECEIPT_RECORD_CONFLICT: &str = "RECEIPT-RECORD-CONFLICT";

/// Stable refusal code: a receipt digest field is not canonical lowercase
/// `sha512:<128 hex>` or is the all-zero digest.
/// Append-only; see `docs/refusals.md` (register entry is coordinator-owned).
pub const REFUSAL_RECEIPT_DIGEST_INVALID: &str = "RECEIPT-DIGEST-INVALID";

const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";

/// One literal-object quad read directly from the dataset, with its graph
/// context and literal datatype/language preserved. No text re-parsing, so
/// escaped quotes, backslashes and newlines in literals round-trip exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Fact {
    graph: Option<String>,
    subject: String,
    predicate: String,
    lexical: String,
    datatype: String,
    language: Option<String>,
}

impl Fact {
    /// A recorded-receipt fact lives in the default graph as a plain
    /// `xsd:string` literal; anything else is not what [`record`] writes.
    fn is_plain_default(&self) -> bool {
        self.graph.is_none() && self.language.is_none() && self.datatype == XSD_STRING
    }
}

fn facts_of(state: &LawState) -> Vec<Fact> {
    let ds = state.dataset();
    let mut out = Vec::new();
    for q in ds.quads() {
        if let (
            purrdf::TermValue::Iri(s),
            purrdf::TermValue::Iri(p),
            purrdf::TermValue::Literal {
                lexical_form,
                datatype,
                language,
                ..
            },
        ) = (ds.term_value(q.s), ds.term_value(q.p), ds.term_value(q.o))
        {
            let graph = q.g.map(|g| match ds.term_value(g) {
                purrdf::TermValue::Iri(i) => i,
                other => format!("{other:?}"),
            });
            out.push(Fact {
                graph,
                subject: s,
                predicate: p,
                lexical: lexical_form,
                datatype,
                language,
            });
        }
    }
    out.retain(Fact::is_plain_default);
    out
}

/// Refuse (typed) any IRI text that could escape `<...>` in N-Triples.
fn check_iri(iri: &str) -> Result<(), LawError> {
    let bad = iri.chars().find(|c| {
        matches!(
            c,
            '<' | '>' | '"' | ' ' | '{' | '}' | '|' | '\\' | '^' | '`'
        ) || (*c as u32) <= 0x20
            || ((*c as u32) >= 0x7f && (*c as u32) <= 0x9f)
    });
    match bad {
        None => Ok(()),
        Some(c) => Err(LawError::Refused(Refusal {
            kind: RefusalKind::Unsupported,
            dialect: Some(Dialect::NTriples),
            engine: Some(Dialect::NTriples.engine()),
            message: RefusalMessage::Dynamic(format!(
                "[{REFUSAL_RECEIPT_IRI_INVALID}] receipt IRI contains forbidden character {c:?}"
            )),
        })),
    }
}

/// Return `true` iff `s` has the canonical `"sha512:<128 lowercase hex>"` form
/// and is not the all-zero digest.
pub fn is_valid_sha512_prefixed(s: &str) -> bool {
    let Some(hex) = s.strip_prefix("sha512:") else {
        return false;
    };
    hex.len() == 128
        && hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && hex.bytes().any(|b| b != b'0')
}

fn lit(s: &str) -> String {
    format!("\"{}\"", crate::canon::escape_nt_literal_body(s))
}

fn lines(state: &LawState) -> Result<Vec<String>, Refusal> {
    let bytes = purrdf::serialize_dataset(
        state.dataset().as_ref(),
        "application/n-quads",
        purrdf::SerializeGraph::Dataset,
    )
    .map_err(|e| Refusal::engine(Dialect::NQuads, e))?;
    let text = String::from_utf8(bytes).map_err(|e| Refusal::engine(Dialect::NQuads, e))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect())
}

/// Add `receipt` to `state` as RDF triples about `urn:graphlaw:receipt:<child>`.
/// The record is unattested: see [`record_signed`] for the verifiable form.
pub fn record(state: &LawState, receipt: &Receipt) -> Result<LawState, LawError> {
    record_facts(state, receipt, None)
}

/// [`record`] plus the receipt's [`Attestation`] (`attest_payload_sha512`,
/// `attest_key_id`, `attest_signature`). Recording does not verify; the gate
/// [`require_signed`] does, against the verifier's trusted keys.
pub fn record_signed(
    state: &LawState,
    receipt: &Receipt,
    attestation: &Attestation,
) -> Result<LawState, LawError> {
    record_facts(state, receipt, Some(attestation))
}

fn record_facts(
    state: &LawState,
    receipt: &Receipt,
    att: Option<&Attestation>,
) -> Result<LawState, LawError> {
    let s = subject(&receipt.child);
    check_iri(&s)?;
    for (field, maybe_digest) in [
        ("parent", Some(receipt.parent.as_str())),
        ("child", Some(receipt.child.as_str())),
        ("plan_sha512", receipt.plan_sha512.as_deref()),
        ("subject_sha512", receipt.subject_sha512.as_deref()),
    ] {
        if let Some(d) = maybe_digest
            && !is_valid_sha512_prefixed(d)
        {
            return Err(LawError::Refused(Refusal {
                kind: RefusalKind::Unsupported,
                dialect: Some(Dialect::NTriples),
                engine: Some(Dialect::NTriples.engine()),
                message: RefusalMessage::Dynamic(format!(
                    "[{REFUSAL_RECEIPT_DIGEST_INVALID}] receipt `{field}` must be canonical lowercase sha512:<128 hex> and non-zero"
                )),
            }));
        }
    }
    let facts = [
        ("parent", receipt.parent.clone()),
        ("child", receipt.child.clone()),
        ("step", receipt.step.to_string()),
        ("authority", receipt.authority.authority.to_string()),
        ("revision", receipt.authority.revision.to_string()),
        ("added", receipt.added.to_string()),
    ];
    let mut facts = facts.to_vec();
    if let Some(id) = &receipt.lease_id {
        facts.push(("lease_id", id.clone()));
    }
    if let Some(d) = &receipt.plan_sha512 {
        facts.push(("plan_sha512", d.clone()));
    }
    if let Some(d) = &receipt.subject_sha512 {
        facts.push(("subject_sha512", d.clone()));
    }
    if let Some(a) = att {
        facts.push(("attest_payload_sha512", a.payload_sha512.clone()));
        facts.push(("attest_key_id", a.key_id.clone()));
        facts.push(("attest_signature", a.signature.clone()));
    }
    // Idempotence / conflict law. Re-recording the exact same receipt (or
    // attaching an attestation to a previously unattested one) is a no-op or
    // a pure extension; any differing value for an already-recorded predicate,
    // or a dropped optional field, would leave the subject ambiguous and is
    // refused with `RECEIPT-RECORD-CONFLICT`.
    let existing = facts_of(state);
    let is_attest = |p: &str| p.starts_with("attest_");
    let conflict = |why: String| {
        LawError::Refused(Refusal {
            kind: RefusalKind::Unsupported,
            dialect: Some(Dialect::NTriples),
            engine: Some(Dialect::NTriples.engine()),
            message: RefusalMessage::Dynamic(format!(
                "[{REFUSAL_RECEIPT_RECORD_CONFLICT}] receipt `{}` {why}",
                receipt.child
            )),
        })
    };
    let mut missing: Vec<(&str, String)> = Vec::new();
    for (p, o) in &facts {
        match objects_of(&existing, &s, &pred(p)).as_slice() {
            [] => missing.push((*p, o.clone())),
            [x] if *x == o.as_str() => {}
            _ => {
                return Err(conflict(format!(
                    "is already recorded with a different `{p}`"
                )));
            }
        }
    }
    let prefix = format!("{NS}p:");
    for f in existing.iter().filter(|f| f.subject == s) {
        if let Some(name) = f.predicate.strip_prefix(&prefix)
            && !is_attest(name)
            && !facts.iter().any(|(p, _)| *p == name)
        {
            return Err(conflict(format!(
                "is already recorded with `{name}` that this record omits"
            )));
        }
    }
    if missing.is_empty() {
        return Ok(state.clone());
    }
    let mut all: BTreeSet<String> = lines(state)?.into_iter().collect();
    let mut nt = String::new();
    for (p, o) in missing {
        nt.push_str(&format!("<{s}> <{}> {} .\n", pred(p), lit(&o)));
    }
    let ds = parse_rdf(nt.as_bytes(), Dialect::NTriples, None)?;
    let tmp = LawState::from_dataset(ds)?;
    all.extend(lines(&tmp)?);
    let doc = all.iter().map(|l| format!("{l}\n")).collect::<String>();
    Ok(LawState::parse(doc.as_bytes(), Dialect::NQuads, None)?)
}

fn objects_of<'a>(fs: &'a [Fact], subj: &str, p: &str) -> Vec<&'a str> {
    fs.iter()
        .filter(|f| f.subject == subj && f.predicate == p)
        .map(|f| f.lexical.as_str())
        .collect()
}

fn opt_valid_sha512(fs: &[Fact], subj: &str, name: &str) -> bool {
    match objects_of(fs, subj, &pred(name)).as_slice() {
        [] => true,
        [d] => is_valid_sha512_prefixed(d),
        _ => false,
    }
}

/// Refuse unless a receipt for `step` is recorded in `state`, with its subject
/// keyed by its own `child` id (a receipt about another subject is not accepted),
/// unique `step`/`parent`/`child` predicates, and canonical `sha512:` digests.
pub fn require(state: &LawState, step: &str) -> Result<(), LawError> {
    let fs = facts_of(state);
    let step_pred = pred("step");
    let ok = fs.iter().any(|f| {
        if f.predicate != step_pred || f.lexical != step {
            return false;
        }
        let subj = f.subject.as_str();
        let (Some(s), Some(parent), Some(child)) = (
            single(&fs, subj, "step"),
            single(&fs, subj, "parent"),
            single(&fs, subj, "child"),
        ) else {
            return false;
        };
        s == step
            && subj == subject(child)
            && is_valid_sha512_prefixed(parent)
            && is_valid_sha512_prefixed(child)
            && opt_valid_sha512(&fs, subj, "plan_sha512")
            && opt_valid_sha512(&fs, subj, "subject_sha512")
    });
    if ok {
        Ok(())
    } else {
        Err(LawError::ReceiptRequired {
            step: step.to_string(),
        })
    }
}

/// Refuse unless a receipt for `step` is recorded, keyed by its own `child`
/// id, **and** carries an attestation by a key in `trusted` that verifies over
/// the receipt's recorded fields (parent, child, step, authority, revision,
/// added, lease id, plan digest, subject digest). Hand-written triples, a
/// receipt whose fields were edited after signing, or one signed by an
/// untrusted key are all refused with [`LawError::ReceiptRefused`].
pub fn require_signed(state: &LawState, step: &str, trusted: &TrustedKeys) -> Result<(), LawError> {
    let ls = facts_of(state);
    let step_pred = pred("step");
    let mut first_reason: Option<ReceiptReason> = None;
    // Deterministic candidate order: dataset iteration order is unspecified,
    // so the reported refusal reason must not depend on it.
    let mut candidates: Vec<&Fact> = ls
        .iter()
        .filter(|f| f.predicate == step_pred && f.lexical == step)
        .collect();
    candidates.sort_by(|a, b| a.subject.cmp(&b.subject));
    candidates.dedup_by(|a, b| a.subject == b.subject);
    for f in candidates {
        let subj = &f.subject;
        // Record malformed/ambiguous `child` or subject mismatch rather than
        // skipping, so malformed receipt triples cannot be silently masked as
        // `ReceiptRequired`.
        let reason = match single(&ls, subj, "child") {
            None => ReceiptReason::BadSignature,
            Some(child) if subj != &subject(child) => ReceiptReason::BadSignature,
            Some(child) => match check_attested(&ls, subj, step, child, trusted) {
                Ok(()) => return Ok(()),
                Err(r) => r,
            },
        };
        first_reason.get_or_insert(reason);
    }
    Err(match first_reason {
        None => LawError::ReceiptRequired {
            step: step.to_string(),
        },
        Some(reason) => LawError::ReceiptRefused {
            step: step.to_string(),
            reason,
        },
    })
}

/// The one value of predicate `name` on `subj`; `None` when absent or ambiguous.
fn single<'a>(ls: &'a [Fact], subj: &str, name: &str) -> Option<&'a str> {
    match objects_of(ls, subj, &pred(name)).as_slice() {
        [x] => Some(*x),
        _ => None,
    }
}

fn check_attested(
    ls: &[Fact],
    subj: &str,
    step: &str,
    child: &str,
    trusted: &TrustedKeys,
) -> Result<(), ReceiptReason> {
    let one = |name: &str| single(ls, subj, name);
    let (Some(payload), Some(key_id), Some(signature)) = (
        one("attest_payload_sha512"),
        one("attest_key_id"),
        one("attest_signature"),
    ) else {
        return Err(ReceiptReason::Unattested);
    };
    let att = Attestation {
        payload_sha512: payload.to_string(),
        key_id: key_id.to_string(),
        signature: signature.to_string(),
    };
    let field = |name: &str| one(name).ok_or(ReceiptReason::BadSignature);
    // Optional fields: absent is `null` in the payload; ambiguous (>1) is refused.
    let opt = |name: &str| -> Result<Option<&str>, ReceiptReason> {
        match objects_of(ls, subj, &pred(name)).as_slice() {
            [] => Ok(None),
            [x] => Ok(Some(*x)),
            _ => Err(ReceiptReason::BadSignature),
        }
    };
    let added: u64 = field("added")?
        .parse()
        .map_err(|_| ReceiptReason::BadSignature)?;
    let fields = ReceiptFields {
        parent: field("parent")?,
        child,
        step,
        authority: field("authority")?,
        revision: field("revision")?,
        added,
        lease_id: opt("lease_id")?,
        plan_sha512: opt("plan_sha512")?,
        subject_sha512: opt("subject_sha512")?,
    };
    for maybe_digest in [
        Some(fields.parent),
        Some(fields.child),
        fields.plan_sha512,
        fields.subject_sha512,
    ] {
        if let Some(d) = maybe_digest
            && !is_valid_sha512_prefixed(d)
        {
            return Err(ReceiptReason::BadSignature);
        }
    }
    verify_bytes(receipt_payload(&fields).as_bytes(), &att, trusted).map_err(|e| match e {
        AttestError::UnknownKey => ReceiptReason::UntrustedKey,
        _ => ReceiptReason::BadSignature,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attest::{SigningKey, sign_receipt};
    use crate::law::Step;

    fn base() -> LawState {
        LawState::parse(
            b"<urn:a:C> <http://www.w3.org/2000/01/rdf-schema#subClassOf> <urn:a:D> .\n\
              <urn:a:x> <http://www.w3.org/1999/02/22-rdf-syntax-ns#type> <urn:a:C> .\n",
            Dialect::NTriples,
            None,
        )
        .unwrap()
    }

    #[test]
    fn re_recording_the_same_signed_receipt_is_idempotent() {
        let (child, r) = base().transition(&Step::EntailRdfs).unwrap();
        let k = SigningKey::from_seed([1; 32]);
        let mut trusted = TrustedKeys::new();
        trusted.insert(k.verifying_key());
        let att = sign_receipt(&k, &r);
        let once = record_signed(&child, &r, &att).unwrap();
        let twice = record_signed(&once, &r, &att).unwrap();
        assert_eq!(once.id(), twice.id());
        require_signed(&twice, "derive:rdfs", &trusted).unwrap();
    }

    #[test]
    fn conflicting_re_record_is_refused_and_does_not_poison_the_subject() {
        let (child, r) = base().transition(&Step::EntailRdfs).unwrap();
        let k = SigningKey::from_seed([1; 32]);
        let mut trusted = TrustedKeys::new();
        trusted.insert(k.verifying_key());
        let att = sign_receipt(&k, &r);
        let once = record_signed(&child, &r, &att).unwrap();
        let mut edited = r.clone();
        edited.added += 5;
        let refused = record_signed(&once, &edited, &att).unwrap_err();
        assert!(
            format!("{refused:?}").contains(REFUSAL_RECEIPT_RECORD_CONFLICT),
            "{refused:?}"
        );
        // The original receipt still verifies: the failed re-record left no trace.
        require_signed(&once, "derive:rdfs", &trusted).unwrap();
    }

    #[test]
    fn attesting_a_previously_unattested_record_extends_it() {
        let (child, r) = base().transition(&Step::EntailRdfs).unwrap();
        let k = SigningKey::from_seed([1; 32]);
        let mut trusted = TrustedKeys::new();
        trusted.insert(k.verifying_key());
        let plain = record(&child, &r).unwrap();
        let signed = record_signed(&plain, &r, &sign_receipt(&k, &r)).unwrap();
        require_signed(&signed, "derive:rdfs", &trusted).unwrap();
    }

    #[test]
    fn require_signed_refuses_malformed_or_mismatched_child_triples() {
        let k = SigningKey::from_seed([1; 32]);
        let mut trusted = TrustedKeys::new();
        trusted.insert(k.verifying_key());

        // Missing `child` predicate on a candidate `step` subject.
        let missing_child = LawState::parse(
            b"<urn:graphlaw:receipt:x> <urn:graphlaw:p:step> \"derive:rdfs\" .\n",
            Dialect::NTriples,
            None,
        )
        .unwrap();
        assert!(matches!(
            require_signed(&missing_child, "derive:rdfs", &trusted),
            Err(LawError::ReceiptRefused {
                reason: ReceiptReason::BadSignature,
                ..
            })
        ));

        // Ambiguous (duplicate) `child` values on a candidate `step` subject.
        let ambiguous_child = LawState::parse(
            b"<urn:graphlaw:receipt:x> <urn:graphlaw:p:step> \"derive:rdfs\" .\n\
              <urn:graphlaw:receipt:x> <urn:graphlaw:p:child> \"x\" .\n\
              <urn:graphlaw:receipt:x> <urn:graphlaw:p:child> \"y\" .\n",
            Dialect::NTriples,
            None,
        )
        .unwrap();
        assert!(matches!(
            require_signed(&ambiguous_child, "derive:rdfs", &trusted),
            Err(LawError::ReceiptRefused {
                reason: ReceiptReason::BadSignature,
                ..
            })
        ));

        // Subject IRI does not match `urn:graphlaw:receipt:<child>`.
        let mismatched_child = LawState::parse(
            b"<urn:graphlaw:receipt:x> <urn:graphlaw:p:step> \"derive:rdfs\" .\n\
              <urn:graphlaw:receipt:x> <urn:graphlaw:p:child> \"other\" .\n",
            Dialect::NTriples,
            None,
        )
        .unwrap();
        assert!(matches!(
            require_signed(&mismatched_child, "derive:rdfs", &trusted),
            Err(LawError::ReceiptRefused {
                reason: ReceiptReason::BadSignature,
                ..
            })
        ));
    }

    #[test]
    fn is_valid_sha512_prefixed_enforces_prefix_lowercase_128_hex_and_nonzero() {
        let valid = format!("sha512:{}", "a1".repeat(64));
        assert!(is_valid_sha512_prefixed(&valid));

        // All-zero digest is rejected.
        assert!(!is_valid_sha512_prefixed(&format!(
            "sha512:{}",
            "0".repeat(128)
        )));
        // Missing or wrong prefix.
        assert!(!is_valid_sha512_prefixed(&"a1".repeat(64)));
        assert!(!is_valid_sha512_prefixed(&format!(
            "sha256:{}",
            "a1".repeat(64)
        )));
        // Wrong length (64, 127, 129).
        assert!(!is_valid_sha512_prefixed(&format!(
            "sha512:{}",
            "a1".repeat(32)
        )));
        assert!(!is_valid_sha512_prefixed(&format!(
            "sha512:{}",
            "a".repeat(127)
        )));
        assert!(!is_valid_sha512_prefixed(&format!(
            "sha512:{}",
            "a".repeat(129)
        )));
        // Uppercase or non-hex rejected.
        assert!(!is_valid_sha512_prefixed(&format!(
            "sha512:{}",
            "A".repeat(128)
        )));
        assert!(!is_valid_sha512_prefixed(&format!(
            "sha512:{}",
            "g".repeat(128)
        )));
    }

    fn receipt_state_with_signed_triples(receipt: &Receipt, key: &SigningKey) -> LawState {
        let att = sign_receipt(key, receipt);
        let subj = subject(&receipt.child);
        let mut pairs = vec![
            ("parent", receipt.parent.clone()),
            ("child", receipt.child.clone()),
            ("step", receipt.step.to_string()),
            ("authority", receipt.authority.authority.to_string()),
            ("revision", receipt.authority.revision.to_string()),
            ("added", receipt.added.to_string()),
            ("attest_payload_sha512", att.payload_sha512),
            ("attest_key_id", att.key_id),
            ("attest_signature", att.signature),
        ];
        if let Some(d) = &receipt.plan_sha512 {
            pairs.push(("plan_sha512", d.clone()));
        }
        if let Some(d) = &receipt.subject_sha512 {
            pairs.push(("subject_sha512", d.clone()));
        }
        let mut nt = String::new();
        for (p, o) in pairs {
            nt.push_str(&format!("<{subj}> <{}> {} .\n", pred(p), lit(&o)));
        }
        LawState::parse(nt.as_bytes(), Dialect::NTriples, None).unwrap()
    }

    #[test]
    fn canonical_sha512_receipt_digests_are_accepted_by_record_and_require_signed() {
        let (child, mut r) = base().transition(&Step::EntailRdfs).unwrap();
        let valid_plan = format!("sha512:{}", "b2".repeat(64));
        let valid_subject = format!("sha512:{}", "c3".repeat(64));
        r.plan_sha512 = Some(valid_plan);
        r.subject_sha512 = Some(valid_subject);

        let plain = record(&child, &r).unwrap();
        require(&plain, r.step).unwrap();

        let k = SigningKey::from_seed([7; 32]);
        let mut trusted = TrustedKeys::new();
        trusted.insert(k.verifying_key());
        let att = sign_receipt(&k, &r);
        let signed = record_signed(&child, &r, &att).unwrap();
        require_signed(&signed, r.step, &trusted).unwrap();
    }

    #[test]
    fn red_witness_record_and_require_signed_refuse_invalid_digests() {
        let (child, base_receipt) = base().transition(&Step::EntailRdfs).unwrap();
        let k = SigningKey::from_seed([7; 32]);
        let mut trusted = TrustedKeys::new();
        trusted.insert(k.verifying_key());

        let invalid_digests = [
            ("truncated", format!("sha512:{}", "a1".repeat(32))),
            ("uppercase", format!("sha512:{}", "A1".repeat(64))),
            ("all-zero", format!("sha512:{}", "0".repeat(128))),
        ];

        for (label, bad_digest) in invalid_digests {
            for field in ["parent", "child", "plan_sha512", "subject_sha512"] {
                let mut r = base_receipt.clone();
                match field {
                    "parent" => r.parent = bad_digest.clone(),
                    "child" => r.child = bad_digest.clone(),
                    "plan_sha512" => r.plan_sha512 = Some(bad_digest.clone()),
                    "subject_sha512" => r.subject_sha512 = Some(bad_digest.clone()),
                    _ => unreachable!(),
                }

                // `record` refuses invalid digests with RECEIPT-DIGEST-INVALID.
                match record(&child, &r) {
                    Err(LawError::Refused(rf)) => {
                        assert_eq!(rf.kind, RefusalKind::Unsupported, "{label}/{field}: {rf}");
                        let msg = rf.to_string();
                        assert!(
                            msg.contains(REFUSAL_RECEIPT_DIGEST_INVALID) && msg.contains(field),
                            "{label}/{field}: {msg}"
                        );
                    }
                    other => panic!("record accepted {label} {field}: {other:?}"),
                }

                // `record_signed` also refuses invalid digests.
                let att = sign_receipt(&k, &r);
                match record_signed(&child, &r, &att) {
                    Err(LawError::Refused(rf)) => {
                        assert!(
                            rf.to_string().contains(REFUSAL_RECEIPT_DIGEST_INVALID),
                            "{label}/{field}: {rf}"
                        );
                    }
                    other => panic!("record_signed accepted {label} {field}: {other:?}"),
                }

                // Even if validly signed triples are injected directly into a state
                // bypassing `record_signed`, `require_signed` refuses them.
                let forged_state = receipt_state_with_signed_triples(&r, &k);
                assert!(
                    matches!(
                        require_signed(&forged_state, r.step, &trusted),
                        Err(LawError::ReceiptRefused {
                            reason: ReceiptReason::BadSignature,
                            ..
                        })
                    ),
                    "require_signed accepted {label} {field}"
                );
            }
        }
    }

    fn receipt_state_with_plain_triples(receipt: &Receipt) -> LawState {
        let subj = subject(&receipt.child);
        let mut pairs = vec![
            ("parent", receipt.parent.clone()),
            ("child", receipt.child.clone()),
            ("step", receipt.step.to_string()),
        ];
        if let Some(d) = &receipt.plan_sha512 {
            pairs.push(("plan_sha512", d.clone()));
        }
        if let Some(d) = &receipt.subject_sha512 {
            pairs.push(("subject_sha512", d.clone()));
        }
        let mut nt = String::new();
        for (p, o) in pairs {
            nt.push_str(&format!("<{subj}> <{}> {} .\n", pred(p), lit(&o)));
        }
        LawState::parse(nt.as_bytes(), Dialect::NTriples, None).unwrap()
    }

    #[test]
    fn red_witness_require_refuses_invalid_digest_triples() {
        let (_, mut base_receipt) = base().transition(&Step::EntailRdfs).unwrap();
        base_receipt.plan_sha512 = Some(format!("sha512:{}", "b2".repeat(64)));
        base_receipt.subject_sha512 = Some(format!("sha512:{}", "c3".repeat(64)));

        // Paired positive control: valid canonical sha512 triples pass `require`.
        let valid_state = receipt_state_with_plain_triples(&base_receipt);
        require(&valid_state, base_receipt.step).unwrap();

        let invalid_digests = [
            ("truncated", format!("sha512:{}", "a1".repeat(32))),
            ("uppercase", format!("sha512:{}", "A1".repeat(64))),
            ("all-zero", format!("sha512:{}", "0".repeat(128))),
        ];

        for (label, bad_digest) in invalid_digests {
            for field in ["parent", "child", "plan_sha512", "subject_sha512"] {
                let mut r = base_receipt.clone();
                match field {
                    "parent" => r.parent = bad_digest.clone(),
                    "child" => r.child = bad_digest.clone(),
                    "plan_sha512" => r.plan_sha512 = Some(bad_digest.clone()),
                    "subject_sha512" => r.subject_sha512 = Some(bad_digest.clone()),
                    _ => unreachable!(),
                }
                let bad_state = receipt_state_with_plain_triples(&r);
                assert!(
                    matches!(
                        require(&bad_state, r.step),
                        Err(LawError::ReceiptRequired { .. })
                    ),
                    "require accepted {label} {field}"
                );
            }
        }
    }

    #[test]
    fn red_witness_require_refuses_duplicate_conflicting_triples() {
        let (_, mut r) = base().transition(&Step::EntailRdfs).unwrap();
        r.plan_sha512 = Some(format!("sha512:{}", "b2".repeat(64)));
        r.subject_sha512 = Some(format!("sha512:{}", "c3".repeat(64)));
        let valid_state = receipt_state_with_plain_triples(&r);
        require(&valid_state, r.step).unwrap();

        let subj = subject(&r.child);
        let alt_digest = format!("sha512:{}", "d4".repeat(64));
        let conflicting_extras = [
            ("step", "derive:owl-rl"),
            ("parent", alt_digest.as_str()),
            ("child", alt_digest.as_str()),
            ("plan_sha512", alt_digest.as_str()),
            ("subject_sha512", alt_digest.as_str()),
        ];

        let base_nt = String::from_utf8(
            purrdf::serialize_dataset(
                valid_state.dataset().as_ref(),
                "application/n-quads",
                purrdf::SerializeGraph::Dataset,
            )
            .unwrap(),
        )
        .unwrap();

        for (field, extra_val) in conflicting_extras {
            let poisoned_nt = format!("{base_nt}<{subj}> <{}> {} .\n", pred(field), lit(extra_val));
            let poisoned = LawState::parse(poisoned_nt.as_bytes(), Dialect::NTriples, None).unwrap();
            assert!(
                matches!(
                    require(&poisoned, r.step),
                    Err(LawError::ReceiptRequired { .. })
                ),
                "require accepted duplicate conflicting `{field}`"
            );
        }

        // Missing `parent` predicate is also refused.
        let missing_parent_nt = format!(
            "<{subj}> <{}> {} .\n<{subj}> <{}> {} .\n",
            pred("step"),
            lit(r.step),
            pred("child"),
            lit(&r.child),
        );
        let missing_parent =
            LawState::parse(missing_parent_nt.as_bytes(), Dialect::NTriples, None).unwrap();
        assert!(matches!(
            require(&missing_parent, r.step),
            Err(LawError::ReceiptRequired { .. })
        ));
    }

    #[test]
    fn conflicting_unattested_re_record_is_refused_and_does_not_poison_subject() {
        let (child, r) = base().transition(&Step::EntailRdfs).unwrap();
        let once = record(&child, &r).unwrap();
        let twice = record(&once, &r).unwrap();
        assert_eq!(once.id(), twice.id());
        require(&twice, r.step).unwrap();

        let mut edited = r.clone();
        edited.added += 5;
        let refused = record(&once, &edited).unwrap_err();
        assert!(
            format!("{refused:?}").contains(REFUSAL_RECEIPT_RECORD_CONFLICT),
            "{refused:?}"
        );
        // The original receipt still verifies: the failed re-record left no trace.
        require(&once, r.step).unwrap();
    }
}
