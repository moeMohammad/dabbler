pub mod state;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch, Notify};
use uuid::Uuid;

use crate::engine::progress::ProgressUpdate;
use crate::engine::{DownloadEngine, DownloadOutcome, EngineCallbacks, ExecutionContext};
use crate::error::CoreError;
use crate::history::HistoryStore;
use crate::models::{
    CookieSource, DownloadRequest, DownloaderEvent, JobSnapshot, JobState,
    MAX_CONCURRENT_DOWNLOADS, MIN_CONCURRENT_DOWNLOADS,
};
use crate::queue::state::JobRecord;

struct QueueInner {
    jobs: Vec<JobRecord>,
    active_count: usize,
    max_concurrent: usize,
    shutting_down: bool,
}

/// Thread-safe FIFO job queue supporting configurable concurrency (`1..=3`, default `1`),
/// instant cancellation, retries, and lock-free push event delivery.
pub struct QueueManager {
    inner: Mutex<QueueInner>,
    engine: Arc<DownloadEngine>,
    history: Arc<HistoryStore>,
    event_tx: mpsc::UnboundedSender<DownloaderEvent>,
    idle_notify: Arc<Notify>,
}

impl QueueManager {
    pub fn new(
        max_concurrent: u8,
        engine: Arc<DownloadEngine>,
        history: Arc<HistoryStore>,
        event_tx: mpsc::UnboundedSender<DownloaderEvent>,
    ) -> Arc<Self> {
        let bounded = max_concurrent.clamp(MIN_CONCURRENT_DOWNLOADS, MAX_CONCURRENT_DOWNLOADS);
        Arc::new(Self {
            inner: Mutex::new(QueueInner {
                jobs: Vec::new(),
                active_count: 0,
                max_concurrent: bounded as usize,
                shutting_down: false,
            }),
            engine,
            history,
            event_tx,
            idle_notify: Arc::new(Notify::new()),
        })
    }

    pub fn enqueue(
        self: &Arc<Self>,
        request: DownloadRequest,
        output_dir: PathBuf,
        cookie_source: Option<CookieSource>,
        rt_handle: &Handle,
    ) -> JobSnapshot {
        let id = Uuid::new_v4().to_string();
        let record = JobRecord::new(id, request, output_dir, cookie_source);
        let snapshot = record.snapshot();

        let all_snapshots = {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            inner.jobs.push(record);
            inner
                .jobs
                .iter()
                .map(JobRecord::snapshot)
                .collect::<Vec<_>>()
        };

        self.emit(DownloaderEvent::JobUpdated {
            job: snapshot.clone(),
        });
        self.emit(DownloaderEvent::QueueChanged {
            jobs: all_snapshots,
        });

        self.schedule_next(rt_handle);
        snapshot
    }

    pub fn list_jobs(&self) -> Vec<JobSnapshot> {
        let inner = self.inner.lock().expect("queue lock poisoned");
        inner.jobs.iter().map(JobRecord::snapshot).collect()
    }

    pub fn get_job(&self, job_id: &str) -> Option<JobSnapshot> {
        let inner = self.inner.lock().expect("queue lock poisoned");
        inner
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .map(JobRecord::snapshot)
    }

    pub fn has_active_downloads(&self) -> bool {
        let inner = self.inner.lock().expect("queue lock poisoned");
        inner.active_count > 0 || inner.jobs.iter().any(|j| j.state.is_active())
    }

    pub fn set_max_concurrent(self: &Arc<Self>, max_concurrent: u8, rt_handle: &Handle) {
        let bounded =
            max_concurrent.clamp(MIN_CONCURRENT_DOWNLOADS, MAX_CONCURRENT_DOWNLOADS) as usize;
        {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            inner.max_concurrent = bounded;
        }
        self.schedule_next(rt_handle);
    }

    pub fn cancel_job(&self, job_id: &str) -> Result<(), CoreError> {
        let mut immediate_cancel: Option<(
            JobSnapshot,
            Vec<JobSnapshot>,
            crate::models::HistoryEntry,
        )> = None;
        let mut active_cancel_tx: Option<watch::Sender<bool>> = None;

        {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            let Some(job) = inner.jobs.iter_mut().find(|j| j.id == job_id) else {
                return Err(CoreError::JobNotFound(format!("Job '{job_id}' not found.")));
            };

            match job.state {
                JobState::Queued => {
                    job.state = JobState::Cancelled;
                    job.status_message = "Cancelled".to_string();
                    job.logs.push("Download cancelled before starting.");
                    let snap = job.snapshot();
                    let entry = job.to_history_entry();
                    let all = inner.jobs.iter().map(JobRecord::snapshot).collect();
                    immediate_cancel = Some((snap, all, entry));
                }
                JobState::Preparing | JobState::Downloading | JobState::Processing => {
                    active_cancel_tx = job.cancel_tx.clone();
                }
                JobState::Completed | JobState::Failed | JobState::Cancelled => {
                    // Already terminal; idempotent no-op.
                }
            }
        }

        if let Some(tx) = active_cancel_tx {
            let _ = tx.send(true);
        }

        if let Some((snap, all, history_entry)) = immediate_cancel {
            if self.history.insert(&history_entry).is_ok() {
                self.emit(DownloaderEvent::HistoryChanged);
            }
            self.emit(DownloaderEvent::JobUpdated { job: snap });
            self.emit(DownloaderEvent::QueueChanged { jobs: all });
        }

        Ok(())
    }

    /// Re-queue a `Failed` or `Cancelled` job (moving it to the tail of the FIFO queue).
    pub fn retry_job(
        self: &Arc<Self>,
        job_id: &str,
        output_dir: PathBuf,
        cookie_source: Option<CookieSource>,
        rt_handle: &Handle,
    ) -> Result<JobSnapshot, CoreError> {
        let (snapshot, all_snapshots) = {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            let Some(idx) = inner.jobs.iter().position(|j| j.id == job_id) else {
                return Err(CoreError::JobNotFound(format!("Job '{job_id}' not found.")));
            };

            let state = inner.jobs[idx].state;
            if !matches!(state, JobState::Failed | JobState::Cancelled) {
                return Err(CoreError::InvalidOptions(format!(
                    "Only failed or cancelled jobs can be retried (current state: {state:?})."
                )));
            }

            let mut job = inner.jobs.remove(idx);
            job.reset_for_retry(output_dir, cookie_source);
            let snap = job.snapshot();
            inner.jobs.push(job);
            let all = inner
                .jobs
                .iter()
                .map(JobRecord::snapshot)
                .collect::<Vec<_>>();
            (snap, all)
        };

        self.emit(DownloaderEvent::JobUpdated {
            job: snapshot.clone(),
        });
        self.emit(DownloaderEvent::QueueChanged {
            jobs: all_snapshots,
        });

        self.schedule_next(rt_handle);
        Ok(snapshot)
    }

    pub fn job_request(&self, job_id: &str) -> Result<DownloadRequest, CoreError> {
        let inner = self.inner.lock().expect("queue lock poisoned");
        inner
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .map(|j| j.request.clone())
            .ok_or_else(|| CoreError::JobNotFound(format!("Job '{job_id}' not found.")))
    }

    pub fn remove_job(&self, job_id: &str) -> Result<(), CoreError> {
        let all_snapshots = {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            let Some(idx) = inner.jobs.iter().position(|j| j.id == job_id) else {
                return Err(CoreError::JobNotFound(format!("Job '{job_id}' not found.")));
            };
            if !inner.jobs[idx].state.is_terminal() {
                return Err(CoreError::InvalidOptions(
                    "Cancel the download before removing it from the queue.".to_string(),
                ));
            }
            inner.jobs.remove(idx);
            inner
                .jobs
                .iter()
                .map(JobRecord::snapshot)
                .collect::<Vec<_>>()
        };

        self.emit(DownloaderEvent::QueueChanged {
            jobs: all_snapshots,
        });
        Ok(())
    }

    pub fn clear_finished_jobs(&self) {
        let all_snapshots = {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            let before = inner.jobs.len();
            inner.jobs.retain(|j| !j.state.is_terminal());
            if inner.jobs.len() == before {
                return;
            }
            inner
                .jobs
                .iter()
                .map(JobRecord::snapshot)
                .collect::<Vec<_>>()
        };

        self.emit(DownloaderEvent::QueueChanged {
            jobs: all_snapshots,
        });
    }

    /// Cancel all queued and active downloads and prevent new jobs from starting.
    pub fn cancel_all_for_shutdown(&self) {
        let mut cancel_senders = Vec::new();
        {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            inner.shutting_down = true;
            for job in &mut inner.jobs {
                match job.state {
                    JobState::Queued => {
                        job.state = JobState::Cancelled;
                        job.status_message = "Cancelled".to_string();
                    }
                    JobState::Preparing | JobState::Downloading | JobState::Processing => {
                        if let Some(tx) = &job.cancel_tx {
                            cancel_senders.push(tx.clone());
                        }
                    }
                    _ => {}
                }
            }
        }

        for tx in cancel_senders {
            let _ = tx.send(true);
        }
    }

    /// Wait up to `timeout` for all running download workers to exit and run RAII cleanup.
    pub async fn wait_until_idle(&self, timeout: Duration) {
        let _ = tokio::time::timeout(timeout, async {
            loop {
                let notified = self.idle_notify.notified();
                {
                    let inner = self.inner.lock().expect("queue lock poisoned");
                    if inner.active_count == 0 {
                        return;
                    }
                }
                notified.await;
            }
        })
        .await;
    }

    fn schedule_next(self: &Arc<Self>, rt_handle: &Handle) {
        let mut to_spawn: Vec<(ExecutionContext, watch::Receiver<bool>, JobSnapshot)> = Vec::new();
        let mut queue_snapshot: Option<Vec<JobSnapshot>> = None;

        {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            if inner.shutting_down {
                return;
            }

            while inner.active_count < inner.max_concurrent {
                let Some(next_job) = inner
                    .jobs
                    .iter_mut()
                    .find(|job| job.state == JobState::Queued)
                else {
                    break;
                };

                let (cancel_tx, cancel_rx) = watch::channel(false);
                next_job.state = JobState::Preparing;
                next_job.status_message =
                    format!("Preparing {} download...", next_job.request.target.as_str());
                next_job.cancel_tx = Some(cancel_tx);

                let ctx = ExecutionContext {
                    job_id: next_job.id.clone(),
                    request: next_job.request.clone(),
                    output_dir: next_job.output_dir.clone(),
                    cookie_source: next_job.cookie_source.clone(),
                };
                let snap = next_job.snapshot();

                inner.active_count += 1;
                to_spawn.push((ctx, cancel_rx, snap));
            }

            if !to_spawn.is_empty() {
                queue_snapshot = Some(inner.jobs.iter().map(JobRecord::snapshot).collect());
            }
        }

        if let Some(jobs) = queue_snapshot {
            for (_, _, snap) in &to_spawn {
                self.emit(DownloaderEvent::JobUpdated { job: snap.clone() });
            }
            self.emit(DownloaderEvent::QueueChanged { jobs });
        }

        for (ctx, cancel_rx, _) in to_spawn {
            let queue = Arc::clone(self);
            let handle = rt_handle.clone();
            rt_handle.spawn(async move {
                queue.run_job(ctx, cancel_rx, handle).await;
            });
        }
    }

    async fn run_job(
        self: Arc<Self>,
        ctx: ExecutionContext,
        cancel_rx: watch::Receiver<bool>,
        rt_handle: Handle,
    ) {
        let job_id = ctx.job_id.clone();
        let callbacks = QueueEngineCallbacks {
            queue: Arc::clone(&self),
            job_id: job_id.clone(),
        };

        let outcome = self.engine.execute(ctx, &callbacks, cancel_rx).await;

        let (final_snapshot, all_snapshots, history_entry) = {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            inner.active_count = inner.active_count.saturating_sub(1);
            let is_now_idle = inner.active_count == 0;

            let updated = if let Some(job) = inner.jobs.iter_mut().find(|j| j.id == job_id) {
                job.cancel_tx = None;
                match outcome {
                    DownloadOutcome::Completed {
                        output_files,
                        primary_title,
                    } => {
                        job.state = JobState::Completed;
                        job.status_message = "Download completed successfully.".to_string();
                        job.percent = Some(100.0);
                        job.speed = None;
                        job.eta = None;
                        job.output_files = output_files;
                        if primary_title.is_some() {
                            job.title = primary_title;
                        }
                        job.error = None;
                        job.error_hint = None;
                    }
                    DownloadOutcome::Failed {
                        error,
                        hint,
                        output_files,
                        primary_title,
                    } => {
                        job.state = JobState::Failed;
                        job.status_message = format!("Download failed: {error}");
                        job.output_files = output_files;
                        if primary_title.is_some() {
                            job.title = primary_title;
                        }
                        job.error = Some(error);
                        job.error_hint = hint;
                    }
                    DownloadOutcome::Cancelled {
                        output_files,
                        primary_title,
                    } => {
                        job.state = JobState::Cancelled;
                        job.status_message = "Cancelled".to_string();
                        job.speed = None;
                        job.eta = None;
                        job.output_files = output_files;
                        if primary_title.is_some() {
                            job.title = primary_title;
                        }
                    }
                }
                let snap = job.snapshot();
                let entry = job.to_history_entry();
                Some((snap, entry))
            } else {
                None
            };

            let all = inner
                .jobs
                .iter()
                .map(JobRecord::snapshot)
                .collect::<Vec<_>>();
            if is_now_idle {
                self.idle_notify.notify_waiters();
            }

            match updated {
                Some((snap, entry)) => (Some(snap), all, Some(entry)),
                None => (None, all, None),
            }
        };

        if let Some(entry) = history_entry {
            if self.history.insert(&entry).is_ok() {
                self.emit(DownloaderEvent::HistoryChanged);
            }
        }
        if let Some(snap) = final_snapshot {
            self.emit(DownloaderEvent::JobUpdated { job: snap });
        }
        self.emit(DownloaderEvent::QueueChanged {
            jobs: all_snapshots,
        });

        self.schedule_next(&rt_handle);
    }

    fn emit(&self, event: DownloaderEvent) {
        let _ = self.event_tx.send(event);
    }
}

struct QueueEngineCallbacks {
    queue: Arc<QueueManager>,
    job_id: String,
}

impl EngineCallbacks for QueueEngineCallbacks {
    fn on_log(&self, line: String) {
        let clean = {
            let mut inner = self.queue.inner.lock().expect("queue lock poisoned");
            inner
                .jobs
                .iter_mut()
                .find(|j| j.id == self.job_id)
                .map(|j| j.logs.push(&line))
        };
        if let Some(clean_line) = clean {
            self.queue.emit(DownloaderEvent::JobLogAppended {
                job_id: self.job_id.clone(),
                line: clean_line,
            });
        }
    }

    fn on_state_change(&self, state: JobState, status_message: String) {
        let snap = {
            let mut inner = self.queue.inner.lock().expect("queue lock poisoned");
            inner
                .jobs
                .iter_mut()
                .find(|j| j.id == self.job_id)
                .map(|j| {
                    j.state = state;
                    j.status_message = status_message;
                    j.snapshot()
                })
        };
        if let Some(job) = snap {
            self.queue.emit(DownloaderEvent::JobUpdated { job });
        }
    }

    fn on_progress(&self, update: ProgressUpdate, status_message: String) {
        let snap = {
            let mut inner = self.queue.inner.lock().expect("queue lock poisoned");
            inner
                .jobs
                .iter_mut()
                .find(|j| j.id == self.job_id)
                .map(|j| {
                    j.state = JobState::Downloading;
                    j.status_message = status_message;
                    if update.percent.is_some() {
                        j.percent = update.percent;
                    }
                    if update.total.is_some() {
                        j.total_size = update.total;
                    }
                    if update.speed.is_some() {
                        j.speed = update.speed;
                    }
                    if update.eta.is_some() {
                        j.eta = update.eta;
                    }
                    if update.playlist_index.is_some() {
                        j.playlist_index = update.playlist_index;
                    }
                    if update.playlist_count.is_some() {
                        j.playlist_count = update.playlist_count;
                    }
                    j.snapshot()
                })
        };
        if let Some(job) = snap {
            self.queue.emit(DownloaderEvent::JobUpdated { job });
        }
    }

    fn on_file_committed(&self, final_path: PathBuf, title_hint: String) {
        let final_str = final_path.to_string_lossy().into_owned();
        let snap = {
            let mut inner = self.queue.inner.lock().expect("queue lock poisoned");
            inner
                .jobs
                .iter_mut()
                .find(|j| j.id == self.job_id)
                .map(|j| {
                    if j.title.is_none() {
                        j.title = Some(title_hint);
                    }
                    j.output_files.push(final_str.clone());
                    j.snapshot()
                })
        };
        self.queue.emit(DownloaderEvent::FileCommitted {
            job_id: self.job_id.clone(),
            final_path: final_str,
        });
        if let Some(job) = snap {
            self.queue.emit(DownloaderEvent::JobUpdated { job });
        }
    }
}
