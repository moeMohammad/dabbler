//! Right Downloads sidebar controller: minimal underline `All · Active · History` tabs with live
//! counts, quiet `Clear Done` / `Clear` actions, calm empty state, and airy hairline-separated
//! `queue_row.ui` rows (`16px` monochrome source icon, title, single muted metadata line with
//! semantic color on status word only, `2px` flat progress hairline, and accessible borderless
//! icon quick-actions).

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use downloader_core::DownloadTarget;
use gtk::prelude::*;
use gtk::{
    accessible, gdk, Builder, Button, Image, Label, ListBox, ListBoxRow, ProgressBar,
    ScrolledWindow, ToggleButton,
};

use crate::platform::file_manager::reveal_in_file_manager;
use crate::state::model::{QueueFilter, QueueRowItem, RESOURCE_PREFIX};
use crate::state::store::DownloaderStore;

pub struct QueueSectionController;

impl QueueSectionController {
    pub fn new(
        builder: &Builder,
        window: &adw::ApplicationWindow,
        store: Rc<DownloaderStore>,
    ) -> Rc<Self> {
        let clear_done_btn: Button = builder
            .object("clear_done_btn")
            .expect("window.ui missing `clear_done_btn`");
        let clear_history_btn: Button = builder
            .object("clear_history_btn")
            .expect("window.ui missing `clear_history_btn`");
        let filter_all_btn: ToggleButton = builder
            .object("filter_all_btn")
            .expect("window.ui missing `filter_all_btn`");
        let filter_active_btn: ToggleButton = builder
            .object("filter_active_btn")
            .expect("window.ui missing `filter_active_btn`");
        let filter_history_btn: ToggleButton = builder
            .object("filter_history_btn")
            .expect("window.ui missing `filter_history_btn`");
        let empty_label: Label = builder
            .object("queue_empty_label")
            .expect("window.ui missing `queue_empty_label`");
        let list_scroll: ScrolledWindow = builder
            .object("queue_list_scroll")
            .expect("window.ui missing `queue_list_scroll`");
        let list_box: ListBox = builder
            .object("queue_list_box")
            .expect("window.ui missing `queue_list_box`");

        let syncing = Rc::new(Cell::new(false));

        // Minimal underline filter tabs (`All · Active · History`).
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            filter_all_btn.connect_toggled(move |btn| {
                if !syncing.get() && btn.is_active() {
                    store.set_queue_filter(QueueFilter::All);
                }
            });
        }
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            filter_active_btn.connect_toggled(move |btn| {
                if !syncing.get() && btn.is_active() {
                    store.set_queue_filter(QueueFilter::Active);
                }
            });
        }
        {
            let store = Rc::clone(&store);
            let syncing = Rc::clone(&syncing);
            filter_history_btn.connect_toggled(move |btn| {
                if !syncing.get() && btn.is_active() {
                    store.set_queue_filter(QueueFilter::History);
                }
            });
        }

        // Cleanup actions.
        {
            let store = Rc::clone(&store);
            clear_done_btn.connect_clicked(move |_| {
                store.clear_finished_jobs_only();
            });
        }
        {
            let store = Rc::clone(&store);
            clear_history_btn.connect_clicked(move |_| {
                store.clear_history_only();
            });
        }

        let last_rendered: Rc<RefCell<Vec<QueueRowItem>>> = Rc::new(RefCell::new(Vec::new()));
        let window_ref = window.clone();
        let store_ref = Rc::clone(&store);

        store.subscribe(move |model| {
            syncing.set(true);

            let counts = model.queue_filter_counts();
            filter_all_btn.set_label(&format!("All {}", counts.all));
            filter_active_btn.set_label(&format!("Active {}", counts.active));
            filter_history_btn.set_label(&format!("History {}", counts.history));

            let want_all = model.queue_filter == QueueFilter::All;
            let want_active = model.queue_filter == QueueFilter::Active;
            let want_history = model.queue_filter == QueueFilter::History;
            if filter_all_btn.is_active() != want_all {
                filter_all_btn.set_active(want_all);
            }
            if filter_active_btn.is_active() != want_active {
                filter_active_btn.set_active(want_active);
            }
            if filter_history_btn.is_active() != want_history {
                filter_history_btn.set_active(want_history);
            }

            let show_clear_done =
                model.queue_filter == QueueFilter::All && model.has_finished_live_jobs();
            let show_clear_history = match model.queue_filter {
                QueueFilter::History => model.has_history_entries(),
                QueueFilter::All => !show_clear_done && model.has_history_entries(),
                QueueFilter::Active => false,
            };
            clear_done_btn.set_visible(show_clear_done);
            clear_history_btn.set_visible(show_clear_history);

            let rows = model.filtered_queue_and_recent_rows();
            empty_label.set_label(model.queue_empty_label());
            empty_label.set_visible(rows.is_empty());
            list_scroll.set_visible(!rows.is_empty());

            syncing.set(false);

            // Avoid rebuilding every row on high-frequency ticks when row presentation did not change.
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
    let error_dot: gtk::Box = row_builder
        .object("row_error_dot")
        .expect("queue_row.ui missing `row_error_dot`");
    let status_label: Label = row_builder
        .object("row_status_label")
        .expect("queue_row.ui missing `row_status_label`");
    let micro_progress: ProgressBar = row_builder
        .object("row_micro_progress")
        .expect("queue_row.ui missing `row_micro_progress`");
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

    // Accessible labels for borderless icon-only quick-actions.
    reveal_btn.update_property(&[accessible::Property::Label("Reveal in Files")]);
    copy_url_btn.update_property(&[accessible::Property::Label("Copy URL")]);
    retry_btn.update_property(&[accessible::Property::Label("Retry download")]);
    cancel_btn.update_property(&[accessible::Property::Label("Cancel download")]);
    remove_btn.update_property(&[accessible::Property::Label("Remove item")]);

    let icon_name = match item.target {
        DownloadTarget::YouTube => "ud-youtube-symbolic",
        DownloadTarget::Instagram => "ud-instagram-symbolic",
    };
    source_icon.set_icon_name(Some(icon_name));
    source_icon.set_tooltip_text(Some(item.target.display_name()));

    title_label.set_label(&item.title);
    title_label.set_tooltip_text(Some(&item.url));
    format_label.set_label(&item.format_summary);

    error_dot.set_visible(item.show_error_dot);
    status_label.set_label(&item.status_text);
    status_label.add_css_class(item.status_css_class);

    micro_progress.set_visible(item.show_micro_progress);
    if item.show_micro_progress {
        let fraction = item
            .progress_percent
            .map(|p| f64::from(p) / 100.0)
            .unwrap_or(0.25);
        micro_progress.set_fraction(fraction);
    }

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

    // Retry action (live job retries directly; persisted history loads link into capture bar).
    if item.can_retry {
        let store = Rc::clone(&store);
        let id = item.id.clone();
        let is_live = item.is_live_job;
        let target = item.target;
        let url = item.url.clone();
        retry_btn.connect_clicked(move |_| {
            if is_live {
                store.retry_job(&id);
            } else {
                store.load_url_from_history(target, url.clone());
            }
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
