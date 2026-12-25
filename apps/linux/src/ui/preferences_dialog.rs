//! Native pure-GTK4 Preferences window (`General` + `Tools` pages) loaded from Blueprint template
//! `preferences_dialog.blp`, adapting chrome to the active Desktop Environment (CSD headerbar
//! on GNOME; native SSD OS titlebar + top tab strip on KDE Plasma, XFCE, Cinnamon, and Tiling WMs).

use std::cell::Cell;
use std::rc::Rc;

use downloader_core::{SidecarHealth, ToolVersionInfo, CURRENT_APP_VERSION};
use gtk::prelude::*;
use gtk::{
    accessible, gdk, glib, AccessibleAnnouncementPriority, ApplicationWindow, Builder, Button,
    DropDown, EventControllerKey, HeaderBar, Image, Label, SpinButton, Spinner, Stack, Switch,
    ToggleButton, Window,
};

use crate::platform::desktop::{apply_appearance_classes, AppearanceMonitor};
use crate::platform::file_dialogs::pick_output_folder;
use crate::state::app_update::{can_check_now, update_status_line};
use crate::state::model::{
    format_sidecar_health_text, format_tool_path, format_tool_version_text, resolution_from_index,
    resolution_to_index, theme_from_index, theme_to_index, youtube_mode_from_index,
    youtube_mode_to_index, UiModel, RESOURCE_PREFIX,
};
use crate::state::store::DownloaderStore;
use crate::ui::label_drop_down;

struct PrefWidgets {
    dialog: Window,
    error_notice: gtk::Box,
    error_label: Label,
    output_dir_subtitle: Label,
    theme_row: DropDown,
    yt_mode_row: DropDown,
    yt_resolution_row: DropDown,
    firefox_cookies_row: Switch,
    auto_detect_row: Switch,
    max_concurrent_row: SpinButton,
    allow_system_bins_row: Switch,
    tools_summary_subtitle: Label,
    health_label: Label,
    update_ytdlp_btn: Button,
    update_spinner: Spinner,
    auto_check_updates_row: Switch,
    app_version_label: Label,
    app_update_status: Label,
    check_app_update_btn: Button,
    auto_check_app_updates_row: Switch,
    ytdlp_path_label: Label,
    ytdlp_status_icon: Image,
    ytdlp_version_label: Label,
    ffmpeg_path_label: Label,
    ffmpeg_status_icon: Image,
    ffmpeg_version_label: Label,
    deno_path_label: Label,
    deno_status_icon: Image,
    deno_version_label: Label,
}

struct PrefWeakWidgets {
    dialog: glib::WeakRef<Window>,
    error_notice: glib::WeakRef<gtk::Box>,
    error_label: glib::WeakRef<Label>,
    output_dir_subtitle: glib::WeakRef<Label>,
    theme_row: glib::WeakRef<DropDown>,
    yt_mode_row: glib::WeakRef<DropDown>,
    yt_resolution_row: glib::WeakRef<DropDown>,
    firefox_cookies_row: glib::WeakRef<Switch>,
    auto_detect_row: glib::WeakRef<Switch>,
    max_concurrent_row: glib::WeakRef<SpinButton>,
    allow_system_bins_row: glib::WeakRef<Switch>,
    tools_summary_subtitle: glib::WeakRef<Label>,
    health_label: glib::WeakRef<Label>,
    update_ytdlp_btn: glib::WeakRef<Button>,
    update_spinner: glib::WeakRef<Spinner>,
    auto_check_updates_row: glib::WeakRef<Switch>,
    app_version_label: glib::WeakRef<Label>,
    app_update_status: glib::WeakRef<Label>,
    check_app_update_btn: glib::WeakRef<Button>,
    auto_check_app_updates_row: glib::WeakRef<Switch>,
    ytdlp_path_label: glib::WeakRef<Label>,
    ytdlp_status_icon: glib::WeakRef<Image>,
    ytdlp_version_label: glib::WeakRef<Label>,
    ffmpeg_path_label: glib::WeakRef<Label>,
    ffmpeg_status_icon: glib::WeakRef<Image>,
    ffmpeg_version_label: glib::WeakRef<Label>,
    deno_path_label: glib::WeakRef<Label>,
    deno_status_icon: glib::WeakRef<Image>,
    deno_version_label: glib::WeakRef<Label>,
}

impl PrefWidgets {
    fn downgrade(&self) -> PrefWeakWidgets {
        PrefWeakWidgets {
            dialog: self.dialog.downgrade(),
            error_notice: self.error_notice.downgrade(),
            error_label: self.error_label.downgrade(),
            output_dir_subtitle: self.output_dir_subtitle.downgrade(),
            theme_row: self.theme_row.downgrade(),
            yt_mode_row: self.yt_mode_row.downgrade(),
            yt_resolution_row: self.yt_resolution_row.downgrade(),
            firefox_cookies_row: self.firefox_cookies_row.downgrade(),
            auto_detect_row: self.auto_detect_row.downgrade(),
            max_concurrent_row: self.max_concurrent_row.downgrade(),
            allow_system_bins_row: self.allow_system_bins_row.downgrade(),
            tools_summary_subtitle: self.tools_summary_subtitle.downgrade(),
            health_label: self.health_label.downgrade(),
            update_ytdlp_btn: self.update_ytdlp_btn.downgrade(),
            update_spinner: self.update_spinner.downgrade(),
            auto_check_updates_row: self.auto_check_updates_row.downgrade(),
            app_version_label: self.app_version_label.downgrade(),
            app_update_status: self.app_update_status.downgrade(),
            check_app_update_btn: self.check_app_update_btn.downgrade(),
            auto_check_app_updates_row: self.auto_check_app_updates_row.downgrade(),
            ytdlp_path_label: self.ytdlp_path_label.downgrade(),
            ytdlp_status_icon: self.ytdlp_status_icon.downgrade(),
            ytdlp_version_label: self.ytdlp_version_label.downgrade(),
            ffmpeg_path_label: self.ffmpeg_path_label.downgrade(),
            ffmpeg_status_icon: self.ffmpeg_status_icon.downgrade(),
            ffmpeg_version_label: self.ffmpeg_version_label.downgrade(),
            deno_path_label: self.deno_path_label.downgrade(),
            deno_status_icon: self.deno_status_icon.downgrade(),
            deno_version_label: self.deno_version_label.downgrade(),
        }
    }
}

impl PrefWeakWidgets {
    fn upgrade(&self) -> Option<PrefWidgets> {
        Some(PrefWidgets {
            dialog: self.dialog.upgrade()?,
            error_notice: self.error_notice.upgrade()?,
            error_label: self.error_label.upgrade()?,
            output_dir_subtitle: self.output_dir_subtitle.upgrade()?,
            theme_row: self.theme_row.upgrade()?,
            yt_mode_row: self.yt_mode_row.upgrade()?,
            yt_resolution_row: self.yt_resolution_row.upgrade()?,
            firefox_cookies_row: self.firefox_cookies_row.upgrade()?,
            auto_detect_row: self.auto_detect_row.upgrade()?,
            max_concurrent_row: self.max_concurrent_row.upgrade()?,
            allow_system_bins_row: self.allow_system_bins_row.upgrade()?,
            tools_summary_subtitle: self.tools_summary_subtitle.upgrade()?,
            health_label: self.health_label.upgrade()?,
            update_ytdlp_btn: self.update_ytdlp_btn.upgrade()?,
            update_spinner: self.update_spinner.upgrade()?,
            auto_check_updates_row: self.auto_check_updates_row.upgrade()?,
            app_version_label: self.app_version_label.upgrade()?,
            app_update_status: self.app_update_status.upgrade()?,
            check_app_update_btn: self.check_app_update_btn.upgrade()?,
            auto_check_app_updates_row: self.auto_check_app_updates_row.upgrade()?,
            ytdlp_path_label: self.ytdlp_path_label.upgrade()?,
            ytdlp_status_icon: self.ytdlp_status_icon.upgrade()?,
            ytdlp_version_label: self.ytdlp_version_label.upgrade()?,
            ffmpeg_path_label: self.ffmpeg_path_label.upgrade()?,
            ffmpeg_status_icon: self.ffmpeg_status_icon.upgrade()?,
            ffmpeg_version_label: self.ffmpeg_version_label.upgrade()?,
            deno_path_label: self.deno_path_label.upgrade()?,
            deno_status_icon: self.deno_status_icon.upgrade()?,
            deno_version_label: self.deno_version_label.upgrade()?,
        })
    }
}

/// Present the Preferences window over `window`, on the General tab unless `start_on_tools`.
pub fn present_preferences_dialog(
    window: &ApplicationWindow,
    store: Rc<DownloaderStore>,
    appearance: &Rc<AppearanceMonitor>,
    start_on_tools: bool,
) {
    let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/preferences_dialog.ui"));
    let prefs_root_box: gtk::Box = builder
        .object("prefs_root_box")
        .expect("preferences_dialog.ui missing `prefs_root_box`");
    let prefs_header_bar: HeaderBar = builder
        .object("prefs_header_bar")
        .expect("preferences_dialog.ui missing `prefs_header_bar`");
    let prefs_stack: Stack = builder
        .object("prefs_stack")
        .expect("preferences_dialog.ui missing `prefs_stack`");
    let pref_tab_general: ToggleButton = builder
        .object("pref_tab_general")
        .expect("preferences_dialog.ui missing `pref_tab_general`");
    let pref_tab_tools: ToggleButton = builder
        .object("pref_tab_tools")
        .expect("preferences_dialog.ui missing `pref_tab_tools`");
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
        error_notice: builder
            .object("pref_error_notice")
            .expect("preferences_dialog.ui missing `pref_error_notice`"),
        error_label: builder
            .object("pref_error_label")
            .expect("preferences_dialog.ui missing `pref_error_label`"),
        output_dir_subtitle: builder
            .object("pref_output_dir_subtitle")
            .expect("preferences_dialog.ui missing `pref_output_dir_subtitle`"),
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
        tools_summary_subtitle: builder
            .object("pref_tools_summary_subtitle")
            .expect("preferences_dialog.ui missing `pref_tools_summary_subtitle`"),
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
        app_version_label: builder
            .object("pref_app_version_label")
            .expect("preferences_dialog.ui missing `pref_app_version_label`"),
        app_update_status: builder
            .object("pref_app_update_status")
            .expect("preferences_dialog.ui missing `pref_app_update_status`"),
        check_app_update_btn: builder
            .object("pref_check_app_update_btn")
            .expect("preferences_dialog.ui missing `pref_check_app_update_btn`"),
        auto_check_app_updates_row: builder
            .object("pref_auto_check_app_updates_row")
            .expect("preferences_dialog.ui missing `pref_auto_check_app_updates_row`"),
        ytdlp_path_label: builder
            .object("pref_ytdlp_path_label")
            .expect("preferences_dialog.ui missing `pref_ytdlp_path_label`"),
        ytdlp_status_icon: builder
            .object("pref_ytdlp_status_icon")
            .expect("preferences_dialog.ui missing `pref_ytdlp_status_icon`"),
        ytdlp_version_label: builder
            .object("pref_ytdlp_version_label")
            .expect("preferences_dialog.ui missing `pref_ytdlp_version_label`"),
        ffmpeg_path_label: builder
            .object("pref_ffmpeg_path_label")
            .expect("preferences_dialog.ui missing `pref_ffmpeg_path_label`"),
        ffmpeg_status_icon: builder
            .object("pref_ffmpeg_status_icon")
            .expect("preferences_dialog.ui missing `pref_ffmpeg_status_icon`"),
        ffmpeg_version_label: builder
            .object("pref_ffmpeg_version_label")
            .expect("preferences_dialog.ui missing `pref_ffmpeg_version_label`"),
        deno_path_label: builder
            .object("pref_deno_path_label")
            .expect("preferences_dialog.ui missing `pref_deno_path_label`"),
        deno_status_icon: builder
            .object("pref_deno_status_icon")
            .expect("preferences_dialog.ui missing `pref_deno_status_icon`"),
        deno_version_label: builder
            .object("pref_deno_version_label")
            .expect("preferences_dialog.ui missing `pref_deno_version_label`"),
    };

    label_drop_down(&builder, &widgets.theme_row, "pref_theme_title");
    label_drop_down(&builder, &widgets.yt_mode_row, "pref_yt_mode_title");
    label_drop_down(
        &builder,
        &widgets.yt_resolution_row,
        "pref_yt_resolution_title",
    );

    widgets.dialog.set_transient_for(Some(window));

    // Adapt window chrome to the active Desktop Environment:
    // GNOME uses CSD headerbar; KDE Plasma / XFCE / Cinnamon / Tiling use native SSD titlebar
    // with the stack switcher bar cleanly integrated at the top of the window.
    if appearance.desktop_env().use_csd() {
        prefs_root_box.remove(&prefs_header_bar);
        prefs_header_bar.set_show_title_buttons(true);
        prefs_header_bar.remove_css_class("ssd-toolbar");
        widgets.dialog.set_titlebar(Some(&prefs_header_bar));
    } else {
        prefs_header_bar.set_show_title_buttons(false);
        prefs_header_bar.add_css_class("ssd-toolbar");
    }

    {
        let dialog_weak = widgets.dialog.downgrade();
        let key_ctrl = EventControllerKey::new();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                if let Some(dlg) = dialog_weak.upgrade() {
                    dlg.close();
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
        widgets.dialog.add_controller(key_ctrl);
    }

    // Keep DE/Light/Dark/High-Contrast/Reduced-Motion CSS classes synced live while open.
    {
        let dialog_weak = widgets.dialog.downgrade();
        let stack_weak = prefs_stack.downgrade();
        appearance.subscribe_while(move |state| {
            let Some(dlg) = dialog_weak.upgrade() else {
                return false;
            };
            apply_appearance_classes(&dlg, state);
            if let Some(stack) = stack_weak.upgrade() {
                stack.set_transition_duration(if state.reduced_motion { 0 } else { 150 });
            }
            true
        });
    }

    let syncing = Rc::new(Cell::new(false));

    {
        let dialog_ref = widgets.dialog.clone();
        let store = Rc::clone(&store);
        browse_folder_btn.connect_clicked(move |_| {
            let current = store.snapshot().settings.output_dir;
            let store = Rc::clone(&store);
            pick_output_folder(&dialog_ref, &current, move |path| {
                store.commit_output_dir(path.to_string_lossy().into_owned());
            });
        });
    }

    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        widgets.theme_row.connect_selected_notify(move |dropdown| {
            if !syncing.get() {
                store.set_theme(theme_from_index(dropdown.selected()));
            }
        });
    }

    // Default YouTube format.
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        widgets
            .yt_mode_row
            .connect_selected_notify(move |dropdown| {
                if !syncing.get() {
                    let mut settings = store.snapshot().settings;
                    settings.default_youtube_mode = youtube_mode_from_index(dropdown.selected());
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
            .connect_selected_notify(move |dropdown| {
                if !syncing.get() {
                    let mut settings = store.snapshot().settings;
                    settings.default_youtube_resolution =
                        resolution_from_index(dropdown.selected());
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
            .connect_active_notify(move |sw| {
                if !syncing.get() {
                    let mut settings = store.snapshot().settings;
                    settings.default_use_firefox_cookies = sw.is_active();
                    store.update_settings(settings);
                }
            });
    }

    // Auto-switch tab on pasted URL.
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        widgets.auto_detect_row.connect_active_notify(move |sw| {
            if !syncing.get() {
                let mut settings = store.snapshot().settings;
                settings.auto_detect_url_target = sw.is_active();
                store.update_settings(settings);
            }
        });
    }

    // Max concurrent downloads (1..=3).
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        widgets.max_concurrent_row.connect_value_changed(move |sb| {
            if !syncing.get() {
                let mut settings = store.snapshot().settings;
                settings.max_concurrent_downloads = sb.value().round().clamp(1.0, 3.0) as u8;
                store.update_settings(settings);
            }
        });
    }

    {
        let store = Rc::clone(&store);
        widgets.update_ytdlp_btn.connect_clicked(move |_| {
            store.trigger_yt_dlp_update();
        });
    }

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
            .connect_active_notify(move |sw| {
                if !syncing.get() {
                    let mut settings = store.snapshot().settings;
                    settings.auto_check_yt_dlp_updates = sw.is_active();
                    store.update_settings(settings);
                }
            });
    }

    // Dabbler self-update: manual check + auto-check switch (docs/specs/APP_UPDATES.md).
    {
        let store = Rc::clone(&store);
        widgets.check_app_update_btn.connect_clicked(move |_| {
            store.check_for_app_update();
        });
    }
    {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        widgets
            .auto_check_app_updates_row
            .connect_active_notify(move |sw| {
                if !syncing.get() {
                    let mut settings = store.snapshot().settings;
                    settings.auto_check_app_updates = sw.is_active();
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
            .connect_active_notify(move |sw| {
                if !syncing.get() {
                    let mut settings = store.snapshot().settings;
                    settings.allow_system_binaries = sw.is_active();
                    store.update_settings(settings);
                }
            });
    }

    // An error from before this window opened is not about anything done here.
    store.clear_settings_error();

    // Sync dialog contents weakly so closed windows are dropped cleanly.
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

    {
        let stack = prefs_stack.clone();
        pref_tab_general.connect_toggled(move |btn| {
            if btn.is_active() {
                stack.set_visible_child_name("general");
            }
        });
    }
    {
        let stack = prefs_stack.clone();
        pref_tab_tools.connect_toggled(move |btn| {
            if btn.is_active() {
                stack.set_visible_child_name("tools");
            }
        });
    }

    if start_on_tools {
        pref_tab_tools.set_active(true);
    }

    widgets.dialog.present();
    // Clear initial auto-focus so the first tab does not show a stale keyboard focus ring on open.
    GtkWindowExt::set_focus(&widgets.dialog, gtk::Widget::NONE);
}

fn sync_preferences_dialog(model: &UiModel, w: &PrefWidgets) {
    let _ = &w.dialog;
    let error = model.settings_error.as_deref().unwrap_or_default();
    w.error_notice.set_visible(!error.is_empty());
    if w.error_label.label() != error {
        w.error_label.set_label(error);
        if !error.is_empty() {
            w.error_label
                .announce(error, AccessibleAnnouncementPriority::High);
        }
    }

    w.output_dir_subtitle.set_label(&model.settings.output_dir);
    w.output_dir_subtitle
        .set_tooltip_text(Some(&model.settings.output_dir));

    w.theme_row
        .set_selected(theme_to_index(model.settings.theme));
    w.yt_mode_row
        .set_selected(youtube_mode_to_index(model.settings.default_youtube_mode));
    w.yt_resolution_row.set_selected(resolution_to_index(
        model.settings.default_youtube_resolution,
    ));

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
    w.tools_summary_subtitle.set_label(&status.summary_message);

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

    w.app_version_label
        .set_label(&format!("Dabbler {}", CURRENT_APP_VERSION));
    let update_status = update_status_line(&model.app_update);
    w.app_update_status.set_visible(!update_status.is_empty());
    w.app_update_status.set_label(&update_status);
    w.check_app_update_btn
        .set_sensitive(can_check_now(&model.app_update));
    if w.auto_check_app_updates_row.is_active() != model.settings.auto_check_app_updates {
        w.auto_check_app_updates_row
            .set_active(model.settings.auto_check_app_updates);
    }

    if w.auto_check_updates_row.is_active() != model.settings.auto_check_yt_dlp_updates {
        w.auto_check_updates_row
            .set_active(model.settings.auto_check_yt_dlp_updates);
    }

    sync_tool_row(
        &status.yt_dlp,
        &w.ytdlp_path_label,
        &w.ytdlp_status_icon,
        &w.ytdlp_version_label,
    );
    sync_tool_row(
        &status.ffmpeg,
        &w.ffmpeg_path_label,
        &w.ffmpeg_status_icon,
        &w.ffmpeg_version_label,
    );
    sync_tool_row(
        &status.deno,
        &w.deno_path_label,
        &w.deno_status_icon,
        &w.deno_version_label,
    );
}

fn sync_tool_row(
    info: &ToolVersionInfo,
    path_label: &Label,
    status_icon: &Image,
    version_label: &Label,
) {
    let path = format_tool_path(info);
    path_label.set_label(&path);
    path_label.set_tooltip_text(Some(&path));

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
