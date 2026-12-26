//! Quiet Activity Log disclosure (`Gtk.Expander` + flat monospace `Gtk.TextView` with
//! restrained error/warning `Gtk.TextTag` tinting + plain-text `Copy`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, Builder, Button, Expander, Label, ScrolledWindow, TextBuffer, TextTag, TextView};

use crate::platform::desktop::AppearanceMonitor;
use crate::state::model::{classify_terminal_line, format_activity_log_title, trimmed_log_lines};
use crate::state::store::DownloaderStore;
use crate::ui::required;

const EMPTY_LOG_TEXT: &str = "No activity output yet.";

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
        let expander: Expander = required(builder, "activity_log_expander");
        let title_label: Label = required(builder, "activity_log_title_label");
        let copy_log_btn: Button = required(builder, "copy_log_btn");
        let log_scroll: ScrolledWindow = required(builder, "log_scroll");
        let log_text_view: TextView = required(builder, "log_text_view");

        // Install restrained error & warning `TextTag`s adapting to Light/Dark appearance.
        // Copied clipboard text remains pure plain text.
        let buffer = log_text_view.buffer();
        let error_tag = TextTag::new(Some("log-error"));
        let warning_tag = TextTag::new(Some("log-warning"));
        buffer.tag_table().add(&error_tag);
        buffer.tag_table().add(&warning_tag);
        {
            let buffer_weak = buffer.downgrade();
            appearance.subscribe_while(move |state| {
                if buffer_weak.upgrade().is_none() {
                    return false;
                }
                let (error, warning) = if state.is_dark {
                    ("#F87171", "#FBBF24")
                } else {
                    ("#B91C1C", "#B45309")
                };
                error_tag.set_foreground(Some(error));
                warning_tag.set_foreground(Some(warning));
                true
            });
        }

        let syncing = Rc::new(Cell::new(false));
        buffer.set_text(EMPTY_LOG_TEXT);
        let shown: RefCell<Vec<String>> = RefCell::new(Vec::new());

        // Stay at the newest line until the user scrolls up, and again once they are back down.
        // Defer programmatic `set_value` to idle: `GtkTextView` blocks its own `value-changed`
        // handler while emitting `changed` inside `gtk_adjustment_configure`, so scrolling
        // synchronously inside `changed` leaves `GtkTextView`'s internal `yoffset` stale.
        let follow = Rc::new(Cell::new(true));
        let rendering = Rc::new(Cell::new(false));
        let scroll_pending = Rc::new(Cell::new(false));
        {
            let follow = Rc::clone(&follow);
            let rendering = Rc::clone(&rendering);
            let scroll_pending = Rc::clone(&scroll_pending);
            log_scroll.vadjustment().connect_changed(move |adj| {
                if !follow.get() || scroll_pending.replace(true) {
                    return;
                }
                let adj = adj.downgrade();
                let follow = Rc::clone(&follow);
                let rendering = Rc::clone(&rendering);
                let scroll_pending = Rc::clone(&scroll_pending);
                gtk::glib::idle_add_local_once(move || {
                    scroll_pending.set(false);
                    if !follow.get() {
                        return;
                    }
                    if let Some(adj) = adj.upgrade() {
                        rendering.set(true);
                        adj.set_value((adj.upper() - adj.page_size()).max(adj.lower()));
                        rendering.set(false);
                    }
                });
            });
        }
        {
            let follow = Rc::clone(&follow);
            let rendering = Rc::clone(&rendering);
            let scroll_pending = Rc::clone(&scroll_pending);
            log_scroll.vadjustment().connect_value_changed(move |adj| {
                if !rendering.get() && !scroll_pending.get() {
                    follow.set(adj.value() + adj.page_size() >= adj.upper() - 1.0);
                }
            });
        }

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

        {
            let expander = expander.clone();
            store.subscribe(move |model| {
                syncing.set(true);
                expander.set_expanded(model.activity_log_expanded);

                let lines = model.active_log_lines();
                title_label.set_label(&format_activity_log_title(lines.len()));
                copy_log_btn.set_sensitive(!lines.is_empty());

                let mut shown = shown.borrow_mut();
                if shown.as_slice() != lines {
                    let trimmed = trimmed_log_lines(&shown, lines);
                    if trimmed == shown.len() {
                        follow.set(true);
                    }
                    rendering.set(true);
                    update_log_buffer(&buffer, &shown, lines, trimmed);
                    rendering.set(false);
                    shown.drain(..trimmed);
                    let kept = shown.len();
                    shown.extend_from_slice(&lines[kept..]);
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

/// Turn the text of `shown` into that of `lines`: drop the first `trimmed` lines and append the new
/// ones. The rest stays as it is, with the user's selection.
fn update_log_buffer(buffer: &TextBuffer, shown: &[String], lines: &[String], trimmed: usize) {
    if trimmed == shown.len() {
        buffer.set_text("");
    } else if trimmed > 0 {
        let chars: usize = shown[..trimmed].iter().map(|l| l.chars().count() + 1).sum();
        buffer.delete(
            &mut buffer.start_iter(),
            &mut buffer.iter_at_offset(chars as i32),
        );
    }
    if lines.is_empty() {
        buffer.set_text(EMPTY_LOG_TEXT);
        return;
    }

    let mut end = buffer.end_iter();
    for (idx, line) in lines.iter().enumerate().skip(shown.len() - trimmed) {
        if idx > 0 {
            buffer.insert(&mut end, "\n");
        }
        match classify_terminal_line(line).tag_name() {
            Some(tag) => buffer.insert_with_tags_by_name(&mut end, line, &[tag]),
            None => buffer.insert(&mut end, line),
        }
    }
}

fn copy_log_to_clipboard(store: &DownloaderStore, text_view: &TextView) {
    if store.snapshot().active_log_lines().is_empty() {
        store.emit_toast("Activity log is empty");
        return;
    }
    let buffer = text_view.buffer();
    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
    if let Some(display) = gdk::Display::default() {
        display.clipboard().set_text(text.as_str());
        store.emit_toast("Log copied to clipboard");
    }
}
