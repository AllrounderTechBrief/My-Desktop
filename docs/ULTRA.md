# MyDesktop Ultra (Beta)

MyDesktop Ultra is a separate app from My Desktop Hub. It installs in its own folder and keeps its own data, so both can be installed at the same time.

## Install

1. Open https://github.com/AllrounderTechBrief/My-Desktop/releases
2. Find **MyDesktop Ultra ultra-v1.1.0 (Beta)** and click **MyDesktopUltra-Setup.exe**.
3. Run the file. If SmartScreen appears, click **More info**, then **Run anyway**.

## Test Look at my screen

1. Open Ultra, click **Assistant**, and make sure AI is on (**AI setup**).
2. Open Notepad and type: `Error 1603: A fatal error occurred during installation.`
3. Click inside Notepad, then press **Ctrl+Alt+L**.
4. Check: Ultra opens with a picture of Notepad and the error text.
5. Click **Send text to AI**. Check: you get steps back.
6. Open a password manager or bank page and press **Ctrl+Alt+L**. Check: it says nothing was captured.
7. Press Ctrl+Alt+L on Notepad again, type `open the File menu`, click **Show me where**. Check: a blue box appears around **File** in Notepad and disappears after 20 seconds. Clicking through it still works.

## 1.2.0: two editions
- Public installer: `MyDesktopUltra-Setup.exe` (Releases page). Settings → AI (Beta) shows "This edition uses only AI on your PC".
- Tester installer: private draft release, see `docs/TESTER-PROGRAM.md`.
- Test "Ask my own AI": Ctrl+Alt+L on Notepad → pick Gemini → **Ask my own AI** → Gemini opens → Ctrl+V pastes the text.
- Test consent (tester): Settings → AI (Beta) → type name → **Open consent e-mail** → Send → tick box → Withdraw consent.

## 1.3.0 (one bundle)

One-click Google/Microsoft sign-in with service choice (`docs/OWNER-GOOGLE-MICROSOFT.md`), Organiser page (`organiser.rs`, `src/lib/organiser.ts`, `src/pages/Organiser.tsx`), local typed answers before AI, weather from MET Norway, offline city list, terms 2.1 installed with the app, `docs/THIRD-PARTY.txt` from `scripts/third_party.py`. Both releases are drafts until the owner approves.
