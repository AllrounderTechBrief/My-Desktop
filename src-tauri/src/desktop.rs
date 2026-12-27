use crate::core::*;
use crate::extras;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::PathBuf;

/// A deliberately closed set of desktop targets. Voice and model input is
/// never turned into a shell command or an arbitrary executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesktopTarget {
    Application { label: String, executable: String },
    Url { label: String, url: String },
    Path { label: String, path: PathBuf },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMatch {
    pub id: String,
    pub name: String,
    pub path: String,
    pub is_folder: bool,
    pub modified: Option<String>,
}

const MAX_ENTRIES: usize = 4_000;
const MAX_DEPTH: usize = 4;

fn normalise(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn app_alias(query: &str) -> Option<(&'static str, &'static str)> {
    match normalise(query).as_str() {
        "calculator" | "calc" | "windows calculator" => Some(("Calculator", "calc.exe")),
        "notepad" | "windows notepad" => Some(("Notepad", "notepad.exe")),
        "paint" | "microsoft paint" => Some(("Paint", "mspaint.exe")),
        "file explorer" | "explorer" | "windows explorer" => {
            Some(("File Explorer", "explorer.exe"))
        }
        "chrome" | "google chrome" => Some(("Google Chrome", "chrome.exe")),
        "edge" | "microsoft edge" => Some(("Microsoft Edge", "msedge.exe")),
        "outlook" | "microsoft outlook" => Some(("Microsoft Outlook", "outlook.exe")),
        _ => None,
    }
}

fn website_alias(query: &str) -> Option<(&'static str, &'static str)> {
    match normalise(query).as_str() {
        "gmail" | "google mail" => Some(("Gmail", "https://mail.google.com/")),
        "google calendar" | "calendar" => Some(("Google Calendar", "https://calendar.google.com/")),
        "youtube" => Some(("YouTube", "https://www.youtube.com/")),
        "whatsapp" | "whatsapp web" => Some(("WhatsApp Web", "https://web.whatsapp.com/")),
        "teams" | "microsoft teams" => Some(("Microsoft Teams", "https://teams.microsoft.com/")),
        "google drive" | "drive" => Some(("Google Drive", "https://drive.google.com/")),
        "github" => Some(("GitHub", "https://github.com/")),
        _ => None,
    }
}

fn special_folder(query: &str) -> Option<(String, PathBuf)> {
    let q = normalise(query);
    let item = match q.as_str() {
        "desktop" | "my desktop" => ("Desktop", dirs::desktop_dir()?),
        "documents" | "my documents" | "document folder" => ("Documents", dirs::document_dir()?),
        "downloads" | "my downloads" | "download folder" => ("Downloads", dirs::download_dir()?),
        "pictures" | "my pictures" | "photos" => ("Pictures", dirs::picture_dir()?),
        "music" | "my music" => ("Music", dirs::audio_dir()?),
        "videos" | "my videos" => ("Videos", dirs::video_dir()?),
        _ => return None,
    };
    item.1.is_dir().then_some((item.0.to_string(), item.1))
}

pub fn resolve_application(query: &str) -> Option<DesktopTarget> {
    if matches!(normalise(query).as_str(), "teams" | "microsoft teams") {
        return resolve_website("teams");
    }
    let (label, executable) = app_alias(query)?;
    Some(DesktopTarget::Application {
        label: label.into(),
        executable: executable.into(),
    })
}

pub fn resolve_website(query: &str) -> Option<DesktopTarget> {
    let trimmed = query.trim();
    if let Some((label, url)) = website_alias(trimmed) {
        return Some(DesktopTarget::Url {
            label: label.into(),
            url: url.into(),
        });
    }
    let candidate = if trimmed.to_lowercase().starts_with("www.") {
        format!("https://{trimmed}")
    } else {
        trimmed.to_string()
    };
    let parsed = reqwest::Url::parse(&candidate).ok()?;
    if matches!(parsed.scheme(), "http" | "https")
        && parsed.host_str().is_some()
        && parsed.username().is_empty()
        && parsed.password().is_none()
    {
        Some(DesktopTarget::Url {
            label: parsed.host_str().unwrap_or("website").into(),
            url: parsed.to_string(),
        })
    } else {
        None
    }
}

pub fn resolve_folder(query: &str) -> Option<DesktopTarget> {
    if let Some((label, path)) = special_folder(query) {
        return Some(DesktopTarget::Path { label, path });
    }
    let raw = query.trim();
    let path = PathBuf::from(raw);
    if path.is_dir() {
        return Some(DesktopTarget::Path {
            label: path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "folder".into()),
            path,
        });
    }
    None
}

pub fn target_value(target: &DesktopTarget) -> String {
    match target {
        DesktopTarget::Application { executable, .. } => format!("app:{executable}"),
        DesktopTarget::Url { url, .. } => url.clone(),
        DesktopTarget::Path { path, .. } => path.to_string_lossy().into_owned(),
    }
}

pub fn target_label(target: &DesktopTarget) -> &str {
    match target {
        DesktopTarget::Application { label, .. }
        | DesktopTarget::Url { label, .. }
        | DesktopTarget::Path { label, .. } => label,
    }
}

fn search_roots() -> Vec<PathBuf> {
    [
        dirs::desktop_dir(),
        dirs::document_dir(),
        dirs::download_dir(),
        dirs::picture_dir(),
        dirs::video_dir(),
        dirs::audio_dir(),
    ]
    .into_iter()
    .flatten()
    .filter(|p| p.is_dir())
    .fold(Vec::new(), |mut acc, p| {
        if !acc.iter().any(|x| x == &p) {
            acc.push(p);
        }
        acc
    })
}

pub fn search_files(query: &str, folders_only: bool) -> Vec<FileMatch> {
    let needle = normalise(query);
    if needle.is_empty() {
        return Vec::new();
    }
    let terms: Vec<&str> = needle.split_whitespace().collect();
    let mut queue: VecDeque<(PathBuf, usize)> =
        search_roots().into_iter().map(|p| (p, 0)).collect();
    let mut visited = 0usize;
    let mut matches = Vec::new();
    while let Some((dir, depth)) = queue.pop_front() {
        if visited >= MAX_ENTRIES || depth > MAX_DEPTH {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > MAX_ENTRIES {
                break;
            }
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            let hay = normalise(&name);
            if terms.iter().all(|term| hay.contains(term)) && (!folders_only || meta.is_dir()) {
                matches.push(FileMatch {
                    id: path.to_string_lossy().into_owned(),
                    name,
                    path: path.to_string_lossy().into_owned(),
                    is_folder: meta.is_dir(),
                    modified: meta
                        .modified()
                        .ok()
                        .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339()),
                });
                if matches.len() >= 20 {
                    return matches;
                }
            }
            if meta.is_dir() && depth < MAX_DEPTH {
                queue.push_back((path, depth + 1));
            }
        }
    }
    matches
}

#[cfg(windows)]
pub(crate) fn hidden_command(command: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(command);
    c.creation_flags(0x0800_0000);
    c
}

/// Windows shell shortcuts for the top-bar Windows menu. Fixed key chords only.
pub fn win_shell(action: &str) -> R<()> {
    let keys: &[u8] = match action {
        "start" => &[0x5B],
        "snap" => &[0x5B, 0x5A],
        "taskview" => &[0x5B, 0x09],
        "newdesktop" => &[0x5B, 0x11, 0x44],
        "settings" => &[0x5B, 0x49],
        _ => return fail("Unknown Windows action"),
    };
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
        }
        unsafe {
            for k in keys {
                keybd_event(*k, 0, 0, 0);
            }
            for k in keys.iter().rev() {
                keybd_event(*k, 0, 2, 0);
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = keys;
        fail("Only available on Windows")
    }
}

/// Opens the installed Office app (from the Windows Start list) or the official web version.
pub fn open_office(kind: &str) -> R<String> {
    let (names, url): (&[&str], &str) = match kind {
        "word" => (&["Word", "Microsoft Word"], "https://word.new"),
        "excel" => (&["Excel", "Microsoft Excel"], "https://excel.new"),
        "powerpoint" => (&["PowerPoint", "Microsoft PowerPoint"], "https://powerpoint.new"),
        "outlook" => (&["Outlook", "Outlook (new)", "Outlook (classic)", "Microsoft Outlook"], "https://outlook.live.com/mail/"),
        _ => return fail("Unknown Office app"),
    };
    let apps = start_apps();
    for n in names {
        if let Some((name, id)) = apps.iter().find(|(a, _)| a.eq_ignore_ascii_case(n)) {
            open_target(&format!("startapp:{id}"))?;
            return Ok(name.clone());
        }
    }
    open_target(url)?;
    Ok(format!("{} on the web", names[0]))
}

/// Every app Windows shows in Start (Store apps included), as (name, AppUserModelID). Fixed PowerShell query, cached 10 minutes.
pub fn start_apps() -> Vec<(String, String)> {
    #[cfg(windows)]
    {
        use std::sync::Mutex;
        static CACHE: Mutex<Option<(std::time::Instant, Vec<(String, String)>)>> = Mutex::new(None);
        if let Some((t, v)) = CACHE.lock().ok().and_then(|c| c.clone()) {
            if t.elapsed().as_secs() < 600 {
                return v;
            }
        }
        let out = hidden_command("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-StartApps | ConvertTo-Json -Compress"])
            .output();
        let v = out.ok().map(|o| parse_start_apps(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default();
        if !v.is_empty() {
            if let Ok(mut c) = CACHE.lock() {
                *c = Some((std::time::Instant::now(), v.clone()));
            }
        }
        v
    }
    #[cfg(not(windows))]
    {
        vec![]
    }
}

pub fn parse_start_apps(json: &str) -> Vec<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(json.trim()).unwrap_or(serde_json::Value::Null);
    let list = if v.is_array() { v.as_array().cloned().unwrap_or_default() } else { vec![v] };
    list.iter()
        .filter_map(|a| Some((a["Name"].as_str()?.to_string(), a["AppID"].as_str()?.to_string())))
        .filter(|(n, id)| !n.is_empty() && !id.is_empty())
        .collect()
}

pub fn open_target(value: &str) -> R<String> {
    let value = value.trim();
    if let Some(id) = value.strip_prefix("startapp:") {
        // Only IDs Windows itself lists in Start can be launched.
        let Some((name, _)) = start_apps().into_iter().find(|(_, x)| x == id) else { return fail("That app is no longer installed.") };
        #[cfg(windows)]
        {
            hidden_command("explorer.exe").arg(format!("shell:AppsFolder\\{id}")).spawn()?;
        }
        return Ok(name);
    }
    if let Some(executable) = value.strip_prefix("app:") {
        let allowed = [
            "calc.exe",
            "notepad.exe",
            "mspaint.exe",
            "explorer.exe",
            "chrome.exe",
            "msedge.exe",
            "outlook.exe",
        ];
        if !allowed.contains(&executable) {
            return fail("That application is not in the voice-safe allowlist.");
        }
        #[cfg(windows)]
        {
            hidden_command(executable).spawn()?;
            return Ok(executable.to_string());
        }
        #[cfg(not(windows))]
        {
            let _ = executable;
            return fail("Desktop application launching is only available on Windows.");
        }
    }
    let target = extras::classify(value)?;
    match target {
        extras::Target::Url(url) => {
            #[cfg(windows)]
            {
                hidden_command("explorer.exe").arg(&url).spawn()?;
                Ok(url)
            }
            #[cfg(not(windows))]
            {
                let _ = url;
                fail("Website opening is only available on Windows.")
            }
        }
        extras::Target::Path(path) => {
            #[cfg(windows)]
            {
                let text = path.to_string_lossy().into_owned();
                hidden_command("explorer.exe").arg(&text).spawn()?;
                Ok(text)
            }
            #[cfg(not(windows))]
            {
                let _ = path;
                fail("File and folder opening is only available on Windows.")
            }
        }
    }
}


// ---------- installed apps, recent files, folder analysis, desktop shortcuts (all deterministic) ----------

fn start_menu_dirs() -> Vec<PathBuf> {
    [
        dirs::data_dir().map(|d| d.join("Microsoft").join("Windows").join("Start Menu").join("Programs")),
        std::env::var_os("ProgramData").map(|p| PathBuf::from(p).join("Microsoft").join("Windows").join("Start Menu").join("Programs")),
    ]
    .into_iter()
    .flatten()
    .filter(|p| p.is_dir())
    .collect()
}

/// Apps installed for this user or all users, as listed in the Start menu (shortcut files only).
pub fn installed_apps_in(roots: &[PathBuf]) -> Vec<(String, PathBuf)> {
    const SKIP: [&str; 8] = ["uninstall", "readme", "read me", "help", "documentation", "release notes", "license", "website"];
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let mut queue: VecDeque<(PathBuf, usize)> = roots.iter().map(|p| (p.clone(), 0)).collect();
    while let Some((dir, depth)) = queue.pop_front() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
            if m.is_dir() {
                if depth < 3 {
                    queue.push_back((p, depth + 1));
                }
                continue;
            }
            let ext = p.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            if ext != "lnk" && ext != "url" && ext != "appref-ms" {
                continue;
            }
            let Some(name) = p.file_stem().map(|n| n.to_string_lossy().into_owned()) else { continue };
            let n = normalise(&name);
            if SKIP.iter().any(|k| n.contains(k)) || out.iter().any(|(x, _)| normalise(x) == n) {
                continue;
            }
            out.push((name, p));
        }
    }
    out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    out
}

pub fn installed_apps() -> Vec<(String, PathBuf)> {
    installed_apps_in(&start_menu_dirs())
}

/// Best matches for a spoken or typed app name. More than one result means the caller must ask.
pub fn match_apps(query: &str, apps: &[(String, PathBuf)]) -> Vec<(String, PathBuf)> {
    let q = normalise(query);
    let q = q.trim_start_matches("the ").trim_start_matches("my ").trim_end_matches(" app").trim_end_matches(" application").trim();
    if q.is_empty() {
        return vec![];
    }
    let terms: Vec<&str> = q.split_whitespace().collect();
    let mut scored: Vec<(u8, usize, &(String, PathBuf))> = apps
        .iter()
        .filter_map(|a| {
            let n = normalise(&a.0);
            let s = if n == q {
                3
            } else if n.starts_with(q) || n.split_whitespace().any(|w| w == q) {
                2
            } else if terms.iter().all(|t| n.contains(t)) {
                1
            } else {
                return None;
            };
            Some((s, n.len(), a))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let Some(best) = scored.first().map(|x| x.0) else { return vec![] };
    let top: Vec<_> = scored.iter().filter(|x| x.0 == best).map(|x| x.2.clone()).collect();
    if best == 3 { top.into_iter().take(1).collect() } else { top.into_iter().take(5).collect() }
}

fn file_match(path: PathBuf, name: String, modified: Option<std::time::SystemTime>, is_folder: bool) -> FileMatch {
    let p = path.to_string_lossy().into_owned();
    FileMatch { id: p.clone(), name, path: p, is_folder, modified: modified.map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339()) }
}

/// Newest items in Downloads (`downloads`) or the files Windows lists as recently opened.
pub fn recent_items(downloads: bool, limit: usize) -> Vec<FileMatch> {
    if !downloads {
        return extras::recent_files()
            .into_iter()
            .take(limit)
            .map(|r| FileMatch { id: r.path.clone(), name: r.name, path: r.path, is_folder: false, modified: Some(r.modified) })
            .collect();
    }
    let Some(dir) = dirs::download_dir() else { return vec![] };
    newest_in(&dir, limit)
}

pub fn newest_in(dir: &std::path::Path, limit: usize) -> Vec<FileMatch> {
    let mut v: Vec<(std::time::SystemTime, FileMatch)> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let m = std::fs::symlink_metadata(e.path()).ok()?;
                    let t = m.modified().ok()?;
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") {
                        return None;
                    }
                    Some((t, file_match(e.path(), name, Some(t), m.is_dir())))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().take(limit).map(|x| x.1).collect()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SizedItem {
    pub name: String,
    pub path: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderStats {
    pub path: String,
    pub files: u64,
    pub folders: u64,
    pub bytes: u64,
    pub largest_files: Vec<SizedItem>,
    pub largest_folders: Vec<SizedItem>,
    pub complete: bool,
}

/// Size, counts and biggest items of a folder. Never follows links; stops after `max_entries` or `budget`.
pub fn analyse_folder(root: &std::path::Path, max_entries: u64, budget: std::time::Duration) -> R<FolderStats> {
    if !std::fs::symlink_metadata(root).map(|m| m.is_dir()).unwrap_or(false) {
        return fail("That folder doesn't exist.");
    }
    let start = std::time::Instant::now();
    let (mut files, mut folders, mut total, mut seen, mut complete) = (0u64, 0u64, 0u64, 0u64, true);
    let mut big: Vec<SizedItem> = Vec::new();
    let mut subs: std::collections::HashMap<PathBuf, u64> = std::collections::HashMap::new();
    let mut stack: Vec<(PathBuf, Option<PathBuf>)> = vec![(root.to_path_buf(), None)];
    'walk: while let Some((dir, top)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > max_entries || start.elapsed() > budget {
                complete = false;
                break 'walk;
            }
            let p = e.path();
            let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
            if m.file_type().is_symlink() {
                continue;
            }
            let owner = top.clone().unwrap_or_else(|| p.clone());
            if m.is_dir() {
                folders += 1;
                subs.entry(owner.clone()).or_insert(0);
                stack.push((p, Some(owner)));
            } else {
                files += 1;
                let len = m.len();
                total += len;
                if top.is_some() {
                    *subs.entry(owner).or_insert(0) += len;
                }
                big.push(SizedItem { name: e.file_name().to_string_lossy().into_owned(), path: p.to_string_lossy().into_owned(), bytes: len });
                if big.len() > 64 {
                    big.sort_by(|a, b| b.bytes.cmp(&a.bytes));
                    big.truncate(5);
                }
            }
        }
    }
    big.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    big.truncate(5);
    let mut sf: Vec<SizedItem> = subs
        .into_iter()
        .map(|(p, b)| SizedItem { name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), path: p.to_string_lossy().into_owned(), bytes: b })
        .collect();
    sf.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    sf.truncate(5);
    Ok(FolderStats { path: root.to_string_lossy().into_owned(), files, folders, bytes: total, largest_files: big, largest_folders: sf, complete })
}

pub fn human_size(b: u64) -> String {
    const U: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (b as f64, 0);
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{b} bytes") } else { format!("{v:.1} {}", U[i]) }
}

fn safe_name(label: &str) -> String {
    let n: String = label.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { ' ' } else { c }).collect();
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    let n: String = n.chars().take(80).collect();
    if n.is_empty() { "Shortcut".into() } else { n }
}

/// Creates a new shortcut file in `dir` (never overwrites). Websites and files become Internet shortcuts;
/// an installed app's Start-menu shortcut is copied as is.
pub fn create_shortcut_in(dir: &std::path::Path, target: &str, label: &str) -> R<PathBuf> {
    let t = extras::classify(target)?;
    let (ext, body, copy_from): (&str, Option<String>, Option<PathBuf>) = match t {
        extras::Target::Url(u) => ("url", Some(format!("[InternetShortcut]\r\nURL={u}\r\n")), None),
        extras::Target::Path(p) => {
            if !p.exists() {
                return fail("That file or folder no longer exists.");
            }
            let pe = p.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            if pe == "lnk" || pe == "url" {
                (if pe == "lnk" { "lnk" } else { "url" }, None, Some(p))
            } else {
                let s = p.to_string_lossy().replace('\\', "/").replace('%', "%25").replace(' ', "%20").replace('#', "%23");
                ("url", Some(format!("[InternetShortcut]\r\nURL=file:///{}\r\n", s.trim_start_matches('/'))), None)
            }
        }
    };
    let base = safe_name(label);
    let mut out = dir.join(format!("{base}.{ext}"));
    let mut n = 2;
    while out.exists() {
        out = dir.join(format!("{base} ({n}).{ext}"));
        n += 1;
    }
    match (body, copy_from) {
        (Some(b), _) => std::fs::write(&out, b)?,
        (None, Some(src)) => {
            std::fs::copy(&src, &out)?;
        }
        _ => return fail("Nothing to create."),
    }
    Ok(out)
}

pub fn create_desktop_shortcut(target: &str, label: &str) -> R<PathBuf> {
    let dir = dirs::desktop_dir().ok_or_else(|| AppErr::from("Desktop folder not found"))?;
    create_shortcut_in(&dir, target, label)
}

/// Removes a shortcut this app just created on the desktop (used by Undo only).
pub fn remove_created_shortcut(path: &str) -> R<()> {
    let p = PathBuf::from(path);
    let dir = dirs::desktop_dir().ok_or_else(|| AppErr::from("Desktop folder not found"))?;
    let ext = p.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if p.parent() != Some(dir.as_path()) || !(ext == "url" || ext == "lnk") {
        return fail("Only a shortcut this app created on your desktop can be removed.");
    }
    std::fs::remove_file(p)?;
    Ok(())
}

#[cfg(test)]
mod pc_tests {
    use super::*;
    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mdh-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn finds_installed_apps_and_asks_when_ambiguous() {
        let d = tmp("apps");
        std::fs::create_dir_all(d.join("Adobe")).unwrap();
        for f in ["Adobe/Adobe Photoshop 2026.lnk", "Adobe/Adobe Premiere Pro 2026.lnk", "Spotify.lnk", "Uninstall Spotify.lnk", "Notes.txt"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        let apps = installed_apps_in(&[d.clone()]);
        assert_eq!(apps.len(), 3);
        assert_eq!(match_apps("spotify", &apps).len(), 1);
        assert_eq!(match_apps("open photoshop", &apps).len(), 0);
        assert_eq!(match_apps("photoshop", &apps)[0].0, "Adobe Photoshop 2026");
        assert_eq!(match_apps("adobe", &apps).len(), 2);
        assert!(match_apps("excel", &apps).is_empty());
    }
    #[test]
    fn finds_store_apps_from_start_list() {
        let list = parse_start_apps(r#"[{"Name":"WhatsApp","AppID":"5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"},{"Name":"PackMate","AppID":"x"}]"#);
        assert_eq!(list.len(), 2);
        assert_eq!(parse_start_apps(r#"{"Name":"Spotify","AppID":"Spotify.exe"}"#).len(), 1);
        let apps: Vec<(String, PathBuf)> = list.into_iter().map(|(n, id)| (n, PathBuf::from(id))).collect();
        let hit = match_apps("whatsapp", &apps);
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0].0, "WhatsApp");
        assert!(crate::voice_intent::score_text_match("whatsapp", "PackMate", "") < 0.7);
        assert!(open_target("startapp:not-a-real-app").is_err());
        assert!(win_shell("cmd /c calc").is_err());
        assert!(open_office("notepad").is_err());
    }

    #[test]
    fn analyses_folder_sizes() {
        let d = tmp("size");
        std::fs::create_dir_all(d.join("big/inner")).unwrap();
        std::fs::write(d.join("big/inner/a.bin"), vec![0u8; 5000]).unwrap();
        std::fs::write(d.join("small.txt"), vec![0u8; 10]).unwrap();
        let s = analyse_folder(&d, 10_000, std::time::Duration::from_secs(5)).unwrap();
        assert_eq!((s.files, s.folders, s.bytes, s.complete), (2, 2, 5010, true));
        assert_eq!(s.largest_files[0].name, "a.bin");
        assert_eq!((s.largest_folders[0].name.as_str(), s.largest_folders[0].bytes), ("big", 5000));
        assert!(!analyse_folder(&d, 1, std::time::Duration::from_secs(5)).unwrap().complete);
        assert!(analyse_folder(&d.join("nope"), 10, std::time::Duration::from_secs(1)).is_err());
        assert_eq!(human_size(1536), "1.5 KB");
    }
    #[test]
    fn creates_shortcuts_without_overwriting() {
        let d = tmp("lnk");
        let a = create_shortcut_in(&d, "https://thestreamic.in/", "The Streamic").unwrap();
        let b = create_shortcut_in(&d, "https://thestreamic.in/", "The Streamic").unwrap();
        assert!(a.ends_with("The Streamic.url") && b.ends_with("The Streamic (2).url"));
        assert!(std::fs::read_to_string(&a).unwrap().contains("URL=https://thestreamic.in/"));
        let f = d.join("my file.txt");
        std::fs::write(&f, b"x").unwrap();
        let c = create_shortcut_in(&d, f.to_str().unwrap(), "A/B:C").unwrap();
        assert!(c.ends_with("A B C.url") && std::fs::read_to_string(&c).unwrap().contains("my%20file.txt"));
        assert!(create_shortcut_in(&d, "javascript:alert(1)", "x").is_err());
        assert!(create_shortcut_in(&d, d.join("gone.txt").to_str().unwrap(), "x").is_err());
        let n = newest_in(&d, 2);
        assert_eq!(n.len(), 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_apps_are_resolved() {
        assert_eq!(
            resolve_application("Calculator"),
            Some(DesktopTarget::Application {
                label: "Calculator".into(),
                executable: "calc.exe".into()
            })
        );
        assert!(resolve_application("PowerShell").is_none());
    }

    #[test]
    fn website_aliases_are_https() {
        assert_eq!(
            target_value(&resolve_website("Gmail").unwrap()),
            "https://mail.google.com/"
        );
        assert!(resolve_website("file:///secret").is_none());
    }

    #[test]
    fn folder_search_is_bounded_for_empty_queries() {
        assert!(search_files("", true).is_empty());
    }
}

// ---------- email drafts (never sent by the app) ----------
const MAILTO_BODY_MAX: usize = 1500;

pub(crate) fn pct(s: &str) -> String {
    let mut o = String::new();
    for b in s.replace("\r\n", "\n").replace('\n', "\r\n").bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// "Subject: …" on the first line becomes the subject; the rest is the body.
pub fn split_subject(text: &str) -> (String, String) {
    let t = text.trim();
    let first = t.lines().next().unwrap_or("");
    match first.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("subject")) {
        Some((_, sub)) => (sub.trim().to_string(), t[first.len()..].trim().to_string()),
        None => (String::new(), t.to_string()),
    }
}

/// mailto link with no recipient (the user picks who it goes to). Long bodies are cut; the caller copies the full text.
pub fn mailto(subject: &str, body: &str) -> (String, bool) {
    let cut = body.chars().count() > MAILTO_BODY_MAX;
    let b: String = if cut { body.chars().take(MAILTO_BODY_MAX).collect::<String>() + "\n\n[Draft shortened. Paste the full text: Ctrl+V]" } else { body.to_string() };
    (format!("mailto:?subject={}&body={}", pct(subject), pct(&b)), cut)
}

/// Opens a new draft in the default mail app. Nothing is sent. The full text is also put on the clipboard.
pub fn open_email_draft(text: &str) -> R<bool> {
    let (subject, body) = split_subject(text);
    let (url, cut) = mailto(&subject, &body);
    if let Ok(mut c) = arboard::Clipboard::new() {
        let _ = c.set_text(body.clone());
    }
    #[cfg(windows)]
    {
        hidden_command("explorer.exe").arg(&url).spawn()?;
        Ok(cut)
    }
    #[cfg(not(windows))]
    {
        let _ = (url, cut);
        fail("Email drafts open only on Windows.")
    }
}

#[cfg(test)]
mod draft_tests {
    use super::*;
    #[test]
    fn mailto_has_no_recipient_and_encodes() {
        let (s, b) = split_subject("Subject: Late invoice & fee\n\nHi Ana,\nThanks!");
        assert_eq!((s.as_str(), b.as_str()), ("Late invoice & fee", "Hi Ana,\nThanks!"));
        let (u, cut) = mailto(&s, &b);
        assert_eq!(u, "mailto:?subject=Late%20invoice%20%26%20fee&body=Hi%20Ana%2C%0D%0AThanks%21");
        assert!(!cut);
        assert_eq!(split_subject("No subject here").0, "");
        let (u, cut) = mailto("", &"é".repeat(2000));
        assert!(cut && u.contains("%C3%A9") && u.contains("Ctrl%2BV"));
    }
}
