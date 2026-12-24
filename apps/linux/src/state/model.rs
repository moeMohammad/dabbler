//! Pure-Rust, GTK-free UI presenter state and formatting helpers for the Linux frontend.
//!
//! All domain logic (URL validation, target detection, cookie profile discovery, sidecar
//! execution, settings/history persistence) remains strictly inside `downloader-core`.
//! This module only manages presentation state, visual mutual-exclusivity rules, sorting,
//! and display strings matching `docs/specs/UI_UX_SPEC.md` (Quiet Workbench) and
//! `docs/platforms/LINUX.md`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use downloader_core::{
    AppSettings, AppUpdateState, BrowserInfo, BrowserKind, CookieConfig, DownloadRequest,
    DownloadTarget, HistoryEntry, JobSnapshot, JobState, SidecarHealth, SidecarStatus,
    ThemePreference, ToolVersionInfo, VideoResolution, YouTubeMode,
};

pub const APP_ID: &str = "io.github.moemohammad.Dabbler";
pub const RESOURCE_PREFIX: &str = "/io/github/moemohammad/Dabbler";

/// Selection inside the collapsible Advanced Cookies section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AdvancedCookieMode {
    #[default]
    None,
    OtherBrowser,
    CookieFile,
}

impl AdvancedCookieMode {
    pub fn from_index(index: u32) -> Self {
        match index {
            1 => Self::OtherBrowser,
            2 => Self::CookieFile,
            _ => Self::None,
        }
    }

    pub fn to_index(self) -> u32 {
        match self {
            Self::None => 0,
            Self::OtherBrowser => 1,
            Self::CookieFile => 2,
        }
    }
}

/// Pure-UI filter selection for the Downloads sidebar (`All` · `Active` · `History`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QueueFilter {
    #[default]
    All,
    Active,
    History,
}

/// Live item counts displayed on the `All` · `Active` · `History` sidebar tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueueFilterCounts {
    pub all: usize,
    pub active: usize,
    pub history: usize,
}

/// Restrained syntax tint category for ANSI-stripped activity log lines
/// (errors and warnings only — no multi-color rainbow syntax highlighting).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalLineKind {
    Default,
    Warning,
    Error,
}

impl TerminalLineKind {
    /// GTK `TextTag` name associated with this category (`None` uses calm default log text color).
    pub fn tag_name(self) -> Option<&'static str> {
        match self {
            Self::Default => None,
            Self::Warning => Some("log-warning"),
            Self::Error => Some("log-error"),
        }
    }
}

/// Visual state of the quiet header Tool Readiness indicator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolChipView {
    pub label: String,
    pub short_label: &'static str,
    pub tooltip: String,
    pub css_class: &'static str,
    pub spinning: bool,
    pub is_issue: bool,
}

/// Visual state of the Minimal Transfer Status section.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusCardView {
    pub is_idle: bool,
    pub job_title: String,
    pub job_state: Option<JobState>,
    pub phase_label: String,
    pub pill_label: &'static str,
    pub pill_css_class: &'static str,
    pub percent_text: String,
    pub percent_is_active: bool,
    pub progress_fraction: Option<f64>,
    pub progress_pulse: bool,
    pub progress_css_class: &'static str,
    pub meta_line: String,
    pub show_cancel: bool,
    pub show_reveal: bool,
    pub show_header_retry: bool,
    pub show_firefox_cookie_retry: bool,
    pub reveal_file: Option<String>,
    pub reveal_output_dir: Option<String>,
    pub error_summary: Option<String>,
    pub error_hint: Option<String>,
    pub active_job_id: Option<String>,
    pub retry_job_id: Option<String>,
}

/// Unified row model for the right Downloads sidebar.
#[derive(Clone, Debug, PartialEq)]
pub struct QueueRowItem {
    pub id: String,
    pub is_live_job: bool,
    pub target: DownloadTarget,
    pub title: String,
    pub url: String,
    pub format_summary: String,
    pub state: JobState,
    pub pill_label: &'static str,
    pub pill_css_class: &'static str,
    pub status_text: String,
    pub status_css_class: &'static str,
    pub show_error_dot: bool,
    /// `None` while active means there is no measurable progress (indeterminate).
    pub progress_fraction: Option<f64>,
    pub show_micro_progress: bool,
    pub primary_file: Option<String>,
    pub output_dir: String,
    pub created_at_ms: i64,
    pub can_cancel: bool,
    pub can_reveal: bool,
    pub can_copy_url: bool,
    pub can_retry: bool,
    pub can_remove: bool,
}

/// Full UI state model synchronized with `DownloaderService`.
#[derive(Clone, Debug)]
pub struct UiModel {
    pub target: DownloadTarget,
    pub url_input: String,
    pub youtube_mode: YouTubeMode,
    pub resolution: VideoResolution,
    pub firefox_cookies: bool,
    pub advanced_cookie_mode: AdvancedCookieMode,
    pub selected_other_browser: Option<BrowserKind>,
    pub cookie_file_path: String,
    pub output_dir: String,
    pub form_error: Option<String>,
    pub settings: AppSettings,
    pub browsers: Vec<BrowserInfo>,
    pub sidecar_status: SidecarStatus,
    pub jobs: Vec<JobSnapshot>,
    pub history: Vec<HistoryEntry>,
    pub queue_filter: QueueFilter,
    pub downloads_sidebar_open: bool,
    pub selected_log_job_id: Option<String>,
    pub activity_log_expanded: bool,
    pub is_flatpak: bool,
    /// Self-update state from `DownloaderEvent::AppUpdateStateChanged` (`docs/specs/APP_UPDATES.md`).
    pub app_update: AppUpdateState,
    pub current_app_version: String,
    /// Version whose banner the user closed this session.
    pub update_dismissed_version: Option<String>,
    /// Install refusal (e.g. active downloads) shown inside the banner.
    pub update_inline_error: Option<String>,
}

impl UiModel {
    pub fn new(
        settings: AppSettings,
        browsers: Vec<BrowserInfo>,
        sidecar_status: SidecarStatus,
        jobs: Vec<JobSnapshot>,
        history: Vec<HistoryEntry>,
        is_flatpak: bool,
    ) -> Self {
        let default_other_browser = alternate_browsers(&browsers)
            .into_iter()
            .find(|b| b.detected)
            .or_else(|| alternate_browsers(&browsers).into_iter().next())
            .map(|b| b.kind);

        Self {
            target: DownloadTarget::YouTube,
            url_input: String::new(),
            youtube_mode: settings.default_youtube_mode,
            resolution: settings.default_youtube_resolution,
            firefox_cookies: settings.default_use_firefox_cookies,
            advanced_cookie_mode: AdvancedCookieMode::None,
            selected_other_browser: default_other_browser,
            cookie_file_path: String::new(),
            output_dir: settings.output_dir.clone(),
            form_error: None,
            settings,
            browsers,
            sidecar_status,
            jobs,
            history,
            queue_filter: QueueFilter::All,
            downloads_sidebar_open: false,
            selected_log_job_id: None,
            activity_log_expanded: false,
            is_flatpak,
            app_update: AppUpdateState::Idle,
            current_app_version: downloader_core::CURRENT_APP_VERSION.to_string(),
            update_dismissed_version: None,
            update_inline_error: None,
        }
    }

    /// Apply updated settings from `DownloaderService`, syncing the displayed output dir.
    pub fn apply_settings(&mut self, settings: AppSettings) {
        self.output_dir = settings.output_dir.clone();
        self.settings = settings;
    }

    /// Switch tabs manually, clearing stale inline form validation errors.
    pub fn set_target(&mut self, target: DownloadTarget) {
        self.target = target;
        self.form_error = None;
    }

    /// Update URL input and optionally auto-switch source tab using `downloader-core`'s detected
    /// target. Returns a user-facing toast message if an automatic tab switch occurred.
    pub fn set_url_with_detected(
        &mut self,
        url: String,
        detected: Option<DownloadTarget>,
    ) -> Option<String> {
        self.url_input = url;
        self.form_error = None;
        if self.settings.auto_detect_url_target {
            if let Some(target) = detected {
                if target != self.target {
                    self.target = target;
                    return Some(format!("Switched to {}", target.display_name()));
                }
            }
        }
        None
    }

    /// Quiet inline muted suffix appended to `Advanced cookies` when an alternate cookie source
    /// is configured (no bordered badge).
    pub fn advanced_cookies_suffix(&self) -> Option<String> {
        if self.firefox_cookies {
            return None;
        }
        match self.advanced_cookie_mode {
            AdvancedCookieMode::None => None,
            AdvancedCookieMode::OtherBrowser => self
                .selected_other_browser
                .map(|b| format!("· {}", b.display_name())),
            AdvancedCookieMode::CookieFile => {
                let trimmed = self.cookie_file_path.trim();
                let name = if trimmed.is_empty() {
                    "cookies.txt"
                } else {
                    Path::new(trimmed)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or("cookies.txt")
                };
                Some(format!("· {name}"))
            }
        }
    }

    /// Load a historical URL back into the capture bar for editing or re-downloading.
    pub fn load_url_from_history(&mut self, target: DownloadTarget, url: String) {
        self.target = target;
        self.url_input = url;
        self.form_error = None;
    }

    /// 1-click error recovery: enables `Firefox cookies` (resetting Advanced Cookies to `None`
    /// for visual mutual exclusivity) and builds a re-enqueue `DownloadRequest` using
    /// `CookieConfig::FirefoxDefault` for the specified failed job.
    pub fn switch_to_firefox_cookies_and_retry(&mut self, job_id: &str) -> Option<DownloadRequest> {
        let job = self.jobs.iter().find(|j| j.id == job_id)?.clone();
        self.set_firefox_cookies(true);
        self.target = job.target;

        let (youtube_mode, resolution) = infer_youtube_options_from_format_summary(
            &job.format_summary,
            self.youtube_mode,
            self.resolution,
        );
        if job.target == DownloadTarget::YouTube {
            self.youtube_mode = youtube_mode;
            self.resolution = resolution;
        }

        let trimmed_out = job.output_dir.trim();
        let output_dir = if trimmed_out.is_empty() {
            let fallback = self.output_dir.trim();
            if fallback.is_empty() {
                None
            } else {
                Some(fallback.to_string())
            }
        } else {
            Some(trimmed_out.to_string())
        };

        Some(DownloadRequest {
            target: job.target,
            url: job.url,
            output_dir,
            youtube_mode,
            resolution,
            cookies: CookieConfig::FirefoxDefault,
        })
    }

    pub fn set_youtube_mode(&mut self, mode: YouTubeMode) {
        self.youtube_mode = mode;
        self.form_error = None;
    }

    pub fn set_resolution(&mut self, resolution: VideoResolution) {
        self.resolution = resolution;
        self.form_error = None;
    }

    /// Whether the YouTube Format selector should be visible.
    pub fn show_youtube_format(&self) -> bool {
        self.target == DownloadTarget::YouTube
    }

    /// Whether the YouTube Resolution control should be visible.
    /// Hidden on Instagram tab and hidden when Audio MP3 mode is selected.
    pub fn show_youtube_resolution(&self) -> bool {
        self.target == DownloadTarget::YouTube && self.youtube_mode == YouTubeMode::Video
    }

    /// Toggle top-level `Firefox cookies` checkbox.
    /// Enforces visual mutual exclusivity: checking Firefox resets Advanced Cookies to `None`.
    pub fn set_firefox_cookies(&mut self, enabled: bool) {
        self.firefox_cookies = enabled;
        if enabled {
            self.advanced_cookie_mode = AdvancedCookieMode::None;
        }
        self.form_error = None;
    }

    /// Change Advanced Cookies mode.
    /// Choosing `OtherBrowser` or `CookieFile` unchecks top-level `Firefox cookies`.
    pub fn set_advanced_cookie_mode(&mut self, mode: AdvancedCookieMode) {
        self.advanced_cookie_mode = mode;
        if mode != AdvancedCookieMode::None {
            self.firefox_cookies = false;
        }
        self.form_error = None;
    }

    /// Select an alternate browser in Advanced Cookies.
    pub fn set_other_browser(&mut self, browser: BrowserKind) {
        self.selected_other_browser = Some(browser);
        if self.advanced_cookie_mode == AdvancedCookieMode::OtherBrowser {
            self.firefox_cookies = false;
        }
        self.form_error = None;
    }

    /// Pick a `cookies.txt` path in Advanced Cookies and activate `CookieFile` mode.
    pub fn set_cookie_file_path(&mut self, path: String) {
        let trimmed = path.trim().to_string();
        self.cookie_file_path = trimmed.clone();
        if !trimmed.is_empty() {
            self.advanced_cookie_mode = AdvancedCookieMode::CookieFile;
            self.firefox_cookies = false;
        }
        self.form_error = None;
    }

    /// Clear `cookies.txt` selection.
    pub fn clear_cookie_file(&mut self) {
        self.cookie_file_path.clear();
        if self.advanced_cookie_mode == AdvancedCookieMode::CookieFile {
            self.advanced_cookie_mode = AdvancedCookieMode::None;
        }
        self.form_error = None;
    }

    /// Build the mutually exclusive `CookieConfig` to send to `DownloaderService`.
    pub fn effective_cookie_config(&self) -> CookieConfig {
        if self.firefox_cookies {
            return CookieConfig::FirefoxDefault;
        }
        match self.advanced_cookie_mode {
            AdvancedCookieMode::None => CookieConfig::None,
            AdvancedCookieMode::OtherBrowser => match self.selected_other_browser {
                Some(browser) => CookieConfig::Browser { browser },
                None => CookieConfig::None,
            },
            AdvancedCookieMode::CookieFile => CookieConfig::CookieFile {
                path: self.cookie_file_path.clone(),
            },
        }
    }

    /// Build a `DownloadRequest` from current form state. Validation is performed by
    /// `downloader-core` when enqueued.
    pub fn build_download_request(&self) -> DownloadRequest {
        let trimmed_out = self.output_dir.trim();
        DownloadRequest {
            target: self.target,
            url: self.url_input.clone(),
            output_dir: if trimmed_out.is_empty() {
                None
            } else {
                Some(trimmed_out.to_string())
            },
            youtube_mode: self.youtube_mode,
            resolution: self.resolution,
            cookies: self.effective_cookie_config(),
        }
    }

    /// Alternate browsers exposed inside the Advanced Cookies dropdown (non-Firefox browsers,
    /// preserving core's `detected` hints and platform filtering).
    pub fn alternate_browsers(&self) -> Vec<BrowserInfo> {
        alternate_browsers(&self.browsers)
    }

    /// Formatted browser labels for the Advanced Cookies dropdown.
    pub fn alternate_browser_labels(&self) -> Vec<String> {
        self.alternate_browsers()
            .into_iter()
            .map(format_browser_option)
            .collect()
    }

    /// Accessible URL field label naming the active source.
    pub fn url_heading_label(&self) -> &'static str {
        match self.target {
            DownloadTarget::YouTube => "YouTube link URL",
            DownloadTarget::Instagram => "Instagram link URL",
        }
    }

    /// Dynamic URL field placeholder text per `docs/specs/UI_UX_SPEC.md` §3.2.
    pub fn url_placeholder(&self) -> &'static str {
        match self.target {
            DownloadTarget::YouTube => "Paste a YouTube link...",
            DownloadTarget::Instagram => "Paste an Instagram link...",
        }
    }

    /// Whether any job is currently executing (`Preparing`, `Downloading`, or `Processing`).
    pub fn has_active_download(&self) -> bool {
        self.jobs.iter().any(|j| j.state.is_active())
    }

    /// Dynamic Primary CTA button label per `docs/specs/UI_UX_SPEC.md` §3.2.
    pub fn primary_cta_label(&self) -> &'static str {
        if self.has_active_download() {
            return "Add to Queue";
        }
        match self.target {
            DownloadTarget::YouTube => match self.youtube_mode {
                YouTubeMode::Video => "Download",
                YouTubeMode::AudioMp3 => "Download MP3",
            },
            DownloadTarget::Instagram => "Download",
        }
    }

    /// Upsert a single job snapshot into the in-memory list while preserving order.
    pub fn upsert_job(&mut self, snapshot: JobSnapshot) {
        if snapshot.state.is_active() || self.selected_log_job_id.is_none() {
            self.selected_log_job_id = Some(snapshot.id.clone());
        }
        if let Some(existing) = self.jobs.iter_mut().find(|j| j.id == snapshot.id) {
            *existing = snapshot;
        } else {
            self.jobs.push(snapshot);
        }
    }

    /// Replace full queue list from `DownloaderEvent::QueueChanged`.
    pub fn replace_jobs(&mut self, jobs: Vec<JobSnapshot>) {
        self.jobs = jobs;
        if let Some(active) = self.jobs.iter().find(|j| j.state.is_active()) {
            self.selected_log_job_id = Some(active.id.clone());
        } else if self
            .selected_log_job_id
            .as_ref()
            .is_some_and(|id| !self.jobs.iter().any(|j| &j.id == id))
        {
            self.selected_log_job_id = self.jobs.last().map(|j| j.id.clone());
        }
    }

    /// Append a log line to a specific job's snapshot buffer, honoring core's cap.
    pub fn append_log_line(&mut self, job_id: &str, line: String) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
            if job.logs.len() >= downloader_core::models::MAX_LOG_LINES_PER_JOB {
                let excess = job.logs.len() + 1 - downloader_core::models::MAX_LOG_LINES_PER_JOB;
                job.logs.drain(0..excess);
            }
            job.logs.push(line);
        }
    }

    /// Pick the focal job shown in the Transfer Status section:
    /// 1. Currently active (`Preparing` / `Downloading` / `Processing`) job
    /// 2. Next `Queued` job if none active yet
    /// 3. Most recently created live job (Completed / Failed / Cancelled)
    pub fn focal_job(&self) -> Option<&JobSnapshot> {
        if let Some(active) = self.jobs.iter().find(|j| j.state.is_active()) {
            return Some(active);
        }
        if let Some(queued) = self.jobs.iter().find(|j| j.state == JobState::Queued) {
            return Some(queued);
        }
        self.jobs.iter().max_by_key(|j| j.created_at_ms)
    }

    /// Activity log lines for the currently focal/selected job.
    pub fn active_log_lines(&self) -> &[String] {
        if let Some(job) = self.focal_job() {
            return &job.logs;
        }
        if let Some(id) = &self.selected_log_job_id {
            if let Some(job) = self.jobs.iter().find(|j| &j.id == id) {
                return &job.logs;
            }
        }
        &[]
    }

    /// Compute the header bar Tool Readiness indicator view.
    pub fn tool_chip_view(&self) -> ToolChipView {
        format_tool_chip(&self.sidecar_status)
    }

    /// Whether the header tool status indicator should be visible.
    /// Hidden at rest (`Ready` and initial `Checking`) so the healthy header stays quiet with
    /// only Theme and Preferences icons; visible only for `Updating`, `Degraded`, and `Missing`.
    pub fn show_tool_status_in_header(&self) -> bool {
        should_show_tool_status_in_header(self.sidecar_status.health)
    }

    /// Compute the Minimal Transfer Status section view.
    pub fn status_card_view(&self) -> StatusCardView {
        format_status_card_with_cookies(self.focal_job(), &self.output_dir, self.firefox_cookies)
    }

    /// Build sorted rows for the Downloads sidebar:
    /// - Active jobs first, then Queued (FIFO by `created_at_ms` ascending)
    /// - Followed by finished live jobs and persisted history entries (newest first, deduped by id)
    pub fn queue_and_recent_rows(&self) -> Vec<QueueRowItem> {
        build_queue_and_recent_rows(&self.jobs, &self.history)
    }

    /// Update the active Downloads sidebar filter tab (`All` · `Active` · `History`).
    pub fn set_queue_filter(&mut self, filter: QueueFilter) {
        self.queue_filter = filter;
    }

    /// Explicitly open or close the collapsible right `Downloads` sidebar.
    pub fn set_downloads_sidebar_open(&mut self, open: bool) {
        self.downloads_sidebar_open = open;
    }

    /// Toggle the collapsible right `Downloads` sidebar open/closed.
    pub fn toggle_downloads_sidebar(&mut self) {
        self.downloads_sidebar_open = !self.downloads_sidebar_open;
    }

    /// Count of currently active + queued transfers (used for closed-sidebar header cue).
    pub fn active_and_queued_count(&self) -> usize {
        self.queue_filter_counts().active
    }

    /// Whether to display a quiet active count beside the sidebar toggle button in the header
    /// (only when the sidebar is closed and at least one download is active or queued).
    pub fn show_closed_sidebar_active_badge(&self) -> bool {
        !self.downloads_sidebar_open && self.active_and_queued_count() > 0
    }

    /// Compute live counts across `All`, `Active`, and `History` tabs.
    pub fn queue_filter_counts(&self) -> QueueFilterCounts {
        let rows = self.queue_and_recent_rows();
        let active = rows.iter().filter(|r| r.can_cancel).count();
        let history = rows.len().saturating_sub(active);
        QueueFilterCounts {
            all: rows.len(),
            active,
            history,
        }
    }

    /// Filtered rows for the Downloads sidebar according to `self.queue_filter`.
    pub fn filtered_queue_and_recent_rows(&self) -> Vec<QueueRowItem> {
        let rows = self.queue_and_recent_rows();
        match self.queue_filter {
            QueueFilter::All => rows,
            QueueFilter::Active => rows.into_iter().filter(|r| r.can_cancel).collect(),
            QueueFilter::History => rows.into_iter().filter(|r| !r.can_cancel).collect(),
        }
    }

    /// Calm single-line empty-state copy for the current sidebar filter tab.
    pub fn queue_empty_label(&self) -> &'static str {
        match self.queue_filter {
            QueueFilter::All => "No downloads yet",
            QueueFilter::Active => "No active downloads",
            QueueFilter::History => "No history yet",
        }
    }

    /// Whether there are terminal session jobs that `Clear Done` can remove.
    pub fn has_finished_live_jobs(&self) -> bool {
        self.jobs.iter().any(|j| j.state.is_terminal())
    }

    /// Whether there are persisted history entries that `Clear` can remove.
    pub fn has_history_entries(&self) -> bool {
        !self.history.is_empty()
    }

    /// Whether there are any finished live jobs or history rows to clear.
    pub fn has_clearable_items(&self) -> bool {
        self.has_finished_live_jobs() || self.has_history_entries()
    }
}

/// Filter out Firefox from the Alternate Browser dropdown since Firefox has its own primary toggle.
pub fn alternate_browsers(browsers: &[BrowserInfo]) -> Vec<BrowserInfo> {
    browsers
        .iter()
        .filter(|b| b.kind != BrowserKind::Firefox)
        .cloned()
        .collect()
}

pub fn format_browser_option(info: BrowserInfo) -> String {
    if info.detected {
        format!("{} (Detected)", info.display_name)
    } else {
        info.display_name
    }
}

/// One-click header theme toggle: always flips the *visible* appearance. `effective_is_dark` is
/// what the window shows right now (`adw::StyleManager::is_dark()`), so a `System` preference
/// resolves to the opposite of the current OS appearance instead of needing an extra click.
/// "Follow system" remains available in Preferences > Appearance.
pub fn toggle_theme_preference(effective_is_dark: bool) -> ThemePreference {
    if effective_is_dark {
        ThemePreference::Light
    } else {
        ThemePreference::Dark
    }
}

/// Header theme button icon reflects the visible appearance (moon = dark, sun = light).
pub fn theme_icon_name(effective_is_dark: bool) -> &'static str {
    if effective_is_dark {
        "ud-theme-dark-symbolic"
    } else {
        "ud-theme-light-symbolic"
    }
}

pub fn theme_tooltip(effective_is_dark: bool) -> &'static str {
    if effective_is_dark {
        "Switch to Light Theme"
    } else {
        "Switch to Dark Theme"
    }
}

pub fn theme_to_index(theme: ThemePreference) -> u32 {
    match theme {
        ThemePreference::System => 0,
        ThemePreference::Light => 1,
        ThemePreference::Dark => 2,
    }
}

pub fn theme_from_index(index: u32) -> ThemePreference {
    match index {
        1 => ThemePreference::Light,
        2 => ThemePreference::Dark,
        _ => ThemePreference::System,
    }
}

pub fn resolution_to_index(res: VideoResolution) -> u32 {
    match res {
        VideoResolution::P1080 => 0,
        VideoResolution::P720 => 1,
        VideoResolution::P480 => 2,
    }
}

pub fn resolution_from_index(index: u32) -> VideoResolution {
    match index {
        1 => VideoResolution::P720,
        2 => VideoResolution::P480,
        _ => VideoResolution::P1080,
    }
}

pub fn youtube_mode_to_index(mode: YouTubeMode) -> u32 {
    match mode {
        YouTubeMode::Video => 0,
        YouTubeMode::AudioMp3 => 1,
    }
}

pub fn youtube_mode_from_index(index: u32) -> YouTubeMode {
    match index {
        1 => YouTubeMode::AudioMp3,
        _ => YouTubeMode::Video,
    }
}

/// Whether the top header bar should surface the tool status control.
/// Returns `true` ONLY when tools are actively updating or have an issue (`Degraded` / `Missing`).
pub fn should_show_tool_status_in_header(health: SidecarHealth) -> bool {
    matches!(
        health,
        SidecarHealth::Updating | SidecarHealth::Degraded | SidecarHealth::Missing
    )
}

pub fn format_tool_chip(status: &SidecarStatus) -> ToolChipView {
    match status.health {
        SidecarHealth::Checking => ToolChipView {
            label: "Tools: Checking".to_string(),
            short_label: "Checking",
            tooltip: status.summary_message.clone(),
            css_class: "tool-status-checking",
            spinning: true,
            is_issue: false,
        },
        SidecarHealth::Ready => ToolChipView {
            label: "Tools: Ready".to_string(),
            short_label: "Ready",
            tooltip: status.summary_message.clone(),
            css_class: "tool-status-ready",
            spinning: false,
            is_issue: false,
        },
        SidecarHealth::Updating => ToolChipView {
            label: "Tools: Updating".to_string(),
            short_label: "Updating…",
            tooltip: status.summary_message.clone(),
            css_class: "tool-status-updating",
            spinning: true,
            is_issue: false,
        },
        SidecarHealth::Degraded | SidecarHealth::Missing => ToolChipView {
            label: "Tools Issue".to_string(),
            short_label: "Tools Issue",
            tooltip: format!(
                "{} — Click to open Preferences > Tools",
                status.summary_message
            ),
            css_class: "tool-status-issue",
            spinning: false,
            is_issue: true,
        },
    }
}

pub fn format_tool_subtitle(info: &ToolVersionInfo) -> String {
    if !info.available {
        return "Not found".to_string();
    }
    let version = info.version.as_deref().unwrap_or("Available");
    let source = if info.is_user_updated {
        " (user-updated)"
    } else {
        ""
    };
    match info.resolved_path.as_deref() {
        Some(path) => format!("{version}{source} — {path}"),
        None => format!("{version}{source}"),
    }
}

/// Plain tabular version text for Preferences > Tools sidecar rows (no bordered pill soup).
pub fn format_tool_version_text(info: &ToolVersionInfo) -> (&'static str, String) {
    if !info.available {
        return ("row-status-error", "Missing".to_string());
    }
    let version = info
        .version
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Available");
    if info.is_user_updated {
        ("row-status-muted", format!("{version} · Updated"))
    } else {
        ("row-status-muted", version.to_string())
    }
}

/// Resolved monospace binary path shown underneath a Preferences > Tools row.
pub fn format_tool_path(info: &ToolVersionInfo) -> String {
    if !info.available {
        return "Binary not found on disk".to_string();
    }
    info.resolved_path
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Resolved automatically")
        .to_string()
}

/// Quiet health text & semantic CSS class for Preferences > Tools summary.
pub fn format_sidecar_health_text(health: SidecarHealth) -> (&'static str, &'static str) {
    match health {
        SidecarHealth::Checking => ("Checking", "row-status-muted"),
        SidecarHealth::Ready => ("Ready", "row-status-done"),
        SidecarHealth::Updating => ("Updating", "row-status-active"),
        SidecarHealth::Degraded => ("Degraded", "row-status-warning"),
        SidecarHealth::Missing => ("Missing", "row-status-error"),
    }
}

/// Restrained syntax classification for ANSI-stripped activity log lines
/// (errors and warnings only — no rainbow multi-color highlighting).
pub fn classify_terminal_line(line: &str) -> TerminalLineKind {
    let trimmed = line.trim_start();
    if trimmed.contains("ERROR") {
        TerminalLineKind::Error
    } else if trimmed.contains("WARNING") {
        TerminalLineKind::Warning
    } else {
        TerminalLineKind::Default
    }
}

/// Quiet disclosure row title for the Activity Log (`"Activity Log"` or `"Activity Log (12)"`).
pub fn format_activity_log_title(count: usize) -> String {
    if count == 0 {
        "Activity Log".to_string()
    } else {
        format!("Activity Log ({count})")
    }
}

/// Extract the first usable URL/text line from a dropped drag-and-drop payload
/// (handles plain text and RFC 2483 `text/uri-list` payloads with `#` comment lines).
pub fn extract_dropped_url(raw: &str) -> Option<String> {
    raw.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .map(ToString::to_string)
}

/// Whether the Transfer Status error notice should offer `"Use Firefox Cookies & Retry"`.
pub fn should_offer_firefox_cookie_retry(
    error_hint: Option<&str>,
    firefox_cookies_enabled: bool,
) -> bool {
    if firefox_cookies_enabled {
        return false;
    }
    error_hint
        .map(|hint| hint.to_ascii_lowercase().contains("firefox"))
        .unwrap_or(false)
}

/// Infer YouTube format & resolution from a job's `format_summary` (e.g. `"MP3 192k"`, `"MP4 720p"`)
/// so 1-click retries preserve the failed job's requested format without extra core fields.
pub fn infer_youtube_options_from_format_summary(
    summary: &str,
    fallback_mode: YouTubeMode,
    fallback_resolution: VideoResolution,
) -> (YouTubeMode, VideoResolution) {
    let lower = summary.to_ascii_lowercase();
    if lower.contains("mp3") || lower.contains("audio") {
        return (YouTubeMode::AudioMp3, fallback_resolution);
    }
    if lower.contains("1080") {
        return (YouTubeMode::Video, VideoResolution::P1080);
    }
    if lower.contains("720") {
        return (YouTubeMode::Video, VideoResolution::P720);
    }
    if lower.contains("480") {
        return (YouTubeMode::Video, VideoResolution::P480);
    }
    (fallback_mode, fallback_resolution)
}

fn progress_bar_css_class(state: JobState) -> &'static str {
    match state {
        JobState::Preparing | JobState::Downloading | JobState::Processing => "progress-active",
        JobState::Completed => "progress-success",
        JobState::Failed => "progress-error",
        JobState::Queued | JobState::Cancelled => "progress-muted",
    }
}

pub fn job_state_pill(state: JobState) -> (&'static str, &'static str) {
    match state {
        JobState::Queued => ("Queued", "pill-queued"),
        JobState::Preparing | JobState::Downloading | JobState::Processing => {
            ("Running", "pill-running")
        }
        JobState::Completed => ("Done", "pill-done"),
        JobState::Failed => ("Error", "pill-error"),
        JobState::Cancelled => ("Cancelled", "pill-cancelled"),
    }
}

/// `Item 2 of 4` for a known multi-item playlist, `Item 2` when its length is unknown.
fn playlist_item_label(job: &JobSnapshot) -> Option<String> {
    let index = job.playlist_index.filter(|i| *i > 0)?;
    match job.playlist_count.filter(|count| *count >= index) {
        Some(1) => None,
        Some(count) => Some(format!("Item {index} of {count}")),
        None => Some(format!("Item {index}")),
    }
}

/// Overall percentage shown by the readout and both progress bars (`None` = not measurable).
///
/// Each entry of a known playlist gets the same share of the bar, and finished shares stay
/// visible while a file is processed and the next entry is prepared.
fn display_percent(job: &JobSnapshot) -> Option<f64> {
    match job.state {
        JobState::Completed => return Some(100.0),
        JobState::Queued => return None,
        _ => {}
    }
    let item_percent = job.percent.map(|pct| f64::from(pct).clamp(0.0, 100.0));
    let position = job
        .playlist_index
        .zip(job.playlist_count)
        .filter(|(index, count)| *count > 1 && (1..=*count).contains(index));
    let Some((index, count)) = position else {
        return match job.state {
            JobState::Preparing | JobState::Processing => None,
            _ => item_percent,
        };
    };
    let current = match job.state {
        JobState::Processing => Some(100.0),
        _ => item_percent,
    };
    if index == 1 && current.is_none() {
        return None;
    }
    let overall = (f64::from(index - 1) * 100.0 + current.unwrap_or(0.0)) / f64::from(count);
    Some(overall.min(99.9))
}

fn row_status_text_and_class(state: JobState) -> (&'static str, &'static str) {
    match state {
        JobState::Queued => ("Queued", "row-status-muted"),
        JobState::Preparing => ("Preparing…", "row-status-active"),
        JobState::Downloading => ("Downloading…", "row-status-active"),
        JobState::Processing => ("Processing…", "row-status-active"),
        JobState::Completed => ("Completed", "row-status-done"),
        JobState::Failed => ("Failed", "row-status-error"),
        JobState::Cancelled => ("Cancelled", "row-status-muted"),
    }
}

fn live_row_status_text(job: &JobSnapshot) -> String {
    let percent = display_percent(job);
    if job.state.is_active() {
        if let Some(item) = playlist_item_label(job) {
            return match percent {
                // Round down so an unfinished playlist never reads 100%.
                Some(pct) => format!("{item} · {}%", pct.floor()),
                None => item,
            };
        }
    }
    match percent {
        Some(pct) if job.state == JobState::Downloading => format!("Downloading {pct:.0}%"),
        _ => row_status_text_and_class(job.state).0.to_string(),
    }
}

pub fn format_status_card(
    focal: Option<&JobSnapshot>,
    fallback_output_dir: &str,
) -> StatusCardView {
    format_status_card_with_cookies(focal, fallback_output_dir, false)
}

pub fn format_status_card_with_cookies(
    focal: Option<&JobSnapshot>,
    fallback_output_dir: &str,
    firefox_cookies_enabled: bool,
) -> StatusCardView {
    let Some(job) = focal else {
        let save_dir = if fallback_output_dir.trim().is_empty() {
            "~/Downloads"
        } else {
            fallback_output_dir.trim()
        };
        return StatusCardView {
            is_idle: true,
            job_title: "Ready when you are.".to_string(),
            job_state: None,
            phase_label: "Ready when you are.".to_string(),
            pill_label: "Idle",
            pill_css_class: "pill-idle",
            percent_text: "—".to_string(),
            percent_is_active: false,
            progress_fraction: Some(0.0),
            progress_pulse: false,
            progress_css_class: "progress-muted",
            meta_line: format!("Saving to {save_dir}"),
            show_cancel: false,
            show_reveal: false,
            show_header_retry: false,
            show_firefox_cookie_retry: false,
            reveal_file: None,
            reveal_output_dir: None,
            error_summary: None,
            error_hint: None,
            active_job_id: None,
            retry_job_id: None,
        };
    };

    let (pill_label, pill_css_class) = job_state_pill(job.state);
    let job_title = live_job_title(job);

    // Size and speed already appear on the metadata line.
    let phase_base = if job.state != JobState::Downloading && !job.status_message.trim().is_empty()
    {
        job.status_message.clone()
    } else {
        match job.state {
            JobState::Queued => "Waiting in queue…".to_string(),
            JobState::Preparing => "Preparing…".to_string(),
            JobState::Downloading => "Downloading".to_string(),
            JobState::Processing => "Processing media…".to_string(),
            JobState::Completed => "Completed".to_string(),
            JobState::Failed => "Download failed".to_string(),
            JobState::Cancelled => "Cancelled".to_string(),
        }
    };

    let phase_label = match playlist_item_label(job) {
        Some(item) if job.state.is_active() => format!("{item} · {phase_base}"),
        _ => phase_base,
    };

    let percent = display_percent(job);
    let percent_text = match (job.state, percent) {
        (JobState::Completed, _) => "100%".to_string(),
        (_, Some(pct)) => format!("{pct:.1}%"),
        (JobState::Failed | JobState::Cancelled, None) => "—".to_string(),
        (_, None) => "…".to_string(),
    };
    let percent_is_active = job.state.is_active() || job.state == JobState::Completed;
    let progress_pulse = job.state.is_active() && percent.is_none();
    let progress_fraction = if progress_pulse {
        None
    } else {
        Some(percent.unwrap_or(0.0) / 100.0)
    };

    let meta_line = if job.state == JobState::Downloading {
        let mut parts: Vec<String> = Vec::new();
        if let Some(size) = job.total_size.as_deref().filter(|s| !s.trim().is_empty()) {
            parts.push(size.trim().to_string());
        }
        if let Some(speed) = job.speed.as_deref().filter(|s| !s.trim().is_empty()) {
            parts.push(speed.trim().to_string());
        }
        if let Some(eta) = job.eta.as_deref().filter(|s| !s.trim().is_empty()) {
            parts.push(format!("ETA {}", eta.trim()));
        }
        if parts.is_empty() {
            format!("Saving to {}", job.output_dir)
        } else {
            parts.join(" · ")
        }
    } else if job.state == JobState::Completed {
        let count = job.output_files.len();
        if count > 1 {
            format!("Saved {count} files to {}", job.output_dir)
        } else if let Some(first) = job.output_files.first() {
            let name = Path::new(first)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(first.as_str());
            format!("Saved {name} to {}", job.output_dir)
        } else {
            format!("Saved to {}", job.output_dir)
        }
    } else {
        format!("Saving to {}", job.output_dir)
    };

    let progress_css_class = progress_bar_css_class(job.state);

    let show_cancel = job.state.is_active() || job.state == JobState::Queued;
    let (reveal_file, reveal_output_dir) = if job.state == JobState::Completed {
        (
            job.output_files.first().cloned(),
            Some(job.output_dir.clone()),
        )
    } else {
        (None, None)
    };
    let show_reveal = reveal_file.is_some()
        || reveal_output_dir
            .as_deref()
            .is_some_and(|d| !d.trim().is_empty());

    let (error_summary, error_hint) = if job.state == JobState::Failed {
        (
            Some(
                job.error
                    .clone()
                    .unwrap_or_else(|| "Download failed.".to_string()),
            ),
            job.error_hint.clone(),
        )
    } else {
        (None, None)
    };

    let retry_job_id = if matches!(job.state, JobState::Failed | JobState::Cancelled) {
        Some(job.id.clone())
    } else {
        None
    };
    let show_header_retry = retry_job_id.is_some();
    let show_firefox_cookie_retry = job.state == JobState::Failed
        && should_offer_firefox_cookie_retry(job.error_hint.as_deref(), firefox_cookies_enabled);

    StatusCardView {
        is_idle: false,
        job_title,
        job_state: Some(job.state),
        phase_label,
        pill_label,
        pill_css_class,
        percent_text,
        percent_is_active,
        progress_fraction,
        progress_pulse,
        progress_css_class,
        meta_line,
        show_cancel,
        show_reveal,
        show_header_retry,
        show_firefox_cookie_retry,
        reveal_file,
        reveal_output_dir,
        error_summary,
        error_hint,
        active_job_id: Some(job.id.clone()),
        retry_job_id,
    }
}

pub fn build_queue_and_recent_rows(
    jobs: &[JobSnapshot],
    history: &[HistoryEntry],
) -> Vec<QueueRowItem> {
    let mut active_and_queued: Vec<QueueRowItem> = Vec::new();
    let mut finished_rows: Vec<QueueRowItem> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    for job in jobs {
        seen_ids.insert(job.id.clone());
        let (pill_label, pill_css_class) = job_state_pill(job.state);
        let primary_file = job.output_files.first().cloned();
        let (_, status_css_class) = row_status_text_and_class(job.state);

        let item = QueueRowItem {
            id: job.id.clone(),
            is_live_job: true,
            target: job.target,
            title: live_job_title(job),
            url: job.url.clone(),
            format_summary: job.format_summary.clone(),
            state: job.state,
            pill_label,
            pill_css_class,
            status_text: live_row_status_text(job),
            status_css_class,
            show_error_dot: job.state == JobState::Failed,
            progress_fraction: display_percent(job).map(|pct| pct / 100.0),
            show_micro_progress: job.state.is_active(),
            primary_file: primary_file.clone(),
            output_dir: job.output_dir.clone(),
            created_at_ms: job.created_at_ms,
            can_cancel: job.state == JobState::Queued || job.state.is_active(),
            can_reveal: job.state == JobState::Completed
                && (primary_file.is_some() || !job.output_dir.is_empty()),
            can_copy_url: true,
            can_retry: matches!(job.state, JobState::Failed | JobState::Cancelled),
            can_remove: job.state.is_terminal(),
        };

        if item.can_cancel {
            active_and_queued.push(item);
        } else {
            finished_rows.push(item);
        }
    }

    for entry in history {
        if !seen_ids.insert(entry.id.clone()) {
            continue;
        }
        let (pill_label, pill_css_class) = job_state_pill(entry.state);
        let primary_file = entry.output_files.first().cloned();
        let title = display_title(entry.title.as_deref(), primary_file.as_deref(), &entry.url);
        let (status_text, status_css_class) = row_status_text_and_class(entry.state);

        finished_rows.push(QueueRowItem {
            id: entry.id.clone(),
            is_live_job: false,
            target: entry.target,
            title,
            url: entry.url.clone(),
            format_summary: entry.format_summary.clone(),
            state: entry.state,
            pill_label,
            pill_css_class,
            status_text: status_text.to_string(),
            status_css_class,
            show_error_dot: entry.state == JobState::Failed,
            progress_fraction: None,
            show_micro_progress: false,
            primary_file: primary_file.clone(),
            output_dir: entry.output_dir.clone(),
            created_at_ms: entry.finished_at_ms.max(entry.created_at_ms),
            can_cancel: false,
            can_reveal: entry.state == JobState::Completed
                && (primary_file.is_some() || !entry.output_dir.is_empty()),
            can_copy_url: true,
            can_retry: matches!(entry.state, JobState::Failed | JobState::Cancelled),
            can_remove: true,
        });
    }

    // Active jobs first, then queued in FIFO order.
    active_and_queued.sort_by_key(|row| (!row.state.is_active(), row.created_at_ms));
    // Finished live jobs & recent history sorted newest first.
    finished_rows.sort_by_key(|row| std::cmp::Reverse(row.created_at_ms));

    active_and_queued.extend(finished_rows);
    active_and_queued
}

/// Title of a live job. An untitled playlist entry shows its position, not the previous file.
fn live_job_title(job: &JobSnapshot) -> String {
    let item = playlist_item_label(job).filter(|_| job.state.is_active());
    let title = job.title.as_deref().filter(|t| !t.trim().is_empty());
    let primary_file = job.output_files.first().map(String::as_str);
    display_title(title.or(item.as_deref()), primary_file, &job.url)
}

fn display_title(title: Option<&str>, primary_file: Option<&str>, url: &str) -> String {
    if let Some(t) = title.map(str::trim).filter(|s| !s.is_empty()) {
        return t.to_string();
    }
    if let Some(file) = primary_file {
        if let Some(name) = Path::new(file).file_name().and_then(|n| n.to_str()) {
            if !name.trim().is_empty() {
                return name.to_string();
            }
        }
    }
    url.to_string()
}

/// Resolve the bundled sidecar binary directory on Linux following `docs/platforms/LINUX.md` §3:
/// 1. Flatpak (`/.flatpak-info` exists) -> `/app/bin`
/// 2. AppImage (`APPDIR` env var set) -> `$APPDIR/usr/bin`
/// 3. Adjacent to executable -> `<exe_dir>/bin`
/// 4. Distro install -> `/usr/lib/dabbler/bin` (fallback `/usr/lib/snatch/bin` or `/usr/lib/universal-downloader/bin`)
/// 5. Dev source tree fallback -> `./apps/linux/bin`
pub fn resolve_linux_bundled_bin_dir(
    flatpak_info_exists: bool,
    appdir_env: Option<&str>,
    exe_dir: Option<&Path>,
    dir_exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if flatpak_info_exists {
        let flatpak_bin = PathBuf::from("/app/bin");
        if dir_exists(&flatpak_bin) {
            return Some(flatpak_bin);
        }
    }

    if let Some(appdir) = appdir_env.map(str::trim).filter(|s| !s.is_empty()) {
        let appimage_bin = PathBuf::from(appdir).join("usr").join("bin");
        if dir_exists(&appimage_bin) {
            return Some(appimage_bin);
        }
    }

    if let Some(dir) = exe_dir {
        let sibling_bin = dir.join("bin");
        if dir_exists(&sibling_bin) {
            return Some(sibling_bin);
        }
    }

    let distro_bin = PathBuf::from("/usr/lib/dabbler/bin");
    if dir_exists(&distro_bin) {
        return Some(distro_bin);
    }
    let legacy_snatch_bin = PathBuf::from("/usr/lib/snatch/bin");
    if dir_exists(&legacy_snatch_bin) {
        return Some(legacy_snatch_bin);
    }
    let legacy_distro_bin = PathBuf::from("/usr/lib/universal-downloader/bin");
    if dir_exists(&legacy_distro_bin) {
        return Some(legacy_distro_bin);
    }

    let dev_bin = PathBuf::from("apps/linux/bin");
    if dir_exists(&dev_bin) {
        return Some(dev_bin);
    }

    None
}

/// Detect whether the process is currently executing inside a Flatpak sandbox.
pub fn is_running_in_flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// Convenience helper invoking [`resolve_linux_bundled_bin_dir`] against the live filesystem.
pub fn detect_bundled_bin_dir() -> Option<PathBuf> {
    let flatpak = is_running_in_flatpak();
    let appdir = std::env::var("APPDIR").ok();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    resolve_linux_bundled_bin_dir(flatpak, appdir.as_deref(), exe_dir.as_deref(), |p| {
        p.is_dir()
    })
}

/// Resolved filesystem target for "Reveal in Files" per `docs/specs/SETTINGS_AND_STORAGE.md` §3.2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RevealTarget {
    /// Existing output file on disk — highlight via `FileManager1.ShowItems` / `open_containing_folder`.
    File(PathBuf),
    /// Output directory fallback (when file is absent or was moved/deleted) — open via `FileManager1.ShowFolders` / `launch`.
    Folder(PathBuf),
}

/// Resolve the target to open in the file manager: prefer `primary_file` when it still exists on
/// disk, otherwise fall back cleanly to `output_dir`.
pub fn resolve_reveal_target(
    primary_file: Option<&Path>,
    output_dir: &Path,
    exists: impl Fn(&Path) -> bool,
) -> Option<RevealTarget> {
    if let Some(file) = primary_file {
        if !file.as_os_str().is_empty() && exists(file) {
            return Some(RevealTarget::File(file.to_path_buf()));
        }
    }
    if !output_dir.as_os_str().is_empty() {
        return Some(RevealTarget::Folder(output_dir.to_path_buf()));
    }
    None
}

/// Format a path into a RFC 8089 `file://` URI for `org.freedesktop.FileManager1`.
pub fn path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut encoded = String::with_capacity(raw.len() + 7);
    encoded.push_str("file://");
    for byte in raw.as_bytes() {
        let keep = matches!(
            byte,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/'
        );
        if keep {
            encoded.push(*byte as char);
        } else {
            encoded.push_str(&format!("%{:02X}", byte));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use downloader_core::{detect_target, ToolVersionInfo};

    fn sample_browsers() -> Vec<BrowserInfo> {
        vec![
            BrowserInfo {
                kind: BrowserKind::Firefox,
                display_name: "Firefox".to_string(),
                detected: true,
            },
            BrowserInfo {
                kind: BrowserKind::Chrome,
                display_name: "Google Chrome".to_string(),
                detected: false,
            },
            BrowserInfo {
                kind: BrowserKind::Brave,
                display_name: "Brave".to_string(),
                detected: true,
            },
        ]
    }

    fn sample_job(id: &str, state: JobState, created_at_ms: i64) -> JobSnapshot {
        JobSnapshot {
            id: id.to_string(),
            target: DownloadTarget::YouTube,
            url: format!("https://youtube.com/watch?v={id}"),
            title: Some(format!("Video {id}")),
            format_summary: "MP4 1080p".to_string(),
            output_dir: "/home/user/Downloads".to_string(),
            output_files: if state == JobState::Completed {
                vec![format!("/home/user/Downloads/video_{id}.mp4")]
            } else {
                Vec::new()
            },
            state,
            status_message: String::new(),
            percent: None,
            total_size: None,
            speed: None,
            eta: None,
            playlist_index: None,
            playlist_count: None,
            error: None,
            error_hint: None,
            logs: Vec::new(),
            created_at_ms,
        }
    }

    fn make_model() -> UiModel {
        let settings = AppSettings {
            output_dir: "/home/user/Downloads".to_string(),
            ..Default::default()
        };
        UiModel::new(
            settings,
            sample_browsers(),
            SidecarStatus::checking(),
            Vec::new(),
            Vec::new(),
            false,
        )
    }

    #[test]
    fn url_auto_detect_switches_tabs_and_returns_toast() {
        let mut model = make_model();
        assert_eq!(model.target, DownloadTarget::YouTube);

        let ig_url = "https://www.instagram.com/reel/C8abc123/";
        let toast = model.set_url_with_detected(ig_url.to_string(), detect_target(ig_url));
        assert_eq!(model.target, DownloadTarget::Instagram);
        assert_eq!(toast.as_deref(), Some("Switched to Instagram"));

        // Pasting another Instagram URL should not emit a redundant toast.
        let toast2 = model.set_url_with_detected(ig_url.to_string(), detect_target(ig_url));
        assert!(toast2.is_none());

        // Switching back to YouTube works symmetrically.
        let yt_url = "https://youtu.be/dQw4w9WgXcQ";
        let toast3 = model.set_url_with_detected(yt_url.to_string(), detect_target(yt_url));
        assert_eq!(model.target, DownloadTarget::YouTube);
        assert_eq!(toast3.as_deref(), Some("Switched to YouTube"));

        // Respects `auto_detect_url_target = false`.
        model.settings.auto_detect_url_target = false;
        let toast4 = model.set_url_with_detected(ig_url.to_string(), detect_target(ig_url));
        assert!(toast4.is_none());
        assert_eq!(model.target, DownloadTarget::YouTube);
    }

    #[test]
    fn youtube_format_and_resolution_visibility_rules() {
        let mut model = make_model();
        assert!(model.show_youtube_format());
        assert!(model.show_youtube_resolution());
        assert_eq!(model.primary_cta_label(), "Download");

        model.set_youtube_mode(YouTubeMode::AudioMp3);
        assert!(model.show_youtube_format());
        assert!(!model.show_youtube_resolution());
        assert_eq!(model.primary_cta_label(), "Download MP3");

        model.set_target(DownloadTarget::Instagram);
        assert!(!model.show_youtube_format());
        assert!(!model.show_youtube_resolution());
        assert_eq!(model.primary_cta_label(), "Download");

        // While a job is active, CTA becomes "Add to Queue" on every tab/mode.
        model.upsert_job(sample_job("j1", JobState::Downloading, 100));
        assert_eq!(model.primary_cta_label(), "Add to Queue");
    }

    #[test]
    fn cookie_mutual_exclusivity_is_enforced_visually() {
        let mut model = make_model();
        assert_eq!(model.effective_cookie_config(), CookieConfig::None);
        // Detected non-Firefox browser (Brave) is preselected as default alternate.
        assert_eq!(model.selected_other_browser, Some(BrowserKind::Brave));

        // Checking Firefox activates FirefoxDefault.
        model.set_firefox_cookies(true);
        assert_eq!(
            model.effective_cookie_config(),
            CookieConfig::FirefoxDefault
        );

        // Selecting OtherBrowser unchecks Firefox.
        model.set_advanced_cookie_mode(AdvancedCookieMode::OtherBrowser);
        assert!(!model.firefox_cookies);
        assert_eq!(
            model.effective_cookie_config(),
            CookieConfig::Browser {
                browser: BrowserKind::Brave
            }
        );

        // Picking a cookies.txt file switches mode to CookieFile and keeps Firefox unchecked.
        model.set_cookie_file_path("/tmp/cookies.txt".to_string());
        assert!(!model.firefox_cookies);
        assert_eq!(model.advanced_cookie_mode, AdvancedCookieMode::CookieFile);
        assert_eq!(
            model.effective_cookie_config(),
            CookieConfig::CookieFile {
                path: "/tmp/cookies.txt".to_string()
            }
        );

        // Re-checking Firefox resets Advanced Cookies mode back to None.
        model.set_firefox_cookies(true);
        assert_eq!(model.advanced_cookie_mode, AdvancedCookieMode::None);
        assert_eq!(
            model.effective_cookie_config(),
            CookieConfig::FirefoxDefault
        );
    }

    #[test]
    fn status_card_formats_idle_downloading_playlist_and_error_states() {
        let mut model = make_model();
        let idle = model.status_card_view();
        assert!(idle.is_idle);
        assert_eq!(idle.pill_label, "Idle");
        assert_eq!(idle.percent_text, "—");
        assert!(!idle.progress_pulse);
        assert_eq!(idle.meta_line, "Saving to /home/user/Downloads");

        // Preparing pulses the progress bar.
        let mut prep = sample_job("p1", JobState::Preparing, 10);
        prep.status_message = "Preparing...".to_string();
        model.upsert_job(prep);
        let prep_view = model.status_card_view();
        assert!(!prep_view.is_idle);
        assert_eq!(prep_view.pill_label, "Running");
        assert_eq!(prep_view.percent_text, "…");
        assert!(prep_view.progress_pulse);
        assert_eq!(prep_view.progress_css_class, "progress-active");
        assert!(prep_view.show_cancel);

        // Downloading renders tabular percent + single plain typographic meta line.
        let mut dl = sample_job("p1", JobState::Downloading, 10);
        dl.status_message = "Downloading video".to_string();
        dl.percent = Some(64.2);
        dl.total_size = Some("42.8 MiB".to_string());
        dl.speed = Some("3.4 MiB/s".to_string());
        dl.eta = Some("00:12".to_string());
        dl.playlist_index = Some(2);
        dl.playlist_count = Some(8);
        model.upsert_job(dl);
        let dl_view = model.status_card_view();
        assert_eq!(dl_view.phase_label, "Item 2 of 8 · Downloading");
        assert_eq!(dl_view.percent_text, "20.5%");
        assert!(!dl_view.progress_pulse);
        assert!((dl_view.progress_fraction.unwrap() - 0.20525).abs() < 1e-4);
        assert_eq!(dl_view.meta_line, "42.8 MiB · 3.4 MiB/s · ETA 00:12");

        // Failed renders actionable error notice + retry id.
        let mut fail = sample_job("p1", JobState::Failed, 10);
        fail.error = Some("Login required".to_string());
        fail.error_hint = Some("Enable Firefox cookies and retry.".to_string());
        model.upsert_job(fail);
        let fail_view = model.status_card_view();
        assert_eq!(fail_view.pill_label, "Error");
        assert_eq!(fail_view.progress_css_class, "progress-error");
        assert_eq!(fail_view.error_summary.as_deref(), Some("Login required"));
        assert_eq!(
            fail_view.error_hint.as_deref(),
            Some("Enable Firefox cookies and retry.")
        );
        assert_eq!(fail_view.retry_job_id.as_deref(), Some("p1"));
    }

    /// Readout, main bar, Downloads row status and row bar for the only live job.
    fn progress_view(model: &UiModel) -> (String, Option<f64>, String, Option<f64>) {
        let card = model.status_card_view();
        let row = model.queue_and_recent_rows().remove(0);
        assert_eq!(card.job_title, row.title);
        assert_eq!(card.progress_fraction, row.progress_fraction);
        assert_eq!(card.progress_pulse, row.progress_fraction.is_none());
        (
            card.percent_text,
            card.progress_fraction,
            row.status_text,
            row.progress_fraction,
        )
    }

    #[test]
    fn playlist_title_and_overall_progress_follow_the_current_item() {
        let mut model = make_model();
        let mut job = sample_job("pl", JobState::Preparing, 10);
        job.title = Some("First".to_string());
        job.playlist_index = Some(1);
        job.playlist_count = Some(2);
        model.upsert_job(job.clone());
        let (text, bar, row, _) = progress_view(&model);
        assert_eq!((text.as_str(), bar), ("…", None));
        assert_eq!(row, "Item 1 of 2");

        job.state = JobState::Downloading;
        job.status_message = "Downloading: 40.0% of 10MiB at 1MiB/s".to_string();
        job.percent = Some(40.0);
        model.upsert_job(job.clone());
        let (text, bar, row, _) = progress_view(&model);
        assert_eq!((text.as_str(), bar), ("20.0%", Some(0.2)));
        assert_eq!(row, "Item 1 of 2 · 20%");
        let card = model.status_card_view();
        assert_eq!(card.phase_label, "Item 1 of 2 · Downloading");

        // Merging or converting holds the finished share.
        job.state = JobState::Processing;
        job.status_message = "Done downloading, now merging video/audio...".to_string();
        model.upsert_job(job.clone());
        assert_eq!(progress_view(&model).0, "50.0%");
        assert_eq!(
            model.status_card_view().phase_label,
            "Item 1 of 2 · Done downloading, now merging video/audio..."
        );

        // The next entry replaces the title before any transfer, even with a file saved already.
        job.output_files = vec!["/home/user/Downloads/First.mp4".to_string()];
        job.state = JobState::Preparing;
        job.status_message = "Preparing…".to_string();
        job.playlist_index = Some(2);
        job.percent = None;
        job.title = None;
        model.upsert_job(job.clone());
        assert_eq!(model.status_card_view().job_title, "Item 2 of 2");
        assert_eq!(progress_view(&model).0, "50.0%");

        job.title = Some("Second".to_string());
        job.state = JobState::Downloading;
        job.percent = Some(30.0);
        model.upsert_job(job.clone());
        assert_eq!(model.status_card_view().job_title, "Second");
        let (text, bar, row, _) = progress_view(&model);
        assert_eq!((text.as_str(), bar), ("65.0%", Some(0.65)));
        assert_eq!(row, "Item 2 of 2 · 65%");

        // Never 100% before the whole playlist is done.
        job.state = JobState::Processing;
        model.upsert_job(job.clone());
        let (text, _, row, _) = progress_view(&model);
        assert_eq!(
            (text.as_str(), row.as_str()),
            ("99.9%", "Item 2 of 2 · 99%")
        );

        job.state = JobState::Completed;
        job.percent = Some(100.0);
        model.upsert_job(job);
        let (text, bar, row, _) = progress_view(&model);
        assert_eq!((text.as_str(), bar), ("100%", Some(1.0)));
        assert_eq!(row, "Completed");
        assert!(!model.queue_and_recent_rows()[0].show_micro_progress);
    }

    #[test]
    fn unknown_playlist_length_and_single_files_use_item_progress() {
        let mut model = make_model();
        let mut job = sample_job("pl", JobState::Downloading, 10);
        job.percent = Some(32.0);
        job.playlist_index = Some(3);
        model.upsert_job(job.clone());
        let (text, _, row, _) = progress_view(&model);
        assert_eq!((text.as_str(), row.as_str()), ("32.0%", "Item 3 · 32%"));
        assert_eq!(model.status_card_view().phase_label, "Item 3 · Downloading");

        // A one-entry playlist and a plain video read the same.
        for (index, count) in [(Some(1), Some(1)), (None, None)] {
            job.playlist_index = index;
            job.playlist_count = count;
            job.state = JobState::Downloading;
            model.upsert_job(job.clone());
            let (text, _, row, _) = progress_view(&model);
            assert_eq!((text.as_str(), row.as_str()), ("32.0%", "Downloading 32%"));
            assert_eq!(model.status_card_view().phase_label, "Downloading");

            job.state = JobState::Processing;
            model.upsert_job(job.clone());
            let (text, bar, row, _) = progress_view(&model);
            assert_eq!((text.as_str(), bar), ("…", None));
            assert_eq!(row, "Processing…");
        }
    }

    #[test]
    fn cancelled_playlist_keeps_overall_progress_and_retry_starts_clean() {
        let mut model = make_model();
        let mut job = sample_job("pl", JobState::Cancelled, 10);
        job.title = Some("First".to_string());
        job.playlist_index = Some(3);
        job.playlist_count = Some(4);
        job.percent = Some(20.0);
        model.upsert_job(job);
        let card = model.status_card_view();
        assert_eq!(card.percent_text, "55.0%");
        assert_eq!(card.phase_label, "Cancelled");
        assert!(!card.progress_pulse && !card.percent_is_active);
        assert_eq!(model.queue_and_recent_rows()[0].status_text, "Cancelled");

        model.upsert_job(sample_job("pl", JobState::Queued, 20));
        let card = model.status_card_view();
        assert_eq!(card.percent_text, "…");
        assert_eq!(card.progress_fraction, Some(0.0));
        assert_eq!(model.queue_and_recent_rows()[0].status_text, "Queued");
    }

    #[test]
    fn queue_and_history_sorting_and_dedup() {
        let jobs = vec![
            sample_job("done-live", JobState::Completed, 200),
            sample_job("q-later", JobState::Queued, 400),
            sample_job("active", JobState::Downloading, 300),
            sample_job("q-earlier", JobState::Queued, 350),
        ];
        let history = vec![
            HistoryEntry {
                id: "done-live".to_string(),
                target: DownloadTarget::YouTube,
                url: "https://youtube.com/watch?v=done-live".to_string(),
                title: Some("Video done-live".to_string()),
                format_summary: "MP4 1080p".to_string(),
                output_dir: "/home/user/Downloads".to_string(),
                output_files: vec!["/home/user/Downloads/video_done-live.mp4".to_string()],
                state: JobState::Completed,
                error_message: None,
                used_cookies: false,
                created_at_ms: 200,
                finished_at_ms: 250,
            },
            HistoryEntry {
                id: "older-hist".to_string(),
                target: DownloadTarget::Instagram,
                url: "https://instagram.com/reel/abc/".to_string(),
                title: None,
                format_summary: "Instagram Media".to_string(),
                output_dir: "/home/user/Downloads".to_string(),
                output_files: vec!["/home/user/Downloads/creator_abc.mp4".to_string()],
                state: JobState::Completed,
                error_message: None,
                used_cookies: true,
                created_at_ms: 100,
                finished_at_ms: 150,
            },
        ];

        let rows = build_queue_and_recent_rows(&jobs, &history);
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["active", "q-earlier", "q-later", "done-live", "older-hist"]
        );
        assert_eq!(rows[4].title, "creator_abc.mp4");
        assert!(rows[4].can_reveal);
        assert!(!rows[4].can_retry);
    }

    #[test]
    fn bundled_sidecar_resolution_precedence() {
        let p = resolve_linux_bundled_bin_dir(
            true,
            Some("/tmp/appdir"),
            Some(Path::new("/usr/bin")),
            |dir| dir == Path::new("/app/bin"),
        );
        assert_eq!(p, Some(PathBuf::from("/app/bin")));

        let p = resolve_linux_bundled_bin_dir(
            false,
            Some("/tmp/.mount_UD"),
            Some(Path::new("/usr/bin")),
            |dir| dir == Path::new("/tmp/.mount_UD/usr/bin"),
        );
        assert_eq!(p, Some(PathBuf::from("/tmp/.mount_UD/usr/bin")));

        let p = resolve_linux_bundled_bin_dir(false, None, Some(Path::new("/opt/ud")), |dir| {
            dir == Path::new("/opt/ud/bin") || dir == Path::new("/usr/lib/universal-downloader/bin")
        });
        assert_eq!(p, Some(PathBuf::from("/opt/ud/bin")));

        let p = resolve_linux_bundled_bin_dir(false, None, Some(Path::new("/usr/bin")), |dir| {
            dir == Path::new("/usr/lib/universal-downloader/bin")
        });
        assert_eq!(p, Some(PathBuf::from("/usr/lib/universal-downloader/bin")));
    }

    #[test]
    fn tool_chip_and_uri_formatting() {
        let ready = SidecarStatus {
            health: SidecarHealth::Ready,
            yt_dlp: ToolVersionInfo {
                name: "yt-dlp".to_string(),
                available: true,
                version: Some("2026.12.06".to_string()),
                resolved_path: Some("/app/bin/yt-dlp".to_string()),
                is_user_updated: true,
            },
            ffmpeg: ToolVersionInfo::missing("ffmpeg"),
            deno: ToolVersionInfo::missing("deno"),
            summary_message: "All media tools ready".to_string(),
        };
        let chip = format_tool_chip(&ready);
        assert_eq!(chip.label, "Tools: Ready");
        assert_eq!(chip.short_label, "Ready");
        assert!(!chip.spinning);
        assert!(!chip.is_issue);
        assert_eq!(
            format_tool_subtitle(&ready.yt_dlp),
            "2026.12.06 (user-updated) — /app/bin/yt-dlp"
        );
        assert_eq!(
            format_tool_version_text(&ready.yt_dlp).1,
            "2026.12.06 · Updated"
        );
        assert_eq!(format_tool_version_text(&ready.ffmpeg).1, "Missing");

        let uri = path_to_file_uri(Path::new("/home/user/My Videos/clip [1].mp4"));
        assert_eq!(uri, "file:///home/user/My%20Videos/clip%20%5B1%5D.mp4");
    }

    #[test]
    fn theme_toggle_flips_visible_appearance_in_one_click() {
        assert_eq!(toggle_theme_preference(true), ThemePreference::Light);
        assert_eq!(toggle_theme_preference(false), ThemePreference::Dark);
        assert_eq!(theme_icon_name(true), "ud-theme-dark-symbolic");
        assert_eq!(theme_icon_name(false), "ud-theme-light-symbolic");
        assert_eq!(theme_tooltip(true), "Switch to Light Theme");
        assert_eq!(theme_tooltip(false), "Switch to Dark Theme");
    }

    #[test]
    fn reveal_target_falls_back_to_output_dir_when_file_missing() {
        let file = Path::new("/home/user/Downloads/video.mp4");
        let dir = Path::new("/home/user/Downloads");

        assert_eq!(
            resolve_reveal_target(Some(file), dir, |p| p == file),
            Some(RevealTarget::File(file.to_path_buf()))
        );
        assert_eq!(
            resolve_reveal_target(Some(file), dir, |_| false),
            Some(RevealTarget::Folder(dir.to_path_buf()))
        );
        assert_eq!(
            resolve_reveal_target(None, dir, |_| true),
            Some(RevealTarget::Folder(dir.to_path_buf()))
        );
        assert_eq!(resolve_reveal_target(None, Path::new(""), |_| false), None);
    }

    #[test]
    fn queue_filter_tabs_counts_status_text_and_empty_states() {
        let mut model = make_model();
        assert_eq!(model.queue_filter, QueueFilter::All);
        assert_eq!(
            model.queue_filter_counts(),
            QueueFilterCounts {
                all: 0,
                active: 0,
                history: 0
            }
        );
        assert_eq!(model.queue_empty_label(), "No downloads yet");

        let mut running = sample_job("a1", JobState::Downloading, 200);
        running.percent = Some(64.4);
        model.upsert_job(running);
        model.upsert_job(sample_job("q1", JobState::Queued, 250));
        model.upsert_job(sample_job("done1", JobState::Completed, 100));
        model.history.push(HistoryEntry {
            id: "hist-fail".to_string(),
            target: DownloadTarget::Instagram,
            url: "https://instagram.com/reel/fail123/".to_string(),
            title: Some("Failed Reel".to_string()),
            format_summary: "Instagram Media".to_string(),
            output_dir: "/home/user/Downloads".to_string(),
            output_files: Vec::new(),
            state: JobState::Failed,
            error_message: Some("Login required".to_string()),
            used_cookies: false,
            created_at_ms: 50,
            finished_at_ms: 60,
        });

        assert_eq!(
            model.queue_filter_counts(),
            QueueFilterCounts {
                all: 4,
                active: 2,
                history: 2
            }
        );

        let all_rows = model.filtered_queue_and_recent_rows();
        assert_eq!(all_rows.len(), 4);
        assert_eq!(all_rows[0].status_text, "Downloading 64%");
        assert_eq!(all_rows[0].status_css_class, "row-status-active");
        assert!(all_rows[0].show_micro_progress);
        assert!(!all_rows[0].show_error_dot);
        assert_eq!(all_rows[3].status_text, "Failed");
        assert!(all_rows[3].show_error_dot);
        assert!(all_rows[3].can_retry);

        model.set_queue_filter(QueueFilter::Active);
        let active_ids: Vec<String> = model
            .filtered_queue_and_recent_rows()
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(active_ids, vec!["a1", "q1"]);
        assert_eq!(model.queue_empty_label(), "No active downloads");

        model.set_queue_filter(QueueFilter::History);
        let history_ids: Vec<String> = model
            .filtered_queue_and_recent_rows()
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(history_ids, vec!["done1", "hist-fail"]);
        assert_eq!(model.queue_empty_label(), "No history yet");
    }

    #[test]
    fn restrained_log_classifier_and_disclosure_title() {
        assert_eq!(
            classify_terminal_line("ERROR: [instagram] Login required"),
            TerminalLineKind::Error
        );
        assert_eq!(
            classify_terminal_line("WARNING: [youtube] Falling back to web client"),
            TerminalLineKind::Warning
        );
        // Normal download / merger lines remain calm default monochrome text.
        assert_eq!(
            classify_terminal_line("[download]  64.2% of 42.8MiB at 3.4MiB/s ETA 00:12"),
            TerminalLineKind::Default
        );
        assert_eq!(
            classify_terminal_line("[Merger] Merging formats into \"clip.mp4\""),
            TerminalLineKind::Default
        );

        assert_eq!(format_activity_log_title(0), "Activity Log");
        assert_eq!(format_activity_log_title(12), "Activity Log (12)");
    }

    #[test]
    fn switch_to_firefox_cookies_and_retry_enables_firefox_and_builds_request() {
        let mut model = make_model();
        model.set_advanced_cookie_mode(AdvancedCookieMode::OtherBrowser);
        assert!(!model.firefox_cookies);

        let mut failed = sample_job("f1", JobState::Failed, 99);
        failed.target = DownloadTarget::YouTube;
        failed.format_summary = "MP3 192k".to_string();
        failed.error = Some("Sign in to confirm you're not a bot".to_string());
        failed.error_hint = Some("Enable Firefox cookies and retry.".to_string());
        model.upsert_job(failed);

        let view = model.status_card_view();
        assert!(view.show_firefox_cookie_retry);

        let req = model
            .switch_to_firefox_cookies_and_retry("f1")
            .expect("should build retry request");
        assert!(model.firefox_cookies);
        assert_eq!(model.advanced_cookie_mode, AdvancedCookieMode::None);
        assert_eq!(req.cookies, CookieConfig::FirefoxDefault);
        assert_eq!(req.youtube_mode, YouTubeMode::AudioMp3);
        assert_eq!(req.url, "https://youtube.com/watch?v=f1");
        assert!(!model.status_card_view().show_firefox_cookie_retry);
    }

    #[test]
    fn advanced_cookies_suffix_and_dropped_url_extraction() {
        let mut model = make_model();
        assert_eq!(model.advanced_cookies_suffix(), None);

        model.set_advanced_cookie_mode(AdvancedCookieMode::OtherBrowser);
        assert_eq!(model.advanced_cookies_suffix().as_deref(), Some("· Brave"));

        model.set_cookie_file_path("/home/user/ig_cookies.txt".to_string());
        assert_eq!(
            model.advanced_cookies_suffix().as_deref(),
            Some("· ig_cookies.txt")
        );

        model.set_firefox_cookies(true);
        assert_eq!(model.advanced_cookies_suffix(), None);

        let dropped =
            "# browser comment\r\n  https://youtu.be/dQw4w9WgXcQ  \r\nhttps://example.com\r\n";
        assert_eq!(
            extract_dropped_url(dropped).as_deref(),
            Some("https://youtu.be/dQw4w9WgXcQ")
        );
        assert_eq!(extract_dropped_url("   \n# only comment\n"), None);
    }

    #[test]
    fn tool_status_header_visibility_hides_ready_and_checking() {
        let mut model = make_model();

        for (health, expected_visible) in [
            (SidecarHealth::Checking, false),
            (SidecarHealth::Ready, false),
            (SidecarHealth::Updating, true),
            (SidecarHealth::Degraded, true),
            (SidecarHealth::Missing, true),
        ] {
            model.sidecar_status.health = health;
            assert_eq!(
                model.show_tool_status_in_header(),
                expected_visible,
                "unexpected header visibility for {health:?}"
            );
            assert_eq!(should_show_tool_status_in_header(health), expected_visible);
        }

        model.sidecar_status.health = SidecarHealth::Updating;
        assert_eq!(model.tool_chip_view().short_label, "Updating…");
    }

    #[test]
    fn downloads_sidebar_toggle_and_closed_active_badge() {
        let mut model = make_model();
        // Starts collapsed by default with no badge when idle.
        assert!(!model.downloads_sidebar_open);
        assert_eq!(model.active_and_queued_count(), 0);
        assert!(!model.show_closed_sidebar_active_badge());

        // Active / queued jobs surface the quiet count while sidebar is closed.
        model.upsert_job(sample_job("a1", JobState::Downloading, 100));
        model.upsert_job(sample_job("q1", JobState::Queued, 150));
        assert_eq!(model.active_and_queued_count(), 2);
        assert!(model.show_closed_sidebar_active_badge());

        // Opening the sidebar hides the closed-sidebar badge.
        model.toggle_downloads_sidebar();
        assert!(model.downloads_sidebar_open);
        assert!(!model.show_closed_sidebar_active_badge());

        // Closing again restores the badge while active transfers remain.
        model.toggle_downloads_sidebar();
        assert!(!model.downloads_sidebar_open);
        assert!(model.show_closed_sidebar_active_badge());

        // Once all transfers finish, the badge disappears even when closed.
        model.upsert_job(sample_job("a1", JobState::Completed, 100));
        model.upsert_job(sample_job("q1", JobState::Completed, 150));
        assert_eq!(model.active_and_queued_count(), 0);
        assert!(!model.show_closed_sidebar_active_badge());
    }
}
