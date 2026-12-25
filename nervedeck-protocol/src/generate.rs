//! Everything generated from the types: JSON Schema, TypeScript and the Markdown reference.
//! The outputs are checked in; `tests/contract.rs` fails when one is stale
//! (`NERVEDECK_BLESS=1 cargo test -p nervedeck-protocol --features schema` rewrites them).

use crate::{
    companion, control, events, features, fixtures, host_calls, requests, triggers, AppState, OverlayOpened, HostMsg, Notify, OpenOverlay, PluginMsg, MIN_PROTOCOL,
    PROTOCOL,
};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write;

const HEADER: &str = "Generated from the nervedeck-protocol crate (nervedeck-sdk repo). Do not edit: change the Rust\ntypes and run `NERVEDECK_BLESS=1 cargo test -p nervedeck-protocol --features schema`.";

/// One direction of one layer.
struct Dir {
    /// Schema file under `schema/`.
    file: &'static str,
    /// Section title in `REFERENCE.md`.
    title: &'static str,
    /// The fixture file and its `dir` value.
    fixture: &'static str,
    dir: &'static str,
    schema: Value,
}

fn directions() -> [Dir; 6] {
    let s = |v: schemars::Schema| serde_json::to_value(v).unwrap();
    [
        Dir { file: "host-to-plugin.json", title: "Host → plugin", fixture: fixtures::V2, dir: "to_plugin", schema: s(schemars::schema_for!(HostMsg)) },
        Dir { file: "plugin-to-host.json", title: "Plugin → host", fixture: fixtures::V2, dir: "to_host", schema: s(schemars::schema_for!(PluginMsg)) },
        Dir { file: "companion-to-hub.json", title: "Companion → hub (layer 2)", fixture: companion::FIXTURES_V1, dir: "to_hub", schema: s(schemars::schema_for!(companion::CompanionMsg)) },
        Dir { file: "hub-to-companion.json", title: "Hub → companion (layer 2)", fixture: companion::FIXTURES_V1, dir: "to_companion", schema: s(schemars::schema_for!(companion::HubMsg)) },
        Dir { file: "control-client.json", title: "Control client → NerveDeck (layer 3)", fixture: control::FIXTURES_V1, dir: "to_server", schema: s(schemars::schema_for!(control::ClientMsg)) },
        Dir { file: "control-server.json", title: "NerveDeck → control client (layer 3)", fixture: control::FIXTURES_V1, dir: "to_client", schema: s(schemars::schema_for!(control::ServerMsg)) },
    ]
}

/// `(file name, schema)` for each direction of both layers.
pub fn schemas() -> Vec<(&'static str, Value)> {
    directions().into_iter().map(|d| (d.file, d.schema)).collect()
}

/// Typed payloads that travel inside `event.payload`, `host_call.params` and `result.value`.
pub fn payload_defs() -> BTreeMap<String, Value> {
    let mut g = schemars::SchemaGenerator::default();
    g.subschema_for::<OverlayOpened>();
    g.subschema_for::<Notify>();
    g.subschema_for::<AppState>();
    g.subschema_for::<OpenOverlay>();
    g.subschema_for::<crate::device::DeviceAttach>();
    g.subschema_for::<crate::device::DeviceCommand>();
    g.subschema_for::<crate::device::LayoutDecl>();
    g.subschema_for::<crate::device::on_demand::Summon>();
    g.subschema_for::<crate::device::on_demand::Session>();
    g.subschema_for::<crate::device::on_demand::Key>();
    g.subschema_for::<crate::device::on_demand::Open>();
    g.subschema_for::<crate::device::on_demand::Close>();
    g.subschema_for::<crate::signals::SignalDecl>();
    g.subschema_for::<companion::Link>();
    g.subschema_for::<companion::LinkGone>();
    g.subschema_for::<companion::LinkEvent>();
    g.subschema_for::<companion::LinkRequest>();
    g.subschema_for::<companion::ActionResult>();
    g.subschema_for::<companion::Discovery>();
    g.subschema_for::<control::RunItem>();
    g.subschema_for::<control::Subscribe>();
    g.subschema_for::<control::ProfileSummary>();
    g.subschema_for::<control::PluginSummary>();
    g.subschema_for::<control::ListItems>();
    g.subschema_for::<control::ItemSummary>();
    g.take_definitions(true).into_iter().collect()
}

/// `schema/payloads.json`: the payload types as `$defs`.
fn payload_schema() -> Value {
    serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "Payloads",
        "description": "Typed payloads carried in event.payload, host_call.params and result.value.",
        "$defs": payload_defs(),
    })
}

/// Every `$defs` entry of both schemas, by name.
fn shared_defs() -> BTreeMap<String, Value> {
    let mut defs = payload_defs();
    for d in directions() {
        if let Some(d) = d.schema["$defs"].as_object() {
            for (k, v) in d {
                defs.insert(k.clone(), v.clone());
            }
        }
    }
    defs
}

/// Rustdoc links (`[`x`]`, `[x](y)`) read as plain code in other languages.
fn plain(doc: &str) -> String {
    let mut out = String::new();
    let mut rest = doc;
    while let Some(i) = rest.find("[`") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find("`]") {
            Some(j) => {
                out.push_str(&after[..j + 1]);
                rest = &after[j + 2..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn description(s: &Value) -> Option<String> {
    s["description"].as_str().map(plain)
}

fn ref_name(s: &Value) -> Option<&str> {
    s["$ref"].as_str().and_then(|r| r.strip_prefix("#/$defs/"))
}

fn variant_tag(v: &Value) -> &str {
    v["properties"]["type"]["const"].as_str().expect("every variant has a `type` const")
}

/// The fields of an object schema in order, without `type`: (name, schema, required).
fn fields(s: &Value) -> Vec<(String, Value, bool)> {
    let required: Vec<&str> = s["required"].as_array().map(|r| r.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    s["properties"]
        .as_object()
        .map(|p| {
            p.iter()
                .filter(|(k, _)| k.as_str() != "type")
                .map(|(k, v)| (k.clone(), v.clone(), required.contains(&k.as_str())))
                .collect()
        })
        .unwrap_or_default()
}

// ── TypeScript ───────────────────────────────────────────────────────────────

/// A field whose `null` means something (`x-keepNull`, e.g. `icon`) keeps it in its type; any other
/// optional field is just "may be left out".
fn ts_type(s: &Value, optional: bool) -> String {
    let optional = optional && s["x-keepNull"] != Value::Bool(true);
    if let Some(r) = ref_name(s) {
        return r.into();
    }
    if let Some(c) = s.get("const") {
        return c.to_string();
    }
    if let Some(any) = s["anyOf"].as_array().or(s["oneOf"].as_array()) {
        let parts: Vec<String> = any.iter().map(|a| ts_type(a, optional)).filter(|t| !t.is_empty() && !(optional && t == "null")).collect();
        return parts.join(" | ");
    }
    let types: Vec<&str> = match &s["type"] {
        Value::String(t) => vec![t.as_str()],
        Value::Array(ts) => ts.iter().filter_map(Value::as_str).collect(),
        _ => return "unknown".into(),
    };
    let parts: Vec<String> = types
        .iter()
        .filter(|t| !(optional && **t == "null"))
        .map(|t| match *t {
            "string" => "string".into(),
            "integer" | "number" => "number".into(),
            "boolean" => "boolean".into(),
            "null" => "null".into(),
            "array" => {
                let item = ts_type(&s["items"], false);
                if item.contains(' ') { format!("({item})[]") } else { format!("{item}[]") }
            }
            "object" if s.get("properties").is_some() => inline_object(s),
            "object" => "Record<string, unknown>".into(),
            other => panic!("schema type {other} has no TypeScript mapping"),
        })
        .collect();
    parts.join(" | ")
}

fn inline_object(s: &Value) -> String {
    let body: Vec<String> = fields(s).iter().map(|(k, v, req)| format!("{k}{}: {}", if *req { "" } else { "?" }, ts_type(v, !req))).collect();
    format!("{{ {} }}", body.join("; "))
}

// ── Markdown reference ───────────────────────────────────────────────────────

fn md_type(s: &Value, optional: bool) -> String {
    ts_type(s, optional).replace('|', "\\|")
}

fn md_cell(doc: Option<String>) -> String {
    doc.unwrap_or_default().replace('\n', " ").replace('|', "\\|")
}

fn md_fields(out: &mut String, s: &Value, defs: &BTreeMap<String, Value>) {
    let mut rows = fields(s);
    if let Some(base) = ref_name(s) {
        rows.extend(fields(&defs[base]));
    }
    if rows.is_empty() {
        let _ = writeln!(out, "No fields besides `type`.\n");
        return;
    }
    let _ = writeln!(out, "| Field | Type | Required | Meaning |\n|---|---|---|---|");
    for (k, v, req) in rows {
        let _ = writeln!(out, "| `{k}` | `{}` | {} | {} |", md_type(&v, !req), if req { "yes" } else { "no" }, md_cell(description(&v)));
    }
    out.push('\n');
}

/// `REFERENCE.md`: the written protocol spec.
pub fn reference() -> String {
    let defs = shared_defs();
    let mut out = String::new();
    let _ = writeln!(out, "# NerveDeck plugin protocol reference (v{PROTOCOL})\n");
    let _ = writeln!(out, "<!-- {} -->\n", HEADER.replace('\n', " "));
    let _ = writeln!(
        out,
        "A plugin is a process NerveDeck starts. The two talk over the plugin's stdin and stdout, one JSON \
object per line (UTF-8, `\\n`-terminated). Logs go to stderr; stdout carries frames only. Every frame \
has a `type`. Unknown types and unknown fields must be ignored, so new optional fields and new frame \
types can appear without a new protocol number; what may change is in `COMPAT.md`.\n"
    );
    let _ = writeln!(
        out,
        "A session: the host sends `hello`; the plugin answers `ready`; the host sends `sync` with the placed \
instances, then `invoke`, `request` and `event` frames as the user works; `shutdown` ends it. A plugin \
built for protocol `p` runs on hosts that support `{MIN_PROTOCOL}..={PROTOCOL}` today.\n"
    );
    let _ = writeln!(out, "Machine-readable forms: `schema/*.json` (JSON Schema for each direction of both layers, and `payloads.json`).\n");
    let lists: [(&str, &[&str]); 5] = [
        ("Features (`hello.features`)", features::ALL),
        ("Events (`ready.subscribe`, `subscribe`, `event.event`)", events::ALL),
        ("Triggers (`invoke.trigger`)", triggers::ALL),
        ("Request methods (`request.method`)", requests::ALL),
        ("Host calls (`host_call.method`)", host_calls::ALL),
    ];
    let _ = writeln!(out, "## Names\n");
    for (title, values) in lists {
        let v: Vec<String> = values.iter().map(|x| format!("`{x}`")).collect();
        let _ = writeln!(out, "- **{title}:** {}", v.join(", "));
    }
    out.push('\n');
    for Dir { title, schema, fixture, dir, .. } in directions() {
        let _ = writeln!(out, "## {title}\n");
        if dir == "to_hub" {
            let _ = writeln!(
                out,
                "A companion (an add-on inside another app) overlays NerveDeck's hub over a WebSocket on loopback: \
`ws://127.0.0.1:<port>{}`, the port and a token in `{}` in NerveDeck's data folder (ports {}–{}). \
Its `hello` names the plugin it belongs to; the plugin sees it through the `companion_*` events and host \
calls. Companion protocol {}; same compatibility rules as the plugin protocol.\n",
                companion::WS_PATH,
                companion::DISCOVERY_FILE,
                companion::DEFAULT_PORT,
                companion::DEFAULT_PORT + companion::PORT_RANGE - 1,
                companion::COMPANION_PROTOCOL
            );
        }
        if dir == "to_server" {
            let cmds: Vec<String> = control::commands::ALL.iter().map(|c| format!("`{c}`")).collect();
            let _ = writeln!(
                out,
                "A local program drives NerveDeck over a Unix socket (`<runtime folder>/nervedeck/{}`) on macOS and \
Linux or a named pipe (`{}<user name>`) on Windows, one JSON object per line. Off by default (`controlApi.enabled` \
in settings). The first line is `hello` with the token from `{}` in NerveDeck's data folder. Commands: {}. \
Control protocol {}.\n",
                control::UNIX_SOCKET,
                control::PIPE_PREFIX,
                control::TOKEN_FILE,
                cmds.join(", "),
                control::CONTROL_PROTOCOL
            );
        }
        let examples = fixtures::frames(fixture, dir);
        for v in schema["oneOf"].as_array().unwrap() {
            let tag = variant_tag(v);
            let _ = writeln!(out, "### `{tag}`\n");
            if let Some(d) = description(v) {
                let _ = writeln!(out, "{d}\n");
            }
            if let Some(base) = ref_name(v) {
                if let Some(d) = description(&defs[base]) {
                    let _ = writeln!(out, "{d}\n");
                }
            }
            md_fields(&mut out, v, &defs);
            let ex: Vec<String> = examples.iter().filter(|f| f["type"] == tag).map(Value::to_string).collect();
            if !ex.is_empty() {
                let _ = writeln!(out, "```json\n{}\n```\n", ex.join("\n"));
            }
        }
    }
    let _ = writeln!(out, "## Payloads\n");
    let _ = writeln!(out, "Typed contents of `event.payload`, `host_call.params` and `result.value`; see the event and host call names above.\n");
    for (name, def) in payload_defs() {
        let _ = writeln!(out, "### `{name}`\n");
        if let Some(d) = description(&def) {
            let _ = writeln!(out, "{d}\n");
        }
        md_fields(&mut out, &def, &defs);
    }
    out.trim_end().to_string() + "\n"
}

/// Every generated file, by path relative to the crate root.
pub fn all() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = schemas()
        .into_iter()
        .map(|(name, s)| (format!("schema/{name}"), serde_json::to_string_pretty(&s).unwrap() + "\n"))
        .collect();
    files.push(("schema/payloads.json".into(), serde_json::to_string_pretty(&payload_schema()).unwrap() + "\n"));
    files.push(("REFERENCE.md".into(), reference()));
    files
}

