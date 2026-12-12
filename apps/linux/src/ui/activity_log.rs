//! Collapsible Activity Log (`AdwExpanderRow` + dark monospace `GtkTextView` + `Copy Log`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, Builder, Button, TextView};

use crate::state::store::DownloaderStore;

pub struct ActivityLogController {
    expander: adw::ExpanderRow,
    store: Rc<DownloaderStore>,
}

impl ActivityLogController {
    pub fn new(builder: &Builder, store: Rc<DownloaderStore>) -> Rc<Self> {
        let expander: adw::ExpanderRow = builder
            .object("activity_log_expander")
            .expect("window.ui missing `activity_log_expander`");
        let copy_log_btn: Button = builder
            .object("copy_log_btn")
            .expect("window.ui missing `copy_log_btn`");
        let log_text_view: TextView = builder
            .object("log_text_view")
            .expect("window.ui missing `log_text_view`");

        let syncing = Rc::new(Cell::new(false));
        let last_rendered: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));

        // Track user expanding/collapsing the log row.
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            expander.connect_expanded_notify(move |row| {
                if !syncing.get() {
                    store.set_activity_log_expanded(row.is_expanded());
                }
            });
        }

        // Copy ANSI-cleaned log text to clipboard.
        {
            let store = Rc::clone(&store);
            let text_view = log_text_view.clone();
            copy_log_btn.connect_clicked(move |_| {
                let buffer = text_view.buffer();
                let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
                if text.is_empty() {
                    store.emit_toast("Activity log is empty");
                    return;
                }
                if let Some(display) = gdk::Display::default() {
                    display.clipboard().set_text(text.as_str());
                    store.emit_toast("Log copied to clipboard");
                }
            });
        }

        // Sync log lines & expansion state.
        {
            let syncing = Rc::clone(&syncing);
            let expander = expander.clone();
            let copy_log_btn = copy_log_btn.clone();
            let log_text_view = log_text_view.clone();
            let last_rendered = Rc::clone(&last_rendered);

            store.subscribe(move |model| {
                syncing.set(true);
                if expander.is_expanded() != model.activity_log_expanded {
                    expander.set_expanded(model.activity_log_expanded);
                }
                expander.set_subtitle(if model.activity_log_expanded {
                    "Hide output"
                } else {
                    "Show output"
                });

                let lines = model.active_log_lines();
                copy_log_btn.set_sensitive(!lines.is_empty());

                let joined = if lines.is_empty() {
                    "No activity output yet.".to_string()
                } else {
                    lines.join("\n")
                };

                if *last_rendered.borrow() != joined {
                    *last_rendered.borrow_mut() = joined.clone();
                    let buffer = log_text_view.buffer();
                    buffer.set_text(&joined);
                    let mut end = buffer.end_iter();
                    log_text_view.scroll_to_iter(&mut end, 0.0, false, 0.0, 1.0);
                }
                syncing.set(false);
            });
        }

        Rc::new(Self { expander, store })
    }

    pub fn toggle_expanded(&self) {
        let next = !self.expander.is_expanded();
        self.store.set_activity_log_expanded(next);
    }
}
