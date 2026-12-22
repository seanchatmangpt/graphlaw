//! Consolidated surface, manifest, and resource-limit court (feature `abi`).
//!
//! Merged from:
//! - `tests/capabilities_digest.rs` (registry & surface digest recomputation)
//! - `tests/mcp_manifest.rs` (MCP manifest byte identity, schema & negative controls)
//! - `tests/resource_limits.rs` (G5 typed `ResourceLimit` enforcement)
#![cfg(feature = "abi")]

use std::path::PathBuf;

fn registry_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("registry")
}

fn read_registry(name: &str) -> String {
    let p = registry_dir().join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("cannot read {}: {e}", p.display()))
}

mod capabilities_digest {
    use super::read_registry;
    use graphlaw::abi::call_json;
    use graphlaw::registry;
    use serde_json::{Value, json};

    /// Canonical JSON per the registry contract: sorted keys, compact, RFC 8259 minimal escapes,
    /// raw UTF-8, integers decimal.
    fn canonical(v: &Value) -> String {
        match v {
            Value::Null => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => {
                assert!(
                    n.is_i64() || n.is_u64(),
                    "floats are not admitted in canonical JSON"
                );
                n.to_string()
            }
            Value::String(s) => {
                let mut o = String::from("\"");
                for c in s.chars() {
                    match c {
                        '"' => o.push_str("\\\""),
                        '\\' => o.push_str("\\\\"),
                        '\u{08}' => o.push_str("\\b"),
                        '\t' => o.push_str("\\t"),
                        '\n' => o.push_str("\\n"),
                        '\u{0c}' => o.push_str("\\f"),
                        '\r' => o.push_str("\\r"),
                        c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
                        c => o.push(c),
                    }
                }
                o.push('"');
                o
            }
            Value::Array(a) => format!(
                "[{}]",
                a.iter().map(canonical).collect::<Vec<_>>().join(",")
            ),
            Value::Object(m) => {
                let mut keys: Vec<&String> = m.keys().collect();
                keys.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
                let parts: Vec<String> = keys
                    .into_iter()
                    .map(|k| {
                        format!(
                            "{}:{}",
                            canonical(&Value::String(k.clone())),
                            canonical(&m[k])
                        )
                    })
                    .collect();
                format!("{{{}}}", parts.join(","))
            }
        }
    }

    fn sha512(v: &Value) -> String {
        format!(
            "sha512:{}",
            graphlaw::canon::sha512_hex(canonical(v).as_bytes())
        )
    }

    fn surface_of(caps: &Value) -> Value {
        json!({
            "abi_version": caps["abi_version"],
            "ops": caps["ops"],
            "other_dialects": caps["other_dialects"],
            "rdf_dialects": caps["rdf_dialects"],
        })
    }

    fn live() -> Value {
        let caps = call_json(&json!({"op": "capabilities"}));
        assert_eq!(caps["ok"], json!(true), "capabilities refused: {caps}");
        caps
    }

    fn registry_doc() -> Value {
        serde_json::from_str(&read_registry("capability-registry.json"))
            .expect("registry JSON parses")
    }

    #[test]
    fn positive_control_capabilities_carries_registry_fields_equal_to_registry() {
        let caps = live();
        assert_eq!(
            caps["registry_schema"],
            json!("graphlaw.capability-registry/1")
        );
        let reg = registry::registry_sha512().to_string();
        let surf = registry::surface_sha512().to_string();
        assert_eq!(caps["registry_sha512"], json!(reg));
        assert_eq!(caps["surface_sha512"], json!(surf));
        assert!(
            reg.starts_with("sha512:") && reg.len() == 7 + 128,
            "bad registry digest {reg}"
        );
        assert!(
            surf.starts_with("sha512:") && surf.len() == 7 + 128,
            "bad surface digest {surf}"
        );
    }

    #[test]
    fn surface_digest_recomputed_independently_from_live_response_matches() {
        let caps = live();
        let recomputed = sha512(&surface_of(&caps));
        assert_eq!(recomputed, registry::surface_sha512().to_string());
        assert_eq!(json!(recomputed), caps["surface_sha512"]);
    }

    #[test]
    fn emitted_registry_digests_recompute_and_match_live() {
        let caps = live();
        let mut reg = registry_doc();
        assert_eq!(reg["surface_sha512"], caps["surface_sha512"]);
        assert_eq!(reg["registry_sha512"], caps["registry_sha512"]);
        let names = |key: &str| {
            Value::Array(
                reg[key]
                    .as_array()
                    .unwrap_or_else(|| panic!("registry `{key}` is an array"))
                    .iter()
                    .map(|row| row["name"].clone())
                    .collect(),
            )
        };
        let surface = json!({
            "abi_version": reg["abi_version"],
            "ops": names("ops"),
            "other_dialects": names("other_dialects"),
            "rdf_dialects": names("rdf_dialects"),
        });
        assert_eq!(
            surface,
            surface_of(&caps),
            "registry names differ from live surface"
        );
        assert_eq!(sha512(&surface), reg["surface_sha512"].as_str().unwrap());
        let claimed = reg
            .as_object_mut()
            .unwrap()
            .remove("registry_sha512")
            .unwrap();
        assert_eq!(
            json!(sha512(&reg)),
            claimed,
            "registry_sha512 is not the digest of the canonical document"
        );
    }

    #[test]
    fn existing_capabilities_fields_are_unchanged() {
        let caps = live();
        assert_eq!(caps["abi"], json!(1));
        assert_eq!(caps["abi_version"], json!(1));
        assert_eq!(caps["crate"], json!(env!("CARGO_PKG_VERSION")));
        let auth: Vec<&str> = caps["authorities"]
            .as_array()
            .expect("authorities array")
            .iter()
            .map(|a| a["capability"].as_str().expect("capability name"))
            .collect();
        let expected: Vec<&str> = graphlaw::BACKEND_AUTHORITIES
            .iter()
            .map(|a| a.capability)
            .collect();
        assert_eq!(auth, expected);
        assert_eq!(
            caps["rdf_dialects"],
            json!([
                "turtle",
                "trig",
                "ntriples",
                "nquads",
                "rdfxml",
                "jsonld",
                "yamlld",
                "trix",
                "hextuples"
            ])
        );
        assert_eq!(
            caps["other_dialects"],
            json!(["n3", "sparql", "sql", "shexc", "shexj"])
        );
        assert_eq!(caps["ops"].as_array().unwrap().len(), 39);
    }

    #[test]
    fn negative_mutating_an_op_name_changes_surface_and_registry_digests() {
        let caps = live();
        let base_surface = sha512(&surface_of(&caps));
        assert_eq!(base_surface, registry::surface_sha512().to_string());

        let mut mutated_caps = caps.clone();
        mutated_caps["ops"][2] = json!("parse_mutated");
        let mutated_surface = sha512(&surface_of(&mutated_caps));
        assert_ne!(mutated_surface, base_surface);

        let mut reg = registry_doc();
        reg.as_object_mut().unwrap().remove("registry_sha512");
        let base_reg = sha512(&reg);
        assert_eq!(json!(base_reg), caps["registry_sha512"]);
        reg["ops"][2]["name"] = json!("parse_mutated");
        reg["surface_sha512"] = json!(mutated_surface);
        assert_ne!(sha512(&reg), base_reg);
    }

    #[test]
    fn negative_reordering_ops_changes_surface_digest() {
        let caps = live();
        let base = sha512(&surface_of(&caps));
        let mut swapped = caps.clone();
        let ops = swapped["ops"].as_array_mut().unwrap();
        ops.swap(0, 1);
        assert_ne!(sha512(&surface_of(&swapped)), base);
    }
}

mod mcp_manifest {
    use super::read_registry;
    use std::path::PathBuf;
    use std::process::Command;

    use serde_json::{Value, json};

    fn emit(flag: &str) -> String {
        let exe = env!("CARGO_BIN_EXE_graphlaw-registry");
        let out = Command::new(exe).arg(flag).output().expect("emitter runs");
        assert!(
            out.status.success(),
            "graphlaw-registry {flag} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).expect("emitter output is UTF-8")
    }

    /// Independent pretty-form derivation (sorted keys, 2-space indent) used to
    /// prove the committed bytes are the canonical pretty serialization.
    fn pretty(v: &Value, depth: usize, out: &mut String) {
        let pad = |n: usize| "  ".repeat(n);
        match v {
            Value::Object(m) if !m.is_empty() => {
                let mut keys: Vec<&String> = m.keys().collect();
                keys.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
                out.push_str("{\n");
                for (i, k) in keys.iter().enumerate() {
                    out.push_str(&pad(depth + 1));
                    out.push_str(&serde_json::to_string(k).unwrap());
                    out.push_str(": ");
                    pretty(&m[*k], depth + 1, out);
                    if i + 1 < keys.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                out.push_str(&pad(depth));
                out.push('}');
            }
            Value::Array(a) if !a.is_empty() => {
                out.push_str("[\n");
                for (i, x) in a.iter().enumerate() {
                    out.push_str(&pad(depth + 1));
                    pretty(x, depth + 1, out);
                    if i + 1 < a.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                out.push_str(&pad(depth));
                out.push(']');
            }
            other => out.push_str(&serde_json::to_string(other).unwrap()),
        }
    }

    /// File laws shared with the registry JSON: ASCII-only, LF, single trailing
    /// newline, sorted-key 2-space pretty form, float-free.
    fn file_laws(text: &str) {
        assert!(text.is_ascii(), "manifest must be ASCII-only");
        assert!(!text.contains('\r'), "manifest must use LF");
        assert!(
            text.ends_with("}\n") && !text.ends_with("\n\n"),
            "single trailing newline"
        );
        let doc: Value = serde_json::from_str(text).expect("manifest parses");
        let mut expect = String::new();
        pretty(&doc, 0, &mut expect);
        expect.push('\n');
        assert_eq!(
            text, expect,
            "manifest is not sorted-key 2-space pretty form"
        );
        fn no_floats(v: &Value) {
            match v {
                Value::Number(n) => assert!(n.is_i64() || n.is_u64(), "float in manifest: {n}"),
                Value::Array(a) => a.iter().for_each(no_floats),
                Value::Object(m) => m.values().for_each(no_floats),
                _ => {}
            }
        }
        no_floats(&doc);
    }

    fn expected_type_schema(ty: &str) -> Value {
        match ty {
            "string" | "term" => json!({ "type": "string" }),
            "integer" => json!({ "type": "integer" }),
            "boolean" => json!({ "type": "boolean" }),
            "object" | "data_spec" => json!({ "type": "object" }),
            "any" => json!({}),
            "json_or_string" => json!({ "oneOf": [{ "type": "string" }, { "type": "object" }] }),
            "list<string>" | "list<term>" => {
                json!({ "type": "array", "items": { "type": "string" } })
            }
            "list<object>" => json!({ "type": "array", "items": { "type": "object" } }),
            "list<any>" => json!({ "type": "array", "items": {} }),
            "list<list<string>>" | "list<list<term>>" => {
                json!({ "type": "array", "items": { "type": "array", "items": { "type": "string" } } })
            }
            other => panic!("court: type `{other}` outside the closed registry vocabulary"),
        }
    }

    fn expected_property(field: &Value) -> Value {
        let name = field["name"]
            .as_str()
            .unwrap_or_else(|| panic!("registry field row lacks string name: {field}"));
        let mut schema = expected_type_schema(
            field["type"]
                .as_str()
                .unwrap_or_else(|| panic!("registry field `{name}` lacks string type: {field}")),
        );
        let nullable = match field.get("nullable") {
            None => false,
            Some(v) => v.as_bool().unwrap_or_else(|| {
                panic!("registry field `{name}` nullable is not a bool: {field}")
            }),
        };
        if nullable {
            let t = schema
                .as_object_mut()
                .expect("type schema is an object")
                .remove("type")
                .unwrap_or_else(|| panic!("nullable field `{name}` has no type-keyed schema"));
            schema["type"] = json!([t, "null"]);
        }
        if let Some(values) = field["enum"].as_array() {
            schema["enum"] = json!(values);
        }
        if !field["default"].is_null() {
            schema["default"] = field["default"].clone();
        }
        schema
    }

    fn type_vocabulary() -> Vec<String> {
        let schema: Value = serde_json::from_str(&read_registry("capability-registry.schema.json"))
            .expect("registry schema parses");
        schema["$defs"]["field_type"]["enum"]
            .as_array()
            .expect("schema field_type enum")
            .iter()
            .map(|v| v.as_str().expect("type name string").to_string())
            .collect()
    }

    fn wire_name_ok(name: &str) -> bool {
        !name.is_empty()
            && name.len() <= 64
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }

    fn content_laws(manifest: &Value, registry: &Value) {
        assert_eq!(
            manifest["schema"],
            json!("graphlaw.mcp-manifest/1"),
            "schema const"
        );
        assert_eq!(
            manifest["schema"],
            json!(graphlaw::registry::MCP_MANIFEST_SCHEMA),
            "schema const matches the lib constant"
        );
        assert_eq!(manifest["protocolVersion"], json!("2025-06-18"));
        assert_eq!(manifest["serverInfo"]["name"], json!("graphlaw"));
        assert_eq!(
            manifest["serverInfo"]["version"], registry["graphlaw_version"],
            "serverInfo.version tracks the registry graphlaw_version"
        );
        assert_eq!(
            manifest["capabilities"],
            json!({ "tools": { "listChanged": false } })
        );

        let tools = manifest["tools"].as_array().expect("tools array");
        let ops = registry["ops"].as_array().expect("registry ops");
        assert_eq!(tools.len(), 39, "exactly 39 tools");
        assert_eq!(tools.len(), ops.len(), "one tool per registry op");
        let names: Vec<&str> = tools
            .iter()
            .map(|t| t["name"].as_str().expect("tool name string"))
            .collect();
        let op_names: Vec<&str> = ops
            .iter()
            .map(|o| o["name"].as_str().expect("op name string"))
            .collect();
        assert_eq!(
            names, op_names,
            "tool names equal registry op names in order"
        );
        for name in &names {
            assert!(
                wire_name_ok(name),
                "tool `{name}` violates the wire-name law"
            );
        }

        for (tool, op) in tools.iter().zip(ops.iter()) {
            let name = tool["name"].as_str().expect("tool name");
            assert_eq!(
                tool["description"], op["summary"],
                "{name}: description is the registry summary"
            );
            let schema = &tool["inputSchema"];
            assert_eq!(schema["type"], json!("object"), "{name}: inputSchema type");
            let fields = op["request"]["fields"].as_array().expect("request fields");
            let properties = schema["properties"].as_object().expect("properties object");
            assert_eq!(
                properties.len(),
                fields.len(),
                "{name}: one property per request field"
            );
            let required: Vec<String> = schema["required"]
                .as_array()
                .expect("required array")
                .iter()
                .map(|v| v.as_str().expect("required entry string").to_string())
                .collect();
            let want_required: Vec<&str> = fields
                .iter()
                .filter(|f| f["required"] == json!(true))
                .map(|f| f["name"].as_str().expect("field name"))
                .collect();
            assert_eq!(required, want_required, "{name}: required fields in order");
            for field in fields {
                let fname = field["name"].as_str().expect("field name");
                let property = properties
                    .get(fname)
                    .unwrap_or_else(|| panic!("{name}.{fname}: property missing"));
                assert_eq!(
                    property,
                    &expected_property(field),
                    "{name}.{fname}: property schema"
                );
                let has_null = property["type"]
                    .as_array()
                    .is_some_and(|a| a.contains(&json!("null")));
                assert_eq!(
                    has_null,
                    field["nullable"] == json!(true),
                    "{name}.{fname}: nullable <=> \"null\" in the type array"
                );
                assert_eq!(
                    property.get("enum").is_some(),
                    field["enum"].is_array(),
                    "{name}.{fname}: enum <=> registry enum_values"
                );
                assert_eq!(
                    property.get("default").is_some(),
                    !field["default"].is_null(),
                    "{name}.{fname}: default <=> registry default"
                );
            }
        }
    }

    struct Scratch {
        path: PathBuf,
    }

    impl Scratch {
        fn new(tag: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("gl2814-mcp-{}-{tag}", std::process::id()));
            std::fs::create_dir_all(&path).expect("scratch dir created");
            Scratch { path }
        }

        fn write(&self, name: &str, body: &str) -> PathBuf {
            let p = self.path.join(name);
            std::fs::write(&p, body).expect("scratch file written");
            p
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn trip_or_fail(description: &str, f: impl FnOnce() + std::panic::UnwindSafe) {
        let result = std::panic::catch_unwind(f);
        assert!(result.is_err(), "mutant must trip the law: {description}");
    }

    #[test]
    fn committed_bytes_equal_emission() {
        assert_eq!(read_registry("mcp-manifest.json"), emit("--print-mcp"));
    }

    #[test]
    fn check_flag_accepts_committed_tree() {
        let exe = env!("CARGO_BIN_EXE_graphlaw-registry");
        let out = Command::new(exe)
            .arg("--check")
            .output()
            .expect("emitter runs");
        assert!(
            out.status.success(),
            "--check failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("ok      mcp-manifest.json"));
    }

    #[test]
    fn manifest_laws() {
        let text = read_registry("mcp-manifest.json");
        file_laws(&text);
        let manifest: Value = serde_json::from_str(&text).expect("manifest parses");
        let registry: Value =
            serde_json::from_str(&emit("--print-json")).expect("registry json parses");
        content_laws(&manifest, &registry);

        let vocab = type_vocabulary();
        assert_eq!(vocab.len(), 14, "closed type vocabulary size");
        for ty in &vocab {
            let _ = expected_type_schema(ty);
        }
        for tool in manifest["tools"].as_array().unwrap() {
            assert!(wire_name_ok(tool["name"].as_str().unwrap()));
        }
    }

    fn dispatch_arms() -> Vec<String> {
        let src = include_str!("../src/abi.rs");
        let start = src
            .find("fn dispatch(")
            .expect("fn dispatch present in src/abi.rs");
        let body = &src[start..];
        let end = body
            .find("unknown op")
            .expect("dispatch fallthrough `unknown op` present");
        let mut arms = Vec::new();
        for line in body[..end].lines() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix('"')
                && let Some(q) = rest.find('"')
                && rest[q + 1..].trim_start().starts_with("=>")
            {
                arms.push(rest[..q].to_string());
            }
        }
        arms
    }

    #[test]
    fn tools_are_live_dispatch_arms() {
        let arms = dispatch_arms();
        assert!(!arms.is_empty(), "no dispatch arms parsed from src/abi.rs");
        let manifest: Value =
            serde_json::from_str(&read_registry("mcp-manifest.json")).expect("manifest parses");
        for tool in manifest["tools"].as_array().unwrap() {
            let name = tool["name"].as_str().expect("tool name");
            assert!(
                arms.iter().any(|a| a == name),
                "tool `{name}` is not a live dispatch arm in src/abi.rs"
            );
        }
    }

    #[test]
    fn negative_controls_reject_mutations() {
        let text = read_registry("mcp-manifest.json");
        let manifest: Value = serde_json::from_str(&text).expect("manifest parses");
        let registry: Value =
            serde_json::from_str(&emit("--print-json")).expect("registry json parses");

        file_laws(&text);
        content_laws(&manifest, &registry);
        let live_row = mcp_artifacts_row(&read_registry("ARTIFACTS.sha512"));
        assert_eq!(
            artifacts_row(&live_row),
            artifacts_row(&format!(
                "mcp-manifest {} - registry/mcp-manifest.json",
                graphlaw::registry::mcp_manifest_sha512()
            )),
            "committed mcp-manifest ARTIFACTS row equals the live digest row"
        );

        let scratch = Scratch::new("negatives");

        // Mutant 1: rename a tool.
        let mut renamed = manifest.clone();
        renamed["tools"][0]["name"] = json!("zz_renamed_tool");
        let renamed_text = serde_json::to_string_pretty(&renamed).unwrap();
        let p = scratch.write("renamed.json", &renamed_text);
        let renamed_reread: Value =
            serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        trip_or_fail("renamed tool", || content_laws(&renamed_reread, &registry));
        assert!(
            !dispatch_arms().iter().any(|a| a == "zz_renamed_tool"),
            "a renamed tool is not a dispatch arm"
        );

        // Mutant 2: drop a required entry (sparql.data).
        let mut dropped = manifest.clone();
        let required = dropped["tools"][5]["inputSchema"]["required"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(
            required[0],
            json!("data"),
            "control: sparql.data is required"
        );
        dropped["tools"][5]["inputSchema"]["required"] = json!(required[1..].to_vec());
        let p = scratch.write(
            "dropped-required.json",
            &serde_json::to_string_pretty(&dropped).unwrap(),
        );
        let dropped_reread: Value =
            serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        trip_or_fail("dropped required entry", || {
            content_laws(&dropped_reread, &registry)
        });

        // Mutant 3: stale the mcp-manifest ARTIFACTS row.
        let artifacts = read_registry("ARTIFACTS.sha512");
        let stale = artifacts.replacen(
            &format!("mcp-manifest {}", graphlaw::registry::mcp_manifest_sha512()),
            &format!("mcp-manifest sha512:{}", "0".repeat(128)),
            1,
        );
        assert_ne!(stale, artifacts, "mutation applied");
        let p = scratch.write("ARTIFACTS.sha512", &stale);
        let stale_text = std::fs::read_to_string(&p).unwrap();
        trip_or_fail("stale mcp-manifest ARTIFACTS row", || {
            let row = mcp_artifacts_row(&stale_text);
            assert_eq!(
                row,
                artifacts_row(&format!(
                    "mcp-manifest {} - registry/mcp-manifest.json",
                    graphlaw::registry::mcp_manifest_sha512()
                )),
                "stale row must never equal the live digest row"
            );
        });
    }

    fn mcp_artifacts_row(text: &str) -> String {
        text.lines()
            .find(|l| l.starts_with("mcp-manifest "))
            .unwrap_or_else(|| panic!("ARTIFACTS.sha512 has no `mcp-manifest` row"))
            .to_string()
    }

    fn artifacts_row(row: &str) -> String {
        let fields: Vec<&str> = row.split_whitespace().collect();
        format!("{} {}", fields[1], fields[3])
    }

    #[test]
    fn emission_is_deterministic() {
        let a = emit("--print-mcp");
        let b = emit("--print-mcp");
        assert_eq!(a, b, "two emissions must be byte-equal");
        assert_eq!(
            a,
            read_registry("mcp-manifest.json"),
            "emission equals the committed bytes"
        );
    }
}

mod resource_limits {
    use graphlaw::abi::{
        MAX_ATOMS_PER_FIELD, MAX_JSON_DEPTH, MAX_PLAN_ACTIONS, MAX_POLICY_ENTRIES,
        MAX_REQUEST_BYTES, call, call_json,
    };
    use serde_json::{Value, json};

    fn parse(bytes: Vec<u8>) -> Value {
        serde_json::from_slice(&bytes).expect("response is JSON")
    }

    fn assert_limit(r: &Value, limit: &str, observed: usize, max: usize) {
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
        let d = &r["error"]["details"];
        assert_eq!(d["code"], "ResourceLimit", "{r}");
        assert_eq!(d["limit"], limit, "{r}");
        assert_eq!(d["observed"], observed, "{r}");
        assert_eq!(d["max"], max, "{r}");
    }

    fn at(o: &str) -> String {
        format!("<urn:p:robot> <urn:p:at> <urn:p:{o}> .\n")
    }

    fn nt_atoms(n: usize) -> String {
        (0..n)
            .map(|i| format!("<urn:p:s> <urn:p:p> <urn:p:o{i}> .\n"))
            .collect()
    }

    fn plan_req(n: usize) -> Value {
        let actions: Vec<Value> = (0..n)
            .map(|i| json!({"name": format!("a{i}"), "pre": "", "add": "", "del": ""}))
            .collect();
        json!({"op": "law", "data": {"text": at("a"), "dialect": "ntriples"},
            "steps": [{"step": "plan", "plan": {"actions": actions, "goal": ""}}]})
    }

    fn padded_body(total: usize) -> Vec<u8> {
        let head = br#"{"op":"capabilities","pad":""#;
        let tail = br#""}"#;
        let mut b = Vec::with_capacity(total);
        b.extend_from_slice(head);
        b.resize(total - tail.len(), b'x');
        b.extend_from_slice(tail);
        assert_eq!(b.len(), total);
        b
    }

    fn nested(depth: usize) -> Vec<u8> {
        let mut s = String::from(r#"{"op":"capabilities","x":"#);
        s.push_str(&"[".repeat(depth - 1));
        s.push_str(&"]".repeat(depth - 1));
        s.push('}');
        s.into_bytes()
    }

    #[test]
    fn request_over_cap_is_refused_and_at_cap_still_works() {
        let over = MAX_REQUEST_BYTES + 1;
        assert_limit(
            &parse(call(&padded_body(over))),
            "request_bytes",
            over,
            MAX_REQUEST_BYTES,
        );
        let ok = parse(call(&padded_body(MAX_REQUEST_BYTES)));
        assert_eq!(ok["ok"], true, "{ok}");
    }

    #[test]
    fn json_depth_over_cap_is_refused_and_at_cap_still_works() {
        assert_limit(
            &parse(call(&nested(100))),
            "json_depth",
            100,
            MAX_JSON_DEPTH,
        );
        let ok = parse(call(&nested(MAX_JSON_DEPTH)));
        assert_eq!(ok["ok"], true, "{ok}");
        let s = format!(r#"{{"op":"capabilities","x":"{}"}}"#, "[".repeat(500));
        assert_eq!(parse(call(s.as_bytes()))["ok"], true);
    }

    #[test]
    fn plan_action_count_over_cap_is_refused_and_at_cap_admitted() {
        assert_limit(
            &call_json(&plan_req(MAX_PLAN_ACTIONS + 1)),
            "plan_actions",
            MAX_PLAN_ACTIONS + 1,
            MAX_PLAN_ACTIONS,
        );
        let ok = call_json(&plan_req(MAX_PLAN_ACTIONS));
        assert_eq!(
            ok["ok"],
            true,
            "{}",
            ok.to_string().chars().take(300).collect::<String>()
        );
    }

    #[test]
    fn atoms_per_field_over_cap_is_refused() {
        let req = |n: usize| {
            json!({"op": "law", "data": {"text": at("a"), "dialect": "ntriples"},
            "steps": [{"step": "plan", "plan": {"actions": [], "goal": nt_atoms(n)}}]})
        };
        assert_limit(
            &call_json(&req(MAX_ATOMS_PER_FIELD + 1)),
            "atoms_per_field",
            MAX_ATOMS_PER_FIELD + 1,
            MAX_ATOMS_PER_FIELD,
        );
    }

    #[test]
    fn policy_entries_over_cap_are_refused_and_small_policy_still_works() {
        let problem = json!({
            "states": [{"id": "s0"}, {"id": "g", "facts": ["done"]}],
            "initial_states": ["s0"], "goal": {"facts": ["done"]},
            "transitions": [{"action": "go", "from": "s0", "to": "g", "probability_ppm": 1000000}]});
        let entry = json!({"state": "s0", "action": "go",
            "outcomes": [{"state": "g", "probability_ppm": 1000000}]});
        let big: Vec<Value> = vec![entry.clone(); MAX_POLICY_ENTRIES + 1];
        assert_limit(
            &call_json(&json!({"op": "policy", "problem": problem, "policy": {"policy": big}})),
            "policy_entries",
            MAX_POLICY_ENTRIES + 1,
            MAX_POLICY_ENTRIES,
        );
        let ok = call_json(&json!({"op": "policy", "problem": problem, "policy": [entry]}));
        assert_eq!(ok["ok"], true, "{ok}");
    }

    #[test]
    fn nonterminating_n3_rules_refuse_with_resource_limit_not_a_hang() {
        let req = json!({"op": "n3",
            "text": "@prefix : <urn:n:> .\n:a :s :b .\n{ ?x :s ?y } => { ?y :s _:n } .\n"});
        let r = call_json(&req);
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
        assert_eq!(r["error"]["details"]["code"], "ResourceLimit");
        // The fixpoint iteration cap (N3_MAX_ITERATIONS = 4_000) trips before the matcher's
        // total-step ceiling: each round mints one triple.
        assert_eq!(r["error"]["details"]["limit"], "n3_iterations");
        assert_eq!(
            r["error"]["details"]["max"],
            graphlaw::law::N3_MAX_ITERATIONS
        );
        let ok = call_json(&json!({"op": "n3",
            "text": "@prefix : <urn:n:> .\n:a :p :b .\n{ ?x :p ?y } => { ?y :q ?x } .\n"}));
        assert_eq!(ok["ok"], true, "{ok}");
    }

    #[test]
    fn pre_not_and_goal_not_count_toward_the_atoms_per_field_cap() {
        let goal_not = json!({"op": "law", "data": {"text": at("a"), "dialect": "ntriples"},
            "steps": [{"step": "plan", "plan": {"actions": [], "goal_not": nt_atoms(MAX_ATOMS_PER_FIELD + 1)}}]});
        assert_limit(
            &call_json(&goal_not),
            "atoms_per_field",
            MAX_ATOMS_PER_FIELD + 1,
            MAX_ATOMS_PER_FIELD,
        );
        let pre_not = json!({"op": "law", "data": {"text": at("a"), "dialect": "ntriples"},
            "steps": [{"step": "plan", "plan": {"actions": [
                {"name": "x", "pre_not": nt_atoms(MAX_ATOMS_PER_FIELD + 1)}], "goal": ""}}]});
        assert_limit(
            &call_json(&pre_not),
            "atoms_per_field",
            MAX_ATOMS_PER_FIELD + 1,
            MAX_ATOMS_PER_FIELD,
        );
    }

    #[test]
    fn string_doubling_n3_rule_refuses_with_resource_limit_before_exhausting_memory() {
        let req = json!({"op": "n3", "text": concat!(
            "@prefix : <urn:n:> .\n",
            "@prefix string: <http://www.w3.org/2000/10/swap/string#> .\n",
            ":a :s \"yy\" .\n",
            "{ :a :s ?x . (?x ?x) string:concatenation ?y } => { :a :s ?y } .\n")});
        let r = call_json(&req);
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
    }

    #[test]
    fn plan_total_atoms_over_cap_is_refused_with_its_own_limit_name() {
        let atoms = nt_atoms(MAX_ATOMS_PER_FIELD);
        let actions: Vec<Value> = (0..11)
            .map(|i| json!({"name": format!("a{i}"), "pre": "", "add": atoms, "del": ""}))
            .collect();
        let r = call_json(&json!({"op": "law",
            "data": {"text": at("a"), "dialect": "ntriples"},
            "steps": [{"step": "plan", "plan": {"actions": actions, "goal": ""}}]}));
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["error"]["kind"], "ResourceLimit", "{r}");
        assert_eq!(r["error"]["details"]["limit"], "plan_total_atoms", "{r}");
        assert_eq!(
            r["error"]["details"]["max"],
            graphlaw::plan::MAX_PLAN_TOTAL_ATOMS
        );
    }

    #[test]
    fn n3_cross_product_over_the_derived_fact_cap_refuses_with_its_own_limit_name() {
        let facts: String = (0..800).map(|i| format!(":n{i} :p :m{i} .\n")).collect();
        let text =
            format!("@prefix : <urn:n:> .\n{facts}{{ ?a :p ?x . ?b :p ?y }} => {{ ?a :q ?y }} .\n");
        let r = call_json(&json!({"op": "n3", "text": text}));
        assert_eq!(
            r["ok"],
            false,
            "{}",
            r.to_string().chars().take(300).collect::<String>()
        );
        assert_eq!(r["error"]["kind"], "ResourceLimit");
        assert_eq!(r["error"]["details"]["limit"], "n3_derived_facts");
        assert_eq!(
            r["error"]["details"]["max"],
            graphlaw::law::N3_MAX_DERIVED_FACTS
        );
    }
}
