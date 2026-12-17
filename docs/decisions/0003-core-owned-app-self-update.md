# 0003: Core-Owned App Self-Update from GitHub Releases

- **Status**: Accepted
- **Date**: 2026-12-17
- **Related Docs**: [APP_UPDATES.md](../specs/APP_UPDATES.md), [RELEASES_AND_VERSIONING.md](../specs/RELEASES_AND_VERSIONING.md), [FFI_CONTRACT.md](../specs/FFI_CONTRACT.md), [ADR-0001](0001-native-uis-and-rust-core.md)

## Context
Dabbler ships through GitHub Releases as a macOS arm64 DMG, a Windows x64 Inno Setup installer and portable ZIP, and a Linux x86_64 AppImage. Users had to notice new releases themselves and download the binary by hand. The owner wants the app to announce new versions and install them in one click.

Constraints:
- Releases are **not code-signed** on Windows (owner decision) or notarized on macOS.
- Domain logic must stay in `downloader-core` (AGENTS.md).
- Subprocesses must never go through a shell.
- The release pipeline already publishes a `SHA256SUMS` asset.

## Decision
Implement one updater in `crates/downloader-core/src/app_update/`, exposed through `DownloaderService` and UniFFI:
- It reads `/releases/latest` on GitHub, which only returns stable releases.
- It picks the platform asset by the release naming convention.
- It verifies the download against `SHA256SUMS` and its advertised size.
- It installs per platform:
  - **macOS**: `hdiutil` + `ditto` into a sibling folder, then same-volume rename swaps of the `.app`.
  - **Windows**: a detached silent run of the existing Inno installer with `/update=1`; a new `[Run]` entry relaunches the app.
  - **Linux**: an atomic rename over `$APPIMAGE`.

Each native UI only renders the pushed `AppUpdateState` (banner plus a settings group), quits, and relaunches when the core returns a path. Builds that can't replace themselves (portable ZIP, package-managed or source builds, translocated or read-only apps) are notify-only and link to the release page.

## Alternatives Considered
1. **Sparkle (macOS), WinSparkle or Velopack (Windows), AppImageUpdate (Linux)**: mature, but they are three different frameworks with three feed formats. Sparkle 2 and WinSparkle require EdDSA-signed appcasts, which means managing a signing key in CI. Velopack would replace the Inno installer and its install layout. AppImageUpdate needs zsync files and embedded update information. The behaviour would differ per OS, which goes against the shared-core rule in ADR-0001.
2. **Notify-only (open the release page)**: trivial, but doesn't meet the "install without re-downloading by hand" requirement. It is kept as the fallback for builds that can't self-update.
3. **MSIX / App Installer on Windows**: automatic updates require a signed package, which the owner has declined.

## Consequences
- One tested state machine, including an end-to-end HTTP test, drives identical UX on all three platforms.
- Integrity rests on HTTPS from GitHub plus `SHA256SUMS`. That is the same trust as a manual download, not cryptographic publisher signing. If signing is ever adopted, add signature verification in `app_update` before install.
- **Release asset names and `SHA256SUMS` are now an API** consumed by shipped apps. Renaming assets or dropping `SHA256SUMS` breaks updates for every installed copy (see [RELEASES_AND_VERSIONING.md](../specs/RELEASES_AND_VERSIONING.md) §7).
- Unauthenticated GitHub API calls are limited to 60 per hour per IP. Checks run at launch (after 8 s) and every 12 h, and background failures are silent.
