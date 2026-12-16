# Linux Platform Architecture & Structure

- **Status**: Active
- **Last Updated**: 2026-12-16
- **Scope**: `apps/linux/`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [FFI_CONTRACT.md](../specs/FFI_CONTRACT.md), [UI_UX_SPEC.md](../specs/UI_UX_SPEC.md), [COOKIES_AND_AUTH.md](../specs/COOKIES_AND_AUTH.md), [SIDECAR_BINARIES.md](../specs/SIDECAR_BINARIES.md)

---

## 1. Platform Overview & Requirements

- **UI Framework**: **GTK4** (`gtk4` crate `0.11.x`, feature `v4_14`) + **Libadwaita** (`libadwaita` crate `0.9.x`, feature `v1_5`) + **Blueprint (`.blp`)** declarative UI templates, written in **Rust**.
- **Core Integration**: `apps/linux` is a member crate (`universal-downloader-linux`) of the root Cargo workspace and links **`crates/downloader-core` directly as a native Rust dependency** — zero FFI marshaling, zero generated bindings, single compiled ELF binary.
- **Display Servers**: Full native **Wayland** and **X11** support via GTK4.
- **Desktop Environments**: First-class GNOME HIG polish via Libadwaita, while cleanly honoring XDG Desktop Portals and Freedesktop standards on KDE Plasma, Sway/Hyprland, Cinnamon, and XFCE.
- **Minimum Runtime**: GTK `>= 4.14`, Libadwaita `>= 1.5` (GNOME 46+ / Ubuntu 24.04+ / Fedora 40+ / Arch / Flatpak GNOME 47+ runtime).
- **Strict Ubuntu 24.04 / CI Compatibility**: Templates and stylesheets strictly avoid Libadwaita 1.6+/1.7+ widgets (`Adw.ToggleGroup`, `Adw.WrapBox`, `Adw.Spinner`, `Adw.InlineViewSwitcher`, `Adw.BottomSheet`) and GTK 4.16+ CSS features (`color-mix()`, CSS `--custom-properties`, `@media (prefers-color-scheme: ...)`).

---

## 2. Project Directory Structure (`apps/linux/`)

```text
apps/linux/
├── Cargo.toml                               # Workspace member depending directly on downloader-core, gtk4 (v4_14), libadwaita (v1_5)
├── build.rs                                 # Compiles Blueprint (.blp) -> .ui & bundles GResources (tracks Dabbler SVG/PNG icons)
├── src/
│   ├── lib.rs                               # Crate root (exports GTK-free state::model for cross-OS unit testing)
│   ├── main.rs                              # adw::Application init, GResource registration, icon paths, CLI args
│   ├── app.rs                               # UniversalDownloaderApp subclass (actions, shortcuts, shutdown hook)
│   ├── state/
│   │   ├── mod.rs
│   │   ├── model.rs                         # GTK-free presenter model (QueueFilter, restrained log classifier, Firefox retry, reveal fallback)
│   │   ├── bridge.rs                        # Subscribes to DownloaderService events -> async-channel -> glib MainContext
│   │   └── store.rs                         # Main-thread UI store syncing widgets, filter tabs, Firefox retry recovery, queue & settings
│   ├── ui/
│   │   ├── mod.rs
│   │   ├── window.rs                        # AdwApplicationWindow Quiet Workbench, logo-free header, AdwOverlaySplitView sidebar, GtkDropTarget DnD, shortcuts
│   │   ├── hero_card.rs                     # Capture area: flat segmented source/format/resolution, calm 44px URL field, Firefox check, matte CTA
│   │   ├── advanced_cookies.rs              # Quiet inline AdwExpanderRow for alternate browser & cookies.txt with muted suffix & mutual exclusivity
│   │   ├── status_card.rs                   # Minimal Transfer Status: quiet Idle line / active 28pt tabular %, flat 4px bar, 1 meta line, error notice
│   │   ├── queue_section.rs                 # Collapsible Downloads sidebar: underline All · Active · History tabs, Clear, airy hairline-separated rows
│   │   ├── activity_log.rs                  # Quiet bottom AdwExpanderRow + flat monospace GtkTextView with error/warning TextTags + Copy
│   │   └── preferences_dialog.rs            # AdwPreferencesDialog (General + Tools with quiet version text & selectable monospace paths)
│   └── platform/
│       ├── mod.rs
│       ├── file_dialogs.rs                  # GtkFileDialog (native XDG FileChooser Portal for folders & cookies.txt)
│       ├── file_manager.rs                  # org.freedesktop.FileManager1.ShowItems via D-Bus (Reveal in Files) + fallback
│       └── notifications.rs                 # gio::Notification via XDG Notification Portal on completion/failure
├── resources/
│   ├── resources.gresource.xml              # Lists compiled .ui files, style.css, Dabbler icons, and symbolic SVG icons
│   ├── style.css                            # Flat, zero-gradient GTK 4.14 stylesheet (@define-color, alpha(), .theme-light/.theme-dark/.high-contrast)
│   ├── ui/
│   │   ├── window.blp                       # Quiet Workbench with Adw.OverlaySplitView toggleable sidebar (720x600, Adw.Breakpoint max-width: 819sp)
│   │   ├── preferences_dialog.blp           # Blueprint template for Preferences (General + Tools)
│   │   └── queue_row.blp                    # Blueprint template for airy Downloads sidebar row (16px icon, single metadata line, 2px bar)
│   └── icons/
│       └── hicolor/
│           ├── 128x128/apps/io.github.moemohammad.Dabbler.png
│           ├── 256x256/apps/io.github.moemohammad.Dabbler.png
│           ├── 512x512/apps/io.github.moemohammad.Dabbler.png
│           └── scalable/
│               ├── apps/io.github.moemohammad.Dabbler.svg
│               └── actions/                 # Custom monochrome symbolic YouTube/Instagram + `ud-theme-{light,dark}` icons, `sidebar-show-right-symbolic` hicolor fallback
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
On startup, `main.rs` / `app.rs` determines `bundled_bin_dir` automatically via `state::model::detect_bundled_bin_dir()`:
1. Flatpak environment (`/.flatpak-info` exists): `/app/bin`.
2. AppImage environment (`APPDIR` env var set): `$APPDIR/usr/bin`.
3. Executable sibling directory: `<exe_dir>/bin`.
4. Installed distro path: `/usr/lib/dabbler/bin` (with legacy fallbacks `/usr/lib/snatch/bin` and `/usr/lib/universal-downloader/bin`).
5. Development tree fallback: `apps/linux/bin`, and debug builds (`cfg!(debug_assertions)`) permit falling back to system `PATH` binaries (`allow_system_binaries = true`) when no bundled directory is present.

---

## 4. Quiet Workbench UX, Blueprint & Flat CSS Architecture

### 4.1 Collapsible Sidebar Layout (`Adw.OverlaySplitView`) & Breakpoint
- **Window Geometry**: Default `720 × 600` with `width-request: 540`, pinned logo-free `Adw.HeaderBar` inside `Adw.ToolbarView`, and `Adw.ToastOverlay` for lightweight feedback (`"Switched to Instagram"`, `"Log copied to clipboard"`, `"Enabled Firefox cookies & retrying"`).
- **Toggleable `Downloads` Sidebar (`Adw.OverlaySplitView`)**: Uses Libadwaita's native `Adw.OverlaySplitView` (`sidebar-position: end; show-sidebar: false; min-sidebar-width: 280; max-sidebar-width: 350; sidebar-width-fraction: 0.38;`) starting collapsed by default so launch stays calm and focused:
  - **Main Content Pane**: Centered via `Adw.Clamp { maximum-size: 660; }` inside `left_pane_scroll` (`#FFFFFF` Light / `#141518` Dark), keeping Capture Area, Minimal Transfer Status, and Activity Log always visible even while the `Downloads` sidebar is closed.
  - **Collapsible Right Sidebar (`queue_rail`)**: Slightly tinted flat surface (`#F6F7F9` Light / `#101114` Dark) with a `1px` left hairline border, toggled anytime via the header `sidebar-show-right-symbolic` button or `Ctrl + Shift + D` (`win.toggle-downloads-sidebar`) and bidirectionally synced with `Adw.OverlaySplitView::show-sidebar` (supporting Escape / backdrop dismissal).
  - **Compact Narrow Overlay (`max-width: 819sp`)**: An `Adw.Breakpoint` sets `downloads_split_view.collapsed: true;` so opening the sidebar on narrow windows slides smoothly over the content with native backdrop dimming instead of cramping the form.
- **Drag-and-Drop URL Capture**: A `Gtk.DropTarget` (`glib::Type::STRING`, `gdk::DragAction::COPY`) attached to `main_window` highlights the URL input border cleanly via `.drop-active`, extracts dropped links/URI lists via `extract_dropped_url`, populates `url_entry`, and delegates auto-detect tab switching to `downloader-core`.

### 4.2 Zero-Gradient GTK 4.14 Stylesheet (`resources/style.css`)
- **Theme, High-Contrast & Reduced-Motion Classes**: `window.rs` syncs `adw::StyleManager::default()` (`System` -> `ColorScheme::Default`, `Light` -> `ForceLight`, `Dark` -> `ForceDark`) and observes `connect_dark_notify` and `connect_high_contrast_notify` to toggle `.theme-dark`/`.theme-light`, `.high-contrast`, and `.reduced-motion` (from `gtk-enable-animations`, disabling CSS transitions, `Gtk.Revealer`/`Gtk.Stack` transitions, and progress-bar pulse timers).
- **Disciplined Flat Palette**: Strictly zero gradients, zero ambient color washes, zero drop-shadow glows, and zero per-source window themes. Uses `@define-color` and `alpha()` for the flat luminance-stepped surfaces, ONE matte monochrome Primary CTA (`#18181B` Light / `#F4F4F5` Dark), and ONE calm solid blue accent (`#2563EB` Light / `#60A5FA` Dark) for focus outlines, `4px`/`2px` flat progress fills, and active status text.

### 4.3 Native GTK 4.14 / Libadwaita 1.5 Panel Components
- **Minimal Logo-Free Pinned Header**: Plain `"Dabbler"` title (`[start]`, no in-window app icon — the hicolor SVG/PNG icon remains for desktop launchers/docks only), borderless one-click Light ↔ Dark theme toggle (`toggle_theme_preference(is_dark)` flips the visible appearance, so a `System` preference never needs an extra click; icon tracks the visible appearance via `connect_dark_notify` — bundled `ud-theme-light-symbolic` sun / `ud-theme-dark-symbolic` crescent; "follow system" lives in Preferences > Appearance), borderless Preferences button (`Ctrl+,`), and a borderless `Downloads` Sidebar toggle (`sidebar-show-right-symbolic`, `Ctrl+Shift+D`, displaying a quiet numeric active count next to the icon only when collapsed and active/queued transfers exist). The header Tool Status indicator is hidden at rest (`Ready` and initial `Checking`) and appears only for `Updating…` (quiet spinner) or `Tools Issue` (`Degraded`/`Missing`, tinted and clickable -> Preferences > Tools).
- **Capture Area (`hero_card.rs`, `advanced_cookies.rs`)**:
  - Neutral flat linked `Gtk.ToggleButton` source tabs (`YouTube | Instagram`) using crisp `16×16` monochrome symbolic SVGs (`ud-youtube-symbolic` rounded-rectangle play mark and `ud-instagram-symbolic` authentic rounded-square camera outline + lens + top-right dot), calm `44px` `url_entry` with borderless inline Clear (`×`) and `Paste` (`Ctrl+Shift+V`) + Enter-to-submit, compact inline linked `Video | Audio MP3` and `1080p | 720p | 480p` (`Gtk.Revealer`, smoothly collapsed for MP3/Instagram).
  - Native `Gtk.CheckButton` (`Firefox cookies`) + quiet inline `Adw.ExpanderRow` (`advanced_cookies_expander`) displaying a muted text suffix (`· Brave` / `· cookies.txt`) when an alternate source is active, preserving strict visual mutual exclusivity and Flatpak sandbox guidance.
  - Flat subtle inline error notice (`Gtk.Revealer`) with assertive Orca announcements, quiet folder path + borderless `Change…` (`Gtk.FileDialog::select_folder` via XDG FileChooser Portal), and a single matte Primary CTA (`Download` / `Download MP3` / `Add to Queue`).
- **Minimal Transfer Status (`status_card.rs`)**:
  - Separated by a single `1px` hairline (no card box, no stepper, no telemetry chips). `Gtk.Stack` transitions cleanly between a calm single-block Idle line (`"Ready · Drop a link or press Ctrl+Shift+V to paste"` + `"Saving to <dir>"`) and the Active/Terminal view: title + quiet contextual action (`Cancel` / `Reveal in Files` / `Retry`), refined `28pt` tabular `%` + phase text, flat `4px` solid `status_progress_bar`, one plain muted tabular metadata line, and flat error notice with `Retry` + 1-click `Use Firefox Cookies & Retry`.
- **Right Downloads Sidebar (`queue_section.rs`, `queue_row.blp`)**:
  - `"Downloads"` header + quiet borderless `Clear Done` / `Clear`, minimal `2px`-underlined `All · Active · History` `Gtk.ToggleButton` tabs, calm empty state, and airy hairline-separated rows (`16px` monochrome source icon, title, single quiet `<format> · <status>` metadata line with semantic color on the status word only, `2px` flat progress hairline on active rows, and accessible borderless icon quick-actions).
- **Quiet Activity Log (`activity_log.rs`)**:
  - Bottom `Adw.ExpanderRow` (`activity_log_expander`) showing `"Activity Log"` / `"Activity Log (N)"` + borderless `Copy`, expanding into a flat calm monospace `Gtk.TextView` (`#F6F7F9` Light / `#0E0F12` Dark) with restrained `Gtk.TextTag` error/warning tinting only (clipboard output remains clean plain text).
- **Preferences Dialog (`preferences_dialog.rs`, `preferences_dialog.blp`)**:
  - **General** (Storage & Appearance, Download Defaults, Queue & Runtime) and **Tools** (quiet sidecar health summary, Refresh, matte `Check for yt-dlp Updates` button, and clean binary rows with availability icons (`object-select-symbolic` / `dialog-warning-symbolic`), plain tabular version text, and selectable monospace resolved paths).
- **Reveal in Files & Accessibility**:
  - Calls D-Bus `org.freedesktop.FileManager1.ShowItems` (or `ShowFolders` fallback) via `gio::DBusProxy`, falling back to `gtk::FileLauncher` (`open_containing_folder` / `launch`).
  - All icon-only controls and inputs expose explicit accessible names via `AccessibleExtManual::update_property`, and inline errors / download completions / failures emit `AccessibleExt::announce` announcements for Orca.

### Icon Theme Compatibility (GNOME Adwaita, KDE Breeze, others)
- `app.rs` registers `IconTheme::add_resource_path("/io/github/moemohammad/Dabbler/icons/hicolor")`. GTK treats resource paths as **hicolor roots**, so the path must directly contain the size directories (`scalable/actions/…`); pointing at `…/icons` silently loses every bundled icon.
- Only use themed icon names that exist in **both** Adwaita and Breeze (e.g. `object-select-symbolic`, not `emblem-ok-symbolic`, which Adwaita 47+ dropped; never the non-existent `dark-mode-symbolic`). On KDE Plasma, GTK apps resolve icons from Breeze.
- Avoid Breeze `applets/48` icons such as `weather-clear-symbolic`: they are built from strokes + `<use>` clones, which GTK's symbolic recoloring renders as a solid dot. The theme switcher therefore ships its own filled-path `ud-theme-*-symbolic` SVGs. Bundled symbolic SVGs must use filled paths only (no strokes, `<use>`, or `<style>`), single `fill="#2e3436"`, `16×16` viewBox.
- When a desired name is missing from a major theme, ship an original fallback SVG under `resources/icons/hicolor/scalable/actions/` with the same name (currently `sidebar-show-right-symbolic`, absent from Breeze). The active theme's icon still wins when it exists; the bundled hicolor copy only fills gaps. Register new files in both `resources.gresource.xml` and `build.rs` `EXTRA_RESOURCE_FILES`.

---

## 5. Packaging & Sandbox Trade-Offs

Linux users expect clean distribution options. Each format has distinct trade-offs around browser cookie access:

| Format | Target Audience | Sidecar Bundling | Browser Cookie Access |
|---|---|---|---|
| **AppImage (`x86_64` / `aarch64`)** | Universal Linux (works on Ubuntu, Fedora, Arch, Mint out of the box) | Bundles `yt-dlp`, `ffmpeg`, `ffprobe`, `deno` inside `$APPDIR/usr/bin` | **Full native access** to native, Snap, and Flatpak browser profiles (`~/.mozilla`, `~/.config`, `~/snap`, `~/.var/app`). |
| **Flatpak (Flathub-ready)** | GNOME / Fedora Silverblue / SteamOS / immutable distros | Uses Freedesktop FFmpeg extension + bundles `yt-dlp` & `deno` in `/app/bin` | Requires explicit read-only filesystem overrides in manifest (or user opt-in via Flatseal) for `~/.mozilla/firefox:ro`, `~/.config/mozilla/firefox:ro`, etc., plus always supports Netscape `cookies.txt` via XDG FileChooser Portal! |
| **`.deb` / `.rpm` (Optional v1.1)** | Native distro package managers | Bundles `yt-dlp` + `deno` in `/usr/lib/dabbler/bin` and declares `ffmpeg` dependency (or bundles static `ffmpeg`) | **Full native access** to all browser profiles. |

> **Recommendation for v1 Release**: Ship **AppImage** (zero sandbox friction for Firefox/Chromium cookies across every distro) **and** **Flatpak** (with read-only Firefox profile permission + documented Flatseal instructions for Chromium browsers in the UI help note).

---

## 6. Build, Lint & Test Commands

```bash
# Prerequisites (Debian/Ubuntu 24.04 example)
# sudo apt install libgtk-4-dev libadwaita-1-dev blueprint-compiler pkg-config libglib2.0-dev-bin xvfb
# Fedora: sudo dnf install gtk4-devel libadwaita-devel blueprint-compiler glib2-devel

# 1. Fetch Linux sidecars into apps/linux/bin (for local dev)
python3 scripts/fetch-sidecars.py --platform linux

# 2. Build & run Linux app directly via Cargo workspace
cargo run -p universal-downloader-linux

# 3. Run pure-Rust GTK-free presenter tests on any OS (macOS, Windows, Linux)
cargo test -p universal-downloader-linux --no-default-features

# 4. Run full unit & headless GTK4/Libadwaita template smoke tests under Xvfb
xvfb-run -a cargo test -p universal-downloader-linux

# 5. Clippy & formatting check across workspace
cargo fmt --all -- --check
cargo clippy -p universal-downloader-linux --all-targets -- -D warnings
```

### Local User Install (no root)
After `cargo build --release -p universal-downloader-linux` and fetching sidecars, install per-user so the `<exe_dir>/bin` sidecar lookup works (`std::env::current_exe()` resolves symlinks):

```bash
APPID=io.github.moemohammad.Dabbler; LIB=~/.local/lib/dabbler
install -Dm755 target/release/dabbler $LIB/dabbler
install -Dm755 -t $LIB/bin apps/linux/bin/{yt-dlp,ffmpeg,ffprobe,deno}
ln -sfn $LIB/dabbler ~/.local/bin/dabbler
sed "s|^Exec=dabbler|Exec=$HOME/.local/bin/dabbler|" apps/linux/data/$APPID.desktop.in > ~/.local/share/applications/$APPID.desktop
for s in 128x128 256x256 512x512 scalable; do ext=png; [ $s = scalable ] && ext=svg
  install -Dm644 apps/linux/resources/icons/hicolor/$s/apps/$APPID.$ext ~/.local/share/icons/hicolor/$s/apps/$APPID.$ext; done
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor; update-desktop-database ~/.local/share/applications
```
