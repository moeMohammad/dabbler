use crate::models::{BrowserKind, CookieSource, DownloadTarget};

pub(super) const FIREFOX_UNAVAILABLE: &str = "Firefox cookies are unavailable.";

pub(super) fn firefox_hint(kind: std::io::ErrorKind) -> &'static str {
    match kind {
        std::io::ErrorKind::PermissionDenied =>
            "macOS blocked access to your Firefox profile. Review Dabbler’s access in Privacy & Security, or retry without cookies for a public link.",
        std::io::ErrorKind::NotFound =>
            "No Firefox cookie database was found. Open Firefox and sign in to the site, or retry without cookies for a public link.",
        _ => "Check your Firefox profile and its privacy settings, or retry without cookies for a public link.",
    }
}

pub(super) fn is_firefox_database_error(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("could not find firefox cookies database")
        || ((lower.contains("cookies.sqlite")
            || (lower.contains("firefox") && lower.contains("profiles")))
            && (lower.contains("operation not permitted") || lower.contains("permission denied")))
}

/// yt-dlp only warns when it can't solve YouTube's JavaScript challenge. The error comes later and
/// doesn't name the cause.
pub(super) fn is_js_challenge_warning(line: &str) -> bool {
    line.contains("n challenge solving failed")
        || line.contains("No supported JavaScript runtime could be found")
}

pub(super) fn js_challenge_hint(error: &str, challenge_failed: bool) -> Option<String> {
    (challenge_failed && error.contains("Requested format is not available")).then(|| {
        "YouTube challenge solver failed. Open Settings > Tools to verify Deno and update yt-dlp."
            .to_string()
    })
}

/// Inspect a cleaned `yt-dlp` error message and request context to produce an actionable hint
/// per `docs/specs/DOWNLOAD_ENGINE.md` §7.
pub fn derive_error_hint(
    cleaned_error: &str,
    target: DownloadTarget,
    cookie_source: Option<&CookieSource>,
) -> Option<String> {
    let lower = cleaned_error.to_ascii_lowercase();
    let browser = cookie_source.and_then(CookieSource::browser);

    // 1. Locked Chromium cookie DB
    if lower.contains("could not copy chrome cookie database") {
        if let Some(b) = browser.filter(|b| b.is_chromium()) {
            return Some(format!(
                "Close {} completely, wait a few seconds, then retry. Alternatively, switch to Firefox cookies or export a Netscape cookies.txt file in Advanced Cookies.",
                b.display_name()
            ));
        }
    }

    // 2. Windows DPAPI decryption failure
    if lower.contains("failed to decrypt with dpapi") {
        if let Some(b) = browser {
            return Some(format!(
                "Windows could not decrypt {} cookies (modern Chromium uses App-Bound Encryption). Enable Firefox cookies instead, or import a Netscape cookies.txt file in Advanced Cookies.",
                b.display_name()
            ));
        }
    }

    // 3. macOS Safari Full Disk Access denial
    if (lower.contains("operation not permitted") || lower.contains("cookies.binarycookies"))
        && browser == Some(BrowserKind::Safari)
    {
        return Some(
            "macOS blocked access to Safari cookies. Grant Full Disk Access to Dabbler in System Settings > Privacy & Security, or use Firefox cookies instead."
                .to_string(),
        );
    }

    // 4. Instagram auth / rate-limit when running without cookies
    if target == DownloadTarget::Instagram
        && cookie_source.is_none()
        && (lower.contains("login required")
            || lower.contains("rate-limit reached")
            || lower.contains("instagram sent an empty media response"))
    {
        return Some(
            "Instagram requires an authenticated session for this link. Enable 'Firefox cookies' (while logged into Instagram in Firefox) and retry."
                .to_string(),
        );
    }

    // 5. YouTube bot / age-restricted check without cookies
    if target == DownloadTarget::YouTube
        && cookie_source.is_none()
        && (lower.contains("sign in to confirm you're not a bot")
            || lower.contains("sign in to confirm you\u{2019}re not a bot")
            || lower.contains("confirm your age")
            || lower.contains("age-restricted"))
    {
        return Some(
            "YouTube requested authentication for this video. Enable 'Firefox cookies' and retry."
                .to_string(),
        );
    }

    // 6. FFmpeg missing or merge failure
    if lower.contains("ffmpeg")
        && (lower.contains("not found")
            || lower.contains("not installed")
            || lower.contains("postprocessing")
            || lower.contains("merge")
            || lower.contains("ffprobe"))
    {
        return Some(
            "FFmpeg is missing or unreadable. Open Settings > Tools to repair bundled media tools."
                .to_string(),
        );
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firefox_profile_errors_distinguish_access_from_absence() {
        assert!(firefox_hint(std::io::ErrorKind::PermissionDenied).contains("Privacy & Security"));
        assert!(firefox_hint(std::io::ErrorKind::NotFound).contains("Open Firefox"));
        assert!(is_firefox_database_error(
            "ERROR: could not find firefox cookies database in 'Profiles'"
        ));
        assert!(is_firefox_database_error(
            "Permission denied: cookies.sqlite"
        ));
        assert!(!is_firefox_database_error("Permission denied: video.mp4"));
        assert!(!is_firefox_database_error(
            "Could not copy Chrome cookie database"
        ));
    }

    #[test]
    fn matches_all_spec_error_hint_patterns() {
        let chrome_cookie = CookieSource::Browser {
            browser: BrowserKind::Brave,
            profile: None,
        };
        let hint = derive_error_hint(
            "ERROR: Could not copy Chrome cookie database.",
            DownloadTarget::Instagram,
            Some(&chrome_cookie),
        )
        .unwrap();
        assert!(hint.contains("Close Brave completely"));
        assert!(hint.contains("Firefox cookies"));

        let dpapi = derive_error_hint(
            "ERROR: Failed to decrypt with DPAPI.",
            DownloadTarget::Instagram,
            Some(&chrome_cookie),
        )
        .unwrap();
        assert!(dpapi.contains("Windows could not decrypt Brave cookies"));
        assert!(dpapi.contains("App-Bound Encryption"));

        let safari_cookie = CookieSource::Browser {
            browser: BrowserKind::Safari,
            profile: None,
        };
        let fda = derive_error_hint(
            "PermissionError: [Errno 1] Operation not permitted: Cookies.binarycookies",
            DownloadTarget::YouTube,
            Some(&safari_cookie),
        )
        .unwrap();
        assert!(fda.contains("Full Disk Access"));

        let ig = derive_error_hint(
            "ERROR: [Instagram] Login required to view this reel",
            DownloadTarget::Instagram,
            None,
        )
        .unwrap();
        assert!(ig.contains("Firefox cookies"));

        // Instagram with cookies should not suggest enabling cookies again
        assert_eq!(
            derive_error_hint(
                "ERROR: [Instagram] Login required",
                DownloadTarget::Instagram,
                Some(&chrome_cookie),
            ),
            None
        );

        let yt_bot = derive_error_hint(
            "ERROR: Sign in to confirm you're not a bot.",
            DownloadTarget::YouTube,
            None,
        )
        .unwrap();
        assert!(yt_bot.contains("YouTube requested authentication"));

        let yt_age = derive_error_hint(
            "ERROR: [youtube] abc: Sign in to confirm your age. This video may be inappropriate for some users. Use --cookies-from-browser or --cookies for the authentication.",
            DownloadTarget::YouTube,
            None,
        )
        .unwrap();
        assert!(yt_age.contains("Enable 'Firefox cookies'"));

        let ffmpeg = derive_error_hint(
            "ERROR: ffmpeg not found. Please install or provide --ffmpeg-location.",
            DownloadTarget::YouTube,
            None,
        )
        .unwrap();
        assert!(ffmpeg.contains("FFmpeg is missing or unreadable"));
    }
}
