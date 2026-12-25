use downloader_core::{self as core, models::SETTINGS_SCHEMA_VERSION, CoreError};
pub use downloader_core::{
    AppUpdateInfo, AppUpdateInstallResult, AppUpdateState, BrowserInfo, BrowserKind, CookieConfig,
    DownloadTarget, JobSnapshot, JobState, SidecarHealth, ThemePreference, ToolVersionInfo,
    VideoResolution, YouTubeMode,
};

// The `remote` definitions below describe core types to UniFFI. They must list the same fields and
// variants as the core type; the compiler checks this.
pub type DownloadRequestDto = core::DownloadRequest;
pub type SidecarStatusDto = core::SidecarStatus;
pub type HistoryEntryDto = core::HistoryEntry;

#[uniffi::remote(Enum)]
pub enum DownloadTarget {
    YouTube,
    Instagram,
}

#[uniffi::remote(Enum)]
pub enum YouTubeMode {
    Video,
    AudioMp3,
}

#[uniffi::remote(Enum)]
pub enum VideoResolution {
    P1080,
    P720,
    P480,
}

#[uniffi::remote(Enum)]
pub enum BrowserKind {
    Firefox,
    Chrome,
    Chromium,
    Brave,
    Edge,
    Opera,
    Vivaldi,
    Safari,
}

#[uniffi::remote(Enum)]
pub enum CookieConfig {
    None,
    FirefoxDefault,
    Browser { browser: BrowserKind },
    CookieFile { path: String },
}

#[uniffi::remote(Enum)]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

#[uniffi::remote(Enum)]
pub enum JobState {
    Queued,
    Preparing,
    Downloading,
    Processing,
    Completed,
    Failed,
    Cancelled,
}

#[uniffi::remote(Enum)]
pub enum SidecarHealth {
    Checking,
    Ready,
    Degraded,
    Missing,
    Updating,
}

#[uniffi::remote(Record)]
pub struct DownloadRequestDto {
    pub target: DownloadTarget,
    pub url: String,
    pub output_dir: Option<String>,
    pub youtube_mode: YouTubeMode,
    pub resolution: VideoResolution,
    pub cookies: CookieConfig,
}

#[uniffi::remote(Record)]
pub struct JobSnapshot {
    pub id: String,
    pub target: DownloadTarget,
    pub url: String,
    pub title: Option<String>,
    pub format_summary: String,
    pub output_dir: String,
    pub output_files: Vec<String>,
    pub state: JobState,
    pub status_message: String,
    pub percent: Option<f32>,
    pub total_size: Option<String>,
    pub speed: Option<String>,
    pub eta: Option<String>,
    pub playlist_index: Option<u32>,
    pub playlist_count: Option<u32>,
    pub error: Option<String>,
    pub error_hint: Option<String>,
    pub logs: Vec<String>,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AppSettingsDto {
    pub output_dir: String,
    pub theme: ThemePreference,
    pub default_youtube_mode: YouTubeMode,
    pub default_youtube_resolution: VideoResolution,
    pub default_use_firefox_cookies: bool,
    pub max_concurrent_downloads: u8,
    pub auto_check_yt_dlp_updates: bool,
    pub auto_detect_url_target: bool,
    pub allow_system_binaries: bool,
    pub auto_check_app_updates: bool,
}

/// Mirrors `downloader_core::AppUpdateInfo` (see docs/specs/APP_UPDATES.md).
#[uniffi::remote(Record)]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_notes: String,
    pub release_url: String,
    pub published_at: Option<String>,
    pub asset_size: Option<u64>,
    pub can_auto_install: bool,
}

#[uniffi::remote(Enum)]
pub enum AppUpdateState {
    Idle,
    Checking,
    UpToDate {
        current_version: String,
    },
    Available {
        info: AppUpdateInfo,
    },
    Downloading {
        info: AppUpdateInfo,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
    },
    ReadyToInstall {
        info: AppUpdateInfo,
    },
    Installing {
        info: AppUpdateInfo,
    },
    Failed {
        message: String,
        info: Option<AppUpdateInfo>,
    },
}

/// After a successful `install_app_update` the UI must quit; when `relaunch_path` is set it
/// launches that path first (macOS `.app` / Linux AppImage). Windows' installer relaunches itself.
#[uniffi::remote(Record)]
pub struct AppUpdateInstallResult {
    pub relaunch_path: Option<String>,
}

#[uniffi::remote(Record)]
pub struct BrowserInfo {
    pub kind: BrowserKind,
    pub display_name: String,
    pub detected: bool,
}

#[uniffi::remote(Record)]
pub struct ToolVersionInfo {
    pub name: String,
    pub available: bool,
    pub version: Option<String>,
    pub resolved_path: Option<String>,
    pub is_user_updated: bool,
}

#[uniffi::remote(Record)]
pub struct SidecarStatusDto {
    pub health: SidecarHealth,
    pub yt_dlp: ToolVersionInfo,
    pub ffmpeg: ToolVersionInfo,
    pub deno: ToolVersionInfo,
    pub summary_message: String,
}

#[uniffi::remote(Record)]
pub struct HistoryEntryDto {
    pub id: String,
    pub target: DownloadTarget,
    pub url: String,
    pub title: Option<String>,
    pub format_summary: String,
    pub output_dir: String,
    pub output_files: Vec<String>,
    pub state: JobState,
    pub error_message: Option<String>,
    pub used_cookies: bool,
    pub created_at_ms: i64,
    pub finished_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    #[error("{message}")]
    InvalidUrl { message: String },
    #[error("{message}")]
    InvalidOptions { message: String },
    #[error("{message}")]
    OutputDirectoryUnavailable { message: String },
    #[error("{message}")]
    SidecarUnavailable { message: String },
    #[error("{message}")]
    JobNotFound { message: String },
    #[error("{message}")]
    UpdateBlocked { message: String },
    #[error("{message}")]
    Internal { message: String },
}

impl From<core::AppSettings> for AppSettingsDto {
    fn from(value: core::AppSettings) -> Self {
        Self {
            output_dir: value.output_dir,
            theme: value.theme,
            default_youtube_mode: value.default_youtube_mode,
            default_youtube_resolution: value.default_youtube_resolution,
            default_use_firefox_cookies: value.default_use_firefox_cookies,
            max_concurrent_downloads: value.max_concurrent_downloads,
            auto_check_yt_dlp_updates: value.auto_check_yt_dlp_updates,
            auto_detect_url_target: value.auto_detect_url_target,
            allow_system_binaries: value.allow_system_binaries,
            auto_check_app_updates: value.auto_check_app_updates,
        }
    }
}

impl From<AppSettingsDto> for core::AppSettings {
    fn from(value: AppSettingsDto) -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            output_dir: value.output_dir,
            theme: value.theme,
            default_youtube_mode: value.default_youtube_mode,
            default_youtube_resolution: value.default_youtube_resolution,
            default_use_firefox_cookies: value.default_use_firefox_cookies,
            max_concurrent_downloads: value.max_concurrent_downloads,
            auto_check_yt_dlp_updates: value.auto_check_yt_dlp_updates,
            auto_detect_url_target: value.auto_detect_url_target,
            allow_system_binaries: value.allow_system_binaries,
            auto_check_app_updates: value.auto_check_app_updates,
            // Core-managed; `DownloaderService::update_settings` preserves the stored value.
            skipped_app_version: None,
        }
    }
}

impl From<CoreError> for FfiError {
    fn from(err: CoreError) -> Self {
        match err {
            CoreError::InvalidUrl(message) => Self::InvalidUrl { message },
            CoreError::InvalidOptions(message) => Self::InvalidOptions { message },
            CoreError::OutputDirectoryUnavailable(message) => {
                Self::OutputDirectoryUnavailable { message }
            }
            CoreError::SidecarMissing(message)
            | CoreError::SidecarCorrupt(message)
            | CoreError::SidecarUpdateFailed(message) => Self::SidecarUnavailable { message },
            CoreError::JobNotFound(message) => Self::JobNotFound { message },
            CoreError::SidecarUpdateBlocked(message) | CoreError::AppUpdateBlocked(message) => {
                Self::UpdateBlocked { message }
            }
            CoreError::AppUpdateFailed(message) => Self::Internal { message },
            CoreError::Storage(message) | CoreError::InternalIo(message) => {
                Self::Internal { message }
            }
        }
    }
}
