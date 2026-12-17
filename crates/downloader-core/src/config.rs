use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use directories::{BaseDirs, UserDirs};
use uuid::Uuid;

use crate::error::CoreError;
use crate::models::AppSettings;

pub const APP_DISPLAY_DIR_NAME: &str = "Dabbler";
pub const LEGACY_APP_DISPLAY_DIR_NAME: &str = "Snatch";
pub const LEGACY_UNIVERSAL_DIR_NAME: &str = "Universal Downloader";
pub const LINUX_APP_DIR_NAME: &str = "dabbler";
pub const LEGACY_LINUX_APP_DIR_NAME: &str = "snatch";
pub const SETTINGS_FILE_NAME: &str = "settings.json";
pub const HISTORY_DB_FILE_NAME: &str = "history.db";
pub const SIDECAR_PROBE_CACHE_FILE_NAME: &str = "sidecar-probe-cache.json";

/// Standard OS directories resolved by `downloader-core`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub legacy_config_dir: Option<PathBuf>,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub home_dir: PathBuf,
    pub default_output_dir: PathBuf,
}

impl AppPaths {
    /// Resolve OS-standard directories using `directories` per `SETTINGS_AND_STORAGE.md`.
    pub fn resolve() -> Result<Self, CoreError> {
        let base_dirs = BaseDirs::new().ok_or_else(|| {
            CoreError::Storage("Could not determine OS user directories".to_string())
        })?;
        let home_dir = base_dirs.home_dir().to_path_buf();
        let default_output_dir = default_output_dir_from_system(&home_dir);

        #[cfg(target_os = "macos")]
        let (config_dir, legacy_config_dir, data_dir, cache_dir) = {
            let app_support = base_dirs.config_dir().join(APP_DISPLAY_DIR_NAME);
            let legacy_snatch = base_dirs.config_dir().join(LEGACY_APP_DISPLAY_DIR_NAME);
            let legacy = if legacy_snatch.join(SETTINGS_FILE_NAME).exists() {
                Some(legacy_snatch)
            } else {
                Some(base_dirs.config_dir().join(LEGACY_UNIVERSAL_DIR_NAME))
            };
            let cache = base_dirs.cache_dir().join(APP_DISPLAY_DIR_NAME);
            (app_support.clone(), legacy, app_support, cache)
        };

        #[cfg(target_os = "windows")]
        let (config_dir, legacy_config_dir, data_dir, cache_dir) = {
            let config = base_dirs.config_dir().join(APP_DISPLAY_DIR_NAME);
            let legacy_snatch = base_dirs.config_dir().join(LEGACY_APP_DISPLAY_DIR_NAME);
            let legacy = if legacy_snatch.join(SETTINGS_FILE_NAME).exists() {
                Some(legacy_snatch)
            } else {
                Some(base_dirs.config_dir().join(LEGACY_UNIVERSAL_DIR_NAME))
            };
            let data = base_dirs.data_local_dir().join(APP_DISPLAY_DIR_NAME);
            let cache = data.join("Cache");
            (config, legacy, data, cache)
        };

        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let (config_dir, legacy_config_dir, data_dir, cache_dir) = {
            let config = base_dirs.config_dir().join(LINUX_APP_DIR_NAME);
            let legacy_snatch = base_dirs.config_dir().join(LEGACY_LINUX_APP_DIR_NAME);
            let legacy = if legacy_snatch.join(SETTINGS_FILE_NAME).exists() {
                Some(legacy_snatch)
            } else {
                Some(base_dirs.config_dir().join(LEGACY_UNIVERSAL_DIR_NAME))
            };
            let data = base_dirs.data_local_dir().join(LINUX_APP_DIR_NAME);
            let cache = base_dirs.cache_dir().join(LINUX_APP_DIR_NAME);
            (config, legacy, data, cache)
        };

        Ok(Self {
            config_dir,
            legacy_config_dir,
            data_dir,
            cache_dir,
            home_dir,
            default_output_dir,
        })
    }

    /// Construct isolated paths rooted under `root` (useful for automated tests).
    pub fn from_test_root(root: &Path) -> Self {
        let home_dir = root.join("home");
        let downloads = home_dir.join("Downloads");
        let _ = fs::create_dir_all(&downloads);
        Self {
            config_dir: root.join("config"),
            legacy_config_dir: Some(root.join("legacy-config")),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
            home_dir,
            default_output_dir: downloads,
        }
    }

    pub fn settings_path(&self) -> PathBuf {
        self.config_dir.join(SETTINGS_FILE_NAME)
    }

    pub fn legacy_settings_path(&self) -> Option<PathBuf> {
        self.legacy_config_dir
            .as_ref()
            .map(|dir| dir.join(SETTINGS_FILE_NAME))
    }

    pub fn history_db_path(&self) -> PathBuf {
        self.data_dir.join(HISTORY_DB_FILE_NAME)
    }

    pub fn user_bin_dir(&self) -> PathBuf {
        self.data_dir.join("bin")
    }

    pub fn fallback_staging_root(&self) -> PathBuf {
        self.cache_dir.join("staging")
    }

    pub fn sidecar_probe_cache_path(&self) -> PathBuf {
        self.cache_dir.join(SIDECAR_PROBE_CACHE_FILE_NAME)
    }
}

fn default_output_dir_from_system(home_dir: &Path) -> PathBuf {
    if let Some(user_dirs) = UserDirs::new() {
        if let Some(downloads) = user_dirs.download_dir() {
            if downloads.exists() {
                return downloads.to_path_buf();
            }
        }
    }
    default_output_dir(home_dir)
}

/// Prefer `<home>/Downloads` if it exists; otherwise fall back to `<home>`.
pub fn default_output_dir(home: &Path) -> PathBuf {
    let downloads = home.join("Downloads");
    if downloads.exists() {
        downloads
    } else {
        home.to_path_buf()
    }
}

/// Expand leading `~` or `~/...` (and `~\...`) against `home_dir`.
pub fn expand_tilde(raw: &str, home_dir: &Path) -> PathBuf {
    let trimmed = raw.trim();
    if trimmed == "~" {
        return home_dir.to_path_buf();
    }
    if let Some(rest) = trimmed
        .strip_prefix("~/")
        .or_else(|| trimmed.strip_prefix("~\\"))
    {
        return home_dir.join(rest);
    }
    PathBuf::from(trimmed)
}

/// Load `settings.json` with graceful corrupt-JSON fallback and legacy `tools` import.
pub fn load_settings(
    settings_path: &Path,
    legacy_settings_path: Option<&Path>,
    fallback_output_dir: &Path,
) -> AppSettings {
    let fallback_str = fallback_output_dir.to_string_lossy().to_string();

    if let Some(loaded) = try_read_settings_file(settings_path, &fallback_str) {
        return loaded;
    }

    // If primary settings.json does not exist yet, try importing legacy tools settings.json
    if !settings_path.exists() {
        if let Some(legacy_path) = legacy_settings_path {
            if let Some(imported) = try_read_settings_file(legacy_path, &fallback_str) {
                return imported;
            }
        }
    }

    AppSettings::default().normalized(&fallback_str)
}

fn try_read_settings_file(path: &Path, fallback_output_dir: &str) -> Option<AppSettings> {
    let contents = fs::read_to_string(path).ok()?;
    let parsed: AppSettings = serde_json::from_str(&contents).ok()?;
    Some(parsed.normalized(fallback_output_dir))
}

/// Atomically persist `settings.json` via temp file + `sync_all()` + rename.
pub fn save_settings(settings: &AppSettings, settings_path: &Path) -> Result<PathBuf, CoreError> {
    let parent = settings_path.parent().ok_or_else(|| {
        CoreError::Storage(format!(
            "Invalid settings path without parent directory: {}",
            settings_path.display()
        ))
    })?;
    fs::create_dir_all(parent).map_err(|err| {
        CoreError::Storage(format!(
            "Could not create config directory {}: {err}",
            parent.display()
        ))
    })?;

    let normalized = settings.clone().normalized(&settings.output_dir);
    let mut json = serde_json::to_string_pretty(&normalized)
        .map_err(|err| CoreError::Storage(format!("Could not serialize settings: {err}")))?;
    json.push('\n');

    let tmp_name = format!(
        "{SETTINGS_FILE_NAME}.tmp.{}.{}",
        std::process::id(),
        Uuid::new_v4()
    );
    let tmp_path = parent.join(tmp_name);

    {
        let mut file = File::create(&tmp_path).map_err(|err| {
            CoreError::Storage(format!(
                "Could not create temporary settings file {}: {err}",
                tmp_path.display()
            ))
        })?;
        file.write_all(json.as_bytes()).map_err(|err| {
            let _ = fs::remove_file(&tmp_path);
            CoreError::Storage(format!(
                "Could not write temporary settings file {}: {err}",
                tmp_path.display()
            ))
        })?;
        file.sync_all().map_err(|err| {
            let _ = fs::remove_file(&tmp_path);
            CoreError::Storage(format!(
                "Could not flush temporary settings file {}: {err}",
                tmp_path.display()
            ))
        })?;
    }

    fs::rename(&tmp_path, settings_path).map_err(|err| {
        let _ = fs::remove_file(&tmp_path);
        CoreError::Storage(format!(
            "Could not atomically save settings to {}: {err}",
            settings_path.display()
        ))
    })?;

    Ok(settings_path.to_path_buf())
}

/// Resolve the target output directory, optionally creating it and verifying writability.
pub fn resolve_output_dir(
    selected: Option<&str>,
    settings: &AppSettings,
    home_dir: &Path,
    fallback_output_dir: &Path,
    ensure_writable: bool,
) -> Result<PathBuf, CoreError> {
    let raw = selected
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let saved = settings.output_dir.trim();
            if saved.is_empty() {
                None
            } else {
                Some(saved)
            }
        });

    let target = match raw {
        Some(value) => expand_tilde(value, home_dir),
        None => fallback_output_dir.to_path_buf(),
    };

    if ensure_writable {
        ensure_dir_writable(&target)?;
    }

    Ok(target)
}

/// Ensure directory exists (creating it if needed) and is writable by the current user.
pub fn ensure_dir_writable(dir: &Path) -> Result<(), CoreError> {
    if dir.as_os_str().is_empty() {
        return Err(CoreError::OutputDirectoryUnavailable(
            "Output directory path cannot be empty.".to_string(),
        ));
    }

    if dir.exists() && !dir.is_dir() {
        return Err(CoreError::OutputDirectoryUnavailable(format!(
            "Output path exists but is not a directory: {}",
            dir.display()
        )));
    }

    fs::create_dir_all(dir).map_err(|err| {
        CoreError::OutputDirectoryUnavailable(format!(
            "Could not create output directory {}: {err}",
            dir.display()
        ))
    })?;

    let probe = dir.join(format!(".ud-write-probe-{}", Uuid::new_v4()));
    match File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            Ok(())
        }
        Err(err) => Err(CoreError::OutputDirectoryUnavailable(format!(
            "Output directory is not writable ({}): {err}",
            dir.display()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ThemePreference, VideoResolution, YouTubeMode};
    use tempfile::TempDir;

    #[test]
    fn default_output_dir_prefers_existing_downloads_and_falls_back_to_home() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        fs::create_dir_all(&home).unwrap();

        assert_eq!(default_output_dir(&home), home);

        let downloads = home.join("Downloads");
        fs::create_dir_all(&downloads).unwrap();
        assert_eq!(default_output_dir(&home), downloads);
    }

    #[test]
    fn settings_round_trip_and_atomic_write() {
        let temp = TempDir::new().unwrap();
        let settings_path = temp.path().join("config").join("settings.json");
        let fallback = temp.path().join("Downloads");

        let expected = AppSettings {
            schema_version: 1,
            output_dir: temp.path().join("media").to_string_lossy().to_string(),
            theme: ThemePreference::Dark,
            default_youtube_mode: YouTubeMode::AudioMp3,
            default_youtube_resolution: VideoResolution::P720,
            default_use_firefox_cookies: true,
            max_concurrent_downloads: 2,
            auto_check_yt_dlp_updates: false,
            auto_detect_url_target: false,
            allow_system_binaries: true,
            auto_check_app_updates: false,
            skipped_app_version: Some("0.2.0".to_string()),
        };

        save_settings(&expected, &settings_path).unwrap();
        let loaded = load_settings(&settings_path, None, &fallback);
        assert_eq!(loaded, expected);

        // Ensure trailing newline & no leftover temp files.
        let raw = fs::read_to_string(&settings_path).unwrap();
        assert!(raw.ends_with('\n'));
        let entries: Vec<_> = fs::read_dir(settings_path.parent().unwrap())
            .unwrap()
            .collect();
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn corrupt_json_falls_back_gracefully() {
        let temp = TempDir::new().unwrap();
        let settings_path = temp.path().join("settings.json");
        let fallback = temp.path().join("Downloads");
        fs::write(&settings_path, "{ not valid json !!!").unwrap();

        let loaded = load_settings(&settings_path, None, &fallback);
        assert_eq!(loaded.output_dir, fallback.to_string_lossy());
        assert_eq!(loaded.max_concurrent_downloads, 1);
        assert_eq!(loaded.schema_version, 1);
    }

    #[test]
    fn legacy_tools_settings_json_imports_output_dir() {
        let temp = TempDir::new().unwrap();
        let primary = temp
            .path()
            .join("universal-downloader")
            .join("settings.json");
        let legacy = temp
            .path()
            .join("Universal Downloader")
            .join("settings.json");
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        fs::write(
            &legacy,
            "{\n  \"output_dir\": \"/custom/legacy/videos\"\n}\n",
        )
        .unwrap();

        let fallback = temp.path().join("Downloads");
        let loaded = load_settings(&primary, Some(&legacy), &fallback);
        assert_eq!(loaded.output_dir, "/custom/legacy/videos");
        assert_eq!(loaded.schema_version, 1);
        assert_eq!(loaded.theme, ThemePreference::System);
        assert_eq!(loaded.max_concurrent_downloads, 1);
    }

    #[test]
    fn clamps_concurrency_and_expands_tilde() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        fs::create_dir_all(&home).unwrap();

        let settings = AppSettings {
            output_dir: "~/Videos".to_string(),
            max_concurrent_downloads: 99,
            ..AppSettings::default()
        }
        .normalized("/fallback");

        assert_eq!(settings.max_concurrent_downloads, 3);
        let resolved = resolve_output_dir(None, &settings, &home, &home, true).unwrap();
        assert_eq!(resolved, home.join("Videos"));
        assert!(resolved.is_dir());
    }
}
