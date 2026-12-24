//! Live Linux Desktop Environment & XDG Desktop Portal appearance monitor (`org.freedesktop.portal.Settings`).
//!
//! Replaces `adw::StyleManager` in pure GTK4 so the app natively honors:
//! - Active Desktop Environment (`GNOME`, `KDE Plasma`, `Traditional`, `Tiling`, `Other`)
//! - Live system Light/Dark mode (`org.freedesktop.appearance.color-scheme` + GTK fallback)
//! - Live system Accent Color (`org.freedesktop.appearance.accent-color`, WCAG AA adjusted)
//! - High Contrast (`org.freedesktop.appearance.contrast`)
//! - Reduced Motion (`org.freedesktop.appearance.reduced-motion` + `gtk-enable-animations`)

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use downloader_core::ThemePreference;
use gtk::prelude::*;
use gtk::{gdk, gio, glib, CssProvider, Settings};

use crate::state::desktop::{
    follows_system_appearance, format_accent_override_css, resolve_effective_dark,
    resolve_system_is_dark, DesktopEnvironment, PortalColorScheme, RgbColor,
};

const PORTAL_BUS_NAME: &str = "org.freedesktop.portal.Desktop";
const PORTAL_OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_SETTINGS_IFACE: &str = "org.freedesktop.portal.Settings";
const APPEARANCE_NAMESPACE: &str = "org.freedesktop.appearance";

type AppearanceListener = Box<dyn Fn(AppearanceState) -> bool>;

/// Resolved visual appearance snapshot pushed to windows and controllers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppearanceState {
    pub desktop_env: DesktopEnvironment,
    pub is_dark: bool,
    pub follows_system: bool,
    pub high_contrast: bool,
    pub reduced_motion: bool,
    pub accent_color: Option<RgbColor>,
}

pub struct AppearanceMonitor {
    desktop_env: DesktopEnvironment,
    initial_gtk_prefer_dark: bool,
    gtk_theme_name: RefCell<Option<String>>,
    portal_scheme: Cell<PortalColorScheme>,
    high_contrast: Cell<bool>,
    portal_reduced_motion: Cell<bool>,
    gtk_animations_enabled: Cell<bool>,
    accent_color: Cell<Option<RgbColor>>,
    theme_preference: Cell<ThemePreference>,
    accent_provider: CssProvider,
    portal_proxy: RefCell<Option<gio::DBusProxy>>,
    listeners: RefCell<Vec<AppearanceListener>>,
}

impl AppearanceMonitor {
    pub fn new() -> Rc<Self> {
        let desktop_env = DesktopEnvironment::detect_from_env();
        tracing::info!(
            "Detected Linux desktop environment: {} (csd={}, native_surfaces={})",
            desktop_env.display_name(),
            desktop_env.use_csd(),
            desktop_env.use_native_theme_surfaces(),
        );

        let (initial_gtk_prefer_dark, gtk_theme_name, gtk_animations_enabled) = Settings::default()
            .map(|s| {
                let prefer_dark = read_gtk_initial_prefer_dark(&s);
                (
                    prefer_dark,
                    s.gtk_theme_name().map(|g| g.to_string()),
                    s.is_gtk_enable_animations(),
                )
            })
            .unwrap_or((false, None, true));

        let accent_provider = CssProvider::new();
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &accent_provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
            );
        }

        let monitor = Rc::new(Self {
            desktop_env,
            initial_gtk_prefer_dark,
            gtk_theme_name: RefCell::new(gtk_theme_name),
            portal_scheme: Cell::new(PortalColorScheme::NoPreference),
            high_contrast: Cell::new(false),
            portal_reduced_motion: Cell::new(false),
            gtk_animations_enabled: Cell::new(gtk_animations_enabled),
            accent_color: Cell::new(None),
            theme_preference: Cell::new(ThemePreference::System),
            accent_provider,
            portal_proxy: RefCell::new(None),
            listeners: RefCell::new(Vec::new()),
        });

        // Observe GTK settings changes (`gtk-enable-animations`, `gtk-theme-name`).
        if let Some(settings) = Settings::default() {
            {
                let mon = Rc::clone(&monitor);
                settings.connect_gtk_enable_animations_notify(move |s| {
                    mon.gtk_animations_enabled.set(s.is_gtk_enable_animations());
                    mon.notify_all();
                });
            }
            {
                let mon = Rc::clone(&monitor);
                settings.connect_gtk_theme_name_notify(move |s| {
                    *mon.gtk_theme_name.borrow_mut() = s.gtk_theme_name().map(|g| g.to_string());
                    mon.sync_gtk_prefer_dark();
                    mon.notify_all();
                });
            }
        }

        // Connect asynchronously to `org.freedesktop.portal.Settings` for live system
        // `color-scheme`, `accent-color`, `contrast`, and `reduced-motion`.
        {
            let mon = Rc::clone(&monitor);
            glib::MainContext::default().spawn_local(async move {
                mon.init_portal_settings().await;
            });
        }

        monitor
    }

    pub fn desktop_env(&self) -> DesktopEnvironment {
        self.desktop_env
    }

    pub fn system_is_dark(&self) -> bool {
        let theme_name = self.gtk_theme_name.borrow();
        resolve_system_is_dark(
            self.portal_scheme.get(),
            self.initial_gtk_prefer_dark,
            theme_name.as_deref(),
        )
    }

    pub fn state(&self) -> AppearanceState {
        let sys_dark = self.system_is_dark();
        let pref = self.theme_preference.get();
        AppearanceState {
            desktop_env: self.desktop_env,
            is_dark: resolve_effective_dark(pref, sys_dark),
            follows_system: follows_system_appearance(pref, sys_dark),
            high_contrast: self.high_contrast.get(),
            reduced_motion: self.portal_reduced_motion.get() || !self.gtk_animations_enabled.get(),
            accent_color: self.accent_color.get(),
        }
    }

    /// Update the user's saved theme preference (`System` / `Light` / `Dark`).
    pub fn set_theme_preference(&self, pref: ThemePreference) {
        if self.theme_preference.get() == pref {
            return;
        }
        self.theme_preference.set(pref);
        self.sync_gtk_prefer_dark();
        self.notify_all();
    }

    /// Subscribe to live appearance changes. Invoked immediately with the current state;
    /// automatically unsubscribed once `callback` returns `false`.
    pub fn subscribe_while<F>(&self, callback: F)
    where
        F: Fn(AppearanceState) -> bool + 'static,
    {
        let current = self.state();
        if callback(current) {
            self.listeners.borrow_mut().push(Box::new(callback));
        }
    }

    fn sync_gtk_prefer_dark(&self) {
        let effective_dark = self.state().is_dark;
        let pref = self.theme_preference.get();
        let Some(settings) = Settings::default() else {
            return;
        };

        // GTK 4.20+ replaces `gtk-application-prefer-dark-theme` with
        // `gtk-interface-color-scheme`; probe dynamically so GTK 4.14 (Ubuntu 24.04) compiles
        // cleanly while GTK 4.20+ emits zero deprecation warnings.
        if let Some(pspec) = settings.find_property("gtk-interface-color-scheme") {
            if let Some(enum_class) = glib::EnumClass::with_type(pspec.value_type()) {
                let nick = match (pref, effective_dark) {
                    (ThemePreference::System, _) => "default",
                    (_, true) => "dark",
                    (_, false) => "light",
                };
                if let Some(val) = enum_class.value_by_nick(nick) {
                    settings.set_property_from_value(
                        "gtk-interface-color-scheme",
                        &val.to_value(&enum_class),
                    );
                    return;
                }
            }
        }

        if settings.is_gtk_application_prefer_dark_theme() != effective_dark {
            settings.set_gtk_application_prefer_dark_theme(effective_dark);
        }
    }

    fn sync_accent_provider(&self) {
        if let Some(rgb) = self.accent_color.get() {
            let css = format_accent_override_css(rgb);
            self.accent_provider.load_from_string(&css);
        } else {
            self.accent_provider.load_from_string("");
        }
    }

    fn notify_all(&self) {
        let state = self.state();
        let mut current = std::mem::take(&mut *self.listeners.borrow_mut());
        current.retain(|cb| cb(state));
        let mut guard = self.listeners.borrow_mut();
        current.append(&mut *guard);
        *guard = current;
    }

    fn apply_portal_key(&self, key: &str, value: &glib::Variant) -> bool {
        let inner = unwrap_variant(value);
        match key {
            "color-scheme" => {
                if let Some(code) = inner.get::<u32>() {
                    let scheme = PortalColorScheme::from_u32(code);
                    if self.portal_scheme.get() != scheme {
                        self.portal_scheme.set(scheme);
                        self.sync_gtk_prefer_dark();
                        return true;
                    }
                }
            }
            "contrast" => {
                if let Some(code) = inner.get::<u32>() {
                    let hc = code == 1;
                    if self.high_contrast.get() != hc {
                        self.high_contrast.set(hc);
                        return true;
                    }
                }
            }
            "reduced-motion" => {
                if let Some(code) = inner.get::<u32>() {
                    let rm = code == 1;
                    if self.portal_reduced_motion.get() != rm {
                        self.portal_reduced_motion.set(rm);
                        return true;
                    }
                }
            }
            "accent-color" => {
                let parsed = inner
                    .get::<(f64, f64, f64)>()
                    .and_then(|(r, g, b)| RgbColor::from_portal(r, g, b));
                if self.accent_color.get() != parsed {
                    self.accent_color.set(parsed);
                    self.sync_accent_provider();
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    async fn init_portal_settings(self: Rc<Self>) {
        let Ok(proxy) = gio::DBusProxy::for_bus_future(
            gio::BusType::Session,
            gio::DBusProxyFlags::NONE,
            None,
            PORTAL_BUS_NAME,
            PORTAL_OBJECT_PATH,
            PORTAL_SETTINGS_IFACE,
        )
        .await
        else {
            return;
        };

        // Read all `org.freedesktop.appearance` keys in a single D-Bus round trip.
        let params = (vec![APPEARANCE_NAMESPACE],).to_variant();
        if let Ok(reply) = proxy
            .call_future("ReadAll", Some(&params), gio::DBusCallFlags::NONE, 2_000)
            .await
        {
            if reply.n_children() >= 1 {
                let namespaces = reply.child_value(0);
                let mut changed = false;
                for i in 0..namespaces.n_children() {
                    let ns_entry = namespaces.child_value(i);
                    if ns_entry.n_children() < 2 {
                        continue;
                    }
                    let Some(ns_name) = ns_entry.child_value(0).get::<String>() else {
                        continue;
                    };
                    if ns_name != APPEARANCE_NAMESPACE {
                        continue;
                    }
                    let kv_map = ns_entry.child_value(1);
                    for j in 0..kv_map.n_children() {
                        let kv = kv_map.child_value(j);
                        if kv.n_children() < 2 {
                            continue;
                        }
                        if let Some(key) = kv.child_value(0).get::<String>() {
                            let val = kv.child_value(1);
                            if self.apply_portal_key(&key, &val) {
                                changed = true;
                            }
                        }
                    }
                }
                if changed {
                    self.notify_all();
                }
            }
        }

        // Subscribe to live `SettingChanged` signals (e.g., Plasma color-scheme or accent switch).
        let (tx, rx) = async_channel::unbounded::<(String, glib::Variant)>();
        proxy.connect_g_signal(move |_proxy, _sender, signal_name, params| {
            if signal_name != "SettingChanged" || params.n_children() < 3 {
                return;
            }
            let Some(ns) = params.child_value(0).get::<String>() else {
                return;
            };
            if ns != APPEARANCE_NAMESPACE {
                return;
            }
            let Some(key) = params.child_value(1).get::<String>() else {
                return;
            };
            let val = params.child_value(2);
            let _ = tx.try_send((key, val));
        });

        let mon_weak = Rc::downgrade(&self);
        glib::MainContext::default().spawn_local(async move {
            while let Ok((key, val)) = rx.recv().await {
                let Some(mon) = mon_weak.upgrade() else {
                    break;
                };
                if mon.apply_portal_key(&key, &val) {
                    mon.notify_all();
                }
            }
        });

        *self.portal_proxy.borrow_mut() = Some(proxy);
    }
}

/// Apply all DE-profile and appearance CSS classes to a top-level `Gtk.Window` (main window
/// or Preferences window).
pub fn apply_appearance_classes<W: IsA<gtk::Widget>>(widget: &W, state: AppearanceState) {
    // Runs for every store update. Never remove a class that is about to be re-added: that makes GTK
    // restyle every widget in the window.
    let de_class = state.desktop_env.css_class();
    for cls in DesktopEnvironment::ALL_CSS_CLASSES {
        if *cls != de_class {
            widget.remove_css_class(cls);
        }
    }
    widget.add_css_class(de_class);

    if state.is_dark {
        widget.remove_css_class("theme-light");
        widget.add_css_class("theme-dark");
    } else {
        widget.remove_css_class("theme-dark");
        widget.add_css_class("theme-light");
    }

    if state.follows_system && state.desktop_env.use_native_theme_surfaces() {
        widget.add_css_class("theme-follows-system");
    } else {
        widget.remove_css_class("theme-follows-system");
    }

    if state.high_contrast {
        widget.add_css_class("high-contrast");
    } else {
        widget.remove_css_class("high-contrast");
    }

    if state.reduced_motion {
        widget.add_css_class("reduced-motion");
    } else {
        widget.remove_css_class("reduced-motion");
    }
}

fn read_gtk_initial_prefer_dark(settings: &Settings) -> bool {
    if let Some(pspec) = settings.find_property("gtk-interface-color-scheme") {
        if let Some(enum_class) = glib::EnumClass::with_type(pspec.value_type()) {
            let val = settings.property_value("gtk-interface-color-scheme");
            if let Ok(raw) = val.get::<i32>() {
                if let Some(ev) = enum_class.value(raw) {
                    if ev.nick() == "dark" {
                        return true;
                    }
                    if ev.nick() == "light" {
                        return false;
                    }
                }
            }
        }
    }
    settings.is_gtk_application_prefer_dark_theme()
}

fn unwrap_variant(value: &glib::Variant) -> glib::Variant {
    let mut current = value.clone();
    while current.type_() == glib::VariantTy::VARIANT {
        let Some(inner) = current.as_variant() else {
            break;
        };
        current = inner;
    }
    current
}
