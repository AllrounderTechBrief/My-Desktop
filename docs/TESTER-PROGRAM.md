# Closed test with cloud AI (for JP)

Two installers come from each release:
- **MyDesktopUltra-Setup.exe** (public release): AI only on the PC (Ollama) or "Ask my own AI". No cloud AI keys accepted. Safe to share anywhere.
- **MyDesktopUltra-Tester-Setup.exe** (private draft release, only you can see it): cloud AI with the tester's own key, after e-mail consent.

## When someone asks to join
1. They click **Request tester access** (public app) or **Open consent e-mail** (tester app). Their mail app opens a ready e-mail to thestreamic@gmail.com (cc technodate3@gmail.com) with the consent terms and their name. They press Send.
2. In Gmail, check the e-mail has their full name and "Consent version: 2026-12-27". Do not accept an edited version of the terms.
3. Add the label **Ultra-consent** to the e-mail. Keep it for as long as they test, plus 6 years (proof of consent).
4. Open GitHub → My-Desktop → Releases → the draft **tester-ultra-v…** → download **MyDesktopUltra-Tester-Setup.exe**.
5. Reply to their e-mail and attach the file (or a Google Drive link shared only with their address). Do not post the file publicly.
6. Tell them to use **their own** Groq key. Never send your own key.

## If someone withdraws
1. Reply to confirm. 2. Delete their consent e-mail unless you need it for a dispute. 3. Ask them to uninstall the tester app.

## Before selling or a public cloud-AI version
Have a solicitor (Ireland/EU) and an advocate (India) review the consent text in `src-tauri/src/edition.rs`, the EULA and the privacy page. A consent e-mail cannot remove liability that the law does not allow to be removed.
