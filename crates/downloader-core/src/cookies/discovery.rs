use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::cookies::specs::{browser_spec, is_supported_on, TargetOs};
use crate::error::CoreError;
use crate::models::BrowserKind;

pub const CHROMIUM_PROFILE_NAMES: &[&str] = &[
    "Default",
    "Profile 1",
    "Profile 2",
    "Profile 3",
    "Profile 4",
    "Profile 5",
    "Profile 6",
    "Profile 7",
    "Profile 8",
    "Profile 9",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserCandidate {
    pub browser: BrowserKind,
    pub installation: &'static str,
    pub path: PathBuf,
}

fn push_rel_segments(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for segment in rel.split(['/', '\\']) {
        if !segment.is_empty() {
            out.push(segment);
        }
    }
    out
}

fn env_non_empty<'a>(env: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    env.get(key)
        .map(String::as_str)
        .map(str::trim)
        .filter(|val| !val.is_empty())
}

/// Return ordered candidate browser data directories for `browser` on `os`.
pub fn browser_data_candidates(
    browser: BrowserKind,
    os: TargetOs,
    home: &Path,
    env: &HashMap<String, String>,
) -> Result<Vec<BrowserCandidate>, CoreError> {
    if !is_supported_on(browser, os) {
        return Err(CoreError::InvalidOptions(format!(
            "Unsupported browser '{}' on {}",
            browser.as_str(),
            os.as_str()
        )));
    }

    let spec = browser_spec(browser);
    let mut candidates = Vec::new();

    match os {
        TargetOs::Linux => {
            let config_home = env_non_empty(env, "XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));

            if browser == BrowserKind::Firefox {
                candidates.push(BrowserCandidate {
                    browser,
                    installation: "xdg",
                    path: config_home.join("mozilla").join("firefox"),
                });
                candidates.push(BrowserCandidate {
                    browser,
                    installation: "legacy",
                    path: home.join(".mozilla").join("firefox"),
                });
                candidates.push(BrowserCandidate {
                    browser,
                    installation: "flatpak-config",
                    path: home
                        .join(".var")
                        .join("app")
                        .join("org.mozilla.firefox")
                        .join("config")
                        .join("mozilla")
                        .join("firefox"),
                });
                candidates.push(BrowserCandidate {
                    browser,
                    installation: "flatpak-legacy",
                    path: home
                        .join(".var")
                        .join("app")
                        .join("org.mozilla.firefox")
                        .join(".mozilla")
                        .join("firefox"),
                });
                candidates.push(BrowserCandidate {
                    browser,
                    installation: "snap",
                    path: home
                        .join("snap")
                        .join("firefox")
                        .join("common")
                        .join(".mozilla")
                        .join("firefox"),
                });
                return Ok(candidates);
            }

            if let Some(linux_path) = spec.linux_path {
                candidates.push(BrowserCandidate {
                    browser,
                    installation: "native",
                    path: push_rel_segments(&config_home, linux_path),
                });
                if let Some(snap_name) = spec.snap_name {
                    let snap_base = home
                        .join("snap")
                        .join(snap_name)
                        .join("current")
                        .join(".config");
                    candidates.push(BrowserCandidate {
                        browser,
                        installation: "snap",
                        path: push_rel_segments(&snap_base, linux_path),
                    });
                }
                if let Some(flatpak_id) = spec.flatpak_id {
                    let flatpak_base = home
                        .join(".var")
                        .join("app")
                        .join(flatpak_id)
                        .join("config");
                    candidates.push(BrowserCandidate {
                        browser,
                        installation: "flatpak",
                        path: push_rel_segments(&flatpak_base, linux_path),
                    });
                }
            }
        }
        TargetOs::MacOs => {
            if browser == BrowserKind::Safari {
                candidates.push(BrowserCandidate {
                    browser,
                    installation: "native",
                    path: home
                        .join("Library")
                        .join("Containers")
                        .join("com.apple.Safari")
                        .join("Data")
                        .join("Library")
                        .join("Cookies"),
                });
                return Ok(candidates);
            }
            if let Some(macos_path) = spec.macos_path {
                let app_support = home.join("Library").join("Application Support");
                candidates.push(BrowserCandidate {
                    browser,
                    installation: "native",
                    path: push_rel_segments(&app_support, macos_path),
                });
            }
        }
        TargetOs::Windows => {
            let local = env_non_empty(env, "LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("AppData").join("Local"));
            let roaming = env_non_empty(env, "APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("AppData").join("Roaming"));
            if let Some(win_path) = spec.windows_path {
                let base = if spec.windows_roaming {
                    &roaming
                } else {
                    &local
                };
                candidates.push(BrowserCandidate {
                    browser,
                    installation: "native",
                    path: push_rel_segments(base, win_path),
                });
            }
        }
    }

    Ok(candidates)
}

/// Find the Chromium profile directory under `root` whose Cookies DB has the most recent `mtime`.
pub fn chromium_profile_with_cookies(root: &Path) -> Option<PathBuf> {
    if !root.is_dir() {
        return None;
    }

    let mut best: Option<(SystemTime, PathBuf)> = None;
    for profile_name in CHROMIUM_PROFILE_NAMES {
        let profile_dir = root.join(profile_name);
        if !profile_dir.is_dir() {
            continue;
        }
        let cookie_candidates = [
            profile_dir.join("Cookies"),
            profile_dir.join("Network").join("Cookies"),
        ];
        for cookie_file in &cookie_candidates {
            let Ok(meta) = fs::metadata(cookie_file) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            match &best {
                None => best = Some((mtime, profile_dir.clone())),
                Some((best_time, _)) if mtime > *best_time => {
                    best = Some((mtime, profile_dir.clone()));
                }
                _ => {}
            }
        }
    }

    best.map(|(_, path)| path)
}

/// Check metadata only, on the download worker after Firefox was explicitly selected.
/// A privacy denial can otherwise look like an empty profile folder to yt-dlp.
pub(crate) fn check_macos_firefox(home: &Path) -> std::io::Result<()> {
    let roots =
        browser_data_candidates(BrowserKind::Firefox, TargetOs::MacOs, home, &HashMap::new())
            .map_err(std::io::Error::other)?;
    for root in roots {
        if firefox_profile_with_cookies(&root.path)?.is_some() {
            return Ok(());
        }
    }
    Err(std::io::ErrorKind::NotFound.into())
}

/// Prefer a usable profile even if a sibling profile is inaccessible.
fn firefox_profile_with_cookies(root: &Path) -> std::io::Result<Option<PathBuf>> {
    let mut best: Option<(SystemTime, PathBuf)> = None;
    let mut failure = None;
    for entry in fs::read_dir(root)? {
        let path = match entry {
            Ok(entry) => entry.path(),
            Err(err) => {
                failure = Some(err);
                continue;
            }
        };
        match fs::metadata(path.join("cookies.sqlite")) {
            Ok(meta) if meta.is_file() => {
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                if best.as_ref().is_none_or(|(time, _)| mtime > *time) {
                    best = Some((mtime, path));
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => failure = Some(err),
            Err(err) if err.kind() != std::io::ErrorKind::NotFound && path.is_dir() => {
                failure = Some(err)
            }
            _ => {}
        }
    }
    match (best, failure) {
        (Some((_, path)), _) => Ok(Some(path)),
        (None, Some(err)) => Err(err),
        (None, None) => Ok(None),
    }
}

/// Resolve an explicit profile path override to pass to `yt-dlp`, or `None` for native passthrough.
pub fn resolve_browser_profile(
    browser: BrowserKind,
    os: TargetOs,
    home: &Path,
    env: &HashMap<String, String>,
) -> Result<Option<PathBuf>, CoreError> {
    if !is_supported_on(browser, os) {
        return Err(CoreError::InvalidOptions(format!(
            "Unsupported browser '{}' on {}",
            browser.as_str(),
            os.as_str()
        )));
    }

    if browser == BrowserKind::Safari {
        return Ok(None);
    }

    let candidates = browser_data_candidates(browser, os, home, env)?;

    if browser == BrowserKind::Firefox {
        if os != TargetOs::Linux {
            return Ok(None);
        }
        let has_native = candidates
            .iter()
            .filter(|c| matches!(c.installation, "xdg" | "legacy"))
            .any(|c| c.path.is_dir());
        if has_native {
            return Ok(None);
        }
        for alt in candidates
            .iter()
            .filter(|c| !matches!(c.installation, "xdg" | "legacy"))
        {
            if let Ok(Some(profile_dir)) = firefox_profile_with_cookies(&alt.path) {
                return Ok(Some(profile_dir));
            }
        }
        return Ok(None);
    }

    // Chromium family: native-first passthrough, otherwise check Snap/Flatpak.
    if let Some(native) = candidates.iter().find(|c| c.installation == "native") {
        if chromium_profile_with_cookies(&native.path).is_some() {
            return Ok(None);
        }
    }

    for candidate in candidates.iter().filter(|c| c.installation != "native") {
        if let Some(profile_dir) = chromium_profile_with_cookies(&candidate.path) {
            return Ok(Some(profile_dir));
        }
    }

    Ok(None)
}

/// Probe whether a browser appears to have a profile/data directory on this machine.
pub fn is_browser_detected(
    browser: BrowserKind,
    os: TargetOs,
    home: &Path,
    env: &HashMap<String, String>,
) -> bool {
    let Ok(candidates) = browser_data_candidates(browser, os, home, env) else {
        return false;
    };
    candidates.iter().any(|c| {
        if browser.is_chromium() {
            chromium_profile_with_cookies(&c.path).is_some() || c.path.is_dir()
        } else {
            c.path.exists()
        }
    })
}
