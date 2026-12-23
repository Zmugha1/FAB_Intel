# FAB Intel install on the office computer (the MS-01). Run once, as an administrator, with the
# owner present: she types her password, Lauren's password and the backup password herself.
# Nothing typed here is saved in a file or shown again.
#
#   powershell -ExecutionPolicy Bypass -File .\install-fab.ps1 -Package D:\FAB_Intel_Install -BackupFolder "G:\My Drive\FAB Intel Backups"
#
# The package folder (made by package-fab.ps1 on the builder's computer) holds the FAB Intel
# installer (.msi), the setup folder and the answers file.
#
#   -Package       The package folder.
#   -BackupFolder  Her own folder for backups, normally in her Google Drive.
#   -Port          The office network port. Default 8443.
#   -SkipModels    Do not pull the local AI models (if already pulled).
param(
    [Parameter(Mandatory = $true)][string]$Package,
    [Parameter(Mandatory = $true)][string]$BackupFolder,
    [int]$Port = 8443,
    [switch]$SkipModels
)
$ErrorActionPreference = "Stop"
$results = New-Object System.Collections.ArrayList
$home_dir = "C:\FAB Intel"

function Step([string]$text) { Write-Host ""; Write-Host "== $text" -ForegroundColor Cyan }
function Note([string]$step, [bool]$ok, [string]$detail) {
    [void]$results.Add([pscustomobject]@{ Step = $step; Result = $(if ($ok) { "Done" } else { "To do" }); Detail = $detail })
    if ($ok) { Write-Host "  Done: $detail" -ForegroundColor Green } else { Write-Host "  To do: $detail" -ForegroundColor Yellow }
}
function Plain([Security.SecureString]$secure) {
    $ptr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)
    try { [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr) } finally { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr) }
}
function AskTwice([string]$what, [int]$min) {
    while ($true) {
        $first = Plain (Read-Host "$what" -AsSecureString)
        $second = Plain (Read-Host "$what again" -AsSecureString)
        if ($first -ne $second) { Write-Host "They do not match. Again." -ForegroundColor Yellow; continue }
        if ($first.Length -lt $min) { Write-Host "Use $min characters or more." -ForegroundColor Yellow; continue }
        return $first
    }
}
# The app is a windowed program, so it is run through .NET to wait for it, read what it says and
# hand it a password on standard input without a file.
function App([string[]]$arguments, [string]$stdin = "") {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $script:exe
    $info.Arguments = ($arguments | ForEach-Object { '"' + ($_ -replace '"', '\"') + '"' }) -join " "
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.RedirectStandardInput = $true
    $info.CreateNoWindow = $true
    $process = [System.Diagnostics.Process]::Start($info)
    if ($stdin) { $process.StandardInput.WriteLine($stdin) }
    $process.StandardInput.Close()
    $out = $process.StandardOutput.ReadToEnd() + $process.StandardError.ReadToEnd()
    $process.WaitForExit()
    return @{ ok = ($process.ExitCode -eq 0); text = $out.Trim() }
}

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Host "Run PowerShell as administrator, then run this again." -ForegroundColor Red
    exit 1
}

Step "1. Install the app"
$msi = Get-ChildItem -Path $Package -Filter "*.msi" | Select-Object -First 1
if (-not $msi) { Write-Host "No .msi in $Package." -ForegroundColor Red; exit 1 }
Start-Process msiexec.exe -ArgumentList "/i `"$($msi.FullName)`" /qn" -Wait
$script:exe = Join-Path $env:ProgramFiles "FAB Intel\fab-intel.exe"
if (-not (Test-Path $script:exe)) { $script:exe = Join-Path $env:ProgramFiles "FAB Intel\FAB Intel.exe" }
Note "App" (Test-Path $script:exe) "FAB Intel installed at $script:exe"
if (-not (Test-Path $script:exe)) { exit 1 }

Step "2. Her setup and answers"
New-Item -ItemType Directory -Force -Path $home_dir | Out-Null
$setup = Join-Path $home_dir "setup"
if (Test-Path $setup) { Remove-Item -Recurse -Force $setup }
Copy-Item -Recurse (Join-Path $Package "setup") $setup
$r = App @("--setup", $setup); Note "Setup" ($r.ok -and $r.text -match "0 errors") $r.text
$answers = Get-ChildItem -Path $Package -Filter "*answers*.toml" | Select-Object -First 1
if ($answers) { $r = App @("--answers", $answers.FullName); Note "Answers" $r.ok $r.text } else { Note "Answers" $false "No answers file in the package." }

Step "3. People and passwords"
$owner = Read-Host "The owner's full name, as she signs in"
$r = App @("--add-user", $owner, "owner") (AskTwice "Password for $owner" 12); Note "Owner" $r.ok $r.text
$staff = Read-Host "Staff member's full name (Enter to skip)"
if ($staff) { $r = App @("--add-user", $staff, "staff") (AskTwice "Password for $staff" 12); Note "Staff" $r.ok $r.text }
$ownerTitle = Read-Host "The owner's title, as she signs (for example Owner)"
if (-not $ownerTitle) { $ownerTitle = "Owner" }
$r = App @("--org", $owner, $ownerTitle); Note "Owner title" $r.ok $r.text
if ($staff) {
    $staffTitle = Read-Host "$staff's job title (her own words)"
    if ($staffTitle) { $r = App @("--org", $staff, $staffTitle, "--reports-to", $owner); Note "Staff title" $r.ok $r.text }
}

Step "4. The AI and data governance policy, signed by the owner"
$policyFile = Join-Path $PSScriptRoot "FAB Intel AI and Data Governance Policy.html"
$r = App @("--policy-doc", $policyFile); Note "Policy written" $r.ok $r.text
Write-Host "Open this file in a browser and read it with the owner now: $policyFile"
Write-Host "It says what FAB Intel does with her data, who may do what, and what leaves this computer."
Write-Host "Press Enter when she agrees to sign."
[void](Read-Host)
$r = App @("--sign-policy", $owner, "--title", $ownerTitle); Note "Policy signed" $r.ok $r.text
$r = App @("--policy-doc", $policyFile); Note "Signed copy" $r.ok "$($r.text) Keep it with her agreement. $staff accepts the policy at her first sign-in."

Step "5. Backups"
Write-Host "The backup password opens every backup. Write it down and keep it away from this computer."
$r = App @("--backup-password") (AskTwice "Backup password" 12); Note "Backup password" $r.ok $r.text
if (-not (Test-Path $BackupFolder)) { New-Item -ItemType Directory -Force -Path $BackupFolder | Out-Null }
$r = App @("--backup", $BackupFolder); Note "First backup" $r.ok $r.text
$action = New-ScheduledTaskAction -Execute $script:exe -Argument "--backup `"$BackupFolder`""
$triggers = @((New-ScheduledTaskTrigger -Daily -At 12:30pm), (New-ScheduledTaskTrigger -Daily -At 6:30pm))
$settings = New-ScheduledTaskSettingsSet -StartWhenAvailable -DontStopOnIdleEnd
Register-ScheduledTask -TaskName "FAB Intel backup" -Action $action -Trigger $triggers -Settings $settings -User $env:USERNAME -RunLevel Limited -Force | Out-Null
Note "Backup schedule" $true "Twice a day, 12:30 and 6:30, to $BackupFolder. Runs while this Windows account is signed in."

Step "6. The office network"
$name = $env:COMPUTERNAME
$ip = (Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -notlike "127.*" -and $_.IPAddress -notlike "169.254.*" -and $_.PrefixOrigin -ne "WellKnown" } | Select-Object -First 1).IPAddress
$cert = Join-Path $home_dir "cert"
$r = App @("--make-cert", $cert, $name.ToLower(), $ip); Note "Certificate" $r.ok $r.text
Copy-Item (Join-Path $cert "cert.pem") (Join-Path $home_dir "FAB-Intel-office.crt") -Force
Get-NetFirewallRule -DisplayName "FAB Intel" -ErrorAction SilentlyContinue | Remove-NetFirewallRule
New-NetFirewallRule -DisplayName "FAB Intel" -Direction Inbound -Protocol TCP -LocalPort $Port -Profile Private,Domain -Action Allow | Out-Null
Note "Firewall" $true "Port $Port open to the office network only (Private and Domain)."
$serve = "--serve 0.0.0.0:$Port --cert `"$cert\cert.pem`" --key `"$cert\key.pem`""
$action = New-ScheduledTaskAction -Execute $script:exe -Argument $serve
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
$settings = New-ScheduledTaskSettingsSet -StartWhenAvailable -RestartCount 5 -RestartInterval (New-TimeSpan -Minutes 1) -ExecutionTimeLimit ([TimeSpan]::Zero)
Register-ScheduledTask -TaskName "FAB Intel server" -Action $action -Trigger $trigger -Settings $settings -User $env:USERNAME -RunLevel Limited -Force | Out-Null
Start-ScheduledTask -TaskName "FAB Intel server"
Start-Sleep -Seconds 5
$listening = Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue
Note "Server" ([bool]$listening) "https://$($name.ToLower()):$Port and https://${ip}:$Port. Starts when this Windows account signs in."

Step "7. Local AI"
if (-not (Get-Command ollama -ErrorAction SilentlyContinue)) {
    winget install --id Ollama.Ollama -e --accept-source-agreements --accept-package-agreements | Out-Null
    $env:Path = [Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [Environment]::GetEnvironmentVariable("Path", "User")
}
$ollama = [bool](Get-Command ollama -ErrorAction SilentlyContinue)
Note "Ollama" $ollama $(if ($ollama) { "Installed." } else { "Install Ollama from ollama.com, then run this again with -SkipModels left off." })
if ($ollama -and -not $SkipModels) {
    foreach ($model in @("llama3.1:8b", "qwen3-vl:8b")) {
        ollama pull $model
        Note "Model $model" ($LASTEXITCODE -eq 0) "Pulled."
    }
}

Step "Summary"
$results | Format-Table -AutoSize
Write-Host "Next, in FAB Intel (signed in as the owner): Connections, then Install checks. Each line says what is left." -ForegroundColor Cyan
Write-Host "The signed policy is in $policyFile. Print it or save it as a PDF for her records." -ForegroundColor Cyan
Write-Host "On each other computer: copy $home_dir\FAB-Intel-office.crt to it and run trust-fab.ps1, then open https://$($name.ToLower()):$Port" -ForegroundColor Cyan
