//! Native desktop notifications via `gio::Notification` (XDG Notification Portal).

use downloader_core::{JobSnapshot, JobState};
use gtk::prelude::*;
use gtk::{gio, Application, ApplicationWindow};

/// Send a native desktop notification on download completion or failure when the window is not
/// actively focused.
pub fn notify_job_finished(app: &Application, window: &ApplicationWindow, job: &JobSnapshot) {
    if window.is_active() {
        return;
    }

    let label = job
        .title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&job.url);

    let (title, body) = match job.state {
        // A collection with nothing new.
        JobState::Completed if job.output_files.is_empty() => {
            ("Download Complete", job.status_message.clone())
        }
        JobState::Completed => (
            "Download Complete",
            format!("Saved {label} ({})", job.format_summary),
        ),
        JobState::Failed => {
            let reason = job.error.as_deref().unwrap_or("Download failed.");
            ("Download Failed", format!("{label}: {reason}"))
        }
        _ => return,
    };

    let notification = gio::Notification::new(title);
    notification.set_body(Some(&body));
    app.send_notification(Some(&format!("ud-job-{}", job.id)), &notification);
}
