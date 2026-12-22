//! Arrange the user's open windows into screen zones. Only moves/resizes windows the user picked; nothing is launched or closed.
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

#[cfg(windows)]
pub fn arrange(p: &[Placement]) -> R<usize> {
    validate(p)?;
    let mut work = ffi::RECT::default();
    unsafe {
        ffi::SystemParametersInfoW(0x30, 0, &mut work as *mut _ as *mut _, 0);
    }
    let wa = (work.left, work.top, work.right - work.left, work.bottom - work.top);
    let mut done = 0;
    for z in p {
        let h = z.hwnd as isize;
        unsafe {
            if ffi::IsWindow(h) == 0 {
                continue;
            }
            if ffi::IsIconic(h) != 0 || ffi::IsZoomed(h) != 0 {
                ffi::ShowWindow(h, 9);
            }
            // Windows 10/11 windows have invisible borders; grow the window so the visible frame fits the zone.
            let (mut r, mut e) = (ffi::RECT::default(), ffi::RECT::default());
            ffi::GetWindowRect(h, &mut r);
            let (mut dl, mut dt, mut dr, mut db) = (0, 0, 0, 0);
            if ffi::DwmGetWindowAttribute(h, 9, &mut e as *mut _ as *mut _, 16) == 0 {
                dl = e.left - r.left;
                dt = e.top - r.top;
                dr = r.right - e.right;
                db = r.bottom - e.bottom;
            }
            let (x, y, w, hh) = zone_rect(wa, z, 8);
            ffi::SetWindowPos(h, 0, x - dl, y - dt, w + dl + dr, hh + dt + db, 0x0004 | 0x0010);
            ffi::SetForegroundWindow(h);
        }
        done += 1;
    }
    if done == 0 {
        return fail("Those windows are closed. Refresh the list and pick again.");
    }
    Ok(done)
}
#[cfg(not(windows))]
pub fn arrange(p: &[Placement]) -> R<usize> {
    validate(p)?;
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
    fn rejects_bad_layouts() {
        assert!(validate(&[z(1, 0.0, 0.0, 0.5, 1.0), z(2, 0.5, 0.0, 0.5, 1.0)]).is_ok());
        assert!(validate(&[z(1, 0.0, 0.0, 0.5, 1.0), z(1, 0.5, 0.0, 0.5, 1.0)]).is_err());
        assert!(validate(&[z(1, 0.6, 0.0, 0.6, 1.0)]).is_err());
        assert!(validate(&[]).is_err());
        assert!(validate(&[z(1, f64::NAN, 0.0, 0.5, 1.0)]).is_err());
    }
}
