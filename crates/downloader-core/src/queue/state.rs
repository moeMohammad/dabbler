use std::collections::VecDeque;
use std::path::PathBuf;

use tokio::sync::watch;

use crate::engine::progress::strip_ansi;
use crate::models::{
    now_epoch_ms, CookieSource, DownloadRequest, HistoryEntry, JobSnapshot, JobState,
    MAX_LOG_LINES_PER_JOB,
};

/// Bounded ring buffer retaining at most `MAX_LOG_LINES_PER_JOB` (2,000) ANSI-stripped lines.
#[derive(Clone, Debug)]
pub struct LogRingBuffer {
    lines: VecDeque<String>,
    capacity: usize,
}

impl Default for LogRingBuffer {
    fn default() -> Self {
        Self::with_capacity(MAX_LOG_LINES_PER_JOB)
    }
}

impl LogRingBuffer {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            lines: VecDeque::with_capacity(capacity.min(256)),
            capacity: capacity.max(1),
        }
    }

    pub fn push(&mut self, raw_line: &str) -> String {
        let clean = strip_ansi(raw_line);
        if self.lines.len() >= self.capacity {
            self.lines.pop_front();
        }
        self.lines.push_back(clean.clone());
        clean
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn to_vec(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

pub struct JobRecord {
    pub id: String,
    pub request: DownloadRequest,
    pub output_dir: PathBuf,
    pub cookie_source: Option<CookieSource>,
    pub used_cookies: bool,
    pub title: Option<String>,
    pub format_summary: String,
    pub output_files: Vec<String>,
    pub state: JobState,
    pub status_message: String,
    pub percent: Option<f32>,
    pub total_size: Option<String>,
    pub speed: Option<String>,
    pub eta: Option<String>,
    pub playlist_index: Option<u32>,
    pub playlist_count: Option<u32>,
    pub error: Option<String>,
    pub error_hint: Option<String>,
    pub logs: LogRingBuffer,
    pub created_at_ms: i64,
    pub cancel_tx: Option<watch::Sender<bool>>,
}

impl JobRecord {
    pub fn new(
        id: String,
        request: DownloadRequest,
        output_dir: PathBuf,
        cookie_source: Option<CookieSource>,
    ) -> Self {
        let format_summary = request.format_summary();
        let used_cookies = cookie_source.is_some();
        Self {
            id,
            request,
            output_dir,
            cookie_source,
            used_cookies,
            title: None,
            format_summary,
            output_files: Vec::new(),
            state: JobState::Queued,
            status_message: "Queued".to_string(),
            percent: None,
            total_size: None,
            speed: None,
            eta: None,
            playlist_index: None,
            playlist_count: None,
            error: None,
            error_hint: None,
            logs: LogRingBuffer::default(),
            created_at_ms: now_epoch_ms(),
            cancel_tx: None,
        }
    }

    pub fn reset_for_retry(&mut self, output_dir: PathBuf, cookie_source: Option<CookieSource>) {
        self.output_dir = output_dir;
        self.used_cookies = cookie_source.is_some();
        self.cookie_source = cookie_source;
        self.title = None;
        self.output_files.clear();
        self.state = JobState::Queued;
        self.status_message = "Queued".to_string();
        self.percent = None;
        self.total_size = None;
        self.speed = None;
        self.eta = None;
        self.playlist_index = None;
        self.playlist_count = None;
        self.error = None;
        self.error_hint = None;
        self.logs.clear();
        self.created_at_ms = now_epoch_ms();
        self.cancel_tx = None;
    }

    pub fn snapshot(&self) -> JobSnapshot {
        JobSnapshot {
            id: self.id.clone(),
            target: self.request.target,
            url: self.request.url.clone(),
            title: self.title.clone(),
            format_summary: self.format_summary.clone(),
            output_dir: self.output_dir.to_string_lossy().into_owned(),
            output_files: self.output_files.clone(),
            state: self.state,
            status_message: self.status_message.clone(),
            percent: self.percent,
            total_size: self.total_size.clone(),
            speed: self.speed.clone(),
            eta: self.eta.clone(),
            playlist_index: self.playlist_index,
            playlist_count: self.playlist_count,
            error: self.error.clone(),
            error_hint: self.error_hint.clone(),
            logs: self.logs.to_vec(),
            created_at_ms: self.created_at_ms,
        }
    }

    pub fn to_history_entry(&self) -> HistoryEntry {
        HistoryEntry {
            id: self.id.clone(),
            target: self.request.target,
            url: self.request.url.clone(),
            title: self.title.clone(),
            format_summary: self.format_summary.clone(),
            output_dir: self.output_dir.to_string_lossy().into_owned(),
            output_files: self.output_files.clone(),
            state: self.state,
            error_message: self.error.clone(),
            used_cookies: self.used_cookies,
            created_at_ms: self.created_at_ms,
            finished_at_ms: now_epoch_ms(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_caps_at_capacity_and_strips_ansi() {
        let mut buf = LogRingBuffer::with_capacity(3);
        buf.push("\x1b[31mline 1\x1b[0m");
        buf.push("line 2");
        buf.push("line 3");
        buf.push("line 4");

        assert_eq!(buf.len(), 3);
        assert_eq!(buf.to_vec(), vec!["line 2", "line 3", "line 4"]);
    }
}
