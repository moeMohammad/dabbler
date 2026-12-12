//! Active Status & Progress card controller: semantic pill, phase label, large tabular-nums
//! percentage (`44pt` active / `32pt` idle), determinate/pulsing `GtkProgressBar`, metadata line,
//! actionable error callout with Retry, Cancel button, and Reveal File button.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{glib, Builder, Button, Label, ProgressBar, Settings};

use crate::platform::file_manager::reveal_in_file_manager;
use crate::state::model::StatusCardView;
use crate::state::store::DownloaderStore;

pub struct StatusCardController;

impl StatusCardController {
    pub fn new(
        builder: &Builder,
        window: &adw::ApplicationWindow,
        store: Rc<DownloaderStore>,
    ) -> Rc<Self> {
        let phase_label: Label = builder
            .object("status_phase_label")
            .expect("window.ui missing `status_phase_label`");
        let pill_label: Label = builder
            .object("status_pill_label")
            .expect("window.ui missing `status_pill_label`");
        let percent_label: Label = builder
            .object("status_percent_label")
            .expect("window.ui missing `status_percent_label`");
        let cancel_btn: Button = builder
            .object("status_cancel_btn")
            .expect("window.ui missing `status_cancel_btn`");
        let reveal_btn: Button = builder
            .object("status_reveal_btn")
            .expect("window.ui missing `status_reveal_btn`");
        let progress_bar: ProgressBar = builder
            .object("status_progress_bar")
            .expect("window.ui missing `status_progress_bar`");
        let meta_label: Label = builder
            .object("status_meta_label")
            .expect("window.ui missing `status_meta_label`");
        let error_box: gtk::Box = builder
            .object("status_error_box")
            .expect("window.ui missing `status_error_box`");
        let error_summary_label: Label = builder
            .object("status_error_summary_label")
            .expect("window.ui missing `status_error_summary_label`");
        let error_hint_label: Label = builder
            .object("status_error_hint_label")
            .expect("window.ui missing `status_error_hint_label`");
        let retry_btn: Button = builder
            .object("status_retry_btn")
            .expect("window.ui missing `status_retry_btn`");

        let active_job_id: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let retry_job_id: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let reveal_target: Rc<RefCell<(Option<String>, Option<String>)>> =
            Rc::new(RefCell::new((None, None)));
        let pulsing = Rc::new(Cell::new(false));
        let pulse_timer_running = Rc::new(Cell::new(false));

        // Cancel button.
        {
            let store = Rc::clone(&store);
            let active_job_id = Rc::clone(&active_job_id);
            cancel_btn.connect_clicked(move |_| {
                if let Some(id) = active_job_id.borrow().clone() {
                    store.cancel_job(&id);
                }
            });
        }

        // Reveal File button.
        {
            let window = window.clone();
            let reveal_target = Rc::clone(&reveal_target);
            reveal_btn.connect_clicked(move |_| {
                let (file, dir) = reveal_target.borrow().clone();
                let dir_str = dir.unwrap_or_default();
                reveal_in_file_manager(
                    Some(window.clone().upcast()),
                    file.as_deref().map(Path::new),
                    Path::new(&dir_str),
                );
            });
        }

        // Retry button inside error callout.
        {
            let store = Rc::clone(&store);
            let retry_job_id = Rc::clone(&retry_job_id);
            retry_btn.connect_clicked(move |_| {
                if let Some(id) = retry_job_id.borrow().clone() {
                    store.retry_job(&id);
                }
            });
        }

        store.subscribe(move |model| {
            let view = model.status_card_view();
            *active_job_id.borrow_mut() = view.active_job_id.clone();
            *retry_job_id.borrow_mut() = view.retry_job_id.clone();
            *reveal_target.borrow_mut() =
                (view.reveal_file.clone(), view.reveal_output_dir.clone());

            apply_status_card_view(
                &view,
                &phase_label,
                &pill_label,
                &percent_label,
                &cancel_btn,
                &reveal_btn,
                &progress_bar,
                &meta_label,
                &error_box,
                &error_summary_label,
                &error_hint_label,
                &retry_btn,
                &pulsing,
                &pulse_timer_running,
            );
        });

        Rc::new(Self)
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_status_card_view(
    view: &StatusCardView,
    phase_label: &Label,
    pill_label: &Label,
    percent_label: &Label,
    cancel_btn: &Button,
    reveal_btn: &Button,
    progress_bar: &ProgressBar,
    meta_label: &Label,
    error_box: &gtk::Box,
    error_summary_label: &Label,
    error_hint_label: &Label,
    retry_btn: &Button,
    pulsing: &Rc<Cell<bool>>,
    pulse_timer_running: &Rc<Cell<bool>>,
) {
    phase_label.set_label(&view.phase_label);

    pill_label.set_label(view.pill_label);
    for class_name in [
        "pill-idle",
        "pill-queued",
        "pill-running",
        "pill-done",
        "pill-error",
        "pill-cancelled",
    ] {
        pill_label.remove_css_class(class_name);
    }
    pill_label.add_css_class(view.pill_css_class);

    percent_label.set_label(&view.percent_text);
    if view.percent_is_active {
        percent_label.remove_css_class("progress-percent-idle");
        percent_label.add_css_class("progress-percent-active");
    } else {
        percent_label.remove_css_class("progress-percent-active");
        percent_label.add_css_class("progress-percent-idle");
    }

    cancel_btn.set_visible(view.show_cancel);
    reveal_btn.set_visible(view.show_reveal);
    meta_label.set_label(&view.meta_line);

    let animations_enabled = Settings::default()
        .map(|s| s.is_gtk_enable_animations())
        .unwrap_or(true);

    if view.progress_pulse && animations_enabled {
        pulsing.set(true);
        if !pulse_timer_running.get() {
            pulse_timer_running.set(true);
            let bar = progress_bar.clone();
            let pulsing_flag = Rc::clone(pulsing);
            let timer_flag = Rc::clone(pulse_timer_running);
            glib::timeout_add_local(Duration::from_millis(120), move || {
                if pulsing_flag.get() {
                    bar.pulse();
                    glib::ControlFlow::Continue
                } else {
                    timer_flag.set(false);
                    glib::ControlFlow::Break
                }
            });
        }
    } else {
        pulsing.set(false);
        let fraction = if view.progress_pulse {
            // Reduced-motion fallback: static indeterminate indicator without pulse animation.
            0.25
        } else {
            view.progress_fraction.unwrap_or(0.0)
        };
        progress_bar.set_fraction(fraction);
    }

    if let Some(summary) = view.error_summary.as_deref() {
        error_summary_label.set_label(summary);
        if let Some(hint) = view.error_hint.as_deref().filter(|s| !s.trim().is_empty()) {
            error_hint_label.set_label(hint);
            error_hint_label.set_visible(true);
        } else {
            error_hint_label.set_visible(false);
        }
        retry_btn.set_visible(view.retry_job_id.is_some());
        error_box.set_visible(true);
    } else {
        error_box.set_visible(false);
    }
}
