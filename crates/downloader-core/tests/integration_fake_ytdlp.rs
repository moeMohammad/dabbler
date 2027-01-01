use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use downloader_core::{
    AppPaths, BrowserKind, CookieConfig, CoreError, DownloadRequest, DownloadTarget,
    DownloaderEvent, DownloaderService, EventListener, JobSnapshot, JobState, SidecarHealth,
    VideoResolution, YouTubeMode,
};
use tempfile::TempDir;

struct RecordingListener {
    events: Mutex<Vec<DownloaderEvent>>,
}

impl RecordingListener {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            events: Mutex::new(Vec::new()),
        })
    }

    fn snapshot(&self) -> Vec<DownloaderEvent> {
        self.events.lock().unwrap().clone()
    }

    /// Events arrive on another thread, slightly after the service reports the new state.
    fn wait_for_finished_jobs(&self, count: usize) {
        assert!(wait_until(Duration::from_secs(5), || {
            let finished = |e: &&DownloaderEvent| matches!(e, DownloaderEvent::JobUpdated { job } if job.state.is_terminal());
            self.events.lock().unwrap().iter().filter(finished).count() == count
        }));
    }
}

impl EventListener for RecordingListener {
    fn on_event(&self, event: DownloaderEvent) {
        self.events.lock().unwrap().push(event);
    }
}

fn wait_until(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if pred() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    pred()
}

/// Build mock sidecar executables (`yt-dlp`, `ffmpeg`, `deno`) in `bin_dir`.
/// The caller passes what the fake yt-dlp does with a download: POSIX shell commands on Unix, Rust
/// source with `fn run(_args: Vec<String>)` on Windows. `--version` is answered here.
#[cfg(unix)]
fn install_mock_sidecars(bin_dir: &Path, yt_dlp_script: &str) {
    use std::os::unix::fs::PermissionsExt;

    fs::create_dir_all(bin_dir).unwrap();

    let write_exec = |name: &str, body: &str| {
        let path = bin_dir.join(name);
        fs::write(&path, body).unwrap();
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).unwrap();
    };

    write_exec(
        "yt-dlp",
        &format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 2026.12.10; exit 0; fi\n{yt_dlp_script}"
        ),
    );
    write_exec("ffmpeg", "#!/bin/sh\necho \"ffmpeg version 7.1-mock\"\n");
    write_exec("deno", "#!/bin/sh\necho \"deno 2.3.1-mock\"\n");
}

#[cfg(windows)]
fn compile_rust_exe(src: &str, dest_exe: &Path) {
    let src_path = dest_exe.with_extension("rs");
    fs::write(&src_path, src).unwrap();
    let status = std::process::Command::new("rustc")
        .arg("--edition=2021")
        .arg(&src_path)
        .arg("-o")
        .arg(dest_exe)
        .status()
        .expect("rustc must be available during cargo test");
    assert!(
        status.success(),
        "failed to compile mock windows executable"
    );
    let _ = fs::remove_file(&src_path);
}

#[cfg(windows)]
fn install_mock_sidecars(bin_dir: &Path, yt_dlp_rs: &str) {
    fs::create_dir_all(bin_dir).unwrap();
    let main = r#"
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--version") {
        println!("2026.12.10");
        return;
    }
    run(args);
}
"#;
    compile_rust_exe(&format!("{yt_dlp_rs}{main}"), &bin_dir.join("yt-dlp.exe"));
    compile_rust_exe(
        r#"fn main() { println!("ffmpeg version 7.1-mock"); }"#,
        &bin_dir.join("ffmpeg.exe"),
    );
    compile_rust_exe(
        r#"fn main() { println!("deno 2.3.1-mock"); }"#,
        &bin_dir.join("deno.exe"),
    );
}

fn wait_for_sidecars_ready(service: &DownloaderService) {
    // Allow extra headroom on Windows runners where Defender may scan freshly compiled mock `.exe`s.
    let ready = wait_until(Duration::from_secs(15), || {
        service.get_sidecar_status().health == SidecarHealth::Ready
    });
    assert!(
        ready,
        "expected sidecars Ready, got {:?}",
        service.get_sidecar_status()
    );
}

fn wait_for_job_terminal(service: &DownloaderService, job_id: &str) -> JobSnapshot {
    let done = wait_until(Duration::from_secs(20), || {
        service
            .get_job(job_id)
            .map(|j| j.state.is_terminal())
            .unwrap_or(false)
    });
    assert!(done, "timed out waiting for job {job_id} to finish");
    service.get_job(job_id).unwrap()
}

#[test]
fn end_to_end_streaming_progress_playlist_dedup_and_history() {
    let temp = TempDir::new().unwrap();
    let paths = AppPaths::from_test_root(temp.path());
    let bin_dir = temp.path().join("bundled-bin");
    let output_dir = temp.path().join("downloads");
    let args_dump = temp.path().join("captured_args.txt");
    fs::create_dir_all(&output_dir).unwrap();

    // Pre-existing file with bracket characters to verify glob-safe dedup & preservation.
    fs::write(output_dir.join("same [v2].mp4"), b"preexisting-v2").unwrap();

    #[cfg(unix)]
    {
        let script = format!(
            r#"
: > "{args_dump}"
for arg in "$@"; do
    printf '%s\n' "$arg" >> "{args_dump}"
done

printf '\033[0;33mWARNING:\033[0m synthetic warning message\n' >&2
printf '__UD_PROG__downloading\t25.0%%\t10.0MiB\tNA\t2.5MiB/s\t00:03\t1\t4\n'
sleep 0.12
printf '__UD_PROG__downloading\t75.0%%\t10.0MiB\tNA\t3.0MiB/s\t00:01\t2\t4\n'
printf '__UD_PROG__finished\t100%%\t10.0MiB\tNA\t3.0MiB/s\t00:00\t2\t4\n'

for f in "0001__same.mp4" "0002__same.mp4" "0003__same.mp4" "0004__same [v2].mp4"; do
    printf 'payload-%s' "$f" > "$PWD/$f"
    printf '__UD_FILE__%s/%s\n' "$PWD" "$f"
done
exit 0
"#,
            args_dump = args_dump.display()
        );
        install_mock_sidecars(&bin_dir, &script);
    }

    #[cfg(windows)]
    {
        let rs_src = format!(
            r#"
use std::env;
use std::fs;
use std::thread;
use std::time::Duration;

fn run(args: Vec<String>) {{
    let dump = r"{args_dump}";
    fs::write(dump, args.join("\n")).unwrap();
    eprintln!("\x1b[0;33mWARNING:\x1b[0m synthetic warning message");
    println!("__UD_PROG__downloading\t25.0%\t10.0MiB\tNA\t2.5MiB/s\t00:03\t1\t4");
    thread::sleep(Duration::from_millis(120));
    println!("__UD_PROG__downloading\t75.0%\t10.0MiB\tNA\t3.0MiB/s\t00:01\t2\t4");
    println!("__UD_PROG__finished\t100%\t10.0MiB\tNA\t3.0MiB/s\t00:00\t2\t4");
    let cwd = env::current_dir().unwrap();
    for f in ["0001__same.mp4", "0002__same.mp4", "0003__same.mp4", "0004__same [v2].mp4"] {{
        let p = cwd.join(f);
        fs::write(&p, format!("payload-{{f}}")).unwrap();
        println!("__UD_FILE__{{}}", p.display());
    }}
}}
"#,
            args_dump = args_dump.display()
        );
        install_mock_sidecars(&bin_dir, &rs_src);
    }

    let listener = RecordingListener::new();
    let service =
        DownloaderService::new_with_paths(paths, Some(bin_dir), Some(listener.clone())).unwrap();
    wait_for_sidecars_ready(&service);

    let job = service
        .enqueue_download(DownloadRequest {
            target: DownloadTarget::YouTube,
            url: "https://www.youtube.com/playlist?list=PL123".to_string(),
            output_dir: Some(output_dir.to_string_lossy().into_owned()),
            youtube_mode: YouTubeMode::Video,
            resolution: VideoResolution::P1080,
            cookies: CookieConfig::None,
        })
        .unwrap();

    let final_job = wait_for_job_terminal(&service, &job.id);
    assert_eq!(final_job.state, JobState::Completed);
    assert_eq!(final_job.percent, Some(100.0));
    assert_eq!(final_job.output_files.len(), 4);

    // Verify collision-free filenames and preservation of preexisting file.
    let mut file_names: Vec<String> = fs::read_dir(&output_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    file_names.sort();
    assert_eq!(
        file_names,
        vec![
            "same [v2].mp4",
            "same [v2]1.mp4",
            "same.mp4",
            "same1.mp4",
            "same2.mp4",
        ]
    );
    assert_eq!(
        fs::read(output_dir.join("same [v2].mp4")).unwrap(),
        b"preexisting-v2"
    );

    // Verify staging directory was completely removed.
    assert!(!output_dir.join(".downloader-tmp").exists());

    // Verify ANSI-stripped warning & rename log lines.
    assert!(final_job
        .logs
        .iter()
        .any(|l| l == "yt-dlp warning: synthetic warning message"));
    assert!(final_job
        .logs
        .iter()
        .any(|l| l.contains(r#"A file named "same" already exists; saving as "same1" instead."#)));
    assert!(!final_job.logs.iter().any(|l| l.contains('\x1b')));

    // Verify the argv reaches yt-dlp with the URL last (engine/args.rs covers each flag).
    let captured_args = fs::read_to_string(&args_dump).unwrap();
    let arg_lines: Vec<&str> = captured_args.lines().collect();
    assert_eq!(arg_lines[arg_lines.len() - 2], "--");
    assert_eq!(
        arg_lines[arg_lines.len() - 1],
        "https://www.youtube.com/playlist?list=PL123"
    );

    // Verify history persistence.
    let history = service.list_history(20).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].id, job.id);
    assert_eq!(history[0].state, JobState::Completed);
    assert_eq!(history[0].format_summary, "MP4 1080p");
    assert_eq!(history[0].title.as_deref(), Some("same"));
    assert_eq!(history[0].output_files.len(), 4);
    assert!(!history[0].used_cookies);

    // Verify settings persisted output_dir automatically.
    assert_eq!(PathBuf::from(service.get_settings().output_dir), output_dir);

    // Verify push events included Downloading, Processing, FileCommitted, Completed.
    let events_seen = wait_until(Duration::from_secs(2), || {
        listener.snapshot().iter().any(|e| {
            matches!(
                e,
                DownloaderEvent::JobUpdated { job } if job.state == JobState::Completed
            )
        })
    });
    assert!(events_seen);
    let events = listener.snapshot();
    assert!(events.iter().any(|e| matches!(
        e,
        DownloaderEvent::JobUpdated { job } if job.state == JobState::Downloading && job.percent == Some(25.0)
    )));
    assert!(events.iter().any(|e| matches!(
        e,
        DownloaderEvent::JobUpdated { job } if job.state == JobState::Processing
    )));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, DownloaderEvent::FileCommitted { .. }))
            .count(),
        4
    );

    service.shutdown();
}

#[cfg(target_os = "macos")]
#[test]
fn macos_firefox_checks_profile_on_each_attempt_and_sanitizes_sidecar_failure() {
    let temp = TempDir::new().unwrap();
    let paths = AppPaths::from_test_root(temp.path());
    let profile = paths
        .home_dir
        .join("Library")
        .join("Application Support")
        .join("Firefox")
        .join("Profiles")
        .join("test.default");
    let bin = temp.path().join("bin");
    install_mock_sidecars(
        &bin,
        r#"for arg in "$@"; do
    if [ "$arg" = "--cookies-from-browser" ]; then
        echo "ERROR: could not find firefox cookies database in 'private-profile-path'" >&2
        exit 1
    fi
done
echo payload > 0001__Public.mp4
printf '__UD_FILE__0001__Public.mp4\n'
"#,
    );
    let service = DownloaderService::new_with_paths(paths, Some(bin), None).unwrap();
    wait_for_sidecars_ready(&service);
    let mut request = DownloadRequest {
        target: DownloadTarget::YouTube,
        url: "https://youtu.be/example".into(),
        output_dir: None,
        youtube_mode: YouTubeMode::Video,
        resolution: VideoResolution::P720,
        cookies: CookieConfig::FirefoxDefault,
    };
    let job = service.enqueue_download(request.clone()).unwrap();
    let missing = wait_for_job_terminal(&service, &job.id);
    assert_eq!(missing.state, JobState::Failed);
    assert!(missing.error_hint.unwrap().contains("Open Firefox"));
    fs::create_dir_all(&profile).unwrap();
    service.retry_job(&job.id).unwrap();
    let empty = wait_for_job_terminal(&service, &job.id);
    assert!(empty.error_hint.unwrap().contains("Open Firefox"));

    // A synthetic placeholder only. The mock never opens it.
    fs::write(profile.join("cookies.sqlite"), []).unwrap();
    service.retry_job(&job.id).unwrap();
    let failed = wait_for_job_terminal(&service, &job.id);
    assert_eq!(
        failed.error.as_deref(),
        Some("Firefox cookies are unavailable.")
    );
    assert!(failed.error_hint.unwrap().contains("privacy settings"));
    assert!(failed
        .logs
        .iter()
        .all(|line| !line.contains("private-profile-path")));
    assert!(failed
        .logs
        .iter()
        .any(|line| line.contains("Using browser cookies from: firefox")));

    request.cookies = CookieConfig::None;
    let public = service.enqueue_download(request).unwrap();
    let done = wait_for_job_terminal(&service, &public.id);
    assert_eq!(done.state, JobState::Completed);
    assert_eq!(done.output_files.len(), 1);
    service.shutdown();
}

#[test]
fn playlist_publishes_each_title_and_stream_progress_before_commit() {
    let temp = TempDir::new().unwrap();
    let bin = temp.path().join("bin");
    #[cfg(unix)]
    install_mock_sidecars(
        &bin,
        r#"for arg in "$@"; do
    case "$arg" in
        --progress) progress=yes ;;
        before_dl:__UD_ITEM__*'%(title)j') items=yes ;;
    esac
done
[ "$progress" = yes ] && [ "$items" = yes ] || exit 1
printf '__UD_ITEM__1\t2\t["v","a"]\t"First"\n'
printf '__UD_PROG__downloading\t60%%\t10MiB\tNA\t1MiB/s\t00:04\t1\t2\n'
printf '__UD_PROG__finished\t100%%\n'
sleep 0.12
printf '__UD_PROG__downloading\t20%%\t1MiB\tNA\t1MiB/s\t00:01\t1\t2\n'
printf '__UD_PROG__finished\t100%%\n'
echo payload > 0001__First.mp4
printf '__UD_FILE__0001__First.mp4\n'
printf '__UD_ITEM__2\t2\t[]\t"Second\\tclip\\n\\u2605"\n'
printf '__UD_PROG__downloading\t40%%\tNA\tNA\tNA\tNA\t2\t2\n'
printf '__UD_PROG__finished\t100%%\n'
echo payload > 0002__Second.mp4
printf '__UD_FILE__0002__Second.mp4\n'
"#,
    );
    #[cfg(windows)]
    install_mock_sidecars(
        &bin,
        r#"
use std::{fs, process, thread, time::Duration};

fn run(args: Vec<String>) {
    let progress = args.iter().any(|a| a == "--progress");
    let items = args
        .iter()
        .any(|a| a.starts_with("before_dl:__UD_ITEM__") && a.ends_with("%(title)j"));
    let utf8 = args.windows(2).any(|a| a == ["--encoding", "utf-8"]);
    if !(progress && items && utf8) {
        process::exit(1);
    }
    println!("__UD_ITEM__1\t2\t[\"v\",\"a\"]\t\"First\"");
    println!("__UD_PROG__downloading\t60%\t10MiB\tNA\t1MiB/s\t00:04\t1\t2");
    println!("__UD_PROG__finished\t100%");
    thread::sleep(Duration::from_millis(120));
    println!("__UD_PROG__downloading\t20%\t1MiB\tNA\t1MiB/s\t00:01\t1\t2");
    println!("__UD_PROG__finished\t100%");
    fs::write("0001__First.mp4", "payload").unwrap();
    println!("__UD_FILE__0001__First.mp4");
    println!("__UD_ITEM__2\t2\t[]\t\"Second\\tclip\\n\\u2605\"");
    println!("__UD_PROG__downloading\t40%\tNA\tNA\tNA\tNA\t2\t2");
    println!("__UD_PROG__finished\t100%");
    fs::write("0002__Second \u{2605}.mp4", "payload").unwrap();
    println!("__UD_FILE__0002__Second \u{2605}.mp4");
}
"#,
    );
    let listener = RecordingListener::new();
    let service = DownloaderService::new_with_paths(
        AppPaths::from_test_root(temp.path()),
        Some(bin),
        Some(listener.clone()),
    )
    .unwrap();
    wait_for_sidecars_ready(&service);
    let job = service
        .enqueue_download(DownloadRequest {
            target: DownloadTarget::YouTube,
            url: "https://www.youtube.com/playlist?list=PL123".into(),
            output_dir: Some(temp.path().join("downloads").to_string_lossy().into_owned()),
            youtube_mode: YouTubeMode::Video,
            resolution: VideoResolution::P1080,
            cookies: CookieConfig::None,
        })
        .unwrap();
    let done = wait_for_job_terminal(&service, &job.id);
    assert_eq!(done.state, JobState::Completed, "{:?}", done.logs);
    assert_eq!(done.output_files.len(), 2);
    assert_eq!(done.title.as_deref(), Some("First"));
    listener.wait_for_finished_jobs(1);
    let events = listener.snapshot();
    let snapshots: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            DownloaderEvent::JobUpdated { job } => Some(job),
            _ => None,
        })
        .collect();
    let transfers: Vec<_> = snapshots
        .iter()
        .filter(|j| j.state == JobState::Downloading)
        .map(|j| (j.title.as_deref(), j.percent, j.output_files.len()))
        .collect();
    assert_eq!(
        transfers,
        [
            (Some("First"), Some(30.0), 0),
            (Some("First"), Some(60.0), 0),
            (Some("Second clip ★"), Some(40.0), 1),
        ]
    );
    let second = snapshots
        .iter()
        .find(|j| j.playlist_index == Some(2))
        .unwrap();
    assert_eq!(second.state, JobState::Preparing);
    assert_eq!(second.title.as_deref(), Some("Second clip ★"));
    assert_eq!(second.playlist_count, Some(2));
    assert!(
        second.percent.is_none()
            && second.total_size.is_none()
            && second.speed.is_none()
            && second.eta.is_none()
    );
    service.shutdown();
}

#[cfg(unix)]
#[test]
fn instagram_saved_collection_gets_its_plugin_and_leaves_nothing_behind() {
    let temp = TempDir::new().unwrap();
    let bin = temp.path().join("bin");
    install_mock_sidecars(
        &bin,
        r#"while [ $# -gt 0 ]; do
    [ "$1" = --plugin-dirs ] && plugins=$2
    shift
done
if ! grep -q InstagramSavedIE "$plugins/dabbler/yt_dlp_plugins/extractor/instagram_saved.py"; then
    echo "ERROR: no plugin" >&2
    exit 1
fi
if grep -qx B "$plugins/dabbler/saved-ids.txt"; then
    echo __UD_SKIPPED__1
    exit 0
fi
echo payload > 0001__joe_B.mp4
printf '__UD_FILE__0001__joe_B.mp4\n'
"#,
    );
    let service =
        DownloaderService::new_with_paths(AppPaths::from_test_root(temp.path()), Some(bin), None)
            .unwrap();
    wait_for_sidecars_ready(&service);
    let output_dir = temp.path().join("downloads");
    let request = DownloadRequest {
        target: DownloadTarget::Instagram,
        url: "https://www.instagram.com/some.user_/saved/restaurants/17900000000000001/".into(),
        output_dir: Some(output_dir.to_string_lossy().into_owned()),
        youtube_mode: YouTubeMode::Video,
        resolution: VideoResolution::P1080,
        cookies: CookieConfig::None,
    };
    // The second run finds the first one's file.
    for (new_files, message) in [
        (1, "Download completed successfully."),
        (0, "Nothing new. Already in this folder: 1."),
    ] {
        let job = service.enqueue_download(request.clone()).unwrap();
        let done = wait_for_job_terminal(&service, &job.id);
        assert_eq!(done.state, JobState::Completed, "{:?}", done.error);
        assert_eq!(done.output_files.len(), new_files);
        assert_eq!(done.status_message, message);
        let saved: Vec<_> = fs::read_dir(&output_dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(saved, ["joe_B.mp4"]);
    }
    service.shutdown();
}

#[test]
fn queue_cancellation_cleans_staging_and_blocks_update_while_active() {
    let temp = TempDir::new().unwrap();
    let paths = AppPaths::from_test_root(temp.path());
    let bin_dir = temp.path().join("bundled-bin");
    let output_dir = temp.path().join("downloads");
    fs::create_dir_all(&output_dir).unwrap();

    #[cfg(unix)]
    let child_pid_file = temp.path().join("child.pid");

    #[cfg(unix)]
    {
        let script = format!(
            r#"printf '__UD_PROG__downloading\t10.0%%\t100MiB\tNA\t1MiB/s\t01:30\tNA\tNA\n'
# Spawn a child sleeper to verify process-group tree termination.
sleep 30 &
echo $! > "{pid_file}"
wait
"#,
            pid_file = child_pid_file.display()
        );
        install_mock_sidecars(&bin_dir, &script);
    }

    #[cfg(windows)]
    {
        let rs_src = r#"
use std::thread;
use std::time::Duration;

fn run(_args: Vec<String>) {
    println!("__UD_PROG__downloading\t10.0%\t100MiB\tNA\t1MiB/s\t01:30\tNA\tNA");
    thread::sleep(Duration::from_secs(30));
}
"#;
        install_mock_sidecars(&bin_dir, rs_src);
    }

    let service = DownloaderService::new_with_paths(paths, Some(bin_dir), None).unwrap();
    wait_for_sidecars_ready(&service);

    let req = |vid: &str| DownloadRequest {
        target: DownloadTarget::YouTube,
        url: format!("https://youtube.com/watch?v={vid}"),
        output_dir: Some(output_dir.to_string_lossy().into_owned()),
        youtube_mode: YouTubeMode::Video,
        resolution: VideoResolution::P720,
        cookies: CookieConfig::None,
    };

    let job1 = service.enqueue_download(req("first")).unwrap();
    let job2 = service.enqueue_download(req("second")).unwrap();

    // Wait for job1 to enter Downloading while job2 remains Queued (concurrency=1).
    assert!(wait_until(Duration::from_secs(15), || {
        service
            .get_job(&job1.id)
            .map(|j| j.state == JobState::Downloading)
            .unwrap_or(false)
    }));
    assert_eq!(service.get_job(&job2.id).unwrap().state, JobState::Queued);

    // Triggering yt-dlp update while downloads are active must be refused.
    let update_err = service.trigger_yt_dlp_update().unwrap_err();
    assert!(matches!(update_err, CoreError::SidecarUpdateBlocked(_)));

    // Cancel queued job2 immediately.
    service.cancel_job(&job2.id).unwrap();
    assert_eq!(
        service.get_job(&job2.id).unwrap().state,
        JobState::Cancelled
    );

    // Cancel active job1 -> must terminate promptly, kill child process tree, and clean staging dir.
    #[cfg(unix)]
    let child_pid: Option<i32> = {
        wait_until(Duration::from_secs(2), || child_pid_file.exists());
        fs::read_to_string(&child_pid_file)
            .ok()
            .and_then(|s| s.trim().parse::<i32>().ok())
    };

    let cancel_start = Instant::now();
    service.cancel_job(&job1.id).unwrap();
    let final1 = wait_for_job_terminal(&service, &job1.id);
    assert_eq!(final1.state, JobState::Cancelled);
    assert!(
        cancel_start.elapsed() < Duration::from_secs(5),
        "cancellation took too long: {:?}",
        cancel_start.elapsed()
    );
    assert!(!output_dir.join(".downloader-tmp").exists());

    #[cfg(unix)]
    if let Some(pid) = child_pid {
        // Verify grandchild `sleep 30` was terminated along with the process group.
        let dead = wait_until(Duration::from_secs(2), || unsafe {
            libc::kill(pid, 0) != 0
        });
        assert!(
            dead,
            "child process {pid} survived process-group cancellation"
        );
    }

    // Removing a terminal job also removes its history entry; clearing finished jobs keeps them.
    let history_ids = || -> Vec<String> {
        let history = service.list_history(10).unwrap();
        history.into_iter().map(|entry| entry.id).collect()
    };
    assert!(history_ids().contains(&job2.id));
    service.remove_job(&job2.id).unwrap();
    assert!(service.get_job(&job2.id).is_none());
    service.clear_finished_jobs();
    assert!(service.list_jobs().is_empty());
    assert_eq!(history_ids(), vec![job1.id]);

    service.shutdown();
}

#[test]
fn failed_job_attaches_error_hint_and_retries_cleanly() {
    let temp = TempDir::new().unwrap();
    let paths = AppPaths::from_test_root(temp.path());
    let bin_dir = temp.path().join("bundled-bin");
    let output_dir = temp.path().join("downloads");
    let fail_marker = temp.path().join("should_fail");
    fs::create_dir_all(&output_dir).unwrap();
    fs::write(&fail_marker, b"1").unwrap();

    #[cfg(unix)]
    {
        let script = format!(
            r#"if [ -f "{marker}" ]; then
    printf '__UD_PROG__downloading\t5%%\t9MiB\tNA\t1MiB/s\t00:09\tNA\tNA\n'
    printf '\033[0;31mERROR:\033[0m Could not copy Chrome cookie database.\n' >&2
    exit 1
fi
printf 'ok' > "$PWD/0001__creator_ig1.mp4"
printf '__UD_FILE__%s/0001__creator_ig1.mp4\n' "$PWD"
exit 0
"#,
            marker = fail_marker.display()
        );
        install_mock_sidecars(&bin_dir, &script);
    }

    #[cfg(windows)]
    {
        let rs_src = format!(
            r#"
use std::env;
use std::fs;
use std::path::Path;

fn run(_args: Vec<String>) {{
    if Path::new(r"{marker}").exists() {{
        println!("__UD_PROG__downloading\t5%\t9MiB\tNA\t1MiB/s\t00:09\tNA\tNA");
        eprintln!("\x1b[0;31mERROR:\x1b[0m Could not copy Chrome cookie database.");
        std::process::exit(1);
    }}
    let cwd = env::current_dir().unwrap();
    let p = cwd.join("0001__creator_ig1.mp4");
    fs::write(&p, b"ok").unwrap();
    println!("__UD_FILE__{{}}", p.display());
}}
"#,
            marker = fail_marker.display()
        );
        install_mock_sidecars(&bin_dir, &rs_src);
    }

    let service = DownloaderService::new_with_paths(paths, Some(bin_dir), None).unwrap();
    wait_for_sidecars_ready(&service);

    // Invalid URL rejected synchronously without entering queue.
    let invalid = service.enqueue_download(DownloadRequest {
        target: DownloadTarget::Instagram,
        url: "https://youtube.com/watch?v=wrong".to_string(),
        output_dir: Some(output_dir.to_string_lossy().into_owned()),
        youtube_mode: YouTubeMode::Video,
        resolution: VideoResolution::P1080,
        cookies: CookieConfig::None,
    });
    assert!(matches!(invalid, Err(CoreError::InvalidUrl(_))));
    assert!(service.list_jobs().is_empty());

    // First attempt fails with Chrome locked-DB error & hint.
    let job = service
        .enqueue_download(DownloadRequest {
            target: DownloadTarget::Instagram,
            url: "https://www.instagram.com/reel/ig1/".to_string(),
            output_dir: Some(output_dir.to_string_lossy().into_owned()),
            youtube_mode: YouTubeMode::Video,
            resolution: VideoResolution::P1080,
            cookies: CookieConfig::Browser {
                browser: BrowserKind::Chrome,
            },
        })
        .unwrap();

    let failed = wait_for_job_terminal(&service, &job.id);
    assert_eq!(failed.state, JobState::Failed);
    assert_eq!(
        failed.error.as_deref(),
        Some("ERROR: Could not copy Chrome cookie database.")
    );
    assert_eq!((failed.speed, failed.eta), (None, None));
    assert!(failed
        .error_hint
        .as_deref()
        .unwrap_or_default()
        .contains("Close Google Chrome completely"));

    // Clear fail marker and retry -> succeeds!
    fs::remove_file(&fail_marker).unwrap();
    let retried = service.retry_job(&job.id).unwrap();
    assert_eq!(retried.id, job.id);

    let completed = wait_for_job_terminal(&service, &job.id);
    assert_eq!(completed.state, JobState::Completed);
    assert_eq!(completed.output_files.len(), 1);
    assert!(output_dir.join("creator_ig1.mp4").is_file());

    // Retrying with other cookies keeps the job's folder and format, and the default folder.
    let default_dir = temp.path().join("other-default");
    service
        .set_output_dir(default_dir.to_string_lossy().into_owned())
        .unwrap();
    let without_cookies = service
        .retry_job_with_cookies(&job.id, CookieConfig::None)
        .unwrap();
    assert_ne!(without_cookies.id, job.id);
    assert_eq!(without_cookies.output_dir, completed.output_dir);
    assert_eq!(without_cookies.format_summary, completed.format_summary);
    assert_eq!(
        PathBuf::from(service.get_settings().output_dir),
        default_dir
    );
    wait_for_job_terminal(&service, &without_cookies.id);
    service.remove_job(&without_cookies.id).unwrap();

    // History reflects updated completed entry with used_cookies = true.
    let history = service.list_history(10).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].state, JobState::Completed);
    assert!(history[0].used_cookies);

    // Exercise delete_history_entry, clear_history, set_output_dir, supported_browsers.
    let browsers = service.supported_browsers();
    assert!(browsers.iter().any(|b| b.kind == BrowserKind::Firefox));
    #[cfg(target_os = "macos")]
    assert!(browsers.iter().any(|b| b.kind == BrowserKind::Safari));
    #[cfg(not(target_os = "macos"))]
    assert!(!browsers.iter().any(|b| b.kind == BrowserKind::Safari));

    let new_out = temp.path().join("custom-out");
    let saved_out = service
        .set_output_dir(new_out.to_string_lossy().into_owned())
        .unwrap();
    assert_eq!(PathBuf::from(saved_out), new_out);
    assert!(new_out.is_dir());

    service.delete_history_entry(&history[0].id).unwrap();
    assert!(service.list_history(10).unwrap().is_empty());
    service.clear_history().unwrap();

    service.shutdown();
}

#[cfg(unix)]
#[test]
fn js_challenge_hint_and_output_that_is_not_utf8() {
    let temp = TempDir::new().unwrap();
    let bin = temp.path().join("bin");
    install_mock_sidecars(
        &bin,
        r#"
printf 'caf\351 on stdout\n'
printf 'caf\351 on stderr\n' >&2
case "$*" in
    *no-challenge)
        echo payload > 0001__Title.mp4
        echo __UD_FILE__0001__Title.mp4 ;;
    *)
        echo 'WARNING: [youtube] x: n challenge solving failed: Some formats may be missing.' >&2
        echo 'ERROR: [youtube] x: Requested format is not available.' >&2
        exit 1 ;;
esac
"#,
    );
    let service =
        DownloaderService::new_with_paths(AppPaths::from_test_root(temp.path()), Some(bin), None)
            .unwrap();
    wait_for_sidecars_ready(&service);
    let run = |id: &str| {
        let job = service
            .enqueue_download(DownloadRequest {
                target: DownloadTarget::YouTube,
                url: format!("https://youtu.be/{id}"),
                output_dir: None,
                youtube_mode: YouTubeMode::Video,
                resolution: VideoResolution::P1080,
                cookies: CookieConfig::None,
            })
            .unwrap();
        wait_for_job_terminal(&service, &job.id)
    };

    let done = run("no-challenge");
    assert_eq!(done.state, JobState::Completed, "{:?}", done.logs);
    assert_eq!(done.output_files.len(), 1);

    let failed = run("challenge");
    assert!(failed.error_hint.unwrap().contains("verify Deno"));
    service.shutdown();
}

#[test]
fn parallel_jobs_end_with_a_final_list_and_a_failed_history_write_is_logged() {
    let temp = TempDir::new().unwrap();
    let paths = AppPaths::from_test_root(temp.path());
    let bin = temp.path().join("bin");
    #[cfg(unix)]
    install_mock_sidecars(&bin, "");
    #[cfg(windows)]
    install_mock_sidecars(&bin, "fn run(_args: Vec<String>) {}");
    let listener = RecordingListener::new();
    let service =
        DownloaderService::new_with_paths(paths.clone(), Some(bin), Some(listener.clone()))
            .unwrap();
    wait_for_sidecars_ready(&service);
    let mut settings = service.get_settings();
    settings.max_concurrent_downloads = 3;
    service.update_settings(settings).unwrap();
    rusqlite::Connection::open(paths.history_db_path())
        .unwrap()
        .execute_batch("DROP TABLE download_history")
        .unwrap();

    for id in 0..6 {
        service
            .enqueue_download(DownloadRequest {
                target: DownloadTarget::YouTube,
                url: format!("https://youtu.be/{id}"),
                output_dir: None,
                youtube_mode: YouTubeMode::Video,
                resolution: VideoResolution::P1080,
                cookies: CookieConfig::None,
            })
            .unwrap();
    }

    assert!(wait_until(Duration::from_secs(10), || {
        let jobs = service.list_jobs();
        jobs.iter().all(|job| {
            job.state == JobState::Failed
                && job
                    .logs
                    .iter()
                    .any(|line| line.starts_with("Not added to history: "))
        })
    }));
    listener.wait_for_finished_jobs(6);
    service.shutdown();

    let mut latest = std::collections::HashMap::new();
    for event in listener.snapshot() {
        match event {
            DownloaderEvent::JobUpdated { job } => {
                latest.insert(job.id, job.state);
            }
            DownloaderEvent::QueueChanged { jobs } => {
                for job in jobs {
                    assert_eq!(latest[&job.id], job.state, "list and job events disagree");
                }
            }
            _ => {}
        }
    }
    assert!(latest.values().all(|state| *state == JobState::Failed));
}

#[test]
fn run_that_saves_nothing_is_reported_as_failed() {
    let temp = TempDir::new().unwrap();
    let bin = temp.path().join("bin");
    #[cfg(unix)]
    install_mock_sidecars(&bin, "");
    #[cfg(windows)]
    install_mock_sidecars(&bin, "fn run(_args: Vec<String>) {}");

    let service =
        DownloaderService::new_with_paths(AppPaths::from_test_root(temp.path()), Some(bin), None)
            .unwrap();
    wait_for_sidecars_ready(&service);
    let job = service
        .enqueue_download(DownloadRequest {
            target: DownloadTarget::YouTube,
            url: "https://www.youtube.com/playlist?list=empty".into(),
            output_dir: None,
            youtube_mode: YouTubeMode::Video,
            resolution: VideoResolution::P1080,
            cookies: CookieConfig::None,
        })
        .unwrap();

    let done = wait_for_job_terminal(&service, &job.id);
    assert_eq!(done.state, JobState::Failed);
    assert_eq!(
        done.error.as_deref(),
        Some("No downloadable media was found at this link.")
    );
    service.shutdown();
}

#[test]
fn shutdown_cancels_active_download_and_cleans_staging_within_budget() {
    let temp = TempDir::new().unwrap();
    let paths = AppPaths::from_test_root(temp.path());
    let bin_dir = temp.path().join("bundled-bin");
    let output_dir = temp.path().join("downloads");
    fs::create_dir_all(&output_dir).unwrap();

    #[cfg(unix)]
    {
        let script = r#"printf '__UD_PROG__downloading\t15.0%%\t50MiB\tNA\t1MiB/s\t00:40\tNA\tNA\n'
sleep 30
"#;
        install_mock_sidecars(&bin_dir, script);
    }

    #[cfg(windows)]
    {
        let rs_src = r#"
use std::thread;
use std::time::Duration;

fn run(_args: Vec<String>) {
    println!("__UD_PROG__downloading\t15.0%\t50MiB\tNA\t1MiB/s\t00:40\tNA\tNA");
    thread::sleep(Duration::from_secs(30));
}
"#;
        install_mock_sidecars(&bin_dir, rs_src);
    }

    let service = DownloaderService::new_with_paths(paths.clone(), Some(bin_dir), None).unwrap();
    wait_for_sidecars_ready(&service);

    let request = DownloadRequest {
        target: DownloadTarget::YouTube,
        url: "https://youtube.com/watch?v=shutdown_test".to_string(),
        output_dir: Some(output_dir.to_string_lossy().into_owned()),
        youtube_mode: YouTubeMode::AudioMp3,
        resolution: VideoResolution::P1080,
        cookies: CookieConfig::None,
    };
    let job = service.enqueue_download(request.clone()).unwrap();
    let queued = service.enqueue_download(request).unwrap();

    assert!(wait_until(Duration::from_secs(15), || {
        service
            .get_job(&job.id)
            .map(|j| j.state == JobState::Downloading)
            .unwrap_or(false)
    }));

    let start = Instant::now();
    service.shutdown();
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "shutdown exceeded grace period: {:?}",
        start.elapsed()
    );
    assert!(!output_dir.join(".downloader-tmp").exists());

    // Both the running and the queued download are in history after a relaunch.
    drop(service);
    let relaunched = DownloaderService::new_with_paths(paths, None, None).unwrap();
    let history = relaunched.list_history(10).unwrap();
    assert_eq!(history.len(), 2);
    for id in [&job.id, &queued.id] {
        assert!(history
            .iter()
            .any(|entry| entry.id == *id && entry.state == JobState::Cancelled));
    }
    relaunched.shutdown();
}

#[test]
#[ignore = "hits live GitHub API and real bundled macOS sidecars"]
fn live_sidecar_probe_and_github_release_check() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/macos/Sources/Resources/bin");
        let temp = TempDir::new().unwrap();
        let mgr = downloader_core::sidecars::SidecarManager::new_with_cache(
            temp.path().join("user_bin"),
            Some(bundled),
            false,
            None,
        );
        let status = mgr.probe_all().await;
        println!("LIVE PROBE STATUS: {status:#?}");
        assert_eq!(status.health, SidecarHealth::Ready);

        let outcome = downloader_core::sidecars::updater::update_yt_dlp(
            &temp.path().join("user_bin"),
            status.yt_dlp.version.as_deref(),
            || false,
        )
        .await
        .expect("live GitHub yt-dlp release check must succeed");
        println!("LIVE UPDATE CHECK OUTCOME: {outcome:?}");
    });
}
