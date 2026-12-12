pub mod manifest;
pub mod updater;

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::RwLock;
use std::time::Duration;

use tokio::process::Command;

use crate::error::CoreError;
use crate::models::{DownloadTarget, SidecarHealth, SidecarStatus, ToolVersionInfo};
use crate::sidecars::manifest::{compare_yt_dlp_versions, SidecarTool};

/// Timeout for lightweight native sidecar probes (`ffmpeg`, `deno`).
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
/// Generous timeout for standalone PyInstaller `yt-dlp` binaries (`yt-dlp_macos`, `yt-dlp.exe`,
/// `yt-dlp_linux`), whose first-run unpack + OS AV/Gatekeeper scan regularly exceeds 5–10 seconds.
pub const YT_DLP_PROBE_TIMEOUT: Duration = Duration::from_secs(30);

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

/// Manages resolution, startup readiness probing, and safe self-updates for sidecar binaries.
pub struct SidecarManager {
    user_bin_dir: PathBuf,
    bundled_bin_dir: Option<PathBuf>,
    allow_system_binaries: AtomicBool,
    status: RwLock<SidecarStatus>,
}

impl SidecarManager {
    pub fn new(
        user_bin_dir: PathBuf,
        bundled_bin_dir: Option<PathBuf>,
        allow_system_binaries: bool,
    ) -> Self {
        Self {
            user_bin_dir,
            bundled_bin_dir,
            allow_system_binaries: AtomicBool::new(allow_system_binaries),
            status: RwLock::new(SidecarStatus::checking()),
        }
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
    pub fn resolve_for_download(
        &self,
        _target: DownloadTarget,
    ) -> Result<ResolvedDownloadTools, CoreError> {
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

    /// Run async readiness probes concurrently (`yt-dlp --version`, `ffmpeg -version`, `deno --version`).
    /// Also enforces the newer-bundled-beats-stale-user-override rule for `yt-dlp`.
    pub async fn probe_all(&self) -> SidecarStatus {
        let (yt_dlp, ffmpeg, deno) = tokio::join!(
            self.probe_yt_dlp(),
            self.probe_simple_tool(SidecarTool::Ffmpeg, &["-version"]),
            self.probe_simple_tool(SidecarTool::Deno, &["--version"]),
        );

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

        let status = SidecarStatus {
            health,
            yt_dlp,
            ffmpeg,
            deno,
            summary_message,
        };

        if let Ok(mut guard) = self.status.write() {
            *guard = status.clone();
        }
        status
    }

    async fn probe_yt_dlp(&self) -> ToolVersionInfo {
        let exe = SidecarTool::YtDlp.executable_name();
        let user_path = self.user_bin_dir.join(exe);
        let bundled_path = self.bundled_bin_dir.as_ref().map(|d| d.join(exe));

        let user_exists = is_executable_file(&user_path);
        let user_outcome = if user_exists {
            probe_binary_version_outcome(&user_path, &["--version"], YT_DLP_PROBE_TIMEOUT).await
        } else {
            ProbeOutcome::Failed
        };

        // Remove corrupt/unrunnable user override so subsequent resolution never picks it.
        // Never delete a user override merely because a cold PyInstaller probe timed out.
        if user_exists && matches!(user_outcome, ProbeOutcome::Failed) {
            let _ = fs::remove_file(&user_path);
        }

        let user_probe = user_outcome.into_version();

        let bundled_probe = match &bundled_path {
            Some(path) if is_executable_file(path) => {
                probe_binary_version_outcome(path, &["--version"], YT_DLP_PROBE_TIMEOUT)
                    .await
                    .into_version()
            }
            _ => None,
        };

        // Per SIDECAR_BINARIES.md §2.1: if app-bundled yt-dlp is strictly newer than the
        // user-cached override, bundled wins and clears the stale override.
        match (&user_probe, &bundled_probe, &bundled_path) {
            (Some(user_ver), Some(bundled_ver), Some(b_path)) => {
                if compare_yt_dlp_versions(bundled_ver, user_ver) == Ordering::Greater {
                    let _ = fs::remove_file(&user_path);
                    return ToolVersionInfo {
                        name: "yt-dlp".to_string(),
                        available: true,
                        version: Some(bundled_ver.clone()),
                        resolved_path: Some(b_path.to_string_lossy().into_owned()),
                        is_user_updated: false,
                    };
                }
                return ToolVersionInfo {
                    name: "yt-dlp".to_string(),
                    available: true,
                    version: Some(user_ver.clone()),
                    resolved_path: Some(user_path.to_string_lossy().into_owned()),
                    is_user_updated: true,
                };
            }
            (Some(user_ver), None, _) => {
                return ToolVersionInfo {
                    name: "yt-dlp".to_string(),
                    available: true,
                    version: Some(user_ver.clone()),
                    resolved_path: Some(user_path.to_string_lossy().into_owned()),
                    is_user_updated: true,
                };
            }
            (None, Some(bundled_ver), Some(b_path)) => {
                return ToolVersionInfo {
                    name: "yt-dlp".to_string(),
                    available: true,
                    version: Some(bundled_ver.clone()),
                    resolved_path: Some(b_path.to_string_lossy().into_owned()),
                    is_user_updated: false,
                };
            }
            _ => {}
        }

        if self.allow_system_binaries() {
            if let Some(sys_path) = find_on_path(exe) {
                if let Some(ver) =
                    probe_binary_version_outcome(&sys_path, &["--version"], YT_DLP_PROBE_TIMEOUT)
                        .await
                        .into_version()
                {
                    return ToolVersionInfo {
                        name: "yt-dlp".to_string(),
                        available: true,
                        version: Some(ver),
                        resolved_path: Some(sys_path.to_string_lossy().into_owned()),
                        is_user_updated: false,
                    };
                }
            }
        }

        ToolVersionInfo::missing("yt-dlp")
    }

    async fn probe_simple_tool(&self, tool: SidecarTool, args: &[&str]) -> ToolVersionInfo {
        let Some(resolved) = self.resolve_binary(tool) else {
            return ToolVersionInfo::missing(tool.display_name());
        };
        match probe_binary_version_outcome(&resolved.path, args, PROBE_TIMEOUT)
            .await
            .into_version()
        {
            Some(version) => ToolVersionInfo {
                name: tool.display_name().to_string(),
                available: true,
                version: Some(version),
                resolved_path: Some(resolved.path.to_string_lossy().into_owned()),
                is_user_updated: resolved.is_user_updated,
            },
            None => ToolVersionInfo::missing(tool.display_name()),
        }
    }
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
    let mut cmd = Command::new(path);
    cmd.args(args);
    cmd.kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = match tokio::time::timeout(timeout, cmd.output()).await {
        Ok(Ok(output)) => output,
        Ok(Err(_)) => return ProbeOutcome::Failed,
        Err(_) => {
            tracing::warn!(
                path = %path.display(),
                timeout_secs = timeout.as_secs(),
                "sidecar version probe timed out"
            );
            return ProbeOutcome::TimedOut;
        }
    };
    if !output.status.success() {
        return ProbeOutcome::Failed;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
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

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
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
        use std::os::unix::fs::PermissionsExt;
        fs::create_dir_all(dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\necho \"{version_line}\"\n")).unwrap();
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).unwrap();
        path
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probes_ready_degraded_and_missing_states() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("user_bin");
        let bundled = temp.path().join("bundled");

        // Missing everything -> Missing
        let mgr = SidecarManager::new(user_bin.clone(), Some(bundled.clone()), false);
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

        let mgr = SidecarManager::new(user_bin, Some(bundled), false);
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

        let mgr = SidecarManager::new(user_bin, Some(bundled), false);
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
        use std::os::unix::fs::PermissionsExt;

        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("user_bin");
        let bundled = temp.path().join("bundled");

        // Create a broken executable user override that exits non-zero on `--version`.
        fs::create_dir_all(&user_bin).unwrap();
        let broken_user = user_bin.join("yt-dlp");
        fs::write(&broken_user, "#!/bin/sh\nexit 1\n").unwrap();
        let mut perms = fs::metadata(&broken_user).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&broken_user, perms).unwrap();

        let bundled_ytdlp = write_fake_bin(&bundled, "yt-dlp", "2026.12.10");
        write_fake_bin(&bundled, "ffmpeg", "ffmpeg version 7.1");
        write_fake_bin(&bundled, "deno", "deno 2.3.1");

        let mgr = SidecarManager::new(user_bin, Some(bundled), false);
        let status = mgr.probe_all().await;
        assert_eq!(status.health, SidecarHealth::Ready);
        assert_eq!(
            status.yt_dlp.resolved_path.as_deref(),
            Some(bundled_ytdlp.to_string_lossy().as_ref())
        );
        assert!(!status.yt_dlp.is_user_updated);
        assert!(!broken_user.exists());

        let tools = mgr.resolve_for_download(DownloadTarget::YouTube).unwrap();
        assert_eq!(tools.yt_dlp, bundled_ytdlp);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn timed_out_probe_returns_timed_out_distinct_from_failed() {
        use std::os::unix::fs::PermissionsExt;

        let temp = TempDir::new().unwrap();
        let slow_bin = temp.path().join("slow-yt-dlp");
        fs::write(&slow_bin, "#!/bin/sh\nsleep 2\necho \"2026.12.10\"\n").unwrap();
        let mut perms = fs::metadata(&slow_bin).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&slow_bin, perms).unwrap();

        let outcome =
            probe_binary_version_outcome(&slow_bin, &["--version"], Duration::from_millis(100))
                .await;
        assert_eq!(outcome, ProbeOutcome::TimedOut);
    }
}
