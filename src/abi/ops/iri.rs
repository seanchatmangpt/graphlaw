//! ABI op `iri`: the purrdf-iri value space (RFC 3986/3987 parse, normalize,
//! resolve; CURIE expand/compact; host/IDNA decomposition; BCP 47 folding).
//!
//! Request: `{"op":"iri","action":<action>,"inputs":[<string>,...],
//! "base"?:<string>,"prefixes"?:{<prefix>:<namespace>}}`.
//! Actions: `parse`, `normalize`, `resolve` (needs `base`), `expand` and
//! `compact` (need `prefixes`), `host`, `langtag`.
//!
//! A malformed *item* is a per-item answer `{"ok":false,"code":<stable
//! purrdf-iri diagnostic code>,"message":..}` so one bad input does not hide
//! the rest of the batch. A malformed *request* or an exceeded cap is a typed
//! refusal (`Unsupported` / `ResourceLimit`). Pure computation: no I/O, no
//! clock, no threads, so wasm32-wasip1 needs no gating.

use purrdf::iri::{self as piri, PrefixMap};
use serde_json::{Map, Value, json};

use super::super::{Res, bad, check_limit, opt_str_strict, str_field};

/// Maximum number of inputs in one batch.
pub const MAX_IRI_INPUTS: usize = 10_000;
/// Maximum bytes of a single input string, of `base`, or of a prefix/namespace.
pub const MAX_IRI_ITEM_BYTES: usize = 8 * 1024;
/// Maximum total input bytes (inputs + base + prefix map) in one request.
pub const MAX_IRI_TOTAL_BYTES: usize = 1024 * 1024;
/// Maximum number of bindings in the supplied prefix map.
pub const MAX_IRI_PREFIXES: usize = 1_000;
/// Maximum serialized bytes of the `results` array.
pub const MAX_IRI_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

fn item_err(code: &str, message: impl std::fmt::Display) -> Value {
    json!({"ok": false, "code": code, "message": message.to_string()})
}

fn iri_err(e: &piri::IriError) -> Value {
    item_err(e.diagnostic_code(), e)
}

fn components(i: &piri::Iri) -> Value {
    json!({
        "iri": i.as_str(),
        "scheme": i.scheme(),
        "authority": i.authority(),
        "path": i.path(),
        "query": i.query(),
        "fragment": i.fragment(),
    })
}

fn with_ok(mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        o.insert("ok".into(), json!(true));
    }
    v
}

/// Split an authority into (userinfo, host, port). The host of `[v6]:80` is
/// the bracket interior.
fn split_authority(a: &str) -> (Option<&str>, &str, Option<&str>) {
    let (userinfo, hostport) = match a.rfind('@') {
        Some(i) => (Some(&a[..i]), &a[i + 1..]),
        None => (None, a),
    };
    if let Some(rest) = hostport.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let port = rest[end + 1..].strip_prefix(':');
            return (userinfo, &rest[..end], port);
        }
        return (userinfo, hostport, None);
    }
    match hostport.rfind(':') {
        Some(i) => (userinfo, &hostport[..i], Some(&hostport[i + 1..])),
        None => (userinfo, hostport, None),
    }
}

fn host_item(input: &str) -> Value {
    // Accept a full IRI (host taken from its authority) or a bare host.
    let authority_src;
    let (userinfo, host, port) = match piri::parse(input) {
        Ok(i) if i.authority().is_some() => {
            authority_src = i.authority().unwrap_or("").to_owned();
            let (u, h, p) = split_authority(&authority_src);
            (u.map(str::to_owned), h.to_owned(), p.map(str::to_owned))
        }
        _ => (None, input.to_owned(), None),
    };
    let kind = if piri::host::is_ipv4_address(&host) {
        "ipv4"
    } else if piri::host::is_ipv6_address(&host) {
        "ipv6"
    } else if piri::host::is_reg_name(&host, piri::host::Mode::Iri) {
        "reg-name"
    } else {
        "invalid"
    };
    let is_name = kind == "reg-name";
    if kind == "invalid" {
        return json!({
            "ok": false,
            "code": "host-invalid",
            "message": format!("invalid host `{host}`"),
            "userinfo": userinfo,
            "host": host,
            "port": port,
            "host_kind": kind,
            "is_hostname": false,
            "is_idn_hostname": false,
            "ascii": null,
            "mapped": null,
        });
    }
    json!({
        "ok": true,
        "userinfo": userinfo,
        "host": host,
        "port": port,
        "host_kind": kind,
        "is_hostname": is_name && piri::idna::is_hostname(&host),
        "is_idn_hostname": is_name && piri::idna::is_idn_hostname(&host),
        "ascii": if is_name { piri::idna::to_ascii_mapped(&host) } else { None },
        "mapped": if is_name { Some(piri::idna::map(&host)) } else { None },
    })
}

fn langtag_item(input: &str) -> Value {
    match piri::langtag::parse(input) {
        Ok(t) => json!({
            "ok": true,
            "well_formed": true,
            "canonical": t.canonical_case(),
            "identity": piri::langtag::identity_fold(input),
            "primary_language": t.primary_language(),
            "script": t.script(),
            "region": t.region(),
            "variants": t.variants().collect::<Vec<_>>(),
            "private_use": t.private_use(),
        }),
        Err(e) => json!({
            "ok": false,
            "well_formed": false,
            "code": "langtag-malformed",
            "message": e.to_string(),
        }),
    }
}

fn prefix_map(v: &Value) -> Res<PrefixMap> {
    let obj = v
        .get("prefixes")
        .and_then(Value::as_object)
        .ok_or_else(|| bad("action requires object field `prefixes`"))?;
    check_limit("iri_prefixes", obj.len(), MAX_IRI_PREFIXES)?;
    let mut map = PrefixMap::new();
    for (p, ns) in obj {
        let ns = ns
            .as_str()
            .ok_or_else(|| bad(format!("prefix `{p}` namespace must be a string")))?;
        check_limit("iri_item_bytes", p.len(), MAX_IRI_ITEM_BYTES)?;
        check_limit("iri_item_bytes", ns.len(), MAX_IRI_ITEM_BYTES)?;
        map.insert(p.clone(), ns);
    }
    Ok(map)
}

pub(in crate::abi) fn op_iri(v: &Value) -> Res<Value> {
    let action = str_field(v, "action")?;
    let inputs = v
        .get("inputs")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("missing array field `inputs`"))?;
    check_limit("iri_inputs", inputs.len(), MAX_IRI_INPUTS)?;
    let mut strs: Vec<&str> = Vec::with_capacity(inputs.len());
    let mut total = 0usize;
    for (i, x) in inputs.iter().enumerate() {
        let s = x
            .as_str()
            .ok_or_else(|| bad(format!("`inputs[{i}]` must be a string")))?;
        check_limit("iri_item_bytes", s.len(), MAX_IRI_ITEM_BYTES)?;
        total = total.saturating_add(s.len());
        strs.push(s);
    }
    let base = opt_str_strict(v, "base")?;
    if let Some(b) = base {
        check_limit("iri_item_bytes", b.len(), MAX_IRI_ITEM_BYTES)?;
        total = total.saturating_add(b.len());
    }
    if let Some(p) = v.get("prefixes").and_then(Value::as_object) {
        for (k, n) in p {
            total = total.saturating_add(k.len() + n.as_str().map_or(0, str::len));
        }
    }
    check_limit("iri_total_bytes", total, MAX_IRI_TOTAL_BYTES)?;

    let results: Vec<Value> = match action {
        "parse" => strs
            .iter()
            .map(|s| match piri::parse(s) {
                Ok(i) => with_ok(components(&i)),
                Err(e) => iri_err(&e),
            })
            .collect(),
        "normalize" => strs
            .iter()
            .map(|s| match piri::parse(s) {
                Ok(i) => {
                    let n = i.normalize();
                    json!({"ok": true, "iri": n.as_str(), "uri": n.to_uri().as_str()})
                }
                Err(e) => iri_err(&e),
            })
            .collect(),
        "resolve" => {
            let base_text = base.ok_or_else(|| bad("action `resolve` requires string `base`"))?;
            match piri::parse(base_text) {
                Err(e) => {
                    return Err(bad(format!(
                        "`base` is not an IRI: {}: {e}",
                        e.diagnostic_code()
                    )));
                }
                Ok(b) => strs
                    .iter()
                    .map(|s| match b.resolve(s) {
                        Ok(r) => json!({"ok": true, "iri": r.as_str()}),
                        Err(e) => iri_err(&e),
                    })
                    .collect(),
            }
        }
        "expand" => {
            let pm = prefix_map(v)?;
            strs.iter()
                .map(|s| match piri::expand_curie(s, &pm) {
                    Some(iri) => json!({"ok": true, "expanded": true, "iri": iri}),
                    None => json!({"ok": true, "expanded": false, "iri": s}),
                })
                .collect()
        }
        "compact" => {
            let pm = prefix_map(v)?;
            strs.iter()
                .map(|s| match piri::contract(s, &pm) {
                    Some(c) => json!({"ok": true, "compacted": true, "curie": c}),
                    None => json!({"ok": true, "compacted": false, "curie": s}),
                })
                .collect()
        }
        "host" => strs.iter().map(|s| host_item(s)).collect(),
        "langtag" => strs.iter().map(|s| langtag_item(s)).collect(),
        other => return Err(bad(format!("unknown iri action `{other}`"))),
    };

    let mut out = Map::new();
    out.insert("action".into(), json!(action));
    out.insert("count".into(), json!(results.len()));
    let out_bytes: usize = results.iter().map(|r| r.to_string().len()).sum();
    check_limit("iri_output_bytes", out_bytes, MAX_IRI_OUTPUT_BYTES)?;
    out.insert("results".into(), Value::Array(results));
    Ok(Value::Object(out))
}
