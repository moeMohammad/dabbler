# Implementation Plan

- **Status**: Active Roadmap (Phases 0–6, Quiet Workbench Overhaul & Pure-GTK4 DE-Adaptive Linux UI Complete; v1 Ready for Tagged Release)
- **Last Updated**: 2026-12-24
- **Scope**: End-to-end delivery of `downloader-core`, `downloader-ffi`, macOS (SwiftUI), Windows (WinUI 3), and Linux (pure GTK4 DE-adaptive)
- **Related Docs**: [AGENTS.md](AGENTS.md), [ARCHITECTURE.md](docs/ARCHITECTURE.md), [FFI_CONTRACT.md](docs/specs/FFI_CONTRACT.md)

> **Living-Document Rule**: Mark a checkbox `[x]` ONLY after the code is implemented, verified by its phase gate, and any affected specs under `docs/` have been updated to match reality (see [AGENTS.md](AGENTS.md)).

---

## 1. Feature Migration Matrix from the Legacy Python Prototype

This table tracks how every feature and hard-won fix from the legacy Python/FastAPI prototype maps into the new native architecture:

| Legacy Prototype Feature | New Native Implementation | Spec Reference |
|---|---|---|
| YouTube MP4 (`1080p`/`720p`/`480p`) + audio merge | `DownloadTarget::YouTube` + `YouTubeMode::Video` in `downloader-core` | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| YouTube MP3 (`192K`, `FFmpegExtractAudio`) | `DownloadTarget::YouTube` + `YouTubeMode::AudioMp3` in `downloader-core` | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| YouTube EJS JS runtimes + `remote_components = ["ejs:github"]` | Managed `deno` sidecar + `--js-runtimes deno:<path>` + `--remote-components ejs:github` | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md), [SIDECAR_BINARIES.md](docs/specs/SIDECAR_BINARIES.md) |
| Instagram media (`%(uploader)s_%(id)s.%(ext)s`, anonymous & cookies) | `DownloadTarget::Instagram` in `downloader-core` | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| Vimeo ("Other" tab) | **Intentionally dropped from v1** (internal target enum remains extensible) | [ADR-0001](docs/decisions/0001-native-uis-and-rust-core.md) |
| Collision-free duplicate/playlist filenames (`CollisionFreeYoutubeDL`) | Per-job same-FS staging dir + `after_move` sentinel + exact stem dedup (`same`, `same1`, `same2`) | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| Cross-platform browser cookie resolution (Firefox, Chromium, Safari, Snap, Flatpak, Windows Opera roaming) | `crates/downloader-core/src/cookies/` + native `Firefox cookies` checkbox + inline `Advanced cookies` disclosure + 1-click `Use Firefox Cookies & Retry` recovery | [COOKIES_AND_AUTH.md](docs/specs/COOKIES_AND_AUTH.md) |
| Locked Chrome DB & Windows DPAPI error hints | `crates/downloader-core/src/engine/hints.rs` (expanded with macOS Safari FDA, Instagram login, YouTube bot hints) | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| ANSI stripping on logs & errors | `engine/progress.rs` strips ANSI before parsing/emitting | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| `settings.json` in OS config dir (`output_dir`) | Atomic `settings.json` with schema versioning + SQLite `history.db` | [SETTINGS_AND_STORAGE.md](docs/specs/SETTINGS_AND_STORAGE.md) |
| Single active job (`409 Conflict`) + 750ms HTTP polling | Multi-item FIFO `QueueManager` + instant Cancellation + push `DownloaderEventListener` | [ARCHITECTURE.md](docs/ARCHITECTURE.md), [FFI_CONTRACT.md](docs/specs/FFI_CONTRACT.md) |
| Manual output path entry | Native OS folder picker (`NSOpenPanel` / `FolderPicker` / `GtkFileDialog`) + manual edit | [UI_UX_SPEC.md](docs/specs/UI_UX_SPEC.md) |
| Manual Python + `yt-dlp` + `ffmpeg` setup | Bundled `yt-dlp`, `ffmpeg`/`ffprobe`, `deno` + atomic SHA-256-verified `yt-dlp` self-updater | [SIDECAR_BINARIES.md](docs/specs/SIDECAR_BINARIES.md) |
| Light/Dark web theme toggle | Native System/Light/Dark appearance + flat zero-gradient Quiet Workbench split UI across SwiftUI, WinUI 3, and Libadwaita | [UI_UX_SPEC.md](docs/specs/UI_UX_SPEC.md) |

---

## 2. Phased Implementation Roadmap

### Phase 0 — Workspace Bootstrap & Tooling Foundation
**Goal**: Initialize the Cargo workspace, pinned toolchain, CI skeletons, and sidecar fetch/doc-link utilities.

- [x] Initialize root `Cargo.toml` workspace (`members` & `default-members = ["crates/downloader-core", "crates/downloader-ffi"]`; `apps/linux` added to `members` in Phase 4 so macOS/Windows builds work without GTK4), `rust-toolchain.toml`, `.gitignore`, and `.editorconfig`.
- [x] Pin `uniffi` (`=0.32.2` in workspace deps / `crates/downloader-ffi/Cargo.toml`) to match verified `NordSecurity/uniffi-bindgen-cs` tag `v0.12.1+v0.32.2` and record the exact pinned versions in [FFI_CONTRACT.md](docs/specs/FFI_CONTRACT.md).
- [x] Implement `scripts/fetch-sidecars.py` with SHA-256 verification for `yt-dlp`, `ffmpeg`/`ffprobe`, and `deno` across macOS, Windows, and Linux (supporting GNU `sha256sum`, pinned macOS digests, and Windows Deno PowerShell `Get-FileHash` format).
- [x] Implement `scripts/check-doc-links.py` to verify Markdown cross-links in CI.
- [x] Create `.github/workflows/core-ci.yml` running `cargo fmt --check`, `cargo clippy -p downloader-core -p downloader-ffi --all-targets -- -D warnings`, `cargo test -p downloader-core -p downloader-ffi`, and doc-link verification on `macos-latest`, `windows-latest`, and `ubuntu-latest`.

**Verification Gate**: Empty workspace compiles cleanly on all three OSes; `fetch-sidecars.py` downloads & verifies sidecars locally; CI green.

---

### Phase 1 — Shared Rust Core (`crates/downloader-core`)
**Goal**: Deliver 100% of domain logic, thoroughly unit- and integration-tested before any UI code is written.

- [x] **Models & Errors** (`models.rs`, `error.rs`): Implement `DownloadTarget`, `YouTubeMode`, `VideoResolution`, `CookieConfig`, `JobSnapshot`, `JobState`, `AppSettings`, `SidecarStatus`, `HistoryEntry`, and `CoreError`.
- [x] **Settings & History** (`config.rs`, `history.rs`):
  - OS paths via `directories` crate (*the prototype `settings.json` import was removed on 2026-12-25*).
  - Atomic `settings.json` save/load with corrupt-file fallback.
  - Bundled SQLite (`rusqlite`) `history.db` with `PRAGMA user_version` migrations and 500-entry retention pruning.
- [x] **Cross-Platform Cookie Resolver** (`cookies/`):
  - Port complete browser spec registry & discovery logic (`firefox`, `chrome`, `chromium`, `brave`, `edge`, `opera`, `vivaldi`, `safari` on macOS).
  - Implement Linux native/Snap/Flatpak discovery, Windows roaming Opera vs local Chromium discovery, and newest-`mtime` Chromium profile selection (`Cookies` & `Network/Cookies`).
  - Implement `detected: bool` installation probing.
- [x] **Sidecar Manager & Atomic Updater** (`sidecars/`):
  - Implement resolution precedence (user-managed -> bundled -> optional system `PATH`).
  - Implement async startup readiness probe (`yt-dlp --version`, `ffmpeg -version`, `deno --version`).
  - Implement atomic, SHA-256-verified `yt-dlp` self-update with rollback and active-job guard. *2026-12-25*: `auto_check_yt_dlp_updates` now works. The setting was saved and shown but nothing read it; core now updates `yt-dlp` at most daily.
- [x] **Download Engine** (`engine/`):
  - `args.rs`: Exact `yt-dlp` argv builder for YouTube MP4 (1080/720/480), YouTube MP3 (192K), Instagram, cookies, `deno`, and `ffmpeg`.
  - `progress.rs`: ANSI stripping + `__UD_PROG__`, `__UD_FILE__` sentinel parser + 10 Hz progress throttling.
  - `staging.rs`: Same-FS staging directory, `after_move` atomic commit with exact collision-free `_unique_stem` (OS case-sensitivity aware, glob-safe), RAII cleanup, and 24h startup orphan sweep.
  - `process.rs`: Clean process-tree termination (Unix `setpgid` + `SIGTERM`/`SIGKILL`; Windows Job Object + `CREATE_NO_WINDOW`).
  - `hints.rs`: Actionable error enrichment for locked Chrome DB, Windows DPAPI, macOS Safari FDA, Instagram login, YouTube bot/EJS checks, missing FFmpeg.
- [x] **Queue & Service Facade** (`queue/`, `service.rs`):
  - `QueueManager` with FIFO scheduling, configurable concurrency (`1..=3`, default `1`), cancel, retry, remove, clear, and 2,000-line log ring buffer.
  - `DownloaderService` owning the Tokio runtime, broadcast event bus, and bounded `shutdown()`.
- [x] **Fake-Sidecar Integration Tests**: End-to-end tests using mock executable scripts verifying streaming progress, playlist duplicate renaming (`same.mp4`, `same1.mp4`, `same2.mp4`), cancellation process cleanup, and history persistence across macOS, Windows, and Linux.

**Verification Gate**: `cargo test -p downloader-core` passes 100% on macOS, Windows, and Linux CI runners with zero warnings.

---

### Phase 2 — UniFFI Bridge (`crates/downloader-ffi`)
**Goal**: Expose the verified Rust core cleanly to Swift and C#.

- [x] Implement `crates/downloader-ffi` matching [FFI_CONTRACT.md](docs/specs/FFI_CONTRACT.md) verbatim (`DownloaderClient`, `DownloaderEventListener`, all DTOs and `FfiError`).
- [x] Write `scripts/gen-swift-bindings.sh` to build universal (or host-arch fallback) `DownloaderCoreFFI.xcframework` + `DownloaderCore.swift` bindings into `apps/macos/Packages/DownloaderCore/`.
- [x] Write `scripts/gen-csharp-bindings.ps1` using pinned `uniffi-bindgen-cs` (`v0.12.1+v0.32.2`) to build `downloader_ffi.dll` + `DownloaderCore.cs` into `apps/windows/src/UniversalDownloader/Native/`.
- [x] Add FFI smoke tests verifying object creation, event listener callback delivery from background thread, error marshaling, and clean `shutdown()` (Rust `crates/downloader-ffi/tests/ffi_bridge_tests.rs` + SwiftPM `DownloaderCoreSmokeTests`; Windows C# binding smoke test verified in Windows CI).

**Verification Gate**: Generated Swift package and C# bindings compile cleanly and pass round-trip smoke tests on macOS and Windows CI.

---

### Phase 3 — macOS Native App (`apps/macos` — SwiftUI + AppKit)
**Goal**: Ship a polished, native macOS 14+ application per [MACOS.md](docs/platforms/MACOS.md) and [UI_UX_SPEC.md](docs/specs/UI_UX_SPEC.md).

- [x] Scaffold `apps/macos/` (`project.yml`, `DownloaderCore` local SwiftPM package, `Sources/App`, `State`, `Views`, `Platform`, `Resources`).
- [x] Implement `DownloaderStore` (`@MainActor @Observable`) and `CoreEventBridge` with `AppDelegate.applicationWillTerminate` shutdown hook.
- [x] Build main UI (**Quiet Workbench**): Minimal logo-free unified toolbar (native `.navigationTitle("Dabbler")`, conditional `Updating…` / `Tools Issue` indicator hidden when healthy, borderless Theme, Settings, and Downloads Sidebar toggle `Cmd+Shift+D`), centered main capture pane (`700×600` default, `maxWidth: 660`, zero gradients/glows/cards-in-cards) with neutral segmented `YouTube | Instagram` using authentic monochrome vector glyphs, `44pt` URL input with borderless inline `×`/`Paste`, inline segmented `Video | Audio MP3` and `1080p | 720p | 480p`, `Firefox cookies` checkbox, hairline-indented `Advanced cookies` disclosure, native `NSOpenPanel` Save Strip, matte monochrome CTA, minimal Transfer Status (quiet idle line; active `30pt` tabular `%`, flat `4pt` solid bar, single metadata line, error notice with `Retry` / `Use Firefox Cookies & Retry` / Safari FDA deep link), quiet bottom `Activity Log` disclosure, and collapsible trailing `Downloads` sidebar (`All · Active · History` underline tabs, closed by default, hairline-separated rows, `2pt` active progress hairline, Reveal in Finder via `NSWorkspace.activateFileViewerSelecting`).
- [x] Build native macOS `Settings` window (`General` + `Tools` tabs with `Check for yt-dlp Updates`).
- [x] Wire native integrations: keyboard shortcuts (`Cmd+L`, `Cmd+Shift+V`, `Cmd+1/2`, `Cmd+O`, `Cmd+Shift+D`, `Cmd+Shift+L`, `Cmd+,`, `Cmd+.`), `NSDockTile` progress bar, `UNUserNotificationCenter` alerts, drag-and-drop URL handling, Light/Dark/System theme (`NSApp.appearance`), High Contrast & Reduced Motion compliance.
- [x] Write Swift unit tests (`DownloaderStoreTests`, `AdvancedCookiesStateTests` — **22/22 XCTests passing** with 0 warnings under Swift 6 strict concurrency).
- [x] macOS playlist feedback (2026-12-24). Enable explicit progress because `--print` suppresses download updates by default. Read each title before transfer, combine split streams in Rust and show overall progress in SwiftUI and the Dock. Verified with local yt-dlp fixtures, Rust integration tests and XCTest.
- [x] macOS Firefox recovery (2026-12-24). Check profile metadata on the download worker, distinguish missing profiles from blocked access and offer retries without cookies or with a different selection. Verified using isolated profile fixtures, a permission-denied directory, Swift store tests and a local reinstall.

**Verification Gate**: `xcodebuild test` passes; manual QA verifies YouTube MP4 (1080p/720p/480p), YouTube MP3, duplicate-title playlist, Instagram anonymous + Firefox cookies, cancellation, Reveal in Finder, and `yt-dlp` self-update on macOS.

---

### Phase 4 — Linux Native App (`apps/linux` — GTK4 + Libadwaita + Rust)
**Goal**: Ship a native GNOME/Freedesktop GTK4 + Libadwaita app linking `downloader-core` directly per [LINUX.md](docs/platforms/LINUX.md).

- [x] Scaffold `apps/linux/` inside Cargo workspace (`members`, keeping `default-members` macOS/Windows-safe) with `gtk4`, `libadwaita`, `build.rs` Blueprint compiler + GResource bundler, `.desktop`, `.metainfo.xml`, and hicolor SVG icons.
- [x] Implement `state/model.rs` (GTK-free unit-tested presenter model), `state/bridge.rs` (`async-channel` -> `glib::MainContext::spawn_local`), `state/store.rs`, and clean `Application::shutdown` integration.
- [x] Build Blueprint (`.blp`) templates & Rust widgets (**Quiet Workbench**, strictly GTK 4.14 / Libadwaita 1.5 compatible, zero CSS gradients): `AdwApplicationWindow` (`720×600`, `Adw.OverlaySplitView` `sidebar-position: end`, `show-sidebar: false` by default, `Adw.Breakpoint` `max-width: 819sp` collapsing to overlay), minimal logo-free `AdwHeaderBar` (plain `"Dabbler"` title, conditional `Updating…` / `Tools Issue` indicator hidden when healthy, Theme, Preferences, Downloads Sidebar toggle `Ctrl+Shift+D`), centered (`AdwClamp`) Capture Area (neutral linked `GtkToggleButton` `YouTube | Instagram` with authentic monochrome symbolic SVGs, `Video | Audio MP3`, and `1080p | 720p | 480p` in `GtkRevealer`, `44px` `url_entry` with borderless `×`/`Paste`, `Firefox cookies` `GtkCheckButton`, inline `AdwExpanderRow` Advanced Cookies, `GtkFileDialog` folder picker, matte CTA), minimal Transfer Status (calm idle line; active `28pt` tabular `%`, flat `4px` `status_progress_bar`, single metadata line, error notice with `Retry` & `Use Firefox Cookies & Retry`), collapsible `Downloads` sidebar (`All · Active · History` underline tabs, hairline-separated rows, `2px` active hairline), quiet bottom `Activity Log` (`GtkTextTag` restrained error/warning tinting), and `GtkDropTarget` URL drag-and-drop.
- [x] Build `AdwPreferencesDialog` (`General` + `Tools` pages with `Check for yt-dlp Updates`).
- [x] Wire native portals: `GtkFileDialog` (XDG FileChooser Portal), D-Bus `org.freedesktop.FileManager1.ShowItems`/`ShowFolders` via `gio::DBusProxy` + `FileLauncher` fallback (Reveal in Files), `gio::Notification`, `adw::StyleManager` theme/high-contrast sync, reduced-motion safeguards, Orca accessibility announcements, and keyboard shortcuts.
- [x] Add headless GTK smoke tests (`apps/linux/tests/gtk_smoke.rs`) ready for `xvfb-run` in `.github/workflows/linux.yml` and GTK-free `state/model.rs` presenter unit tests (**15/15 passing** via `cargo test -p universal-downloader-linux --no-default-features` on macOS; full GTK4 runtime QA runs on Ubuntu CI).

- [x] **Icon theme fix (Fedora 45 / KDE Plasma QA)**: corrected the GResource icon path to `…/icons/hicolor` (bundled YouTube/Instagram icons previously never loaded), replaced the theme switcher's themed icons (`dark-mode-symbolic` exists in no theme; Breeze's stroke-based `weather-clear-symbolic` renders as a dot) with bundled filled-path `ud-theme-{light,dark}-symbolic` SVGs (header button is now a one-click Light ↔ Dark toggle of the visible appearance; the old System → Light → Dark cycle needed a no-op click when the OS was already dark) and `emblem-ok-symbolic` (dropped from Adwaita) with `object-select-symbolic`, added a hicolor fallback `sidebar-show-right-symbolic` for Breeze, and escaped `&` in Preferences group titles. See [LINUX.md](docs/platforms/LINUX.md) "Icon Theme Compatibility".
- [x] **Pure-GTK4 DE-adaptive Linux migration (2026-12-17, [ADR-0002](docs/decisions/0002-pure-gtk4-de-adaptive-linux-ui.md))**: Dropped `libadwaita` completely from `apps/linux` (`Cargo.toml`, `.blp` templates, `.deb`, and CI) in favor of pure GTK4 (`>= 4.14`) with runtime Desktop Environment detection (`state::desktop::DesktopEnvironment`: `GNOME`, `KDE Plasma`, `Traditional`, `Tiling`, `Other`, plus `DABBLER_DE` override), live XDG Desktop Portal `org.freedesktop.portal.Settings` appearance & WCAG AA `accent-color` monitor (`platform::desktop::AppearanceMonitor`, probing `gtk-interface-color-scheme` on GTK 4.20+ with GTK 4.14 fallback), GNOME CSD `HeaderBar` vs native KWin/Xfwm/Muffin SSD titlebar + slim `.ssd-toolbar`, native GTK4 theme surface inheritance (`.theme-follows-system` for Breeze-GTK / Mint-Y / Greybird with explicit contrast guards when forcing opposite Light/Dark), custom `ClampBin` (`660px`), pure-GTK4 responsive inline/overlay Downloads sidebar (`>= 820px` / `< 820px`), `Gtk.Window` Preferences, and `Gtk.Expander` disclosures. Verified with **19/19** GTK-free unit tests, full live pure-GTK4 smoke suite across `auto`/`kde`/`gnome`/`tiling`/`xfce` profiles, zero `libadwaita` linkage (`ldd`), and local reinstall to `~/.local/lib/dabbler`.
- [x] **Linux playlist feedback (2026-12-24)**: enabled `--progress` and the YouTube `before_dl` record on Linux, computed overall playlist progress in the GTK-free presenter, and updated Downloads rows in place so progress ticks no longer replace buttons mid-click. Verified with 26 presenter tests, the core playlist integration test, the GTK smoke suite under Xvfb, and the installed app driven through AT-SPI and a real pointer: a three-item MP4 playlist with split streams and a duplicate title, the same playlist as MP3, cancel and retry from the sidebar, and a single download, with history and existing files intact. Sidecar probes now retry on `ETXTBSY`, which had made parallel core test runs fail intermittently.

**Verification Gate**: `xvfb-run -a cargo test -p universal-downloader-linux` passes; manual QA verifies Wayland & X11 rendering, XDG folder picker, Snap/Flatpak browser cookie discovery, Reveal in Files, playlist dedup, and cancellation.

---

### Phase 5 — Windows Native App (`apps/windows` — WinUI 3 + C#)
**Goal**: Ship an unpackaged, self-contained WinUI 3 Fluent app per [WINDOWS.md](docs/platforms/WINDOWS.md).

- [x] Scaffold `apps/windows/` (`UniversalDownloader.sln`, portable `UniversalDownloader.Core` library, unpackaged self-contained WinUI 3 `.csproj` targeting `net8.0-windows10.0.19041.0`, `app.manifest` with `PerMonitorV2` DPI & `longPathAware`).
- [x] Wire `UniFfiClientAdapter.cs` (matching `uniffi-bindgen-cs v0.12.1+v0.32.2`) + `CoreEventBridge` (`DispatcherQueue.TryEnqueue`) + `MainWindow.Closed` shutdown hook.
- [x] Build Fluent UI (**Quiet Workbench**): `MicaBackdrop` (`720×600` default, `540×560` min), logo-free drag-only titlebar (`"Dabbler"` only), pinned `48dip` utility strip (conditional `Updating…` / `Tools Issue` indicator hidden when healthy, Theme, Settings, Downloads Sidebar toggle `Ctrl+Shift+D`), native `SplitView` (`PanePlacement="Right"`, `OpenPaneLength="330"`, closed by default; `VisualStateManager` + `AdaptiveTrigger` `>= 820` `Inline` / `< 820` `Overlay`), 24 flat WCAG AA tokens across `Light`/`Dark`/`HighContrast` (zero gradients/glows), centered Capture Area (neutral segmented `YouTube | Instagram` with authentic monochrome vector glyphs, `44dip` URL input with borderless `×`/`Paste`, inline segmented `Video | Audio MP3` and `1080p | 720p | 480p`, `Firefox cookies` `CheckBox`, inline `2px` hairline-indented `AdvancedCookiesPanel`, HWND-initialized `FolderPicker` Save Strip, matte CTA), minimal Transfer Status (calm idle line; active `30pt` tabular `%`, flat `4dip` `ProgressBar`, single metadata line, error notice with `Retry` & `Use Firefox Cookies & Retry`), collapsible `Downloads` sidebar (`All · Active · History` underline tabs, borderless `Clear` menu, hairline-separated rows, `2dip` active progress hairline), quiet `Activity Log` (`RichTextBlock` restrained error/warning tinting), URL drag-and-drop, and calm `SettingsDialog`.
- [x] Wire native Windows integrations: `SHOpenFolderAndSelectItems` Reveal in Explorer, COM `ITaskbarList3` taskbar progress, `AppNotificationManager` toasts, Light/Dark/System `RequestedTheme` + `ActualThemeChanged` caption sync, keyboard shortcuts, and Inno Setup installer (`apps/windows/installer/UniversalDownloader.iss`).
- [x] Implement zero flashing console windows (`CREATE_NO_WINDOW`) and clean Win32 Job Object cancellation in `downloader-core` (WinUI XAML compile/publish & runtime QA execute on Windows CI).
- [x] Write xUnit ViewModel tests (`UniversalDownloader.Tests` — **67/67 passing**).
- [x] **Windows playlist feedback (2026-12-24)**: enabled `--progress` and the YouTube `before_dl` record on Windows, computed one overall percentage for the card, sidebar row and taskbar, and updated Downloads rows in place. Reproducing the bug also showed that `yt-dlp.exe` drops characters outside the ANSI code page when its output is piped, so titles containing `:` failed to commit. `--encoding utf-8` fixes this. Verified with the Rust and xUnit suites, the UI stress suite, and the installed app driven through UI Automation: a three-item MP4 playlist with split streams and a duplicate title, the same playlist as MP3, cancel and retry, a single download, and the taskbar button, with history and existing files intact.
- [x] **Windows main pane centering (2026-12-26)**: the capture column sat about 110 DIPs too far right when the save folder path was short, so `Paste`, `Download` and `Copy` were cut off. The stress suite only used a very long path, which hid it. Added short-path scenarios and a centering check, wrapped the column in a `Grid`, and raised the header strip to `48dip` to match tall caption buttons. Verified with the xUnit suite, the UI stress suite (38/38) and the installed app at several sizes on 125% and 100% monitors. macOS and Linux were not affected; both got equivalent centering tests (`MainColumnCenteringTests`, `verify_main_column_centering`).

**Verification Gate**: `dotnet test` passes; `dotnet publish -c Release -r win-x64` runs on a clean Windows VM with zero Python/.NET/WindowsAppSDK pre-installed; manual QA verifies YouTube MP4/MP3, Instagram + Firefox cookies, DPAPI hint handling, playlist dedup, and Reveal in Explorer.

---

### Phase 6 — Packaging, Signing & Automated Releases
**Goal**: Automate reproducible, signed, user-friendly installers for all three operating systems.

- [x] **macOS** (`.github/workflows/macos.yml`): Apple Silicon (`arm64`) `.app` build with arm64 sidecars (*2026-12-17: switched from universal2 to arm64-only release builds*), XCTest + UniFFI round-trip tests, optional inside-out Developer ID signing & notarization/stapling, and `.dmg` packaging (Sparkle `appcast.xml` & Homebrew Cask follow first public tag).
- [x] macOS Deno signing (2026-12-24). The version check passed even when V8 could not reserve its code range. Grant JIT to Deno when re-signing and run an offline JavaScript check before local install and DMG packaging. Reproduced the old crash and verified the corrected ad-hoc build on Apple Silicon. Developer ID signing requires the release credentials.
- [x] **Windows** (`.github/workflows/windows.yml`): Self-contained `win-x64` publish, C# UniFFI binding generation + xUnit tests, Inno Setup per-user installer (`UniversalDownloader.iss`), and portable ZIP packaging (winget manifest follows first public tag; Authenticode signing dropped by owner decision on 2026-12-17, releases ship unsigned).
- [x] **Linux** (`.github/workflows/linux.yml`): Headless GTK4/Libadwaita `xvfb-run` tests, `.desktop`/AppStream validation, and `x86_64` AppImage packaging. *2026-12-25*: AppImage is the only Linux package (owner decision); the unpublished Flatpak manifest and `.deb` metadata were removed.
- [x] Add `THIRD_PARTY_LICENSES.md` covering `yt-dlp` (Unlicense), `ffmpeg`/`ffprobe` (LGPL-3.0+ BtbN `lgpl` builds, built with `--enable-version3` — corrected from LGPL-2.1+ on 2026-12-17 — + GPL-3.0 macOS `ffmpeg-static` compliance notice), `deno` (MIT), and Rust/UI dependencies, registered across all doc indices.
- [x] Create unified `.github/workflows/release.yml` triggered on `v*` Git tags publishing all platform artifacts + `SHA256SUMS`. *2026-12-17*: asset names standardised to `Dabbler-<version>-x64.exe` / `-x64.zip` / `-arm64.dmg` / `-x86_64.AppImage`, release body gets a downloads table, and the `prepare` job fails if the tag doesn't match the repo version. *2026-12-17*: v0.1.0 published; added `docs/specs/RELEASES_AND_VERSIONING.md`, `CHANGELOG.md` (feeds release notes) and `scripts/bump-version.py` (bumps/verifies all version-bearing files; `release.yml` uses `--check`). `apps/linux` now inherits the workspace version. *2026-12-17*: `release.yml` now also calls `core-ci.yml` on the tag, and publishing requires it to pass, so releases never rely on CI having run on `main`.
- [x] **Faster CI (2026-12-26)**: runs on `main` always finish so their Cargo cache is saved; `uniffi-bindgen` moved to `crates/downloader-bindgen`; PRs package only when packaging files change; the SwiftPM smoke test runs inside the Xcode test run; Linux `apt` packages are cached. Verified locally (Rust tests, 46 macOS tests, identical Swift bindings, offline `apt` install in Ubuntu 24.04). All platform builds, tests and packages also pass on GitHub runners (Xcode 16.4, Windows, Ubuntu 24.04).
- [x] **Windows licensing review (2026-12-17)**: Windows App SDK is proprietary but redistributable (§3) and compatible with Dabbler's MIT license. The installer and ZIP now ship a `licenses\` folder (MIT, third-party notices, Windows App SDK, WebView2, .NET, FFmpeg LGPLv3/GPLv3), and the installer shows `EULA.txt` passing through Microsoft's terms. *2026-12-25*: the Windows/Linux FFmpeg build is pinned by tag and SHA-256. Open items: publish the matching FFmpeg source; bundle Rust crate notices (e.g. `cargo-about`) and yt-dlp's third-party notices; same gaps apply to the Linux AppImage. See `docs/platforms/WINDOWS.md` §6.1.
- [x] **Public-repository readiness audit (2026-12-17)**: Added root `LICENSE` (MIT, matching `Cargo.toml` `license = "MIT"`), README *Responsible Use & Disclaimer* and *License* sections, scrubbed developer-local filesystem paths from docs/test fixtures, extended `.gitignore` for signing material (`*.p12`, `*.pem`, …) and exported `cookies.txt` files, and hardened all workflows to a read-only `GITHUB_TOKEN` by default (`contents: write` scoped to the `publish-release` job only) with `workflow_dispatch`/`workflow_call` inputs passed through `env:` instead of interpolated into shell scripts. Full-history secret scan found no committed credentials.

**Verification Gate**: Tagged pre-release (`v0.1.0-rc.1`) installs cleanly from scratch on fresh macOS, Windows 11, and Ubuntu/Fedora machines with zero prerequisites.

---

### Phase 6.5 — Cross-Platform Quiet Workbench UI Overhaul (2026-12-16)
**Goal**: Replace the original stacked 4-card form layout across all three native apps with a calm, minimal, zero-gradient **Quiet Workbench** with a logo-free header and collapsible native `Downloads` sidebar without modifying `downloader-core` or `downloader-ffi` contracts.

- [x] Establish the **Quiet Workbench** design system in [UI_UX_SPEC.md](docs/specs/UI_UX_SPEC.md): focused centered main pane (`700–720×600` default, `maxWidth: 660`) with a **collapsible native `Downloads` sidebar** (`All · Active · History`, collapsed by default, toggled via header button or `Cmd+Shift+D` / `Ctrl+Shift+D`, inline `>= 820` / overlay `< 820`), minimal logo-free header hiding resting `Ready`/`Checking` status (showing only `Updating…` or `Tools Issue`), authentic monochrome YouTube/Instagram vector glyphs, flat WCAG AA Light/Dark/High-Contrast tokens (`#FFFFFF`/`#F6F7F9` Light, `#141518`/`#101114` Dark), one matte primary CTA (`#18181B`/`#F4F4F5`) + one calm solid blue accent (`#2563EB`/`#60A5FA`), zero gradients/glows/pill soup, inline Format & Resolution segments, minimal Transfer Status with unified `Use Firefox Cookies & Retry` recovery, and quiet flat `Activity Log`.
- [x] Roll out Quiet Workbench on **macOS** (`apps/macos/`, native `.navigationTitle("Dabbler")`, collapsible trailing sidebar, **22/22** XCTests passing, zero gradients, `NSApp.appearance` preserved) and sync [MACOS.md](docs/platforms/MACOS.md).
- [x] Roll out Quiet Workbench on **Windows** (`apps/windows/`, native `SplitView` sidebar, **32/32** xUnit tests passing, flat `Light`/`Dark`/`HighContrast` tokens, `AdaptiveTrigger MinWindowWidth="820"`) and sync [WINDOWS.md](docs/platforms/WINDOWS.md).
- [x] Roll out Quiet Workbench on **Linux** (`apps/linux/`, native `Adw.OverlaySplitView` sidebar, **15/15** GTK-free presenter tests passing, strictly GTK 4.14 flat CSS & Libadwaita 1.5 widgets, `Adw.Breakpoint max-width: 819sp`, all 10 `gtk_smoke.rs` IDs preserved) and sync [LINUX.md](docs/platforms/LINUX.md).

**Verification Gate**: All automated Rust core/FFI, Linux presenter, Windows xUnit, macOS XCTest, formatting, Clippy, and doc-link checks pass with zero warnings; host macOS Release app rebuilt & reinstalled via `./scripts/install-macos.sh`; full Windows XAML publish and Linux headless `xvfb-run` GTK4 smoke tests verified in CI.

---

### Phase 6.6 — In-App Self-Update (2026-12-17)
**Goal**: Users get alerted to new releases and install them in one click, without re-downloading binaries by hand. Spec: [APP_UPDATES.md](docs/specs/APP_UPDATES.md), [ADR-0003](docs/decisions/0003-core-owned-app-self-update.md).

- [x] Core `app_update` module covers:
  - the GitHub `/releases/latest` check, which ignores pre-releases and `-rc` tags;
  - per-platform asset selection;
  - a streamed download with `SHA256SUMS` and size verification;
  - macOS `hdiutil`/`ditto` bundle swap, Windows silent Inno `/update=1`, Linux atomic AppImage replace;
  - install-target detection, with portable, package-managed and translocated builds as notify-only;
  - skip-version and the 8 s launch / 12 h periodic automatic checks.
- [x] FFI: `AppUpdateState`/`AppUpdateInfo`/`AppUpdateInstallResult`, `DownloaderEvent::AppUpdateStateChanged`, seven `DownloaderClient` methods, and `AppSettingsDto.auto_check_app_updates`. Swift and C# bindings regenerated.
- [x] Inno Setup `IsSelfUpdate` `[Run]` entry relaunches Dabbler after a silent update.
- [x] **Linux**:
  - update banner, Preferences "App Updates" group, and AppImage relaunch after `app.run()` returns (GApplication uniqueness);
  - GTK-free presenter tests;
  - verified end-to-end in the real GTK app against a fake feed (2026-12-17).
- [x] macOS and Windows UI (banner, settings group, macOS menu item). *Not compiled locally (Linux host); verified by CI.*
- [x] Tests: 8 core tests (including an end-to-end HTTP check → download → verify → AppImage install and a checksum mismatch) and 1 FFI test (skip version survives `update_settings`).

**Verification Gate**: Core/FFI/Linux tests pass locally. macOS and Windows CI build and run their tests. After the next stable tag, the previous release's DMG, `.exe` and AppImage each update themselves in place.

---

### Phase 7 — Post-v1 Polish & Optional Enhancements (Backlog)
*(Create a dedicated spec under `docs/specs/` before implementing any backlog item!)*

- [ ] Optional playlist preview / selective item picker (`docs/specs/PLAYLIST_PICKER.md`).
- [x] **Saved Instagram collections (2027-01-01)**: `/<user>/saved/<name>/<id>/` and `/saved/all-posts/` download as one job through a yt-dlp plugin and skip files already in the output folder ([DOWNLOAD_ENGINE.md §3.4.1](docs/specs/DOWNLOAD_ENGINE.md), [ADR-0004](docs/decisions/0004-yt-dlp-plugin-for-instagram-collections.md)). Verified on Linux with the bundled yt-dlp 2026.12.12 against a fake Instagram API, and by the owner with a real account.
- [ ] Optional clipboard monitor / browser quick-send integration (`docs/specs/CLIPBOARD_WATCHER.md`).
- [ ] Optional subtitle & thumbnail embedding toggles (`docs/specs/SUBTITLES_AND_METADATA.md`).
- [ ] Optional system tray / menu bar mini-popover mode (`docs/specs/TRAY_AND_MENUBAR.md`).
- [ ] Additional download targets beyond YouTube & Instagram only if explicitly requested and specified.

---

## 3. Per-Phase Documentation Sync Reminder

Before closing **any** phase or PR:
1. Update every spec affected by implementation discoveries (see Change-to-Doc Sync Matrix in [AGENTS.md](AGENTS.md)).
2. Check off completed boxes above and update the `Last Updated` dates on modified docs.
3. Add a new ADR in [docs/decisions/](docs/decisions/README.md) if any library, FFI, packaging, or architecture choice changed from plan.
