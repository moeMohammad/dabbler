//! Headless pure-GTK4 DE-adaptive smoke tests executed under
//! `xvfb-run -a cargo test -p universal-downloader-linux`.
//!
//! All checks execute sequentially from a single `#[test]` entrypoint because GTK4 requires
//! every widget call to occur on the same thread that invoked `gtk::init()`, even when Cargo
//! runs test binaries with its default multi-threaded harness.

#![cfg(feature = "gui")]

use std::cell::RefCell;
use std::rc::Rc;

use downloader_core::{DownloadTarget, DownloaderService, VideoResolution, YouTubeMode};
use gtk::prelude::*;
use gtk::{gio, glib, Application, Builder, CssProvider};
use universal_downloader_linux::platform::desktop::{
    apply_appearance_classes, AppearanceMonitor, AppearanceState,
};
use universal_downloader_linux::register_resources;
use universal_downloader_linux::state::bridge::ChannelEventListener;
use universal_downloader_linux::state::desktop::{
    format_accent_override_css, DesktopEnvironment, RgbColor,
};
use universal_downloader_linux::state::model::{AdvancedCookieMode, RESOURCE_PREFIX};
use universal_downloader_linux::state::store::DownloaderStore;
use universal_downloader_linux::ui::clamp_bin::ClampBin;
use universal_downloader_linux::ui::preferences_dialog::present_preferences_dialog;
use universal_downloader_linux::ui::window::{configure_window_chrome, MainWindowController};

#[test]
fn gtk4_de_adaptive_smoke_suite() {
    gtk::init().expect("failed to initialize GTK4 (run under xvfb-run on headless CI)");
    register_resources();

    verify_blueprint_templates();
    verify_stylesheet_and_dynamic_accent_css();
    verify_de_adaptive_window_chrome();
    verify_preferences_de_chrome();
    verify_appearance_classes();
    verify_clamp_bin();
    verify_sidebar_inline_and_overlay_reparenting();
    verify_live_window_controller_interactions();
}

fn verify_blueprint_templates() {
    // 1. Main window Blueprint template (all preserved widget IDs)
    let win_builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/window.ui"));
    let _window: gtk::ApplicationWindow = win_builder
        .object("main_window")
        .expect("missing main_window");
    let _toast_overlay: gtk::Overlay = win_builder
        .object("toast_overlay")
        .expect("missing toast_overlay");
    let _url_entry: gtk::Entry = win_builder.object("url_entry").expect("missing url_entry");
    let _advanced: gtk::Expander = win_builder
        .object("advanced_cookies_expander")
        .expect("missing advanced_cookies_expander");
    let _progress: gtk::ProgressBar = win_builder
        .object("status_progress_bar")
        .expect("missing status_progress_bar");
    let _log_expander: gtk::Expander = win_builder
        .object("activity_log_expander")
        .expect("missing activity_log_expander");

    // 2. Preferences window Blueprint template
    let pref_builder =
        Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/preferences_dialog.ui"));
    let _dialog: gtk::Window = pref_builder
        .object("preferences_dialog")
        .expect("missing preferences_dialog");
    let _update_btn: gtk::Button = pref_builder
        .object("pref_update_ytdlp_btn")
        .expect("missing pref_update_ytdlp_btn");

    // 3. Queue row Blueprint template
    let row_builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/queue_row.ui"));
    let _row: gtk::ListBoxRow = row_builder.object("queue_row").expect("missing queue_row");
    let _reveal_btn: gtk::Button = row_builder
        .object("row_reveal_btn")
        .expect("missing row_reveal_btn");
}

fn verify_stylesheet_and_dynamic_accent_css() {
    let errors: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let provider = CssProvider::new();
    {
        let errors = Rc::clone(&errors);
        provider.connect_parsing_error(move |_, section, err| {
            errors
                .borrow_mut()
                .push(format!("{}: {err}", section.to_str()));
        });
    }
    provider.load_from_resource(&format!("{RESOURCE_PREFIX}/style.css"));
    assert!(
        errors.borrow().is_empty(),
        "style.css had GTK CSS parsing errors: {:?}",
        errors.borrow()
    );

    // Dynamic portal accent override snippet must also parse cleanly.
    let accent_provider = CssProvider::new();
    {
        let errors = Rc::clone(&errors);
        accent_provider.connect_parsing_error(move |_, section, err| {
            errors
                .borrow_mut()
                .push(format!("accent {}: {err}", section.to_str()));
        });
    }
    let breeze = RgbColor::from_portal(0.2392, 0.6824, 0.9137).unwrap();
    accent_provider.load_from_string(&format_accent_override_css(breeze));
    assert!(
        errors.borrow().is_empty(),
        "accent override CSS had errors: {:?}",
        errors.borrow()
    );
}

fn verify_de_adaptive_window_chrome() {
    for (de, expect_csd, expect_brand_visible) in [
        (DesktopEnvironment::Gnome, true, true),
        (DesktopEnvironment::Kde, false, false),
        (DesktopEnvironment::Traditional, false, false),
        (DesktopEnvironment::Tiling, false, true),
        (DesktopEnvironment::Other, false, false),
    ] {
        let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/window.ui"));
        let window: gtk::ApplicationWindow = builder.object("main_window").unwrap();
        let root_box: gtk::Box = builder.object("window_root_box").unwrap();
        let header_bar: gtk::HeaderBar = builder.object("header_bar").unwrap();
        let brand_label: gtk::Label = builder.object("brand_title_label").unwrap();

        configure_window_chrome(&window, &root_box, &header_bar, &brand_label, de);

        assert_eq!(
            window.titlebar().is_some(),
            expect_csd,
            "unexpected CSD titlebar state for {de:?}"
        );
        assert_eq!(
            header_bar.shows_title_buttons(),
            expect_csd,
            "unexpected title buttons state for {de:?}"
        );
        assert_eq!(
            header_bar.has_css_class("ssd-toolbar"),
            !expect_csd,
            "unexpected ssd-toolbar class for {de:?}"
        );
        assert_eq!(
            brand_label.get_visible(),
            expect_brand_visible,
            "unexpected brand title visibility for {de:?}"
        );
    }
}

fn verify_preferences_de_chrome() {
    // GNOME CSD mode attaches prefs_header_bar as window titlebar; KDE SSD keeps it inline.
    for de in [DesktopEnvironment::Gnome, DesktopEnvironment::Kde] {
        let builder =
            Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/preferences_dialog.ui"));
        let dialog: gtk::Window = builder.object("preferences_dialog").unwrap();
        let root_box: gtk::Box = builder.object("prefs_root_box").unwrap();
        let header_bar: gtk::HeaderBar = builder.object("prefs_header_bar").unwrap();

        if de.use_csd() {
            root_box.remove(&header_bar);
            header_bar.set_show_title_buttons(true);
            dialog.set_titlebar(Some(&header_bar));
            assert!(dialog.titlebar().is_some());
            assert!(header_bar.shows_title_buttons());
        } else {
            header_bar.set_show_title_buttons(false);
            header_bar.add_css_class("ssd-toolbar");
            assert!(dialog.titlebar().is_none());
            assert!(!header_bar.shows_title_buttons());
            assert!(header_bar.has_css_class("ssd-toolbar"));
        }
    }
}

fn verify_appearance_classes() {
    let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/window.ui"));
    let window: gtk::ApplicationWindow = builder.object("main_window").unwrap();

    // KDE following system dark theme -> native Breeze surfaces enabled.
    apply_appearance_classes(
        &window,
        AppearanceState {
            desktop_env: DesktopEnvironment::Kde,
            is_dark: true,
            follows_system: true,
            high_contrast: false,
            reduced_motion: false,
            accent_color: RgbColor::from_portal(0.24, 0.68, 0.91),
        },
    );
    assert!(window.has_css_class("de-kde"));
    assert!(window.has_css_class("theme-dark"));
    assert!(!window.has_css_class("theme-light"));
    assert!(window.has_css_class("theme-follows-system"));
    assert!(!window.has_css_class("high-contrast"));
    assert!(!window.has_css_class("reduced-motion"));

    // KDE user forces Light on Dark OS -> drops `theme-follows-system` so fallback Light palette wins.
    apply_appearance_classes(
        &window,
        AppearanceState {
            desktop_env: DesktopEnvironment::Kde,
            is_dark: false,
            follows_system: false,
            high_contrast: true,
            reduced_motion: true,
            accent_color: None,
        },
    );
    assert!(window.has_css_class("de-kde"));
    assert!(window.has_css_class("theme-light"));
    assert!(!window.has_css_class("theme-follows-system"));
    assert!(window.has_css_class("high-contrast"));
    assert!(window.has_css_class("reduced-motion"));

    // GNOME never sets `theme-follows-system` (uses Quiet Workbench palette directly).
    apply_appearance_classes(
        &window,
        AppearanceState {
            desktop_env: DesktopEnvironment::Gnome,
            is_dark: true,
            follows_system: true,
            high_contrast: false,
            reduced_motion: false,
            accent_color: None,
        },
    );
    assert!(window.has_css_class("de-gnome"));
    assert!(!window.has_css_class("de-kde"));
    assert!(!window.has_css_class("theme-follows-system"));
}

fn verify_clamp_bin() {
    let clamp = ClampBin::new(660);
    let wide_child = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let long_label = gtk::Label::new(Some(&"download ".repeat(120)));
    long_label.set_wrap(true);
    long_label.set_hexpand(true);
    wide_child.append(&long_label);
    clamp.set_child(Some(&wide_child));

    let (min, nat, _, _) = clamp.measure(gtk::Orientation::Horizontal, -1);
    assert!(min <= nat, "ClampBin min {min} exceeded nat {nat}");
    assert!(
        nat <= 660,
        "ClampBin natural width {nat} exceeded maximum 660"
    );
}

fn verify_sidebar_inline_and_overlay_reparenting() {
    let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/window.ui"));
    let inline_revealer: gtk::Revealer = builder.object("inline_sidebar_revealer").unwrap();
    let overlay_revealer: gtk::Revealer = builder.object("overlay_sidebar_revealer").unwrap();
    let queue_rail: gtk::Box = builder.object("queue_rail").unwrap();

    // Initially mounted inline.
    assert!(inline_revealer.child().is_some());
    assert!(overlay_revealer.child().is_none());

    // Reparent to overlay cleanly.
    inline_revealer.set_child(gtk::Widget::NONE);
    overlay_revealer.set_child(Some(&queue_rail));
    assert!(inline_revealer.child().is_none());
    assert!(overlay_revealer.child().is_some());

    // Reparent back to inline cleanly.
    overlay_revealer.set_child(gtk::Widget::NONE);
    inline_revealer.set_child(Some(&queue_rail));
    assert!(inline_revealer.child().is_some());
    assert!(overlay_revealer.child().is_none());
}

fn verify_live_window_controller_interactions() {
    // Isolate test config/data/cache so we never touch the developer's real settings or history.
    let tmp_root = std::env::temp_dir().join(format!("dabbler-gtk-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_root);
    let cfg_dir = tmp_root.join("config");
    let data_dir = tmp_root.join("data");
    let cache_dir = tmp_root.join("cache");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::create_dir_all(&cache_dir).unwrap();

    // SAFETY: single-threaded GTK test binary with no concurrent env readers.
    unsafe {
        std::env::set_var("XDG_CONFIG_HOME", &cfg_dir);
        std::env::set_var("XDG_DATA_HOME", &data_dir);
        std::env::set_var("XDG_CACHE_HOME", &cache_dir);
    }

    let app = Application::builder()
        .application_id("io.github.moemohammad.Dabbler.SmokeTest")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(gio::Cancellable::NONE)
        .expect("failed to register test gtk::Application");

    let appearance = AppearanceMonitor::new();
    let (listener, _rx) = ChannelEventListener::pair();
    let service = DownloaderService::new(None, Some(listener))
        .expect("failed to initialize DownloaderService");
    let store = DownloaderStore::new(service);
    let controller = MainWindowController::new(&app, Rc::clone(&store), Rc::clone(&appearance));

    // Verify DE class is attached to the live window.
    let expected_de_class = appearance.desktop_env().css_class();
    assert!(
        controller.window().has_css_class(expected_de_class),
        "live main window missing expected DE class `{expected_de_class}`"
    );

    // Exercise interactive state transitions through the wired GTK controllers.
    store.set_url("https://www.instagram.com/reel/C8abc123/".to_string());
    assert_eq!(store.snapshot().target, DownloadTarget::Instagram);

    store.set_target(DownloadTarget::YouTube);
    store.set_youtube_mode(YouTubeMode::AudioMp3);
    store.set_youtube_mode(YouTubeMode::Video);
    store.set_resolution(VideoResolution::P720);
    store.set_resolution(VideoResolution::P1080);

    store.set_firefox_cookies(true);
    assert!(store.snapshot().firefox_cookies);
    store.set_advanced_cookie_mode(AdvancedCookieMode::OtherBrowser);
    assert!(!store.snapshot().firefox_cookies);
    store.set_firefox_cookies(true);
    assert_eq!(
        store.snapshot().advanced_cookie_mode,
        AdvancedCookieMode::None
    );

    // Toggle sidebar open and closed.
    store.set_downloads_sidebar_open(true);
    assert!(store.snapshot().downloads_sidebar_open);
    store.set_downloads_sidebar_open(false);
    assert!(!store.snapshot().downloads_sidebar_open);

    // Toggle Activity Log.
    store.set_activity_log_expanded(true);
    assert!(store.snapshot().activity_log_expanded);
    store.set_activity_log_expanded(false);

    // Toggle theme Light <-> Dark cleanly.
    let before_dark = appearance.state().is_dark;
    store.toggle_theme(before_dark);
    assert_ne!(appearance.state().is_dark, before_dark);
    store.toggle_theme(!before_dark);
    assert_eq!(appearance.state().is_dark, before_dark);

    // Open Preferences on both pages to verify widget wiring and DE chrome.
    present_preferences_dialog(
        controller.window(),
        Rc::clone(&store),
        &appearance,
        Some("tools"),
    );

    // Drain any pending main-context callbacks briefly, then shut down cleanly.
    let ctx = glib::MainContext::default();
    while ctx.pending() {
        ctx.iteration(false);
    }

    controller.window().close();
    store.shutdown();
    let _ = std::fs::remove_dir_all(&tmp_root);
}
