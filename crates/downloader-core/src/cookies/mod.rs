pub mod discovery;
pub mod specs;

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

use crate::config::expand_tilde;
use crate::cookies::discovery::{is_browser_detected, resolve_browser_profile};
use crate::cookies::specs::{is_supported_on, TargetOs, BROWSER_SPECS};
use crate::error::CoreError;
use crate::models::{BrowserInfo, BrowserKind, CookieConfig, CookieSource};

pub fn current_env_map() -> HashMap<String, String> {
    // `std::env::vars` panics on a value that isn't Unicode.
    std::env::vars_os()
        .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
        .collect()
}

/// Return OS-supported browsers along with installation detection hints.
pub fn supported_browsers(
    os: TargetOs,
    home: &Path,
    env: &HashMap<String, String>,
) -> Vec<BrowserInfo> {
    BROWSER_SPECS
        .iter()
        .map(|spec| spec.kind)
        .filter(|kind| is_supported_on(*kind, os))
        .map(|kind| BrowserInfo {
            kind,
            display_name: kind.display_name().to_string(),
            detected: is_browser_detected(kind, os, home, env),
        })
        .collect()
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
            if path.trim().is_empty() {
                return Err(CoreError::InvalidOptions(
                    "Select a Netscape cookies.txt file or switch Advanced Cookies to None."
                        .to_string(),
                ));
            }
            let expanded = expand_tilde(path, home);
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
            // yt-dlp saves the updated cookies to the file and fails after the download if it can't.
            File::options()
                .append(true)
                .open(&expanded)
                .map_err(|err| {
                    CoreError::InvalidOptions(format!(
                        "yt-dlp has to update the cookie file, but it is read-only ({}): {err}",
                        expanded.display()
                    ))
                })?;
            Ok(Some(CookieSource::CookieFile { path: expanded }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cookies::discovery::browser_data_candidates;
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
        let snap_root = home.join("snap/chromium/common/chromium");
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
        let snap_root = home.join("snap/chromium/common/chromium");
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

        let opera = browser_data_candidates(BrowserKind::Opera, TargetOs::Windows, &home, &env);
        assert_eq!(
            opera[0].path,
            roaming.join("Opera Software").join("Opera Stable")
        );

        let chrome = browser_data_candidates(BrowserKind::Chrome, TargetOs::Windows, &home, &env);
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
    fn cookie_file_validation() {
        let temp = TempDir::new().unwrap();
        let blank = CookieConfig::CookieFile { path: " ".into() };
        assert!(
            resolve_cookie_config(&blank, TargetOs::Linux, temp.path(), &HashMap::new()).is_err()
        );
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

        let mut permissions = fs::metadata(&valid_file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&valid_file, permissions).unwrap();
        // Root can write to read-only files.
        if File::options().append(true).open(&valid_file).is_err() {
            let err = resolve_cookie_config(
                &CookieConfig::CookieFile {
                    path: valid_file.to_string_lossy().into_owned(),
                },
                TargetOs::Linux,
                temp.path(),
                &HashMap::new(),
            )
            .unwrap_err();
            assert!(err.to_string().contains("read-only"));
        }
    }

    #[test]
    fn firefox_leaves_the_profile_to_yt_dlp() {
        let temp = TempDir::new().unwrap();
        let home = temp.path().join("home");

        touch(&home.join("snap/firefox/common/.mozilla/firefox/abc.default/cookies.sqlite"));
        let resolved = resolve_cookie_config(
            &CookieConfig::FirefoxDefault,
            TargetOs::Linux,
            &home,
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(
            resolved,
            Some(CookieSource::Browser {
                browser: BrowserKind::Firefox,
                profile: None
            })
        );
    }
}
