# Progress
- 1.3: renamed to My Desktop Hub (installer replaces "My WorkDesk", same data folder `com.workdesk.desktop`, exe and keyring names unchanged). Unified calendar: `cal.rs`, `gcal.rs`, `msgraph.rs`, `ics.rs`.
- Website `site/` (index, guide), browser demo (`VITE_MOCK` + `VITE_DEMO` build at /demo/), phone app at /app/. Domain: mydesktophub.thestreamic.in.
- 1.2: boxes can be closed and brought back; quick notes lists. 1.1: "Use as my desktop" (`desk.rs`), checked in CI.
- One `items` table, email+password cloud login, keys typed in the app (none in GitHub). See `docs/CONTRACT.md`.
- Release: raise the version in package.json and tauri.conf.json, push to main.
- Known: not tested with live Google, Microsoft or Supabase accounts; installer unsigned; repeat rule of an existing event cannot be changed.
- Owner, once: repo Settings > Pages > Source = GitHub Actions, custom domain, Cloudflare CNAME.
- Next: Microsoft Store package (needs Partner Center identity).
