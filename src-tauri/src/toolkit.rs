use crate::core::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const CATALOG_JSON: &str = include_str!("../../shared/toolkit-apps.json");
pub const OSI: &[&str] = &["MIT", "Apache-2.0", "MPL-2.0", "LGPL-3.0", "GPL-2.0", "GPL-2.0-or-later", "GPL-3.0", "GPL-3.0-or-later", "AGPL-3.0"];
const LOG_MAX: usize = 200;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TkApp {
    pub id: String,
    pub name: String,
    pub category: String,
    pub kind: String,
    pub winget_id: Option<String>,
    pub ms_store_id: Option<String>,
    pub official_url: String,
    pub license: String,
    pub osi_approved: bool,
    #[serde(default)]
    pub detect_names: Vec<String>,
    pub rating: Option<f64>,
    pub popularity_note: Option<String>,
    pub description: String,
    pub note: Option<String>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TkCat {
    pub id: String,
    pub name: String,
    pub mode: String,
    pub collapsed: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Catalog {
    pub version: u32,
    pub categories: Vec<TkCat>,
    pub apps: Vec<TkApp>,
}
#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Detect {
    pub winget_available: bool,
    pub installed_ids: Vec<String>,
    pub ms_office_detected: bool,
}

pub fn catalog() -> R<Catalog> {
    Ok(serde_json::from_str(CATALOG_JSON)?)
}
pub fn find(id: &str) -> R<TkApp> {
    match catalog()?.apps.into_iter().find(|a| a.id == id) {
        Some(a) => Ok(a),
        None => fail("Unknown app"),
    }
}

/// Only OSI-licensed winget items may be installed.
pub fn validate(ids: &[String]) -> R<Vec<TkApp>> {
    let cat = catalog()?;
    let mut out = vec![];
    let mut seen = HashSet::new();
    for id in ids {
        let Some(a) = cat.apps.iter().find(|a| &a.id == id) else { return fail("Unknown app in the install list") };
        if a.kind != "winget" || !a.osi_approved || a.winget_id.is_none() || !OSI.contains(&a.license.as_str()) {
            return fail(&format!("{} cannot be installed from here", a.name));
        }
        if seen.insert(id.clone()) {
            out.push(a.clone());
        }
    }
    if out.is_empty() {
        return fail("Nothing selected");
    }
    Ok(out)
}

/// Marks catalog apps found in winget list text or registry display names (case-insensitive).
pub fn match_installed(cat: &Catalog, winget_text: &str, names: &[String]) -> (Vec<String>, bool) {
    let wl = winget_text.to_lowercase();
    let low: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let mut ids = vec![];
    for a in &cat.apps {
        let by_winget = a.winget_id.as_ref().is_some_and(|w| wl.contains(&w.to_lowercase()));
        let by_name = a.detect_names.iter().any(|d| {
            let d = d.to_lowercase();
            !d.is_empty() && (low.iter().any(|n| n.contains(&d)) || (a.winget_id.is_none() && wl.contains(&d)))
        });
        if by_winget || by_name {
            ids.push(a.id.clone());
        }
    }
    let office = low.iter().any(|n| n.starts_with("microsoft office") || n.starts_with("microsoft 365"));
    (ids, office)
}

pub fn store_uri(id: &str) -> R<String> {
    if id.is_empty() || id.len() > 20 || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return fail("Invalid Store ID");
    }
    Ok(format!("ms-windows-store://pdp/?ProductId={id}"))
}
pub fn safe_url(u: &str) -> R<String> {
    if !u.starts_with("https://") || u.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return fail("Only https links can be opened");
    }
    Ok(u.to_string())
}
pub fn ai_account(provider: &str) -> R<&'static str> {
    match provider {
        "groq" => Ok("ai:groq"),
        "openrouter" => Ok("ai:openrouter"),
        _ => fail("Unknown AI provider"),
    }
}
pub fn classify(out: &str, code: Option<i32>) -> &'static str {
    let o = out.to_lowercase();
    if code == Some(-1978335189) || o.contains("already installed") || o.contains("no available upgrade") || o.contains("no applicable upgrade") || o.contains("no newer package") {
        return "already_installed";
    }
    if code == Some(0) {
        "installed"
    } else {
        "failed"
    }
}

static CANCEL: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
    if let Ok(mut g) = CHILD.lock() {
        if let Some(c) = g.as_mut() {
            let _ = c.kill();
        }
    }
}

#[cfg(windows)]
fn cmd(exe: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(exe);
    c.creation_flags(0x0800_0000);
    c
}
#[cfg(not(windows))]
fn cmd(exe: &str) -> std::process::Command {
    std::process::Command::new(exe)
}

fn reg_names() -> Vec<String> {
    let keys = [
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    ];
    let mut v = vec![];
    for k in keys {
        if let Ok(o) = cmd("reg").args(["query", k, "/s", "/v", "DisplayName"]).output() {
            for l in String::from_utf8_lossy(&o.stdout).lines() {
                if let Some(i) = l.find("REG_SZ") {
                    let n = l[i + 6..].trim();
                    if !n.is_empty() {
                        v.push(n.to_string());
                    }
                }
            }
        }
    }
    v
}

pub fn detect() -> R<Detect> {
    let cat = catalog()?;
    let winget_available = cfg!(windows) && cmd("winget").arg("--version").output().map(|o| o.status.success()).unwrap_or(false);
    let wl = if winget_available {
        cmd("winget")
            .args(["list", "--disable-interactivity", "--accept-source-agreements"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    } else {
        String::new()
    };
    let names = if cfg!(windows) { reg_names() } else { vec![] };
    let (installed_ids, ms_office_detected) = match_installed(&cat, &wl, &names);
    Ok(Detect { winget_available, installed_ids, ms_office_detected })
}

/// Runs one winget install, streaming lines to `emit`. Returns (status, exit code).
fn run_one(winget_id: &str, emit: &dyn Fn(&str)) -> (String, Option<i32>) {
    use std::io::Read;
    let mut c = cmd("winget");
    c.args(["install", "--exact", "--id", winget_id, "--source", "winget", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .stdin(std::process::Stdio::null());
    let mut child = match c.spawn() {
        Ok(ch) => ch,
        Err(e) => {
            emit(&format!("Could not start winget: {e}"));
            return ("failed".into(), None);
        }
    };
    let mut out = child.stdout.take();
    if let Ok(mut g) = CHILD.lock() {
        *g = Some(child);
    }
    let mut all = String::new();
    if let Some(o) = out.as_mut() {
        let mut buf = [0u8; 1024];
        let mut line: Vec<u8> = vec![];
        while let Ok(n) = o.read(&mut buf) {
            if n == 0 {
                break;
            }
            for &b in &buf[..n] {
                if b == b'\n' || b == b'\r' {
                    let s = String::from_utf8_lossy(&line).trim().to_string();
                    line.clear();
                    if s.chars().any(|c| c.is_alphanumeric()) {
                        all.push_str(&s);
                        all.push('\n');
                        emit(&s);
                    }
                } else {
                    line.push(b);
                }
            }
        }
    }
    let code = CHILD.lock().ok().and_then(|mut g| g.take()).and_then(|mut ch| ch.wait().ok()).and_then(|s| s.code());
    if CANCEL.load(Ordering::SeqCst) {
        return ("cancelled".into(), code);
    }
    (classify(&all, code).into(), code)
}

/// Starts the sequential install worker. `emit` gets each progress payload.
pub fn install(ids: Vec<String>, emit: impl Fn(Value) + Send + 'static) -> R<()> {
    let apps = validate(&ids)?;
    if BUSY.swap(true, Ordering::SeqCst) {
        return fail("Installs are already running");
    }
    CANCEL.store(false, Ordering::SeqCst);
    std::thread::spawn(move || {
        let total = apps.len();
        for (i, a) in apps.iter().enumerate() {
            if CANCEL.load(Ordering::SeqCst) {
                emit(json!({"appId": a.id, "status": "cancelled", "index": i, "total": total}));
                continue;
            }
            emit(json!({"appId": a.id, "status": "running", "index": i, "total": total}));
            let log = Mutex::new(0usize);
            let (status, code) = run_one(a.winget_id.as_deref().unwrap_or(""), &|l: &str| {
                let mut n = log.lock().unwrap();
                if *n < LOG_MAX {
                    *n += 1;
                    emit(json!({"appId": a.id, "status": "running", "index": i, "total": total, "line": l}));
                }
            });
            emit(json!({"appId": a.id, "status": status, "exitCode": code, "index": i, "total": total}));
        }
        BUSY.store(false, Ordering::SeqCst);
        emit(json!({"done": true, "total": total}));
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_parses_unique_https() {
        let c = catalog().unwrap();
        let mut ids = HashSet::new();
        for a in &c.apps {
            assert!(ids.insert(a.id.clone()), "duplicate {}", a.id);
            assert!(a.official_url.starts_with("https://"), "{}", a.id);
            assert!(c.categories.iter().any(|k| k.id == a.category), "{}", a.id);
            assert!(a.rating.is_none(), "no unverified ratings: {}", a.id);
        }
        let lr = c.apps.iter().find(|a| a.id == "lazyreader").unwrap();
        assert_eq!(lr.kind, "companion");
        assert!(store_uri(lr.ms_store_id.as_deref().unwrap()).is_ok());
    }
    #[test]
    fn license_gate() {
        for a in catalog().unwrap().apps.iter().filter(|a| a.kind == "winget") {
            assert!(a.osi_approved && OSI.contains(&a.license.as_str()) && a.winget_id.is_some(), "{}", a.id);
        }
    }
    #[test]
    fn no_duplicate_use_or_banned() {
        let c = catalog().unwrap();
        let n = |cat: &str| c.apps.iter().filter(|a| a.category == cat && a.kind == "winget").count();
        assert_eq!(n("office"), 1);
        for bad in ["onlyoffice", "okular", "krita", "flowlauncher", "7zip", "wiztree", "bitwarden", "pdfgear", "everything", "nanazip"] {
            assert!(!c.apps.iter().any(|a| a.id == bad), "{bad}");
        }
    }
    #[test]
    fn install_rejects() {
        for id in ["nope", "lazyreader", "groq-api"] {
            assert!(validate(&[id.into()]).is_err(), "{id}");
        }
        assert!(validate(&["vlc".into(), "vlc".into()]).unwrap().len() == 1);
    }
    #[test]
    fn detect_names_case_insensitive() {
        let c = catalog().unwrap();
        let (ids, office) = match_installed(&c, "Name Id\nvlc media player VIDEOLAN.VLC 3.0", &["SHAREX".into(), "Microsoft 365 Apps for business - en-us".into()]);
        assert!(ids.contains(&"vlc".to_string()) && ids.contains(&"sharex".to_string()) && office);
        assert!(!ids.contains(&"gimp".to_string()));
    }
    #[test]
    fn urls_and_store_ids() {
        assert!(safe_url("http://x.com").is_err() && safe_url("https://x.com").is_ok());
        assert!(store_uri("9p0qn9whnw99").is_ok() && store_uri("9p0&x=1").is_err());
        assert_eq!(classify("Found an existing package already installed.", Some(1)), "already_installed");
        assert_eq!(classify("", Some(0)), "installed");
        assert_eq!(classify("", Some(5)), "failed");
        assert!(ai_account("groq").is_ok() && ai_account("x").is_err());
    }
}
