//! Ultra "Look at my screen": one picture of the window in front, read on this PC.
//! Only the text the user sees (and may edit) is sent to AI. The picture is never saved or sent.
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Capture {
    pub title: String,
    pub app: String,
    /// PNG as base64, for the preview only. Empty when blocked.
    pub png: String,
    pub text: String,
    pub blocked: bool,
    /// Buttons, menus, tabs and fields Windows reports for that window (Phase 2).
    pub controls: Vec<Control>,
}

#[derive(Serialize, serde::Deserialize, Clone, Debug)]
pub struct Control {
    pub name: String,
    pub kind: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn pick_prompt(controls: &[Control], app: &str, title: &str, question: &str) -> (String, String) {
    let sys = "You point a Windows user at the ONE control they should click next. Reply only JSON: {\"index\": <number from the list or -1>, \"say\": \"<short instruction, max 12 words>\"}. \
Use -1 if no listed control fits; then say what they should do instead.";
    let list: String = controls.iter().enumerate().map(|(i, c)| format!("{i}. [{}] {}\n", c.kind, c.name)).collect();
    (sys.into(), format!("App: {app}\nWindow: {title}\nControls:\n{list}\nUser wants: {}", question.trim()))
}

/// Accepts only an index that exists in the list; anything else is "not found".
pub fn parse_pick(reply: &str, n: usize) -> (Option<usize>, String) {
    let j = reply.find('{').and_then(|a| reply.rfind('}').map(|b| &reply[a..=b])).unwrap_or("");
    let v: serde_json::Value = serde_json::from_str(j).unwrap_or_default();
    let say: String = v["say"].as_str().unwrap_or("").chars().take(120).collect();
    let idx = v["index"].as_i64().filter(|i| *i >= 0 && (*i as usize) < n).map(|i| i as usize);
    (idx, say)
}

const BLOCK_APPS: &[&str] = &["keepass", "1password", "bitwarden", "lastpass", "dashlane", "keeper", "enpass", "nordpass", "roboform", "protonpass"];
const BLOCK_TITLE: &[&str] = &["password", "bank", "paypal", "revolut", "credit card", "sign in", "log in", "login", "2fa", "verification code"];

/// Password managers, banking and sign-in windows are never captured. `extra` is the user's own list.
pub fn is_blocked(app: &str, title: &str, extra: &[String]) -> bool {
    let a = app.to_lowercase().replace([' ', '-'], "");
    let t = title.to_lowercase();
    BLOCK_APPS.iter().any(|b| a.contains(b))
        || BLOCK_TITLE.iter().any(|b| t.contains(b))
        || extra.iter().map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty()).any(|e| a.contains(&e.replace([' ', '-'], "")) || t.contains(&e))
}

pub fn prompt(app: &str, title: &str, text: &str, question: &str) -> (String, String) {
    let sys = "You help a Windows user with what is on their screen. You get the app name, window title and the text read from the window. \
Answer briefly in plain words with numbered steps when useful. If the text is not enough, say what you need. Never ask for passwords.";
    let text: String = text.chars().take(6000).collect();
    let q = if question.trim().is_empty() { "What is this, and what should I do?" } else { question.trim() };
    (sys.into(), format!("App: {app}\nWindow: {title}\nText on screen:\n{text}\n\nQuestion: {q}"))
}

fn encode_png(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().map_err(|e| e.to_string())?;
        wr.write_image_data(rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Captures the window in front (never this app's own window).
pub fn capture(extra: &[String]) -> Result<Capture, String> {
    let (title, app, pid) = front()?;
    if pid == std::process::id() {
        return Err("Click the window you want me to look at, then press Ctrl+Alt+L.".into());
    }
    if is_blocked(&app, &title, extra) {
        return Ok(Capture { title: "Private window".into(), app, png: String::new(), text: String::new(), blocked: true, controls: vec![] });
    }
    let controls = controls().unwrap_or_default();
    let (rgba, w, h) = grab()?;
    let png = encode_png(&rgba, w, h)?;
    let tmp = std::env::temp_dir().join(format!("ultra-look-{}.png", uuid::Uuid::new_v4()));
    std::fs::write(&tmp, &png).map_err(|e| e.to_string())?;
    let text = crate::attach::ocr_path(&tmp.to_string_lossy()).unwrap_or_default();
    let _ = std::fs::remove_file(&tmp);
    use base64::Engine;
    Ok(Capture { title, app, png: base64::engine::general_purpose::STANDARD.encode(&png), text, blocked: false, controls })
}

#[cfg(windows)]
fn front() -> Result<(String, String, u32), String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, BOOL};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId};
    unsafe {
        let h = GetForegroundWindow();
        if h.0.is_null() {
            return Err("No window is in front.".into());
        }
        let mut b = [0u16; 512];
        let n = GetWindowTextW(h, &mut b).max(0) as usize;
        let title = String::from_utf16_lossy(&b[..n]);
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut app = String::new();
        if let Ok(ph) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, BOOL(0), pid) {
            let mut p = [0u16; 520];
            let mut len = p.len() as u32;
            if QueryFullProcessImageNameW(ph, PROCESS_NAME_WIN32, PWSTR(p.as_mut_ptr()), &mut len).is_ok() {
                let full = String::from_utf16_lossy(&p[..len as usize]);
                app = full.rsplit('\\').next().unwrap_or("").to_string();
            }
            let _ = CloseHandle(ph);
        }
        Ok((title, app, pid))
    }
}

#[cfg(windows)]
fn grab() -> Result<(Vec<u8>, u32, u32), String> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect};
    unsafe {
        let hw = GetForegroundWindow();
        let mut r = RECT::default();
        GetWindowRect(hw, &mut r).map_err(|e| e.message().to_string())?;
        let (w, h) = ((r.right - r.left).clamp(1, 7680), (r.bottom - r.top).clamp(1, 4320));
        let sdc = GetDC(HWND::default());
        let mdc = CreateCompatibleDC(sdc);
        let bmp = CreateCompatibleBitmap(sdc, w, h);
        let old = SelectObject(mdc, bmp);
        // Ask the window to draw itself, so other windows lying on top are not captured. Screen copy only if it cannot.
        let mut ok = if windows::Win32::Storage::Xps::PrintWindow(hw, mdc, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2)).as_bool() { Ok(()) } else { BitBlt(mdc, 0, 0, w, h, sdc, r.left, r.top, SRCCOPY) };
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB.0;
        let mut px = vec![0u8; (w * h * 4) as usize];
        let mut lines = GetDIBits(mdc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        if px.chunks_exact(4).all(|c| c[..3] == px[..3]) {
            ok = BitBlt(mdc, 0, 0, w, h, sdc, r.left, r.top, SRCCOPY);
            lines = GetDIBits(mdc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        }
        SelectObject(mdc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mdc);
        ReleaseDC(HWND::default(), sdc);
        ok.map_err(|e| e.message().to_string())?;
        if lines == 0 {
            return Err("Could not read the screen.".into());
        }
        for c in px.chunks_exact_mut(4) {
            c.swap(0, 2);
            c[3] = 255;
        }
        Ok((px, w as u32, h as u32))
    }
}

#[cfg(windows)]
fn controls() -> Result<Vec<Control>, String> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None::<&windows::core::IUnknown>, CLSCTX_INPROC_SERVER).map_err(|e| e.message().to_string())?;
        let root = ua.ElementFromHandle(GetForegroundWindow()).map_err(|e| e.message().to_string())?;
        let all = root.FindAll(TreeScope_Descendants, &ua.CreateTrueCondition().map_err(|e| e.message().to_string())?).map_err(|e| e.message().to_string())?;
        let mut out = Vec::new();
        for i in 0..all.Length().unwrap_or(0).min(3000) {
            let Ok(el) = all.GetElement(i) else { continue };
            let kind = match el.CurrentControlType().map(|t| t.0).unwrap_or(0) {
                50000 => "button", 50002 => "checkbox", 50003 => "dropdown", 50004 => "text box", 50005 => "link",
                50007 => "list item", 50011 => "menu item", 50013 => "option", 50019 => "tab", 50024 => "tree item", 50031 => "split button",
                _ => continue,
            };
            if el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) {
                continue;
            }
            let name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default().trim().chars().take(60).collect::<String>();
            let Ok(r) = el.CurrentBoundingRectangle() else { continue };
            if name.is_empty() || r.right - r.left < 4 || r.bottom - r.top < 4 {
                continue;
            }
            out.push(Control { name, kind: kind.into(), x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top });
            if out.len() >= 250 {
                break;
            }
        }
        Ok(out)
    }
}
#[cfg(not(windows))]
fn controls() -> Result<Vec<Control>, String> {
    Ok(vec![])
}

#[cfg(not(windows))]
fn front() -> Result<(String, String, u32), String> {
    Err("Screen look needs Windows".into())
}
#[cfg(not(windows))]
fn grab() -> Result<(Vec<u8>, u32, u32), String> {
    Err("Screen look needs Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_private_windows() {
        assert!(is_blocked("KeePassXC.exe", "Vault", &[]));
        assert!(is_blocked("1Password.exe", "x", &[]));
        assert!(is_blocked("chrome.exe", "AIB Online Banking - Chrome", &[]));
        assert!(is_blocked("msedge.exe", "Sign in to your account", &[]));
        assert!(is_blocked("WhatsApp.exe", "Chats", &["whatsapp".into()]));
        assert!(!is_blocked("notepad.exe", "notes.txt - Notepad", &[]));
        assert!(!is_blocked("notepad.exe", "x", &["  ".into()]));
    }
    #[test]
    fn prompt_caps_text_and_defaults_question() {
        let (_, u) = prompt("a.exe", "t", &"x".repeat(9000), " ");
        assert!(u.contains("What is this"));
        assert!(u.len() < 6200);
    }
    #[test]
    fn pick_only_accepts_listed_index() {
        assert_eq!(parse_pick(r#"ok {"index": 2, "say": "Click File"}"#, 3), (Some(2), "Click File".into()));
        assert_eq!(parse_pick(r#"{"index": 7, "say": "x"}"#, 3).0, None);
        assert_eq!(parse_pick(r#"{"index": -1, "say": "Not here"}"#, 3), (None, "Not here".into()));
        assert_eq!(parse_pick("rm -rf /", 3).0, None);
    }
    #[test]
    fn png_roundtrip_size() {
        let p = encode_png(&[0u8; 16], 2, 2).unwrap();
        assert_eq!(&p[1..4], b"PNG");
    }
}
