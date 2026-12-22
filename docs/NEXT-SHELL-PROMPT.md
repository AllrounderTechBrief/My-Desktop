# Next build: "Hub Shell" mode (paste into a new chat)

Repo AllrounderTechBrief/My-Desktop. Read CLAUDE.md, PROGRESS.md, src-tauri/src/winlayout.rs, src/pages/Layouts.tsx only.
Zero regression: do not change existing features. Win32 via hand-written FFI (no windows crate), like winlayout.rs.

Goal: the Hub feels like an Android-style skin over Windows, without replacing Explorer.

1. Shell mode toggle (Settings + top bar), off by default, restored on exit/crash:
   - Hub window fills the full monitor (covers taskbar area), not topmost.
   - Taskbar set to auto-hide via SHAppBarMessage(ABM_SETSTATE, ABS_AUTOHIDE); remember the old state and put it back on
     toggle-off, app exit, and at next start if the app crashed (flag in settings).
   - Hub's own Windows button (bottom-left, same 4-square logo) sends the Win key (existing win_shell "start").
2. App area inside the Hub ("PiP/skin"): no SetParent reparenting (breaks Chrome/UWP/elevated apps).
   Instead the Hub reserves a content rect and keeps chosen app windows positioned over it:
   - New command hub_dock(hwnd, zone) uses existing arrange() with the Hub's content rect as the work area.
   - Hub re-places docked windows when the Hub moves/resizes or the layout changes; WinEvent hook
     (SetWinEventHook EVENT_SYSTEM_MINIMIZEEND/LOCATIONCHANGE) re-snaps them; Undo restores.
   - Hub left nav + top bar stay visible; docked apps sit in the middle like Android split-screen.
3. Adaptive layouts: grey out 3-column when work width < 1920 logical px (tooltip: "Chrome needs ~500 px").
4. Elevated windows: if SetWindowPos fails, toast "Run as admin apps can't be moved".
5. Tests: unit tests for rect math only; `npm run build` + `cargo test` pass; update PROGRESS.md; push to main.
