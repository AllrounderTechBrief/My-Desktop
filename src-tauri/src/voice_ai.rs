use crate::core::*;
use crate::desktop;
use crate::extras;
use crate::items;
use crate::voice_intent;
use crate::voice_models::{sha256_file, verify_file};
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Copy)]
pub struct AiAsset {
    pub id: &'static str,
    pub name: &'static str,
    pub filename: &'static str,
    pub url: &'static str,
    pub size_bytes: u64,
    pub size_label: &'static str,
    pub sha256: &'static str,
    pub license: &'static str,
    pub is_zip: bool,
}

pub const ASSETS: [AiAsset; 2] = [
    AiAsset {
        id: "llama_runtime",
        name: "llama.cpp CPU runtime (Windows)",
        filename: "llama-b13563-bin-win-cpu-x64.zip",
        url: "https://github.com/ggml-org/llama.cpp/releases/download/b13563/llama-b13563-bin-win-cpu-x64.zip",
        size_bytes: 27_739_870,
        size_label: "27.7 MB",
        sha256: "bc15017ab93bc58482cad19d3c5f3fb5efaab826a4b8579688c3720b74fad24c",
        license: "MIT",
        is_zip: true,
    },
    AiAsset {
        id: "phi4_mini",
        name: "Phi-4-mini Instruct (Q4_K_M)",
        filename: "microsoft_Phi-4-mini-instruct-Q4_K_M.gguf",
        url: "https://huggingface.co/bartowski/microsoft_Phi-4-mini-instruct-GGUF/resolve/main/microsoft_Phi-4-mini-instruct-Q4_K_M.gguf",
        size_bytes: 2_491_874_688,
        size_label: "2.49 GB",
        sha256: "01999f17c39cc3074afae5e9c539bc82d45f2dd7faa3917c66cbef76fce8c0c2",
        license: "MIT",
        is_zip: false,
    },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAssetInfo {
    pub id: String,
    pub name: String,
    pub size_label: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub license: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    pub enabled: bool,
    pub running: bool,
    pub ready: bool,
    pub assets: Vec<AiAssetInfo>,
    pub provider: String,
    pub ollama_available: bool,
    pub ollama_models: Vec<String>,
    pub ollama_model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutedStep {
    pub op: String,
    pub label: String,
    pub page: Option<String>,
    pub item_id: Option<String>,
    pub target: Option<String>,
    pub undo: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiTurn {
    pub reply: String,
    pub steps: Vec<ExecutedStep>,
    pub navigate_page: Option<String>,
    pub open_task_id: Option<String>,
    pub open_targets: Vec<String>,
    pub start_focus_mins: Option<u32>,
}

struct RunningServer {
    child: Child,
    port: u16,
}

#[derive(Default)]
pub struct AssistantState {
    server: Mutex<Option<RunningServer>>,
}

impl Drop for AssistantState {
    fn drop(&mut self) {
        stop_server(self);
    }
}

pub fn ai_dir(core: &Core) -> PathBuf {
    core.dir.join("assistant")
}

pub fn llama_dir(core: &Core) -> PathBuf {
    ai_dir(core).join("llama")
}

pub fn find_llama_server(core: &Core) -> Option<PathBuf> {
    let base = llama_dir(core);
    let direct = base.join("llama-server.exe");
    if direct.is_file() {
        return Some(direct);
    }
    let rd = std::fs::read_dir(&base).ok()?;
    for entry in rd.flatten() {
        let p = entry.path().join("llama-server.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn model_path(core: &Core) -> PathBuf {
    ai_dir(core).join(ASSETS[1].filename)
}

pub fn asset_spec(id: &str) -> R<&'static AiAsset> {
    ASSETS
        .iter()
        .find(|a| a.id == id)
        .ok_or_else(|| AppErr::from(format!("Unknown assistant component: {id}")))
}

pub fn status(core: &Core, state: &AssistantState) -> AiStatus {
    let runtime_ok = find_llama_server(core).is_some();
    let model_p = model_path(core);
    let model_ok = model_p.is_file()
        && std::fs::metadata(&model_p)
            .map(|m| m.len() == ASSETS[1].size_bytes)
            .unwrap_or(false);
    let running = {
        let mut g = state.server.lock().unwrap();
        if let Some(s) = g.as_mut() {
            match s.child.try_wait() {
                Ok(None) => true,
                _ => {
                    *g = None;
                    false
                }
            }
        } else {
            false
        }
    };
    AiStatus {
        enabled: core
            .setting("voiceAiEnabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        running,
        ready: runtime_ok && model_ok,
        provider: core.setting_str("voiceAiProvider").unwrap_or_else(|| "auto".into()),
        ollama_available: false,
        ollama_models: Vec::new(),
        ollama_model: core.setting_str("voiceOllamaModel").unwrap_or_default(),
        assets: vec![
            AiAssetInfo {
                id: ASSETS[0].id.into(),
                name: ASSETS[0].name.into(),
                size_label: ASSETS[0].size_label.into(),
                size_bytes: ASSETS[0].size_bytes,
                sha256: ASSETS[0].sha256.into(),
                license: ASSETS[0].license.into(),
                installed: runtime_ok,
            },
            AiAssetInfo {
                id: ASSETS[1].id.into(),
                name: ASSETS[1].name.into(),
                size_label: ASSETS[1].size_label.into(),
                size_bytes: ASSETS[1].size_bytes,
                sha256: ASSETS[1].sha256.into(),
                license: ASSETS[1].license.into(),
                installed: model_ok,
            },
        ],
    }
}

const OLLAMA_BASE: &str = "http://127.0.0.1:11434";

pub fn enabled(core: &Core) -> bool {
    core.setting("voiceAiEnabled").and_then(|v| v.as_bool()).unwrap_or(false)
}

pub fn ollama_model(core: &Core, models: &[String]) -> Option<String> {
    let selected = core.setting_str("voiceOllamaModel").unwrap_or_default();
    if !selected.trim().is_empty() && models.iter().any(|m| m == &selected) {
        Some(selected)
    } else {
        models.first().cloned()
    }
}

pub async fn ollama_inventory() -> (bool, Vec<String>) {
    let client = match reqwest::Client::builder().timeout(Duration::from_millis(900)).build() {
        Ok(c) => c,
        Err(_) => return (false, Vec::new()),
    };
    let response = match client.get(format!("{OLLAMA_BASE}/api/tags")).send().await {
        Ok(r) if r.status().is_success() => r,
        _ => return (false, Vec::new()),
    };
    let value: Value = match response.json().await {
        Ok(v) => v,
        Err(_) => return (false, Vec::new()),
    };
    let models = value["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["name"].as_str().map(str::to_string))
        .collect();
    (true, models)
}

pub async fn status_async(core: &Core, state: &AssistantState) -> AiStatus {
    let mut result = status(core, state);
    let (available, models) = ollama_inventory().await;
    result.ollama_available = available;
    result.ollama_models = models.clone();
    result.ollama_model = ollama_model(core, &models).unwrap_or_default();
    if available && !models.is_empty() {
        result.ready = true;
        result.provider = if core.setting_str("voiceAiProvider").as_deref() == Some("bundled") { "bundled".into() } else { "ollama".into() };
    }
    result
}

pub fn stop_server(state: &AssistantState) {
    if let Some(mut s) = state.server.lock().unwrap().take() {
        let _ = s.child.kill();
        let _ = s.child.wait();
    }
}

pub fn delete_asset(core: &Core, state: &AssistantState, id: &str) -> R<()> {
    stop_server(state);
    match id {
        "llama_runtime" => {
            let d = llama_dir(core);
            if d.exists() {
                std::fs::remove_dir_all(d)?;
            }
        }
        "phi4_mini" => {
            let p = model_path(core);
            if p.exists() {
                std::fs::remove_file(p)?;
            }
        }
        _ => return fail(format!("Unknown assistant component: {id}")),
    }
    Ok(())
}

fn extract_zip_safe(zip_path: &Path, out_dir: &Path) -> R<()> {
    let f = std::fs::File::open(zip_path)?;
    let mut archive =
        zip::ZipArchive::new(f).map_err(|e| AppErr::from(format!("Could not read runtime zip: {e}")))?;
    if out_dir.exists() {
        let _ = std::fs::remove_dir_all(out_dir);
    }
    std::fs::create_dir_all(out_dir)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| AppErr::from(e.to_string()))?;
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let target = out_dir.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            std::fs::write(&target, buf)?;
        }
    }
    Ok(())
}

pub async fn download_asset<F>(core: &Core, id: &str, mut on_progress: F) -> R<()>
where
    F: FnMut(u64, u64),
{
    let a = asset_spec(id)?;
    let dir = ai_dir(core);
    std::fs::create_dir_all(&dir)?;
    let part = dir.join(format!("{}.part", a.filename));
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    let client = reqwest::Client::builder()
        .user_agent(UA)
        .timeout(Duration::from_secs(3600))
        .build()?;
    let mut res = client
        .get(a.url)
        .send()
        .await
        .map_err(|e| AppErr::from(format!("Download failed: {e}")))?;
    if !res.status().is_success() {
        return fail(format!("Download failed (HTTP {}).", res.status().as_u16()));
    }
    let total = res.content_length().unwrap_or(a.size_bytes);
    let mut file = tokio::fs::File::create(&part).await?;
    let mut got: u64 = 0;
    let mut last_pct: u64 = 0;
    while let Some(chunk) = res
        .chunk()
        .await
        .map_err(|e| AppErr::from(format!("Download interrupted: {e}")))?
    {
        file.write_all(&chunk).await?;
        got += chunk.len() as u64;
        let pct = got.saturating_mul(100) / total.max(1);
        if pct > last_pct || got == total {
            last_pct = pct;
            on_progress(got, total);
        }
    }
    file.flush().await?;
    drop(file);

    let ok = match verify_file(&part, a.sha256) {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    if !ok {
        let _ = std::fs::remove_file(&part);
        return fail(format!(
            "Downloaded \"{}\" did not match its pinned SHA-256 hash and was deleted.",
            a.name
        ));
    }

    if a.is_zip {
        extract_zip_safe(&part, &llama_dir(core))?;
        let _ = std::fs::remove_file(&part);
    } else {
        let dest = dir.join(a.filename);
        if dest.exists() {
            std::fs::remove_file(&dest)?;
        }
        std::fs::rename(&part, &dest)?;
    }
    Ok(())
}

fn free_local_port() -> R<u16> {
    let l = TcpListener::bind("127.0.0.1:0")?;
    Ok(l.local_addr()?.port())
}

pub async fn ensure_server(core: &Core, state: &AssistantState) -> R<u16> {
    {
        let mut g = state.server.lock().unwrap();
        if let Some(s) = g.as_mut() {
            if matches!(s.child.try_wait(), Ok(None)) {
                return Ok(s.port);
            }
            *g = None;
        }
    }
    let exe = find_llama_server(core)
        .ok_or_else(|| AppErr::from("llama.cpp runtime is not installed. Download it in Settings > Voice."))?;
    let model = model_path(core);
    if !model.is_file() {
        return fail("Phi-4-mini model is not installed. Download it in Settings > Voice.");
    }
    if std::fs::metadata(&model)?.len() != ASSETS[1].size_bytes {
        return fail("Phi-4-mini file size does not match. Delete and re-download it.");
    }
    if sha256_file(&model)? != ASSETS[1].sha256 {
        return fail("Phi-4-mini failed its SHA-256 check. Refusing to load it.");
    }
    let port = free_local_port()?;
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 6))
        .unwrap_or(2)
        .to_string();

    let mut cmd = Command::new(&exe);
    cmd.args([
        "-m",
        &model.to_string_lossy(),
        "--host",
        "127.0.0.1",
        "--port",
        &port.to_string(),
        "--ctx-size",
        "2048",
        "--threads",
        &threads,
        "--no-webui",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let child = cmd
        .spawn()
        .map_err(|e| AppErr::from(format!("Could not start local AI: {e}")))?;
    *state.server.lock().unwrap() = Some(RunningServer { child, port });

    let client = reqwest::Client::builder().timeout(Duration::from_secs(2)).build()?;
    let health_url = format!("http://127.0.0.1:{port}/health");
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(45) {
        if let Ok(r) = client.get(&health_url).send().await {
            if r.status().is_success() {
                return Ok(port);
            }
        }
        {
            let mut g = state.server.lock().unwrap();
            if let Some(s) = g.as_mut() {
                if !matches!(s.child.try_wait(), Ok(None)) {
                    *g = None;
                    return fail("Local AI process exited while starting.");
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    stop_server(state);
    fail("Local AI took too long to start.")
}

pub fn build_context(core: &Core) -> String {
    let now = Local::now();
    let today = now.format("%Y-%m-%d").to_string();
    let tomorrow = (now + chrono::Duration::days(1)).format("%Y-%m-%d").to_string();
    let user_name = core.setting_str("userName").unwrap_or_default();

    let tasks: Vec<String> = items::list(core, "task")
        .unwrap_or_default()
        .into_iter()
        .filter(|t| !t.data["done"].as_bool().unwrap_or(false))
        .take(10)
        .map(|t| {
            let title = t.data["title"].as_str().unwrap_or("");
            let due = t.data["due"].as_str().and_then(|s| s.get(..10)).unwrap_or("none");
            let pri = t.data["priority"].as_str().unwrap_or("M");
            format!("- {title} (due:{due}, pri:{pri})")
        })
        .collect();

    let events: Vec<String> = core
        .db(|c| {
            let mut s = c.prepare("SELECT data,s FROM events WHERE hidden=0 AND s >= ? ORDER BY s ASC LIMIT 6")?;
            let rows = s
                .query_map([format!("{today}T00:00")], |r| {
                    let ds: String = r.get(0)?;
                    let st: String = r.get(1)?;
                    let v: Value = serde_json::from_str(&ds).unwrap_or(Value::Null);
                    Ok(format!(
                        "- {} @ {}",
                        v["title"].as_str().unwrap_or("Event"),
                        st.chars().take(16).collect::<String>().replace('T', " ")
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap_or_default();

    let mails: Vec<String> = core
        .db(|c| {
            let mut s = c.prepare("SELECT sender,subject FROM mail ORDER BY ts DESC LIMIT 6")?;
            let rows = s
                .query_map([], |r| {
                    let f: String = r.get(0)?;
                    let sb: String = r.get(1)?;
                    Ok(format!("- From {f}: {sb}"))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap_or_default();

    let shortcuts: Vec<String> = items::list(core, "shortcut")
        .unwrap_or_default()
        .into_iter()
        .take(12)
        .map(|s| s.data["name"].as_str().unwrap_or("").to_string())
        .filter(|n| !n.is_empty())
        .collect();

    let mut ctx = format!(
        "You are My Desktop Hub's helpful Windows desktop assistant{}. Today is {today}, tomorrow is {tomorrow}. \
Reply in JSON matching the schema with an `actions` array (empty [] if just answering) and a concise plain-English `reply` (1-3 short sentences, great for speech). \
Valid action ops: \
open_page (set page to mail|calendar|tasks|notes|files|wallpapers|focus|settings|home), \
create_task (set title, optional due YYYY-MM-DD, priority H|M|L), \
complete_task (set title of matching open task), \
create_note (set title, body), \
open_shortcut (set name from Saved shortcuts), \
start_focus (set minutes integer). \
Never claim you deleted files or sent emails.",
        if user_name.is_empty() { String::new() } else { format!(" for {user_name}") }
    );
    if !tasks.is_empty() {
        ctx.push_str("\nOpen tasks:\n");
        ctx.push_str(&tasks.join("\n"));
    }
    if !events.is_empty() {
        ctx.push_str("\nUpcoming events:\n");
        ctx.push_str(&events.join("\n"));
    }
    if !mails.is_empty() {
        ctx.push_str("\nRecent emails:\n");
        ctx.push_str(&mails.join("\n"));
    }
    if !shortcuts.is_empty() {
        ctx.push_str("\nSaved shortcuts: ");
        ctx.push_str(&shortcuts.join(", "));
    }
    ctx
}

fn execute_ai_actions(core: &Core, actions: &[Value]) -> AiTurn {
    let mut steps = Vec::new();
    let mut navigate_page: Option<String> = None;
    let open_task_id: Option<String> = None;
    let mut open_targets = Vec::new();
    let mut start_focus_mins: Option<u32> = None;

    for act in actions.iter().take(4) {
        let op = act["op"].as_str().unwrap_or("");
        match op {
            "open_page" => {
                let p = act["page"].as_str().unwrap_or("home").to_lowercase();
                let valid = matches!(
                    p.as_str(),
                    "home" | "mail" | "calendar" | "tasks" | "notes" | "files" | "wallpapers" | "focus" | "settings"
                );
                if valid {
                    navigate_page = Some(p.clone());
                    let label = match p.as_str() {
                        "mail" => "Opened Mail (Gmail)",
                        "tasks" => "Opened Tasks",
                        "calendar" => "Opened Calendar",
                        "notes" => "Opened Notes",
                        "files" => "Opened Files & Shortcuts",
                        "wallpapers" => "Opened Wallpapers",
                        "focus" => "Opened Focus timer",
                        "settings" => "Opened Settings",
                        _ => "Opened Home",
                    };
                    steps.push(ExecutedStep {
                        op: op.into(),
                        label: label.into(),
                        page: Some(p),
                        item_id: None,
                        target: None,
                        undo: None,
                    });
                }
            }
            "create_task" => {
                let title = act["title"].as_str().unwrap_or("").trim();
                if !title.is_empty() {
                    let due = act["due"]
                        .as_str()
                        .map(|s| s.trim().to_string())
                        .filter(|s| s.len() == 10 && s != "null");
                    let pri = match act["priority"].as_str().unwrap_or("M") {
                        "H" => "H",
                        "L" => "L",
                        _ => "M",
                    };
                    if let Ok(it) = items::save(
                        core,
                        "task",
                        None,
                        json!({"title": title, "due": due, "hasTime": false, "priority": pri, "done": false}),
                    ) {
                        steps.push(ExecutedStep {
                            op: op.into(),
                            label: format!("Created task \"{title}\""),
                            page: Some("tasks".into()),
                            item_id: Some(it.id.clone()),
                            target: None,
                            undo: Some(json!({"kind": "delete_item", "id": it.id})),
                        });
                    }
                }
            }
            "complete_task" => {
                let q = act["title"].as_str().unwrap_or("").trim();
                if !q.is_empty() {
                    let all = items::list(core, "task").unwrap_or_default();
                    let best = all
                        .into_iter()
                        .filter(|t| !t.data["done"].as_bool().unwrap_or(false))
                        .map(|t| {
                            let title = t.data["title"].as_str().unwrap_or("");
                            let sc = voice_intent::score_text_match(q, title, "");
                            (sc, t)
                        })
                        .filter(|(sc, _)| *sc >= 0.45)
                        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                    if let Some((_, t)) = best {
                        let title = t.data["title"].as_str().unwrap_or("").to_string();
                        if items::complete(core, &t.id, true).is_ok() {
                            steps.push(ExecutedStep {
                                op: op.into(),
                                label: format!("Completed \"{title}\""),
                                page: Some("tasks".into()),
                                item_id: Some(t.id.clone()),
                                target: None,
                                undo: Some(json!({"kind": "uncomplete_task", "id": t.id})),
                            });
                        }
                    }
                }
            }
            "create_note" => {
                let title = act["title"].as_str().unwrap_or("").trim();
                let body = act["body"].as_str().unwrap_or("").trim();
                let t_final = if title.is_empty() {
                    body.split_whitespace().take(5).collect::<Vec<_>>().join(" ")
                } else {
                    title.to_string()
                };
                if !t_final.is_empty() {
                    if let Ok(it) = items::save(
                        core,
                        "note",
                        None,
                        json!({"title": t_final, "body": body, "checklist": [], "tags": ["assistant"], "pinned": false}),
                    ) {
                        steps.push(ExecutedStep {
                            op: op.into(),
                            label: format!("Saved note \"{t_final}\""),
                            page: Some("notes".into()),
                            item_id: Some(it.id.clone()),
                            target: None,
                            undo: Some(json!({"kind": "delete_item", "id": it.id})),
                        });
                    }
                }
            }
            "open_shortcut" => {
                let q = act["name"].as_str().unwrap_or("").trim();
                if !q.is_empty() {
                    let all = items::list(core, "shortcut").unwrap_or_default();
                    let best = all
                        .into_iter()
                        .map(|s| {
                            let name = s.data["name"].as_str().unwrap_or("");
                            let sc = voice_intent::score_text_match(q, name, s.data["group"].as_str().unwrap_or(""));
                            (sc, s)
                        })
                        .filter(|(sc, _)| *sc >= 0.45)
                        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                    if let Some((_, s)) = best {
                        let name = s.data["name"].as_str().unwrap_or("").to_string();
                        let target = s.data["target"].as_str().unwrap_or("").to_string();
                        if extras::classify(&target).is_ok() {
                            open_targets.push(target.clone());
                            steps.push(ExecutedStep {
                                op: op.into(),
                                label: format!("Opened \"{name}\""),
                                page: None,
                                item_id: Some(s.id),
                                target: Some(target),
                                undo: None,
                            });
                        }
                    }
                }
            }
            "start_focus" => {
                let mins = act["minutes"].as_u64().unwrap_or(25).clamp(1, 180) as u32;
                start_focus_mins = Some(mins);
                navigate_page = Some("focus".into());
                steps.push(ExecutedStep {
                    op: op.into(),
                    label: format!("Started {mins}-minute focus timer"),
                    page: Some("focus".into()),
                    item_id: None,
                    target: None,
                    undo: None,
                });
            }
            _ => {}
        }
    }

    AiTurn {
        reply: String::new(),
        steps,
        navigate_page,
        open_task_id,
        open_targets,
        start_focus_mins,
    }
}

fn ollama_tools() -> Value {
    json!([
        {"type":"function","function":{"name":"open_application","description":"Open one recognised desktop application such as Calculator, Notepad, Paint, File Explorer, Chrome, Edge, or Outlook.","parameters":{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}}},
        {"type":"function","function":{"name":"open_website","description":"Open a safe http or https website, or a supported alias such as Gmail, YouTube, Teams, Google Calendar, GitHub, or Google Drive.","parameters":{"type":"object","properties":{"url_or_name":{"type":"string"}},"required":["url_or_name"]}}},
        {"type":"function","function":{"name":"open_folder","description":"Open an existing folder. Special folders include Desktop, Documents, Downloads, Pictures, Music, and Videos.","parameters":{"type":"object","properties":{"path_or_name":{"type":"string"}},"required":["path_or_name"]}}},
        {"type":"function","function":{"name":"search_files","description":"Search common user folders with a bounded read-only search. Never delete or modify files.","parameters":{"type":"object","properties":{"query":{"type":"string"}},"required":["query"]}}},
        {"type":"function","function":{"name":"list_tasks","description":"List the user's current open WorkDesk tasks.","parameters":{"type":"object","properties":{}}}},
        {"type":"function","function":{"name":"create_task","description":"Prepare a WorkDesk task, but never create it without explicit confirmation from the user.","parameters":{"type":"object","properties":{"title":{"type":"string"},"due":{"type":"string"},"priority":{"type":"string"}},"required":["title"]}}}
    ])
}

fn argument_text(args: &Value, key: &str, max_len: usize) -> R<String> {
    let text = args[key].as_str().map(str::trim).unwrap_or("");
    if text.is_empty() { return fail(format!("Missing tool argument: {key}")); }
    if text.len() > max_len { return fail(format!("Tool argument {key} is too long.")); }
    Ok(text.to_string())
}

fn execute_ollama_tool(core: &Core, name: &str, args: &Value) -> R<(Value, Option<ExecutedStep>)> {
    match name {
        "open_application" => {
            let query = argument_text(args, "name", 80)?;
            let target = desktop::resolve_application(&query).ok_or_else(|| AppErr::from("That application is not in the voice-safe allowlist."))?;
            let label = desktop::target_label(&target).to_string();
            let value = desktop::target_value(&target);
            desktop::open_target(&value)?;
            Ok((json!({"ok": true, "opened": label}), Some(ExecutedStep { op: name.into(), label: format!("Opened {label}"), page: None, item_id: None, target: None, undo: None })))
        }
        "open_website" => {
            let query = argument_text(args, "url_or_name", 300)?;
            let target = desktop::resolve_website(&query).ok_or_else(|| AppErr::from("Only valid http/https websites and supported aliases can be opened."))?;
            let label = desktop::target_label(&target).to_string();
            let value = desktop::target_value(&target);
            desktop::open_target(&value)?;
            Ok((json!({"ok": true, "opened": label}), Some(ExecutedStep { op: name.into(), label: format!("Opened {label}"), page: None, item_id: None, target: None, undo: None })))
        }
        "open_folder" => {
            let query = argument_text(args, "path_or_name", 400)?;
            let target = desktop::resolve_folder(&query).ok_or_else(|| AppErr::from("That folder was not found. Use an existing path or Desktop, Documents, Downloads, Pictures, Music, or Videos."))?;
            let label = desktop::target_label(&target).to_string();
            let value = desktop::target_value(&target);
            desktop::open_target(&value)?;
            Ok((json!({"ok": true, "opened": label}), Some(ExecutedStep { op: name.into(), label: format!("Opened the {label} folder"), page: None, item_id: None, target: None, undo: None })))
        }
        "search_files" => {
            let query = argument_text(args, "query", 120)?;
            let matches = desktop::search_files(&query, false);
            Ok((json!({"ok": true, "bounded": true, "matches": matches}), None))
        }
        "list_tasks" => {
            let tasks: Vec<Value> = items::list(core, "task")
                .unwrap_or_default()
                .into_iter()
                .filter(|t| !t.data["done"].as_bool().unwrap_or(false))
                .take(20)
                .map(|t| json!({"id": t.id, "title": t.data["title"], "due": t.data["due"], "priority": t.data["priority"]}))
                .collect();
            Ok((json!({"ok": true, "tasks": tasks}), None))
        }
        "create_task" => {
            let title = argument_text(args, "title", 240)?;
            Ok((json!({"ok": false, "needs_confirmation": true, "message": format!("I can prepare the task \"{title}\", but I need you to say the task command explicitly before I create it.")} ), None))
        }
        _ => fail(format!("Unregistered assistant tool: {name}")),
    }
}

async fn run_ollama_turn(core: &Core, user_text: &str, history: &[Value], model: &str) -> R<AiTurn> {
    let mut messages = vec![json!({"role": "system", "content": format!(
        "{}\nYou may call only the registered tools supplied by the host. Never claim an action happened unless the tool result says ok=true. Ask for confirmation for any write action. Keep the final reply concise and suitable for speech.",
        build_context(core)
    )})];
    for h in history.iter().rev().take(6).rev() {
        if let (Some(role), Some(content)) = (h["role"].as_str(), h["content"].as_str()) {
            if matches!(role, "user" | "assistant") && !content.trim().is_empty() {
                messages.push(json!({"role": role, "content": content}));
            }
        }
    }
    messages.push(json!({"role": "user", "content": user_text.trim()}));

    let client = reqwest::Client::builder().timeout(Duration::from_secs(90)).build()?;
    let mut steps = Vec::new();
    for _ in 0..4 {
        let response = client.post(format!("{OLLAMA_BASE}/api/chat"))
            .json(&json!({"model": model, "messages": messages.clone(), "stream": false, "tools": ollama_tools(), "options": {"temperature": 0.2, "num_predict": 260}}))
            .send().await.map_err(|e| AppErr::from(format!("Ollama request failed: {e}")))?;
        if !response.status().is_success() {
            return fail(format!("Ollama returned HTTP {}.", response.status().as_u16()));
        }
        let value: Value = response.json().await?;
        let message = value["message"].clone();
        let calls = message["tool_calls"].as_array().cloned().unwrap_or_default();
        if calls.is_empty() {
            let reply = message["content"].as_str().unwrap_or("").trim().to_string();
            return Ok(AiTurn {
                reply: if reply.is_empty() { steps.iter().map(|s: &ExecutedStep| s.label.as_str()).collect::<Vec<_>>().join(". ") } else { reply },
                steps, navigate_page: None, open_task_id: None, open_targets: Vec::new(), start_focus_mins: None,
            });
        }
        messages.push(message);
        for call in calls {
            let name = call["function"]["name"].as_str().unwrap_or("");
            let args = match &call["function"]["arguments"] {
                Value::String(s) => serde_json::from_str::<Value>(s).unwrap_or_else(|_| json!({})),
                v if v.is_object() => v.clone(),
                _ => json!({}),
            };
            let result = match execute_ollama_tool(core, name, &args) {
                Ok((result, step)) => { if let Some(step) = step { steps.push(step); } result }
                Err(e) => json!({"ok": false, "error": e.msg}),
            };
            messages.push(json!({"role": "tool", "tool_name": name, "content": result.to_string()}));
        }
    }
    fail("Ollama requested too many tool steps; the operation was stopped safely.")
}

pub async fn run_assistant_turn(
    core: &Core,
    state: &AssistantState,
    user_text: &str,
    history: &[Value],
) -> R<AiTurn> {
    let q = user_text.trim();
    if q.is_empty() {
        return fail("Please say or type a message.");
    }
    let provider = core.setting_str("voiceAiProvider").unwrap_or_else(|| "auto".into());
    let (ollama_online, models) = ollama_inventory().await;
    if provider != "bundled" && ollama_online {
        if let Some(model) = ollama_model(core, &models) {
            match run_ollama_turn(core, q, history, &model).await {
                Ok(turn) => return Ok(turn),
                Err(e) if provider == "ollama" => return Err(e),
                Err(_) => {},
            }
        }
        if provider == "ollama" {
            return fail("Ollama is running, but no local model is installed. Run `ollama pull llama3.2:3b` or choose a model in Voice settings.");
        }
    }
    if provider == "ollama" {
        return fail("Ollama is not running. Start Ollama and try again, or choose Auto fallback in Voice settings.");
    }
    let port = ensure_server(core, state).await?;

    let mut msgs = vec![json!({"role": "system", "content": build_context(core)})];
    for h in history.iter().rev().take(4).rev() {
        if let (Some(role), Some(content)) = (h["role"].as_str(), h["content"].as_str()) {
            if matches!(role, "user" | "assistant") && !content.trim().is_empty() {
                msgs.push(json!({"role": role, "content": content}));
            }
        }
    }
    msgs.push(json!({"role": "user", "content": q}));

    let body = json!({
        "messages": msgs,
        "temperature": 0.25,
        "max_tokens": 180,
        "response_format": {
            "type": "json_schema",
            "json_schema": {
                "name": "assistant_turn",
                "strict": true,
                "schema": {
                    "type": "object",
                    "additionalProperties": false,
                    "properties": {
                        "actions": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "additionalProperties": false,
                                "properties": {
                                    "op": { "type": "string", "enum": ["open_page","create_task","complete_task","create_note","open_shortcut","start_focus"] },
                                    "page": { "type": "string" },
                                    "title": { "type": "string" },
                                    "due": { "type": "string" },
                                    "priority": { "type": "string" },
                                    "body": { "type": "string" },
                                    "name": { "type": "string" },
                                    "minutes": { "type": "integer" }
                                },
                                "required": ["op"]
                            }
                        },
                        "reply": { "type": "string" }
                    },
                    "required": ["actions", "reply"]
                }
            }
        }
    });

    let url = format!("http://127.0.0.1:{port}/v1/chat/completions");
    let client = reqwest::Client::builder().timeout(Duration::from_secs(60)).build()?;
    let res = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| AppErr::from(format!("Local AI request failed: {e}")))?;
    if !res.status().is_success() {
        return fail(format!("Local AI returned HTTP {}.", res.status().as_u16()));
    }
    let v: Value = res.json().await?;
    let raw_content = v["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim();
    let parsed: Value = serde_json::from_str(raw_content).unwrap_or_else(|_| json!({"actions": [], "reply": raw_content}));
    let acts = parsed["actions"].as_array().cloned().unwrap_or_default();
    let mut turn = execute_ai_actions(core, &acts);
    let reply = parsed["reply"].as_str().unwrap_or("").trim().to_string();
    turn.reply = if reply.is_empty() {
        if turn.steps.is_empty() {
            "Done.".into()
        } else {
            turn.steps.iter().map(|s| s.label.as_str()).collect::<Vec<_>>().join(". ")
        }
    } else {
        reply
    };
    Ok(turn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    #[test]
    fn context_includes_open_tasks_and_skips_done() {
        let (c, _d) = test_core();
        items::save(&c, "task", None, json!({"title":"Prepare deck","due":"2026-12-22","done":false})).unwrap();
        items::save(&c, "task", None, json!({"title":"Already done","done":true})).unwrap();
        let ctx = build_context(&c);
        assert!(ctx.contains("Prepare deck"));
        assert!(!ctx.contains("Already done"));
    }

    #[test]
    fn ai_action_executor_creates_tasks_notes_and_opens_pages() {
        let (c, _d) = test_core();
        let acts = vec![
            json!({"op": "create_task", "title": "Pay power bill", "due": "2026-12-22", "priority": "H"}),
            json!({"op": "open_page", "page": "mail"}),
        ];
        let turn = execute_ai_actions(&c, &acts);
        assert_eq!(turn.steps.len(), 2);
        assert_eq!(turn.navigate_page.as_deref(), Some("mail"));
        assert_eq!(items::list(&c, "task").unwrap().len(), 1);
    }

    #[test]
    fn assets_are_mit_and_sha256_pinned() {
        for a in ASSETS {
            assert_eq!(a.license, "MIT");
            assert_eq!(a.sha256.len(), 64);
            assert!(a.url.starts_with("https://"));
        }
    }
}
