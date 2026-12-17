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

pub use app_update::{AppUpdater, CURRENT_APP_VERSION};
pub use config::{
    default_output_dir, ensure_dir_writable, expand_tilde, load_settings, resolve_output_dir,
    save_settings, AppPaths,
};
pub use cookies::specs::TargetOs;
pub use cookies::{resolve_cookie_config, supported_browsers, validate_exclusive_cookie_inputs};
pub use engine::args::{build_yt_dlp_args, detect_target, validate_url};
pub use engine::hints::derive_error_hint;
pub use engine::progress::{parse_stderr_line, parse_stdout_line, strip_ansi};
pub use engine::staging::{
    commit_staged_file, resolve_unique_stem, resolve_unique_stem_with_case, strip_staged_prefix,
    sweep_orphaned_staging_dirs, StagingGuard,
};
pub use error::CoreError;
pub use history::HistoryStore;
pub use models::{
    AppSettings, AppUpdateInfo, AppUpdateInstallResult, AppUpdateState, BrowserInfo, BrowserKind,
    CookieConfig, CookieSource, DownloadRequest, DownloadTarget, DownloaderEvent, EventListener,
    HistoryEntry, JobSnapshot, JobState, SidecarHealth, SidecarStatus, ThemePreference,
    ToolVersionInfo, VideoResolution, YouTubeMode,
};
pub use service::DownloaderService;
pub use sidecars::SidecarManager;
