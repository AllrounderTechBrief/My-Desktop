# Optional: sync your notes and tasks with a free private online box

**What is Supabase?** A free service that gives you a small private online box (a database). My Desktop Hub puts your tasks and notes in it so your computer and phone stay the same. Only your login opens it. You can skip this: Google alone already syncs calendar and tasks to your phone.

## Part 1: Make the box
1. Open https://supabase.com and click **Start your project**. Sign up (GitHub or email).
2. Click **New project**. Pick any name, such as `workdesk`.
3. Choose a **database password** and save it somewhere safe (you will not need it day to day).
4. Pick the region closest to you. Plan: **Free**. Click **Create new project** and wait a minute or two.

## Part 2: Create the table
1. In the left menu click **SQL Editor**, then **New query**.
2. Open the file `supabase/schema.sql` from the app folder, select all, copy.
3. Paste it into the editor and click **Run**. You should see "Success". It is safe to run twice.

## Part 3: Email confirmation
By default Supabase emails you a link when you create an account.
- If you leave it on: after creating your account, open the email, tap the link, then sign in.
- For a quicker start: **Authentication**, **Sign In / Providers**, **Email**, turn **Confirm email** off, then save.

## Part 4: Copy two values into the app
1. Click **Project Settings** (gear), then **API Keys** (or **Data API**).
2. Copy the **Project URL** (it starts with `https://`).
3. Copy the **anon** key, also called **publishable** key. It is meant to be public. Never copy the **service_role** or **secret** key.
4. In My Desktop Hub on the computer open **Settings**, **Phone sync**. Paste both and save.
5. Click **Create account**, with an email and a password of your choice.

## Part 5: Lock the door
After you created your own account, stop strangers from making accounts:
1. **Authentication**, **Sign In / Providers** (or **Settings**).
2. Turn **Allow new users to sign up** off (wording may differ slightly), then save.
3. If you later need a second account, turn it back on for a minute.

## Good to know
- Free projects pause after about a week with no use. Open the Supabase site and click **Restore project**. Your data is kept.
- Use the **same** email and password on the phone.
