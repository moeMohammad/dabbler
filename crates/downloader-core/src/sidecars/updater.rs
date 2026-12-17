use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::error::CoreError;
use crate::sidecars::manifest::{
    compare_yt_dlp_versions, current_yt_dlp_asset_name, parse_sha256_sums, verify_file_sha256,
    SidecarTool, YT_DLP_RELEASES_API_URL, YT_DLP_SUMS_ASSET_NAME,
};
use crate::sidecars::{is_executable_file, probe_binary_version};

const UPDATE_HTTP_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_HTTP_TIMEOUT: Duration = Duration::from_secs(120);
const USER_AGENT: &str = concat!("Dabbler/", env!("CARGO_PKG_VERSION"));

fn build_http_client(timeout: Duration) -> Result<Client, CoreError> {
    http_client_builder()
        .timeout(timeout)
        .build()
        .map_err(|err| CoreError::SidecarUpdateFailed(format!("HTTP client error: {err}")))
}

/// Shared `reqwest` builder: Dabbler User-Agent plus any custom PEM CA bundle from
/// `SSL_CERT_FILE` / `REQUESTS_CA_BUNDLE` / `CURL_CA_BUNDLE`. Callers add their own timeouts.
pub(crate) fn http_client_builder() -> reqwest::ClientBuilder {
    let mut builder = Client::builder().user_agent(USER_AGENT);

    // Explicitly load custom PEM CA bundles if configured via standard env vars
    // (covers corporate/developer HTTPS proxies on macOS, Windows, and Linux in addition to
    // OS native roots + bundled Mozilla webpki roots enabled via Cargo features).
    for env_key in ["SSL_CERT_FILE", "REQUESTS_CA_BUNDLE", "CURL_CA_BUNDLE"] {
        if let Some(path) = std::env::var_os(env_key) {
            if let Ok(pem_bytes) = fs::read(&path) {
                if let Ok(certs) = reqwest::Certificate::from_pem_bundle(&pem_bytes) {
                    for cert in certs {
                        builder = builder.add_root_certificate(cert);
                    }
                    break;
                } else if let Ok(cert) = reqwest::Certificate::from_pem(&pem_bytes) {
                    builder = builder.add_root_certificate(cert);
                    break;
                }
            }
        }
    }

    builder
}

pub(crate) fn format_error_chain(err: &dyn std::error::Error) -> String {
    let mut parts = vec![err.to_string()];
    let mut current = err.source();
    while let Some(source) = current {
        let text = source.to_string();
        if !parts.last().is_some_and(|prev| prev.contains(&text)) {
            parts.push(text);
        }
        current = source.source();
    }
    parts.join(": ")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    AlreadyUpToDate { version: String },
    Updated { new_version: String, path: PathBuf },
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// Safely self-update `yt-dlp` into `<user_bin_dir>/yt-dlp(.exe)` with SHA-256 verification,
/// `--version` smoke test, and atomic swap with `.prev` rollback.
pub async fn update_yt_dlp(
    user_bin_dir: &Path,
    current_version: Option<&str>,
    has_active_downloads: impl Fn() -> bool,
) -> Result<UpdateOutcome, CoreError> {
    update_yt_dlp_from_release_url(
        user_bin_dir,
        current_version,
        YT_DLP_RELEASES_API_URL,
        current_yt_dlp_asset_name(),
        has_active_downloads,
    )
    .await
}

pub async fn update_yt_dlp_from_release_url(
    user_bin_dir: &Path,
    current_version: Option<&str>,
    release_api_url: &str,
    asset_name: &str,
    has_active_downloads: impl Fn() -> bool,
) -> Result<UpdateOutcome, CoreError> {
    if has_active_downloads() {
        return Err(CoreError::SidecarUpdateBlocked(
            "Cannot update yt-dlp while downloads are active. Wait for them to finish or cancel them first."
                .to_string(),
        ));
    }

    let api_client = build_http_client(UPDATE_HTTP_TIMEOUT)?;

    let release: GitHubRelease = api_client
        .get(release_api_url)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|err| {
            CoreError::SidecarUpdateFailed(format!(
                "Failed to check yt-dlp releases: {}",
                format_error_chain(&err)
            ))
        })?
        .error_for_status()
        .map_err(|err| {
            CoreError::SidecarUpdateFailed(format!(
                "GitHub releases request failed: {}",
                format_error_chain(&err)
            ))
        })?
        .json()
        .await
        .map_err(|err| {
            CoreError::SidecarUpdateFailed(format!("Invalid release metadata JSON: {err}"))
        })?;

    if let Some(current) = current_version {
        if compare_yt_dlp_versions(current, &release.tag_name) != Ordering::Less {
            return Ok(UpdateOutcome::AlreadyUpToDate {
                version: current.to_string(),
            });
        }
    }

    let sums_asset = release
        .assets
        .iter()
        .find(|a| a.name == YT_DLP_SUMS_ASSET_NAME)
        .ok_or_else(|| {
            CoreError::SidecarUpdateFailed(format!(
                "Release {} is missing {YT_DLP_SUMS_ASSET_NAME}",
                release.tag_name
            ))
        })?;

    // Fallback to x64 yt-dlp.exe on Windows ARM64 if arm64 asset isn't published.
    let target_asset = release
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .or_else(|| {
            if asset_name == "yt-dlp_arm64.exe" {
                release.assets.iter().find(|a| a.name == "yt-dlp.exe")
            } else {
                None
            }
        })
        .ok_or_else(|| {
            CoreError::SidecarUpdateFailed(format!(
                "Release {} does not contain asset '{asset_name}'",
                release.tag_name
            ))
        })?;

    let sums_text = api_client
        .get(&sums_asset.browser_download_url)
        .send()
        .await
        .map_err(|err| {
            CoreError::SidecarUpdateFailed(format!(
                "Failed to download {YT_DLP_SUMS_ASSET_NAME}: {}",
                format_error_chain(&err)
            ))
        })?
        .error_for_status()
        .map_err(|err| {
            CoreError::SidecarUpdateFailed(format!("{YT_DLP_SUMS_ASSET_NAME} HTTP error: {err}"))
        })?
        .text()
        .await
        .map_err(|err| {
            CoreError::SidecarUpdateFailed(format!(
                "Failed to read {YT_DLP_SUMS_ASSET_NAME}: {err}"
            ))
        })?;

    let expected_sha256 = parse_sha256_sums(&sums_text, &target_asset.name).ok_or_else(|| {
        CoreError::SidecarCorrupt(format!(
            "No SHA-256 entry found for '{}' in {YT_DLP_SUMS_ASSET_NAME}",
            target_asset.name
        ))
    })?;

    let staging_dir = user_bin_dir.join(".staging");
    fs::create_dir_all(&staging_dir).map_err(|err| {
        CoreError::InternalIo(format!(
            "Could not create sidecar update staging dir {}: {err}",
            staging_dir.display()
        ))
    })?;

    let staged_ext = if cfg!(windows) { ".exe" } else { "" };
    let staged_path = staging_dir.join(format!("yt-dlp-update-{}{staged_ext}", Uuid::new_v4()));

    let download_client = build_http_client(DOWNLOAD_HTTP_TIMEOUT)?;

    let mut response = download_client
        .get(&target_asset.browser_download_url)
        .send()
        .await
        .map_err(|err| {
            CoreError::SidecarUpdateFailed(format!(
                "Failed to download yt-dlp binary: {}",
                format_error_chain(&err)
            ))
        })?
        .error_for_status()
        .map_err(|err| CoreError::SidecarUpdateFailed(format!("yt-dlp asset HTTP error: {err}")))?;

    {
        let mut out = tokio::fs::File::create(&staged_path).await.map_err(|err| {
            CoreError::InternalIo(format!(
                "Could not create staged binary {}: {err}",
                staged_path.display()
            ))
        })?;
        while let Some(chunk) = response.chunk().await.map_err(|err| {
            let _ = fs::remove_file(&staged_path);
            CoreError::SidecarUpdateFailed(format!("Download stream interrupted: {err}"))
        })? {
            if let Err(err) = out.write_all(&chunk).await {
                let _ = fs::remove_file(&staged_path);
                return Err(CoreError::InternalIo(format!(
                    "Failed writing staged yt-dlp binary: {err}"
                )));
            }
        }
        if let Err(err) = out.sync_all().await {
            let _ = fs::remove_file(&staged_path);
            return Err(CoreError::InternalIo(format!(
                "Failed syncing staged yt-dlp binary: {err}"
            )));
        }
    }

    if has_active_downloads() {
        let _ = fs::remove_file(&staged_path);
        return Err(CoreError::SidecarUpdateBlocked(
            "A download started while fetching yt-dlp update; aborting binary swap.".to_string(),
        ));
    }

    install_verified_binary(user_bin_dir, &staged_path, &expected_sha256).await
}

/// Verify checksum, set executable permissions, smoke-test `--version`, and atomically swap
/// into `<user_bin_dir>/yt-dlp(.exe)` with `.prev` rollback on failure.
pub async fn install_verified_binary(
    user_bin_dir: &Path,
    staged_path: &Path,
    expected_sha256: &str,
) -> Result<UpdateOutcome, CoreError> {
    if let Err(err) = verify_file_sha256(staged_path, expected_sha256) {
        let _ = fs::remove_file(staged_path);
        return Err(err);
    }

    set_executable_permissions(staged_path).inspect_err(|_| {
        let _ = fs::remove_file(staged_path);
    })?;

    // Smoke test before swapping over the live binary.
    let staged_version = match probe_binary_version(staged_path, &["--version"]).await {
        Some(ver) => ver,
        None => {
            let _ = fs::remove_file(staged_path);
            return Err(CoreError::SidecarCorrupt(
                "Downloaded yt-dlp binary failed '--version' smoke test.".to_string(),
            ));
        }
    };

    fs::create_dir_all(user_bin_dir).map_err(|err| {
        let _ = fs::remove_file(staged_path);
        CoreError::InternalIo(format!(
            "Could not create user bin directory {}: {err}",
            user_bin_dir.display()
        ))
    })?;

    let target_path = user_bin_dir.join(SidecarTool::YtDlp.executable_name());
    let backup_path = user_bin_dir.join(format!("{}.prev", SidecarTool::YtDlp.executable_name()));
    let had_existing = target_path.exists();

    if had_existing {
        let _ = fs::remove_file(&backup_path);
        fs::rename(&target_path, &backup_path).map_err(|err| {
            let _ = fs::remove_file(staged_path);
            CoreError::InternalIo(format!("Could not back up existing yt-dlp binary: {err}"))
        })?;
    }

    if let Err(err) = fs::rename(staged_path, &target_path) {
        let _ = fs::remove_file(staged_path);
        if had_existing {
            let _ = fs::rename(&backup_path, &target_path);
        }
        return Err(CoreError::InternalIo(format!(
            "Could not swap new yt-dlp binary into place: {err}"
        )));
    }

    // Confirm the moved binary is present and executable; roll back if the swap left an invalid file.
    // The exact same binary was already SHA-256 verified and `--version` smoke-tested immediately
    // before the same-filesystem rename, so we avoid paying a second 10s PyInstaller unpack.
    if is_executable_file(&target_path) {
        if had_existing {
            let _ = fs::remove_file(&backup_path);
        }
        let _ = fs::remove_dir(user_bin_dir.join(".staging"));
        Ok(UpdateOutcome::Updated {
            new_version: staged_version,
            path: target_path,
        })
    } else {
        let _ = fs::remove_file(&target_path);
        if had_existing {
            let _ = fs::rename(&backup_path, &target_path);
        }
        Err(CoreError::SidecarCorrupt(
            "Swapped yt-dlp binary is not executable after swap; rolled back to previous version."
                .to_string(),
        ))
    }
}

#[cfg(unix)]
fn set_executable_permissions(path: &Path) -> Result<(), CoreError> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)
        .map_err(|err| CoreError::InternalIo(format!("Could not stat {}: {err}", path.display())))?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms)
        .map_err(|err| CoreError::InternalIo(format!("Could not chmod {}: {err}", path.display())))
}

#[cfg(not(unix))]
fn set_executable_permissions(_path: &Path) -> Result<(), CoreError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::sidecars::manifest::compute_file_sha256;
    use tempfile::TempDir;

    #[cfg(unix)]
    fn write_mock_yt_dlp(path: &Path, version: &str) {
        use std::os::unix::fs::PermissionsExt;
        fs::write(path, format!("#!/bin/sh\necho \"{version}\"\n")).unwrap();
        let mut perms = fs::metadata(path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn install_verified_binary_swaps_and_verifies_checksum() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("bin");
        let staging = user_bin.join(".staging");
        fs::create_dir_all(&staging).unwrap();

        let existing = user_bin.join(SidecarTool::YtDlp.executable_name());
        write_mock_yt_dlp(&existing, "2026.01.01");

        let staged = staging.join("yt-dlp-new");
        write_mock_yt_dlp(&staged, "2026.12.10");
        let sha = compute_file_sha256(&staged).unwrap();

        let outcome = install_verified_binary(&user_bin, &staged, &sha)
            .await
            .unwrap();
        assert_eq!(
            outcome,
            UpdateOutcome::Updated {
                new_version: "2026.12.10".to_string(),
                path: existing.clone(),
            }
        );
        assert!(!staged.exists());
        assert!(!user_bin
            .join(format!("{}.prev", SidecarTool::YtDlp.executable_name()))
            .exists());
        assert_eq!(
            probe_binary_version(&existing, &["--version"])
                .await
                .as_deref(),
            Some("2026.12.10")
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn install_verified_binary_rejects_bad_checksum_and_preserves_existing() {
        let temp = TempDir::new().unwrap();
        let user_bin = temp.path().join("bin");
        let staging = user_bin.join(".staging");
        fs::create_dir_all(&staging).unwrap();

        let existing = user_bin.join(SidecarTool::YtDlp.executable_name());
        write_mock_yt_dlp(&existing, "2026.01.01");

        let staged = staging.join("yt-dlp-corrupt");
        write_mock_yt_dlp(&staged, "2026.12.10");

        let err = install_verified_binary(
            &user_bin,
            &staged,
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        )
        .await
        .unwrap_err();
        assert!(matches!(err, CoreError::SidecarCorrupt(_)));
        assert!(!staged.exists());
        assert_eq!(
            probe_binary_version(&existing, &["--version"])
                .await
                .as_deref(),
            Some("2026.01.01")
        );
    }

    #[tokio::test]
    async fn update_blocked_while_downloads_active() {
        let temp = TempDir::new().unwrap();
        let err = update_yt_dlp_from_release_url(
            temp.path(),
            Some("2026.01.01"),
            "http://127.0.0.1:1/never-called",
            "yt-dlp_linux",
            || true,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, CoreError::SidecarUpdateBlocked(_)));
    }

    #[test]
    fn build_http_client_succeeds_and_formats_nested_error_chains() {
        let client = build_http_client(Duration::from_secs(5));
        assert!(client.is_ok());

        #[derive(Debug)]
        struct Inner;
        impl std::fmt::Display for Inner {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "certificate verify failed")
            }
        }
        impl std::error::Error for Inner {}

        #[derive(Debug)]
        struct Outer(Inner);
        impl std::fmt::Display for Outer {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "error sending request")
            }
        }
        impl std::error::Error for Outer {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                Some(&self.0)
            }
        }

        let formatted = format_error_chain(&Outer(Inner));
        assert_eq!(
            formatted,
            "error sending request: certificate verify failed"
        );
    }
}
