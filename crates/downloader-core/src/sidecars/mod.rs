pub mod manifest;
pub mod updater;

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::RwLock;
use std::time::{Duration, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::io::AsyncReadExt;

use crate::config::write_atomic;
use crate::engine::process::ManagedProcess;
use crate::error::CoreError;
use crate::models::{SidecarHealth, SidecarStatus, ToolVersionInfo};
use crate::sidecars::manifest::{compare_yt_dlp_versions, SidecarTool};

/// Timeout for lightweight native sidecar probes (`ffmpeg`, `deno`).
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
/// Generous timeout for standalone PyInstaller `yt-dlp` binaries (`yt-dlp_macos`, `yt-dlp.exe`,
/// `yt-dlp_linux`), whose first-run unpack + OS AV/Gatekeeper scan regularly exceeds 5–10 seconds.
pub const YT_DLP_PROBE_TIMEOUT: Duration = Duration::from_secs(30);
const BUSY_PROBE_RETRIES: u32 = 20;
const BUSY_PROBE_RETRY_DELAY: Duration = Duration::from_millis(25);

const PROBE_CACHE_SCHEMA_VERSION: u32 = 1;
const SIDECARS_MANIFEST_FILE_NAME: &str = "sidecars-manifest.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProbeOutcome {
    Ok(String),
    TimedOut,
    Failed,
}

impl ProbeOutcome {
    pub fn into_version(self) -> Option<String> {
        match self {
            Self::Ok(ver) => Some(ver),
            Self::TimedOut | Self::Failed => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedSidecar {
    pub path: PathBuf,
    pub is_user_updated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedDownloadTools {
    pub yt_dlp: PathBuf,
    pub ffmpeg_dir: PathBuf,
    pub deno: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct FileFingerprint {
    file_size: u64,
    modified_secs: u64,
    modified_nanos: u32,
    #[serde(default)]
    inode: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct CachedProbeEntry {
    fingerprint: FileFingerprint,
    version: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct ProbeCacheFile {
    schema_version: u32,
    #[serde(default)]
    entries: BTreeMap<String, CachedProbeEntry>,
}

#[derive(Debug, Deserialize)]
struct BundledSidecarsManifest {
    #[serde(default)]
    entries: Vec<BundledManifestEntry>,
}

#[derive(Debug, Deserialize)]
struct BundledManifestEntry {
    tool: String,
    #[serde(default)]
    resolved_version: Option<String>,
    #[serde(default)]
    output_sizes: BTreeMap<String, u64>,
}

/// Manages resolution, startup readiness probing, fingerprint-cached version lookup,
/// and safe self-updates for sidecar binaries.
pub struct SidecarManager {
    user_bin_dir: PathBuf,
    bundled_bin_dir: Option<PathBuf>,
    allow_system_binaries: AtomicBool,
    cache_path: Option<PathBuf>,
    probe_cache: RwLock<BTreeMap<String, CachedProbeEntry>>,
    /// Files the OS refused to start in this session. The bundled manifest says nothing about these.
    failed_to_start: RwLock<HashSet<PathBuf>>,
    status: RwLock<SidecarStatus>,
    /// One probe at a time, so an older one can't overwrite the status of a newer one.
    probing: tokio::sync::Mutex<()>,
}

impl SidecarManager {
    pub fn new_with_cache(
        user_bin_dir: PathBuf,
        bundled_bin_dir: Option<PathBuf>,
        allow_system_binaries: bool,
        cache_path: Option<PathBuf>,
    ) -> Self {
        let initial_cache = cache_path
            .as_deref()
            .map(load_probe_cache)
            .unwrap_or_default();

        let mgr = Self {
            user_bin_dir,
            bundled_bin_dir,
            allow_system_binaries: AtomicBool::new(allow_system_binaries),
            cache_path,
            probe_cache: RwLock::new(initial_cache),
            failed_to_start: RwLock::default(),
            status: RwLock::new(SidecarStatus::checking()),
            probing: tokio::sync::Mutex::default(),
        };

        if let Some(hydrated) = mgr.try_hydrate_fast_status() {
            mgr.set_cached_status(hydrated);
        }

        mgr
    }

    pub fn user_bin_dir(&self) -> &Path {
        &self.user_bin_dir
    }

    pub fn set_allow_system_binaries(&self, allow: bool) {
        self.allow_system_binaries
            .store(allow, AtomicOrdering::Relaxed);
    }

    pub fn allow_system_binaries(&self) -> bool {
        self.allow_system_binaries.load(AtomicOrdering::Relaxed)
    }

    pub fn cached_status(&self) -> SidecarStatus {
        self.status
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_else(|_| SidecarStatus::checking())
    }

    pub fn set_cached_status(&self, status: SidecarStatus) {
        if let Ok(mut guard) = self.status.write() {
            *guard = status;
        }
    }

    pub fn set_updating_status(&self) -> SidecarStatus {
        let mut status = self.cached_status();
        status.health = SidecarHealth::Updating;
        status.summary_message = "Updating yt-dlp...".to_string();
        self.set_cached_status(status.clone());
        status
    }

    /// Record a freshly verified binary version in the fingerprint probe cache so subsequent
    /// checks (e.g. immediately after a verified `yt-dlp` self-update) avoid re-spawning it.
    pub fn record_verified_probe(&self, path: &Path, version: &str) {
        let stored = file_fingerprint(path).is_some_and(|fp| self.cache_store(path, fp, version));
        if stored {
            self.persist_probe_cache();
        }
    }

    /// The binary could not be started: forget its version and run it at the next check.
    pub fn invalidate_cached_probe(&self, path: &Path) {
        if let Ok(mut guard) = self.failed_to_start.write() {
            guard.insert(path.to_path_buf());
        }
        let cache_dirty = AtomicBool::new(false);
        self.cache_remove(path, &cache_dirty);
        if cache_dirty.into_inner() {
            self.persist_probe_cache();
        }
    }

    /// Resolve a binary following strict precedence:
    /// 1. User-managed `<app_data_dir>/bin/<exe>`
    /// 2. Bundled `<bundled_bin_dir>/<exe>`
    /// 3. System `PATH` (only when `allow_system_binaries == true`)
    pub fn resolve_binary(&self, tool: SidecarTool) -> Option<ResolvedSidecar> {
        let exe = tool.executable_name();

        let user_candidate = self.user_bin_dir.join(exe);
        if is_executable_file(&user_candidate) {
            return Some(ResolvedSidecar {
                path: user_candidate,
                is_user_updated: true,
            });
        }

        if let Some(bundled_dir) = &self.bundled_bin_dir {
            let bundled_candidate = bundled_dir.join(exe);
            if is_executable_file(&bundled_candidate) {
                return Some(ResolvedSidecar {
                    path: bundled_candidate,
                    is_user_updated: false,
                });
            }
        }

        if self.allow_system_binaries() {
            if let Some(system_path) = find_on_path(exe) {
                return Some(ResolvedSidecar {
                    path: system_path,
                    is_user_updated: false,
                });
            }
        }

        None
    }

    /// Resolve tools required to execute a download.
    /// Prefers verified paths from the most recent probe when available and still executable,
    /// falling back to filesystem resolution.
    pub fn resolve_for_download(&self) -> Result<ResolvedDownloadTools, CoreError> {
        let cached = self.cached_status();

        let verified_path = |info: &ToolVersionInfo| -> Option<PathBuf> {
            if !info.available {
                return None;
            }
            let path = PathBuf::from(info.resolved_path.as_deref()?);
            if is_executable_file(&path) {
                Some(path)
            } else {
                None
            }
        };

        let yt_dlp = verified_path(&cached.yt_dlp)
            .or_else(|| self.resolve_binary(SidecarTool::YtDlp).map(|r| r.path))
            .ok_or_else(|| {
                CoreError::SidecarMissing(
                    "yt-dlp binary is missing. Open Settings > Tools to repair media tools."
                        .to_string(),
                )
            })?;

        let ffmpeg = verified_path(&cached.ffmpeg)
            .or_else(|| self.resolve_binary(SidecarTool::Ffmpeg).map(|r| r.path))
            .ok_or_else(|| {
                CoreError::SidecarMissing(
                    "FFmpeg binary is missing. Open Settings > Tools to repair media tools."
                        .to_string(),
                )
            })?;

        let ffmpeg_dir = ffmpeg.parent().map(Path::to_path_buf).ok_or_else(|| {
            CoreError::SidecarMissing("Could not determine FFmpeg directory.".to_string())
        })?;

        let deno = verified_path(&cached.deno)
            .or_else(|| self.resolve_binary(SidecarTool::Deno).map(|r| r.path));

        Ok(ResolvedDownloadTools {
            yt_dlp,
            ffmpeg_dir,
            deno,
        })
    }

    /// Run async readiness probes concurrently (`yt-dlp`, `ffmpeg`, `deno`), using the
    /// fingerprint probe cache and verified bundled manifest fast-path whenever binaries on
    /// disk are unchanged. Also enforces the newer-bundled-beats-stale-user-override rule.
    pub async fn probe_all(&self) -> SidecarStatus {
        let _probing = self.probing.lock().await;
        let status = self.probe_tools().await;
        let Ok(mut current) = self.status.write() else {
            return status;
        };
        // A running yt-dlp update ends with its own probe and reports its result then.
        if current.health != SidecarHealth::Updating {
            *current = status;
        }
        current.clone()
    }

    /// Probe after a `yt-dlp` update, ending the `Updating` status with `summary_message`.
    pub async fn probe_after_update(&self, summary_message: String) -> SidecarStatus {
        let _probing = self.probing.lock().await;
        let status = SidecarStatus {
            summary_message,
            ..self.probe_tools().await
        };
        self.set_cached_status(status.clone());
        status
    }

    async fn probe_tools(&self) -> SidecarStatus {
        let bundled_manifest = self.load_bundled_manifest();
        let cache_dirty = AtomicBool::new(false);

        let (yt_dlp, ffmpeg, deno) = tokio::join!(
            self.probe_yt_dlp(bundled_manifest.as_ref(), &cache_dirty),
            self.probe_simple_tool(
                SidecarTool::Ffmpeg,
                &["-version"],
                bundled_manifest.as_ref(),
                &cache_dirty,
            ),
            self.probe_simple_tool(
                SidecarTool::Deno,
                &["--version"],
                bundled_manifest.as_ref(),
                &cache_dirty,
            ),
        );

        if cache_dirty.load(AtomicOrdering::Relaxed) {
            self.persist_probe_cache();
        }

        build_sidecar_status(yt_dlp, ffmpeg, deno)
    }

    /// Attempt to build a complete `SidecarStatus` purely from `stat()` + probe cache +
    /// verified bundled manifest (zero subprocess spawns). Returns `None` if any present
    /// binary still needs a live probe or if a stale user override needs cleanup.
    fn try_hydrate_fast_status(&self) -> Option<SidecarStatus> {
        let bundled_manifest = self.load_bundled_manifest();

        let yt_dlp = self.try_fast_yt_dlp(bundled_manifest.as_ref())?;
        let ffmpeg = self.try_fast_simple_tool(SidecarTool::Ffmpeg, bundled_manifest.as_ref())?;
        let deno = self.try_fast_simple_tool(SidecarTool::Deno, bundled_manifest.as_ref())?;

        Some(build_sidecar_status(yt_dlp, ffmpeg, deno))
    }

    fn try_fast_yt_dlp(
        &self,
        bundled_manifest: Option<&BundledSidecarsManifest>,
    ) -> Option<ToolVersionInfo> {
        let exe = SidecarTool::YtDlp.executable_name();
        let user_path = self.user_bin_dir.join(exe);
        let bundled_path = self.bundled_bin_dir.as_ref().map(|d| d.join(exe));

        let user_exists = is_executable_file(&user_path);
        let bundled_exists = bundled_path.as_deref().is_some_and(is_executable_file);

        let user_ver = if user_exists {
            Some(self.cache_lookup(&user_path)?)
        } else {
            None
        };

        let bundled_ver =
            if let Some(b_path) = bundled_path.as_deref().filter(|_| bundled_exists) {
                Some(self.cache_lookup(b_path).or_else(|| {
                    self.manifest_version(bundled_manifest, SidecarTool::YtDlp, b_path)
                })?)
            } else {
                None
            };

        let bundled = bundled_ver.zip(bundled_path);
        if let Some(user_ver) = user_ver {
            // Defer stale user-override cleanup to async `probe_all()`.
            if is_newer_than(&bundled, &user_ver) {
                return None;
            }
            return Some(ToolVersionInfo::found("yt-dlp", user_ver, &user_path, true));
        }
        if let Some((version, path)) = bundled {
            return Some(ToolVersionInfo::found("yt-dlp", version, &path, false));
        }
        if self.allow_system_binaries() {
            if let Some(path) = find_on_path(exe) {
                let version = self.cache_lookup(&path)?;
                return Some(ToolVersionInfo::found("yt-dlp", version, &path, false));
            }
        }
        Some(ToolVersionInfo::missing("yt-dlp"))
    }

    fn try_fast_simple_tool(
        &self,
        tool: SidecarTool,
        bundled_manifest: Option<&BundledSidecarsManifest>,
    ) -> Option<ToolVersionInfo> {
        let Some(resolved) = self.resolve_binary(tool) else {
            return Some(ToolVersionInfo::missing(tool.display_name()));
        };

        let is_bundled = !resolved.is_user_updated && self.is_in_bundled_dir(&resolved.path);
        let version = self.cache_lookup(&resolved.path).or_else(|| {
            if is_bundled {
                self.manifest_version(bundled_manifest, tool, &resolved.path)
            } else {
                None
            }
        })?;

        Some(ToolVersionInfo::found(
            tool.display_name(),
            version,
            &resolved.path,
            resolved.is_user_updated,
        ))
    }

    async fn probe_yt_dlp(
        &self,
        bundled_manifest: Option<&BundledSidecarsManifest>,
        cache_dirty: &AtomicBool,
    ) -> ToolVersionInfo {
        let exe = SidecarTool::YtDlp.executable_name();
        let user_path = self.user_bin_dir.join(exe);
        let bundled_path = self.bundled_bin_dir.as_ref().map(|d| d.join(exe));

        let user_file = file_fingerprint(&user_path);
        let user_exists = user_file.is_some();
        let bundled_exists = bundled_path.as_deref().is_some_and(is_executable_file);
        let remove_user_override = || {
            // An update may have replaced the file while the old one was probed.
            if file_fingerprint(&user_path) == user_file {
                let _ = fs::remove_file(&user_path);
                self.cache_remove(&user_path, cache_dirty);
            }
        };

        // Probe user override and bundled binary concurrently whenever both exist & miss cache.
        let (user_outcome, bundled_outcome) = tokio::join!(
            async {
                if user_exists {
                    self.probe_binary_cached(
                        SidecarTool::YtDlp,
                        &user_path,
                        &["--version"],
                        YT_DLP_PROBE_TIMEOUT,
                        None,
                        cache_dirty,
                    )
                    .await
                } else {
                    ProbeOutcome::Failed
                }
            },
            async {
                match bundled_path.as_deref() {
                    Some(path) if bundled_exists => {
                        self.probe_binary_cached(
                            SidecarTool::YtDlp,
                            path,
                            &["--version"],
                            YT_DLP_PROBE_TIMEOUT,
                            bundled_manifest,
                            cache_dirty,
                        )
                        .await
                    }
                    _ => ProbeOutcome::Failed,
                }
            }
        );

        // Remove corrupt/unrunnable user override so subsequent resolution never picks it.
        // Never delete a user override merely because a cold PyInstaller probe timed out.
        if user_exists && matches!(user_outcome, ProbeOutcome::Failed) {
            remove_user_override();
        }

        // Per SIDECAR_BINARIES.md §2.1: if app-bundled yt-dlp is strictly newer than the
        // user-cached override, bundled wins and clears the stale override.
        let bundled = bundled_outcome.into_version().zip(bundled_path);
        if let Some(user_ver) = user_outcome.into_version() {
            if !is_newer_than(&bundled, &user_ver) {
                return ToolVersionInfo::found("yt-dlp", user_ver, &user_path, true);
            }
            remove_user_override();
        }
        if let Some((version, path)) = bundled {
            return ToolVersionInfo::found("yt-dlp", version, &path, false);
        }

        if self.allow_system_binaries() {
            if let Some(sys_path) = find_on_path(exe) {
                if let Some(ver) = self
                    .probe_binary_cached(
                        SidecarTool::YtDlp,
                        &sys_path,
                        &["--version"],
                        YT_DLP_PROBE_TIMEOUT,
                        None,
                        cache_dirty,
                    )
                    .await
                    .into_version()
                {
                    return ToolVersionInfo::found("yt-dlp", ver, &sys_path, false);
                }
            }
        }

        ToolVersionInfo::missing("yt-dlp")
    }

    async fn probe_simple_tool(
        &self,
        tool: SidecarTool,
        args: &[&str],
        bundled_manifest: Option<&BundledSidecarsManifest>,
        cache_dirty: &AtomicBool,
    ) -> ToolVersionInfo {
        let Some(resolved) = self.resolve_binary(tool) else {
            return ToolVersionInfo::missing(tool.display_name());
        };
        let manifest_for_tool =
            if !resolved.is_user_updated && self.is_in_bundled_dir(&resolved.path) {
                bundled_manifest
            } else {
                None
            };
        match self
            .probe_binary_cached(
                tool,
                &resolved.path,
                args,
                PROBE_TIMEOUT,
                manifest_for_tool,
                cache_dirty,
            )
            .await
            .into_version()
        {
            Some(version) => ToolVersionInfo::found(
                tool.display_name(),
                version,
                &resolved.path,
                resolved.is_user_updated,
            ),
            None => ToolVersionInfo::missing(tool.display_name()),
        }
    }

    async fn probe_binary_cached(
        &self,
        tool: SidecarTool,
        path: &Path,
        args: &[&str],
        timeout: Duration,
        bundled_manifest: Option<&BundledSidecarsManifest>,
        cache_dirty: &AtomicBool,
    ) -> ProbeOutcome {
        if let Some(version) = self.cache_lookup(path) {
            return ProbeOutcome::Ok(version);
        }

        // Taken before the probe: the file may be replaced while it runs.
        let fingerprint = file_fingerprint(path);
        let outcome = match self.manifest_version(bundled_manifest, tool, path) {
            Some(version) => ProbeOutcome::Ok(version),
            None => probe_binary_version_outcome(path, args, timeout).await,
        };
        if let (ProbeOutcome::Ok(version), Some(fingerprint)) = (&outcome, fingerprint) {
            if self.cache_store(path, fingerprint, version) {
                cache_dirty.store(true, AtomicOrdering::Relaxed);
            }
            if let Ok(mut guard) = self.failed_to_start.write() {
                guard.remove(path);
            }
        }
        outcome
    }

    fn manifest_version(
        &self,
        manifest: Option<&BundledSidecarsManifest>,
        tool: SidecarTool,
        path: &Path,
    ) -> Option<String> {
        let failed = self.failed_to_start.read().ok()?.contains(path);
        (!failed)
            .then(|| manifest_version(manifest, tool, path))
            .flatten()
    }

    fn is_in_bundled_dir(&self, path: &Path) -> bool {
        self.bundled_bin_dir
            .as_deref()
            .is_some_and(|dir| path.parent() == Some(dir))
    }

    fn load_bundled_manifest(&self) -> Option<BundledSidecarsManifest> {
        let dir = self.bundled_bin_dir.as_deref()?;
        let manifest_path = dir.join(SIDECARS_MANIFEST_FILE_NAME);
        let raw = fs::read_to_string(manifest_path).ok()?;
        serde_json::from_str(&raw).ok()
    }

    fn cache_lookup(&self, path: &Path) -> Option<String> {
        let fp = file_fingerprint(path)?;
        let key = cache_key(path);
        let guard = self.probe_cache.read().ok()?;
        let entry = guard.get(&key)?;
        if entry.fingerprint == fp && !entry.version.trim().is_empty() {
            Some(entry.version.clone())
        } else {
            None
        }
    }

    fn cache_store(&self, path: &Path, fingerprint: FileFingerprint, version: &str) -> bool {
        let key = cache_key(path);
        let new_entry = CachedProbeEntry {
            fingerprint,
            version: version.to_string(),
        };
        let Ok(mut guard) = self.probe_cache.write() else {
            return false;
        };
        if guard.get(&key) == Some(&new_entry) {
            return false;
        }
        guard.insert(key, new_entry);
        true
    }

    fn cache_remove(&self, path: &Path, cache_dirty: &AtomicBool) {
        let key = cache_key(path);
        if let Ok(mut guard) = self.probe_cache.write() {
            if guard.remove(&key).is_some() {
                cache_dirty.store(true, AtomicOrdering::Relaxed);
            }
        }
    }

    fn persist_probe_cache(&self) {
        let Some(cache_path) = self.cache_path.as_deref() else {
            return;
        };
        let entries = match self.probe_cache.read() {
            Ok(guard) => guard.clone(),
            Err(_) => return,
        };
        save_probe_cache(cache_path, &entries);
    }
}

fn is_newer_than(bundled: &Option<(String, PathBuf)>, user_version: &str) -> bool {
    bundled.as_ref().is_some_and(|(version, _)| {
        compare_yt_dlp_versions(version, user_version) == Ordering::Greater
    })
}

fn build_sidecar_status(
    yt_dlp: ToolVersionInfo,
    ffmpeg: ToolVersionInfo,
    deno: ToolVersionInfo,
) -> SidecarStatus {
    let (health, summary_message) = if !yt_dlp.available || !ffmpeg.available {
        let mut missing = Vec::new();
        if !yt_dlp.available {
            missing.push("yt-dlp");
        }
        if !ffmpeg.available {
            missing.push("ffmpeg");
        }
        (
            SidecarHealth::Missing,
            format!("Missing required media tools: {}", missing.join(", ")),
        )
    } else if !deno.available {
        (
            SidecarHealth::Degraded,
            "Deno runtime missing — Instagram works, YouTube downloads may fail.".to_string(),
        )
    } else {
        (SidecarHealth::Ready, "All media tools ready".to_string())
    };

    SidecarStatus {
        health,
        yt_dlp,
        ffmpeg,
        deno,
        summary_message,
    }
}

/// Fast-path version lookup from `<bundled_bin_dir>/sidecars-manifest.json` for a verified
/// bundled executable whose on-disk size matches the manifest (preventing cold-start 10s
/// PyInstaller unpacks on the very first launch after install/upgrade).
fn manifest_version(
    manifest: Option<&BundledSidecarsManifest>,
    tool: SidecarTool,
    path: &Path,
) -> Option<String> {
    let manifest = manifest?;
    let meta = executable_metadata(path)?;
    if meta.len() == 0 {
        return None;
    }

    let exe_name = tool.executable_name();
    let display_name = tool.display_name();
    let entry = manifest
        .entries
        .iter()
        .find(|entry| entry.tool.eq_ignore_ascii_case(display_name))?;

    // If the manifest records exact output byte sizes, enforce an exact match so any modified,
    // replaced, or truncated binary falls back to a live subprocess probe.
    if let Some(&expected_size) = entry.output_sizes.get(exe_name) {
        if meta.len() != expected_size {
            return None;
        }
    }

    // Without a `resolved_version` a live probe reads the exact version and warms the probe cache.
    entry
        .resolved_version
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

fn cache_key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn file_fingerprint(path: &Path) -> Option<FileFingerprint> {
    let meta = executable_metadata(path)?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();

    #[cfg(unix)]
    let inode = {
        use std::os::unix::fs::MetadataExt;
        Some(meta.ino())
    };
    #[cfg(not(unix))]
    let inode = None;

    Some(FileFingerprint {
        file_size: meta.len(),
        modified_secs: modified.as_secs(),
        modified_nanos: modified.subsec_nanos(),
        inode,
    })
}

fn load_probe_cache(path: &Path) -> BTreeMap<String, CachedProbeEntry> {
    let Ok(raw) = fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let Ok(mut parsed) = serde_json::from_str::<ProbeCacheFile>(&raw) else {
        return BTreeMap::new();
    };
    if parsed.schema_version != PROBE_CACHE_SCHEMA_VERSION {
        return BTreeMap::new();
    }
    // Each AppImage launch mounts the tools at a new path.
    parsed.entries.retain(|path, _| Path::new(path).exists());
    parsed.entries
}

fn save_probe_cache(path: &Path, entries: &BTreeMap<String, CachedProbeEntry>) {
    let payload = ProbeCacheFile {
        schema_version: PROBE_CACHE_SCHEMA_VERSION,
        entries: entries.clone(),
    };
    let Ok(mut json) = serde_json::to_string_pretty(&payload) else {
        return;
    };
    json.push('\n');

    let _ = write_atomic(path, &json);
}

/// Run `<binary> <args...>` with the `YT_DLP_PROBE_TIMEOUT` (30s) and return the first non-empty stdout line.
pub async fn probe_binary_version(path: &Path, args: &[&str]) -> Option<String> {
    probe_binary_version_outcome(path, args, YT_DLP_PROBE_TIMEOUT)
        .await
        .into_version()
}

/// Run `<binary> <args...>` with an explicit timeout, distinguishing timeout from execution failure.
pub async fn probe_binary_version_outcome(
    path: &Path,
    args: &[&str],
    timeout: Duration,
) -> ProbeOutcome {
    let started = tokio::time::Instant::now();
    let mut attempts_left = BUSY_PROBE_RETRIES;
    let mut process = loop {
        match ManagedProcess::spawn(path, args, None) {
            Ok(process) => break process,
            // A process forked while this binary was being written can hold the write handle
            // for a moment (ETXTBSY), e.g. right after an update. The binary itself is fine.
            Err(err) if attempts_left > 0 && is_executable_busy(&err) => {
                attempts_left -= 1;
                tokio::time::sleep(BUSY_PROBE_RETRY_DELAY).await;
            }
            Err(_) => return ProbeOutcome::Failed,
        }
    };

    let output = tokio::time::timeout_at(started + timeout, async {
        let (mut out, mut err) = (process.take_stdout()?, process.take_stderr()?);
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        // A full stderr pipe would block the process, so read both.
        let (read, _) = tokio::join!(out.read_to_end(&mut stdout), err.read_to_end(&mut stderr));
        read.ok()?;
        process.wait().await.ok()?.success().then_some(stdout)
    })
    .await;
    let stdout = match output {
        Ok(Some(stdout)) => stdout,
        Ok(None) => return ProbeOutcome::Failed,
        Err(_) => {
            // The standalone yt-dlp is a launcher. Killing only that would leave the real
            // process running and its unpacked files (about 70 MB) on disk.
            process.terminate_tree().await;
            return ProbeOutcome::TimedOut;
        }
    };

    let stdout = String::from_utf8_lossy(&stdout);
    match stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(ToOwned::to_owned)
    {
        Some(line) => ProbeOutcome::Ok(line),
        None => ProbeOutcome::Failed,
    }
}

#[cfg(unix)]
fn is_executable_busy(err: &std::io::Error) -> bool {
    err.raw_os_error() == Some(libc::ETXTBSY)
}

#[cfg(not(unix))]
fn is_executable_busy(_err: &std::io::Error) -> bool {
    false
}

fn executable_metadata(path: &Path) -> Option<fs::Metadata> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return None;
        }
    }
    Some(meta)
}

pub(crate) fn is_executable_file(path: &Path) -> bool {
    executable_metadata(path).is_some()
}

fn find_on_path(exe_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[cfg(unix)]
    fn write_fake_bin(dir: &Path, name: &str, version_line: &str) -> PathBuf {
        let script = format!("#!/bin/sh\necho \"{version_line}\"\n");
        write_dummy_exec(dir, name, script.as_bytes())
    }

    fn write_dummy_exec(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        fs::create_dir_all(dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&path).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&path, perms).unwrap();
        }
        path
    }

    #[test]
    fn manifest_fast_path_verifies_size_and_hydrates_startup_status() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("user_bin");
        let bundled = temp.path().join("bundled");
        let cache_path = temp.path().join("cache").join("sidecar-probe-cache.json");

        let ytdlp_exe = SidecarTool::YtDlp.executable_name();
        let ffmpeg_exe = SidecarTool::Ffmpeg.executable_name();
        let deno_exe = SidecarTool::Deno.executable_name();

        let ytdlp = write_dummy_exec(&bundled, ytdlp_exe, b"ytdlp-binary-bytes");
        let ffmpeg = write_dummy_exec(&bundled, ffmpeg_exe, b"ffmpeg-binary");
        let deno = write_dummy_exec(&bundled, deno_exe, b"deno-binary");

        let manifest = serde_json::json!({
            "platform": "test",
            "arch": "test",
            "entries": [
                {
                    "tool": "yt-dlp",
                    "version": "2026.12.06",
                    "resolved_version": "2026.12.06",
                    "outputs": [ytdlp_exe],
                    "output_sizes": { ytdlp_exe: fs::metadata(&ytdlp).unwrap().len() }
                },
                {
                    "tool": "ffmpeg",
                    "version": "b6.1.1",
                    "resolved_version": "ffmpeg version 6.0",
                    "outputs": [ffmpeg_exe],
                    "output_sizes": { ffmpeg_exe: fs::metadata(&ffmpeg).unwrap().len() }
                },
                {
                    "tool": "deno",
                    "version": "v2.9.9",
                    "resolved_version": "deno 2.9.9",
                    "outputs": [deno_exe],
                    "output_sizes": { deno_exe: fs::metadata(&deno).unwrap().len() }
                }
            ]
        });
        fs::write(
            bundled.join(SIDECARS_MANIFEST_FILE_NAME),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        // Hydrates immediately in constructor with zero subprocess spawns!
        let mgr = SidecarManager::new_with_cache(
            user_bin.clone(),
            Some(bundled.clone()),
            false,
            Some(cache_path.clone()),
        );
        let initial = mgr.cached_status();
        assert_eq!(initial.health, SidecarHealth::Ready);
        assert_eq!(initial.yt_dlp.version.as_deref(), Some("2026.12.06"));
        assert_eq!(
            initial.ffmpeg.version.as_deref(),
            Some("ffmpeg version 6.0")
        );
        assert_eq!(initial.deno.version.as_deref(), Some("deno 2.9.9"));

        // Mutating the yt-dlp file size invalidates the manifest fast-path.
        write_dummy_exec(&bundled, ytdlp_exe, b"different-size-binary-bytes");
        let mgr_mismatch =
            SidecarManager::new_with_cache(user_bin, Some(bundled), false, Some(cache_path));
        assert_eq!(mgr_mismatch.cached_status().health, SidecarHealth::Checking);
    }

    #[test]
    fn record_verified_probe_persists_and_hydrates_new_manager() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("user_bin");
        let bundled = temp.path().join("bundled");
        let cache_path = temp.path().join("cache").join("sidecar-probe-cache.json");

        let ytdlp = write_dummy_exec(&bundled, SidecarTool::YtDlp.executable_name(), b"yt");
        let ffmpeg = write_dummy_exec(&bundled, SidecarTool::Ffmpeg.executable_name(), b"ff");
        let deno = write_dummy_exec(&bundled, SidecarTool::Deno.executable_name(), b"dn");

        let mgr1 = SidecarManager::new_with_cache(
            user_bin.clone(),
            Some(bundled.clone()),
            false,
            Some(cache_path.clone()),
        );
        assert_eq!(mgr1.cached_status().health, SidecarHealth::Checking);

        mgr1.record_verified_probe(&ytdlp, "2026.12.06");
        mgr1.record_verified_probe(&ffmpeg, "ffmpeg version 7.1");
        mgr1.record_verified_probe(&deno, "deno 2.9.9");
        assert!(cache_path.is_file());

        // Brand new SidecarManager instance hydrates instantly to Ready from cache file.
        let mgr2 = SidecarManager::new_with_cache(
            user_bin.clone(),
            Some(bundled.clone()),
            false,
            Some(cache_path.clone()),
        );
        let status = mgr2.cached_status();
        assert_eq!(status.health, SidecarHealth::Ready);
        assert_eq!(status.yt_dlp.version.as_deref(), Some("2026.12.06"));

        // Invalidating removes the cached entry.
        mgr2.invalidate_cached_probe(&ytdlp);
        let mgr3 = SidecarManager::new_with_cache(user_bin, Some(bundled), false, Some(cache_path));
        assert_eq!(mgr3.cached_status().health, SidecarHealth::Checking);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_cache_avoids_respawning_unchanged_binaries() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("user_bin");
        let bundled = temp.path().join("bundled");
        let cache_path = temp.path().join("cache").join("sidecar-probe-cache.json");
        let counter_file = temp.path().join("ytdlp_invocations.log");

        let script = format!(
            "#!/bin/sh\necho x >> \"{}\"\necho \"2026.12.06\"\n",
            counter_file.display()
        );
        let ytdlp_path = write_dummy_exec(&bundled, "yt-dlp", script.as_bytes());

        write_fake_bin(&bundled, "ffmpeg", "ffmpeg version 7.1");
        write_fake_bin(&bundled, "deno", "deno 2.9.9");

        let mgr = SidecarManager::new_with_cache(
            user_bin.clone(),
            Some(bundled.clone()),
            false,
            Some(cache_path.clone()),
        );
        let status1 = mgr.probe_all().await;
        assert_eq!(status1.health, SidecarHealth::Ready);
        assert_eq!(
            fs::read_to_string(&counter_file).unwrap().lines().count(),
            1
        );

        // Second probe on the same manager hits cache (0 additional spawns).
        let status2 = mgr.probe_all().await;
        assert_eq!(status2, status1);
        assert_eq!(
            fs::read_to_string(&counter_file).unwrap().lines().count(),
            1
        );

        // New manager (simulating app relaunch) also hits persistent cache (0 additional spawns).
        let mgr_relaunch =
            SidecarManager::new_with_cache(user_bin, Some(bundled), false, Some(cache_path));
        assert_eq!(mgr_relaunch.cached_status().health, SidecarHealth::Ready);
        let status3 = mgr_relaunch.probe_all().await;
        assert_eq!(status3, status1);
        assert_eq!(
            fs::read_to_string(&counter_file).unwrap().lines().count(),
            1
        );

        // Updating the binary on disk invalidates the fingerprint and re-probes live.
        fs::write(
            &ytdlp_path,
            format!(
                "#!/bin/sh\necho x >> \"{}\"\necho \"2026.12.20\"\n# modified-len\n",
                counter_file.display()
            ),
        )
        .unwrap();
        let status4 = mgr_relaunch.probe_all().await;
        assert_eq!(status4.yt_dlp.version.as_deref(), Some("2026.12.20"));
        assert_eq!(
            fs::read_to_string(&counter_file).unwrap().lines().count(),
            2
        );
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn probe_waits_for_a_binary_that_is_still_open_for_writing() {
        let temp = TempDir::new().unwrap();
        let path = write_fake_bin(temp.path(), "yt-dlp", "2026.12.10");
        let writer = fs::OpenOptions::new().append(true).open(&path).unwrap();
        let release = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(60)).await;
            drop(writer);
        });
        assert_eq!(
            probe_binary_version(&path, &["--version"]).await.as_deref(),
            Some("2026.12.10")
        );
        release.await.unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probes_ready_degraded_and_missing_states() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("user_bin");
        let bundled = temp.path().join("bundled");

        // Missing everything -> Missing
        let mgr =
            SidecarManager::new_with_cache(user_bin.clone(), Some(bundled.clone()), false, None);
        let status = mgr.probe_all().await;
        assert_eq!(status.health, SidecarHealth::Missing);

        // yt-dlp + ffmpeg without deno -> Degraded
        write_fake_bin(&bundled, "yt-dlp", "2026.12.10");
        write_fake_bin(&bundled, "ffmpeg", "ffmpeg version 7.1");
        let status = mgr.probe_all().await;
        assert_eq!(status.health, SidecarHealth::Degraded);
        assert!(status.yt_dlp.available);
        assert!(status.ffmpeg.available);
        assert!(!status.deno.available);

        // Adding deno -> Ready
        write_fake_bin(&bundled, "deno", "deno 2.3.1");
        let status = mgr.probe_all().await;
        assert_eq!(status.health, SidecarHealth::Ready);
        assert_eq!(status.deno.version.as_deref(), Some("deno 2.3.1"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn bundled_newer_yt_dlp_replaces_stale_user_override() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("user_bin");
        let bundled = temp.path().join("bundled");

        let user_ytdlp = write_fake_bin(&user_bin, "yt-dlp", "2026.01.01");
        let bundled_ytdlp = write_fake_bin(&bundled, "yt-dlp", "2026.12.10");
        write_fake_bin(&bundled, "ffmpeg", "ffmpeg version 7.1");
        write_fake_bin(&bundled, "deno", "deno 2.3.1");

        let mgr = SidecarManager::new_with_cache(user_bin, Some(bundled), false, None);
        let status = mgr.probe_all().await;
        assert_eq!(status.health, SidecarHealth::Ready);
        assert_eq!(status.yt_dlp.version.as_deref(), Some("2026.12.10"));
        assert!(!status.yt_dlp.is_user_updated);
        assert_eq!(
            status.yt_dlp.resolved_path.as_deref(),
            Some(bundled_ytdlp.to_string_lossy().as_ref())
        );
        // Stale override should have been cleared.
        assert!(!user_ytdlp.exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn newer_user_override_beats_bundled_yt_dlp() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("user_bin");
        let bundled = temp.path().join("bundled");

        let user_ytdlp = write_fake_bin(&user_bin, "yt-dlp", "2026.12.20");
        write_fake_bin(&bundled, "yt-dlp", "2026.12.10");
        write_fake_bin(&bundled, "ffmpeg", "ffmpeg version 7.1");
        write_fake_bin(&bundled, "deno", "deno 2.3.1");

        let mgr = SidecarManager::new_with_cache(user_bin, Some(bundled), false, None);
        let status = mgr.probe_all().await;
        assert_eq!(status.yt_dlp.version.as_deref(), Some("2026.12.20"));
        assert!(status.yt_dlp.is_user_updated);
        assert_eq!(
            status.yt_dlp.resolved_path.as_deref(),
            Some(user_ytdlp.to_string_lossy().as_ref())
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn corrupt_user_override_falls_back_to_bundled_and_resolves_for_download() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("user_bin");
        let bundled = temp.path().join("bundled");

        // Create a broken executable user override that exits non-zero on `--version`.
        let broken_user = write_dummy_exec(&user_bin, "yt-dlp", b"#!/bin/sh\nexit 1\n");

        let bundled_ytdlp = write_fake_bin(&bundled, "yt-dlp", "2026.12.10");
        write_fake_bin(&bundled, "ffmpeg", "ffmpeg version 7.1");
        write_fake_bin(&bundled, "deno", "deno 2.3.1");

        let mgr = SidecarManager::new_with_cache(user_bin, Some(bundled), false, None);
        let status = mgr.probe_all().await;
        assert_eq!(status.health, SidecarHealth::Ready);
        assert_eq!(
            status.yt_dlp.resolved_path.as_deref(),
            Some(bundled_ytdlp.to_string_lossy().as_ref())
        );
        assert!(!status.yt_dlp.is_user_updated);
        assert!(!broken_user.exists());

        let tools = mgr.resolve_for_download().unwrap();
        assert_eq!(tools.yt_dlp, bundled_ytdlp);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn timed_out_probe_returns_timed_out_distinct_from_failed() {
        let temp = TempDir::new().unwrap();
        let script = b"#!/bin/sh\nsleep 2\necho \"2026.12.10\"\n";
        let slow_bin = write_dummy_exec(temp.path(), "slow-yt-dlp", script);

        let outcome =
            probe_binary_version_outcome(&slow_bin, &["--version"], Duration::from_millis(100))
                .await;
        assert_eq!(outcome, ProbeOutcome::TimedOut);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_timed_out_probe_ends_its_child_process_too() {
        let temp = TempDir::new().unwrap();
        let marker = temp.path().join("marker");
        let script = format!(
            "#!/bin/sh\n(sleep 1; touch '{}') &\nwait\n",
            marker.display()
        );
        let launcher = write_dummy_exec(temp.path(), "launcher", script.as_bytes());

        let outcome =
            probe_binary_version_outcome(&launcher, &[], Duration::from_millis(200)).await;
        assert_eq!(outcome, ProbeOutcome::TimedOut);
        tokio::time::sleep(Duration::from_millis(1200)).await;
        assert!(!marker.exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_binary_that_failed_to_start_is_not_trusted_from_the_manifest() {
        let temp = TempDir::new().unwrap();
        let bundled = temp.path().join("bundled");
        let ytdlp = write_dummy_exec(&bundled, "yt-dlp", b"#!/bin/sh\nexit 1\n");
        let manifest = r#"{"entries": [{"tool": "yt-dlp", "resolved_version": "2026.12.06"}]}"#;
        fs::write(bundled.join(SIDECARS_MANIFEST_FILE_NAME), manifest).unwrap();
        let mgr =
            SidecarManager::new_with_cache(temp.path().join("user"), Some(bundled), false, None);
        assert!(mgr.probe_all().await.yt_dlp.available);

        mgr.invalidate_cached_probe(&ytdlp);
        assert!(!mgr.probe_all().await.yt_dlp.available);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_probe_during_an_update_keeps_its_status_and_the_new_file() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("user_bin");
        let bundled = temp.path().join("bundled");
        let user_ytdlp = user_bin.join("yt-dlp");
        // Replaces itself, like an update that lands while the old version is probed.
        let script = "#!/bin/sh\nrm \"$0\"\nprintf '#!/bin/sh\\necho 2026.12.20\\n' > \"$0\"\nchmod +x \"$0\"\necho 2026.01.01\n";
        write_dummy_exec(&user_bin, "yt-dlp", script.as_bytes());
        write_fake_bin(&bundled, "yt-dlp", "2026.12.10");

        let mgr = SidecarManager::new_with_cache(user_bin, Some(bundled), false, None);
        mgr.set_updating_status();
        assert_eq!(mgr.probe_all().await.health, SidecarHealth::Updating);
        assert!(user_ytdlp.exists());

        let status = mgr.probe_after_update("Updated".into()).await;
        assert_eq!(status.yt_dlp.version.as_deref(), Some("2026.12.20"));
        assert_eq!(status.summary_message, "Updated");
        assert_eq!(mgr.cached_status(), status);
    }

    #[test]
    fn probe_cache_drops_entries_of_missing_files() {
        let temp = TempDir::new().unwrap();
        let cache_path = temp.path().join("cache.json");
        let tool = write_dummy_exec(temp.path(), "tool", b"x");
        let entry = CachedProbeEntry {
            fingerprint: file_fingerprint(&tool).unwrap(),
            version: "1".into(),
        };
        let entries = [&tool, &temp.path().join("old-mount/tool")]
            .map(|path| (cache_key(path), entry.clone()))
            .into();
        save_probe_cache(&cache_path, &entries);
        let loaded = load_probe_cache(&cache_path);
        assert_eq!(loaded.into_keys().collect::<Vec<_>>(), [cache_key(&tool)]);
    }
}
