//! Arrange windows into screen zones. Moves/resizes only windows the user picked; starts an app only when the user picked an installed app.
use crate::core::{fail, R};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Clone)]
pub struct OpenWindow {
    pub hwnd: i64,
    pub title: String,
    pub exe: String,
}
#[derive(Deserialize, Clone, Copy)]
pub struct Placement {
    pub hwnd: i64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub fn validate(p: &[Placement]) -> R<()> {
    if p.is_empty() || p.len() > 4 {
        return fail("Pick between 1 and 4 windows.");
    }
    for (i, z) in p.iter().enumerate() {
        let ok = [z.x, z.y, z.w, z.h].iter().all(|v| v.is_finite()) && z.x >= 0.0 && z.y >= 0.0 && z.w >= 0.1 && z.h >= 0.1 && z.x + z.w <= 1.001 && z.y + z.h <= 1.001;
        if !ok {
            return fail("That layout does not fit on the screen.");
        }
        if p[..i].iter().any(|o| o.hwnd == z.hwnd) {
            return fail("The same window is picked twice. Choose a different one for each area.");
        }
    }
    Ok(())
}

/// True when an open window belongs to the installed app `name` (by exe name first, then title), so a running app is reused, not started again.
pub fn matches_app(name: &str, w: &OpenWindow) -> bool {
    let key = name.to_lowercase();
    let stem: String = key.chars().filter(|c| c.is_alphanumeric()).collect();
    let first = key.split_whitespace().next().unwrap_or(&key);
    let exe = w.exe.to_lowercase();
    let exe = exe.rsplit(['\\', '/']).next().unwrap_or(&exe).trim_end_matches(".exe").to_string();
    let title = w.title.to_lowercase();
    !exe.is_empty() && (exe == stem || (first.len() >= 3 && exe.starts_with(first)))
        || title.contains(&key)
        || (first.len() >= 3 && title.starts_with(first))
}

/// Pixel rectangle for a zone inside the work area (left, top, width, height), with a gap between zones.
pub fn zone_rect(work: (i32, i32, i32, i32), z: &Placement, gap: i32) -> (i32, i32, i32, i32) {
    let (l, t, w, h) = (work.0 as f64, work.1 as f64, work.2 as f64, work.3 as f64);
    let x0 = (l + z.x * w).round() as i32;
    let y0 = (t + z.y * h).round() as i32;
    let x1 = (l + (z.x + z.w) * w).round() as i32;
    let y1 = (t + (z.y + z.h) * h).round() as i32;
    let hg = gap / 2;
    let lx = if z.x <= 0.0 { x0 } else { x0 + hg };
    let ty = if z.y <= 0.0 { y0 } else { y0 + hg };
    let rx = if z.x + z.w >= 0.999 { x1 } else { x1 - hg };
    let by = if z.y + z.h >= 0.999 { y1 } else { y1 - hg };
    (lx, ty, (rx - lx).max(200), (by - ty).max(150))
}

#[cfg(windows)]
mod ffi {
    pub type HWND = isize;
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct RECT {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        pub fn EnumWindows(cb: unsafe extern "system" fn(HWND, isize) -> i32, l: isize) -> i32;
        pub fn IsWindowVisible(h: HWND) -> i32;
        pub fn IsWindow(h: HWND) -> i32;
        pub fn IsIconic(h: HWND) -> i32;
        pub fn IsZoomed(h: HWND) -> i32;
        pub fn GetWindowTextW(h: HWND, s: *mut u16, n: i32) -> i32;
        pub fn GetWindowLongPtrW(h: HWND, i: i32) -> isize;
        pub fn GetWindow(h: HWND, cmd: u32) -> HWND;
        pub fn GetWindowThreadProcessId(h: HWND, pid: *mut u32) -> u32;
        pub fn ShowWindow(h: HWND, cmd: i32) -> i32;
        pub fn SetWindowPos(h: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, f: u32) -> i32;
        pub fn GetWindowRect(h: HWND, r: *mut RECT) -> i32;
        pub fn SystemParametersInfoW(a: u32, b: u32, p: *mut core::ffi::c_void, f: u32) -> i32;
        pub fn SetForegroundWindow(h: HWND) -> i32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmGetWindowAttribute(h: HWND, a: u32, p: *mut core::ffi::c_void, n: u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn OpenProcess(acc: u32, inh: i32, pid: u32) -> isize;
        pub fn QueryFullProcessImageNameW(h: isize, f: u32, s: *mut u16, n: *mut u32) -> i32;
        pub fn CloseHandle(h: isize) -> i32;
    }
}

#[cfg(windows)]
fn exe_of(h: isize) -> String {
    unsafe {
        let mut pid = 0u32;
        ffi::GetWindowThreadProcessId(h, &mut pid);
        let p = ffi::OpenProcess(0x1000, 0, pid);
        if p == 0 {
            return String::new();
        }
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = ffi::QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut n);
        ffi::CloseHandle(p);
        if ok == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..n as usize]);
        full.rsplit('\\').next().unwrap_or("").to_string()
    }
}

#[cfg(windows)]
pub fn list() -> Vec<OpenWindow> {
    unsafe extern "system" fn cb(h: isize, l: isize) -> i32 {
        let out = &mut *(l as *mut Vec<OpenWindow>);
        if ffi::IsWindowVisible(h) == 0 || ffi::GetWindow(h, 4) != 0 || ffi::GetWindowLongPtrW(h, -20) & 0x80 != 0 {
            return 1;
        }
        let mut cloaked = 0u32;
        ffi::DwmGetWindowAttribute(h, 14, &mut cloaked as *mut u32 as *mut _, 4);
        if cloaked != 0 {
            return 1;
        }
        let mut buf = [0u16; 256];
        let n = ffi::GetWindowTextW(h, buf.as_mut_ptr(), 256);
        if n <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&buf[..n as usize]);
        if title == "Program Manager" {
            return 1;
        }
        out.push(OpenWindow { hwnd: h as i64, title, exe: exe_of(h) });
        1
    }
    let mut v: Vec<OpenWindow> = Vec::new();
    unsafe {
        ffi::EnumWindows(cb, &mut v as *mut _ as isize);
    }
    v
}
#[cfg(not(windows))]
pub fn list() -> Vec<OpenWindow> {
    vec![]
}

pub type Rc = (i32, i32, i32, i32);
#[derive(Serialize)]
pub struct ArrangeOut {
    pub done: usize,
    pub too_big: Vec<String>,
}
fn overlaps(a: Rc, b: Rc) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}
/// Some apps (Chrome ~500px) refuse to shrink. Keep the stubborn window at its real size inside its zone
/// and trim the neighbours it would cover, so nothing is hidden behind another window.
pub fn refit(work: Rc, t: &[Rc], act: &[Rc], gap: i32) -> Vec<Rc> {
    let mut out = t.to_vec();
    for i in 0..t.len() {
        let (z, a) = (t[i], act[i]);
        if a.2 <= z.2 + 4 && a.3 <= z.3 + 4 {
            continue;
        }
        let w = a.2.max(z.2).min(work.2);
        let h = a.3.max(z.3).min(work.3);
        let x = if z.0 + z.2 >= work.0 + work.2 - 2 { work.0 + work.2 - w } else { z.0 }.max(work.0);
        let y = if z.1 + z.3 >= work.1 + work.3 - 2 { work.1 + work.3 - h } else { z.1 }.max(work.1);
        let f = (x, y, w, h);
        out[i] = f;
        for j in 0..t.len() {
            if j == i || !overlaps(out[j], f) {
                continue;
            }
            let o = out[j];
            out[j] = if t[j].0 >= z.0 + z.2 - 1 {
                let l = f.0 + f.2 + gap;
                (l, o.1, o.0 + o.2 - l, o.3)
            } else if t[j].0 + t[j].2 <= z.0 + 1 {
                (o.0, o.1, f.0 - gap - o.0, o.3)
            } else if t[j].1 >= z.1 + z.3 - 1 {
                let tp = f.1 + f.3 + gap;
                (o.0, tp, o.2, o.1 + o.3 - tp)
            } else {
                (o.0, o.1, o.2, f.1 - gap - o.1)
            };
        }
    }
    out
}

#[cfg(windows)]
static SNAP: std::sync::Mutex<Vec<(isize, ffi::RECT, bool)>> = std::sync::Mutex::new(Vec::new());

#[cfg(windows)]
unsafe fn frame(h: isize) -> (Rc, (i32, i32, i32, i32)) {
    let (mut r, mut e) = (ffi::RECT::default(), ffi::RECT::default());
    ffi::GetWindowRect(h, &mut r);
    if ffi::DwmGetWindowAttribute(h, 9, &mut e as *mut _ as *mut _, 16) != 0 {
        e = r;
    }
    ((e.left, e.top, e.right - e.left, e.bottom - e.top), (e.left - r.left, e.top - r.top, r.right - e.right, r.bottom - e.bottom))
}
#[cfg(windows)]
unsafe fn place(h: isize, v: Rc) -> Rc {
    let (_, d) = frame(h);
    ffi::SetWindowPos(h, 0, v.0 - d.0, v.1 - d.1, v.2 + d.0 + d.2, v.3 + d.1 + d.3, 0x0004 | 0x0010);
    frame(h).0
}

#[cfg(windows)]
pub fn arrange(p: &[Placement]) -> R<ArrangeOut> {
    validate(p)?;
    let mut work = ffi::RECT::default();
    unsafe {
        ffi::SystemParametersInfoW(0x30, 0, &mut work as *mut _ as *mut _, 0);
    }
    let wa = (work.left, work.top, work.right - work.left, work.bottom - work.top);
    let live: Vec<&Placement> = p.iter().filter(|z| unsafe { ffi::IsWindow(z.hwnd as isize) } != 0).collect();
    if live.is_empty() {
        return fail("Those windows are closed. Refresh the list and pick again.");
    }
    let (mut t, mut act) = (vec![], vec![]);
    let mut snap = vec![];
    unsafe {
        for z in &live {
            let h = z.hwnd as isize;
            let mut r = ffi::RECT::default();
            ffi::GetWindowRect(h, &mut r);
            snap.push((h, r, ffi::IsZoomed(h) != 0));
            if ffi::IsIconic(h) != 0 || ffi::IsZoomed(h) != 0 {
                ffi::ShowWindow(h, 9);
            }
            let tz = zone_rect(wa, z, 8);
            t.push(tz);
            act.push(place(h, tz));
        }
        *SNAP.lock().unwrap() = snap;
        let fit = refit(wa, &t, &act, 8);
        let mut too_big = vec![];
        for (i, z) in live.iter().enumerate() {
            let h = z.hwnd as isize;
            if fit[i] != act[i] {
                let got = place(h, fit[i]);
                if got.2 > fit[i].2 + 4 || got.3 > fit[i].3 + 4 {
                    let mut b = [0u16; 256];
                    let n = ffi::GetWindowTextW(h, b.as_mut_ptr(), 256).max(0) as usize;
                    too_big.push(String::from_utf16_lossy(&b[..n]));
                }
            }
        }
        for z in &live {
            ffi::SetForegroundWindow(z.hwnd as isize);
        }
        Ok(ArrangeOut { done: live.len(), too_big })
    }
}
#[cfg(windows)]
pub fn undo() -> R<usize> {
    let snap = std::mem::take(&mut *SNAP.lock().unwrap());
    if snap.is_empty() {
        return fail("Nothing to undo yet.");
    }
    let mut n = 0;
    unsafe {
        for (h, r, max) in snap {
            if ffi::IsWindow(h) == 0 {
                continue;
            }
            ffi::ShowWindow(h, 9);
            ffi::SetWindowPos(h, 0, r.left, r.top, r.right - r.left, r.bottom - r.top, 0x0004 | 0x0010);
            if max {
                ffi::ShowWindow(h, 3);
            }
            n += 1;
        }
    }
    Ok(n)
}
/// Use an open window of an installed app, or start it and wait for its new window.
#[cfg(windows)]
pub fn launch_and_wait(id: &str, name: &str, launch: bool) -> R<OpenWindow> {
    let before = list();
    if let Some(w) = before.iter().find(|w| matches_app(name, w)) {
        return Ok(w.clone());
    }
    if !launch {
        return fail(&format!("{name} is not open (Launch missing apps is off)."));
    }
    let hit = |w: &OpenWindow| matches_app(name, w);
    crate::desktop::open_target(&format!("startapp:{id}"))?;
    let old: std::collections::HashSet<i64> = before.iter().map(|w| w.hwnd).collect();
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let now = list();
        if let Some(w) = now.iter().find(|w| hit(w)).or_else(|| now.iter().find(|w| !old.contains(&w.hwnd) && !before.iter().any(|b| b.exe.eq_ignore_ascii_case(&w.exe)))) {
            std::thread::sleep(std::time::Duration::from_millis(400));
            return Ok(w.clone());
        }
    }
    fail(&format!("{name} started but no window appeared yet. Press Apply again in a moment."))
}
#[cfg(not(windows))]
pub fn arrange(p: &[Placement]) -> R<ArrangeOut> {
    validate(p)?;
    fail("Window layouts are only available on Windows.")
}
#[cfg(not(windows))]
pub fn undo() -> R<usize> {
    fail("Window layouts are only available on Windows.")
}
#[cfg(not(windows))]
pub fn launch_and_wait(_id: &str, _name: &str, _launch: bool) -> R<OpenWindow> {
    fail("Window layouts are only available on Windows.")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn z(hwnd: i64, x: f64, y: f64, w: f64, h: f64) -> Placement {
        Placement { hwnd, x, y, w, h }
    }
    #[test]
    fn zones_fill_work_area_with_gap() {
        let wa = (0, 0, 1920, 1040);
        assert_eq!(zone_rect(wa, &z(1, 0.0, 0.0, 0.5, 0.6), 8), (0, 0, 956, 620));
        assert_eq!(zone_rect(wa, &z(2, 0.5, 0.0, 0.5, 0.6), 8), (964, 0, 956, 620));
        assert_eq!(zone_rect(wa, &z(3, 0.0, 0.6, 1.0, 0.4), 8), (0, 628, 1920, 412));
    }
    #[test]
    fn stubborn_window_trims_neighbour() {
        let work = (0, 0, 1000, 800);
        let t = [(0, 0, 300, 800), (308, 0, 692, 800)];
        let act = [(0, 0, 500, 800), (308, 0, 692, 800)];
        let f = refit(work, &t, &act, 8);
        assert_eq!(f[0], (0, 0, 500, 800));
        assert_eq!(f[1], (508, 0, 492, 800));
        // stubborn window in the right zone keeps the right edge
        let t2 = [(0, 0, 692, 800), (700, 0, 300, 800)];
        let a2 = [(0, 0, 692, 800), (700, 0, 500, 800)];
        let f2 = refit(work, &t2, &a2, 8);
        assert_eq!(f2[1], (500, 0, 500, 800));
        assert_eq!(f2[0], (0, 0, 492, 800));
    }
    #[test]
    fn rejects_bad_layouts() {
        assert!(validate(&[z(1, 0.0, 0.0, 0.5, 1.0), z(2, 0.5, 0.0, 0.5, 1.0)]).is_ok());
        assert!(validate(&[z(1, 0.0, 0.0, 0.5, 1.0), z(1, 0.5, 0.0, 0.5, 1.0)]).is_err());
        assert!(validate(&[z(1, 0.6, 0.0, 0.6, 1.0)]).is_err());
        assert!(validate(&[]).is_err());
        assert!(validate(&[z(1, f64::NAN, 0.0, 0.5, 1.0)]).is_err());
    }
}

#[cfg(test)]
mod match_tests {
    use super::*;
    fn w(t: &str, e: &str) -> OpenWindow { OpenWindow { hwnd: 1, title: t.into(), exe: e.into() } }
    #[test]
    fn reuses_running_apps() {
        assert!(matches_app("OBS Studio", &w("OBS 33.0.3 - Profile: Untitled", "obs64.exe")));
        assert!(matches_app("CapCut", &w("CapCut", r"C:\x\CapCut.exe")));
        assert!(matches_app("LazyReader", &w("Doc", "LazyReader.exe")));
        assert!(!matches_app("CapCut", &w("OBS 33", "obs64.exe")));
    }
}
