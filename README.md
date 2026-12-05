# SOLIX Monitor – Desktop (GPUI)

**English** · [Deutsch](README.de.md)

A lean, local desktop app for the **Anker SOLIX Solarbank 4 E5000 Pro** –
rebuilt with [GPUI](https://gpui.rs/), the GPU-accelerated UI framework from
Zed. It runs natively on **Linux** (Wayland & X11) and **Windows**, reads live
data directly from your home network via Modbus TCP and needs neither Home
Assistant nor a cloud login.

This is the successor of
[SOLIX-Monitor](https://github.com/xNeo92x/SOLIX-Monitor) (Tauri/WebView).
The visual structure is unchanged, but the interface is now drawn directly on
the GPU instead of inside a WebView. The Android version lives in
[SOLIX-Monitor-Android](https://github.com/xNeo92x/SOLIX-Monitor-Android)
and uses the same interface.

## Features

- Live energy flow for PV, home, battery and grid with animated flow directions
- Battery level, charge/discharge power and operating state
- Grid import and export shown separately
- Generation, charged/discharged energy, capacity and firmware
- 60-minute power history (kept across restarts)
- Material 3 interface with light, dark and system theme
- Layout adapts to the window size: the window opens as large as needed
  (up to 88 % of the screen) and all cards fit without scrolling
- Compact, always-on-top widget mode (`--widget`)
- Automatic refresh and reconnect
- Demo mode to try it out without a system
- Christmas theme from 24 to 26 December (string of lights, falling snow,
  snow-capped cards) – `SOLIX_SEASON=christmas` shows it any time,
  `SOLIX_SEASON=off` turns it off
- English and German – picked automatically from the system language (other
  languages fall back to English)
- **Built-in updater**: compares the GitHub releases of this repository,
  downloads new versions, verifies the SHA-256 checksum and replaces the
  executable – afterwards a click on “Restart” is all it takes
- Read-only access: the app never writes registers

## Installation

**Quick install** (recommended) – one line downloads the latest release from
GitHub, verifies its SHA-256 checksum, installs it and starts it:

Linux (terminal):

```bash
curl -fsSL https://raw.githubusercontent.com/xNeo92x/SOLIX-Monitor-Desktop/main/scripts/install-linux.sh | bash
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/xNeo92x/SOLIX-Monitor-Desktop/main/scripts/install-windows.ps1 | iex
```

**Manual install**: prebuilt binaries are available under **Releases**:

| System  | File                                |
| ------- | ----------------------------------- |
| Linux   | `solix-monitor-linux-x86_64`        |
| Windows | `solix-monitor-windows-x86_64.exe`  |

Start the downloaded file and click **Settings → Installation → Install**, or
run it once with `--install`:

```bash
chmod +x solix-monitor-linux-x86_64
./solix-monitor-linux-x86_64 --install
```

```powershell
.\solix-monitor-windows-x86_64.exe --install
```

Either way the program ends up here:

| System  | Program file                                          | Shortcuts                                         |
| ------- | ----------------------------------------------------- | ------------------------------------------------- |
| Linux   | `~/.local/bin/solix-monitor`                          | application menu entry and icon (`solix-monitor.desktop`) |
| Windows | `%LOCALAPPDATA%\Programs\SOLIX Monitor\solix-monitor.exe` | start menu (incl. widget) and desktop          |

No administrator rights are needed, and the folder stays writable so the
updater can replace the file. To pin SOLIX Monitor to the taskbar, right-click
the running window's taskbar entry and choose *Pin*. `--uninstall` removes
program, icons and shortcuts again (settings are kept). The scripts in
`scripts/` also accept a local file or `--build` to build from source.

Settings from the previous Tauri version are picked up automatically (same
configuration folder `de.solix-monitor.desktop`).

## Preparing the Solarbank

1. Open the Solarbank in the Anker app.
2. Enable **Settings → Third-party control → Modbus TCP**.
3. Note the local IP address shown there.
4. Enter the IP in SOLIX Monitor. Defaults: port `502`, device ID `1`.

A DHCP reservation in your router prevents the IP from changing later.

## Updates

At startup (can be turned off in the settings) and on demand, the app queries
`https://api.github.com/repos/xNeo92x/SOLIX-Monitor-Desktop/releases/latest`
and compares the tag with the installed version. If a newer release exists, a
banner with **Release notes** and **Install now** appears above the energy
flow. The download is checked against `SHA256SUMS.txt` from the same release;
only then is the running file replaced (on Windows using the proven rename
approach of `self-replace`).

A new release is created automatically as soon as a tag `vX.Y.Z` matching the
version in `Cargo.toml` is pushed:

```bash
# bump the version in Cargo.toml, commit, then:
git tag v0.3.2
git push origin v0.3.2
```

The workflow `.github/workflows/build.yml` builds the Linux and Windows
binaries, creates `SHA256SUMS.txt` and publishes the release.

This also works without a window, in the terminal:

```bash
solix-monitor --update
```

`SOLIX_DISABLE_UPDATES=1` turns the update check off completely (e.g. for
package manager installations).

## Language

At startup the app uses the language of the operating system: German for a
German locale (`de`, `de-AT`, `de_CH` …), English otherwise. For testing, the
language can be forced with `SOLIX_LANG=en` or `SOLIX_LANG=de`.

## Development

Requirements:

- Rust stable (≥ 1.95)
- Linux: a Vulkan-capable graphics driver plus the development packages for
  Wayland, X11/xkbcommon, Fontconfig and FreeType
- Windows: Microsoft C++ Build Tools

On CachyOS/Arch Linux:

```bash
sudo pacman -S --needed base-devel vulkan-icd-loader wayland libxkbcommon-x11 fontconfig freetype2
```

On Debian/Ubuntu:

```bash
sudo apt install pkg-config clang libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libvulkan-dev libfontconfig-dev libfreetype-dev libx11-xcb-dev libxcb1-dev libasound2-dev
```

Run and test:

```bash
cargo run                 # desktop app
cargo run -- --widget     # start directly in widget mode
cargo test -p solix-core  # Modbus, formatting, history, language and updater tests
cargo build --release     # optimized binary in target/release/
```

### Structure

```text
crates/solix-core   Modbus TCP client, register decoding, settings, history,
                    formatting, languages, GitHub release check (no UI)
crates/solix-ui     GPUI interface (layout, energy flow, chart, dialog),
                    platform-neutral via the `Host` trait
app                 Desktop entry point: windows, widget mode, self-update
```

`solix-core` and `solix-ui` are pulled into the Android app as Git
dependencies so both platforms look identical.

GPUI is used as the Zed snapshot `gpui-pre 0.3.12` together with the component
library `gpui-kit 0.9.1`. The versions are pinned exactly because
`gpui-mobile` (Android) builds on precisely this state.

### Known differences from the Tauri version

- No tray icon: GPUI currently has no tray API. The widget mode replaces the
  quick “keep an eye on it” use case.
- On Wayland the compositor decides whether the widget window really stays
  above other windows.

## Privacy and security

The application talks to the address configured in the settings on your local
network and – only for the update check – to `api.github.com` and
`github.com`. There is no telemetry, advertising or cloud login. Only
connection settings and local chart values are stored; no Anker credentials.
The Modbus client implements read functions only (`FC03`/`FC04`).

## Supported devices

The included register map was created specifically for the **Solarbank 4
E5000 Pro** and checked against version 1.5.0 of the official Anker
integration. Other SOLIX models may use different registers and are therefore
deliberately not listed as compatible.

## License

MIT. Notes on the register reference used are in `THIRD_PARTY_NOTICES.md`.
