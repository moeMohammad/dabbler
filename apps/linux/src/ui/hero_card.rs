//! Capture area controller: minimal segmented source switcher (`YouTube | Instagram`), calm `44px`
//! URL input with borderless inline Clear/Paste & Enter-to-submit, inline segmented Format &
//! Resolution controls (`Gtk.Revealer`), native `Firefox cookies` checkbox, flat inline validation
//! notice, quiet folder path + `Change…`, and a single matte Primary CTA.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use downloader_core::{DownloadTarget, VideoResolution, YouTubeMode};
use gtk::prelude::*;
use gtk::{
    accessible, gdk, gio, AccessibleAnnouncementPriority, Builder, Button, CheckButton, Entry,
    EventControllerFocus, Label, Revealer, Settings, ToggleButton,
};

use crate::platform::file_dialogs::pick_output_folder;
use crate::state::store::DownloaderStore;

pub struct HeroCardController {
    window: gtk::ApplicationWindow,
    store: Rc<DownloaderStore>,
    url_entry: Entry,
}

impl HeroCardController {
    pub fn new(
        builder: &Builder,
        window: &gtk::ApplicationWindow,
        store: Rc<DownloaderStore>,
    ) -> Rc<Self> {
        let tab_youtube: ToggleButton = builder
            .object("tab_youtube")
            .expect("window.ui missing `tab_youtube`");
        let tab_instagram: ToggleButton = builder
            .object("tab_instagram")
            .expect("window.ui missing `tab_instagram`");
        let url_entry: Entry = builder
            .object("url_entry")
            .expect("window.ui missing `url_entry`");
        let clear_url_btn: Button = builder
            .object("clear_url_btn")
            .expect("window.ui missing `clear_url_btn`");
        let paste_button: Button = builder
            .object("paste_button")
            .expect("window.ui missing `paste_button`");
        let youtube_options_row: gtk::Box = builder
            .object("youtube_options_row")
            .expect("window.ui missing `youtube_options_row`");
        let resolution_revealer: Revealer = builder
            .object("resolution_revealer")
            .expect("window.ui missing `resolution_revealer`");
        let mode_video_btn: ToggleButton = builder
            .object("mode_video_btn")
            .expect("window.ui missing `mode_video_btn`");
        let mode_audio_btn: ToggleButton = builder
            .object("mode_audio_btn")
            .expect("window.ui missing `mode_audio_btn`");
        let res_1080_btn: ToggleButton = builder
            .object("res_1080_btn")
            .expect("window.ui missing `res_1080_btn`");
        let res_720_btn: ToggleButton = builder
            .object("res_720_btn")
            .expect("window.ui missing `res_720_btn`");
        let res_480_btn: ToggleButton = builder
            .object("res_480_btn")
            .expect("window.ui missing `res_480_btn`");
        let firefox_cookies_check: CheckButton = builder
            .object("firefox_cookies_check")
            .expect("window.ui missing `firefox_cookies_check`");
        let form_error_revealer: Revealer = builder
            .object("form_error_revealer")
            .expect("window.ui missing `form_error_revealer`");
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

        // Accessible labels for controls without visible text headings.
        clear_url_btn.update_property(&[accessible::Property::Label("Clear URL")]);
        paste_button.update_property(&[accessible::Property::Label("Paste link from clipboard")]);
        output_dir_entry.update_property(&[accessible::Property::Label("Output folder")]);

        let syncing = Rc::new(Cell::new(false));
        let last_announced_error: RefCell<Option<String>> = RefCell::new(None);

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

        // URL entry: auto-detect target, clear button, Enter-to-submit.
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
            let entry = url_entry.clone();
            clear_url_btn.connect_clicked(move |_| {
                entry.set_text("");
                entry.grab_focus();
            });
        }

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
            res_1080_btn.connect_toggled(move |btn| {
                if !syncing.get() && btn.is_active() {
                    store.set_resolution(VideoResolution::P1080);
                }
            });
        }
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            res_720_btn.connect_toggled(move |btn| {
                if !syncing.get() && btn.is_active() {
                    store.set_resolution(VideoResolution::P720);
                }
            });
        }
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            res_480_btn.connect_toggled(move |btn| {
                if !syncing.get() && btn.is_active() {
                    store.set_resolution(VideoResolution::P480);
                }
            });
        }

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
            let window = window.clone();
            let focus_ctrl = EventControllerFocus::new();
            focus_ctrl.connect_leave(move |_| {
                // Switching to another window is not the end of typing. Committing creates the
                // folder, so keep a half-typed path as a draft.
                if !window.is_active() {
                    return;
                }
                let text = entry_ref.text().to_string();
                let current_saved = store.snapshot().settings.output_dir;
                if text.trim() != current_saved.trim() && !text.trim().is_empty() {
                    store.commit_output_dir(text);
                }
            });
            output_dir_entry.add_controller(focus_ctrl);
        }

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

        {
            let controller = Rc::clone(&controller);
            paste_button.connect_clicked(move |_| {
                controller.paste_from_clipboard();
            });
        }

        {
            let controller = Rc::clone(&controller);
            browse_folder_btn.connect_clicked(move |_| {
                controller.open_folder_picker();
            });
        }

        store.subscribe(move |model| {
            syncing.set(true);

            let want_yt = model.target == DownloadTarget::YouTube;
            tab_youtube.set_active(want_yt);
            tab_instagram.set_active(!want_yt);

            url_entry.set_placeholder_text(Some(model.url_placeholder()));
            url_entry.update_property(&[accessible::Property::Label(model.url_heading_label())]);
            if url_entry.text().as_str() != model.url_input {
                url_entry.set_text(&model.url_input);
            }
            clear_url_btn.set_visible(!model.url_input.is_empty());

            let animations_enabled = Settings::default()
                .map(|s| s.is_gtk_enable_animations())
                .unwrap_or(true);
            let anim_ms = if animations_enabled { 150 } else { 0 };

            youtube_options_row.set_visible(model.show_youtube_format());
            resolution_revealer.set_transition_duration(anim_ms);
            resolution_revealer.set_reveal_child(model.show_youtube_resolution());

            let want_video = model.youtube_mode == YouTubeMode::Video;
            mode_video_btn.set_active(want_video);
            mode_audio_btn.set_active(!want_video);

            res_1080_btn.set_active(model.resolution == VideoResolution::P1080);
            res_720_btn.set_active(model.resolution == VideoResolution::P720);
            res_480_btn.set_active(model.resolution == VideoResolution::P480);

            firefox_cookies_check.set_active(model.firefox_cookies);

            form_error_revealer.set_transition_duration(anim_ms);
            if let Some(err) = model.form_error.as_deref() {
                form_error_label.set_label(err);
                form_error_revealer.set_reveal_child(true);
                let mut prev = last_announced_error.borrow_mut();
                if prev.as_deref() != Some(err) {
                    *prev = Some(err.to_string());
                    form_error_label.announce(err, AccessibleAnnouncementPriority::High);
                }
            } else {
                form_error_revealer.set_reveal_child(false);
                *last_announced_error.borrow_mut() = None;
            }

            if !output_dir_entry.has_focus() && output_dir_entry.text().as_str() != model.output_dir
            {
                output_dir_entry.set_text(&model.output_dir);
            }

            download_btn.set_label(model.primary_cta_label());

            syncing.set(false);
        });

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
        pick_output_folder(&self.window, &initial, move |path| {
            store.commit_output_dir(path.to_string_lossy().into_owned());
        });
    }
}
