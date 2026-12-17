//! UniFFI cross-language bridge exposing `downloader-core` to Swift (macOS) and C# (Windows).
//!
//! Matches `docs/specs/FFI_CONTRACT.md`.

use std::path::PathBuf;
use std::sync::Arc;

use downloader_core::{AppPaths, DownloaderService};

pub mod callback;
pub mod types;

pub use callback::{DownloaderEvent, DownloaderEventListener};
pub use types::{
    AppSettingsDto, AppUpdateInfo, AppUpdateInstallResult, AppUpdateState, BrowserInfo,
    BrowserKind, CookieConfig, DownloadRequestDto, DownloadTarget, FfiError, HistoryEntryDto,
    JobSnapshot, JobState, SidecarHealth, SidecarStatusDto, ThemePreference, ToolVersionInfo,
    VideoResolution, YouTubeMode,
};

use callback::CoreEventListenerAdapter;

uniffi::setup_scaffolding!();

#[derive(uniffi::Object)]
pub struct DownloaderClient {
    service: Arc<DownloaderService>,
}

impl DownloaderClient {
    /// Non-FFI constructor accepting explicit `AppPaths` for isolated Rust tests.
    pub fn new_with_paths(
        paths: AppPaths,
        bundled_bin_dir: Option<String>,
        listener: Box<dyn DownloaderEventListener>,
    ) -> Result<Arc<Self>, FfiError> {
        let bundled_path = normalize_optional_path(bundled_bin_dir);
        let adapter = Arc::new(CoreEventListenerAdapter::new(listener));
        let service = DownloaderService::new_with_paths(paths, bundled_path, Some(adapter))?;
        Ok(Arc::new(Self { service }))
    }
}

#[uniffi::export]
impl DownloaderClient {
    #[uniffi::constructor]
    pub fn new(
        bundled_bin_dir: Option<String>,
        listener: Box<dyn DownloaderEventListener>,
    ) -> Result<Arc<Self>, FfiError> {
        let bundled_path = normalize_optional_path(bundled_bin_dir);
        let adapter = Arc::new(CoreEventListenerAdapter::new(listener));
        let service = DownloaderService::new(bundled_path, Some(adapter))?;
        Ok(Arc::new(Self { service }))
    }

    // Validation & Discovery
    pub fn detect_target(&self, url: String) -> Option<DownloadTarget> {
        self.service.detect_target(&url).map(Into::into)
    }

    pub fn supported_browsers(&self) -> Vec<BrowserInfo> {
        self.service
            .supported_browsers()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    // Settings
    pub fn get_settings(&self) -> AppSettingsDto {
        self.service.get_settings().into()
    }

    pub fn update_settings(&self, settings: AppSettingsDto) -> Result<AppSettingsDto, FfiError> {
        self.service
            .update_settings(settings.into())
            .map(Into::into)
            .map_err(Into::into)
    }

    pub fn set_output_dir(&self, output_dir: String) -> Result<String, FfiError> {
        self.service.set_output_dir(output_dir).map_err(Into::into)
    }

    // Downloads & Queue
    pub fn enqueue_download(&self, request: DownloadRequestDto) -> Result<JobSnapshot, FfiError> {
        self.service
            .enqueue_download(request.into())
            .map(Into::into)
            .map_err(Into::into)
    }

    pub fn list_jobs(&self) -> Vec<JobSnapshot> {
        self.service
            .list_jobs()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub fn get_job(&self, job_id: String) -> Option<JobSnapshot> {
        self.service.get_job(&job_id).map(Into::into)
    }

    pub fn cancel_job(&self, job_id: String) -> Result<(), FfiError> {
        self.service.cancel_job(&job_id).map_err(Into::into)
    }

    pub fn retry_job(&self, job_id: String) -> Result<JobSnapshot, FfiError> {
        self.service
            .retry_job(&job_id)
            .map(Into::into)
            .map_err(Into::into)
    }

    pub fn remove_job(&self, job_id: String) -> Result<(), FfiError> {
        self.service.remove_job(&job_id).map_err(Into::into)
    }

    pub fn clear_finished_jobs(&self) {
        self.service.clear_finished_jobs();
    }

    // History
    pub fn list_history(&self, limit: u32) -> Result<Vec<HistoryEntryDto>, FfiError> {
        self.service
            .list_history(limit)
            .map(|entries| entries.into_iter().map(Into::into).collect())
            .map_err(Into::into)
    }

    pub fn delete_history_entry(&self, id: String) -> Result<(), FfiError> {
        self.service.delete_history_entry(&id).map_err(Into::into)
    }

    pub fn clear_history(&self) -> Result<(), FfiError> {
        self.service.clear_history().map_err(Into::into)
    }

    // Sidecars / Tools
    pub fn get_sidecar_status(&self) -> SidecarStatusDto {
        self.service.get_sidecar_status().into()
    }

    pub fn refresh_sidecars(&self) {
        self.service.refresh_sidecars();
    }

    pub fn trigger_yt_dlp_update(&self) -> Result<(), FfiError> {
        self.service.trigger_yt_dlp_update().map_err(Into::into)
    }

    // App self-update (docs/specs/APP_UPDATES.md)
    pub fn current_app_version(&self) -> String {
        self.service.current_app_version()
    }

    pub fn get_app_update_state(&self) -> AppUpdateState {
        self.service.get_app_update_state().into()
    }

    /// Call once after the main window is shown: launch check (after a short delay) plus
    /// periodic re-checks, honoring `auto_check_app_updates`.
    pub fn start_automatic_app_update_checks(&self) {
        self.service.start_automatic_app_update_checks();
    }

    pub fn check_for_app_update(&self, user_initiated: bool) {
        self.service.check_for_app_update(user_initiated);
    }

    pub fn download_app_update(&self) -> Result<(), FfiError> {
        self.service.download_app_update().map_err(Into::into)
    }

    /// Blocking: call off the UI thread. On success shut down, relaunch `relaunch_path`
    /// (if any) and quit.
    pub fn install_app_update(&self) -> Result<AppUpdateInstallResult, FfiError> {
        self.service
            .install_app_update()
            .map(Into::into)
            .map_err(Into::into)
    }

    pub fn skip_app_update_version(&self, version: String) -> Result<(), FfiError> {
        self.service
            .skip_app_update_version(version)
            .map_err(Into::into)
    }

    // Lifecycle
    pub fn shutdown(&self) {
        self.service.shutdown();
    }
}

fn normalize_optional_path(path: Option<String>) -> Option<PathBuf> {
    path.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        }
    })
}
