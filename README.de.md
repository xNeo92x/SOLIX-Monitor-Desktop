# SOLIX Monitor – Desktop (GPUI)

[English](README.md) · **Deutsch**

Schlanke, lokale Desktop-App für die **Anker SOLIX Solarbank 4 E5000 Pro** –
neu aufgebaut mit [GPUI](https://gpui.rs/), dem GPU-beschleunigten
UI-Framework von Zed. Läuft nativ unter **Linux** (Wayland & X11) und
**Windows**, liest die Live-Daten direkt per Modbus TCP aus dem Heimnetz und
benötigt weder Home Assistant noch einen Cloud-Login.

Dies ist die Nachfolgeversion von
[SOLIX-Monitor](https://github.com/xNeo92x/SOLIX-Monitor) (Tauri/WebView).
Die visuelle Struktur ist unverändert, die Oberfläche wird aber nicht mehr in
einer WebView, sondern direkt auf der GPU gezeichnet. Die Android-Version
liegt in [SOLIX-Monitor-Android](https://github.com/xNeo92x/SOLIX-Monitor-Android)
und verwendet dieselbe Oberfläche.

## Funktionen

- Live-Energiefluss für PV, Haus, Batterie und Netz mit animierten Flussrichtungen
- Akkustand, Lade-/Entladeleistung und Betriebszustand
- Netzbezug und Einspeisung getrennt dargestellt
- Erzeugung, Lade-/Entladeenergie, Kapazität und Firmware
- 60-Minuten-Leistungsverlauf (bleibt über Neustarts erhalten)
- Material-3-Oberfläche mit Hell-/Dunkel-/Systemmodus
- Layout passt sich der Fenstergröße an: Das Fenster öffnet so groß wie nötig
  (höchstens 88 % des Bildschirms), alle Karten passen ohne Scrollen hinein
- Kompakter, stets sichtbarer Widget-Modus (`--widget`)
- Automatische Aktualisierung und Wiederverbindung
- Demo-Modus zum Ausprobieren ohne Anlage
- Weihnachts-Theme vom 24. bis 26. Dezember (Lichterkette, Schneefall,
  verschneite Karten) – `SOLIX_SEASON=christmas` zeigt es jederzeit,
  `SOLIX_SEASON=off` schaltet es ab
- Deutsch und Englisch – automatisch nach Systemsprache (andere Sprachen → Englisch)
- **Eingebauter Updater**: gleicht die GitHub-Releases dieses Repositorys ab,
  lädt neue Versionen herunter, prüft die SHA-256-Prüfsumme und ersetzt die
  Programmdatei – danach genügt ein Klick auf „Neu starten“
- Rein lesender Zugriff: Die App schreibt keine Register

## Installation

**Schnellinstallation** (empfohlen) – eine Zeile lädt das neueste Release von
GitHub, prüft die SHA-256-Prüfsumme, installiert und startet es:

Linux (Terminal):

```bash
curl -fsSL https://raw.githubusercontent.com/xNeo92x/SOLIX-Monitor-Desktop/main/scripts/install-linux.sh | bash
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/xNeo92x/SOLIX-Monitor-Desktop/main/scripts/install-windows.ps1 | iex
```

**Manuelle Installation**: fertige Programmdateien gibt es unter **Releases**:

| System  | Datei                               |
| ------- | ----------------------------------- |
| Linux   | `solix-monitor-linux-x86_64`        |
| Windows | `solix-monitor-windows-x86_64.exe`  |

Heruntergeladene Datei starten und **Einstellungen → Installation →
Installieren** wählen oder einmal mit `--install` aufrufen:

```bash
chmod +x solix-monitor-linux-x86_64
./solix-monitor-linux-x86_64 --install
```

```powershell
.\solix-monitor-windows-x86_64.exe --install
```

In beiden Fällen landet das Programm hier:

| System  | Programmdatei                                         | Verknüpfungen                                     |
| ------- | ----------------------------------------------------- | ------------------------------------------------- |
| Linux   | `~/.local/bin/solix-monitor`                          | Anwendungsmenü-Eintrag und Symbol (`solix-monitor.desktop`) |
| Windows | `%LOCALAPPDATA%\Programs\SOLIX Monitor\solix-monitor.exe` | Startmenü (inkl. Widget) und Desktop           |

Es sind keine Administratorrechte nötig, und der Ordner bleibt beschreibbar,
damit der Updater die Datei ersetzen kann. Zum Anheften an die Fensterleiste
mit der rechten Maustaste auf das laufende Fenster in der Leiste klicken und
*Anheften* wählen. `--uninstall` entfernt Programm, Symbole und Verknüpfungen
wieder (Einstellungen bleiben). Die Skripte unter `scripts/` nehmen auch eine
lokale Datei an oder bauen mit `--build` aus dem Quellcode.

Einstellungen der bisherigen Tauri-Version werden automatisch übernommen
(gleicher Konfigurationsordner `de.solix-monitor.desktop`).

## Solarbank vorbereiten

1. In der Anker-App die Solarbank öffnen.
2. **Einstellungen → Steuerung durch Drittanbieter → Modbus TCP** aktivieren.
3. Die dort angezeigte lokale IP-Adresse notieren.
4. In SOLIX Monitor die IP eintragen. Standardwerte: Port `502`, Geräte-ID `1`.

Eine DHCP-Reservierung im Router verhindert, dass sich die IP später ändert.

## Updates

Beim Start (abschaltbar in den Einstellungen) und auf Knopfdruck fragt die
App `https://api.github.com/repos/xNeo92x/SOLIX-Monitor-Desktop/releases/latest`
ab und vergleicht den Tag mit der installierten Version. Ist ein neueres
Release vorhanden, erscheint oberhalb des Energieflusses ein Hinweis mit
**Versionshinweise** und **Jetzt installieren**. Der Download wird gegen
`SHA256SUMS.txt` aus demselben Release geprüft; erst dann wird die laufende
Datei ersetzt (unter Windows über die bewährte Umbenennungsmethode von
`self-replace`).

Ein neues Release entsteht automatisch, sobald ein Tag `vX.Y.Z` gepusht wird,
der zur Version in `Cargo.toml` passt:

```bash
# Version in Cargo.toml anheben, committen, dann:
git tag v0.3.4
git push origin v0.3.4
```

Der Workflow `.github/workflows/build.yml` baut Linux- und Windows-Dateien,
erzeugt `SHA256SUMS.txt` und veröffentlicht das Release.

Ohne Oberfläche geht das auch im Terminal:

```bash
solix-monitor --update
```

Mit `SOLIX_DISABLE_UPDATES=1` lässt sich die Update-Prüfung komplett
abschalten (z. B. für Paketmanager-Installationen).

## Sprache

Beim Start übernimmt die App die Sprache des Betriebssystems: Deutsch bei
einem deutschen Gebietsschema (`de`, `de-AT`, `de_CH` …), sonst Englisch.
Zum Testen lässt sich die Sprache mit `SOLIX_LANG=de` bzw. `SOLIX_LANG=en`
festlegen.

## Entwicklung

Voraussetzungen:

- Rust stable (≥ 1.95)
- Linux: Vulkan-fähiger Grafiktreiber sowie die Entwicklungspakete für
  Wayland, X11/xkbcommon, Fontconfig und FreeType
- Windows: Microsoft C++ Build Tools

Auf CachyOS/Arch Linux:

```bash
sudo pacman -S --needed base-devel vulkan-icd-loader wayland libxkbcommon-x11 fontconfig freetype2
```

Auf Debian/Ubuntu:

```bash
sudo apt install pkg-config clang libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libvulkan-dev libfontconfig-dev libfreetype-dev libx11-xcb-dev libxcb1-dev libasound2-dev
```

Starten und testen:

```bash
cargo run                 # Desktop-App
cargo run -- --widget     # direkt im Widget-Modus
cargo test -p solix-core  # Modbus-, Format-, Verlaufs- und Updater-Tests
cargo build --release     # optimierte Programmdatei unter target/release/
```

### Aufbau

```text
crates/solix-core   Modbus-TCP-Client, Registerdekodierung, Einstellungen,
                    Verlauf, Formatierung, Sprachen, GitHub-Release-Abgleich (ohne UI)
crates/solix-ui     GPUI-Oberfläche (Layout, Energiefluss, Diagramm, Dialog),
                    plattformneutral über das Trait `Host`
app                 Desktop-Einstieg: Fenster, Widget-Modus, Self-Update
```

`solix-core` und `solix-ui` werden von der Android-App per Git-Abhängigkeit
eingebunden, damit beide Plattformen identisch aussehen.

GPUI wird als Zed-Snapshot `gpui-pre 0.3.12` zusammen mit der
Komponentenbibliothek `gpui-kit 0.9.1` verwendet. Die Versionen sind exakt
festgelegt, weil `gpui-mobile` (Android) auf genau diesem Stand aufsetzt.

### Bekannte Unterschiede zur Tauri-Version

- Kein Tray-Symbol: GPUI bietet derzeit keine Tray-API. Der Widget-Modus
  ersetzt das schnelle „Nebenbei-Anzeigen“.
- Unter Wayland entscheidet der Compositor, ob das Widget-Fenster wirklich
  über anderen Fenstern bleibt.

## Datenschutz und Sicherheit

Die Anwendung kommuniziert mit der in den Einstellungen angegebenen Adresse
im lokalen Netz und – nur für die Update-Prüfung – mit `api.github.com` bzw.
`github.com`. Es gibt keine Telemetrie, Werbung oder Cloud-Anmeldung.
Gespeichert werden nur Verbindungseinstellungen und lokale Diagrammwerte;
keine Anker-Zugangsdaten. Der Modbus-Client implementiert nur Lesefunktionen
(`FC03`/`FC04`).

## Unterstützte Geräte

Die enthaltene Registerbelegung ist gezielt für die **Solarbank 4 E5000 Pro**
erstellt und gegen Version 1.5.0 der offiziellen Anker-Integration geprüft.
Andere SOLIX-Modelle können abweichende Register verwenden und werden deshalb
absichtlich nicht als kompatibel ausgewiesen.

## Lizenz

MIT. Hinweise zur verwendeten Registerreferenz stehen in
`THIRD_PARTY_NOTICES.md`.
