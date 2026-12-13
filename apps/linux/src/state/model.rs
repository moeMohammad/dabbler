//! Pure-Rust, GTK-free UI presenter state and formatting helpers for the Linux frontend.
//!
//! All domain logic (URL validation, target detection, cookie profile discovery, sidecar
//! execution, settings/history persistence) remains strictly inside `downloader-core`.
//! This module only manages presentation state, visual mutual-exclusivity rules, sorting,
//! and display strings matching `docs/specs/UI_UX_SPEC.md` and `docs/platforms/LINUX.md`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use downloader_core::{
    AppSettings, BrowserInfo, BrowserKind, CookieConfig, DownloadRequest, DownloadTarget,
    HistoryEntry, JobSnapshot, JobState, SidecarHealth, SidecarStatus, ThemePreference,
    ToolVersionInfo, VideoResolution, YouTubeMode,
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

/// Visual state of the header bar Tool Readiness chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolChipView {
    pub label: String,
    pub tooltip: String,
    pub css_class: &'static str,
    pub spinning: bool,
    pub is_issue: bool,
}

/// Visual state of the Active Status card.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusCardView {
    pub phase_label: String,
    pub pill_label: &'static str,
    pub pill_css_class: &'static str,
    pub percent_text: String,
    pub percent_is_active: bool,
    pub progress_fraction: Option<f64>,
    pub progress_pulse: bool,
    pub meta_line: String,
    pub show_cancel: bool,
    pub show_reveal: bool,
    pub reveal_file: Option<String>,
    pub reveal_output_dir: Option<String>,
    pub error_summary: Option<String>,
    pub error_hint: Option<String>,
    pub active_job_id: Option<String>,
    pub retry_job_id: Option<String>,
}

/// Unified row model for the Queue & Recent Downloads list.
#[derive(Clone, Debug, PartialEq, Eq)]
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
    pub selected_log_job_id: Option<String>,
    pub activity_log_expanded: bool,
    pub is_flatpak: bool,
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
            selected_log_job_id: None,
            activity_log_expanded: false,
            is_flatpak,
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

    /// Whether the YouTube Resolution dropdown should be visible.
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

    /// Dynamic URL field heading label.
    pub fn url_heading_label(&self) -> &'static str {
        match self.target {
            DownloadTarget::YouTube => "PASTE A YOUTUBE LINK",
            DownloadTarget::Instagram => "PASTE AN INSTAGRAM LINK",
        }
    }

    /// Dynamic URL field placeholder text.
    pub fn url_placeholder(&self) -> &'static str {
        match self.target {
            DownloadTarget::YouTube => "https://youtube.com/watch?v=...",
            DownloadTarget::Instagram => "https://instagram.com/reel/...",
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

    /// Pick the focal job shown in the Active Status card:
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

    /// Compute the header bar Tool Readiness chip view.
    pub fn tool_chip_view(&self) -> ToolChipView {
        format_tool_chip(&self.sidecar_status)
    }

    /// Compute the Active Status card view.
    pub fn status_card_view(&self) -> StatusCardView {
        format_status_card(self.focal_job(), &self.output_dir)
    }

    /// Build sorted rows for the Queue & Recent Downloads section:
    /// - Active jobs first, then Queued (FIFO by `created_at_ms` ascending)
    /// - Followed by finished live jobs and persisted history entries (newest first, deduped by id)
    pub fn queue_and_recent_rows(&self) -> Vec<QueueRowItem> {
        build_queue_and_recent_rows(&self.jobs, &self.history)
    }

    /// Whether there are any finished live jobs or history rows to clear.
    pub fn has_clearable_items(&self) -> bool {
        self.jobs.iter().any(|j| j.state.is_terminal()) || !self.history.is_empty()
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

/// Cycle theme preference in deterministic order: System -> Light -> Dark -> System.
pub fn next_theme_preference(current: ThemePreference) -> ThemePreference {
    match current {
        ThemePreference::System => ThemePreference::Light,
        ThemePreference::Light => ThemePreference::Dark,
        ThemePreference::Dark => ThemePreference::System,
    }
}

pub fn theme_icon_name(theme: ThemePreference) -> &'static str {
    match theme {
        ThemePreference::System => "dark-mode-symbolic",
        ThemePreference::Light => "weather-clear-symbolic",
        ThemePreference::Dark => "weather-clear-night-symbolic",
    }
}

pub fn theme_tooltip(theme: ThemePreference) -> &'static str {
    match theme {
        ThemePreference::System => "Theme: System (click to switch to Light)",
        ThemePreference::Light => "Theme: Light (click to switch to Dark)",
        ThemePreference::Dark => "Theme: Dark (click to switch to System)",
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

pub fn format_tool_chip(status: &SidecarStatus) -> ToolChipView {
    match status.health {
        SidecarHealth::Checking => ToolChipView {
            label: "Tools: Checking".to_string(),
            tooltip: status.summary_message.clone(),
            css_class: "tool-chip-checking",
            spinning: true,
            is_issue: false,
        },
        SidecarHealth::Ready => ToolChipView {
            label: "Tools: Ready".to_string(),
            tooltip: status.summary_message.clone(),
            css_class: "tool-chip-ready",
            spinning: false,
            is_issue: false,
        },
        SidecarHealth::Updating => ToolChipView {
            label: "Tools: Updating".to_string(),
            tooltip: status.summary_message.clone(),
            css_class: "tool-chip-updating",
            spinning: true,
            is_issue: false,
        },
        SidecarHealth::Degraded | SidecarHealth::Missing => ToolChipView {
            label: "Tools Issue".to_string(),
            tooltip: format!(
                "{} — Click to open Preferences > Tools",
                status.summary_message
            ),
            css_class: "tool-chip-issue",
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

pub fn format_status_card(
    focal: Option<&JobSnapshot>,
    fallback_output_dir: &str,
) -> StatusCardView {
    let Some(job) = focal else {
        let save_dir = if fallback_output_dir.trim().is_empty() {
            "~/Downloads"
        } else {
            fallback_output_dir.trim()
        };
        return StatusCardView {
            phase_label: "Ready when you are.".to_string(),
            pill_label: "Idle",
            pill_css_class: "pill-idle",
            percent_text: "—".to_string(),
            percent_is_active: false,
            progress_fraction: Some(0.0),
            progress_pulse: false,
            meta_line: format!("Saving to {save_dir}"),
            show_cancel: false,
            show_reveal: false,
            reveal_file: None,
            reveal_output_dir: None,
            error_summary: None,
            error_hint: None,
            active_job_id: None,
            retry_job_id: None,
        };
    };

    let (pill_label, pill_css_class) = job_state_pill(job.state);

    let phase_base = if !job.status_message.trim().is_empty() {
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

    let phase_label = match (job.playlist_index, job.playlist_count) {
        (Some(idx), Some(total)) if total > 1 && job.state.is_active() => {
            format!("{phase_base} (Item {idx} of {total})")
        }
        _ => phase_base,
    };

    let (percent_text, percent_is_active, progress_fraction, progress_pulse) = match job.state {
        JobState::Queued => ("…".to_string(), false, Some(0.0), false),
        JobState::Preparing | JobState::Processing => ("…".to_string(), true, None, true),
        JobState::Downloading => match job.percent {
            Some(pct) => {
                let clamped = pct.clamp(0.0, 100.0);
                (
                    format!("{clamped:.1}%"),
                    true,
                    Some((clamped as f64) / 100.0),
                    false,
                )
            }
            None => ("…".to_string(), true, None, true),
        },
        JobState::Completed => ("100%".to_string(), true, Some(1.0), false),
        JobState::Failed | JobState::Cancelled => match job.percent {
            Some(pct) => {
                let clamped = pct.clamp(0.0, 100.0);
                (
                    format!("{clamped:.1}%"),
                    false,
                    Some((clamped as f64) / 100.0),
                    false,
                )
            }
            None => ("—".to_string(), false, Some(0.0), false),
        },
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
        if let (Some(idx), Some(total)) = (job.playlist_index, job.playlist_count) {
            if total > 1 {
                parts.push(format!("Item {idx} of {total}"));
            }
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

    StatusCardView {
        phase_label,
        pill_label,
        pill_css_class,
        percent_text,
        percent_is_active,
        progress_fraction,
        progress_pulse,
        meta_line,
        show_cancel,
        show_reveal,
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
        let title = display_title(job.title.as_deref(), primary_file.as_deref(), &job.url);

        let item = QueueRowItem {
            id: job.id.clone(),
            is_live_job: true,
            target: job.target,
            title,
            url: job.url.clone(),
            format_summary: job.format_summary.clone(),
            state: job.state,
            pill_label,
            pill_css_class,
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
            primary_file: primary_file.clone(),
            output_dir: entry.output_dir.clone(),
            created_at_ms: entry.finished_at_ms.max(entry.created_at_ms),
            can_cancel: false,
            can_reveal: entry.state == JobState::Completed
                && (primary_file.is_some() || !entry.output_dir.is_empty()),
            can_copy_url: true,
            can_retry: false,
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
/// 4. Dev source tree fallback -> `<exe_dir>/../../apps/linux/bin` or `./apps/linux/bin`
/// 5. Distro install -> `/usr/lib/dabbler/bin` (fallback `/usr/lib/snatch/bin` or `/usr/lib/universal-downloader/bin`)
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
        assert_eq!(idle.pill_label, "Idle");
        assert_eq!(idle.percent_text, "—");
        assert!(!idle.progress_pulse);
        assert_eq!(idle.meta_line, "Saving to /home/user/Downloads");

        // Preparing pulses the progress bar.
        let mut prep = sample_job("p1", JobState::Preparing, 10);
        prep.status_message = "Preparing...".to_string();
        model.upsert_job(prep);
        let prep_view = model.status_card_view();
        assert_eq!(prep_view.pill_label, "Running");
        assert_eq!(prep_view.percent_text, "…");
        assert!(prep_view.progress_pulse);
        assert!(prep_view.show_cancel);

        // Downloading renders tabular percent + playlist meta line.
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
        assert_eq!(dl_view.phase_label, "Downloading video (Item 2 of 8)");
        assert_eq!(dl_view.percent_text, "64.2%");
        assert!(!dl_view.progress_pulse);
        assert!((dl_view.progress_fraction.unwrap() - 0.642).abs() < 1e-4);
        assert_eq!(
            dl_view.meta_line,
            "42.8 MiB · 3.4 MiB/s · ETA 00:12 · Item 2 of 8"
        );

        // Failed renders actionable error banner + retry id.
        let mut fail = sample_job("p1", JobState::Failed, 10);
        fail.error = Some("Login required".to_string());
        fail.error_hint = Some("Enable Firefox cookies and retry.".to_string());
        model.upsert_job(fail);
        let fail_view = model.status_card_view();
        assert_eq!(fail_view.pill_label, "Error");
        assert_eq!(fail_view.error_summary.as_deref(), Some("Login required"));
        assert_eq!(
            fail_view.error_hint.as_deref(),
            Some("Enable Firefox cookies and retry.")
        );
        assert_eq!(fail_view.retry_job_id.as_deref(), Some("p1"));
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
        // 1. Flatpak takes precedence when /.flatpak-info and /app/bin exist.
        let p = resolve_linux_bundled_bin_dir(
            true,
            Some("/tmp/appdir"),
            Some(Path::new("/usr/bin")),
            |dir| dir == Path::new("/app/bin"),
        );
        assert_eq!(p, Some(PathBuf::from("/app/bin")));

        // 2. AppImage APPDIR takes precedence outside Flatpak.
        let p = resolve_linux_bundled_bin_dir(
            false,
            Some("/tmp/.mount_UD"),
            Some(Path::new("/usr/bin")),
            |dir| dir == Path::new("/tmp/.mount_UD/usr/bin"),
        );
        assert_eq!(p, Some(PathBuf::from("/tmp/.mount_UD/usr/bin")));

        // 3. Executable sibling `bin/` before `/usr/lib/universal-downloader/bin`.
        let p = resolve_linux_bundled_bin_dir(false, None, Some(Path::new("/opt/ud")), |dir| {
            dir == Path::new("/opt/ud/bin") || dir == Path::new("/usr/lib/universal-downloader/bin")
        });
        assert_eq!(p, Some(PathBuf::from("/opt/ud/bin")));

        // 4. Distro path fallback.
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
        assert!(!chip.spinning);
        assert!(!chip.is_issue);
        assert_eq!(
            format_tool_subtitle(&ready.yt_dlp),
            "2026.12.06 (user-updated) — /app/bin/yt-dlp"
        );

        let uri = path_to_file_uri(Path::new("/home/user/My Videos/clip [1].mp4"));
        assert_eq!(uri, "file:///home/user/My%20Videos/clip%20%5B1%5D.mp4");
    }

    #[test]
    fn theme_cycle_wraps_cleanly() {
        assert_eq!(
            next_theme_preference(ThemePreference::System),
            ThemePreference::Light
        );
        assert_eq!(
            next_theme_preference(ThemePreference::Light),
            ThemePreference::Dark
        );
        assert_eq!(
            next_theme_preference(ThemePreference::Dark),
            ThemePreference::System
        );
    }

    #[test]
    fn reveal_target_falls_back_to_output_dir_when_file_missing() {
        let file = Path::new("/home/user/Downloads/video.mp4");
        let dir = Path::new("/home/user/Downloads");

        // File exists -> highlight file.
        assert_eq!(
            resolve_reveal_target(Some(file), dir, |p| p == file),
            Some(RevealTarget::File(file.to_path_buf()))
        );

        // File was moved/deleted -> fall back to output_dir.
        assert_eq!(
            resolve_reveal_target(Some(file), dir, |_| false),
            Some(RevealTarget::Folder(dir.to_path_buf()))
        );

        // No primary file recorded -> open output_dir.
        assert_eq!(
            resolve_reveal_target(None, dir, |_| true),
            Some(RevealTarget::Folder(dir.to_path_buf()))
        );

        // Neither available -> None.
        assert_eq!(resolve_reveal_target(None, Path::new(""), |_| false), None);
    }
}
