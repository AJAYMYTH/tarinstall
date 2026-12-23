<p align="center">
  <img src="assets/logo.png" alt="tarinstall logo" width="150">
</p>

<h1 align="center">tarinstall</h1>

<p align="center">
  A lightweight multi-format application installer for Fedora Linux.
</p>


A lightweight, interactive multi-format application installer for Fedora Linux and KDE Plasma.

Install downloaded Linux applications, create launchers and desktop shortcuts, and manage versioned portable releases from one terminal command. Native RPM packages are delegated to DNF rather than extracted manually.

## Supported formats

| Format | Backend | Portable revision history |
| --- | --- | --- |
| `.tar.gz`, `.tgz` | TAR | Yes |
| `.tar.xz`, `.txz` | TAR | Yes |
| `.tar.bz2`, `.tbz2`, `.tbz` | TAR | Yes |
| `.tar` | TAR | Yes |
| `.zip` | ZIP | Yes |
| `.AppImage` | Portable binary | Yes |
| `.rpm` | Fedora DNF | No; use DNF |

## Requirements

- Fedora Linux (target platform), Bash, Python 3 and sudo.
- DNF and RPM for native packages.
- KDE Plasma and a configured XDG Desktop folder for desktop shortcuts.
- AppImages may require FUSE or other runtime dependencies provided by their publishers.

No third-party Python packages are required.

## Install the CLI

Download the `tarinstall` file from the repository or release, inspect it and then install it:

```bash
sudo dnf install python3 sudo
sudo install -o root -g root -m 755 ./tarinstall /usr/local/bin/tarinstall
tarinstall --version
```

Run the CLI as your normal desktop user. It asks for confirmation and invokes sudo internally for system-wide operations.

## Quick start

```bash
tarinstall inspect ./application.tar.gz
tarinstall install ./application.tar.gz --id myapp --name "My Application"
myapp
tarinstall list
```

Other formats:
```bash
tarinstall install ./application.zip
tarinstall install ./application.AppImage
tarinstall install ./application.rpm
```

If executable detection is ambiguous, inspect the archive and provide the exact archive-relative path:

```bash
tarinstall install ./application.tar.xz --id myapp --exe app/bin/myapp --icon app/icon.png
```

### Portable application management

```bash
tarinstall update myapp ./application-new.tar.xz
tarinstall reinstall myapp ./application-new.tar.xz
tarinstall history myapp
tarinstall rollback myapp
tarinstall rollback myapp REVISION_ID
tarinstall shortcut myapp
tarinstall shortcut myapp --remove
tarinstall uninstall myapp
```

`--no-desktop` disables the application menu and the desktop shortcut by default. `--no-shortcut` disables only the desktop shortcut. `--shortcut` explicitly enables it, and `--desktop` enables the menu entry. Options on portable updates are inherited unless overridden.

### Native RPM management

```bash
tarinstall inspect ./application.rpm
tarinstall install ./application.rpm
tarinstall update package-name ./application-new.rpm
tarinstall rpm-remove package-name
```

The RPM's own package name is used. DNF manages the package, dependencies and transaction policy; `tarinstall list` lists only portable apps. Native RPM history, downgrade and repository reinstall operations belong to DNF. RPM desktop shortcut creation is attempted when the package installs exactly one eligible desktop entry. Native package scriptlets may run with root privileges.

## Installation layout

```text
/opt/tarinstall/
  apps/<app-id>/
    current -> releases/<revision>
    releases/<revision>/
      payload/
      launch
      metadata.json
/usr/local/bin/<app-id> -> /opt/tarinstall/apps/<app-id>/current/launch
/usr/local/share/applications/tarinstall-<app-id>.desktop
<XDG Desktop>/tarinstall-<app-id>.desktop
```

The current release is selected using a symbolic link. Retained releases enable portable rollback. Removing a portable application deletes its managed releases and launchers but does not intentionally remove its personal application settings. Retained releases consume disk space.

## Safety and limitations

- Install only archives and RPMs from publishers you trust. SHA-256 checks detect archive changes between preview and installation but do not authenticate a publisher.
- Portable archive extraction rejects traversal, unsafe links, duplicate paths and special files, restricts member count and unpacked size, and strips setuid/setgid permissions. ZIP symbolic links and encrypted entries are rejected.
- The CLI never automatically executes portable archive installer scripts. Installed applications themselves are executable code.
- Native RPM installation executes DNF transactions and may run package scripts; security depends on the package and the configured package-manager policies.
- Precompiled Linux applications only; source builds, Debian packages, Windows installers and automatic dependency resolution for portable apps are not supported.
- AppImage uses a generic icon without running the image to extract embedded assets. Some packages require additional runtime libraries.
- KDE must be configured for Folder View to show desktop shortcuts. KDE may ask whether a new launcher is trusted.
- This is an early release, not a security audit or a guarantee of compatibility with every package. Tests use isolated temporary directories. A real Fedora DNF transaction and physical KDE desktop rendering remain to be verified.

## Development

```bash
bash -n tarinstall
python3 -m unittest discover -s tests -v
```

The test suite runs against an isolated, non-privileged copy of the script. It does not change system paths, install real RPMs or execute AppImage fixtures.

See [CHANGELOG.md](CHANGELOG.md), [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).
