//! Native `AdwPreferencesDialog` (`General` + `Tools` pages) loaded from Blueprint template
//! `preferences_dialog.blp` following the Quiet Workbench flat visual language.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use downloader_core::{SidecarHealth, ToolVersionInfo};
use gtk::{accessible, glib, Builder, Button, Image, Label, Spinner};

use crate::platform::file_dialogs::pick_output_folder;
use crate::state::model::{
    format_sidecar_health_text, format_tool_path, format_tool_version_text, resolution_from_index,
    resolution_to_index, theme_from_index, theme_to_index, youtube_mode_from_index,
    youtube_mode_to_index, UiModel, RESOURCE_PREFIX,
};
use crate::state::store::DownloaderStore;

struct PrefWidgets {
    dialog: adw::PreferencesDialog,
    output_dir_row: adw::ActionRow,
    theme_row: adw::ComboRow,
    yt_mode_row: adw::ComboRow,
    yt_resolution_row: adw::ComboRow,
    firefox_cookies_row: adw::SwitchRow,
    auto_detect_row: adw::SwitchRow,
    max_concurrent_row: adw::SpinRow,
    allow_system_bins_row: adw::SwitchRow,
    tools_summary_row: adw::ActionRow,
    health_label: Label,
    update_ytdlp_btn: Button,
    update_spinner: Spinner,
    auto_check_updates_row: adw::SwitchRow,
    ytdlp_row: adw::ActionRow,
    ytdlp_status_icon: Image,
    ytdlp_version_label: Label,
    ffmpeg_row: adw::ActionRow,
    ffmpeg_status_icon: Image,
    ffmpeg_version_label: Label,
    deno_row: adw::ActionRow,
    deno_status_icon: Image,
    deno_version_label: Label,
}

struct PrefWeakWidgets {
    dialog: glib::WeakRef<adw::PreferencesDialog>,
    output_dir_row: glib::WeakRef<adw::ActionRow>,
    theme_row: glib::WeakRef<adw::ComboRow>,
    yt_mode_row: glib::WeakRef<adw::ComboRow>,
    yt_resolution_row: glib::WeakRef<adw::ComboRow>,
    firefox_cookies_row: glib::WeakRef<adw::SwitchRow>,
    auto_detect_row: glib::WeakRef<adw::SwitchRow>,
    max_concurrent_row: glib::WeakRef<adw::SpinRow>,
    allow_system_bins_row: glib::WeakRef<adw::SwitchRow>,
    tools_summary_row: glib::WeakRef<adw::ActionRow>,
    health_label: glib::WeakRef<Label>,
    update_ytdlp_btn: glib::WeakRef<Button>,
    update_spinner: glib::WeakRef<Spinner>,
    auto_check_updates_row: glib::WeakRef<adw::SwitchRow>,
    ytdlp_row: glib::WeakRef<adw::ActionRow>,
    ytdlp_status_icon: glib::WeakRef<Image>,
    ytdlp_version_label: glib::WeakRef<Label>,
    ffmpeg_row: glib::WeakRef<adw::ActionRow>,
    ffmpeg_status_icon: glib::WeakRef<Image>,
    ffmpeg_version_label: glib::WeakRef<Label>,
    deno_row: glib::WeakRef<adw::ActionRow>,
    deno_status_icon: glib::WeakRef<Image>,
    deno_version_label: glib::WeakRef<Label>,
}

impl PrefWidgets {
    fn downgrade(&self) -> PrefWeakWidgets {
        PrefWeakWidgets {
            dialog: self.dialog.downgrade(),
            output_dir_row: self.output_dir_row.downgrade(),
            theme_row: self.theme_row.downgrade(),
            yt_mode_row: self.yt_mode_row.downgrade(),
            yt_resolution_row: self.yt_resolution_row.downgrade(),
            firefox_cookies_row: self.firefox_cookies_row.downgrade(),
            auto_detect_row: self.auto_detect_row.downgrade(),
            max_concurrent_row: self.max_concurrent_row.downgrade(),
            allow_system_bins_row: self.allow_system_bins_row.downgrade(),
            tools_summary_row: self.tools_summary_row.downgrade(),
            health_label: self.health_label.downgrade(),
            update_ytdlp_btn: self.update_ytdlp_btn.downgrade(),
            update_spinner: self.update_spinner.downgrade(),
            auto_check_updates_row: self.auto_check_updates_row.downgrade(),
            ytdlp_row: self.ytdlp_row.downgrade(),
            ytdlp_status_icon: self.ytdlp_status_icon.downgrade(),
            ytdlp_version_label: self.ytdlp_version_label.downgrade(),
            ffmpeg_row: self.ffmpeg_row.downgrade(),
            ffmpeg_status_icon: self.ffmpeg_status_icon.downgrade(),
            ffmpeg_version_label: self.ffmpeg_version_label.downgrade(),
            deno_row: self.deno_row.downgrade(),
            deno_status_icon: self.deno_status_icon.downgrade(),
            deno_version_label: self.deno_version_label.downgrade(),
        }
    }
}

impl PrefWeakWidgets {
    fn upgrade(&self) -> Option<PrefWidgets> {
        Some(PrefWidgets {
            dialog: self.dialog.upgrade()?,
            output_dir_row: self.output_dir_row.upgrade()?,
            theme_row: self.theme_row.upgrade()?,
            yt_mode_row: self.yt_mode_row.upgrade()?,
            yt_resolution_row: self.yt_resolution_row.upgrade()?,
            firefox_cookies_row: self.firefox_cookies_row.upgrade()?,
            auto_detect_row: self.auto_detect_row.upgrade()?,
            max_concurrent_row: self.max_concurrent_row.upgrade()?,
            allow_system_bins_row: self.allow_system_bins_row.upgrade()?,
            tools_summary_row: self.tools_summary_row.upgrade()?,
            health_label: self.health_label.upgrade()?,
            update_ytdlp_btn: self.update_ytdlp_btn.upgrade()?,
            update_spinner: self.update_spinner.upgrade()?,
            auto_check_updates_row: self.auto_check_updates_row.upgrade()?,
            ytdlp_row: self.ytdlp_row.upgrade()?,
            ytdlp_status_icon: self.ytdlp_status_icon.upgrade()?,
            ytdlp_version_label: self.ytdlp_version_label.upgrade()?,
            ffmpeg_row: self.ffmpeg_row.upgrade()?,
            ffmpeg_status_icon: self.ffmpeg_status_icon.upgrade()?,
            ffmpeg_version_label: self.ffmpeg_version_label.upgrade()?,
            deno_row: self.deno_row.upgrade()?,
            deno_status_icon: self.deno_status_icon.upgrade()?,
            deno_version_label: self.deno_version_label.upgrade()?,
        })
    }
}

/// Present the Preferences dialog over `window`, optionally focusing `"general"` or `"tools"`.
pub fn present_preferences_dialog(
    window: &adw::ApplicationWindow,
    store: Rc<DownloaderStore>,
    initial_page: Option<&str>,
) {
    let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/preferences_dialog.ui"));
    let browse_folder_btn: Button = builder
        .object("pref_browse_folder_btn")
        .expect("preferences_dialog.ui missing `pref_browse_folder_btn`");
    let refresh_tools_btn: Button = builder
        .object("pref_refresh_tools_btn")
        .expect("preferences_dialog.ui missing `pref_refresh_tools_btn`");

    refresh_tools_btn.update_property(&[accessible::Property::Label("Re-check installed tools")]);

    let widgets = PrefWidgets {
        dialog: builder
            .object("preferences_dialog")
            .expect("preferences_dialog.ui missing `preferences_dialog`"),
        output_dir_row: builder
            .object("pref_output_dir_row")
            .expect("preferences_dialog.ui missing `pref_output_dir_row`"),
        theme_row: builder
            .object("pref_theme_row")
            .expect("preferences_dialog.ui missing `pref_theme_row`"),
        yt_mode_row: builder
            .object("pref_yt_mode_row")
            .expect("preferences_dialog.ui missing `pref_yt_mode_row`"),
        yt_resolution_row: builder
            .object("pref_yt_resolution_row")
            .expect("preferences_dialog.ui missing `pref_yt_resolution_row`"),
        firefox_cookies_row: builder
            .object("pref_firefox_cookies_row")
            .expect("preferences_dialog.ui missing `pref_firefox_cookies_row`"),
        auto_detect_row: builder
            .object("pref_auto_detect_row")
            .expect("preferences_dialog.ui missing `pref_auto_detect_row`"),
        max_concurrent_row: builder
            .object("pref_max_concurrent_row")
            .expect("preferences_dialog.ui missing `pref_max_concurrent_row`"),
        allow_system_bins_row: builder
            .object("pref_allow_system_bins_row")
            .expect("preferences_dialog.ui missing `pref_allow_system_bins_row`"),
        tools_summary_row: builder
            .object("pref_tools_summary_row")
            .expect("preferences_dialog.ui missing `pref_tools_summary_row`"),
        health_label: builder
            .object("pref_health_label")
            .expect("preferences_dialog.ui missing `pref_health_label`"),
        update_ytdlp_btn: builder
            .object("pref_update_ytdlp_btn")
            .expect("preferences_dialog.ui missing `pref_update_ytdlp_btn`"),
        update_spinner: builder
            .object("pref_update_spinner")
            .expect("preferences_dialog.ui missing `pref_update_spinner`"),
        auto_check_updates_row: builder
            .object("pref_auto_check_updates_row")
            .expect("preferences_dialog.ui missing `pref_auto_check_updates_row`"),
        ytdlp_row: builder
            .object("pref_ytdlp_row")
            .expect("preferences_dialog.ui missing `pref_ytdlp_row`"),
        ytdlp_status_icon: builder
            .object("pref_ytdlp_status_icon")
            .expect("preferences_dialog.ui missing `pref_ytdlp_status_icon`"),
        ytdlp_version_label: builder
            .object("pref_ytdlp_version_label")
            .expect("preferences_dialog.ui missing `pref_ytdlp_version_label`"),
        ffmpeg_row: builder
            .object("pref_ffmpeg_row")
            .expect("preferences_dialog.ui missing `pref_ffmpeg_row`"),
        ffmpeg_status_icon: builder
            .object("pref_ffmpeg_status_icon")
            .expect("preferences_dialog.ui missing `pref_ffmpeg_status_icon`"),
        ffmpeg_version_label: builder
            .object("pref_ffmpeg_version_label")
            .expect("preferences_dialog.ui missing `pref_ffmpeg_version_label`"),
        deno_row: builder
            .object("pref_deno_row")
            .expect("preferences_dialog.ui missing `pref_deno_row`"),
        deno_status_icon: builder
            .object("pref_deno_status_icon")
            .expect("preferences_dialog.ui missing `pref_deno_status_icon`"),
        deno_version_label: builder
            .object("pref_deno_version_label")
            .expect("preferences_dialog.ui missing `pref_deno_version_label`"),
    };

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
        widgets.theme_row.connect_selected_notify(move |row| {
            if !syncing.get() {
                store.set_theme(theme_from_index(row.selected()));
            }
        });
    }

    // Default YouTube format.
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        widgets.yt_mode_row.connect_selected_notify(move |row| {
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
        widgets
            .yt_resolution_row
            .connect_selected_notify(move |row| {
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
        widgets
            .firefox_cookies_row
            .connect_active_notify(move |row| {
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
        widgets.auto_detect_row.connect_active_notify(move |row| {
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
        widgets.max_concurrent_row.connect_value_notify(move |row| {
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
        widgets.update_ytdlp_btn.connect_clicked(move |_| {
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
        widgets
            .auto_check_updates_row
            .connect_active_notify(move |row| {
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
        widgets
            .allow_system_bins_row
            .connect_active_notify(move |row| {
                if !syncing.get() {
                    let mut settings = store.snapshot().settings;
                    settings.allow_system_binaries = row.is_active();
                    store.update_settings(settings);
                }
            });
    }

    // Sync dialog contents weakly so closed dialogs are dropped cleanly.
    {
        let weak = widgets.downgrade();
        let syncing = Rc::clone(&syncing);

        store.subscribe_while(move |model| {
            let Some(live) = weak.upgrade() else {
                return false;
            };
            syncing.set(true);
            sync_preferences_dialog(model, &live);
            syncing.set(false);
            true
        });
    }

    if let Some(page_name) = initial_page {
        widgets.dialog.set_visible_page_name(page_name);
    }

    widgets.dialog.present(Some(window));
}

fn sync_preferences_dialog(model: &UiModel, w: &PrefWidgets) {
    if adw::StyleManager::default().is_dark() {
        w.dialog.remove_css_class("theme-light");
        w.dialog.add_css_class("theme-dark");
    } else {
        w.dialog.remove_css_class("theme-dark");
        w.dialog.add_css_class("theme-light");
    }

    w.output_dir_row.set_subtitle(&model.settings.output_dir);

    let theme_idx = theme_to_index(model.settings.theme);
    if w.theme_row.selected() != theme_idx {
        w.theme_row.set_selected(theme_idx);
    }

    let mode_idx = youtube_mode_to_index(model.settings.default_youtube_mode);
    if w.yt_mode_row.selected() != mode_idx {
        w.yt_mode_row.set_selected(mode_idx);
    }

    let res_idx = resolution_to_index(model.settings.default_youtube_resolution);
    if w.yt_resolution_row.selected() != res_idx {
        w.yt_resolution_row.set_selected(res_idx);
    }

    if w.firefox_cookies_row.is_active() != model.settings.default_use_firefox_cookies {
        w.firefox_cookies_row
            .set_active(model.settings.default_use_firefox_cookies);
    }

    if w.auto_detect_row.is_active() != model.settings.auto_detect_url_target {
        w.auto_detect_row
            .set_active(model.settings.auto_detect_url_target);
    }

    let desired_concurrent = f64::from(model.settings.max_concurrent_downloads);
    if (w.max_concurrent_row.value() - desired_concurrent).abs() > f64::EPSILON {
        w.max_concurrent_row.set_value(desired_concurrent);
    }

    if w.allow_system_bins_row.is_active() != model.settings.allow_system_binaries {
        w.allow_system_bins_row
            .set_active(model.settings.allow_system_binaries);
    }

    // Tools page: quiet summary + sidecar rows.
    let status = &model.sidecar_status;
    let (health_text, health_class) = format_sidecar_health_text(status.health);
    w.health_label.set_label(health_text);
    apply_status_text_class(&w.health_label, health_class);
    w.tools_summary_row.set_subtitle(&status.summary_message);

    let is_updating = status.health == SidecarHealth::Updating;
    w.update_spinner.set_visible(is_updating);
    w.update_spinner.set_spinning(is_updating);
    w.update_ytdlp_btn
        .set_sensitive(!is_updating && !model.has_active_download());
    w.update_ytdlp_btn.set_label(if is_updating {
        "Updating…"
    } else {
        "Check for yt-dlp Updates"
    });

    if w.auto_check_updates_row.is_active() != model.settings.auto_check_yt_dlp_updates {
        w.auto_check_updates_row
            .set_active(model.settings.auto_check_yt_dlp_updates);
    }

    sync_tool_row(
        &status.yt_dlp,
        &w.ytdlp_row,
        &w.ytdlp_status_icon,
        &w.ytdlp_version_label,
    );
    sync_tool_row(
        &status.ffmpeg,
        &w.ffmpeg_row,
        &w.ffmpeg_status_icon,
        &w.ffmpeg_version_label,
    );
    sync_tool_row(
        &status.deno,
        &w.deno_row,
        &w.deno_status_icon,
        &w.deno_version_label,
    );
}

fn sync_tool_row(
    info: &ToolVersionInfo,
    row: &adw::ActionRow,
    status_icon: &Image,
    version_label: &Label,
) {
    row.set_subtitle(&format_tool_path(info));

    status_icon.remove_css_class("tool-status-ok");
    status_icon.remove_css_class("tool-status-missing");
    if info.available {
        status_icon.set_icon_name(Some("object-select-symbolic"));
        status_icon.add_css_class("tool-status-ok");
    } else {
        status_icon.set_icon_name(Some("dialog-warning-symbolic"));
        status_icon.add_css_class("tool-status-missing");
    }

    let (text_class, version_text) = format_tool_version_text(info);
    version_label.set_label(&version_text);
    apply_status_text_class(version_label, text_class);
}

fn apply_status_text_class(label: &Label, active_class: &str) {
    for class_name in [
        "row-status-active",
        "row-status-done",
        "row-status-warning",
        "row-status-error",
        "row-status-muted",
    ] {
        label.remove_css_class(class_name);
    }
    label.add_css_class(active_class);
}
