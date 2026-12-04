# Installiert SOLIX Monitor für den aktuellen Benutzer (ohne Administratorrechte).
#
#   .\scripts\install-windows.ps1                                     # baut aus dem Quellcode
#   .\scripts\install-windows.ps1 .\solix-monitor-windows-x86_64.exe  # fertige Datei
#
# Die EXE liegt danach in %LOCALAPPDATA%\Programs\SOLIX Monitor und ist für den
# Benutzer beschreibbar – dadurch kann der eingebaute Updater sie selbst ersetzen.
param([string]$Source)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$Target = Join-Path $env:LOCALAPPDATA "Programs\SOLIX Monitor"

if (-not $Source) {
    Write-Host "Baue Release-Version ..."
    cargo build --release --manifest-path (Join-Path $Root "Cargo.toml") -p solix-monitor
    $Source = Join-Path $Root "target\release\solix-monitor.exe"
}

New-Item -ItemType Directory -Force -Path $Target | Out-Null
$Exe = Join-Path $Target "solix-monitor.exe"
Copy-Item -Force $Source $Exe

$Shell = New-Object -ComObject WScript.Shell
$StartMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$Link = $Shell.CreateShortcut((Join-Path $StartMenu "SOLIX Monitor.lnk"))
$Link.TargetPath = $Exe
$Link.WorkingDirectory = $Target
$Link.Save()

$Widget = $Shell.CreateShortcut((Join-Path $StartMenu "SOLIX Monitor (Widget).lnk"))
$Widget.TargetPath = $Exe
$Widget.Arguments = "--widget"
$Widget.WorkingDirectory = $Target
$Widget.Save()

Write-Host "Installiert nach $Exe"
