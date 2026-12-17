use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const SETTINGS_SCHEMA_VERSION: u32 = 1;
pub const MAX_LOG_LINES_PER_JOB: usize = 2_000;
pub const MIN_CONCURRENT_DOWNLOADS: u8 = 1;
pub const MAX_CONCURRENT_DOWNLOADS: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadTarget {
    YouTube,
    Instagram,
}

impl DownloadTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::YouTube => "youtube",
            Self::Instagram => "instagram",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::Instagram => "Instagram",
        }
    }

    pub fn from_storage_str(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "youtube" => Some(Self::YouTube),
            "instagram" => Some(Self::Instagram),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum YouTubeMode {
    #[default]
    #[serde(rename = "video")]
    Video,
    #[serde(rename = "audio")]
    AudioMp3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VideoResolution {
    #[default]
    #[serde(rename = "1080")]
    P1080,
    #[serde(rename = "720")]
    P720,
    #[serde(rename = "480")]
    P480,
}

impl VideoResolution {
    pub fn as_height_str(self) -> &'static str {
        match self {
            Self::P1080 => "1080",
            Self::P720 => "720",
            Self::P480 => "480",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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

impl BrowserKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Firefox => "firefox",
            Self::Chrome => "chrome",
            Self::Chromium => "chromium",
            Self::Brave => "brave",
            Self::Edge => "edge",
            Self::Opera => "opera",
            Self::Vivaldi => "vivaldi",
            Self::Safari => "safari",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Firefox => "Firefox",
            Self::Chrome => "Google Chrome",
            Self::Chromium => "Chromium",
            Self::Brave => "Brave",
            Self::Edge => "Microsoft Edge",
            Self::Opera => "Opera",
            Self::Vivaldi => "Vivaldi",
            Self::Safari => "Safari",
        }
    }

    pub fn is_chromium(self) -> bool {
        matches!(
            self,
            Self::Chrome | Self::Chromium | Self::Brave | Self::Edge | Self::Opera | Self::Vivaldi
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CookieConfig {
    #[default]
    None,
    FirefoxDefault,
    Browser {
        browser: BrowserKind,
    },
    CookieFile {
        path: String,
    },
}

impl CookieConfig {
    pub fn uses_cookies(&self) -> bool {
        !matches!(self, Self::None)
    }
}

/// Internal resolved cookie source passed directly to `yt-dlp`.
/// Never contains raw cookie contents or decrypted secrets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CookieSource {
    Browser {
        browser: BrowserKind,
        profile: Option<PathBuf>,
    },
    CookieFile {
        path: PathBuf,
    },
}

impl CookieSource {
    pub fn browser(&self) -> Option<BrowserKind> {
        match self {
            Self::Browser { browser, .. } => Some(*browser),
            Self::CookieFile { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    Queued,
    Preparing,
    Downloading,
    Processing,
    Completed,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn is_active(self) -> bool {
        matches!(self, Self::Preparing | Self::Downloading | Self::Processing)
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }

    pub fn as_history_status(self) -> Option<&'static str> {
        match self {
            Self::Completed => Some("completed"),
            Self::Failed => Some("failed"),
            Self::Cancelled => Some("cancelled"),
            _ => None,
        }
    }

    pub fn from_history_status(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "completed" => Some(Self::Completed),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SidecarHealth {
    Checking,
    Ready,
    Degraded,
    Missing,
    Updating,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadRequest {
    pub target: DownloadTarget,
    pub url: String,
    pub output_dir: Option<String>,
    pub youtube_mode: YouTubeMode,
    pub resolution: VideoResolution,
    pub cookies: CookieConfig,
}

impl DownloadRequest {
    pub fn format_summary(&self) -> String {
        match self.target {
            DownloadTarget::YouTube => match self.youtube_mode {
                YouTubeMode::Video => format!("MP4 {}p", self.resolution.as_height_str()),
                YouTubeMode::AudioMp3 => "MP3 192k".to_string(),
            },
            DownloadTarget::Instagram => "Instagram Media".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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

fn default_schema_version() -> u32 {
    SETTINGS_SCHEMA_VERSION
}

fn default_max_concurrent_downloads() -> u8 {
    1
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub output_dir: String,
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default)]
    pub default_youtube_mode: YouTubeMode,
    #[serde(default)]
    pub default_youtube_resolution: VideoResolution,
    #[serde(default)]
    pub default_use_firefox_cookies: bool,
    #[serde(default = "default_max_concurrent_downloads")]
    pub max_concurrent_downloads: u8,
    #[serde(default = "default_true")]
    pub auto_check_yt_dlp_updates: bool,
    #[serde(default = "default_true")]
    pub auto_detect_url_target: bool,
    #[serde(default)]
    pub allow_system_binaries: bool,
    /// Check GitHub Releases for a newer Dabbler build on launch and periodically.
    #[serde(default = "default_true")]
    pub auto_check_app_updates: bool,
    /// Version the user chose to skip; automatic checks stay quiet about it.
    /// Core-managed (set via `skip_app_update_version`), not exposed through the FFI DTO.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skipped_app_version: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            output_dir: String::new(),
            theme: ThemePreference::System,
            default_youtube_mode: YouTubeMode::Video,
            default_youtube_resolution: VideoResolution::P1080,
            default_use_firefox_cookies: false,
            max_concurrent_downloads: 1,
            auto_check_yt_dlp_updates: true,
            auto_detect_url_target: true,
            allow_system_binaries: false,
            auto_check_app_updates: true,
            skipped_app_version: None,
        }
    }
}

impl AppSettings {
    pub fn normalized(mut self, fallback_output_dir: &str) -> Self {
        self.schema_version = SETTINGS_SCHEMA_VERSION;
        if self.output_dir.trim().is_empty() {
            self.output_dir = fallback_output_dir.to_string();
        } else {
            self.output_dir = self.output_dir.trim().to_string();
        }
        self.max_concurrent_downloads = self
            .max_concurrent_downloads
            .clamp(MIN_CONCURRENT_DOWNLOADS, MAX_CONCURRENT_DOWNLOADS);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserInfo {
    pub kind: BrowserKind,
    pub display_name: String,
    pub detected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolVersionInfo {
    pub name: String,
    pub available: bool,
    pub version: Option<String>,
    pub resolved_path: Option<String>,
    pub is_user_updated: bool,
}

impl ToolVersionInfo {
    pub fn missing(name: &str) -> Self {
        Self {
            name: name.to_string(),
            available: false,
            version: None,
            resolved_path: None,
            is_user_updated: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidecarStatus {
    pub health: SidecarHealth,
    pub yt_dlp: ToolVersionInfo,
    pub ffmpeg: ToolVersionInfo,
    pub deno: ToolVersionInfo,
    pub summary_message: String,
}

impl SidecarStatus {
    pub fn checking() -> Self {
        Self {
            health: SidecarHealth::Checking,
            yt_dlp: ToolVersionInfo::missing("yt-dlp"),
            ffmpeg: ToolVersionInfo::missing("ffmpeg"),
            deno: ToolVersionInfo::missing("deno"),
            summary_message: "Checking media tools...".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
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

#[derive(Clone, Debug, PartialEq)]
pub enum DownloaderEvent {
    JobUpdated { job: JobSnapshot },
    JobLogAppended { job_id: String, line: String },
    FileCommitted { job_id: String, final_path: String },
    QueueChanged { jobs: Vec<JobSnapshot> },
    SidecarStatusChanged { status: SidecarStatus },
    SettingsChanged { settings: AppSettings },
    HistoryChanged,
    AppUpdateStateChanged { state: AppUpdateState },
}

/// Details of a newer Dabbler release published on GitHub Releases.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    /// Release body (Markdown) from GitHub.
    pub release_notes: String,
    /// Human-facing release page (`html_url`).
    pub release_url: String,
    pub published_at: Option<String>,
    /// Size in bytes of the platform installer asset, when one exists.
    pub asset_size: Option<u64>,
    /// `true` when this build can download and install the update itself
    /// (macOS `.app` in a writable folder, Windows Inno Setup install, Linux AppImage).
    /// `false` means the UI should send the user to `release_url` instead.
    pub can_auto_install: bool,
}

/// App self-update lifecycle, pushed to UIs via `DownloaderEvent::AppUpdateStateChanged`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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

/// What the UI must do after `install_app_update` succeeds. The UI must always quit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppUpdateInstallResult {
    /// Path to launch after this process exits (macOS `.app` bundle or Linux AppImage).
    /// `None` on Windows: the silent installer relaunches Dabbler itself.
    pub relaunch_path: Option<String>,
}

/// Push event callback implemented by platform UI bridges (Swift, C#, GTK4).
pub trait EventListener: Send + Sync + 'static {
    fn on_event(&self, event: DownloaderEvent);
}

pub fn now_epoch_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
