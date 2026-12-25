//! Pure-Rust, GTK-free Linux Desktop Environment detection, chrome policy, and XDG Portal
//! appearance / accent-color helpers.
//!
//! Kept outside the `gui` feature so every DE classification rule, theme resolution case, and
//! WCAG contrast adjustment is unit-tested on every OS (`cargo test --no-default-features`).

use downloader_core::ThemePreference;

/// Window width threshold (in logical pixels) matching `docs/specs/UI_UX_SPEC.md` §2.1:
/// `>= 820px` displays the Downloads sidebar inline; `< 820px` presents it as an overlay drawer.
pub const SIDEBAR_INLINE_BREAKPOINT_PX: i32 = 820;

/// Detected Linux desktop environment family governing window chrome, CSS geometry tokens,
/// and system-theme integration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopEnvironment {
    /// GNOME and CSD-first GTK desktops (GNOME, Pantheon, Budgie, Phosh).
    Gnome,
    /// KDE Plasma (KWin SSD titlebar, Breeze-GTK surfaces, sharper radii).
    Kde,
    /// Traditional SSD desktops (XFCE, Cinnamon, MATE, LXQt, LXDE, COSMIC, Deepin, etc.).
    Traditional,
    /// Tiling Wayland/X11 compositors (Hyprland, Sway, i3, niri, river, etc.).
    Tiling,
    /// Unrecognized or unset desktop environment (safe SSD default).
    Other,
}

impl DesktopEnvironment {
    /// Detect the current desktop environment from process environment variables:
    /// 1. `DABBLER_DE` (explicit override for testing or user preference)
    /// 2. `XDG_CURRENT_DESKTOP` (colon-separated Freedesktop standard)
    /// 3. `DESKTOP_SESSION` (fallback)
    pub fn detect_from_env() -> Self {
        let override_var = std::env::var("DABBLER_DE").ok();
        let xdg_current = std::env::var("XDG_CURRENT_DESKTOP").ok();
        let desktop_session = std::env::var("DESKTOP_SESSION").ok();
        detect_desktop_environment_from(
            override_var.as_deref(),
            xdg_current.as_deref(),
            desktop_session.as_deref(),
        )
    }

    /// Whether the app should attach a Client-Side Decorated `Gtk.HeaderBar` as the window's
    /// titlebar. Only GNOME-family desktops use CSD; KDE, traditional desktops, and tiling WMs
    /// leave window decorations to the compositor/WM (native KWin/Xfwm/Muffin SSD or clean
    /// borderless tiling).
    pub fn use_csd(self) -> bool {
        matches!(self, Self::Gnome)
    }

    /// Whether to display the `"Dabbler"` brand title inside the top bar.
    /// Hidden on SSD desktops (KDE/XFCE/Cinnamon/etc.) because the native OS titlebar already
    /// shows `"Dabbler"`; shown on GNOME CSD and borderless tiling WMs.
    pub fn show_window_brand_title(self) -> bool {
        matches!(self, Self::Gnome | Self::Tiling)
    }

    /// Whether to inherit the active GTK4 theme's native surface/border colors (`@theme_bg_color`,
    /// `@theme_base_color`, `@theme_fg_color`, `@borders`) when the app appearance matches the OS
    /// appearance.
    pub fn use_native_theme_surfaces(self) -> bool {
        !matches!(self, Self::Gnome)
    }

    /// Root window CSS class identifying this desktop environment profile.
    pub fn css_class(self) -> &'static str {
        match self {
            Self::Gnome => "de-gnome",
            Self::Kde => "de-kde",
            Self::Traditional => "de-traditional",
            Self::Tiling => "de-tiling",
            Self::Other => "de-other",
        }
    }
}

/// Deterministic DE detection from explicit strings (GTK-free and unit-testable).
pub fn detect_desktop_environment_from(
    override_var: Option<&str>,
    xdg_current_desktop: Option<&str>,
    desktop_session: Option<&str>,
) -> DesktopEnvironment {
    override_var
        .and_then(classify_desktop_token)
        .or_else(|| {
            xdg_current_desktop?
                .split(':')
                .find_map(classify_desktop_token)
        })
        .or_else(|| {
            desktop_session?
                .split([':', '/', ' '])
                .find_map(classify_desktop_token)
        })
        .unwrap_or(DesktopEnvironment::Other)
}

fn classify_desktop_token(token: &str) -> Option<DesktopEnvironment> {
    let lower = token.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }

    // Names the substring checks below miss.
    match lower.as_str() {
        "phosh" | "zorin" => return Some(DesktopEnvironment::Gnome),
        "tiling" | "i3" | "river" | "bspwm" | "awesome" | "dwm" | "qtile" | "wayfire" | "labwc"
        | "herbstluftwm" | "xmonad" | "leftwm" | "mango" => {
            return Some(DesktopEnvironment::Tiling);
        }
        "traditional" | "ssd" | "lxde" | "enlightenment" | "trinity" | "tde" | "deepin" | "dde"
        | "ukui" | "openbox" | "fluxbox" | "icewm" => {
            return Some(DesktopEnvironment::Traditional);
        }
        "other" | "generic" => return Some(DesktopEnvironment::Other),
        _ => {}
    }

    // Substrings also cover distro-prefixed session names (e.g. `ubuntu-gnome`, `kde-plasma`).
    if lower.contains("plasma") || lower.contains("kde") {
        Some(DesktopEnvironment::Kde)
    } else if lower.contains("hyprland") || lower.contains("sway") || lower.contains("niri") {
        Some(DesktopEnvironment::Tiling)
    } else if lower.contains("xfce")
        || lower.contains("cinnamon")
        || lower.contains("mate")
        || lower.contains("lxqt")
        || lower.contains("cosmic")
    {
        Some(DesktopEnvironment::Traditional)
    } else if lower.contains("gnome") || lower.contains("pantheon") || lower.contains("budgie") {
        Some(DesktopEnvironment::Gnome)
    } else {
        None
    }
}

/// Whether the Downloads sidebar should present as an overlay drawer at the given window width.
pub fn should_use_overlay_sidebar(window_width: i32) -> bool {
    window_width < SIDEBAR_INLINE_BREAKPOINT_PX
}

/// Determine whether a window width change should automatically open or close the Downloads
/// sidebar:
/// - Initial wide layout (`>= 820px`, before any manual toggle) or crossing from narrow to wide
///   automatically opens the inline sidebar (`Some(true)`).
/// - Crossing from wide to narrow (`< 820px`) automatically collapses the sidebar so an overlay
///   drawer does not unexpectedly obscure the capture form (`Some(false)`).
/// - Resizing within the same width bucket returns `None`, respecting manual user toggles.
pub fn auto_sidebar_open_on_width_change(
    prev_width: Option<i32>,
    new_width: i32,
    user_toggled_manually: bool,
) -> Option<bool> {
    let now_wide = !should_use_overlay_sidebar(new_width);
    match prev_width {
        None => {
            if now_wide && !user_toggled_manually {
                Some(true)
            } else {
                None
            }
        }
        Some(prev) => {
            let was_wide = !should_use_overlay_sidebar(prev);
            if !was_wide && now_wide {
                Some(true)
            } else if was_wide && !now_wide {
                Some(false)
            } else {
                None
            }
        }
    }
}

/// Freedesktop `org.freedesktop.appearance.color-scheme` portal value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PortalColorScheme {
    #[default]
    NoPreference,
    PreferDark,
    PreferLight,
}

impl PortalColorScheme {
    pub fn from_u32(val: u32) -> Self {
        match val {
            1 => Self::PreferDark,
            2 => Self::PreferLight,
            _ => Self::NoPreference,
        }
    }
}

/// Resolve whether the system itself is currently in Dark mode from the XDG Portal setting and
/// GTK fallback hints.
pub fn resolve_system_is_dark(
    portal_scheme: PortalColorScheme,
    initial_gtk_prefer_dark: bool,
    gtk_theme_name: Option<&str>,
) -> bool {
    match portal_scheme {
        PortalColorScheme::PreferDark => true,
        PortalColorScheme::PreferLight => false,
        PortalColorScheme::NoPreference => {
            initial_gtk_prefer_dark || gtk_theme_name.is_some_and(theme_name_looks_dark)
        }
    }
}

/// Heuristic fallback for desktops without `org.freedesktop.appearance.color-scheme`.
pub fn theme_name_looks_dark(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower.ends_with("-dark")
        || lower.ends_with(" dark")
        || lower.contains("-dark-")
        || lower.contains(":dark")
        || lower == "dark"
}

/// Resolve the effective Light/Dark mode of the window given the user's saved `ThemePreference`
/// and the live OS appearance.
pub fn resolve_effective_dark(pref: ThemePreference, system_is_dark: bool) -> bool {
    match pref {
        ThemePreference::System => system_is_dark,
        ThemePreference::Light => false,
        ThemePreference::Dark => true,
    }
}

/// Returns `true` when the app's effective appearance matches the OS appearance, allowing
/// native GTK4 theme surface colors (`@theme_bg_color`, `@theme_base_color`, `@theme_fg_color`,
/// `@borders`) to be used safely without light/dark contrast clashes.
pub fn follows_system_appearance(pref: ThemePreference, system_is_dark: bool) -> bool {
    resolve_effective_dark(pref, system_is_dark) == system_is_dark
}

/// Normalized sRGB color reported by `org.freedesktop.appearance.accent-color`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RgbColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl RgbColor {
    /// Construct a validated `RgbColor` if all channels are finite and within `0.0..=1.0`.
    pub fn from_portal(r: f64, g: f64, b: f64) -> Option<Self> {
        let valid = |c: f64| c.is_finite() && (0.0..=1.0).contains(&c);
        if valid(r) && valid(g) && valid(b) {
            Some(Self { r, g, b })
        } else {
            None
        }
    }

    /// The nearest color with 8-bit channels, which is what CSS hex notation can express.
    fn to_8bit(self) -> Self {
        let round = |c: f64| (c * 255.0).round() / 255.0;
        Self {
            r: round(self.r),
            g: round(self.g),
            b: round(self.b),
        }
    }

    pub fn to_hex(self) -> String {
        let r = (self.r * 255.0).round() as u8;
        let g = (self.g * 255.0).round() as u8;
        let b = (self.b * 255.0).round() as u8;
        format!("#{r:02X}{g:02X}{b:02X}")
    }

    /// WCAG 2.1 relative luminance (`0.0` black .. `1.0` white).
    pub fn relative_luminance(self) -> f64 {
        fn linearize(c: f64) -> f64 {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linearize(self.r) + 0.7152 * linearize(self.g) + 0.0722 * linearize(self.b)
    }

    /// WCAG 2.1 contrast ratio (`1.0..=21.0`) between `self` and `other`.
    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    fn to_hsl(self) -> (f64, f64, f64) {
        let Self { r, g, b } = self;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) * 0.5;
        let delta = max - min;
        if delta < 1e-6 {
            return (0.0, 0.0, l);
        }
        let s = if l > 0.5 {
            delta / (2.0 - max - min)
        } else {
            delta / (max + min)
        };
        let mut h = if (max - r).abs() < 1e-9 {
            (g - b) / delta + if g < b { 6.0 } else { 0.0 }
        } else if (max - g).abs() < 1e-9 {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        h /= 6.0;
        (h, s, l)
    }

    fn from_hsl(h: f64, s: f64, l: f64) -> Self {
        let q = if l < 0.5 {
            l * (1.0 + s)
        } else {
            l + s - l * s
        };
        let p = 2.0 * l - q;
        fn hue_to_rgb(p: f64, q: f64, mut t: f64) -> f64 {
            if t < 0.0 {
                t += 1.0;
            }
            if t > 1.0 {
                t -= 1.0;
            }
            if t < 1.0 / 6.0 {
                return p + (q - p) * 6.0 * t;
            }
            if t < 0.5 {
                return q;
            }
            if t < 2.0 / 3.0 {
                return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
            }
            p
        }
        Self {
            r: hue_to_rgb(p, q, h + 1.0 / 3.0),
            g: hue_to_rgb(p, q, h),
            b: hue_to_rgb(p, q, h - 1.0 / 3.0),
        }
    }
}

/// Derive WCAG AA (`>= 4.5:1`) Light-mode and Dark-mode accent colors from a portal RGB accent,
/// preserving the user's chosen desktop hue and saturation while adjusting lightness only as
/// needed for readability on `#FFFFFF` (Light) and `#141518` (Dark).
pub fn accent_pair_for_portal(accent: RgbColor) -> (RgbColor, RgbColor) {
    const LIGHT_BG: RgbColor = RgbColor {
        r: 1.0,
        g: 1.0,
        b: 1.0,
    };
    const DARK_BG: RgbColor = RgbColor {
        r: 0x14 as f64 / 255.0,
        g: 0x15 as f64 / 255.0,
        b: 0x18 as f64 / 255.0,
    };

    (
        readable_on(accent, LIGHT_BG, 0.05),
        readable_on(accent, DARK_BG, 0.92),
    )
}

/// `accent` when it reaches 4.5:1 on `bg`, otherwise the closest lightness towards
/// `readable_l` (a lightness that surely does) that reaches it. Contrast is checked after
/// rounding to 8 bits, because rounding can lower it.
fn readable_on(accent: RgbColor, bg: RgbColor, readable_l: f64) -> RgbColor {
    let readable = |color: RgbColor| color.to_8bit().contrast_ratio(bg) >= 4.5;
    if readable(accent) {
        return accent.to_8bit();
    }
    let (h, s, mut unreadable_l) = accent.to_hsl();
    let mut readable_l = readable_l;
    for _ in 0..16 {
        let mid = (unreadable_l + readable_l) * 0.5;
        if readable(RgbColor::from_hsl(h, s, mid)) {
            readable_l = mid;
        } else {
            unreadable_l = mid;
        }
    }
    RgbColor::from_hsl(h, s, readable_l).to_8bit()
}

/// Generate a minimal GTK 4.14-compatible CSS snippet overriding `@qw_accent_light` and
/// `@qw_accent_dark` with the contrast-verified system portal accent color.
pub fn format_accent_override_css(accent: RgbColor) -> String {
    let (light, dark) = accent_pair_for_portal(accent);
    format!(
        "@define-color qw_accent_light {};\n@define-color qw_accent_dark {};\n",
        light.to_hex(),
        dark.to_hex(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stylesheet_text_colours_are_readable_on_every_surface() {
        let css = include_str!("../../resources/style.css");
        let token = |name: String| {
            let (_, rest) = css
                .split_once(&format!("@define-color qw_{name} #"))
                .unwrap();
            let rgb = u32::from_str_radix(&rest[..6], 16).unwrap();
            let channel = |shift: u32| f64::from(rgb >> shift & 0xFF) / 255.0;
            RgbColor {
                r: channel(16),
                g: channel(8),
                b: channel(0),
            }
        };
        for theme in ["light", "dark"] {
            for text in ["text_primary", "text_secondary", "text_tertiary", "danger"] {
                for surface in ["primary", "sidebar", "input", "control", "log_bg"] {
                    let ratio = token(format!("{text}_{theme}"))
                        .contrast_ratio(token(format!("{surface}_{theme}")));
                    assert!(ratio >= 4.5, "{text} on {surface} ({theme}): {ratio:.2}");
                }
            }
        }
        let danger_notice =
            token("danger_light".into()).contrast_ratio(token("danger_bg_light".into()));
        assert!(danger_notice >= 4.5, "danger notice: {danger_notice:.2}");
    }

    #[test]
    fn desktop_environment_detection_handles_major_linux_des_and_overrides() {
        assert_eq!(
            detect_desktop_environment_from(None, Some("KDE"), Some("plasma")),
            DesktopEnvironment::Kde
        );
        assert_eq!(
            detect_desktop_environment_from(None, Some("ubuntu:GNOME"), Some("ubuntu")),
            DesktopEnvironment::Gnome
        );
        assert_eq!(
            detect_desktop_environment_from(None, Some("GNOME"), None),
            DesktopEnvironment::Gnome
        );
        assert_eq!(
            detect_desktop_environment_from(None, Some("Pantheon"), None),
            DesktopEnvironment::Gnome
        );
        assert_eq!(
            detect_desktop_environment_from(None, Some("Hyprland"), None),
            DesktopEnvironment::Tiling
        );
        assert_eq!(
            detect_desktop_environment_from(None, Some("sway"), None),
            DesktopEnvironment::Tiling
        );
        assert_eq!(
            detect_desktop_environment_from(None, Some("niri"), None),
            DesktopEnvironment::Tiling
        );
        assert_eq!(
            detect_desktop_environment_from(None, Some("XFCE"), None),
            DesktopEnvironment::Traditional
        );
        assert_eq!(
            detect_desktop_environment_from(None, Some("X-Cinnamon"), None),
            DesktopEnvironment::Traditional
        );
        assert_eq!(
            detect_desktop_environment_from(None, Some("MATE"), None),
            DesktopEnvironment::Traditional
        );
        assert_eq!(
            detect_desktop_environment_from(None, Some("COSMIC"), None),
            DesktopEnvironment::Traditional
        );
        assert_eq!(
            detect_desktop_environment_from(None, None, Some("plasmawayland")),
            DesktopEnvironment::Kde
        );
        assert_eq!(
            detect_desktop_environment_from(None, None, None),
            DesktopEnvironment::Other
        );
        // Explicit DABBLER_DE override always wins over XDG_CURRENT_DESKTOP.
        assert_eq!(
            detect_desktop_environment_from(Some("gnome"), Some("KDE"), Some("plasma")),
            DesktopEnvironment::Gnome
        );
        assert_eq!(
            detect_desktop_environment_from(Some("tiling"), Some("GNOME"), None),
            DesktopEnvironment::Tiling
        );
        assert_eq!(
            detect_desktop_environment_from(Some("kde"), Some("GNOME"), None),
            DesktopEnvironment::Kde
        );
    }

    #[test]
    fn desktop_chrome_policy_matches_platform_conventions() {
        assert!(DesktopEnvironment::Gnome.use_csd());
        assert!(DesktopEnvironment::Gnome.show_window_brand_title());
        assert!(!DesktopEnvironment::Gnome.use_native_theme_surfaces());

        assert!(!DesktopEnvironment::Kde.use_csd());
        assert!(!DesktopEnvironment::Kde.show_window_brand_title());
        assert!(DesktopEnvironment::Kde.use_native_theme_surfaces());

        assert!(!DesktopEnvironment::Traditional.use_csd());
        assert!(!DesktopEnvironment::Traditional.show_window_brand_title());
        assert!(DesktopEnvironment::Traditional.use_native_theme_surfaces());

        assert!(!DesktopEnvironment::Tiling.use_csd());
        assert!(DesktopEnvironment::Tiling.show_window_brand_title());
        assert!(DesktopEnvironment::Tiling.use_native_theme_surfaces());

        assert!(!DesktopEnvironment::Other.use_csd());
        assert!(!DesktopEnvironment::Other.show_window_brand_title());
        assert!(DesktopEnvironment::Other.use_native_theme_surfaces());
    }

    #[test]
    fn sidebar_breakpoint_and_appearance_resolution() {
        assert!(should_use_overlay_sidebar(720));
        assert!(should_use_overlay_sidebar(819));
        assert!(!should_use_overlay_sidebar(820));
        assert!(!should_use_overlay_sidebar(1024));

        // Responsive sidebar auto-open / auto-collapse transitions across 820px breakpoint.
        assert_eq!(auto_sidebar_open_on_width_change(None, 720, false), None);
        assert_eq!(
            auto_sidebar_open_on_width_change(None, 1024, false),
            Some(true)
        );
        assert_eq!(auto_sidebar_open_on_width_change(None, 1024, true), None);
        assert_eq!(
            auto_sidebar_open_on_width_change(Some(720), 900, true),
            Some(true)
        );
        assert_eq!(
            auto_sidebar_open_on_width_change(Some(900), 1100, true),
            None
        );
        assert_eq!(
            auto_sidebar_open_on_width_change(Some(1100), 700, false),
            Some(false)
        );
        assert_eq!(
            auto_sidebar_open_on_width_change(Some(700), 650, true),
            None
        );

        assert!(resolve_system_is_dark(
            PortalColorScheme::PreferDark,
            false,
            Some("Breeze")
        ));
        assert!(!resolve_system_is_dark(
            PortalColorScheme::PreferLight,
            true,
            Some("Breeze-Dark")
        ));
        assert!(resolve_system_is_dark(
            PortalColorScheme::NoPreference,
            false,
            Some("Mint-Y-Dark")
        ));
        assert!(!resolve_system_is_dark(
            PortalColorScheme::NoPreference,
            false,
            Some("Mint-Y")
        ));

        // Matches system when System or matching explicit mode; false when overriding opposite.
        assert!(follows_system_appearance(ThemePreference::System, true));
        assert!(follows_system_appearance(ThemePreference::Dark, true));
        assert!(!follows_system_appearance(ThemePreference::Light, true));
        assert!(!follows_system_appearance(ThemePreference::Dark, false));
        assert!(follows_system_appearance(ThemePreference::Light, false));
    }

    #[test]
    fn portal_accent_color_enforces_wcag_aa_contrast_for_light_and_dark() {
        // KDE Plasma default Breeze sky blue (#3daee9)
        let breeze_blue = RgbColor::from_portal(0.2392, 0.6824, 0.9137).unwrap();
        let (light, dark) = accent_pair_for_portal(breeze_blue);
        let white = RgbColor {
            r: 1.0,
            g: 1.0,
            b: 1.0,
        };
        let dark_canvas = RgbColor {
            r: 0x14 as f64 / 255.0,
            g: 0x15 as f64 / 255.0,
            b: 0x18 as f64 / 255.0,
        };
        assert!(
            light.contrast_ratio(white) >= 4.5,
            "light accent contrast too low: {}",
            light.contrast_ratio(white)
        );
        assert!(
            dark.contrast_ratio(dark_canvas) >= 4.5,
            "dark accent contrast too low: {}",
            dark.contrast_ratio(dark_canvas)
        );
        // Breeze blue is already bright enough on dark canvas, so dark variant stays exact.
        assert_eq!(dark.to_hex(), "#3DAEE9");

        // Extreme bright yellow accent must still pass AA on white.
        let yellow = RgbColor::from_portal(1.0, 0.95, 0.1).unwrap();
        let (yellow_light, yellow_dark) = accent_pair_for_portal(yellow);
        assert!(yellow_light.contrast_ratio(white) >= 4.5);
        assert!(yellow_dark.contrast_ratio(dark_canvas) >= 4.5);

        // Extreme dark navy accent must still pass AA on dark canvas.
        let navy = RgbColor::from_portal(0.05, 0.08, 0.25).unwrap();
        let (navy_light, navy_dark) = accent_pair_for_portal(navy);
        assert!(navy_light.contrast_ratio(white) >= 4.5);
        assert!(navy_dark.contrast_ratio(dark_canvas) >= 4.5);

        // Out-of-range or NaN portal tuples are rejected safely.
        assert!(RgbColor::from_portal(-0.1, 0.5, 0.5).is_none());
        assert!(RgbColor::from_portal(f64::NAN, 0.5, 0.5).is_none());

        let css = format_accent_override_css(breeze_blue);
        assert!(css.contains("@define-color qw_accent_light #"));
        assert!(css.contains("@define-color qw_accent_dark #3DAEE9;"));
    }
}
