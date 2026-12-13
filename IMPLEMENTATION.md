# Implementation Plan

- **Status**: Active Roadmap (Phases 0–6 Complete; v1 Ready for Tagged Release)
- **Last Updated**: 2026-12-13
- **Scope**: End-to-end delivery of `downloader-core`, `downloader-ffi`, macOS (SwiftUI), Windows (WinUI 3), and Linux (GTK4/Libadwaita)
- **Related Docs**: [AGENTS.md](AGENTS.md), [ARCHITECTURE.md](docs/ARCHITECTURE.md), [FFI_CONTRACT.md](docs/specs/FFI_CONTRACT.md)

> **Living-Document Rule**: Mark a checkbox `[x]` ONLY after the code is implemented, verified by its phase gate, and any affected specs under `docs/` have been updated to match reality (see [AGENTS.md](AGENTS.md)).

---

## 1. Feature Migration Matrix from `/Users/mohammad/coding/tools`

This table tracks how every feature and hard-won fix from the legacy Python/FastAPI prototype maps into the new native architecture:

| Legacy Feature in `/Users/mohammad/coding/tools` | New Native Implementation | Spec Reference |
|---|---|---|
| YouTube MP4 (`1080p`/`720p`/`480p`) + audio merge | `DownloadTarget::YouTube` + `YouTubeMode::Video` in `downloader-core` | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| YouTube MP3 (`192K`, `FFmpegExtractAudio`) | `DownloadTarget::YouTube` + `YouTubeMode::AudioMp3` in `downloader-core` | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| YouTube EJS JS runtimes + `remote_components = ["ejs:github"]` | Managed `deno` sidecar + `--js-runtimes deno:<path>` + `--remote-components ejs:github` | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md), [SIDECAR_BINARIES.md](docs/specs/SIDECAR_BINARIES.md) |
| Instagram media (`%(uploader)s_%(id)s.%(ext)s`, anonymous & cookies) | `DownloadTarget::Instagram` in `downloader-core` | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| Vimeo ("Other" tab) | **Intentionally dropped from v1** (internal target enum remains extensible) | [ADR-0001](docs/decisions/0001-native-uis-and-rust-core.md) |
| Collision-free duplicate/playlist filenames (`CollisionFreeYoutubeDL`) | Per-job same-FS staging dir + `after_move` sentinel + exact stem dedup (`same`, `same1`, `same2`) | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| Cross-platform browser cookie resolution (Firefox, Chromium, Safari, Snap, Flatpak, Windows Opera roaming) | `crates/downloader-core/src/cookies/` + simple `Firefox cookies` checkbox + Advanced Cookies disclosure | [COOKIES_AND_AUTH.md](docs/specs/COOKIES_AND_AUTH.md) |
| Locked Chrome DB & Windows DPAPI error hints | `crates/downloader-core/src/engine/hints.rs` (expanded with macOS Safari FDA, Instagram login, YouTube bot hints) | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| ANSI stripping on logs & errors | `engine/progress.rs` strips ANSI before parsing/emitting | [DOWNLOAD_ENGINE.md](docs/specs/DOWNLOAD_ENGINE.md) |
| `settings.json` in OS config dir (`output_dir`) | Atomic `settings.json` with schema versioning & legacy `tools` import + SQLite `history.db` | [SETTINGS_AND_STORAGE.md](docs/specs/SETTINGS_AND_STORAGE.md) |
| Single active job (`409 Conflict`) + 750ms HTTP polling | Multi-item FIFO `QueueManager` + instant Cancellation + push `DownloaderEventListener` | [ARCHITECTURE.md](docs/ARCHITECTURE.md), [FFI_CONTRACT.md](docs/specs/FFI_CONTRACT.md) |
| Manual output path entry | Native OS folder picker (`NSOpenPanel` / `FolderPicker` / `GtkFileDialog`) + manual edit | [UI_UX_SPEC.md](docs/specs/UI_UX_SPEC.md) |
| Manual Python + `yt-dlp` + `ffmpeg` setup | Bundled `yt-dlp`, `ffmpeg`/`ffprobe`, `deno` + atomic SHA-256-verified `yt-dlp` self-updater | [SIDECAR_BINARIES.md](docs/specs/SIDECAR_BINARIES.md) |
| Light/Dark web theme toggle | Native System/Light/Dark appearance across SwiftUI, WinUI 3, and Libadwaita | [UI_UX_SPEC.md](docs/specs/UI_UX_SPEC.md) |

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
  - OS paths via `directories` crate; legacy `/Users/mohammad/coding/tools` `settings.json` auto-import.
  - Atomic `settings.json` save/load with corrupt-file fallback.
  - Bundled SQLite (`rusqlite`) `history.db` with `PRAGMA user_version` migrations and 500-entry retention pruning.
- [x] **Cross-Platform Cookie Resolver** (`cookies/`):
  - Port complete browser spec registry & discovery logic (`firefox`, `chrome`, `chromium`, `brave`, `edge`, `opera`, `vivaldi`, `safari` on macOS).
  - Implement Linux native/Snap/Flatpak discovery, Windows roaming Opera vs local Chromium discovery, and newest-`mtime` Chromium profile selection (`Cookies` & `Network/Cookies`).
  - Implement `detected: bool` installation probing & mutual-exclusivity validation.
- [x] **Sidecar Manager & Atomic Updater** (`sidecars/`):
  - Implement resolution precedence (user-managed -> bundled -> optional system `PATH`).
  - Implement async startup readiness probe (`yt-dlp --version`, `ffmpeg -version`, `deno --version`).
  - Implement atomic, SHA-256-verified `yt-dlp` self-update with rollback and active-job guard.
- [x] **Download Engine** (`engine/`):
  - `args.rs`: Exact `yt-dlp` argv builder for YouTube MP4 (1080/720/480), YouTube MP3 (192K), Instagram, cookies, `deno`, and `ffmpeg`.
  - `progress.rs`: ANSI stripping + `__UD_PROG__`, `__UD_POST__`, `__UD_FILE__` sentinel parser + 10 Hz progress throttling.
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
- [x] Build main UI: Header & Tool Status chip, YouTube/Instagram Hero Card (with URL auto-detect & Paste button), Advanced Cookies disclosure, native `NSOpenPanel` Save Strip, Active Status Card (tabular-nums progress, Cancel, actionable error callout + macOS Safari FDA deep link), Queue & History list (Reveal in Finder via `NSWorkspace.activateFileViewerSelecting`), and collapsible Activity Log.
- [x] Build native macOS `Settings` window (`General` + `Tools` tabs with `Update yt-dlp`).
- [x] Wire native integrations: keyboard shortcuts (`Cmd+L`, `Cmd+1/2`, `Cmd+O`, `Cmd+,`, `Cmd+.`), `NSDockTile` progress bar, `UNUserNotificationCenter` alerts, drag-and-drop URL handling, Light/Dark/System theme.
- [x] Write Swift unit tests (`DownloaderStoreTests`, `AdvancedCookiesStateTests` — 15/15 XCTests passing under Swift 6 strict concurrency).

**Verification Gate**: `xcodebuild test` passes; manual QA verifies YouTube MP4 (1080p/720p/480p), YouTube MP3, duplicate-title playlist, Instagram anonymous + Firefox cookies, cancellation, Reveal in Finder, and `yt-dlp` self-update on macOS.

---

### Phase 4 — Linux Native App (`apps/linux` — GTK4 + Libadwaita + Rust)
**Goal**: Ship a native GNOME/Freedesktop GTK4 + Libadwaita app linking `downloader-core` directly per [LINUX.md](docs/platforms/LINUX.md).

- [x] Scaffold `apps/linux/` inside Cargo workspace (`members`, keeping `default-members` macOS/Windows-safe) with `gtk4`, `libadwaita`, `build.rs` Blueprint compiler + GResource bundler, `.desktop`, `.metainfo.xml`, and hicolor SVG icons.
- [x] Implement `state/model.rs` (GTK-free unit-tested presenter model), `state/bridge.rs` (`async-channel` -> `glib::MainContext::spawn_local`), `state/store.rs`, and clean `Application::shutdown` integration.
- [x] Build Blueprint (`.blp`) templates & Rust widgets: `AdwApplicationWindow`, `AdwHeaderBar` with Tool Status & Theme controls, Hero Card (linked `GtkToggleButton` `YouTube`/`Instagram` switcher for Libadwaita 1.5, URL entry, options, `GtkFileDialog` folder picker), Advanced Cookies `AdwExpanderRow`, Active Status Card (tabular-nums progress, Cancel, error banner), Queue & History list, and collapsible dark monospace Activity Log.
- [x] Build `AdwPreferencesDialog` (`General` + `Tools` pages with `Update yt-dlp`).
- [x] Wire native portals: `GtkFileDialog` (XDG FileChooser Portal), D-Bus `org.freedesktop.FileManager1.ShowItems`/`ShowFolders` via `gio::DBusProxy` + `FileLauncher` fallback (Reveal in Files), `gio::Notification`, `adw::StyleManager` theme sync, keyboard shortcuts.
- [x] Add headless GTK smoke tests (`apps/linux/tests/gtk_smoke.rs`) ready for `xvfb-run` in `.github/workflows/linux.yml` (GTK-free `state/model.rs` unit tests verified locally on macOS; full GTK4 runtime QA runs on Ubuntu CI).

**Verification Gate**: `xvfb-run -a cargo test -p universal-downloader-linux` passes; manual QA verifies Wayland & X11 rendering, XDG folder picker, Snap/Flatpak browser cookie discovery, Reveal in Files, playlist dedup, and cancellation.

---

### Phase 5 — Windows Native App (`apps/windows` — WinUI 3 + C#)
**Goal**: Ship an unpackaged, self-contained WinUI 3 Fluent app per [WINDOWS.md](docs/platforms/WINDOWS.md).

- [x] Scaffold `apps/windows/` (`UniversalDownloader.sln`, portable `UniversalDownloader.Core` library, unpackaged self-contained WinUI 3 `.csproj` targeting `net8.0-windows10.0.19041.0`, `app.manifest` with `PerMonitorV2` DPI & `longPathAware`).
- [x] Wire `UniFfiClientAdapter.cs` (matching `uniffi-bindgen-cs v0.12.1+v0.32.2`) + `CoreEventBridge` (`DispatcherQueue.TryEnqueue`) + `MainWindow.Closed` shutdown hook.
- [x] Build Fluent UI (`MicaBackdrop`, custom titlebar, `SelectorBar` YouTube/Instagram switcher, URL field, options, `Expander` Advanced Cookies, HWND-initialized `FolderPicker` Save Strip, Active Status Card with `InfoBar` error hints & tabular numerals, Queue & History list, collapsible Cascadia Mono Activity Log, Settings dialog).
- [x] Wire native Windows integrations: `SHOpenFolderAndSelectItems` Reveal in Explorer, COM `ITaskbarList3` taskbar progress, `AppNotificationManager` toasts, Light/Dark/System `RequestedTheme`, keyboard shortcuts, and Inno Setup installer (`apps/windows/installer/UniversalDownloader.iss`).
- [x] Implement zero flashing console windows (`CREATE_NO_WINDOW`) and clean Win32 Job Object cancellation in `downloader-core` (WinUI XAML compile/publish & runtime QA execute on Windows CI).
- [x] Write xUnit ViewModel tests (`UniversalDownloader.Tests` — 23/23 passing with 0 warnings/errors).

**Verification Gate**: `dotnet test` passes; `dotnet publish -c Release -r win-x64` runs on a clean Windows VM with zero Python/.NET/WindowsAppSDK pre-installed; manual QA verifies YouTube MP4/MP3, Instagram + Firefox cookies, DPAPI hint handling, playlist dedup, and Reveal in Explorer.

---

### Phase 6 — Packaging, Signing & Automated Releases
**Goal**: Automate reproducible, signed, user-friendly installers for all three operating systems.

- [x] **macOS** (`.github/workflows/macos.yml`): Universal `.app` build with `lipo`-merged universal sidecars, XCTest + SwiftPM smoke tests, optional inside-out Developer ID signing & notarization/stapling, and `.dmg` packaging (Sparkle `appcast.xml` & Homebrew Cask follow first public tag).
- [x] **Windows** (`.github/workflows/windows.yml`): Self-contained `win-x64` publish, C# UniFFI binding generation + xUnit tests, Inno Setup per-user installer (`UniversalDownloader.iss`), and portable ZIP packaging (Authenticode signing & winget manifest follow first public tag).
- [x] **Linux** (`.github/workflows/linux.yml`): Headless GTK4/Libadwaita `xvfb-run` tests, `.desktop`/AppStream/Flatpak validation, and `x86_64` AppImage packaging alongside Flathub-ready Flatpak manifest (`apps/linux/packaging/flatpak/`).
- [x] Add `THIRD_PARTY_LICENSES.md` covering `yt-dlp` (Unlicense), `ffmpeg`/`ffprobe` (LGPL-2.1+ BtbN + GPL-3.0 macOS `ffmpeg-static` compliance notice), `deno` (MIT), and Rust/UI dependencies, registered across all doc indices.
- [x] Create unified `.github/workflows/release.yml` triggered on `v*` Git tags publishing all platform artifacts + `SHA256SUMS.txt`.

**Verification Gate**: Tagged pre-release (`v0.1.0-rc.1`) installs cleanly from scratch on fresh macOS, Windows 11, and Ubuntu/Fedora machines with zero prerequisites.

---

### Phase 7 — Post-v1 Polish & Optional Enhancements (Backlog)
*(Create a dedicated spec under `docs/specs/` before implementing any backlog item!)*

- [ ] Optional playlist preview / selective item picker (`docs/specs/PLAYLIST_PICKER.md`).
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
