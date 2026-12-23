Initial preview release of tarinstall, a multi-format installer for Fedora KDE Plasma.

- TAR (eight extensions), ZIP, AppImage and native RPM support.
- Portable application registry, versioned updates, reinstall, rollback and removal.
- KDE desktop shortcuts and menu entries, icon detection for supported archives.
- Archive validation, SHA-256 change detection and interactive privilege confirmation.

Isolated tests cover the portable lifecycle, malformed archives, symlinks and native command routing. Actual Fedora DNF transactions and visual KDE integration still require a smoke test. Only install trusted applications.
