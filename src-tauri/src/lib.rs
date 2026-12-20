mod cal;
mod core;
mod desk;
mod extras;
mod gcal;
mod google;
mod gsync;
mod ics;
mod items;
mod msgraph;
mod supa;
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
    match provider.as_deref().unwrap_or("google") {
        "google" => google::account_add(s.inner(), open).await,
        "microsoft" => msgraph::account_add(s.inner(), open).await,
        "ics" => fail("Use ics_add for calendar links"),
        _ => fail("Unknown account type"),
    }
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
    google::account_reconnect(s.inner(), &id, |u| Ok(app.opener().open_url(u, None::<&str>)?)).await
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
async fn site_check(s: S<'_>, url: String) -> R<Value> {
    extras::site_check(&s, &url).await
}
#[tauri::command]
async fn city_search(s: S<'_>, q: String) -> R<Vec<Value>> {
    extras::city_search(&s, &q).await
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

// ---------- background loops ----------
fn start_loops(c: Arc<Core>, app: AppHandle) {
    let a = c.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        loop {
            let _ = extras::reminders_tick(&a, chrono::Utc::now());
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
            &MenuItem::with_id(app, "open", "Open My Desktop Hub", true, None::<&str>)?,
            &MenuItem::with_id(app, "new", "New task", true, None::<&str>)?,
            &MenuItem::with_id(app, "sync", "Sync now", true, None::<&str>)?,
            &MenuItem::with_id(app, "desk", "Use as my desktop (on/off)", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
        ],
    )?;
    let mut b = TrayIconBuilder::with_id("main").tooltip("My Desktop Hub").menu(&menu).show_menu_on_left_click(false);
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

pub fn run() {
    let mut b = tauri::Builder::default();
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        b = b.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)));
    }
    b.plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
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
            let _ = std::fs::create_dir_all(core.cache_dir());
            allow_dir(app.handle(), &core.cache_dir().to_string_lossy());
            if let Some(f) = core.setting_str("wpLocalFolder") {
                allow_dir(app.handle(), &f);
            }
            supa::idle_status(&core);
            app.manage(core.clone());
            build_tray(app.handle())?;
            if desk::is_on(&core) {
                if let Err(e) = desk::apply(app.handle(), true) {
                    eprintln!("desktop mode: {}", e.msg);
                }
            } else if std::env::args().any(|a| a == "--minimized") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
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
            items_list, item_save, item_delete, task_complete, search, settings_get, setting_set, open_target, open_downloads, search_computer, recent_files, autostart_get, autostart_set, google_creds_set, google_configured, accounts_list,
            account_add, account_update, account_reconnect, account_remove, gmail_list, gmail_refresh, gmail_search, gmail_open, cal_list, cal_refresh, cal_save, cal_delete, calendars_list, calendar_set, ms_creds_set, ms_configured, ics_add, join_open, gtasks_sync, drive_search, sync_config, sync_signup, sync_login,
            sync_logout, sync_now, sync_status, pairing_code, wp_search, wp_download, wp_apply, wp_unsplash_key, weather, site_check, city_search, clipboard_list, clipboard_clear, backup_to, restore_from
        ])
        .run(tauri::generate_context!())
        .expect("error while running My Desktop Hub");
}
