# Put My Desktop Hub in the Microsoft Store (removes the "Windows protected your PC" warning)

The Store account for individuals is free. Microsoft signs the app for you.

1. Open https://storedeveloper.microsoft.com and click **Get started** (sign in with your Microsoft account).
2. Choose **Individual**, fill in your name and address, and verify with your ID and a selfie when asked.
3. In Partner Center click **Apps and games → New product → MSIX or PWA app**.
4. Reserve the name **My Desktop Hub** (or your second choice).
5. Open **Product management → Product identity** and copy these three lines into an email to yourself:
   - Package/Identity/Name
   - Package/Identity/Publisher
   - Package/Properties/PublisherDisplayName
6. Send those three lines to Claude. Claude adds the Store package (MSIX) build to the installer workflow; you then upload the file it makes under **Packages** and press **Submit**.

Prices: leave the app **Free**. Pro stays free during early access (see PROGRESS.md).
