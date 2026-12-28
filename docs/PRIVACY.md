# My Desktop Hub - Privacy Notice

Version 2.2 - Effective 28 December 2026

> Draft for review by a qualified solicitor before any paid release. Written for users in Ireland and the rest of the EU, the United Kingdom and India.

## Summary in plain words

- **No account, no ads, no analytics, no tracking.** The app does not send us information about you or how you use it.
- **Your data stays on your PC** (tasks, notes, settings, layouts, routines, the chat history and cached mail and calendar data).
- **When you connect a service** (Google, Microsoft, a calendar link, Groq or OpenRouter AI, your own Supabase project, Claude Desktop), your PC talks to that service directly. We never see that data.
- **AI is off** until you add your own Groq key (and, if you want a backup, your own OpenRouter key). Only the text you choose is sent, and you see it first.
- **You are in control:** export, delete or disconnect at any time (section 8).

## 1. Who we are

The Streamic ("we", "us"), Adamstown, Lucan, Dublin, Ireland, publishes My Desktop Hub and MyDesktop Ultra ("the app"). Contact for privacy questions and requests: feedback@thestreamic.in (subject "Privacy").

For India: grievance officer Prerak Mehta (The Streamic), feedback@thestreamic.in, subject "Grievance".

## 2. What the app keeps on your PC

The app stores in a local database on your computer: your name and city (if you enter them, for the greeting and weather), tasks, notes, reminders, settings, saved layouts and routines, the Assistant chat history, and copies of mail headers and calendar events from accounts you connect. Sign-in tokens and API keys are kept in Windows Credential Manager. **We have no access to any of this.** It is deleted when you uninstall the app and choose to remove app data, or delete it yourself.

## 3. Services you choose to connect

The app connects to these only when you set them up or use them. Each one receives data directly from your PC and processes it under its own privacy policy. We are not involved in, and do not receive, that data.

| Service | What it receives | Why |
|---|---|---|
| Google (Gmail, Calendar, Tasks, Drive search) | Sign-in and requests to read your mail, calendar, tasks and file names; changes you make to tasks and events | To show and update them in the app |
| Microsoft (Microsoft 365 / Outlook.com) | Sign-in and requests to read your calendar (and, if you allow, mail) | To show them in the app |
| Calendar links (ICS, iCloud) | A request for the calendar file | To show the events |
| Groq (AI, Beta) | Only the text, file text or question you send, with your own API key | To produce the answer you asked for |
| OpenRouter (optional AI backup, Beta) | The same text, only if you saved your own OpenRouter key and Groq is at its limit or unavailable. OpenRouter passes it to the company running the free model, which may keep it or train on it | To produce the answer when Groq cannot |
| Your own Supabase project (phone sync, optional) | Tasks, notes, dates and bookmarks you sync | To show them on your phone |
| Claude Desktop or another MCP app (Beta) | Results of tools it asks for: day overview, tasks, file names, text of documents you point it to | To answer your questions in that app |
| MET Norway, api.met.no (weather) | The position of the city you choose, rounded to about 1 km. City names are searched inside the app, not online | To show the weather |
| Your own AI site (ChatGPT, Gemini, Copilot or Claude), only in MyDesktop Ultra | Nothing from us. The app copies the text and opens the site; you decide whether to paste and send it under your own account | To let you use your own AI |
| Wallpaper sites you pick | Your search words | To show pictures |
| Microsoft Store / GitHub (updates) | A normal download request | To install or update the app |

### Google user data

You choose which Google services the app may use (Calendar, Tasks, Gmail, Drive) before Google asks you to allow them. The app uses this data only to show and update the features you see: your events, two-way task sync, a read-only inbox and Drive file names. It is stored only in the app's database on your PC, is never sent to us, and is never sold, used for advertising, used to judge creditworthiness, or read by us. It goes to an AI service only if you yourself choose text and press send for that one request.

**My Desktop Hub's use and transfer of information received from Google APIs to any other app will adhere to the [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements.** Google user data is not used to develop, improve or train generalised AI or machine-learning models.

To stop: Settings → Accounts → Remove (this deletes the saved mail and events and tells Google to cancel access), or remove the app at https://myaccount.google.com/permissions.

### Organiser features

Bills, dates, lists, the clipboard helper, file tidying, conversion and the PC check run only on your PC. The clipboard helper is off until you turn it on, and keeps its list only in memory. Reading a bill uses text recognition on your PC, not AI in the cloud.

## 4. Data we may receive

We receive personal data only if you send it to us:

- **Emails you send us** (support, feedback, privacy requests): your email address and what you write. Used to reply. Kept for up to 2 years after the conversation ends, unless the law needs longer.
- **Debug information** you choose to copy and send us: technical details about the app and Windows. We ask you to remove anything private first.
- **Update emails**, only if you tick the optional box: your email address, until you unsubscribe.
- **Purchases** (only if paid plans start later): the payment provider or the Microsoft Store processes payment details; we receive what is needed to provide your licence and meet tax law.

## 5. Legal basis (EU and UK GDPR) and consent (India DPDP Act)

- Replying to your emails and providing support: our legitimate interest in helping you, or steps to perform a contract with you.
- Update emails: your consent, which you can withdraw at any time.
- Purchases and invoices (if any): performance of a contract and our legal obligations.
- For users in India, where the Digital Personal Data Protection Act 2023 applies, we process the personal data you give us for the purpose stated when you give it, on the basis of your consent or a legitimate use the Act allows. You can withdraw consent as easily as you gave it.

### Notice for users in India

- **Personal data and purpose:** only what section 4 lists, only for the purpose shown there. What stays on your PC is not collected by us.
- **Your rights:** get a summary of your data, correct or erase it, withdraw consent, and nominate someone to act for you. Email feedback@thestreamic.in with the subject "Privacy India".
- **Grievances:** the grievance officer in section 1 aims to acknowledge within 48 hours and answer within one month, and in any case within the 90 days the DPDP Rules 2025 allow.
- **Complaint:** if you are not satisfied, you may complain to the Data Protection Board of India once its complaint process applies to your case.
- **Language:** a Hindi summary is shown in the app. Ask us if you need this notice in another language listed in the Eighth Schedule to the Constitution of India.

## 6. Sharing and transfers

We do not sell or rent personal data and do not share it for advertising. We use only email, hosting and (later) payment providers needed to run our service. Services you connect (section 3) may store data outside your country, including in the United States, under their own safeguards; that happens because you chose to connect them.

## 7. Security

Keys are kept in Windows Credential Manager, the app asks before actions that change or send data, AI can only use built-in actions with checked inputs, and mail is read-only. No method is perfectly secure: keep Windows updated and keep backups.

## 8. Your rights and how to use them

In the app:

- **See and export your data:** Settings → Backup → save a backup file.
- **Delete your data:** remove accounts in Settings → Accounts (this signs the app out of them); uninstall the app and choose to remove app data.
- **Withdraw AI consent:** Settings → AI (Beta) → turn off Use AI, or remove your key.
- **Disconnect Claude & MCP:** remove "my-desktop-hub" from that app's settings.
- **Review the terms you accepted:** Settings → Privacy.

For data we hold (section 4), email feedback@thestreamic.in to ask for access, correction, deletion, restriction, a copy (portability), to object, or (India) to nominate someone to exercise your rights. We reply within one month (EU/UK) or within the time the Indian rules set.

**Complaints:** please contact us first. You can also complain to the Data Protection Commission (Ireland, www.dataprotection.ie), the Information Commissioner's Office (UK, ico.org.uk), your local EU data protection authority, or, in India, the Data Protection Board of India after using our grievance process.

## 9. Children

The app is for people aged 18 or over, or used with a parent's or guardian's permission and supervision. We do not knowingly collect personal data from children. If you think a child has sent us personal data, contact us and we will delete it.

## 10. Changes

We will publish any new version of this notice at https://mydesktophub.thestreamic.in/privacy.html and show it in the app before it applies to you.
