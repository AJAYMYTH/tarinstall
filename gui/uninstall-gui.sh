#!/bin/bash
set -euo pipefail
echo "Remove tarinstall-gui only? The CLI, packages and registry will be preserved."
read -r -p "Continue? [y/N] " answer
[[ "${answer,,}" == y || "${answer,,}" == yes ]] || { echo "Cancelled."; exit 0; }
sudo rm -f -- /usr/local/bin/tarinstall-gui \
  /usr/local/share/pixmaps/tarinstall-gui.png \
  /usr/local/share/applications/tarinstall-gui.desktop
echo "GUI removed."
