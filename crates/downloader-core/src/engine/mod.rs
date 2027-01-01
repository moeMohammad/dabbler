pub mod args;
pub mod hints;
mod plugins;
pub mod process;
pub mod progress;
pub mod staging;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::{mpsc, watch};

use crate::config::{ensure_dir_writable, AppPaths};
use crate::cookies::discovery::check_macos_firefox;
use crate::engine::args::{build_yt_dlp_args, is_instagram_saved};
use crate::engine::hints::derive_error_hint;
use crate::engine::process::ManagedProcess;
use crate::engine::progress::{
    format_processing_message, parse_stderr_line, parse_stdout_line, ParsedStderrLine,
    ParsedStdoutLine, ProgressThrottler, ProgressUpdate, StreamProgress,
};
use crate::engine::staging::{commit_staged_file, OutputDirCommitLocks, StagingGuard};
use crate::error::CoreError;
use crate::models::{BrowserKind, CookieSource, DownloadRequest, JobState};
use crate::sidecars::SidecarManager;

pub struct ExecutionContext {
    pub job_id: String,
    pub request: DownloadRequest,
    pub output_dir: PathBuf,
    pub cookie_source: Option<CookieSource>,
}

pub trait EngineCallbacks: Send + Sync {
    fn on_log(&self, line: String);
    fn on_item_start(&self, _title: Option<String>, _index: Option<u32>, _count: Option<u32>) {}
    fn on_state_change(&self, state: JobState, status_message: String);
    fn on_progress(&self, update: ProgressUpdate, status_message: String);
    fn on_file_committed(&self, final_path: PathBuf, title_hint: String);
}

#[derive(Debug)]
pub enum DownloadOutcome {
    Completed {
        primary_title: Option<String>,
        status_message: String,
    },
    Failed {
        error: String,
        hint: Option<String>,
        primary_title: Option<String>,
    },
    Cancelled {
        primary_title: Option<String>,
    },
}

enum StreamLine {
    Stdout(String),
    Stderr(String),
}

pub struct DownloadEngine {
    sidecars: Arc<SidecarManager>,
    commit_locks: OutputDirCommitLocks,
    fallback_staging_root: PathBuf,
    home_dir: PathBuf,
}

impl DownloadEngine {
    pub fn new(sidecars: Arc<SidecarManager>, paths: &AppPaths) -> Self {
        Self {
            sidecars,
            commit_locks: OutputDirCommitLocks::default(),
            fallback_staging_root: paths.fallback_staging_root(),
            home_dir: paths.home_dir.clone(),
        }
    }

    pub async fn execute(
        &self,
        ctx: ExecutionContext,
        callbacks: &dyn EngineCallbacks,
        mut cancel_rx: watch::Receiver<bool>,
    ) -> DownloadOutcome {
        let mut primary_title: Option<String> = None;

        if *cancel_rx.borrow() {
            return DownloadOutcome::Cancelled { primary_title };
        }

        let macos_firefox = cfg!(target_os = "macos")
            && ctx.cookie_source.as_ref().and_then(CookieSource::browser)
                == Some(BrowserKind::Firefox);
        if macos_firefox {
            if let Err(err) = check_macos_firefox(&self.home_dir) {
                let hint = hints::firefox_hint(err.kind()).into();
                return failed(
                    callbacks,
                    hints::FIREFOX_UNAVAILABLE.into(),
                    Some(hint),
                    primary_title,
                );
            }
        }

        let tools = match self.sidecars.resolve_for_download() {
            Ok(t) => t,
            Err(err) => {
                let msg = err.to_string();
                let hint = derive_error_hint(&msg, ctx.request.target, ctx.cookie_source.as_ref());
                return failed(callbacks, msg, hint, primary_title);
            }
        };

        if let Err(err) = ensure_dir_writable(&ctx.output_dir) {
            return failed(callbacks, err.to_string(), None, primary_title);
        }

        // Startup logs matching legacy parity (never log raw cookie values!).
        callbacks.on_log(format!("Starting {} download", ctx.request.target.as_str()));
        callbacks.on_log(format!("URL: {}", ctx.request.url));
        callbacks.on_log(format!("Output: {}", ctx.output_dir.display()));
        match &ctx.cookie_source {
            Some(CookieSource::Browser { browser, profile }) => {
                callbacks.on_log(format!("Using browser cookies from: {}", browser.as_str()));
                if let Some(profile_path) = profile {
                    callbacks.on_log(format!(
                        "Resolved browser profile path: {}",
                        profile_path.display()
                    ));
                }
            }
            Some(CookieSource::CookieFile { path }) => {
                callbacks.on_log(format!("Using cookie file: {}", path.display()));
            }
            None => {}
        }

        let staging_guard =
            match StagingGuard::create(&ctx.output_dir, &self.fallback_staging_root, &ctx.job_id) {
                Ok(guard) => guard,
                Err(err) => {
                    return failed(callbacks, err.to_string(), None, primary_title);
                }
            };

        if *cancel_rx.borrow() {
            return DownloadOutcome::Cancelled { primary_title };
        }

        if is_instagram_saved(&ctx.request.url) {
            if let Err(err) = plugins::write_plugins(staging_guard.path(), &ctx.output_dir) {
                let msg = format!("Could not prepare the saved collection download: {err}");
                return failed(callbacks, msg, None, primary_title);
            }
        }

        let args = build_yt_dlp_args(
            &ctx.request,
            ctx.cookie_source.as_ref(),
            staging_guard.path(),
            &tools.ffmpeg_dir,
            tools.deno.as_deref(),
        );

        let mut process =
            match ManagedProcess::spawn(&tools.yt_dlp, &args, Some(staging_guard.path())) {
                Ok(p) => p,
                Err(err) => {
                    self.sidecars.invalidate_cached_probe(&tools.yt_dlp);
                    let msg = format!("Failed to spawn {}: {err}", tools.yt_dlp.display());
                    return failed(callbacks, msg, None, primary_title);
                }
            };

        let (line_tx, mut line_rx) = mpsc::unbounded_channel::<StreamLine>();

        let stdout_task = process
            .take_stdout()
            .map(|stdout| tokio::spawn(forward_lines(stdout, StreamLine::Stdout, line_tx.clone())));
        let stderr_task = process
            .take_stderr()
            .map(|stderr| tokio::spawn(forward_lines(stderr, StreamLine::Stderr, line_tx.clone())));

        // Drop original sender so `line_rx.recv()` completes once both pipes close.
        drop(line_tx);

        let dir_lock = self.commit_locks.lock_for(&ctx.output_dir);
        let mut taken_stems: HashSet<String> = HashSet::new();
        let mut throttler = ProgressThrottler::default();
        let mut streams = StreamProgress::default();
        let mut current_phase = JobState::Preparing;
        let mut last_error_line: Option<String> = None;
        let mut js_challenge_failed = false;
        let mut commit_error: Option<CoreError> = None;
        let mut cancelled = false;
        let mut saved: u32 = 0;
        let mut skipped: u32 = 0;

        loop {
            tokio::select! {
                biased;
                _ = wait_for_cancel(&mut cancel_rx) => {
                    cancelled = true;
                    process.terminate_tree().await;
                    break;
                }
                maybe_line = line_rx.recv() => {
                    let Some(stream_line) = maybe_line else {
                        break;
                    };

                    match stream_line {
                        StreamLine::Stdout(raw_line) => {
                            match parse_stdout_line(&raw_line) {
                                ParsedStdoutLine::ItemStart { index, count, streams: total, title } => {
                                    streams = StreamProgress::new(total);
                                    current_phase = JobState::Preparing;
                                    throttler.reset();
                                    callbacks.on_item_start(title, index, count);
                                }
                                ParsedStdoutLine::Progress(mut update) => {
                                    streams.apply(&mut update);
                                    if update.status == "finished" {
                                        let msg = format_processing_message(
                                            ctx.request.target,
                                            ctx.request.youtube_mode,
                                        );
                                        current_phase = JobState::Processing;
                                        throttler.reset();
                                        callbacks.on_state_change(JobState::Processing, msg.to_string());
                                        callbacks.on_log(msg.to_string());
                                    } else if update.status == "downloading" {
                                        if current_phase != JobState::Downloading {
                                            current_phase = JobState::Downloading;
                                            throttler.reset();
                                        }
                                        if throttler.should_emit(Instant::now()) {
                                            let msg = update.format_downloading_message();
                                            callbacks.on_progress(update, msg);
                                        }
                                    }
                                }
                                ParsedStdoutLine::FileReady(raw_path) => {
                                    let staged_path = if raw_path.is_relative() {
                                        staging_guard.path().join(raw_path)
                                    } else {
                                        raw_path
                                    };
                                    match commit_staged_file(
                                        &staged_path,
                                        &ctx.output_dir,
                                        &mut taken_stems,
                                        &dir_lock,
                                    ) {
                                        Ok(committed) => {
                                            if committed.renamed {
                                                callbacks.on_log(format!(
                                                    "A file named \"{}\" already exists; saving as \"{}\" instead.",
                                                    committed.desired_stem, committed.final_stem
                                                ));
                                            }
                                            saved += 1;
                                            if primary_title.is_none() {
                                                primary_title = Some(committed.desired_stem.clone());
                                            }
                                            callbacks.on_file_committed(
                                                committed.final_path,
                                                committed.desired_stem,
                                            );
                                        }
                                        Err(err) => {
                                            callbacks.on_log(format!("File commit failed: {err}"));
                                            commit_error = Some(err);
                                        }
                                    }
                                }
                                ParsedStdoutLine::Skipped(count) => skipped = count,
                                ParsedStdoutLine::Log(line) => {
                                    callbacks.on_log(line);
                                }
                                ParsedStdoutLine::Empty => {}
                            }
                        }
                        StreamLine::Stderr(raw_line) => {
                            match parse_stderr_line(&raw_line) {
                                ParsedStderrLine::Warning(line) => {
                                    js_challenge_failed |= hints::is_js_challenge_warning(&line);
                                    callbacks.on_log(line);
                                }
                                ParsedStderrLine::Error { formatted, raw } => {
                                    if macos_firefox && hints::is_firefox_database_error(&raw) {
                                        // Access may change between the check and the sidecar read.
                                        last_error_line = Some(hints::FIREFOX_UNAVAILABLE.into());
                                        callbacks.on_log(hints::FIREFOX_UNAVAILABLE.into());
                                    } else {
                                        last_error_line = Some(raw);
                                        callbacks.on_log(formatted);
                                    }
                                }
                                ParsedStderrLine::Log(line) => {
                                    callbacks.on_log(line);
                                }
                                ParsedStderrLine::Empty => {}
                            }
                        }
                    }
                }
            }
        }

        if cancelled {
            for handle in [stdout_task, stderr_task].into_iter().flatten() {
                handle.abort();
            }
        }

        if cancelled || *cancel_rx.borrow() {
            callbacks.on_log("Download cancelled.".to_string());
            return DownloadOutcome::Cancelled { primary_title };
        }

        let exit_status = match process.wait().await {
            Ok(s) => s,
            Err(err) => {
                return failed(callbacks, err.to_string(), None, primary_title);
            }
        };

        if let Some(err) = commit_error {
            return failed(callbacks, err.to_string(), None, primary_title);
        }

        if !exit_status.success() {
            let code_desc = exit_status
                .code()
                .map(|c| format!("yt-dlp exited with status {c}"))
                .unwrap_or_else(|| "yt-dlp terminated unexpectedly".to_string());
            let error = last_error_line.unwrap_or(code_desc);
            let hint = if macos_firefox && error == hints::FIREFOX_UNAVAILABLE {
                Some(hints::firefox_hint(std::io::ErrorKind::Other).into())
            } else {
                derive_error_hint(&error, ctx.request.target, ctx.cookie_source.as_ref())
                    .or_else(|| hints::js_challenge_hint(&error, js_challenge_failed))
            };
            return failed(callbacks, error, hint, primary_title);
        }

        // yt-dlp also exits 0 for an empty playlist or search page.
        if saved == 0 && skipped == 0 {
            let error = "No downloadable media was found at this link.".to_string();
            return failed(callbacks, error, None, primary_title);
        }

        let status_message = completed_message(saved, skipped);
        callbacks.on_log(status_message.clone());
        DownloadOutcome::Completed {
            primary_title,
            status_message,
        }
    }
}

fn completed_message(saved: u32, skipped: u32) -> String {
    match (saved, skipped) {
        (_, 0) => "Download completed successfully.".to_string(),
        (0, _) => format!("Nothing new. Already in this folder: {skipped}."),
        _ => format!("New files: {saved}. Already in this folder: {skipped}."),
    }
}

fn failed(
    callbacks: &dyn EngineCallbacks,
    error: String,
    hint: Option<String>,
    primary_title: Option<String>,
) -> DownloadOutcome {
    callbacks.on_log(format!("Download failed: {error}"));
    DownloadOutcome::Failed {
        error,
        hint,
        primary_title,
    }
}

/// Bytes that are not valid UTF-8 are replaced, so one odd line can't end the stream early.
async fn forward_lines(
    pipe: impl AsyncRead + Unpin,
    wrap: fn(String) -> StreamLine,
    line_tx: mpsc::UnboundedSender<StreamLine>,
) {
    let mut reader = BufReader::new(pipe);
    let mut line = Vec::new();
    while reader
        .read_until(b'\n', &mut line)
        .await
        .is_ok_and(|len| len > 0)
    {
        let text = String::from_utf8_lossy(&line).into_owned();
        if line_tx.send(wrap(text)).is_err() {
            break;
        }
        line.clear();
    }
}

async fn wait_for_cancel(cancel_rx: &mut watch::Receiver<bool>) {
    if cancel_rx.wait_for(|cancelled| *cancelled).await.is_err() {
        // Sender dropped without cancelling — park indefinitely so other select branches finish.
        std::future::pending::<()>().await;
    }
}
