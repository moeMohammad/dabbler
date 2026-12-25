//! Dabbler self-update: checks GitHub Releases for a newer build, downloads the platform
//! asset with SHA-256 verification against the release's `SHA256SUMS`, and installs it.
//!
//! See `docs/specs/APP_UPDATES.md`. Install strategies per platform:
//! - macOS: mount the `arm64.dmg` (`hdiutil`), `ditto` the new `.app` next to the running bundle,
//!   then swap the bundles with same-volume renames.
//! - Windows: run the Inno Setup installer silently (`/SILENT /update=1`); it closes Dabbler,
//!   upgrades in place, and relaunches it.
//! - Linux: atomically replace the running AppImage (`$APPIMAGE`) in place.
//!
//! Builds that cannot replace themselves (portable ZIP, package-managed or dev builds,
//! read-only/translocated app bundles) still get notified; `can_auto_install = false`
//! tells the UI to open the release page instead.

pub mod install;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::error::CoreError;
use crate::models::{AppUpdateInfo, AppUpdateInstallResult, AppUpdateState};
use crate::sidecars::manifest::{parse_sha256_sums, verify_file_sha256};
use crate::sidecars::updater::{
    download_to_file, fetch_release, format_error_chain, http_client_builder, send,
};

pub use install::InstallTarget;

/// Version of this build (workspace version, kept in sync by `scripts/bump-version.py`).
pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Latest *stable* release; GitHub's `/releases/latest` never returns pre-releases or drafts,
/// so `-rc.N` tags are never offered as updates.
pub const APP_RELEASES_API_URL: &str =
    "https://api.github.com/repos/moeMohammad/dabbler/releases/latest";
pub const APP_SUMS_ASSET_NAME: &str = "SHA256SUMS";

/// Delay before the first automatic check after launch, so startup work settles first.
pub const AUTO_CHECK_INITIAL_DELAY: Duration = Duration::from_secs(8);
/// Interval between automatic checks while the app keeps running.
pub const AUTO_CHECK_INTERVAL: Duration = Duration::from_secs(12 * 60 * 60);

const API_TIMEOUT: Duration = Duration::from_secs(20);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const READ_TIMEOUT: Duration = Duration::from_secs(60);
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(200);
const UPDATES_DIR_NAME: &str = "updates";

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ReleaseJson {
    pub tag_name: String,
    #[serde(default)]
    pub html_url: String,
    pub body: Option<String>,
    pub published_at: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<ReleaseAssetJson>,
}

impl ReleaseJson {
    fn asset(&self, name: &str) -> Option<&ReleaseAssetJson> {
        self.assets.iter().find(|asset| asset.name == name)
    }

    pub(crate) fn asset_url(&self, name: &str) -> Option<&str> {
        self.asset(name)
            .map(|asset| asset.browser_download_url.as_str())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ReleaseAssetJson {
    pub name: String,
    pub browser_download_url: String,
    pub size: Option<u64>,
}

/// Parse a plain `X.Y.Z` / `vX.Y.Z` version. Pre-release / build suffixes are rejected so a
/// release candidate is never treated as an update.
pub fn parse_version(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim();
    let trimmed = trimmed.strip_prefix('v').unwrap_or(trimmed);
    let mut parts = trimmed.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// `true` when `candidate` is a strictly newer plain SemVer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_version(current), parse_version(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Release asset name this platform installs, mirroring `release.yml` naming.
pub fn platform_asset_name(version: &str) -> Option<String> {
    let v = version.trim().trim_start_matches('v');
    if cfg!(target_os = "macos") && cfg!(target_arch = "aarch64") {
        Some(format!("Dabbler-{v}-arm64.dmg"))
    } else if cfg!(target_os = "windows") {
        // x64 installer also runs on Windows on ARM (Inno allows arm64; x64 emulation).
        Some(format!("Dabbler-{v}-x64.exe"))
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") {
        Some(format!("Dabbler-{v}-x86_64.AppImage"))
    } else {
        None
    }
}

struct PreparedUpdate {
    info: AppUpdateInfo,
    asset_name: String,
    asset_url: String,
    sums_url: String,
}

/// Owns the self-update state machine. All transitions are pushed through `emit`.
pub struct AppUpdater {
    state: Mutex<AppUpdateState>,
    prepared: Mutex<Option<PreparedUpdate>>,
    downloaded_path: Mutex<Option<PathBuf>>,
    busy: AtomicBool,
    /// The check now running, and whether the user is waiting for its result.
    running_check: Mutex<Option<bool>>,
    updates_dir: PathBuf,
    release_api_url: String,
    current_version: String,
    install_target: Option<InstallTarget>,
}

/// Outcome of a check, before skip-version filtering.
#[derive(Debug, Clone, PartialEq)]
pub enum CheckOutcome {
    UpToDate,
    Available(AppUpdateInfo),
}

impl AppUpdater {
    pub fn new(cache_dir: &Path) -> Self {
        // Debug builds only: `DABBLER_UPDATE_FEED_URL` points the updater at a local fake
        // release feed for manual end-to-end testing. Release builds always use GitHub.
        let feed_url = if cfg!(debug_assertions) {
            std::env::var("DABBLER_UPDATE_FEED_URL")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| APP_RELEASES_API_URL.to_string())
        } else {
            APP_RELEASES_API_URL.to_string()
        };
        Self::with_config(
            cache_dir.join(UPDATES_DIR_NAME),
            feed_url,
            CURRENT_APP_VERSION.to_string(),
            install::detect_install_target(),
        )
    }

    /// Fully injectable constructor (tests point it at a local HTTP server).
    pub fn with_config(
        updates_dir: PathBuf,
        release_api_url: String,
        current_version: String,
        install_target: Option<InstallTarget>,
    ) -> Self {
        Self {
            state: Mutex::new(AppUpdateState::Idle),
            prepared: Mutex::new(None),
            downloaded_path: Mutex::new(None),
            busy: AtomicBool::new(false),
            running_check: Mutex::new(None),
            updates_dir,
            release_api_url,
            current_version,
            install_target,
        }
    }

    pub fn current_version(&self) -> &str {
        &self.current_version
    }

    pub fn state(&self) -> AppUpdateState {
        self.state.lock().expect("update state poisoned").clone()
    }

    fn set_state(&self, state: AppUpdateState, emit: &(dyn Fn(AppUpdateState) + Send + Sync)) {
        *self.state.lock().expect("update state poisoned") = state.clone();
        emit(state);
    }

    fn try_begin(&self) -> bool {
        self.busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    fn end(&self) {
        self.busy.store(false, Ordering::Release);
    }

    /// Remove leftovers from previous update downloads (called at startup).
    pub fn clean_stale_downloads(&self) {
        if self.busy.load(Ordering::Acquire) {
            return;
        }
        let _ = fs::remove_dir_all(&self.updates_dir);
    }

    /// Query GitHub Releases. `skipped_version` silences automatic (non user-initiated) checks.
    pub async fn check(
        &self,
        user_initiated: bool,
        skipped_version: Option<&str>,
        emit: &(dyn Fn(AppUpdateState) + Send + Sync),
    ) {
        // Never interrupt an in-flight download/install, and don't clobber a ready update.
        if matches!(
            self.state(),
            AppUpdateState::Downloading { .. }
                | AppUpdateState::ReadyToInstall { .. }
                | AppUpdateState::Installing { .. }
        ) {
            if user_initiated {
                emit(self.state());
            }
            return;
        }
        let previous = self.state();
        {
            let mut running = self.running_check.lock().expect("check poisoned");
            if let Some(user_waiting) = running.as_mut() {
                // Turn the running automatic check into one the user sees the result of.
                if user_initiated && !*user_waiting {
                    *user_waiting = true;
                    self.set_state(AppUpdateState::Checking, emit);
                }
                return;
            }
            if !self.try_begin() {
                return;
            }
            *running = Some(user_initiated);
        }
        if user_initiated {
            self.set_state(AppUpdateState::Checking, emit);
        }

        let result = self.fetch_latest().await;
        let mut running = self.running_check.lock().expect("check poisoned");
        let user_initiated = running.take().unwrap_or(user_initiated);
        let next = match result {
            Ok(CheckOutcome::UpToDate) => {
                *self.prepared.lock().expect("prepared poisoned") = None;
                AppUpdateState::UpToDate {
                    current_version: self.current_version.clone(),
                }
            }
            Ok(CheckOutcome::Available(info)) => {
                let skipped = skipped_version
                    .is_some_and(|s| s.trim().trim_start_matches('v') == info.latest_version);
                if skipped && !user_initiated {
                    AppUpdateState::Idle
                } else {
                    AppUpdateState::Available { info }
                }
            }
            Err(err) => {
                if user_initiated {
                    AppUpdateState::Failed {
                        message: format!("Couldn't check for updates: {err}"),
                        info: None,
                    }
                } else {
                    // Background failures (offline, rate limit) stay silent.
                    previous
                }
            }
        };
        self.set_state(next, emit);
        self.end();
    }

    async fn fetch_latest(&self) -> Result<CheckOutcome, CoreError> {
        let client = http_client_builder()
            .timeout(API_TIMEOUT)
            .build()
            .map_err(|err| CoreError::AppUpdateFailed(format!("HTTP client error: {err}")))?;
        let release = fetch_release(&client, &self.release_api_url)
            .await
            .map_err(CoreError::AppUpdateFailed)?;

        let prepared = self.evaluate_release(release);
        match prepared {
            Some(p) => {
                let info = p.info.clone();
                *self.prepared.lock().expect("prepared poisoned") = Some(p);
                Ok(CheckOutcome::Available(info))
            }
            None => Ok(CheckOutcome::UpToDate),
        }
    }

    fn evaluate_release(&self, release: ReleaseJson) -> Option<PreparedUpdate> {
        if release.draft || release.prerelease {
            return None;
        }
        if !is_newer_version(&self.current_version, &release.tag_name) {
            return None;
        }
        let latest = release.tag_name.trim().trim_start_matches('v').to_string();
        let asset = platform_asset_name(&latest).and_then(|name| release.asset(&name).cloned());
        let sums = release.asset(APP_SUMS_ASSET_NAME).cloned();
        let can_auto_install = self.install_target.is_some() && asset.is_some() && sums.is_some();

        let info = AppUpdateInfo {
            current_version: self.current_version.clone(),
            latest_version: latest,
            release_notes: release.body.unwrap_or_default(),
            release_url: release.html_url,
            published_at: release.published_at,
            asset_size: asset.as_ref().and_then(|a| a.size),
            can_auto_install,
        };
        Some(PreparedUpdate {
            info,
            asset_name: asset.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
            asset_url: asset
                .as_ref()
                .map(|a| a.browser_download_url.clone())
                .unwrap_or_default(),
            sums_url: sums.map(|a| a.browser_download_url).unwrap_or_default(),
        })
    }

    /// Validate that a download may start; flips the busy flag on success.
    pub fn begin_download(&self) -> Result<AppUpdateInfo, CoreError> {
        let info = match self.state() {
            AppUpdateState::Available { info } => info,
            AppUpdateState::Failed {
                info: Some(info), ..
            } => info,
            AppUpdateState::Downloading { .. } => {
                return Err(CoreError::AppUpdateBlocked(
                    "The update is already downloading.".to_string(),
                ))
            }
            AppUpdateState::ReadyToInstall { .. } => {
                return Err(CoreError::AppUpdateBlocked(
                    "The update is already downloaded.".to_string(),
                ))
            }
            _ => {
                return Err(CoreError::AppUpdateBlocked(
                    "No update is available to download.".to_string(),
                ))
            }
        };
        if !info.can_auto_install {
            return Err(CoreError::AppUpdateBlocked(
                "This copy of Dabbler can't update itself. Download the new version from the release page."
                    .to_string(),
            ));
        }
        if !self.try_begin() {
            return Err(CoreError::AppUpdateBlocked(
                "An update check or download is already running.".to_string(),
            ));
        }
        Ok(info)
    }

    /// Download + verify the prepared asset. Must follow a successful `begin_download`.
    pub async fn run_download(
        &self,
        info: AppUpdateInfo,
        emit: &(dyn Fn(AppUpdateState) + Send + Sync),
    ) {
        let result = self.download_inner(&info, emit).await;
        match result {
            Ok(path) => {
                *self.downloaded_path.lock().expect("download path poisoned") = Some(path);
                self.set_state(AppUpdateState::ReadyToInstall { info }, emit);
            }
            Err(err) => {
                self.set_state(
                    AppUpdateState::Failed {
                        message: format!("Update download failed: {err}"),
                        info: Some(info),
                    },
                    emit,
                );
            }
        }
        self.end();
    }

    async fn download_inner(
        &self,
        info: &AppUpdateInfo,
        emit: &(dyn Fn(AppUpdateState) + Send + Sync),
    ) -> Result<PathBuf, CoreError> {
        let (asset_name, asset_url, sums_url) = {
            let guard = self.prepared.lock().expect("prepared poisoned");
            let p = guard.as_ref().ok_or_else(|| {
                CoreError::AppUpdateFailed("Update metadata is no longer available.".to_string())
            })?;
            (
                p.asset_name.clone(),
                p.asset_url.clone(),
                p.sums_url.clone(),
            )
        };

        self.set_state(
            AppUpdateState::Downloading {
                info: info.clone(),
                downloaded_bytes: 0,
                total_bytes: info.asset_size,
            },
            emit,
        );

        let client = http_client_builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .build()
            .map_err(|err| CoreError::AppUpdateFailed(format!("HTTP client error: {err}")))?;

        let sums_text = send(client.get(&sums_url))
            .await
            .map_err(CoreError::AppUpdateFailed)?
            .text()
            .await
            .map_err(|err| CoreError::AppUpdateFailed(format_error_chain(&err)))?;
        let expected_sha = parse_sha256_sums(&sums_text, &asset_name).ok_or_else(|| {
            CoreError::AppUpdateFailed(format!(
                "{APP_SUMS_ASSET_NAME} has no checksum for {asset_name}"
            ))
        })?;

        let _ = fs::remove_dir_all(&self.updates_dir);
        fs::create_dir_all(&self.updates_dir).map_err(|err| {
            CoreError::AppUpdateFailed(format!(
                "Could not create {}: {err}",
                self.updates_dir.display()
            ))
        })?;
        let final_path = self.updates_dir.join(&asset_name);
        let partial_path = self.updates_dir.join(format!("{asset_name}.partial"));

        let response = send(client.get(&asset_url))
            .await
            .map_err(CoreError::AppUpdateFailed)?;
        let total = response.content_length().or(info.asset_size);
        let report_progress = |downloaded_bytes| {
            self.set_state(
                AppUpdateState::Downloading {
                    info: info.clone(),
                    downloaded_bytes,
                    total_bytes: total,
                },
                emit,
            );
        };

        let mut last_emit = Instant::now();
        let downloaded = download_to_file(response, &partial_path, |downloaded| {
            if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL {
                last_emit = Instant::now();
                report_progress(downloaded);
            }
        })
        .await
        .map_err(CoreError::AppUpdateFailed)?;
        if let Some(expected_len) = total {
            if downloaded != expected_len {
                let _ = fs::remove_file(&partial_path);
                return Err(CoreError::AppUpdateFailed(format!(
                    "Downloaded {downloaded} bytes but expected {expected_len}."
                )));
            }
        }
        report_progress(downloaded);

        if let Err(err) = verify_file_sha256(&partial_path, &expected_sha) {
            let _ = fs::remove_file(&partial_path);
            return Err(CoreError::AppUpdateFailed(format!(
                "Checksum verification failed: {err}"
            )));
        }
        fs::rename(&partial_path, &final_path).map_err(|err| {
            let _ = fs::remove_file(&partial_path);
            CoreError::AppUpdateFailed(format!("Could not finalize download: {err}"))
        })?;
        Ok(final_path)
    }

    /// Install the verified download. Blocking (macOS copies a bundle); call off the UI thread.
    /// On success the caller must quit (and relaunch `relaunch_path` when present).
    pub fn install(
        &self,
        emit: &(dyn Fn(AppUpdateState) + Send + Sync),
    ) -> Result<AppUpdateInstallResult, CoreError> {
        let info = match self.state() {
            AppUpdateState::ReadyToInstall { info } => info,
            _ => {
                return Err(CoreError::AppUpdateBlocked(
                    "Download the update before installing it.".to_string(),
                ))
            }
        };
        let target = self.install_target.clone().ok_or_else(|| {
            CoreError::AppUpdateBlocked("This copy of Dabbler can't update itself.".to_string())
        })?;
        if !self.try_begin() {
            return Err(CoreError::AppUpdateBlocked(
                "An update operation is already running.".to_string(),
            ));
        }

        self.set_state(AppUpdateState::Installing { info: info.clone() }, emit);
        let downloaded = self
            .downloaded_path
            .lock()
            .expect("download path poisoned")
            .take()
            .filter(|path| path.is_file());
        let result = match downloaded {
            Some(path) => install::install_update(&target, &path, &self.updates_dir),
            None => Err(CoreError::AppUpdateFailed(
                "The downloaded file is missing.".to_string(),
            )),
        };
        // On success keep `Installing` so the UI stays locked while it quits.
        if let Err(err) = &result {
            self.set_state(
                AppUpdateState::Failed {
                    message: format!("Update install failed: {err}"),
                    info: Some(info),
                },
                emit,
            );
        }
        self.end();
        result
    }

    /// Forget an offered update (used by "Skip This Version").
    pub fn dismiss(&self, emit: &(dyn Fn(AppUpdateState) + Send + Sync)) {
        if matches!(
            self.state(),
            AppUpdateState::Available { .. } | AppUpdateState::Failed { .. }
        ) {
            self.set_state(AppUpdateState::Idle, emit);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
