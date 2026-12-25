use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use downloader_core::{self as core, AppPaths, CoreError};
use downloader_ffi::{
    AppSettingsDto, AppUpdateState, BrowserInfo, BrowserKind, CookieConfig, DownloadRequestDto,
    DownloadTarget, DownloaderClient, DownloaderEvent, DownloaderEventListener, FfiError,
    HistoryEntryDto, JobSnapshot, JobState, SidecarHealth, SidecarStatusDto, ThemePreference,
    ToolVersionInfo, VideoResolution, YouTubeMode,
};
use tempfile::TempDir;

type RecordedEvent = (std::thread::ThreadId, DownloaderEvent);
type EventLog = Arc<(Mutex<Vec<RecordedEvent>>, Condvar)>;

struct RecordingListener {
    events: EventLog,
}

impl RecordingListener {
    fn create() -> (Box<dyn DownloaderEventListener>, EventLog) {
        let events = Arc::new((Mutex::new(Vec::new()), Condvar::new()));
        let listener = Box::new(Self {
            events: Arc::clone(&events),
        });
        (listener, events)
    }
}

impl DownloaderEventListener for RecordingListener {
    fn on_event(&self, event: DownloaderEvent) {
        let (lock, cvar) = &*self.events;
        let mut guard = lock.lock().expect("listener mutex poisoned");
        guard.push((std::thread::current().id(), event));
        cvar.notify_all();
    }
}

fn wait_for_event<F>(events: &EventLog, timeout: Duration, predicate: F) -> Option<RecordedEvent>
where
    F: Fn(&DownloaderEvent) -> bool,
{
    let deadline = Instant::now() + timeout;
    let (lock, cvar) = &**events;
    let mut guard = lock.lock().expect("listener mutex poisoned");
    loop {
        if let Some(found) = guard.iter().find(|(_, ev)| predicate(ev)) {
            return Some(found.clone());
        }
        let now = Instant::now();
        if now >= deadline {
            return None;
        }
        let remaining = deadline - now;
        let (next_guard, result) = cvar
            .wait_timeout(guard, remaining)
            .expect("condvar wait poisoned");
        guard = next_guard;
        if result.timed_out() {
            return guard.iter().find(|(_, ev)| predicate(ev)).cloned();
        }
    }
}

#[test]
fn enum_conversions_are_lossless() {
    for target in [DownloadTarget::YouTube, DownloadTarget::Instagram] {
        let core_val: core::DownloadTarget = target.into();
        let roundtrip: DownloadTarget = core_val.into();
        assert_eq!(roundtrip, target);
    }

    for mode in [YouTubeMode::Video, YouTubeMode::AudioMp3] {
        let core_val: core::YouTubeMode = mode.into();
        let roundtrip: YouTubeMode = core_val.into();
        assert_eq!(roundtrip, mode);
    }

    for res in [
        VideoResolution::P1080,
        VideoResolution::P720,
        VideoResolution::P480,
    ] {
        let core_val: core::VideoResolution = res.into();
        let roundtrip: VideoResolution = core_val.into();
        assert_eq!(roundtrip, res);
    }

    for browser in [
        BrowserKind::Firefox,
        BrowserKind::Chrome,
        BrowserKind::Chromium,
        BrowserKind::Brave,
        BrowserKind::Edge,
        BrowserKind::Opera,
        BrowserKind::Vivaldi,
        BrowserKind::Safari,
    ] {
        let core_val: core::BrowserKind = browser.into();
        let roundtrip: BrowserKind = core_val.into();
        assert_eq!(roundtrip, browser);
    }

    for (cookie, expected) in [
        (CookieConfig::None, core::CookieConfig::None),
        (
            CookieConfig::FirefoxDefault,
            core::CookieConfig::FirefoxDefault,
        ),
        (
            CookieConfig::Browser {
                browser: BrowserKind::Chrome,
            },
            core::CookieConfig::Browser {
                browser: core::BrowserKind::Chrome,
            },
        ),
        (
            CookieConfig::CookieFile {
                path: "/tmp/cookies.txt".to_string(),
            },
            core::CookieConfig::CookieFile {
                path: "/tmp/cookies.txt".to_string(),
            },
        ),
    ] {
        assert_eq!(core::CookieConfig::from(cookie), expected);
    }

    for theme in [
        ThemePreference::System,
        ThemePreference::Light,
        ThemePreference::Dark,
    ] {
        let core_val: core::ThemePreference = theme.into();
        let roundtrip: ThemePreference = core_val.into();
        assert_eq!(roundtrip, theme);
    }

    for (state, expected) in [
        (core::JobState::Queued, JobState::Queued),
        (core::JobState::Preparing, JobState::Preparing),
        (core::JobState::Downloading, JobState::Downloading),
        (core::JobState::Processing, JobState::Processing),
        (core::JobState::Completed, JobState::Completed),
        (core::JobState::Failed, JobState::Failed),
        (core::JobState::Cancelled, JobState::Cancelled),
    ] {
        assert_eq!(JobState::from(state), expected);
    }

    for (health, expected) in [
        (core::SidecarHealth::Checking, SidecarHealth::Checking),
        (core::SidecarHealth::Ready, SidecarHealth::Ready),
        (core::SidecarHealth::Degraded, SidecarHealth::Degraded),
        (core::SidecarHealth::Missing, SidecarHealth::Missing),
        (core::SidecarHealth::Updating, SidecarHealth::Updating),
    ] {
        assert_eq!(SidecarHealth::from(health), expected);
    }
}

#[test]
fn record_and_event_conversions_are_lossless() {
    let request = DownloadRequestDto {
        target: DownloadTarget::YouTube,
        url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
        output_dir: Some("/tmp/out".to_string()),
        youtube_mode: YouTubeMode::AudioMp3,
        resolution: VideoResolution::P720,
        cookies: CookieConfig::FirefoxDefault,
    };
    assert_eq!(
        core::DownloadRequest::from(request),
        core::DownloadRequest {
            target: core::DownloadTarget::YouTube,
            url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            output_dir: Some("/tmp/out".to_string()),
            youtube_mode: core::YouTubeMode::AudioMp3,
            resolution: core::VideoResolution::P720,
            cookies: core::CookieConfig::FirefoxDefault,
        }
    );

    let snapshot = JobSnapshot {
        id: "job-1".to_string(),
        target: DownloadTarget::Instagram,
        url: "https://www.instagram.com/reel/abc123/".to_string(),
        title: Some("Sample Reel".to_string()),
        format_summary: "Instagram Media".to_string(),
        output_dir: "/tmp/out".to_string(),
        output_files: vec!["/tmp/out/user_abc123.mp4".to_string()],
        state: JobState::Downloading,
        status_message: "Downloading...".to_string(),
        percent: Some(42.5),
        total_size: Some("12.4MiB".to_string()),
        speed: Some("2.1MiB/s".to_string()),
        eta: Some("00:04".to_string()),
        playlist_index: Some(1),
        playlist_count: Some(3),
        error: None,
        error_hint: None,
        logs: vec!["[download] 42.5%".to_string()],
        created_at_ms: 1_700_000_000_000,
    };
    let core_snap = core::JobSnapshot {
        id: "job-1".to_string(),
        target: core::DownloadTarget::Instagram,
        url: "https://www.instagram.com/reel/abc123/".to_string(),
        title: Some("Sample Reel".to_string()),
        format_summary: "Instagram Media".to_string(),
        output_dir: "/tmp/out".to_string(),
        output_files: vec!["/tmp/out/user_abc123.mp4".to_string()],
        state: core::JobState::Downloading,
        status_message: "Downloading...".to_string(),
        percent: Some(42.5),
        total_size: Some("12.4MiB".to_string()),
        speed: Some("2.1MiB/s".to_string()),
        eta: Some("00:04".to_string()),
        playlist_index: Some(1),
        playlist_count: Some(3),
        error: None,
        error_hint: None,
        logs: vec!["[download] 42.5%".to_string()],
        created_at_ms: 1_700_000_000_000,
    };
    assert_eq!(JobSnapshot::from(core_snap.clone()), snapshot);

    let settings = AppSettingsDto {
        output_dir: "/tmp/downloads".to_string(),
        theme: ThemePreference::Dark,
        default_youtube_mode: YouTubeMode::AudioMp3,
        default_youtube_resolution: VideoResolution::P480,
        default_use_firefox_cookies: true,
        max_concurrent_downloads: 2,
        auto_check_yt_dlp_updates: false,
        auto_detect_url_target: true,
        allow_system_binaries: true,
        auto_check_app_updates: false,
    };
    let core_settings: core::AppSettings = settings.clone().into();
    assert_eq!(
        core_settings.schema_version,
        core::models::SETTINGS_SCHEMA_VERSION
    );
    assert_eq!(AppSettingsDto::from(core_settings.clone()), settings);

    assert_eq!(
        BrowserInfo::from(core::BrowserInfo {
            kind: core::BrowserKind::Firefox,
            display_name: "Firefox".to_string(),
            detected: true,
        }),
        BrowserInfo {
            kind: BrowserKind::Firefox,
            display_name: "Firefox".to_string(),
            detected: true,
        }
    );

    let sidecar = SidecarStatusDto {
        health: SidecarHealth::Ready,
        yt_dlp: ToolVersionInfo {
            name: "yt-dlp".to_string(),
            available: true,
            version: Some("2026.01.01".to_string()),
            resolved_path: Some("/usr/local/bin/yt-dlp".to_string()),
            is_user_updated: true,
        },
        ffmpeg: ToolVersionInfo {
            name: "ffmpeg".to_string(),
            available: true,
            version: Some("7.1".to_string()),
            resolved_path: Some("/usr/local/bin/ffmpeg".to_string()),
            is_user_updated: false,
        },
        deno: ToolVersionInfo {
            name: "deno".to_string(),
            available: true,
            version: Some("2.2.0".to_string()),
            resolved_path: Some("/usr/local/bin/deno".to_string()),
            is_user_updated: false,
        },
        summary_message: "All tools ready".to_string(),
    };
    let core_sidecar = core::SidecarStatus {
        health: core::SidecarHealth::Ready,
        yt_dlp: core::ToolVersionInfo {
            name: "yt-dlp".to_string(),
            available: true,
            version: Some("2026.01.01".to_string()),
            resolved_path: Some("/usr/local/bin/yt-dlp".to_string()),
            is_user_updated: true,
        },
        ffmpeg: core::ToolVersionInfo {
            name: "ffmpeg".to_string(),
            available: true,
            version: Some("7.1".to_string()),
            resolved_path: Some("/usr/local/bin/ffmpeg".to_string()),
            is_user_updated: false,
        },
        deno: core::ToolVersionInfo {
            name: "deno".to_string(),
            available: true,
            version: Some("2.2.0".to_string()),
            resolved_path: Some("/usr/local/bin/deno".to_string()),
            is_user_updated: false,
        },
        summary_message: "All tools ready".to_string(),
    };
    assert_eq!(SidecarStatusDto::from(core_sidecar.clone()), sidecar);

    let history = HistoryEntryDto {
        id: "hist-1".to_string(),
        target: DownloadTarget::YouTube,
        url: "https://youtu.be/dQw4w9WgXcQ".to_string(),
        title: Some("Video".to_string()),
        format_summary: "MP4 1080p".to_string(),
        output_dir: "/tmp/out".to_string(),
        output_files: vec!["/tmp/out/Video.mp4".to_string()],
        state: JobState::Completed,
        error_message: None,
        used_cookies: false,
        created_at_ms: 1000,
        finished_at_ms: 2000,
    };
    assert_eq!(
        HistoryEntryDto::from(core::HistoryEntry {
            id: "hist-1".to_string(),
            target: core::DownloadTarget::YouTube,
            url: "https://youtu.be/dQw4w9WgXcQ".to_string(),
            title: Some("Video".to_string()),
            format_summary: "MP4 1080p".to_string(),
            output_dir: "/tmp/out".to_string(),
            output_files: vec!["/tmp/out/Video.mp4".to_string()],
            state: core::JobState::Completed,
            error_message: None,
            used_cookies: false,
            created_at_ms: 1000,
            finished_at_ms: 2000,
        }),
        history
    );

    // Event conversions
    assert_eq!(
        DownloaderEvent::from(core::DownloaderEvent::JobUpdated {
            job: core_snap.clone()
        }),
        DownloaderEvent::JobUpdated {
            job: snapshot.clone()
        }
    );
    assert_eq!(
        DownloaderEvent::from(core::DownloaderEvent::JobLogAppended {
            job_id: "job-1".to_string(),
            line: "hello".to_string()
        }),
        DownloaderEvent::JobLogAppended {
            job_id: "job-1".to_string(),
            line: "hello".to_string()
        }
    );
    assert_eq!(
        DownloaderEvent::from(core::DownloaderEvent::FileCommitted {
            job_id: "job-1".to_string(),
            final_path: "/tmp/a.mp4".to_string()
        }),
        DownloaderEvent::FileCommitted {
            job_id: "job-1".to_string(),
            final_path: "/tmp/a.mp4".to_string()
        }
    );
    assert_eq!(
        DownloaderEvent::from(core::DownloaderEvent::QueueChanged {
            jobs: vec![core_snap]
        }),
        DownloaderEvent::QueueChanged {
            jobs: vec![snapshot]
        }
    );
    assert_eq!(
        DownloaderEvent::from(core::DownloaderEvent::SidecarStatusChanged {
            status: core_sidecar
        }),
        DownloaderEvent::SidecarStatusChanged { status: sidecar }
    );
    assert_eq!(
        DownloaderEvent::from(core::DownloaderEvent::SettingsChanged {
            settings: core_settings
        }),
        DownloaderEvent::SettingsChanged { settings }
    );
    assert_eq!(
        DownloaderEvent::from(core::DownloaderEvent::HistoryChanged),
        DownloaderEvent::HistoryChanged
    );
}

#[test]
fn core_error_maps_to_expected_ffi_error_variants() {
    assert_eq!(
        FfiError::from(CoreError::InvalidUrl("bad url".to_string())),
        FfiError::InvalidUrl {
            message: "bad url".to_string()
        }
    );
    assert_eq!(
        FfiError::from(CoreError::InvalidOptions("bad opt".to_string())),
        FfiError::InvalidOptions {
            message: "bad opt".to_string()
        }
    );
    assert_eq!(
        FfiError::from(CoreError::OutputDirectoryUnavailable("no dir".to_string())),
        FfiError::OutputDirectoryUnavailable {
            message: "no dir".to_string()
        }
    );
    assert_eq!(
        FfiError::from(CoreError::SidecarMissing("missing".to_string())),
        FfiError::SidecarUnavailable {
            message: "missing".to_string()
        }
    );
    assert_eq!(
        FfiError::from(CoreError::SidecarCorrupt("corrupt".to_string())),
        FfiError::SidecarUnavailable {
            message: "corrupt".to_string()
        }
    );
    assert_eq!(
        FfiError::from(CoreError::SidecarUpdateFailed("net err".to_string())),
        FfiError::SidecarUnavailable {
            message: "net err".to_string()
        }
    );
    assert_eq!(
        FfiError::from(CoreError::JobNotFound("j1".to_string())),
        FfiError::JobNotFound {
            message: "j1".to_string()
        }
    );
    assert_eq!(
        FfiError::from(CoreError::SidecarUpdateBlocked("busy".to_string())),
        FfiError::UpdateBlocked {
            message: "busy".to_string()
        }
    );
    assert_eq!(
        FfiError::from(CoreError::Storage("sqlite".to_string())),
        FfiError::Internal {
            message: "sqlite".to_string()
        }
    );
    assert_eq!(
        FfiError::from(CoreError::InternalIo("io".to_string())),
        FfiError::Internal {
            message: "io".to_string()
        }
    );
}

#[test]
fn client_lifecycle_events_settings_validation_and_shutdown() {
    let temp = TempDir::new().expect("tempdir");
    let paths = AppPaths::from_test_root(temp.path());
    let custom_out = temp.path().join("custom-out");
    std::fs::create_dir_all(&custom_out).expect("create custom out");

    let test_thread_id = std::thread::current().id();
    let (listener, events) = RecordingListener::create();
    let client =
        DownloaderClient::new_with_paths(paths, None, listener).expect("create DownloaderClient");

    // 1. Background startup probe emits SidecarStatusChanged from a background worker thread.
    let (event_thread_id, _) = wait_for_event(&events, Duration::from_secs(5), |ev| {
        matches!(ev, DownloaderEvent::SidecarStatusChanged { .. })
    })
    .expect("expected SidecarStatusChanged event on startup");
    assert_ne!(
        event_thread_id, test_thread_id,
        "callback must fire on a background Tokio worker thread"
    );

    // 2. Target detection & supported browsers
    assert_eq!(
        client.detect_target("https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_string()),
        Some(DownloadTarget::YouTube)
    );
    assert_eq!(
        client.detect_target("https://www.instagram.com/reel/C8x123/".to_string()),
        Some(DownloadTarget::Instagram)
    );
    assert_eq!(
        client.detect_target("https://vimeo.com/123".to_string()),
        None
    );

    let browsers = client.supported_browsers();
    assert!(browsers.iter().any(|b| b.kind == BrowserKind::Firefox));

    // 3. Settings read/update & event delivery
    let mut settings = client.get_settings();
    settings.theme = ThemePreference::Dark;
    settings.max_concurrent_downloads = 2;
    let updated = client
        .update_settings(settings)
        .expect("update_settings succeeds");
    assert_eq!(updated.theme, ThemePreference::Dark);
    assert_eq!(updated.max_concurrent_downloads, 2);

    let resolved_out = client
        .set_output_dir(custom_out.to_string_lossy().into_owned())
        .expect("set_output_dir succeeds");
    assert_eq!(resolved_out, custom_out.to_string_lossy());

    let settings_event = wait_for_event(
        &events,
        Duration::from_secs(2),
        |ev| matches!(ev, DownloaderEvent::SettingsChanged { settings } if settings.output_dir == resolved_out),
    );
    assert!(settings_event.is_some(), "expected SettingsChanged event");

    // 4. Error marshaling across FFI facade
    let bad_url_err = client
        .enqueue_download(DownloadRequestDto {
            target: DownloadTarget::YouTube,
            url: "https://vimeo.com/99999".to_string(),
            output_dir: None,
            youtube_mode: YouTubeMode::Video,
            resolution: VideoResolution::P1080,
            cookies: CookieConfig::None,
        })
        .expect_err("vimeo URL should fail validation");
    assert!(matches!(bad_url_err, FfiError::InvalidUrl { .. }));

    let missing_cookie_err = client
        .enqueue_download(DownloadRequestDto {
            target: DownloadTarget::Instagram,
            url: "https://www.instagram.com/reel/abc123/".to_string(),
            output_dir: None,
            youtube_mode: YouTubeMode::Video,
            resolution: VideoResolution::P1080,
            cookies: CookieConfig::CookieFile {
                path: temp
                    .path()
                    .join("nonexistent-cookies.txt")
                    .to_string_lossy()
                    .into_owned(),
            },
        })
        .expect_err("missing cookie file should fail");
    assert!(matches!(
        missing_cookie_err,
        FfiError::InvalidOptions { .. }
    ));

    let empty_dir_err = client
        .set_output_dir("   ".to_string())
        .expect_err("blank output dir should fail");
    assert!(matches!(
        empty_dir_err,
        FfiError::OutputDirectoryUnavailable { .. }
    ));

    let not_found_err = client
        .cancel_job("missing-job-id".to_string())
        .expect_err("missing job should return JobNotFound");
    assert!(matches!(not_found_err, FfiError::JobNotFound { .. }));
    assert!(matches!(
        client.retry_job("missing-job-id".to_string()),
        Err(FfiError::JobNotFound { .. })
    ));
    assert!(matches!(
        client.remove_job("missing-job-id".to_string()),
        Err(FfiError::JobNotFound { .. })
    ));

    // 5. Queue, history, and sidecar status methods
    assert!(client.list_jobs().is_empty());
    assert!(client.get_job("missing".to_string()).is_none());
    client.clear_finished_jobs();

    assert!(client.list_history(50).expect("list_history").is_empty());
    client
        .delete_history_entry("missing".to_string())
        .expect("delete_history_entry");
    client.clear_history().expect("clear_history");
    let history_event = wait_for_event(&events, Duration::from_secs(2), |ev| {
        matches!(ev, DownloaderEvent::HistoryChanged)
    });
    assert!(history_event.is_some(), "expected HistoryChanged event");

    let status = client.get_sidecar_status();
    assert_eq!(status.yt_dlp.name, "yt-dlp");
    assert_eq!(status.ffmpeg.name, "ffmpeg");
    assert_eq!(status.deno.name, "deno");
    client.refresh_sidecars();

    // 6. Clean shutdown is idempotent and blocks subsequent enqueues cleanly
    client.shutdown();
    client.shutdown();
    let post_shutdown_err = client
        .trigger_yt_dlp_update()
        .expect_err("update after shutdown should be blocked");
    assert!(matches!(post_shutdown_err, FfiError::UpdateBlocked { .. }));
}

#[test]
fn app_update_api_defaults_and_skip_version_survives_settings_updates() {
    let temp = TempDir::new().expect("tempdir");
    let paths = AppPaths::from_test_root(temp.path());
    let settings_path = paths.settings_path();
    let (listener, _events) = RecordingListener::create();
    let client =
        DownloaderClient::new_with_paths(paths, None, listener).expect("create DownloaderClient");

    assert_eq!(client.current_app_version(), env!("CARGO_PKG_VERSION"));
    assert_eq!(client.get_app_update_state(), AppUpdateState::Idle);
    assert!(client.get_settings().auto_check_app_updates);

    // Nothing offered yet: download/install are refused with UpdateBlocked.
    assert!(matches!(
        client.download_app_update(),
        Err(FfiError::UpdateBlocked { .. })
    ));
    assert!(matches!(
        client.install_app_update(),
        Err(FfiError::UpdateBlocked { .. })
    ));

    client
        .skip_app_update_version("v9.9.9".to_string())
        .expect("skip version");
    let mut settings = client.get_settings();
    settings.auto_check_app_updates = false;
    let updated = client.update_settings(settings).expect("update settings");
    assert!(!updated.auto_check_app_updates);

    let stored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&settings_path).expect("settings.json"))
            .expect("valid json");
    assert_eq!(stored["skipped_app_version"], "9.9.9");
    assert_eq!(stored["auto_check_app_updates"], false);

    client.shutdown();
}
