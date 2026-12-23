# Publishing checklist (repository owner)

Suggested name: `tarinstall`

Description: A lightweight multi-format application installer for Fedora KDE, with portable rollback and desktop integration.

Suggested topics: fedora, kde-plasma, linux, cli, package-manager, appimage, rpm, bash, python, tar

## Before publishing

- Review the source, tests and limitations in README.
- Choose and approve a license. An MIT template is provided, but it is not an active license. If you choose MIT, fill in the copyright holder and year and rename it to `LICENSE`. Alternatively, replace it with your preferred license.
- Verify actual DNF installation and KDE shortcuts on a Fedora machine using trusted packages.
- If the Fedora smoke test is not completed, describe the initial release as a preview.

## Create the repository

From the extracted project directory:

```bash
git init -b main
git add .
git commit -m "Initial release of tarinstall"
gh auth status
gh repo create tarinstall --public --source=. --remote=origin --push
```

This creates a public repository under your authenticated GitHub account. If a repository with this name already exists, stop and inspect it before pushing. To create a private repository instead, use `--private`.

If your GitHub CLI is not installed or authenticated, set it up first or create an empty repository in GitHub's web interface and add its remote.

## Release

After reviewing tests and confirming the version:

```bash
git tag -a v1.2.1 -m "tarinstall v1.2.1"
git push origin v1.2.1
sha256sum tarinstall > tarinstall.sha256
gh release create v1.2.1 tarinstall tarinstall.sha256 --title "tarinstall v1.2.1 (preview)" --notes-file RELEASE_NOTES.md --prerelease
```

The checksum detects changes to the released bytes; it is not a digital signature.
