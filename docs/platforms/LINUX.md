# Linux Platform Architecture & Structure

- **Status**: Active
- **Last Updated**: 2026-12-26
- **Scope**: `apps/linux/`
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [ADR-0002](../decisions/0002-pure-gtk4-de-adaptive-linux-ui.md), [FFI_CONTRACT.md](../specs/FFI_CONTRACT.md), [UI_UX_SPEC.md](../specs/UI_UX_SPEC.md), [COOKIES_AND_AUTH.md](../specs/COOKIES_AND_AUTH.md), [SIDECAR_BINARIES.md](../specs/SIDECAR_BINARIES.md)

---

## 1. Platform Overview & Requirements

- **UI Framework**: **Pure GTK4** (`gtk4` crate `0.11.x`, feature `v4_14`, zero Libadwaita dependency) + **Blueprint (`.blp`)** declarative UI templates, written in **Rust**.
- **Core Integration**: `apps/linux` is a member crate (`universal-downloader-linux`) of the root Cargo workspace and links **`crates/downloader-core` directly as a native Rust dependency** — zero FFI marshaling, zero generated bindings, single compiled ELF binary.
- **Display Servers**: Full native **Wayland** and **X11** support via GTK4.
- **DE-Adaptive Desktop Integration**: Detects the active Linux desktop environment at startup (`DABBLER_DE` override → `XDG_CURRENT_DESKTOP` → `DESKTOP_SESSION`) and adapts window chrome, geometry, and system theme integration automatically:
  - **GNOME / Pantheon / Budgie (`de-gnome`)**: Native CSD `Gtk.HeaderBar` as window titlebar (`show-title-buttons = true`) with Quiet Workbench flat surfaces.
  - **KDE Plasma (`de-kde`)**: Native KWin **SSD titlebar** (no duplicate CSD header), slim in-window toolbar, sharper Breeze-aligned radii (`4–5px`), live **Breeze-GTK** surface inheritance (`@theme_bg_color` / `@theme_base_color` / `@theme_fg_color` / `@borders`), and live Plasma accent color from XDG Desktop Portal.
  - **Traditional Desktops (`de-traditional` — XFCE, Cinnamon, MATE, LXQt, COSMIC)**: Native WM **SSD titlebar**, slim toolbar, balanced `6px` radii, and system GTK4 theme surface inheritance.
  - **Tiling WMs (`de-tiling` — Hyprland, Sway, i3, niri, river)**: Clean borderless/SSD chrome with zero CSD window buttons, compact `34px` toolbar showing `"Dabbler"`, and crisp `4px` radii.
  - **Other (`de-other`)**: Safe SSD default respecting the active GTK4 theme.
- **Minimum Runtime**: GTK `>= 4.14` (Ubuntu 24.04+ / Fedora 40+ / Arch).
- **Strict Ubuntu 24.04 / CI Compatibility**: Templates and stylesheets strictly avoid GTK 4.16+ CSS features (`color-mix()`, CSS `--custom-properties`, `@media (prefers-color-scheme: ...)`). On GTK 4.20+, `AppearanceMonitor` sets `gtk-interface-color-scheme`, looked up at runtime (`gtk-application-prefer-dark-theme` on older GTK), always to the effective `dark` or `light` because GTK draws its stock theme light for `default` even on a dark system, to eliminate deprecation warnings while remaining 100% compatible with Ubuntu 24.04.

---

## 2. Project Directory Structure (`apps/linux/`)

```text
apps/linux/
├── Cargo.toml                               # Workspace member depending directly on downloader-core, gtk4 (v4_14), async-channel
├── build.rs                                 # Compiles Blueprint (.blp) -> .ui & bundles GResources (tracks Dabbler SVG/PNG icons)
├── src/
│   ├── lib.rs                               # Crate root (exports GTK-free state::{desktop,model} for cross-OS unit testing)
│   ├── main.rs                              # gtk::Application init, GResource registration
│   ├── app.rs                               # UniversalDownloaderApp shell (AppearanceMonitor, actions, shortcuts, shutdown hook, post-update AppImage relaunch)
│   ├── state/
│   │   ├── mod.rs
│   │   ├── app_update.rs                    # GTK-free self-update presenter: banner message/actions, Preferences status line
│   │   ├── desktop.rs                       # GTK-free DE detection (`DesktopEnvironment`), chrome policy & WCAG AA portal accent math
│   │   ├── model.rs                         # GTK-free presenter model (QueueFilter, restrained log classifier, Firefox retry, reveal fallback)
│   │   ├── bridge.rs                        # Subscribes to DownloaderService events -> async-channel -> glib MainContext
│   │   └── store.rs                         # Main-thread UI store (shares one `Rc<UiModel>` with listeners, never a copy per event) syncing widgets, filter tabs, Firefox retry recovery, queue & settings
│   ├── ui/
│   │   ├── mod.rs
│   │   ├── clamp_bin.rs                     # Pure-GTK4 centered max-width container (`660px`, replacing `Adw.Clamp`)
│   │   ├── window.rs                        # GtkApplicationWindow Quiet Workbench, DE-adaptive CSD/SSD chrome, responsive inline/overlay sidebar, toast pill, DnD
│   │   ├── hero_card.rs                     # Capture area: flat segmented source/format/resolution, calm 44px URL field, Firefox check, matte CTA
│   │   ├── advanced_cookies.rs              # Quiet inline GtkExpander + GtkDropDowns for alternate browser & cookies.txt with mutual exclusivity
│   │   ├── status_card.rs                   # Minimal Transfer Status: quiet Idle line / active 28pt tabular %, flat 4px bar, 1 meta line, error notice
│   │   ├── progress_indicator.rs            # Shared bar driver: exact fraction, indeterminate pulse, static fill under Reduced Motion
│   │   ├── queue_section.rs                 # Collapsible Downloads sidebar: underline All · Active · History tabs, Clear, airy hairline-separated rows
│   │   ├── update_banner.rs                 # Self-update banner (Revealer + accent-tinted card, progress bar, action buttons)
│   │   ├── activity_log.rs                  # Quiet bottom GtkExpander + flat monospace GtkTextView with error/warning TextTags + Copy overlay button
│   │   ├── prefs_row.rs                     # `$DabblerPrefsRow`: title, subtitle & control of one Preferences setting (names the control for Orca)
│   │   └── preferences_dialog.rs            # DE-adaptive GtkWindow Preferences (General + Tools incl. App Updates group, GNOME CSD vs SSD native titlebar)
│   └── platform/
│       ├── mod.rs
│       ├── desktop.rs                       # Live XDG Desktop Portal `org.freedesktop.portal.Settings` monitor (`color-scheme`, `accent-color`, `contrast`, `reduced-motion`)
│       ├── file_dialogs.rs                  # GtkFileDialog (native XDG FileChooser Portal for folders & cookies.txt)
│       ├── file_manager.rs                  # org.freedesktop.FileManager1.ShowItems via D-Bus (Reveal in Files) + fallback
│       └── notifications.rs                 # gio::Notification via XDG Notification Portal on completion/failure
├── resources/
│   ├── resources.gresource.xml              # Lists compiled .ui files, style.css, Dabbler icons, and symbolic SVG icons
│   ├── style.css                            # Flat, zero-gradient GTK 4.14 DE-adaptive stylesheet (@define-color, alpha(), .de-*, .theme-follows-system)
│   ├── ui/
│   │   ├── window.blp                       # Pure-GTK4 Quiet Workbench (720x600, inline/overlay Downloads sidebar, toast pill)
│   │   ├── preferences_dialog.blp           # Pure-GTK4 Blueprint template for Preferences window (General + Tools)
│   │   ├── tool_row.blp                     # One managed binary on Preferences > Tools (yt-dlp, FFmpeg, Deno)
│   │   └── queue_row.blp                    # Pure-GTK4 Blueprint template for airy Downloads sidebar row (16px icon, single metadata line, 2px bar)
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
│   ├── gtk_smoke.rs                         # Headless pure-GTK4 template, CSS, DE-chrome, ClampBin, main column centering, live controller & playlist progress smoke tests (run under xvfb-run)
│   └── ui_stress.rs                         # Live pure-GTK4 layout, hit-testing (`Widget::pick`), resize/breakpoint, overlay backdrop, worst-case wrapping, DE/theme, and Preferences stress tests
└── packaging/
    └── appimage/
        └── build-appimage.sh                # AppImage bundle script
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
1. AppImage environment (`APPDIR` env var set): `$APPDIR/usr/bin`.
2. Executable sibling directory: `<exe_dir>/bin`.
3. Development tree fallback: `apps/linux/bin`, and debug builds (`cfg!(debug_assertions)`) permit falling back to system `PATH` binaries (`allow_system_binaries = true`) when no bundled directory is present.

---

## 4. Quiet Workbench UX, DE Adaptation & Pure-GTK4 CSS Architecture

### 4.1 DE-Adaptive Window Chrome & Responsive Downloads Sidebar
- **Window Geometry**: Default `720 × 600` with `width-request: 540`, `Gtk.Overlay` hosting a lightweight 3-second transient toast pill (`"Switched to Instagram"`, `"Log copied to clipboard"`, `"Enabled Firefox cookies & retrying"`).
- **DE-Adaptive Header / Titlebar (`configure_window_chrome`)**:
  - **GNOME (`use_csd() == true`)**: Detaches `header_bar` from `window_root_box`, enables title buttons, and attaches it via `window.set_titlebar(Some(&header_bar))` with `"Dabbler"` visible at `[start]`.
  - **KDE Plasma / XFCE / Cinnamon / MATE / Other (`use_csd() == false`)**: Leaves `window.titlebar()` unset so KWin / Xfwm / Muffin draws a genuine native OS titlebar (`"Dabbler"` + native window controls), and renders `header_bar` inside the window as a slim `.ssd-toolbar` with `show-title-buttons = false` and the duplicate `"Dabbler"` label hidden.
  - **Tiling WMs (`Hyprland`, `sway`, `i3`, `niri`, etc.)**: Leaves `window.titlebar()` unset (`show-title-buttons = false`) so the compositor draws clean tiling borders with zero redundant window buttons, while keeping `"Dabbler"` visible in the compact top strip.
  - **Manual Override**: Set `DABBLER_DE=gnome|kde|tiling|xfce|other` to force a specific DE profile for testing or personal preference.
- **Responsive Pure-GTK4 `Downloads` Sidebar**:
  - Uses `Gtk.Overlay` + `inline_sidebar_revealer` + `overlay_sidebar_revealer` + dimmed `overlay_backdrop` (`GestureClick` on primary press + `Escape` dismissal) driven by idle-deferred `GdkSurface::layout` notifications. `queue_rail`, `inline_sidebar_revealer`, and `overlay_sidebar_revealer` all set `hexpand: false` so inner expanding labels cannot steal half the window width (keeping the sidebar fixed at `320px`, the overlay backdrop flush across the full non-sidebar area with zero dead zones, and `left_pane_scroll` full-width when closed). Closing the overlay immediately clears `can-target` so the main form is clickable during slide-out, and capture-targeting actions (`Ctrl+L`, `Ctrl+Shift+V`, `Ctrl+1`/`2`, URL drop, or loading a history link) auto-dismiss the narrow overlay drawer. The breakpoint uses the window's own width, because on GNOME the surface also includes the shadows:
    - **`width >= 820px`**: `queue_rail` mounts inline beside `left_pane_scroll` (`320px` width) and automatically opens when the window starts wide or crosses above `820px` (while respecting manual `Ctrl+Shift+D` / button toggles within the same width bucket).
    - **`width < 820px`**: `queue_rail` reparents cleanly into the right overlay drawer and auto-collapses when crossing below `820px` so narrow windows stay uncluttered.
  - **Main Content Pane**: Centered via pure-GTK4 `ClampBin` (`maximum_size: 660`) inside `left_pane_scroll`, keeping Capture Area, Minimal Transfer Status, and Activity Log always visible even while the `Downloads` sidebar is closed.
- **Drag-and-Drop URL Capture**: A `Gtk.DropTarget` (`glib::Type::STRING`, `gdk::DragAction::COPY`) attached to `main_window` highlights the URL input border cleanly via `.drop-active`, extracts dropped links/URI lists via `extract_dropped_url`, populates `url_entry`, and delegates auto-detect tab switching to `downloader-core`.

### 4.2 Zero-Gradient DE-Adaptive GTK 4.14 Stylesheet (`resources/style.css`)
- **Live XDG Desktop Portal Sync (`platform/desktop.rs`)**: `AppearanceMonitor` queries `org.freedesktop.portal.Settings` (`org.freedesktop.appearance`: `color-scheme`, `accent-color`, `contrast`, `reduced-motion`) on startup and subscribes to live `SettingChanged` D-Bus signals. Until the portal answers, GTK's own setting decides Light/Dark: `gtk-interface-color-scheme` on GTK 4.20+, else `gtk-application-prefer-dark-theme`.
- **Dynamic Portal Accent Color**: When the desktop reports an `accent-color` (e.g., Plasma Breeze `#3DAEE9` or GNOME 47+ accent), `accent_pair_for_portal()` derives WCAG AA (`>= 4.5:1`) Light and Dark variants and injects `@define-color qw_accent_light` / `@define-color qw_accent_dark` via a higher-priority `CssProvider`. A unit test holds the stylesheet's own text colours to the same ratio on every surface.
- **Native System Theme Inheritance (`.theme-follows-system`)**: On non-GNOME DEs when the effective appearance matches the OS appearance, surfaces, inputs, hairlines, and preferences groups inherit `@theme_bg_color`, `@theme_base_color`, `@theme_fg_color`, and `@borders` from the active GTK4 theme (such as Breeze-GTK on KDE Plasma or Mint-Y on Cinnamon). When the user toggles the app to the opposite Light/Dark mode of the OS, `.theme-follows-system` is removed and Dabbler's self-contained WCAG AA palette + contrast guards take over so text and controls stay crisp.
- **Disciplined Flat Palette**: Strictly zero gradients, zero ambient color washes, zero drop-shadow glows, and zero per-source window themes.

### 4.3 Pure-GTK4 Panel Components
- **Minimal Top Bar**: Plain `"Dabbler"` title (shown on GNOME CSD and Tiling WMs; delegated to native OS titlebar on KDE/Traditional SSD), borderless one-click Light ↔ Dark theme toggle (icon tracks visible appearance via `AppearanceMonitor`; "Follow system" lives in Preferences > Appearance), borderless Preferences button (`Ctrl+,`), and a borderless `Downloads` Sidebar toggle (`sidebar-show-right-symbolic`, `Ctrl+Shift+D`, displaying a quiet numeric active count next to the icon only when collapsed and active/queued transfers exist). The Tool Status indicator is hidden at rest (`Ready` and initial `Checking`) and appears only for `Updating…` or `Tools Issue`.
- **Capture Area (`hero_card.rs`, `advanced_cookies.rs`)**:
  - Neutral flat linked `Gtk.ToggleButton` source tabs (`YouTube | Instagram`) using crisp `16×16` monochrome symbolic SVGs (`ud-youtube-symbolic` and `ud-instagram-symbolic`), calm `44px` `url_entry` with borderless inline Clear (`×`) and `Paste` (`Ctrl+Shift+V`) + Enter-to-submit, compact inline linked `Video | Audio MP3` and `1080p | 720p | 480p` (`Gtk.Revealer`).
  - Native `Gtk.CheckButton` (`Firefox cookies`) + quiet inline `Gtk.Expander` (`advanced_cookies_expander`) with native `Gtk.DropDown` selectors and muted text suffix (`· Brave` / `· cookies.txt`), preserving strict visual mutual exclusivity.
  - Flat subtle inline error notice (`Gtk.Revealer`) with assertive Orca announcements, quiet folder path + borderless `Change…` (`Gtk.FileDialog::select_folder` via XDG FileChooser Portal), and a single matte Primary CTA (`Download` / `Download MP3` / `Add to Queue`). A typed folder path is saved (and the folder created) on Enter or when the field loses focus inside the window. Switching to another window keeps it as a draft.
- **Minimal Transfer Status (`status_card.rs`)**:
  - Separated by a single `1px` hairline (`Gtk.Stack` transitioning between calm Idle line and Active/Terminal view with `28pt` tabular `%`, flat `4px` `status_progress_bar`, single metadata line, and flat error notice with `Retry` + 1-click `Use Firefox Cookies & Retry`). The Firefox button follows the failed job's hint, not the form's `Firefox cookies` checkbox: `Retry` repeats the job's original cookie choice, so ticking the box must not remove the button that works.
- **Right Downloads Sidebar (`queue_section.rs`, `queue_row.blp`)**:
  - `"Downloads"` header + quiet borderless `Clear Done` (All: finished session jobs) / `Clear` (History: finished session jobs and saved history), minimal `2px`-underlined `All · Active · History` `Gtk.ToggleButton` tabs, calm empty state, and airy hairline-separated rows.
  - Rows are keyed by job id and updated in place. Progress arrives up to 10 times a second, so rebuilding a row would drop a click in progress, hover and keyboard focus.
- **Playlist Progress (`state/model.rs`, `progress_indicator.rs`)**:
  - `display_percent` turns the core's per-entry `percent`, `playlist_index` and `playlist_count` into one overall value for the readout, `status_progress_bar` and the row's `row_micro_progress`, following [transfer status](../specs/UI_UX_SPEC.md#33-minimal-transfer-status-section-middle-of-left-main-pane). All yt-dlp parsing stays in the core.
  - Both bars share `ProgressIndicator`. It pulses only when nothing is measurable and rests at 25% when `AppearanceMonitor` reports Reduced Motion (portal or `gtk-enable-animations`), including when that changes mid-download.
  - Both fills set `margin: 0`. GTK's default theme uses `-1px` to overlap a trough border these bars do not have, which logged negative-width warnings at 0%.
- **Quiet Activity Log (`activity_log.rs`)**:
  - Bottom `Gtk.Expander` (`activity_log_expander`) with an overlay borderless `Copy` button (avoiding accidental toggle propagation and sized inside the title row clearance above `log_scroll`), expanding into a flat calm monospace `Gtk.TextView` with restrained `Gtk.TextTag` error/warning tinting, chosen by how `downloader-core` starts its error and warning lines.
  - New lines are appended and lines past the core's cap are dropped from the top (skipping zero-length deletes so GTK 4.24 preserves selections). Auto-scroll defers `vadjustment.set_value` to idle so `GtkTextView` does not drop the offset while its own handler is blocked, and follows new lines only while at the bottom.
- **Preferences Window (`preferences_dialog.rs`, `preferences_dialog.blp`)**:
  - Native `Gtk.Window` (`modal`, `transient_for` main window, `Escape` to close, GNOME CSD headerbar vs SSD OS titlebar + borderless `General | Tools` underline tabs) across **General** and **Tools** pages using native `Gtk.DropDown`, `Gtk.Switch`, `Gtk.SpinButton`, and selectable monospace tool paths. When a change cannot be saved, the control returns to the saved value and `pref_error_notice` above the pages says why, because the main window's toast is hidden behind this modal window.
- **Reveal in Files & Accessibility**:
  - Calls D-Bus `org.freedesktop.FileManager1.ShowItems` (or `ShowFolders` fallback) via `gio::DBusProxy`, falling back to `gtk::FileLauncher` (`open_containing_folder` / `launch`), and to a toast if that fails or the folder is gone too.
  - All icon-only controls and inputs expose explicit accessible names via `AccessibleExtManual::update_property`. In Preferences, `PrefsRow` names each switch and spin button after its visible title. Dropdowns go through `ui::label_drop_down`, which keeps the selected value in the name because GTK before 4.22 exposes it nowhere else. Preferences rows are not focusable, so Tab goes straight to the controls. Inline errors and unsaved preferences emit `AccessibleExt::announce` announcements for Orca. So does every download that completes or fails, also when another job is the one on screen: `window.rs` announces from the store's per-job event, through a label, because GTK crashes on `announce` for a window when no accessibility bus is running.

### Icon Theme Compatibility (GNOME Adwaita, KDE Breeze, others)
- `app.rs` registers `IconTheme::add_resource_path("/io/github/moemohammad/Dabbler/icons/hicolor")`. GTK treats resource paths as **hicolor roots**, so the path must directly contain the size directories (`scalable/actions/…`); pointing at `…/icons` silently loses every bundled icon.
- Only use themed icon names that exist in **both** Adwaita and Breeze (e.g. `object-select-symbolic`, not `emblem-ok-symbolic`, which Adwaita 47+ dropped; never the non-existent `dark-mode-symbolic`). On KDE Plasma, GTK apps resolve icons from Breeze.
- Avoid Breeze `applets/48` icons such as `weather-clear-symbolic`: they are built from strokes + `<use>` clones, which GTK's symbolic recoloring renders as a solid dot. The theme switcher therefore ships its own filled-path `ud-theme-*-symbolic` SVGs. Bundled symbolic SVGs must use filled paths only (no strokes, `<use>`, or `<style>`), single `fill="#2e3436"`, `16×16` viewBox.
- When a desired name is missing from a major theme, ship an original fallback SVG under `resources/icons/hicolor/scalable/actions/` with the same name (currently `sidebar-show-right-symbolic`, absent from Breeze). The active theme's icon still wins when it exists; the bundled hicolor copy only fills gaps. Register new files in `resources.gresource.xml`.

---

## 5. Packaging

Dabbler ships for Linux as an **AppImage** only (owner decision, 2026-12-25). It runs on any distro with GTK `>= 4.14` and has unsandboxed access to native, Snap and Flatpak **browser** profiles (`~/.mozilla`, `~/.config`, `~/snap`, `~/.var/app`). It bundles `yt-dlp`, `ffmpeg`, `ffprobe`, `deno` and their `sidecars-manifest.json` in `$APPDIR/usr/bin`. The manifest gives the tool versions without running the tools: the AppImage mounts at a new path each launch, so the core's probe cache never matches there. Don't add Flatpak, `.deb` or `.rpm` packaging unless asked.

> **Current GitHub Releases**: `.github/workflows/release.yml` ships `Dabbler-<version>-x86_64.AppImage` (built by `.github/workflows/linux.yml` via `apps/linux/packaging/appimage/build-appimage.sh`). `aarch64` AppImages are not published yet. PRs only build the AppImage when they change packaging files ([RELEASES_AND_VERSIONING.md §7.2](../specs/RELEASES_AND_VERSIONING.md#72-what-pull-requests-build)).

> **App self-update** ([APP_UPDATES.md](../specs/APP_UPDATES.md)): only the AppImage updates itself. When `$APPIMAGE` points at a file in a writable folder, **Update** downloads the new `Dabbler-<version>-x86_64.AppImage`, checks it against `SHA256SUMS`, and renames it over `$APPIMAGE`. **Restart to update** then quits GTK, and `UniversalDownloaderApp::run` launches the replaced file once `app.run()` returns. That ordering is needed because GApplication uniqueness would otherwise hand activation back to the dying instance. Entries under the old `$APPDIR` are removed from `PATH` and `XDG_DATA_DIRS` first. Source and `cargo install` builds are notify-only: the banner's **Download** button opens the release page. Debug builds honor `DABBLER_UPDATE_FEED_URL` to test against a local fake feed.

---

## 6. Build, Lint & Test Commands

```bash
# Prerequisites (Debian/Ubuntu 24.04 example — no libadwaita required)
# sudo apt install libgtk-4-dev blueprint-compiler pkg-config libglib2.0-dev-bin xvfb
# Fedora: sudo dnf install gtk4-devel blueprint-compiler glib2-devel

# 1. Fetch Linux sidecars into apps/linux/bin (for local dev)
python3 scripts/fetch-sidecars.py --platform linux

# 2. Build & run Linux app directly via Cargo workspace (auto-detects DE; override with DABBLER_DE=kde|gnome|tiling|xfce)
cargo run -p universal-downloader-linux

# 3. Run pure-Rust GTK-free presenter & DE detection tests on any OS (macOS, Windows, Linux)
cargo test -p universal-downloader-linux --no-default-features

# 4. Run full unit & headless pure-GTK4 smoke tests under Xvfb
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
install -Dm644 -t $LIB/bin apps/linux/bin/sidecars-manifest.json
ln -sfn $LIB/dabbler ~/.local/bin/dabbler
sed "s|^Exec=dabbler|Exec=$HOME/.local/bin/dabbler|" apps/linux/data/$APPID.desktop.in > ~/.local/share/applications/$APPID.desktop
for s in 128x128 256x256 512x512 scalable; do ext=png; [ $s = scalable ] && ext=svg
  install -Dm644 apps/linux/resources/icons/hicolor/$s/apps/$APPID.$ext ~/.local/share/icons/hicolor/$s/apps/$APPID.$ext; done
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor; update-desktop-database ~/.local/share/applications
```
