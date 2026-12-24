use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use regex::Regex;

use crate::engine::args::{FILE_SENTINEL, ITEM_SENTINEL, POST_SENTINEL, PROG_SENTINEL};
use crate::models::{DownloadTarget, YouTubeMode};

pub const MIN_PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(100);

fn ansi_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\x1b\[[0-?]*[ -/]*[@-~]").expect("valid ANSI regex"))
}

fn percent_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"([0-9]+(?:\.[0-9]+)?)\s*%").expect("valid percent regex"))
}

/// Remove ANSI escape sequences defensively from stdout/stderr lines.
pub fn strip_ansi(input: &str) -> String {
    ansi_regex().replace_all(input, "").into_owned()
}

pub fn parse_percent(raw: &str) -> Option<f32> {
    let captures = percent_regex().captures(raw)?;
    let value = captures.get(1)?.as_str().parse::<f32>().ok()?;
    Some(value.clamp(0.0, 100.0))
}

fn clean_field(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("na")
        || trimmed.eq_ignore_ascii_case("n/a")
        || trimmed.eq_ignore_ascii_case("none")
        || trimmed.eq_ignore_ascii_case("unknown")
    {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn parse_u32_field(raw: &str) -> Option<u32> {
    clean_field(raw)?.parse::<u32>().ok()
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProgressUpdate {
    pub status: String,
    pub percent: Option<f32>,
    pub total: Option<String>,
    pub speed: Option<String>,
    pub eta: Option<String>,
    pub playlist_index: Option<u32>,
    pub playlist_count: Option<u32>,
}

impl ProgressUpdate {
    pub fn format_downloading_message(&self) -> String {
        let pct = self
            .percent
            .map(|p| format!("{p:.1}%"))
            .unwrap_or_else(|| "N/A".to_string());
        let total = self.total.as_deref().unwrap_or("N/A");
        let speed = self.speed.as_deref().unwrap_or("N/A");
        format!("Downloading: {pct} of {total} at {speed}")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParsedStdoutLine {
    ItemStart {
        index: Option<u32>,
        count: Option<u32>,
        streams: usize,
        title: Option<String>,
    },
    Progress(ProgressUpdate),
    PostProcess {
        status: String,
        postprocessor: Option<String>,
    },
    FileReady(PathBuf),
    Log(String),
    Empty,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParsedStderrLine {
    Warning(String),
    Error { formatted: String, raw: String },
    Log(String),
    Empty,
}

pub fn format_processing_message(
    target: DownloadTarget,
    youtube_mode: YouTubeMode,
) -> &'static str {
    match target {
        DownloadTarget::YouTube => match youtube_mode {
            YouTubeMode::AudioMp3 => "Done downloading, now converting audio...",
            YouTubeMode::Video => "Done downloading, now merging video/audio...",
        },
        DownloadTarget::Instagram => "Done downloading, now processing...",
    }
}

pub fn parse_stdout_line(raw_line: &str) -> ParsedStdoutLine {
    let cleaned = strip_ansi(raw_line);
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return ParsedStdoutLine::Empty;
    }

    if let Some(rest) = trimmed.strip_prefix(ITEM_SENTINEL) {
        // JSON escaping keeps tabs and newlines in a title inside one field.
        let mut fields = rest.splitn(4, '\t');
        let index = fields.next().and_then(parse_u32_field).filter(|i| *i > 0);
        let count = fields.next().and_then(parse_u32_field).filter(|n| *n > 0);
        let streams = fields
            .next()
            .and_then(|s| serde_json::from_str::<Vec<serde::de::IgnoredAny>>(s).ok())
            .map_or(1, |formats| formats.len().max(1));
        let title = fields
            .next()
            .and_then(|s| serde_json::from_str::<String>(s).ok())
            .map(|s| {
                strip_ansi(&s)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .filter(|s| !s.is_empty());
        return ParsedStdoutLine::ItemStart {
            index,
            count,
            streams,
            title,
        };
    }

    if let Some(rest) = trimmed.strip_prefix(PROG_SENTINEL) {
        let parts: Vec<&str> = rest.split('\t').collect();
        let status = parts
            .first()
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let percent = parts.get(1).and_then(|s| parse_percent(s));
        let total = parts
            .get(2)
            .and_then(|s| clean_field(s))
            .or_else(|| parts.get(3).and_then(|s| clean_field(s)));
        let speed = parts.get(4).and_then(|s| clean_field(s));
        let eta = parts.get(5).and_then(|s| clean_field(s));
        let playlist_index = parts.get(6).and_then(|s| parse_u32_field(s));
        let playlist_count = parts.get(7).and_then(|s| parse_u32_field(s));

        return ParsedStdoutLine::Progress(ProgressUpdate {
            status,
            percent,
            total,
            speed,
            eta,
            playlist_index,
            playlist_count,
        });
    }

    if let Some(rest) = trimmed.strip_prefix(POST_SENTINEL) {
        let mut parts = rest.split('\t');
        let status = parts
            .next()
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let postprocessor = parts.next().and_then(clean_field);
        return ParsedStdoutLine::PostProcess {
            status,
            postprocessor,
        };
    }

    if let Some(rest) = trimmed.strip_prefix(FILE_SENTINEL) {
        let path_str = rest.trim();
        if !path_str.is_empty() {
            return ParsedStdoutLine::FileReady(PathBuf::from(path_str));
        }
    }

    ParsedStdoutLine::Log(trimmed.to_string())
}

pub fn parse_stderr_line(raw_line: &str) -> ParsedStderrLine {
    let cleaned = strip_ansi(raw_line);
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return ParsedStderrLine::Empty;
    }

    if let Some(rest) = trimmed.strip_prefix("WARNING:") {
        let msg = rest.trim();
        return ParsedStderrLine::Warning(format!("yt-dlp warning: {msg}"));
    }

    if let Some(rest) = trimmed.strip_prefix("ERROR:") {
        let msg = rest.trim();
        return ParsedStderrLine::Error {
            formatted: format!("yt-dlp error: {msg}"),
            raw: trimmed.to_string(),
        };
    }

    ParsedStderrLine::Log(trimmed.to_string())
}

/// yt-dlp reports a separate 0–100% and "finished" for each selected stream.
#[derive(Default)]
pub(super) struct StreamProgress {
    total: usize,
    finished: usize,
}

impl StreamProgress {
    pub(super) fn new(total: usize) -> Self {
        Self { total, finished: 0 }
    }

    pub(super) fn apply(&mut self, update: &mut ProgressUpdate) {
        if self.total <= 1 {
            return;
        }
        if update.status == "finished" {
            self.finished += 1;
            if self.finished < self.total {
                update.status = "downloading".into();
                update.percent = Some(100.0 * self.finished as f32 / self.total as f32);
            }
        } else if update.status == "downloading" {
            update.percent = update
                .percent
                .map(|pct| (100.0 * self.finished as f32 + pct) / self.total as f32);
        }
    }
}

/// Enforces `<= 10 Hz` progress event emission while allowing phase transitions immediately.
pub struct ProgressThrottler {
    min_interval: Duration,
    last_emit: Option<Instant>,
}

impl Default for ProgressThrottler {
    fn default() -> Self {
        Self::new(MIN_PROGRESS_EMIT_INTERVAL)
    }
}

impl ProgressThrottler {
    pub fn new(min_interval: Duration) -> Self {
        Self {
            min_interval,
            last_emit: None,
        }
    }

    pub fn should_emit(&mut self, now: Instant) -> bool {
        match self.last_emit {
            None => {
                self.last_emit = Some(now);
                true
            }
            Some(prev) if now.duration_since(prev) >= self.min_interval => {
                self.last_emit = Some(now);
                true
            }
            Some(_) => false,
        }
    }

    pub fn reset(&mut self) {
        self.last_emit = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_ansi_escape_sequences() {
        let raw = "\x1b[0;31mERROR:\x1b[0m video unavailable";
        assert_eq!(strip_ansi(raw), "ERROR: video unavailable");
    }

    #[test]
    fn parses_progress_postprocess_and_file_sentinels() {
        let prog =
            parse_stdout_line("__UD_PROG__downloading\t 50.5%\t10.2MiB\tNA\t2.4MiB/s\t00:04\t2\t5");
        assert_eq!(
            prog,
            ParsedStdoutLine::Progress(ProgressUpdate {
                status: "downloading".into(),
                percent: Some(50.5),
                total: Some("10.2MiB".into()),
                speed: Some("2.4MiB/s".into()),
                eta: Some("00:04".into()),
                playlist_index: Some(2),
                playlist_count: Some(5),
            })
        );

        let est =
            parse_stdout_line("__UD_PROG__downloading\t12%\tNA\t~42MiB\t1MiB/s\t00:30\tNA\tNA");
        if let ParsedStdoutLine::Progress(p) = est {
            assert_eq!(p.total.as_deref(), Some("~42MiB"));
            assert_eq!(p.playlist_index, None);
            assert_eq!(p.playlist_count, None);
        } else {
            panic!("expected progress");
        }

        let post = parse_stdout_line("__UD_POST__started\tFFmpegExtractAudio");
        assert_eq!(
            post,
            ParsedStdoutLine::PostProcess {
                status: "started".into(),
                postprocessor: Some("FFmpegExtractAudio".into()),
            }
        );

        let file = parse_stdout_line("__UD_FILE__/tmp/stage/0001__abc__Title.mp4");
        assert_eq!(
            file,
            ParsedStdoutLine::FileReady(PathBuf::from("/tmp/stage/0001__abc__Title.mp4"))
        );
    }

    #[test]
    fn parses_stderr_warnings_and_errors_with_ansi() {
        assert_eq!(
            parse_stderr_line("\x1b[0;33mWARNING:\x1b[0m n challenge solving failed"),
            ParsedStderrLine::Warning("yt-dlp warning: n challenge solving failed".into())
        );
        assert_eq!(
            parse_stderr_line("\x1b[0;31mERROR:\x1b[0m unavailable"),
            ParsedStderrLine::Error {
                formatted: "yt-dlp error: unavailable".into(),
                raw: "ERROR: unavailable".into(),
            }
        );
    }

    #[test]
    fn throttler_enforces_10hz_limit() {
        let mut throttler = ProgressThrottler::default();
        let t0 = Instant::now();
        assert!(throttler.should_emit(t0));
        assert!(!throttler.should_emit(t0 + Duration::from_millis(50)));
        assert!(throttler.should_emit(t0 + Duration::from_millis(100)));
    }
}
