# App Toolkit - Windows test checklist

1. Install the new version. The installer shows the Licence (EULA) page; click **I Agree**.
2. Open the app. After the welcome steps, the **Starter App Toolkit** opens once. Check nothing is ticked.
3. Click **Skip**. Close and reopen the app: the toolkit must not open again.
4. Open **Settings > App Toolkit**. Apps you already have show **Already installed**.
5. If you have Microsoft Office, check **Already have Microsoft Office** is selected with **Detected**.
6. Under Companion App, click **Install from Microsoft Store**: the Store opens on LazyReader. Click **Open Web App**: lazyreader.thestreamic.in opens.
7. Tick **LibreOffice**, click **Install selected**, read the bar, click **Start install**. Accept Windows' admin prompt if asked. It should finish as **Installed** (free winget version, no Store purchase).
8. Click **Creator Pack** (ticks only, no install). Click **Install selected > Start install**, then click **Cancel** during the first app. The rest must show **Cancelled**.
9. Open **AI Setup**, paste a Groq key, click **Save**: it shows **Key saved**. Click **Remove**: the box comes back.
10. winget missing test (optional, on a PC without App Installer): the toolkit says batch install is not available and each app has **Open official page**.
