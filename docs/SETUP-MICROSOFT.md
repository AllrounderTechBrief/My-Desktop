# Connect your Microsoft 365 / Teams calendar (one time, about 15 minutes)

This shows your work or school calendar, including Teams join links, inside My Desktop Hub. It reads and writes **calendar events only**. There is no email.

Your employer may need to approve the app first. My Desktop Hub follows your organisation's rules and never works around them.

## Part 1: Register the app
1. Open https://entra.microsoft.com and sign in. (A work account may be blocked from this step. If so, skip to "If your employer must approve it".)
2. In the left menu open **Entra ID**, then **App registrations**, then **New registration**.
3. Name: `My Desktop Hub`.
4. Supported account types: choose **Accounts in any organizational directory and personal Microsoft accounts**.
5. Redirect URI: open the first box and choose **Public client/native (mobile and desktop)**. Type `http://localhost` in the second box.
6. Click **Register**.

## Part 2: Allow calendar access
1. On the left open **API permissions**, then **Add a permission**, then **Microsoft Graph**, then **Delegated permissions**.
2. Search for and tick these three: `Calendars.ReadWrite`, `User.Read`, `offline_access`. Click **Add permissions**.
3. Do not click "Grant admin consent" unless you are the administrator.

## Part 3: Give the ID to the app
1. On the left open **Overview** and copy **Application (client) ID**. It looks like `12345678-abcd-1234-abcd-1234567890ab`.
2. In My Desktop Hub open **Settings**, then **Accounts**, then the **Microsoft 365 / Teams** card.
3. Paste the ID. Leave **Tenant** empty, then click **Save Microsoft details**.
4. Click **Add Microsoft account**. Your browser opens. Sign in and click **Accept**.

## If sign-in says "Need admin approval"
Your employer requires an administrator to approve new apps. In My Desktop Hub the account shows **Needs administrator approval** until they do. Send this to your IT team:

> Please approve a Microsoft Entra app for my calendar. Name: My Desktop Hub. Application (client) ID: (paste yours). Permissions (delegated, calendar only): Calendars.ReadWrite, User.Read, offline_access. It is a public client with redirect http://localhost and does not read email or files.

When IT has approved it, click **Reconnect** next to the account.

## If your employer does not allow it
Do not try another way around the block. Ask whether your employer allows **publishing your calendar** (Outlook on the web, Settings, Calendar, Shared calendars, Publish a calendar). Only if they allow it, copy the ICS link and add it in the **Calendar link** card. It is read-only and anyone with the link can see the calendar, so keep it private.

## Good to know
- If the page says "public client flows" must be allowed, open your app registration, **Authentication**, and switch **Allow public client flows** to **Yes**. Otherwise leave it.
- To stop access, remove the account in My Desktop Hub, or remove the app under https://myaccount.microsoft.com, **Organizations / App permissions**.
