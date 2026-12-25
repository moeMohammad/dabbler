use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::mpsc;

use crate::app_update::{AppUpdater, AUTO_CHECK_INITIAL_DELAY, AUTO_CHECK_INTERVAL};
use crate::config::{
    ensure_dir_writable, expand_tilde, load_settings, resolve_output_dir, save_settings, AppPaths,
};
use crate::cookies::specs::TargetOs;
use crate::cookies::{current_env_map, resolve_cookie_config, supported_browsers};
use crate::engine::args::{detect_target as engine_detect_target, validate_url};
use crate::engine::staging::{
    sweep_orphaned_staging_dirs, OutputDirCommitLocks, ORPHAN_STAGING_MAX_AGE,
    STAGING_PARENT_DIR_NAME,
};
use crate::engine::DownloadEngine;
use crate::error::CoreError;
use crate::history::HistoryStore;
use crate::models::{
    AppSettings, AppUpdateInstallResult, AppUpdateState, BrowserInfo, DownloadRequest,
    DownloadTarget, DownloaderEvent, EventListener, HistoryEntry, JobSnapshot, SidecarStatus,
};
use crate::queue::QueueManager;
use crate::sidecars::updater::{auto_check_due, update_yt_dlp, UpdateOutcome};
use crate::sidecars::SidecarManager;

/// How often to look whether the daily automatic `yt-dlp` update is due. Shorter than a day so a
/// check skipped for an active download, or while offline, is made up soon after.
const YT_DLP_AUTO_CHECK_POLL_INTERVAL: Duration = Duration::from_secs(60 * 60);
const SHUTDOWN_DRAIN_TIMEOUT: Duration = Duration::from_millis(1600);
const RUNTIME_SHUTDOWN_TIMEOUT: Duration = Duration::from_millis(300);

/// Public facade owning the Tokio runtime, settings store, history DB, sidecar manager,
/// download queue, and ordered non-blocking event bus.
pub struct DownloaderService {
    paths: AppPaths,
    settings: RwLock<AppSettings>,
    history: Arc<HistoryStore>,
    sidecars: Arc<SidecarManager>,
    queue: Arc<QueueManager>,
    event_tx: Mutex<Option<mpsc::UnboundedSender<DownloaderEvent>>>,
    runtime: Mutex<Option<Runtime>>,
    rt_handle: Handle,
    is_shutdown: AtomicBool,
    update_in_progress: Arc<AtomicBool>,
    app_updater: Arc<AppUpdater>,
    auto_update_checks_started: AtomicBool,
}

impl DownloaderService {
    /// Instantiate `DownloaderService` using OS-standard config/data/cache directories.
    pub fn new(
        bundled_bin_dir: Option<PathBuf>,
        listener: Option<Arc<dyn EventListener>>,
    ) -> Result<Arc<Self>, CoreError> {
        let paths = AppPaths::resolve()?;
        Self::new_with_paths(paths, bundled_bin_dir, listener)
    }

    /// Instantiate `DownloaderService` with explicit paths (used in tests and custom embeds).
    pub fn new_with_paths(
        paths: AppPaths,
        bundled_bin_dir: Option<PathBuf>,
        listener: Option<Arc<dyn EventListener>>,
    ) -> Result<Arc<Self>, CoreError> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(4)
            .thread_name("downloader-core")
            .enable_all()
            .build()
            .map_err(|err| {
                CoreError::InternalIo(format!("Failed to start Tokio runtime: {err}"))
            })?;
        let rt_handle = runtime.handle().clone();

        let settings = load_settings(&paths.settings_path(), &paths.default_output_dir);

        let history = Arc::new(HistoryStore::open(&paths.history_db_path())?);
        let sidecars = Arc::new(SidecarManager::new_with_cache(
            paths.user_bin_dir(),
            bundled_bin_dir,
            settings.allow_system_binaries,
            Some(paths.sidecar_probe_cache_path()),
        ));

        let (event_tx, mut event_rx) = mpsc::unbounded_channel::<DownloaderEvent>();

        // Dedicated background event dispatcher ensures `EventListener::on_event` is ALWAYS
        // called in FIFO order on a Tokio worker thread, never holding internal mutexes.
        rt_handle.spawn(async move {
            while let Some(event) = event_rx.recv().await {
                if let Some(cb) = &listener {
                    cb.on_event(event);
                }
            }
        });

        let commit_locks = Arc::new(OutputDirCommitLocks::default());
        let engine = Arc::new(DownloadEngine::new(
            Arc::clone(&sidecars),
            commit_locks,
            &paths,
        ));

        let queue = QueueManager::new(
            settings.max_concurrent_downloads,
            engine,
            Arc::clone(&history),
            event_tx.clone(),
        );

        let app_updater = Arc::new(AppUpdater::new(&paths.cache_dir));

        let service = Arc::new(Self {
            paths,
            settings: RwLock::new(settings.clone()),
            history,
            sidecars,
            queue,
            event_tx: Mutex::new(Some(event_tx)),
            runtime: Mutex::new(Some(runtime)),
            rt_handle,
            is_shutdown: AtomicBool::new(false),
            update_in_progress: Arc::new(AtomicBool::new(false)),
            app_updater,
            auto_update_checks_started: AtomicBool::new(false),
        });

        // Startup orphan staging sweep (>24h old) on background thread.
        let staging_roots = vec![
            expand_tilde(&settings.output_dir, &service.paths.home_dir)
                .join(STAGING_PARENT_DIR_NAME),
            service.paths.fallback_staging_root(),
        ];
        service.rt_handle.spawn_blocking(move || {
            sweep_orphaned_staging_dirs(&staging_roots, ORPHAN_STAGING_MAX_AGE);
        });

        // Asynchronous startup sidecar readiness probe.
        service.refresh_sidecars();

        Ok(service)
    }

    pub fn detect_target(&self, url: &str) -> Option<DownloadTarget> {
        engine_detect_target(url)
    }

    pub fn supported_browsers(&self) -> Vec<BrowserInfo> {
        let env = current_env_map();
        supported_browsers(TargetOs::current(), &self.paths.home_dir, &env)
    }

    pub fn get_settings(&self) -> AppSettings {
        self.settings
            .read()
            .expect("settings lock poisoned")
            .clone()
    }

    pub fn update_settings(&self, updated: AppSettings) -> Result<AppSettings, CoreError> {
        let fallback_str = self.paths.default_output_dir.to_string_lossy().to_string();
        let normalized = updated.normalized(&fallback_str);

        let resolved_out = expand_tilde(&normalized.output_dir, &self.paths.home_dir);
        ensure_dir_writable(&resolved_out)?;

        let mut persisted = normalized;
        persisted.output_dir = resolved_out.to_string_lossy().into_owned();
        // `skipped_app_version` is core-managed (see `skip_app_update_version`); FFI DTOs don't carry it.
        persisted.skipped_app_version = self.get_settings().skipped_app_version;

        save_settings(&persisted, &self.paths.settings_path())?;

        let allow_system_changed = {
            let mut guard = self.settings.write().expect("settings lock poisoned");
            let changed = guard.allow_system_binaries != persisted.allow_system_binaries;
            *guard = persisted.clone();
            changed
        };

        self.sidecars
            .set_allow_system_binaries(persisted.allow_system_binaries);
        if allow_system_changed {
            self.refresh_sidecars();
        }
        self.queue
            .set_max_concurrent(persisted.max_concurrent_downloads, &self.rt_handle);

        self.emit(DownloaderEvent::SettingsChanged {
            settings: persisted.clone(),
        });

        Ok(persisted)
    }

    pub fn set_output_dir(&self, output_dir: String) -> Result<String, CoreError> {
        let trimmed = output_dir.trim();
        if trimmed.is_empty() {
            return Err(CoreError::OutputDirectoryUnavailable(
                "Output directory cannot be empty.".to_string(),
            ));
        }

        let resolved = expand_tilde(trimmed, &self.paths.home_dir);
        ensure_dir_writable(&resolved)?;
        let resolved_str = resolved.to_string_lossy().into_owned();

        let updated = {
            let mut guard = self.settings.write().expect("settings lock poisoned");
            guard.output_dir = resolved_str.clone();
            guard.clone()
        };

        save_settings(&updated, &self.paths.settings_path())?;
        self.emit(DownloaderEvent::SettingsChanged { settings: updated });

        Ok(resolved_str)
    }

    pub fn enqueue_download(&self, mut request: DownloadRequest) -> Result<JobSnapshot, CoreError> {
        if self.is_shutdown.load(Ordering::Acquire) {
            return Err(CoreError::InternalIo(
                "Downloader service is shutting down.".to_string(),
            ));
        }

        request.url = validate_url(&request.url, request.target)?;

        let env = current_env_map();
        let cookie_source = resolve_cookie_config(
            &request.cookies,
            TargetOs::current(),
            &self.paths.home_dir,
            &env,
        )?;

        let current_settings = self.get_settings();
        let output_dir = resolve_output_dir(
            request.output_dir.as_deref(),
            &current_settings,
            &self.paths.home_dir,
            &self.paths.default_output_dir,
            true,
        )?;

        let output_dir_str = output_dir.to_string_lossy().into_owned();
        if request.output_dir.is_some() && current_settings.output_dir != output_dir_str {
            let updated = {
                let mut guard = self.settings.write().expect("settings lock poisoned");
                guard.output_dir = output_dir_str;
                guard.clone()
            };
            let _ = save_settings(&updated, &self.paths.settings_path());
            self.emit(DownloaderEvent::SettingsChanged { settings: updated });
        }

        let snapshot = self
            .queue
            .enqueue(request, output_dir, cookie_source, &self.rt_handle);
        Ok(snapshot)
    }

    pub fn list_jobs(&self) -> Vec<JobSnapshot> {
        self.queue.list_jobs()
    }

    pub fn get_job(&self, job_id: &str) -> Option<JobSnapshot> {
        self.queue.get_job(job_id)
    }

    pub fn cancel_job(&self, job_id: &str) -> Result<(), CoreError> {
        self.queue.cancel_job(job_id)
    }

    pub fn retry_job(&self, job_id: &str) -> Result<JobSnapshot, CoreError> {
        if self.is_shutdown.load(Ordering::Acquire) {
            return Err(CoreError::InternalIo(
                "Downloader service is shutting down.".to_string(),
            ));
        }

        let request = self.queue.job_request(job_id)?;
        let env = current_env_map();
        let cookie_source = resolve_cookie_config(
            &request.cookies,
            TargetOs::current(),
            &self.paths.home_dir,
            &env,
        )?;
        let settings = self.get_settings();
        let output_dir = resolve_output_dir(
            request.output_dir.as_deref(),
            &settings,
            &self.paths.home_dir,
            &self.paths.default_output_dir,
            true,
        )?;

        self.queue
            .retry_job(job_id, output_dir, cookie_source, &self.rt_handle)
    }

    pub fn remove_job(&self, job_id: &str) -> Result<(), CoreError> {
        self.queue.remove_job(job_id)
    }

    pub fn clear_finished_jobs(&self) {
        self.queue.clear_finished_jobs();
    }

    pub fn list_history(&self, limit: u32) -> Result<Vec<HistoryEntry>, CoreError> {
        self.history.list(limit)
    }

    pub fn delete_history_entry(&self, id: &str) -> Result<(), CoreError> {
        let deleted = self.history.delete(id)?;
        if deleted {
            self.emit(DownloaderEvent::HistoryChanged);
        }
        Ok(())
    }

    pub fn clear_history(&self) -> Result<(), CoreError> {
        self.history.clear()?;
        self.emit(DownloaderEvent::HistoryChanged);
        Ok(())
    }

    pub fn get_sidecar_status(&self) -> SidecarStatus {
        self.sidecars.cached_status()
    }

    pub fn refresh_sidecars(&self) {
        if self.is_shutdown.load(Ordering::Acquire) {
            return;
        }
        let sidecars = Arc::clone(&self.sidecars);
        let tx = self.clone_event_tx();
        self.rt_handle.spawn(async move {
            let status = sidecars.probe_all().await;
            if let Some(sender) = tx {
                let _ = sender.send(DownloaderEvent::SidecarStatusChanged { status });
            }
        });
    }

    /// Trigger an asynchronous, SHA-256-verified `yt-dlp` self-update.
    /// Returns `CoreError::SidecarUpdateBlocked` if downloads are active or an update is already running.
    pub fn trigger_yt_dlp_update(&self) -> Result<(), CoreError> {
        if self.is_shutdown.load(Ordering::Acquire) {
            return Err(CoreError::SidecarUpdateBlocked(
                "Downloader service is shutting down.".to_string(),
            ));
        }

        if self.queue.has_active_downloads() {
            return Err(CoreError::SidecarUpdateBlocked(
                "Cannot update yt-dlp while downloads are active.".to_string(),
            ));
        }

        if self
            .update_in_progress
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(CoreError::SidecarUpdateBlocked(
                "A yt-dlp update is already in progress.".to_string(),
            ));
        }

        let updating_status = self.sidecars.set_updating_status();
        self.emit(DownloaderEvent::SidecarStatusChanged {
            status: updating_status,
        });

        let sidecars = Arc::clone(&self.sidecars);
        let queue = Arc::clone(&self.queue);
        let tx = self.clone_event_tx();
        let flag = Arc::clone(&self.update_in_progress);

        self.rt_handle.spawn(async move {
            let current_version = sidecars.cached_status().yt_dlp.version;
            let result = run_yt_dlp_update(&sidecars, &queue, current_version.as_deref()).await;
            let status = refresh_after_yt_dlp_update(&sidecars, &result).await;
            flag.store(false, Ordering::Release);
            if let Some(sender) = tx {
                let _ = sender.send(DownloaderEvent::SidecarStatusChanged { status });
            }
        });

        Ok(())
    }

    /// Launch + hourly look at whether the daily automatic `yt-dlp` update is due
    /// (docs/specs/SIDECAR_BINARIES.md §5).
    fn start_automatic_yt_dlp_updates(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        self.rt_handle.spawn(async move {
            tokio::time::sleep(AUTO_CHECK_INITIAL_DELAY).await;
            loop {
                let Some(service) = weak.upgrade() else { break };
                if service.is_shutdown.load(Ordering::Acquire) {
                    break;
                }
                let update = service.begin_automatic_yt_dlp_update();
                drop(service);
                if let Some(update) = update {
                    update.await;
                }
                tokio::time::sleep(YT_DLP_AUTO_CHECK_POLL_INTERVAL).await;
            }
        });
    }

    /// The automatic update to run now, or `None` if it is switched off, not due, or would get in
    /// the way of a download or another update. Silent unless it installs a new version.
    fn begin_automatic_yt_dlp_update(&self) -> Option<impl Future<Output = ()> + Send + 'static> {
        if !self.get_settings().auto_check_yt_dlp_updates
            || !auto_check_due(self.sidecars.user_bin_dir())
            || self.queue.has_active_downloads()
            || self.update_in_progress.swap(true, Ordering::AcqRel)
        {
            return None;
        }

        let sidecars = Arc::clone(&self.sidecars);
        let queue = Arc::clone(&self.queue);
        let tx = self.clone_event_tx();
        let flag = Arc::clone(&self.update_in_progress);
        Some(async move {
            // The startup probe may still be running.
            let mut current_version = sidecars.cached_status().yt_dlp.version;
            if current_version.is_none() {
                current_version = sidecars.probe_all().await.yt_dlp.version;
            }
            // Without a version to compare, the update would download the same release every day.
            if let Some(current) = current_version {
                let result = run_yt_dlp_update(&sidecars, &queue, Some(&current)).await;
                match &result {
                    Ok(UpdateOutcome::Updated { .. }) => {
                        let status = refresh_after_yt_dlp_update(&sidecars, &result).await;
                        if let Some(sender) = tx {
                            let _ = sender.send(DownloaderEvent::SidecarStatusChanged { status });
                        }
                    }
                    Ok(UpdateOutcome::AlreadyUpToDate { .. }) => {}
                    Err(err) => tracing::warn!("Automatic yt-dlp update failed: {err}"),
                }
            }
            flag.store(false, Ordering::Release);
        })
    }

    // ---------------------------------------------------------------------------------------
    // App self-update (docs/specs/APP_UPDATES.md)
    // ---------------------------------------------------------------------------------------

    pub fn current_app_version(&self) -> String {
        self.app_updater.current_version().to_string()
    }

    pub fn get_app_update_state(&self) -> AppUpdateState {
        self.app_updater.state()
    }

    /// Start the launch + periodic automatic update checks for Dabbler and for `yt-dlp`
    /// (idempotent). UIs call this once after their first window is up. Each tick re-reads
    /// `auto_check_app_updates` / `auto_check_yt_dlp_updates`.
    pub fn start_automatic_app_update_checks(self: &Arc<Self>) {
        if self.auto_update_checks_started.swap(true, Ordering::AcqRel) {
            return;
        }
        self.start_automatic_yt_dlp_updates();
        self.app_updater.clean_stale_downloads();
        let weak = Arc::downgrade(self);
        self.rt_handle.spawn(async move {
            tokio::time::sleep(AUTO_CHECK_INITIAL_DELAY).await;
            loop {
                let Some(service) = weak.upgrade() else { break };
                if service.is_shutdown.load(Ordering::Acquire) {
                    break;
                }
                let settings = service.get_settings();
                if settings.auto_check_app_updates {
                    let updater = Arc::clone(&service.app_updater);
                    let tx = service.clone_event_tx();
                    drop(service);
                    let emit = move |state: AppUpdateState| {
                        if let Some(sender) = &tx {
                            let _ = sender.send(DownloaderEvent::AppUpdateStateChanged { state });
                        }
                    };
                    updater
                        .check(false, settings.skipped_app_version.as_deref(), &emit)
                        .await;
                } else {
                    drop(service);
                }
                tokio::time::sleep(AUTO_CHECK_INTERVAL).await;
            }
        });
    }

    /// Check GitHub Releases now. A user-initiated check always reports its result
    /// (Checking -> UpToDate / Available / Failed) and ignores the skipped version.
    pub fn check_for_app_update(&self, user_initiated: bool) {
        if self.is_shutdown.load(Ordering::Acquire) {
            return;
        }
        let updater = Arc::clone(&self.app_updater);
        let emit = self.update_emitter();
        let skipped = self.get_settings().skipped_app_version;
        self.rt_handle.spawn(async move {
            updater
                .check(user_initiated, skipped.as_deref(), &emit)
                .await;
        });
    }

    /// Download and SHA-256-verify the offered update in the background
    /// (Downloading progress -> ReadyToInstall, or Failed).
    pub fn download_app_update(&self) -> Result<(), CoreError> {
        if self.is_shutdown.load(Ordering::Acquire) {
            return Err(CoreError::AppUpdateBlocked(
                "Downloader service is shutting down.".to_string(),
            ));
        }
        let info = self.app_updater.begin_download()?;
        let updater = Arc::clone(&self.app_updater);
        let emit = self.update_emitter();
        self.rt_handle.spawn(async move {
            updater.run_download(info, &emit).await;
        });
        Ok(())
    }

    /// Install the downloaded update. Blocking; call off the UI thread. Refused while downloads
    /// are active. On success the UI must shut down and quit, relaunching `relaunch_path` if set.
    pub fn install_app_update(&self) -> Result<AppUpdateInstallResult, CoreError> {
        if self.queue.has_active_downloads() {
            return Err(CoreError::AppUpdateBlocked(
                "Finish or cancel active downloads before installing the update.".to_string(),
            ));
        }
        let emit = self.update_emitter();
        self.app_updater.install(&emit)
    }

    /// Stop offering `version` in automatic checks (persisted in `settings.json`).
    pub fn skip_app_update_version(&self, version: String) -> Result<(), CoreError> {
        let trimmed = version.trim().trim_start_matches('v').to_string();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidOptions(
                "Version cannot be empty.".to_string(),
            ));
        }
        let updated = {
            let mut guard = self.settings.write().expect("settings lock poisoned");
            guard.skipped_app_version = Some(trimmed);
            guard.clone()
        };
        save_settings(&updated, &self.paths.settings_path())?;
        let emit = self.update_emitter();
        self.app_updater.dismiss(&emit);
        Ok(())
    }

    fn update_emitter(&self) -> impl Fn(AppUpdateState) + Send + Sync + 'static {
        let tx = self.clone_event_tx();
        move |state: AppUpdateState| {
            if let Some(sender) = &tx {
                let _ = sender.send(DownloaderEvent::AppUpdateStateChanged { state });
            }
        }
    }

    /// Cleanly cancel all downloads, remove active staging dirs, flush SQLite WAL,
    /// and shut down the internal Tokio runtime within a bounded grace period (`<= 2s`).
    pub fn shutdown(&self) {
        if self.is_shutdown.swap(true, Ordering::AcqRel) {
            return;
        }

        self.queue.cancel_all_for_shutdown();

        // Wait for active workers to terminate child processes & drop StagingGuards.
        let queue = Arc::clone(&self.queue);
        if Handle::try_current().is_err() {
            self.rt_handle
                .block_on(queue.wait_until_idle(SHUTDOWN_DRAIN_TIMEOUT));
        }

        // Flush SQLite WAL cleanly.
        self.history.flush_wal();

        // Close event channel so the event dispatcher task can drain and exit.
        if let Ok(mut tx_guard) = self.event_tx.lock() {
            let _ = tx_guard.take();
        }

        // Shut down runtime within bounded timeout (never call shutdown_timeout from inside runtime).
        if Handle::try_current().is_err() {
            if let Ok(mut rt_guard) = self.runtime.lock() {
                if let Some(rt) = rt_guard.take() {
                    rt.shutdown_timeout(RUNTIME_SHUTDOWN_TIMEOUT);
                }
            }
        }
    }

    fn clone_event_tx(&self) -> Option<mpsc::UnboundedSender<DownloaderEvent>> {
        self.event_tx.lock().ok().and_then(|g| g.clone())
    }

    fn emit(&self, event: DownloaderEvent) {
        if let Some(tx) = self.clone_event_tx() {
            let _ = tx.send(event);
        }
    }
}

impl Drop for DownloaderService {
    fn drop(&mut self) {
        self.shutdown();
    }
}

async fn run_yt_dlp_update(
    sidecars: &SidecarManager,
    queue: &QueueManager,
    current_version: Option<&str>,
) -> Result<UpdateOutcome, CoreError> {
    let result = update_yt_dlp(sidecars.user_bin_dir(), current_version, || {
        queue.has_active_downloads()
    })
    .await;
    if let Ok(UpdateOutcome::Updated { new_version, path }) = &result {
        sidecars.record_verified_probe(path, new_version);
    }
    result
}

async fn refresh_after_yt_dlp_update(
    sidecars: &SidecarManager,
    result: &Result<UpdateOutcome, CoreError>,
) -> SidecarStatus {
    let mut status = sidecars.probe_all().await;
    status.summary_message = match result {
        Ok(UpdateOutcome::AlreadyUpToDate { version }) => {
            format!("yt-dlp is already up to date ({version})")
        }
        Ok(UpdateOutcome::Updated { new_version, .. }) => {
            format!("Updated yt-dlp to {new_version}")
        }
        Err(err) => format!("yt-dlp update failed: {err}"),
    };
    sidecars.set_cached_status(status.clone());
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_yt_dlp_update_respects_setting_throttle_and_running_update() {
        let temp = tempfile::TempDir::new().unwrap();
        let service =
            DownloaderService::new_with_paths(AppPaths::from_test_root(temp.path()), None, None)
                .unwrap();
        let set_enabled = |enabled| {
            let mut settings = service.get_settings();
            settings.auto_check_yt_dlp_updates = enabled;
            service.update_settings(settings).unwrap();
        };

        set_enabled(false);
        assert!(service.begin_automatic_yt_dlp_update().is_none());

        set_enabled(true);
        let last_check = service.sidecars.user_bin_dir().join(".last-update-check");
        std::fs::create_dir_all(last_check.parent().unwrap()).unwrap();
        std::fs::write(&last_check, "").unwrap();
        assert!(service.begin_automatic_yt_dlp_update().is_none());

        std::fs::remove_file(&last_check).unwrap();
        assert!(service.begin_automatic_yt_dlp_update().is_some());
        // That update now counts as running, so a second one must not start.
        assert!(service.begin_automatic_yt_dlp_update().is_none());
    }
}
