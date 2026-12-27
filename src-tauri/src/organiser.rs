//! Organiser: file tidy-up, batch rename, conversions and read-only PC checks. No AI, no network.
//! Safety rules: a plan is shown first and applied by id; files are only moved or copied, never deleted or overwritten; last run can be undone.
use crate::core::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const MAX_FILES: usize = 500;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Move {
    pub from: String,
    pub to: String,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub id: String,
    pub moves: Vec<Move>,
    pub skipped: usize,
}
static PLANS: Mutex<Option<HashMap<String, Vec<Move>>>> = Mutex::new(None);

fn low(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}
/// Refuses system folders, whole drives, the user's home itself, app data and software projects.
pub fn safe_dir(dir: &str) -> R<PathBuf> {
    let p = PathBuf::from(dir);
    if !p.is_absolute() || !p.is_dir() {
        return fail("Choose a folder that exists on this PC.");
    }
    let given = p.clone();
    let p = p.canonicalize().map_err(|_| AppErr::from("Cannot open this folder.".to_string()))?;
    let l = low(&p).trim_start_matches("\\\\?\\").to_string();
    if p.parent().is_none() || l.len() <= 3 {
        return fail("A whole drive cannot be organised. Choose a folder inside it.");
    }
    if let Some(h) = dirs::home_dir().and_then(|h| h.canonicalize().ok()) {
        if h == p {
            return fail("Your whole user folder cannot be organised. Choose a folder inside it, for example Downloads.");
        }
    }
    let parts: Vec<&str> = l.split('\\').collect();
    if ["windows", "program files", "program files (x86)", "programdata", "$recycle.bin", "system volume information"].iter().any(|b| parts.get(1) == Some(b)) || parts.contains(&"appdata") {
        return fail("This is a Windows or app folder. It is left alone to keep your PC working.");
    }
    let mut up = Some(p.as_path());
    while let Some(d) = up {
        if [".git", "package.json", "Cargo.toml", "pyproject.toml", "node_modules"].iter().any(|m| d.join(m).exists()) {
            return fail("This looks like a software project. Moving its files could break it, so it is left alone.");
        }
        up = d.parent();
    }
    Ok(given)
}
fn files_in(dir: &Path) -> R<(Vec<PathBuf>, usize)> {
    let (mut out, mut skipped) = (vec![], 0);
    for e in std::fs::read_dir(dir)? {
        let Ok(e) = e else { continue };
        let Ok(t) = e.file_type() else { continue };
        if !t.is_file() {
            continue;
        }
        let n = e.file_name().to_string_lossy().to_lowercase();
        let ext = n.rsplit('.').next().unwrap_or("").to_string();
        if n.starts_with('.') || n.starts_with("~$") || ["lnk", "url", "ini", "tmp", "crdownload", "part", "partial"].contains(&ext.as_str()) {
            skipped += 1;
            continue;
        }
        out.push(e.path());
    }
    out.sort();
    if out.len() > MAX_FILES {
        return fail(format!("This folder has {} files. Up to {MAX_FILES} can be handled at once.", out.len()));
    }
    Ok((out, skipped))
}
pub fn group_of(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "svg" | "tif" | "tiff" => "Images",
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "wmv" => "Videos",
        "mp3" | "wav" | "m4a" | "flac" | "aac" | "ogg" => "Audio",
        "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "odt" => "Documents",
        "xls" | "xlsx" | "csv" | "ods" => "Spreadsheets",
        "ppt" | "pptx" | "odp" => "Presentations",
        "zip" | "rar" | "7z" | "tar" | "gz" => "Archives",
        "exe" | "msi" | "msix" | "appx" => "Installers",
        _ => "Other",
    }
}
/// A name that is free on disk and not used twice in the same plan.
fn free(dir: &Path, name: &str, used: &mut HashSet<String>) -> PathBuf {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut n = 1;
    loop {
        let c = dir.join(if n == 1 { name.to_string() } else { format!("{stem} ({n}){ext}") });
        if !c.exists() && used.insert(low(&c)) {
            return c;
        }
        n += 1;
    }
}
fn store(moves: Vec<Move>, skipped: usize) -> R<Plan> {
    let id = uuid::Uuid::new_v4().to_string();
    let mut g = PLANS.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(HashMap::new);
    m.clear();
    m.insert(id.clone(), moves.clone());
    Ok(Plan { id, moves, skipped })
}
/// mode: "type" (Images, Documents...), "month" (2026-12), "dated" (one new folder named with today's date; optional word filter).
pub fn plan_tidy(dir: &str, mode: &str, word: &str) -> R<Plan> {
    let root = safe_dir(dir)?;
    let (files, skipped) = files_in(&root)?;
    let (mut used, mut moves) = (HashSet::new(), vec![]);
    let w = word.trim().to_lowercase();
    for f in files {
        let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
        if !w.is_empty() && !name.to_lowercase().contains(&w) {
            continue;
        }
        let sub = match mode {
            "type" => group_of(&name).to_string(),
            "month" => {
                let t: chrono::DateTime<chrono::Local> = std::fs::metadata(&f)?.modified()?.into();
                t.format("%Y-%m").to_string()
            }
            "dated" => chrono::Local::now().format("%Y-%m-%d").to_string(),
            _ => return fail("Unknown way to organise"),
        };
        let to = free(&root.join(sub), &name, &mut used);
        moves.push(Move { from: f.to_string_lossy().into(), to: to.to_string_lossy().into() });
    }
    store(moves, skipped)
}
pub fn valid_name(n: &str) -> bool {
    let stem = n.split('.').next().unwrap_or("").to_uppercase();
    let dev = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    !n.trim().is_empty() && n.chars().count() <= 200 && !n.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*']) && !n.chars().any(|c| c.is_control()) && !n.ends_with(['.', ' ']) && !dev
}
/// Renames files in one folder: replace text, or a new base name with numbers. Extensions never change.
pub fn plan_rename(dir: &str, find: &str, with: &str, base: &str) -> R<Plan> {
    let root = safe_dir(dir)?;
    let (files, skipped) = files_in(&root)?;
    if find.is_empty() && base.trim().is_empty() {
        return fail("Type the text to replace, or a new name.");
    }
    let (mut used, mut moves) = (HashSet::new(), vec![]);
    for (i, f) in files.iter().enumerate() {
        let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
        let (stem, ext) = match name.rfind('.') {
            Some(i) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
            _ => (name.clone(), String::new()),
        };
        let ns = if base.trim().is_empty() { stem.replace(find, with) } else { format!("{} {:03}", base.trim(), i + 1) };
        let nn = format!("{}{ext}", ns.trim());
        if nn == name || ns.trim().is_empty() {
            continue;
        }
        if !valid_name(&nn) {
            return fail(format!("Windows does not allow the name \"{nn}\"."));
        }
        // Changing only capitals maps to the same file on Windows: leave it.
        if nn.to_lowercase() == name.to_lowercase() {
            continue;
        }
        let to = free(&root, &nn, &mut used);
        moves.push(Move { from: f.to_string_lossy().into(), to: to.to_string_lossy().into() });
    }
    store(moves, skipped)
}
/// Moves one file without ever replacing another one.
#[cfg(windows)]
fn mv(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS};
    let w = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let (a, b) = (w(from), w(to));
    unsafe { MoveFileExW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr()), MOVE_FILE_FLAGS(0)) }.map_err(|e| std::io::Error::other(e.message()))
}
#[cfg(not(windows))]
fn mv(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() {
        return Err(std::io::Error::other("target exists"));
    }
    std::fs::rename(from, to)
}
#[derive(Serialize, Debug)]
pub struct Done {
    pub done: usize,
    pub failed: Vec<String>,
}
fn run_moves(moves: &[Move]) -> (Vec<Move>, Vec<String>) {
    let (mut ok, mut bad) = (vec![], vec![]);
    for m in moves {
        let (f, t) = (Path::new(&m.from), Path::new(&m.to));
        let r = (|| {
            if let Some(d) = t.parent() {
                std::fs::create_dir_all(d)?;
            }
            mv(f, t)
        })();
        match r {
            Ok(()) => ok.push(m.clone()),
            Err(e) => bad.push(format!("{}: {e}", f.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    (ok, bad)
}
pub fn apply(c: &Core, id: &str) -> R<Done> {
    let moves = PLANS.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|m| m.remove(id));
    let Some(moves) = moves else { return fail("Preview the changes again first.") };
    let (ok, failed) = run_moves(&moves);
    if !ok.is_empty() {
        c.set_setting("organiserUndo", &json!(ok))?;
    }
    Ok(Done { done: ok.len(), failed })
}
pub fn undo(c: &Core) -> R<Done> {
    let v: Vec<Move> = c.setting("organiserUndo").and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
    if v.is_empty() {
        return fail("Nothing to undo.");
    }
    let back: Vec<Move> = v.iter().rev().map(|m| Move { from: m.to.clone(), to: m.from.clone() }).collect();
    let (ok, failed) = run_moves(&back);
    let left: Vec<Move> = v.into_iter().filter(|m| !ok.iter().any(|o| o.from == m.to)).collect();
    c.set_setting("organiserUndo", &json!(left))?;
    // Remove only folders that are now empty (remove_dir refuses anything else).
    for d in ok.iter().filter_map(|m| Path::new(&m.from).parent()).collect::<HashSet<_>>() {
        let _ = std::fs::remove_dir(d);
    }
    Ok(Done { done: ok.len(), failed })
}

// ---------- conversions: always a new file in a "Converted" folder ----------
fn out_path(src: &Path, ext: &str) -> R<PathBuf> {
    let d = src.parent().ok_or_else(|| AppErr::from("No folder".to_string()))?.join("Converted");
    std::fs::create_dir_all(&d)?;
    let stem = src.file_stem().unwrap_or_default().to_string_lossy();
    Ok(free(&d, &format!("{stem}.{ext}"), &mut HashSet::new()))
}
fn write_new(p: &Path, b: &[u8]) -> R<()> {
    use std::io::Write;
    std::fs::OpenOptions::new().write(true).create_new(true).open(p)?.write_all(b)?;
    Ok(())
}
pub fn convert_image(src: &Path, to: &str, max_w: u32, quality: u8) -> R<PathBuf> {
    let q = quality.clamp(10, 100);
    let mut rd = image::ImageReader::open(src)?.with_guessed_format()?;
    rd.no_limits();
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(20_000);
    lim.max_image_height = Some(20_000);
    lim.max_alloc = Some(1 << 30);
    rd.limits(lim);
    use image::ImageDecoder;
    let mut dec = rd.into_decoder().map_err(|e| AppErr::from(format!("Cannot read this picture: {e}")))?;
    let turn = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut im = image::DynamicImage::from_decoder(dec).map_err(|e| AppErr::from(format!("Cannot read this picture: {e}")))?;
    im.apply_orientation(turn);
    if max_w > 0 && im.width() > max_w {
        im = im.resize(max_w, u32::MAX, image::imageops::FilterType::Lanczos3);
    }
    let mut b = std::io::Cursor::new(vec![]);
    let bytes = match to {
        "png" => {
            im.write_to(&mut b, image::ImageFormat::Png).map_err(|e| AppErr::from(e.to_string()))?;
            b.into_inner()
        }
        "jpg" => {
            // JPG has no transparency: put see-through pictures on white instead of black.
            let rgba = im.to_rgba8();
            let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
            for (o, i) in rgb.pixels_mut().zip(rgba.pixels()) {
                let a = i[3] as u32;
                *o = image::Rgb([0, 1, 2].map(|k| ((i[k] as u32 * a + 255 * (255 - a)) / 255) as u8));
            }
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, q).encode_image(&rgb).map_err(|e| AppErr::from(e.to_string()))?;
            b.into_inner()
        }
        "webp" => {
            let r = im.to_rgba8();
            if r.width() > 16383 || r.height() > 16383 {
                return fail("WebP allows up to 16383 pixels. Choose a smaller width.");
            }
            webp::Encoder::from_rgba(&r, r.width(), r.height()).encode(q as f32).to_vec()
        }
        _ => return fail("Choose JPG, PNG or WebP"),
    };
    let out = out_path(src, to)?;
    write_new(&out, &bytes)?;
    Ok(out)
}
/// FFmpeg is never bundled: it is used only when the user has installed it.
pub fn ffmpeg() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let mut dirs_: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).filter(|d| d.is_absolute()).collect()).unwrap_or_default();
    if let Some(l) = dirs::data_local_dir() {
        dirs_.push(l.join("Microsoft\\WinGet\\Links"));
    }
    dirs_.into_iter().map(|d| d.join(exe)).find(|p| p.is_file())
}
pub fn convert_media(src: &Path, to: &str) -> R<PathBuf> {
    let Some(ff) = ffmpeg() else { return fail("Sound and video need the free FFmpeg program, which is not installed on this PC.") };
    let (ext, args): (&str, &[&str]) = match to {
        "mp3" => ("mp3", &["-vn", "-b:a", "192k"]),
        "wav" => ("wav", &["-vn"]),
        "mp4small" => ("mp4", &["-vf", "scale='min(1280,iw)':-2", "-c:v", "h264_mf", "-b:v", "2500k", "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart"]),
        _ => return fail("Unknown format"),
    };
    let out = out_path(src, ext)?;
    let run = |a: &[&str]| -> R<bool> {
        #[cfg(windows)]
        let mut c = crate::desktop::hidden_command(&ff.to_string_lossy());
        #[cfg(not(windows))]
        let mut c = std::process::Command::new(&ff);
        let o = c.args(["-nostdin", "-hide_banner", "-loglevel", "error", "-n", "-protocol_whitelist", "file", "-i"]).arg(src).args(a).arg(&out).output()?;
        Ok(o.status.success() && std::fs::metadata(&out).map(|m| m.len() > 0).unwrap_or(false))
    };
    let mut ok = run(args)?;
    if !ok && to == "mp4small" {
        // No Windows video encoder in this FFmpeg build: remove only our own failed output, then use its software encoder.
        let _ = std::fs::remove_file(&out);
        ok = run(&["-vf", "scale='min(1280,iw)':-2", "-c:v", "libx264", "-preset", "veryfast", "-crf", "28", "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart"])?;
    }
    if !ok {
        let _ = std::fs::remove_file(&out);
        return fail("FFmpeg could not convert this file.");
    }
    Ok(out)
}
pub fn convert(paths: &[String], to: &str, max_w: u32, quality: u8) -> R<Value> {
    if paths.is_empty() || paths.len() > 200 {
        return fail("Choose between 1 and 200 files.");
    }
    let (mut out, mut failed) = (vec![], vec![]);
    for p in paths {
        let s = Path::new(p);
        let r = if !s.is_absolute() || !s.is_file() {
            fail("File not found")
        } else {
            match to {
                "jpg" | "png" | "webp" => convert_image(s, to, max_w, quality),
                "txt" => crate::attach::read(p).map_err(AppErr::from).and_then(|a| {
                    let o = out_path(s, "txt")?;
                    write_new(&o, a.text.as_bytes())?;
                    Ok(o)
                }),
                _ => convert_media(s, to),
            }
        };
        match r {
            Ok(o) => out.push(json!({"from": p, "to": o.to_string_lossy(), "before": std::fs::metadata(s).map(|m| m.len()).unwrap_or(0), "after": std::fs::metadata(&o).map(|m| m.len()).unwrap_or(0)})),
            Err(e) => failed.push(format!("{}: {}", s.file_name().unwrap_or_default().to_string_lossy(), e.msg)),
        }
    }
    Ok(json!({"done": out, "failed": failed}))
}

// ---------- PC check: fixed, read-only questions to Windows ----------
#[cfg_attr(not(windows), allow(dead_code))]
const CHECK_PS: &str = r#"$ErrorActionPreference='SilentlyContinue'; [Console]::OutputEncoding=[Text.Encoding]::UTF8
$sp=Get-CimInstance Win32_Service -Filter "Name='Spooler'"
$pr=@(Get-CimInstance Win32_Printer | ForEach-Object { @{name=$_.Name;def=[bool]$_.Default;offline=[bool]$_.WorkOffline;status=[int]$_.PrinterStatus;error=[int]$_.DetectedErrorState} })
$jobs=@(Get-CimInstance Win32_PrintJob).Count
$dk=@(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3' | ForEach-Object { @{name=$_.DeviceID;free=[double]$_.FreeSpace;size=[double]$_.Size} })
$os=Get-CimInstance Win32_OperatingSystem
$up=((Get-Date)-$os.LastBootUpTime).TotalDays
$net=@(Get-CimInstance Win32_NetworkAdapterConfiguration -Filter 'IPEnabled=True' | Where-Object { $_.DefaultIPGateway }).Count
$rb=(Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired')
@{spooler=[string]$sp.State;printers=$pr;jobs=$jobs;disks=$dk;ramFree=[double]$os.FreePhysicalMemory*1024;ramTotal=[double]$os.TotalVisibleMemorySize*1024;upDays=$up;network=$net;restart=$rb} | ConvertTo-Json -Depth 4 -Compress"#;

#[derive(Serialize, Debug, PartialEq)]
pub struct Finding {
    pub ok: bool,
    pub title: String,
    pub fix: String,
}
pub fn findings(v: &Value) -> Vec<Finding> {
    let mut o = vec![];
    let mut add = |ok: bool, t: String, f: &str| o.push(Finding { ok, title: t, fix: f.into() });
    if v["spooler"] == "Running" {
        add(true, "The Windows print service is running".into(), "");
    } else {
        add(false, "The Windows print service is stopped".into(), "Restart the PC. If it stays stopped: Start → type services → Print Spooler → Start.");
    }
    let pr = v["printers"].as_array().cloned().unwrap_or_default();
    if pr.is_empty() {
        add(false, "No printer is installed".into(), "Settings → Bluetooth & devices → Printers & scanners → Add device.");
    }
    for p in &pr {
        let n = p["name"].as_str().unwrap_or("Printer");
        let what = match p["error"].as_i64().unwrap_or(0) {
            4 => Some(("has no paper", "Add paper, then press the button on the printer.")),
            6 => Some(("has no toner or ink", "Replace the toner or ink.")),
            7 => Some(("has an open door", "Close every cover on the printer.")),
            8 => Some(("has a paper jam", "Switch it off, gently remove the paper, then switch it on.")),
            _ => None,
        };
        if let Some((w, f)) = what {
            add(false, format!("{n} {w}"), f);
        } else if p["offline"] == true || p["status"] == 7 || p["error"] == 9 {
            add(false, format!("{n} is offline"), "Check it is switched on and on the same Wi-Fi or cable. Then Printers & scanners → your printer → Open queue → Printer menu → untick Use printer offline.");
        } else if p["def"] == true {
            add(true, format!("{n} (default printer) reports no problem"), "");
        }
    }
    match v["jobs"].as_i64().unwrap_or(0) {
        0 => {}
        n => add(false, format!("{n} print job{} waiting", if n == 1 { " is" } else { "s are" }), "Printers & scanners → your printer → Open queue. Cancel a job that is stuck, then print again."),
    }
    for d in v["disks"].as_array().into_iter().flatten() {
        let (f, s) = (d["free"].as_f64().unwrap_or(0.0), d["size"].as_f64().unwrap_or(0.0));
        if s > 0.0 {
            let low = f / s < 0.1;
            add(!low, format!("Drive {} has {} free of {}", d["name"].as_str().unwrap_or(""), crate::desktop::human_size(f as u64), crate::desktop::human_size(s as u64)), if low { "Settings → System → Storage → Cleanup recommendations." } else { "" });
        }
    }
    let (f, t) = (v["ramFree"].as_f64().unwrap_or(0.0), v["ramTotal"].as_f64().unwrap_or(0.0));
    if t > 0.0 {
        let low = f / t < 0.1;
        add(!low, format!("Memory: {} free of {}", crate::desktop::human_size(f as u64), crate::desktop::human_size(t as u64)), if low { "Close browser tabs and apps you are not using." } else { "" });
    }
    let net = v["network"].as_i64().unwrap_or(0) > 0;
    add(net, if net { "Connected to a network".into() } else { "Not connected to a network".into() }, if net { "" } else { "Check Wi-Fi or the cable, then restart the router." });
    if v["restart"] == true {
        add(false, "Windows updates are waiting for a restart".into(), "Save your work and restart the PC.");
    }
    if v["upDays"].as_f64().unwrap_or(0.0) > 14.0 {
        add(false, format!("The PC has not been restarted for {} days", v["upDays"].as_f64().unwrap_or(0.0) as i64), "A restart often fixes slowness and printing.");
    }
    o.sort_by_key(|x| x.ok);
    o
}
pub fn pc_check() -> R<Vec<Finding>> {
    #[cfg(windows)]
    {
        let o = crate::desktop::hidden_command("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", CHECK_PS]).output()?;
        let v: Value = serde_json::from_str(String::from_utf8_lossy(&o.stdout).trim().trim_start_matches('\u{feff}')).map_err(|_| AppErr::from("Windows did not answer the check. Try again.".to_string()))?;
        Ok(findings(&v))
    }
    #[cfg(not(windows))]
    {
        fail("The PC check needs Windows")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    // The Windows temp folder is inside AppData, which safe_dir refuses on purpose.
    fn user_dir() -> tempfile::TempDir {
        if cfg!(windows) { tempfile::tempdir_in(dirs::home_dir().unwrap()).unwrap() } else { tempfile::tempdir().unwrap() }
    }
    fn touch(d: &Path, n: &str) {
        std::fs::write(d.join(n), n).unwrap();
    }
    #[test]
    fn tidy_previews_moves_never_overwrites_and_undoes() {
        let (c, _k) = test_core();
        let t = user_dir();
        let d = t.path();
        for n in ["a.pdf", "b.JPG", "c.lnk", "d.tmp", "odd"] {
            touch(d, n);
        }
        std::fs::create_dir(d.join("Documents")).unwrap();
        std::fs::write(d.join("Documents/a.pdf"), "old one").unwrap();
        let p = plan_tidy(&d.to_string_lossy(), "type", "").unwrap();
        assert_eq!((p.moves.len(), p.skipped), (3, 2));
        assert!(d.join("a.pdf").exists(), "preview changes nothing");
        let r = apply(&c, &p.id).unwrap();
        assert_eq!((r.done, r.failed.len()), (3, 0));
        assert_eq!(std::fs::read_to_string(d.join("Documents/a.pdf")).unwrap(), "old one");
        assert_eq!(std::fs::read_to_string(d.join("Documents/a (2).pdf")).unwrap(), "a.pdf");
        assert!(apply(&c, &p.id).is_err(), "a plan runs once");
        assert_eq!(undo(&c).unwrap().done, 3);
        assert!(d.join("a.pdf").exists() && d.join("odd").exists() && d.join("Documents/a.pdf").exists() && !d.join("Images").exists());
        assert!(undo(&c).is_err());
    }
    #[test]
    fn file_that_appears_after_preview_is_not_replaced() {
        let (c, _k) = test_core();
        let t = user_dir();
        touch(t.path(), "x.pdf");
        let p = plan_tidy(&t.path().to_string_lossy(), "type", "").unwrap();
        std::fs::create_dir(t.path().join("Documents")).unwrap();
        std::fs::write(t.path().join("Documents/x.pdf"), "new").unwrap();
        let r = apply(&c, &p.id).unwrap();
        assert_eq!((r.done, r.failed.len()), (0, 1));
        assert_eq!(std::fs::read_to_string(t.path().join("x.pdf")).unwrap(), "x.pdf");
        assert_eq!(std::fs::read_to_string(t.path().join("Documents/x.pdf")).unwrap(), "new");
    }
    #[test]
    fn dated_folder_filter_and_rename() {
        let t = user_dir();
        for n in ["report 1.docx", "report 2.docx", "photo.png"] {
            touch(t.path(), n);
        }
        let dir = t.path().to_string_lossy().to_string();
        let p = plan_tidy(&dir, "dated", "report").unwrap();
        assert_eq!(p.moves.len(), 2);
        assert!(p.moves[0].to.contains(&chrono::Local::now().format("%Y-%m-%d").to_string()));
        let r = plan_rename(&dir, "report", "Weekly", "").unwrap();
        assert!(r.moves.len() == 2 && r.moves[0].to.ends_with("Weekly 1.docx"));
        assert!(plan_rename(&dir, "", "", "Trip").unwrap().moves[0].to.ends_with("Trip 001.png"));
        assert!(plan_rename(&dir, "report", "a/b", "").is_err() && plan_rename(&dir, "", "", "").is_err());
        assert!(!valid_name("con.txt") && !valid_name("a?.txt") && valid_name("Invoice 12.pdf"));
    }
    #[test]
    fn risky_folders_refused() {
        assert!(safe_dir("/").is_err() && safe_dir("relative").is_err());
        assert!(safe_dir(&dirs::home_dir().unwrap().to_string_lossy()).is_err());
        #[cfg(windows)]
        assert!(safe_dir(&tempfile::tempdir().unwrap().path().to_string_lossy()).is_err(), "AppData is refused");
        let t = user_dir();
        touch(t.path(), "package.json");
        std::fs::create_dir(t.path().join("src")).unwrap();
        assert!(safe_dir(&t.path().join("src").to_string_lossy()).is_err());
    }
    #[test]
    fn images_convert_to_new_files_and_shrink() {
        let t = tempfile::tempdir().unwrap();
        let s = t.path().join("p.png");
        image::RgbaImage::from_fn(400, 200, |x, y| image::Rgba([x as u8, y as u8, 90, if x < 10 { 0 } else { 255 }])).save(&s).unwrap();
        let before = std::fs::read(&s).unwrap();
        for f in ["webp", "jpg", "png"] {
            let o = convert_image(&s, f, 100, 80).unwrap();
            let im = image::open(&o).unwrap();
            assert_eq!((im.width(), im.height()), (100, 50));
            if f == "jpg" {
                assert!(im.to_rgb8().get_pixel(0, 0)[0] > 200, "transparent becomes white");
            }
        }
        assert_ne!(convert_image(&s, "webp", 0, 80).unwrap(), convert_image(&s, "webp", 0, 80).unwrap());
        assert_eq!(std::fs::read(&s).unwrap(), before);
        let r = convert(&[s.to_string_lossy().into(), "/nope.png".into()], "jpg", 0, 80).unwrap();
        assert!(r["done"].as_array().unwrap().len() == 1 && r["failed"].as_array().unwrap().len() == 1);
    }
    #[test]
    fn media_converts_when_ffmpeg_is_installed() {
        let Some(ff) = ffmpeg() else { return };
        let t = tempfile::tempdir().unwrap();
        let s = t.path().join("v.mp4");
        let ok = std::process::Command::new(ff).args(["-loglevel", "error", "-f", "lavfi", "-i", "testsrc=d=1:s=320x240", "-f", "lavfi", "-i", "sine=d=1", "-shortest"]).arg(&s).status().unwrap();
        assert!(ok.success());
        for f in ["mp3", "wav", "mp4small"] {
            assert!(convert_media(&s, f).unwrap().is_file());
        }
        assert!(convert_media(&s, "exe").is_err());
    }
    #[test]
    fn check_explains_printer_in_plain_words() {
        let f = findings(&json!({"spooler":"Running","printers":[{"name":"HP","def":true,"offline":true,"status":3,"error":0},{"name":"PDF","def":false,"offline":false,"status":3,"error":0}],"jobs":1,"disks":[{"name":"C:","free":5e9,"size":1e11}],"ramFree":4e9,"ramTotal":8e9,"upDays":2.0,"network":1,"restart":false}));
        let bad: Vec<&str> = f.iter().filter(|x| !x.ok).map(|x| x.title.as_str()).collect();
        assert!(bad.contains(&"HP is offline") && bad.contains(&"1 print job is waiting") && bad.len() == 3, "{bad:?}");
        assert!(findings(&json!({})).iter().any(|x| x.title.contains("No printer")));
    }
    #[test]
    #[ignore]
    fn live_pc_check() {
        let f = pc_check().unwrap();
        println!("{f:?}");
        assert!(f.iter().any(|x| x.title.starts_with("Drive ")));
    }
}
