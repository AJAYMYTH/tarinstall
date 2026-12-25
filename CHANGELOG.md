# Changelog

## 1.2.2

- Add the native Rust desktop GUI for installing, inspecting, and managing packages on Fedora KDE.
- Build and attach the Linux x86-64 GUI binary and its checksum to tagged GitHub releases.

## 1.2.1

- Prepare the initial public repository documentation and isolated test suite.
- Normalize validated relative TAR symlink destinations before creating links, preventing unexpected interpretation of redundant path components.
- Add CI for shell syntax and regression tests.

## 1.2

- Add native RPM operations via DNF.
- Add ZIP and AppImage handling, uncompressed TAR and additional TAR aliases.
- Preserve portable version management and desktop shortcuts.

## 1.1

- Create executable KDE desktop shortcuts in the user's XDG Desktop directory.
- Sync shortcuts on update, rollback and uninstall.
- Support manual shortcut creation and removal.

## 1.0

- Initial versioned TAR installer with executable and icon detection, safe extraction, preview and confirmation, registry, rollback and removal.
