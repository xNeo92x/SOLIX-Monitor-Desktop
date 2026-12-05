#!/usr/bin/env bash
# Installs SOLIX Monitor for the current user (no root required).
#
#   ./scripts/install-linux.sh                                # build from source
#   ./scripts/install-linux.sh ./solix-monitor-linux-x86_64   # prebuilt binary
#
# Equivalent to running `solix-monitor --install`: the binary is copied to
# ~/.local/bin (writable, so the built-in updater can replace it), icons and
# an application menu entry are created. Remove with `solix-monitor --uninstall`.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ $# -ge 1 ]]; then
  SOURCE="$1"
else
  echo "▸ Building release version …"
  cargo build --release --manifest-path "$ROOT/Cargo.toml" -p solix-monitor
  SOURCE="$ROOT/target/release/solix-monitor"
fi

chmod +x "$SOURCE"
exec "$SOURCE" --install
