# Progress
- Done: phases 1-5 (desktop app, Google, optional cloud sync + phone web app, wallpapers, extras), website in `site/`.
- 1.1: "Use as my desktop" (`src-tauri/src/desk.rs`): work-area window behind other apps, survives Win+D; checked in CI by `.github/desktop-mode-test.ps1`.
- 1.2: every box has an X (leaves wallpaper visible, "N closed" brings it back), "Show wallpaper" button; quick notes turn pasted lists into tickable items with headings (`src/lib/lines.ts`).
- Differs from PLAN: one `items` table, email+password cloud login, keys typed in the app (none in GitHub). See `docs/CONTRACT.md`.
- Release: raise the version in package.json and tauri.conf.json, push to main.
- Not yet tested with live Google or Supabase accounts; installer is unsigned.
- Owner, once: repo Settings > Pages > Source = GitHub Actions.
