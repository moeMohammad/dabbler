use std::ffi::OsString;
use std::path::Path;

use url::Url;

use crate::engine::plugins::plugin_dir;
use crate::error::CoreError;
use crate::models::{CookieSource, DownloadRequest, DownloadTarget, YouTubeMode};

pub const PROG_SENTINEL: &str = "__UD_PROG__";
pub const FILE_SENTINEL: &str = "__UD_FILE__";
pub(super) const ITEM_SENTINEL: &str = "__UD_ITEM__";
/// Printed by our Instagram plugin, followed by how many items it left out.
pub(super) const SKIPPED_SENTINEL: &str = "__UD_SKIPPED__";

pub const DOWNLOAD_PROGRESS_TEMPLATE: &str = "download:__UD_PROG__%(progress.status)s\t%(progress._percent_str)s\t%(progress._total_bytes_str)s\t%(progress._total_bytes_estimate_str)s\t%(progress._speed_str)s\t%(progress._eta_str)s\t%(info.playlist_index)s\t%(info.n_entries)s";
pub const AFTER_MOVE_PRINT_TEMPLATE: &str = "after_move:__UD_FILE__%(filepath)s";
const BEFORE_DOWNLOAD_TEMPLATE: &str = "before_dl:__UD_ITEM__%(playlist_index)s\t%(n_entries,playlist_count)s\t%(requested_formats.:.format_id)j\t%(title)j";

// Byte limits leave room for the prefix and suffixes such as `.f137.mp4.part-Frag12.part` within
// the 255 bytes Linux allows for a file name.
pub const YOUTUBE_OUTTMPL: &str = "%(autonumber)04d__%(title).200B.%(ext)s";
pub const INSTAGRAM_OUTTMPL: &str = "%(autonumber)04d__%(uploader).150B_%(id)s.%(ext)s";

/// Detect the `DownloadTarget` for a pasted URL, if it matches YouTube or Instagram.
pub fn detect_target(raw_url: &str) -> Option<DownloadTarget> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    match parsed.scheme() {
        "http" | "https" => {}
        _ => return None,
    }
    let host = parsed
        .host_str()?
        .trim_end_matches('.')
        .to_ascii_lowercase();
    match host.as_str() {
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be" => {
            Some(DownloadTarget::YouTube)
        }
        "instagram.com" | "www.instagram.com" | "m.instagram.com" | "instagr.am" => {
            Some(DownloadTarget::Instagram)
        }
        _ => None,
    }
}

/// Whether `raw_url` is an Instagram saved collection (`/<user>/saved/<name>/<id>/`) or the "All posts"
/// one (`/<user>/saved/all-posts/`). yt-dlp can't read these without our plugin.
pub(super) fn is_instagram_saved(raw_url: &str) -> bool {
    if detect_target(raw_url) != Some(DownloadTarget::Instagram) {
        return false;
    }
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    let segments: Vec<&str> = parsed
        .path_segments()
        .map(|segments| segments.filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    match segments[..] {
        [_, "saved", "all-posts"] => true,
        [_, "saved", _, id] => id.bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    }
}

/// Validate that `raw_url` is a valid HTTP(S) URL matching `expected_target`.
pub fn validate_url(raw_url: &str, expected_target: DownloadTarget) -> Result<String, CoreError> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidUrl(
            "Please enter a media URL to download.".to_string(),
        ));
    }

    let parsed = Url::parse(trimmed).map_err(|_| {
        CoreError::InvalidUrl(format!(
            "Invalid URL: '{trimmed}'. Enter a full http:// or https:// URL."
        ))
    })?;

    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(CoreError::InvalidUrl(
            "Only http:// and https:// URLs are supported.".to_string(),
        ));
    }

    match detect_target(trimmed) {
        Some(detected) if detected == expected_target => Ok(trimmed.to_string()),
        Some(other) => Err(CoreError::InvalidUrl(format!(
            "This looks like a {} link, not a {} link.",
            other.display_name(),
            expected_target.display_name()
        ))),
        None => Err(CoreError::InvalidUrl(format!(
            "Unsupported URL for {}. Only YouTube and Instagram URLs are supported.",
            expected_target.display_name()
        ))),
    }
}

/// Build the exact `argv` array passed directly to `yt-dlp` (never through a shell).
pub fn build_yt_dlp_args(
    request: &DownloadRequest,
    cookie_source: Option<&CookieSource>,
    staging_dir: &Path,
    ffmpeg_dir: &Path,
    deno_path: Option<&Path>,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = Vec::with_capacity(32);
    let instagram_saved = is_instagram_saved(&request.url);

    // Common flags (DOWNLOAD_ENGINE.md §3.1)
    args.push("--newline".into());
    args.push("--no-color".into());
    args.push("--no-config".into());

    args.push("--ffmpeg-location".into());
    args.push(ffmpeg_dir.as_os_str().to_os_string());

    args.push("--retries".into());
    args.push("10".into());
    args.push("--fragment-retries".into());
    args.push("10".into());

    let mut home_path = OsString::from("home:");
    home_path.push(staging_dir.as_os_str());
    args.push("--paths".into());
    args.push(home_path);

    let mut temp_path = OsString::from("temp:");
    temp_path.push(staging_dir.as_os_str());
    args.push("--paths".into());
    args.push(temp_path);

    args.push("--progress-template".into());
    args.push(DOWNLOAD_PROGRESS_TEMPLATE.into());

    args.push("--print".into());
    args.push(AFTER_MOVE_PRINT_TEMPLATE.into());

    // --print implies quiet mode, which would also hide download progress.
    args.push("--progress".into());
    if request.target == DownloadTarget::YouTube || instagram_saved {
        args.push("--print".into());
        args.push(BEFORE_DOWNLOAD_TEMPLATE.into());
    }

    // yt-dlp.exe writes piped output in the ANSI code page, which drops characters from file paths
    // and is not valid UTF-8.
    if cfg!(windows) {
        args.push("--encoding".into());
        args.push("utf-8".into());
    }

    // Target-specific flags (DOWNLOAD_ENGINE.md §3.2 - §3.4)
    match request.target {
        DownloadTarget::YouTube => {
            if let Some(deno) = deno_path {
                let mut js_runtime = OsString::from("deno:");
                js_runtime.push(deno.as_os_str());
                args.push("--js-runtimes".into());
                args.push(js_runtime);
            }
            args.push("--remote-components".into());
            args.push("ejs:github".into());

            match request.youtube_mode {
                YouTubeMode::Video => {
                    args.push("-f".into());
                    args.push("bestvideo+bestaudio/best".into());
                    // `res` is the smaller dimension, so 1080p means 1080x1920 for vertical videos.
                    // A `height` filter would pick 608x1080.
                    args.push("-S".into());
                    args.push(format!("res:{}", request.resolution.as_height_str()).into());
                    args.push("--merge-output-format".into());
                    args.push("mp4".into());
                }
                YouTubeMode::AudioMp3 => {
                    args.push("-f".into());
                    args.push("bestaudio/best".into());
                    args.push("-x".into());
                    args.push("--audio-format".into());
                    args.push("mp3".into());
                    args.push("--audio-quality".into());
                    args.push("192K".into());
                }
            }

            args.push("-o".into());
            args.push(YOUTUBE_OUTTMPL.into());
        }
        DownloadTarget::Instagram => {
            if instagram_saved {
                args.push("--plugin-dirs".into());
                args.push(plugin_dir(staging_dir).into_os_string());
                // Seconds between list pages, so a large collection doesn't get the account limited.
                args.push("--sleep-requests".into());
                args.push("3".into());
            }
            args.push("-o".into());
            args.push(INSTAGRAM_OUTTMPL.into());
        }
    }

    // Cookie flags (DOWNLOAD_ENGINE.md §3.5)
    if let Some(source) = cookie_source {
        match source {
            CookieSource::Browser { browser, profile } => {
                args.push("--cookies-from-browser".into());
                let mut value = OsString::from(browser.as_str());
                if let Some(profile_path) = profile {
                    value.push(":");
                    value.push(profile_path.as_os_str());
                }
                args.push(value);
            }
            CookieSource::CookieFile { path } => {
                args.push("--cookies".into());
                args.push(path.as_os_str().to_os_string());
            }
        }
    }

    // Final positional URL guarded by `--` (DOWNLOAD_ENGINE.md §3.6)
    args.push("--".into());
    args.push(request.url.trim().into());

    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{BrowserKind, CookieConfig, VideoResolution};
    use std::path::PathBuf;

    fn as_strings(args: &[OsString]) -> Vec<String> {
        args.iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn detects_and_validates_youtube_and_instagram_urls() {
        assert_eq!(
            detect_target("https://www.youtube.com/watch?v=abc"),
            Some(DownloadTarget::YouTube)
        );
        assert_eq!(
            detect_target("https://youtu.be/abc"),
            Some(DownloadTarget::YouTube)
        );
        assert_eq!(
            detect_target("https://music.youtube.com/watch?v=abc"),
            Some(DownloadTarget::YouTube)
        );
        assert_eq!(
            detect_target("https://www.instagram.com/reel/123/"),
            Some(DownloadTarget::Instagram)
        );
        assert_eq!(
            detect_target("https://instagr.am/p/123/"),
            Some(DownloadTarget::Instagram)
        );
        assert_eq!(detect_target("https://vimeo.com/123"), None);
        assert_eq!(detect_target("file:///etc/passwd"), None);

        assert!(validate_url("https://youtube.com/watch?v=1", DownloadTarget::YouTube).is_ok());
        assert!(validate_url("https://youtube.com/watch?v=1", DownloadTarget::Instagram).is_err());
        assert!(validate_url("", DownloadTarget::YouTube).is_err());
    }

    #[test]
    fn recognizes_instagram_saved_collections() {
        for url in [
            "https://www.instagram.com/some.user_/saved/restaurants/17900000000000001/",
            "https://instagram.com/some.user_/saved/restaurants/17900000000000001?hl=en",
            "https://www.instagram.com/some.user_/saved/all-posts/",
        ] {
            assert!(is_instagram_saved(url), "{url}");
        }
        for url in [
            "https://www.instagram.com/some.user_/saved/",
            "https://www.instagram.com/some.user_/saved/restaurants/",
            "https://www.instagram.com/p/saved/",
            "https://www.instagram.com/reel/abc/",
            "https://www.youtube.com/some.user_/saved/restaurants/17900000000000001/",
        ] {
            assert!(!is_instagram_saved(url), "{url}");
        }
    }

    #[test]
    fn only_instagram_saved_collections_load_the_plugin() {
        let args_for = |url: &str| {
            let req = DownloadRequest {
                target: DownloadTarget::Instagram,
                url: url.into(),
                output_dir: None,
                youtube_mode: YouTubeMode::Video,
                resolution: VideoResolution::P1080,
                cookies: CookieConfig::None,
            };
            let stage = Path::new("/tmp/stage");
            as_strings(&build_yt_dlp_args(
                &req,
                None,
                stage,
                Path::new("/opt/bin"),
                None,
            ))
        };

        let saved = args_for("https://www.instagram.com/me/saved/restaurants/149/");
        let dir = plugin_dir(Path::new("/tmp/stage"));
        assert!(saved
            .windows(2)
            .any(|a| a[0] == "--plugin-dirs" && Path::new(&a[1]) == dir));
        assert!(saved.windows(2).any(|a| a == ["--sleep-requests", "3"]));
        assert!(saved.contains(&BEFORE_DOWNLOAD_TEMPLATE.to_string()));
        assert!(saved.contains(&INSTAGRAM_OUTTMPL.to_string()));

        let reel = args_for("https://www.instagram.com/reel/abc/");
        assert!(!reel.contains(&"--plugin-dirs".to_string()));
        assert!(!reel.contains(&"--sleep-requests".to_string()));
    }

    #[test]
    fn builds_youtube_video_args_for_1080_720_480() {
        for (res, expected_res) in [
            (VideoResolution::P1080, "1080"),
            (VideoResolution::P720, "720"),
            (VideoResolution::P480, "480"),
        ] {
            let req = DownloadRequest {
                target: DownloadTarget::YouTube,
                url: "https://youtube.com/watch?v=123".into(),
                output_dir: None,
                youtube_mode: YouTubeMode::Video,
                resolution: res,
                cookies: CookieConfig::None,
            };
            let args = as_strings(&build_yt_dlp_args(
                &req,
                Some(&CookieSource::Browser {
                    browser: BrowserKind::Vivaldi,
                    profile: Some(PathBuf::from("/browser/profile")),
                }),
                Path::new("/tmp/stage"),
                Path::new("/opt/bin"),
                Some(Path::new("/opt/bin/deno")),
            ));

            assert!(args.contains(&"--no-config".to_string()));
            assert!(args.contains(&"--no-color".to_string()));
            assert!(args.contains(&"--newline".to_string()));
            assert!(!args.contains(&"--no-warnings".to_string()));
            assert!(args.contains(&"deno:/opt/bin/deno".to_string()));
            assert!(args.contains(&"--remote-components".to_string()));
            assert!(args.contains(&"ejs:github".to_string()));
            assert!(args.contains(&"--merge-output-format".to_string()));
            assert!(args.contains(&"mp4".to_string()));
            assert!(args
                .windows(2)
                .any(|a| a == ["-f", "bestvideo+bestaudio/best"]));
            assert!(args
                .windows(2)
                .any(|a| a[0] == "-S" && a[1] == format!("res:{expected_res}")));
            assert!(args.contains(&"--cookies-from-browser".to_string()));
            assert!(args.contains(&"vivaldi:/browser/profile".to_string()));
            assert_eq!(args[args.len() - 2], "--");
            assert_eq!(args[args.len() - 1], "https://youtube.com/watch?v=123");

            assert!(args.contains(&"--progress".to_string()));
            assert!(args.contains(&BEFORE_DOWNLOAD_TEMPLATE.to_string()));
            let utf8 = args.windows(2).any(|a| a == ["--encoding", "utf-8"]);
            assert_eq!(utf8, cfg!(windows));
        }
    }

    #[test]
    fn builds_youtube_mp3_args_with_cookie_file() {
        let req = DownloadRequest {
            target: DownloadTarget::YouTube,
            url: "https://youtu.be/abc".into(),
            output_dir: None,
            youtube_mode: YouTubeMode::AudioMp3,
            resolution: VideoResolution::P1080,
            cookies: CookieConfig::None,
        };
        let args = as_strings(&build_yt_dlp_args(
            &req,
            Some(&CookieSource::CookieFile {
                path: PathBuf::from("/tmp/cookies.txt"),
            }),
            Path::new("/tmp/stage"),
            Path::new("/opt/bin"),
            Some(Path::new("/opt/bin/deno")),
        ));

        assert!(args.contains(&"bestaudio/best".to_string()));
        assert!(args.contains(&"-x".to_string()));
        assert!(args.contains(&"--audio-format".to_string()));
        assert!(args.contains(&"mp3".to_string()));
        assert!(args.contains(&"--audio-quality".to_string()));
        assert!(args.contains(&"192K".to_string()));
        assert!(args.contains(&"--cookies".to_string()));
        assert!(args.contains(&"/tmp/cookies.txt".to_string()));
    }

    #[test]
    fn builds_instagram_args_anonymous_and_firefox() {
        let req = DownloadRequest {
            target: DownloadTarget::Instagram,
            url: "https://instagram.com/reel/123".into(),
            output_dir: None,
            youtube_mode: YouTubeMode::Video,
            resolution: VideoResolution::P1080,
            cookies: CookieConfig::None,
        };

        let anon = as_strings(&build_yt_dlp_args(
            &req,
            None,
            Path::new("/tmp/stage"),
            Path::new("/opt/bin"),
            Some(Path::new("/opt/bin/deno")),
        ));
        assert!(anon.contains(&INSTAGRAM_OUTTMPL.to_string()));
        assert!(!anon.contains(&"--js-runtimes".to_string()));
        assert!(!anon.contains(&"--remote-components".to_string()));
        assert!(!anon.contains(&"--cookies-from-browser".to_string()));
        assert!(!anon.contains(&BEFORE_DOWNLOAD_TEMPLATE.to_string()));

        let ff = as_strings(&build_yt_dlp_args(
            &req,
            Some(&CookieSource::Browser {
                browser: BrowserKind::Firefox,
                profile: None,
            }),
            Path::new("/tmp/stage"),
            Path::new("/opt/bin"),
            None,
        ));
        let idx = ff
            .iter()
            .position(|a| a == "--cookies-from-browser")
            .unwrap();
        assert_eq!(ff[idx + 1], "firefox");
    }
}
