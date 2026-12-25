#!/bin/bash
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
if (( EUID == 0 )); then
    echo "Run this script as your normal user, not root."
    exit 1
fi

if [[ ! -x /usr/local/bin/tarinstall ]]; then
    echo "Install the tarinstall CLI first (/usr/local/bin/tarinstall)."
    exit 1
fi

for cmd in cargo sudo konsole kdialog; do
    if ! command -v "$cmd" >/dev/null; then
        echo "Missing dependency: $cmd. See gui/README.md."
        exit 1
    fi
done

# Build without sudo; installation is the only privileged step.
cargo build --locked --release --manifest-path "$ROOT/Cargo.toml" --target-dir "$ROOT/target"

echo "Install tarinstall-gui into /usr/local/bin and your KDE application menu?"
read -r -p "Continue? [y/N] " answer
[[ "${answer,,}" == y || "${answer,,}" == yes ]] || { echo "Cancelled."; exit 0; }

sudo install -D -o root -g root -m 755 "$ROOT/target/release/tarinstall-gui" /usr/local/bin/tarinstall-gui
sudo install -D -o root -g root -m 644 "$ROOT/assets/logo.png" /usr/local/share/pixmaps/tarinstall-gui.png
sudo install -D -o root -g root -m 644 "$ROOT/tarinstall-gui.desktop" /usr/local/share/applications/tarinstall-gui.desktop
echo "GUI installed. Launch from the KDE menu or run: tarinstall-gui"
