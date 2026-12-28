//! Command agent (v1.13). Groq may pick ONE registered tool. Rust validates its arguments, turns them
//! into a fixed command phrase, checks the phrase parses to the expected intent, then runs it through the
//! same deterministic resolver as typed commands. AI never runs shell, CMD or PowerShell.
use crate::ai;
use crate::core::*;
use crate::voice_intent::{self, VoiceAction, VoiceMatch};
use chrono::Local;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SYS: &str = "You are the command agent of My Desktop Hub, a Windows desktop app. If a tool fits the request, call exactly one tool. Use web_search only when the answer needs current information. Otherwise answer briefly in plain text. Never invent file names, people or results.";
const SEARCH_MODEL: &str = "openai/gpt-oss-20b";
const MAX_ARG: usize = 160;

/// (name, description, JSON parameters)
const TOOLS: [(&str, &str, &str); 16] = [
    ("open_app", "Open an installed app, website, folder or a page of this app by name.", r#"{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}"#),
    ("find_files", "Find files on this PC by name or words in the name.", r#"{"type":"object","properties":{"query":{"type":"string"}},"required":["query"]}"#),
    ("recent_files", "List recently changed documents or downloads.", r#"{"type":"object","properties":{"kind":{"type":"string","enum":["documents","downloads"]}},"required":["kind"]}"#),
    ("analyse_folder", "Folder size, file count and largest files.", r#"{"type":"object","properties":{"folder":{"type":"string"}},"required":["folder"]}"#),
    ("create_shortcut", "Create a desktop shortcut to an app, website, file or folder. The user confirms.", r#"{"type":"object","properties":{"target":{"type":"string"}},"required":["target"]}"#),
    ("create_task", "Add a to-do. The user confirms. when: e.g. 'tomorrow 5 pm'.", r#"{"type":"object","properties":{"title":{"type":"string"},"when":{"type":"string"}},"required":["title"]}"#),
    ("create_reminder", "Set a reminder at a time. The user confirms.", r#"{"type":"object","properties":{"text":{"type":"string"},"when":{"type":"string"}},"required":["text","when"]}"#),
    ("create_note", "Save a short note. The user confirms.", r#"{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}"#),
    ("show_tasks", "Show the task list.", r#"{"type":"object","properties":{"filter":{"type":"string","enum":["all","overdue"]}},"required":["filter"]}"#),
    ("show_calendar", "Show the calendar.", r#"{"type":"object","properties":{}}"#),
    ("day_summary", "Summary of today: tasks, events, mail.", r#"{"type":"object","properties":{}}"#),
    ("start_focus", "Start a focus timer.", r#"{"type":"object","properties":{}}"#),
    ("use_clipboard", "Summarise, explain, rewrite, proofread, translate or extract key points from the text the user copied.", r#"{"type":"object","properties":{"task":{"type":"string","enum":["summarise","explain","rewrite","proofread","translate","extract"]}},"required":["task"]}"#),
    ("draft_email", "Draft an email or message the user describes. Never sends.", r#"{"type":"object","properties":{"about":{"type":"string"}},"required":["about"]}"#),
    ("creator_app", "Video creator apps: vistora (edit video), vault_studio (make a travel video from clips), clipforge (make Shorts from a long video), assetvista (media library, find clips). Opens the Creator page; the user picks files there.", r#"{"type":"object","properties":{"app":{"type":"string","enum":["vistora","vault_studio","clipforge","assetvista"]}},"required":["app"]}"#),
    ("web_search", "Search the web for current information: news, prices, weather, opening hours, recent events.", r#"{"type":"object","properties":{"query":{"type":"string"}},"required":["query"]}"#),
];

pub fn tools_json() -> Value {
    Value::Array(
        TOOLS
            .iter()
            .map(|(n, d, p)| json!({"type": "function", "function": {"name": n, "description": d, "parameters": serde_json::from_str::<Value>(p).unwrap_or(json!({}))}}))
            .collect(),
    )
}

fn arg(args: &Value, k: &str, required: bool) -> R<String> {
    let raw = args.get(k).and_then(|v| v.as_str()).unwrap_or("");
    let s: String = raw.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() && required {
        return fail(format!("missing {k}"));
    }
    if s.chars().count() > MAX_ARG {
        return fail(format!("{k} is too long"));
    }
    Ok(s)
}
fn pick(args: &Value, k: &str, allowed: &[&str]) -> R<String> {
    let v = arg(args, k, true)?.to_lowercase();
    if allowed.contains(&v.as_str()) {
        Ok(v)
    } else {
        fail(format!("{k} must be one of {}", allowed.join(", ")))
    }
}

/// Fixed command phrase for a tool call, plus the intents that phrase is allowed to resolve to.
pub fn to_phrase(name: &str, args: &Value) -> R<(String, &'static [&'static str])> {
    const OPEN: &[&str] = &["OPEN_APPLICATION", "OPEN_WEBSITE", "OPEN_FOLDER", "OPEN_MAIL", "OPEN_HOME", "OPEN_FILES", "OPEN_FOCUS", "OPEN_SETTINGS", "OPEN_NOTES", "OPEN_WALLPAPERS", "SHOW_CALENDAR", "LIST_TASKS"];
    Ok(match name {
        "open_app" => (format!("open {}", arg(args, "name", true)?), OPEN),
        "find_files" => (format!("find files for {}", arg(args, "query", true)?), &["SEARCH_FILES"]),
        "recent_files" => (if pick(args, "kind", &["documents", "downloads"])? == "downloads" { "show my recent downloads" } else { "recent documents" }.into(), &["RECENT_FILES"]),
        "analyse_folder" => (format!("analyse {}", arg(args, "folder", true)?), &["ANALYSE_FOLDER"]),
        "create_shortcut" => (format!("create a desktop shortcut to {}", arg(args, "target", true)?), &["CREATE_SHORTCUT"]),
        "create_task" => (format!("create a task to {} {}", arg(args, "title", true)?, arg(args, "when", false)?).trim().to_string(), &["CREATE_TASK"]),
        "create_reminder" => (format!("remind me to {} {}", arg(args, "text", true)?, arg(args, "when", true)?), &["CREATE_REMINDER"]),
        "create_note" => (format!("create a note about {}", arg(args, "text", true)?), &["CREATE_NOTE"]),
        "show_tasks" => (if pick(args, "filter", &["all", "overdue"])? == "overdue" { "show overdue tasks" } else { "show my tasks" }.into(), &["SHOW_OVERDUE_TASKS", "LIST_TASKS"]),
        "show_calendar" => ("show my calendar".into(), &["SHOW_CALENDAR"]),
        "day_summary" => ("what is on my day".into(), &["DAY_SUMMARY"]),
        "start_focus" => ("start focus timer".into(), &["START_FOCUS"]),
        _ => return fail(format!("{name} is not a registered tool")),
    })
}

/// Tools that only open the AI tools box locally (the user sees the text and presses the button to send).
pub fn ai_tools_action(name: &str, args: &Value, transcript: &str) -> Option<R<VoiceAction>> {
    let (payload, msg) = match name {
        "use_clipboard" => match pick(args, "task", &["summarise", "explain", "rewrite", "proofread", "translate", "extract"]) {
            Ok(t) => (json!({"task": t, "clipboard": true}), "I put your copied text in AI tools. Check it, then press the button to send it to Groq.".to_string()),
            Err(e) => return Some(Err(e)),
        },
        "creator_app" => match pick(args, "app", &["vistora", "vault_studio", "clipforge", "assetvista"]) {
            Ok(a) => return Some(Ok(VoiceAction { kind: "navigate".into(), intent: "CREATOR".into(), intent_label: "Creator".into(), transcript: transcript.into(), message: "Opening Creator. Pick the file or folder there; nothing starts until you click.".into(), spoken: "Opening Creator.".into(), confirm: false, payload: json!({"page": "creator", "app": a}), candidates: vec![] })),
            Err(e) => return Some(Err(e)),
        },
        "draft_email" => match arg(args, "about", true) {
            Ok(a) => (json!({"task": "draft", "text": a}), "Your email idea is in AI tools. Press Draft email/message, then Open as email draft. Nothing is sent.".to_string()),
            Err(e) => return Some(Err(e)),
        },
        _ => return None,
    };
    Some(Ok(VoiceAction { kind: "open_ai_tools".into(), intent: "AI_TOOLS".into(), intent_label: "AI tools".into(), transcript: transcript.into(), message: msg.clone(), spoken: msg, confirm: false, payload, candidates: vec![] }))
}

/// Checks the phrase parses to an allowed intent, so a tool can never trigger a different action.
pub fn check_phrase(phrase: &str, allowed: &[&str]) -> R<()> {
    match voice_intent::parse_intent(phrase) {
        Some(c) if allowed.contains(&c.intent.as_str()) => Ok(()),
        _ => fail("That request did not match a safe action."),
    }
}

// ---------- usage (Groq rate-limit headers + local count) ----------
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub ready: bool,
    pub today: u64,
    pub limit: Option<u64>,
    pub remaining: Option<u64>,
    pub model: String,
    /// Unix seconds when Groq's daily request limit resets (from its headers), if known
    pub reset_at: Option<i64>,
}
static LAST: Mutex<Option<(u64, u64, Option<i64>)>> = Mutex::new(None);

/// Groq's reset header, e.g. "2m59.56s", "7.66s", "1h2m3s", "120ms" -> seconds.
pub fn parse_reset(s: &str) -> Option<f64> {
    let (mut total, mut num, mut any) = (0.0, String::new(), false);
    let mut chars = s.trim().chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() || c == '.' {
            num.push(c);
            continue;
        }
        let n: f64 = num.parse().ok()?;
        num.clear();
        let unit = if c == 'm' && chars.peek() == Some(&'s') {
            chars.next();
            0.001
        } else {
            match c {
                'h' => 3600.0,
                'm' => 60.0,
                's' => 1.0,
                _ => return None,
            }
        };
        total += n * unit;
        any = true;
    }
    (any && num.is_empty()).then_some(total)
}

fn header_u64(h: &reqwest::header::HeaderMap, k: &str) -> Option<u64> {
    h.get(k)?.to_str().ok()?.trim().parse().ok()
}
fn count_today(core: &Core) -> u64 {
    let day = Local::now().format("%Y-%m-%d").to_string();
    let v = core.setting("aiUsage").unwrap_or(json!({}));
    if v.get("day").and_then(|d| d.as_str()) == Some(day.as_str()) {
        v.get("n").and_then(|n| n.as_u64()).unwrap_or(0)
    } else {
        0
    }
}
fn bump(core: &Core) {
    let n = count_today(core) + 1;
    let _ = core.set_setting("aiUsage", &json!({"day": Local::now().format("%Y-%m-%d").to_string(), "n": n}));
}
pub fn usage(core: &Core) -> Usage {
    let last = *LAST.lock().unwrap();
    Usage { ready: ready(core).is_ok(), today: count_today(core), limit: last.map(|x| x.0), remaining: last.map(|x| x.1), model: ai::model(core, "groq"), reset_at: last.and_then(|x| x.2) }
}

fn ready(core: &Core) -> R<String> {
    if !ai::enabled(core) {
        return fail("AI is off. Turn it on in Settings → AI.");
    }
    let Some(k) = ai::key(core, "groq") else { return fail(if crate::edition::cloud_allowed() { "Add your free Groq key in Settings → AI." } else { "This edition uses only AI on your PC. Built-in commands still work." }) };
    if !ai::consent(core) {
        return fail("Accept the privacy notice in Settings → AI first.");
    }
    Ok(k)
}

async fn groq(core: &Core, body: Value) -> R<Value> {
    let k = ready(core)?;
    let r = core
        .http
        .post(format!("{}/chat/completions", core.ep.groq))
        .timeout(Duration::from_secs(45))
        .bearer_auth(k)
        .json(&body)
        .send()
        .await
        .map_err(|e| AppErr::from(if e.is_timeout() { "Groq timed out".to_string() } else if e.is_connect() { "Could not reach Groq. Check the internet connection.".to_string() } else { e.to_string() }))?;
    bump(core);
    let st = r.status().as_u16();
    let h = r.headers().clone();
    if let (Some(l), Some(rm)) = (header_u64(&h, "x-ratelimit-limit-requests"), header_u64(&h, "x-ratelimit-remaining-requests")) {
        let reset = h.get("x-ratelimit-reset-requests").and_then(|x| x.to_str().ok()).and_then(parse_reset).map(|s| chrono::Utc::now().timestamp() + s.ceil() as i64);
        *LAST.lock().unwrap() = Some((l, rm, reset));
    }
    let v: Value = r.json().await.unwrap_or(json!({}));
    match st {
        200 => Ok(v),
        401 | 403 => Err(http_err(st, "Groq did not accept the key. Check it in Settings → AI.")),
        429 => {
            let wait = h.get("retry-after").and_then(|x| x.to_str().ok()).map(|s| format!(" Try again in {s} s.")).unwrap_or_default();
            Err(http_err(st, format!("Groq free limit reached.{wait} Built-in commands still work.")))
        }
        _ => {
            let m: String = v.pointer("/error/message").and_then(|x| x.as_str()).unwrap_or("").chars().take(160).collect();
            Err(http_err(st, format!("Groq error {st} {m}").trim().to_string()))
        }
    }
}

fn search_models() -> Vec<String> {
    let cfg: Value = serde_json::from_str(include_str!("../../shared/ai-models.json")).unwrap_or(json!({}));
    let v: Vec<String> = cfg.get("search").and_then(|x| x.as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    if v.is_empty() { vec![SEARCH_MODEL.to_string()] } else { v }
}

/// Tries each model in order; moves on only for a limit or a retired/unavailable model. Leaves the used model in body["model"].
async fn with_fallback(core: &Core, body: &mut Value, models: Vec<String>) -> R<Value> {
    let mut last = None;
    for m in models {
        body["model"] = json!(m);
        match groq(core, body.clone()).await {
            Ok(v) => return Ok(v),
            Err(e) if ai::try_next_model(&e) => last = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap_or_else(|| AppErr::from("No Groq model is set up")))
}

/// Errors where another service may still answer: limit, outage, no connection, or no Groq key saved.
fn may_use_backup(core: &Core, e: &AppErr) -> bool {
    e.status == 429 || e.status >= 500 || e.status == 0 || ai::key(core, "groq").is_none()
}
/// Same request on OpenRouter's free models with the user's own key. Web search is not offered there.
async fn backup(core: &Core, body: &mut Value) -> R<Value> {
    let Some(k) = ai::backup_key(core) else { return fail("No backup AI") };
    body["model"] = json!(ai::model(core, "openrouter"));
    if let Some(t) = body["tools"].as_array_mut() {
        t.retain(|x| x.pointer("/function/name").and_then(|n| n.as_str()) != Some("web_search"));
    }
    let r = core
        .http
        .post(format!("{}/chat/completions", core.ep.openrouter))
        .timeout(Duration::from_secs(45))
        .bearer_auth(k)
        .header("HTTP-Referer", "https://mydesktophub.thestreamic.in")
        .header("X-Title", "MyDesktop Ultra")
        .json(&*body)
        .send()
        .await
        .map_err(|_| AppErr::from("Could not reach OpenRouter.".to_string()))?;
    let st = r.status().as_u16();
    let v: Value = r.json().await.unwrap_or(json!({}));
    match st {
        200 if v.get("error").is_none() => Ok(v),
        401 | 403 => Err(http_err(st, "OpenRouter did not accept the key.")),
        429 => Err(http_err(st, "OpenRouter free limit reached too.")),
        _ => Err(http_err(st, "OpenRouter did not answer.")),
    }
}

/// First tool call in a chat-completions response: (name, parsed arguments).
pub fn first_tool_call(v: &Value) -> Option<(String, Value)> {
    let f = v.pointer("/choices/0/message/tool_calls/0/function")?;
    let name = f.get("name")?.as_str()?.to_string();
    let args = match f.get("arguments") {
        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or(json!({})),
        Some(o @ Value::Object(_)) => o.clone(),
        _ => json!({}),
    };
    Some((name, args))
}

/// Removes browser-search citation marks like 【2†L6-L10】.
pub fn strip_cites(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '【' => depth += 1,
            '】' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let mut out = out.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    for p in [" .", " ,", " ;", " :", " !", " ?"] {
        out = out.replace(p, &p[1..]);
    }
    out.trim().to_string()
}

/// Up to 5 (title, url) pairs found anywhere under message.executed_tools.
pub fn sources(v: &Value) -> Vec<(String, String)> {
    fn walk(v: &Value, out: &mut Vec<(String, String)>) {
        match v {
            Value::Object(m) => {
                if let Some(u) = m.get("url").and_then(|x| x.as_str()).filter(|u| u.starts_with("https://") || u.starts_with("http://")) {
                    if !out.iter().any(|(_, x)| x == u) {
                        out.push((m.get("title").and_then(|x| x.as_str()).unwrap_or(u).to_string(), u.to_string()));
                    }
                }
                m.values().for_each(|x| walk(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = vec![];
    if let Some(t) = v.pointer("/choices/0/message/executed_tools") {
        walk(t, &mut out);
    }
    out.truncate(5);
    out
}

fn reply(text: String, transcript: &str, model: &str, cands: Vec<VoiceMatch>) -> VoiceAction {
    let turn = json!({"reply": text, "steps": [], "openTargets": [], "provider": "groq", "model": model});
    VoiceAction { kind: "ai_turn".into(), intent: "AI_CHAT".into(), intent_label: "Assistant".into(), transcript: transcript.into(), message: text.clone(), spoken: text, confirm: false, payload: turn, candidates: cands }
}

async fn web_search(core: &Core, query: &str, transcript: &str) -> R<VoiceAction> {
    let mut body = json!({"model": SEARCH_MODEL, "temperature": 0.2, "max_tokens": 1500, "reasoning_effort": "low",
        "tools": [{"type": "browser_search"}], "tool_choice": "required",
        "messages": [{"role": "system", "content": "Answer in at most 6 short sentences using current web results. Say when information may be out of date."}, {"role": "user", "content": query}]});
    let v = with_fallback(core, &mut body, search_models()).await?;
    let text = strip_cites(&ai::clean(v.pointer("/choices/0/message/content").and_then(|x| x.as_str()).unwrap_or("")));
    if text.is_empty() {
        return fail("Web search gave no answer. Try again.");
    }
    let cands = sources(&v).into_iter().enumerate().map(|(i, (t, u))| VoiceMatch { id: format!("src{i}"), kind: "web".into(), title: t, subtitle: u.clone(), target: Some(u), score: 1.0 }).collect();
    let used = body["model"].as_str().unwrap_or(SEARCH_MODEL).to_string();
    Ok(reply(format!("{text}\n\n— AI (Beta) · Groq web search · {used}"), transcript, &used, cands))
}

/// One agent turn for text the deterministic parser did not recognise.
pub async fn turn(core: &Core, text: &str, history: &[Value]) -> R<VoiceAction> {
    let t0 = Instant::now();
    let model = ai::model(core, "groq");
    let mut msgs = vec![json!({"role": "system", "content": SYS})];
    for h in history.iter().rev().take(4).rev() {
        let role = h.get("role").and_then(|x| x.as_str()).filter(|r| *r == "user" || *r == "assistant");
        let content: String = h.get("content").and_then(|x| x.as_str()).unwrap_or("").chars().take(500).collect();
        if let (Some(role), false) = (role, content.is_empty()) {
            msgs.push(json!({"role": role, "content": content}));
        }
    }
    msgs.push(json!({"role": "user", "content": text.chars().take(4000).collect::<String>()}));
    let mut body = json!({"model": model, "temperature": 0.2, "max_tokens": 800, "messages": msgs, "tools": tools_json(), "tool_choice": "auto"});
    let mut via = "Groq";
    let v = match with_fallback(core, &mut body, ai::model_order(core, "groq", "text")).await {
        Ok(v) => v,
        Err(e) if may_use_backup(core, &e) && ai::backup_key(core).is_some() => {
            via = "OpenRouter (backup)";
            backup(core, &mut body).await.map_err(|b| http_err(e.status, format!("{} {}", e.msg, b.msg)))?
        }
        Err(e) => return Err(e),
    };
    let model = v.get("model").and_then(|x| x.as_str()).filter(|_| via != "Groq").or(body["model"].as_str()).unwrap_or(&model).to_string();
    if let Some((name, args)) = first_tool_call(&v) {
        if name == "web_search" {
            let q = arg(&args, "query", true).unwrap_or_else(|_| text.chars().take(MAX_ARG).collect());
            return web_search(core, &q, text).await;
        }
        if let Some(r) = ai_tools_action(&name, &args, text) {
            return Ok(r.unwrap_or_else(|e| reply(format!("I couldn't do that safely ({}).", e.msg), text, &model, vec![])));
        }
        let (phrase, allowed) = match to_phrase(&name, &args) {
            Ok(x) => x,
            Err(e) => return Ok(reply(format!("I couldn't do that safely ({}).", e.msg), text, &model, vec![])),
        };
        if let Err(e) = check_phrase(&phrase, allowed) {
            return Ok(reply(e.msg, text, &model, vec![]));
        }
        let mut a = voice_intent::resolve_command(core, &phrase)?;
        a.transcript = text.into();
        return Ok(a);
    }
    let content = ai::clean(v.pointer("/choices/0/message/content").and_then(|x| x.as_str()).unwrap_or(""));
    if content.is_empty() {
        return fail(format!("{model} gave no answer. Pick another model in Settings → AI."));
    }
    let _ = t0;
    Ok(reply(format!("{content}\n\n— AI (Beta) · {via} · {model}"), text, &model, vec![]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    #[test]
    fn every_tool_phrase_parses_to_its_intent() {
        let cases = [
            ("open_app", json!({"name": "Spotify"})),
            ("open_app", json!({"name": "Gmail"})),
            ("find_files", json!({"query": "invoice march"})),
            ("recent_files", json!({"kind": "downloads"})),
            ("recent_files", json!({"kind": "documents"})),
            ("analyse_folder", json!({"folder": "downloads"})),
            ("create_shortcut", json!({"target": "Spotify"})),
            ("create_task", json!({"title": "buy milk", "when": "tomorrow"})),
            ("create_task", json!({"title": "send invoice"})),
            ("create_reminder", json!({"text": "call home", "when": "at 5 pm"})),
            ("create_note", json!({"text": "packing list"})),
            ("show_tasks", json!({"filter": "overdue"})),
            ("show_tasks", json!({"filter": "all"})),
            ("show_calendar", json!({})),
            ("day_summary", json!({})),
            ("start_focus", json!({})),
        ];
        for (n, a) in cases {
            let (p, allowed) = to_phrase(n, &a).unwrap();
            assert!(check_phrase(&p, allowed).is_ok(), "{n} -> {p:?} parsed to {:?}", voice_intent::parse_intent(&p).map(|c| c.intent.as_str()));
        }
        assert_eq!(TOOLS.len(), tools_json().as_array().unwrap().len());
    }

    #[test]
    fn saved_answers_are_reused_and_keyed_by_task_and_text() {
        let (c, _d) = test_core();
        let k = ai::cache_key("summarise", "", "hello");
        assert_ne!(k, ai::cache_key("translate", "", "hello"));
        assert!(ai::cache_get(&c, &k, 60).is_none());
        let r = ai::Reply { text: "hi".into(), cached: false, provider: "groq".into(), model: "m".into(), ms: 5, truncated: false };
        ai::cache_put(&c, &k, &r);
        let got = ai::cache_get(&c, &k, 60).unwrap();
        assert!(got.cached && got.text == "hi" && got.ms == 0);
    }

    #[test]
    fn reset_header_parses() {
        assert_eq!(parse_reset("2m59.5s"), Some(179.5));
        assert_eq!(parse_reset("1h2m3s"), Some(3723.0));
        assert_eq!(parse_reset("120ms"), Some(0.12));
        assert_eq!(parse_reset("7.66s"), Some(7.66));
        assert_eq!(parse_reset("soon"), None);
    }

    #[tokio::test]
    async fn falls_back_to_next_model_on_limit_or_retired_model() {
        let srv = Srv::start(|req| {
            if req.contains("\"openai/gpt-oss-120b\"") {
                (429, r#"{"error":{"message":"limit"}}"#.into())
            } else {
                (200, r#"{"choices":[{"message":{"content":"Hello from the backup model"}}]}"#.into())
            }
        })
        .await;
        let (c, _d, _) = test_core_ep(Endpoints { groq: srv.base.clone(), ..Default::default() });
        setup(&c);
        c.set_setting("aiModel_groq", &json!("openai/gpt-oss-120b")).unwrap();
        let a = turn(&c, "tell me a fun fact", &[]).await.unwrap();
        assert!(a.message.contains("Hello from the backup model") && a.message.contains("gpt-oss-20b"), "{}", a.message);
        assert_eq!(srv.count("POST"), 2);
    }

    #[tokio::test]
    async fn openrouter_answers_when_groq_limit_is_reached_with_free_models_only() {
        let groq = Srv::start(|_| (429, r#"{"error":{"message":"limit"}}"#.into())).await;
        let or = Srv::start(|req| {
            assert!(req.contains("\"openrouter/free\"") && !req.contains("\"name\":\"web_search\"") && !req.contains("gsk_test"), "{req}");
            (200, r#"{"model":"some/model:free","choices":[{"message":{"content":"Backup says hello"}}]}"#.into())
        })
        .await;
        let (c, _d, _) = test_core_ep(Endpoints { groq: groq.base.clone(), openrouter: or.base.clone(), ..Default::default() });
        setup(&c);
        assert!(turn(&c, "tell me a fun fact", &[]).await.is_err());
        assert_eq!(or.count("POST"), 0, "no OpenRouter key, nothing sent there");
        c.secrets.set("ai:openrouter", "sk-or-test").unwrap();
        c.set_setting("aiModel_openrouter", &json!("vendor/paid-model")).unwrap();
        let a = turn(&c, "tell me a fun fact", &[]).await.unwrap();
        assert!(a.message.contains("Backup says hello") && a.message.contains("OpenRouter (backup) · some/model:free"), "{}", a.message);
        let r = ai::chat(&c, "s", "u", 100, false).await.unwrap();
        assert_eq!(r.provider, "openrouter");
        c.set_setting("aiConsent", &json!(false)).unwrap();
        let n = or.count("POST");
        assert!(turn(&c, "hello", &[]).await.is_err() && or.count("POST") == n, "no consent, nothing sent");
    }

    #[test]
    fn ai_tools_tools_never_send() {
        let a = ai_tools_action("use_clipboard", &json!({"task": "summarise"}), "sum this").unwrap().unwrap();
        assert_eq!((a.kind.as_str(), a.payload["clipboard"].as_bool()), ("open_ai_tools", Some(true)));
        assert!(ai_tools_action("use_clipboard", &json!({"task": "delete"}), "x").unwrap().is_err());
        let d = ai_tools_action("draft_email", &json!({"about": "ask Ana for the March invoice"}), "x").unwrap().unwrap();
        assert_eq!(d.payload["task"], "draft");
        assert!(ai_tools_action("open_app", &json!({}), "x").is_none());
        let c = ai_tools_action("creator_app", &json!({"app": "clipforge"}), "make shorts").unwrap().unwrap();
        assert_eq!((c.kind.as_str(), c.payload["page"].as_str()), ("navigate", Some("creator")));
        assert!(ai_tools_action("creator_app", &json!({"app": "cmd"}), "x").unwrap().is_err());
    }

    #[test]
    fn bad_arguments_are_refused() {
        assert!(to_phrase("run_shell", &json!({"cmd": "del *"})).is_err());
        assert!(to_phrase("open_app", &json!({})).is_err());
        assert!(to_phrase("recent_files", &json!({"kind": "system32"})).is_err());
        assert!(to_phrase("open_app", &json!({"name": "x".repeat(200)})).is_err());
        let (p, _) = to_phrase("create_note", &json!({"text": "a\nb\u{0}c"})).unwrap();
        assert_eq!(p, "create a note about a b c");
        // an argument that tries to smuggle a different command still has to parse as the tool's intent
        let (p, allowed) = to_phrase("find_files", &json!({"query": "x"})).unwrap();
        assert!(check_phrase(&p, allowed).is_ok());
        assert!(check_phrase("create a task to x", &["SEARCH_FILES"]).is_err());
    }

    #[test]
    fn parses_tool_calls_sources_and_citations() {
        let v = json!({"choices":[{"message":{"tool_calls":[{"function":{"name":"open_app","arguments":"{\"name\":\"Spotify\"}"}}]}}]});
        assert_eq!(first_tool_call(&v), Some(("open_app".into(), json!({"name":"Spotify"}))));
        assert_eq!(strip_cites("Sunny 【0†L1-L3】today."), "Sunny today.");
        let w = json!({"choices":[{"message":{"executed_tools":[{"search_results":{"results":[{"title":"BBC","url":"https://bbc.co.uk/a"},{"url":"https://met.ie"},{"url":"javascript:x"}]}}]}}]});
        assert_eq!(sources(&w), vec![("BBC".into(), "https://bbc.co.uk/a".into()), ("https://met.ie".into(), "https://met.ie".into())]);
    }

    fn setup(c: &Core) {
        c.set_setting("aiEnabled", &json!(true)).unwrap();
        c.set_setting("aiConsent", &json!(true)).unwrap();
        c.set_setting("aiConsentVersion", &json!(crate::edition::CONSENT_VERSION)).unwrap();
        c.secrets.set("ai:groq", "gsk_test").unwrap();
    }

    #[tokio::test]
    async fn turn_runs_a_validated_tool_through_the_parser() {
        let srv = Srv::start(|_| (200, "@@x-ratelimit-limit-requests: 100\nx-ratelimit-remaining-requests: 97\n\n{\"choices\":[{\"message\":{\"tool_calls\":[{\"function\":{\"name\":\"show_tasks\",\"arguments\":\"{\\\"filter\\\":\\\"overdue\\\"}\"}}]}}]}".into())).await;
        let (c, _d, _) = test_core_ep(Endpoints { groq: srv.base.clone(), ..Default::default() });
        assert!(turn(&c, "what's late?", &[]).await.is_err(), "AI off must not call Groq");
        assert_eq!(srv.count("POST"), 0);
        setup(&c);
        let a = turn(&c, "what's late?", &[json!({"role":"user","content":"hi"})]).await.unwrap();
        assert_eq!(a.intent, "SHOW_OVERDUE_TASKS");
        assert_eq!(a.transcript, "what's late?");
        let req = srv.log.lock().unwrap()[0].clone();
        assert!(req.contains("Bearer gsk_test") && req.contains("\"tools\"") && req.contains("web_search"));
        let u = usage(&c);
        assert_eq!((u.limit, u.remaining, u.today), (Some(100), Some(97), 1));
    }

    #[tokio::test]
    async fn web_search_and_limits() {
        let srv = Srv::start(|req| {
            if req.contains("browser_search") {
                (200, r#"{"choices":[{"message":{"content":"It is 9 °C in Dublin 【1†L2】.","executed_tools":[{"search_results":{"results":[{"title":"Met Éireann","url":"https://www.met.ie"}]}}]}}]}"#.into())
            } else if req.contains("rate me") {
                (429, "@@retry-after: 7\n\n{\"error\":{\"message\":\"limit\"}}".into())
            } else {
                (200, r#"{"choices":[{"message":{"tool_calls":[{"function":{"name":"web_search","arguments":"{\"query\":\"Dublin weather now\"}"}}]}}]}"#.into())
            }
        })
        .await;
        let (c, _d, _) = test_core_ep(Endpoints { groq: srv.base.clone(), ..Default::default() });
        setup(&c);
        let a = turn(&c, "weather in Dublin?", &[]).await.unwrap();
        assert!(a.message.starts_with("It is 9 °C in Dublin.") && a.message.contains("AI (Beta) · Groq web search"));
        assert_eq!(a.candidates[0].target.as_deref(), Some("https://www.met.ie"));
        let e = turn(&c, "rate me", &[]).await.unwrap_err();
        assert!(e.msg.contains("Try again in 7 s"), "{}", e.msg);
        assert_eq!(usage(&c).today, 4, "a limit on one model tries the next model too");
    }

    #[tokio::test]
    async fn unknown_tool_is_refused_without_running() {
        let srv = Srv::start(|_| (200, r#"{"choices":[{"message":{"tool_calls":[{"function":{"name":"delete_files","arguments":"{}"}}]}}]}"#.into())).await;
        let (c, _d, _) = test_core_ep(Endpoints { groq: srv.base.clone(), ..Default::default() });
        setup(&c);
        let a = turn(&c, "clean my pc", &[]).await.unwrap();
        assert_eq!(a.kind, "ai_turn");
        assert!(a.message.contains("couldn't do that safely"));
    }
}
