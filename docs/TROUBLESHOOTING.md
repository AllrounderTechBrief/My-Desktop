# When something goes wrong

## Windows says "Windows protected your PC" (SmartScreen)
The installer is not signed with a paid certificate, so Windows warns about it. Click **More info**, then **Run anyway**. Only do this for the installer you got from the project's own page.

## Google says to reconnect, or mail and calendar stop updating
While your Google app is in Testing mode, the connection ends after 7 days. Open **Settings**, **Accounts**, click **Reconnect** next to the account and approve. Your data is not lost. See SETUP-GOOGLE.md.

## Google shows "Access blocked" or "not verified"
- Check your email is listed under **Test users** (SETUP-GOOGLE.md, Part 3).
- On the warning screen click **Advanced**, then **Go to My Desktop Hub (unsafe)**.

## Phone sync says "Sync problem" or does not update
1. Tap the chip at the top of the phone app. It shows the exact message.
2. **Offline**: normal without internet. Changes upload later.
3. **Your project is paused**: free Supabase projects pause when unused. Open supabase.com, pick the project, click **Restore project**, wait a few minutes, then tap **Sync now**.
4. **Wrong email or password**, or "email not confirmed": open the confirmation email, tap the link, then sign in.
5. **Setup code not valid**: copy it again from the desktop, Settings, Phone sync.

## iPhone: the code I pasted vanished
The installed app (Home Screen icon) has separate storage from Safari. Add to Home Screen first, open the icon, then paste the code there.

## No reminders or pop-up alerts
- **Phone**: allow notifications for Google Calendar and Google Tasks in the phone's Settings. On iPhone also check Focus and Do Not Disturb.
- **Desktop**: in Windows open Settings, System, Notifications, make sure My Desktop Hub is on and Focus assist is off. Also check Settings, Notifications inside the app.
- A task only gets a phone alert if it has a **time**, not just a date.

## Still stuck
Close and reopen the app. If a message appears, copy it exactly when you ask for help. Never share passwords or the Client secret.
