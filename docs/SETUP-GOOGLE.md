# Connect your Google account

Most people: **Settings → Accounts → tick services → Connect Google account → Allow**. Nothing else is needed.

The steps below are only for a copy without the built-in connection, or if you prefer your own Google project (one time, about 15 minutes).

Google needs to know that My Desktop Hub is allowed to read your Gmail, Calendar, Tasks and Drive. You make a small "key" for that. It is free, and only you will use it.

## Part 1: Make a project
1. Open https://console.cloud.google.com and sign in with your Google account.
2. Accept the terms if asked.
3. At the top, click the project box next to the Google Cloud logo, then **New project**.
4. Name it `My Desktop Hub` and click **Create**. Wait a few seconds, then make sure it is selected at the top.

## Part 2: Turn on the four services
1. Open the menu (three lines, top left), then **APIs & Services**, then **Library**.
2. Search for **Gmail API**, click it, click **Enable**.
3. Go back to the Library. Do the same for **Google Calendar API**, **Google Tasks API** and **Google Drive API**.

## Part 3: The consent screen
1. Menu, then **APIs & Services**, then **OAuth consent screen** (it may be called **Google Auth Platform**). Click **Get started** if you see it.
2. App name: `My Desktop Hub`. Support email: choose your own address. Click **Next**.
3. Audience: choose **External**. Click **Next**.
4. Contact email: your own address. Tick the agreement box and click **Create**.
5. Open **Audience** and click **Publish app** so it says **In production**. In Testing, Google signs you out every 7 days.
6. Under **Test users**, click **Add users**, type your own Gmail address (and any other Google account you want to connect), click **Save**.

## Part 4: Make the key
1. Open **Clients** (or **Credentials**, then **Create credentials**, then **OAuth client ID**).
2. Application type: **Desktop app**. Name: `My Desktop Hub`. Click **Create**.
3. A box shows a **Client ID** and a **Client secret**. Keep it open, or click **Download JSON** and keep that file private.

## Part 4b: Calendar list permission (new)
My Desktop Hub now shows all your calendars (shared, holidays, other people's) next to each other, read-only ones included. Google needs one extra permission for that, so connect each account again once.
1. In the app click **Reconnect** next to each Google account (Settings, Accounts, Connected accounts).
2. On Google's page tick every box, including **See the list of Google calendars you can access**, then **Continue**.
3. If a box is missing, in Google Cloud open **Data Access** (or **Scopes**), add `https://www.googleapis.com/auth/calendar.calendarlist.readonly`, save, then reconnect.

## Part 5: Give the key to the app
1. Open My Desktop Hub on your computer, then **Settings**, then **Accounts**.
2. Paste the **Client ID** and the **Client secret**, then save.
3. Click **Add Google account**. Your browser opens. Pick your account.
4. Google says "Google hasn't verified this app". This is normal for your own app. Click **Advanced**, then **Go to My Desktop Hub (unsafe)**, then allow everything it asks for.

## Good to know
- Asked to reconnect every 7 days? Your project is still in **Testing**. Open **Audience → Publish app**, then click **Reconnect** once.
- Tired of that? In Google Cloud open **Audience** and click **Publish app**, then **Confirm**. You do not need to send it for verification when only you use it. Then reconnect once in the app. The "hasn't verified this app" page stays, but the 7-day limit should go away.
- Never share the Client secret with anyone, and never post it online.
