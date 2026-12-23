# FAB Intel on the Dr. Data Hub

The Hub is the app. This folder is the client repo part of it (Build Rules 2.1 and 2.2): FAB Intel's name and icon, its own pages and commands, and how its setup is built. No Hub code is copied or edited here.

## 1. What is here

| Path | What it is |
|---|---|
| `hub.lock` | The Hub release this app is built on: repo, commit, version. |
| `.hub/` | The Hub at that commit, checked out by the script. Not committed. |
| `src-tauri/` | The FAB Intel binary. `main.rs` starts the Hub with FAB's extension. |
| `src-tauri/src/pricing.rs` | FAB's pricing rules: the owner's margin floor and approval line, holds, alerts, discount flag and sales tax by destination. Her numbers, nothing invented. They price every quote on the Hub's Quotes page through the pricing hook, and power the Quote check page. |
| `src/` | `main.tsx` mounts the Hub screens with FAB's pages. `QuoteCheck.tsx` is the Quote check page. |
| `src-tauri/src/connect.rs` and friends | Her connected apps (ADR-10): `mail.rs` (Titan, Gmail), `payments.rs` (Stripe, Square), `ups.rs` (tracking), `folders.rs` (synced Drive folders, past POs), `net.rs` (https calls). Setup steps for each are in `CONNECTIONS.md`. |
| `INSTALL.md`, `scripts/install-fab.ps1`, `scripts/package-fab.ps1`, `scripts/trust-fab.ps1` | Installing on the office computer as the office server: package, install, trust on other computers, restore. |
| `src/help.ts`, `src/Guide.tsx` | How this page works under every page title, and the How to use FAB Intel page. |
| `pack/extensions.toml` | FAB's part and page, copied into the setup before it compiles. |
| `scripts/fab-hub.ps1` | Builds the setup from the answers file and opens the app. |

## 2. How the setup is built

The owner's STZ answers live in one answers file, the My FAB Intel page. It is client data and stays on the owner's machine, never in this repo. The script runs the pinned Hub's compiler on it:

```
hub-validate stz-answers <setup> --answers <file> --scope <file> --pack pack
```

That fills Sheets A, B and C from the file, compiles, and validates. Answers marked decide later or learn from logs stay open and do not block. Run it again whenever answers change.

## 3. Run it on Windows

```
cd C:\Users\zumah\Documents\FAB_Intel
git fetch origin
git switch step-hub-0.19-client-shell
git pull --ff-only origin step-hub-0.19-client-shell
cd hub-client
powershell -ExecutionPolicy Bypass -File .\scripts\fab-hub.ps1 -Answers <path>\fab_intel_answers.toml -Scope <path>\fab_scope.toml -Fresh
```

The dev app opens in testing mode: choose Owner or Staff on the sign-in screen, no passwords. The installer never sets testing mode; passwords come back before go-live. Then open Quotes: add a contact, build a quote, pick where it ships, send it for approval. FAB's rules hold it or pass it to the owner with the reasoning and the sales tax. Quote check is still there as a quick calculator.

## 4. Zones

Set by Zubia on November 24, 2026, and recorded in the answers file:

| Task | Zone |
|---|---|
| Sales, onboarding, quotes, invoices, ordering | Inside |
| Artwork and product research | Oscillating |
| Staff role (being onboarded) | Above, moving Inside as they improve |

Inside tasks get a candidate agent. Oscillating tasks get none until they settle.

## 5. Known limits

1. Onboarding uses the Hub's one template, electrical (Hub DEBT-079).
2. The open answers are printed by the script, not yet shown in the app (Hub DEBT-080).
3. No synthetic example of FAB's answers yet. Tests use synthetic lines only.
4. Connections sync when the owner opens the Morning Brief or presses Sync, not in the background.
6. The server and backups run while the owner's Windows account is signed in on the office computer.
5. ESP product search (ASI SmartLink) is not built. It waits on her decision about ASI's fee.
