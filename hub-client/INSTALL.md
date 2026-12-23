# Installing FAB Intel on the office computer

The office computer (the MS-01) runs FAB Intel as the office server. The owner and staff open it in a browser on their own computers. Everything stays on the office computer and in her own backup folder.

## 1. On the builder's computer: make the package

```
cd C:\Users\zumah\Documents\FAB_Intel\hub-client
powershell -ExecutionPolicy Bypass -File .\scripts\package-fab.ps1 -Answers <her answers file> -Scope <her scope file> -Out D:\FAB_Intel_Install
```

The package folder holds the installer (.msi), her setup, her answers file, `install-fab.ps1`, `trust-fab.ps1` and `CONNECTIONS.md`. It is client data. Keep it on the USB drive and delete it after install.

## 2. On the office computer: before you start

1. Windows 11 Pro, signed in to the owner's Windows account. Set it to stay signed in (the screen can lock): FAB Intel and the backups run while that account is signed in.
2. Google Drive for desktop installed and signed in to her Google accounts. Make a folder `FAB Intel Backups` in her Drive.
3. Wired network, a fixed address for the office computer on the router if possible.
4. The owner is there: she types every password herself.

## 3. Run the install

PowerShell as administrator:

```
powershell -ExecutionPolicy Bypass -File D:\FAB_Intel_Install\install-fab.ps1 -Package D:\FAB_Intel_Install -BackupFolder "G:\My Drive\FAB Intel Backups"
```

| Step | What happens |
|---|---|
| 1. App | Installs FAB Intel. |
| 2. Setup and answers | Loads her setup; My FAB Intel comes loaded with her answers. |
| 3. People | She types her name and password, then Lauren's, and each title. Lauren reports to her on the org chart. |
| 4. AI and data policy | The policy is written to `FAB Intel AI and Data Governance Policy.html` in the install folder. She reads it with you, then signs with her name and title. The signed copy is written to the same file. Lauren accepts it at her first sign-in. |
| 5. Backups | She sets the backup password (written down, kept away from the computer). First backup runs; then twice a day. |
| 6. Office network | Makes the office certificate, opens the port to the office network only, starts the server with Windows sign-in. |
| 7. Local AI | Installs Ollama and pulls llama3.1:8b and qwen3-vl:8b. |

The summary lists each step as Done or To do.

## 4. On each other computer (hers, Lauren's)

Copy `C:\FAB Intel\FAB-Intel-office.crt` and `trust-fab.ps1` to it, then:

```
powershell -ExecutionPolicy Bypass -File .\trust-fab.ps1 -Cert .\FAB-Intel-office.crt
```

Open the address the install printed, for example `https://<computer name>:8443`, and bookmark it.

## 5. In FAB Intel, signed in as the owner

Open Connections. Install checks lists what is left: OpenAI key, Titan, Gmail, Stripe, Square, UPS, Drive folders, PO sheet, letterheads, job costs and vendors, backups. `CONNECTIONS.md` has her steps for each app.

## 6. Restore on a new computer

Install FAB Intel, close it, then:

```
"C:\Program Files\FAB Intel\FAB Intel.exe" --restore "G:\My Drive\FAB Intel Backups\backup-....hubbak"
```

Type the backup password. The databases, saved passwords and setup come back. Then run step 6 of the install again for the network.

## 7. Each month, and each quarter

Each month, with her, open Managed intelligence telemetry. Read Needs attention, do what each line says, enter the month's OpenAI bill and her confirmed hours saved, and copy the monthly report. It holds counts only.

Each quarter, prove the latest backup opens, on her computer, with her typing the backup password:

```
"C:\Program Files\FAB Intel\FAB Intel.exe" --verify-backup "G:\My Drive\FAB Intel Backups\backup-....hubbak"
```

It opens the file, counts what it holds, and writes nothing. The backup never leaves her computer.

## 8. Lost backup password

She opens Backups (Set up) and sets a new one. A fresh backup is made with it straight away. Backups made before keep the old password and leave the folder as new ones come in.
