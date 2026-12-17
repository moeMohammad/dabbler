//! Minimal Transfer Status controller: calm single-line Idle state when resting; title + quiet
//! contextual action, refined `28pt` tabular percentage + phase text, flat `4px` solid progress
//! bar, one plain typographic metadata line, and flat error recovery notice (`Retry` + 1-click
//! `Use Firefox Cookies & Retry`) when active/terminal.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use downloader_core::JobState;
use gtk::prelude::*;
use gtk::{
    glib, AccessibleAnnouncementPriority, Builder, Button, Label, ProgressBar, Settings, Stack,
};

use crate::platform::file_manager::reveal_in_file_manager;
use crate::state::model::StatusCardView;
use crate::state::store::DownloaderStore;

pub struct StatusCardController;

struct StatusWidgets {
    mode_stack: Stack,
    idle_dest_label: Label,
    job_title_label: Label,
    phase_label: Label,
    reveal_btn: Button,
    header_retry_btn: Button,
    cancel_btn: Button,
    percent_label: Label,
    progress_bar: ProgressBar,
    meta_label: Label,
    error_box: gtk::Box,
    error_summary_label: Label,
    error_hint_label: Label,
    firefox_retry_btn: Button,
    retry_btn: Button,
}

impl StatusCardController {
    pub fn new(
        builder: &Builder,
        window: &gtk::ApplicationWindow,
        store: Rc<DownloaderStore>,
    ) -> Rc<Self> {
        let widgets = StatusWidgets {
            mode_stack: builder
                .object("status_mode_stack")
                .expect("window.ui missing `status_mode_stack`"),
            idle_dest_label: builder
                .object("status_idle_dest_label")
                .expect("window.ui missing `status_idle_dest_label`"),
            job_title_label: builder
                .object("status_job_title_label")
                .expect("window.ui missing `status_job_title_label`"),
            phase_label: builder
                .object("status_phase_label")
                .expect("window.ui missing `status_phase_label`"),
            reveal_btn: builder
                .object("status_reveal_btn")
                .expect("window.ui missing `status_reveal_btn`"),
            header_retry_btn: builder
                .object("status_header_retry_btn")
                .expect("window.ui missing `status_header_retry_btn`"),
            cancel_btn: builder
                .object("status_cancel_btn")
                .expect("window.ui missing `status_cancel_btn`"),
            percent_label: builder
                .object("status_percent_label")
                .expect("window.ui missing `status_percent_label`"),
            progress_bar: builder
                .object("status_progress_bar")
                .expect("window.ui missing `status_progress_bar`"),
            meta_label: builder
                .object("status_meta_label")
                .expect("window.ui missing `status_meta_label`"),
            error_box: builder
                .object("status_error_box")
                .expect("window.ui missing `status_error_box`"),
            error_summary_label: builder
                .object("status_error_summary_label")
                .expect("window.ui missing `status_error_summary_label`"),
            error_hint_label: builder
                .object("status_error_hint_label")
                .expect("window.ui missing `status_error_hint_label`"),
            firefox_retry_btn: builder
                .object("status_firefox_retry_btn")
                .expect("window.ui missing `status_firefox_retry_btn`"),
            retry_btn: builder
                .object("status_retry_btn")
                .expect("window.ui missing `status_retry_btn`"),
        };

        let active_job_id: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let retry_job_id: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
        let reveal_target: Rc<RefCell<(Option<String>, Option<String>)>> =
            Rc::new(RefCell::new((None, None)));
        let pulsing = Rc::new(Cell::new(false));
        let pulse_timer_running = Rc::new(Cell::new(false));
        let last_announced: Rc<RefCell<Option<(String, JobState)>>> = Rc::new(RefCell::new(None));

        // Cancel action.
        {
            let store = Rc::clone(&store);
            let active_job_id = Rc::clone(&active_job_id);
            widgets.cancel_btn.connect_clicked(move |_| {
                if let Some(id) = active_job_id.borrow().clone() {
                    store.cancel_job(&id);
                }
            });
        }

        // Reveal in Files action.
        {
            let window = window.clone();
            let reveal_target = Rc::clone(&reveal_target);
            widgets.reveal_btn.connect_clicked(move |_| {
                let (file, dir) = reveal_target.borrow().clone();
                let dir_str = dir.unwrap_or_default();
                reveal_in_file_manager(
                    Some(window.clone().upcast()),
                    file.as_deref().map(Path::new),
                    Path::new(&dir_str),
                );
            });
        }

        // Header Retry action.
        {
            let store = Rc::clone(&store);
            let retry_job_id = Rc::clone(&retry_job_id);
            widgets.header_retry_btn.connect_clicked(move |_| {
                if let Some(id) = retry_job_id.borrow().clone() {
                    store.retry_job(&id);
                }
            });
        }

        // Error notice Retry action.
        {
            let store = Rc::clone(&store);
            let retry_job_id = Rc::clone(&retry_job_id);
            widgets.retry_btn.connect_clicked(move |_| {
                if let Some(id) = retry_job_id.borrow().clone() {
                    store.retry_job(&id);
                }
            });
        }

        // 1-click "Use Firefox Cookies & Retry" recovery action.
        {
            let store = Rc::clone(&store);
            let retry_job_id = Rc::clone(&retry_job_id);
            widgets.firefox_retry_btn.connect_clicked(move |_| {
                if let Some(id) = retry_job_id.borrow().clone() {
                    store.switch_to_firefox_cookies_and_retry(&id);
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
                &widgets,
                &pulsing,
                &pulse_timer_running,
                &last_announced,
            );
        });

        Rc::new(Self)
    }
}

fn apply_status_card_view(
    view: &StatusCardView,
    widgets: &StatusWidgets,
    pulsing: &Rc<Cell<bool>>,
    pulse_timer_running: &Rc<Cell<bool>>,
    last_announced: &Rc<RefCell<Option<(String, JobState)>>>,
) {
    let animations_enabled = Settings::default()
        .map(|s| s.is_gtk_enable_animations())
        .unwrap_or(true);
    widgets
        .mode_stack
        .set_transition_duration(if animations_enabled { 150 } else { 0 });

    if view.is_idle {
        pulsing.set(false);
        widgets.mode_stack.set_visible_child_name("idle");
        widgets.idle_dest_label.set_label(&view.meta_line);
        widgets
            .idle_dest_label
            .set_tooltip_text(Some(&view.meta_line));
        return;
    }

    widgets.mode_stack.set_visible_child_name("active");

    widgets.job_title_label.set_label(&view.job_title);
    widgets
        .job_title_label
        .set_tooltip_text(Some(&view.job_title));
    widgets.phase_label.set_label(&view.phase_label);

    widgets.cancel_btn.set_visible(view.show_cancel);
    widgets.reveal_btn.set_visible(view.show_reveal);
    widgets.header_retry_btn.set_visible(view.show_header_retry);

    widgets.percent_label.set_label(&view.percent_text);
    if view.percent_is_active {
        widgets
            .percent_label
            .remove_css_class("progress-percent-idle");
        widgets
            .percent_label
            .add_css_class("progress-percent-active");
    } else {
        widgets
            .percent_label
            .remove_css_class("progress-percent-active");
        widgets.percent_label.add_css_class("progress-percent-idle");
    }

    for class_name in [
        "progress-active",
        "progress-success",
        "progress-error",
        "progress-muted",
    ] {
        widgets.progress_bar.remove_css_class(class_name);
    }
    widgets.progress_bar.add_css_class(view.progress_css_class);

    if view.progress_pulse && animations_enabled {
        pulsing.set(true);
        if !pulse_timer_running.get() {
            pulse_timer_running.set(true);
            let bar = widgets.progress_bar.clone();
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
        widgets.progress_bar.set_fraction(fraction);
    }

    widgets.meta_label.set_label(&view.meta_line);
    widgets.meta_label.set_tooltip_text(Some(&view.meta_line));

    if let Some(summary) = view.error_summary.as_deref() {
        widgets.error_summary_label.set_label(summary);
        if let Some(hint) = view.error_hint.as_deref().filter(|s| !s.trim().is_empty()) {
            widgets.error_hint_label.set_label(hint);
            widgets.error_hint_label.set_visible(true);
        } else {
            widgets.error_hint_label.set_visible(false);
        }
        widgets.retry_btn.set_visible(view.retry_job_id.is_some());
        widgets
            .firefox_retry_btn
            .set_visible(view.show_firefox_cookie_retry);
        widgets.error_box.set_visible(true);
    } else {
        widgets.error_box.set_visible(false);
    }

    // Screen-reader announcements for terminal states.
    if let (Some(job_id), Some(state)) = (&view.active_job_id, view.job_state) {
        if matches!(state, JobState::Completed | JobState::Failed) {
            let key = (job_id.clone(), state);
            let mut prev = last_announced.borrow_mut();
            if prev.as_ref() != Some(&key) {
                *prev = Some(key);
                match state {
                    JobState::Completed => {
                        let msg = format!("Download complete: {}", view.job_title);
                        widgets
                            .phase_label
                            .announce(&msg, AccessibleAnnouncementPriority::Medium);
                    }
                    JobState::Failed => {
                        let reason = view.error_summary.as_deref().unwrap_or("Download failed.");
                        let msg = format!("Download failed: {reason}");
                        widgets
                            .phase_label
                            .announce(&msg, AccessibleAnnouncementPriority::High);
                    }
                    _ => {}
                }
            }
        }
    }
}
