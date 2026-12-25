# 0002: Pure GTK4 DE-Adaptive Linux UI (Dropping Libadwaita)

- **Status**: Accepted
- **Date**: 2026-12-17
- **Related Docs**: [LINUX.md](../platforms/LINUX.md), [UI_UX_SPEC.md](../specs/UI_UX_SPEC.md), [ARCHITECTURE.md](../ARCHITECTURE.md), [ADR-0001](0001-native-uis-and-rust-core.md)

## Context

Dabbler's initial Linux frontend used `gtk4` + `libadwaita`. While Libadwaita provides polished GNOME HIG primitives out of the box, it enforces two GNOME-specific behaviors across all Linux desktops:

1. **Forced Client-Side Decorations (CSD)**: `Adw.ApplicationWindow` and `Adw.PreferencesDialog` mandate GNOME-style CSD header bars and in-window sheets rather than native Server-Side Decorations (SSD) on KDE Plasma (KWin), XFCE, Cinnamon, MATE, or borderless windows on tiling Wayland compositors (Hyprland, Sway, niri).
2. **Forced Adwaita Theme**: Libadwaita ignores system GTK4 themes (such as KDE Plasma's `Breeze-GTK` and `~/.config/gtk-4.0/colors.css`, Cinnamon's `Mint-Y`, or XFCE's `Greybird`) and leaves apps feeling out of place on non-GNOME desktops.

## Decision

Remove `libadwaita` from `apps/linux` and build the Linux frontend on **pure GTK4 (`gtk4 >= 4.14`)** with runtime Desktop Environment detection and XDG Desktop Portal integration:

1. **Runtime DE Detection (`state::desktop::DesktopEnvironment`)**: Inspects `DABBLER_DE` (optional override), `XDG_CURRENT_DESKTOP`, and `DESKTOP_SESSION` to classify the session into `Gnome`, `Kde`, `Traditional` (XFCE/Cinnamon/MATE/LXQt/COSMIC), `Tiling` (Hyprland/Sway/i3/niri/etc.), or `Other`.
2. **Adaptive Window Chrome**:
   - **GNOME**: Attaches `Gtk.HeaderBar` as the window's CSD titlebar (`window.set_titlebar`, `show-title-buttons = true`) for both the main window and Preferences window.
   - **KDE Plasma / Traditional / Other**: Leaves window decorations to the compositor/WM (native KWin/Xfwm/Muffin SSD titlebar) and renders a slim `.ssd-toolbar` inside the window without duplicating the `"Dabbler"` title text.
   - **Tiling WMs**: Uses SSD/borderless window chrome with `show-title-buttons = false` and keeps `"Dabbler"` visible in the compact top strip.
3. **Live XDG Desktop Portal Appearance & Accent Sync (`platform::desktop::AppearanceMonitor`)**: Queries and subscribes to `org.freedesktop.portal.Settings` (`org.freedesktop.appearance`: `color-scheme`, `accent-color`, `contrast`, `reduced-motion`), derives WCAG AA (`>= 4.5:1`) Light/Dark accent tokens from the desktop's live accent color, and dynamically probes `gtk-interface-color-scheme` (GTK 4.20+) with fallback to `gtk-application-prefer-dark-theme` (GTK 4.14).
4. **Native System Theme Inheritance**: On non-GNOME desktops when the app matches the OS Light/Dark mode (`.theme-follows-system`), surfaces and borders inherit `@theme_bg_color`, `@theme_base_color`, `@theme_fg_color`, and `@borders` from the active GTK4 theme (e.g., Breeze-GTK on KDE Plasma). When the user toggles Light/Dark opposite to the OS, `.theme-follows-system` is removed and Dabbler's self-contained WCAG AA palette takes over with explicit contrast guards.
5. **Pure-GTK4 Primitives**: Replace `Adw.Clamp` with `ClampBin`, `Adw.OverlaySplitView` + `Adw.Breakpoint` with a responsive inline/overlay `Gtk.Overlay` + `Gtk.Revealer` sidebar driven by `GdkSurface::layout` (`>= 820px` inline, `< 820px` overlay with backdrop + Escape dismissal), `Adw.ToastOverlay` with a `Gtk.Overlay` toast pill, `Adw.ExpanderRow` with `Gtk.Expander`, and `Adw.PreferencesDialog` with a transient `Gtk.Window`.

## Alternatives Considered

1. **Keep Libadwaita + add DE CSS overrides** — Easier, but `Adw.ApplicationWindow` still forces CSD on KDE/tiling WMs and Libadwaita still overrides Breeze-GTK/system themes.
2. **Add a separate Qt 6 / Kirigami frontend for KDE** — Achieves 100% Qt/Kirigami fidelity on Plasma, but doubles Linux UI maintenance, build toolchains (`cxx-qt`/Qt6), and packaging complexity.

## Consequences

- Single Rust crate and single ELF binary adapts cleanly across GNOME, KDE Plasma, XFCE, Cinnamon, MATE, COSMIC, and tiling compositors.
- Drops the `libadwaita-1` build and runtime dependency across `.deb`, AppImage, and CI (`ubuntu-24.04`).
- *(Superseded 2026-12-25: Linux ships as an AppImage only; the Flatpak manifest and `.deb` metadata were removed.)* Flatpak manifest adds `--filesystem=xdg-config/gtk-4.0:ro` so KDE Plasma's `kde-gtk-config` colors pass into sandboxed runs.
- Custom `ClampBin` and responsive inline/overlay sidebar code are owned directly in `apps/linux/src/ui/` and covered by automated unit and headless GTK4 smoke tests.
