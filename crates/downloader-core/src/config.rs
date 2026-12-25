use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use directories::{BaseDirs, UserDirs};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::CoreError;
use crate::models::AppSettings;

pub const APP_DISPLAY_DIR_NAME: &str = "Dabbler";
pub const LINUX_APP_DIR_NAME: &str = "dabbler";
pub const SETTINGS_FILE_NAME: &str = "settings.json";
pub const HISTORY_DB_FILE_NAME: &str = "history.db";
pub const SIDECAR_PROBE_CACHE_FILE_NAME: &str = "sidecar-probe-cache.json";

/// Standard OS directories resolved by `downloader-core`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPaths {
    pub config_dir: PathBuf,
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
        let (config_dir, data_dir, cache_dir) = {
            let app_support = base_dirs.config_dir().join(APP_DISPLAY_DIR_NAME);
            let cache = base_dirs.cache_dir().join(APP_DISPLAY_DIR_NAME);
            (app_support.clone(), app_support, cache)
        };

        #[cfg(target_os = "windows")]
        let (config_dir, data_dir, cache_dir) = {
            let config = base_dirs.config_dir().join(APP_DISPLAY_DIR_NAME);
            let data = base_dirs.data_local_dir().join(APP_DISPLAY_DIR_NAME);
            let cache = data.join("Cache");
            (config, data, cache)
        };

        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let (config_dir, data_dir, cache_dir) = {
            let config = base_dirs.config_dir().join(LINUX_APP_DIR_NAME);
            let data = base_dirs.data_local_dir().join(LINUX_APP_DIR_NAME);
            let cache = base_dirs.cache_dir().join(LINUX_APP_DIR_NAME);
            (config, data, cache)
        };

        Ok(Self {
            config_dir,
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
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
            home_dir,
            default_output_dir: downloads,
        }
    }

    pub fn settings_path(&self) -> PathBuf {
        self.config_dir.join(SETTINGS_FILE_NAME)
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
    // Typed input may carry stray spaces, but a folder name may also really end in one.
    let trimmed = if Path::new(raw).is_dir() {
        raw
    } else {
        raw.trim()
    };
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

/// Load `settings.json`, falling back to defaults if it is missing or unreadable.
pub fn load_settings(settings_path: &Path, fallback_output_dir: &Path) -> AppSettings {
    let fallback_str = fallback_output_dir.to_string_lossy().to_string();
    try_read_settings_file(settings_path, &fallback_str)
        .unwrap_or_else(|| AppSettings::default().normalized(&fallback_str))
}

fn try_read_settings_file(path: &Path, fallback_output_dir: &str) -> Option<AppSettings> {
    let contents = fs::read_to_string(path).ok()?;
    let parsed = serde_json::from_str(&contents).or_else(|_| {
        // The next save replaces the file, so keep what could not be read.
        let _ = fs::copy(path, path.with_extension("json.corrupt"));
        parse_valid_fields(&contents)
    });
    Some(parsed.ok()?.normalized(fallback_output_dir))
}

/// One bad value, such as a theme from a newer release, must not reset the other settings.
fn parse_valid_fields(contents: &str) -> serde_json::Result<AppSettings> {
    let mut fields: serde_json::Map<String, Value> = serde_json::from_str(contents)?;
    fields.retain(|key, value| {
        serde_json::from_value::<AppSettings>(json!({ key: value.clone() })).is_ok()
    });
    serde_json::from_value(Value::Object(fields))
}

/// Persist `settings.json` atomically.
pub fn save_settings(settings: &AppSettings, settings_path: &Path) -> Result<PathBuf, CoreError> {
    let mut json = serde_json::to_string_pretty(settings)
        .map_err(|err| CoreError::Storage(format!("Could not serialize settings: {err}")))?;
    json.push('\n');
    write_atomic(settings_path, &json).map_err(|err| {
        CoreError::Storage(format!(
            "Could not save settings to {}: {err}",
            settings_path.display()
        ))
    })?;
    Ok(settings_path.to_path_buf())
}

/// Create or replace `path` through a flushed temp file and a rename, creating its folder if needed.
pub(crate) fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut tmp_path = path.as_os_str().to_owned();
    tmp_path.push(format!(".tmp.{}.{}", std::process::id(), Uuid::new_v4()));
    let result = File::create(&tmp_path)
        .and_then(|mut file| {
            file.write_all(contents.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&tmp_path, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    result
}

/// Resolve the target output directory, creating it if needed and verifying writability.
pub fn resolve_output_dir(
    selected: Option<&str>,
    settings: &AppSettings,
    home_dir: &Path,
) -> Result<PathBuf, CoreError> {
    let raw = selected
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&settings.output_dir);
    let target = expand_tilde(raw, home_dir);

    ensure_dir_writable(&target)?;
    Ok(target)
}

/// Ensure directory exists (creating it if needed) and is writable by the current user.
pub fn ensure_dir_writable(dir: &Path) -> Result<(), CoreError> {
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
        let loaded = load_settings(&settings_path, &fallback);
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

        let loaded = load_settings(&settings_path, &fallback);
        assert_eq!(loaded.output_dir, fallback.to_string_lossy());
        assert_eq!(loaded.max_concurrent_downloads, 1);
        assert_eq!(loaded.schema_version, 1);
        assert_eq!(
            fs::read_to_string(temp.path().join("settings.json.corrupt")).unwrap(),
            "{ not valid json !!!"
        );
    }

    #[test]
    fn one_bad_value_does_not_reset_the_other_settings() {
        let temp = TempDir::new().unwrap();
        let settings_path = temp.path().join("settings.json");
        fs::write(
            &settings_path,
            r#"{"theme": "sepia", "max_concurrent_downloads": 999, "output_dir": "/custom", "default_youtube_mode": "audio"}"#,
        )
        .unwrap();

        let loaded = load_settings(&settings_path, temp.path());
        assert_eq!(
            loaded,
            AppSettings {
                output_dir: "/custom".to_string(),
                default_youtube_mode: YouTubeMode::AudioMp3,
                ..AppSettings::default()
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_name_may_end_in_a_space() {
        let temp = TempDir::new().unwrap();
        let folder = temp.path().join("Clips ");
        let raw = folder.to_string_lossy().into_owned();
        let settings = AppSettings {
            output_dir: raw.clone(),
            ..AppSettings::default()
        }
        .normalized("/fallback");
        assert_eq!(settings.output_dir, raw);

        assert_eq!(expand_tilde(&raw, temp.path()), temp.path().join("Clips"));
        fs::create_dir(&folder).unwrap();
        assert_eq!(expand_tilde(&raw, temp.path()), folder);
        assert_eq!(
            resolve_output_dir(Some(&raw), &settings, temp.path()).unwrap(),
            folder
        );
    }

    #[test]
    fn missing_fields_take_defaults() {
        // Settings written by an older release lack the fields added since.
        let temp = TempDir::new().unwrap();
        let settings_path = temp.path().join("settings.json");
        fs::write(
            &settings_path,
            "{\n  \"output_dir\": \"/custom/videos\"\n}\n",
        )
        .unwrap();

        let loaded = load_settings(&settings_path, &temp.path().join("Downloads"));
        assert_eq!(
            loaded,
            AppSettings {
                output_dir: "/custom/videos".to_string(),
                ..AppSettings::default()
            }
        );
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
        let resolved = resolve_output_dir(None, &settings, &home).unwrap();
        assert_eq!(resolved, home.join("Videos"));
        assert!(resolved.is_dir());
    }
}
