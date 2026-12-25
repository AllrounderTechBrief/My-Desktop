# Rules for this repo (My Desktop Hub)

- Read `PLAN.md` section 0–2 once, then ONLY the phase you are asked to do. Read `PROGRESS.md` first.
- Phases 1-5 were built together at the owner's request. `docs/CONTRACT.md` overrides PLAN.md.
- Never rewrite whole files to change a few lines; edit in place.
- Do not read `node_modules/`, `src-tauri/target/`, `dist/`, lockfiles.
- No placeholder buttons, fake data or fake success states. If something needs a credential the user hasn't added, show a clear "Connect…" empty state.
- Never commit secrets. Build-time values come from env (`.env.example` lists names only).
- Keep message text short. No long explanations unless asked.
- Before finishing: `npm run build` and `cargo test` must pass; update `PROGRESS.md` (≤ 25 lines: done / next / known issues); commit with a clear message; push to `main` so CI builds the installer.
- The user is not a developer: any step he must do goes in `docs/` as numbered click-by-click instructions.
- Every phase: update `site/index.html` and `site/help.html` with what shipped, and remove anything pulled for bugs, in the same commit.
