//! Native `AdwPreferencesDialog` (`General` + `Tools` pages) loaded from Blueprint template
//! `preferences_dialog.blp`.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use downloader_core::SidecarHealth;
use gtk::{Builder, Button, Spinner};

use crate::platform::file_dialogs::pick_output_folder;
use crate::state::model::{
    format_tool_subtitle, resolution_from_index, resolution_to_index, theme_from_index,
    theme_to_index, youtube_mode_from_index, youtube_mode_to_index, UiModel, RESOURCE_PREFIX,
};
use crate::state::store::DownloaderStore;

/// Present the Preferences dialog over `window`, optionally focusing `"general"` or `"tools"`.
pub fn present_preferences_dialog(
    window: &adw::ApplicationWindow,
    store: Rc<DownloaderStore>,
    initial_page: Option<&str>,
) {
    let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/preferences_dialog.ui"));
    let dialog: adw::PreferencesDialog = builder
        .object("preferences_dialog")
        .expect("preferences_dialog.ui missing `preferences_dialog`");

    // General page widgets.
    let output_dir_row: adw::ActionRow = builder
        .object("pref_output_dir_row")
        .expect("preferences_dialog.ui missing `pref_output_dir_row`");
    let browse_folder_btn: Button = builder
        .object("pref_browse_folder_btn")
        .expect("preferences_dialog.ui missing `pref_browse_folder_btn`");
    let theme_row: adw::ComboRow = builder
        .object("pref_theme_row")
        .expect("preferences_dialog.ui missing `pref_theme_row`");
    let yt_mode_row: adw::ComboRow = builder
        .object("pref_yt_mode_row")
        .expect("preferences_dialog.ui missing `pref_yt_mode_row`");
    let yt_resolution_row: adw::ComboRow = builder
        .object("pref_yt_resolution_row")
        .expect("preferences_dialog.ui missing `pref_yt_resolution_row`");
    let firefox_cookies_row: adw::SwitchRow = builder
        .object("pref_firefox_cookies_row")
        .expect("preferences_dialog.ui missing `pref_firefox_cookies_row`");
    let auto_detect_row: adw::SwitchRow = builder
        .object("pref_auto_detect_row")
        .expect("preferences_dialog.ui missing `pref_auto_detect_row`");
    let max_concurrent_row: adw::SpinRow = builder
        .object("pref_max_concurrent_row")
        .expect("preferences_dialog.ui missing `pref_max_concurrent_row`");

    // Tools page widgets.
    let ytdlp_row: adw::ActionRow = builder
        .object("pref_ytdlp_row")
        .expect("preferences_dialog.ui missing `pref_ytdlp_row`");
    let ffmpeg_row: adw::ActionRow = builder
        .object("pref_ffmpeg_row")
        .expect("preferences_dialog.ui missing `pref_ffmpeg_row`");
    let deno_row: adw::ActionRow = builder
        .object("pref_deno_row")
        .expect("preferences_dialog.ui missing `pref_deno_row`");
    let tools_summary_row: adw::ActionRow = builder
        .object("pref_tools_summary_row")
        .expect("preferences_dialog.ui missing `pref_tools_summary_row`");
    let update_ytdlp_btn: Button = builder
        .object("pref_update_ytdlp_btn")
        .expect("preferences_dialog.ui missing `pref_update_ytdlp_btn`");
    let update_spinner: Spinner = builder
        .object("pref_update_spinner")
        .expect("preferences_dialog.ui missing `pref_update_spinner`");
    let refresh_tools_btn: Button = builder
        .object("pref_refresh_tools_btn")
        .expect("preferences_dialog.ui missing `pref_refresh_tools_btn`");
    let auto_check_updates_row: adw::SwitchRow = builder
        .object("pref_auto_check_updates_row")
        .expect("preferences_dialog.ui missing `pref_auto_check_updates_row`");
    let allow_system_bins_row: adw::SwitchRow = builder
        .object("pref_allow_system_bins_row")
        .expect("preferences_dialog.ui missing `pref_allow_system_bins_row`");

    let syncing = Rc::new(Cell::new(false));

    // Browse default output folder.
    {
        let window = window.clone();
        let store = Rc::clone(&store);
        browse_folder_btn.connect_clicked(move |_| {
            let current = store.snapshot().settings.output_dir;
            let store = Rc::clone(&store);
            pick_output_folder(&window, Some(&current), move |path| {
                store.commit_output_dir(path.to_string_lossy().into_owned());
            });
        });
    }

    // Appearance.
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        theme_row.connect_selected_notify(move |row| {
            if !syncing.get() {
                store.set_theme(theme_from_index(row.selected()));
            }
        });
    }

    // Default YouTube format.
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        yt_mode_row.connect_selected_notify(move |row| {
            if !syncing.get() {
                let mut settings = store.snapshot().settings;
                settings.default_youtube_mode = youtube_mode_from_index(row.selected());
                store.update_settings(settings);
            }
        });
    }

    // Default YouTube resolution.
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        yt_resolution_row.connect_selected_notify(move |row| {
            if !syncing.get() {
                let mut settings = store.snapshot().settings;
                settings.default_youtube_resolution = resolution_from_index(row.selected());
                store.update_settings(settings);
            }
        });
    }

    // Default Firefox cookies.
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        firefox_cookies_row.connect_active_notify(move |row| {
            if !syncing.get() {
                let mut settings = store.snapshot().settings;
                settings.default_use_firefox_cookies = row.is_active();
                store.update_settings(settings);
            }
        });
    }

    // Auto-switch tab on pasted URL.
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        auto_detect_row.connect_active_notify(move |row| {
            if !syncing.get() {
                let mut settings = store.snapshot().settings;
                settings.auto_detect_url_target = row.is_active();
                store.update_settings(settings);
            }
        });
    }

    // Max concurrent downloads (1..=3).
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        max_concurrent_row.connect_value_notify(move |row| {
            if !syncing.get() {
                let mut settings = store.snapshot().settings;
                settings.max_concurrent_downloads = row.value().round().clamp(1.0, 3.0) as u8;
                store.update_settings(settings);
            }
        });
    }

    // Check for yt-dlp Updates button.
    {
        let store = Rc::clone(&store);
        update_ytdlp_btn.connect_clicked(move |_| {
            store.trigger_yt_dlp_update();
        });
    }

    // Refresh sidecar status button.
    {
        let store = Rc::clone(&store);
        refresh_tools_btn.connect_clicked(move |_| {
            store.refresh_sidecars();
        });
    }

    // Auto-check yt-dlp updates switch.
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        auto_check_updates_row.connect_active_notify(move |row| {
            if !syncing.get() {
                let mut settings = store.snapshot().settings;
                settings.auto_check_yt_dlp_updates = row.is_active();
                store.update_settings(settings);
            }
        });
    }

    // Allow system PATH binaries switch.
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        allow_system_bins_row.connect_active_notify(move |row| {
            if !syncing.get() {
                let mut settings = store.snapshot().settings;
                settings.allow_system_binaries = row.is_active();
                store.update_settings(settings);
            }
        });
    }

    // Sync dialog contents weakly so closed dialogs are dropped cleanly.
    {
        let dialog_weak = dialog.downgrade();
        let syncing = Rc::clone(&syncing);
        let output_dir_row = output_dir_row.downgrade();
        let theme_row = theme_row.downgrade();
        let yt_mode_row = yt_mode_row.downgrade();
        let yt_resolution_row = yt_resolution_row.downgrade();
        let firefox_cookies_row = firefox_cookies_row.downgrade();
        let auto_detect_row = auto_detect_row.downgrade();
        let max_concurrent_row = max_concurrent_row.downgrade();
        let ytdlp_row = ytdlp_row.downgrade();
        let ffmpeg_row = ffmpeg_row.downgrade();
        let deno_row = deno_row.downgrade();
        let tools_summary_row = tools_summary_row.downgrade();
        let update_ytdlp_btn = update_ytdlp_btn.downgrade();
        let update_spinner = update_spinner.downgrade();
        let auto_check_updates_row = auto_check_updates_row.downgrade();
        let allow_system_bins_row = allow_system_bins_row.downgrade();

        store.subscribe_while(move |model| {
            if dialog_weak.upgrade().is_none() {
                return false;
            }
            let (
                Some(output_dir_row),
                Some(theme_row),
                Some(yt_mode_row),
                Some(yt_resolution_row),
                Some(firefox_cookies_row),
                Some(auto_detect_row),
                Some(max_concurrent_row),
                Some(ytdlp_row),
                Some(ffmpeg_row),
                Some(deno_row),
                Some(tools_summary_row),
                Some(update_ytdlp_btn),
                Some(update_spinner),
                Some(auto_check_updates_row),
                Some(allow_system_bins_row),
            ) = (
                output_dir_row.upgrade(),
                theme_row.upgrade(),
                yt_mode_row.upgrade(),
                yt_resolution_row.upgrade(),
                firefox_cookies_row.upgrade(),
                auto_detect_row.upgrade(),
                max_concurrent_row.upgrade(),
                ytdlp_row.upgrade(),
                ffmpeg_row.upgrade(),
                deno_row.upgrade(),
                tools_summary_row.upgrade(),
                update_ytdlp_btn.upgrade(),
                update_spinner.upgrade(),
                auto_check_updates_row.upgrade(),
                allow_system_bins_row.upgrade(),
            )
            else {
                return false;
            };

            syncing.set(true);
            sync_preferences_dialog(
                model,
                &output_dir_row,
                &theme_row,
                &yt_mode_row,
                &yt_resolution_row,
                &firefox_cookies_row,
                &auto_detect_row,
                &max_concurrent_row,
                &ytdlp_row,
                &ffmpeg_row,
                &deno_row,
                &tools_summary_row,
                &update_ytdlp_btn,
                &update_spinner,
                &auto_check_updates_row,
                &allow_system_bins_row,
            );
            syncing.set(false);
            true
        });
    }

    if let Some(page_name) = initial_page {
        dialog.set_visible_page_name(page_name);
    }

    dialog.present(Some(window));
}

#[allow(clippy::too_many_arguments)]
fn sync_preferences_dialog(
    model: &UiModel,
    output_dir_row: &adw::ActionRow,
    theme_row: &adw::ComboRow,
    yt_mode_row: &adw::ComboRow,
    yt_resolution_row: &adw::ComboRow,
    firefox_cookies_row: &adw::SwitchRow,
    auto_detect_row: &adw::SwitchRow,
    max_concurrent_row: &adw::SpinRow,
    ytdlp_row: &adw::ActionRow,
    ffmpeg_row: &adw::ActionRow,
    deno_row: &adw::ActionRow,
    tools_summary_row: &adw::ActionRow,
    update_ytdlp_btn: &Button,
    update_spinner: &Spinner,
    auto_check_updates_row: &adw::SwitchRow,
    allow_system_bins_row: &adw::SwitchRow,
) {
    output_dir_row.set_subtitle(&model.settings.output_dir);

    let theme_idx = theme_to_index(model.settings.theme);
    if theme_row.selected() != theme_idx {
        theme_row.set_selected(theme_idx);
    }

    let mode_idx = youtube_mode_to_index(model.settings.default_youtube_mode);
    if yt_mode_row.selected() != mode_idx {
        yt_mode_row.set_selected(mode_idx);
    }

    let res_idx = resolution_to_index(model.settings.default_youtube_resolution);
    if yt_resolution_row.selected() != res_idx {
        yt_resolution_row.set_selected(res_idx);
    }

    if firefox_cookies_row.is_active() != model.settings.default_use_firefox_cookies {
        firefox_cookies_row.set_active(model.settings.default_use_firefox_cookies);
    }

    if auto_detect_row.is_active() != model.settings.auto_detect_url_target {
        auto_detect_row.set_active(model.settings.auto_detect_url_target);
    }

    let desired_concurrent = model.settings.max_concurrent_downloads as f64;
    if (max_concurrent_row.value() - desired_concurrent).abs() > f64::EPSILON {
        max_concurrent_row.set_value(desired_concurrent);
    }

    // Tools page.
    let status = &model.sidecar_status;
    ytdlp_row.set_subtitle(&format_tool_subtitle(&status.yt_dlp));
    ffmpeg_row.set_subtitle(&format_tool_subtitle(&status.ffmpeg));
    deno_row.set_subtitle(&format_tool_subtitle(&status.deno));
    tools_summary_row.set_subtitle(&status.summary_message);

    let is_updating = status.health == SidecarHealth::Updating;
    update_spinner.set_visible(is_updating);
    update_spinner.set_spinning(is_updating);
    update_ytdlp_btn.set_sensitive(!is_updating && !model.has_active_download());
    update_ytdlp_btn.set_label(if is_updating {
        "Updating…"
    } else {
        "Check for yt-dlp Updates"
    });

    if auto_check_updates_row.is_active() != model.settings.auto_check_yt_dlp_updates {
        auto_check_updates_row.set_active(model.settings.auto_check_yt_dlp_updates);
    }

    if allow_system_bins_row.is_active() != model.settings.allow_system_binaries {
        allow_system_bins_row.set_active(model.settings.allow_system_binaries);
    }
}
