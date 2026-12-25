//! Live Linux Desktop Environment & XDG Desktop Portal appearance monitor (`org.freedesktop.portal.Settings`).
//!
//! Replaces `adw::StyleManager` in pure GTK4 so the app natively honors:
//! - Active Desktop Environment (`GNOME`, `KDE Plasma`, `Traditional`, `Tiling`, `Other`)
//! - Live system Light/Dark mode (`org.freedesktop.appearance.color-scheme` + GTK fallback)
//! - Live system Accent Color (`org.freedesktop.appearance.accent-color`, WCAG AA adjusted)
//! - High Contrast (`org.freedesktop.appearance.contrast`)
//! - Reduced Motion (`org.freedesktop.appearance.reduced-motion` + `gtk-enable-animations`)

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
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
        let (initial_gtk_prefer_dark, gtk_theme_name, gtk_animations_enabled) = Settings::default()
            .map(|s| {
                (
                    starts_dark(&s),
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
        let Some(settings) = Settings::default() else {
            return;
        };

        // GTK 4.20+ replaces `gtk-application-prefer-dark-theme` with
        // `gtk-interface-color-scheme`; probe dynamically so GTK 4.14 (Ubuntu 24.04) compiles
        // cleanly while GTK 4.20+ emits zero deprecation warnings.
        if let Some(pspec) = settings.find_property("gtk-interface-color-scheme") {
            if let Some(enum_class) = glib::EnumClass::with_type(pspec.value_type()) {
                // Never "default": GTK renders its stock theme light for it, even on a dark system.
                let nick = if effective_dark { "dark" } else { "light" };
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
            // {namespace: {key: value}}
            type Namespaces = HashMap<String, HashMap<String, glib::Variant>>;
            if let Some((mut namespaces,)) = reply.get::<(Namespaces,)>() {
                let mut changed = false;
                for (key, value) in namespaces.remove(APPEARANCE_NAMESPACE).unwrap_or_default() {
                    changed |= self.apply_portal_key(&key, &value);
                }
                if changed {
                    self.notify_all();
                }
            }
        }

        // Subscribe to live `SettingChanged` signals (e.g., Plasma color-scheme or accent switch).
        let (tx, rx) = async_channel::unbounded::<(String, glib::Variant)>();
        proxy.connect_g_signal(move |_proxy, _sender, signal_name, params| {
            if signal_name != "SettingChanged" {
                return;
            }
            if let Some((namespace, key, value)) = params.get::<(String, String, glib::Variant)>() {
                if namespace == APPEARANCE_NAMESPACE {
                    let _ = tx.try_send((key, value));
                }
            }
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

/// Whether GTK already prefers dark before the app changes that setting itself.
fn starts_dark(settings: &Settings) -> bool {
    // GTK 4.20+ only, see `sync_gtk_prefer_dark`.
    if settings
        .find_property("gtk-interface-color-scheme")
        .is_some()
    {
        let scheme = settings.property_value("gtk-interface-color-scheme");
        if glib::EnumValue::from_value(&scheme).is_some_and(|(_, scheme)| scheme.nick() == "dark") {
            return true;
        }
    }
    settings.is_gtk_application_prefer_dark_theme()
}

/// Apply all DE-profile and appearance CSS classes to a top-level `Gtk.Window` (main window
/// or Preferences window).
pub fn apply_appearance_classes<W: IsA<gtk::Widget>>(widget: &W, state: AppearanceState) {
    let set_class = |name: &str, on: bool| {
        if on {
            widget.add_css_class(name);
        } else {
            widget.remove_css_class(name);
        }
    };
    set_class(state.desktop_env.css_class(), true);
    set_class("theme-dark", state.is_dark);
    set_class("theme-light", !state.is_dark);
    set_class(
        "theme-follows-system",
        state.follows_system && state.desktop_env.use_native_theme_surfaces(),
    );
    set_class("high-contrast", state.high_contrast);
    set_class("reduced-motion", state.reduced_motion);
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
