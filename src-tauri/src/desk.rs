//! "Use as my desktop": a borderless window filling the work area, kept behind every other app.
use crate::core::*;
use serde_json::json;
use std::sync::Arc;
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
pub async fn watch(app: AppHandle, c: Arc<Core>) {
    let (mut raised, mut n) = (false, 0u32);
    loop {
        tokio::time::sleep(Duration::from_millis(250)).await;
        n = n.wrapping_add(1);
        if !is_on(&c) {
            raised = false;
            continue;
        }
        let Some(w) = app.get_webview_window("main") else { continue };
        if n % 8 == 0 {
            let _ = fill(&w);
        }
        let want = shell_state(&w, raised);
        if want != raised && is_on(&c) {
            raised = want;
            if raised {
                let _ = w.set_always_on_bottom(false);
                let _ = w.set_always_on_top(true);
            } else {
                let _ = w.set_always_on_top(false);
                let _ = w.set_always_on_bottom(true);
            }
        }
    }
}
#[cfg(windows)]
fn shell_state(w: &WebviewWindow, raised: bool) -> bool {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
    let Ok(h) = w.hwnd() else { return raised };
    let me = HWND(h.0 as _);
    let class = |h: HWND| {
        let mut b = [0u16; 64];
        let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
        String::from_utf16_lossy(&b[..n])
    };
    let desk = |s: &str| s == "WorkerW" || s == "Progman";
    unsafe {
        if !IsWindowVisible(me).as_bool() {
            return false;
        }
        if IsIconic(me).as_bool() {
            let _ = ShowWindow(me, SW_SHOWNOACTIVATE);
        }
        let fg = GetForegroundWindow();
        let fc = class(fg);
        let calm = fg.is_invalid() || fg == me || desk(&fc) || fc == "Shell_TrayWnd";
        if raised || !calm {
            return raised && calm;
        }
        let mut p = GetWindow(me, GW_HWNDPREV);
        while let Ok(h) = p {
            if h.is_invalid() {
                break;
            }
            if IsWindowVisible(h).as_bool() && desk(&class(h)) {
                return true;
            }
            p = GetWindow(h, GW_HWNDPREV);
        }
        false
    }
}
#[cfg(not(windows))]
fn shell_state(_w: &WebviewWindow, raised: bool) -> bool {
    raised
}
