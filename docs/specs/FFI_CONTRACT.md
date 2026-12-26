# FFI & Core API Contract Specification

- **Status**: Active
- **Last Updated**: 2026-12-26
- **Scope**: `crates/downloader-ffi/`, `crates/downloader-bindgen/`, `apps/macos/` (Swift bindings), `apps/windows/` (C# bindings), `apps/linux/` (direct Rust usage)
- **Related Docs**: [ARCHITECTURE.md](../ARCHITECTURE.md), [DOWNLOAD_ENGINE.md](DOWNLOAD_ENGINE.md), [COOKIES_AND_AUTH.md](COOKIES_AND_AUTH.md), [SETTINGS_AND_STORAGE.md](SETTINGS_AND_STORAGE.md)

---

## 1. Strategy & Tooling Pin

`crates/downloader-ffi` wraps `crates/downloader-core` using **Mozilla UniFFI** (`uniffi` proc-macros, no duplicated `.udl` files needed):

- **macOS (Swift)**: Official `uniffi-bindgen generate --language swift` (built from `crates/downloader-bindgen`) -> compiled into universal (`arm64` + `x86_64`) `DownloaderCoreFFI.xcframework` + local Swift Package `DownloaderCore`.
- **Windows (C#)**: **`uniffi-bindgen-cs`** (`NordSecurity/uniffi-bindgen-cs`) -> generates idiomatic C# bindings (`DownloaderCore.cs`) paired with `downloader_ffi.dll` (`win-x64` / `win-arm64`).
- **Linux (Rust)**: `apps/linux` imports `crates/downloader-core` directly as a Cargo workspace dependency — **no UniFFI layer is compiled or invoked on Linux**, though Linux uses the exact same domain DTOs and `DownloaderService` methods.

### Generator Crate
`crates/downloader-bindgen` holds only the `uniffi-bindgen` command. It is the one crate that enables UniFFI's `cli` feature. Never enable `cli` in `downloader-ffi`: it makes every build of the shipped library compile `uniffi_bindgen`, which took 50 seconds of an 80-second clean release build, and Windows never uses it.

### Strict Version Pinning Rule
`uniffi-bindgen-cs` uses composite Git tags `vX.Y.Z+vA.B.C` where `A.B.C` is the exact compatible `uniffi` crate version.
- **Current Pinned Pair**:
  - `uniffi` crate (root `Cargo.toml` `[workspace.dependencies]`): **`=0.32.2`**
  - `NordSecurity/uniffi-bindgen-cs` Git tag (`scripts/gen-csharp-bindings.ps1`): **`v0.12.1+v0.32.2`**
- Both `Cargo.toml` (`uniffi = "=0.32.2"`) and `scripts/gen-csharp-bindings.ps1` (`--tag v0.12.1+v0.32.2`) MUST stay aligned to a verified matching pair.
- **Never** bump `uniffi` independently without verifying and updating `uniffi-bindgen-cs` and updating this spec.

---

## 2. Exported Data Types (`crates/downloader-ffi/src/types.rs`)

Except for `AppSettingsDto`, `DownloaderEvent` and `FfiError`, these are the `downloader-core` types themselves, described to UniFFI with `#[uniffi::remote]` instead of being copied. The `Dto` names are type aliases. A field or variant that differs from the core type is a compile error.

### 2.1 Enums
```rust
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
    Safari, // macOS only; rejected on Windows/Linux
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
```

### 2.2 Records (DTOs)
```rust
#[uniffi::remote(Record)]
pub struct DownloadRequestDto {
    pub target: DownloadTarget,
    pub url: String,
    pub output_dir: Option<String>,     // Falls back to saved settings.output_dir
    pub youtube_mode: YouTubeMode,      // Ignored for Instagram
    pub resolution: VideoResolution,    // Ignored for AudioMp3 & Instagram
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
    pub percent: Option<f32>,           // 0.0..=100.0 when known
    pub total_size: Option<String>,     // e.g., "42.8MiB"
    pub speed: Option<String>,          // e.g., "3.4MiB/s"
    pub eta: Option<String>,            // e.g., "00:12"
    pub playlist_index: Option<u32>,
    pub playlist_count: Option<u32>,
    pub error: Option<String>,
    pub error_hint: Option<String>,
    pub logs: Vec<String>,              // Capped ring buffer (<= 2,000 ANSI-stripped lines)
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, uniffi::Record)]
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
    pub auto_check_app_updates: bool,   // Dabbler self-update checks (docs/specs/APP_UPDATES.md)
    // `skipped_app_version` is core-managed and intentionally NOT in the DTO;
    // `update_settings` preserves the stored value.
}

#[uniffi::remote(Record)]
pub struct BrowserInfo {
    pub kind: BrowserKind,
    pub display_name: String,
    pub detected: bool,
}

#[uniffi::remote(Record)]
pub struct ToolVersionInfo {
    pub name: String,                   // "yt-dlp" | "ffmpeg" | "deno"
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

// App self-update (docs/specs/APP_UPDATES.md)
#[uniffi::remote(Record)]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_notes: String,          // GitHub release body (Markdown)
    pub release_url: String,            // Release page (html_url)
    pub published_at: Option<String>,
    pub asset_size: Option<u64>,
    pub can_auto_install: bool,         // false => UI opens release_url instead of downloading
}

#[uniffi::remote(Enum)]
pub enum AppUpdateState {
    Idle,
    Checking,
    UpToDate { current_version: String },
    Available { info: AppUpdateInfo },
    Downloading { info: AppUpdateInfo, downloaded_bytes: u64, total_bytes: Option<u64> },
    ReadyToInstall { info: AppUpdateInfo },
    Installing { info: AppUpdateInfo },
    Failed { message: String, info: Option<AppUpdateInfo> },
}

#[uniffi::remote(Record)]
pub struct AppUpdateInstallResult {
    pub relaunch_path: Option<String>,  // macOS .app / Linux AppImage; None on Windows
}
```

The Rust parser emits `ParsedStdoutLine::ItemStart` and calls `EngineCallbacks::on_item_start` for each YouTube entry. Both are internal to Rust. The existing `JobUpdated` snapshot carries the active `title`, one-based `playlist_index`, optional `playlist_count` and current entry’s `percent` across selected streams. A new entry clears transfer metrics. The terminal title still uses the first committed stem when available. The UniFFI record layout and callback interface are unchanged.

The Rust-only `DownloadEngine::new` takes `&AppPaths` for the staging root and the user home used by macOS Firefox checks. No paths are added to UniFFI. For a failed macOS Firefox lookup, `JobSnapshot.error` carries the stable summary `Firefox cookies are unavailable.` and `error_hint` explains recovery. Swift uses the summary to label retry actions and the `Privacy & Security` hint for the settings link.

### 2.3 Errors
```rust
#[derive(Debug, thiserror::Error, uniffi::Error)]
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
```

`UpdateBlocked` covers both yt-dlp update refusals and app self-update refusals (`CoreError::AppUpdateBlocked`, e.g. "nothing to install" or "downloads are active"). App update failures (`CoreError::AppUpdateFailed`) map to `Internal`.

---

## 3. Event Callback Interface (`crates/downloader-ffi/src/callback.rs`)

Events are pushed from Rust background threads to the platform UI:

```rust
#[derive(Clone, Debug, uniffi::Enum)]
pub enum DownloaderEvent {
    JobUpdated { job: JobSnapshot },
    JobLogAppended { job_id: String, line: String },
    FileCommitted { job_id: String, final_path: String },
    QueueChanged { jobs: Vec<JobSnapshot> },
    SidecarStatusChanged { status: SidecarStatusDto },
    SettingsChanged { settings: AppSettingsDto },
    HistoryChanged,
    AppUpdateStateChanged { state: AppUpdateState },
}

#[uniffi::export(callback_interface)]
pub trait DownloaderEventListener: Send + Sync {
    fn on_event(&self, event: DownloaderEvent);
}
```

### Ordering Guarantee
Job events are sent in the order the changes were made. Each `QueueChanged` list is at least as new as every `JobUpdated` before it. A finished job's `JobUpdated` comes before the `HistoryChanged` for its history entry.

### Threading Guarantee
- `on_event` is ALWAYS invoked on a background Tokio worker thread, **never** holding internal mutexes in `downloader-core` (so re-entrant reads from the UI callback cannot deadlock).
- Platform UIs MUST dispatch `on_event` handling onto their UI main thread asynchronously and return promptly from `on_event`.

---

## 4. Client Facade (`DownloaderClient`)

```rust
#[derive(uniffi::Object)]
pub struct DownloaderClient { /* wraps Arc<DownloaderService> */ }

#[uniffi::export]
impl DownloaderClient {
    #[uniffi::constructor]
    pub fn new(
        bundled_bin_dir: Option<String>,
        listener: Box<dyn DownloaderEventListener>,
    ) -> Result<Arc<Self>, FfiError>;

    // Validation & Discovery
    pub fn detect_target(&self, url: String) -> Option<DownloadTarget>;
    pub fn supported_browsers(&self) -> Vec<BrowserInfo>;

    // Settings
    pub fn get_settings(&self) -> AppSettingsDto;
    pub fn update_settings(&self, settings: AppSettingsDto) -> Result<AppSettingsDto, FfiError>;
    pub fn set_output_dir(&self, output_dir: String) -> Result<String, FfiError>;

    // Downloads & Queue
    pub fn enqueue_download(&self, request: DownloadRequestDto) -> Result<JobSnapshot, FfiError>;
    pub fn list_jobs(&self) -> Vec<JobSnapshot>;
    pub fn get_job(&self, job_id: String) -> Option<JobSnapshot>;
    pub fn cancel_job(&self, job_id: String) -> Result<(), FfiError>;
    pub fn retry_job(&self, job_id: String) -> Result<JobSnapshot, FfiError>;
    pub fn retry_job_with_cookies(&self, job_id: String, cookies: CookieConfig) -> Result<JobSnapshot, FfiError>;
    pub fn remove_job(&self, job_id: String) -> Result<(), FfiError>;
    pub fn clear_finished_jobs(&self);

    // History
    pub fn list_history(&self, limit: u32) -> Result<Vec<HistoryEntryDto>, FfiError>;
    pub fn delete_history_entry(&self, id: String) -> Result<(), FfiError>;
    pub fn clear_history(&self) -> Result<(), FfiError>;

    // Sidecars / Tools
    pub fn get_sidecar_status(&self) -> SidecarStatusDto;
    pub fn refresh_sidecars(&self);
    pub fn trigger_yt_dlp_update(&self) -> Result<(), FfiError>;

    // App self-update (docs/specs/APP_UPDATES.md §4)
    pub fn current_app_version(&self) -> String;
    pub fn get_app_update_state(&self) -> AppUpdateState;
    pub fn start_automatic_app_update_checks(&self);       // once, after the main window shows; also covers yt-dlp
    pub fn check_for_app_update(&self, user_initiated: bool);
    pub fn download_app_update(&self) -> Result<(), FfiError>;
    pub fn install_app_update(&self) -> Result<AppUpdateInstallResult, FfiError>; // BLOCKING
    pub fn skip_app_update_version(&self, version: String) -> Result<(), FfiError>;

    // Lifecycle
    pub fn shutdown(&self);
}
```

### Shutdown Semantics
Each native app calls `client.shutdown()` on application termination. `shutdown()` cancels any active downloads (killing child `yt-dlp`/`ffmpeg`/`deno` process trees cleanly), removes active staging directories, flushes SQLite WAL, and shuts down the Tokio runtime within a bounded grace period (`<= 2s`).

---

## 5. Binding Generation Commands

- **macOS**: `./scripts/gen-swift-bindings.sh`
  - Builds universal `aarch64-apple-darwin` + `x86_64-apple-darwin` staticlibs (`libdownloader_ffi.a`) via `lipo` when both `rustup` targets are installed, and gracefully falls back to the host architecture (`uname -m`) on single-target Homebrew Rust toolchains.
  - Runs `uniffi-bindgen generate --library ... --crate downloader_ffi --language swift --metadata-no-deps --no-format --out-dir ...`, producing `apps/macos/Packages/DownloaderCore/Sources/DownloaderCore/DownloaderCore.swift` (per `module_name = "DownloaderCore"` in `crates/downloader-ffi/uniffi.toml`).
  - Builds the generator from `crates/downloader-bindgen` once per UniFFI version and keeps it in `apps/macos/build/uniffi-bindgen/` (gitignored; CI caches the folder). Delete that folder after changing `downloader-bindgen` itself.
  - Keeps `--no-format`. UniFFI 0.32.2 runs `xcrun swift-format` without `--in-place` and discards the result, so formatting never changes the output. It took about 11 minutes per run on GitHub's Xcode 16.4 runners.
  - Wraps the static library + generated `DownloaderCoreFFI.h` and `module.modulemap` into `apps/macos/Packages/DownloaderCore/Binaries/DownloaderCoreFFI.xcframework`.
- **Windows**: `pwsh ./scripts/gen-csharp-bindings.ps1`
  - Enforces the pinned `uniffi = "=0.32.2"` <-> `NordSecurity/uniffi-bindgen-cs` tag `v0.12.1+v0.32.2` alignment.
  - Builds `x86_64-pc-windows-msvc` (or configurable `-Target`, e.g. `aarch64-pc-windows-msvc`) cdylib (`downloader_ffi.dll`).
  - Runs `uniffi-bindgen-cs --library ... --out-dir apps/windows/src/UniversalDownloader/Native` producing `DownloaderCore.cs`.
  - Copies `downloader_ffi.dll` into `apps/windows/src/UniversalDownloader/Native/` (copied to output directory via `.csproj` `<Content CopyToOutputDirectory="PreserveNewest" />`).
