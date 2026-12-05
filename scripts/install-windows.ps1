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

if (-not $Source) {
    Write-Host "Building release version ..."
    cargo build --release --manifest-path (Join-Path $Root "Cargo.toml") -p solix-monitor
    $Source = Join-Path $Root "target\release\solix-monitor.exe"
}

# Same as `solix-monitor.exe --install`: copies the EXE, creates start menu and
# desktop shortcuts. Remove again with `solix-monitor.exe --uninstall`.
$Process = Start-Process -FilePath $Source -ArgumentList "--install" -Wait -PassThru -NoNewWindow
exit $Process.ExitCode
