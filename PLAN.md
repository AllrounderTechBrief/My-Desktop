# My Desktop Hub — Build Plan (for Sonnet)

Source of truth. Work ONE phase per session. Each phase must leave a working, installable app.

## 0. Decisions already made (do not re-debate)

| Topic | Decision |
|---|---|
| Desktop | Tauri 2 + React + TypeScript + Vite. Rust backend. Windows 10/11. |
| UI | Tailwind CSS. Dark glass panels, rounded cards, left sidebar, bottom dock, light/dark. No component library beyond `lucide-react` icons. |
| Local DB | SQLite via `rusqlite` (bundled) in Rust, numbered SQL migrations in `src-tauri/migrations/`. Frontend never touches SQL directly; it calls Tauri commands. |
| Secrets | OAuth refresh tokens in Windows Credential Manager via Rust `keyring` crate, one entry per Google account. Never in SQLite, files, logs or cloud. |
| Google auth | OAuth 2.0 desktop flow: system browser + loopback redirect (`127.0.0.1:<random port>`) + PKCE, Rust `oauth2` crate. Client ID/secret injected at build time from env (`option_env!`), never committed. |
| Google scopes | `gmail.readonly`, `calendar.events`, `tasks`, `openid email profile`. Drive (`drive.metadata.readonly`) only in Phase 5. No send/delete scopes. |
| Notifications | `tauri-plugin-notification` (native Windows toasts). |
| Tray / autostart | Tauri tray API + `tauri-plugin-autostart`. |
| Wallpaper apply | Rust `windows` crate → `SystemParametersInfoW(SPI_SETDESKWALLPAPER)`. |
| Cloud sync | Supabase (Auth email magic-link + Postgres + RLS). Synced: tasks, notes, categories, important dates, settings, wallpaper favourites. NOT synced: Gmail content, Google tokens. |
| iPhone | PWA in `/mobile` (Vite + React, shares `/shared` types), hosted on GitHub Pages, "Add to Home Screen". Timed task reminders on iPhone = Google Calendar events (user already has Google Calendar on iPhone). |
| Weather | Open-Meteo (no key). |
| Installer | GitHub Actions `windows-latest` + `tauri-action` → `.msi` and `-setup.exe` on a GitHub Release. Unsigned (SmartScreen shows once: More info → Run anyway). |
| Excluded | Outlook, Goals & Habits, analytics dashboards. |

## 1. Known constraints — handle honestly in the UI

1. **Gmail 7-day sign-in limit.** The Google Cloud project stays in "Testing" (personal use, no verification). Google expires refresh tokens for Testing apps after 7 days. App must detect `invalid_grant`, mark that account "Reconnect needed" with a one-click Reconnect button and a toast. Never show stale data as fresh.
2. **Supabase free tier** can pause an inactive project. Sync status must show "Sync failed" with the real error, not hang.
3. **iPhone PWA**: no background sync; it syncs on open/focus. Reminders on iPhone come from Google Calendar, not the PWA.
4. **Bing daily image**: unofficial feed, optional adapter, fail silently to next provider.
5. **Design reference image** was not provided. Follow the style words above; if `docs/design-reference.png` exists, match it.

## 2. Folder structure (create once in Phase 1)

```
/src            React desktop UI (pages/, widgets/, components/, lib/api.ts = typed Tauri invoke wrappers)
/src-tauri      Rust: commands/, db/, google/, wallpaper/, sync/, migrations/
/shared         TS types + zod schemas shared by desktop and mobile
/mobile         PWA (Phase 3)
/supabase       schema.sql + rls.sql (Phase 3)
/docs           SETUP-GOOGLE.md, SETUP-SUPABASE.md, WALLPAPERS.md, TROUBLESHOOTING.md
PROGRESS.md     ≤ 25 lines, updated at end of every session
```

## 3. Phases

Each phase: implement → `npm run build` + `cargo test` pass → update PROGRESS.md → commit → push (CI builds installer).

### Phase 1 — Local dashboard (no accounts needed)
- Tauri app shell: sidebar (Dashboard, Mail, Calendar, Tasks, Notes, Wallpapers, Settings), top bar (live clock/date, greeting with editable name, universal search box), bottom dock.
- SQLite migrations: `tasks`, `notes`, `categories`, `shortcuts`, `settings`, `wallpaper_favourites`. Every syncable row has `id (uuid)`, `updated_at`, `deleted_at`, `dirty` for Phase 3.
- Tasks: title, description, due date/time, priority H/M/L, category/project, recurrence (daily/weekly/monthly), complete, snooze, reschedule, search, filters, Overdue / Today / Upcoming sections.
- Notes: add/edit, pin, checklist items, tags, autosave (debounced 500 ms).
- Reminders: Rust background tick every 30 s checks due tasks → Windows toast; clicking toast opens the task.
- Shortcuts: user picks app (.exe/.lnk), folder or URL via file dialog / input; groups (Work, Projects, Video Editing, Photos, Travel, Backup, Tools — editable). Open via `tauri-plugin-opener`. Nothing hardcoded.
- Quick actions: New task, New note, Open Downloads (from Windows known folder), Search computer (opens Windows search), Open shortcut.
- Universal search: tasks + notes + shortcuts (SQLite FTS5).
- Widgets: enable/disable and reorder (drag), layout saved in `settings`.
- Tray icon, minimise to tray, optional start with Windows.
- **Done when:** installer from CI installs, tasks/notes persist across restart, a due task fires a toast.

### Phase 2 — Google accounts
- Settings → Accounts: Add Google account (OAuth flow), list accounts with label (Personal / Work / Other — user-editable), Disconnect (revoke token + delete keyring entry + delete cached rows).
- Gmail widget: tabs "All Inboxes" + one per account + "Add". Per-account unread count, sender, subject, snippet, time, star. Refresh button + interval (default 5 min), search (Gmail `q=`). Click → opens message in browser (`https://mail.google.com/mail/u/?authuser=<email>#all/<id>`). Cache only metadata (sender, subject, snippet, time, labels) in SQLite, max 200 per account.
- Calendar widget: today + next 7 days across accounts, recurring events expanded (`singleEvents=true`). Create/edit event.
- Tasks ↔ Google Tasks: optional per account two-way link. A task with a due time may also create a Calendar event with a popup reminder (this is what alerts on iPhone).
- Retry with exponential backoff on 429/5xx; clear error text per account.
- Tests: account isolation (account A's token/cache never returned for account B), token-expiry → "Reconnect needed".
- **Done when:** two Gmail accounts show separately and in All Inboxes after restart without re-login.

### Phase 3 — Sync + iPhone
- `/supabase/schema.sql` + `rls.sql`: same tables as SQLite + `user_id uuid default auth.uid()`; RLS `user_id = auth.uid()` on every table.
- Desktop sync engine (Rust): push `dirty` rows, pull rows with `updated_at > last_pull`, last-write-wins by `updated_at`, soft deletes. Runs on change (debounced) + every 2 min + on reconnect. Status chip: Synced / Syncing / Offline / Sync failed (real error).
- `/mobile` PWA: sign in (magic link), Tasks, Notes, Important dates, complete/edit, offline cache in IndexedDB, syncs on open/focus. Manifest + icons + service worker. Deployed to GitHub Pages by CI.
- Tests: offline edits on both sides then sync → no data loss; conflict resolution.
- **Done when:** task completed on iPhone shows completed on PC within 2 min.

### Phase 4 — Wallpaper Studio
- Providers (each an adapter returning `{url, thumb, title, author, source, license, licenseUrl}`): Local folders; Wikimedia Commons Picture of the Day + category search (only licences CC0/CC BY/CC BY-SA/PD, show attribution); Unsplash (only if user enters API key; follow hotlink + download-tracking + attribution rules); Bing daily (optional, unofficial).
- Categories: landscape, mountains, nature, ocean, city, architecture, space. Preview, Apply to desktop, Favourite, Daily, Random, Rotation interval. Attribution shown on dashboard corner.
- Downloads cached in app data folder, max 500 MB, LRU cleanup.
- **Done when:** rotation changes the real Windows wallpaper on schedule with attribution visible.

### Phase 5 — Extras (each toggleable, off by default except Weather)
Weather (Open-Meteo, city setting) · Focus timer (Pomodoro + toast) · Google Drive search/open · Recent files (Windows Recent folder) · Clipboard history (text only, local, clearable) · Bookmarks · Settings for privacy, refresh interval, notifications · Backup/restore SQLite to a file.

### v1.4 — Offline voice command assistant
- Native Rust mic capture (`cpal`, 16 kHz mono) with plain error messages and link to Windows microphone privacy settings (`ms-settings:privacy-microphone`).
- Hold-to-talk global shortcut (`Ctrl+Shift+Space`, changeable in Settings) + bottom dock microphone button.
- Local CPU-only `whisper-rs` (`whisper.cpp`, MIT). On-demand download of `ggml-base.bin` (default, 148 MB) and `ggml-small.bin` (optional, 488 MB) with pinned SHA-256 verification before loading.
- 16 deterministic intents (`OPEN_TASK`, `SEARCH_TASK`, `LIST_TASKS`, `SHOW_OVERDUE_TASKS`, `CREATE_TASK`, `COMPLETE_TASK`, `SNOOZE_TASK`, `OPEN_WEBSITE`, `OPEN_FOLDER`, `OPEN_APPLICATION`, `SHOW_CALENDAR`, `FIND_CALENDAR_EVENT`, `CREATE_REMINDER`, `OPEN_NOTES`, `CREATE_NOTE`, `CANCEL_ACTION`) with FTS5 + fuzzy matching, ambiguity choice ("one", "two", "three"), confirmation + Undo for changes, and safety blocks against destructive actions and arbitrary URLs.
- Optional Windows built-in speech replies (`System.Speech`). "Check my voice" screen (10 shown commands) scores each downloaded model and recommends one.
- Wake word deferred (do not bundle non-commercial pretrained openWakeWord models). No phone intents in 1.4.

## 4. What the owner must provide
Nothing in GitHub Secrets. Google and optional Supabase details are typed into the app (docs/SETUP-GOOGLE.md, docs/SETUP-SUPABASE.md).
Once: repo Settings > Pages > Source = GitHub Actions.
