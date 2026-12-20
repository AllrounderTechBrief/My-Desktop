# Architecture contract (overrides PLAN.md where they differ)
**No fake data, no dead buttons, no secrets in repo. Public repo: no personal names/emails/paths in code or docs.**

## Data: one generic `items` table, locally and in Supabase
`Item<T> = {id:uuid, kind, data:T, updated_at:ISO-UTC-ms, deleted_at:ISO|null}` + local-only `dirty`. FTS5 over title/notes text.
Kinds and `data` types: see `shared/types.ts`. Synced: task, note, category, date, bookmark, wallfav. Local only: shortcut.
Sync: push dirty rows (upsert on user_id,id), pull `server_at > cursor - 10s` ordered, paged; last-write-wins by `updated_at`; deletes are soft. Server drops older writes (see supabase/schema.sql). Clear `dirty` only if row's updated_at is unchanged since it was pushed.
Supabase is OPTIONAL: the app is fully useful without it (Google alone syncs calendar + tasks to phones). Auth = email+password (REST /auth/v1), because magic links do not open inside an installed iPhone web app.

## Credentials: typed by the user in the app at runtime, never baked into the installer
Google client id/secret, Supabase session tokens, Google refresh tokens, Unsplash key -> OS keyring (crate keyring, service "MyWorkDesk"). Supabase URL + anon key -> settings kv (anon key is public by design).

## Tauri commands (args camelCase in JS; errors are readable strings)
Data: `items_list(kind)->Item[]` (not deleted), `item_save(kind,id?,data)->Item`, `item_delete(id)`, `task_complete(id,done)->Item` (recurring: completing creates next occurrence as a new task), `search(q)->{id,kind,title,snippet}[]`
Settings kv: `settings_get()->Record<string,any>`, `setting_set(key,value)`. Keys: userName, theme('dark'|'light'), widgets([{id,on}]), refreshMins(5), notifications(true), minimizeToTray(true), city({name,lat,lon}), clipboardOn(false), wpRotate({on,mins,provider,category,apply}), wpLocalFolder, tasksAccount(accountId|null), background(WallItem|null), free-form ok.
Shell: `open_target(target)` (path, .lnk, http(s) url only), `open_downloads()`, `search_computer()` , `recent_files()->{name,path,modified}[]`, `autostart_get()->bool`, `autostart_set(on)`
Google: `google_creds_set(clientId,clientSecret)`, `google_configured()->bool`, `accounts_list()->Account[]`, `account_add()->Account` (browser OAuth+PKCE loopback), `account_update(id,label,color)`, `account_reconnect(id)`, `account_remove(id)`
 `gmail_list(accountId|null)->Mail[]` (cache), `gmail_refresh()->{accountId,error?}[]`, `gmail_search(q,accountId|null)->Mail[]`, `gmail_open(accountId,threadId)`
 `cal_list(from,to)->CalEvent[]` (cache), `cal_refresh()`, `cal_save(event)->CalEvent`, `cal_delete(accountId,id)`, `gtasks_sync()` (two-way with settings.tasksAccount; timed tasks also get a Calendar event with popup reminder so phones alert), `drive_search(q)->{accountId,name,url,icon,modified}[]`
Supabase: `sync_config(url,anonKey)`, `sync_signup(email,password)`, `sync_login(email,password)`, `sync_logout()`, `sync_now()`, `sync_status()->SyncStatus`, `pairing_code()->string` (base64url JSON {u,k})
Wallpaper: `wp_search(provider,category,page)->WallItem[]` providers local|wikimedia|unsplash|bing, `wp_download(item)->localPath` (cached), `wp_apply(item)` (sets Windows desktop), `wp_unsplash_key(key)`
Extras: `weather(lat,lon)->{temp,code,isDay,high,low}`, `city_search(q)->{name,country,lat,lon}[]` (Open-Meteo), `clipboard_list()->{id,text,at}[]`, `clipboard_clear()`, `backup_to(path)`, `restore_from(path)`
Events to UI: `items-changed` {kind}, `mail-changed`, `cal-changed`, `accounts-changed`, `sync-status` SyncStatus, `wallpaper-changed` WallItem, `open-item` {id,kind}, `tray-new-task`
Env `WORKDESK_DATA_DIR` overrides the data folder (tests, demo).
Built-in wallpapers are static files `/wallpapers/{sunset-lake,alpine-dawn,lavender,ocean-cliffs,autumn,snow-peaks,aurora}.jpg` (provider 'builtin', url = that path; backend resolves as bundled resource `wallpapers/`).

# Unified calendar (v1.3, overrides the older calendar lines above)
Providers: `google` (many accounts), `microsoft` (Microsoft 365/Exchange/Outlook.com via Graph), `ics` (read-only private calendar link: iCloud, or a published Outlook link when the employer blocks Graph). No Outlook mail UI, ever. Account ids are unique across providers; email is unique per provider only.
Types: `Account` gains `provider`, `calLastSync`, `calError`, `calStatus('ok'|'syncing'|'offline'|'reconnect'|'consent'|'error')`.
`CalInfo {accountId,id,provider,name,color,editable,visible,primary,lastSync?,error?}`
`CalEvent {id?,accountId,calendarId,provider,title,start,end,allDay,tz?,location?,notes?,link?,joinUrl?,joinKind?('teams'|'meet'|'zoom'|'other'),reminderMins?,categories:string[],editable,readOnlyReason?,recurring,seriesId?,recur?('daily'|'weekdays'|'weekly'|'monthly'|'yearly'),recurUntil?,status?('confirmed'|'tentative'|'declined'|'free'),organizer?,etag?,also:{accountId,calendarId}[]}`
start/end: RFC3339 UTC when timed; `YYYY-MM-DD` when allDay, with `end` EXCLUSIVE. Outgoing timed events carry an IANA zone (settings `calTz`; default: Europe/Dublin if weather city is in Ireland, else the system zone).
Commands: `ms_creds_set(clientId,tenant?)` (public client, no secret; tenant default 'common'), `ms_configured()`, `account_add(provider?='google')`, `ics_add(url,label,color)`, existing account_* work for every provider.
`calendars_list()->CalInfo[]`, `calendar_set(accountId,id,{visible?,color?})`, `cal_list(from,to)->CalEvent[]` (visible calendars, deduplicated), `cal_refresh(accountId?)`, `cal_save(event,scope?='one'|'all')`, `cal_delete(accountId,calendarId,id,scope?)`, `join_open(url)` (https, known meeting hosts only).
Dedupe: same iCalUID + same start (or same joinUrl + same start) across calendars is ONE event; prefer the editable copy, then organiser's, the rest in `also`.
Safety: update/delete only if calendar is writable AND the user organises the event (or guests may modify); send If-Match etag, 412 => "This event was changed elsewhere. Refreshed, please try again." Never touch any event the user didn't explicitly edit, except task-reminder events the app itself created.
Sync: Google events.list with syncToken (singleEvents=true, window -30..+180 days at full sync, 410 => full resync); Graph /me/calendars/{id}/calendarView/delta with deltaLink (410/syncStateNotFound => full resync), weekly full resync to roll the window. Offline keeps the cache and says offline.
