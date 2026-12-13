# Linux Platform Architecture & Structure

- **Status**: Active
- **Last Updated**: 2026-12-12
- **Scope**: `apps/linux/`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [FFI_CONTRACT.md](../specs/FFI_CONTRACT.md), [UI_UX_SPEC.md](../specs/UI_UX_SPEC.md), [COOKIES_AND_AUTH.md](../specs/COOKIES_AND_AUTH.md), [SIDECAR_BINARIES.md](../specs/SIDECAR_BINARIES.md)

---

## 1. Platform Overview & Requirements

- **UI Framework**: **GTK4** (`gtk4` crate `0.11.x`) + **Libadwaita** (`libadwaita` crate `0.9.x`) + **Blueprint (`.blp`)** declarative UI templates, written in **Rust**.
- **Core Integration**: `apps/linux` is a member crate (`universal-downloader-linux`) of the root Cargo workspace and links **`crates/downloader-core` directly as a native Rust dependency** — zero FFI marshaling, zero generated bindings, single compiled ELF binary!
- **Display Servers**: Full native **Wayland** and **X11** support via GTK4.
- **Desktop Environments**: First-class GNOME HIG polish via Libadwaita, while cleanly honoring XDG Desktop Portals and Freedesktop standards on KDE Plasma, Sway/Hyprland, Cinnamon, and XFCE.
- **Minimum Runtime**: GTK `>= 4.14`, Libadwaita `>= 1.5` (GNOME 46+ / Ubuntu 24.04+ / Fedora 40+ / Arch / Flatpak GNOME 47+ runtime).

---

## 2. Project Directory Structure (`apps/linux/`)

```text
apps/linux/
├── Cargo.toml                               # Workspace member depending directly on downloader-core, gtk4, libadwaita
├── build.rs                                 # Compiles Blueprint (.blp) -> .ui & bundles GResources
├── src/
│   ├── lib.rs                               # Crate root (exports GTK-free state::model for cross-OS unit testing)
│   ├── main.rs                              # adw::Application init, GResource registration, icon paths, CLI args
│   ├── app.rs                               # UniversalDownloaderApp subclass (actions, shortcuts, shutdown hook)
│   ├── state/
│   │   ├── mod.rs
│   │   ├── model.rs                         # GTK-free presenter/state model (tab switch, cookies, status/queue, reveal fallback)
│   │   ├── bridge.rs                        # Subscribes to DownloaderService events -> async-channel -> glib MainContext
│   │   └── store.rs                         # UI state holder syncing widgets, queue list model, and settings
│   ├── ui/
│   │   ├── mod.rs
│   │   ├── window.rs                        # AdwApplicationWindow composite template & main layout orchestration
│   │   ├── hero_card.rs                     # Linked GtkToggleButton switcher (Libadwaita 1.5), URL Entry, options, Browse + CTA
│   │   ├── advanced_cookies.rs              # AdwExpanderRow for alternate browser DropDown & cookies.txt FileDialog
│   │   ├── status_card.rs                   # Large tabular-nums %, GtkProgressBar, speed/ETA, error banner, Cancel
│   │   ├── queue_section.rs                 # AdwPreferencesGroup / GtkListBox for queued & recent downloads
│   │   ├── activity_log.rs                  # AdwExpanderRow + GtkTextView monospace ANSI-cleaned log + Copy button
│   │   └── preferences_dialog.rs            # AdwPreferencesDialog (General page + Tools/Sidecars page)
│   └── platform/
│       ├── mod.rs
│       ├── file_dialogs.rs                  # GtkFileDialog (native XDG FileChooser Portal for folders & cookies.txt)
│       ├── file_manager.rs                  # org.freedesktop.FileManager1.ShowItems via D-Bus (Reveal in Files) + fallback
│       └── notifications.rs                 # gio::Notification via XDG Notification Portal on completion/failure
├── resources/
│   ├── resources.gresource.xml              # Lists compiled .ui files, style.css, and symbolic SVG icons
│   ├── style.css                            # Minimal Libadwaita-compatible styling (tabular-nums progress, dark log surface)
│   ├── ui/
│   │   ├── window.blp                       # Blueprint template for main window
│   │   ├── preferences_dialog.blp           # Blueprint template for Settings (General + Tools)
│   │   └── queue_row.blp                    # Blueprint template for each Queue / History row
│   └── icons/
│       └── hicolor/
│           ├── 128x128/apps/io.github.moemohammad.Dabbler.png
│           ├── 256x256/apps/io.github.moemohammad.Dabbler.png
│           ├── 512x512/apps/io.github.moemohammad.Dabbler.png
│           └── scalable/
│               ├── apps/io.github.moemohammad.Dabbler.svg
│               └── actions/                 # Custom symbolic YouTube/Instagram icons
├── data/
│   ├── io.github.moemohammad.Dabbler.desktop.in
│   └── io.github.moemohammad.Dabbler.metainfo.xml.in
├── tests/
│   └── gtk_smoke.rs                         # Headless GTK4/Libadwaita template & widget smoke tests (run under xvfb-run)
└── packaging/
    ├── flatpak/
    │   └── io.github.moemohammad.Dabbler.yml  # Flatpak manifest (GNOME runtime + bundled deno/yt-dlp/ffmpeg)
    ├── appimage/
    │   └── build-appimage.sh                # AppImage bundle script
    └── deb/
        └── control                          # Debian/Ubuntu package metadata
```

---

## 3. Core Integration & Threading (`state/bridge.rs`)

Because `apps/linux` links `downloader-core` directly:
1. `DownloaderService` runs its Tokio multi-threaded runtime on background worker threads.
2. `bridge.rs` passes an `async_channel::Sender<DownloaderEvent>` callback into `DownloaderService`.
3. On GTK's main thread, `glib::MainContext::default().spawn_local(...)` receives events from the channel and updates GTK4 widgets safely without blocking the GTK main loop.
4. On `Application::shutdown`, the app invokes `service.shutdown()` so `downloader-core` terminates active process groups (`SIGTERM` -> `SIGKILL` to `-pgid`) and deletes staging directories cleanly.

### Bundled Sidecars Resolution
On startup, `main.rs` determines `bundled_bin_dir` automatically:
1. Flatpak environment (`/.flatpak-info` exists): `/app/bin`.
2. AppImage environment (`APPDIR` env var set): `$APPDIR/usr/bin`.
3. Installed `.deb`/`.rpm` or dev binary: `<exe_dir>/bin` or `/usr/lib/universal-downloader/bin`.
4. Development builds (`cfg!(debug_assertions)`): permits falling back to system `PATH` binaries (`allow_system_binaries = true` default in debug builds).

---

## 4. Native GNOME / Libadwaita UX & Portals

- **Adaptive Layout**: Uses `AdwToolbarView` + `AdwHeaderBar` + `AdwClamp` (`maximum-size: 820`) inside a `GtkScrolledWindow` with `AdwToastOverlay` for lightweight feedback (`"Switched to Instagram"`, `"Log copied to clipboard"`, `"yt-dlp updated to 2026.x"`).
- **Native Theme Sync**: Uses `adw::StyleManager::default()` to map `ThemePreference`:
  - `System` -> `adw::ColorScheme::Default` (automatically tracks Freedesktop dark-mode portal across GNOME & KDE!).
  - `Light` -> `adw::ColorScheme::ForceLight`
  - `Dark` -> `adw::ColorScheme::ForceDark`
- **Native Widgets**:
  - Source Switcher: linked `GtkToggleButton` group (`YouTube` | `Instagram`, compatible with Libadwaita 1.5 / Ubuntu 24.04 without requiring Libadwaita 1.7 `AdwToggleGroup`).
  - Options: `adw::PreferencesGroup` / clean horizontal option strip with `adw::SwitchRow` or `GtkCheckButton` (`Firefox cookies`), `GtkDropDown` (`1080p`, `720p`, `480p`).
  - Save Folder: `GtkEntry` + `Browse...` button invoking `gtk::FileDialog::select_folder()` (automatically delegates to XDG Desktop Portal — native Nautilus/Dolphin picker!).
  - Primary Button: `GtkButton` with `.suggested-action` + `.pill` CSS classes.
  - Activity Log: `adw::ExpanderRow` revealing a styled dark `GtkTextView` with monospace font + `Copy Log` button.
  - Settings: `adw::PreferencesDialog` (`Ctrl+,`) with **General** and **Tools** pages.
- **Reveal in Files**:
  - Calls D-Bus `org.freedesktop.FileManager1.ShowItems` (or `ShowFolders` when falling back to `output_dir`) directly via `gio::DBusProxy` (no extra `zbus`/`ashpd` dependency required) so Nautilus, Dolphin, Thunar, and Nemo highlight the exact saved file.
  - Checks whether `output_files[0]` still exists on disk and gracefully falls back to `gtk::FileLauncher` (`open_containing_folder` / `launch`) or `output_dir` if the file was moved/deleted or `FileManager1` is unavailable.

---

## 5. Packaging & Sandbox Trade-Offs

Linux users expect clean distribution options. Each format has distinct trade-offs around browser cookie access:

| Format | Target Audience | Sidecar Bundling | Browser Cookie Access |
|---|---|---|---|
| **AppImage (`x86_64` / `aarch64`)** | Universal Linux (works on Ubuntu, Fedora, Arch, Mint out of the box) | Bundles `yt-dlp`, `ffmpeg`, `ffprobe`, `deno` inside `$APPDIR/usr/bin` | **Full native access** to native, Snap, and Flatpak browser profiles (`~/.mozilla`, `~/.config`, `~/snap`, `~/.var/app`). |
| **Flatpak (Flathub-ready)** | GNOME / Fedora Silverblue / SteamOS / immutable distros | Uses Freedesktop FFmpeg extension + bundles `yt-dlp` & `deno` in `/app/bin` | Requires explicit read-only filesystem overrides in manifest (or user opt-in via Flatseal) for `~/.mozilla/firefox:ro`, `~/.config/mozilla/firefox:ro`, etc., plus always supports Netscape `cookies.txt` via XDG FileChooser Portal! |
| **`.deb` / `.rpm` (Optional v1.1)** | Native distro package managers | Bundles `yt-dlp` + `deno` in `/usr/lib/universal-downloader/bin` and declares `ffmpeg` dependency (or bundles static `ffmpeg`) | **Full native access** to all browser profiles. |

> **Recommendation for v1 Release**: Ship **AppImage** (zero sandbox friction for Firefox/Chromium cookies across every distro) **and** **Flatpak** (with read-only Firefox profile permission + documented Flatseal instructions for Chromium browsers in the UI help tooltip).

---

## 6. Build, Lint & Test Commands

```bash
# Prerequisites (Debian/Ubuntu example)
# sudo apt install libgtk-4-dev libadwaita-1-dev blueprint-compiler pkg-config

# 1. Fetch Linux sidecars into apps/linux/bin (for local dev)
python3 scripts/fetch-sidecars.py --platform linux

# 2. Build & run Linux app directly via Cargo workspace
cargo run -p universal-downloader-linux

# 3. Run unit & headless GTK tests (using xvfb-run in headless CI, carrying over the pattern from tools!)
xvfb-run -a cargo test -p universal-downloader-linux

# 4. Clippy & formatting check across workspace
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
```
