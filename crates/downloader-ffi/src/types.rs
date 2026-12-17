use downloader_core::{self as core, models::SETTINGS_SCHEMA_VERSION, CoreError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum DownloadTarget {
    YouTube,
    Instagram,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum YouTubeMode {
    Video,
    AudioMp3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum VideoResolution {
    P1080,
    P720,
    P480,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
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

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CookieConfig {
    None,
    FirefoxDefault,
    Browser { browser: BrowserKind },
    CookieFile { path: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum JobState {
    Queued,
    Preparing,
    Downloading,
    Processing,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SidecarHealth {
    Checking,
    Ready,
    Degraded,
    Missing,
    Updating,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct DownloadRequestDto {
    pub target: DownloadTarget,
    pub url: String,
    pub output_dir: Option<String>,
    pub youtube_mode: YouTubeMode,
    pub resolution: VideoResolution,
    pub cookies: CookieConfig,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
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
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_notes: String,
    pub release_url: String,
    pub published_at: Option<String>,
    pub asset_size: Option<u64>,
    pub can_auto_install: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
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
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AppUpdateInstallResult {
    pub relaunch_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct BrowserInfo {
    pub kind: BrowserKind,
    pub display_name: String,
    pub detected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ToolVersionInfo {
    pub name: String,
    pub available: bool,
    pub version: Option<String>,
    pub resolved_path: Option<String>,
    pub is_user_updated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SidecarStatusDto {
    pub health: SidecarHealth,
    pub yt_dlp: ToolVersionInfo,
    pub ffmpeg: ToolVersionInfo,
    pub deno: ToolVersionInfo,
    pub summary_message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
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

// ---------------------------------------------------------------------------
// Lossless conversions: enums
// ---------------------------------------------------------------------------

impl From<core::DownloadTarget> for DownloadTarget {
    fn from(value: core::DownloadTarget) -> Self {
        match value {
            core::DownloadTarget::YouTube => Self::YouTube,
            core::DownloadTarget::Instagram => Self::Instagram,
        }
    }
}

impl From<DownloadTarget> for core::DownloadTarget {
    fn from(value: DownloadTarget) -> Self {
        match value {
            DownloadTarget::YouTube => Self::YouTube,
            DownloadTarget::Instagram => Self::Instagram,
        }
    }
}

impl From<core::YouTubeMode> for YouTubeMode {
    fn from(value: core::YouTubeMode) -> Self {
        match value {
            core::YouTubeMode::Video => Self::Video,
            core::YouTubeMode::AudioMp3 => Self::AudioMp3,
        }
    }
}

impl From<YouTubeMode> for core::YouTubeMode {
    fn from(value: YouTubeMode) -> Self {
        match value {
            YouTubeMode::Video => Self::Video,
            YouTubeMode::AudioMp3 => Self::AudioMp3,
        }
    }
}

impl From<core::VideoResolution> for VideoResolution {
    fn from(value: core::VideoResolution) -> Self {
        match value {
            core::VideoResolution::P1080 => Self::P1080,
            core::VideoResolution::P720 => Self::P720,
            core::VideoResolution::P480 => Self::P480,
        }
    }
}

impl From<VideoResolution> for core::VideoResolution {
    fn from(value: VideoResolution) -> Self {
        match value {
            VideoResolution::P1080 => Self::P1080,
            VideoResolution::P720 => Self::P720,
            VideoResolution::P480 => Self::P480,
        }
    }
}

impl From<core::BrowserKind> for BrowserKind {
    fn from(value: core::BrowserKind) -> Self {
        match value {
            core::BrowserKind::Firefox => Self::Firefox,
            core::BrowserKind::Chrome => Self::Chrome,
            core::BrowserKind::Chromium => Self::Chromium,
            core::BrowserKind::Brave => Self::Brave,
            core::BrowserKind::Edge => Self::Edge,
            core::BrowserKind::Opera => Self::Opera,
            core::BrowserKind::Vivaldi => Self::Vivaldi,
            core::BrowserKind::Safari => Self::Safari,
        }
    }
}

impl From<BrowserKind> for core::BrowserKind {
    fn from(value: BrowserKind) -> Self {
        match value {
            BrowserKind::Firefox => Self::Firefox,
            BrowserKind::Chrome => Self::Chrome,
            BrowserKind::Chromium => Self::Chromium,
            BrowserKind::Brave => Self::Brave,
            BrowserKind::Edge => Self::Edge,
            BrowserKind::Opera => Self::Opera,
            BrowserKind::Vivaldi => Self::Vivaldi,
            BrowserKind::Safari => Self::Safari,
        }
    }
}

impl From<core::CookieConfig> for CookieConfig {
    fn from(value: core::CookieConfig) -> Self {
        match value {
            core::CookieConfig::None => Self::None,
            core::CookieConfig::FirefoxDefault => Self::FirefoxDefault,
            core::CookieConfig::Browser { browser } => Self::Browser {
                browser: browser.into(),
            },
            core::CookieConfig::CookieFile { path } => Self::CookieFile { path },
        }
    }
}

impl From<CookieConfig> for core::CookieConfig {
    fn from(value: CookieConfig) -> Self {
        match value {
            CookieConfig::None => Self::None,
            CookieConfig::FirefoxDefault => Self::FirefoxDefault,
            CookieConfig::Browser { browser } => Self::Browser {
                browser: browser.into(),
            },
            CookieConfig::CookieFile { path } => Self::CookieFile { path },
        }
    }
}

impl From<core::ThemePreference> for ThemePreference {
    fn from(value: core::ThemePreference) -> Self {
        match value {
            core::ThemePreference::System => Self::System,
            core::ThemePreference::Light => Self::Light,
            core::ThemePreference::Dark => Self::Dark,
        }
    }
}

impl From<ThemePreference> for core::ThemePreference {
    fn from(value: ThemePreference) -> Self {
        match value {
            ThemePreference::System => Self::System,
            ThemePreference::Light => Self::Light,
            ThemePreference::Dark => Self::Dark,
        }
    }
}

impl From<core::JobState> for JobState {
    fn from(value: core::JobState) -> Self {
        match value {
            core::JobState::Queued => Self::Queued,
            core::JobState::Preparing => Self::Preparing,
            core::JobState::Downloading => Self::Downloading,
            core::JobState::Processing => Self::Processing,
            core::JobState::Completed => Self::Completed,
            core::JobState::Failed => Self::Failed,
            core::JobState::Cancelled => Self::Cancelled,
        }
    }
}

impl From<JobState> for core::JobState {
    fn from(value: JobState) -> Self {
        match value {
            JobState::Queued => Self::Queued,
            JobState::Preparing => Self::Preparing,
            JobState::Downloading => Self::Downloading,
            JobState::Processing => Self::Processing,
            JobState::Completed => Self::Completed,
            JobState::Failed => Self::Failed,
            JobState::Cancelled => Self::Cancelled,
        }
    }
}

impl From<core::SidecarHealth> for SidecarHealth {
    fn from(value: core::SidecarHealth) -> Self {
        match value {
            core::SidecarHealth::Checking => Self::Checking,
            core::SidecarHealth::Ready => Self::Ready,
            core::SidecarHealth::Degraded => Self::Degraded,
            core::SidecarHealth::Missing => Self::Missing,
            core::SidecarHealth::Updating => Self::Updating,
        }
    }
}

impl From<SidecarHealth> for core::SidecarHealth {
    fn from(value: SidecarHealth) -> Self {
        match value {
            SidecarHealth::Checking => Self::Checking,
            SidecarHealth::Ready => Self::Ready,
            SidecarHealth::Degraded => Self::Degraded,
            SidecarHealth::Missing => Self::Missing,
            SidecarHealth::Updating => Self::Updating,
        }
    }
}

// ---------------------------------------------------------------------------
// Lossless conversions: records
// ---------------------------------------------------------------------------

impl From<DownloadRequestDto> for core::DownloadRequest {
    fn from(value: DownloadRequestDto) -> Self {
        Self {
            target: value.target.into(),
            url: value.url,
            output_dir: value.output_dir,
            youtube_mode: value.youtube_mode.into(),
            resolution: value.resolution.into(),
            cookies: value.cookies.into(),
        }
    }
}

impl From<core::DownloadRequest> for DownloadRequestDto {
    fn from(value: core::DownloadRequest) -> Self {
        Self {
            target: value.target.into(),
            url: value.url,
            output_dir: value.output_dir,
            youtube_mode: value.youtube_mode.into(),
            resolution: value.resolution.into(),
            cookies: value.cookies.into(),
        }
    }
}

impl From<core::JobSnapshot> for JobSnapshot {
    fn from(value: core::JobSnapshot) -> Self {
        Self {
            id: value.id,
            target: value.target.into(),
            url: value.url,
            title: value.title,
            format_summary: value.format_summary,
            output_dir: value.output_dir,
            output_files: value.output_files,
            state: value.state.into(),
            status_message: value.status_message,
            percent: value.percent,
            total_size: value.total_size,
            speed: value.speed,
            eta: value.eta,
            playlist_index: value.playlist_index,
            playlist_count: value.playlist_count,
            error: value.error,
            error_hint: value.error_hint,
            logs: value.logs,
            created_at_ms: value.created_at_ms,
        }
    }
}

impl From<JobSnapshot> for core::JobSnapshot {
    fn from(value: JobSnapshot) -> Self {
        Self {
            id: value.id,
            target: value.target.into(),
            url: value.url,
            title: value.title,
            format_summary: value.format_summary,
            output_dir: value.output_dir,
            output_files: value.output_files,
            state: value.state.into(),
            status_message: value.status_message,
            percent: value.percent,
            total_size: value.total_size,
            speed: value.speed,
            eta: value.eta,
            playlist_index: value.playlist_index,
            playlist_count: value.playlist_count,
            error: value.error,
            error_hint: value.error_hint,
            logs: value.logs,
            created_at_ms: value.created_at_ms,
        }
    }
}

impl From<core::AppSettings> for AppSettingsDto {
    fn from(value: core::AppSettings) -> Self {
        Self {
            output_dir: value.output_dir,
            theme: value.theme.into(),
            default_youtube_mode: value.default_youtube_mode.into(),
            default_youtube_resolution: value.default_youtube_resolution.into(),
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
            theme: value.theme.into(),
            default_youtube_mode: value.default_youtube_mode.into(),
            default_youtube_resolution: value.default_youtube_resolution.into(),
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

impl From<core::AppUpdateInfo> for AppUpdateInfo {
    fn from(v: core::AppUpdateInfo) -> Self {
        Self {
            current_version: v.current_version,
            latest_version: v.latest_version,
            release_notes: v.release_notes,
            release_url: v.release_url,
            published_at: v.published_at,
            asset_size: v.asset_size,
            can_auto_install: v.can_auto_install,
        }
    }
}

impl From<core::AppUpdateState> for AppUpdateState {
    fn from(v: core::AppUpdateState) -> Self {
        match v {
            core::AppUpdateState::Idle => Self::Idle,
            core::AppUpdateState::Checking => Self::Checking,
            core::AppUpdateState::UpToDate { current_version } => {
                Self::UpToDate { current_version }
            }
            core::AppUpdateState::Available { info } => Self::Available { info: info.into() },
            core::AppUpdateState::Downloading {
                info,
                downloaded_bytes,
                total_bytes,
            } => Self::Downloading {
                info: info.into(),
                downloaded_bytes,
                total_bytes,
            },
            core::AppUpdateState::ReadyToInstall { info } => {
                Self::ReadyToInstall { info: info.into() }
            }
            core::AppUpdateState::Installing { info } => Self::Installing { info: info.into() },
            core::AppUpdateState::Failed { message, info } => Self::Failed {
                message,
                info: info.map(Into::into),
            },
        }
    }
}

impl From<core::AppUpdateInstallResult> for AppUpdateInstallResult {
    fn from(v: core::AppUpdateInstallResult) -> Self {
        Self {
            relaunch_path: v.relaunch_path,
        }
    }
}

impl From<core::BrowserInfo> for BrowserInfo {
    fn from(value: core::BrowserInfo) -> Self {
        Self {
            kind: value.kind.into(),
            display_name: value.display_name,
            detected: value.detected,
        }
    }
}

impl From<BrowserInfo> for core::BrowserInfo {
    fn from(value: BrowserInfo) -> Self {
        Self {
            kind: value.kind.into(),
            display_name: value.display_name,
            detected: value.detected,
        }
    }
}

impl From<core::ToolVersionInfo> for ToolVersionInfo {
    fn from(value: core::ToolVersionInfo) -> Self {
        Self {
            name: value.name,
            available: value.available,
            version: value.version,
            resolved_path: value.resolved_path,
            is_user_updated: value.is_user_updated,
        }
    }
}

impl From<ToolVersionInfo> for core::ToolVersionInfo {
    fn from(value: ToolVersionInfo) -> Self {
        Self {
            name: value.name,
            available: value.available,
            version: value.version,
            resolved_path: value.resolved_path,
            is_user_updated: value.is_user_updated,
        }
    }
}

impl From<core::SidecarStatus> for SidecarStatusDto {
    fn from(value: core::SidecarStatus) -> Self {
        Self {
            health: value.health.into(),
            yt_dlp: value.yt_dlp.into(),
            ffmpeg: value.ffmpeg.into(),
            deno: value.deno.into(),
            summary_message: value.summary_message,
        }
    }
}

impl From<SidecarStatusDto> for core::SidecarStatus {
    fn from(value: SidecarStatusDto) -> Self {
        Self {
            health: value.health.into(),
            yt_dlp: value.yt_dlp.into(),
            ffmpeg: value.ffmpeg.into(),
            deno: value.deno.into(),
            summary_message: value.summary_message,
        }
    }
}

impl From<core::HistoryEntry> for HistoryEntryDto {
    fn from(value: core::HistoryEntry) -> Self {
        Self {
            id: value.id,
            target: value.target.into(),
            url: value.url,
            title: value.title,
            format_summary: value.format_summary,
            output_dir: value.output_dir,
            output_files: value.output_files,
            state: value.state.into(),
            error_message: value.error_message,
            used_cookies: value.used_cookies,
            created_at_ms: value.created_at_ms,
            finished_at_ms: value.finished_at_ms,
        }
    }
}

impl From<HistoryEntryDto> for core::HistoryEntry {
    fn from(value: HistoryEntryDto) -> Self {
        Self {
            id: value.id,
            target: value.target.into(),
            url: value.url,
            title: value.title,
            format_summary: value.format_summary,
            output_dir: value.output_dir,
            output_files: value.output_files,
            state: value.state.into(),
            error_message: value.error_message,
            used_cookies: value.used_cookies,
            created_at_ms: value.created_at_ms,
            finished_at_ms: value.finished_at_ms,
        }
    }
}

// ---------------------------------------------------------------------------
// Error mapping
// ---------------------------------------------------------------------------

impl From<CoreError> for FfiError {
    fn from(err: CoreError) -> Self {
        match err {
            CoreError::InvalidUrl(message) => Self::InvalidUrl { message },
            CoreError::InvalidOptions(message)
            | CoreError::CookieDatabaseLocked(message)
            | CoreError::CookieDecryptionFailed(message) => Self::InvalidOptions { message },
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
            CoreError::ExtractorFailed { message, hint } => {
                let full_message = match hint {
                    Some(h) if !h.trim().is_empty() => format!("{message} ({h})"),
                    _ => message,
                };
                Self::Internal {
                    message: full_message,
                }
            }
            CoreError::Cancelled => Self::Internal {
                message: "Download cancelled".to_string(),
            },
            CoreError::Storage(message) | CoreError::InternalIo(message) => {
                Self::Internal { message }
            }
        }
    }
}
