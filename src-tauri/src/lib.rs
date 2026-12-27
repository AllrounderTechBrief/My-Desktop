mod cal;
mod core;
mod creator;
mod screen;
mod edition;
mod organiser;
mod desktop;
mod winlayout;
mod desk;
mod extras;
mod gcal;
mod google;
mod gsync;
mod ics;
mod items;
mod mcp;
mod msgraph;
mod supa;
mod toolkit;
mod agent;
mod ai;
mod attach;
mod voice;
mod voice_ai;
mod voice_intent;
mod voice_models;
mod voice_wake;
mod wp;
#[cfg(test)]
mod testutil;

use crate::core::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

type S<'a> = State<'a, Arc<Core>>;
type VS<'a> = State<'a, Arc<voice::VoiceState>>;
type AS<'a> = State<'a, Arc<voice_ai::AssistantState>>;
type WS<'a> = State<'a, Arc<voice_wake::WakeState>>;

const DEFAULT_VOICE_SHORTCUT: &str = "Ctrl+Shift+Space";

fn register_voice_shortcut(app: &AppHandle, shortcut: &str) -> R<()> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let sc_str = if shortcut.trim().is_empty() { DEFAULT_VOICE_SHORTCUT } else { shortcut.trim() };
    let sc: Shortcut = sc_str
        .parse()
        .map_err(|_| AppErr::from(format!("Could not understand shortcut \"{sc_str}\". Try e.g. Ctrl+Shift+Space.")))?;
    let r = gs
        .on_shortcut(sc, |app, _sc, event| match event.state() {
            ShortcutState::Pressed => {
                let _ = app.emit("voice-hotkey", json!({"state": "pressed"}));
            }
            ShortcutState::Released => {
                let _ = app.emit("voice-hotkey", json!({"state": "released"}));
            }
        })
        .map_err(|e| AppErr::from(format!("Could not register shortcut \"{sc_str}\": {e}")));
    register_quick_shortcut(app);
    register_look_shortcut(app);
    r
}

/// Ultra: Ctrl+Alt+L looks at the window in front, then opens the preview in the main window.
const LOOK_SHORTCUT: &str = "Ctrl+Alt+L";
fn register_look_shortcut(app: &AppHandle) {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
    let Ok(sc) = LOOK_SHORTCUT.parse::<Shortcut>() else { return };
    let gs = app.global_shortcut();
    if gs.is_registered(sc) {
        return;
    }
    if let Err(e) = gs.on_shortcut(sc, |app, _sc, ev| {
        if ev.state() == ShortcutState::Pressed {
            let a = app.clone();
            tauri::async_runtime::spawn(async move {
                let r = look_now(&a).await;
                show_main(&a);
                let _ = a.emit("screen-look", match r { Ok(c) => json!({"capture": c}), Err(e) => json!({"error": e.msg}) });
            });
        }
    }) {
        eprintln!("look shortcut: {e}");
    }
}
async fn look_now(app: &AppHandle) -> R<screen::Capture> {
    let extra: Vec<String> = app.try_state::<Arc<Core>>().and_then(|c| c.setting_str("ultraBlockApps")).unwrap_or_default().split(',').map(String::from).collect();
    tauri::async_runtime::spawn_blocking(move || screen::capture(&extra)).await.map_err(|e| AppErr::from(e.to_string()))?.map_err(AppErr::from)
}
/// Button version: hides this window briefly so the window behind it is captured.
#[tauri::command]
async fn screen_look(app: AppHandle) -> R<screen::Capture> {
    let w = app.get_webview_window("main");
    if let Some(w) = &w {
        let _ = w.minimize();
    }
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let r = look_now(&app).await;
    show_main(&app);
    r
}
/// Phase 2: AI picks one listed control; a click-through box is drawn around it. Ultra never clicks.
#[tauri::command]
async fn screen_point(app: AppHandle, s: S<'_>, app_name: String, title: String, controls: Vec<screen::Control>, question: String) -> R<Value> {
    if controls.is_empty() {
        return fail("This window doesn't list its buttons to Windows, so I can't point. Use the text answer instead.");
    }
    let (sys, user) = screen::pick_prompt(&controls, &app_name, &title, &question);
    let r = ai::chat(&s, &sys, &user, 300, true).await?;
    let (idx, say) = screen::parse_pick(&r.text, controls.len());
    let Some(i) = idx else { return Ok(json!({"found": false, "say": if say.is_empty() { "I couldn't find that button here.".into() } else { say }})) };
    let c = &controls[i];
    if let Some(w) = app.get_webview_window("hint") {
        let _ = w.close();
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.minimize();
    }
    let pad = 8;
    let q: String = say.chars().map(|ch| if ch.is_ascii_alphanumeric() || ch == ' ' { ch } else { ' ' }).collect();
    let url = format!("index.html?hint={}", q.trim().replace(' ', "+"));
    let w = tauri::WebviewWindowBuilder::new(&app, "hint", tauri::WebviewUrl::App(url.into()))
        .title("Ultra hint").decorations(false).transparent(true).shadow(false).always_on_top(true).skip_taskbar(true).resizable(false).focused(false).visible(false)
        .build()?;
    let _ = w.set_position(tauri::PhysicalPosition::new(c.x - pad, c.y - pad - 34));
    let _ = w.set_size(tauri::PhysicalSize::new((c.w + 2 * pad).max(220) as u32, (c.h + 2 * pad + 34) as u32));
    let _ = w.set_ignore_cursor_events(true);
    let _ = w.show();
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(20)).await;
        if let Some(w) = a.get_webview_window("hint") {
            let _ = w.close();
        }
    });
    Ok(json!({"found": true, "say": say, "name": c.name}))
}
#[tauri::command]
fn edition_info() -> serde_json::Value {
    serde_json::json!({"edition": edition::EDITION, "consentVersion": edition::CONSENT_VERSION})
}
/// Opens the user's own mail app with the consent e-mail to the owner. Nothing is sent by Ultra.
#[tauri::command]
fn tester_consent_email(name: String) -> R<()> {
    let url = edition::consent_mailto(&name)?;
    if let Ok(mut c) = arboard::Clipboard::new() {
        let _ = c.set_text(format!("{}\n\n{}", edition::consent_subject(), edition::consent_body(&name)));
    }
    #[cfg(windows)]
    {
        desktop::hidden_command("explorer.exe").arg(&url).spawn()?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        fail("E-mail opens only on Windows.")
    }
}
/// Copies text to the clipboard and opens the user's own AI site from a fixed list. Ultra sends nothing.
#[tauri::command]
async fn ask_own_ai(app: AppHandle, target: String, text: String) -> R<()> {
    let u = edition::own_ai_url(&target)?;
    arboard::Clipboard::new().and_then(|mut c| c.set_text(text)).map_err(|_| AppErr::from("Could not copy to the clipboard.".to_string()))?;
    app.opener().open_url(u, None::<&str>)?;
    Ok(())
}
#[tauri::command]
async fn screen_hint_close(app: AppHandle) -> R<()> {
    if let Some(w) = app.get_webview_window("hint") {
        let _ = w.close();
    }
    Ok(())
}
#[tauri::command]
async fn screen_ask(s: S<'_>, app_name: String, title: String, text: String, question: String) -> R<ai::Reply> {
    let (sys, user) = screen::prompt(&app_name, &title, &text, &question);
    ai::chat(&s, &sys, &user, 900, false).await
}

/// Labs: floating quick bar. Ctrl+Alt+Space, because Ctrl+Space selects a column in Excel and switches some keyboards.
const QUICK_SHORTCUT: &str = "Ctrl+Alt+Space";
fn register_quick_shortcut(app: &AppHandle) {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
    let on = app.try_state::<Arc<Core>>().and_then(|c| c.setting("labsQuickBar")).and_then(|v| v.as_bool()).unwrap_or(false);
    let Ok(sc) = QUICK_SHORTCUT.parse::<Shortcut>() else { return };
    let gs = app.global_shortcut();
    if gs.is_registered(sc) {
        let _ = gs.unregister(sc);
    }
    if !on {
        if let Some(w) = app.get_webview_window("quick") {
            let _ = w.close();
        }
        return;
    }
    if let Err(e) = gs.on_shortcut(sc, |app, _sc, ev| {
        if ev.state() == ShortcutState::Pressed {
            let a = app.clone();
            tauri::async_runtime::spawn(async move { toggle_quick(&a) });
        }
    }) {
        eprintln!("quick bar shortcut: {e}");
    }
}
fn toggle_quick(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        if w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.set_focus();
        }
        return;
    }
    if let Err(e) = tauri::WebviewWindowBuilder::new(app, "quick", tauri::WebviewUrl::App("index.html".into()))
        .title("Quick bar")
        .inner_size(620.0, 230.0)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .center()
        .focused(true)
        .build()
    {
        eprintln!("quick bar: {e}");
    }
}

fn res_dir(app: &AppHandle) -> PathBuf {
    app.path().resource_dir().unwrap_or_default()
}
fn open_any(app: &AppHandle, t: &str) -> R<()> {
    match extras::classify(t)? {
        extras::Target::Url(u) => app.opener().open_url(u, None::<&str>)?,
        extras::Target::Path(p) => app.opener().open_path(p.to_string_lossy(), None::<&str>)?,
    }
    Ok(())
}
fn allow_dir(app: &AppHandle, p: &str) {
    if !p.is_empty() {
        let _ = app.asset_protocol_scope().allow_directory(p, true);
    }
}
fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
async fn cycle(c: &Arc<Core>) -> R<()> {
    let g = if c.setting_str("tasksAccount").is_some() { gsync::sync_account(c).await } else { Ok(()) };
    if supa::config(c).is_some() {
        supa::sync_now(c).await
    } else {
        g
    }
}

// ---------- data ----------
#[tauri::command]
async fn items_list(s: S<'_>, kind: String) -> R<Vec<Item>> {
    items::list(&s, &kind)
}
#[tauri::command]
async fn item_save(s: S<'_>, kind: String, id: Option<String>, data: Value) -> R<Item> {
    items::save(&s, &kind, id, data)
}
#[tauri::command]
async fn item_delete(s: S<'_>, id: String) -> R<()> {
    items::delete(&s, &id)
}
#[tauri::command]
async fn task_complete(s: S<'_>, id: String, done: bool) -> R<Item> {
    items::complete(&s, &id, done)
}
#[tauri::command]
async fn search(s: S<'_>, q: String) -> R<Vec<items::Hit>> {
    items::search(&s, &q)
}
#[tauri::command]
async fn toolkit_catalog() -> R<toolkit::Catalog> {
    toolkit::catalog()
}
#[tauri::command]
async fn toolkit_detect() -> R<toolkit::Detect> {
    tauri::async_runtime::spawn_blocking(toolkit::detect).await.map_err(|e| AppErr::from(e.to_string()))?
}
#[tauri::command]
async fn toolkit_install(app: AppHandle, app_ids: Vec<String>) -> R<()> {
    toolkit::install(app_ids, move |v| {
        let _ = app.emit("toolkit-progress", v);
    })
}
#[tauri::command]
async fn toolkit_cancel() -> R<()> {
    toolkit::cancel();
    Ok(())
}
#[tauri::command]
async fn toolkit_open_url(app: AppHandle, app_id: String) -> R<()> {
    let u = toolkit::safe_url(&toolkit::find(&app_id)?.official_url)?;
    app.opener().open_url(u, None::<&str>)?;
    Ok(())
}
#[tauri::command]
async fn toolkit_open_store(app: AppHandle, app_id: String) -> R<()> {
    let a = toolkit::find(&app_id)?;
    let u = match a.ms_store_id.as_deref() {
        Some(id) => toolkit::store_uri(id)?,
        None => toolkit::safe_url(&a.official_url)?,
    };
    app.opener().open_url(u, None::<&str>)?;
    Ok(())
}
#[tauri::command]
async fn toolkit_ai_configured(s: S<'_>) -> R<Value> {
    Ok(json!({"groq": s.secrets.get("ai:groq").is_some(), "openrouter": s.secrets.get("ai:openrouter").is_some()}))
}
#[tauri::command]
async fn creator_status(s: S<'_>) -> R<Vec<creator::AppStatus>> {
    Ok(creator::status(&s, &creator::Env::real()))
}
#[tauri::command]
async fn creator_set_path(s: S<'_>, id: String, path: Option<String>) -> R<()> {
    match path {
        Some(p) => {
            let pb = creator::check_user_path(&id, &p)?;
            s.set_setting(&format!("creatorPath_{id}"), &json!(pb.display().to_string()))
        }
        None => s.set_setting(&format!("creatorPath_{id}"), &json!("")),
    }
}
#[tauri::command]
async fn creator_launch(s: S<'_>, id: String, req: Value) -> R<Value> {
    creator::launch(&s, &id, &req)
}
#[tauri::command]
async fn creator_progress(out: String) -> R<Option<String>> {
    Ok(creator::progress(&out))
}
#[tauri::command]
async fn mcp_info() -> R<Value> {
    let exe = std::env::current_exe()?.display().to_string();
    let cfg = mcp::claude_config_path();
    Ok(json!({"exe": exe, "snippet": serde_json::to_string_pretty(&json!({"mcpServers": {mcp::SERVER: {"command": exe, "args": ["--mcp"]}}}))?,
        "claudeFound": cfg.parent().is_some_and(|d| d.is_dir()), "connected": mcp::claude_connected(&cfg), "configPath": cfg.display().to_string()}))
}
#[tauri::command]
async fn mcp_connect_claude() -> R<()> {
    let exe = std::env::current_exe()?.display().to_string();
    mcp::connect_claude(&mcp::claude_config_path(), &exe)
}
#[tauri::command]
async fn quick_ask(app: AppHandle, text: String) -> R<()> {
    let t: String = text.trim().chars().take(2000).collect();
    if t.is_empty() {
        return Ok(());
    }
    show_main(&app);
    app.emit("quick-ask", json!({"text": t}))?;
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.hide();
    }
    Ok(())
}
#[tauri::command]
async fn quick_hide(app: AppHandle) -> R<()> {
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.hide();
    }
    Ok(())
}
#[tauri::command]
async fn quickbar_set(app: AppHandle, s: S<'_>, on: bool) -> R<()> {
    s.set_setting("labsQuickBar", &json!(on))?;
    register_quick_shortcut(&app);
    Ok(())
}
#[tauri::command]
async fn auto_backups_list(s: S<'_>) -> R<Vec<(String, String)>> {
    Ok(items::auto_backups(&s))
}
/// Technical details a user can paste into a bug report. Never includes keys, tokens, names, mail or file contents.
#[tauri::command]
async fn debug_info(s: S<'_>) -> R<String> {
    let st = ai::status(&s);
    let n = |sql: &str| s.db(|c| Ok(c.query_row(sql, [], |r| r.get::<_, i64>(0))?)).unwrap_or(-1);
    Ok(serde_json::to_string_pretty(&json!({
        "app": env!("CARGO_PKG_VERSION"), "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
        "aiEnabled": st.enabled, "aiKeySaved": st.keys.get("groq"), "aiModel": st.models.get("groq"),
        "accounts": n("SELECT COUNT(*) FROM accounts"), "items": n("SELECT COUNT(*) FROM items WHERE deleted_at IS NULL"),
        "autoBackups": items::auto_backups(&s).len(), "legal": s.setting("legalAccepted").and_then(|v| v.get("version").cloned()),
        "lastRunVersion": s.setting_str("lastRunVersion"),
    }))?)
}
#[tauri::command]
async fn clip_text_get() -> R<String> {
    let t = arboard::Clipboard::new().and_then(|mut c| c.get_text()).map_err(|_| AppErr::from("The clipboard has no text. Copy some text first.".to_string()))?;
    if t.trim().is_empty() {
        return fail("The clipboard has no text. Copy some text first.");
    }
    Ok(t.chars().take(100_000).collect())
}
#[tauri::command]
async fn email_draft(text: String) -> R<bool> {
    desktop::open_email_draft(&text)
}
#[tauri::command]
async fn agent_usage(s: S<'_>) -> R<agent::Usage> {
    Ok(agent::usage(&s))
}
#[tauri::command]
async fn ai_status(s: S<'_>) -> R<ai::Status> {
    Ok(ai::status(&s))
}
#[tauri::command]
async fn ai_models(s: S<'_>, provider: String) -> R<Vec<String>> {
    ai::models(&s, &provider).await
}
#[tauri::command]
async fn ai_test(s: S<'_>, provider: String) -> R<ai::Reply> {
    if !ai::PROVIDERS.contains(&provider.as_str()) {
        return fail("Unknown provider");
    }
    ai::chat_on(&s, &[provider], "Reply with the single word OK.", "Test", 20, false).await
}
#[tauri::command]
async fn ai_run(s: S<'_>, task: String, text: String, lang: Option<String>) -> R<ai::Reply> {
    ai::run(&s, &task, &text, lang.as_deref()).await
}
#[tauri::command]
async fn ai_quick_add(s: S<'_>, text: String) -> R<ai::QuickTask> {
    Ok(ai::quick_add(&s, &text).await?.0)
}
#[tauri::command]
async fn ai_briefing(s: S<'_>, use_ai: bool) -> R<ai::Briefing> {
    ai::briefing(&s, use_ai).await
}
#[tauri::command]
async fn toolkit_ai_key_set(s: S<'_>, provider: String, api_key: Option<String>) -> R<()> {
    if api_key.is_some() && !edition::cloud_allowed() {
        return fail("This edition uses only AI on your PC. Cloud AI keys are not used.");
    }
    let acct = toolkit::ai_account(&provider)?;
    match api_key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) {
        Some(k) if k.len() <= 512 && !k.chars().any(char::is_whitespace) => s.secrets.set(acct, &k),
        Some(_) => fail("That key does not look right"),
        None => {
            s.secrets.del(acct);
            Ok(())
        }
    }
}
#[tauri::command]
async fn settings_get(s: S<'_>) -> R<Value> {
    s.settings_all()
}
#[tauri::command]
async fn setting_set(app: AppHandle, s: S<'_>, key: String, value: Value) -> R<()> {
    if key.is_empty() {
        return fail("Setting key is required");
    }
    if key == "desktopMode" {
        return desk::set(&app, s.inner(), value.as_bool().unwrap_or(false));
    }
    s.set_setting(&key, &value)?;
    if key == "wpLocalFolder" {
        allow_dir(&app, value.as_str().unwrap_or(""));
    }
    if key == "tasksAccount" {
        s.kick.notify_one();
    }
    Ok(())
}

// ---------- shell ----------
#[tauri::command]
async fn open_target(app: AppHandle, target: String) -> R<()> {
    open_any(&app, &target)
}
#[tauri::command]
async fn open_downloads(app: AppHandle) -> R<()> {
    let d = dirs::download_dir().ok_or_else(|| AppErr::from("Downloads folder not found"))?;
    app.opener().open_path(d.to_string_lossy(), None::<&str>)?;
    Ok(())
}
#[tauri::command]
async fn search_computer() -> R<()> {
    extras::search_computer()
}
#[tauri::command]
async fn recent_files() -> R<Vec<extras::Recent>> {
    Ok(extras::recent_files())
}
#[tauri::command]
async fn autostart_get(app: AppHandle) -> R<bool> {
    use tauri_plugin_autostart::ManagerExt;
    Ok(app.autolaunch().is_enabled()?)
}
#[tauri::command]
async fn autostart_set(app: AppHandle, on: bool) -> R<()> {
    use tauri_plugin_autostart::ManagerExt;
    let a = app.autolaunch();
    if on {
        a.enable()?
    } else {
        a.disable()?
    }
    Ok(())
}

// ---------- google ----------
#[tauri::command]
async fn google_creds_set(s: S<'_>, client_id: String, client_secret: String) -> R<()> {
    google::creds_set(&s, &client_id, &client_secret)
}
#[tauri::command]
async fn google_configured(s: S<'_>) -> R<bool> {
    Ok(google::configured(&s))
}
#[tauri::command]
async fn accounts_list(s: S<'_>) -> R<Vec<google::Account>> {
    google::accounts(&s)
}
#[tauri::command]
async fn account_add(app: AppHandle, s: S<'_>, provider: Option<String>) -> R<google::Account> {
    let open = |u: &str| Ok(app.opener().open_url(u, None::<&str>)?);
    let r = match provider.as_deref().unwrap_or("google") {
        "google" => google::account_add(s.inner(), open).await,
        "microsoft" => msgraph::account_add(s.inner(), open).await,
        "ics" => fail("Use ics_add for calendar links"),
        _ => fail("Unknown account type"),
    };
    bring_back(&app);
    r
}
/// After the browser sign-in, put My Desktop Hub back in front so the user sees the result.
fn bring_back(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_always_on_top(true);
        let _ = w.set_focus();
        let _ = w.set_always_on_top(false);
    }
}
/// What the user ticked, and what each connected Google account really allowed.
#[tauri::command]
async fn google_services(s: S<'_>) -> R<Value> {
    let mut g = serde_json::Map::new();
    for a in google::google_accounts(&s)? {
        g.insert(a.id.clone(), json!(google::granted(&s, &a.id)));
    }
    Ok(json!({"chosen": google::chosen(&s), "granted": g, "builtin": google::builtin()}))
}
#[tauri::command]
async fn ms_creds_set(s: S<'_>, client_id: String, tenant: Option<String>) -> R<()> {
    msgraph::creds_set(&s, &client_id, tenant.as_deref())
}
#[tauri::command]
async fn ms_configured(s: S<'_>) -> R<bool> {
    Ok(msgraph::configured(&s))
}
#[tauri::command]
async fn ics_add(s: S<'_>, url: String, label: String, color: String) -> R<google::Account> {
    ics::ics_add(s.inner(), &url, &label, &color).await
}
#[tauri::command]
async fn account_update(s: S<'_>, id: String, label: String, color: String) -> R<()> {
    google::account_update(&s, &id, &label, &color)
}
#[tauri::command]
async fn account_reconnect(app: AppHandle, s: S<'_>, id: String) -> R<google::Account> {
    let r = google::account_reconnect(s.inner(), &id, |u| Ok(app.opener().open_url(u, None::<&str>)?)).await;
    bring_back(&app);
    r
}
#[tauri::command]
async fn account_remove(s: S<'_>, id: String) -> R<()> {
    google::account_remove(s.inner(), &id).await
}
#[tauri::command]
async fn gmail_list(s: S<'_>, account_id: Option<String>) -> R<Vec<google::Mail>> {
    google::gmail_list(&s, account_id.as_deref())
}
#[tauri::command]
async fn gmail_refresh(s: S<'_>) -> R<Vec<Value>> {
    google::gmail_refresh(s.inner()).await
}
#[tauri::command]
async fn gmail_search(s: S<'_>, q: String, account_id: Option<String>) -> R<Vec<google::Mail>> {
    google::gmail_search(s.inner(), &q, account_id.as_deref()).await
}
#[tauri::command]
async fn gmail_open(app: AppHandle, s: S<'_>, account_id: String, thread_id: String) -> R<()> {
    let a = google::google_account(&s, &account_id)?;
    app.opener().open_url(google::gmail_url(&a.email, &thread_id), None::<&str>)?;
    Ok(())
}
#[tauri::command]
async fn calendars_list(s: S<'_>) -> R<Vec<cal::CalInfo>> {
    cal::calendars_list(&s)
}
#[tauri::command]
async fn calendar_set(s: S<'_>, account_id: String, id: String, patch: cal::CalPatch) -> R<()> {
    cal::calendar_set(&s, &account_id, &id, patch)
}
#[tauri::command]
async fn cal_list(s: S<'_>, from: String, to: String) -> R<Vec<cal::CalEvent>> {
    cal::cal_list(&s, &from, &to)
}
#[tauri::command]
async fn cal_refresh(s: S<'_>, account_id: Option<String>) -> R<()> {
    cal::refresh(s.inner(), account_id.as_deref()).await
}
#[tauri::command]
async fn cal_save(s: S<'_>, event: cal::CalEvent, scope: Option<String>) -> R<cal::CalEvent> {
    cal::save(s.inner(), event, scope.as_deref()).await
}
#[tauri::command]
async fn cal_delete(s: S<'_>, account_id: String, calendar_id: String, id: String, scope: Option<String>) -> R<()> {
    cal::delete(s.inner(), &account_id, &calendar_id, &id, scope.as_deref()).await
}
#[tauri::command]
async fn join_open(app: AppHandle, url: String) -> R<()> {
    cal::join_open_ok(&url)?;
    app.opener().open_url(url, None::<&str>)?;
    Ok(())
}
#[tauri::command]
async fn gtasks_sync(s: S<'_>) -> R<()> {
    let r = gsync::sync_account(s.inner()).await;
    s.kick.notify_one();
    r
}
#[tauri::command]
async fn drive_search(s: S<'_>, q: String) -> R<Vec<Value>> {
    google::drive_search(s.inner(), &q).await
}

// ---------- supabase ----------
#[tauri::command]
async fn sync_config(s: S<'_>, url: String, anon_key: String) -> R<()> {
    supa::config_set(&s, &url, &anon_key)
}
#[tauri::command]
async fn sync_signup(s: S<'_>, email: String, password: String) -> R<()> {
    supa::login(s.inner(), &email, &password, true).await
}
#[tauri::command]
async fn sync_login(s: S<'_>, email: String, password: String) -> R<()> {
    supa::login(s.inner(), &email, &password, false).await
}
#[tauri::command]
async fn sync_logout(s: S<'_>) -> R<()> {
    supa::logout(&s);
    Ok(())
}
#[tauri::command]
async fn sync_now(s: S<'_>) -> R<()> {
    cycle(s.inner()).await
}
#[tauri::command]
async fn sync_status(s: S<'_>) -> R<SyncStatus> {
    Ok(supa::status(&s))
}
#[tauri::command]
async fn pairing_code(s: S<'_>) -> R<String> {
    supa::pairing_code(&s)
}

// ---------- wallpaper ----------
#[tauri::command]
async fn wp_search(s: S<'_>, provider: String, category: String, page: Option<u32>) -> R<Vec<wp::WallItem>> {
    wp::search(&s, &provider, &category, page.unwrap_or(1)).await
}
#[tauri::command]
async fn wp_download(app: AppHandle, s: S<'_>, item: wp::WallItem) -> R<String> {
    Ok(wp::download(&s, &res_dir(&app), &item).await?.to_string_lossy().to_string())
}
#[tauri::command]
async fn wp_apply(app: AppHandle, s: S<'_>, item: wp::WallItem) -> R<()> {
    wp::apply(&s, &res_dir(&app), &item).await
}
#[tauri::command]
async fn wp_unsplash_key(s: S<'_>, key: String) -> R<()> {
    wp::unsplash_key(&s, &key)
}

// ---------- extras ----------
#[tauri::command]
async fn weather(s: S<'_>, lat: f64, lon: f64) -> R<Value> {
    extras::weather(&s, lat, lon).await
}
#[tauri::command]
async fn windows_list() -> Vec<winlayout::OpenWindow> {
    winlayout::list()
}
#[tauri::command]
async fn windows_arrange(placements: Vec<winlayout::Placement>) -> R<winlayout::ArrangeOut> {
    winlayout::arrange(&placements)
}
/// Makes the main window fill the screen again; full screen (taskbar hidden) unless turned off.
fn fill_main(app: &AppHandle, core: &Core) {
    if let Some(w) = app.get_webview_window("main") {
        let full = core.setting("hideTaskbar").and_then(|v| v.as_bool()).unwrap_or(true);
        let _ = w.set_fullscreen(full);
        if !full {
            let _ = w.maximize();
        }
    }
}
#[tauri::command]
async fn app_fill(app: AppHandle, s: S<'_>) -> R<()> {
    fill_main(&app, &s);
    Ok(())
}
#[tauri::command]
async fn attach_read(path: String) -> R<attach::Attached> {
    tokio::task::spawn_blocking(move || attach::read(&path)).await.map_err(|e| e.to_string())?.map_err(Into::into)
}
#[tauri::command]
async fn attach_save(path: String, text: String) -> R<u64> {
    attach::save(&path, &text).map_err(Into::into)
}
/// Opens one of the fixed legal pages (never a URL passed in from the page).
#[tauri::command]
async fn legal_open(app: AppHandle, doc: String) -> R<()> {
    let (page, file) = match doc.as_str() {
        "eula" => ("eula", "Licence.txt"),
        "privacy" => ("privacy", "Privacy.txt"),
        "ai" => ("ai-notice", "AI-notice.txt"),
        "licences" => ("eula", "Open-source-licences.txt"),
        _ => return fail("Unknown document"),
    };
    // The copy installed with this version is exactly what the user accepts.
    if let Ok(p) = app.path().resource_dir().map(|d| d.join("legal").join(file)) {
        if p.is_file() {
            return app.opener().open_path(p.to_string_lossy().trim_start_matches("\\\\?\\"), None::<&str>).map_err(|e| AppErr::from(e.to_string()));
        }
    }
    app.opener().open_url(format!("https://mydesktophub.thestreamic.in/{page}.html"), None::<&str>).map_err(|e| AppErr::from(e.to_string()))
}
/// "Decline and exit" on the terms screen.
#[tauri::command]
async fn app_quit(app: AppHandle) -> R<()> {
    app.exit(0);
    Ok(())
}
#[tauri::command]
async fn open_help(app: AppHandle) -> R<()> {
    app.opener().open_url("https://mydesktophub.thestreamic.in/help.html", None::<&str>).map_err(|e| AppErr::from(e.to_string()))
}
#[tauri::command]
async fn windows_undo() -> R<usize> {
    winlayout::undo()
}
#[tauri::command]
async fn start_apps_list() -> Vec<(String, String)> {
    tauri::async_runtime::spawn_blocking(desktop::start_apps).await.unwrap_or_default()
}
#[tauri::command]
async fn app_window(id: String, name: String, launch: Option<bool>) -> R<winlayout::OpenWindow> {
    tauri::async_runtime::spawn_blocking(move || winlayout::launch_and_wait(&id, &name, launch.unwrap_or(true))).await.unwrap_or_else(|_| crate::core::fail("Could not start the app."))
}
#[tauri::command]
fn win_shell(action: String) -> R<()> {
    desktop::win_shell(&action)
}
#[tauri::command]
async fn open_office(kind: String) -> R<String> {
    desktop::open_office(&kind)
}
#[tauri::command]
async fn site_check(s: S<'_>, url: String) -> R<Value> {
    extras::site_check(&s, &url).await
}
#[tauri::command]
async fn city_search(q: String) -> R<Vec<Value>> {
    Ok(extras::city_search(&q))
}
#[tauri::command]
async fn org_plan_tidy(dir: String, mode: String, word: String) -> R<organiser::Plan> {
    tokio::task::spawn_blocking(move || organiser::plan_tidy(&dir, &mode, &word)).await?
}
#[tauri::command]
async fn org_plan_rename(dir: String, find: String, with: String, base: String) -> R<organiser::Plan> {
    tokio::task::spawn_blocking(move || organiser::plan_rename(&dir, &find, &with, &base)).await?
}
#[tauri::command]
async fn org_apply(s: S<'_>, id: String) -> R<organiser::Done> {
    let c = s.inner().clone();
    tokio::task::spawn_blocking(move || organiser::apply(&c, &id)).await?
}
#[tauri::command]
async fn org_undo(s: S<'_>) -> R<organiser::Done> {
    let c = s.inner().clone();
    tokio::task::spawn_blocking(move || organiser::undo(&c)).await?
}
#[tauri::command]
async fn org_convert(paths: Vec<String>, to: String, max_width: u32, quality: u8) -> R<Value> {
    tokio::task::spawn_blocking(move || organiser::convert(&paths, &to, max_width, quality)).await?
}
#[tauri::command]
async fn org_has_ffmpeg() -> R<bool> {
    Ok(organiser::ffmpeg().is_some())
}
#[tauri::command]
async fn org_pc_check() -> R<Vec<organiser::Finding>> {
    tokio::task::spawn_blocking(organiser::pc_check).await?
}
#[tauri::command]
async fn clipboard_list(s: S<'_>) -> R<Vec<Clip>> {
    Ok(s.clip.lock().unwrap().iter().cloned().collect())
}
#[tauri::command]
async fn clipboard_clear(s: S<'_>) -> R<()> {
    s.clip.lock().unwrap().clear();
    Ok(())
}
#[tauri::command]
async fn backup_to(s: S<'_>, path: String) -> R<()> {
    items::backup_to(&s, &path)
}
#[tauri::command]
async fn restore_from(s: S<'_>, path: String) -> R<()> {
    items::restore_from(&s, &path)
}

// ---------- voice ----------
#[tauri::command]
async fn voice_mic_status() -> R<voice::MicStatus> {
    Ok(voice::mic_status())
}
#[tauri::command]
async fn voice_open_mic_settings() -> R<()> {
    voice::open_mic_settings()
}
#[tauri::command]
async fn voice_models_list(s: S<'_>) -> R<Vec<voice_models::ModelInfo>> {
    Ok(voice_models::list(&s))
}
#[tauri::command]
async fn voice_model_download(app: AppHandle, s: S<'_>, id: String) -> R<()> {
    let app_p = app.clone();
    let id_p = id.clone();
    voice_models::download(&s, &id, move |got, total| {
        let _ = app_p.emit("voice-download-progress", json!({"id": id_p, "got": got, "total": total}));
    })
    .await?;
    let _ = app.emit("voice-download-progress", json!({"id": id, "got": 1, "total": 1, "done": true}));
    Ok(())
}
#[tauri::command]
async fn voice_model_delete(s: S<'_>, vs: VS<'_>, id: String) -> R<()> {
    voice::unload_model(&vs);
    voice_models::delete(&s, &id)
}
#[tauri::command]
async fn voice_start(s: S<'_>, vs: VS<'_>) -> R<()> {
    voice::start_recording(&vs, s.inner().clone())
}
#[tauri::command]
async fn voice_start_vad(s: S<'_>, vs: VS<'_>) -> R<()> {
    voice::start_recording_vad(&vs, s.inner().clone())
}
#[tauri::command]
async fn voice_stop_and_resolve(app: AppHandle, s: S<'_>, vs: VS<'_>, ast: AS<'_>, choosing: Option<bool>, history: Option<Vec<Value>>) -> R<Value> {
    let audio = voice::stop_and_capture(&vs)?;
    if voice::is_cancelled(&vs) {
        return Ok(json!({"cancelled": true, "transcript": ""}));
    }
    let model_id = voice_models::resolve_active_id(&s)?;
    let lang = s.setting_str("voiceLanguage").unwrap_or_else(|| "en".into());
    let core_c = s.inner().clone();
    let vs_c = vs.inner().clone();
    let _ = app.emit("voice-state", json!({"stage": "transcribing"}));
    let transcript = tauri::async_runtime::spawn_blocking(move || {
        voice::transcribe_with_model(&vs_c, &core_c, &model_id, &lang, &audio)
    })
    .await
    .map_err(|e| AppErr::from(e.to_string()))??;
    if voice::is_cancelled(&vs) {
        return Ok(json!({"cancelled": true, "transcript": ""}));
    }
    if choosing.unwrap_or(false) {
        if let Some(idx) = voice_intent::parse_choice(&transcript) {
            return Ok(json!({"cancelled": false, "transcript": transcript, "choice": idx}));
        }
        if let Some(cmd) = voice_intent::parse_intent(&transcript) {
            if cmd.intent == voice_intent::Intent::CancelAction {
                return Ok(json!({"cancelled": true, "transcript": transcript}));
            }
        }
    }
    let mut action = voice_intent::resolve_command(&s, &transcript)?;
    if action.kind == "none" && !transcript.is_empty() && ai::enabled(&s) {
        let hist = history.clone().unwrap_or_default();
        if let Ok(a) = agent::turn(&s, &transcript, &hist).await {
            action = a;
        }
    }
    if action.kind == "none" && !transcript.is_empty() && voice_ai::enabled(&s) {
        let hist = history.unwrap_or_default();
        match voice_ai::run_assistant_turn(&s, &ast, &transcript, &hist).await {
            Ok(turn) => {
                action = voice_intent::VoiceAction {
                    kind: "ai_turn".into(),
                    intent: "AI_CHAT".into(),
                    intent_label: "Assistant".into(),
                    transcript: transcript.clone(),
                    message: turn.reply.clone(),
                    spoken: turn.reply.clone(),
                    confirm: false,
                    payload: serde_json::to_value(&turn).unwrap_or(json!({})),
                    candidates: vec![],
                };
            }
            Err(e) => {
                action.message = format!("Assistant error: {}", e.msg);
            }
        }
    }
    Ok(json!({"cancelled": false, "transcript": transcript, "action": action}))
}
#[tauri::command]
async fn voice_stop_for_check(s: S<'_>, vs: VS<'_>, prompt_index: usize, model_ids: Vec<String>) -> R<Vec<voice::CheckResult>> {
    let _audio = voice::stop_and_capture(&vs)?;
    let core_c = s.inner().clone();
    let vs_c = vs.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        voice::check_last_audio(&vs_c, &core_c, prompt_index, &model_ids)
    })
    .await
    .map_err(|e| AppErr::from(e.to_string()))?
}
#[tauri::command]
async fn voice_resolve_text(s: S<'_>, ast: AS<'_>, text: String, history: Option<Vec<Value>>) -> R<voice_intent::VoiceAction> {
    let mut action = voice_intent::resolve_command(&s, &text)?;
    if action.kind == "none" && !text.trim().is_empty() && ai::enabled(&s) {
        match agent::turn(&s, &text, history.as_deref().unwrap_or(&[])).await {
            Ok(a) => return Ok(a),
            Err(e) if !voice_ai::enabled(&s) => {
                action.message = format!("{} ({})", action.message, e.msg);
                return Ok(action);
            }
            Err(_) => {}
        }
    }
    if action.kind == "none" && !text.trim().is_empty() && voice_ai::enabled(&s) {
        let hist = history.unwrap_or_default();
        match voice_ai::run_assistant_turn(&s, &ast, &text, &hist).await {
            Ok(turn) => {
                action = voice_intent::VoiceAction {
                    kind: "ai_turn".into(),
                    intent: "AI_CHAT".into(),
                    intent_label: "Assistant".into(),
                    transcript: text,
                    message: turn.reply.clone(),
                    spoken: turn.reply.clone(),
                    confirm: false,
                    payload: serde_json::to_value(&turn).unwrap_or(json!({})),
                    candidates: vec![],
                };
            }
            Err(e) => {
                action.message = format!("{} (Assistant error: {})", action.message, e.msg);
            }
        }
    }
    Ok(action)
}
#[tauri::command]
async fn voice_execute_confirmed(s: S<'_>, action_kind: String, payload: Value) -> R<Value> {
    voice::execute_confirmed(&s, &action_kind, &payload)
}
#[tauri::command]
async fn voice_execute_action(s: S<'_>, action_kind: String, payload: Value) -> R<Value> {
    voice::execute_action(&s, &action_kind, &payload)
}
#[tauri::command]
async fn voice_undo(s: S<'_>, undo: Value) -> R<String> {
    voice::undo_action(&s, &undo)
}
#[tauri::command]
async fn voice_cancel(vs: VS<'_>) -> R<()> {
    voice::cancel(&vs);
    Ok(())
}
#[tauri::command]
async fn voice_speak(s: S<'_>, text: String) -> R<()> {
    if s.setting("voiceSpeak").and_then(|v| v.as_bool()).unwrap_or(true) {
        voice::speak(&text);
    }
    Ok(())
}
#[tauri::command]
async fn voice_check_prompts() -> R<Vec<Value>> {
    Ok(voice_intent::CHECK_PROMPTS
        .iter()
        .map(|(p, i)| json!({"prompt": p, "expectedIntent": i}))
        .collect())
}
#[tauri::command]
async fn voice_shortcut_set(app: AppHandle, s: S<'_>, shortcut: String) -> R<()> {
    register_voice_shortcut(&app, &shortcut)?;
    s.set_setting("voiceShortcut", &json!(shortcut.trim()))?;
    Ok(())
}

// ---------- local AI (Phi-4-mini + llama.cpp) & wake word (Windows SAPI + rustpotter) ----------
fn start_wake_loop(app: &AppHandle, core: &Arc<Core>, vs: &Arc<voice::VoiceState>, ast: &Arc<voice_ai::AssistantState>, ws: &Arc<voice_wake::WakeState>) -> R<()> {
    let app_c = app.clone();
    let core_c = core.clone();
    let vs_c = vs.clone();
    let ast_c = ast.clone();
    voice_wake::start_listening(core.clone(), ws, move |audio| {
        let app_i = app_c.clone();
        let core_i = core_c.clone();
        let vs_i = vs_c.clone();
        let ast_i = ast_c.clone();
        tauri::async_runtime::spawn(async move {
            let _ = app_i.emit("voice-state", json!({"stage": "transcribing"}));
            let model_id = match voice_models::resolve_active_id(&core_i) {
                Ok(id) => id,
                Err(e) => {
                    let _ = app_i.emit("voice-wake-error", json!({"message": e.msg}));
                    return;
                }
            };
            let lang = core_i.setting_str("voiceLanguage").unwrap_or_else(|| "en".into());
            let c2 = core_i.clone();
            let v2 = vs_i.clone();
            let res = tauri::async_runtime::spawn_blocking(move || {
                voice::transcribe_with_model(&v2, &c2, &model_id, &lang, &audio)
            })
            .await;
            let transcript = match res {
                Ok(Ok(t)) => t,
                Ok(Err(e)) => {
                    let _ = app_i.emit("voice-wake-error", json!({"message": e.msg}));
                    return;
                }
                Err(e) => {
                    let _ = app_i.emit("voice-wake-error", json!({"message": e.to_string()}));
                    return;
                }
            };
            if transcript.is_empty() {
                let _ = app_i.emit("voice-wake-idle", json!({}));
                return;
            }
            if let Ok(mut action) = voice_intent::resolve_command(&core_i, &transcript) {
                if action.kind == "none" && voice_ai::enabled(&core_i) {
                    match voice_ai::run_assistant_turn(&core_i, &ast_i, &transcript, &[]).await {
                        Ok(turn) => {
                            action = voice_intent::VoiceAction {
                                kind: "ai_turn".into(),
                                intent: "AI_CHAT".into(),
                                intent_label: "Assistant".into(),
                                transcript: transcript.clone(),
                                message: turn.reply.clone(),
                                spoken: turn.reply.clone(),
                                confirm: false,
                                payload: serde_json::to_value(&turn).unwrap_or(json!({})),
                                candidates: vec![],
                            };
                        }
                        Err(e) => {
                            let _ = app_i.emit("voice-wake-error", json!({"message": e.msg}));
                        }
                    }
                }
                let _ = app_i.emit("voice-wake-result", json!({"transcript": transcript, "action": action}));
            }
        });
    })
}

#[tauri::command]
async fn voice_ai_status(s: S<'_>, ast: AS<'_>) -> R<voice_ai::AiStatus> {
    Ok(voice_ai::status_async(&s, &ast).await)
}
#[tauri::command]
async fn voice_ai_download(app: AppHandle, s: S<'_>, id: String) -> R<()> {
    let app_p = app.clone();
    let id_p = id.clone();
    voice_ai::download_asset(&s, &id, move |got, total| {
        let _ = app_p.emit("voice-ai-download", json!({"id": id_p, "got": got, "total": total}));
    })
    .await?;
    let _ = app.emit("voice-ai-download", json!({"id": id, "got": 1, "total": 1, "done": true}));
    Ok(())
}
#[tauri::command]
async fn voice_ai_delete(s: S<'_>, ast: AS<'_>, id: String) -> R<()> {
    voice_ai::delete_asset(&s, &ast, &id)
}
#[tauri::command]
async fn voice_ai_stop(ast: AS<'_>) -> R<()> {
    voice_ai::stop_server(&ast);
    Ok(())
}
#[tauri::command]
async fn voice_ai_warm(s: S<'_>, ast: AS<'_>) -> R<()> {
    let st = voice_ai::status_async(&s, &ast).await;
    if st.enabled && st.provider != "ollama" && st.ready {
        let _ = voice_ai::ensure_server(&s, &ast).await?;
    }
    Ok(())
}
#[tauri::command]
async fn voice_wake_status(s: S<'_>, ws: WS<'_>) -> R<voice_wake::WakeStatus> {
    Ok(voice_wake::status(&s, &ws))
}
#[tauri::command]
async fn voice_wake_sample_stop(vs: VS<'_>, ws: WS<'_>) -> R<usize> {
    let audio = voice::stop_and_capture(&vs)?;
    voice_wake::add_enrollment_sample(&ws, audio)
}
#[tauri::command]
async fn voice_wake_finish(s: S<'_>, ws: WS<'_>, phrase: String) -> R<()> {
    voice_wake::build_wakeword_from_samples(&s, &ws, &phrase)?;
    s.set_setting("voiceWakePhrase", &json!(phrase.trim()))?;
    Ok(())
}
#[tauri::command]
async fn voice_wake_clear(s: S<'_>, ws: WS<'_>) -> R<()> {
    s.set_setting("voiceAlwaysListen", &json!(false))?;
    voice_wake::clear_enrollment(&s, &ws)
}
#[tauri::command]
async fn voice_wake_set_enabled(app: AppHandle, s: S<'_>, vs: VS<'_>, ast: AS<'_>, ws: WS<'_>, on: bool) -> R<voice_wake::WakeStatus> {
    if on {
        start_wake_loop(&app, s.inner(), vs.inner(), ast.inner(), ws.inner())?;
        s.set_setting("voiceAlwaysListen", &json!(true))?;
    } else {
        voice_wake::stop_listening(&ws);
        s.set_setting("voiceAlwaysListen", &json!(false))?;
    }
    Ok(voice_wake::status(&s, &ws))
}

// ---------- background loops ----------
fn start_loops(c: Arc<Core>, app: AppHandle) {
    let a = c.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        loop {
            let _ = extras::reminders_tick(&a, chrono::Utc::now());
            let _ = extras::dates_tick(&a, chrono::Local::now());
            tokio::time::sleep(Duration::from_secs(20)).await;
        }
    });
    let a = c.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let mut last: Option<Instant> = None;
        loop {
            let mins = a.setting("refreshMins").and_then(|v| v.as_u64()).unwrap_or(5).max(1);
            if last.map(|l| l.elapsed() >= Duration::from_secs(mins * 60)).unwrap_or(true) && google::accounts(&a).map(|v| !v.is_empty()).unwrap_or(false) {
                last = Some(Instant::now());
                let _ = google::gmail_refresh(&a).await;
                let _ = cal::refresh(&a, None).await;
            }
            tokio::time::sleep(Duration::from_secs(15)).await;
        }
    });
    let a = c.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(8)).await;
        loop {
            let _ = cycle(&a).await;
            tokio::select! {
                _ = a.kick.notified() => tokio::time::sleep(Duration::from_secs(3)).await,
                _ = tokio::time::sleep(Duration::from_secs(60)) => {}
            }
        }
    });
    let a = c.clone();
    let res = res_dir(&app);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(10)).await;
        loop {
            let cfg = a.setting("wpRotate").unwrap_or(Value::Null);
            if wp::rotation_due(&cfg, a.meta("wp_last").as_deref(), chrono::Utc::now()) {
                let _ = a.set_meta("wp_last", &now_iso());
                let _ = wp::rotate_once(&a, &res).await;
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
    extras::clip_loop(c);
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", "Open MyDesktop Ultra", true, None::<&str>)?,
            &MenuItem::with_id(app, "new", "New task", true, None::<&str>)?,
            &MenuItem::with_id(app, "sync", "Sync now", true, None::<&str>)?,
            &MenuItem::with_id(app, "desk", "Use as my desktop (on/off)", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
        ],
    )?;
    let mut b = TrayIconBuilder::with_id("main").tooltip("MyDesktop Ultra").menu(&menu).show_menu_on_left_click(false);
    if let Some(i) = app.default_window_icon() {
        b = b.icon(i.clone());
    }
    b.on_menu_event(|app, e| match e.id.as_ref() {
        "open" => show_main(app),
        "new" => {
            show_main(app);
            let _ = app.emit("tray-new-task", json!({}));
        }
        "sync" => {
            if let Some(c) = app.try_state::<Arc<Core>>() {
                let c = c.inner().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = google::gmail_refresh(&c).await;
                    let _ = cal::refresh(&c, None).await;
                    let _ = cycle(&c).await;
                });
            }
        }
        "desk" => {
            if let Some(c) = app.try_state::<Arc<Core>>() {
                let on = !desk::is_on(&c);
                if desk::set(app, c.inner(), on).is_ok() {
                    let _ = app.emit("desktop-mode", on);
                }
            }
        }
        "quit" => app.exit(0),
        _ => {}
    })
    .on_tray_icon_event(|t, e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            show_main(t.app_handle());
        }
    })
    .build(app)?;
    Ok(())
}

/// `--mcp`: run as a local MCP server on stdio (no window). Called before the single-instance check.
pub fn mcp_main() {
    mcp::main()
}

pub fn run() {
    let mut b = tauri::Builder::default();
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        b = b.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)));
    }
    b.plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .setup(|app| {
            let dir = match std::env::var("WORKDESK_DATA_DIR") {
                Ok(d) if !d.is_empty() => PathBuf::from(d),
                _ => app.path().app_data_dir()?,
            };
            let (h1, h2) = (app.handle().clone(), app.handle().clone());
            let core = Core::new(
                dir,
                Box::new(move |ev, p| {
                    let _ = h1.emit(ev, p);
                }),
                Box::new(move |t, b| {
                    let _ = h2.notification().builder().title(t).body(b).show();
                }),
            )
            .map_err(|e| e.msg)?;
            // Phase A: a backup of tasks, notes, settings, layouts and routines on the first start of each new version
            let _ = items::update_backup(&core, env!("CARGO_PKG_VERSION"));
            let _ = std::fs::create_dir_all(core.cache_dir());
            allow_dir(app.handle(), &core.cache_dir().to_string_lossy());
            if let Some(f) = core.setting_str("wpLocalFolder") {
                allow_dir(app.handle(), &f);
            }
            supa::idle_status(&core);
            let vs = Arc::new(voice::VoiceState::default());
            let ast = Arc::new(voice_ai::AssistantState::default());
            let ws = Arc::new(voice_wake::WakeState::default());
            app.manage(core.clone());
            app.manage(vs.clone());
            app.manage(ast.clone());
            app.manage(ws.clone());
            let sc = core.setting_str("voiceShortcut").unwrap_or_else(|| DEFAULT_VOICE_SHORTCUT.into());
            if let Err(e) = register_voice_shortcut(app.handle(), &sc) {
                eprintln!("voice shortcut: {}", e.msg);
            }
            if core.setting("voiceAlwaysListen").and_then(|v| v.as_bool()).unwrap_or(false) {
                if let Err(e) = start_wake_loop(app.handle(), &core, &vs, &ast, &ws) {
                    eprintln!("always listen: {}", e.msg);
                }
            }
            if core.setting("voiceAiEnabled").and_then(|v| v.as_bool()).unwrap_or(false) {
                let c_warm = core.clone();
                let a_warm = ast.clone();
                tauri::async_runtime::spawn(async move {
                    if voice_ai::status(&c_warm, &a_warm).ready {
                        let _ = voice_ai::ensure_server(&c_warm, &a_warm).await;
                    }
                });
            }
            build_tray(app.handle())?;
            if desk::is_on(&core) {
                if let Err(e) = desk::apply(app.handle(), true) {
                    eprintln!("desktop mode: {}", e.msg);
                }
            } else if std::env::args().any(|a| a == "--minimized") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            } else {
                fill_main(app.handle(), &core);
            }
            tauri::async_runtime::spawn(desk::watch(app.handle().clone(), core.clone()));
            start_loops(core, app.handle().clone());
            Ok(())
        })
        .on_window_event(|w, e| {
            if w.label() != "main" {
                return;
            }
            let Some(c) = w.try_state::<Arc<Core>>() else { return };
            match e {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    if desk::is_on(&c) {
                        api.prevent_close();
                    } else if c.setting("minimizeToTray").and_then(|v| v.as_bool()).unwrap_or(true) {
                        api.prevent_close();
                        let _ = w.hide();
                    }
                }
                tauri::WindowEvent::Focused(f) => {
                    use std::sync::atomic::Ordering::Relaxed;
                    c.focused.store(*f, Relaxed);
                    if *f {
                        // Toast clicks bring the window to the front: open the task that toast was about.
                        let t = c.last_toast.lock().unwrap().take();
                        if let Some((id, at)) = t.filter(|(_, at)| at.elapsed() < Duration::from_secs(30)) {
                            let _ = at;
                            let _ = w.emit("open-item", json!({"id": id, "kind": "task"}));
                        }
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            agent_usage, screen_look, screen_ask, screen_point, screen_hint_close, edition_info, tester_consent_email, ask_own_ai, quick_ask, quick_hide, quickbar_set, auto_backups_list, debug_info, legal_open, app_quit, mcp_info, mcp_connect_claude, creator_status, creator_set_path, creator_launch, creator_progress, clip_text_get, email_draft, items_list, item_save, item_delete, task_complete, search, settings_get, setting_set, open_target, open_downloads, search_computer, recent_files, autostart_get, autostart_set, google_creds_set, google_configured, google_services, accounts_list,
            account_add, account_update, account_reconnect, account_remove, gmail_list, gmail_refresh, gmail_search, gmail_open, cal_list, cal_refresh, cal_save, cal_delete, calendars_list, calendar_set, ms_creds_set, ms_configured, ics_add, join_open, gtasks_sync, drive_search, sync_config, sync_signup, sync_login,
            sync_logout, sync_now, sync_status, pairing_code, wp_search, wp_download, wp_apply, wp_unsplash_key, weather, city_search, org_plan_tidy, org_plan_rename, org_apply, org_undo, org_convert, org_has_ffmpeg, org_pc_check, clipboard_list, clipboard_clear, backup_to, restore_from,
            voice_mic_status, voice_open_mic_settings, voice_models_list, voice_model_download, voice_model_delete, voice_start, voice_start_vad, voice_stop_and_resolve, voice_stop_for_check, voice_resolve_text, voice_execute_confirmed, voice_execute_action, voice_undo, voice_cancel, voice_speak, voice_check_prompts, voice_shortcut_set,
            voice_ai_status, voice_ai_download, voice_ai_delete, voice_ai_stop, voice_ai_warm, voice_wake_status, voice_wake_sample_stop, voice_wake_finish, voice_wake_clear, voice_wake_set_enabled, site_check, win_shell, open_office, windows_list, windows_arrange, windows_undo, start_apps_list, app_window, toolkit_catalog, toolkit_detect, toolkit_install, toolkit_cancel, toolkit_open_url, toolkit_open_store, toolkit_ai_configured, toolkit_ai_key_set, ai_status, ai_models, ai_test, ai_run, ai_quick_add, ai_briefing, app_fill, open_help, attach_read, attach_save
        ])
        .run(tauri::generate_context!())
        .expect("error while running MyDesktop Ultra");
}
