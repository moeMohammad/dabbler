//! Quiet Activity Log disclosure (`Gtk.Expander` + flat monospace `Gtk.TextView` with
//! restrained error/warning `Gtk.TextTag` tinting + plain-text `Copy`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, Builder, Button, Expander, Label, TextBuffer, TextTag, TextView};

use crate::platform::desktop::AppearanceMonitor;
use crate::state::model::{classify_terminal_line, format_activity_log_title};
use crate::state::store::DownloaderStore;

pub struct ActivityLogController {
    expander: Expander,
    store: Rc<DownloaderStore>,
}

impl ActivityLogController {
    pub fn new(
        builder: &Builder,
        store: Rc<DownloaderStore>,
        appearance: &Rc<AppearanceMonitor>,
    ) -> Rc<Self> {
        let expander: Expander = builder
            .object("activity_log_expander")
            .expect("window.ui missing `activity_log_expander`");
        let title_label: Label = builder
            .object("activity_log_title_label")
            .expect("window.ui missing `activity_log_title_label`");
        let copy_log_btn: Button = builder
            .object("copy_log_btn")
            .expect("window.ui missing `copy_log_btn`");
        let log_text_view: TextView = builder
            .object("log_text_view")
            .expect("window.ui missing `log_text_view`");

        // Install restrained error & warning `TextTag`s adapting to Light/Dark appearance.
        // Copied clipboard text remains pure plain text.
        let buffer = log_text_view.buffer();
        install_log_tags(&buffer);
        {
            let buffer_weak = buffer.downgrade();
            appearance.subscribe_while(move |state| {
                let Some(buf) = buffer_weak.upgrade() else {
                    return false;
                };
                sync_log_tag_colors(&buf, state.is_dark);
                true
            });
        }

        let syncing = Rc::new(Cell::new(false));
        let last_rendered: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let has_rendered_once = Rc::new(Cell::new(false));

        // Track user expanding/collapsing the disclosure row.
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            expander.connect_expanded_notify(move |exp| {
                if !syncing.get() {
                    store.set_activity_log_expanded(exp.is_expanded());
                }
            });
        }

        // Copy ANSI-cleaned plain log text to clipboard.
        {
            let store = Rc::clone(&store);
            let text_view = log_text_view.clone();
            copy_log_btn.connect_clicked(move |_| {
                copy_log_to_clipboard(&store, &text_view);
            });
        }

        // Sync log lines, quiet title count & expansion state.
        {
            let syncing = Rc::clone(&syncing);
            let expander = expander.clone();
            let title_label = title_label.clone();
            let copy_log_btn = copy_log_btn.clone();
            let log_text_view = log_text_view.clone();
            let last_rendered = Rc::clone(&last_rendered);
            let has_rendered_once = Rc::clone(&has_rendered_once);

            store.subscribe(move |model| {
                syncing.set(true);
                if expander.is_expanded() != model.activity_log_expanded {
                    expander.set_expanded(model.activity_log_expanded);
                }

                let lines = model.active_log_lines();
                title_label.set_label(&format_activity_log_title(lines.len()));
                copy_log_btn.set_sensitive(!lines.is_empty());

                if !has_rendered_once.get() || last_rendered.borrow().as_slice() != lines {
                    has_rendered_once.set(true);
                    *last_rendered.borrow_mut() = lines.to_vec();
                    let buffer = log_text_view.buffer();
                    render_restrained_logs(&buffer, lines);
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

fn install_log_tags(buffer: &TextBuffer) {
    let tag_table = buffer.tag_table();
    for (name, hex) in [("log-error", "#DC2626"), ("log-warning", "#B45309")] {
        if tag_table.lookup(name).is_none() {
            let tag = TextTag::builder().name(name).foreground(hex).build();
            let _ = tag_table.add(&tag);
        }
    }
}

fn sync_log_tag_colors(buffer: &TextBuffer, is_dark: bool) {
    let tag_table = buffer.tag_table();
    let (err_color, warn_color) = if is_dark {
        ("#F87171", "#FBBF24")
    } else {
        ("#DC2626", "#B45309")
    };
    if let Some(tag) = tag_table.lookup("log-error") {
        tag.set_property("foreground", err_color);
    }
    if let Some(tag) = tag_table.lookup("log-warning") {
        tag.set_property("foreground", warn_color);
    }
}

fn render_restrained_logs(buffer: &TextBuffer, lines: &[String]) {
    buffer.set_text("");
    let mut end = buffer.end_iter();
    if lines.is_empty() {
        buffer.insert(&mut end, "No activity output yet.");
        return;
    }

    let tag_table = buffer.tag_table();
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            buffer.insert(&mut end, "\n");
        }
        if let Some(tag_name) = classify_terminal_line(line).tag_name() {
            if let Some(tag) = tag_table.lookup(tag_name) {
                buffer.insert_with_tags(&mut end, line, &[&tag]);
                continue;
            }
        }
        buffer.insert(&mut end, line);
    }
}

fn copy_log_to_clipboard(store: &DownloaderStore, text_view: &TextView) {
    if store.snapshot().active_log_lines().is_empty() {
        store.emit_toast("Activity log is empty");
        return;
    }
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
}
