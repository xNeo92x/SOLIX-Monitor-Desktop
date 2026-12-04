#!/usr/bin/env bash
# Installs SOLIX Monitor for the current user (no root required).
#
#   ./scripts/install-linux.sh                                # build from source
#   ./scripts/install-linux.sh ./solix-monitor-linux-x86_64   # prebuilt binary
#
# The binary ends up in ~/.local/bin and stays writable for the user, so the
# built-in updater can replace it.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"

if [[ $# -ge 1 ]]; then
  SOURCE="$1"
else
  echo "▸ Building release version …"
  cargo build --release --manifest-path "$ROOT/Cargo.toml" -p solix-monitor
  SOURCE="$ROOT/target/release/solix-monitor"
fi

install -Dm755 "$SOURCE" "$BIN_DIR/solix-monitor"
install -Dm644 "$ROOT/app/icons/512x512.png" "$DATA_DIR/icons/hicolor/512x512/apps/solix-monitor.png"
install -Dm644 "$ROOT/app/icons/128x128.png" "$DATA_DIR/icons/hicolor/128x128/apps/solix-monitor.png"
install -Dm644 /dev/stdin "$DATA_DIR/applications/solix-monitor.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=SOLIX Monitor
Comment=Live data from the Anker SOLIX Solarbank 4 E5000 Pro
Comment[de]=Live-Daten der Anker SOLIX Solarbank 4 E5000 Pro
Exec=$BIN_DIR/solix-monitor
Icon=solix-monitor
Terminal=false
Categories=Utility;Monitor;
StartupWMClass=solix-monitor
Actions=Widget;

[Desktop Action Widget]
Name=Start as widget
Name[de]=Als Widget starten
Exec=$BIN_DIR/solix-monitor --widget
EOF

command -v update-desktop-database >/dev/null && update-desktop-database "$DATA_DIR/applications" || true
echo "✔ Installed to $BIN_DIR/solix-monitor"
