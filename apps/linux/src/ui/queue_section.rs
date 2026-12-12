//! Queue & Recent Downloads list controller rendering `queue_row.ui` rows with contextual
//! actions (Cancel, Reveal in Files, Copy URL, Retry, Remove) and Clear Done.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use downloader_core::DownloadTarget;
use gtk::prelude::*;
use gtk::{gdk, Builder, Button, Image, Label, ListBox, ListBoxRow};

use crate::platform::file_manager::reveal_in_file_manager;
use crate::state::model::{QueueRowItem, RESOURCE_PREFIX};
use crate::state::store::DownloaderStore;

pub struct QueueSectionController;

impl QueueSectionController {
    pub fn new(
        builder: &Builder,
        window: &adw::ApplicationWindow,
        store: Rc<DownloaderStore>,
    ) -> Rc<Self> {
        let heading_label: Label = builder
            .object("queue_heading_label")
            .expect("window.ui missing `queue_heading_label`");
        let clear_done_btn: Button = builder
            .object("clear_done_btn")
            .expect("window.ui missing `clear_done_btn`");
        let empty_label: Label = builder
            .object("queue_empty_label")
            .expect("window.ui missing `queue_empty_label`");
        let list_box: ListBox = builder
            .object("queue_list_box")
            .expect("window.ui missing `queue_list_box`");

        {
            let store = Rc::clone(&store);
            clear_done_btn.connect_clicked(move |_| {
                store.clear_done();
            });
        }

        let last_rendered: Rc<RefCell<Vec<QueueRowItem>>> = Rc::new(RefCell::new(Vec::new()));
        let window_ref = window.clone();
        let store_ref = Rc::clone(&store);

        store.subscribe(move |model| {
            let rows = model.queue_and_recent_rows();
            let clearable = model.has_clearable_items();

            if rows.is_empty() {
                heading_label.set_label("Queue & Recent");
            } else {
                heading_label.set_label(&format!("Queue & Recent ({})", rows.len()));
            }

            clear_done_btn.set_visible(clearable);
            empty_label.set_visible(rows.is_empty());
            list_box.set_visible(!rows.is_empty());

            // Avoid rebuilding every row on high-frequency progress ticks if row metadata did not change.
            if *last_rendered.borrow() == rows {
                return;
            }
            *last_rendered.borrow_mut() = rows.clone();

            while let Some(child) = list_box.first_child() {
                list_box.remove(&child);
            }

            for item in &rows {
                let row_widget = build_queue_row(item, &window_ref, Rc::clone(&store_ref));
                list_box.append(&row_widget);
            }
        });

        Rc::new(Self)
    }
}

fn build_queue_row(
    item: &QueueRowItem,
    window: &adw::ApplicationWindow,
    store: Rc<DownloaderStore>,
) -> ListBoxRow {
    let row_builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/queue_row.ui"));
    let row: ListBoxRow = row_builder
        .object("queue_row")
        .expect("queue_row.ui missing `queue_row`");
    let source_icon: Image = row_builder
        .object("row_source_icon")
        .expect("queue_row.ui missing `row_source_icon`");
    let title_label: Label = row_builder
        .object("row_title_label")
        .expect("queue_row.ui missing `row_title_label`");
    let format_label: Label = row_builder
        .object("row_format_label")
        .expect("queue_row.ui missing `row_format_label`");
    let status_pill: Label = row_builder
        .object("row_status_pill")
        .expect("queue_row.ui missing `row_status_pill`");
    let cancel_btn: Button = row_builder
        .object("row_cancel_btn")
        .expect("queue_row.ui missing `row_cancel_btn`");
    let reveal_btn: Button = row_builder
        .object("row_reveal_btn")
        .expect("queue_row.ui missing `row_reveal_btn`");
    let copy_url_btn: Button = row_builder
        .object("row_copy_url_btn")
        .expect("queue_row.ui missing `row_copy_url_btn`");
    let retry_btn: Button = row_builder
        .object("row_retry_btn")
        .expect("queue_row.ui missing `row_retry_btn`");
    let remove_btn: Button = row_builder
        .object("row_remove_btn")
        .expect("queue_row.ui missing `row_remove_btn`");

    let icon_name = match item.target {
        DownloadTarget::YouTube => "ud-youtube-symbolic",
        DownloadTarget::Instagram => "ud-instagram-symbolic",
    };
    source_icon.set_icon_name(Some(icon_name));
    source_icon.set_tooltip_text(Some(item.target.display_name()));

    title_label.set_label(&item.title);
    title_label.set_tooltip_text(Some(&item.url));
    format_label.set_label(&item.format_summary);

    status_pill.set_label(item.pill_label);
    status_pill.add_css_class(item.pill_css_class);

    cancel_btn.set_visible(item.can_cancel);
    reveal_btn.set_visible(item.can_reveal);
    copy_url_btn.set_visible(item.can_copy_url);
    retry_btn.set_visible(item.can_retry);
    remove_btn.set_visible(item.can_remove);

    // Cancel action.
    if item.can_cancel {
        let store = Rc::clone(&store);
        let id = item.id.clone();
        cancel_btn.connect_clicked(move |_| {
            store.cancel_job(&id);
        });
    }

    // Reveal in Files action (highlights existing file or falls back to output_dir).
    if item.can_reveal {
        let window = window.clone();
        let primary_file = item.primary_file.clone();
        let output_dir = item.output_dir.clone();
        reveal_btn.connect_clicked(move |_| {
            reveal_in_file_manager(
                Some(window.clone().upcast()),
                primary_file.as_deref().map(Path::new),
                Path::new(&output_dir),
            );
        });
    }

    // Copy URL action.
    {
        let store = Rc::clone(&store);
        let url = item.url.clone();
        copy_url_btn.connect_clicked(move |_| {
            if let Some(display) = gdk::Display::default() {
                display.clipboard().set_text(&url);
                store.emit_toast("URL copied to clipboard");
            }
        });
    }

    // Retry action.
    if item.can_retry {
        let store = Rc::clone(&store);
        let id = item.id.clone();
        retry_btn.connect_clicked(move |_| {
            store.retry_job(&id);
        });
    }

    // Remove action.
    if item.can_remove {
        let store = Rc::clone(&store);
        let id = item.id.clone();
        let is_live = item.is_live_job;
        remove_btn.connect_clicked(move |_| {
            store.remove_item(&id, is_live);
        });
    }

    row
}
