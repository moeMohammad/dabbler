use downloader_core::{self as core, EventListener};

use crate::types::{AppSettingsDto, AppUpdateState, JobSnapshot, SidecarStatusDto};

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum DownloaderEvent {
    JobUpdated { job: JobSnapshot },
    JobLogAppended { job_id: String, line: String },
    FileCommitted { job_id: String, final_path: String },
    QueueChanged { jobs: Vec<JobSnapshot> },
    SidecarStatusChanged { status: SidecarStatusDto },
    SettingsChanged { settings: AppSettingsDto },
    HistoryChanged,
    AppUpdateStateChanged { state: AppUpdateState },
}

impl From<core::DownloaderEvent> for DownloaderEvent {
    fn from(event: core::DownloaderEvent) -> Self {
        match event {
            core::DownloaderEvent::JobUpdated { job } => Self::JobUpdated { job: job.into() },
            core::DownloaderEvent::JobLogAppended { job_id, line } => {
                Self::JobLogAppended { job_id, line }
            }
            core::DownloaderEvent::FileCommitted { job_id, final_path } => {
                Self::FileCommitted { job_id, final_path }
            }
            core::DownloaderEvent::QueueChanged { jobs } => Self::QueueChanged {
                jobs: jobs.into_iter().map(Into::into).collect(),
            },
            core::DownloaderEvent::SidecarStatusChanged { status } => Self::SidecarStatusChanged {
                status: status.into(),
            },
            core::DownloaderEvent::SettingsChanged { settings } => Self::SettingsChanged {
                settings: settings.into(),
            },
            core::DownloaderEvent::HistoryChanged => Self::HistoryChanged,
            core::DownloaderEvent::AppUpdateStateChanged { state } => Self::AppUpdateStateChanged {
                state: state.into(),
            },
        }
    }
}

#[uniffi::export(callback_interface)]
pub trait DownloaderEventListener: Send + Sync {
    fn on_event(&self, event: DownloaderEvent);
}

pub(crate) struct CoreEventListenerAdapter {
    inner: Box<dyn DownloaderEventListener>,
}

impl CoreEventListenerAdapter {
    pub(crate) fn new(inner: Box<dyn DownloaderEventListener>) -> Self {
        Self { inner }
    }
}

impl EventListener for CoreEventListenerAdapter {
    fn on_event(&self, event: core::DownloaderEvent) {
        self.inner.on_event(event.into());
    }
}
