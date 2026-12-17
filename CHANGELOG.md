# Changelog

All notable user-facing changes to Dabbler are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow the policy in
[docs/specs/RELEASES_AND_VERSIONING.md](docs/specs/RELEASES_AND_VERSIONING.md).

Agents: add an entry under `## [Unreleased]` in the same commit as every user-facing change.
`scripts/bump-version.py` moves these entries into a versioned section when a release is cut,
and the release workflow publishes that section as the GitHub release notes.

## [Unreleased]

### Added
- Windows: the installer and portable ZIP now include a `licenses` folder with Dabbler's MIT license, third-party notices, the Microsoft Windows App SDK and WebView2 license terms, and FFmpeg's LGPL/GPL texts. The installer shows a license agreement page before installing.

### Fixed
- `THIRD_PARTY_LICENSES.md` now lists the Windows App SDK as proprietary Microsoft terms (it said MIT), and the BtbN FFmpeg builds as LGPL-3.0-or-later (it said LGPL-2.1).

## [0.1.0] - 2026-12-17

First public release.

### Added
- YouTube downloads as MP4 (1080p / 720p / 480p) or MP3 (192 kbps), including playlists with collision-free file names.
- Instagram Reels, Posts and Carousels, with authenticated media via browser cookies (Firefox by default) or a Netscape `cookies.txt` file.
- Native apps for macOS (SwiftUI, Apple Silicon), Windows (WinUI 3, x64 installer and portable ZIP) and Linux (GTK4 AppImage, x86_64), sharing one Rust core.
- Bundled `yt-dlp`, `ffmpeg`/`ffprobe` and `deno`, so nothing else needs to be installed; `yt-dlp` updates itself with checksum verification.
- Download queue with cancellation, progress, history, and a collapsible Downloads sidebar.

[Unreleased]: https://github.com/moeMohammad/dabbler/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/moeMohammad/dabbler/releases/tag/v0.1.0
