pub mod args;
pub mod hints;
pub mod process;
pub mod progress;
pub mod staging;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::{mpsc, watch};

use crate::config::ensure_dir_writable;
use crate::engine::args::build_yt_dlp_args;
use crate::engine::hints::derive_error_hint;
use crate::engine::process::ManagedProcess;
use crate::engine::progress::{
    format_processing_message, parse_stderr_line, parse_stdout_line, ParsedStderrLine,
    ParsedStdoutLine, ProgressThrottler, ProgressUpdate,
};
use crate::engine::staging::{commit_staged_file, OutputDirCommitLocks, StagingGuard};
use crate::error::CoreError;
use crate::models::{CookieSource, DownloadRequest, JobState};
use crate::sidecars::SidecarManager;

pub struct ExecutionContext {
    pub job_id: String,
    pub request: DownloadRequest,
    pub output_dir: PathBuf,
    pub cookie_source: Option<CookieSource>,
}

pub trait EngineCallbacks: Send + Sync {
    fn on_log(&self, line: String);
    fn on_state_change(&self, state: JobState, status_message: String);
    fn on_progress(&self, update: ProgressUpdate, status_message: String);
    fn on_file_committed(&self, final_path: PathBuf, title_hint: String);
}

#[derive(Debug)]
pub enum DownloadOutcome {
    Completed {
        output_files: Vec<String>,
        primary_title: Option<String>,
    },
    Failed {
        error: String,
        hint: Option<String>,
        output_files: Vec<String>,
        primary_title: Option<String>,
    },
    Cancelled {
        output_files: Vec<String>,
        primary_title: Option<String>,
    },
}

enum StreamLine {
    Stdout(String),
    Stderr(String),
}

pub struct DownloadEngine {
    sidecars: Arc<SidecarManager>,
    commit_locks: Arc<OutputDirCommitLocks>,
    fallback_staging_root: PathBuf,
}

impl DownloadEngine {
    pub fn new(
        sidecars: Arc<SidecarManager>,
        commit_locks: Arc<OutputDirCommitLocks>,
        fallback_staging_root: PathBuf,
    ) -> Self {
        Self {
            sidecars,
            commit_locks,
            fallback_staging_root,
        }
    }

    pub async fn execute(
        &self,
        ctx: ExecutionContext,
        callbacks: &dyn EngineCallbacks,
        mut cancel_rx: watch::Receiver<bool>,
    ) -> DownloadOutcome {
        let mut output_files: Vec<String> = Vec::new();
        let mut primary_title: Option<String> = None;

        if *cancel_rx.borrow() {
            return DownloadOutcome::Cancelled {
                output_files,
                primary_title,
            };
        }

        callbacks.on_state_change(
            JobState::Preparing,
            format!("Preparing {} download...", ctx.request.target.as_str()),
        );

        let tools = match self.sidecars.resolve_for_download(ctx.request.target) {
            Ok(t) => t,
            Err(err) => {
                let msg = err.to_string();
                let hint = derive_error_hint(&msg, ctx.request.target, ctx.cookie_source.as_ref());
                callbacks.on_log(format!("Download failed: {msg}"));
                return DownloadOutcome::Failed {
                    error: msg,
                    hint,
                    output_files,
                    primary_title,
                };
            }
        };

        if let Err(err) = ensure_dir_writable(&ctx.output_dir) {
            let msg = err.to_string();
            callbacks.on_log(format!("Download failed: {msg}"));
            return DownloadOutcome::Failed {
                error: msg,
                hint: None,
                output_files,
                primary_title,
            };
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
                    let msg = err.to_string();
                    callbacks.on_log(format!("Download failed: {msg}"));
                    return DownloadOutcome::Failed {
                        error: msg,
                        hint: None,
                        output_files,
                        primary_title,
                    };
                }
            };

        if *cancel_rx.borrow() {
            return DownloadOutcome::Cancelled {
                output_files,
                primary_title,
            };
        }

        let args = build_yt_dlp_args(
            &ctx.request,
            ctx.cookie_source.as_ref(),
            staging_guard.path(),
            &tools.ffmpeg_dir,
            tools.deno.as_deref(),
        );

        let mut process = match ManagedProcess::spawn(&tools.yt_dlp, &args, staging_guard.path()) {
            Ok(p) => p,
            Err(err) => {
                self.sidecars.invalidate_cached_probe(&tools.yt_dlp);
                let msg = err.to_string();
                callbacks.on_log(format!("Download failed: {msg}"));
                return DownloadOutcome::Failed {
                    error: msg,
                    hint: None,
                    output_files,
                    primary_title,
                };
            }
        };

        let (line_tx, mut line_rx) = mpsc::unbounded_channel::<StreamLine>();

        let stdout_task = process.take_stdout().map(|stdout| {
            let tx = line_tx.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if tx.send(StreamLine::Stdout(line)).is_err() {
                        break;
                    }
                }
            })
        });

        let stderr_task = process.take_stderr().map(|stderr| {
            let tx = line_tx.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if tx.send(StreamLine::Stderr(line)).is_err() {
                        break;
                    }
                }
            })
        });

        // Drop original sender so `line_rx.recv()` completes once both pipes close.
        drop(line_tx);

        let dir_lock = self.commit_locks.lock_for(&ctx.output_dir);
        let mut taken_stems: HashSet<String> = HashSet::new();
        let mut throttler = ProgressThrottler::default();
        let mut current_phase = JobState::Preparing;
        let mut last_error_line: Option<String> = None;
        let mut commit_error: Option<CoreError> = None;
        let mut cancelled = false;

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
                                ParsedStdoutLine::Progress(update) => {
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
                                        let entering_downloading = current_phase != JobState::Downloading;
                                        let now = Instant::now();
                                        if entering_downloading {
                                            current_phase = JobState::Downloading;
                                            // Reset & stamp throttler so phase transition emits immediately.
                                            throttler.reset();
                                            let _ = throttler.should_emit(now);
                                            let msg = update.format_downloading_message();
                                            callbacks.on_progress(update, msg);
                                        } else if throttler.should_emit(now) {
                                            let msg = update.format_downloading_message();
                                            callbacks.on_progress(update, msg);
                                        }
                                    } else if !update.status.is_empty() {
                                        let msg = format!("Status: {}", update.status);
                                        callbacks.on_log(msg);
                                    }
                                }
                                ParsedStdoutLine::PostProcess { .. } => {
                                    if current_phase != JobState::Processing {
                                        let msg = format_processing_message(
                                            ctx.request.target,
                                            ctx.request.youtube_mode,
                                        );
                                        current_phase = JobState::Processing;
                                        throttler.reset();
                                        callbacks.on_state_change(JobState::Processing, msg.to_string());
                                        callbacks.on_log(msg.to_string());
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
                                            if primary_title.is_none() {
                                                primary_title = Some(committed.desired_stem.clone());
                                            }
                                            let final_str = committed
                                                .final_path
                                                .to_string_lossy()
                                                .into_owned();
                                            output_files.push(final_str);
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
                                ParsedStdoutLine::Log(line) => {
                                    callbacks.on_log(line);
                                }
                                ParsedStdoutLine::Empty => {}
                            }
                        }
                        StreamLine::Stderr(raw_line) => {
                            match parse_stderr_line(&raw_line) {
                                ParsedStderrLine::Warning(line) => {
                                    callbacks.on_log(line);
                                }
                                ParsedStderrLine::Error { formatted, raw } => {
                                    last_error_line = Some(raw);
                                    callbacks.on_log(formatted);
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

        if let Some(handle) = stdout_task {
            if cancelled {
                handle.abort();
            } else {
                let _ = handle.await;
            }
        }
        if let Some(handle) = stderr_task {
            if cancelled {
                handle.abort();
            } else {
                let _ = handle.await;
            }
        }

        if cancelled || *cancel_rx.borrow() {
            callbacks.on_log("Download cancelled.".to_string());
            return DownloadOutcome::Cancelled {
                output_files,
                primary_title,
            };
        }

        let exit_status = match process.wait().await {
            Ok(s) => s,
            Err(err) => {
                let msg = err.to_string();
                callbacks.on_log(format!("Download failed: {msg}"));
                return DownloadOutcome::Failed {
                    error: msg,
                    hint: None,
                    output_files,
                    primary_title,
                };
            }
        };

        if let Some(err) = commit_error {
            let msg = err.to_string();
            callbacks.on_log(format!("Download failed: {msg}"));
            return DownloadOutcome::Failed {
                error: msg,
                hint: None,
                output_files,
                primary_title,
            };
        }

        if !exit_status.success() {
            let code_desc = exit_status
                .code()
                .map(|c| format!("yt-dlp exited with status {c}"))
                .unwrap_or_else(|| "yt-dlp terminated unexpectedly".to_string());
            let error = last_error_line.unwrap_or(code_desc);
            let hint = derive_error_hint(&error, ctx.request.target, ctx.cookie_source.as_ref());
            callbacks.on_log(format!("Download failed: {error}"));
            return DownloadOutcome::Failed {
                error,
                hint,
                output_files,
                primary_title,
            };
        }

        callbacks.on_log("Download completed successfully.".to_string());
        DownloadOutcome::Completed {
            output_files,
            primary_title,
        }
    }
}

async fn wait_for_cancel(cancel_rx: &mut watch::Receiver<bool>) {
    if *cancel_rx.borrow() {
        return;
    }
    while cancel_rx.changed().await.is_ok() {
        if *cancel_rx.borrow() {
            return;
        }
    }
    // Sender dropped without cancelling — park indefinitely so other select branches finish.
    std::future::pending::<()>().await;
}
