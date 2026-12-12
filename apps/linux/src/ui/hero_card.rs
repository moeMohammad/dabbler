//! Hero download card controller: YouTube/Instagram switcher, URL entry + Paste + Enter-to-submit,
//! YouTube format/resolution selectors, primary Firefox cookies toggle, Save Folder strip,
//! dynamic CTA button, and inline form validation error.

use std::cell::Cell;
use std::rc::Rc;

use downloader_core::{DownloadTarget, YouTubeMode};
use gtk::prelude::*;
use gtk::{
    gdk, gio, Builder, Button, CheckButton, DropDown, Entry, EntryIconPosition,
    EventControllerFocus, Label, ToggleButton,
};

use crate::platform::file_dialogs::pick_output_folder;
use crate::state::model::{resolution_from_index, resolution_to_index, UiModel};
use crate::state::store::DownloaderStore;

pub struct HeroCardController {
    window: adw::ApplicationWindow,
    store: Rc<DownloaderStore>,
    url_entry: Entry,
}

impl HeroCardController {
    pub fn new(
        builder: &Builder,
        window: &adw::ApplicationWindow,
        store: Rc<DownloaderStore>,
    ) -> Rc<Self> {
        let tab_youtube: ToggleButton = builder
            .object("tab_youtube")
            .expect("window.ui missing `tab_youtube`");
        let tab_instagram: ToggleButton = builder
            .object("tab_instagram")
            .expect("window.ui missing `tab_instagram`");
        let url_label: Label = builder
            .object("url_label")
            .expect("window.ui missing `url_label`");
        let url_entry: Entry = builder
            .object("url_entry")
            .expect("window.ui missing `url_entry`");
        let paste_button: Button = builder
            .object("paste_button")
            .expect("window.ui missing `paste_button`");
        let youtube_format_box: gtk::Box = builder
            .object("youtube_format_box")
            .expect("window.ui missing `youtube_format_box`");
        let youtube_resolution_box: gtk::Box = builder
            .object("youtube_resolution_box")
            .expect("window.ui missing `youtube_resolution_box`");
        let mode_video_btn: ToggleButton = builder
            .object("mode_video_btn")
            .expect("window.ui missing `mode_video_btn`");
        let mode_audio_btn: ToggleButton = builder
            .object("mode_audio_btn")
            .expect("window.ui missing `mode_audio_btn`");
        let resolution_dropdown: DropDown = builder
            .object("resolution_dropdown")
            .expect("window.ui missing `resolution_dropdown`");
        let firefox_cookies_check: CheckButton = builder
            .object("firefox_cookies_check")
            .expect("window.ui missing `firefox_cookies_check`");
        let form_error_label: Label = builder
            .object("form_error_label")
            .expect("window.ui missing `form_error_label`");
        let output_dir_entry: Entry = builder
            .object("output_dir_entry")
            .expect("window.ui missing `output_dir_entry`");
        let browse_folder_btn: Button = builder
            .object("browse_folder_btn")
            .expect("window.ui missing `browse_folder_btn`");
        let download_btn: Button = builder
            .object("download_btn")
            .expect("window.ui missing `download_btn`");

        let syncing = Rc::new(Cell::new(false));

        // Source tab switcher.
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            tab_youtube.connect_toggled(move |btn| {
                if !syncing.get() && btn.is_active() {
                    store.set_target(DownloadTarget::YouTube);
                }
            });
        }
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            tab_instagram.connect_toggled(move |btn| {
                if !syncing.get() && btn.is_active() {
                    store.set_target(DownloadTarget::Instagram);
                }
            });
        }

        // URL entry: auto-detect target, clear button icon, Enter-to-submit.
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            url_entry.connect_changed(move |entry| {
                if !syncing.get() {
                    store.set_url(entry.text().to_string());
                }
            });
        }
        {
            let store = Rc::clone(&store);
            url_entry.connect_activate(move |_| {
                store.submit_download();
            });
        }
        {
            url_entry.connect_icon_release(|entry, pos| {
                if pos == EntryIconPosition::Secondary {
                    entry.set_text("");
                    entry.grab_focus();
                }
            });
        }

        // YouTube format & resolution.
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            mode_video_btn.connect_toggled(move |btn| {
                if !syncing.get() && btn.is_active() {
                    store.set_youtube_mode(YouTubeMode::Video);
                }
            });
        }
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            mode_audio_btn.connect_toggled(move |btn| {
                if !syncing.get() && btn.is_active() {
                    store.set_youtube_mode(YouTubeMode::AudioMp3);
                }
            });
        }
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            resolution_dropdown.connect_selected_notify(move |dd| {
                if !syncing.get() {
                    store.set_resolution(resolution_from_index(dd.selected()));
                }
            });
        }

        // Top-level Firefox cookies checkbox.
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            firefox_cookies_check.connect_toggled(move |cb| {
                if !syncing.get() {
                    store.set_firefox_cookies(cb.is_active());
                }
            });
        }

        // Output folder entry: track draft edits and persist on Enter or focus leave.
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            output_dir_entry.connect_changed(move |entry| {
                if !syncing.get() {
                    store.set_output_dir_draft(entry.text().to_string());
                }
            });
        }
        {
            let store = Rc::clone(&store);
            output_dir_entry.connect_activate(move |entry| {
                store.commit_output_dir(entry.text().to_string());
            });
        }
        {
            let store = Rc::clone(&store);
            let entry_ref = output_dir_entry.clone();
            let focus_ctrl = EventControllerFocus::new();
            focus_ctrl.connect_leave(move |_| {
                let text = entry_ref.text().to_string();
                let current_saved = store.snapshot().settings.output_dir;
                if text.trim() != current_saved.trim() && !text.trim().is_empty() {
                    store.commit_output_dir(text);
                }
            });
            output_dir_entry.add_controller(focus_ctrl);
        }

        // Primary Download / Add to Queue CTA button.
        {
            let store = Rc::clone(&store);
            download_btn.connect_clicked(move |_| {
                store.submit_download();
            });
        }

        let controller = Rc::new(Self {
            window: window.clone(),
            store: Rc::clone(&store),
            url_entry: url_entry.clone(),
        });

        // Paste button.
        {
            let controller = Rc::clone(&controller);
            paste_button.connect_clicked(move |_| {
                controller.paste_from_clipboard();
            });
        }

        // Browse folder button.
        {
            let controller = Rc::clone(&controller);
            browse_folder_btn.connect_clicked(move |_| {
                controller.open_folder_picker();
            });
        }

        // Sync widgets on store updates.
        {
            let syncing = Rc::clone(&syncing);
            let tab_youtube = tab_youtube.clone();
            let tab_instagram = tab_instagram.clone();
            let url_label = url_label.clone();
            let url_entry = url_entry.clone();
            let youtube_format_box = youtube_format_box.clone();
            let youtube_resolution_box = youtube_resolution_box.clone();
            let mode_video_btn = mode_video_btn.clone();
            let mode_audio_btn = mode_audio_btn.clone();
            let resolution_dropdown = resolution_dropdown.clone();
            let firefox_cookies_check = firefox_cookies_check.clone();
            let form_error_label = form_error_label.clone();
            let output_dir_entry = output_dir_entry.clone();
            let download_btn = download_btn.clone();

            store.subscribe(move |model| {
                syncing.set(true);
                sync_hero_widgets(
                    model,
                    &tab_youtube,
                    &tab_instagram,
                    &url_label,
                    &url_entry,
                    &youtube_format_box,
                    &youtube_resolution_box,
                    &mode_video_btn,
                    &mode_audio_btn,
                    &resolution_dropdown,
                    &firefox_cookies_check,
                    &form_error_label,
                    &output_dir_entry,
                    &download_btn,
                );
                syncing.set(false);
            });
        }

        controller
    }

    pub fn focus_url_entry(&self) {
        self.url_entry.grab_focus();
        self.url_entry.select_region(0, -1);
    }

    pub fn paste_from_clipboard(&self) {
        let Some(display) = gdk::Display::default() else {
            return;
        };
        let clipboard = display.clipboard();
        let store = Rc::clone(&self.store);
        let entry = self.url_entry.clone();

        clipboard.read_text_async(gio::Cancellable::NONE, move |result| {
            if let Ok(Some(text)) = result {
                let trimmed = text.trim().to_string();
                if !trimmed.is_empty() {
                    store.set_url(trimmed);
                    entry.grab_focus();
                    entry.set_position(-1);
                }
            }
        });
    }

    pub fn open_folder_picker(&self) {
        let initial = self.store.snapshot().output_dir;
        let store = Rc::clone(&self.store);
        pick_output_folder(&self.window, Some(&initial), move |path| {
            store.commit_output_dir(path.to_string_lossy().into_owned());
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_hero_widgets(
    model: &UiModel,
    tab_youtube: &ToggleButton,
    tab_instagram: &ToggleButton,
    url_label: &Label,
    url_entry: &Entry,
    youtube_format_box: &gtk::Box,
    youtube_resolution_box: &gtk::Box,
    mode_video_btn: &ToggleButton,
    mode_audio_btn: &ToggleButton,
    resolution_dropdown: &DropDown,
    firefox_cookies_check: &CheckButton,
    form_error_label: &Label,
    output_dir_entry: &Entry,
    download_btn: &Button,
) {
    let want_yt = model.target == DownloadTarget::YouTube;
    if tab_youtube.is_active() != want_yt {
        tab_youtube.set_active(want_yt);
    }
    if tab_instagram.is_active() == want_yt {
        tab_instagram.set_active(!want_yt);
    }

    url_label.set_label(model.url_heading_label());
    url_entry.set_placeholder_text(Some(model.url_placeholder()));
    if url_entry.text().as_str() != model.url_input {
        url_entry.set_text(&model.url_input);
    }
    url_entry.set_icon_from_icon_name(
        EntryIconPosition::Secondary,
        if model.url_input.is_empty() {
            None
        } else {
            Some("edit-clear-symbolic")
        },
    );

    youtube_format_box.set_visible(model.show_youtube_format());
    youtube_resolution_box.set_visible(model.show_youtube_resolution());

    let want_video = model.youtube_mode == YouTubeMode::Video;
    if mode_video_btn.is_active() != want_video {
        mode_video_btn.set_active(want_video);
    }
    if mode_audio_btn.is_active() == want_video {
        mode_audio_btn.set_active(!want_video);
    }

    let res_idx = resolution_to_index(model.resolution);
    if resolution_dropdown.selected() != res_idx {
        resolution_dropdown.set_selected(res_idx);
    }

    if firefox_cookies_check.is_active() != model.firefox_cookies {
        firefox_cookies_check.set_active(model.firefox_cookies);
    }

    if let Some(err) = model.form_error.as_deref() {
        form_error_label.set_label(err);
        form_error_label.set_visible(true);
    } else {
        form_error_label.set_visible(false);
    }

    if !output_dir_entry.has_focus() && output_dir_entry.text().as_str() != model.output_dir {
        output_dir_entry.set_text(&model.output_dir);
    }

    download_btn.set_label(model.primary_cta_label());
}
