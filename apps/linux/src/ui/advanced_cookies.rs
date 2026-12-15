//! Quiet inline `AdwExpanderRow` controller for Advanced Cookies (Other Browser or Netscape
//! `cookies.txt`), showing muted text suffix when active and enforcing strict visual mutual
//! exclusivity with the primary `Firefox cookies` checkbox.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{accessible, Builder, Button, Label, StringList};

use crate::platform::file_dialogs::pick_cookie_file;
use crate::state::model::{AdvancedCookieMode, UiModel};
use crate::state::store::DownloaderStore;

pub struct AdvancedCookiesController;

impl AdvancedCookiesController {
    pub fn new(
        builder: &Builder,
        window: &adw::ApplicationWindow,
        store: Rc<DownloaderStore>,
    ) -> Rc<Self> {
        let expander: adw::ExpanderRow = builder
            .object("advanced_cookies_expander")
            .expect("window.ui missing `advanced_cookies_expander`");
        let suffix_label: Label = builder
            .object("advanced_cookies_suffix")
            .expect("window.ui missing `advanced_cookies_suffix`");
        let cookie_mode_row: adw::ComboRow = builder
            .object("cookie_mode_row")
            .expect("window.ui missing `cookie_mode_row`");
        let other_browser_row: adw::ComboRow = builder
            .object("other_browser_row")
            .expect("window.ui missing `other_browser_row`");
        let cookie_file_row: adw::ActionRow = builder
            .object("cookie_file_row")
            .expect("window.ui missing `cookie_file_row`");
        let choose_cookie_file_btn: Button = builder
            .object("choose_cookie_file_btn")
            .expect("window.ui missing `choose_cookie_file_btn`");
        let clear_cookie_file_btn: Button = builder
            .object("clear_cookie_file_btn")
            .expect("window.ui missing `clear_cookie_file_btn`");
        let flatpak_hint_row: adw::ActionRow = builder
            .object("flatpak_cookie_hint_row")
            .expect("window.ui missing `flatpak_cookie_hint_row`");

        clear_cookie_file_btn.update_property(&[accessible::Property::Label("Clear cookie file")]);

        let initial_snapshot = store.snapshot();
        let browser_labels = initial_snapshot.alternate_browser_labels();
        let browser_label_refs: Vec<&str> = browser_labels.iter().map(String::as_str).collect();
        other_browser_row.set_model(Some(&StringList::new(&browser_label_refs)));
        flatpak_hint_row.set_visible(initial_snapshot.is_flatpak);

        let syncing = Rc::new(Cell::new(false));

        // Cookie source mode selector (None / Other Browser / cookies.txt).
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            cookie_mode_row.connect_selected_notify(move |row| {
                if !syncing.get() {
                    store.set_advanced_cookie_mode(AdvancedCookieMode::from_index(row.selected()));
                }
            });
        }

        // Alternate browser dropdown.
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            other_browser_row.connect_selected_notify(move |row| {
                if !syncing.get() {
                    let browsers = store.snapshot().alternate_browsers();
                    if let Some(info) = browsers.get(row.selected() as usize) {
                        store.set_other_browser(info.kind);
                    }
                }
            });
        }

        // Netscape cookies.txt native file picker.
        {
            let store = Rc::clone(&store);
            let window = window.clone();
            choose_cookie_file_btn.connect_clicked(move |_| {
                let store = Rc::clone(&store);
                pick_cookie_file(&window, move |path| {
                    store.set_cookie_file_path(path.to_string_lossy().into_owned());
                });
            });
        }

        // Clear selected cookie file.
        {
            let store = Rc::clone(&store);
            clear_cookie_file_btn.connect_clicked(move |_| {
                store.clear_cookie_file();
            });
        }

        // Keep widgets synced with store state.
        {
            let syncing = Rc::clone(&syncing);
            store.subscribe(move |model| {
                syncing.set(true);
                sync_advanced_cookies(
                    model,
                    &expander,
                    &suffix_label,
                    &cookie_mode_row,
                    &other_browser_row,
                    &cookie_file_row,
                    &clear_cookie_file_btn,
                );
                syncing.set(false);
            });
        }

        Rc::new(Self)
    }
}

fn sync_advanced_cookies(
    model: &UiModel,
    expander: &adw::ExpanderRow,
    suffix_label: &Label,
    cookie_mode_row: &adw::ComboRow,
    other_browser_row: &adw::ComboRow,
    cookie_file_row: &adw::ActionRow,
    clear_cookie_file_btn: &Button,
) {
    let mode_idx = model.advanced_cookie_mode.to_index();
    if cookie_mode_row.selected() != mode_idx {
        cookie_mode_row.set_selected(mode_idx);
    }

    let show_other = model.advanced_cookie_mode == AdvancedCookieMode::OtherBrowser;
    let show_file = model.advanced_cookie_mode == AdvancedCookieMode::CookieFile;

    other_browser_row.set_visible(show_other);
    cookie_file_row.set_visible(show_file);

    if let Some(selected_kind) = model.selected_other_browser {
        if let Some(idx) = model
            .alternate_browsers()
            .iter()
            .position(|b| b.kind == selected_kind)
        {
            if other_browser_row.selected() != idx as u32 {
                other_browser_row.set_selected(idx as u32);
            }
        }
    }

    let has_file = !model.cookie_file_path.trim().is_empty();
    if has_file {
        cookie_file_row.set_subtitle(&model.cookie_file_path);
    } else {
        cookie_file_row.set_subtitle("No file selected");
    }
    clear_cookie_file_btn.set_visible(has_file);

    if let Some(suffix) = model.advanced_cookies_suffix() {
        suffix_label.set_label(&suffix);
        suffix_label.set_visible(true);
    } else {
        suffix_label.set_visible(false);
    }

    // Keep disclosure row single-line and quiet.
    expander.set_subtitle("");
}
