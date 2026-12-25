# tarinstall GUI

Native Rust desktop frontend for tarinstall, using eframe/egui with the Glow renderer. No embedded web browser, Electron or separate service is needed.

## Design

- Dark, compact application dashboard
- Install, inspect, update and reinstall from a file path or KDE file picker
- Native drag and drop
- Search installed portable applications
- Revision history, rollback, launch and desktop-shortcut management
- Native RPM installation and removal through the existing DNF backend
- Background processes for CLI queries and file picker; UI remains responsive
- User-visible command status messages

The GUI uses the existing tarinstall command and registry instead of reimplementing package installation. All operations that may change system files are handed to Konsole using structured arguments, never shell string interpolation. The CLI retains its safety checks and asks for confirmation before sudo. Close the terminal after a transaction to refresh the app list. Native RPMs are not listed in the portable registry.

## Requirements

Run on Fedora KDE Plasma as a normal user. Install the existing tarinstall CLI v1.2.1 or later at /usr/local/bin/tarinstall first.

On Fedora:

```bash
sudo dnf install rust cargo gcc pkgconf-pkg-config mesa-libGL-devel libxkbcommon-devel wayland-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel konsole kdialog
```

The first build needs access to crates.io and may take several minutes. The lockfile pins the dependencies used by local builds and CI.

## Build, test and run

From the main tarinstall repository:

```bash
cargo test --locked --manifest-path gui/Cargo.toml
cargo run --locked --release --manifest-path gui/Cargo.toml
```

## Install to the KDE menu

```bash
bash gui/install-gui.sh
```

Launch from the app menu, or:

```bash
tarinstall-gui
```

Remove only the GUI:

```bash
bash gui/uninstall-gui.sh
```

## User guide

1. Open Install package. Browse for a downloaded file, paste its path or drag it into the window.
2. Select Inspect file to check the format and contents.
3. Choose optional name, ID, executable and icon settings for portable archives. Click Continue in Konsole to review the CLI preview and accept or cancel.
4. When done, close Konsole. Open Installed apps to search for installed portable packages.
5. Select View details for history, update, reinstall, rollback, shortcut management and removal.
6. Use Native RPM removal with the exact package name for an RPM. Native package dependencies and scriptlets are managed by DNF.

## Compatibility and preview notes

The GUI CI workflow runs the backend tests and builds the release binary. Verify the GUI on Fedora KDE before distributing binaries.

Supported formats match the current CLI: TAR variants, ZIP, AppImage, RPM. The nonstandard .imageapp alias is not advertised because it is not present in the inspected upstream CLI. Native RPM reinstalls and history remain DNF operations, not portable rollback.

The app uses KDE's kdialog and Konsole; if kdialog is missing, use the file path field. All archive validation and privilege escalation remain in the CLI. Install only trusted packages. Do not run the GUI under sudo.
