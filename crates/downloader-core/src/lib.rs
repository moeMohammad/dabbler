pub mod app_update;
pub mod config;
pub mod cookies;
pub mod engine;
pub mod error;
pub mod history;
pub mod models;
pub mod queue;
pub mod service;
pub mod sidecars;

pub use app_update::CURRENT_APP_VERSION;
pub use config::AppPaths;
pub use engine::args::detect_target;
pub use error::CoreError;
pub use models::{
    AppSettings, AppUpdateInfo, AppUpdateInstallResult, AppUpdateState, BrowserInfo, BrowserKind,
    CookieConfig, DownloadRequest, DownloadTarget, DownloaderEvent, EventListener, HistoryEntry,
    JobSnapshot, JobState, SidecarHealth, SidecarStatus, ThemePreference, ToolVersionInfo,
    VideoResolution, YouTubeMode,
};
pub use service::DownloaderService;
