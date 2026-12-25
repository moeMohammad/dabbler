use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use downloader_core::{self as core, AppPaths, CoreError};
use downloader_ffi::{
    AppSettingsDto, AppUpdateState, BrowserKind, CookieConfig, DownloadRequestDto, DownloadTarget,
    DownloaderClient, DownloaderEvent, DownloaderEventListener, FfiError, ThemePreference,
    VideoResolution, YouTubeMode,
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
    let (lock, cvar) = &**events;
    let guard = lock.lock().expect("listener mutex poisoned");
    let (guard, _) = cvar
        .wait_timeout_while(guard, timeout, |log| {
            !log.iter().any(|(_, ev)| predicate(ev))
        })
        .expect("condvar wait poisoned");
    let found = guard.iter().find(|(_, ev)| predicate(ev)).cloned();
    found
}

#[test]
fn settings_conversion_is_lossless() {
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
    assert_eq!(AppSettingsDto::from(core_settings), settings);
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
