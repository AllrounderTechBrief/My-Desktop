//! Creator Bridge (v1.15): starts the owner's creator apps with fixed arguments.
//! Paths come from known install folders or one the user picked in Settings; AI can never set a path.
//! Apps are started directly (no shell); nothing is deleted or overwritten.
use crate::core::*;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const APPS: [(&str, &str, &str); 4] = [
    ("vistora", "Vistora", "Vistora.exe"),
    ("vault_studio", "Vault Studio", "VaultStudio.exe"),
    ("clipforge", "ClipForge", "ClipForge.exe"),
    ("assetvista", "AssetVista Pro", "AssetVista.exe"),
];
pub const VIDEO_EXT: &[&str] = &["mp4", "mov", "mkv", "m4v", "avi", "webm", "mp3", "wav", "m4a", "srt", "vtt", "txt"];

/// Folders that matter for the bridge. Real ones come from the environment; tests pass temp folders.
#[derive(Clone)]
pub struct Env {
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub program_files: PathBuf,
    pub videos: PathBuf,
}
impl Env {
    pub fn real() -> Env {
        let home = dirs::home_dir().unwrap_or_default();
        Env {
            local: dirs::data_local_dir().unwrap_or_else(|| home.join("AppData/Local")),
            roaming: dirs::data_dir().unwrap_or_else(|| home.join("AppData/Roaming")),
            program_files: std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files")),
            videos: dirs::video_dir().unwrap_or_else(|| home.join("Videos")),
        }
    }
}

fn exe_name(id: &str) -> Option<&'static str> {
    APPS.iter().find(|a| a.0 == id).map(|a| a.2)
}

pub fn candidates(id: &str, e: &Env) -> Vec<PathBuf> {
    let lp = e.local.join("Programs");
    match id {
        "vistora" => vec![lp.join("Vistora/Vistora.exe"), e.program_files.join("Vistora/Vistora.exe"), PathBuf::from(r"C:\vistora-stable - Ready\dist\win-unpacked\Vistora.exe")],
        "vault_studio" => vec![lp.join("Vault Studio/VaultStudio.exe"), PathBuf::from(r"C:\Intel\iPHONE Auto copy\Vault Studio\publish\VaultStudio\VaultStudio.exe")],
        "clipforge" => vec![lp.join("ClipForge/ClipForge.exe"), PathBuf::from(r"C:\Intel\ClipForge-Windows\ClipForge\ClipForge.exe")],
        "assetvista" => vec![e.program_files.join("AssetVista Pro Plus/AssetVista/AssetVista.exe"), lp.join("AssetVista Pro Plus/AssetVista/AssetVista.exe"), PathBuf::from(r"C:\AssetVista-Pro\dist\AssetVista\AssetVista.exe")],
        _ => vec![],
    }
}

/// A user-picked path is accepted only if it exists and has the app's own exe name.
pub fn check_user_path(id: &str, p: &str) -> R<PathBuf> {
    let want = exe_name(id).ok_or_else(|| AppErr::from("Unknown app"))?;
    let pb = PathBuf::from(p.trim());
    let name_ok = pb.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(want));
    if !name_ok {
        return fail(format!("Pick the file named {want}."));
    }
    if !pb.is_file() {
        return fail("That file does not exist.");
    }
    Ok(pb)
}

pub fn find(core: &Core, id: &str, e: &Env) -> Option<PathBuf> {
    if let Some(p) = core.setting_str(&format!("creatorPath_{id}")) {
        if let Ok(pb) = check_user_path(id, &p) {
            return Some(pb);
        }
    }
    candidates(id, e).into_iter().find(|p| p.is_file())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub id: String,
    pub name: String,
    pub exe: String,
    pub path: Option<String>,
}
pub fn status(core: &Core, e: &Env) -> Vec<AppStatus> {
    APPS.iter().map(|(id, name, exe)| AppStatus { id: id.to_string(), name: name.to_string(), exe: exe.to_string(), path: find(core, id, e).map(|p| p.display().to_string()) }).collect()
}

/// What a launch will do, worked out before anything is touched.
#[derive(Debug, PartialEq)]
pub struct Plan {
    pub exe: PathBuf,
    pub args: Vec<String>,
    /// (source project, copy target) — only copied when the target does not exist yet.
    pub copy: Option<(PathBuf, PathBuf)>,
    /// (file, json) written so Vistora opens the project once.
    pub handoff: Option<(PathBuf, String)>,
    pub out: Option<PathBuf>,
}

fn ext_of(p: &Path) -> String {
    p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase()
}

pub fn plan(id: &str, exe: PathBuf, req: &Value, e: &Env) -> R<Plan> {
    let s = |k: &str| req.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut p = Plan { exe, args: vec![], copy: None, handoff: None, out: None };
    match id {
        "vistora" => {
            if let Some(proj) = s("project") {
                let name = proj.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                if !name.to_lowercase().ends_with(".vistora.json") || !proj.is_file() {
                    return fail("Pick a Vistora project file (.vistora.json).");
                }
                let data = e.roaming.join("Vistora");
                let target = data.join("Projects").join(&name);
                if target != proj {
                    p.copy = Some((proj, target));
                }
                p.handoff = Some((data.join("open-next.json"), json!({"project": name}).to_string()));
            }
        }
        "clipforge" => {
            if let Some(v) = s("video") {
                if !VIDEO_EXT.contains(&ext_of(&v).as_str()) || !v.is_file() {
                    return fail("Pick a video, audio or transcript file.");
                }
                p.args.push(v.display().to_string());
            }
        }
        "vault_studio" => {
            if let Some(f) = s("folder") {
                if !f.is_dir() {
                    return fail("Pick the folder with your video clips.");
                }
                let out = e.videos.join("Vault Studio");
                p.args = vec!["--make".into(), f.display().to_string(), "--out".into(), out.display().to_string()];
                p.out = Some(out);
            }
        }
        "assetvista" => {}
        _ => return fail("Unknown app"),
    }
    Ok(p)
}

/// Copies the project (never overwrites) and writes the hand-off file.
pub fn apply_files(p: &Plan) -> R<()> {
    if let Some((from, to)) = &p.copy {
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d)?;
        }
        if !to.exists() {
            std::fs::copy(from, to)?;
        }
    }
    if let Some((f, body)) = &p.handoff {
        if let Some(d) = f.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(f, body)?;
    }
    if let Some(o) = &p.out {
        std::fs::create_dir_all(o)?;
    }
    Ok(())
}

pub fn launch(core: &Core, id: &str, req: &Value) -> R<Value> {
    let e = Env::real();
    let name = APPS.iter().find(|a| a.0 == id).map(|a| a.1).ok_or_else(|| AppErr::from("Unknown app"))?;
    let Some(exe) = find(core, id, &e) else { return fail(format!("{name} was not found. Click Locate… and pick {}.", exe_name(id).unwrap_or(""))) };
    let p = plan(id, exe, req, &e)?;
    apply_files(&p)?;
    #[cfg(not(windows))]
    {
        let _ = p;
        fail("Creator apps start only on Windows.")
    }
    #[cfg(windows)]
    {
        let mut c = std::process::Command::new(&p.exe);
        c.args(&p.args);
        if let Some(d) = p.exe.parent() {
            c.current_dir(d);
        }
        c.spawn().map_err(|err| AppErr::from(format!("Could not start {name}: {err}")))?;
        Ok(json!({"app": name, "out": p.out.map(|o| o.display().to_string())}))
    }
}

/// Last line of Vault Studio's progress.txt in the output folder.
pub fn progress(out: &str) -> Option<String> {
    let t = std::fs::read_to_string(Path::new(out).join("progress.txt")).ok()?;
    t.lines().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim().chars().take(200).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn env(d: &Path) -> Env {
        Env { local: d.join("Local"), roaming: d.join("Roaming"), program_files: d.join("PF"), videos: d.join("Videos") }
    }
    fn touch(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"x").unwrap();
    }

    #[test]
    fn finds_installs_and_checks_user_paths() {
        let (c, d) = test_core();
        let e = env(d.path());
        assert!(find(&c, "clipforge", &e).is_none());
        let cf = e.local.join("Programs/ClipForge/ClipForge.exe");
        touch(&cf);
        assert_eq!(find(&c, "clipforge", &e), Some(cf));
        let other = d.path().join("tools/evil.exe");
        touch(&other);
        assert!(check_user_path("clipforge", other.to_str().unwrap()).is_err(), "only the app's own exe name");
        let mine = d.path().join("My/ClipForge.exe");
        touch(&mine);
        c.set_setting("creatorPath_clipforge", &json!(mine.to_str().unwrap())).unwrap();
        assert_eq!(find(&c, "clipforge", &e), Some(mine));
        assert_eq!(status(&c, &e).len(), 4);
    }

    #[test]
    fn vistora_handoff_never_overwrites() {
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path());
        let proj = d.path().join("trip/Prague.vistora.json");
        touch(&proj);
        let p = plan("vistora", PathBuf::from("V.exe"), &json!({"project": proj.to_str().unwrap()}), &e).unwrap();
        let target = e.roaming.join("Vistora/Projects/Prague.vistora.json");
        assert_eq!(p.copy, Some((proj.clone(), target.clone())));
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, b"keep me").unwrap();
        apply_files(&p).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"keep me");
        assert_eq!(std::fs::read_to_string(e.roaming.join("Vistora/open-next.json")).unwrap(), r#"{"project":"Prague.vistora.json"}"#);
        assert!(plan("vistora", PathBuf::from("V.exe"), &json!({"project": d.path().join("x.json").to_str().unwrap()}), &e).is_err());
    }

    #[test]
    fn clipforge_and_vault_studio_arguments() {
        let d = tempfile::tempdir().unwrap();
        let e = env(d.path());
        let v = d.path().join("talk.mp4");
        touch(&v);
        let p = plan("clipforge", PathBuf::from("C.exe"), &json!({"video": v.to_str().unwrap()}), &e).unwrap();
        assert_eq!(p.args, vec![v.display().to_string()]);
        let bad = d.path().join("run.bat");
        touch(&bad);
        assert!(plan("clipforge", PathBuf::from("C.exe"), &json!({"video": bad.to_str().unwrap()}), &e).is_err());
        let clips = d.path().join("Prague clips");
        std::fs::create_dir_all(&clips).unwrap();
        let p = plan("vault_studio", PathBuf::from("VS.exe"), &json!({"folder": clips.to_str().unwrap()}), &e).unwrap();
        assert_eq!(p.args[0], "--make");
        assert_eq!(p.args[3], e.videos.join("Vault Studio").display().to_string());
        apply_files(&p).unwrap();
        std::fs::write(e.videos.join("Vault Studio/progress.txt"), "Scanning\nCutting 3/9\n\n").unwrap();
        assert_eq!(progress(&p.args[3]).as_deref(), Some("Cutting 3/9"));
        assert!(plan("vault_studio", PathBuf::from("VS.exe"), &json!({"folder": d.path().join("nope").to_str().unwrap()}), &e).is_err());
        assert!(plan("notepad", PathBuf::from("n.exe"), &json!({}), &e).is_err());
    }
}
