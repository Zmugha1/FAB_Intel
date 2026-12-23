# FAB Intel session log

## 2026-10-26, v0.1.0, branch feature/loyalty-qr
Shipped: loyalty QR app (join, card, staff confirm and redeem, admin venues, QR poster, guest list export),
AI Transformation Roadmap computed from records, ROI page, Knowledge Wiki, version footer,
Decision Intel demo for bars on sample data.
Checks: 16 unit tests pass. Type check, lint and build clean. No server names in the browser bundle.
Migration applied on local Postgres with Supabase default grants simulated. RLS: owner sees only their venue,
admin sees all, anon sees nothing, staff_pin_hash not readable by signed in users.
Pending: Supabase project, Netlify site and env, first venue. See RUNBOOK. Open items in TECH_DEBT.

## 2026-10-27 v0.1.1
Tomato favicon (public/favicon.svg) linked from index.html. Version bumped to 0.1.1.
Sign-in: real error text shown, and an Email me a sign-in link button (magic link, existing users only).

## 2026-11-24 hub-client 0.2.0, branch hub-client
FAB Intel rebuilt on the Dr. Data Hub (Build Rules 2.1, 2.2) in hub-client/. The Hub is pinned in
hub.lock (0.17.2). The setup is compiled by the Hub's STZ compiler from the owner's answers file
(hub-validate stz-answers), which stays on her machine, never in this repo. Zones: sales, onboarding,
quotes, invoices, ordering Inside; artwork and research Oscillating; staff role Above.
Client part ext.pricing: Quote check with her 25% floor, 35% approval line, holds, alerts, discount
flag and tax by destination. Hub steps R31b to R31d merged for it (decide later, recompile fix,
first person, client builds without Hub screens).
Checks: 9 client Rust tests, tsc and vite build in hub-client, release build compiles. Root: 16 unit
tests, tsc -b, lint and build clean. Root lint ignores hub-client.
Pending: Zubia's test on Windows. The desktop branch (0.1.1) is the earlier app and is left as is.

## 2026-12-02 hub-client 0.3.0, branch hub-quotes
Pinned to Hub 0.18.0 (R32a Quotes). FAB's pricing rules now price every quote on the Hub's Quotes
page through the pricing hook: quote fields for ship-to, inventory, artwork, shipping, setup and a
pre-authorized exception; the hook holds or passes the quote with reasoning, alerts and sales tax.
The signed scope adds the quotes part to 1.3 Quotes. Her setup rebuilt from the answers file:
quotes on, 0 errors.
Checks: 11 client Rust tests, tsc and vite build in hub-client.

## 2026-12-22 hub-client, branch step-fab-connectors
Pinned to Hub 0.18.0+r35p (R35p: ctx.record_payment, owner only, audited).
Connections (ext.connect, agreement modules 1.11 and 1.12), owner only: email (Titan, Gmail) read
over IMAP and sent over SMTP, mail filed on the job that names its invoice, quote or PO number;
Stripe and Square payments read with read-only keys, recorded on the named invoice by themselves,
the rest wait on Card Payments; UPS tracking on deliveries; synced Drive folders with one-click
spreadsheet import; past POs from her PO sheet; Add to Google Calendar on in-hands dates and
contract billing days. Morning Brief syncs on open (every 15 minutes at most) and lists payments
to place, mail not on a job, new files and any connection that failed. ADR-10.
Checks: 66 client Rust tests (17 new), 35 screen tests (7 new), tsc and vite build in hub-client.
Clean install of her setup: 29 of 29 connection checks and 11 of 11 payment checks pass, including
a real Hub invoice turned paid from a Card Payments record and no password or key in plain text
in the data folder. Live mail, Stripe, Square and UPS calls are tested with stand-in servers only;
her own accounts are tested at install.

## Next build, after Zubia's dev test (logged 2026-12-22)
Built together with the installer and the governance diagram once the dev test passes.
1. Help on every page. Each FAB page and each Hub page in her menu gets tool tips that say what
   the page is for, what to do first, and what each button does, so she and Lauren can learn it
   alone. Onboarding for Lauren uses them: a first-day path through the pages she works on.
2. The MS-01 runs as the office server. Lauren signs in to it with her own staff login; staff
   rules apply (no client or vendor list downloads, no connections, mail or card payments).
   To confirm with MJ: Lauren at the MS-01 itself, or from her own computer on the office network.
3. Backups. Every file and database on the MS-01 backed up on a schedule to her own storage
   folder (the Google Drive folder synced on the machine), encrypted, with the last copies kept
   and a restore that is tested. A failed backup shows on the Morning Brief.
4. Install day checks. The installer walks the 11 install steps (policy, passwords, OpenAI key,
   Titan, Gmail app passwords, Stripe restricted keys, Square, UPS, Drive folders, PO sheet and
   letterheads, job cost and vendor imports) and checks each one passed before it says done.
5. My FAB Intel loads itself. The setup script and the installer load her answers file into the
   app every time they build the setup (a Hub admin step, --answers <file>), so the page always
   shows her answers and open decisions. Today the page reads the app database only, and -Fresh
   empties it, so it shows "No answers here yet" until Load answers file is pressed.
6. Decided 2026-12-22: the app serves the office network from the MS-01. Lauren and MJ sign in
   from their own computers in a browser. The installer sets the address, the firewall rule and
   an https certificate for the office network, and starts the app with Windows.
7. Approved 2026-12-22: a "How to use FAB Intel" page under Set up, for MJ and Lauren (staff see
   their version). Sections: what it is; a job from start to finish (contacts, presentations,
   quotes, invoices, POs, production, job cost); every day (Morning Brief, Mail, Card Payments);
   who sees what (owner and staff table); where AI is used; her three databases and how each grows
   (business records, knowledge, audit log) and that all three plus the install key are backed up;
   what to do when something goes wrong. Lauren's cost visibility follows her Nov 23 answer;
   confirm with MJ before install (agreement 7.2 said costs hidden).
8. The How to use page also explains how FAB Intel covers what commonsku does: the page for each
   commonsku feature (CRM, presentations, quotes, sales orders, POs, decoration, artwork, invoices,
   payments, production board, job cost, commissions, shipping, vendors, mail, dashboards), and
   what is not built yet (ESP search, PromoStandards inventory and order status, client quote page
   with open tracking, web shops, QuickBooks) and why.
9. Wording left from the Hub's generic screens, to make hers: Knowledge Wiki example ("how we price
   a two-bedroom apartment") becomes a promo example; Private Assistant example ("quote PRT-3")
   becomes one her documents can answer, and the page says it answers from Documents and the
   Wiki, not from quotes; the footer shows "FAB Intel" and its version, not Config, DEV and Hub.
Done 2026-12-22: module numbers removed from the menu and page headings; "Every Hub build" menu
section renamed "Tools".

## 2026-12-23 hub-client, branch step-fab-connectors: build log items 1 to 9 done
Pinned to Hub 0.18.0+r35q (AES-256-GCM secrets, re-sealed on open; --answers; sealed backups with
--backup-password, --backup, --restore; --make-cert; page help; product footer; neutral examples).
Built: How this page works under every page title (src/help.ts); How to use FAB Intel page with the
databases, commonsku and Lauren's first day (staff see their version); Production steps the owner
edits on the page (her answers had no steps question); Morning Brief warns when backups stop;
install checks on Connections; footer shows FAB Intel and its version; dev script loads her answers;
INSTALL.md with install-fab.ps1 (MS-01 as office server: setup, answers, people, policy, backups
twice a day, certificate, firewall, server at sign-in, Ollama and models), trust-fab.ps1 and
package-fab.ps1.
Found and fixed: Hub stored secrets with XOR, not encryption. Now AES-256-GCM.
Checks: 68 Rust tests, 40 screen tests, tsc and vite build. Hub 864 Rust tests and 218 screen tests
(only the known Linux-only dev_reset test fails). Clean install of her setup through every admin
step, served over https with the office certificate: 13 of 13 checks, including her 122 answers
loaded, testing mode off, staff limits, backup file unreadable; restore with a wrong password
refused and with the right one bringing back her answers, users and setup.
Not tested here: the PowerShell scripts and the .msi run only on Windows. First run is the dev test.

## 2026-12-23 hub-client, branch step-fab-connectors: backups page, signed policy, telemetry
Pinned to Hub 0.18.0+r35r (telemetry page with client lines and daily history; the governance
policy written from the setup, signed by the owner with name and title and accepted by staff at
sign-in; org chart; ctx.report_health, ctx.backup_now, ctx.set_backup_password; --org,
--policy-doc, --verify-backup).
Built: Backups page under Set up (every run, Back up now, lost password reset with a fresh backup,
older backups marked); connections report health to telemetry and are forgotten when removed;
ten data routes declared for the policy and its diagram; install step 4 writes the policy, she
reads and signs it with her title, the signed copy is written beside the install; titles for her
and Lauren, Lauren reporting to her; Managed intelligence telemetry in Set up; How to use FAB Intel
adds backups, the policy and telemetry; INSTALL.md adds the monthly review, the quarterly
--verify-backup on her computer, and the lost password steps.

## 2026-12-23 hub-client: pinned to Hub release hub-v0.20.0
Hub main carries the whole series as R36 (0.20.0, tag hub-v0.20.0, 01db2a5). hub.lock moves from
the branch commit to the tagged release. Rust 69, screens 43, clean install of her setup over https
26 of 26 and 13 of 13 again.
