# Run once on each office computer that opens FAB Intel in a browser (Lauren's, Mary Jane's). It
# trusts the office computer's certificate for this Windows user only, so the browser opens
# FAB Intel without a warning.
#
#   powershell -ExecutionPolicy Bypass -File .\trust-fab.ps1 -Cert .\FAB-Intel-office.crt
param([Parameter(Mandatory = $true)][string]$Cert)
$ErrorActionPreference = "Stop"
Import-Certificate -FilePath $Cert -CertStoreLocation Cert:\CurrentUser\Root | Out-Null
Write-Host "Trusted. Open the FAB Intel address you were given in Edge or Chrome." -ForegroundColor Green
