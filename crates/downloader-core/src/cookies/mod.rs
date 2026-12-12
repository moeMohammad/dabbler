pub mod discovery;
pub mod specs;

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

use crate::config::expand_tilde;
use crate::cookies::discovery::{
    browser_data_candidates, is_browser_detected, resolve_browser_profile,
};
use crate::cookies::specs::{browser_spec, is_supported_on, supported_browser_kinds, TargetOs};
use crate::error::CoreError;
use crate::models::{BrowserInfo, BrowserKind, CookieConfig, CookieSource};

pub fn current_env_map() -> HashMap<String, String> {
    std::env::vars().collect()
}

/// Return OS-supported browsers along with installation detection hints.
pub fn supported_browsers(
    os: TargetOs,
    home: &Path,
    env: &HashMap<String, String>,
) -> Vec<BrowserInfo> {
    supported_browser_kinds(os)
        .into_iter()
        .map(|kind| {
            let spec = browser_spec(kind);
            BrowserInfo {
                kind,
                display_name: spec.display_name.to_string(),
                detected: is_browser_detected(kind, os, home, env),
            }
        })
        .collect()
}

/// Enforce strict mutual exclusivity when constructing a `CookieConfig` from raw UI inputs.
pub fn validate_exclusive_cookie_inputs(
    use_firefox_default: bool,
    browser: Option<BrowserKind>,
    cookie_file: Option<&str>,
) -> Result<CookieConfig, CoreError> {
    let trimmed_file = cookie_file.map(str::trim).filter(|path| !path.is_empty());

    let selected_count = usize::from(use_firefox_default)
        + usize::from(browser.is_some())
        + usize::from(trimmed_file.is_some());

    if selected_count > 1 {
        return Err(CoreError::InvalidOptions(
            "Choose only one cookie source: Firefox cookies, another browser, or a cookies.txt file."
                .to_string(),
        ));
    }

    if use_firefox_default {
        Ok(CookieConfig::FirefoxDefault)
    } else if let Some(browser) = browser {
        Ok(CookieConfig::Browser { browser })
    } else if let Some(path) = trimmed_file {
        Ok(CookieConfig::CookieFile {
            path: path.to_string(),
        })
    } else {
        Ok(CookieConfig::None)
    }
}

/// Validate and resolve a `CookieConfig` into a safe `CookieSource` for `yt-dlp`.
/// Never reads or logs cookie contents.
pub fn resolve_cookie_config(
    config: &CookieConfig,
    os: TargetOs,
    home: &Path,
    env: &HashMap<String, String>,
) -> Result<Option<CookieSource>, CoreError> {
    match config {
        CookieConfig::None => Ok(None),
        CookieConfig::FirefoxDefault => {
            let profile = resolve_browser_profile(BrowserKind::Firefox, os, home, env)?;
            Ok(Some(CookieSource::Browser {
                browser: BrowserKind::Firefox,
                profile,
            }))
        }
        CookieConfig::Browser { browser } => {
            if !is_supported_on(*browser, os) {
                return Err(CoreError::InvalidOptions(format!(
                    "Browser '{}' is not supported on {}.",
                    browser.display_name(),
                    os.as_str()
                )));
            }
            let profile = resolve_browser_profile(*browser, os, home, env)?;
            Ok(Some(CookieSource::Browser {
                browser: *browser,
                profile,
            }))
        }
        CookieConfig::CookieFile { path } => {
            let trimmed = path.trim();
            if trimmed.is_empty() {
                return Err(CoreError::InvalidOptions(
                    "Cookie file path cannot be empty.".to_string(),
                ));
            }
            let expanded = expand_tilde(trimmed, home);
            let meta = std::fs::metadata(&expanded).map_err(|_| {
                CoreError::InvalidOptions(format!(
                    "Cookie file does not exist or cannot be accessed: {}",
                    expanded.display()
                ))
            })?;
            if !meta.is_file() {
                return Err(CoreError::InvalidOptions(format!(
                    "Cookie file path is not a regular file: {}",
                    expanded.display()
                )));
            }
            // Verify readability without reading or logging any contents.
            File::open(&expanded).map_err(|err| {
                CoreError::InvalidOptions(format!(
                    "Cookie file is not readable ({}): {err}",
                    expanded.display()
                ))
            })?;
            Ok(Some(CookieSource::CookieFile { path: expanded }))
        }
    }
}

pub fn candidate_paths_for(
    browser: BrowserKind,
    os: TargetOs,
    home: &Path,
    env: &HashMap<String, String>,
) -> Result<Vec<discovery::BrowserCandidate>, CoreError> {
    browser_data_candidates(browser, os, home, env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::thread;
    use std::time::Duration;
    use tempfile::TempDir;

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, b"").unwrap();
    }

    #[test]
    fn linux_native_profile_uses_yt_dlp_default() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        touch(&home.join(".config/vivaldi/Default/Cookies"));

        let resolved = resolve_browser_profile(
            BrowserKind::Vivaldi,
            TargetOs::Linux,
            &home,
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(resolved, None);
    }

    #[test]
    fn linux_snap_profile_used_when_native_missing() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        let snap_root = home.join("snap/vivaldi/current/.config/vivaldi");
        touch(&snap_root.join("Default/Cookies"));

        let resolved = resolve_browser_profile(
            BrowserKind::Vivaldi,
            TargetOs::Linux,
            &home,
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(resolved, Some(snap_root.join("Default")));
    }

    #[test]
    fn linux_flatpak_profile_used_when_native_missing() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        let flatpak_root =
            home.join(".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser");
        touch(&flatpak_root.join("Profile 2/Cookies"));

        let resolved =
            resolve_browser_profile(BrowserKind::Brave, TargetOs::Linux, &home, &HashMap::new())
                .unwrap();
        assert_eq!(resolved, Some(flatpak_root.join("Profile 2")));
    }

    #[test]
    fn finds_chromium_network_cookies_subdir() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        let snap_root = home.join("snap/chromium/current/.config/chromium");
        touch(&snap_root.join("Default/Network/Cookies"));

        let resolved = resolve_browser_profile(
            BrowserKind::Chromium,
            TargetOs::Linux,
            &home,
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(resolved, Some(snap_root.join("Default")));
    }

    #[test]
    fn prefers_newest_profile_when_multiple_exist() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        let snap_root = home.join("snap/chromium/current/.config/chromium");
        let older = snap_root.join("Default/Cookies");
        let newer = snap_root.join("Profile 1/Cookies");

        touch(&older);
        // Ensure distinct mtime across filesystems with coarse timestamp resolution.
        thread::sleep(Duration::from_millis(50));
        touch(&newer);

        let resolved = resolve_browser_profile(
            BrowserKind::Chromium,
            TargetOs::Linux,
            &home,
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(resolved, Some(snap_root.join("Profile 1")));
    }

    #[test]
    fn macos_and_windows_stock_or_missing_return_none() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        touch(&home.join("Library/Application Support/Google/Chrome/Default/Cookies"));
        assert_eq!(
            resolve_browser_profile(BrowserKind::Chrome, TargetOs::MacOs, &home, &HashMap::new())
                .unwrap(),
            None
        );

        let empty_home = temp.path().join("empty");
        assert_eq!(
            resolve_browser_profile(
                BrowserKind::Chrome,
                TargetOs::MacOs,
                &empty_home,
                &HashMap::new()
            )
            .unwrap(),
            None
        );

        let mut env = HashMap::new();
        let local = home.join("AppData/Local");
        let roaming = home.join("AppData/Roaming");
        env.insert("LOCALAPPDATA".into(), local.to_string_lossy().into_owned());
        env.insert("APPDATA".into(), roaming.to_string_lossy().into_owned());
        touch(&local.join("Google/Chrome/User Data/Default/Cookies"));

        assert_eq!(
            resolve_browser_profile(BrowserKind::Chrome, TargetOs::Windows, &home, &env).unwrap(),
            None
        );
        assert_eq!(
            resolve_browser_profile(BrowserKind::Brave, TargetOs::Windows, &home, &env).unwrap(),
            None
        );
    }

    #[test]
    fn windows_opera_uses_roaming_appdata_while_chrome_uses_localappdata() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");
        let local = home.join("AppData/Local");
        let roaming = home.join("AppData/Roaming");
        let mut env = HashMap::new();
        env.insert("LOCALAPPDATA".into(), local.to_string_lossy().into_owned());
        env.insert("APPDATA".into(), roaming.to_string_lossy().into_owned());

        let opera =
            browser_data_candidates(BrowserKind::Opera, TargetOs::Windows, &home, &env).unwrap();
        assert_eq!(
            opera[0].path,
            roaming.join("Opera Software").join("Opera Stable")
        );

        let chrome =
            browser_data_candidates(BrowserKind::Chrome, TargetOs::Windows, &home, &env).unwrap();
        assert_eq!(
            chrome[0].path,
            local.join("Google").join("Chrome").join("User Data")
        );
    }

    #[test]
    fn safari_only_supported_on_macos() {
        let temp = TempDir::new().unwrap();
        let home = temp.path();
        let mac = supported_browsers(TargetOs::MacOs, home, &HashMap::new());
        let lin = supported_browsers(TargetOs::Linux, home, &HashMap::new());
        let win = supported_browsers(TargetOs::Windows, home, &HashMap::new());

        assert!(mac.iter().any(|b| b.kind == BrowserKind::Safari));
        assert!(!lin.iter().any(|b| b.kind == BrowserKind::Safari));
        assert!(!win.iter().any(|b| b.kind == BrowserKind::Safari));

        let err = resolve_cookie_config(
            &CookieConfig::Browser {
                browser: BrowserKind::Safari,
            },
            TargetOs::Linux,
            home,
            &HashMap::new(),
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidOptions(_)));
    }

    #[test]
    fn mutual_exclusivity_and_cookie_file_validation() {
        let err =
            validate_exclusive_cookie_inputs(true, Some(BrowserKind::Chrome), None).unwrap_err();
        assert!(matches!(err, CoreError::InvalidOptions(_)));

        let err = validate_exclusive_cookie_inputs(
            false,
            Some(BrowserKind::Chrome),
            Some("/tmp/cookies.txt"),
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidOptions(_)));

        let temp = TempDir::new().unwrap();
        let missing = temp.path().join("missing.txt");
        let err = resolve_cookie_config(
            &CookieConfig::CookieFile {
                path: missing.to_string_lossy().into_owned(),
            },
            TargetOs::Linux,
            temp.path(),
            &HashMap::new(),
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidOptions(_)));

        let valid_file = temp.path().join("cookies.txt");
        fs::write(&valid_file, "# Netscape HTTP Cookie File\n").unwrap();
        let resolved = resolve_cookie_config(
            &CookieConfig::CookieFile {
                path: valid_file.to_string_lossy().into_owned(),
            },
            TargetOs::Linux,
            temp.path(),
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(
            resolved,
            Some(CookieSource::CookieFile {
                path: PathBuf::from(&valid_file)
            })
        );
    }

    #[test]
    fn firefox_passthrough_and_linux_snap_fallback() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");

        // Empty home -> passthrough None
        let empty = resolve_cookie_config(
            &CookieConfig::FirefoxDefault,
            TargetOs::Linux,
            &home,
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(
            empty,
            Some(CookieSource::Browser {
                browser: BrowserKind::Firefox,
                profile: None
            })
        );

        // Snap-only Firefox profile -> returns resolved snap profile
        let snap_profile = home.join("snap/firefox/common/.mozilla/firefox/abc.default");
        touch(&snap_profile.join("cookies.sqlite"));
        let snap = resolve_cookie_config(
            &CookieConfig::FirefoxDefault,
            TargetOs::Linux,
            &home,
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(
            snap,
            Some(CookieSource::Browser {
                browser: BrowserKind::Firefox,
                profile: Some(snap_profile)
            })
        );

        // Once native exists, native passthrough returns None
        fs::create_dir_all(home.join(".mozilla/firefox")).unwrap();
        let native = resolve_cookie_config(
            &CookieConfig::FirefoxDefault,
            TargetOs::Linux,
            &home,
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(
            native,
            Some(CookieSource::Browser {
                browser: BrowserKind::Firefox,
                profile: None
            })
        );
    }
}
