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
    CookieSource, DownloadRequest, DownloaderEvent, HistoryEntry, JobSnapshot, JobState,
};
use crate::queue::state::JobRecord;

struct QueueInner {
    jobs: Vec<JobRecord>,
    active_count: usize,
    max_concurrent: usize,
    shutting_down: bool,
}

impl QueueInner {
    fn snapshots(&self) -> Vec<JobSnapshot> {
        self.jobs.iter().map(JobRecord::snapshot).collect()
    }
}

/// Thread-safe FIFO job queue supporting configurable concurrency (`1..=3`, default `1`),
/// instant cancellation, retries, and lock-free push event delivery.
pub struct QueueManager {
    inner: Mutex<QueueInner>,
    engine: Arc<DownloadEngine>,
    history: Arc<HistoryStore>,
    event_tx: mpsc::UnboundedSender<DownloaderEvent>,
    idle_notify: Notify,
}

impl QueueManager {
    pub fn new(
        max_concurrent: u8,
        engine: Arc<DownloadEngine>,
        history: Arc<HistoryStore>,
        event_tx: mpsc::UnboundedSender<DownloaderEvent>,
    ) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(QueueInner {
                jobs: Vec::new(),
                active_count: 0,
                max_concurrent: max_concurrent as usize,
                shutting_down: false,
            }),
            engine,
            history,
            event_tx,
            idle_notify: Notify::new(),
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

        {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            inner.jobs.push(record);
            self.emit_changes(&inner, [snapshot.clone()]);
        }

        self.schedule_next(rt_handle);
        snapshot
    }

    pub fn list_jobs(&self) -> Vec<JobSnapshot> {
        let inner = self.inner.lock().expect("queue lock poisoned");
        inner.snapshots()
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
        inner.jobs.iter().any(|j| j.state.is_active())
    }

    pub fn set_max_concurrent(self: &Arc<Self>, max_concurrent: u8, rt_handle: &Handle) {
        {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            inner.max_concurrent = max_concurrent as usize;
        }
        self.schedule_next(rt_handle);
    }

    pub fn cancel_job(&self, job_id: &str) -> Result<(), CoreError> {
        let unstarted = {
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
                    self.emit_changes(&inner, [snap]);
                    Some(entry)
                }
                JobState::Preparing | JobState::Downloading | JobState::Processing => {
                    if let Some(tx) = &job.cancel_tx {
                        let _ = tx.send(true);
                    }
                    None
                }
                // Already terminal; idempotent no-op.
                JobState::Completed | JobState::Failed | JobState::Cancelled => None,
            }
        };

        if let Some(entry) = unstarted {
            self.record_history(&entry);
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
        let snapshot = {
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

            let old = inner.jobs.remove(idx);
            let job = JobRecord::new(old.id, old.request, output_dir, cookie_source);
            let snap = job.snapshot();
            inner.jobs.push(job);
            self.emit_changes(&inner, [snap.clone()]);
            snap
        };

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

    /// Remove a finished job together with its history entry, so its row disappears at once.
    pub fn remove_job(&self, job_id: &str) -> Result<(), CoreError> {
        {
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
            self.emit_changes(&inner, []);
        }

        if self.history.delete(job_id)? {
            self.emit(DownloaderEvent::HistoryChanged);
        }
        Ok(())
    }

    pub fn clear_finished_jobs(&self) {
        let mut inner = self.inner.lock().expect("queue lock poisoned");
        let before = inner.jobs.len();
        inner.jobs.retain(|j| !j.state.is_terminal());
        if inner.jobs.len() != before {
            self.emit_changes(&inner, []);
        }
    }

    /// Cancel all queued and active downloads and prevent new jobs from starting.
    /// Queued jobs go to history, so their links survive the quit.
    pub fn cancel_all_for_shutdown(&self) {
        let mut cancel_senders = Vec::new();
        let mut unstarted = Vec::new();
        {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            inner.shutting_down = true;
            for job in &mut inner.jobs {
                match job.state {
                    JobState::Queued => {
                        job.state = JobState::Cancelled;
                        job.status_message = "Cancelled".to_string();
                        unstarted.push(job.to_history_entry());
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
        for entry in unstarted {
            let _ = self.history.insert(&entry);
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
        let mut to_spawn: Vec<(ExecutionContext, watch::Receiver<bool>)> = Vec::new();
        let mut started = Vec::new();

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
                started.push(next_job.snapshot());

                inner.active_count += 1;
                to_spawn.push((ctx, cancel_rx));
            }

            if !started.is_empty() {
                self.emit_changes(&inner, started);
            }
        }

        for (ctx, cancel_rx) in to_spawn {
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

        let history_entry = {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            let updated = if let Some(job) = inner.jobs.iter_mut().find(|j| j.id == job_id) {
                job.cancel_tx = None;
                job.speed = None;
                job.eta = None;
                match outcome {
                    DownloadOutcome::Completed {
                        primary_title,
                        status_message,
                    } => {
                        job.state = JobState::Completed;
                        job.status_message = status_message;
                        job.percent = Some(100.0);
                        if primary_title.is_some() {
                            job.title = primary_title;
                        }
                        job.error = None;
                        job.error_hint = None;
                    }
                    DownloadOutcome::Failed {
                        error,
                        hint,
                        primary_title,
                    } => {
                        job.state = JobState::Failed;
                        job.status_message = format!("Download failed: {error}");
                        if primary_title.is_some() {
                            job.title = primary_title;
                        }
                        job.error = Some(error);
                        job.error_hint = hint;
                    }
                    DownloadOutcome::Cancelled { primary_title } => {
                        job.state = JobState::Cancelled;
                        job.status_message = "Cancelled".to_string();
                        if primary_title.is_some() {
                            job.title = primary_title;
                        }
                    }
                }
                Some((job.snapshot(), job.to_history_entry()))
            } else {
                None
            };
            let (snapshot, entry) = updated.unzip();
            self.emit_changes(&inner, snapshot);
            entry
        };

        if let Some(entry) = history_entry {
            self.record_history(&entry);
        }

        {
            let mut inner = self.inner.lock().expect("queue lock poisoned");
            inner.active_count = inner.active_count.saturating_sub(1);
            if inner.active_count == 0 {
                self.idle_notify.notify_waiters();
            }
        }

        self.schedule_next(&rt_handle);
    }

    fn record_history(&self, entry: &HistoryEntry) {
        match self.history.insert(entry) {
            Ok(()) => self.emit(DownloaderEvent::HistoryChanged),
            Err(err) => self.append_log(&entry.id, &format!("Not added to history: {err}")),
        }
    }

    pub fn append_log(&self, job_id: &str, line: &str) {
        let mut inner = self.inner.lock().expect("queue lock poisoned");
        if let Some(job) = inner.jobs.iter_mut().find(|j| j.id == job_id) {
            let line = job.logs.push(line);
            self.emit(DownloaderEvent::JobLogAppended {
                job_id: job_id.to_string(),
                line,
            });
        }
    }

    /// Announce changed jobs and the new list. Taking `inner` means the caller still holds the
    /// lock, so events go out in the order the changes were made.
    fn emit_changes(&self, inner: &QueueInner, changed: impl IntoIterator<Item = JobSnapshot>) {
        for job in changed {
            self.emit(DownloaderEvent::JobUpdated { job });
        }
        self.emit(DownloaderEvent::QueueChanged {
            jobs: inner.snapshots(),
        });
    }

    fn emit(&self, event: DownloaderEvent) {
        let _ = self.event_tx.send(event);
    }
}

struct QueueEngineCallbacks {
    queue: Arc<QueueManager>,
    job_id: String,
}

impl QueueEngineCallbacks {
    fn update_job(&self, update: impl FnOnce(&mut JobRecord)) {
        let mut inner = self.queue.inner.lock().expect("queue lock poisoned");
        if let Some(job) = inner.jobs.iter_mut().find(|j| j.id == self.job_id) {
            update(job);
            self.queue.emit(DownloaderEvent::JobUpdated {
                job: job.snapshot(),
            });
        }
    }
}

impl EngineCallbacks for QueueEngineCallbacks {
    fn on_log(&self, line: String) {
        self.queue.append_log(&self.job_id, &line);
    }

    fn on_item_start(&self, title: Option<String>, index: Option<u32>, count: Option<u32>) {
        self.update_job(|j| {
            j.title = title;
            j.playlist_index = index;
            j.playlist_count = count;
            j.state = JobState::Preparing;
            j.status_message = "Preparing…".into();
            j.percent = None;
            j.total_size = None;
            j.speed = None;
            j.eta = None;
        });
    }

    fn on_state_change(&self, state: JobState, status_message: String) {
        self.update_job(|j| {
            j.state = state;
            j.status_message = status_message;
        });
    }

    fn on_progress(&self, update: ProgressUpdate, status_message: String) {
        self.update_job(|j| {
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
        });
    }

    fn on_file_committed(&self, final_path: PathBuf, title_hint: String) {
        let final_str = final_path.to_string_lossy().into_owned();
        self.queue.emit(DownloaderEvent::FileCommitted {
            job_id: self.job_id.clone(),
            final_path: final_str.clone(),
        });
        self.update_job(|j| {
            j.title.get_or_insert(title_hint);
            j.output_files.push(final_str);
        });
    }
}
