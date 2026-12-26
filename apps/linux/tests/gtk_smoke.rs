//! Headless pure-GTK4 DE-adaptive smoke tests executed under
//! `xvfb-run -a cargo test -p universal-downloader-linux`.
//!
//! All checks execute sequentially from a single `#[test]` entrypoint because GTK4 requires
//! every widget call to occur on the same thread that invoked `gtk::init()`, even when Cargo
//! runs test binaries with its default multi-threaded harness.

#![cfg(feature = "gui")]

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use downloader_core::models::MAX_LOG_LINES_PER_JOB;
use downloader_core::{
    DownloadTarget, DownloaderEvent, DownloaderService, JobSnapshot, JobState, ThemePreference,
    VideoResolution, YouTubeMode,
};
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
use universal_downloader_linux::state::model::{AdvancedCookieMode, QueueFilter, RESOURCE_PREFIX};
use universal_downloader_linux::state::store::DownloaderStore;
use universal_downloader_linux::ui::clamp_bin::ClampBin;
use universal_downloader_linux::ui::preferences_dialog::present_preferences_dialog;
use universal_downloader_linux::ui::window::{configure_window_chrome, MainWindowController};

#[test]
fn gtk4_de_adaptive_smoke_suite() {
    gtk::init().expect("failed to initialize GTK4 (run under xvfb-run on headless CI)");
    register_resources();

    verify_stylesheet_and_dynamic_accent_css();
    verify_de_adaptive_window_chrome();
    verify_appearance_classes();
    verify_clamp_bin();
    verify_live_window_controller_interactions();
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
        },
    );
    assert!(window.has_css_class("de-gnome"));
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

    // A child whose natural width is below the maximum is still widened to it and centered.
    let narrow_child = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    narrow_child.append(&gtk::Label::new(Some("short")));
    clamp.set_child(Some(&narrow_child));
    let (_, nat, _, _) = clamp.measure(gtk::Orientation::Horizontal, -1);
    assert!(nat < 660);
    for width in [600, 660, 1000] {
        let (_, height, _, _) = clamp.measure(gtk::Orientation::Vertical, width);
        clamp.allocate(width, height, -1, None);
        let (left, right) = side_gaps(narrow_child.upcast_ref(), clamp.upcast_ref());
        let expected = ((width - 660) / 2).max(0) as f32;
        assert_eq!((left, right), (expected, expected), "ClampBin at {width}px");
    }
}

/// Space to the left and right of `widget` inside `container`.
fn side_gaps(widget: &gtk::Widget, container: &gtk::Widget) -> (f32, f32) {
    let bounds = widget.compute_bounds(container).unwrap();
    let right = container.width() as f32 - bounds.x() - bounds.width();
    (bounds.x(), right)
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

    verify_sidebar_breakpoint_ignores_shadows(&app);
    verify_main_column_centering(&app);

    let appearance = AppearanceMonitor::new();
    let (listener, events) = ChannelEventListener::pair();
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

    // The 720px default width uses the overlay drawer.
    let root = controller.window().upcast_ref::<gtk::Widget>();
    let drawer: gtk::Revealer = find(root, "overlay_sidebar_revealer").unwrap();
    store.set_downloads_sidebar_open(true);
    assert!(find::<gtk::Box>(drawer.upcast_ref(), "queue_rail").is_some());
    assert!(drawer.reveals_child());
    store.set_downloads_sidebar_open(false);
    assert!(!drawer.reveals_child());

    store.set_activity_log_expanded(true);
    assert!(store.snapshot().activity_log_expanded);
    store.set_activity_log_expanded(false);

    let before_dark = appearance.state().is_dark;
    store.toggle_theme(before_dark);
    assert_ne!(appearance.state().is_dark, before_dark);
    store.toggle_theme(!before_dark);
    assert_eq!(appearance.state().is_dark, before_dark);
    verify_following_dark_system(&store, &appearance);

    verify_reduced_motion(controller.window(), &store);
    verify_playlist_progress_widgets(controller.window(), &store);
    verify_retry_from_transfer_area(controller.window(), &store);

    verify_output_folder_draft(controller.window(), &store, &tmp_root);
    verify_clear_on_history_tab(controller.window(), &store, || {
        while let Ok(event) = events.try_recv() {
            store.handle_event(event);
        }
    });

    verify_activity_log_updates(controller.window(), &store);

    present_preferences_dialog(controller.window(), Rc::clone(&store), &appearance, true);
    let dialog = gtk::Window::list_toplevels()
        .into_iter()
        .find(|w| w.buildable_id().as_deref() == Some("preferences_dialog"))
        .and_downcast::<gtk::Window>()
        .expect("Preferences did not open");
    assert_eq!(
        dialog.titlebar().is_some(),
        appearance.desktop_env().use_csd()
    );
    verify_preferences_accessibility(dialog.upcast_ref());
    verify_failed_preference_save(&dialog, &store, &cfg_dir);
    dialog.close();
    let dialog_weak = dialog.downgrade();
    drop(dialog);
    wait_until("closed Preferences freed", || {
        dialog_weak.upgrade().is_none()
    });

    // Drain any pending main-context callbacks briefly, then shut down cleanly.
    let ctx = glib::MainContext::default();
    while ctx.pending() {
        ctx.iteration(false);
    }

    controller.window().close();
    store.shutdown();
    let _ = std::fs::remove_dir_all(&tmp_root);
}

/// Run the main loop until `done`, for at most two seconds.
fn wait_until(what: &str, done: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while !done() {
        assert!(std::time::Instant::now() < deadline, "timed out: {what}");
        let ctx = glib::MainContext::default();
        while ctx.iteration(false) {
            if done() {
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// GNOME draws the window's shadow or border itself, so its surface is wider than the window. Only
/// the window's own width decides whether the Downloads sidebar opens by itself.
fn verify_sidebar_breakpoint_ignores_shadows(app: &Application) {
    // SAFETY: single-threaded GTK test binary with no concurrent env readers.
    unsafe { std::env::set_var("DABBLER_DE", "gnome") };
    let appearance = AppearanceMonitor::new();
    unsafe { std::env::remove_var("DABBLER_DE") };

    // Probe the compositor/theme's CSD shadow width first so the test works identically on both
    // GTK 4.14 Xvfb (where default_size includes shadow) and GTK 4.20+ Wayland/X11 (where
    // default_size sets the window content width and shadow extends the surface outside it).
    let probe_service = DownloaderService::new(None, None).unwrap();
    let probe_store = DownloaderStore::new(probe_service);
    let probe_ctrl =
        MainWindowController::new(app, Rc::clone(&probe_store), Rc::clone(&appearance));
    let probe_win = probe_ctrl.window();
    probe_win.set_default_size(800, 600);
    probe_win.present();
    wait_until("probe window laid out", || probe_win.width() > 0);
    while glib::MainContext::default().iteration(false) {}
    let shadow = (probe_win.surface().unwrap().width() - probe_win.width()).max(0);
    let request_includes_shadow = probe_win.width() < 800;
    probe_win.destroy();
    probe_store.shutdown();

    let default_w = if shadow > 0 {
        if request_includes_shadow {
            820
        } else {
            820 - (shadow / 2).max(1)
        }
    } else {
        819
    };

    let service = DownloaderService::new(None, None).unwrap();
    let store = DownloaderStore::new(service);
    let controller = MainWindowController::new(app, Rc::clone(&store), appearance);
    let window = controller.window();
    window.set_default_size(default_w, 600);
    window.present();
    wait_until("window laid out", || window.width() > 0);
    while glib::MainContext::default().iteration(false) {}

    assert!(window.width() < 820);
    if shadow > 0 {
        assert!(window.surface().unwrap().width() >= 820);
    }
    assert!(!store.snapshot().downloads_sidebar_open);
    window.destroy();
    store.shutdown();
}

/// The capture column sits in the middle of the main pane at every width, with the Downloads sidebar
/// open or closed, so its buttons are never cut off at the right edge.
fn verify_main_column_centering(app: &Application) {
    const MARGIN: i32 = 28;
    for (width, sidebar_open) in [(640, false), (720, false), (1080, false), (1080, true)] {
        let service = DownloaderService::new(None, None).unwrap();
        let store = DownloaderStore::new(service);
        let controller =
            MainWindowController::new(app, Rc::clone(&store), AppearanceMonitor::new());
        let window = controller.window();
        let root = window.upcast_ref::<gtk::Widget>();
        let pane: gtk::ScrolledWindow = find(root, "left_pane_scroll").unwrap();
        let stage: gtk::Box = find(root, "left_stage").unwrap();
        let sidebar: gtk::Revealer = find(root, "inline_sidebar_revealer").unwrap();

        window.set_default_size(width, 600);
        window.present();
        wait_until("window laid out", || window.width() > 0);
        while glib::MainContext::default().iteration(false) {}
        // Wide windows open the sidebar by themselves.
        store.set_downloads_sidebar_open(sidebar_open);
        wait_until("column fills the pane up to its maximum", || {
            sidebar.is_child_revealed() == sidebar_open
                && (pane.width() < window.width()) == sidebar_open
                && stage.width() == pane.width().min(660) - 2 * MARGIN
        });

        let (left, right) = side_gaps(stage.upcast_ref(), pane.upcast_ref());
        assert!(
            left >= MARGIN as f32 && (left - right).abs() <= 1.0,
            "column off center at {width}px, sidebar open: {sidebar_open}: {left} / {right}"
        );
        window.destroy();
        store.shutdown();
    }
}

/// Leaving the folder field saves the path, but switching to another window while typing does not.
fn verify_output_folder_draft(
    window: &gtk::ApplicationWindow,
    store: &DownloaderStore,
    tmp: &Path,
) {
    let root = window.upcast_ref::<gtk::Widget>();
    let folder: gtk::Entry = find(root, "output_dir_entry").unwrap();
    let url: gtk::Entry = find(root, "url_entry").unwrap();
    let saved = store.snapshot().settings.output_dir;
    let typed = tmp.join("half-typed");

    window.present();
    wait_until("main window active", || window.is_active());
    folder.grab_focus();
    folder.set_text(typed.to_str().unwrap());

    let other = gtk::Window::new();
    other.present();
    wait_until("main window inactive", || !window.is_active());
    assert!(!typed.exists(), "a half-typed folder was created");
    assert_eq!(store.snapshot().settings.output_dir, saved);
    assert_eq!(folder.text(), typed.to_str().unwrap());

    other.destroy();
    window.present();
    wait_until("main window active again", || window.is_active());
    url.grab_focus();
    assert!(typed.is_dir());
    assert_eq!(folder.text(), typed.to_str().unwrap());
    store.commit_output_dir(saved);
}

/// Clear on the History tab removes everything the tab lists, not only the saved entries.
fn verify_clear_on_history_tab(
    window: &gtk::ApplicationWindow,
    store: &DownloaderStore,
    pump_events: impl Fn(),
) {
    let root = window.upcast_ref::<gtk::Widget>();
    let clear: gtk::Button = find(root, "clear_history_btn").unwrap();
    let list: gtk::ListBox = find(root, "queue_list_box").unwrap();

    // Without yt-dlp the job fails at once, offline.
    let mut settings = store.snapshot().settings;
    settings.allow_system_binaries = false;
    store.update_settings(settings);
    store.set_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string());
    store.submit_download();
    assert_eq!(store.snapshot().form_error, None);
    wait_until("job failed and saved to history", || {
        pump_events();
        let model = store.snapshot();
        model.has_finished_live_jobs() && model.has_history_entries()
    });

    store.set_queue_filter(QueueFilter::History);
    assert!(clear.get_visible() && list.row_at_index(0).is_some());
    clear.emit_clicked();
    wait_until("history tab empty", || {
        pump_events();
        list.row_at_index(0).is_none()
    });
    assert!(!clear.get_visible());
    store.set_queue_filter(QueueFilter::All);
}

/// Every switch and spin button is named after its visible title, and Tab does not stop on the rows
/// around them. Dropdowns cannot be checked here: GTK labels them itself, with only their value.
fn verify_preferences_accessibility(root: &gtk::Widget) {
    let mut controls = 0;
    let mut pending = vec![root.clone()];
    while let Some(widget) = pending.pop() {
        if widget.is::<gtk::Switch>() || widget.is::<gtk::SpinButton>() {
            controls += 1;
            assert!(
                gtk::test_accessible_has_relation(&widget, gtk::AccessibleRelation::LabelledBy),
                "{:?} has no accessible name",
                widget.buildable_id()
            );
        }
        assert!(!widget.has_css_class("prefs-row") || !widget.is_focusable());
        let mut child = widget.first_child();
        while let Some(next) = child {
            child = next.next_sibling();
            pending.push(next);
        }
    }
    assert_eq!(controls, 6);
}

/// A preference that could not be saved goes back to the saved value and says why, in Preferences.
fn verify_failed_preference_save(dialog: &gtk::Window, store: &DownloaderStore, cfg_dir: &Path) {
    let root = dialog.upcast_ref::<gtk::Widget>();
    let switch: gtk::Switch = find(root, "pref_firefox_cookies_row").unwrap();
    let format: gtk::DropDown = find(root, "pref_yt_mode_row").unwrap();
    let concurrent: gtk::SpinButton = find(root, "pref_max_concurrent_row").unwrap();
    let notice: gtk::Box = find(root, "pref_error_notice").unwrap();
    assert!(!notice.get_visible());

    // A file where the settings folder belongs fails every save, also when running as root.
    let settings_dir = cfg_dir.join("dabbler");
    let moved = cfg_dir.join("moved");
    std::fs::rename(&settings_dir, &moved).unwrap();
    std::fs::write(&settings_dir, "").unwrap();

    let saved = store.snapshot().settings;
    switch.set_active(!switch.is_active());
    assert_eq!(switch.is_active(), saved.default_use_firefox_cookies);
    assert_eq!(switch.state(), saved.default_use_firefox_cookies);
    assert!(notice.get_visible());
    format.set_selected(1 - format.selected());
    assert_eq!(format.selected(), 0);
    concurrent.set_value(3.0);
    assert_eq!((concurrent.value(), concurrent.text().as_str()), (1.0, "1"));
    assert_eq!(store.snapshot().settings, saved);

    std::fs::remove_file(&settings_dir).unwrap();
    std::fs::rename(&moved, &settings_dir).unwrap();
    switch.set_active(!switch.is_active());
    assert_ne!(
        store.snapshot().settings.default_use_firefox_cookies,
        saved.default_use_firefox_cookies
    );
    assert!(!notice.get_visible());
}

/// GTK's own theme has to go dark with the app when it follows a dark system.
fn verify_following_dark_system(store: &DownloaderStore, appearance: &AppearanceMonitor) {
    let settings = gtk::Settings::default().unwrap();
    let theme_before = settings.gtk_theme_name();
    store.set_theme(ThemePreference::System);
    settings.set_gtk_theme_name(Some("Adwaita-dark"));
    assert!(appearance.state().is_dark && appearance.state().follows_system);

    // GTK 4.20+ has `gtk-interface-color-scheme`; older versions only the prefer-dark flag.
    if settings
        .find_property("gtk-interface-color-scheme")
        .is_some()
    {
        let scheme = settings.property_value("gtk-interface-color-scheme");
        let (_, scheme) = glib::EnumValue::from_value(&scheme).unwrap();
        assert_eq!(scheme.nick(), "dark");
    } else {
        assert!(settings.is_gtk_application_prefer_dark_theme());
    }

    settings.set_gtk_theme_name(theme_before.as_deref());

    // That GTK setting alone makes a new start dark, before the portal answers.
    store.set_theme(ThemePreference::Dark);
    assert!(AppearanceMonitor::new().state().is_dark);
    store.set_theme(ThemePreference::System);
}

/// First descendant of `root` with the given Blueprint id.
fn find<T: IsA<gtk::Widget>>(root: &gtk::Widget, id: &str) -> Option<T> {
    if root.buildable_id().as_deref() == Some(id) {
        return root.clone().downcast().ok();
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = find(&widget, id) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

fn is_pulsing(bar: &gtk::ProgressBar) -> bool {
    let progress = bar.first_child().and_then(|trough| trough.first_child());
    progress.is_some_and(|node| node.has_css_class("pulse"))
}

fn playlist_job(id: &str, created_at_ms: i64) -> JobSnapshot {
    JobSnapshot {
        id: id.to_string(),
        target: DownloadTarget::YouTube,
        url: "https://www.youtube.com/playlist?list=PL123".to_string(),
        title: Some("First".to_string()),
        format_summary: "MP4 1080p".to_string(),
        output_dir: "/tmp".to_string(),
        output_files: Vec::new(),
        state: JobState::Preparing,
        status_message: "Preparing…".to_string(),
        percent: None,
        total_size: None,
        speed: None,
        eta: None,
        playlist_index: Some(1),
        playlist_count: Some(2),
        error: None,
        error_hint: None,
        logs: Vec::new(),
        created_at_ms,
    }
}

/// Retrying updates the store, which notifies the transfer area while its button is still handling
/// the click. That used to abort the app.
fn verify_retry_from_transfer_area(window: &gtk::ApplicationWindow, store: &DownloaderStore) {
    let mut job = playlist_job("smoke-failed", 300);
    job.state = JobState::Failed;
    // Rejected before anything is downloaded, so the test stays offline.
    job.url = "not a url".to_string();
    store.handle_event(DownloaderEvent::QueueChanged { jobs: vec![job] });

    let root = window.upcast_ref::<gtk::Widget>();
    let retry: gtk::Button = find(root, "status_firefox_retry_btn").unwrap();
    retry.emit_clicked();
    assert!(store.snapshot().form_error.is_some());

    store.handle_event(DownloaderEvent::QueueChanged { jobs: Vec::new() });
}

/// Under Reduced Motion the form's rows and the update banner appear without sliding.
fn verify_reduced_motion(window: &gtk::ApplicationWindow, store: &DownloaderStore) {
    let root = window.upcast_ref::<gtk::Widget>();
    let stage: gtk::Box = find(root, "left_stage").unwrap();
    let banner = stage.first_child().and_downcast::<gtk::Revealer>().unwrap();
    let revealers = [
        find(root, "resolution_revealer").unwrap(),
        find(root, "form_error_revealer").unwrap(),
        banner,
    ];
    let settings = gtk::Settings::default().unwrap();
    for (animations, duration) in [(false, 0), (true, 150)] {
        settings.set_gtk_enable_animations(animations);
        store.handle_event(DownloaderEvent::QueueChanged { jobs: Vec::new() });
        for revealer in &revealers {
            assert_eq!(revealer.transition_duration(), duration);
        }
    }
}

/// New lines leave the selection and reading position in the Activity Log alone, and the view only
/// follows them from its bottom.
fn verify_activity_log_updates(window: &gtk::ApplicationWindow, store: &DownloaderStore) {
    // The expander holds the log only while it is open.
    store.set_activity_log_expanded(true);
    let root = window.upcast_ref::<gtk::Widget>();
    let view: gtk::TextView = find(root, "log_text_view").unwrap();
    let scroll: gtk::ScrolledWindow = find(root, "log_scroll").unwrap();
    let (buffer, adj) = (view.buffer(), scroll.vadjustment());
    let at_bottom = || adj.value() + adj.page_size() >= adj.upper() - 1.0;
    let append = |line: String| {
        let height = adj.upper();
        store.handle_event(DownloaderEvent::JobLogAppended {
            job_id: "smoke-log".to_string(),
            line,
        });
        wait_until("log line laid out", || adj.upper() != height);
    };

    let mut job = playlist_job("smoke-log", 400);
    job.logs = (0..MAX_LOG_LINES_PER_JOB - 6)
        .map(|n| format!("ligne n° {n}"))
        .collect();
    store.handle_event(DownloaderEvent::QueueChanged { jobs: vec![job] });
    wait_until("log laid out at its newest line", || {
        adj.page_size() > 0.0 && adj.upper() > 4.0 * adj.page_size() && at_bottom()
    });
    for n in 0..3 {
        append(format!("followed {n}"));
        wait_until("log followed", at_bottom);
    }

    let selected = |buffer: &gtk::TextBuffer| {
        let (start, end) = buffer.selection_bounds()?;
        Some(buffer.text(&start, &end, false).to_string())
    };
    let line = |n| buffer.iter_at_line(n).unwrap();
    buffer.select_range(&line(500), &line(501));
    adj.set_value((adj.upper() / 2.0).floor());
    let value = adj.value();
    for n in 0..3 {
        append(format!("read {n}"));
    }
    assert_eq!(selected(&buffer).as_deref(), Some("ligne n° 500\n"));
    // Fractional display scaling can round `adj.value()` by at most 1 logical pixel on layout.
    assert!(
        (adj.value() - value).abs() <= 1.0,
        "scroll moved while reading: {} vs {value}",
        adj.value()
    );

    // At the core's cap the oldest line goes with each new one.
    store.handle_event(DownloaderEvent::JobLogAppended {
        job_id: "smoke-log".to_string(),
        line: "past the cap".to_string(),
    });
    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
    assert!(text.starts_with("ligne n° 1\n") && text.ends_with("read 2\npast the cap"));
    assert_eq!(selected(&buffer).as_deref(), Some("ligne n° 500\n"));

    // Back at the bottom the view follows again, also while the oldest lines go.
    adj.set_value(adj.upper());
    for n in 0..3 {
        append(format!("wrapped {n} ").repeat(80));
        wait_until("log followed at the cap", at_bottom);
    }

    store.handle_event(DownloaderEvent::QueueChanged { jobs: Vec::new() });
    assert_eq!(
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), false),
        "No activity output yet."
    );
    store.set_activity_log_expanded(false);
}

/// Playlist snapshots reach the transfer area and the Downloads row without replacing widgets.
fn verify_playlist_progress_widgets(window: &gtk::ApplicationWindow, store: &DownloaderStore) {
    let send = |job: &JobSnapshot| {
        store.handle_event(DownloaderEvent::JobUpdated { job: job.clone() });
    };
    let settings = gtk::Settings::default().unwrap();
    let animations_before = settings.is_gtk_enable_animations();
    settings.set_gtk_enable_animations(true);

    let mut job = playlist_job("smoke-playlist", 100);
    send(&job);

    let root = window.upcast_ref::<gtk::Widget>();
    let title: gtk::Label = find(root, "status_job_title_label").unwrap();
    let phase: gtk::Label = find(root, "status_phase_label").unwrap();
    let percent: gtk::Label = find(root, "status_percent_label").unwrap();
    let bar: gtk::ProgressBar = find(root, "status_progress_bar").unwrap();
    let list: gtk::ListBox = find(root, "queue_list_box").unwrap();
    let row = list.row_at_index(0).unwrap().upcast::<gtk::Widget>();
    let row_title: gtk::Label = find(&row, "row_title_label").unwrap();
    let row_status: gtk::Label = find(&row, "row_status_label").unwrap();
    let row_bar: gtk::ProgressBar = find(&row, "row_micro_progress").unwrap();
    let row_cancel: gtk::Button = find(&row, "row_cancel_btn").unwrap();

    // Nothing measurable yet: both bars pulse, or rest at a fixed fill under Reduced Motion.
    assert!(is_pulsing(&bar) && is_pulsing(&row_bar));
    settings.set_gtk_enable_animations(false);
    job.status_message = "Still preparing…".to_string();
    send(&job);
    let still_pulsing_row = is_pulsing(&row_bar);
    assert!(!is_pulsing(&bar));
    assert_eq!(bar.fraction(), 0.25);
    // The row presentation did not change, so its own timer notices the setting.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while is_pulsing(&row_bar) && std::time::Instant::now() < deadline {
        glib::MainContext::default().iteration(false);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(still_pulsing_row && !is_pulsing(&row_bar));
    assert_eq!(row_bar.fraction(), 0.25);
    settings.set_gtk_enable_animations(true);

    job.state = JobState::Downloading;
    job.percent = Some(40.0);
    send(&job);
    assert_eq!(title.label(), "First");
    assert_eq!(phase.label(), "Item 1 of 2 · Downloading");
    assert_eq!(percent.label(), "20.0%");
    assert_eq!((bar.fraction(), row_bar.fraction()), (0.2, 0.2));
    assert!(!is_pulsing(&bar) && !is_pulsing(&row_bar));

    job.state = JobState::Processing;
    send(&job);
    assert_eq!((bar.fraction(), row_bar.fraction()), (0.5, 0.5));

    job.state = JobState::Preparing;
    job.title = Some("Second".to_string());
    job.playlist_index = Some(2);
    job.percent = None;
    job.output_files = vec!["/tmp/First.mp4".to_string()];
    send(&job);
    assert_eq!(
        (title.label(), row_title.label()),
        ("Second".into(), "Second".into())
    );
    assert_eq!(row_status.label(), "Item 2 of 2 · 50%");
    assert_eq!((bar.fraction(), row_bar.fraction()), (0.5, 0.5));

    // The last step from the 99.9% cap still fills the bar.
    job.state = JobState::Processing;
    send(&job);
    assert!((bar.fraction() - 0.999).abs() < 1e-9);
    assert_eq!(percent.label(), "99.9%");

    // Another row arriving and progress ticks keep the same row and Cancel button.
    let mut queued = playlist_job("smoke-queued", 200);
    queued.state = JobState::Queued;
    send(&queued);
    assert_eq!(
        list.row_at_index(0).unwrap().upcast_ref::<gtk::Widget>(),
        &row
    );
    assert_eq!(
        find::<gtk::Button>(&row, "row_cancel_btn").unwrap(),
        row_cancel
    );
    assert!(row_cancel.get_visible());

    job.state = JobState::Completed;
    job.percent = Some(100.0);
    send(&job);
    assert_eq!(percent.label(), "…", "the queued job is focal now");
    // Finished rows move below queued ones and swap Cancel for Reveal.
    assert_eq!(
        list.row_at_index(1).unwrap().upcast_ref::<gtk::Widget>(),
        &row
    );
    assert_eq!(row_status.label(), "Completed");
    assert!(row_status.has_css_class("row-status-done"));
    assert!(!row_status.has_css_class("row-status-active"));
    assert!(!row_cancel.get_visible() && !row_bar.get_visible());
    assert!(find::<gtk::Button>(&row, "row_reveal_btn")
        .unwrap()
        .get_visible());

    store.handle_event(DownloaderEvent::QueueChanged { jobs: vec![job] });
    assert_eq!(percent.label(), "100%");
    assert_eq!(bar.fraction(), 1.0);
    assert!(list.row_at_index(1).is_none());
    store.handle_event(DownloaderEvent::QueueChanged { jobs: Vec::new() });
    assert!(list.row_at_index(0).is_none());
    settings.set_gtk_enable_animations(animations_before);
}
