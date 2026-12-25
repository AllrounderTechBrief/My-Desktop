# Golden 20 – check on a real Windows PC before telling people about a release

Automatic: every installer build runs `tests/golden/golden.py` (20 browser checks) and `cargo test`. If any fails, no release is published.
By hand (10 minutes, on Windows), tick each:

1. Install the new version over the old one. Your tasks, notes and settings are still there.
2. The app opens in under 3 seconds and shows Home.
3. The terms screen appears once (new terms version), Accept works, Decline closes the app.
4. Gmail shows your inbox.
5. Calendar shows the same events as before (Google, Microsoft, calendar links).
6. A meeting's Join button opens Zoom / Teams / Meet (try an event with https://zoom.us/test).
7. Add a task, tick it done, press Undo.
8. Save a quick note.
9. Weather shows your city.
10. Home's New Document / Sheet / Presentation / Open Outlook open the right app.
11. Layouts: 2 apps and 3 apps apply, Save, then Undo.
12. Files: search finds a file; recent downloads list loads.
13. Assistant: “how big is my Downloads folder” finishes.
14. Assistant: “open notepad”, “remind me to call Mum at 6”, “run start work”.
15. A routine runs every step.
16. AI (Beta) with your Groq key: Summarise works and the chip shows requests left.
17. Paperclip: a PDF is read on the PC and is sent only when you press a button.
18. “Open as email draft” opens your mail app with the text; nothing is sent.
19. Settings → Claude & MCP → Connect; in Claude Desktop ask “What’s on my day in My Desktop Hub?”.
20. Settings → Backup → save, then restore; uninstall removes the app cleanly.

## Phase B check (Labs quick bar, Windows only)
1. Open Settings → Notifications & startup → Labs (Beta) → switch on **Floating quick bar**.
2. Click into any other app (for example Notepad) and press **Ctrl+Alt+Space**. A small bar appears on top.
3. Type `note test from quick bar` and press Enter. "Saved to Notes" shows. Open Notes in the app: the note is there.
4. Press Ctrl+Alt+Space again, type `open notepad`, press Enter. The main window opens on Assistant and runs it.
5. Press Esc or click away: the bar hides. Click the pin first and it stays on top.
6. Switch the Labs option off: Ctrl+Alt+Space does nothing any more.

## Phase C check (profiles and My day)
1. Settings → Profile → "What do you use this PC for?" → click **Simple**. Focus, Websites, Layouts and Creator leave the left menu. Click **Everything** to bring them back.
2. Click **Office work**. Go to Home: the **My day** card is shown (or switch it on in Settings → Widgets).
3. With a meeting later today, click **Meeting note** on the card: Notes opens a note called "Meeting: …" with Agenda, Decisions, Actions.
4. With unfinished tasks due today, click **Move … unfinished to tomorrow**, then **Move**. They now show tomorrow. Repeating tasks are not moved.

## Phase D check (scheduled routine)
1. Settings → Routines → pencil next to a routine → switch on **Run by itself**.
2. Set the time 2 minutes from now and make sure today is ticked → **Save routine**.
3. At that time a notice "… starts in 10 s" appears bottom-right. Click **Skip**: nothing opens. Repeat and wait: the routine runs.
