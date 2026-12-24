//! Right Downloads sidebar controller: minimal underline `All · Active · History` tabs with live
//! counts, quiet `Clear Done` / `Clear` actions, calm empty state, and airy hairline-separated
//! `queue_row.ui` rows (`16px` monochrome source icon, title, single muted metadata line with
//! semantic color on status word only, `2px` flat progress hairline, and accessible borderless
//! icon quick-actions). Rows are keyed by job id and updated in place, so progress ticks never
//! replace a button that is being pressed or holds keyboard focus.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use downloader_core::DownloadTarget;
use gtk::prelude::*;
use gtk::{
    accessible, gdk, Builder, Button, Image, Label, ListBox, ListBoxRow, ScrolledWindow,
    ToggleButton,
};

use crate::platform::desktop::AppearanceMonitor;
use crate::platform::file_manager::reveal_in_file_manager;
use crate::state::model::{QueueFilter, QueueRowItem, RESOURCE_PREFIX};
use crate::state::store::DownloaderStore;
use crate::ui::progress_indicator::ProgressIndicator;

pub struct QueueSectionController;

impl QueueSectionController {
    pub fn new(
        builder: &Builder,
        window: &gtk::ApplicationWindow,
        store: Rc<DownloaderStore>,
        appearance: Rc<AppearanceMonitor>,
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

        let rendered: RefCell<Vec<QueueRow>> = RefCell::new(Vec::new());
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

            sync_rows(
                &list_box,
                &mut rendered.borrow_mut(),
                rows,
                |item: QueueRowItem| QueueRow::new(item, &window_ref, &store_ref, &appearance),
            );
        });

        Rc::new(Self)
    }
}

/// Make `list_box` show `items` in order, reusing the widgets of rows that are already there.
fn sync_rows(
    list_box: &ListBox,
    rendered: &mut Vec<QueueRow>,
    items: Vec<QueueRowItem>,
    build: impl Fn(QueueRowItem) -> QueueRow,
) {
    rendered.retain(|row| {
        let keep = items.iter().any(|item| item.id == row.item.borrow().id);
        if !keep {
            list_box.remove(&row.widget);
        }
        keep
    });
    for (index, item) in items.into_iter().enumerate() {
        let found = rendered[index..]
            .iter()
            .position(|row| row.item.borrow().id == item.id);
        match found {
            Some(0) => rendered[index].update(item),
            Some(offset) => {
                let row = rendered.remove(index + offset);
                list_box.remove(&row.widget);
                list_box.insert(&row.widget, index as i32);
                row.update(item);
                rendered.insert(index, row);
            }
            None => {
                let row = build(item);
                list_box.insert(&row.widget, index as i32);
                rendered.insert(index, row);
            }
        }
    }
}

struct QueueRow {
    widget: ListBoxRow,
    /// Latest presentation, read by the action handlers when they fire.
    item: Rc<RefCell<QueueRowItem>>,
    source_icon: Image,
    title_label: Label,
    format_label: Label,
    error_dot: gtk::Box,
    status_label: Label,
    progress: ProgressIndicator,
    cancel_btn: Button,
    reveal_btn: Button,
    copy_url_btn: Button,
    retry_btn: Button,
    remove_btn: Button,
}

impl QueueRow {
    fn new(
        item: QueueRowItem,
        window: &gtk::ApplicationWindow,
        store: &Rc<DownloaderStore>,
        appearance: &Rc<AppearanceMonitor>,
    ) -> Self {
        let builder = Builder::from_resource(&format!("{RESOURCE_PREFIX}/ui/queue_row.ui"));
        let row = Self {
            widget: builder
                .object("queue_row")
                .expect("queue_row.ui missing `queue_row`"),
            source_icon: builder
                .object("row_source_icon")
                .expect("queue_row.ui missing `row_source_icon`"),
            title_label: builder
                .object("row_title_label")
                .expect("queue_row.ui missing `row_title_label`"),
            format_label: builder
                .object("row_format_label")
                .expect("queue_row.ui missing `row_format_label`"),
            error_dot: builder
                .object("row_error_dot")
                .expect("queue_row.ui missing `row_error_dot`"),
            status_label: builder
                .object("row_status_label")
                .expect("queue_row.ui missing `row_status_label`"),
            progress: ProgressIndicator::new(
                builder
                    .object("row_micro_progress")
                    .expect("queue_row.ui missing `row_micro_progress`"),
                Rc::clone(appearance),
            ),
            cancel_btn: builder
                .object("row_cancel_btn")
                .expect("queue_row.ui missing `row_cancel_btn`"),
            reveal_btn: builder
                .object("row_reveal_btn")
                .expect("queue_row.ui missing `row_reveal_btn`"),
            copy_url_btn: builder
                .object("row_copy_url_btn")
                .expect("queue_row.ui missing `row_copy_url_btn`"),
            retry_btn: builder
                .object("row_retry_btn")
                .expect("queue_row.ui missing `row_retry_btn`"),
            remove_btn: builder
                .object("row_remove_btn")
                .expect("queue_row.ui missing `row_remove_btn`"),
            item: Rc::new(RefCell::new(item)),
        };

        // Accessible labels for borderless icon-only quick-actions.
        for (button, label) in [
            (&row.reveal_btn, "Reveal in Files"),
            (&row.copy_url_btn, "Copy URL"),
            (&row.retry_btn, "Retry download"),
            (&row.cancel_btn, "Cancel download"),
            (&row.remove_btn, "Remove item"),
        ] {
            button.update_property(&[accessible::Property::Label(label)]);
        }

        row.connect_actions(window, store);
        row.render();
        row
    }

    /// Handlers copy what they need out of `item` first: a store call can update this row.
    fn connect_actions(&self, window: &gtk::ApplicationWindow, store: &Rc<DownloaderStore>) {
        {
            let store = Rc::clone(store);
            let item = Rc::clone(&self.item);
            self.cancel_btn.connect_clicked(move |_| {
                let id = item.borrow().id.clone();
                store.cancel_job(&id);
            });
        }

        // Reveal in Files (highlights an existing file or falls back to output_dir).
        {
            let window = window.clone();
            let item = Rc::clone(&self.item);
            self.reveal_btn.connect_clicked(move |_| {
                let item = item.borrow().clone();
                reveal_in_file_manager(
                    Some(window.clone().upcast()),
                    item.primary_file.as_deref().map(Path::new),
                    Path::new(&item.output_dir),
                );
            });
        }

        {
            let store = Rc::clone(store);
            let item = Rc::clone(&self.item);
            self.copy_url_btn.connect_clicked(move |_| {
                if let Some(display) = gdk::Display::default() {
                    display.clipboard().set_text(&item.borrow().url);
                    store.emit_toast("URL copied to clipboard");
                }
            });
        }

        // Live jobs retry directly; persisted history loads its link into the capture bar.
        {
            let store = Rc::clone(store);
            let item = Rc::clone(&self.item);
            self.retry_btn.connect_clicked(move |_| {
                let item = item.borrow().clone();
                if item.is_live_job {
                    store.retry_job(&item.id);
                } else {
                    store.load_url_from_history(item.target, item.url);
                }
            });
        }

        {
            let store = Rc::clone(store);
            let item = Rc::clone(&self.item);
            self.remove_btn.connect_clicked(move |_| {
                let item = item.borrow().clone();
                store.remove_item(&item.id, item.is_live_job);
            });
        }
    }

    fn update(&self, item: QueueRowItem) {
        if *self.item.borrow() != item {
            self.item.replace(item);
            self.render();
        }
    }

    fn render(&self) {
        let item = self.item.borrow();
        let icon_name = match item.target {
            DownloadTarget::YouTube => "ud-youtube-symbolic",
            DownloadTarget::Instagram => "ud-instagram-symbolic",
        };
        self.source_icon.set_icon_name(Some(icon_name));
        self.source_icon
            .set_tooltip_text(Some(item.target.display_name()));

        self.title_label.set_label(&item.title);
        self.title_label.set_tooltip_text(Some(&item.url));
        self.format_label.set_label(&item.format_summary);

        self.error_dot.set_visible(item.show_error_dot);
        self.status_label.set_label(&item.status_text);
        for class_name in [
            "row-status-muted",
            "row-status-active",
            "row-status-done",
            "row-status-error",
        ] {
            if class_name != item.status_css_class {
                self.status_label.remove_css_class(class_name);
            }
        }
        self.status_label.add_css_class(item.status_css_class);

        self.progress.bar().set_visible(item.show_micro_progress);
        if item.show_micro_progress {
            self.progress.set(item.progress_fraction);
        } else {
            self.progress.set(Some(0.0));
        }

        self.cancel_btn.set_visible(item.can_cancel);
        self.reveal_btn.set_visible(item.can_reveal);
        self.copy_url_btn.set_visible(item.can_copy_url);
        self.retry_btn.set_visible(item.can_retry);
        self.remove_btn.set_visible(item.can_remove);
    }
}
