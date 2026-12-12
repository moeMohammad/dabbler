//! Headless GTK4 + Libadwaita smoke tests executed under `xvfb-run -a cargo test -p universal-downloader-linux`.

#![cfg(feature = "gui")]

use std::sync::Once;

use gtk::Builder;
use universal_downloader_linux::register_resources;
use universal_downloader_linux::state::model::RESOURCE_PREFIX;

static INIT: Once = Once::new();

fn ensure_gtk_and_resources() {
    INIT.call_once(|| {
        adw::init().expect("failed to initialize Libadwaita (run under xvfb-run on headless CI)");
        register_resources();
    });
}

#[test]
fn blueprint_ui_templates_load_with_expected_widgets() {
    ensure_gtk_and_resources();

    // 1. Main window Blueprint template
    let win_builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/window.ui"));
    let _window: adw::ApplicationWindow = win_builder
        .object("main_window")
        .expect("missing main_window");
    let _toast_overlay: adw::ToastOverlay = win_builder
        .object("toast_overlay")
        .expect("missing toast_overlay");
    let _url_entry: gtk::Entry = win_builder.object("url_entry").expect("missing url_entry");
    let _advanced: adw::ExpanderRow = win_builder
        .object("advanced_cookies_expander")
        .expect("missing advanced_cookies_expander");
    let _progress: gtk::ProgressBar = win_builder
        .object("status_progress_bar")
        .expect("missing status_progress_bar");
    let _log_expander: adw::ExpanderRow = win_builder
        .object("activity_log_expander")
        .expect("missing activity_log_expander");

    // 2. Preferences dialog Blueprint template
    let pref_builder =
        Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/preferences_dialog.ui"));
    let _dialog: adw::PreferencesDialog = pref_builder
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
