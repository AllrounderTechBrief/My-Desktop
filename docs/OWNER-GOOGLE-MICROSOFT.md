# Owner only: turn on one-click Google and Microsoft sign-in

You do this once. After it, your users only click **Connect** and **Allow**; they never see Google Cloud or a client ID.

## A. Google (about 15 minutes)

1. Open https://console.cloud.google.com, sign in, and select your project (or make one named `My Desktop Hub`).
2. **APIs & Services → Library**: enable **Google Calendar API** and **Google Tasks API**. Enable Gmail API and Google Drive API only for your own testing.
3. **Google Auth Platform → Branding**: app name `My Desktop Hub`, support email, home page `https://mydesktophub.thestreamic.in`, privacy policy `https://mydesktophub.thestreamic.in/privacy.html`, authorised domain `thestreamic.in`.
4. **Data access → Add scopes**: `calendar.events`, `calendar.calendarlist.readonly`, `tasks`. Do not add Gmail or Drive for the public yet.
5. **Clients → Create client → Desktop app**. Copy the **Client ID** and **Client secret**.
6. **Audience → Publish app**. It must say **In production**. This ends the 7-day sign-out.
7. Until Google verifies the app, users see "Google hasn't verified this app" (**Advanced → Go to My Desktop Hub**), and only 100 people in total can connect.
8. Before the public launch: **Verification Center → Submit**. Google asks for a short screen video of the sign-in and how each permission is used, and proof that you own the domain (Google Search Console).

## B. Microsoft (about 10 minutes)

1. Open https://entra.microsoft.com → **App registrations → New registration**, name `My Desktop Hub`.
2. Account types: **any organisational directory and personal Microsoft accounts**.
3. Redirect URI: **Public client/native**, `http://localhost`. Click **Register**.
4. **API permissions → Microsoft Graph → Delegated**: `Calendars.ReadWrite`, `User.Read`, `offline_access`.
5. Copy the **Application (client) ID**. There is no secret.
6. Work accounts (Office 365) may still need their IT admin to approve. **Publisher verification** makes that easier later.

## C. Give the values to the build

1. Open https://github.com/AllrounderTechBrief/My-Desktop/settings/secrets/actions
2. **New repository secret**, three times: `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `MS_CLIENT_ID`. Paste each value there, never in a chat or a file.
3. Tell Claude "secrets added". The next build has the one-click buttons.

## Gmail and Drive for the public

Gmail reading and Drive search are "restricted" at Google: they need a deeper review and may need a yearly paid security assessment. They stay unticked by default. Launch with Calendar and Tasks first.
