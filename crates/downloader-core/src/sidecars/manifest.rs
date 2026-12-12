use std::cmp::Ordering;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::CoreError;

pub const YT_DLP_RELEASES_API_URL: &str =
    "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
pub const YT_DLP_SUMS_ASSET_NAME: &str = "SHA2-256SUMS";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidecarTool {
    YtDlp,
    Ffmpeg,
    Ffprobe,
    Deno,
}

impl SidecarTool {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::Ffmpeg => "ffmpeg",
            Self::Ffprobe => "ffprobe",
            Self::Deno => "deno",
        }
    }

    pub fn executable_name(self) -> &'static str {
        #[cfg(target_os = "windows")]
        {
            match self {
                Self::YtDlp => "yt-dlp.exe",
                Self::Ffmpeg => "ffmpeg.exe",
                Self::Ffprobe => "ffprobe.exe",
                Self::Deno => "deno.exe",
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            self.display_name()
        }
    }
}

/// Official `yt-dlp` standalone release asset name for the given target OS and arch.
pub fn yt_dlp_asset_name_for(os: &str, arch: &str) -> &'static str {
    match (os, arch) {
        ("macos", _) => "yt-dlp_macos",
        ("windows", "aarch64") => "yt-dlp_arm64.exe",
        ("windows", _) => "yt-dlp.exe",
        ("linux", "aarch64") => "yt-dlp_linux_aarch64",
        _ => "yt-dlp_linux",
    }
}

pub fn current_yt_dlp_asset_name() -> &'static str {
    yt_dlp_asset_name_for(std::env::consts::OS, std::env::consts::ARCH)
}

/// Parse a standard `SHA2-256SUMS` file and return the lowercase hex digest for `asset_name`.
pub fn parse_sha256_sums(contents: &str, asset_name: &str) -> Option<String> {
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?;
        let normalized_name = name.trim_start_matches('*').trim_start_matches("./");
        if normalized_name == asset_name
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Compute the lowercase SHA-256 hex digest of a file on disk.
pub fn compute_file_sha256(path: &Path) -> Result<String, CoreError> {
    let file = File::open(path).map_err(|err| {
        CoreError::InternalIo(format!(
            "Could not open {} for checksum verification: {err}",
            path.display()
        ))
    })?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|err| {
            CoreError::InternalIo(format!(
                "Could not read {} for checksum verification: {err}",
                path.display()
            ))
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Verify that `path`'s SHA-256 matches `expected_hex` (case-insensitive).
pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<(), CoreError> {
    let actual = compute_file_sha256(path)?;
    let expected = expected_hex.trim().to_ascii_lowercase();
    if actual != expected {
        return Err(CoreError::SidecarCorrupt(format!(
            "SHA-256 mismatch for {}: expected {}, got {}",
            path.display(),
            expected,
            actual
        )));
    }
    Ok(())
}

/// Compare two `yt-dlp` dotted numeric version strings (e.g., `2026.12.10` vs `2026.12.02`).
pub fn compare_yt_dlp_versions(left: &str, right: &str) -> Ordering {
    let parse_segments = |raw: &str| -> Vec<u64> {
        let trimmed = raw.trim().trim_start_matches('v');
        trimmed
            .split(['.', '-', '+'])
            .filter_map(|seg| seg.parse::<u64>().ok())
            .collect()
    };

    let a = parse_segments(left);
    let b = parse_segments(right);
    if a.is_empty() || b.is_empty() {
        return left.trim().cmp(right.trim());
    }

    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        let av = a.get(i).copied().unwrap_or(0);
        let bv = b.get(i).copied().unwrap_or(0);
        match av.cmp(&bv) {
            Ordering::Equal => continue,
            ord => return ord,
        }
    }
    Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn parses_sha256_sums_lines() {
        let sums = "\
# comment
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  yt-dlp_linux
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb *yt-dlp_macos
CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC  ./yt-dlp.exe
";
        assert_eq!(
            parse_sha256_sums(sums, "yt-dlp_macos").as_deref(),
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        );
        assert_eq!(
            parse_sha256_sums(sums, "yt-dlp.exe").as_deref(),
            Some("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc")
        );
        assert_eq!(parse_sha256_sums(sums, "missing"), None);
    }

    #[test]
    fn verifies_file_sha256_and_detects_corruption() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("bin");
        fs::write(&path, b"hello yt-dlp").unwrap();

        let digest = compute_file_sha256(&path).unwrap();
        verify_file_sha256(&path, &digest.to_uppercase()).unwrap();

        let err = verify_file_sha256(
            &path,
            "0000000000000000000000000000000000000000000000000000000000000000",
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::SidecarCorrupt(_)));
    }

    #[test]
    fn compares_yt_dlp_versions_numerically() {
        assert_eq!(
            compare_yt_dlp_versions("2026.12.10", "2026.12.02"),
            Ordering::Greater
        );
        assert_eq!(
            compare_yt_dlp_versions("2026.12.10", "2026.12.10"),
            Ordering::Equal
        );
        assert_eq!(
            compare_yt_dlp_versions("2026.02.10", "2026.12.01"),
            Ordering::Less
        );
        assert_eq!(
            compare_yt_dlp_versions("2026.12.10.232815", "2026.12.10"),
            Ordering::Greater
        );
    }
}
