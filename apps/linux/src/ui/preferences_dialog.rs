//! Native pure-GTK4 Preferences window (`General` + `Tools` pages) loaded from Blueprint template
//! `preferences_dialog.blp`, adapting chrome to the active Desktop Environment (CSD headerbar
//! on GNOME; native SSD OS titlebar + top tab strip on KDE Plasma, XFCE, Cinnamon, and Tiling WMs).

use std::cell::Cell;
use std::rc::Rc;

use downloader_core::{AppSettings, SidecarHealth, ToolVersionInfo, CURRENT_APP_VERSION};
use gtk::prelude::*;
use gtk::{
    accessible, gdk, glib, AccessibleAnnouncementPriority, ApplicationWindow, Builder, Button,
    DropDown, EventControllerKey, HeaderBar, Image, Label, ListBox, ListBoxRow, SpinButton,
    Spinner, Stack, Switch, ToggleButton, Window,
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
use crate::ui::prefs_row::PrefsRow;
use crate::ui::{attach_header_bar, required, switch_css_class};

/// The controls a store update writes to.
struct PrefWidgets {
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
    yt_dlp: ToolRow,
    ffmpeg: ToolRow,
    deno: ToolRow,
}

/// Present the Preferences window over `window`, on the General tab unless `start_on_tools`.
pub fn present_preferences_dialog(
    window: &ApplicationWindow,
    store: Rc<DownloaderStore>,
    appearance: &Rc<AppearanceMonitor>,
    start_on_tools: bool,
) {
    PrefsRow::ensure_type();
    let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/preferences_dialog.ui"));
    let dialog: Window = required(&builder, "preferences_dialog");
    let prefs_root_box: gtk::Box = required(&builder, "prefs_root_box");
    let prefs_header_bar: HeaderBar = required(&builder, "prefs_header_bar");
    let prefs_stack: Stack = required(&builder, "prefs_stack");
    let pref_tab_general: ToggleButton = required(&builder, "pref_tab_general");
    let pref_tab_tools: ToggleButton = required(&builder, "pref_tab_tools");
    let browse_folder_btn: Button = required(&builder, "pref_browse_folder_btn");
    let refresh_tools_btn: Button = required(&builder, "pref_refresh_tools_btn");

    refresh_tools_btn.update_property(&[accessible::Property::Label("Re-check installed tools")]);

    let tools_list: ListBox = required(&builder, "pref_tools_list");
    let widgets = PrefWidgets {
        error_notice: required(&builder, "pref_error_notice"),
        error_label: required(&builder, "pref_error_label"),
        output_dir_subtitle: required(&builder, "pref_output_dir_subtitle"),
        theme_row: required(&builder, "pref_theme_row"),
        yt_mode_row: required(&builder, "pref_yt_mode_row"),
        yt_resolution_row: required(&builder, "pref_yt_resolution_row"),
        firefox_cookies_row: required(&builder, "pref_firefox_cookies_row"),
        auto_detect_row: required(&builder, "pref_auto_detect_row"),
        max_concurrent_row: required(&builder, "pref_max_concurrent_row"),
        allow_system_bins_row: required(&builder, "pref_allow_system_bins_row"),
        tools_summary_subtitle: required(&builder, "pref_tools_summary_subtitle"),
        health_label: required(&builder, "pref_health_label"),
        update_ytdlp_btn: required(&builder, "pref_update_ytdlp_btn"),
        update_spinner: required(&builder, "pref_update_spinner"),
        auto_check_updates_row: required(&builder, "pref_auto_check_updates_row"),
        app_version_label: required(&builder, "pref_app_version_label"),
        app_update_status: required(&builder, "pref_app_update_status"),
        check_app_update_btn: required(&builder, "pref_check_app_update_btn"),
        auto_check_app_updates_row: required(&builder, "pref_auto_check_app_updates_row"),
        yt_dlp: ToolRow::append_to(&tools_list, "yt-dlp"),
        ffmpeg: ToolRow::append_to(&tools_list, "FFmpeg / FFprobe"),
        deno: ToolRow::append_to(&tools_list, "Deno (YouTube EJS)"),
    };

    dialog.set_transient_for(Some(window));

    attach_header_bar(
        &dialog,
        &prefs_root_box,
        &prefs_header_bar,
        appearance.desktop_env(),
    );

    {
        let dialog_weak = dialog.downgrade();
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
        dialog.add_controller(key_ctrl);
    }

    // Keep DE/Light/Dark/High-Contrast/Reduced-Motion CSS classes synced live while open.
    {
        let dialog_weak = dialog.downgrade();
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
        // The button belongs to the dialog, so a strong reference would keep a closed dialog alive.
        let dialog_weak = dialog.downgrade();
        let store = Rc::clone(&store);
        browse_folder_btn.connect_clicked(move |_| {
            let Some(dialog) = dialog_weak.upgrade() else {
                return;
            };
            let current = store.snapshot().settings.output_dir;
            let store = Rc::clone(&store);
            pick_output_folder(&dialog, &current, move |path| {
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

    let edit: Rc<EditSettings> = {
        let store = Rc::clone(&store);
        let syncing = Rc::clone(&syncing);
        Rc::new(move |change| {
            if !syncing.get() {
                let mut settings = store.snapshot().settings;
                change(&mut settings);
                store.update_settings(settings);
            }
        })
    };
    {
        let edit = Rc::clone(&edit);
        widgets.yt_mode_row.connect_selected_notify(move |row| {
            edit(&|s| s.default_youtube_mode = youtube_mode_from_index(row.selected()));
        });
    }
    {
        let edit = Rc::clone(&edit);
        widgets
            .yt_resolution_row
            .connect_selected_notify(move |row| {
                edit(&|s| s.default_youtube_resolution = resolution_from_index(row.selected()));
            });
    }
    {
        let edit = Rc::clone(&edit);
        widgets
            .max_concurrent_row
            .connect_value_changed(move |row| {
                edit(&|s| s.max_concurrent_downloads = row.value().round().clamp(1.0, 3.0) as u8);
            });
    }
    bind_switch(&widgets.firefox_cookies_row, &edit, |s, on| {
        s.default_use_firefox_cookies = on;
    });
    bind_switch(&widgets.auto_detect_row, &edit, |s, on| {
        s.auto_detect_url_target = on;
    });
    bind_switch(&widgets.allow_system_bins_row, &edit, |s, on| {
        s.allow_system_binaries = on;
    });
    bind_switch(&widgets.auto_check_updates_row, &edit, |s, on| {
        s.auto_check_yt_dlp_updates = on;
    });
    bind_switch(&widgets.auto_check_app_updates_row, &edit, |s, on| {
        s.auto_check_app_updates = on;
    });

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
    {
        let store = Rc::clone(&store);
        widgets.check_app_update_btn.connect_clicked(move |_| {
            store.check_for_app_update();
        });
    }

    // An error from before this window opened is not about anything done here.
    store.clear_settings_error();

    {
        let dialog = dialog.downgrade();
        store.subscribe_while(move |model| {
            if dialog.upgrade().is_none() {
                return false;
            }
            syncing.set(true);
            sync_preferences_dialog(model, &widgets);
            syncing.set(false);
            true
        });
    }

    for (tab, page) in [(&pref_tab_general, "general"), (&pref_tab_tools, "tools")] {
        let stack = prefs_stack.clone();
        tab.connect_toggled(move |tab| {
            if tab.is_active() {
                stack.set_visible_child_name(page);
            }
        });
    }

    if start_on_tools {
        pref_tab_tools.set_active(true);
    }

    dialog.present();
    // Clear initial auto-focus so the first tab does not show a stale keyboard focus ring on open.
    GtkWindowExt::set_focus(&dialog, gtk::Widget::NONE);
}

/// Saves the settings after applying the given change, unless a store update moved the control.
type EditSettings = dyn Fn(&dyn Fn(&mut AppSettings));

fn bind_switch(switch: &Switch, edit: &Rc<EditSettings>, set: fn(&mut AppSettings, bool)) {
    let edit = Rc::clone(edit);
    switch.connect_active_notify(move |switch| edit(&|s| set(s, switch.is_active())));
}

fn sync_preferences_dialog(model: &UiModel, w: &PrefWidgets) {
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
    let downloading = model.has_active_download();
    w.update_ytdlp_btn
        .set_sensitive(!is_updating && !downloading);
    w.update_ytdlp_btn
        .set_tooltip_text(downloading.then_some("Not available while a download is running"));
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

    w.yt_dlp.sync(&status.yt_dlp);
    w.ffmpeg.sync(&status.ffmpeg);
    w.deno.sync(&status.deno);
}

/// One managed binary on the Tools page (`tool_row.blp`).
struct ToolRow {
    path_label: Label,
    status_icon: Image,
    version_label: Label,
}

impl ToolRow {
    fn append_to(list: &ListBox, name: &str) -> Self {
        let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/tool_row.ui"));
        required::<Label>(&builder, "tool_name_label").set_label(name);
        list.append(&required::<ListBoxRow>(&builder, "tool_row"));
        Self {
            path_label: required(&builder, "tool_path_label"),
            status_icon: required(&builder, "tool_status_icon"),
            version_label: required(&builder, "tool_version_label"),
        }
    }

    fn sync(&self, info: &ToolVersionInfo) {
        let path = format_tool_path(info);
        self.path_label.set_label(&path);
        self.path_label.set_tooltip_text(Some(&path));

        let (icon_name, icon_class) = if info.available {
            ("object-select-symbolic", "tool-status-ok")
        } else {
            ("dialog-warning-symbolic", "tool-status-missing")
        };
        self.status_icon.set_icon_name(Some(icon_name));
        switch_css_class(
            &self.status_icon,
            &["tool-status-ok", "tool-status-missing"],
            icon_class,
        );

        let (text_class, version_text) = format_tool_version_text(info);
        self.version_label.set_label(&version_text);
        apply_status_text_class(&self.version_label, text_class);
    }
}

fn apply_status_text_class(label: &Label, active_class: &str) {
    switch_css_class(
        label,
        &[
            "row-status-active",
            "row-status-done",
            "row-status-warning",
            "row-status-error",
            "row-status-muted",
        ],
        active_class,
    );
}
