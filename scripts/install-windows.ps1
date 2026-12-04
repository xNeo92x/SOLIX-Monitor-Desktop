# Installs SOLIX Monitor for the current user (no administrator rights needed).
#
#   .\scripts\install-windows.ps1                                     # build from source
#   .\scripts\install-windows.ps1 .\solix-monitor-windows-x86_64.exe  # prebuilt binary
#
# The EXE ends up in %LOCALAPPDATA%\Programs\SOLIX Monitor and stays writable for
# the user, so the built-in updater can replace it.
param([string]$Source)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$Target = Join-Path $env:LOCALAPPDATA "Programs\SOLIX Monitor"

if (-not $Source) {
    Write-Host "Building release version ..."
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

Write-Host "Installed to $Exe"
