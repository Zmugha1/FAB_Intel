# Connecting her apps

The owner does each of these once, on the Connections page, on her own computer. She types every password and pastes every key herself. Nothing is sent to Dr. Data. Each one is tested with the Test button before it is used.

## 1. Titan email (GoDaddy)

1. Add a connection. Kind: Email. Mail service: Titan.
2. Email address: her Titan address. Password: her Titan password.
3. Test. It signs in and opens the inbox.

## 2. Gmail

Gmail does not take the normal password from an app.

1. Google Account, Security, turn on 2-Step Verification.
2. Google Account, Security, App passwords. Make one named FAB Intel. Copy the 16 letters.
3. Add a connection. Kind: Email. Mail service: Gmail. Paste the app password.
4. Repeat for each Gmail account she wants in FAB Intel.

## 3. Stripe (each account)

1. Stripe Dashboard, Developers, API keys, Create restricted key.
2. Name it FAB Intel. Set Charges to Read. Leave everything else at None.
3. Copy the key. It starts with rk_. A secret key (sk_) is refused because it can move money.
4. Add a connection. Kind: Stripe. Paste the key.

Tip for her: put the invoice number (INV-0001) in the Stripe description or payment link name. Those payments record themselves.

## 4. Square

1. developer.squareup.com, sign in, open or create an application.
2. Credentials, Production, copy the access token.
3. Add a connection. Kind: Square. Paste the token.

## 5. UPS tracking

1. developer.ups.com, sign in with her UPS account, Create Application.
2. Add the Tracking product. Link her UPS shipping account.
3. Copy the Client ID and Client Secret.
4. Add a connection. Kind: UPS tracking. Client ID, account number, then the Client Secret.

Charges still come from the UPS Billing Center export on the UPS Shipping page.

## 6. Google Drive folders

1. Install Google Drive for desktop on the computer. Sign in to each Google account (it takes several).
2. In File Explorer, find the Drive folder that holds price sheets, POs or art, such as `G:\My Drive\FAB\Price Sheets`.
3. Add a connection. Kind: Synced folder. Paste the folder path. Say what is in it.
4. New and changed files show under New files. Spreadsheets import in one click.

## 7. Google Calendar

Nothing to connect. In-hands dates and contract billing days have an Add to Google Calendar link. It opens Google Calendar with the event filled in. She clicks Save.

## 8. Her PO sheet

In Google Sheets: File, Download, Microsoft Excel. Then Purchase Orders, Past purchase orders, Import your PO sheet. Or drop the file in a synced folder and import it from Connections.
