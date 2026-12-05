#!/usr/bin/env bash
# Installs SOLIX Monitor for the current user (no root required).
#
#   curl -fsSL https://raw.githubusercontent.com/xNeo92x/SOLIX-Monitor-Desktop/main/scripts/install-linux.sh | bash
#
#   ./scripts/install-linux.sh                                # download the latest release
#   ./scripts/install-linux.sh ./solix-monitor-linux-x86_64   # use a prebuilt binary
#   ./scripts/install-linux.sh --build                        # build from source
#
# Equivalent to running `solix-monitor --install`: the binary is copied to
# ~/.local/bin (writable, so the built-in updater can replace it), icons and
# an application menu entry are created. Remove with `solix-monitor --uninstall`.
set -euo pipefail

REPO="xNeo92x/SOLIX-Monitor-Desktop"
ASSET="solix-monitor-linux-x86_64"

fail() { echo "✘ $*" >&2; exit 1; }

TMP=""
cleanup() { [[ -n "$TMP" ]] && rm -rf "$TMP"; }
trap cleanup EXIT

case "${1:-}" in
  --build)
    ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
    echo "▸ Building release version …"
    cargo build --release --manifest-path "$ROOT/Cargo.toml" -p solix-monitor
    SOURCE="$ROOT/target/release/solix-monitor"
    ;;
  "")
    [[ "$(uname -m)" == "x86_64" ]] || fail "Only x86_64 is provided as a prebuilt binary (found $(uname -m)). Build from source instead."
    if command -v curl >/dev/null; then
      fetch() { curl -fSL --progress-bar -o "$2" "$1"; }
    elif command -v wget >/dev/null; then
      fetch() { wget -q --show-progress -O "$2" "$1"; }
    else
      fail "curl or wget is required."
    fi
    TMP="$(mktemp -d)"
    BASE="https://github.com/$REPO/releases/latest/download"
    echo "▸ Downloading the latest release from github.com/$REPO …"
    fetch "$BASE/$ASSET" "$TMP/$ASSET" || fail "Download failed."
    fetch "$BASE/SHA256SUMS.txt" "$TMP/SHA256SUMS.txt" || fail "Checksum download failed."
    (cd "$TMP" && grep " $ASSET\$" SHA256SUMS.txt | sha256sum -c --quiet -) || fail "Checksum mismatch – aborting."
    echo "▸ Checksum OK"
    SOURCE="$TMP/$ASSET"
    ;;
  *)
    SOURCE="$1"
    ;;
esac

chmod +x "$SOURCE"
"$SOURCE" --install

# Start the installed copy right away when a graphical session is available
# (set SOLIX_NO_START=1 to skip).
INSTALLED="${XDG_BIN_HOME:-$HOME/.local/bin}/solix-monitor"
if [[ -z "${SOLIX_NO_START:-}" && -n "${WAYLAND_DISPLAY:-}${DISPLAY:-}" && -x "$INSTALLED" ]]; then
  nohup "$INSTALLED" >/dev/null 2>&1 &
  disown || true
fi
