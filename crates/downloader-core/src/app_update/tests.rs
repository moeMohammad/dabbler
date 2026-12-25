use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

#[test]
fn parses_plain_versions_and_rejects_suffixes() {
    assert_eq!(parse_version("0.1.0"), Some((0, 1, 0)));
    assert_eq!(parse_version("v1.12.3"), Some((1, 12, 3)));
    assert_eq!(parse_version("v0.2.0-rc.1"), None);
    assert_eq!(parse_version("1.2"), None);
    assert_eq!(parse_version("1.2.3.4"), None);
    assert!(is_newer_version("0.1.0", "v0.1.1"));
    assert!(is_newer_version("0.9.9", "0.10.0"));
    assert!(!is_newer_version("0.2.0", "v0.2.0"));
    assert!(!is_newer_version("0.2.0", "v0.1.9"));
    assert!(!is_newer_version("0.1.0", "v0.2.0-rc.1"));
}

#[test]
fn platform_asset_names_match_release_workflow() {
    let name = platform_asset_name("v0.3.1");
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        assert_eq!(name.as_deref(), Some("Dabbler-0.3.1-x86_64.AppImage"));
    } else if cfg!(target_os = "windows") {
        assert_eq!(name.as_deref(), Some("Dabbler-0.3.1-x64.exe"));
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        assert_eq!(name.as_deref(), Some("Dabbler-0.3.1-arm64.dmg"));
    }
}

fn release(tag: &str, assets: Vec<(&str, &str)>) -> ReleaseJson {
    ReleaseJson {
        tag_name: tag.to_string(),
        html_url: format!("https://example.invalid/releases/{tag}"),
        body: Some("notes".to_string()),
        published_at: None,
        draft: false,
        prerelease: false,
        assets: assets
            .into_iter()
            .map(|(name, url)| ReleaseAssetJson {
                name: name.to_string(),
                browser_download_url: url.to_string(),
                size: Some(3),
            })
            .collect(),
    }
}

#[test]
fn evaluate_release_marks_manual_when_not_installable() {
    let temp = TempDir::new().unwrap();
    let updater = AppUpdater::with_config(
        temp.path().join("updates"),
        "http://127.0.0.1:1".into(),
        "0.1.0".into(),
        None,
    );
    let asset = platform_asset_name("0.2.0").unwrap_or_default();
    let p = updater
        .evaluate_release(release("v0.2.0", vec![(&asset, "u"), ("SHA256SUMS", "s")]))
        .expect("newer release");
    assert_eq!(p.info.latest_version, "0.2.0");
    assert!(!p.info.can_auto_install, "no install target -> manual");

    assert!(updater
        .evaluate_release(release("v0.1.0", vec![]))
        .is_none());
    let mut pre = release("v0.3.0", vec![]);
    pre.prerelease = true;
    assert!(updater.evaluate_release(pre).is_none());
}

#[test]
fn appimage_replace_is_atomic_and_executable() {
    let temp = TempDir::new().unwrap();
    let dest = temp.path().join("Dabbler-0.1.0-x86_64.AppImage");
    fs::write(&dest, b"old").unwrap();
    let src = temp.path().join("new.AppImage");
    fs::write(&src, b"new").unwrap();
    install::replace_file_atomically(&src, &dest).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), b"new");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&dest).unwrap().permissions().mode() & 0o111,
            0o111
        );
    }
    let leftovers: Vec<_> = fs::read_dir(temp.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().contains(".update-"))
        .collect();
    assert!(leftovers.is_empty());
}

#[cfg(target_os = "linux")]
#[test]
fn detects_appimage_target_only_with_env() {
    let temp = TempDir::new().unwrap();
    let image = temp.path().join("Dabbler.AppImage");
    fs::write(&image, b"x").unwrap();
    let mount = temp.path().join("mount");
    fs::create_dir_all(&mount).unwrap();
    let appdir = Some(mount.as_path());
    let exe = fs::canonicalize(&mount).unwrap().join("usr/bin/dabbler");
    assert_eq!(install::detect_from(&exe, None, appdir), None);
    assert_eq!(install::detect_from(&exe, Some(&image), None), None);
    assert_eq!(
        install::detect_from(&exe, Some(&image), appdir),
        Some(InstallTarget::LinuxAppImage {
            appimage: image.clone()
        })
    );
    // Inherited from another app's AppImage.
    let outside = temp.path().join("cargo/bin/dabbler");
    assert_eq!(install::detect_from(&outside, Some(&image), appdir), None);
}

/// Minimal HTTP/1.1 server serving fixed bodies by path.
pub(crate) async fn serve(routes: HashMap<String, Vec<u8>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let routes = Arc::new(routes);
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let routes = Arc::clone(&routes);
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                let (status, body) = match routes.get(&path) {
                    Some(b) => ("200 OK", b.clone()),
                    None => ("404 Not Found", Vec::new()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(head.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });
    format!("http://{addr}")
}

fn sha_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

async fn fixture(payload: &[u8], sums_hash: Option<String>) -> (String, String) {
    let asset = platform_asset_name("0.2.0").unwrap_or_else(|| "Dabbler-0.2.0-test".into());
    let mut routes = HashMap::new();
    let hash = sums_hash.unwrap_or_else(|| sha_hex(payload));
    routes.insert(format!("/dl/{asset}"), payload.to_vec());
    routes.insert(
        "/dl/SHA256SUMS".to_string(),
        format!("{hash}  {asset}\n").into_bytes(),
    );
    // The release JSON embeds asset URLs, so serve assets first, then the JSON on a second server.
    let base = serve(routes.clone()).await;
    let json = serde_json::json!({
        "tag_name": "v0.2.0",
        "html_url": "https://example.invalid/r/v0.2.0",
        "body": "Bug fixes",
        "assets": [
            {"name": asset, "browser_download_url": format!("{base}/dl/{asset}"), "size": payload.len()},
            {"name": "SHA256SUMS", "browser_download_url": format!("{base}/dl/SHA256SUMS"), "size": 10}
        ]
    });
    let mut routes2 = routes;
    routes2.insert("/latest".to_string(), json.to_string().into_bytes());
    let base2 = serve(routes2).await;
    (format!("{base2}/latest"), asset)
}

fn recorder() -> (
    Arc<StdMutex<Vec<AppUpdateState>>>,
    impl Fn(AppUpdateState) + Send + Sync,
) {
    let log = Arc::new(StdMutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    (log, move |s| sink.lock().unwrap().push(s))
}

#[tokio::test]
async fn check_download_verify_and_install_appimage_end_to_end() {
    let temp = TempDir::new().unwrap();
    let payload = b"#!/bin/sh\necho new-dabbler\n".to_vec();
    let (api, _asset) = fixture(&payload, None).await;

    let appimage = temp.path().join("Dabbler-0.1.0-x86_64.AppImage");
    fs::write(&appimage, b"old").unwrap();
    let updater = AppUpdater::with_config(
        temp.path().join("cache/updates"),
        api,
        "0.1.0".into(),
        Some(InstallTarget::LinuxAppImage {
            appimage: appimage.clone(),
        }),
    );
    let (log, emit) = recorder();

    // Skipped version stays silent on automatic checks, but shows on manual ones.
    updater.check(false, Some("0.2.0"), &emit).await;
    assert_eq!(updater.state(), AppUpdateState::Idle);
    updater.check(true, Some("0.2.0"), &emit).await;
    let AppUpdateState::Available { info } = updater.state() else {
        panic!("expected Available, got {:?}", updater.state());
    };
    assert!(info.can_auto_install);
    assert_eq!(info.release_notes, "Bug fixes");

    let info = updater.begin_download().unwrap();
    updater.run_download(info, &emit).await;
    assert!(
        matches!(updater.state(), AppUpdateState::ReadyToInstall { .. }),
        "got {:?}",
        updater.state()
    );
    assert!(log
        .lock()
        .unwrap()
        .iter()
        .any(|s| matches!(s, AppUpdateState::Downloading { .. })));

    let result = updater.install(&emit).unwrap();
    assert_eq!(
        result.relaunch_path.as_deref(),
        Some(appimage.to_string_lossy().as_ref())
    );
    assert_eq!(fs::read(&appimage).unwrap(), payload);
    assert!(matches!(updater.state(), AppUpdateState::Installing { .. }));
}

#[tokio::test]
async fn checksum_mismatch_fails_and_keeps_info_for_retry() {
    let temp = TempDir::new().unwrap();
    let (api, _) = fixture(b"payload", Some("f".repeat(64))).await;
    let updater = AppUpdater::with_config(
        temp.path().join("updates"),
        api,
        "0.1.0".into(),
        Some(InstallTarget::LinuxAppImage {
            appimage: temp.path().join("x.AppImage"),
        }),
    );
    let (_log, emit) = recorder();
    updater.check(true, None, &emit).await;
    let info = updater.begin_download().unwrap();
    updater.run_download(info, &emit).await;
    match updater.state() {
        AppUpdateState::Failed { message, info } => {
            assert!(message.contains("Checksum"), "{message}");
            assert!(info.is_some());
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    // Nothing usable left behind.
    let leftover = fs::read_dir(temp.path().join("updates"))
        .map(|d| d.count())
        .unwrap_or(0);
    assert_eq!(leftover, 0);
    // Retrying from Failed is allowed.
    assert!(updater.begin_download().is_ok());
}

#[tokio::test]
async fn a_missing_download_can_be_downloaded_again() {
    let temp = TempDir::new().unwrap();
    let (api, asset) = fixture(b"payload", None).await;
    let updater = AppUpdater::with_config(
        temp.path().join("updates"),
        api,
        "0.1.0".into(),
        Some(InstallTarget::LinuxAppImage {
            appimage: temp.path().join("x.AppImage"),
        }),
    );
    let (_log, emit) = recorder();
    updater.check(true, None, &emit).await;
    let info = updater.begin_download().unwrap();
    updater.run_download(info, &emit).await;
    fs::remove_file(temp.path().join("updates").join(asset)).unwrap();

    assert!(updater.install(&emit).is_err());
    assert!(matches!(
        updater.state(),
        AppUpdateState::Failed { info: Some(_), .. }
    ));
    assert!(updater.begin_download().is_ok());
}

#[tokio::test]
async fn a_manual_check_takes_over_a_running_automatic_one() {
    let temp = TempDir::new().unwrap();
    // Accepts connections but never answers until the listener is dropped.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let api = format!("http://{}/latest", listener.local_addr().unwrap());
    let updater = AppUpdater::with_config(temp.path().join("u"), api, "0.1.0".into(), None);
    let (log, emit) = recorder();

    let manual = async {
        let connection = listener.accept().await.unwrap();
        updater.check(true, None, &emit).await;
        assert_eq!(updater.state(), AppUpdateState::Checking);
        drop((connection, listener));
    };
    tokio::join!(updater.check(false, None, &emit), manual);

    let states = log.lock().unwrap();
    assert!(
        matches!(
            states.as_slice(),
            [
                AppUpdateState::Checking,
                AppUpdateState::Failed { info: None, .. }
            ]
        ),
        "{states:?}"
    );
}

#[tokio::test]
async fn up_to_date_and_background_failures() {
    let temp = TempDir::new().unwrap();
    let (api, _) = fixture(b"p", None).await;
    let updater = AppUpdater::with_config(temp.path().join("u"), api, "0.2.0".into(), None);
    let (_log, emit) = recorder();
    updater.check(true, None, &emit).await;
    assert_eq!(
        updater.state(),
        AppUpdateState::UpToDate {
            current_version: "0.2.0".into()
        }
    );

    let offline = AppUpdater::with_config(
        temp.path().join("u2"),
        "http://127.0.0.1:1/latest".into(),
        "0.1.0".into(),
        None,
    );
    offline.check(false, None, &emit).await;
    assert_eq!(
        offline.state(),
        AppUpdateState::Idle,
        "background failure is silent"
    );
    offline.check(true, None, &emit).await;
    assert!(matches!(
        offline.state(),
        AppUpdateState::Failed { info: None, .. }
    ));
    assert!(offline.begin_download().is_err());
}
