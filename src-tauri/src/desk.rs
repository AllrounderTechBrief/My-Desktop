//! "Use as my desktop": a borderless window filling the work area, kept behind every other app.
use crate::core::*;
use serde_json::json;
use std::sync::Arc;
#[cfg(windows)]
use std::time::Duration;
use tauri::{AppHandle, LogicalSize, Manager, WebviewWindow};

pub fn is_on(c: &Core) -> bool {
    c.setting("desktopMode").and_then(|v| v.as_bool()).unwrap_or(false)
}
fn fill(w: &WebviewWindow) -> R<()> {
    let Some(m) = w.primary_monitor()? else { return Ok(()) };
    let a = m.work_area();
    if w.outer_position()? != a.position || w.outer_size()? != a.size {
        w.set_size(a.size)?;
        w.set_position(a.position)?;
    }
    Ok(())
}
pub fn apply(app: &AppHandle, on: bool) -> R<()> {
    let Some(w) = app.get_webview_window("main") else { return Ok(()) };
    if on {
        w.unmaximize()?;
        w.set_min_size(None::<LogicalSize<f64>>)?;
        w.set_shadow(false)?;
        w.set_resizable(false)?;
        w.set_skip_taskbar(true)?;
        fill(&w)?;
        w.show()?;
        w.set_always_on_bottom(true)?;
    } else {
        w.set_always_on_top(false)?;
        w.set_always_on_bottom(false)?;
        w.set_skip_taskbar(false)?;
        w.set_resizable(true)?;
        w.set_shadow(true)?;
        w.set_size(LogicalSize::new(1440.0, 900.0))?;
        w.set_min_size(Some(LogicalSize::new(1024.0, 680.0)))?;
        w.center()?;
        w.set_focus()?;
    }
    Ok(())
}
/// Saves the choice, applies it, and makes the app start with Windows while the mode is on.
pub fn set(app: &AppHandle, c: &Arc<Core>, on: bool) -> R<()> {
    use tauri_plugin_autostart::ManagerExt;
    apply(app, on)?;
    c.set_setting("desktopMode", &json!(on))?;
    let a = app.autolaunch();
    if on && !a.is_enabled().unwrap_or(false) {
        a.enable()?;
        c.set_setting("desktopAuto", &json!(true))?;
    } else if !on && c.setting("desktopAuto") == Some(json!(true)) {
        let _ = a.disable();
        c.set_setting("desktopAuto", &json!(false))?;
    }
    Ok(())
}

/// Win+D minimises windows or lifts the empty Windows desktop over them. While that lasts we sit on top of it,
/// and drop back behind as soon as another app is used.
#[cfg(windows)]
pub async fn watch(app: AppHandle, c: Arc<Core>) {
    let log = std::env::var("WORKDESK_DESK_LOG").ok();
    let (mut raised, mut n) = (0u32, 0u32);
    loop {
        tokio::time::sleep(Duration::from_millis(200)).await;
        n = n.wrapping_add(1);
        let Some(w) = app.get_webview_window("main") else { continue };
        let Ok(h) = w.hwnd().map(|h| h.0 as isize) else { continue };
        if !is_on(&c) {
            if raised > 0 {
                win::lower(h);
                raised = 0;
            }
            continue;
        }
        if n % 10 == 0 {
            let _ = fill(&w);
        }
        let (calm, over) = win::look(h);
        let mut note = String::new();
        if calm && over {
            if raised == 0 {
                let _ = w.set_always_on_bottom(false);
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
            raised += 1;
            note = win::raise(h, raised);
        } else if !calm && raised > 0 {
            win::lower(h);
            let _ = w.set_always_on_bottom(true);
            raised = 0;
            note = "lowered".into();
        }
        if let (Some(f), false) = (&log, note.is_empty()) {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(f) {
                let _ = writeln!(f, "tick={n} raised={raised} {note}");
            }
        }
    }
}
#[cfg(not(windows))]
pub async fn watch(_app: AppHandle, _c: Arc<Core>) {}

#[cfg(windows)]
mod win {
    use windows::core::w;
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

    fn class(h: HWND) -> String {
        let mut b = [0u16; 64];
        let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
        String::from_utf16_lossy(&b[..n])
    }
    fn desk(s: &str) -> bool {
        s == "WorkerW" || s == "Progman"
    }
    fn hw(h: isize) -> HWND {
        HWND(h as *mut _)
    }
    /// (no other app is in use, the Windows desktop covers us)
    pub fn look(me: isize) -> (bool, bool) {
        let me = hw(me);
        unsafe {
            if !IsWindowVisible(me).as_bool() {
                return (false, false);
            }
            if IsIconic(me).as_bool() {
                let _ = ShowWindow(me, SW_SHOWNOACTIVATE);
            }
            let fg = GetForegroundWindow();
            let fc = class(fg);
            let calm = fg.is_invalid() || fg == me || desk(&fc) || fc == "Shell_TrayWnd";
            let mut p = GetWindow(me, GW_HWNDPREV);
            while let Ok(h) = p {
                if h.is_invalid() {
                    break;
                }
                if IsWindowVisible(h).as_bool() && desk(&class(h)) {
                    return (calm, true);
                }
                p = GetWindow(h, GW_HWNDPREV);
            }
            (calm, false)
        }
    }
    /// Topmost first; if Windows refuses, borrow the desktop window as owner, since owned windows stay above their owner.
    pub fn raise(me: isize, attempt: u32) -> String {
        let f = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe {
            let mut own = 0;
            if attempt > 3 {
                if let Ok(d) = FindWindowW(w!("Progman"), None) {
                    own = SetWindowLongPtrW(hw(me), GWLP_HWNDPARENT, d.0 as isize);
                }
            }
            let r = SetWindowPos(hw(me), HWND_TOPMOST, 0, 0, 0, 0, f);
            let ex = GetWindowLongPtrW(hw(me), GWL_EXSTYLE);
            format!("raise {attempt} own={own} {r:?} topmost={} covered={}", ex & 8 != 0, look(me).1)
        }
    }
    pub fn lower(me: isize) {
        unsafe {
            SetWindowLongPtrW(hw(me), GWLP_HWNDPARENT, 0);
            let _ = SetWindowPos(hw(me), HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}
