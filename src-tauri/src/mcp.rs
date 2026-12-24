//! Local MCP server (v1.16). `My Desktop Hub.exe --mcp` speaks MCP: JSON-RPC 2.0 over stdio, one message per line.
//! Tools reuse the same validated phrases as the agent. Read-only tools, plus create_task / create_note.
//! Nothing is deleted, moved, sent or run in a shell.
use crate::agent;
use crate::attach;
use crate::core::*;
use crate::voice;
use crate::voice_intent::{self, VoiceAction};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

pub const SERVER: &str = "my-desktop-hub";
const PROTOCOLS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// (name, description, JSON schema, read-only)
const TOOLS: [(&str, &str, &str, bool); 8] = [
    ("day_summary", "Today's overview from My Desktop Hub: overdue and due tasks, events.", r#"{"type":"object","properties":{}}"#, true),
    ("list_tasks", "Tasks from My Desktop Hub.", r#"{"type":"object","properties":{"filter":{"type":"string","enum":["all","overdue"]}},"required":["filter"]}"#, true),
    ("create_task", "Add a task to My Desktop Hub. when: e.g. 'tomorrow 5 pm'.", r#"{"type":"object","properties":{"title":{"type":"string"},"when":{"type":"string"}},"required":["title"]}"#, false),
    ("create_note", "Save a note in My Desktop Hub.", r#"{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}"#, false),
    ("find_files", "Find files on this PC by name.", r#"{"type":"object","properties":{"query":{"type":"string"}},"required":["query"]}"#, true),
    ("recent_files", "Recently changed documents or downloads on this PC.", r#"{"type":"object","properties":{"kind":{"type":"string","enum":["documents","downloads"]}},"required":["kind"]}"#, true),
    ("analyse_folder", "Folder size, file count and largest files.", r#"{"type":"object","properties":{"folder":{"type":"string"}},"required":["folder"]}"#, true),
    ("read_document", "Text of a PDF, DOCX, XLSX, PPTX, TXT, MD or CSV file on this PC (read on the PC, never changed).", r#"{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}"#, true),
];

pub fn tools_list() -> Value {
    json!({"tools": TOOLS.iter().map(|(n, d, s, ro)| json!({
        "name": n, "description": d, "inputSchema": serde_json::from_str::<Value>(s).unwrap_or(json!({})),
        "annotations": {"readOnlyHint": ro, "destructiveHint": false, "openWorldHint": false}
    })).collect::<Vec<_>>()})
}

fn text_of(a: &VoiceAction) -> String {
    let mut t = a.message.clone();
    for c in a.candidates.iter().take(25) {
        t.push_str(&format!("\n- {}", c.title));
        if !c.subtitle.is_empty() {
            t.push_str(&format!(" — {}", c.subtitle));
        }
    }
    t
}

fn call_tool(core: &Core, name: &str, args: &Value) -> R<String> {
    if name == "read_document" {
        let p = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim();
        if p.is_empty() {
            return fail("missing path");
        }
        let a = attach::read(p).map_err(AppErr::from)?;
        if a.kind == "image" {
            return fail("Images are not supported here.");
        }
        return Ok(format!("[{}]\n{}", a.name, a.text));
    }
    let agent_name = match name {
        "list_tasks" => "show_tasks",
        n if TOOLS.iter().any(|t| t.0 == n) => n,
        _ => return fail(format!("Unknown tool {name}")),
    };
    let (phrase, allowed) = agent::to_phrase(agent_name, args)?;
    agent::check_phrase(&phrase, allowed)?;
    let a = voice_intent::resolve_command(core, &phrase)?;
    if matches!(name, "create_task" | "create_note") {
        if !a.confirm {
            return Ok(a.message);
        }
        let r = voice::execute_confirmed(core, &a.kind, &a.payload)?;
        return Ok(r.get("message").and_then(|m| m.as_str()).unwrap_or("Done.").to_string());
    }
    Ok(text_of(&a))
}

fn ok(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}
fn err(id: &Value, code: i64, msg: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}}).to_string()
}

/// One JSON-RPC message in, at most one response out (notifications get none).
pub fn handle(core: &Core, line: &str) -> Option<String> {
    let Ok(m) = serde_json::from_str::<Value>(line) else { return Some(err(&Value::Null, -32700, "Parse error")) };
    let id = m.get("id").cloned();
    let method = m.get("method").and_then(|x| x.as_str()).unwrap_or("");
    let Some(id) = id else { return None };
    Some(match method {
        "initialize" => {
            let asked = m.pointer("/params/protocolVersion").and_then(|x| x.as_str()).unwrap_or("");
            let v = if PROTOCOLS.contains(&asked) { asked } else { PROTOCOLS[0] };
            ok(&id, json!({"protocolVersion": v, "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": SERVER, "title": "My Desktop Hub", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Tasks, notes, today's overview and local files from My Desktop Hub on this Windows PC."}))
        }
        "ping" => ok(&id, json!({})),
        "tools/list" => ok(&id, tools_list()),
        "tools/call" => {
            let name = m.pointer("/params/name").and_then(|x| x.as_str()).unwrap_or("");
            let args = m.pointer("/params/arguments").cloned().unwrap_or(json!({}));
            match call_tool(core, name, &args) {
                Ok(t) => ok(&id, json!({"content": [{"type": "text", "text": t}], "isError": false})),
                Err(e) => ok(&id, json!({"content": [{"type": "text", "text": e.msg}], "isError": true})),
            }
        }
        _ => err(&id, -32601, "Method not found"),
    })
}

pub fn data_dir() -> PathBuf {
    match std::env::var("WORKDESK_DATA_DIR") {
        Ok(d) if !d.is_empty() => PathBuf::from(d),
        _ => dirs::data_dir().unwrap_or_default().join("com.workdesk.desktop"),
    }
}

/// Entry point for `--mcp`: no window, stdio only.
pub fn main() {
    let core = match Core::new(data_dir(), Box::new(|_, _| {}), Box::new(|_, _| {})) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("My Desktop Hub MCP: {}", e.msg);
            return;
        }
    };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(r) = handle(&core, &line) {
            if writeln!(out, "{r}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}

// ---------- Claude Desktop connection ----------
pub fn claude_config_path() -> PathBuf {
    dirs::data_dir().unwrap_or_default().join("Claude").join("claude_desktop_config.json")
}

/// Adds or updates only our own entry in mcpServers; every other setting is kept.
pub fn merge_config(existing: &str, exe: &str) -> R<String> {
    let mut v: Value = if existing.trim().is_empty() { json!({}) } else { serde_json::from_str(existing).map_err(|_| AppErr::from("Claude's settings file is not valid JSON, so it was not changed."))? };
    if !v.is_object() {
        return fail("Claude's settings file has an unexpected format, so it was not changed.");
    }
    let servers = v.as_object_mut().unwrap().entry("mcpServers").or_insert(json!({}));
    if !servers.is_object() {
        return fail("Claude's settings file has an unexpected format, so it was not changed.");
    }
    servers[SERVER] = json!({"command": exe, "args": ["--mcp"]});
    Ok(serde_json::to_string_pretty(&v)?)
}

pub fn connect_claude(cfg: &Path, exe: &str) -> R<()> {
    let old = std::fs::read_to_string(cfg).unwrap_or_default();
    let new = merge_config(&old, exe)?;
    if let Some(d) = cfg.parent() {
        std::fs::create_dir_all(d)?;
    }
    if !old.is_empty() {
        std::fs::write(cfg.with_extension("json.bak"), &old)?;
    }
    std::fs::write(cfg, new)?;
    Ok(())
}

pub fn claude_connected(cfg: &Path) -> bool {
    std::fs::read_to_string(cfg).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v.pointer(&format!("/mcpServers/{SERVER}")).cloned()).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn call(c: &Core, id: i64, name: &str, args: Value) -> Value {
        let r = handle(c, &json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":args}}).to_string()).unwrap();
        serde_json::from_str::<Value>(&r).unwrap()["result"].clone()
    }

    #[test]
    fn handshake_and_list() {
        let (c, _d) = test_core();
        let r: Value = serde_json::from_str(&handle(&c, r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#).unwrap()).unwrap();
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(r["result"]["serverInfo"]["name"], SERVER);
        assert!(handle(&c, r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        let l: Value = serde_json::from_str(&handle(&c, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).unwrap()).unwrap();
        assert_eq!(l["result"]["tools"].as_array().unwrap().len(), TOOLS.len());
        let bad: Value = serde_json::from_str(&handle(&c, r#"{"jsonrpc":"2.0","id":3,"method":"shell/run"}"#).unwrap()).unwrap();
        assert_eq!(bad["error"]["code"], -32601);
        assert!(handle(&c, "not json").unwrap().contains("-32700"));
    }

    #[test]
    fn tools_create_and_list_tasks_and_read_documents() {
        let (c, d) = test_core();
        let r = call(&c, 1, "create_task", json!({"title": "renew passport"}));
        assert_eq!(r["isError"], false, "{r}");
        let l = call(&c, 2, "list_tasks", json!({"filter": "all"}));
        assert!(l["content"][0]["text"].as_str().unwrap().to_lowercase().contains("renew passport"), "{l}");
        let n = call(&c, 3, "create_note", json!({"text": "gate code 4512"}));
        assert_eq!(n["isError"], false, "{n}");
        let f = d.path().join("notes.md");
        std::fs::write(&f, "# Trip\nPack the charger").unwrap();
        let t = call(&c, 4, "read_document", json!({"path": f.to_str().unwrap()}));
        assert!(t["content"][0]["text"].as_str().unwrap().contains("Pack the charger"));
        let e = call(&c, 5, "delete_everything", json!({}));
        assert_eq!(e["isError"], true);
        let e = call(&c, 6, "list_tasks", json!({"filter": "secret"}));
        assert_eq!(e["isError"], true);
    }

    #[test]
    fn claude_config_merge_keeps_other_settings() {
        let m = merge_config(r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#, r"C:\App\hub.exe").unwrap();
        let v: Value = serde_json::from_str(&m).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert_eq!(v["mcpServers"][SERVER]["args"][0], "--mcp");
        assert!(merge_config("{broken", "x").is_err());
        assert!(merge_config("[1]", "x").is_err());
        let d = tempfile::tempdir().unwrap();
        let cfg = d.path().join("Claude/claude_desktop_config.json");
        connect_claude(&cfg, "hub.exe").unwrap();
        assert!(claude_connected(&cfg));
        std::fs::write(&cfg, r#"{"a":1}"#).unwrap();
        connect_claude(&cfg, "hub.exe").unwrap();
        assert_eq!(std::fs::read_to_string(cfg.with_extension("json.bak")).unwrap(), r#"{"a":1}"#);
    }
}
