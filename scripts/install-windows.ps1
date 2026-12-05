# Installs SOLIX Monitor for the current user (no administrator rights needed).
#
#   irm https://raw.githubusercontent.com/xNeo92x/SOLIX-Monitor-Desktop/main/scripts/install-windows.ps1 | iex
#
#   .\scripts\install-windows.ps1                                     # download the latest release
#   .\scripts\install-windows.ps1 .\solix-monitor-windows-x86_64.exe  # use a prebuilt binary
#   .\scripts\install-windows.ps1 --build                             # build from source
#
# The EXE ends up in %LOCALAPPDATA%\Programs\SOLIX Monitor and stays writable for
# the user, so the built-in updater can replace it. Start menu and desktop
# shortcuts are created. Remove again with `solix-monitor.exe --uninstall`.
#
# No param() block on purpose: the script also has to work via `irm ... | iex`.

& {
    $ErrorActionPreference = "Stop"
    $ProgressPreference = "SilentlyContinue"   # makes Invoke-WebRequest much faster
    $Repo = "xNeo92x/SOLIX-Monitor-Desktop"
    $Asset = "solix-monitor-windows-x86_64.exe"
    $Arg = if ($args.Count -gt 0) { [string]$args[0] } else { "" }
    $Temp = $null

    try {
        if ($Arg -eq "--build") {
            $Root = Split-Path -Parent $PSScriptRoot
            Write-Host "Building release version ..."
            cargo build --release --manifest-path (Join-Path $Root "Cargo.toml") -p solix-monitor
            if ($LASTEXITCODE -ne 0) { throw "Build failed." }
            $Source = Join-Path $Root "target\release\solix-monitor.exe"
        } elseif ($Arg) {
            $Source = (Resolve-Path $Arg).Path
        } else {
            if (-not [Environment]::Is64BitOperatingSystem) { throw "Only 64-bit Windows is supported." }
            # Windows PowerShell 5.1 may default to TLS 1.0, which GitHub refuses.
            [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
            $Temp = Join-Path ([IO.Path]::GetTempPath()) ("solix-monitor-" + [Guid]::NewGuid())
            New-Item -ItemType Directory -Path $Temp | Out-Null
            $Base = "https://github.com/$Repo/releases/latest/download"
            Write-Host "Downloading the latest release from github.com/$Repo ..."
            $Source = Join-Path $Temp $Asset
            Invoke-WebRequest -UseBasicParsing -Uri "$Base/$Asset" -OutFile $Source
            $Sums = (Invoke-WebRequest -UseBasicParsing -Uri "$Base/SHA256SUMS.txt").Content
            if ($Sums -is [byte[]]) { $Sums = [Text.Encoding]::UTF8.GetString($Sums) }
            $Line = ($Sums -split "`n") | Where-Object { $_ -match "\s\*?$([regex]::Escape($Asset))\s*$" } | Select-Object -First 1
            if (-not $Line) { throw "No checksum for $Asset found." }
            $Expected = ($Line -split "\s+")[0].ToLower()
            $Actual = (Get-FileHash -Algorithm SHA256 -Path $Source).Hash.ToLower()
            if ($Expected -ne $Actual) { throw "Checksum mismatch - aborting." }
            Write-Host "Checksum OK"
        }

        # Same as `solix-monitor.exe --install`: copies the EXE and creates the shortcuts.
        $Process = Start-Process -FilePath $Source -ArgumentList "--install" -Wait -PassThru -NoNewWindow
        if ($Process.ExitCode -ne 0) { throw "Installation failed (exit code $($Process.ExitCode))." }
        $Installed = Join-Path $env:LOCALAPPDATA "Programs\SOLIX Monitor\solix-monitor.exe"
        if ((Test-Path $Installed) -and -not $env:SOLIX_NO_START) { Start-Process -FilePath $Installed }
    } catch {
        Write-Host "Error: $($_.Exception.Message)" -ForegroundColor Red
    } finally {
        if ($Temp) { Remove-Item -Recurse -Force $Temp -ErrorAction SilentlyContinue }
    }
} @args
