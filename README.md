# Dabbler

A fast, privacy-respecting, **truly native desktop downloader** for **YouTube** and **Instagram** on **macOS**, **Windows**, and **Linux** — powered by a shared **Rust core** and managed `yt-dlp`, `ffmpeg`, and `deno` sidecar binaries (zero Python installation required for end users).

## Key Features (v1)

- **YouTube Downloads**:
  - Video (MP4) with selectable target resolution (`1080p`, `720p`, `480p`) and best-audio merging.
  - Audio extraction (`MP3` at `192 kbps`).
  - Full YouTube JS challenge support via managed `deno` runtime + `yt-dlp` EJS components.
- **Instagram Downloads**:
  - Reels, Posts, Carousels, and cookie-authenticated media saved as `<uploader>_<id>.<ext>`.
  - Your own saved collections, all at once: paste the collection's link with cookies from your logged-in browser. Includes photos and carousel slides, and skips posts already in the save folder.
- **Collision-Free Playlists & Duplicate Filenames**:
  - Preserves every item in playlists with repeated titles and never overwrites existing files on disk (`same.mp4`, `same1.mp4`, `same2.mp4`), isolating in-progress temporary files in an ephemeral staging folder.
- **Cross-Platform Browser Cookies**:
  - One-click **Firefox cookies** checkbox in the primary UI (most reliable cross-OS path) plus 1-click **Use Firefox Cookies & Retry** error recovery.
  - Full cross-platform browser discovery engine (Chrome, Chromium, Brave, Edge, Opera, Vivaldi, Firefox, Safari on macOS, plus Linux Snap/Flatpak profile detection) and legacy Netscape `cookies.txt` fallback in the inline `Advanced cookies` disclosure.
  - Actionable, OS-aware error hints for locked Chromium cookie databases, Windows DPAPI failures, and macOS Safari Full Disk Access.
- **Truly Native Desktop Experience (Quiet Workbench)**:
  - **Clean, Focused Layout with Collapsible `Downloads` Sidebar** (`700–720 × 600` default): logo-free minimal header (conditional `Updating…` / `Tools Issue` only), flat luminance-stepped Light & Dark surfaces (zero gradients, zero glows, zero card-in-card clutter), centered Capture Area with authentic monochrome YouTube/Instagram vector glyphs, inline segmented Format & Resolution controls and drag-and-drop URL capture, matte primary CTA, minimal Transfer Status with flat `4pt` progress bar and tabular metrics, quiet flat monospace Activity Log, and a **collapsible native `Downloads` sidebar** (`All · Active · History`, collapsed by default, toggled via header button or `Cmd+Shift+D` / `Ctrl+Shift+D`).
  - **macOS**: Native SwiftUI + AppKit (`apps/macos`), native `.navigationTitle("Dabbler")` unified toolbar, collapsible trailing sidebar, native folder picker, Dock progress, Reveal in Finder, `NSApp.appearance` Light/Dark/System sync (release builds are currently **unsigned** — see [Installing on macOS](#installing-on-macos)).
  - **Windows**: Native WinUI 3 + C# (.NET 8/9) (`apps/windows`), Fluent Design 2 / Mica, native `SplitView` right sidebar, flat `Light`/`Dark`/`HighContrast` theme dictionaries, native folder picker, Taskbar progress, Reveal in Explorer, unpackaged self-contained build.
  - **Linux**: Native pure-GTK4 (`>= 4.14`) DE-adaptive + Blueprint in Rust (`apps/linux`), zero Libadwaita dependency — auto-detects GNOME (CSD header bar), KDE Plasma (native KWin SSD titlebar + Breeze-GTK surfaces + live Plasma accent), XFCE/Cinnamon/MATE (SSD + system GTK4 theme), and tiling WMs (borderless compact chrome), with responsive inline/overlay sidebar, XDG Desktop Portals, Reveal in Files, and an AppImage.
  - Multi-item download queue, instant job cancellation with clean temp cleanup, Light/Dark/System appearance, and a `yt-dlp` sidecar that updates itself daily.

## Downloads & Releases

Every `v*` tag (e.g. `v0.1.0`, or `v0.1.0-rc.1` for a pre-release) runs `.github/workflows/release.yml`, which builds all platforms and publishes a [GitHub Release](https://github.com/moeMohammad/dabbler/releases) with:

| Platform | Asset |
|---|---|
| Windows x64 (installer) | `Dabbler-<version>-x64.exe` |
| Windows x64 (portable) | `Dabbler-<version>-x64.zip` |
| macOS Apple Silicon | `Dabbler-<version>-arm64.dmg` |
| Linux x86_64 | `Dabbler-<version>-x86_64.AppImage` |
| Checksums | `SHA256SUMS` |

Once installed, Dabbler keeps itself current. It checks this page for new stable releases, shows a banner when one is out, and **Update → Restart to update** downloads, checksum-verifies and installs it in place. This covers the macOS app, the Windows installer and the Linux AppImage; the portable ZIP gets a link instead. See [docs/specs/APP_UPDATES.md](docs/specs/APP_UPDATES.md).

To cut a release, run `python3 scripts/bump-version.py patch|minor|major` (updates every version-bearing file and `CHANGELOG.md`), commit and push to `main`, wait for CI on `main` to pass, then `git tag v<version> && git push origin v<version>`. Don't rely on a green PR alone: PRs don't build installers unless they touch packaging files. The release workflow fails if the tag doesn't match the repo version. The full policy (which changes bump what, release candidates, hotfixes) is in [docs/specs/RELEASES_AND_VERSIONING.md](docs/specs/RELEASES_AND_VERSIONING.md).

## Installing on macOS

Dabbler's macOS builds are **not yet signed with an Apple Developer ID or notarized** (they are only ad-hoc signed), so Gatekeeper will block the first launch of the downloaded `.dmg` with a message such as *"Apple could not verify 'Dabbler' is free of malware"* or *"'Dabbler' is damaged and can't be opened"*. To open it:

1. Open the `.dmg` and drag **Dabbler** into **Applications**.
2. Try to open Dabbler once, then dismiss the warning.
3. Open **System Settings → Privacy & Security**, scroll down to the message about Dabbler, and click **Open Anyway** (then confirm with your password or Touch ID).

If macOS instead reports that the app is *damaged*, remove the download quarantine flag from Terminal and launch it again:

```bash
xattr -dr com.apple.quarantine /Applications/Dabbler.app
```

Only do this for builds downloaded from this repository's [GitHub Releases](https://github.com/moeMohammad/dabbler/releases) — verify the file against the published `SHA256SUMS` first. You can also build and install from source with `./scripts/install-macos.sh`. The installer verifies that the signed Deno binary can run JavaScript before replacing the installed app. The Windows installer is likewise unsigned, so SmartScreen may show *"Windows protected your PC"*; choose **More info → Run anyway**.

## Repository Structure

```text
dabbler/
├── AGENTS.md                           # Agent engineering handbook & living-docs mandate
├── CLAUDE.md                           # Claude Code instructions
├── README.md                           # Project overview (this file)
├── LICENSE                             # MIT License (Dabbler source code)
├── CHANGELOG.md                        # User-facing change log (release notes source)
├── THIRD_PARTY_LICENSES.md             # Sidecar & dependency license notices
├── IMPLEMENTATION.md                   # Phased implementation roadmap (Phases 0–7)
├── TODO.md                             # Open tasks by platform
├── Cargo.toml                          # Rust workspace root (downloader-core, downloader-ffi, linux app)
├── rust-toolchain.toml                 # Pinned stable Rust toolchain
├── docs/
│   ├── ARCHITECTURE.md                 # Master system architecture & invariants
│   ├── decisions/                      # Architecture Decision Records (ADRs)
│   │   ├── README.md
│   │   ├── 0001-native-uis-and-rust-core.md
│   │   ├── 0002-pure-gtk4-de-adaptive-linux-ui.md
│   │   ├── 0003-core-owned-app-self-update.md
│   │   └── 0004-yt-dlp-plugin-for-instagram-collections.md
│   ├── specs/                          # Core technical specifications
│   │   ├── DOWNLOAD_ENGINE.md
│   │   ├── COOKIES_AND_AUTH.md
│   │   ├── SIDECAR_BINARIES.md
│   │   ├── SETTINGS_AND_STORAGE.md
│   │   ├── FFI_CONTRACT.md
│   │   ├── UI_UX_SPEC.md
│   │   ├── APP_UPDATES.md
│   │   └── RELEASES_AND_VERSIONING.md
│   └── platforms/                      # Per-platform architecture & project structure
│       ├── MACOS.md
│       ├── WINDOWS.md
│       └── LINUX.md
├── crates/
│   ├── downloader-core/                # Shared Rust domain & orchestration engine
│   ├── downloader-ffi/                 # UniFFI wrapper crate for Swift (macOS) & C# (Windows)
│   └── downloader-bindgen/             # Swift binding generator (build tool, not shipped)
├── apps/
│   ├── macos/                          # SwiftUI + AppKit app (SwiftPM / Xcode)
│   ├── windows/                        # WinUI 3 + C# (.NET 8/9) app
│   └── linux/                          # Pure-GTK4 DE-adaptive + Blueprint Rust app
├── scripts/                            # Sidecar fetch, UniFFI binding gen, version bump, and packaging scripts
└── .github/
    └── workflows/                      # CI/CD pipelines for core and all 3 platforms
```

## Documentation Map

### Governance & Roadmap
- [AGENTS.md](AGENTS.md) — Engineering guardrails and mandatory living-documentation workflow.
- [CLAUDE.md](CLAUDE.md) — Claude Code entrypoint enforcing documentation synchronization.
- [IMPLEMENTATION.md](IMPLEMENTATION.md) — Complete phased implementation plan and migration checklist from the legacy Python prototype.
- [TODO.md](TODO.md) — Open tasks and implementation prompts by platform.
- [CHANGELOG.md](CHANGELOG.md) — User-facing changes per release (Keep a Changelog).
- [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) — Attribution and license compliance notices for `yt-dlp`, `ffmpeg`/`ffprobe`, `deno`, and Rust/UI dependencies.

### Architecture & Decisions
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — System topology, workspace layout, data flow, concurrency, and error taxonomy.
- [docs/decisions/README.md](docs/decisions/README.md) — ADR index and template.
- [docs/decisions/0001-native-uis-and-rust-core.md](docs/decisions/0001-native-uis-and-rust-core.md) — Why truly native UIs + shared Rust core + managed sidecars.
- [docs/decisions/0002-pure-gtk4-de-adaptive-linux-ui.md](docs/decisions/0002-pure-gtk4-de-adaptive-linux-ui.md) — Why pure GTK4 with DE detection & XDG Portal appearance sync instead of Libadwaita.
- [docs/decisions/0003-core-owned-app-self-update.md](docs/decisions/0003-core-owned-app-self-update.md) — Why one Rust-core updater (GitHub Releases + `SHA256SUMS`) instead of Sparkle/WinSparkle/AppImageUpdate.
- [docs/decisions/0004-yt-dlp-plugin-for-instagram-collections.md](docs/decisions/0004-yt-dlp-plugin-for-instagram-collections.md) — Why saved Instagram collections use a yt-dlp plugin

### Technical Specifications
- [docs/specs/DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) — Download orchestration, `yt-dlp` command assembly, collision-free staging, queue, cancellation, progress parsing, and error hints.
- [docs/specs/COOKIES_AND_AUTH.md](docs/specs/COOKIES_AND_AUTH.md) — Browser cookie resolution across macOS, Windows, and Linux (including Snap/Flatpak) and OS permission handling.
- [docs/specs/SIDECAR_BINARIES.md](docs/specs/SIDECAR_BINARIES.md) — Managed `yt-dlp`, `ffmpeg`/`ffprobe`, and `deno` lifecycle, checksums, and self-updates.
- [docs/specs/SETTINGS_AND_STORAGE.md](docs/specs/SETTINGS_AND_STORAGE.md) — Platform config/data/cache directories, `settings.json`, and download history persistence.
- [docs/specs/FFI_CONTRACT.md](docs/specs/FFI_CONTRACT.md) — Exact UniFFI API contract between Rust and Swift/C#.
- [docs/specs/UI_UX_SPEC.md](docs/specs/UI_UX_SPEC.md) — Quiet Workbench UX specification: focused main pane, collapsible native `Downloads` sidebar, flat WCAG AA Light/Dark tokens, states, accessibility, and per-platform native translation rules.
- [docs/specs/APP_UPDATES.md](docs/specs/APP_UPDATES.md) — In-app self-update: GitHub Releases check, SHA-256-verified download, per-platform install, and the update banner/settings UX.
- [docs/specs/RELEASES_AND_VERSIONING.md](docs/specs/RELEASES_AND_VERSIONING.md) — Current version, SemVer bump rules, version-bearing files, `scripts/bump-version.py`, release candidates, and the tag-driven release pipeline.

### Platform Guides
- [docs/platforms/MACOS.md](docs/platforms/MACOS.md) — macOS SwiftUI + AppKit structure, XCFramework build, signing/notarization, and distribution.
- [docs/platforms/WINDOWS.md](docs/platforms/WINDOWS.md) — Windows WinUI 3 + C# structure, UniFFI C# bindings, and unpackaged self-contained installer.
- [docs/platforms/LINUX.md](docs/platforms/LINUX.md) — Linux pure-GTK4 DE-adaptive structure, Blueprint UI, XDG portals, and AppImage packaging.

## Responsible Use & Disclaimer

Dabbler is a general-purpose desktop front-end for the open-source [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) project. It does **not** circumvent DRM, and it is intended only for downloading media that you own, that is in the public domain or under a permissive license, or that you otherwise have the rights or permission to save.

- You are solely responsible for complying with copyright law and with the Terms of Service of every site you download from.
- Dabbler is an independent project and is **not affiliated with, endorsed by, or sponsored by** YouTube, Google, Instagram, or Meta. All product names, logos, and brands are the property of their respective owners and are used for identification purposes only.
- Browser cookies are read locally by `yt-dlp` only to authenticate requests to the site you are downloading from. Dabbler never logs or stores cookie contents and never sends them anywhere else.

## License

Dabbler's source code is released under the [MIT License](LICENSE). Bundled third-party sidecar binaries (`yt-dlp`, FFmpeg/FFprobe, Deno) are distributed under their own licenses, and the Windows build also bundles the proprietary (redistributable) Microsoft Windows App SDK runtime; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). Windows packages ship these license files in a `licenses` folder.
